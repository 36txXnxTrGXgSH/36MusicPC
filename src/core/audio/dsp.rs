//! Filtres et égaliseurs.

use std::f64::consts::TAU;
use std::sync::atomic::{AtomicU32, Ordering};

/// Un f32 partagé sans verrou entre l'interface et le rappel audio.
#[derive(Debug, Default)]
pub struct AtomicF32(AtomicU32);

impl AtomicF32 {
    pub fn new(v: f32) -> Self {
        Self(AtomicU32::new(v.to_bits()))
    }
    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
    pub fn set(&self, v: f32) {
        self.0.store(v.to_bits(), Ordering::Relaxed);
    }
}

pub fn db_to_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

pub fn gain_to_db(gain: f32) -> f32 {
    20.0 * gain.max(1e-9).log10()
}

/// Volume perçu : la course du curseur suit l'oreille ; 0 et 1 restent exacts.
pub fn volume_curve(v: f32) -> f32 {
    v.clamp(0.0, 1.0).powi(3)
}

/// Filtre du second ordre, stéréo.
#[derive(Debug, Clone, Copy)]
pub struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [[f64; 2]; 2],
}

impl Default for Biquad {
    fn default() -> Self {
        Self { b: [1.0, 0.0, 0.0], a: [0.0; 2], z: [[0.0; 2]; 2] }
    }
}

impl Biquad {
    fn set(&mut self, b: [f64; 3], a: [f64; 3]) {
        self.b = b.map(|v| v / a[0]);
        self.a = [a[1] / a[0], a[2] / a[0]];
    }

    fn angles(rate: f64, freq: f64, q: f64) -> (f64, f64) {
        let w = TAU * freq.min(rate * 0.45) / rate;
        (w.cos(), w.sin() / (2.0 * q))
    }

    pub fn peaking(&mut self, rate: f64, freq: f64, q: f64, db: f64) {
        let g = 10f64.powf(db / 40.0);
        let (c, al) = Self::angles(rate, freq, q);
        self.set([1.0 + al * g, -2.0 * c, 1.0 - al * g], [1.0 + al / g, -2.0 * c, 1.0 - al / g]);
    }

    pub fn shelf(&mut self, rate: f64, freq: f64, db: f64, high: bool) {
        let g = 10f64.powf(db / 40.0);
        let (c, al) = Self::angles(rate, freq, std::f64::consts::FRAC_1_SQRT_2);
        let (c, s) = (if high { -c } else { c }, 2.0 * g.sqrt() * al);
        let (p, m) = (g + 1.0, g - 1.0);
        let sign = if high { -1.0 } else { 1.0 };
        self.set(
            [g * (p - m * c + s), sign * 2.0 * g * (m - p * c), g * (p - m * c - s)],
            [p + m * c + s, sign * -2.0 * (m + p * c), p + m * c - s],
        );
    }

    pub fn lowpass(&mut self, rate: f64, freq: f64, q: f64) {
        let (c, al) = Self::angles(rate, freq, q);
        let b = (1.0 - c) / 2.0;
        self.set([b, 1.0 - c, b], [1.0 + al, -2.0 * c, 1.0 - al]);
    }

    pub fn highpass(&mut self, rate: f64, freq: f64, q: f64) {
        let (c, al) = Self::angles(rate, freq, q);
        let b = (1.0 + c) / 2.0;
        self.set([b, -1.0 - c, b], [1.0 + al, -2.0 * c, 1.0 - al]);
    }

    pub fn reset(&mut self) {
        self.z = [[0.0; 2]; 2];
    }

    #[inline]
    fn tick(&mut self, ch: usize, x: f64) -> f64 {
        let z = &mut self.z[ch];
        let y = self.b[0] * x + z[0];
        z[0] = self.b[1] * x - self.a[0] * y + z[1];
        z[1] = self.b[2] * x - self.a[1] * y;
        y
    }

    /// Traite un bloc stéréo entrelacé sur place.
    pub fn process(&mut self, block: &mut [f32]) {
        for f in block.as_chunks_mut::<2>().0 {
            f[0] = self.tick(0, f64::from(f[0])) as f32;
            f[1] = self.tick(1, f64::from(f[1])) as f32;
        }
        // Évite les nombres dénormalisés quand le signal s'éteint.
        for v in self.z.iter_mut().flatten() {
            if v.abs() < 1e-20 {
                *v = 0.0;
            }
        }
    }
}

pub const EQ_BANDS: [f32; 10] = [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16_000.0];

/// Préréglages de l'égaliseur, en décibels par bande.
pub const EQ_PRESETS: &[(&str, [f32; 10])] = &[
    ("Neutre", [0.0; 10]),
    ("Graves +", [6.0, 5.0, 4.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("Aigus +", [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.5, 3.0, 4.5, 5.5]),
    ("Voix", [-3.0, -2.0, -1.0, 1.0, 3.0, 4.0, 3.5, 2.0, 0.0, -1.0]),
    ("Rock", [4.5, 3.5, 2.0, 0.0, -1.0, -0.5, 1.0, 2.5, 3.5, 4.0]),
    ("Pop", [-1.0, 0.5, 2.0, 3.0, 2.5, 1.0, 0.0, 0.0, 0.5, 1.0]),
    ("Jazz", [3.0, 2.0, 1.0, 1.5, -1.0, -1.0, 0.0, 1.0, 2.0, 3.0]),
    ("Classique", [3.5, 3.0, 2.0, 1.5, -0.5, -0.5, 0.0, 1.5, 2.5, 3.0]),
    ("Électro", [5.0, 4.5, 2.0, 0.0, -1.5, 1.0, 0.5, 1.5, 4.0, 4.5]),
    ("Hip-hop", [5.0, 4.0, 1.5, 2.5, -1.0, -1.0, 1.0, -0.5, 1.5, 2.5]),
    ("Acoustique", [3.5, 3.0, 2.0, 0.5, 1.0, 1.0, 2.0, 2.5, 2.0, 1.5]),
    ("Nuit (doux)", [-6.0, -4.0, -2.0, 0.0, 1.0, 1.5, 1.0, 0.0, -2.0, -3.0]),
];

/// Égaliseur 10 bandes : une bande à 0 dB n'est pas calculée du tout.
#[derive(Debug, Default)]
pub struct Equalizer {
    bands: [Biquad; 10],
    gains: [f32; 10],
    rate: u32,
}

impl Equalizer {
    pub fn configure(&mut self, rate: u32, gains: [f32; 10]) {
        for (i, band) in self.bands.iter_mut().enumerate() {
            if gains[i] != self.gains[i] || rate != self.rate {
                if gains[i] == 0.0 {
                    band.reset();
                }
                let db = f64::from(gains[i]);
                band.peaking(f64::from(rate), f64::from(EQ_BANDS[i]), 1.41, db);
            }
        }
        self.gains = gains;
        self.rate = rate;
    }

    pub fn process(&mut self, block: &mut [f32]) {
        for (band, _) in self.bands.iter_mut().zip(self.gains).filter(|(_, g)| *g != 0.0) {
            band.process(block);
        }
    }
}

/// Limiteur : inactif tant que rien ne dépasse 0 dBFS.
#[derive(Debug)]
pub struct Limiter {
    gain: f32,
}

impl Default for Limiter {
    fn default() -> Self {
        Self { gain: 1.0 }
    }
}

impl Limiter {
    pub fn process(&mut self, block: &mut [f32], rate: u32) {
        let peak = block.iter().fold(0f32, |m, s| m.max(s.abs()));
        if self.gain >= 1.0 && peak <= 1.0 {
            return;
        }
        let release = 1.0 / (0.15 * rate as f32);
        for f in block.as_chunks_mut::<2>().0 {
            let p = f[0].abs().max(f[1].abs());
            self.gain = (self.gain + release).min(1.0);
            if p * self.gain > 1.0 {
                self.gain = 1.0 / p;
            }
            f[0] *= self.gain;
            f[1] *= self.gain;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(rate: f64, freq: f64, n: usize) -> Vec<f32> {
        (0..n)
            .flat_map(|i| {
                let v = ((i as f64 / rate * freq * TAU).sin() * 0.25) as f32;
                [v, v]
            })
            .collect()
    }
    fn peak(b: &[f32]) -> f32 {
        b[b.len() / 2..].iter().fold(0f32, |m, v| m.max(v.abs()))
    }

    #[test]
    fn neutral_equalizer_is_bit_exact() {
        let mut eq = Equalizer::default();
        eq.configure(48_000, [0.0; 10]);
        let src = sine(48_000.0, 1000.0, 4800);
        let mut out = src.clone();
        eq.process(&mut out);
        Limiter::default().process(&mut out, 48_000);
        assert_eq!(src, out);
    }

    #[test]
    fn band_gain_matches_the_slider() {
        let mut eq = Equalizer::default();
        let mut gains = [0.0; 10];
        gains[5] = 6.0;
        eq.configure(48_000, gains);
        let mut out = sine(48_000.0, 1000.0, 48_000);
        eq.process(&mut out);
        assert!((gain_to_db(peak(&out) / 0.25) - 6.0).abs() < 0.1);
    }

    #[test]
    fn shelves_and_passes() {
        for (high, freq) in [(false, 40.0), (true, 15_000.0)] {
            let mut f = Biquad::default();
            f.shelf(48_000.0, if high { 4000.0 } else { 250.0 }, -12.0, high);
            let mut out = sine(48_000.0, freq, 48_000);
            f.process(&mut out);
            let db = gain_to_db(peak(&out) / 0.25);
            assert!((db + 12.0).abs() < 1.0, "{high} {db}");
        }
        let mut f = Biquad::default();
        f.lowpass(48_000.0, 500.0, 0.7);
        let mut out = sine(48_000.0, 8000.0, 48_000);
        f.process(&mut out);
        assert!(peak(&out) < 0.005);
    }

    #[test]
    fn limiter_never_exceeds_full_scale() {
        let mut out: Vec<f32> = sine(48_000.0, 100.0, 4800).iter().map(|v| v * 10.0).collect();
        Limiter::default().process(&mut out, 48_000);
        assert!(out.iter().all(|v| v.abs() <= 1.0001));
    }
}
