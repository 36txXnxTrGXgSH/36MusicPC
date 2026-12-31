//! Épreuves d'ensemble : délai entre le son et l'image, longue durée, fichiers abîmés, formats.
//! Chaque seuil fait échouer l'essai s'il est dépassé.

#![allow(clippy::unwrap_used)]

use m36_analyse::Extractor;
use m36_core::audio::decode::{self, OpenOptions};
use m36_core::audio::engine::{Command, EngineHandle, Event, Media, PlayItem};
use m36_core::audio::export::{self, Fidelity, Request, Span, Target};
use m36_core::audio::{listen::Listener, output::OutputConfig, tap::Tap};
use m36_core::library::carte;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::{Duration, Instant};

/// Compte la mémoire réservée : totale pour le programme, et nombre de demandes par fil.
struct Counting;

static LIVE: AtomicIsize = AtomicIsize::new(0);
thread_local!(static CALLS: Cell<usize> = const { Cell::new(0) });

// SAFETY : chaque appel est transmis tel quel à l'allocateur du système.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        LIVE.fetch_add(l.size() as isize, Ordering::Relaxed);
        let _ = CALLS.try_with(|c| c.set(c.get() + 1));
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as isize, Ordering::Relaxed);
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static MEMORY: Counting = Counting;

/// Les épreuves mesurent le temps et la mémoire : une seule à la fois.
static ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn alone() -> std::sync::MutexGuard<'static, ()> {
    ALONE.lock().unwrap_or_else(|e| e.into_inner())
}

fn samples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/core/audio/export/essais")
}

/// Fichier WAV 16 bits stéréo écrit à la main, à n'importe quelle cadence.
fn wav(path: &Path, rate: u32, secs: f64, at: impl Fn(f64) -> f64) {
    let n = (f64::from(rate) * secs) as u32;
    let mut b = Vec::with_capacity(44 + n as usize * 4);
    b.extend(b"RIFF");
    b.extend((36 + n * 4).to_le_bytes());
    b.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    b.extend(rate.to_le_bytes());
    b.extend((rate * 4).to_le_bytes());
    b.extend(b"\x04\0\x10\0data");
    b.extend((n * 4).to_le_bytes());
    for i in 0..n {
        let v = (at(f64::from(i) / f64::from(rate)).clamp(-1.0, 1.0) * 32_767.0) as i16;
        b.extend(v.to_le_bytes());
        b.extend(v.to_le_bytes());
    }
    std::fs::write(path, b).unwrap();
}

/// Morceau fabriqué : grosse caisse à 120 BPM et accord tenu.
fn song(s: f64) -> f64 {
    let beat = s % 0.5;
    let kick = (std::f64::consts::TAU * 55.0 * beat).sin() * (-beat * 18.0).exp() * 0.7;
    let chord: f64 = [220.0, 277.2, 329.6].iter().map(|f| (std::f64::consts::TAU * f * s).sin()).sum();
    kick + chord * 0.07
}

/// Décode tout le fichier. Nombre d'échantillons, ou l'erreur annoncée.
fn read_all(path: &Path) -> Result<(usize, u32), String> {
    let mut s = decode::open(path, OpenOptions::default()).map_err(|e| e.to_string())?;
    let rate = s.info().sample_rate;
    let (mut n, mut out) = (0, Vec::new());
    loop {
        out.clear();
        let more = s.read(&mut out).map_err(|e| e.to_string())?;
        n += out.len();
        assert!(out.iter().all(|v| v.is_finite()), "valeur impossible dans {}", path.display());
        if !more {
            return Ok((n / 2, rate));
        }
    }
}

/// Du premier échantillon entendu à la réaction publiée pour l'animation.
#[test]
fn an_attack_is_seen_within_fifty_milliseconds() {
    let _alone = alone();
    let tap = Arc::new(Tap::default());
    let mut l = Listener::start(tap.clone());
    let mut delays = Vec::new();
    // Blocs de 5 ms, à la cadence réelle : 0,3 s de silence, puis un coup.
    for turn in 0..12u32 {
        let (start, mut block, mut struck) = (Instant::now(), 0u32, None);
        loop {
            let hit = block >= 60;
            if hit && struck.is_none() {
                struck = Some((Instant::now(), l.frame.onset_count));
            }
            let out: Vec<f32> = (0..240u32)
                .flat_map(|i| {
                    let t = (block.saturating_sub(60) * 240 + i) as f32 / 48_000.0;
                    let v = (t * (900.0 + turn as f32 * 50.0) * std::f32::consts::TAU).sin();
                    [if hit { v * (-t * 25.0).exp() * 0.8 } else { 0.0 }; 2]
                })
                .collect();
            tap.write(&out);
            l.refresh(true);
            if let Some((at, before)) = struck
                && (0..3).any(|b| l.frame.onset_count[b] > before[b])
            {
                delays.push(at.elapsed().as_secs_f64() * 1000.0);
                break;
            }
            assert!(block < 160, "attaque {turn} jamais vue");
            block += 1;
            std::thread::sleep(
                (start + Duration::from_millis(5) * block).saturating_duration_since(Instant::now()),
            );
        }
    }
    delays.sort_by(f64::total_cmp);
    let (middle, worst) = (delays[delays.len() / 2], delays[delays.len() - 1]);
    println!("du son à l'analyse : {middle:.1} ms en général, {worst:.1} ms au pire");
    // Une image à 60 par seconde s'ajoute avant l'écran.
    assert!(middle + 16.7 < 50.0, "{delays:?}");
}

/// Trente minutes d'analyse à 60 images par seconde, sans la moindre réservation de mémoire.
#[test]
fn half_an_hour_of_analysis_stays_steady() {
    let _alone = alone();
    let second: Vec<[f32; 2]> = (0..48_000).map(|i| [song(f64::from(i) / 48_000.0) as f32; 2]).collect();
    let mut ear = Extractor::default();
    let minute = |ear: &mut Extractor| {
        let at = Instant::now();
        for _ in 0..60 {
            for part in second.chunks(800) {
                ear.push(part, 48_000.0);
                assert!(ear.update(48_000.0, 1.0 / 60.0).energy.is_finite());
            }
        }
        at.elapsed().as_secs_f64() * 1000.0 / 3600.0
    };
    // La première minute prépare les tables des notes.
    let first = minute(&mut ear);
    let calls = CALLS.with(Cell::get);
    let costs: Vec<f64> = (1..30).map(|_| minute(&mut ear)).collect();
    let calls = CALLS.with(Cell::get) - calls;
    let best = costs.iter().copied().fold(f64::MAX, f64::min);
    let last = costs[24..].iter().copied().fold(f64::MAX, f64::min);
    println!("{first:.3} ms par image au début, {last:.3} ms à la fin ; {calls} réservations");
    // Une seule réservation autorisée : la liste des durées de cet essai.
    assert!(calls <= 1, "{calls} réservations");
    assert!(last < 5.0 && last < best * 1.6 + 0.02, "{costs:?}");
}

/// Quatre moteurs jouent ensemble en accéléré ; aucun enchaînement ne garde de mémoire.
/// `M36_LONG=1` : 30 minutes de musique et 180 titres, au lieu de 4 minutes.
#[test]
fn long_playback_keeps_its_memory() {
    let _alone = alone();
    let each = if std::env::var_os("M36_LONG").is_some() { 45 } else { 6 };
    let dir = tempfile::tempdir().unwrap();
    let files: Vec<_> = (0..2)
        .map(|i| {
            let p = dir.path().join(format!("{i}.wav"));
            wav(&p, 44_100, 10.0, |s| song(s + f64::from(i)));
            p
        })
        .collect();
    // Mémoire totale quand chaque moteur a joué deux titres, puis à l'avant-dernier.
    let (early, late) = (AtomicIsize::new(0), AtomicIsize::new(0));
    let gate = std::sync::Barrier::new(4);
    let frames: usize = std::thread::scope(|s| {
        let runs: Vec<_> = (0..4)
            .map(|_| {
                s.spawn(|| {
                    play_through(&files, each, |token| {
                        let slot = if token == 3 { &early } else { &late };
                        if token == 3 || token == each {
                            gate.wait();
                            slot.store(LIVE.load(Ordering::Relaxed), Ordering::Relaxed);
                        }
                    })
                })
            })
            .collect();
        runs.into_iter().map(|r| r.join().unwrap()).sum()
    });
    let grown = (late.into_inner() - early.into_inner()) as f64 / 1_048_576.0;
    let minutes = frames as f64 / 48_000.0 / 60.0;
    println!("{} titres, {minutes:.1} min, mémoire {grown:+.2} Mo", each * 4);
    let wanted = each as f64 * 4.0 / 6.0;
    assert!((wanted - 0.1..wanted + 0.6).contains(&minutes), "{minutes}");
    assert!(grown < 6.0, "{grown} Mo de plus");
}

/// Joue `count` titres à la suite. Nombre de trames entendues.
fn play_through(files: &[PathBuf], count: u64, reached: impl Fn(u64)) -> usize {
    let item = |token: u64| PlayItem {
        token,
        media: Media::File(files[token as usize % files.len()].clone()),
        gain_db: 0.0,
        start: 0.0,
        follows_album: true,
    };
    let data = Arc::new(parking_lot::Mutex::new(Vec::new()));
    let h = EngineHandle::start_with(OutputConfig::default(), Some((48_000, data.clone()))).unwrap();
    h.send(Command::Load { deck: 0, item: item(1), play: true });
    h.send(Command::SetNext(Some(item(2))));
    // Ce délai ne repère qu'un blocage : il reste large pour un ordinateur occupé ailleurs.
    let until = Instant::now() + Duration::from_secs(20 * count + 120);
    let (mut played, mut last) = (0, 0);
    loop {
        assert!(Instant::now() < until, "bloqué au titre {last}");
        while let Ok(e) = h.events.try_recv() {
            match e {
                Event::Started { token, .. } => {
                    assert_eq!(token, last + 1);
                    last = token;
                    if token < count {
                        h.send(Command::SetNext(Some(item(token + 1))));
                    }
                    reached(token);
                }
                Event::Failed { message, .. } => panic!("{message}"),
                Event::Ended { .. } => {
                    assert_eq!(last, count);
                    return played + data.lock().len() / 2;
                }
                _ => {}
            }
        }
        let mut d = data.lock();
        played += d.len() / 2;
        d.clear();
        drop(d);
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Fichiers coupés, troués ou remplis de hasard : une erreur ou du son, jamais un arrêt.
#[test]
fn damaged_files_never_stop_the_program() {
    let _alone = alone();
    let dir = tempfile::tempdir().unwrap();
    let mut seed = 36u64;
    let mut dice = move || {
        seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let z = (seed ^ (seed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) as usize
    };
    let mut files: Vec<_> = std::fs::read_dir(samples()).unwrap().flatten().map(|e| e.path()).collect();
    let made = dir.path().join("a.wav");
    wav(&made, 44_100, 2.0, song);
    files.push(made);
    files.sort();
    let (mut heard, mut refused, mut slowest) = (0, 0, Duration::ZERO);
    for f in &files {
        let whole = std::fs::read(f).unwrap();
        let ext = f.extension().unwrap().to_string_lossy().into_owned();
        for kind in 0..9 {
            let mut b = whole.clone();
            match kind {
                0 => b.clear(),
                1 => b.truncate(whole.len() / 2),
                2 => b.truncate(20 + dice() % 200),
                3 => b.iter_mut().skip(whole.len() / 3).take(3000).for_each(|x| *x = 0),
                4 => b.iter_mut().for_each(|x| *x = dice() as u8),
                5 => drop(b.drain(0..whole.len() / 4)),
                _ => (0..40).for_each(|_| {
                    // Un dégât sur quatre vise l'en-tête.
                    let reach = if dice() % 4 == 0 { 400 } else { whole.len() };
                    b[dice() % reach.min(whole.len())] = dice() as u8;
                }),
            }
            let p = dir.path().join(format!("abime-{kind}.{ext}"));
            std::fs::write(&p, b).unwrap();
            let at = Instant::now();
            match read_all(&p) {
                Ok(_) => heard += 1,
                Err(_) => refused += 1,
            }
            let _ = carte::build(&p, "", &|| true);
            let _ = export::export(&request(
                &p,
                "",
                Span { start: 0.2, end: 1.2, ..Default::default() },
                dir.path(),
            ));
            slowest = slowest.max(at.elapsed());
        }
    }
    println!("{heard} lus malgré les dégâts, {refused} refusés, {slowest:?} au plus long");
    assert!(slowest < Duration::from_secs(10));
}

fn request(p: &Path, codec: &str, span: Span, dir: &Path) -> Request {
    Request {
        source: p.to_path_buf(),
        codec: codec.into(),
        bitrate: None,
        title: "essai".into(),
        span,
        target: Target::Original,
        folder: dir.join("extraits"),
    }
}

/// Silence, saturation, bruit et cadences rares.
#[test]
fn odd_sounds_are_read_and_mapped() {
    let _alone = alone();
    let dir = tempfile::tempdir().unwrap();
    for rate in [8_000, 11_025, 22_050, 37_800, 48_000, 96_000, 192_000, 384_000] {
        let p = dir.path().join(format!("{rate}.wav"));
        wav(&p, rate, 12.0, song);
        assert_eq!(read_all(&p).unwrap(), (rate as usize * 12, rate));
        let m = carte::build(&p, "", &|| true).unwrap().unwrap();
        println!("{rate:6} Hz : {:5.1} BPM, {} temps", m.bpm, m.beats_ms.len());
        assert!((m.bpm - 120.0).abs() < 1.5, "{rate} Hz : {}", m.bpm);
    }
    let p = dir.path().join("b.wav");
    wav(&p, 44_100, 6.0, |_| 0.0);
    assert!(carte::build(&p, "", &|| true).unwrap().is_none(), "un silence n'a pas de carte");
    wav(&p, 44_100, 6.0, |s| if (s * 440.0).fract() < 0.5 { 1.0 } else { -1.0 });
    carte::build(&p, "", &|| true).unwrap();
    wav(&p, 44_100, 0.01, song);
    assert_eq!(read_all(&p).unwrap().0, 441);
    let _ = carte::build(&p, "", &|| true);
}

/// Chaque format : lu en entier, puis coupé dans le même format, à la bonne durée.
#[test]
fn every_format_is_read_and_cut() {
    let _alone = alone();
    let dir = tempfile::tempdir().unwrap();
    let made = dir.path().join("a.wav");
    wav(&made, 44_100, 3.0, song);
    let mut files: Vec<_> = std::fs::read_dir(samples()).unwrap().flatten().map(|e| e.path()).collect();
    files.push(made);
    files.sort();
    for f in &files {
        let name = f.file_name().unwrap().to_string_lossy().into_owned();
        let (n, rate) = read_all(f).unwrap_or_else(|e| panic!("{name} : {e}"));
        let secs = n as f64 / f64::from(rate);
        let codec = if name.starts_with("alac") { "ALAC" } else { "" };
        let span = Span { start: secs * 0.25, end: secs * 0.75, ..Default::default() };
        let done =
            export::export(&request(f, codec, span, dir.path())).unwrap_or_else(|e| panic!("{name} : {e}"));
        let (cut, again) = read_all(&done.path).unwrap();
        let got = cut as f64 / f64::from(again);
        println!(
            "{name:9} {rate:6} Hz {secs:6.3} s → {:?}, écart {:+.1} ms",
            done.fidelity,
            (got - secs / 2.0) * 1000.0
        );
        assert_eq!(done.path.extension(), f.extension(), "{name}");
        assert_eq!(again, rate, "{name}");
        let near = if done.fidelity == Fidelity::Encoded { 0.12 } else { 0.03 };
        assert!((got - secs / 2.0).abs() < near, "{name} : {got} au lieu de {}", secs / 2.0);
    }
}
