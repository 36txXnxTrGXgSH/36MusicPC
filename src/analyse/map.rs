//! Carte d'un morceau entier : temps, mesures, attaques, tonalité et sections.
//!
//! Elle s'établit en une passe sur le son décodé, puis se garde. Elle permet d'anticiper : une
//! animation prépare le refrain avant qu'il n'arrive.

use crate::bands;
use crate::rhythm;
use crate::spectrum::Spectrum;
use crate::tonal::{self, ChromaMap};
use serde::{Deserialize, Serialize};

/// À augmenter dès que le calcul change : les cartes enregistrées sont alors refaites.
pub const VERSION: u8 = 1;
/// Cadence de travail conseillée ; `Builder` accepte toute valeur proche.
pub const RATE: f32 = 22_050.0;
/// Au-delà, l'analyse en direct suffit : un mix de deux heures prendrait trop de mémoire.
pub const LONGEST: f64 = 20.0 * 60.0;
/// Points de la forme d'onde par seconde.
pub const WAVE_RATE: f32 = 20.0;

const WIN: usize = 1024;
const HOP: usize = 256;
const LONG: usize = 4096;
/// Énergie fine, pour placer une attaque à quelques millisecondes.
const FINE: usize = 64;
const BINS: usize = 32;
const LOWEST: f32 = 40.0;
const HIGHEST: f32 = 10_000.0;
/// Trames comparées pour mesurer une montée.
const LAG: usize = 2;

/// Intensité d'un passage. Couplet et refrain ne se devinent pas de façon sûre ; ceci, si.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Mood {
    #[default]
    Calm,
    Rise,
    Full,
    Release,
}

impl Mood {
    pub const ALL: [Self; 4] = [Self::Calm, Self::Rise, Self::Full, Self::Release];

    pub fn name(self) -> &'static str {
        ["Calme", "Montée", "Plein", "Relâche"][self as usize]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Section {
    pub start_ms: u32,
    pub mood: Mood,
    /// Deux passages qui se ressemblent portent le même numéro.
    pub group: u8,
    /// Force par rapport au reste du morceau, 0 à 255.
    pub level: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Onset {
    pub ms: u32,
    /// 0 : graves, 1 : médiums, 2 : aigus.
    pub band: u8,
    pub force: u8,
    /// Hauteur du son qui apparaît, du plus grave au plus aigu.
    pub height: u8,
    /// Vrai si le son retombe aussitôt : percussion plutôt que note tenue.
    pub dry: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TrackMap {
    pub version: u8,
    pub duration_ms: u32,
    pub bpm: f32,
    /// Confiance dans les temps, de 0 à 1.
    pub steady: f32,
    pub beats_ms: Vec<u32>,
    /// Rang, de 0 à 3, du premier temps de mesure.
    pub downbeat: u8,
    pub onsets: Vec<Onset>,
    pub sections: Vec<Section>,
    pub key: i32,
    pub key_strength: f32,
    /// Amplitude des graves, médiums et aigus, `WAVE_RATE` fois par seconde.
    pub wave: Vec<[u8; 3]>,
    /// Tirage au sort propre au son : même morceau, même graine, quel que soit le nom du fichier.
    pub seed: u64,
}

/// Où en est le morceau à un instant donné.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Moment {
    pub beat: usize,
    /// Avancement dans le temps en cours, de 0 à 1.
    pub beat_phase: f32,
    pub since_beat: f32,
    /// Avancement dans la mesure, de 0 à 1.
    pub bar_phase: f32,
    pub bar: usize,
    pub section: usize,
    pub mood: Mood,
    pub level: f32,
    /// Avancement dans la section.
    pub progress: f32,
    /// Secondes avant la section suivante, et son intensité.
    pub next_in: f32,
    pub next: Option<Mood>,
}

impl TrackMap {
    /// Vrai si les temps sont assez réguliers pour s'y fier.
    pub fn on_beat(&self) -> bool {
        self.steady > 0.12 && self.beats_ms.len() > 8
    }

    pub fn at(&self, secs: f64) -> Moment {
        let ms = (secs.max(0.0) * 1000.0) as u32;
        let mut m = Moment::default();
        let i = self.beats_ms.partition_point(|b| *b <= ms);
        if i > 0 {
            let start = self.beats_ms[i - 1];
            let end = self.beats_ms.get(i).copied().unwrap_or(start + (60_000.0 / self.bpm.max(30.0)) as u32);
            m.beat = i - 1;
            m.since_beat = (ms - start) as f32 / 1000.0;
            m.beat_phase = ((ms - start) as f32 / (end - start).max(1) as f32).min(1.0);
            let n = m.beat + 4 - usize::from(self.downbeat % 4);
            m.bar = n / 4;
            m.bar_phase = ((n % 4) as f32 + m.beat_phase) / 4.0;
        }
        let s = self.sections.partition_point(|s| s.start_ms <= ms).saturating_sub(1);
        if let Some(sec) = self.sections.get(s) {
            let next = self.sections.get(s + 1);
            let end = next.map_or(self.duration_ms, |n| n.start_ms).max(sec.start_ms + 1);
            m.section = s;
            m.mood = sec.mood;
            m.level = f32::from(sec.level) / 255.0;
            m.progress = (ms.saturating_sub(sec.start_ms) as f32 / (end - sec.start_ms) as f32).min(1.0);
            m.next_in = end.saturating_sub(ms) as f32 / 1000.0;
            m.next = next.map(|n| n.mood);
        }
        m
    }

    /// Temps le plus proche, pour l'accroche des repères.
    pub fn nearest_beat(&self, secs: f64) -> Option<f64> {
        let ms = (secs.max(0.0) * 1000.0) as u32;
        let i = self.beats_ms.partition_point(|b| *b <= ms);
        [i.checked_sub(1), Some(i)]
            .into_iter()
            .flatten()
            .filter_map(|k| self.beats_ms.get(k))
            .min_by_key(|b| b.abs_diff(ms))
            .map(|b| f64::from(*b) / 1000.0)
    }
}

pub struct Builder {
    rate: f32,
    short: Spectrum,
    long: Spectrum,
    chroma: ChromaMap,
    buf: Vec<f32>,
    at: usize,
    samples: usize,
    /// Niveaux de 0 à 1 (décibels) par trame.
    frames: Vec<[f32; BINS]>,
    amps: Vec<[f32; 3]>,
    fine: Vec<f32>,
    chromas: Vec<[f32; 12]>,
}

impl Builder {
    pub fn new(rate: f32) -> Self {
        Self {
            rate,
            short: Spectrum::new(WIN),
            long: Spectrum::new(LONG),
            chroma: ChromaMap::new(LONG, rate),
            buf: Vec::new(),
            at: 0,
            samples: 0,
            frames: Vec::new(),
            amps: Vec::new(),
            fine: Vec::new(),
            chromas: Vec::new(),
        }
    }

    pub fn push(&mut self, mono: &[f32]) {
        self.samples += mono.len();
        self.buf.extend(mono.iter().map(|v| if v.is_finite() { *v } else { 0.0 }));
        while self.buf.len() - self.at >= LONG {
            self.frame();
        }
        if self.at > 1 << 16 {
            self.buf.drain(..self.at);
            self.at = 0;
        }
    }

    fn frame(&mut self) {
        let x = &self.buf[self.at..self.at + LONG];
        self.short.compute_mono(&x[..WIN]);
        let step = self.rate / WIN as f32;
        let edge = |i: usize| LOWEST * (HIGHEST / LOWEST).powf(i as f32 / BINS as f32);
        self.frames.push(std::array::from_fn(|i| {
            let e = bands::energy(&self.short.power, step, edge(i), edge(i + 1));
            ((10.0 * e.max(1e-10).log10() + 85.0) / 80.0).clamp(0.0, 1.0)
        }));
        self.amps.push(
            [(20.0, 500.0), (500.0, 4000.0), (4000.0, HIGHEST)]
                .map(|(a, b)| bands::energy(&self.short.power, step, a, b).sqrt()),
        );
        self.fine.extend(
            x[..HOP].as_chunks::<FINE>().0.iter().map(|c| c.iter().map(|v| v * v).sum::<f32>() / FINE as f32),
        );
        if (self.frames.len() - 1).is_multiple_of(LONG / HOP / 2) {
            self.long.compute_mono(x);
            self.chromas.push(self.chroma.fold(&self.long.power));
        }
        self.at += HOP;
    }

    /// `None` si le morceau est trop court ou muet.
    pub fn finish(mut self) -> Option<TrackMap> {
        let real = self.samples / HOP;
        self.buf.resize(self.buf.len() + LONG, 0.0);
        while self.frames.len() < real {
            self.frame();
        }
        let fps = self.rate / HOP as f32;
        let loud = self.amps.iter().flatten().copied().fold(0f32, f32::max);
        if (real as f32) < fps * 2.0 || loud < 1e-4 {
            return None;
        }
        let groups = self.flux();
        let total: Vec<f32> = groups.iter().map(|g| g[0] * 1.5 + g[1] + g[2] * 0.7).collect();
        let (guess, steady) = rhythm::tempo(&total, fps, &mut vec![0.0; total.len()]);
        let beats = if guess > 0.0 { rhythm::track(&total, fps * 60.0 / guess) } else { Vec::new() };
        let bpm = match beats[..] {
            [first, .., last] => 60.0 * fps * (beats.len() - 1) as f32 / (last - first) as f32,
            _ => guess,
        };
        let sum = self.chromas.iter().fold([0f32; 12], |mut s, c| {
            s.iter_mut().zip(c).for_each(|(a, b)| *a += b);
            s
        });
        let (key, key_strength) = tonal::key(&sum).unwrap_or((-1, 0.0));
        let downbeat = self.downbeat(&beats, &groups);
        let beats_ms: Vec<u32> = beats.iter().map(|b| self.ms(*b)).collect();
        let sections = self.sections(&beats_ms, downbeat);
        let map = TrackMap {
            version: VERSION,
            duration_ms: (self.samples as f64 / f64::from(self.rate) * 1000.0) as u32,
            bpm,
            steady,
            beats_ms,
            downbeat,
            onsets: self.onsets(&groups),
            seed: self.seed(&sum),
            sections,
            key,
            key_strength,
            wave: self.wave(loud),
        };
        Some(map)
    }

    /// Instant d'une montée vue à la trame `i` : le son entre dans la fenêtre avant son milieu.
    fn ms(&self, i: usize) -> u32 {
        let at = (i * HOP + WIN) as f32 - WIN as f32 * 0.40;
        (at.max(0.0) / self.rate * 1000.0).round() as u32
    }

    /// Montée du son par trame dans les graves, les médiums et les aigus.
    fn flux(&self) -> Vec<[f32; 3]> {
        let of = |hz: f32| ((hz / LOWEST).ln() / (HIGHEST / LOWEST).ln() * BINS as f32).round() as usize;
        let cuts = [0, of(500.0), of(4000.0), BINS];
        (0..self.frames.len())
            .map(|t| {
                let zero = [0.0; BINS];
                let old = if t >= LAG { &self.frames[t - LAG] } else { &zero };
                std::array::from_fn(|g| {
                    let r = cuts[g]..cuts[g + 1];
                    let n = r.len() as f32;
                    r.map(|i| (self.frames[t][i] - old[i]).max(0.0)).sum::<f32>() / n
                })
            })
            .collect()
    }

    fn onsets(&self, groups: &[[f32; 3]]) -> Vec<Onset> {
        let fps = self.rate / HOP as f32;
        let (around, gap) = ((fps * 0.5) as usize, (fps * 0.08) as usize);
        let mut out = Vec::new();
        for g in 0..3 {
            // Moyenne glissante par sommes cumulées.
            let mut sums = vec![0f32];
            groups.iter().for_each(|v| sums.push(sums[sums.len() - 1] + v[g]));
            let mut last = None::<usize>;
            for t in 0..groups.len() {
                let v = groups[t][g];
                let (a, b) = (t.saturating_sub(around), (t + around).min(groups.len()));
                let mean = (sums[b] - sums[a]) / (b - a) as f32;
                let near = &groups[t.saturating_sub(3)..(t + 4).min(groups.len())];
                if v < mean * 1.6 + 0.045 || near.iter().any(|n| n[g] > v) {
                    continue;
                }
                if last.is_some_and(|l| t - l < gap) {
                    continue;
                }
                last = Some(t);
                out.push(self.describe(t, g, v));
            }
        }
        out.sort_by_key(|o| (o.ms, o.band));
        out
    }

    fn describe(&self, t: usize, band: usize, force: f32) -> Onset {
        let zero = [0.0; BINS];
        let old = if t >= LAG { &self.frames[t - LAG] } else { &zero };
        let now = &self.frames[t];
        let later = self.frames.get(t + 9).unwrap_or(&zero);
        let (mut sum, mut at, mut fall) = (0f32, 0f32, 0f32);
        for i in 0..BINS {
            let rise = (now[i] - old[i]).max(0.0);
            sum += rise;
            at += rise * i as f32;
            fall += (now[i] - later[i]).clamp(0.0, rise);
        }
        // Affine l'instant : plus forte hausse de l'énergie fine autour de la trame.
        let k = HOP / FINE;
        let (a, b) = (t * k, ((t + WIN / HOP) * k).min(self.fine.len()));
        let rise = |i: usize| {
            let before = if i >= 2 { self.fine[i - 1] + self.fine[i - 2] } else { 0.0 };
            let after = self.fine[i] + self.fine.get(i + 1).unwrap_or(&0.0);
            (after + 1e-7) / (before + 1e-7)
        };
        let best = (a..b).max_by(|&x, &y| rise(x).total_cmp(&rise(y)));
        // Sans hausse nette, la trame reste la meilleure estimation.
        let ms = best
            .filter(|i| rise(*i) > 2.0)
            .map_or_else(|| self.ms(t), |i| ((i * FINE) as f32 / self.rate * 1000.0).round() as u32);
        Onset {
            ms,
            band: band as u8,
            force: (force * 700.0).min(255.0) as u8,
            height: (at / sum.max(1e-6) / (BINS - 1) as f32 * 255.0) as u8,
            dry: fall > sum * 0.55,
        }
    }

    /// Premier temps de mesure : celui où les graves frappent et où l'accord change.
    fn downbeat(&self, beats: &[usize], groups: &[[f32; 3]]) -> u8 {
        let mut score = [0f32; 4];
        let step = LONG / HOP / 2;
        for (i, b) in beats.iter().enumerate() {
            let near = &groups[b.saturating_sub(1)..(b + 2).min(groups.len())];
            score[i % 4] += near.iter().map(|g| g[0]).fold(0f32, f32::max) * 2.0;
            let c = |d: isize| (*b / step).checked_add_signed(d).and_then(|k| self.chromas.get(k));
            if let (Some(p), Some(n)) = (c(-2), c(1)) {
                score[i % 4] += 0.3 * (1.0 - cosine(p, n));
            }
        }
        (0..4).max_by(|&a, &b| score[a].total_cmp(&score[b])).unwrap_or(0) as u8
    }

    fn sections(&self, beats: &[u32], downbeat: u8) -> Vec<Section> {
        const DIM: usize = 21;
        /// Pas d'une demi-seconde ; chaque côté d'une frontière est jugé sur huit secondes.
        const SIDE: usize = 16;
        let fps = self.rate / HOP as f32;
        let step = (fps / 2.0).round() as usize;
        let mut rows: Vec<[f32; DIM]> = self
            .frames
            .chunks(step)
            .enumerate()
            .map(|(i, f)| {
                let mut r = [0f32; DIM];
                for x in f {
                    for (b, v) in x.iter().enumerate() {
                        r[b / 4] += v / (4 * f.len()) as f32;
                    }
                }
                let c = i * step / (LONG / HOP / 2);
                let mut notes = [0f32; 12];
                for x in self.chromas.iter().skip(c).take((step / (LONG / HOP / 2)).max(1)) {
                    notes.iter_mut().zip(x).for_each(|(a, b)| *a += b);
                }
                let len = notes.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
                r[8..20].iter_mut().zip(notes).for_each(|(a, v)| *a = v / len * 0.35);
                let e = self.amps[i * step..].iter().take(f.len()).flatten().map(|a| a * a).sum::<f32>();
                r[20] = 10.0 * (e / f.len() as f32).max(1e-9).log10();
                r
            })
            .collect();
        let loud: Vec<f32> = rows.iter().map(|r| r[20]).collect();
        // Le volume compte autant qu'une grosse différence de timbre : 12 dB valent 1.
        rows.iter_mut().for_each(|r| r[20] = r[20].max(-60.0) / 12.0);

        let n = rows.len();
        let mean = |a: usize, b: usize| -> [f32; DIM] {
            let mut m = [0f32; DIM];
            rows[a..b].iter().for_each(|r| m.iter_mut().zip(r).for_each(|(x, y)| *x += y));
            m.map(|v| v / (b - a).max(1) as f32)
        };
        let gap = |a: &[f32; DIM], b: &[f32; DIM]| -> f32 {
            a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum::<f32>().sqrt()
        };
        let news: Vec<f32> = (0..n)
            .map(|t| {
                if t < 8 || t + 8 > n {
                    return 0.0;
                }
                gap(&mean(t.saturating_sub(SIDE), t), &mean(t, (t + SIDE).min(n)))
            })
            .collect();
        let avg = news.iter().sum::<f32>() / n.max(1) as f32;
        let dev = (news.iter().map(|v| (v - avg).powi(2)).sum::<f32>() / n.max(1) as f32).sqrt();
        let mut cuts = vec![0usize];
        for t in 1..n {
            let near = &news[t.saturating_sub(12)..(t + 13).min(n)];
            let top = news[t] > (avg + dev * 0.4).max(0.22) && near.iter().all(|v| *v <= news[t]);
            if top && t - cuts[cuts.len() - 1] >= 12 {
                cuts.push(t);
            }
        }
        cuts.push(n);

        let parts: Vec<(usize, usize)> = cuts.windows(2).map(|w| (w[0], w[1])).collect();
        let means: Vec<[f32; DIM]> = parts.iter().map(|(a, b)| mean(*a, *b)).collect();
        let level: Vec<f32> =
            parts.iter().map(|(a, b)| loud[*a..*b].iter().sum::<f32>() / (b - a).max(1) as f32).collect();
        let top = level.iter().copied().fold(f32::MIN, f32::max);
        let low = level.iter().copied().fold(f32::MAX, f32::min).max(top - 24.0);
        // Un morceau égal du début à la fin n'a pas de passage calme.
        let range = (top - low).max(5.0);
        let share = |v: f32| (1.0 - (top - v) / range).clamp(0.0, 1.0);

        let mut kinds: Vec<usize> = Vec::new();
        let mut out = Vec::new();
        for (i, (a, b)) in parts.iter().enumerate() {
            let group = kinds.iter().position(|k| gap(&means[*k], &means[i]) < 0.30).unwrap_or_else(|| {
                kinds.push(i);
                kinds.len() - 1
            });
            let here = share(level[i]);
            let next = level.get(i + 1).map(|v| share(*v));
            let before = i.checked_sub(1).map(|p| share(level[p]));
            let third = ((b - a) / 3).max(1);
            let climb = loud[b - third..*b].iter().sum::<f32>() / third as f32
                - loud[*a..a + third].iter().sum::<f32>() / third as f32;
            let mood = if here > 0.72 {
                Mood::Full
            } else if next.is_some_and(|n| n > here + 0.15) && (climb > 3.0 || here > 0.35) {
                Mood::Rise
            } else if here < 0.40 {
                Mood::Calm
            } else if before.is_some_and(|p| p > here + 0.1) {
                Mood::Release
            } else if next.is_some_and(|n| n > here) {
                Mood::Rise
            } else {
                Mood::Calm
            };
            let raw = (*a * step) as f32 / fps * 1000.0;
            out.push(Section {
                start_ms: if i == 0 { 0 } else { snap(raw as u32, beats, downbeat) },
                mood,
                group: group.min(255) as u8,
                level: (here * 255.0) as u8,
            });
        }
        out.dedup_by_key(|s| s.start_ms);
        out
    }

    fn wave(&self, top: f32) -> Vec<[u8; 3]> {
        let fps = self.rate / HOP as f32;
        let n = (self.amps.len() as f32 / fps * WAVE_RATE).ceil() as usize;
        (0..n)
            .map(|i| {
                let a = (i as f32 / WAVE_RATE * fps) as usize;
                let b =
                    (((i + 1) as f32 / WAVE_RATE * fps) as usize).clamp(a + 1, self.amps.len().max(a + 1));
                std::array::from_fn(|g| {
                    let m = self.amps.get(a..b).unwrap_or(&[]).iter().map(|v| v[g]).fold(0f32, f32::max);
                    (m / top * 255.0).round() as u8
                })
            })
            .collect()
    }

    /// Empreinte grossière du son. Elle ne dépend que de lui.
    fn seed(&self, notes: &[f32; 12]) -> u64 {
        let top = notes.iter().copied().fold(1e-9, f32::max);
        let n = self.frames.len() as f32;
        let color = (0..BINS).map(|b| (self.frames.iter().map(|f| f[b]).sum::<f32>() / n * 32.0) as u8);
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for v in notes.iter().map(|c| (c / top * 16.0) as u8).chain(color) {
            h = (h ^ u64::from(v)).wrapping_mul(0x0100_0000_01b3);
        }
        h ^ h >> 29
    }
}

/// Début de mesure le plus proche, s'il est à moins de deux secondes.
fn snap(ms: u32, beats: &[u32], downbeat: u8) -> u32 {
    let bars = beats.iter().skip(usize::from(downbeat)).step_by(4);
    bars.min_by_key(|b| b.abs_diff(ms)).copied().filter(|b| b.abs_diff(ms) < 2000).unwrap_or(ms)
}

fn cosine(a: &[f32; 12], b: &[f32; 12]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let len = |v: &[f32; 12]| v.iter().map(|x| x * x).sum::<f32>().sqrt();
    dot / (len(a) * len(b)).max(1e-9)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    /// Batterie à `bpm` ; `level` donne la force à chaque instant ; `root` : fréquence de l'accord.
    fn song(bpm: f32, secs: f32, root: f32, level: impl Fn(f32) -> f32) -> Vec<f32> {
        let mut seed = 7u32;
        let beat = 60.0 / bpm;
        (0..(secs * RATE) as usize)
            .map(|i| {
                let t = i as f32 / RATE;
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let n = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
                let p = t % beat;
                let first = ((t / beat) as usize).is_multiple_of(4);
                let kick = (p * 55.0 * TAU).sin() * (-p * 20.0).exp() * if first { 0.8 } else { 0.35 };
                let hat = n * (-p * 80.0).exp() * 0.25;
                let chord: f32 =
                    [1.0, 1.2599, 1.4983].iter().map(|k| (t * root * k * TAU).sin()).sum::<f32>() * 0.08;
                (kick + hat + chord) * level(t)
            })
            .collect()
    }

    fn map(x: &[f32]) -> TrackMap {
        let mut b = Builder::new(RATE);
        x.chunks(4000).for_each(|c| b.push(c));
        b.finish().unwrap()
    }

    #[test]
    fn beats_bars_and_onsets_are_in_place() {
        for bpm in [90.0, 120.0, 150.0] {
            let m = map(&song(bpm, 30.0, 261.63, |_| 1.0));
            assert!((m.bpm - bpm).abs() < 1.0, "{bpm} → {}", m.bpm);
            assert!(m.on_beat(), "{}", m.steady);
            let beat = 60_000.0 / bpm;
            let off = |ms: u32| {
                let r = ms as f32 % beat;
                r.min(beat - r)
            };
            let inside = &m.beats_ms[1..m.beats_ms.len() - 1];
            let worst = inside.iter().map(|b| off(*b)).fold(0f32, f32::max);
            assert!(worst < 22.0, "temps à {worst} ms près");
            let low: Vec<_> = m.onsets.iter().filter(|o| o.band == 0 && o.ms > 100).collect();
            let near = low.iter().filter(|o| off(o.ms) <= 10.0).count();
            assert!(near * 10 >= low.len() * 9, "{near} attaques sur {} à 10 ms près", low.len());
            assert!(low.len() as f32 >= 28_000.0 / beat, "{}", low.len());
            // Premier temps : là où la grosse caisse frappe le plus fort.
            let first = m.beats_ms[usize::from(m.downbeat)] as f32 / beat;
            assert_eq!(first.round() as usize % 4, 0, "{bpm} : {first}");
        }
    }

    #[test]
    fn sections_follow_the_energy() {
        let m = map(&song(120.0, 80.0, 220.0, |t| {
            if t < 20.0 {
                0.06
            } else if t < 40.0 {
                0.06 + (t - 20.0) * 0.022
            } else if t < 64.0 {
                1.0
            } else {
                0.05
            }
        }));
        let at = |s: f64| m.at(s).mood;
        assert_eq!(at(8.0), Mood::Calm, "{:?}", m.sections);
        assert_eq!(at(50.0), Mood::Full, "{:?}", m.sections);
        assert_ne!(at(72.0), Mood::Full, "{:?}", m.sections);
        assert!(m.sections.iter().any(|s| s.start_ms.abs_diff(64_000) < 2500), "{:?}", m.sections);
        let x = m.at(63.0);
        assert!(x.next_in < 4.0 && x.next.is_some(), "{x:?}");
        // Sans contraste, tout le morceau est d'un seul tenant et « plein ».
        let flat = map(&song(120.0, 40.0, 220.0, |_| 1.0));
        assert!(flat.sections.iter().all(|s| s.mood == Mood::Full), "{:?}", flat.sections);
    }

    #[test]
    fn same_sound_same_seed_and_key() {
        let x = song(100.0, 20.0, 261.63, |_| 1.0);
        let (a, b) = (map(&x), map(&x));
        assert_eq!(a, b);
        assert_eq!(tonal::key_name(a.key), "Do majeur");
        assert_ne!(a.seed, map(&song(100.0, 20.0, 311.0, |_| 1.0)).seed);
        assert_eq!(a.wave.len(), 400);
        assert!((a.duration_ms as i32 - 20_000).abs() < 5);
    }

    #[test]
    fn silence_and_scraps_have_no_map() {
        let none = |x: &[f32]| {
            let mut b = Builder::new(RATE);
            b.push(x);
            b.finish().is_none()
        };
        assert!(none(&[]) && none(&[0.5; 3000]) && none(&vec![0.0; 200_000]));
        assert!(!none(
            &vec![f32::NAN; 10].into_iter().chain(song(120.0, 5.0, 220.0, |_| 1.0)).collect::<Vec<_>>()
        ));
        assert_eq!(TrackMap::default().at(12.0), Moment::default());
        assert!(TrackMap::default().nearest_beat(3.0).is_none());
        let m = TrackMap { beats_ms: vec![500, 1000, 1500], ..Default::default() };
        assert_eq!(
            (m.nearest_beat(0.0), m.nearest_beat(1.2), m.nearest_beat(9.0)),
            (Some(0.5), Some(1.0), Some(1.5))
        );
    }
}
