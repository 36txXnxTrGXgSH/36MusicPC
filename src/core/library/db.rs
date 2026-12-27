//! Schéma SQLite et lecture des tables. Le schéma est un contrat public : voir ARCHITECTURE.md.

use super::Track;
use crate::audio::analysis::Features;
use crate::{CoreError, Result};
use m36_analyse::TrackMap;
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// Une entrée par version ; on n'en modifie jamais une déjà publiée, on en ajoute.
const MIGRATIONS: &[&str] = &[
    "
CREATE TABLE folders(id INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE);
CREATE TABLE tracks(
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  path TEXT NOT NULL UNIQUE,
  mtime INTEGER NOT NULL, size INTEGER NOT NULL,
  title TEXT NOT NULL, artist TEXT NOT NULL, album_artist TEXT NOT NULL,
  album TEXT NOT NULL, genre TEXT NOT NULL,
  year INTEGER, track_no INTEGER, disc_no INTEGER,
  duration REAL NOT NULL, codec TEXT NOT NULL, sample_rate INTEGER NOT NULL,
  bits INTEGER, bitrate INTEGER, lossless INTEGER NOT NULL,
  cover TEXT, gain_track REAL, gain_album REAL, peak REAL,
  added_at INTEGER NOT NULL, missing INTEGER NOT NULL DEFAULT 0);
CREATE TABLE stats(
  track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
  plays INTEGER NOT NULL DEFAULT 0, skips INTEGER NOT NULL DEFAULT 0,
  last_played INTEGER, favorite INTEGER NOT NULL DEFAULT 0, rating INTEGER NOT NULL DEFAULT 0);
CREATE TABLE history(
  id INTEGER PRIMARY KEY, track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
  at INTEGER NOT NULL, seconds REAL NOT NULL);
CREATE TABLE features(
  track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE, data TEXT NOT NULL);
CREATE TABLE playlists(
  id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, rules TEXT, source TEXT UNIQUE,
  source_mtime INTEGER);
CREATE TABLE playlist_items(
  playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
  position INTEGER NOT NULL, track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
  PRIMARY KEY(playlist_id, position));
CREATE TABLE kv(key TEXT PRIMARY KEY, value TEXT NOT NULL);
",
    "
CREATE TABLE maps(
  track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE, data BLOB NOT NULL);
",
];

pub fn open(path: &Path) -> Result<Connection> {
    let mut conn = Connection::open(path)?;
    conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA foreign_keys = ON;")?;
    let version: usize = conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? as usize;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(version) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.execute_batch(&format!("PRAGMA user_version = {}", i + 1))?;
        tx.commit()?;
    }
    Ok(conn)
}

pub fn load_tracks(db: &Connection) -> Result<Vec<Arc<Track>>> {
    let mut q = db.prepare(
        "SELECT t.id, t.path, t.title, t.artist, t.album_artist, t.album, t.genre, t.year,
                t.track_no, t.disc_no, t.duration, t.codec, t.sample_rate, t.bits, t.bitrate,
                t.lossless, t.size, t.cover, t.gain_track, t.gain_album, t.peak, t.added_at,
                COALESCE(s.plays, 0), COALESCE(s.skips, 0), s.last_played,
                COALESCE(s.favorite, 0), COALESCE(s.rating, 0)
         FROM tracks t LEFT JOIN stats s ON s.track_id = t.id WHERE t.missing = 0 ORDER BY t.id",
    )?;
    let rows = q.query_map([], |r| {
        Ok(Arc::new(Track {
            id: r.get(0)?,
            path: r.get::<_, String>(1)?.into(),
            title: r.get(2)?,
            artist: r.get(3)?,
            album_artist: r.get(4)?,
            album: r.get(5)?,
            genre: r.get(6)?,
            year: r.get(7)?,
            track_no: r.get(8)?,
            disc_no: r.get(9)?,
            duration: r.get(10)?,
            codec: r.get(11)?,
            sample_rate: r.get(12)?,
            bits: r.get(13)?,
            bitrate: r.get(14)?,
            lossless: r.get(15)?,
            size: r.get::<_, i64>(16)? as u64,
            cover: r.get(17)?,
            gain_track: r.get(18)?,
            gain_album: r.get(19)?,
            peak: r.get(20)?,
            added_at: r.get(21)?,
            plays: r.get(22)?,
            skips: r.get(23)?,
            last_played: r.get(24)?,
            favorite: r.get(25)?,
            rating: r.get(26)?,
        }))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn load_features(db: &Connection) -> Result<HashMap<i64, Arc<Features>>> {
    let mut q = db.prepare("SELECT track_id, data FROM features")?;
    let rows = q.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
    let mut out = HashMap::new();
    for row in rows {
        let (id, data) = row?;
        if let Ok(f) = serde_json::from_str(&data) {
            out.insert(id, Arc::new(f));
        }
    }
    Ok(out)
}

pub fn save_features(db: &Connection, id: i64, f: &Features) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO features(track_id, data) VALUES (?1, ?2)",
        params![id, serde_json::to_string(f)?],
    )?;
    Ok(())
}

/// Carte d'un morceau, si elle existe et vient de la version actuelle du calcul.
pub fn load_map(db: &Connection, id: i64) -> Result<Option<TrackMap>> {
    let data: Option<Vec<u8>> =
        db.query_row("SELECT data FROM maps WHERE track_id = ?1", [id], |r| r.get(0)).optional()?;
    // La version est écrite en premier : une carte d'un autre âge n'est pas décodée.
    Ok(data
        .filter(|d| d.first() == Some(&m36_analyse::map::VERSION))
        .and_then(|d| postcard::from_bytes(&d).ok()))
}

pub fn save_map(db: &Connection, id: i64, m: &TrackMap) -> Result<()> {
    let data = postcard::to_stdvec(m).map_err(|e| CoreError::Invalid(e.to_string()))?;
    db.execute("INSERT OR REPLACE INTO maps(track_id, data) VALUES (?1, ?2)", params![id, data])?;
    Ok(())
}
