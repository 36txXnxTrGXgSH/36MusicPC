//! Essais sur une vraie bibliothèque, en lecture seule et avec une base temporaire.
//! `M36_MUSIQUE=<dossier> cargo test --test real_library -- --ignored --nocapture`

use m36_core::audio::decode::{self, OpenOptions};
use m36_core::library::{Library, scan, search};
use m36_core::paths::AppPaths;
use std::time::Instant;

#[test]
#[ignore = "demande la variable M36_MUSIQUE"]
fn scan_search_and_decode() {
    let music = std::path::PathBuf::from(std::env::var("M36_MUSIQUE").unwrap());
    let dir = tempfile::tempdir().unwrap();
    let lib = Library::open(AppPaths::at(dir.path()).unwrap()).unwrap();
    lib.add_folder(&music).unwrap();
    let t = Instant::now();
    let r = scan::scan(&lib, &scan::Progress::default()).unwrap();
    println!("analyse : {:?}, {} ajoutés, {} refusés", t.elapsed(), r.added, r.failed.len());
    for (p, e) in r.failed.iter().take(5) {
        println!("  refus .{} : {e}", p.extension().unwrap_or_default().display());
    }
    let t = Instant::now();
    let again = scan::scan(&lib, &scan::Progress::default()).unwrap();
    println!("seconde analyse : {:?}", t.elapsed());
    assert_eq!((again.added, again.updated, again.removed), (0, 0, 0));

    let s = lib.snapshot();
    let t = Instant::now();
    for q in ["a", "amour", "love me", "rat*"] {
        search::search(&s.tracks, q);
    }
    println!("4 recherches sur {} titres : {:?}", s.tracks.len(), t.elapsed());
    let covers = s.tracks.iter().filter(|t| t.cover.is_some()).count();
    println!("avec pochette : {covers} ; playlists : {}", lib.playlists().unwrap().len());

    // Un échantillon régulier est ouvert, déplacé et décodé sur deux secondes.
    let (mut ok, mut bad) = (0, 0);
    for t in s.tracks.iter().step_by((s.tracks.len() / 150).max(1)) {
        let run = || -> m36_core::Result<bool> {
            let mut src = decode::open(&t.path, OpenOptions::default())?;
            src.seek(t.duration * 0.5)?;
            let mut out = Vec::new();
            while out.len() < 2 * 88_200 && src.read(&mut out)? {}
            Ok(!out.is_empty())
        };
        match run() {
            Ok(true) => ok += 1,
            other => {
                bad += 1;
                println!("  échec {} : {:?}", t.codec, other.err().map(|e| e.to_string()));
            }
        }
    }
    println!("décodage : {ok} réussis, {bad} échoués");
    assert_eq!(bad, 0);
}

/// Cartes d'un échantillon de vrais morceaux : durée du calcul et vraisemblance.
#[test]
#[ignore = "demande la variable M36_MUSIQUE"]
fn maps_of_real_tracks() {
    use m36_core::library::carte;
    let music = std::path::PathBuf::from(std::env::var("M36_MUSIQUE").unwrap());
    let mut all = Vec::new();
    let mut dirs = vec![music];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().is_some_and(|e| ["mp3", "flac", "m4a", "ogg"].iter().any(|x| e == *x)) {
                all.push(p);
            }
        }
    }
    all.sort();
    let (mut worst, mut total, mut secs, mut sizes, mut done, mut steady) = (0.0f64, 0.0, 0.0, 0, 0, 0);
    let mut moods = [0usize; 4];
    for p in all.iter().step_by((all.len() / 40).max(1)) {
        let at = Instant::now();
        let Ok(Some(m)) = carte::build(p, &|| true) else { continue };
        let ms = at.elapsed().as_secs_f64() * 1000.0;
        (worst, total, done) = (worst.max(ms), total + ms, done + 1);
        secs += f64::from(m.duration_ms) / 1000.0;
        sizes += m36_core::library::carte::size(&m);
        steady += usize::from(m.on_beat());
        assert!((40.0..260.0).contains(&m.bpm) || !m.on_beat(), "{}", m.bpm);
        assert!(m.beats_ms.windows(2).all(|w| w[0] < w[1]));
        assert!(m.sections.windows(2).all(|w| w[0].start_ms < w[1].start_ms));
        m.sections.iter().for_each(|s| moods[s.mood as usize] += 1);
        println!(
            "{:5.0} ms  {:4.0} s  {:5.1} bpm ({:.2})  {:4} attaques  {} sections  {}",
            ms,
            f64::from(m.duration_ms) / 1000.0,
            m.bpm,
            m.steady,
            m.onsets.len(),
            m.sections.len(),
            m36_analyse::tonal::key_name(m.key),
        );
    }
    println!(
        "{done} cartes : {:.0} ms en moyenne, {worst:.0} au pire, {} o par titre, {steady} au tempo sûr, {:.0}× le temps réel, humeurs {moods:?}",
        total / f64::from(done),
        sizes / done as usize,
        secs * 1000.0 / total
    );
}

/// Parties tirées de vrais morceaux : assez de notes, jamais impossibles, et jouables à la perfection.
#[test]
#[ignore = "demande la variable M36_MUSIQUE"]
fn games_on_real_tracks() {
    use m36_core::library::carte;
    use m36_jeux::{Level, aim, lanes};
    let music = std::path::PathBuf::from(std::env::var("M36_MUSIQUE").unwrap());
    let all: Vec<_> = std::fs::read_dir(music)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| ["mp3", "flac", "m4a", "ogg"].iter().any(|x| e == *x)))
        .collect();
    // Par niveau : notes par seconde, part de notes tenues, part de la piste la plus chargée.
    let mut sums = [[0.0f64; 6]; 4];
    let (mut done, mut poor) = (0, 0);
    for p in all.iter().step_by((all.len() / 24).max(1)) {
        let Ok(Some(m)) = carte::build(p, &|| true) else { continue };
        let secs = f64::from(m.duration_ms) / 1000.0;
        done += 1;
        for level in Level::ALL {
            let c = lanes::chart(&m, level);
            let t = aim::chart(&m, level);
            let mut run = lanes::Run::new(c.clone(), level);
            let mut hunt = aim::Run::new(t.clone(), level);
            let mut ms = 0.0;
            while ms < f64::from(m.duration_ms) + 500.0 {
                run.demo(ms);
                hunt.demo(ms);
                ms += 16.6;
            }
            assert!(run.over() && hunt.over());
            assert_eq!((run.sheet.counts[2], hunt.sheet.counts[2]), (0, 0));
            let n = c.notes.len().max(1) as f64;
            let most =
                (0..c.lanes).map(|l| c.notes.iter().filter(|n| usize::from(n.lane) == l).count()).max();
            poor += usize::from(n / secs < 0.3);
            for (s, v) in sums[level as usize].iter_mut().zip([
                n / secs,
                c.notes.iter().filter(|n| n.length > 0).count() as f64 / n,
                most.unwrap_or(0) as f64 / n,
                t.len() as f64 / secs,
                t.iter().filter(|t| t.length > 0).count() as f64 / t.len().max(1) as f64,
                c.notes.windows(2).filter(|w| w[0].ms == w[1].ms).count() as f64 / n,
            ]) {
                *s += v;
            }
        }
    }
    for (level, s) in Level::ALL.iter().zip(sums) {
        let [a, b, c, d, e, f] = s.map(|v| v / f64::from(done));
        println!(
            "{:9} pistes : {a:.2} notes/s, {:.0} % tenues, {:.0} % doubles, piste la plus chargée {:.0} % ; cibles : {d:.2}/s, {:.0} % trajets",
            level.name(),
            b * 100.0,
            f * 100.0,
            c * 100.0,
            e * 100.0
        );
    }
    println!("{done} morceaux, {poor} parties trop vides");
}
