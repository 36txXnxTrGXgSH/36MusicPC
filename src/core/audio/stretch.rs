//! Changement de vitesse sans changer la hauteur (WSOLA stéréo).

/// Fenêtre de 40 ms, recouvrement de moitié, recherche de ±10 ms.
#[derive(Debug)]
pub struct Stretch {
    tempo: f64,
    hop: usize,
    search: usize,
    window: Vec<f32>,
    input: Vec<f32>,
    /// Position idéale de la prochaine fenêtre, en trames dans `input`.
    ideal: f64,
    /// Suite naturelle de la dernière fenêtre choisie, en trames.
    natural: Option<usize>,
    tail: Vec<f32>,
}

impl Stretch {
    pub fn new(rate: u32, tempo: f64) -> Self {
        let hop = (rate as usize / 50).max(64);
        let len = hop * 2;
        let window = (0..len)
            .map(|i| {
                let x = (i as f32 + 0.5) / len as f32 * std::f32::consts::PI;
                x.sin().powi(2)
            })
            .collect();
        Self {
            tempo,
            hop,
            search: hop / 2,
            window,
            input: Vec::new(),
            ideal: 0.0,
            natural: None,
            tail: vec![0.0; hop * 2],
        }
    }

    /// Cherche, autour de la position idéale, la fenêtre qui prolonge le mieux la précédente.
    fn best_offset(&self, center: usize, natural: usize) -> usize {
        let step = (self.hop / 240).max(1);
        let from = center.saturating_sub(self.search);
        let to = (center + self.search).min(self.input.len() / 2 - self.hop * 2);
        let score = |pos: usize| {
            let (mut dot, mut energy) = (0f32, 1e-9f32);
            for i in (0..self.hop).step_by(step * 2) {
                let a = self.input[(natural + i) * 2] + self.input[(natural + i) * 2 + 1];
                let b = self.input[(pos + i) * 2] + self.input[(pos + i) * 2 + 1];
                dot += a * b;
                energy += b * b;
            }
            dot / energy.sqrt()
        };
        let mut best = (f32::MIN, center.min(to));
        for pos in (from..=to).step_by(step * 4) {
            let s = score(pos);
            if s > best.0 {
                best = (s, pos);
            }
        }
        let around = best.1;
        for pos in around.saturating_sub(step * 4).max(from)..=(around + step * 4).min(to) {
            let s = score(pos);
            if s > best.0 {
                best = (s, pos);
            }
        }
        best.1
    }

    pub fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        self.input.extend_from_slice(input);
        loop {
            let center = self.ideal as usize;
            let need = (center + self.search).max(self.natural.unwrap_or(0)) + self.hop * 2 + 1;
            if self.input.len() / 2 < need {
                break;
            }
            let pos = self.natural.map_or(center, |n| self.best_offset(center, n));
            for i in 0..self.hop * 2 {
                let w = self.window[i];
                let s = &self.input[(pos + i) * 2..(pos + i) * 2 + 2];
                if i < self.hop {
                    out.push(self.tail[i * 2] + s[0] * w);
                    out.push(self.tail[i * 2 + 1] + s[1] * w);
                } else {
                    self.tail[(i - self.hop) * 2] = s[0] * w;
                    self.tail[(i - self.hop) * 2 + 1] = s[1] * w;
                }
            }
            self.natural = Some(pos + self.hop);
            self.ideal += self.hop as f64 * self.tempo;

            let drop = (self.ideal as usize)
                .saturating_sub(self.search)
                .min(pos + self.hop)
                .min(self.input.len() / 2);
            self.input.drain(..drop * 2);
            self.ideal -= drop as f64;
            self.natural = self.natural.map(|n| n - drop);
        }
    }

    /// Vide ce qui reste en fin de morceau.
    pub fn finish(&mut self, out: &mut Vec<f32>) {
        let silence = vec![0.0; (self.hop * 3 + self.search) * 2];
        self.push(&silence, out);
        self.input.clear();
        self.ideal = 0.0;
        self.natural = None;
        self.tail.fill(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duration_changes_but_pitch_does_not() {
        let rate = 48_000;
        let src: Vec<f32> = (0..rate * 2)
            .flat_map(|i| {
                let v = (i as f32 / rate as f32 * 440.0 * std::f32::consts::TAU).sin() * 0.5;
                [v, v]
            })
            .collect();
        for tempo in [0.5, 0.8, 1.25, 2.0] {
            let mut s = Stretch::new(rate, tempo);
            let mut out = Vec::new();
            for c in src.chunks(4096) {
                s.push(c, &mut out);
            }
            let secs = out.len() as f64 / 2.0 / f64::from(rate);
            assert!((secs - 2.0 / tempo).abs() < 0.12, "{tempo} → {secs}");
            let left: Vec<f32> = out.iter().step_by(2).copied().collect();
            let mid = &left[left.len() / 4..left.len() / 4 + rate as usize / 2];
            let crossings = mid.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
            assert!((217..=223).contains(&crossings), "{tempo} → {crossings}");
            let peak = mid.iter().fold(0f32, |m, v| m.max(v.abs()));
            assert!((0.45..0.55).contains(&peak), "{tempo} → {peak}");
        }
    }
}
