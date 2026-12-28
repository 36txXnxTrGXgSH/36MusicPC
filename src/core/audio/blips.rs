//! Sons des jeux et du calage, fabriqués sur place et posés sur la musique. Aucune allocation
//! pendant l'écoute.

use super::dsp::{AtomicF32, Biquad};
use super::mixer::micros;
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// Un son bref.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    Tap,
    /// Étape d'un glissé, tour de roue.
    Soft,
    /// Corde étouffée d'une fausse note.
    Wrong,
    /// Tambour : centre et bord.
    Center,
    Rim,
    /// Foule contente, foule déçue.
    Cheer,
    Boo,
}

const SOUNDS: usize = 7;
/// Durée de chaque son, en secondes.
const LONG: [f32; SOUNDS] = [0.05, 0.04, 0.16, 0.2, 0.08, 1.9, 1.1];

#[derive(Debug, Default)]
pub struct Blips {
    asked: [AtomicU32; SOUNDS],
    /// Augmenter ce nombre étouffe la musique un court instant.
    dull: AtomicU32,
    /// Fin du dernier son demandé, selon `micros`.
    until: AtomicU64,
    /// Écho de salle sur la musique, de 0 à 1.
    pub hall: AtomicF32,
    /// Vibrato sur la musique, de 0 à 1 : sa hauteur monte et descend.
    pub bend: AtomicF32,
    /// Écart entre deux battements du métronome, en millisecondes ; zéro : aucun.
    pub metronome: AtomicU32,
    /// Instant du dernier battement, selon `micros`, sur la même horloge que la position de lecture.
    pub beat_at: AtomicU64,
}

impl Blips {
    pub fn ask(&self, s: Sound) {
        self.asked[s as usize].fetch_add(1, Ordering::Relaxed);
        let end = micros() + (LONG[s as usize] * 1e6) as u64 + 200_000;
        self.until.fetch_max(end, Ordering::Relaxed);
    }

    /// Vrai tant qu'un son se fait entendre : la sortie doit rester ouverte.
    pub fn sounding(&self) -> bool {
        self.metronome.load(Ordering::Relaxed) > 0 || self.until.load(Ordering::Relaxed) > micros()
    }

    pub fn dull(&self) {
        self.dull.fetch_add(1, Ordering::Relaxed);
    }
}

/// Écho de salle : quatre boucles par oreille, puis deux passes qui les mélangent.
struct Hall {
    loops: [[Line; 4]; 2],
    passes: [[Line; 2]; 2],
    wet: f32,
}

#[derive(Default)]
struct Line {
    buf: Vec<f32>,
    at: usize,
    soft: f32,
}

impl Line {
    /// Place pour 192 kHz, au plus long.
    fn new(ms: f32) -> Self {
        Self { buf: vec![0.0; (ms * 192.0) as usize + 1], at: 0, soft: 0.0 }
    }

    fn comb(&mut self, x: f32, len: usize) -> f32 {
        let y = self.buf[self.at];
        self.soft += (y - self.soft) * 0.6;
        self.buf[self.at] = x + self.soft * 0.8;
        self.at = (self.at + 1) % len;
        y
    }

    fn pass(&mut self, x: f32, len: usize) -> f32 {
        let old = self.buf[self.at];
        self.buf[self.at] = x + old * 0.5;
        self.at = (self.at + 1) % len;
        old - x
    }
}

const LOOPS: [f32; 4] = [25.3, 29.0, 32.2, 35.3];
const PASSES: [f32; 2] = [5.0, 12.6];
/// Décalage de l'oreille droite.
const SPREAD: f32 = 0.52;

impl Default for Hall {
    fn default() -> Self {
        let ear = |e: usize| e as f32 * SPREAD;
        Self {
            loops: std::array::from_fn(|e| LOOPS.map(|ms| Line::new(ms + ear(e)))),
            passes: std::array::from_fn(|e| PASSES.map(|ms| Line::new(ms + ear(e)))),
            wet: 0.0,
        }
    }
}

impl Hall {
    fn process(&mut self, out: &mut [f32], rate: u32, target: f32) {
        if target == 0.0 && self.wet < 1e-3 {
            self.wet = 0.0;
            return;
        }
        let k = rate.min(192_000) as f32 / 1000.0;
        let size = |ms: f32, e: usize| (((ms + e as f32 * SPREAD) * k) as usize).max(1);
        for f in out.as_chunks_mut::<2>().0 {
            self.wet += (target - self.wet) * 6.0 / rate as f32;
            let x = (f[0] + f[1]) * 0.09 * target.max(0.0);
            for (e, s) in f.iter_mut().enumerate() {
                let mut y = 0.0;
                for (l, ms) in self.loops[e].iter_mut().zip(LOOPS) {
                    y += l.comb(x, size(ms, e));
                }
                for (l, ms) in self.passes[e].iter_mut().zip(PASSES) {
                    y = l.pass(y, size(ms, e));
                }
                *s = (*s + y * self.wet).clamp(-1.0, 1.0);
            }
        }
    }
}

/// Vibrato : un retard qui s'allonge et se raccourcit. Il part de zéro et y revient, la musique ne
/// saute donc pas.
struct Bend {
    buf: Vec<[f32; 2]>,
    at: usize,
    depth: f32,
    turn: f32,
}

/// Retard le plus long en secondes, et ondulations par seconde : un demi-ton environ.
const SWAY: f32 = 0.003;
const TURNS: f32 = 5.5;

impl Default for Bend {
    fn default() -> Self {
        // Place pour 384 kHz.
        Self { buf: vec![[0.0; 2]; 1200], at: 0, depth: 0.0, turn: 0.0 }
    }
}

impl Bend {
    fn process(&mut self, out: &mut [f32], rate: u32, target: f32) {
        if target <= 0.0 && self.depth == 0.0 {
            return;
        }
        let (rate, len) = (rate as f32, self.buf.len());
        let step = 1.0 / (rate * 0.08);
        for f in out.as_chunks_mut::<2>().0 {
            if self.depth == 0.0 {
                self.turn = 0.0;
            }
            self.depth += (target.clamp(0.0, 1.0) - self.depth).clamp(-step, step);
            self.turn = (self.turn + TURNS / rate).fract();
            self.buf[self.at] = *f;
            let sway = 0.5 - 0.5 * (self.turn * TAU).cos();
            let late = (SWAY * rate * self.depth * sway).min(len as f32 - 2.0);
            let (whole, part) = (late as usize, late.fract());
            let a = self.buf[(self.at + len - whole) % len];
            let b = self.buf[(self.at + len - whole - 1) % len];
            *f = [0, 1].map(|c| if part == 0.0 { a[c] } else { a[c] + (b[c] - a[c]) * part });
            self.at = (self.at + 1) % len;
        }
    }
}

/// Lecteur de ces sons, dans le mélangeur.
pub(super) struct Voice {
    seen: [u32; SOUNDS],
    /// Âge de chaque son en trames ; `u32::MAX` : il se tait.
    age: [u32; SOUNDS],
    dull: u32,
    /// Trames d'étouffement restantes.
    muffled: u32,
    low: Biquad,
    low_rate: u32,
    bend: Bend,
    hall: Hall,
    noise: u32,
    breath: [f32; 2],
    /// Trames avant le prochain battement, et âge du dernier.
    beat: u32,
    click: u32,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            seen: [0; SOUNDS],
            age: [u32::MAX; SOUNDS],
            dull: 0,
            muffled: 0,
            low: Biquad::default(),
            low_rate: 0,
            bend: Bend::default(),
            hall: Hall::default(),
            noise: 0x9E37_79B9,
            breath: [0.0; 2],
            beat: 0,
            click: u32::MAX,
        }
    }
}

impl Voice {
    /// Pose les sons sur `out`, en stéréo entrelacée.
    pub fn play(&mut self, blips: &Blips, out: &mut [f32], rate: u32) {
        let rate = rate.max(8000);
        self.bend.process(out, rate, blips.bend.get());
        self.muffle(blips, out, rate);
        self.hall.process(out, rate, blips.hall.get());
        self.metronome(blips, out, rate);
        for (i, asked) in blips.asked.iter().enumerate() {
            let n = asked.load(Ordering::Relaxed);
            if n != self.seen[i] {
                (self.seen[i], self.age[i]) = (n, 0);
            }
        }
        for (i, long) in LONG.into_iter().enumerate() {
            if self.age[i] == u32::MAX {
                continue;
            }
            let last = (long * rate as f32) as u32;
            for f in out.as_chunks_mut::<2>().0 {
                let s = self.sample(i, self.age[i] as f32 / rate as f32, long);
                *f = f.map(|v| (v + s).clamp(-1.0, 1.0));
                self.age[i] += 1;
                if self.age[i] > last {
                    self.age[i] = u32::MAX;
                    break;
                }
            }
        }
    }

    fn sample(&mut self, i: usize, t: f32, long: f32) -> f32 {
        // Bruit blanc (xorshift).
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        let noise = self.noise as f32 / u32::MAX as f32 * 2.0 - 1.0;
        let tone = |hz: f32| (t * hz * TAU).sin();
        match i {
            0 => tone(1250.0) * (-t * 160.0).exp() * 0.28,
            1 => tone(2100.0) * (-t * 220.0).exp() * 0.16,
            2 => (tone(98.0) + tone(155.0) * 0.6 + noise * 0.35) * (-t * 34.0).exp() * 0.3,
            // La hauteur tombe : une peau qui se détend.
            3 => ((t * 88.0 + 2.2 * (1.0 - (-t * 30.0).exp())) * TAU).sin() * (-t * 20.0).exp() * 0.5,
            4 => (tone(880.0) * 0.6 + noise * 0.4) * (-t * 75.0).exp() * 0.35,
            _ => {
                // Une foule : un souffle filtré, qui enfle puis retombe.
                let (cut, floor, level) = if i == 5 { (0.16, 0.05, 0.5) } else { (0.035, 0.006, 0.9) };
                self.breath[0] += (noise - self.breath[0]) * cut;
                self.breath[1] += (self.breath[0] - self.breath[1]) * floor;
                let shape = (t / long * std::f32::consts::PI).sin().max(0.0).powf(0.7);
                let waves = 0.75 + 0.25 * tone(if i == 5 { 6.3 } else { 2.1 });
                (self.breath[0] - self.breath[1]) * shape * waves * level
            }
        }
    }

    /// Étouffe la musique : la corde de la note manquée ne sonne pas.
    fn muffle(&mut self, blips: &Blips, out: &mut [f32], rate: u32) {
        let n = blips.dull.load(Ordering::Relaxed);
        if n != self.dull {
            (self.dull, self.muffled) = (n, rate / 4);
        }
        if self.muffled == 0 {
            return;
        }
        if self.low_rate != rate {
            self.low_rate = rate;
            self.low.lowpass(f64::from(rate), 520.0, 0.7);
        }
        let mut wet = [0.0; 512];
        for part in out.chunks_mut(512) {
            let wet = &mut wet[..part.len()];
            wet.copy_from_slice(part);
            self.low.process(wet);
            for (o, w) in part.as_chunks_mut::<2>().0.iter_mut().zip(wet.as_chunks::<2>().0) {
                // Entrée en 5 ms, sortie sur la dernière moitié.
                let left = self.muffled as f32 / rate as f32;
                let k = ((0.25 - left) * 200.0).min(left * 8.0).clamp(0.0, 1.0);
                (0..2).for_each(|c| o[c] += (w[c] - o[c]) * k);
                self.muffled = self.muffled.saturating_sub(1);
            }
        }
    }

    fn metronome(&mut self, blips: &Blips, out: &mut [f32], rate: u32) {
        let period = blips.metronome.load(Ordering::Relaxed) * (rate / 1000);
        if period == 0 {
            self.beat = 0;
            if self.click == u32::MAX {
                return;
            }
        }
        let frames = out.len() / 2;
        for (i, f) in out.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            if period > 0 {
                if self.beat == 0 {
                    (self.beat, self.click) = (period, 0);
                    // La position de lecture vaut, en moyenne, le milieu du dernier bloc rendu.
                    let shift = (i as f64 - frames as f64 / 2.0) / f64::from(rate) * 1e6;
                    blips.beat_at.store((micros() as f64 + shift).max(1.0) as u64, Ordering::Release);
                }
                self.beat -= 1;
            }
            if self.click != u32::MAX {
                let t = self.click as f32 / rate as f32;
                let s = (t * 1800.0 * TAU).sin() * (-t * 160.0).exp() * 0.28;
                *f = f.map(|v| (v + s).clamp(-1.0, 1.0));
                self.click = if self.click > rate / 20 { u32::MAX } else { self.click + 1 };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Sound; SOUNDS] =
        [Sound::Tap, Sound::Soft, Sound::Wrong, Sound::Center, Sound::Rim, Sound::Cheer, Sound::Boo];

    #[test]
    fn every_sound_is_heard_then_stops() {
        for rate in [44_100, 192_000] {
            for s in ALL {
                let (mut v, b) = (Voice::default(), Blips::default());
                let mut out = vec![0.0; 2048];
                v.play(&b, &mut out, rate);
                assert!(out.iter().all(|x| *x == 0.0));
                b.ask(s);
                let mut peak = 0f32;
                for _ in 0..(rate as usize * 2 / 1024) {
                    out.fill(0.0);
                    v.play(&b, &mut out, rate);
                    peak = out.iter().fold(peak, |p, x| p.max(x.abs()));
                }
                assert!((0.04..0.7).contains(&peak), "{s:?} à {rate} : {peak}");
                out.fill(0.0);
                v.play(&b, &mut out, rate);
                assert!(out.iter().all(|x| *x == 0.0), "{s:?} ne s'arrête pas");
            }
        }
    }

    #[test]
    fn a_missed_note_dulls_the_music_for_a_moment() {
        let tone = |i: usize| (i as f32 * 5000.0 / 48_000.0 * TAU).sin() * 0.5;
        let music = |n: usize| (0..n).flat_map(|i| [tone(i); 2]).collect::<Vec<_>>();
        let power = |s: &[f32]| s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32;
        let (mut v, b) = (Voice::default(), Blips::default());
        b.dull();
        let mut out = music(48_000);
        v.play(&b, &mut out, 48_000);
        let clean = music(48_000);
        assert!(power(&out[4000..8000]) < power(&clean[4000..8000]) * 0.05);
        assert_eq!(out[48_000..], clean[48_000..], "la musique redevient intacte");
    }

    #[test]
    fn the_vibrato_sways_the_pitch_without_a_jump() {
        for rate in [44_100_u32, 192_000] {
            let hz = 440.0;
            let music = |from: usize, n: usize| -> Vec<f32> {
                (from..from + n)
                    .flat_map(|i| {
                        [(i as f64 * hz / f64::from(rate) * std::f64::consts::TAU).sin() as f32 * 0.5; 2]
                    })
                    .collect()
            };
            let second = rate as usize;
            let (mut v, b) = (Voice::default(), Blips::default());
            let mut heard = Vec::new();
            for (i, bend) in [0.0, 1.0, 0.0].into_iter().enumerate() {
                b.bend.set(bend);
                let mut out = music(i * second, second);
                out.chunks_mut(1024).for_each(|part| v.play(&b, part, rate));
                heard.extend(out);
            }
            let left: Vec<f32> = heard.as_chunks::<2>().0.iter().map(|f| f[0]).collect();
            // Hauteur lue entre deux passages par zéro.
            let up: Vec<f64> = (1..left.len())
                .filter(|i| left[i - 1] < 0.0 && left[*i] >= 0.0)
                .map(|i| i as f64 - f64::from(left[i] / (left[i] - left[i - 1])))
                .collect();
            let pitch = |from: usize, to: usize| {
                let (from, to) = (from as f64, to as f64);
                up.windows(2)
                    .filter(|w| w[0] > from && w[1] < to)
                    .map(|w| f64::from(rate) / (w[1] - w[0]) / hz)
                    .fold((f64::MAX, 0.0), |(a, b): (f64, f64), x| (a.min(x), b.max(x)))
            };
            let (low, high) = pitch(second + second / 5, 2 * second);
            assert!((0.92..0.96).contains(&low) && (1.04..1.08).contains(&high), "{rate} : {low} à {high}");
            // Aucun claquement : jamais plus raide que la musique elle-même.
            let steep = (hz / f64::from(rate) * std::f64::consts::TAU * 0.5 * 1.1) as f32;
            assert!(left.windows(2).all(|w| (w[1] - w[0]).abs() < steep));
            let clean = music(0, 3 * second);
            assert_eq!(heard[..2 * second], clean[..2 * second], "sans vibrato, rien ne change");
            assert_eq!(heard[5 * second..], clean[5 * second..], "la musique redevient intacte");
        }
    }

    #[test]
    fn the_hall_lingers_then_leaves_the_sound_untouched() {
        let (mut v, b) = (Voice::default(), Blips::default());
        b.hall.set(1.0);
        let mut out = vec![0.0; 96_000];
        out[20_000..20_400].fill(0.8);
        v.play(&b, &mut out, 48_000);
        let late = out[24_000..60_000].iter().fold(0f32, |p, x| p.max(x.abs()));
        assert!((0.01..0.5).contains(&late), "{late}");
        b.hall.set(0.0);
        (0..4).for_each(|_| v.play(&b, &mut vec![0.0; 96_000], 48_000));
        let mut out = vec![0.25; 4096];
        v.play(&b, &mut out, 48_000);
        assert!(out.iter().all(|x| *x == 0.25));
    }
}
