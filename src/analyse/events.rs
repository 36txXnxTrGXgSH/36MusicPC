//! Grands événements d'un morceau : montées, drops, pauses, accents, contretemps et souffle général.
//!
//! Tout le morceau est connu d'avance : une montée se reconnaît à ce qui la suit, un drop à ce qui le
//! précède. Rien n'est deviné en cours de route.

use crate::style::Style;
use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};

/// Points du souffle général par seconde.
pub const FLOW_RATE: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    /// Tension qui grandit jusqu'à un drop.
    Build,
    /// Le grand retour de l'énergie, une ou deux fois par morceau, parfois plus.
    Drop,
    /// La musique se vide : contraste avant la suite.
    Break,
    /// Frappe forte entre deux temps, suivie d'un temps vide.
    Syncope,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub ms: u32,
    /// Durée ; nulle pour un instant.
    pub len_ms: u32,
    pub kind: Kind,
    pub force: u8,
}

/// Une attaque marquante : son instant, et sa force de 0 à 255.
pub type Mark = (u32, u8);

/// Ce que ressent l'auditeur à un instant donné, chaque valeur de 0 à 1 sauf `slope`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default, Pod, Zeroable)]
pub struct Feel {
    pub tension: f32,
    /// Vaut 1 au moment du drop, puis retombe en trois secondes environ.
    pub impact: f32,
    pub hush: f32,
    pub offbeat: f32,
    pub swell: f32,
    /// De −1 (diminuendo) à 1 (crescendo).
    pub slope: f32,
    pub voice: f32,
}

/// Attaques les plus marquantes : la plus forte d'abord, jamais deux à moins de `gap` secondes.
/// `force` : une valeur par trame. Une attaque ne compte que si elle ressort de son entourage.
pub(crate) fn marks(force: &[f32], fps: f32, gap: f32, least: f32) -> Vec<(usize, u8)> {
    let peak = |t: usize| {
        let near = &force[t.saturating_sub(3)..(t + 4).min(force.len())];
        force[t] > 0.0 && near.iter().all(|v| *v <= force[t])
    };
    let mut found: Vec<usize> = (0..force.len()).filter(|t| peak(*t)).collect();
    let mut all: Vec<f32> = found.iter().map(|t| force[*t]).collect();
    all.sort_by(f32::total_cmp);
    // Un seul coup énorme ne doit pas effacer tous les autres.
    let Some(top) = all.get(all.len() * 97 / 100).copied().filter(|t| *t > 1e-5) else { return Vec::new() };
    let around = (fps * 3.0) as usize;
    let local = highest(force, around);
    found.retain(|t| force[*t] > local[*t].min(top) * least && force[*t] > top * 0.22);
    found.sort_by(|a, b| force[*b].total_cmp(&force[*a]).then(a.cmp(b)));
    let gap = (fps * gap) as usize;
    let mut taken = vec![false; force.len()];
    let mut out = Vec::new();
    for t in found {
        if taken[t] {
            continue;
        }
        taken[t.saturating_sub(gap)..(t + gap).min(force.len())].fill(true);
        out.push((t, (force[t] / top * 200.0).min(255.0) as u8));
    }
    out.sort_unstable();
    out
}

/// Plus haute valeur à `r` cases au plus, en deux passes (van Herk) : le coût ne dépend pas de `r`.
fn highest(v: &[f32], r: usize) -> Vec<f32> {
    let w = 2 * r + 1;
    let at = |i: usize| i.checked_sub(r).and_then(|i| v.get(i)).copied().unwrap_or(0.0);
    let n = v.len() + 2 * r;
    let (mut left, mut right) = (vec![0f32; n], vec![0f32; n]);
    for i in 0..n {
        left[i] = if i % w == 0 { at(i) } else { at(i).max(left[i - 1]) };
    }
    for i in (0..n).rev() {
        right[i] = if (i + 1) % w == 0 || i + 1 == n { at(i) } else { at(i).max(right[i + 1]) };
    }
    (0..v.len()).map(|i| right[i].max(left[i + 2 * r])).collect()
}

/// Montées, drops et pauses, à partir du volume et des graves (décibels), `rate` fois par seconde.
/// `marks` : attaques des graves, où caler l'instant du drop.
pub(crate) fn arcs(loud: &[f32], low: &[f32], rate: f32, marks: &[Mark]) -> Vec<Event> {
    let n = loud.len();
    let s = |secs: f32| (secs * rate).round() as usize;
    if n < s(20.0) {
        return Vec::new();
    }
    let mut sorted = loud.to_vec();
    sorted.sort_by(f32::total_cmp);
    let top = sorted[n * 9 / 10];
    let sums = |v: &[f32]| {
        let mut out = vec![0f32];
        v.iter().for_each(|x| out.push(out[out.len() - 1] + x.max(top - 45.0)));
        out
    };
    let (sl, sb) = (sums(loud), sums(low));
    let mean = |s: &[f32], a: usize, b: usize| (s[b] - s[a]) / (b - a).max(1) as f32;
    // Saut entre les quatre secondes d'avant et les six d'après ; les graves comptent pour moitié.
    let leap: Vec<f32> = (0..n)
        .map(|t| {
            let (a, b) = (t.saturating_sub(s(4.0)), (t + s(6.0)).min(n));
            if t < s(3.0) || b - t < s(4.0) {
                return 0.0;
            }
            let of = |v: &[f32]| mean(v, t, b) - mean(v, a, t);
            of(&sl) * 0.5 + of(&sb).clamp(-20.0, 20.0) * 0.5
        })
        .collect();
    let strong = |t: usize| mean(&sl, t, (t + s(6.0)).min(n)) > top - 4.5;
    let best = |t: usize, sign: f32| {
        let near = &leap[t.saturating_sub(s(7.0))..(t + s(7.0)).min(n)];
        near.iter().all(|v| v * sign <= leap[t] * sign)
    };
    let to_ms = |t: usize| (t as f32 / rate * 1000.0) as u32;
    let mut out: Vec<Event> = Vec::new();
    let mut free = 0;
    for (t, &by) in leap.iter().enumerate() {
        if by > 5.0 && strong(t) && best(t, 1.0) {
            // L'attaque des graves la plus forte à moins de trois quarts de seconde.
            let at = to_ms(t);
            let near = marks.iter().filter(|m| m.0.abs_diff(at) < 750);
            let ms = near.max_by_key(|m| (m.1, u32::MAX - m.0.abs_diff(at))).map_or(at, |m| m.0);
            let force = (90.0 + (by - 5.0) * 14.0).min(255.0) as u8;
            // La montée commence où la musique était la plus basse, seize secondes avant au plus.
            let from = t.saturating_sub(s(16.0)).max(free);
            let start = (from..t.saturating_sub(s(2.0))).min_by(|a, b| {
                let v = |i: usize| mean(&sl, i, (i + s(2.0)).min(n));
                v(*a).total_cmp(&v(*b))
            });
            if let Some(b) = start.map(to_ms).filter(|b| ms.saturating_sub(*b) > 2500) {
                out.push(Event { ms: b, len_ms: ms - b, kind: Kind::Build, force });
            }
            out.push(Event { ms, len_ms: 0, kind: Kind::Drop, force });
            free = t + s(4.0);
        } else if by < -5.0 && best(t, -1.0) && t > s(8.0) {
            // La pause dure jusqu'au retour de la musique, vingt secondes au plus.
            let back =
                (t + s(3.0)..(t + s(20.0)).min(n)).find(|i| strong(*i)).unwrap_or((t + s(20.0)).min(n));
            let force = (90.0 - (by + 5.0) * 14.0).min(255.0) as u8;
            out.push(Event { ms: to_ms(t), len_ms: to_ms(back - t), kind: Kind::Break, force });
        }
    }
    out.sort_by_key(|e| e.ms);
    out
}

/// Frappes entre deux temps que le temps suivant laisse en suspens.
pub(crate) fn syncopes(marks: &[Mark], beats: &[u32], sure: impl Fn(u32) -> bool) -> Vec<Event> {
    let struck = |ms: u32| {
        let i = marks.partition_point(|m| m.0 + 70 < ms);
        marks.get(i).is_some_and(|m| m.0 <= ms + 70)
    };
    let mut out = Vec::new();
    for (ms, force) in marks.iter().copied().filter(|m| m.1 > 90) {
        let i = beats.partition_point(|b| *b <= ms);
        let (Some(a), Some(b)) = (i.checked_sub(1).map(|i| beats[i]), beats.get(i).copied()) else {
            continue;
        };
        let phase = (ms - a) as f32 / (b - a).max(1) as f32;
        if (0.2..0.82).contains(&phase) && !struck(b) && sure(ms) {
            out.push(Event { ms, len_ms: 0, kind: Kind::Syncope, force });
        }
    }
    out
}

/// Écart minimal entre deux accents, et part des graves, médiums et aigus dans leur force : un
/// orchestre respire, une boîte à rythmes martèle.
pub(crate) fn taste(style: Style) -> (f32, [f32; 3]) {
    match style {
        Style::Electronic | Style::HipHop => (0.30, [1.6, 0.7, 0.4]),
        Style::Rock => (0.30, [1.3, 0.9, 0.5]),
        Style::Pop => (0.34, [1.2, 1.0, 0.5]),
        Style::Acoustic => (0.38, [1.0, 1.3, 0.6]),
        Style::Orchestral => (0.60, [1.0, 1.0, 0.4]),
        Style::Ambient => (1.20, [1.0, 1.0, 0.3]),
    }
}

/// Lit les événements à un instant donné. `flow` : volume et voix, `FLOW_RATE` fois par seconde.
pub(crate) fn feel(events: &[Event], flow: &[[u8; 2]], secs: f64) -> Feel {
    let ms = (secs.max(0.0) * 1000.0) as u32;
    let mut f = Feel::default();
    let i = events.partition_point(|e| e.ms <= ms);
    // Un événement ne porte jamais au-delà de vingt et une secondes.
    for e in events[..i].iter().rev().take_while(|e| ms - e.ms < 21_000) {
        let (since, force) = ((ms - e.ms) as f32 / 1000.0, f32::from(e.force) / 255.0);
        match e.kind {
            Kind::Build if ms - e.ms < e.len_ms => {
                let p = (ms - e.ms) as f32 / e.len_ms as f32;
                f.tension = f.tension.max(p.powf(1.6) * (0.55 + 0.45 * force));
            }
            Kind::Drop => f.impact = f.impact.max((-since * 1.1).exp() * (0.6 + 0.4 * force)),
            Kind::Break if ms - e.ms < e.len_ms => {
                // Entre en une seconde, sort dans la dernière.
                let left = (e.len_ms - (ms - e.ms)) as f32 / 1000.0;
                f.hush = f.hush.max(since.min(1.0) * left.min(1.0) * (0.6 + 0.4 * force));
            }
            Kind::Syncope => f.offbeat = f.offbeat.max((-since * 6.0).exp()),
            _ => {}
        }
    }
    let at = |s: f32, k: usize| {
        let x = (s * FLOW_RATE).max(0.0);
        let v = |i: usize| f32::from(flow.get(i.min(flow.len().saturating_sub(1))).map_or(0, |v| v[k]));
        (v(x as usize) * (1.0 - x.fract()) + v(x as usize + 1) * x.fract()) / 255.0
    };
    let s = secs as f32;
    (f.swell, f.voice) = (at(s, 0), at(s, 1));
    f.slope = ((at(s + 1.0, 0) - at(s - 1.0, 0)) * 4.0).clamp(-1.0, 1.0);
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strongest_attacks_win_and_keep_their_distance() {
        let mut v = vec![0.0; 1000];
        for (t, f) in [(100, 1.0), (110, 0.9), (200, 0.7), (300, 0.1), (400, 0.95), (401, 0.5), (900, 0.6)] {
            v[t] = f;
        }
        let m: Vec<usize> = marks(&v, 100.0, 0.3, 0.5).into_iter().map(|m| m.0).collect();
        assert_eq!(m, [100, 200, 400, 900], "ni la doublure à 110, ni la faible à 300");
        assert!(marks(&[0.0; 50], 100.0, 0.3, 0.5).is_empty());
        let h = highest(&[1.0, 5.0, 2.0, 0.0, 0.0, 3.0], 1);
        assert_eq!(h, [5.0, 5.0, 5.0, 2.0, 3.0, 3.0]);
    }

    #[test]
    fn a_build_leads_to_its_drop_and_a_break_empties_the_room() {
        // Calme, montée de dix secondes, plein, pause de douze secondes, plein.
        let level = |t: f32| match t {
            ..20.0 => -24.0,
            ..30.0 => -24.0 + (t - 20.0) * 0.9,
            ..60.0 => -6.0,
            ..72.0 => -26.0,
            _ => -6.0,
        };
        let loud: Vec<f32> = (0..400).map(|i| level(i as f32 / 4.0)).collect();
        let low: Vec<f32> = loud.iter().map(|l| if *l > -10.0 { -8.0 } else { -40.0 }).collect();
        let e = arcs(&loud, &low, 4.0, &[(29_800, 40), (30_120, 220), (72_050, 200)]);
        let drops: Vec<u32> = e.iter().filter(|e| e.kind == Kind::Drop).map(|e| e.ms).collect();
        assert_eq!(drops, [30_120, 72_050], "{e:?}");
        let build = e.iter().find(|e| e.kind == Kind::Build).unwrap();
        assert_eq!(build.ms + build.len_ms, 30_120);
        let pause = e.iter().find(|e| e.kind == Kind::Break).unwrap();
        assert!(pause.ms.abs_diff(60_000) < 1500 && pause.len_ms.abs_diff(12_000) < 2500, "{pause:?}");
        // Lecture : la tension monte, l'impact suit, la pause se vide.
        let flow: Vec<[u8; 2]> = loud.iter().map(|l| [((l + 30.0) * 10.0) as u8, 0]).collect();
        let at = |s: f64| feel(&e, &flow, s);
        assert!(at(29.9).tension > 0.7 && at(24.0).tension < at(28.0).tension);
        assert!(at(30.2).impact > 0.7 && at(30.2).tension == 0.0 && at(40.0).impact < 0.01);
        assert!(at(65.0).hush > 0.7 && at(50.0).hush == 0.0);
        assert!(at(30.0).slope > 0.5 && at(60.0).slope < -0.5 && at(45.0).slope == 0.0);
        assert_eq!(feel(&[], &[], 3.0), Feel::default());
    }

    #[test]
    fn a_syncope_hangs_over_an_empty_beat() {
        let beats: Vec<u32> = (0..20).map(|i| i * 500).collect();
        // Entre deux temps et le suivant est vide, puis le même suivi d'un temps marqué, puis sur le temps.
        let marks = [(1250, 200), (2250, 200), (2500, 200), (4000, 200)];
        let s = syncopes(&marks, &beats, |_| true);
        assert_eq!(s.iter().map(|e| e.ms).collect::<Vec<_>>(), [1250]);
        assert!(syncopes(&marks, &beats, |_| false).is_empty(), "sans grille sûre, pas de contretemps");
    }
}
