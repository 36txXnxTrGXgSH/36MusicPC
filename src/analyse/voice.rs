//! Repère la voix pour l'écarter : les animations suivent les instruments.
//!
//! Aucun modèle : deux indices la trahissent. Elle est presque toujours au centre de l'image stéréo, et
//! sa hauteur glisse sans cesse, quand un instrument tient ses notes. Les poids viennent d'une
//! régression sur des titres dont la version chantée et l'instrumentale ont été comparées instant par
//! instant : 88 % des instants bien classés. C'est un filtre, pas une séparation des sources.

/// Points du spectre comparé, dix cents chacun, à partir de `FIRST` Hz : trois octaves.
const POINTS: usize = 360;
const FIRST: f32 = 400.0;
/// Écart entre les deux spectres comparés, en appels, et plus grand glissement cherché.
const BACK: usize = 3;
const REACH: usize = 6;
/// Durée de l'oubli des mesures, en secondes.
const MEMORY: f32 = 0.6;
/// Durée conseillée entre deux appels, en secondes.
pub const EVERY: f32 = 0.022;

pub struct Voice {
    points: Vec<(usize, f32)>,
    past: [[f32; POINTS]; BACK],
    line: [f32; POINTS],
    sums: [f32; POINTS + 1],
    calls: usize,
    /// Cases des limites : médiums, tout, puis trois bandes de timbre.
    mid: [usize; 2],
    all: [usize; 2],
    parts: [usize; 4],
    /// Moyennes : glissement, part de trames qui glissent, centre, médiums, ressemblance, puis deux
    /// pentes du timbre et leurs carrés.
    mean: [f32; 9],
    /// De 0 (instruments seuls) à 1 (voix au premier plan).
    pub presence: f32,
}

impl Voice {
    /// `size` : longueur de la fenêtre des spectres reçus.
    pub fn new(size: usize, rate: f32) -> Self {
        let step = rate / size as f32;
        let last = size / 2 - 1;
        let bin = |hz: f32| ((hz / step) as usize).clamp(1, last);
        let points = (0..POINTS).map(|i| {
            let k = (FIRST * 2f32.powf(i as f32 / 120.0) / step).min(last as f32 - 1.0);
            (k as usize, k.fract())
        });
        Self {
            points: points.collect(),
            past: [[0.0; POINTS]; BACK],
            line: [0.0; POINTS],
            sums: [0.0; POINTS + 1],
            calls: 0,
            mid: [bin(300.0), bin(3400.0)],
            all: [bin(30.0), bin(10_000.0)],
            parts: [300.0, 700.0, 1400.0, 2600.0].map(bin),
            mean: [0.0; 9],
            presence: 0.0,
        }
    }

    /// `mid` et `side` : énergies de la somme et de la différence des deux voies, par case.
    pub fn hear(&mut self, mid: &[f32], side: &[f32], dt: f32) -> f32 {
        let sum = |p: &[f32], r: [usize; 2]| p[r[0]..r[1]].iter().sum::<f32>();
        let centre = |k: usize| (mid[k] - side[k]).max(0.0) + mid[k] * 0.01;
        let (whole, m, s) = (sum(mid, self.all), sum(mid, self.mid), sum(side, self.mid));
        if whole < 1e-7 {
            self.presence *= (-dt * 4.0).exp();
            return self.presence;
        }
        // Logarithmes ramenés à leur entourage : restent les sommets, donc la hauteur des notes.
        let mut top = f32::MIN;
        for (l, (k, f)) in self.line.iter_mut().zip(&self.points) {
            *l = (centre(*k) * (1.0 - f) + centre(k + 1) * f + 1e-10).ln();
            top = top.max(*l);
        }
        for i in 0..POINTS {
            self.line[i] = self.line[i].max(top - 9.0);
            self.sums[i + 1] = self.sums[i] + self.line[i];
        }
        for i in 0..POINTS {
            let (a, b) = (i.saturating_sub(40), (i + 41).min(POINTS));
            self.line[i] -= (self.sums[b] - self.sums[a]) / (b - a) as f32;
        }
        let old = &self.past[self.calls % BACK];
        let near = &self.line[REACH..POINTS - REACH];
        let own = near.iter().map(|v| v * v).sum::<f32>();
        let (mut shift, mut alike) = (0f32, 0f32);
        for d in 0..=2 * REACH {
            let then = &old[d..d + near.len()];
            let (mut xy, mut yy) = (0f32, 1e-6f32);
            for (a, b) in near.iter().zip(then) {
                xy += a * b;
                yy += b * b;
            }
            let v = xy / (own * yy).sqrt().max(1e-6);
            if v > alike {
                (alike, shift) = (v, d.abs_diff(REACH) as f32);
            }
        }
        self.past[self.calls % BACK] = self.line;
        self.calls += 1;
        let part = |i: usize| {
            let r = self.parts[i]..self.parts[i + 1];
            10.0 * (r.map(centre).sum::<f32>() + 1e-9).log10()
        };
        let (a, b, c) = (part(0), part(1), part(2));
        // Un enregistrement en mono est tout entier au centre : cet indice ne dit alors rien.
        let middle = if s < m * 1e-4 { 0.55 } else { ((m - s).max(0.0) + m * 0.01) / (m + s) };
        let now = [
            shift * alike,
            f32::from(shift >= 1.0 && alike > 0.4),
            middle,
            (m / whole).min(1.0),
            alike,
            b - a,
            c - b,
            (b - a).powi(2),
            (c - b).powi(2),
        ];
        let k = if self.calls <= BACK { 1.0 } else { (dt / MEMORY).min(1.0) };
        self.mean.iter_mut().zip(now).for_each(|(m, v)| *m += (v - *m) * k);
        let m = &self.mean;
        let vary = |i: usize| (m[i + 2] - m[i] * m[i]).max(0.0).sqrt();
        let z = -5.106 + 2.822 * m[0] + 4.583 * m[1] + 8.319 * m[2] - 1.636 * m[3]
            + 0.168 * (vary(5) + vary(6))
            - 1.210 * m[4];
        self.presence = 1.0 / (1.0 + (-z).exp());
        self.presence
    }
}

/// Emprise de la voix sur une fréquence, de 0 à 0,95 : rien dans les graves, où sont la grosse caisse
/// et la basse, ni dans l'extrême aigu. La part laissée aux instruments vaut un moins cette emprise,
/// multipliée par la présence de la voix et par la part du son qui se trouve au centre.
pub fn reach(hz: f32) -> f32 {
    0.95 * (hz / 150.0).log2().clamp(0.0, 1.0) * (9000.0 / hz).log2().clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spectrum::Spectrum;
    use std::f32::consts::TAU;

    const RATE: f32 = 22_050.0;

    /// Présence moyenne sur un son fabriqué, une fois la mesure installée.
    fn presence(secs: f32, f: impl Fn(f32) -> [f32; 2]) -> f32 {
        let (mut a, mut b) = (Spectrum::new(4096), Spectrum::new(4096));
        let mut v = Voice::new(4096, RATE);
        let x: Vec<[f32; 2]> = (0..(secs * RATE) as usize).map(|i| f(i as f32 / RATE)).collect();
        let (mut sum, mut n) = (0.0, 0.0);
        for (i, w) in x.windows(4096).step_by(512).enumerate() {
            a.compute_mono(&w.iter().map(|f| (f[0] + f[1]) * 0.5).collect::<Vec<_>>());
            b.compute_mono(&w.iter().map(|f| (f[0] - f[1]) * 0.5).collect::<Vec<_>>());
            let p = v.hear(&a.power, &b.power, 512.0 / RATE);
            assert!((0.0..=1.0).contains(&p));
            if i > 80 {
                (sum, n) = (sum + p, n + 1.0);
            }
        }
        sum / n
    }

    #[test]
    fn a_gliding_centred_tone_is_a_voice_and_held_wide_notes_are_not() {
        // Une voix : harmoniques au centre, dont la hauteur ondule comme un vibrato.
        let sung = |t: f32| {
            let phase = 220.0 * t + 1.6 * (t * 5.5 * TAU).sin();
            (1..14).map(|k| (phase * k as f32 * TAU).sin() / k as f32).sum::<f32>() * 0.2
        };
        // Des nappes : notes tenues, différentes à gauche et à droite.
        let pads = |t: f32| {
            let side = |r: f32| (1..9).map(|k| (r * t * k as f32 * TAU).sin() / k as f32).sum::<f32>() * 0.12;
            [side(261.6) + side(392.0), side(329.6) + side(523.2)]
        };
        let voice = presence(6.0, |t| pads(t).map(|p| p * 0.2 + sung(t)));
        let alone = presence(6.0, pads);
        assert!(voice > 0.7 && alone < 0.3, "voix {voice}, instruments {alone}");
    }

    #[test]
    fn the_bass_is_never_touched() {
        assert!(reach(60.0) == 0.0 && reach(150.0) == 0.0 && reach(9500.0) == 0.0);
        assert!((reach(1000.0) - 0.95).abs() < 1e-6 && (0.2..0.8).contains(&reach(220.0)));
    }

    #[test]
    fn silence_has_no_voice() {
        assert!(presence(3.0, |_| [0.0; 2]) < 0.05);
    }
}
