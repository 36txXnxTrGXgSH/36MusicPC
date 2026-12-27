//! Playlists statiques et intelligentes, import et export M3U8.

use super::Library;
use super::smart::SmartRules;
use crate::{CoreError, Result};
use rusqlite::{Transaction, params};
use std::collections::HashMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct Playlist {
    pub id: i64,
    pub name: String,
    /// Présent pour une playlist intelligente.
    pub rules: Option<SmartRules>,
    pub count: usize,
}

fn put_items(tx: &Transaction<'_>, id: i64, tracks: &[i64]) -> Result<()> {
    tx.execute("DELETE FROM playlist_items WHERE playlist_id = ?1", [id])?;
    let mut q =
        tx.prepare("INSERT INTO playlist_items(playlist_id, position, track_id) VALUES (?1, ?2, ?3)")?;
    for (i, t) in tracks.iter().enumerate() {
        q.execute(params![id, i as i64, t])?;
    }
    Ok(())
}

impl Library {
    pub fn playlists(&self) -> Result<Vec<Playlist>> {
        let db = self.db.lock();
        let mut q = db.prepare(
            "SELECT p.id, p.name, p.rules,
                (SELECT COUNT(*) FROM playlist_items i JOIN tracks t ON t.id = i.track_id
                 WHERE i.playlist_id = p.id AND t.missing = 0)
             FROM playlists p ORDER BY p.name COLLATE NOCASE",
        )?;
        let rows = q.query_map([], |r| {
            Ok(Playlist {
                id: r.get(0)?,
                name: r.get(1)?,
                rules: r.get::<_, Option<String>>(2)?.and_then(|t| serde_json::from_str(&t).ok()),
                count: r.get::<_, i64>(3)? as usize,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn create_playlist(&self, name: &str, rules: Option<&SmartRules>) -> Result<i64> {
        let name = name.trim();
        if name.is_empty() {
            return Err(CoreError::Invalid("donnez un nom à la playlist".into()));
        }
        let rules = rules.map(serde_json::to_string).transpose()?;
        let db = self.db.lock();
        db.execute("INSERT INTO playlists(name, rules) VALUES (?1, ?2)", params![name, rules])?;
        Ok(db.last_insert_rowid())
    }

    pub fn update_rules(&self, id: i64, rules: &SmartRules) -> Result<()> {
        let text = serde_json::to_string(rules)?;
        self.db.lock().execute("UPDATE playlists SET rules = ?2 WHERE id = ?1", params![id, text])?;
        Ok(())
    }

    pub fn rename_playlist(&self, id: i64, name: &str) -> Result<()> {
        self.db.lock().execute("UPDATE playlists SET name = ?2 WHERE id = ?1", params![id, name.trim()])?;
        Ok(())
    }

    pub fn delete_playlist(&self, id: i64) -> Result<()> {
        self.db.lock().execute("DELETE FROM playlists WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Titres d'une playlist statique, dans l'ordre.
    pub fn playlist_tracks(&self, id: i64) -> Result<Vec<i64>> {
        let db = self.db.lock();
        let mut q = db.prepare(
            "SELECT i.track_id FROM playlist_items i JOIN tracks t ON t.id = i.track_id
             WHERE i.playlist_id = ?1 AND t.missing = 0 ORDER BY i.position",
        )?;
        let rows = q.query_map([id], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn set_playlist_tracks(&self, id: i64, tracks: &[i64]) -> Result<()> {
        tracks.iter().try_for_each(|id| Library::member(*id))?;
        let mut db = self.db.lock();
        let tx = db.transaction()?;
        put_items(&tx, id, tracks)?;
        tx.commit()?;
        Ok(())
    }

    pub fn add_to_playlist(&self, id: i64, tracks: &[i64]) -> Result<()> {
        let mut all = self.playlist_tracks(id)?;
        all.extend_from_slice(tracks);
        self.set_playlist_tracks(id, &all)
    }

    /// Écrit une playlist au format M3U8 (UTF-8, chemins complets).
    pub fn export_playlist(&self, tracks: &[i64], to: &Path) -> Result<()> {
        let s = self.snapshot();
        let mut out = String::from("#EXTM3U\r\n");
        // Un titre sur deux lignes ajouterait une adresse à la liste.
        let flat = |s: &str| s.replace(char::is_control, " ");
        for t in tracks.iter().filter_map(|id| s.get(*id)) {
            let _ = write!(
                out,
                "#EXTINF:{},{} - {}\r\n{}\r\n",
                t.duration.round() as i64,
                flat(&t.artist),
                flat(&t.title),
                t.path.display()
            );
        }
        std::fs::write(to, out)?;
        Ok(())
    }

    /// Importe un fichier M3U. Renvoie la playlist et le nombre d'entrées introuvables.
    pub fn import_playlist(&self, file: &Path) -> Result<(i64, usize)> {
        let entries = parse_m3u(file)?;
        let s = self.snapshot();
        let known: HashMap<String, i64> = s.tracks.iter().map(|t| (normalize(&t.path), t.id)).collect();
        // Une liste venue d'un autre appareil : on retrouve les titres par nom de fichier.
        let mut by_name: HashMap<String, i64> = HashMap::new();
        for t in &s.tracks {
            if let Some(n) = t.path.file_name() {
                by_name.insert(n.to_string_lossy().to_lowercase(), t.id);
            }
        }
        let (mut ids, mut lost) = (Vec::new(), 0);
        for e in &entries {
            let name = e.file_name().map(|n| n.to_string_lossy().to_lowercase());
            match known.get(&normalize(e)).or_else(|| by_name.get(&name?)) {
                Some(id) => ids.push(*id),
                None => lost += 1,
            }
        }
        let name = file.file_stem().map_or("Playlist".into(), |n| n.to_string_lossy());
        let source = file.to_string_lossy();
        let mtime = file_time(file);
        let mut db = self.db.lock();
        let tx = db.transaction()?;
        tx.execute(
            "INSERT INTO playlists(name, source, source_mtime) VALUES (?1, ?2, ?3)
             ON CONFLICT(source) DO UPDATE SET source_mtime = ?3",
            params![name, source, mtime],
        )?;
        let id = tx.query_row("SELECT id FROM playlists WHERE source = ?1", [&source], |r| r.get(0))?;
        put_items(&tx, id, &ids)?;
        tx.commit()?;
        Ok((id, lost))
    }
}

fn file_time(path: &Path) -> i64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs() as i64)
}

/// Appelé par l'analyse : ne réimporte que les fichiers M3U nouveaux ou modifiés.
pub(super) fn import_if_changed(lib: &Library, file: &Path) -> Result<()> {
    let key = format!("m3u:{}", file.display());
    let stamp = file_time(file).to_string();
    if lib.get_value(&key)?.as_deref() == Some(stamp.as_str()) {
        return Ok(());
    }
    lib.import_playlist(file)?;
    lib.set_value(&key, &stamp)
}

/// Forme comparable d'un chemin Windows : sans casse, sans `..`.
fn normalize(path: &Path) -> String {
    let mut parts: Vec<String> = Vec::new();
    for c in path.components() {
        match c {
            std::path::Component::ParentDir => {
                parts.pop();
            }
            std::path::Component::CurDir => {}
            c => parts.push(c.as_os_str().to_string_lossy().to_lowercase()),
        }
    }
    parts.join("\\")
}

fn parse_m3u(file: &Path) -> Result<Vec<PathBuf>> {
    let bytes = std::fs::read(file)?;
    // Les vieux M3U sont en Latin-1, les M3U8 en UTF-8.
    let text =
        String::from_utf8(bytes).unwrap_or_else(|e| e.into_bytes().iter().map(|b| char::from(*b)).collect());
    let base = file.parent().unwrap_or(Path::new("."));
    Ok(text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.contains("://"))
        .map(|l| base.join(l.replace('/', "\\")))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::super::tests::{id_of, sample};

    #[test]
    fn create_reorder_export_import() {
        let (dir, lib, music) = sample();
        let (a, b, c) = (id_of(&lib, "Aube"), id_of(&lib, "Brume"), id_of(&lib, "Cendres"));
        let id = lib.create_playlist("Soir", None).unwrap();
        lib.add_to_playlist(id, &[a, b]).unwrap();
        lib.add_to_playlist(id, &[c, a]).unwrap();
        assert_eq!(lib.playlist_tracks(id).unwrap(), [a, b, c, a]);
        lib.set_playlist_tracks(id, &[c, a]).unwrap();
        assert_eq!(lib.playlists().unwrap()[0].count, 2);

        let out = dir.path().join("Export.m3u8");
        lib.export_playlist(&[c, a], &out).unwrap();
        let (got, lost) = lib.import_playlist(&out).unwrap();
        assert_eq!((lib.playlist_tracks(got).unwrap(), lost), (vec![c, a], 0));

        let rel = music.join("Relatif.m3u");
        std::fs::write(&rel, "#EXTM3U\r\n./0.wav\r\n..\\musique\\1.wav\r\nabsent.mp3\r\n").unwrap();
        let (got, lost) = lib.import_playlist(&rel).unwrap();
        assert_eq!((lib.playlist_tracks(got).unwrap(), lost), (vec![a, b], 1));
        // Réimporter met à jour au lieu de dupliquer.
        assert_eq!(lib.import_playlist(&rel).unwrap().0, got);
        lib.delete_playlist(id).unwrap();
        assert_eq!(lib.playlists().unwrap().len(), 2);
        assert!(lib.create_playlist("  ", None).is_err());
    }
}
