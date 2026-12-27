//! Renommage et réorganisation : toujours un aperçu d'abord, jamais d'écrasement, annulable.

use super::{Library, Track};
use crate::{CoreError, Result};
use rusqlite::params;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use windows::Win32::Storage::FileSystem::{MOVE_FILE_FLAGS, MoveFileExW};
use windows::core::HSTRING;

/// Un déplacement prévu.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Move {
    pub id: i64,
    pub from: PathBuf,
    pub to: PathBuf,
    /// Raison pour laquelle ce fichier sera laissé en place.
    pub blocked: Option<String>,
}

/// Rend un texte utilisable comme nom de fichier Windows.
pub fn sanitize(name: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c })
        .take(120)
        .collect();
    s.truncate(s.trim_end_matches(['.', ' ']).len());
    let s = s.trim_start().to_string();
    let stem = s.split('.').next().unwrap_or_default().to_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.ends_with(|c: char| c.is_ascii_digit()));
    if s.is_empty() || reserved { format!("_{s}") } else { s }
}

fn fill(mask: &str, t: &Track) -> String {
    let or = |s: &str, d: &str| if s.trim().is_empty() { d.to_string() } else { s.to_string() };
    let track = match (t.disc_no.filter(|d| *d > 1), t.track_no) {
        (Some(d), Some(n)) => format!("{d}-{n:02}"),
        (_, Some(n)) => format!("{n:02}"),
        _ => String::new(),
    };
    let out = mask
        .replace("{piste}", &track)
        .replace("{titre}", &sanitize(&or(&t.title, "Sans titre")))
        .replace("{artiste}", &sanitize(&or(t.album_owner(), "Artiste inconnu")))
        .replace("{album}", &sanitize(&or(&t.album, "Album inconnu")))
        .replace("{annee}", &t.year.map(|y| y.to_string()).unwrap_or_default())
        .replace("{genre}", &sanitize(&or(&t.genre, "Sans genre")));
    out.trim_matches([' ', '-', '_']).to_string()
}

/// Prépare les déplacements. `root` vaut `None` pour un simple renommage sur place.
pub fn plan(tracks: &[Arc<Track>], mask: &str, root: Option<&Path>) -> Result<Vec<Move>> {
    if !mask.contains("{titre}") {
        return Err(CoreError::Invalid("le modèle doit contenir {titre}".into()));
    }
    let mut taken = std::collections::HashSet::new();
    Ok(tracks
        .iter()
        .filter_map(|t| {
            let ext = t.path.extension()?.to_string_lossy().to_string();
            let base = root.or(t.path.parent())?;
            let filled = fill(mask, t);
            let parts: Vec<String> = match root {
                Some(_) => filled.split(['/', '\\']).map(sanitize).collect(),
                None => vec![sanitize(&filled.replace(['/', '\\'], "_"))],
            };
            let mut to = base.to_path_buf();
            to.extend(&parts);
            let to = PathBuf::from(format!("{}.{ext}", to.display()));
            if to == t.path {
                return None;
            }
            let key = to.to_string_lossy().to_lowercase();
            let blocked = if !taken.insert(key) {
                Some("deux titres auraient le même nom".into())
            } else if to.exists() && std::fs::canonicalize(&to).ok() != std::fs::canonicalize(&t.path).ok() {
                // Un simple changement de casse désigne le même fichier : ce n'est pas une collision.
                Some("un fichier porte déjà ce nom".into())
            } else if to.as_os_str().len() > 250 {
                Some("chemin trop long".into())
            } else {
                None
            };
            Some(Move { id: t.id, from: t.path.clone(), to, blocked })
        })
        .collect())
}

/// Renomme sans jamais remplacer : c'est Windows qui refuse si le nom est pris, à l'instant même.
/// Changer seulement la casse reste possible.
fn rename_only(from: &Path, to: &Path) -> std::io::Result<()> {
    let (from, to) = (HSTRING::from(from.as_os_str()), HSTRING::from(to.as_os_str()));
    // SAFETY : deux chaînes terminées par un zéro, vivantes pendant l'appel.
    unsafe { MoveFileExW(&from, &to, MOVE_FILE_FLAGS(0)) }.map_err(|_| std::io::Error::last_os_error())
}

/// Exécute les déplacements non bloqués. Renvoie le nombre de réussites et les échecs.
pub fn apply(lib: &Library, moves: &[Move]) -> Result<(usize, Vec<(PathBuf, String)>)> {
    let (mut done, mut failed) = (Vec::new(), Vec::new());
    for m in moves.iter().filter(|m| m.blocked.is_none()) {
        let result =
            m.to.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| rename_only(&m.from, &m.to));
        match result {
            Ok(()) => {
                // Les paroles suivent leur titre.
                let side = m.from.with_extension("lrc");
                let target = m.to.with_extension("lrc");
                if side.is_file() {
                    let _ = rename_only(&side, &target);
                }
                done.push(m.clone());
            }
            Err(e) => failed.push((m.from.clone(), e.to_string())),
        }
    }
    {
        let mut db = lib.db.lock();
        let tx = db.transaction()?;
        for m in &done {
            tx.execute("UPDATE tracks SET path = ?2 WHERE id = ?1", params![m.id, m.to.to_string_lossy()])?;
        }
        tx.commit()?;
    }
    if !done.is_empty() {
        std::fs::write(lib.paths.undo(), serde_json::to_vec_pretty(&done)?)?;
    }
    lib.reload()?;
    Ok((done.len(), failed))
}

/// Défait le dernier renommage ou la dernière réorganisation.
pub fn undo(lib: &Library) -> Result<usize> {
    let file = lib.paths.undo();
    let moves: Vec<Move> = serde_json::from_slice(&std::fs::read(&file)?)?;
    let back: Vec<Move> =
        moves.into_iter().map(|m| Move { id: m.id, from: m.to, to: m.from, blocked: None }).collect();
    let (n, _) = apply(lib, &back)?;
    let _ = std::fs::remove_file(file);
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{id_of, sample};
    use super::*;

    #[test]
    fn plan_apply_and_undo() {
        let (_d, lib, music) = sample();
        std::fs::write(music.join("0.lrc"), "[00:00.00]La").unwrap();
        let id = id_of(&lib, "Aube");
        let tracks = lib.snapshot().tracks.clone();
        let moves = plan(&tracks, "{artiste}/{album}/{piste} - {titre}", Some(&music)).unwrap();
        assert_eq!(moves.len(), 4);
        let (n, failed) = apply(&lib, &moves).unwrap();
        assert_eq!((n, failed.len()), (4, 0));
        let target = music.join("Nora Vale").join("Atlas").join("01 - Aube.wav");
        assert_eq!(lib.snapshot().get(id).unwrap().path, target);
        assert!(target.with_extension("lrc").exists());
        // Déjà rangé : plus rien à faire.
        let tracks = lib.snapshot().tracks.clone();
        assert!(plan(&tracks, "{artiste}/{album}/{piste} - {titre}", Some(&music)).unwrap().is_empty());
        assert_eq!(undo(&lib).unwrap(), 4);
        assert!(music.join("0.wav").exists());
    }

    #[test]
    fn collisions_are_blocked() {
        let (_d, lib, music) = sample();
        let tracks = lib.snapshot().tracks.clone();
        std::fs::write(music.join("Aube.wav"), b"autre").unwrap();
        let moves = plan(&tracks, "{titre}", None).unwrap();
        assert_eq!(moves.iter().filter(|m| m.blocked.is_some()).count(), 1);
        apply(&lib, &moves).unwrap();
        assert_eq!(std::fs::read(music.join("Aube.wav")).unwrap(), b"autre");
        assert!(plan(&tracks, "{piste}", None).is_err());
    }

    #[test]
    fn a_rename_never_replaces() {
        let d = tempfile::tempdir().unwrap();
        // Le signe kelvin devient « k » en minuscule pour Rust, pas pour Windows.
        let (kelvin, k) = (d.path().join("\u{212a}.wav"), d.path().join("K.wav"));
        std::fs::write(&kelvin, b"un").unwrap();
        std::fs::write(&k, b"deux").unwrap();
        assert!(rename_only(&kelvin, &k).is_err());
        assert_eq!(
            (std::fs::read(&kelvin).unwrap(), std::fs::read(&k).unwrap()),
            (b"un".into(), b"deux".into())
        );
        rename_only(&k, &d.path().join("k.wav")).unwrap();
        let names: Vec<_> = std::fs::read_dir(d.path()).unwrap().flatten().map(|e| e.file_name()).collect();
        assert!(names.contains(&"k.wav".into()));
    }

    #[test]
    fn names_are_safe_for_windows() {
        assert_eq!(sanitize("AC/DC: Live?"), "AC_DC_ Live_");
        assert_eq!(sanitize("con"), "_con");
        assert_eq!(sanitize("fin..."), "fin");
        assert_eq!(sanitize("../.."), ".._");
    }
}
