//! Fichiers à ouvrir confiés par un second lancement : un seul 36MusicPC reste ouvert.
//! Un petit fichier par envoi, dans le dossier des données : ni port ni service.

use crate::Result;
use crate::paths::AppPaths;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Au-delà, l'envoi date d'un lancement interrompu : il ne doit pas surprendre l'utilisateur.
const FRESH: Duration = Duration::from_secs(60);

pub fn send(paths: &AppPaths, files: &[PathBuf]) -> Result<()> {
    let dir = paths.inbox();
    std::fs::create_dir_all(&dir)?;
    let at = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let name = dir.join(format!("{at}-{}", std::process::id()));
    let list: Vec<PathBuf> =
        files.iter().map(|f| std::path::absolute(f).unwrap_or_else(|_| f.clone())).collect();
    std::fs::write(&name, serde_json::to_vec(&list)?)?;
    // Renommé une fois complet : jamais lu à moitié.
    std::fs::rename(&name, name.with_extension("json"))?;
    Ok(())
}

/// Envois en attente, dans l'ordre. `None` si personne n'a rien demandé.
pub fn take(paths: &AppPaths) -> Option<Vec<PathBuf>> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(paths.inbox())
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    if found.is_empty() {
        return None;
    }
    found.sort();
    let fresh = |p: &Path| {
        let age = p.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        age.is_none_or(|a| a < FRESH)
    };
    let mut out = Vec::new();
    for p in found {
        if fresh(&p)
            && let Ok(data) = std::fs::read(&p)
        {
            out.extend(serde_json::from_slice::<Vec<PathBuf>>(&data).unwrap_or_default());
        }
        let _ = std::fs::remove_file(&p);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sent_files_arrive_once_and_in_order() {
        let d = tempfile::tempdir().unwrap();
        let paths = AppPaths::at(d.path()).unwrap();
        assert_eq!(take(&paths), None);
        let (a, b) = (d.path().join("é 1.mp3"), d.path().join("2.mp3"));
        send(&paths, std::slice::from_ref(&a)).unwrap();
        std::thread::sleep(Duration::from_millis(2));
        send(&paths, std::slice::from_ref(&b)).unwrap();
        assert_eq!(take(&paths), Some(vec![a, b]));
        assert_eq!(take(&paths), None);
    }
}
