//! Ouverture des fichiers audio par 36MusicPC. Windows 11 réserve le choix final à l'utilisateur :
//! on déclare l'application, puis on ouvre la page des réglages où il confirme.

use std::ffi::c_void;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegDeleteTreeW, RegGetValueW,
    RegSetKeyValueW,
};
use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
use windows::core::HSTRING;

const CLASS: &str = "36MusicPC.Audio";
const CAPABILITIES: &str = r"Software\36MusicPC\Capabilities";

/// Formats proposés. Sans `mp4`, `asf` ni `mka`, qui sont surtout des vidéos.
pub const EXTENSIONS: [&str; 23] = [
    "mp3", "flac", "m4a", "m4b", "aac", "alac", "wav", "wave", "aif", "aiff", "aifc", "ogg", "oga", "opus",
    "wma", "ape", "dsf", "dff", "mid", "midi", "caf", "mp2", "mp1",
];

/// Valeurs à écrire sous HKEY_CURRENT_USER : clé, nom, contenu.
fn entries(exe: &str) -> Vec<(String, String, String)> {
    let e = |k: &str, n: &str, v: &str| (k.to_string(), n.to_string(), v.to_string());
    let class = format!(r"Software\Classes\{CLASS}");
    let mut out = vec![
        e(&class, "", "Fichier audio"),
        e(&format!(r"{class}\DefaultIcon"), "", &format!("\"{exe}\",0")),
        e(&format!(r"{class}\shell\open\command"), "", &format!("\"{exe}\" \"%1\"")),
        e(CAPABILITIES, "ApplicationName", "36MusicPC"),
        e(CAPABILITIES, "ApplicationDescription", "Lecteur et gestionnaire de musique"),
        e(CAPABILITIES, "ApplicationIcon", &format!("\"{exe}\",0")),
        e(r"Software\RegisteredApplications", "36MusicPC", CAPABILITIES),
    ];
    for x in EXTENSIONS {
        out.push(e(&format!(r"{CAPABILITIES}\FileAssociations"), &format!(".{x}"), CLASS));
        out.push(e(&format!(r"Software\Classes\.{x}\OpenWithProgids"), CLASS, ""));
    }
    out
}

fn write(key: &str, name: &str, value: &str) -> std::io::Result<()> {
    let data: Vec<u16> = value.encode_utf16().chain([0]).collect();
    // SAFETY : `data` vit pendant l'appel et sa taille est donnée en octets.
    let r = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            &HSTRING::from(name),
            REG_SZ.0,
            Some(data.as_ptr().cast::<c_void>()),
            (data.len() * 2) as u32,
        )
    };
    if r == ERROR_SUCCESS { Ok(()) } else { Err(std::io::Error::from_raw_os_error(r.0 as i32)) }
}

fn read(key: &str, name: &str) -> Option<String> {
    text(HKEY_CURRENT_USER, key, name)
}

/// Texte du registre.
pub fn text(root: HKEY, key: &str, name: &str) -> Option<String> {
    let mut data = [0u16; 512];
    let mut size = (data.len() * 2) as u32;
    // SAFETY : le tampon et sa taille en octets correspondent.
    let r = unsafe {
        RegGetValueW(
            root,
            &HSTRING::from(key),
            &HSTRING::from(name),
            RRF_RT_REG_SZ,
            None,
            Some(data.as_mut_ptr().cast::<c_void>()),
            Some(&mut size),
        )
    };
    (r == ERROR_SUCCESS).then(|| {
        let n = data.iter().position(|c| *c == 0).unwrap_or(data.len());
        String::from_utf16_lossy(&data[..n])
    })
}

fn refresh() {
    // SAFETY : simple signal à l'Explorateur, sans pointeur.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

/// Déclare 36MusicPC comme lecteur audio pour ce compte Windows.
pub fn register() -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
    for (k, n, v) in entries(&exe.to_string_lossy()) {
        write(&k, &n, &v)?;
    }
    refresh();
    Ok(())
}

/// Retire la déclaration. Windows redemandera quel lecteur utiliser.
pub fn unregister() {
    // SAFETY : clés créées par `register`, sous le compte de l'utilisateur.
    unsafe {
        let _ = RegDeleteKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(r"Software\RegisteredApplications"),
            &HSTRING::from("36MusicPC"),
        );
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(CAPABILITIES));
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(format!(r"Software\Classes\{CLASS}")));
        for x in EXTENSIONS {
            let key = HSTRING::from(format!(r"Software\Classes\.{x}\OpenWithProgids"));
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &key, &HSTRING::from(CLASS));
        }
    }
    refresh();
}

pub fn is_registered() -> bool {
    read(r"Software\RegisteredApplications", "36MusicPC").is_some()
}

/// Nombre de formats que l'utilisateur a confiés à 36MusicPC.
pub fn chosen() -> usize {
    let explorer = r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts";
    EXTENSIONS
        .iter()
        .filter(|x| read(&format!(r"{explorer}\.{x}\UserChoice"), "ProgId").is_some_and(|p| p == CLASS))
        .count()
}

/// Ouvre la page de Windows consacrée à 36MusicPC.
pub fn open_settings() -> std::io::Result<()> {
    std::process::Command::new(m36_core::paths::explorer())
        .arg("ms-settings:defaultapps?registeredAppUser=36MusicPC")
        .spawn()
        .map(|_| ())
}

/// Permet à la fenêtre déjà ouverte de passer devant.
pub fn yield_foreground() {
    // SAFETY : aucun pointeur ; un refus de Windows est sans conséquence.
    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_format_is_declared_and_readable() {
        let list = entries(r"C:\Mes applis\36musicpc.exe");
        assert!(list.iter().any(|e| e.2 == "\"C:\\Mes applis\\36musicpc.exe\" \"%1\""));
        for x in EXTENSIONS {
            assert!(m36_core::audio::decode::EXTENSIONS.contains(&x), "{x}");
            assert!(list.iter().any(|e| e.1 == format!(".{x}") && e.2 == CLASS), "{x}");
        }
        assert!(!EXTENSIONS.contains(&"mp4"));
    }
}
