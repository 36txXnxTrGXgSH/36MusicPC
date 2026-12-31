//! Cartes des morceaux : temps, attaques et sections, calculées à la première écoute puis gardées.

use super::{Library, Track};
use crate::audio::analysis;
use crate::{CoreError, Result};
use crossbeam_channel::{Receiver, Sender, unbounded};
use m36_analyse::map::{self, Builder};
use m36_analyse::{Pulse, Style, TrackMap};
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Weak};

/// Cartes gardées en mémoire : le titre en cours, le suivant et les derniers écoutés.
const KEPT: usize = 8;

/// Décode et cartographie un fichier entier. `None` : trop long, trop court ou muet. `genre` : étiquette
/// du fichier ; sans elle, le style se devine au son.
pub fn build(path: &Path, genre: &str, keep_going: &dyn Fn() -> bool) -> Result<Option<TrackMap>> {
    let mut builder: Option<Builder> = None;
    let mut secs = 0.0;
    // L'écart entre les deux voies situe la voix : il est réduit comme `analysis::mono` réduit la somme.
    let (mut side, mut acc, mut count) = (Vec::new(), 0f32, 0usize);
    analysis::mono(path, keep_going, &mut |stereo, full, mono, rate| {
        let factor = ((full as f32 / rate).round() as usize).max(1);
        side.clear();
        for f in stereo.as_chunks::<2>().0 {
            acc += (f[0] - f[1]) * 0.5;
            count += 1;
            if count == factor {
                side.push(acc / factor as f32);
                (acc, count) = (0.0, 0);
            }
        }
        secs += mono.len() as f64 / f64::from(rate);
        if secs > map::LONGEST {
            return Err(CoreError::Invalid("morceau trop long pour une carte".into()));
        }
        builder.get_or_insert_with(|| Builder::new(rate)).push(mono, &side);
        Ok(())
    })?;
    Ok(builder.and_then(|b| b.finish(Style::from_tag(genre))))
}

struct Request {
    id: i64,
    path: PathBuf,
    genre: String,
}

type Known = Arc<Mutex<VecDeque<(i64, Option<Arc<TrackMap>>)>>>;

pub struct Maps {
    tx: Sender<Request>,
    known: Known,
    /// Dernier titre demandé pour l'écoute : un calcul devenu inutile s'arrête.
    current: Arc<AtomicI64>,
}

impl Maps {
    pub fn start(lib: &Arc<Library>) -> Self {
        let (tx, rx) = unbounded();
        let (known, current) = (Known::default(), Arc::new(AtomicI64::new(0)));
        let (lib, k, c) = (Arc::downgrade(lib), known.clone(), current.clone());
        let r = std::thread::Builder::new().name("carte".into()).spawn(move || run(&lib, &rx, &k, &c));
        if let Err(e) = r {
            tracing::error!("cartes impossibles : {e}");
        }
        Self { tx, known, current }
    }

    /// Carte du titre en cours, si elle est prête. Sinon son calcul est lancé.
    pub fn of(&self, t: &Track) -> Option<Arc<TrackMap>> {
        self.current.store(t.id, Ordering::Relaxed);
        self.ask(t)
    }

    /// Prépare la carte du titre suivant.
    pub fn prepare(&self, t: &Track) {
        self.ask(t);
    }

    /// Vrai si le calcul est terminé, même sans résultat.
    pub fn settled(&self, id: i64) -> bool {
        self.known.lock().iter().any(|(i, _)| *i == id)
    }

    fn ask(&self, t: &Track) -> Option<Arc<TrackMap>> {
        if let Some((_, m)) = self.known.lock().iter().find(|(i, _)| *i == t.id) {
            return m.clone();
        }
        if t.duration <= map::LONGEST {
            let _ = self.tx.send(Request { id: t.id, path: t.path.clone(), genre: t.genre.clone() });
        }
        None
    }
}

fn run(lib: &Weak<Library>, rx: &Receiver<Request>, known: &Known, current: &AtomicI64) {
    // La file se vide à chaque tour : l'interface redemande à chaque image.
    while let Ok(first) = rx.recv() {
        let mut todo = vec![first];
        while let Ok(r) = rx.try_recv() {
            if !todo.iter().any(|t| t.id == r.id) {
                todo.push(r);
            }
        }
        // Le titre écouté passe devant ; les demandes plus anciennes ne servent plus.
        let now = current.load(Ordering::Relaxed);
        todo.sort_by_key(|r| r.id != now);
        todo.truncate(2);
        for r in todo {
            if known.lock().iter().any(|(i, _)| *i == r.id) {
                continue;
            }
            let Some(lib) = lib.upgrade() else { return };
            let useful = || current.load(Ordering::Relaxed) == now;
            let found = match lib.map(r.id) {
                Some(m) => Some(m),
                None => match build(&r.path, &r.genre, &useful) {
                    Ok(m) => {
                        if let Some(m) = &m
                            && let Err(e) = lib.save_map(r.id, m)
                        {
                            tracing::warn!("carte non enregistrée : {e}");
                        }
                        m
                    }
                    Err(_) if !useful() => break,
                    Err(e) => {
                        tracing::debug!("{} sans carte : {e}", r.path.display());
                        None
                    }
                },
            };
            let mut k = known.lock();
            k.push_back((r.id, found.map(Arc::new)));
            if k.len() > KEPT {
                k.pop_front();
            }
        }
    }
}

/// Cale la trame en direct sur la carte : tempo, tonalité et frappes ne sont plus devinés mais connus.
/// `style` : choisi à la main ; sinon, celui du morceau.
pub fn follow(
    frame: &mut m36_analyse::SoundFrame,
    map: &TrackMap,
    secs: f64,
    pulse: Pulse,
    style: Option<Style>,
) {
    frame.follow(pulse, style, Some((map, secs)));
    if map.on_beat() {
        (frame.bpm, frame.steady) = (map.bpm, map.steady);
    }
    if map.key_strength > 0.5 {
        frame.key = map.key;
    }
}

/// Place prise par une carte dans la base, en octets.
pub fn size(m: &TrackMap) -> usize {
    postcard::to_stdvec(m).map_or(0, |v| v.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::decode::tests::sine_wav;
    use crate::paths::AppPaths;
    use std::time::{Duration, Instant};

    #[test]
    fn a_map_is_computed_once_then_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let music = dir.path().join("musique");
        std::fs::create_dir_all(&music).unwrap();
        sine_wav(&music, "a.wav", 44_100, 6.0, 261.63);
        let lib = Arc::new(Library::open(AppPaths::at(dir.path().join("donnees")).unwrap()).unwrap());
        lib.add_folder(&music).unwrap();
        super::super::scan::scan(&lib, &Default::default()).unwrap();
        let t = lib.snapshot().tracks[0].clone();
        let maps = Maps::start(&lib);
        let until = Instant::now() + Duration::from_secs(20);
        while maps.of(&t).is_none() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        let m = maps.of(&t).unwrap();
        assert!((m.duration_ms as i64 - 6000).abs() < 10 && maps.settled(t.id));
        assert_eq!(lib.map(t.id).as_ref(), Some(&*m), "relue à l'identique depuis la base");
        // Une carte d'une autre version se recalcule.
        lib.save_map(t.id, &TrackMap { version: 0, ..(*m).clone() }).unwrap();
        assert!(lib.map(t.id).is_none());
    }

    #[test]
    fn a_stopped_or_broken_file_gives_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let p = sine_wav(dir.path(), "a.wav", 48_000, 3.0, 200.0);
        assert!(build(&p, "", &|| false).is_err());
        assert!(build(&p, "", &|| true).unwrap().is_some());
        std::fs::write(dir.path().join("b.mp3"), b"rien").unwrap();
        assert!(build(&dir.path().join("b.mp3"), "", &|| true).is_err());
    }
}
