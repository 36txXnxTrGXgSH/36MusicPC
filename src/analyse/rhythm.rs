//! Tempo et temps à partir d'une courbe d'attaques.

/// Tempo par autocorrélation, avec préférence autour de 120, et confiance de 0 à 1.
/// `centered` : brouillon de la taille de `onset` ; rien n'est alloué.
pub fn tempo(onset: &[f32], fps: f32, centered: &mut [f32]) -> (f32, f32) {
    let n = onset.len().min(centered.len());
    if n < 16 {
        return (0.0, 0.0);
    }
    let mean = onset[..n].iter().sum::<f32>() / n as f32;
    for (c, v) in centered.iter_mut().zip(onset) {
        *c = v - mean;
    }
    let x = &centered[..n];
    let corr = |lag: usize| -> f32 {
        if lag == 0 || lag + 8 >= n {
            return 0.0;
        }
        x[lag..].iter().zip(x).map(|(a, b)| a * b).sum::<f32>() / (n - lag) as f32
    };
    let energy = x.iter().map(|v| v * v).sum::<f32>() / n as f32;
    if energy < 1e-9 {
        return (0.0, 0.0);
    }
    let (mut best, mut found) = (0f32, (0f32, 0f32));
    let mut bpm = 60.0;
    while bpm <= 200.0 {
        let lag = fps * 60.0 / bpm;
        // Les multiples de la période confirment la pulsation.
        let score: f32 = (1..=4)
            .map(|k| {
                let l = lag * k as f32;
                let (i, f) = (l as usize, l.fract());
                (corr(i) * (1.0 - f) + corr(i + 1) * f) / k as f32
            })
            .sum();
        let prior = (-0.5 * ((bpm / 120.0f32).log2() / 0.7).powi(2)).exp();
        if score * prior > best {
            best = score * prior;
            found = (bpm, (score / (energy * 2.08)).clamp(0.0, 1.0));
        }
        bpm += 0.5;
    }
    // Le tempo double l'emporte si les attaques y sont presque aussi régulières.
    let at = |bpm: f32| corr((fps * 60.0 / bpm).round() as usize);
    if found.0 > 0.0 && found.0 <= 100.0 && at(found.0 * 2.0) > at(found.0) * 0.85 {
        found.0 *= 2.0;
    }
    found
}

/// Suite de temps qui passe au mieux par les attaques tout en gardant l'écart `period`
/// (programmation dynamique d'Ellis). Indices de trames, croissants.
pub fn track(onset: &[f32], period: f32) -> Vec<usize> {
    let n = onset.len();
    if period < 4.0 || n < period as usize * 4 {
        return Vec::new();
    }
    let mean = onset.iter().sum::<f32>() / n as f32;
    let dev = (onset.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / n as f32).sqrt().max(1e-6);
    const TIGHT: f32 = 120.0;
    let (near, far) = ((period * 0.5) as usize, (period * 2.0) as usize);
    let cost: Vec<f32> =
        (0..=far).map(|d| if d < near { 0.0 } else { TIGHT * (d as f32 / period).ln().powi(2) }).collect();
    let mut score = vec![0f32; n];
    let mut from = vec![usize::MAX; n];
    for t in 0..n {
        let mut best = (0.0, usize::MAX);
        for d in near.max(1)..=far.min(t) {
            let s = score[t - d] - cost[d];
            if s > best.0 {
                best = (s, t - d);
            }
        }
        score[t] = onset[t] / dev + best.0;
        from[t] = best.1;
    }
    // Départ depuis le meilleur total des deux dernières périodes.
    let tail = n.saturating_sub(far);
    let Some(mut t) = (tail..n).max_by(|&a, &b| score[a].total_cmp(&score[b])) else { return Vec::new() };
    let mut out = Vec::new();
    loop {
        out.push(t);
        if from[t] == usize::MAX {
            break;
        }
        t = from[t];
    }
    out.reverse();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pulses(fps: f32, bpm: f32, secs: f32, start: f32) -> Vec<f32> {
        let mut v = vec![0.02; (fps * secs) as usize];
        let mut t = start;
        while t < secs {
            if let Some(x) = v.get_mut((t * fps).round() as usize) {
                *x = 1.0;
            }
            t += 60.0 / bpm;
        }
        v
    }

    #[test]
    fn finds_tempo_and_places_beats() {
        for bpm in [76.0, 100.0, 128.0, 174.0] {
            let fps = 86.13;
            let o = pulses(fps, bpm, 30.0, 0.4);
            let (found, sure) = tempo(&o, fps, &mut vec![0.0; o.len()]);
            assert!((found - bpm).abs() < 1.5, "{bpm} → {found}");
            assert!(sure > 0.3, "{sure}");
            let beats = track(&o, fps * 60.0 / found);
            let hits = beats.iter().filter(|b| o[**b] > 0.5).count();
            assert!(hits as f32 > beats.len() as f32 * 0.9 && beats.len() as f32 > 28.0 * bpm / 60.0);
        }
        assert_eq!(tempo(&[0.0; 800], 86.0, &mut [0.0; 800]).0, 0.0);
    }
}
