use super::*;
use crate::audio::Source;
use crate::audio::decode::{self, OpenOptions};

fn sample(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("audio/export/essais").join(name)
}

fn decoded(path: &Path) -> (Vec<f32>, u32, String) {
    let mut s = decode::open(path, OpenOptions::default()).unwrap();
    let mut v = Vec::new();
    while s.read(&mut v).unwrap() {}
    (v, s.info().sample_rate, s.info().codec.clone())
}

fn request(path: &Path, folder: &Path, span: Span) -> Request {
    let (_, _, codec) = decoded(path);
    Request {
        source: path.into(),
        codec,
        bitrate: Some(128),
        title: "Essai : un/deux".into(),
        span,
        target: Target::Original,
        folder: folder.into(),
    }
}

/// Plus grand écart entre l'extrait et la partie correspondante de l'original.
fn gap(whole: &[f32], from: u64, part: &[f32]) -> f32 {
    let at = from as usize * 2;
    whole[at..at + part.len()].iter().zip(part).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
}

fn span(start: f64, end: f64) -> Span {
    Span { start, end, ..Default::default() }
}

/// Coupe `name` en plusieurs endroits et compare à l'original, sans réencodage attendu.
fn check(name: &str, fidelity: Fidelity, most: f32) {
    let dir = tempfile::tempdir().unwrap();
    let path = sample(name);
    let before = std::fs::read(&path).unwrap();
    let (whole, rate, codec) = decoded(&path);
    let total = whole.len() as f64 / 2.0 / f64::from(rate);
    let spans = [
        span(0.0, 0.7),
        span(0.0131, 0.5),
        span(0.337, 1.0123),
        span(0.5004, 0.7204),
        span(total * 0.4, total),
        span(0.0, total),
    ];
    for s in spans {
        let r = export(&request(&path, dir.path(), s)).unwrap_or_else(|e| panic!("{name} {s:?} : {e}"));
        assert_eq!(r.fidelity, fidelity, "{name} : {:?}", r.note);
        let (part, out_rate, out_codec) = decoded(&r.path);
        assert_eq!((out_rate, &out_codec), (rate, &codec), "{name}");
        let (a, b) = s.frames(rate);
        assert_eq!(part.len() as u64 / 2, b - a, "{name} {s:?} : longueur");
        let g = gap(&whole, a, &part);
        assert!(g <= most, "{name} {s:?} : écart {g}");
    }
    assert_eq!(std::fs::read(&path).unwrap(), before, "{name} : original modifié");
    assert!(std::fs::read_dir(dir.path()).unwrap().all(|f| {
        let n = f.unwrap().file_name().to_string_lossy().to_string();
        n.starts_with("Essai _ un_deux_loop_00m0") && !n.contains("36part")
    }));
}

#[test]
fn flac_and_alac_keep_every_sample() {
    check("h.flac", Fidelity::Exact, 0.0);
    check("alac.m4a", Fidelity::Exact, 0.0);
}

#[test]
fn mp3_is_cut_to_the_sample_without_encoding() {
    for f in ["cbr.mp3", "vbr.mp3", "bas.mp3", "nu.mp3"] {
        check(f, Fidelity::Copied, 1e-5);
    }
}

#[test]
fn ogg_is_cut_to_the_sample_without_encoding() {
    check("a.ogg", Fidelity::Copied, 1e-5);
    // Opus corrige sa prédiction pendant les premières millisecondes.
    check("a.opus", Fidelity::Copied, 4e-2);
}

#[test]
fn aac_is_cut_to_the_sample_without_encoding() {
    check("a.m4a", Fidelity::Copied, 1e-5);
}

#[test]
fn frames_that_stand_alone_are_cut_nearby() {
    let dir = tempfile::tempdir().unwrap();
    for (f, near) in [("a.mp2", 1152.0), ("a.aac", 1024.0)] {
        let r = export(&request(&sample(f), dir.path(), span(0.5, 1.5))).unwrap();
        assert_eq!(r.fidelity, Fidelity::Copied);
        assert!(r.note.is_some());
        let (part, rate, _) = decoded(&r.path);
        assert!((part.len() as f64 / 2.0 - f64::from(rate)).abs() <= near, "{f} : {}", part.len() / 2);
    }
}

#[test]
fn wav_and_aiff_are_copied_byte_for_byte() {
    let dir = tempfile::tempdir().unwrap();
    let path = decode::tests::sine_wav(dir.path(), "o.wav", 44_100, 1.0, 440.0);
    let raw = std::fs::read(&path).unwrap();
    let out = dir.path().join("sortie");
    let mut r = request(&path, &out, span(0.25, 0.75));
    let done = export(&r).unwrap();
    let cut = std::fs::read(&done.path).unwrap();
    let place = |b: &[u8]| b.windows(4).position(|w| w == b"data").unwrap() + 8;
    let (a, b) = (place(&raw) + 11_025 * 4, place(&cut));
    assert_eq!(cut[b..b + 22_050 * 4], raw[a..a + 22_050 * 4]);
    assert_eq!(done.path.file_name().unwrap(), "Essai _ un_deux_loop_00m00s-00m01s.wav");
    // Un second export ne remplace pas le premier.
    assert!(export(&r).unwrap().path.to_string_lossy().ends_with("(2).wav"));

    // Fondu : le milieu ne change pas, les bords partent du silence.
    r.span.fade_in = 0.1;
    r.span.fade_out = 0.1;
    let faded = export(&r).unwrap();
    assert_eq!(faded.fidelity, Fidelity::Exact);
    let (whole, _, _) = decoded(&path);
    let (part, _, _) = decoded(&faded.path);
    assert_eq!(part[4410 * 2..17_640 * 2], whole[(11_025 + 4410) * 2..(11_025 + 17_640) * 2]);
    assert!(part[..40].iter().chain(&part[part.len() - 40..]).all(|v| v.abs() < 1e-3));

    // AIFF gros-boutiste écrit à la main.
    let mut aiff =
        b"FORM\0\0\0\0AIFFCOMM\0\0\0\x12\0\x01\0\0\x1f\x40\0\x10\x40\x0b\xfa\0\0\0\0\0\0\0SSND".to_vec();
    aiff.extend((16_000u32 + 8).to_be_bytes());
    aiff.extend([0; 8]);
    (0..8000).for_each(|i| aiff.extend((i as i16 * 3).to_be_bytes()));
    let len = aiff.len() as u32 - 8;
    aiff[4..8].copy_from_slice(&len.to_be_bytes());
    let path = dir.path().join("o.aiff");
    std::fs::write(&path, aiff).unwrap();
    let (whole, rate, codec) = decoded(&path);
    assert_eq!((rate, codec.as_str(), whole.len()), (8000, "AIFF", 16_000));
    let done = export(&request(&path, &out, span(0.25, 0.75))).unwrap();
    let (part, rate, _) = decoded(&done.path);
    assert_eq!((rate, part.len()), (8000, 8000));
    assert_eq!(gap(&whole, 2000, &part), 0.0);
}

#[test]
fn a_fade_encodes_again_in_the_same_format() {
    let dir = tempfile::tempdir().unwrap();
    let s = Span { start: 0.4, end: 2.4, fade_in: 0.2, fade_out: 0.3 };
    for (f, ext) in [("cbr.mp3", "mp3"), ("a.m4a", "m4a")] {
        let path = sample(f);
        let (whole, rate, _) = decoded(&path);
        let r = export(&request(&path, dir.path(), s)).unwrap();
        assert_eq!((r.fidelity, r.path.extension().unwrap().to_str()), (Fidelity::Encoded, Some(ext)), "{f}");
        let (part, _, _) = decoded(&r.path);
        assert_eq!(part.len() / 2, 2 * rate as usize, "{f}");
        // Même son au même endroit : l'écart reste celui d'un second encodage.
        let (a, n) = ((0.4 + 0.5) * f64::from(rate), rate as usize);
        let from = (a as usize) * 2;
        let (x, y) = (&whole[from..from + n], &part[rate as usize..rate as usize + n]);
        let power: f32 = x.iter().map(|v| v * v).sum();
        let noise: f32 = x.iter().zip(y).map(|(a, b)| (a - b) * (a - b)).sum();
        assert!(noise < power * 0.02, "{f} : bruit {}", noise / power);
        assert!(part[..60].iter().all(|v| v.abs() < 0.02));
    }
    // Sans encodeur Windows pour ces formats : FLAC.
    for f in ["a.ogg", "a.opus"] {
        let r = export(&request(&sample(f), dir.path(), s)).unwrap();
        assert_eq!((r.fidelity, r.path.extension().unwrap().to_str()), (Fidelity::Decoded, Some("flac")));
        assert!(r.note.is_some());
    }
}

#[test]
fn other_formats_go_through_windows_or_flac() {
    let dir = tempfile::tempdir().unwrap();
    let r = export(&request(&sample("a.wma"), dir.path(), span(0.2, 1.2))).unwrap();
    assert_eq!((r.fidelity, r.path.extension().unwrap().to_str()), (Fidelity::Encoded, Some("wma")));
    let (part, rate, _) = decoded(&r.path);
    assert!((part.len() as f64 / 2.0 / f64::from(rate) - 1.0).abs() < 0.1, "{}", part.len() / 2);

    // FLAC ou WAV demandés : les échantillons décodés, à l'identique.
    let path = sample("cbr.mp3");
    let (whole, rate, _) = decoded(&path);
    for target in [Target::Flac, Target::Wav] {
        let r = export(&Request { target, ..request(&path, dir.path(), span(0.3, 1.3)) }).unwrap();
        assert_eq!(r.fidelity, Fidelity::Decoded);
        let (part, _, _) = decoded(&r.path);
        assert_eq!(part.len() / 2, rate as usize);
        assert!(gap(&whole, span(0.3, 1.3).frames(rate).0, &part) < 1e-6);
    }
}

#[test]
fn high_rates_and_mono_survive_flac() {
    let dir = tempfile::tempdir().unwrap();
    for (rate, channels, bits) in [(192_000, 2, 24), (8000, 1, 16), (352_800, 1, 24)] {
        let path = dir.path().join(format!("{rate}.wav"));
        let spec = hound::WavSpec {
            channels,
            sample_rate: rate,
            bits_per_sample: bits,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(&path, spec).unwrap();
        for i in 0..i64::from(rate) * i64::from(channels) / 2 {
            w.write_sample(((i * i * 7919) % (1 << (bits - 1))) as i32).unwrap();
        }
        w.finalize().unwrap();
        let (whole, _, _) = decoded(&path);
        let r = Request { target: Target::Flac, ..request(&path, dir.path(), span(0.1, 0.4)) };
        let done = export(&r).unwrap();
        let mut s = decode::SymphoniaSource::file(&done.path).unwrap();
        let mut part = Vec::new();
        while s.read(&mut part).unwrap() {}
        let i = s.info();
        assert_eq!((i.sample_rate, i.channels, i.bits), (rate, channels, Some(u32::from(bits))));
        assert_eq!(part.len() / 2, (f64::from(rate) * 0.3).round() as usize);
        assert_eq!(gap(&whole, u64::from(rate / 10), &part), 0.0);
    }
}

#[test]
fn seeking_lands_on_the_same_samples() {
    for f in ["cbr.mp3", "vbr.mp3", "bas.mp3", "a.ogg", "a.m4a", "alac.m4a", "h.flac"] {
        let path = sample(f);
        let (whole, rate, _) = decoded(&path);
        for at in [0.0, 0.05, 0.4567, 1.0] {
            let mut s = decode::open(&path, OpenOptions::default()).unwrap();
            s.seek(at).unwrap();
            let mut part = Vec::new();
            while part.len() < 8000 && s.read(&mut part).unwrap() {}
            let g = gap(&whole, span(at, at).frames(rate).0, &part);
            assert!(g < 1e-4, "{f} à {at} : {g}");
        }
    }
}

#[test]
fn tags_follow_and_mistakes_are_told() {
    let dir = tempfile::tempdir().unwrap();
    for f in ["cbr.mp3", "a.ogg", "a.opus", "a.m4a", "alac.m4a", "h.flac"] {
        let r = export(&request(&sample(f), dir.path(), span(0.1, 0.9))).unwrap();
        let t = tags::read(&r.path).unwrap();
        assert_eq!((t.title.as_str(), t.artist.as_str()), ("Essai : un/deux (extrait)", "Nora"), "{f}");
        // Pour un MP3, la durée des tags compte aussi les trames sautées à la lecture.
        assert!((t.duration - 0.8).abs() < 0.1, "{f} : {}", t.duration);
    }
    let bad = |s| export(&request(&sample("cbr.mp3"), dir.path(), s)).is_err();
    assert!(bad(span(1.0, 1.1)) && bad(span(2.0, 1.0)) && bad(span(50.0, 60.0)));
    let left = std::fs::read_dir(dir.path())
        .unwrap()
        .filter(|f| f.as_ref().unwrap().file_name().to_string_lossy().contains("36"));
    assert_eq!(left.count(), 0);
}

/// Passe de vrais fichiers au crible : `M36_MUSIQUE=<dossier> cargo test … real_extracts -- --ignored`.
#[test]
#[ignore = "demande un dossier de musique"]
fn real_extracts() {
    let Some(root) = std::env::var_os("M36_MUSIQUE") else { return };
    let out = std::env::var_os("M36_SORTIE").map(PathBuf::from);
    let dir = tempfile::tempdir().unwrap();
    let folder = out.unwrap_or_else(|| dir.path().into());
    let mut seen = std::collections::HashMap::<String, usize>::new();
    for e in walkdir::WalkDir::new(root).into_iter().flatten().filter(|e| decode::is_audio(e.path())) {
        let n = seen.entry(decode::extension(e.path()).unwrap()).or_default();
        *n += 1;
        if *n > 6 {
            continue;
        }
        let Ok(t) = tags::read(e.path()) else { continue };
        let mid = (t.duration * 0.4).min(200.0);
        let s = span(mid, (mid + 7.25).min(t.duration));
        let r = Request { codec: t.codec.clone(), ..request(e.path(), &folder, s) };
        let start = std::time::Instant::now();
        let done = export(&r);
        let took = start.elapsed().as_millis();
        let line = match &done {
            Ok(d) => {
                let (part, rate, _) = decoded(&d.path);
                format!("{:?} {:.4} s", d.fidelity, part.len() as f64 / 2.0 / f64::from(rate))
            }
            Err(e) => format!("ÉCHEC {e}"),
        };
        println!("{:<5} {:<12} {took:>5} ms  {line}", decode::extension(e.path()).unwrap(), t.codec);
    }
}
