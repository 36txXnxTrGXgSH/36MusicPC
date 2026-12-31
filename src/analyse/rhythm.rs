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

/// Durée jugée d'un bloc pour la confiance, et pas entre deux jugements, en secondes.
pub const JUDGED: f32 = 10.0;
pub const EVERY: f32 = 5.0;

/// Confiance dans la grille, tranche par tranche, de 0 à 1 : au-dessus de `map::SURE` on la suit, en
/// dessous on suit les événements. Quatre indices :
/// - le relief : une bande au moins (graves, médiums, aigus ou toutes) frappe plus fort sur les temps
///   qu'ailleurs, 3 fois la moyenne ou davantage ;
/// - l'avance sur deux grilles arbitraires, plus lente et plus rapide : quand le hasard fait aussi bien,
///   le tempo trouvé ne vaut rien ;
/// - la clarté : le son se répète à cette cadence (autocorrélation) ;
/// - l'accord avec la batterie (`fit`, de 0 à 1).
///
/// `curves` : attaques de toutes les bandes puis des graves, médiums et aigus. `None` pour un passage
/// trop calme pour en juger.
pub fn trust(
    curves: [&[f32]; 4],
    beats: &[usize],
    fps: f32,
    fit: impl Fn(usize, usize) -> f32,
) -> Vec<Option<f32>> {
    // Les aigus ressortent toujours davantage : un charleston est bref, entouré de silence.
    const USUAL: [f32; 4] = [0.0, 0.0, 0.0, 1.5];
    let onset = curves[0];
    let (len, step) = ((fps * JUDGED) as usize, (fps * EVERY) as usize);
    let count = (onset.len() / step.max(1)).max(1);
    let [first, .., last] = beats else { return vec![Some(0.0); count] };
    let period = (last - first) as f32 / (beats.len() - 1) as f32;
    let others = [0.84, 1.19].map(|k| track(onset, period * k));
    let relief = |beats: &[usize], a: usize, b: usize| {
        let inside = &beats[beats.partition_point(|x| *x <= a)..beats.partition_point(|x| x + 2 < b)];
        let of = |(c, usual): (&&[f32], f32)| {
            let top = |x: &usize| c[x - 1..x + 2].iter().copied().fold(0f32, f32::max);
            let mean = c[a..b].iter().sum::<f32>() / (b - a) as f32;
            inside.iter().map(top).sum::<f32>() / inside.len().max(1) as f32 / mean.max(2e-3) - usual
        };
        curves.iter().zip(USUAL).map(of).fold(0f32, f32::max)
    };
    let judge = |a: usize| {
        // La dernière tranche recule pour garder toute sa durée.
        let b = (a + len).min(onset.len());
        let a = b.saturating_sub(len);
        let w = &onset[a..b];
        let n = w.len().max(1) as f32;
        let mean = w.iter().sum::<f32>() / n;
        let energy = w.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / n;
        if energy < 1e-7 {
            return None;
        }
        let corr = |lag: usize| {
            w[lag..].iter().zip(w).map(|(x, y)| (x - mean) * (y - mean)).sum::<f32>() / n / energy
        };
        let near = |k: f32| {
            let l = period * k;
            let lags = (l * 0.985) as usize..=(l * 1.015) as usize + 1;
            lags.filter(|l| *l * 2 < w.len()).map(corr).fold(0f32, f32::max)
        };
        let clear = (near(1.0) + near(2.0) + near(4.0)) / 3.0;
        let own = relief(beats, a, b);
        let chance = others.iter().map(|o| relief(o, a, b)).fold(0.5, f32::max);
        // Poids réglés sur 73 morceaux de tous styles.
        let z =
            2.0 * (own.min(3.9) - 3.2) + 8.0 * (own / chance - 1.12) + 4.0 * (clear - 0.24) + 0.8 * fit(a, b)
                - 0.3;
        Some(1.0 / (1.0 + (-z).exp()))
    };
    (0..count).map(|i| judge(i * step)).collect()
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

    #[test]
    fn trust_is_high_on_a_pulse_and_low_on_chance() {
        let fps = 86.13;
        let mean = |o: &[f32], bpm: f32| {
            let t = trust([o; 4], &track(o, fps * 60.0 / bpm), fps, |_, _| 0.0);
            t.iter().flatten().sum::<f32>() / t.len() as f32
        };
        // Grosse caisse sur chaque temps, charleston plus faible entre deux.
        let (kick, hat) = (pulses(fps, 128.0, 60.0, 0.2), pulses(fps, 256.0, 60.0, 0.2));
        let beat: Vec<f32> = kick.iter().zip(&hat).map(|(k, h)| k + h * 0.3).collect();
        assert!(mean(&beat, 128.0) > 0.7, "{}", mean(&beat, 128.0));
        // Attaques au hasard : la meilleure grille n'y change rien.
        let mut seed = 5u32;
        let chance: Vec<f32> = (0..(fps * 60.0) as usize)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                if seed >> 16 < 3000 { 1.0 } else { 0.05 }
            })
            .collect();
        let bpm = tempo(&chance, fps, &mut vec![0.0; chance.len()]).0;
        assert!(mean(&chance, bpm) < 0.5, "{}", mean(&chance, bpm));
        assert_eq!(trust([&[0.0; 3000]; 4], &[10, 50, 90], fps, |_, _| 0.0)[0], None);
    }
}
