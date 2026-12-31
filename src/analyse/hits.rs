//! Frappes d'un morceau, instrument par instrument, et celles que les animations suivent.
//!
//! La grille des temps dit où le temps tombe, pas si quelque chose y frappe : sur de vrais morceaux,
//! une attaque des graves n'y tombe qu'une fois sur trois. Les animations suivent donc les frappes.

use crate::map::{Mood, SURE, Section};
use serde::{Deserialize, Serialize};

/// Sortes de frappes reconnues.
pub const KINDS: usize = 7;
pub const KICK: usize = 0;
pub const SNARE: usize = 1;
pub const HAT: usize = 2;
pub const BASS: usize = 3;
pub const TUNE: usize = 4;
pub const DROP: usize = 5;
pub const ACCENT: usize = 6;

/// Ce que suivent les animations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Pulse {
    /// Le mieux placé, passage par passage.
    #[default]
    Auto,
    Beat,
    Kick,
    Snare,
    /// Grosse caisse et caisse claire.
    Drums,
    Hat,
    Bass,
    /// Notes des instruments, voix écartée. Le nom enregistré date d'avant ce tri.
    #[serde(rename = "Voice")]
    Tune,
    Drop,
    /// Attaques les plus marquantes, tous instruments réunis.
    Accent,
}

impl Pulse {
    pub const ALL: [Self; 10] = [
        Self::Auto,
        Self::Beat,
        Self::Kick,
        Self::Snare,
        Self::Drums,
        Self::Hat,
        Self::Bass,
        Self::Tune,
        Self::Drop,
        Self::Accent,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "Automatique",
            Self::Beat => "Tempo",
            Self::Kick => "Grosse caisse",
            Self::Snare => "Caisse claire",
            Self::Drums => "Batterie",
            Self::Hat => "Charleston",
            Self::Bass => "Basse",
            Self::Tune => "Mélodie",
            Self::Drop => "Drops",
            Self::Accent => "Accents",
        }
    }

    /// Les sortes de frappes suivies ; aucune pour le tempo et le choix automatique.
    pub fn kinds(self) -> &'static [usize] {
        match self {
            Self::Auto | Self::Beat => &[],
            Self::Kick => &[KICK],
            Self::Snare => &[SNARE],
            Self::Drums => &[KICK, SNARE],
            Self::Hat => &[HAT],
            Self::Bass => &[BASS],
            Self::Tune => &[TUNE],
            Self::Drop => &[DROP],
            Self::Accent => &[ACCENT],
        }
    }

    pub fn index(self) -> u32 {
        Self::ALL.iter().position(|p| *p == self).unwrap_or(0) as u32
    }

    pub fn from_index(i: u32) -> Self {
        Self::ALL.get(i as usize).copied().unwrap_or_default()
    }
}

/// Bandes du spectre de `map` : 32, de 40 Hz à 10 kHz.
const N: usize = 32;
type Row = [f32; N];

/// Écart de niveau toléré, dans les graves, entre une grosse caisse seule et une autre jouée avec la
/// caisse claire : environ 10 dB.
const SHY: f32 = 0.12;

/// Durée minimale entre deux frappes d'une même sorte, en secondes.
pub(crate) const GAPS: [f32; KINDS] = [0.16, 0.20, 0.09, 0.18, 0.22, 0.45, 0.30];

/// Cherche les frappes dans les niveaux (0 à 1, 80 dB) de chaque trame. Numéros de trames, par sorte ;
/// les accents se calculent à part. `keep` : part des instruments dans chaque bande.
pub(crate) fn find(frames: &[Row], keep: &[Row], fps: f32) -> [Vec<usize>; KINDS] {
    const LAG: usize = 2;
    let zero = [0.0; N];
    let at = |t: usize| frames.get(t).unwrap_or(&zero);
    let mean = |r: &Row, a: usize, b: usize| r[a..b].iter().sum::<f32>() / (b - a) as f32;
    let all = [1.0; N];
    let climb = |t: usize, a: usize, b: usize, keep: &Row| {
        let (now, old) = (at(t), if t >= LAG { at(t - LAG) } else { &zero });
        (a..b).map(|i| (now[i] - old[i]).max(0.0) * keep[i]).sum::<f32>() / (b - a) as f32
    };
    let rise = |t: usize, a: usize, b: usize| climb(t, a, b, &all);
    // La même montée, voix écartée.
    let played = |t: usize, a: usize, b: usize| climb(t, a, b, &keep[t]);
    // Part de la montée encore là `after` trames plus tard : une note tient, une percussion retombe.
    let kept = |t: usize, a: usize, b: usize, after: usize| {
        let (old, now, later) = (
            mean(if t >= LAG { at(t - LAG) } else { &zero }, a, b),
            mean(at(t), a, b),
            mean(at(t + after), a, b),
        );
        ((later - old) / (now - old).max(1e-3)).clamp(0.0, 1.0)
    };
    let n = frames.len();
    let late = (fps * 0.10) as usize;
    let short = (fps * 0.05) as usize;
    let mut raw: [Vec<f32>; KINDS] = std::array::from_fn(|_| vec![0.0; n]);
    let mut put = |k: usize, t: usize, v: f32| raw[k][t] = v;
    for t in 0..n {
        let (low, body, mid, high, air) =
            (rise(t, 0, 8), rise(t, 9, 15), rise(t, 18, 25), rise(t, 23, 30), rise(t, 28, 32));
        // Un claquement en haut, ou une chute rapide : c'est frappé, pas joué à la basse.
        if low > 0.02 && (mid > low * 0.25 || kept(t, 0, 8, late) < 0.6) {
            put(KICK, t, low);
        }
        // Un bruit large qui dure un peu ; le charleston n'a que le haut.
        if mid.min(high) > 0.02 && body > high * 0.25 && kept(t, 19, 28, short) > 0.35 {
            // La batterie est au centre, comme la voix : sa nature se lit sur le son entier, sa force non.
            put(SNARE, t, (played(t, 18, 25) + played(t, 23, 30) + played(t, 9, 15)) * 0.5);
        }
        if air > 0.02 && body < air * 0.5 {
            put(HAT, t, air);
        }
        if low > 0.02 && kept(t, 0, 10, late) > 0.6 {
            put(BASS, t, rise(t, 0, 10));
        }
        let tune = played(t, 13, 24);
        if tune > 0.02 && kept(t, 13, 24, late) > 0.5 {
            put(TUNE, t, tune);
        }
    }
    let gaps = GAPS.map(|s| (fps * s) as usize);
    let mut out: [Vec<usize>; KINDS] = std::array::from_fn(|k| peaks(&raw[k], fps, gaps[k]));
    // Une caisse claire remue aussi les graves : sa frappe ne compte comme grosse caisse que si elle y
    // est presque aussi forte que les vraies.
    let power = |t: usize| (t..t + 3).map(|i| mean(at(i), 0, 8)).fold(0.0, f32::max);
    let near = (fps * 0.04) as usize;
    let snares = std::mem::take(&mut out[SNARE]);
    let paired = |t: usize| {
        let k = snares.partition_point(|s| s + near < t);
        snares.get(k).is_some_and(|s| *s <= t + near)
    };
    let mut alone: Vec<f32> = out[KICK].iter().filter(|t| !paired(**t)).map(|t| power(*t)).collect();
    alone.sort_by(f32::total_cmp);
    if let Some(usual) = alone.get(alone.len() / 2).copied() {
        out[KICK].retain(|t| !paired(*t) || power(*t) > usual - SHY);
    }
    out[SNARE] = snares;
    out[DROP] = drops(frames, fps, gaps[DROP]);
    out
}

/// Sommets d'une courbe de montées : au-dessus de leur entourage, et pas trop faibles pour le morceau.
fn peaks(v: &[f32], fps: f32, gap: usize) -> Vec<usize> {
    let around = (fps * 0.6) as usize;
    let mut sums = vec![0f32];
    v.iter().for_each(|x| sums.push(sums[sums.len() - 1] + x));
    let found: Vec<usize> = (0..v.len())
        .filter(|t| {
            let (a, b) = (t.saturating_sub(around), (t + around).min(v.len()));
            let near = &v[t.saturating_sub(3)..(t + 4).min(v.len())];
            v[*t] > (sums[b] - sums[a]) / (b - a) as f32 * 1.5 + 0.03 && near.iter().all(|n| *n <= v[*t])
        })
        .collect();
    let mut forces: Vec<f32> = found.iter().map(|t| v[*t]).collect();
    forces.sort_by(f32::total_cmp);
    let least = forces.get(forces.len() * 9 / 10).copied().unwrap_or(0.0) * 0.45;
    let mut out: Vec<usize> = Vec::new();
    for t in found.into_iter().filter(|t| v[*t] >= least) {
        match out.last_mut() {
            // Deux sommets trop proches : le plus fort reste.
            Some(l) if t - *l < gap => {
                if v[t] > v[*l] * 1.3 {
                    *l = t;
                }
            }
            _ => out.push(t),
        }
    }
    out
}

/// Coups de basse : les graves reviennent d'un creux, presque au plus fort du morceau, et tiennent.
fn drops(frames: &[Row], fps: f32, gap: usize) -> Vec<usize> {
    let level: Vec<f32> = frames.iter().map(|r| r[..7].iter().sum::<f32>() / 7.0).collect();
    let mut sorted = level.clone();
    sorted.sort_by(f32::total_cmp);
    let Some(top) = sorted.get(sorted.len() * 95 / 100).copied() else { return Vec::new() };
    let mut sums = vec![0f64];
    level.iter().for_each(|x| sums.push(sums[sums.len() - 1] + f64::from(*x)));
    let avg = |a: usize, b: usize| ((sums[b] - sums[a]) / (b - a).max(1) as f64) as f32;
    let (before, after) = ((fps * 0.38) as usize, (fps * 0.28) as usize);
    let jump: Vec<f32> = (0..level.len())
        .map(|t| {
            if t < before || t + after + 2 >= level.len() {
                return 0.0;
            }
            let (old, new) = (avg(t - before, t.saturating_sub(1)), avg(t + 1, t + after));
            if new > top - 0.09 { new - old } else { 0.0 }
        })
        .collect();
    let mut out: Vec<usize> = Vec::new();
    for t in 0..jump.len() {
        let near = &jump[t.saturating_sub(gap / 2)..(t + gap / 2).min(jump.len())];
        let fresh = out.last().is_none_or(|l| t - l >= gap);
        if jump[t] > 0.11 && fresh && near.iter().all(|n| *n <= jump[t]) {
            out.push(t);
        }
    }
    out
}

/// Une frappe suivie : son instant, et le rang de sa source dans `Pulse::ALL`.
pub type Struck = (u32, u8);

/// Choix automatique : dans chaque passage, la source qui porte le rythme. Quand la grille des temps est
/// sûre, le battement ; sinon rien n'est forcé, et les animations suivent les accents.
pub(crate) fn choose(hits: &[Vec<u32>; KINDS], beats: &[u32], sections: &[Section], end: u32) -> Vec<Struck> {
    let mut out = Vec::new();
    for (i, s) in sections.iter().enumerate() {
        let to = sections.get(i + 1).map_or(end, |n| n.start_ms);
        let minutes = (to.saturating_sub(s.start_ms)) as f32 / 60_000.0;
        let rate = |k: usize| inside(&hits[k], s.start_ms, to).len() as f32 / minutes.max(0.02);
        let (kick, snare) = (rate(KICK), rate(SNARE));
        let sure = f32::from(s.trust) > SURE * 255.0;
        let pulse = if rate(DROP) >= if sure { 12.0 } else { 20.0 } && s.mood != Mood::Calm {
            Pulse::Drop
        } else if !sure {
            Pulse::Accent
        } else if kick > 150.0 {
            // Des graves à chaque instant : roulement ou basse, le temps se lit mieux sur la grille.
            Pulse::Beat
        } else if kick >= 75.0 {
            Pulse::Kick
        } else if kick + snare >= 40.0 {
            Pulse::Drums
        } else if rate(BASS) >= 25.0 {
            Pulse::Bass
        } else {
            Pulse::Beat
        };
        let tag = pulse.index() as u8;
        if pulse == Pulse::Beat {
            out.extend(inside(beats, s.start_ms, to).iter().map(|b| (*b, tag)));
        } else {
            out.extend(merged(hits, pulse, s.start_ms, to).into_iter().map(|b| (b, tag)));
        }
    }
    out
}

fn inside(list: &[u32], from: u32, to: u32) -> &[u32] {
    &list[list.partition_point(|h| *h < from)..list.partition_point(|h| *h < to)]
}

/// Frappes d'une source entre deux instants ; celles qui tombent ensemble ne comptent qu'une fois.
pub(crate) fn merged(hits: &[Vec<u32>; KINDS], pulse: Pulse, from: u32, to: u32) -> Vec<u32> {
    let mut all: Vec<u32> = pulse.kinds().iter().flat_map(|k| inside(&hits[*k], from, to)).copied().collect();
    all.sort_unstable();
    all.dedup_by(|b, a| *b - *a < 90);
    all
}
