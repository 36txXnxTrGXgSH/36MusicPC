//! Enceintes et casques Bluetooth : ceux qui sont associés à ce PC, et ceux qui attendent de l'être.
//! Une fois relié, l'appareil devient une sortie audio de Windows comme une autre.
//! Contient du code `unsafe`, limité aux appels COM.

use super::{Device, Near, Way};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Devices::Bluetooth::BluetoothAdapter;
use windows::Devices::Enumeration::{
    DeviceInformation, DeviceInformationKind, DevicePairingKinds, DevicePairingRequestedEventArgs,
    DevicePairingResultStatus, DeviceWatcher,
};
use windows::Devices::Radios::RadioState;
use windows::Foundation::Collections::IIterable;
use windows::Foundation::{IReference, TypedEventHandler};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_ContainerId;
use windows::Win32::Media::Audio::{
    DEVICE_STATE, DEVICE_STATE_ACTIVE, DEVICE_STATE_UNPLUGGED, IDeviceTopology, IMMDevice,
    IMMDeviceEnumerator, MMDeviceEnumerator, eRender,
};
use windows::Win32::Media::KernelStreaming::{
    IKsControl, KSIDENTIFIER, KSIDENTIFIER_0, KSIDENTIFIER_0_0, KSPROPERTY_ONESHOT_RECONNECT,
    KSPROPERTY_TYPE_GET, KSPROPSETID_BtAudio,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
    STGM_READ,
};
use windows::Win32::System::Variant::VT_CLSID;
use windows::core::{GUID, HSTRING, Interface, PWSTR, Result, h};

/// Appareils Bluetooth classiques : c'est par eux que passe la musique.
const CLASSIC: &str = "System.Devices.Aep.ProtocolId:=\"{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}\"";
const PAIRED: &str = "System.Devices.Aep.IsPaired";
const LINKED: &str = "System.Devices.Aep.IsConnected";
const CONTAINER: &str = "System.Devices.Aep.ContainerId";
const FAMILY: &str = "System.Devices.Aep.Bluetooth.Cod.Major";
/// Famille « audio et vidéo » de la norme.
const AUDIO: u16 = 4;

/// Tient COM ouvert sur ce fil.
struct Com(bool);

impl Com {
    fn open() -> Self {
        // SAFETY: rendu dans `drop`, sur le même fil.
        Self(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: suit un `CoInitializeEx` réussi sur ce fil.
            unsafe { CoUninitialize() };
        }
    }
}

/// Valeur d'une propriété, si l'appareil la donne.
fn property<T: windows::core::RuntimeType + 'static>(d: &DeviceInformation, name: &str) -> Option<T> {
    let v = d.Properties().ok()?.Lookup(&HSTRING::from(name)).ok()?;
    v.cast::<IReference<T>>().ok()?.Value().ok()
}

/// Vrai si le Bluetooth de ce PC est présent et allumé.
fn radio_on() -> bool {
    let state = || BluetoothAdapter::GetDefaultAsync()?.join()?.GetRadioAsync()?.join()?.State();
    state().is_ok_and(|s| s == RadioState::On)
}

/// Appareils audio trouvés, tant que `go` le permet. Rend faux si ce PC n'a pas de Bluetooth allumé.
pub fn search(go: &dyn Fn() -> bool, found: impl Fn(Device) + Send + Sync + 'static) -> Result<bool> {
    let _com = Com::open();
    if !radio_on() {
        return Ok(false);
    }
    let wanted: Vec<HSTRING> =
        [PAIRED, LINKED, CONTAINER, FAMILY].iter().map(|s| HSTRING::from(*s)).collect();
    let watcher = DeviceInformation::CreateWatcherWithKindAqsFilterAndAdditionalProperties(
        &HSTRING::from(CLASSIC),
        &IIterable::<HSTRING>::from(wanted),
        DeviceInformationKind::AssociationEndpoint,
    )?;
    let known: Arc<Mutex<HashMap<String, DeviceInformation>>> = Arc::default();
    let found = Arc::new(found);
    let (list, tell) = (known.clone(), found.clone());
    watcher.Added(&TypedEventHandler::<DeviceWatcher, DeviceInformation>::new(move |_, d| {
        if let Some(d) = d.as_ref() {
            list.lock().insert(d.Id()?.to_string_lossy(), d.clone());
            if let Some(line) = describe(d) {
                tell(line);
            }
        }
        Ok(())
    }))?;
    watcher.Updated(&TypedEventHandler::new(
        move |_: windows::core::Ref<DeviceWatcher>,
              u: windows::core::Ref<windows::Devices::Enumeration::DeviceInformationUpdate>| {
            if let Some(u) = u.as_ref()
                && let Some(d) = known.lock().get(&u.Id()?.to_string_lossy())
            {
                d.Update(u)?;
                if let Some(line) = describe(d) {
                    found(line);
                }
            }
            Ok(())
        },
    ))?;
    watcher.Start()?;
    while go() {
        std::thread::sleep(Duration::from_millis(100));
    }
    watcher.Stop()?;
    Ok(true)
}

/// Ligne de la liste, pour un appareil audio seulement.
fn describe(d: &DeviceInformation) -> Option<Device> {
    let name = d.Name().ok()?.to_string_lossy();
    if name.trim().is_empty() || property::<u16>(d, FAMILY) != Some(AUDIO) {
        return None;
    }
    let paired = property::<bool>(d, PAIRED).unwrap_or(false);
    let linked = property::<bool>(d, LINKED).unwrap_or(false);
    let (near, detail) = match (paired, linked) {
        (true, true) => (Near::Ready, "Relié"),
        (true, false) => (Near::Known, "Déjà associé"),
        (false, _) => (Near::New, "À proximité, pas encore associé"),
    };
    Some(Device {
        id: d.Id().ok()?.to_string_lossy(),
        name,
        detail: detail.into(),
        way: Way::Bluetooth,
        near,
    })
}

/// Associe si besoin, relie, puis rend la sortie audio de Windows qui correspond.
pub fn link(d: &Device, go: &dyn Fn() -> bool) -> std::result::Result<String, String> {
    let _com = Com::open();
    let failed = |e: windows::core::Error| format!("{} : {}", d.name, e.message());
    let id = HSTRING::from(&d.id);
    let wanted: Vec<HSTRING> = vec![HSTRING::from(CONTAINER)];
    let info = DeviceInformation::CreateFromIdAsyncWithKindAndAdditionalProperties(
        &id,
        &IIterable::<HSTRING>::from(wanted),
        DeviceInformationKind::AssociationEndpoint,
    )
    .and_then(|a| a.join())
    .map_err(failed)?;
    if !info.Pairing().and_then(|p| p.IsPaired()).map_err(failed)? {
        pair(&info).map_err(failed)?.map_err(|why| format!("{} {why}", d.name))?;
    }
    // Un appareil tout juste associé n'a son numéro de boîtier qu'après coup.
    let mut container = property::<GUID>(&info, CONTAINER);
    let started = Instant::now();
    let mut asked: Option<Instant> = None;
    while go() && started.elapsed() < Duration::from_secs(20) {
        if container.is_none_or(|c| c == GUID::zeroed()) {
            container = DeviceInformation::CreateFromIdAsyncWithKindAndAdditionalProperties(
                &id,
                &IIterable::<HSTRING>::from(vec![HSTRING::from(CONTAINER)]),
                DeviceInformationKind::AssociationEndpoint,
            )
            .and_then(|a| a.join())
            .ok()
            .and_then(|i| property(&i, CONTAINER));
        }
        let ends = container.map(|c| endpoints(&c)).unwrap_or_default();
        if let Some(e) = ends.iter().find(|e| e.active) {
            return Ok(format!("wasapi:{}", e.id));
        }
        // Associé mais éteint ou relié ailleurs : Windows retente la connexion à la demande.
        if !ends.is_empty() && asked.is_none_or(|t| t.elapsed() > Duration::from_secs(6)) {
            asked = Some(Instant::now());
            for e in &ends {
                if let Err(e) = reconnect(&e.device) {
                    tracing::debug!("connexion Bluetooth : {e}");
                }
            }
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Err(format!(
        "{} ne répond pas. Vérifiez qu'il est allumé, proche, et pas relié à un autre appareil.",
        d.name
    ))
}

/// Association sans code : c'est le cas des enceintes et des casques.
fn pair(info: &DeviceInformation) -> Result<std::result::Result<(), &'static str>> {
    let custom = info.Pairing()?.Custom()?;
    let token = custom.PairingRequested(&TypedEventHandler::new(
        |_, ask: windows::core::Ref<DevicePairingRequestedEventArgs>| {
            let Some(ask) = ask.as_ref() else { return Ok(()) };
            // Les appareils anciens attendent « 0000 », inscrit dans la norme pour l'audio.
            if ask.PairingKind()? == DevicePairingKinds::ProvidePin {
                ask.AcceptWithPin(h!("0000"))
            } else {
                ask.Accept()
            }
        },
    ))?;
    let kinds = DevicePairingKinds::ConfirmOnly | DevicePairingKinds::ProvidePin;
    let status = custom.PairAsync(kinds)?.join()?.Status()?;
    custom.RemovePairingRequested(token)?;
    Ok(match status {
        DevicePairingResultStatus::Paired | DevicePairingResultStatus::AlreadyPaired => Ok(()),
        DevicePairingResultStatus::NotReadyToPair | DevicePairingResultStatus::AuthenticationTimeout => {
            Err("n'est pas en mode association. Gardez son bouton Bluetooth appuyé, puis réessayez.")
        }
        DevicePairingResultStatus::AccessDenied => Err("n'a pas pu être associé : Windows l'interdit."),
        _ => Err("n'a pas pu être associé. Essayez depuis les paramètres Bluetooth de Windows."),
    })
}

struct Endpoint {
    id: String,
    device: IMMDevice,
    active: bool,
}

fn text(p: PWSTR) -> Option<String> {
    // SAFETY: chaîne rendue par Windows, libérée une seule fois après lecture.
    unsafe {
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0.cast_const().cast()));
        s
    }
}

/// Sorties audio qui appartiennent à ce boîtier, reliées ou non.
fn endpoints(container: &GUID) -> Vec<Endpoint> {
    // SAFETY: COM est ouvert sur ce fil ; tous les objets y restent.
    let list = || unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let wanted = DEVICE_STATE(DEVICE_STATE_ACTIVE.0 | DEVICE_STATE_UNPLUGGED.0);
        let set = all.EnumAudioEndpoints(eRender, wanted)?;
        let mut out = Vec::new();
        for i in 0..set.GetCount()? {
            let device = set.Item(i)?;
            if belongs(&device, container).unwrap_or(false)
                && let Some(id) = text(device.GetId()?)
            {
                let active = device.GetState()? == DEVICE_STATE_ACTIVE;
                out.push(Endpoint { id, device, active });
            }
        }
        Result::Ok(out)
    };
    list().unwrap_or_default()
}

fn belongs(device: &IMMDevice, container: &GUID) -> Result<bool> {
    // SAFETY: la valeur n'est lue comme identifiant que si Windows dit que c'en est un.
    unsafe {
        let v = device.OpenPropertyStore(STGM_READ)?.GetValue(&PKEY_Device_ContainerId)?;
        let inner = &v.Anonymous.Anonymous;
        Ok(inner.vt == VT_CLSID && !inner.Anonymous.puuid.is_null() && *inner.Anonymous.puuid == *container)
    }
}

/// Demande au pilote Bluetooth de relier l'appareil, comme le bouton « Se connecter » de Windows.
fn reconnect(device: &IMMDevice) -> Result<()> {
    // SAFETY: les pointeurs désignent des variables locales vivantes pendant l'appel.
    unsafe {
        let topology: IDeviceTopology = device.Activate(CLSCTX_ALL, None)?;
        let driver = text(topology.GetConnector(0)?.GetDeviceIdConnectedTo()?).unwrap_or_default();
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let control: IKsControl = all.GetDevice(&HSTRING::from(driver))?.Activate(CLSCTX_ALL, None)?;
        let ask = KSIDENTIFIER {
            Anonymous: KSIDENTIFIER_0 {
                Anonymous: KSIDENTIFIER_0_0 {
                    Set: KSPROPSETID_BtAudio,
                    Id: KSPROPERTY_ONESHOT_RECONNECT.0 as u32,
                    Flags: KSPROPERTY_TYPE_GET,
                },
            },
        };
        let mut used = 0;
        control.KsProperty(&ask, size_of::<KSIDENTIFIER>() as u32, std::ptr::null_mut(), 0, &mut used)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Regarde seulement : rien n'est associé ni relié. Ne donne que des nombres, jamais de noms.
    #[test]
    #[ignore = "demande le Bluetooth de ce PC"]
    fn nearby_devices_are_listed() {
        let started = Instant::now();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let list = seen.clone();
        let on =
            search(&|| started.elapsed() < Duration::from_secs(12), move |d| list.lock().push(d)).unwrap();
        let seen = seen.lock();
        let count = |n| {
            seen.iter().filter(|d| d.near == n).map(|d| &d.id).collect::<std::collections::HashSet<_>>().len()
        };
        println!(
            "Bluetooth allumé : {on}, reliés {}, associés {}, nouveaux {}",
            count(Near::Ready),
            count(Near::Known),
            count(Near::New)
        );
    }
}
