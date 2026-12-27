//! Une DLL posée à côté d'un morceau ne doit jamais être chargée. Seul dans son programme d'essai :
//! le dossier courant vaut pour tout le processus.

use windows::Win32::System::LibraryLoader::LoadLibraryW;
use windows::core::w;

#[test]
fn a_dll_beside_the_music_is_ignored() {
    let d = tempfile::tempdir().unwrap();
    let system = std::env::var("SystemRoot").unwrap();
    let copy = |name: &str| {
        std::fs::copy(format!(r"{system}\System32\version.dll"), d.path().join(name)).unwrap();
    };
    copy("m36-piege-1.dll");
    copy("m36-piege-2.dll");
    let before = std::env::current_dir().unwrap();
    std::env::set_current_dir(d.path()).unwrap();
    // SAFETY : copies d'une bibliothèque de Windows sans effet au chargement.
    let open = unsafe { LoadLibraryW(w!("m36-piege-1.dll")) };
    m36_core::paths::ignore_nearby_dlls();
    // SAFETY : idem.
    let shut = unsafe { LoadLibraryW(w!("m36-piege-2.dll")) };
    std::env::set_current_dir(before).unwrap();
    assert!(open.is_ok(), "le piège doit fonctionner sans la protection");
    assert!(shut.is_err());
    if let Ok(h) = open {
        // SAFETY : bibliothèque chargée plus haut, plus utilisée.
        let _ = unsafe { windows::Win32::Foundation::FreeLibrary(h) };
    }
}
