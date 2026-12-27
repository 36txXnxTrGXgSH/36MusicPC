//! Analyse des dossiers : incrémentale, parallèle, et tolérante aux fichiers déplacés.

use super::{Library, now, playlists, tags};
use crate::Result;
use crate::audio::decode;
use rusqlite::params;
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::UNIX_EPOCH;

/// Avancement, lisible par l'interface pendant l'analyse.
#[derive(Debug, Default)]
pub struct Progress {
    pub running: AtomicBool,
    /// Fichiers audio repérés pendant la recherche.
    pub found: AtomicUsize,
    pub total: AtomicUsize,
    pub done: AtomicUsize,
    pub cancel: AtomicBool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    pub added: usize,
    pub updated: usize,
    pub moved: usize,
    pub removed: usize,
    /// Fichiers refusés, avec la raison.
    pub failed: Vec<(PathBuf, String)>,
    /// Dossiers absents (disque débranché) : leurs titres sont conservés.
    pub offline: Vec<PathBuf>,
}

struct Known {
    id: i64,
    mtime: i64,
    size: u64,
    missing: bool,
}

struct Found {
    path: PathBuf,
    mtime: i64,
    size: u64,
    known: Option<i64>,
}

fn stamp(meta: &std::fs::Metadata) -> i64 {
    meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64)
}

pub fn scan(lib: &Library, progress: &Progress) -> Result<Report> {
    if progress.running.swap(true, Ordering::AcqRel) {
        return Ok(Report::default());
    }
    progress.cancel.store(false, Ordering::Relaxed);
    progress.done.store(0, Ordering::Relaxed);
    progress.found.store(0, Ordering::Relaxed);
    progress.total.store(0, Ordering::Relaxed);
    let result = run(lib, progress);
    progress.running.store(false, Ordering::Release);
    result
}

fn run(lib: &Library, progress: &Progress) -> Result<Report> {
    let mut report = Report::default();
    let mut known: HashMap<String, Known> = HashMap::new();
    {
        let db = lib.db.lock();
        let mut q = db.prepare("SELECT path, id, mtime, size, missing FROM tracks")?;
        let mut rows = q.query([])?;
        while let Some(r) = rows.next()? {
            known.insert(
                r.get(0)?,
                Known {
                    id: r.get(1)?,
                    mtime: r.get(2)?,
                    size: r.get::<_, i64>(3)? as u64,
                    missing: r.get(4)?,
                },
            );
        }
    }

    let (mut todo, mut lists, mut seen, mut back) = (Vec::new(), Vec::new(), HashSet::new(), Vec::new());
    let folders = lib.folders()?;
    let mut online = Vec::new();
    for folder in &folders {
        if !folder.is_dir() {
            report.offline.push(folder.clone());
            continue;
        }
        online.push(folder.clone());
        for entry in walkdir::WalkDir::new(folder).follow_links(false).into_iter().flatten() {
            if progress.cancel.load(Ordering::Relaxed) {
                return Ok(report);
            }
            let path = entry.path();
            if !entry.file_type().is_file() {
                continue;
            }
            if matches!(decode::extension(path).as_deref(), Some("m3u" | "m3u8")) {
                lists.push(path.to_path_buf());
                continue;
            }
            let name = entry.file_name().to_string_lossy();
            if !decode::is_audio(path) || name.starts_with("._") || name.contains(".36tmp.") {
                continue;
            }
            let Ok(meta) = std::fs::metadata(path) else { continue };
            let key = path.to_string_lossy().to_string();
            if !seen.insert(key.clone()) {
                continue;
            }
            progress.found.fetch_add(1, Ordering::Relaxed);
            let (mtime, size) = (stamp(&meta), meta.len());
            let old = known.get(&key);
            if let Some(k) = old.filter(|k| k.mtime == mtime && k.size == size) {
                if k.missing {
                    back.push(k.id);
                }
                continue;
            }
            todo.push(Found { path: path.into(), mtime, size, known: old.map(|k| k.id) });
        }
    }

    progress.total.store(todo.len(), Ordering::Relaxed);
    // Lecture des tags en parallèle ; l'écriture en base reste sur ce fil.
    let next = AtomicUsize::new(0);
    let covers = lib.paths.covers();
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 8);
    let (tx, rx) = crossbeam_channel::bounded(256);
    // Fichiers disparus, repérés par leur taille : un fichier déplacé garde son identité.
    let mut lost: HashMap<u64, Vec<(i64, String)>> = HashMap::new();
    for (path, k) in &known {
        let reachable = online.iter().any(|f| Path::new(path).starts_with(f));
        if (reachable || k.missing) && !seen.contains(path) {
            lost.entry(k.size).or_default().push((k.id, path.clone()));
        }
    }

    std::thread::scope(|scope| -> Result<()> {
        for _ in 0..workers {
            let (tx, todo, next, covers) = (tx.clone(), &todo, &next, &covers);
            scope.spawn(move || {
                while let Some(f) = todo.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if progress.cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    let read = decode::guarded(|| {
                        let mut t = tags::read(&f.path)?;
                        let cover = cover_of(&t, &f.path, covers);
                        t.cover = None;
                        Ok((t, cover))
                    });
                    progress.done.fetch_add(1, Ordering::Relaxed);
                    if tx.send((f, read)).is_err() {
                        break;
                    }
                }
            });
        }
        drop(tx);

        let mut batch = Vec::new();
        let mut shown = std::time::Instant::now();
        loop {
            let item = rx.recv();
            let over = item.is_err();
            batch.extend(item);
            if batch.len() < 200 && !over {
                continue;
            }
            let mut db = lib.db.lock();
            let tr = db.transaction()?;
            for (f, read) in batch.drain(..) {
                let (t, cover) = match read {
                    Ok(v) => v,
                    Err(e) => {
                        report.failed.push((f.path.clone(), e.to_string()));
                        continue;
                    }
                };
                let path = f.path.to_string_lossy();
                let moved = if f.known.is_none() {
                    let name = f.path.file_name();
                    lost.get_mut(&f.size).and_then(|c| {
                        let same = |p: &String| Path::new(p).file_name() == name;
                        let i = c.iter().position(|(_, p)| same(p)).or((c.len() == 1).then_some(0))?;
                        Some(c.swap_remove(i).0)
                    })
                } else {
                    None
                };
                match (f.known, moved) {
                    (Some(_), _) => report.updated += 1,
                    (None, Some(_)) => report.moved += 1,
                    _ => report.added += 1,
                }
                let id = f.known.or(moved);
                tr.execute(
                    "INSERT INTO tracks(id, path, mtime, size, title, artist, album_artist, album,
                        genre, year, track_no, disc_no, duration, codec, sample_rate, bits, bitrate,
                        lossless, cover, gain_track, gain_album, peak, added_at, missing)
                     VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,
                        ?20,?21,?22,?23,0)
                     ON CONFLICT(id) DO UPDATE SET path=?2, mtime=?3, size=?4, title=?5, artist=?6,
                        album_artist=?7, album=?8, genre=?9, year=?10, track_no=?11, disc_no=?12,
                        duration=?13, codec=?14, sample_rate=?15, bits=?16, bitrate=?17,
                        lossless=?18, cover=?19, gain_track=?20, gain_album=?21, peak=?22, missing=0",
                    params![
                        id,
                        path,
                        f.mtime,
                        f.size as i64,
                        t.title,
                        t.artist,
                        t.album_artist,
                        t.album,
                        t.genre,
                        t.year,
                        t.track_no,
                        t.disc_no,
                        t.duration,
                        t.codec,
                        t.sample_rate,
                        t.bits,
                        t.bitrate,
                        t.lossless,
                        cover,
                        t.gain_track,
                        t.gain_album,
                        t.peak,
                        now()
                    ],
                )?;
            }
            tr.commit()?;
            drop(db);
            if over {
                break;
            }
            // La bibliothèque se remplit sous les yeux de l'utilisateur.
            if shown.elapsed().as_secs() >= 3 {
                lib.reload()?;
                shown = std::time::Instant::now();
            }
        }
        Ok(())
    })?;
    if progress.cancel.load(Ordering::Relaxed) {
        lib.reload()?;
        return Ok(report);
    }

    {
        let mut db = lib.db.lock();
        let tr = db.transaction()?;
        for (id, _) in lost.into_values().flatten() {
            // Masqué, pas supprimé : ses écoutes reviendront avec le fichier.
            report.removed +=
                tr.execute("UPDATE tracks SET missing = 1 WHERE id = ?1 AND missing = 0", [id])?;
        }
        for id in back {
            tr.execute("UPDATE tracks SET missing = 0 WHERE id = ?1", [id])?;
        }
        tr.commit()?;
    }
    lib.reload()?;
    for list in lists {
        if let Err(e) = playlists::import_if_changed(lib, &list) {
            tracing::warn!("playlist {} ignorée : {e}", list.display());
        }
    }
    Ok(report)
}

/// Pochette d'un fichier : intégrée, sinon l'image du dossier.
pub fn cover_of(t: &tags::FileTags, path: &Path, covers: &Path) -> Option<String> {
    t.cover.as_deref().and_then(|d| store_cover(d, covers)).or_else(|| folder_cover(path, covers))
}

/// Enregistre une vignette de 600 px et renvoie son nom ; deux images identiques n'en font qu'une.
pub fn store_cover(data: &[u8], dir: &Path) -> Option<String> {
    let mut h = DefaultHasher::new();
    data.hash(&mut h);
    let name = format!("{:016x}.jpg", h.finish());
    let path = dir.join(&name);
    if path.exists() {
        return Some(name);
    }
    let img = image::load_from_memory(data).ok()?;
    let img = if img.width().max(img.height()) > 600 { img.thumbnail(600, 600) } else { img };
    let mut out = std::io::Cursor::new(Vec::new());
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 88);
    img.to_rgb8().write_with_encoder(encoder).ok()?;
    std::fs::write(&path, out.into_inner()).ok()?;
    Some(name)
}

/// Image posée dans le dossier de l'album.
fn folder_cover(track: &Path, covers: &Path) -> Option<String> {
    let dir = track.parent()?;
    for stem in ["folder", "cover", "front", "album", "pochette"] {
        for ext in ["jpg", "jpeg", "png", "webp"] {
            let p = dir.join(format!("{stem}.{ext}"));
            if p.is_file() {
                return store_cover(&std::fs::read(p).ok()?, covers);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::super::tests::{id_of, sample};
    use super::*;

    #[test]
    fn scan_is_incremental_and_follows_moves() {
        let (_d, lib, music) = sample();
        assert_eq!(lib.snapshot().tracks.len(), 4);
        let again = scan(&lib, &Progress::default()).unwrap();
        assert_eq!(again, Report::default());

        let id = id_of(&lib, "Cendres");
        lib.set_favorite(id, true).unwrap();
        std::fs::create_dir(music.join("ailleurs")).unwrap();
        std::fs::rename(music.join("2.wav"), music.join("ailleurs/2.wav")).unwrap();
        std::fs::remove_file(music.join("0.wav")).unwrap();
        let r = scan(&lib, &Progress::default()).unwrap();
        assert_eq!((r.moved, r.removed, r.added), (1, 1, 0));
        let s = lib.snapshot();
        assert!(s.get(id).unwrap().favorite && s.get(id).unwrap().path.starts_with(music.join("ailleurs")));
        assert_eq!(s.tracks.len(), 3);
    }

    #[test]
    fn a_file_outside_the_library_plays_without_joining_it() {
        let (d, lib, _) = sample();
        let other = d.path().join("ailleurs");
        std::fs::create_dir_all(&other).unwrap();
        crate::audio::decode::tests::sine_wav(&other, "invité.wav", 44_100, 0.7, 500.0);
        let inside = lib.snapshot().tracks[0].clone();
        let list = [other.join("invité.wav"), inside.path.clone(), other.join("absent.mp3")];
        let (ids, failed) = lib.open_files(&list);
        assert!(ids[0] < 0 && ids[1] == inside.id && failed.len() == 1);
        assert_eq!(lib.open_files(&list).0, ids, "rouvrir ne duplique pas");
        assert_eq!(lib.snapshot().tracks.len(), 4);
        lib.reload().unwrap();
        assert_eq!(lib.snapshot().get(ids[0]).unwrap().title, "invité");
        assert!(lib.set_favorite(ids[0], true).is_err() && lib.record_listen(ids[0], 9.0, true).is_ok());
    }

    #[test]
    fn unplugged_folder_keeps_its_tracks() {
        let (_d, lib, music) = sample();
        std::fs::rename(&music, music.with_extension("off")).unwrap();
        let r = scan(&lib, &Progress::default()).unwrap();
        assert_eq!((r.offline.len(), r.removed), (1, 0));
        assert_eq!(lib.snapshot().tracks.len(), 4);
    }

    #[test]
    fn folder_image_is_used_and_bad_files_reported() {
        let (_d, lib, music) = sample();
        image::RgbImage::new(900, 900).save(music.join("folder.png")).unwrap();
        crate::audio::decode::tests::sine_wav(&music, "neuf.wav", 44_100, 0.7, 500.0);
        std::fs::write(music.join("casse.flac"), b"rien").unwrap();
        let r = scan(&lib, &Progress::default()).unwrap();
        assert_eq!((r.added, r.failed.len()), (1, 1));
        let s = lib.snapshot();
        let t = s.tracks.iter().find(|t| t.title == "neuf").unwrap();
        let img = image::open(lib.cover_path(t).unwrap()).unwrap();
        assert_eq!(img.width(), 600);
    }
}
