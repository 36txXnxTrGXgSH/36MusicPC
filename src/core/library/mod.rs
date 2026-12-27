//! Bibliothèque musicale : base SQLite, copie en mémoire pour l'interface, analyse, playlists.

pub mod analyzer;
pub mod artist;
pub mod asf;
pub mod carte;
mod db;
pub mod duplicates;
pub mod lyrics;
pub mod organize;
pub mod playlists;
pub mod scan;
pub mod search;
pub mod smart;
pub mod tags;
pub mod watch;

use crate::audio::analysis::Features;
use crate::paths::AppPaths;
use crate::{CoreError, Result};
use parking_lot::{Mutex, RwLock};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Un titre de la bibliothèque. L'identifiant ne change jamais, même si le fichier est déplacé.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub id: i64,
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album_artist: String,
    pub album: String,
    pub genre: String,
    pub year: Option<i32>,
    pub track_no: Option<u32>,
    pub disc_no: Option<u32>,
    pub duration: f64,
    pub codec: String,
    pub sample_rate: u32,
    pub bits: Option<u32>,
    pub bitrate: Option<u32>,
    pub lossless: bool,
    pub size: u64,
    /// Nom de fichier de la pochette dans le dossier `pochettes`.
    pub cover: Option<String>,
    pub gain_track: Option<f32>,
    pub gain_album: Option<f32>,
    pub peak: Option<f32>,
    pub added_at: i64,
    pub plays: u32,
    pub skips: u32,
    pub last_played: Option<i64>,
    pub favorite: bool,
    /// 0 = pas de note, 1 à 5 étoiles.
    pub rating: u8,
}

impl Track {
    /// Artiste de l'album, ou à défaut celui du titre.
    pub fn album_owner(&self) -> &str {
        if self.album_artist.is_empty() { &self.artist } else { &self.album_artist }
    }

    /// Ce titre suit-il directement `previous` sur le même album ?
    pub fn follows(&self, previous: &Track) -> bool {
        if self.album.is_empty()
            || self.album != previous.album
            || self.album_owner() != previous.album_owner()
        {
            return false;
        }
        let (d0, d1) = (previous.disc_no.unwrap_or(1), self.disc_no.unwrap_or(1));
        match (previous.track_no, self.track_no) {
            (Some(a), Some(b)) => (d0 == d1 && b == a + 1) || (d1 == d0 + 1 && b == 1),
            _ => false,
        }
    }
}

/// Photo en mémoire de la bibliothèque, partagée sans copie.
#[derive(Debug, Default)]
pub struct Snapshot {
    pub tracks: Vec<Arc<Track>>,
    pub by_id: HashMap<i64, usize>,
    pub features: HashMap<i64, Arc<Features>>,
    /// Fichiers ouverts sans être dans la bibliothèque ; identifiants négatifs, oubliés à la fermeture.
    pub guests: Arc<HashMap<i64, Arc<Track>>>,
    pub version: u64,
}

impl Snapshot {
    pub fn get(&self, id: i64) -> Option<&Arc<Track>> {
        if id < 0 {
            return self.guests.get(&id);
        }
        self.by_id.get(&id).and_then(|i| self.tracks.get(*i))
    }
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

pub struct Library {
    db: Mutex<Connection>,
    snapshot: RwLock<Arc<Snapshot>>,
    guests: RwLock<Arc<HashMap<i64, Arc<Track>>>>,
    version: AtomicU64,
    pub paths: AppPaths,
}

impl Library {
    pub fn open(paths: AppPaths) -> Result<Self> {
        let conn = db::open(&paths.database())?;
        let lib = Self {
            db: Mutex::new(conn),
            snapshot: RwLock::default(),
            guests: RwLock::default(),
            version: AtomicU64::new(0),
            paths,
        };
        lib.reload()?;
        Ok(lib)
    }

    pub fn snapshot(&self) -> Arc<Snapshot> {
        self.snapshot.read().clone()
    }

    fn publish(&self, mut s: Snapshot) {
        s.guests = self.guests.read().clone();
        s.version = self.version.fetch_add(1, Ordering::Relaxed) + 1;
        *self.snapshot.write() = Arc::new(s);
    }

    /// Relit toute la base.
    pub fn reload(&self) -> Result<()> {
        let (tracks, features) = {
            let db = self.db.lock();
            (db::load_tracks(&db)?, db::load_features(&db)?)
        };
        let by_id = tracks.iter().enumerate().map(|(i, t)| (t.id, i)).collect();
        self.publish(Snapshot { tracks, by_id, features, ..Default::default() });
        Ok(())
    }

    /// Modifie un titre dans la copie en mémoire, sans relire la base.
    fn patch(&self, id: i64, change: impl FnOnce(&mut Track)) {
        let s = self.snapshot();
        let Some(&i) = s.by_id.get(&id) else { return };
        let mut tracks = s.tracks.clone();
        change(Arc::make_mut(&mut tracks[i]));
        self.publish(Snapshot {
            tracks,
            by_id: s.by_id.clone(),
            features: s.features.clone(),
            ..Default::default()
        });
    }

    // ----- Dossiers -----

    pub fn folders(&self) -> Result<Vec<PathBuf>> {
        let db = self.db.lock();
        let mut q = db.prepare("SELECT path FROM folders ORDER BY path")?;
        let rows = q.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?.into_iter().map(PathBuf::from).collect())
    }

    pub fn add_folder(&self, path: &Path) -> Result<()> {
        if !path.is_dir() {
            return Err(CoreError::NotFound(path.into()));
        }
        self.db
            .lock()
            .execute("INSERT OR IGNORE INTO folders(path) VALUES (?1)", [path.to_string_lossy()])?;
        Ok(())
    }

    /// Oublie un dossier et masque ses titres ; les fichiers ne sont pas touchés.
    pub fn remove_folder(&self, path: &Path) -> Result<()> {
        {
            let mut db = self.db.lock();
            let tx = db.transaction()?;
            tx.execute("DELETE FROM folders WHERE path = ?1", [path.to_string_lossy()])?;
            let mut rest: Vec<PathBuf> = Vec::new();
            {
                let mut q = tx.prepare("SELECT path FROM folders")?;
                for r in q.query_map([], |r| r.get::<_, String>(0))? {
                    rest.push(r?.into());
                }
                let mut q = tx.prepare("SELECT id, path FROM tracks WHERE missing = 0")?;
                let rows = q.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
                for row in rows {
                    let (id, p) = row?;
                    let p = Path::new(&p);
                    if p.starts_with(path) && !rest.iter().any(|f| p.starts_with(f)) {
                        tx.execute("UPDATE tracks SET missing = 1 WHERE id = ?1", [id])?;
                    }
                }
            }
            tx.commit()?;
        }
        self.reload()
    }

    /// Prépare des fichiers à la lecture, dans l'ordre donné. Ceux de la bibliothèque gardent leur
    /// identité ; les autres sont lisibles jusqu'à la fermeture, sans y être ajoutés.
    pub fn open_files(&self, files: &[PathBuf]) -> (Vec<i64>, Vec<(PathBuf, String)>) {
        let key = |p: &Path| p.to_string_lossy().to_lowercase().replace('/', "\\");
        let s = self.snapshot();
        let mut known: HashMap<String, i64> = s.tracks.iter().map(|t| (key(&t.path), t.id)).collect();
        let mut guests = HashMap::clone(&self.guests.read());
        known.extend(guests.values().map(|t| (key(&t.path), t.id)));
        let (mut ids, mut failed) = (Vec::new(), Vec::new());
        for path in files {
            if let Some(id) = known.get(&key(path)) {
                ids.push(*id);
                continue;
            }
            match tags::read(path) {
                Ok(t) => {
                    let id = -(guests.len() as i64) - 1;
                    let cover = scan::cover_of(&t, path, &self.paths.covers());
                    let track = Track {
                        id,
                        path: path.clone(),
                        title: t.title,
                        artist: t.artist,
                        album_artist: t.album_artist,
                        album: t.album,
                        genre: t.genre,
                        year: t.year,
                        track_no: t.track_no,
                        disc_no: t.disc_no,
                        duration: t.duration,
                        codec: t.codec,
                        sample_rate: t.sample_rate,
                        bits: t.bits,
                        bitrate: t.bitrate,
                        lossless: t.lossless,
                        cover,
                        gain_track: t.gain_track,
                        gain_album: t.gain_album,
                        peak: t.peak,
                        ..Default::default()
                    };
                    known.insert(key(path), id);
                    guests.insert(id, Arc::new(track));
                    ids.push(id);
                }
                Err(e) => failed.push((path.clone(), e.to_string())),
            }
        }
        *self.guests.write() = Arc::new(guests);
        let s = self.snapshot();
        self.publish(Snapshot {
            tracks: s.tracks.clone(),
            by_id: s.by_id.clone(),
            features: s.features.clone(),
            ..Default::default()
        });
        (ids, failed)
    }

    /// Refuse ce qui demande d'être dans la bibliothèque.
    fn member(id: i64) -> Result<()> {
        if id < 0 {
            return Err(CoreError::Invalid(
                "ce fichier n'est pas dans la bibliothèque : ajoutez d'abord son dossier".into(),
            ));
        }
        Ok(())
    }

    // ----- Écoute -----

    pub fn set_favorite(&self, id: i64, on: bool) -> Result<()> {
        Self::member(id)?;
        self.db.lock().execute(
            "INSERT INTO stats(track_id, favorite) VALUES (?1, ?2)
             ON CONFLICT(track_id) DO UPDATE SET favorite = ?2",
            params![id, on],
        )?;
        self.patch(id, |t| t.favorite = on);
        Ok(())
    }

    pub fn set_rating(&self, id: i64, stars: u8) -> Result<()> {
        Self::member(id)?;
        let stars = stars.min(5);
        self.db.lock().execute(
            "INSERT INTO stats(track_id, rating) VALUES (?1, ?2)
             ON CONFLICT(track_id) DO UPDATE SET rating = ?2",
            params![id, stars],
        )?;
        self.patch(id, |t| t.rating = stars);
        Ok(())
    }

    /// Enregistre une écoute : comptée si le titre a été vraiment écouté, sinon « passé ».
    pub fn record_listen(&self, id: i64, seconds: f64, counted: bool) -> Result<()> {
        if id < 0 {
            return Ok(());
        }
        let at = now();
        {
            let db = self.db.lock();
            if counted {
                db.execute(
                    "INSERT INTO history(track_id, at, seconds) VALUES (?1, ?2, ?3)",
                    params![id, at, seconds],
                )?;
                db.execute(
                    "INSERT INTO stats(track_id, plays, last_played) VALUES (?1, 1, ?2)
                     ON CONFLICT(track_id) DO UPDATE SET plays = plays + 1, last_played = ?2",
                    params![id, at],
                )?;
            } else {
                db.execute(
                    "INSERT INTO stats(track_id, skips) VALUES (?1, 1)
                     ON CONFLICT(track_id) DO UPDATE SET skips = skips + 1",
                    [id],
                )?;
            }
        }
        self.patch(id, |t| {
            if counted {
                t.plays += 1;
                t.last_played = Some(at);
            } else {
                t.skips += 1;
            }
        });
        Ok(())
    }

    /// Dernières écoutes, la plus récente d'abord : (titre, date).
    pub fn history(&self, limit: usize) -> Result<Vec<(i64, i64)>> {
        let db = self.db.lock();
        let mut q = db.prepare(
            "SELECT h.track_id, h.at FROM history h JOIN tracks t ON t.id = h.track_id
             WHERE t.missing = 0 ORDER BY h.id DESC LIMIT ?1",
        )?;
        let rows = q.query_map([limit as i64], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Titres peu écoutés, les plus délaissés d'abord, avec une part de hasard.
    pub fn rarely_played(&self, limit: usize) -> Result<Vec<i64>> {
        let db = self.db.lock();
        let mut q = db.prepare(
            "SELECT t.id FROM tracks t LEFT JOIN stats s ON s.track_id = t.id
             WHERE t.missing = 0 AND COALESCE(s.plays, 0) <= 2
               AND COALESCE(s.last_played, 0) < ?1
             ORDER BY COALESCE(s.favorite, 0) DESC, COALESCE(s.plays, 0), RANDOM() LIMIT ?2",
        )?;
        let rows = q.query_map(params![now() - 14 * 86_400, limit as i64], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    // ----- Similarité -----

    pub fn save_features(&self, id: i64, f: &Features) -> Result<()> {
        db::save_features(&self.db.lock(), id, f)
    }

    /// Carte enregistrée d'un titre de la bibliothèque.
    pub fn map(&self, id: i64) -> Option<m36_analyse::TrackMap> {
        let r = if id > 0 { db::load_map(&self.db.lock(), id) } else { Ok(None) };
        r.inspect_err(|e| tracing::warn!("carte illisible : {e}")).ok().flatten()
    }

    /// Un fichier ouvert hors bibliothèque n'a pas de carte enregistrée.
    pub fn save_map(&self, id: i64, m: &m36_analyse::TrackMap) -> Result<()> {
        if id > 0 { db::save_map(&self.db.lock(), id, m) } else { Ok(()) }
    }

    /// Titres qui ressemblent le plus à `id`, du plus proche au plus lointain.
    pub fn similar(&self, id: i64, limit: usize) -> Vec<(i64, f32)> {
        let s = self.snapshot();
        let (Some(base), Some(track)) = (s.features.get(&id), s.get(id)) else {
            return Vec::new();
        };
        let genre = search::fold(&track.genre);
        let mut out: Vec<(i64, f32)> = s
            .features
            .iter()
            .filter(|(other, _)| **other != id)
            .filter_map(|(other, f)| {
                let t = s.get(*other)?;
                let same = !genre.is_empty() && search::fold(&t.genre) == genre;
                Some((*other, crate::audio::analysis::similarity(base, f, same)))
            })
            .collect();
        out.sort_by(|a, b| b.1.total_cmp(&a.1));
        out.truncate(limit);
        out
    }

    // ----- Petites valeurs persistantes (session, etc.) -----

    pub fn get_value(&self, key: &str) -> Result<Option<String>> {
        Ok(self.db.lock().query_row("SELECT value FROM kv WHERE key = ?1", [key], |r| r.get(0)).optional()?)
    }

    pub fn set_value(&self, key: &str, value: &str) -> Result<()> {
        self.db.lock().execute("INSERT OR REPLACE INTO kv(key, value) VALUES (?1, ?2)", [key, value])?;
        Ok(())
    }

    /// Chemin complet de la pochette d'un titre.
    pub fn cover_path(&self, track: &Track) -> Option<PathBuf> {
        track.cover.as_ref().map(|c| self.paths.covers().join(c))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::audio::decode::tests::sine_wav;

    /// Bibliothèque temporaire de quelques WAV étiquetés.
    pub fn sample() -> (tempfile::TempDir, Library, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let music = dir.path().join("musique");
        std::fs::create_dir_all(&music).unwrap();
        let list = [
            ("Aube", "Nora Vale", "Atlas", "Ambient", 1, 2020),
            ("Brume", "Nora Vale", "Atlas", "Ambient", 2, 2020),
            ("Cendres", "Les Éclairs", "Orage", "Rock", 1, 1998),
            ("Déluge", "Les Éclairs", "Orage", "Rock", 2, 1998),
        ];
        for (i, (title, artist, album, genre, no, year)) in list.iter().enumerate() {
            let p = sine_wav(&music, &format!("{i}.wav"), 44_100, 1.0 + i as f64, 300.0);
            tags::write(
                &p,
                &tags::TagEdit {
                    title: Some((*title).into()),
                    artist: Some((*artist).into()),
                    album: Some((*album).into()),
                    genre: Some((*genre).into()),
                    track_no: Some(Some(*no)),
                    year: Some(Some(*year)),
                    ..Default::default()
                },
            )
            .unwrap();
        }
        let lib = Library::open(AppPaths::at(dir.path().join("donnees")).unwrap()).unwrap();
        lib.add_folder(&music).unwrap();
        scan::scan(&lib, &scan::Progress::default()).unwrap();
        (dir, lib, music)
    }

    pub fn id_of(lib: &Library, title: &str) -> i64 {
        lib.snapshot().tracks.iter().find(|t| t.title == title).map(|t| t.id).unwrap()
    }

    #[test]
    fn listening_updates_stats_and_history() {
        let (_d, lib, _) = sample();
        let id = id_of(&lib, "Aube");
        lib.record_listen(id, 60.0, true).unwrap();
        lib.record_listen(id, 2.0, false).unwrap();
        lib.set_favorite(id, true).unwrap();
        lib.set_rating(id, 9).unwrap();
        lib.reload().unwrap();
        let s = lib.snapshot();
        let t = s.get(id).unwrap();
        assert_eq!((t.plays, t.skips, t.favorite, t.rating), (1, 1, true, 5));
        assert_eq!(lib.history(10).unwrap().len(), 1);
        let rare = lib.rarely_played(10).unwrap();
        assert!(!rare.contains(&id) && rare.len() == 3);
    }

    #[test]
    fn album_order_is_recognised() {
        let (_d, lib, _) = sample();
        let s = lib.snapshot();
        let t = |n: &str| s.get(id_of(&lib, n)).unwrap().clone();
        assert!(t("Brume").follows(&t("Aube")));
        assert!(!t("Aube").follows(&t("Brume")));
        assert!(!t("Déluge").follows(&t("Aube")));
    }

    #[test]
    fn removing_a_folder_hides_its_tracks_and_keeps_files() {
        let (_d, lib, music) = sample();
        lib.remove_folder(&music).unwrap();
        assert!(lib.snapshot().tracks.is_empty());
        assert!(music.join("0.wav").exists());
    }
}
