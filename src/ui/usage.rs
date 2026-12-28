//! Ce que l'application consomme, lu aux mêmes sources que le Gestionnaire des tâches, et le moyen
//! de savoir si une autre fenêtre la cache.

use std::collections::HashMap;
use std::time::Instant;
use windows::Wdk::Graphics::Direct3D as km;
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, HLOCAL, HWND, LUID, LocalFree, RECT};
use windows::Win32::Graphics::Dwm::{
    DWM_TIMING_INFO, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetCompositionTimingInfo,
    DwmGetWindowAttribute,
};
use windows::Win32::Graphics::Gdi as gdi;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows::Win32::System::Power::{
    ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, GetSystemPowerStatus, SYSTEM_POWER_STATUS,
    SetThreadExecutionState,
};
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2,
};
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId, GetProcessAffinityMask, GetProcessTimes,
    GetSystemTimes, GetThreadDescription, GetThreadTimes, OpenThread, SetProcessAffinityMask,
    THREAD_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging as wm;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Usage {
    /// Part de la carte graphique et du processeur entier, de 0 à 1.
    pub gpu: f32,
    pub cpu: f32,
    /// Fréquence de la carte par rapport à sa fréquence maximale, de 0 à 1. Au repos, une carte tourne
    /// si lentement que le même dessin y prend dix fois plus de temps.
    pub clock: f32,
    /// Durée couverte par la mesure, en secondes.
    pub secs: f32,
}

/// Unité de calcul d'une carte graphique.
type Node = (LUID, u32);

pub struct Meter {
    nodes: Vec<Node>,
    cores: f32,
    last: Option<(Instant, Vec<i64>, u64)>,
    pub usage: Usage,
}

impl Default for Meter {
    fn default() -> Self {
        let cores = std::thread::available_parallelism().map_or(1.0, |n| n.get() as f32);
        Self { nodes: nodes(), cores, last: None, usage: Usage::default() }
    }
}

impl Meter {
    /// Nouvelle mesure si la précédente a plus de `every` secondes. Coûte quelques microsecondes.
    pub fn read(&mut self, every: f32) -> Option<Usage> {
        let now = Instant::now();
        if self.last.as_ref().is_some_and(|l| (now - l.0).as_secs_f32() < every) {
            return None;
        }
        let ran: Vec<i64> = self.nodes.iter().map(|n| running(*n)).collect();
        let cpu = processor();
        let (at, old, was) = self.last.replace((now, ran.clone(), cpu))?;
        let secs = (now - at).as_secs_f32();
        // Une longue absence ne dit rien de l'instant présent.
        if secs > every * 4.0 + 1.0 {
            return None;
        }
        let share = |d: f32| d / 1e7 / secs;
        // Comme Windows : l'unité la plus occupée fait le total.
        let each = ran.iter().zip(&old).map(|(a, b)| share((a - b).max(0) as f32));
        let (node, gpu) = self
            .nodes
            .iter()
            .zip(each)
            .fold((None, 0.0), |best, (n, v)| if v > best.1 { (Some(*n), v) } else { best });
        let clock = node.and_then(clock).unwrap_or(1.0);
        self.usage = Usage { gpu, cpu: share(cpu.saturating_sub(was) as f32) / self.cores, clock, secs };
        Some(self.usage)
    }
}

/// Passe en revue les cartes graphiques, puis referme leur repère.
fn each_card(mut f: impl FnMut(&km::D3DKMT_ADAPTERINFO)) {
    let mut list = [km::D3DKMT_ADAPTERINFO::default(); 16];
    let mut all = km::D3DKMT_ENUMADAPTERS2 { NumAdapters: 16, pAdapters: list.as_mut_ptr() };
    // SAFETY : `list` a la place annoncée et vit pendant l'appel.
    if unsafe { km::D3DKMTEnumAdapters2(&mut all) }.is_err() {
        return;
    }
    for a in list.iter().take(all.NumAdapters as usize) {
        f(a);
        // SAFETY : repère rendu par l'énumération, plus utilisé ensuite.
        let _ = unsafe { km::D3DKMTCloseAdapter(&km::D3DKMT_CLOSEADAPTER { hAdapter: a.hAdapter }) };
    }
}

fn nodes() -> Vec<Node> {
    let mut out = Vec::new();
    each_card(|a| {
        let q = km::D3DKMT_QUERYSTATISTICS {
            Type: km::D3DKMT_QUERYSTATISTICS_ADAPTER,
            AdapterLuid: a.AdapterLuid,
            ..Default::default()
        };
        // SAFETY : la demande est complète ; le système remplit la réponse prévue pour ce type.
        unsafe {
            if km::D3DKMTQueryStatistics(&q).is_ok() {
                let n = q.QueryResult.AdapterInformation.NodeCount.min(64);
                out.extend((0..n).map(|i| (a.AdapterLuid, i)));
            }
        }
    });
    out
}

/// Temps de travail de cette unité pour nous, en dixièmes de microseconde.
fn running((luid, node): Node) -> i64 {
    let mut q = km::D3DKMT_QUERYSTATISTICS {
        Type: km::D3DKMT_QUERYSTATISTICS_PROCESS_NODE,
        AdapterLuid: luid,
        hProcess: process(),
        ..Default::default()
    };
    q.Anonymous.QueryProcessNode = km::D3DKMT_QUERYSTATISTICS_QUERY_NODE { NodeId: node };
    // SAFETY : la demande est complète ; la réponse lue est celle de ce type de demande.
    unsafe {
        if km::D3DKMTQueryStatistics(&q).is_ok() {
            q.QueryResult.ProcessNodeInformation.RunningTime
        } else {
            0
        }
    }
}

/// Fréquence de cette unité, en part de son maximum. Rien si le pilote ne la donne pas.
fn clock((luid, node): Node) -> Option<f32> {
    let mut open = km::D3DKMT_OPENADAPTERFROMLUID { AdapterLuid: luid, ..Default::default() };
    // SAFETY : la demande est complète et vit pendant l'appel.
    unsafe { km::D3DKMTOpenAdapterFromLuid(&mut open) }.ok().ok()?;
    let mut perf = km::D3DKMT_NODE_PERFDATA { NodeOrdinal: node, ..Default::default() };
    let mut ask = km::D3DKMT_QUERYADAPTERINFO {
        hAdapter: open.hAdapter,
        Type: km::KMTQAITYPE_NODEPERFDATA,
        pPrivateDriverData: (&raw mut perf).cast(),
        PrivateDriverDataSize: size_of_val(&perf) as u32,
    };
    // SAFETY : la réponse attendue pour cette demande a ce type et cette taille ; le repère ouvert
    // juste avant est refermé et ne sert plus.
    let ok = unsafe {
        let ok = km::D3DKMTQueryAdapterInfo(&mut ask).is_ok();
        let _ = km::D3DKMTCloseAdapter(&km::D3DKMT_CLOSEADAPTER { hAdapter: open.hAdapter });
        ok
    };
    (ok && perf.Frequency > 0 && perf.MaxFrequency > 0)
        .then(|| (perf.Frequency as f32 / perf.MaxFrequency as f32).clamp(0.02, 1.0))
}

fn process() -> HANDLE {
    // SAFETY : sans condition ; rend un repère vers notre propre programme.
    unsafe { GetCurrentProcess() }
}

fn long(f: FILETIME) -> u64 {
    (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime)
}

/// Temps de processeur consommé depuis le lancement, en dixièmes de microseconde.
fn processor() -> u64 {
    let mut t = [FILETIME::default(); 4];
    let [a, b, kernel, user] = &mut t;
    // SAFETY : quatre emplacements valides.
    if unsafe { GetProcessTimes(process(), a, b, kernel, user) }.is_err() {
        return 0;
    }
    long(t[2]) + long(t[3])
}

/// Mémoire vive propre à l'application, en Mo : la colonne « Mémoire » du Gestionnaire des tâches.
pub fn memory() -> f32 {
    let mut m = PROCESS_MEMORY_COUNTERS_EX2::default();
    let size = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
    let place = (&raw mut m).cast::<PROCESS_MEMORY_COUNTERS>();
    // SAFETY : la structure vit pendant l'appel et sa taille est exacte.
    if unsafe { GetProcessMemoryInfo(process(), place, size) }.is_ok() {
        return m.PrivateWorkingSetSize as f32 / 1_048_576.0;
    }
    // Avant Windows 10 22H2, seule la mémoire totale est connue.
    let mut m = PROCESS_MEMORY_COUNTERS::default();
    let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    // SAFETY : la structure vit pendant l'appel et sa taille est exacte.
    let ok = unsafe { GetProcessMemoryInfo(process(), &mut m, size) }.is_ok();
    if ok { m.WorkingSetSize as f32 / 1_048_576.0 } else { 0.0 }
}

/// Balayages par seconde de l'écran où se trouve la fenêtre.
pub fn refresh(own: HWND) -> Option<f32> {
    let mut place = gdi::MONITORINFOEXW::default();
    place.monitorInfo.cbSize = size_of::<gdi::MONITORINFOEXW>() as u32;
    let mut mode = gdi::DEVMODEW { dmSize: size_of::<gdi::DEVMODEW>() as u16, ..Default::default() };
    let mut time = DWM_TIMING_INFO { cbSize: size_of::<DWM_TIMING_INFO>() as u32, ..Default::default() };
    // SAFETY : chaque structure vit pendant l'appel et annonce sa taille exacte.
    let exact = unsafe {
        let screen = gdi::MonitorFromWindow(own, gdi::MONITOR_DEFAULTTONEAREST);
        let name = windows::core::PCWSTR(place.szDevice.as_ptr());
        let known = gdi::GetMonitorInfoW(screen, (&raw mut place).cast()).as_bool()
            && gdi::EnumDisplaySettingsW(name, gdi::ENUM_CURRENT_SETTINGS, &mut mode).as_bool();
        // Zéro et un veulent dire « la fréquence par défaut ».
        if !known || mode.dmDisplayFrequency < 24 {
            return None;
        }
        DwmGetCompositionTimingInfo(HWND::default(), &mut time).is_ok()
    };
    let round = mode.dmDisplayFrequency as f32;
    let rate = time.rateRefresh;
    let fine = rate.uiNumerator as f32 / rate.uiDenominator.max(1) as f32;
    // Windows donne un nombre entier, son compositeur la valeur exacte, mais du seul écran principal.
    Some(if exact && (fine - round).abs() < 1.1 { fine } else { round })
}

/// Vrai si une seule autre fenêtre, opaque, recouvre entièrement la nôtre.
pub fn covered(own: HWND) -> bool {
    // SAFETY : une fenêtre fermée entre-temps rend une erreur, jamais un accès invalide.
    unsafe {
        let Some(mine) = bounds(own) else { return false };
        let mut at = own;
        for _ in 0..400 {
            let Ok(above) = wm::GetWindow(at, wm::GW_HWNDPREV) else { return false };
            at = above;
            if !wm::IsWindowVisible(at).as_bool() || wm::IsIconic(at).as_bool() {
                continue;
            }
            // Les surcouches transparentes (barres de jeu, enregistreurs) ne cachent rien.
            let style = wm::GetWindowLongW(at, wm::GWL_EXSTYLE) as u32;
            let clear = wm::WS_EX_LAYERED.0 | wm::WS_EX_TRANSPARENT.0 | wm::WS_EX_NOREDIRECTIONBITMAP.0;
            if style & clear != 0 || cloaked(at) {
                continue;
            }
            if bounds(at).is_some_and(|b| inside(mine, b)) {
                return true;
            }
        }
    }
    false
}

/// Un pixel de bord de fenêtre ne compte pas.
fn inside(a: RECT, b: RECT) -> bool {
    a.left >= b.left - 2 && a.top >= b.top - 2 && a.right <= b.right + 2 && a.bottom <= b.bottom + 2
}

/// # Safety
/// Aucune condition : une fenêtre disparue rend `None`.
unsafe fn bounds(w: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    let size = size_of::<RECT>() as u32;
    // SAFETY : la place donnée a la taille annoncée.
    unsafe { DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut r).cast(), size) }.ok()?;
    (r.right > r.left && r.bottom > r.top).then_some(r)
}

/// Fenêtre d'un autre bureau virtuel, ou application endormie.
///
/// # Safety
/// Aucune condition : une fenêtre disparue rend `false`.
unsafe fn cloaked(w: HWND) -> bool {
    let mut v = 0u32;
    // SAFETY : la place donnée a la taille annoncée.
    let r = unsafe { DwmGetWindowAttribute(w, DWMWA_CLOAKED, (&raw mut v).cast(), 4) };
    r.is_ok() && v != 0
}

/// Travail de tous les programmes de l'ordinateur.
#[derive(Default)]
pub struct Whole(Option<(u64, u64)>);

impl Whole {
    /// Part du processeur occupée depuis l'appel précédent, de 0 à 1.
    pub fn read(&mut self) -> f32 {
        let mut t = [FILETIME::default(); 3];
        let [idle, kernel, user] = &mut t;
        // SAFETY : trois emplacements valides.
        if unsafe { GetSystemTimes(Some(idle), Some(kernel), Some(user)) }.is_err() {
            return 0.0;
        }
        // Le temps « noyau » de Windows compte aussi le repos.
        let now = (long(t[0]), long(t[1]) + long(t[2]));
        let old = self.0.replace(now).unwrap_or(now);
        let all = now.1.saturating_sub(old.1);
        if all == 0 { 0.0 } else { 1.0 - (now.0.saturating_sub(old.0) as f32 / all as f32).min(1.0) }
    }
}

/// Nos fils : nom et temps de processeur, en dixièmes de microseconde.
pub fn threads() -> HashMap<u32, (String, u64)> {
    let mut out = HashMap::new();
    // SAFETY : chaque repère ouvert est refermé ; les structures ont la taille annoncée ; le texte
    // rendu par Windows est copié puis libéré.
    unsafe {
        let (me, main) = (GetCurrentProcessId(), GetCurrentThreadId());
        let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) else { return out };
        let mut e = THREADENTRY32 { dwSize: size_of::<THREADENTRY32>() as u32, ..Default::default() };
        let mut more = Thread32First(list, &mut e).is_ok();
        while more {
            if e.th32OwnerProcessID == me
                && let Ok(h) = OpenThread(THREAD_QUERY_LIMITED_INFORMATION, false, e.th32ThreadID)
            {
                let mut t = [FILETIME::default(); 4];
                let [a, b, kernel, user] = &mut t;
                let known = GetThreadTimes(h, a, b, kernel, user).is_ok();
                let name = GetThreadDescription(h).ok().map_or(String::new(), |p| {
                    let s = p.to_string().unwrap_or_default();
                    let _ = LocalFree(Some(HLOCAL(p.0.cast())));
                    s
                });
                let _ = CloseHandle(h);
                let name = match name.as_str() {
                    _ if e.th32ThreadID == main => "interface".into(),
                    "" => "pilotes et Windows".into(),
                    _ => name,
                };
                if known {
                    out.insert(e.th32ThreadID, (name, long(t[2]) + long(t[3])));
                }
            }
            more = Thread32Next(list, &mut e).is_ok();
        }
        let _ = CloseHandle(list);
    }
    out
}

/// Mémoire graphique que nous occupons, propre à la carte ou prise sur la mémoire vive, en Mo.
pub fn video() -> f32 {
    let mut total = 0;
    each_card(|a| {
        for group in [km::D3DKMT_MEMORY_SEGMENT_GROUP_LOCAL, km::D3DKMT_MEMORY_SEGMENT_GROUP_NON_LOCAL] {
            let mut q = km::D3DKMT_QUERYVIDEOMEMORYINFO {
                hAdapter: a.hAdapter,
                MemorySegmentGroup: group,
                ..Default::default()
            };
            // SAFETY : la demande est complète et vit pendant l'appel ; sans programme, c'est nous.
            if unsafe { km::D3DKMTQueryVideoMemoryInfo(&mut q) }.is_ok() {
                total += q.CurrentUsage;
            }
        }
    });
    total as f32 / 1_048_576.0
}

/// L'écran ne s'éteint pas tant que ce fil vit.
pub fn stay_awake() {
    // SAFETY : simple demande à Windows, annulée à la fin du programme.
    unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED) };
}

/// Sans carte graphique, Windows dessine avec tous les cœurs, mais la plupart tournent à vide : deux
/// suffisent pour la même vitesse (mesuré : 5 images par seconde avec 2 ou 16, pour 7 fois moins de
/// processeur). Rend tous les cœurs si `few` est faux.
pub fn few_cores(few: bool) {
    let (mut ours, mut all) = (0, 0);
    // SAFETY : les deux emplacements vivent pendant l'appel ; le masque est pris dans celui de Windows.
    unsafe {
        let me = GetCurrentProcess();
        if GetProcessAffinityMask(me, &mut ours, &mut all).is_ok() && all != 0 {
            let _ = SetProcessAffinityMask(me, if few { two(all) } else { all });
        }
    }
}

/// Deux cœurs distincts si possible : les voisins sont souvent les deux moitiés du même.
fn two(all: usize) -> usize {
    let bits: Vec<_> = (0..usize::BITS).filter(|b| all >> b & 1 == 1).collect();
    let step = if bits.len() >= 4 { 2 } else { 1 };
    bits.iter().step_by(step).take(2).fold(0, |m, b| m | 1 << b)
}

/// Description de l'ordinateur, sans rien qui désigne son propriétaire.
pub fn computer() -> Vec<String> {
    let hklm = |key: &str, name: &str| crate::assoc::text(HKEY_LOCAL_MACHINE, key, name).unwrap_or_default();
    let nt = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let cores = std::thread::available_parallelism().map_or(0, |n| n.get());
    let cpu = hklm(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString");
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    let mut p = SYSTEM_POWER_STATUS::default();
    // SAFETY : les deux structures vivent pendant l'appel ; la première annonce sa taille.
    let (memory, power) =
        unsafe { (GlobalMemoryStatusEx(&mut m).is_ok(), GetSystemPowerStatus(&mut p).is_ok()) };
    let bios = r"HARDWARE\DESCRIPTION\System\BIOS";
    let mut out = vec![
        format!("Modèle : {} {}", hklm(bios, "SystemManufacturer"), hklm(bios, "SystemProductName")),
        format!("Windows : version {}, build {}", hklm(nt, "DisplayVersion"), hklm(nt, "CurrentBuild")),
        format!("Processeur : {}, {cores} fils", cpu.trim()),
    ];
    if memory {
        let go = |b: u64| b as f64 / 1_073_741_824.0;
        out.push(format!("Mémoire : {:.1} Go, dont {:.1} libres", go(m.ullTotalPhys), go(m.ullAvailPhys)));
    }
    for i in 0..10 {
        let key = format!(
            r"SYSTEM\CurrentControlSet\Control\Class\{{4d36e968-e325-11ce-bfc1-08002be10318}}\{i:04}"
        );
        let name = hklm(&key, "DriverDesc");
        if !name.is_empty() {
            let (version, date) = (hklm(&key, "DriverVersion"), hklm(&key, "DriverDate"));
            let line =
                format!("Carte connue de Windows : {name}, pilote {version} du {date} (mois-jour-année)");
            if !out.contains(&line) {
                out.push(line);
            }
        }
    }
    if power {
        let saver = if p.SystemStatusFlag == 1 { ", économiseur d'énergie actif" } else { "" };
        out.push(format!(
            "Alimentation : {}{saver}",
            if p.ACLineStatus == 0 { "batterie" } else { "secteur" }
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_and_memory_are_measured() {
        let mut m = Meter::default();
        assert_eq!(m.read(0.0), None);
        let until = Instant::now() + std::time::Duration::from_millis(200);
        let mut n = 0u64;
        while Instant::now() < until {
            n = std::hint::black_box(n.wrapping_mul(31).wrapping_add(7));
        }
        let u = m.read(0.0).unwrap();
        // Un cœur plein, partagé entre tous ; aucun dessin.
        assert!(u.cpu * m.cores > 0.5 && u.cpu <= 1.0, "{u:?}");
        assert!(u.gpu < 0.05, "{u:?}");
        assert!(memory() > 1.0 && memory() < 2000.0);
        assert_eq!(m.read(60.0), None, "une mesure récente suffit");
        assert!(threads().values().any(|t| t.1 > 0) && (0.0..=1.0).contains(&Whole::default().read()));
        assert_eq!((two(0b1111_1111), two(0b11), two(0b1)), (0b101, 0b11, 0b1));
        assert!(computer().len() >= 3 && video() >= 0.0);
    }

    #[test]
    fn covering_needs_the_whole_window() {
        let r = |left, top, right, bottom| RECT { left, top, right, bottom };
        let own = r(100, 100, 900, 700);
        assert!(inside(own, r(0, 0, 1920, 1080)) && inside(own, r(101, 100, 900, 699)));
        assert!(!inside(own, r(0, 0, 850, 1080)));
        assert!(!covered(HWND::default()));
    }
}
