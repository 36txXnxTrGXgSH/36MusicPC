//! Analyse sonore d'un titre : tempo, énergie, timbre et sonie. Sert à la similarité, aux avis
//! et à la normalisation du volume.

use super::decode::{self, OpenOptions};
use crate::{CoreError, Result};
use ebur128::{EbuR128, Mode};
use rustfft::FftPlanner;
use rustfft::num_complex::Complex;
use serde::{Deserialize, Serialize};
use std::path::Path;

const WIN: usize = 1024;
const HOP: usize = 512;
const MELS: usize = 26;
const COEFS: usize = 13;
/// Fréquence de travail : suffisante pour le rythme et le timbre.
const WORK_RATE: f32 = 22_050.0;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Features {
    pub bpm: f32,
    /// Énergie perçue, 0 (calme) à 1 (intense).
    pub energy: f32,
    /// Part d'aigus, 0 (sombre) à 1 (brillant).
    pub brightness: f32,
    /// Écart entre passages calmes et forts, en dB.
    pub dynamics: f32,
    /// Sonie intégrée EBU R128.
    pub lufs: f32,
    pub peak: f32,
    /// Empreinte timbrale : moyennes puis écarts-types des coefficients cepstraux.
    pub timbre: Vec<f32>,
}

/// Reçoit un bloc décodé : son d'origine en stéréo, sa cadence, version mono, cadence réduite.
pub type Block<'a> = dyn FnMut(&[f32], u32, &[f32], f32) -> Result<()> + 'a;

/// Décode un fichier entier en mono, à une cadence proche de `WORK_RATE`.
/// `keep_going` renvoie faux pour interrompre.
pub fn mono(path: &Path, keep_going: &dyn Fn() -> bool, each: &mut Block<'_>) -> Result<()> {
    let mut source = decode::open(path, OpenOptions::default())?;
    let mut block = Vec::new();
    let mut more = source.read(&mut block)?;
    let rate = source.info().sample_rate;
    // Décimation entière précédée d'une moyenne : grossier mais suffisant ici.
    let factor = ((rate as f32 / WORK_RATE).round() as usize).max(1);
    let work_rate = rate as f32 / factor as f32;
    let (mut mono, mut acc, mut count) = (Vec::new(), 0f32, 0usize);
    loop {
        if !keep_going() {
            return Err(CoreError::Invalid("analyse interrompue".into()));
        }
        mono.clear();
        for f in block.as_chunks::<2>().0 {
            acc += (f[0] + f[1]) * 0.5;
            count += 1;
            if count == factor {
                mono.push(acc / factor as f32);
                (acc, count) = (0.0, 0);
            }
        }
        each(&block, rate, &mono, work_rate)?;
        if !more {
            return Ok(());
        }
        block.clear();
        more = source.read(&mut block)?;
    }
}

/// Son écouté au plus pour la sonie, en secondes, et retenu pour le reste : un long mix, ou un fichier
/// qui annonce des années, ne doit pas remplir la mémoire.
const HEARD: f64 = 6.0 * 3600.0;
const KEPT: f64 = 20.0 * 60.0;

/// Analyse un fichier entier. `keep_going` renvoie faux pour interrompre.
pub fn analyze(path: &Path, keep_going: &dyn Fn() -> bool) -> Result<Features> {
    let bad = |e: ebur128::Error| CoreError::Decode(e.to_string());
    let (mut all, mut work_rate) = (Vec::new(), WORK_RATE);
    let (mut meter, mut secs) = (None, 0.0);
    let done = mono(path, keep_going, &mut |stereo, rate, mono, reduced| {
        if meter.is_none() {
            meter = Some(EbuR128::new(2, rate, Mode::I | Mode::SAMPLE_PEAK).map_err(bad)?);
        }
        if let Some(m) = &mut meter {
            m.add_frames_f32(stereo).map_err(bad)?;
        }
        if secs < KEPT {
            all.extend_from_slice(mono);
        }
        work_rate = reduced;
        secs += mono.len() as f64 / f64::from(reduced);
        if secs < HEARD { Ok(()) } else { Err(CoreError::Invalid("assez entendu".into())) }
    });
    if secs < HEARD {
        done?;
    }
    let Some(meter) = meter else { return Err(CoreError::Decode("aucun son".into())) };
    let mut f = describe(&all, work_rate);
    let peak = |c| meter.sample_peak(c).unwrap_or(1.0);
    f.peak = peak(0).max(peak(1)) as f32;
    let lufs = meter.loudness_global().unwrap_or(-70.0);
    f.lufs = if lufs.is_finite() { lufs.max(-70.0) as f32 } else { -70.0 };
    Ok(f)
}

fn describe(mono: &[f32], rate: f32) -> Features {
    let frames = mono.len().saturating_sub(WIN) / HOP;
    if frames < 8 {
        return Features { timbre: vec![0.0; COEFS * 2], ..Default::default() };
    }
    let fft = FftPlanner::new().plan_fft_forward(WIN);
    let window: Vec<f32> =
        (0..WIN).map(|i| (i as f32 / WIN as f32 * std::f32::consts::PI).sin().powi(2)).collect();
    let mel = |f: f32| 2595.0 * (1.0 + f / 700.0).log10();
    let unmel = |m: f32| 700.0 * (10f32.powf(m / 2595.0) - 1.0);
    let top = mel((rate / 2.0).min(10_000.0));
    let edges: Vec<f32> = (0..MELS + 2)
        .map(|i| unmel(mel(50.0) + (top - mel(50.0)) * i as f32 / (MELS + 1) as f32) / rate * WIN as f32)
        .collect();

    let mut buf = vec![Complex::default(); WIN];
    let mut prev = vec![0f32; MELS];
    let (mut onset, mut levels) = (Vec::with_capacity(frames), Vec::with_capacity(frames));
    let (mut sum, mut sq) = ([0f64; COEFS], [0f64; COEFS]);
    let (mut centroid, mut centroid_n) = (0f64, 0f64);
    for i in 0..frames {
        let seg = &mono[i * HOP..i * HOP + WIN];
        for ((b, s), w) in buf.iter_mut().zip(seg).zip(&window) {
            *b = Complex::new(s * w, 0.0);
        }
        fft.process(&mut buf);
        let power: Vec<f32> = buf[..WIN / 2].iter().map(|c| c.norm_sqr()).collect();
        let total: f32 = power.iter().sum();
        levels.push(10.0 * (total / (WIN * WIN) as f32 * 4.0 + 1e-10).log10());
        if total > 1e-3 {
            let c: f32 = power.iter().enumerate().map(|(k, p)| k as f32 * p.sqrt()).sum();
            let n: f32 = power.iter().map(|p| p.sqrt()).sum();
            centroid += f64::from(c / n * rate / WIN as f32);
            centroid_n += 1.0;
        }
        let logs: Vec<f32> = (0..MELS)
            .map(|m| {
                let (lo, mid, hi) = (edges[m], edges[m + 1], edges[m + 2]);
                let e: f32 = (lo as usize..=(hi as usize).min(WIN / 2 - 1))
                    .map(|k| {
                        let x = k as f32;
                        let w = if x < mid { (x - lo) / (mid - lo) } else { (hi - x) / (hi - mid) };
                        power[k] * w.max(0.0)
                    })
                    .sum();
                (e + 1e-6).ln()
            })
            .collect();
        onset.push(logs.iter().zip(&prev).map(|(a, b)| (a - b).max(0.0)).sum::<f32>());
        for c in 0..COEFS {
            let v: f32 = logs
                .iter()
                .enumerate()
                .map(|(m, l)| {
                    l * (std::f32::consts::PI * (c + 1) as f32 * (m as f32 + 0.5) / MELS as f32).cos()
                })
                .sum::<f32>()
                / MELS as f32;
            sum[c] += f64::from(v);
            sq[c] += f64::from(v) * f64::from(v);
        }
        prev = logs;
    }
    let n = frames as f64;
    let mut timbre: Vec<f32> = sum.iter().map(|s| (s / n) as f32).collect();
    timbre.extend(sum.iter().zip(&sq).map(|(s, q)| ((q / n - (s / n).powi(2)).max(0.0)).sqrt() as f32));

    let mut sorted = levels.clone();
    sorted.sort_by(f32::total_cmp);
    let at = |q: f32| sorted[((sorted.len() - 1) as f32 * q) as usize];
    let onset_mean = onset.iter().sum::<f32>() / onset.len() as f32;
    let loud = ((at(0.7) + 45.0) / 40.0).clamp(0.0, 1.0);
    let busy = (onset_mean / 9.0).clamp(0.0, 1.0);
    let hz = if centroid_n > 0.0 { centroid / centroid_n } else { 0.0 };
    Features {
        bpm: m36_analyse::tempo(&onset, rate / HOP as f32, &mut vec![0.0; onset.len()]).0,
        energy: loud * 0.6 + busy * 0.4,
        brightness: ((hz as f32 - 600.0) / 3400.0).clamp(0.0, 1.0),
        dynamics: at(0.95) - at(0.1),
        timbre,
        ..Default::default()
    }
}

/// Proximité de deux titres, de 0 à 1. `same_genre` ajoute un léger bonus.
pub fn similarity(a: &Features, b: &Features, same_genre: bool) -> f32 {
    if a.timbre.len() != b.timbre.len() || a.timbre.is_empty() {
        return 0.0;
    }
    let d: f32 = a
        .timbre
        .iter()
        .zip(&b.timbre)
        .enumerate()
        // Les premiers coefficients décrivent la couleur générale du son.
        .map(|(i, (x, y))| (x - y).powi(2) / (1.0 + (i % COEFS) as f32 * 0.3))
        .sum();
    let timbre = (-d.sqrt() * 0.9).exp();
    let tempo = if a.bpm > 0.0 && b.bpm > 0.0 {
        // Un tempo double ou moitié sonne proche.
        let r = (a.bpm / b.bpm).log2();
        let off = (r - r.round()).abs() + r.round().abs() * 0.1;
        (-off * 6.0).exp()
    } else {
        0.5
    };
    let mood = 1.0 - ((a.energy - b.energy).abs() + (a.brightness - b.brightness).abs()) * 0.5;
    let genre = if same_genre { 1.0 } else { 0.0 };
    timbre * 0.45 + tempo * 0.15 + mood * 0.25 + genre * 0.15
}

#[cfg(test)]
mod tests {
    use super::super::decode::tests::sine_wav;
    use super::*;

    fn clicks(bpm: f32) -> Vec<f32> {
        let period = (WORK_RATE * 60.0 / bpm) as usize;
        let mut seed = 1u32;
        (0..(WORK_RATE * 20.0) as usize)
            .map(|i| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let noise = seed as f32 / u32::MAX as f32 - 0.5;
                noise * (-((i % period) as f32) / 600.0).exp()
            })
            .collect()
    }

    #[test]
    fn finds_the_tempo() {
        for bpm in [90.0, 120.0, 140.0] {
            let f = describe(&clicks(bpm), WORK_RATE);
            assert!((f.bpm - bpm).abs() < 2.0, "{bpm} → {}", f.bpm);
        }
    }

    #[test]
    fn loudness_and_similarity() {
        let dir = tempfile::tempdir().unwrap();
        let low = analyze(&sine_wav(dir.path(), "a.wav", 48_000, 3.0, 200.0), &|| true).unwrap();
        let low2 = analyze(&sine_wav(dir.path(), "b.wav", 48_000, 3.0, 210.0), &|| true).unwrap();
        let high = analyze(&sine_wav(dir.path(), "c.wav", 48_000, 3.0, 5000.0), &|| true).unwrap();
        assert!((-8.0..-5.0).contains(&low.lufs), "{}", low.lufs);
        assert!((low.peak - 0.5).abs() < 0.01);
        assert!(high.brightness > low.brightness);
        assert!(similarity(&low, &low2, false) > similarity(&low, &high, false));
        assert!(analyze(&dir.path().join("a.wav"), &|| false).is_err());
    }
}
