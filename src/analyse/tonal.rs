//! Notes et tonalité.

/// Profils de Krumhansl et Kessler : poids de chaque note dans une tonalité majeure ou mineure.
const MAJOR: [f32; 12] = [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88];
const MINOR: [f32; 12] = [6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17];

const NAMES: [&str; 12] = ["Do", "Do♯", "Ré", "Mi♭", "Mi", "Fa", "Fa♯", "Sol", "La♭", "La", "Si♭", "Si"];

/// Répartit un spectre entre les douze notes.
///
/// Seuls les sommets comptent, à leur fréquence exacte : dans les graves, une case est plus large
/// qu'un demi-ton et la lire telle quelle fausserait la note.
pub struct ChromaMap {
    step: f32,
    first: usize,
    last: usize,
}

impl ChromaMap {
    pub fn new(size: usize, rate: f32) -> Self {
        let step = rate / size as f32;
        Self { step, first: (110.0 / step) as usize, last: (2100.0 / step) as usize }
    }

    pub fn fold(&self, power: &[f32]) -> [f32; 12] {
        let mut out = [0.0; 12];
        let last = self.last.min(power.len().saturating_sub(2));
        if self.first < 1 || last <= self.first {
            return out;
        }
        let top = power[self.first..=last].iter().copied().fold(0f32, f32::max);
        let floor = (top * 1e-4).max(1e-10);
        for k in self.first..=last {
            let (a, b, c) = (power[k - 1], power[k], power[k + 1]);
            if b < floor || b <= a || b < c {
                continue;
            }
            // Sommet de la parabole qui passe par les trois cases, en échelle logarithmique.
            let (la, lb, lc) = ((a + 1e-12).ln(), b.ln(), (c + 1e-12).ln());
            let curve = la - 2.0 * lb + lc;
            let shift = if curve < -1e-6 { ((la - lc) * 0.5 / curve).clamp(-0.5, 0.5) } else { 0.0 };
            let note = 69.0 + 12.0 * ((k as f32 + shift) * self.step / 440.0).log2();
            let off = note - note.round();
            out[note.round() as usize % 12] += (a + b + c).sqrt() * (-off * off * 6.0).exp();
        }
        out
    }
}

/// Tonalité la plus probable : 0 à 11 en majeur, 12 à 23 en mineur, et sa netteté de 0 à 1.
pub fn key(chroma: &[f32; 12]) -> Option<(i32, f32)> {
    let mean = chroma.iter().sum::<f32>() / 12.0;
    if chroma.iter().all(|c| (c - mean).abs() < 1e-6) {
        return None;
    }
    let mut scores = [0f32; 24];
    for (i, s) in scores.iter_mut().enumerate() {
        let (profile, root) = if i < 12 { (&MAJOR, i) } else { (&MINOR, i - 12) };
        let pm = profile.iter().sum::<f32>() / 12.0;
        let (mut xy, mut xx, mut yy) = (0.0, 0.0, 0.0);
        for n in 0..12 {
            let (x, y) = (chroma[(n + root) % 12] - mean, profile[n] - pm);
            xy += x * y;
            xx += x * x;
            yy += y * y;
        }
        *s = xy / (xx * yy).sqrt().max(1e-9);
    }
    let best = (0..24).max_by(|&a, &b| scores[a].total_cmp(&scores[b]))?;
    Some((best as i32, scores[best].clamp(0.0, 1.0)))
}

/// « La mineur ». Vide si la tonalité est inconnue.
pub fn key_name(key: i32) -> String {
    match usize::try_from(key) {
        Ok(k) if k < 12 => format!("{} majeur", NAMES[k]),
        Ok(k) if k < 24 => format!("{} mineur", NAMES[k - 12]),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spectrum::Spectrum;

    pub fn chord(notes: &[i32], rate: f32, n: usize) -> Vec<[f32; 2]> {
        (0..n)
            .map(|i| {
                let t = i as f32 / rate;
                let v: f32 = notes
                    .iter()
                    .flat_map(|m| (1..4).map(move |h| (*m, h)))
                    .map(|(m, h)| {
                        let f = 440.0 * 2f32.powf((m - 69) as f32 / 12.0) * h as f32;
                        (std::f32::consts::TAU * f * t).sin() * 0.12 / (h * h) as f32
                    })
                    .sum();
                [v, v]
            })
            .collect()
    }

    #[test]
    fn chords_give_their_notes_and_key() {
        let map = ChromaMap::new(8192, 48_000.0);
        let mut s = Spectrum::new(8192);
        for (notes, want, name) in [
            ([60, 64, 67], 0, "Do majeur"),
            ([62, 66, 69], 2, "Ré majeur"),
            ([57, 60, 64], 21, "La mineur"),
            ([64, 67, 71], 16, "Mi mineur"),
        ] {
            s.compute(&chord(&notes, 48_000.0, 8192));
            let c = map.fold(&s.power);
            let mut order: Vec<usize> = (0..12).collect();
            order.sort_by(|a, b| c[*b].total_cmp(&c[*a]));
            let mut top = order[..3].to_vec();
            top.sort_unstable();
            let mut expected: Vec<usize> = notes.iter().map(|n| *n as usize % 12).collect();
            expected.sort_unstable();
            assert_eq!(top, expected, "{name}");
            let (k, strength) = key(&c).unwrap();
            assert_eq!((k, key_name(k).as_str()), (want, name));
            assert!(strength > 0.6);
        }
        assert!(key(&[1.0; 12]).is_none() && key_name(-1).is_empty());
    }
}
