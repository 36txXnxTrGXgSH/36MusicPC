//! « Cibles » : des cercles apparaissent en musique, à toucher au bon endroit et au bon moment.

use crate::pick::{self, pitch};
use crate::{Dice, Grade, Level, Sheet};
use m36_analyse::TrackMap;
use std::f32::consts::{PI, TAU};

/// Le terrain mesure `WIDE` sur 1.
pub const WIDE: f32 = 4.0 / 3.0;
const GAPS: [u32; 4] = [620, 400, 250, 160];
const HOLD: u32 = 450;
/// Le doigt ou la souris peut s'écarter un peu de la bille.
const LOOSE: f32 = 2.4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    pub ms: u32,
    pub at: [f32; 2],
    /// Durée et arrivée du trajet à suivre ; zéro pour une cible simple.
    pub length: u32,
    pub to: [f32; 2],
    /// Numéro dans la mesure, à partir de 1.
    pub number: u8,
}

impl Target {
    pub fn end(&self) -> f64 {
        f64::from(self.ms + self.length)
    }

    /// Place de la bille à l'instant `ms`.
    pub fn ball(&self, ms: f64) -> [f32; 2] {
        let k = ((ms - f64::from(self.ms)) / f64::from(self.length.max(1))).clamp(0.0, 1.0) as f32;
        [0, 1].map(|i| self.at[i] + (self.to[i] - self.at[i]) * k)
    }
}

/// Rayon des cibles, sur une hauteur de terrain de 1.
pub fn radius(level: Level) -> f32 {
    [0.085, 0.072, 0.06, 0.05][level as usize]
}

/// Durée d'apparition avant l'instant à jouer, en millisecondes.
pub fn approach(level: Level) -> f64 {
    [1300.0, 1050.0, 850.0, 680.0][level as usize]
}

fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Suite de mouvements d'une mesure.
#[derive(Clone, Copy)]
enum Walk {
    Arc(f32),
    ZigZag,
    Drift,
}

/// Parcours d'un morceau. Même carte et même niveau : même parcours.
pub fn chart(map: &TrackMap, level: Level) -> Vec<Target> {
    let r = radius(level);
    let picks = pick::choose(map, level, GAPS);
    let mut dice = Dice(map.seed ^ (0x100 + level as u64));
    let mut heights: Vec<u32> = picks.iter().map(|p| pitch(&p.onset)).collect();
    heights.sort_unstable();
    let inside = |p: [f32; 2]| (r..=WIDE - r).contains(&p[0]) && (r..=1.0 - r).contains(&p[1]);
    let mut out: Vec<Target> = Vec::with_capacity(picks.len());
    let (mut at, mut angle) = ([WIDE / 2.0, 0.5], dice.unit() * TAU);
    let mut walk = Walk::Drift;
    let (mut free, mut number) = (0u32, 0u8);
    let (mut skip, mut since) = (0, 4);
    for (i, p) in picks.iter().enumerate() {
        // Un trajet prend la place des cibles qu'il recouvre.
        if p.ms < skip {
            continue;
        }
        let bar = p.beat == Some(0) && number >= 3;
        if out.is_empty() || bar || number >= 8 || p.ms > free + 1600 {
            number = 0;
            walk = match dice.roll() % 3 {
                0 => Walk::Arc(if dice.unit() < 0.5 { 0.7 } else { -0.7 }),
                1 => Walk::ZigZag,
                _ => Walk::Drift,
            };
        }
        number += 1;
        let pause = (p.ms.saturating_sub(free) as f32 / 1000.0).min(1.2);
        let force = map.at(f64::from(p.ms) / 1000.0).level;
        let speed = [0.42, 0.62, 0.95, 1.35][level as usize] * (0.75 + 0.5 * force);
        // Les notes rapprochées restent proches : la main suit.
        let far = (pause * speed).clamp(r * 1.7, 0.6);
        angle += match walk {
            Walk::Arc(k) => k,
            Walk::ZigZag => PI - 0.6 * (dice.unit() + 0.4),
            Walk::Drift => (dice.unit() - 0.5) * 2.2,
        };
        // Un son grave tire vers le bas, un son aigu vers le haut.
        let rank = heights.partition_point(|h| *h < pitch(&p.onset)) as f32 / heights.len() as f32;
        let pull = (0.8 - rank * 0.6 - at[1]) * 0.25 * far;
        let near = |q: [f32; 2]| {
            out.iter().rev().take(4).any(|t| distance(t.at, q).min(distance(t.to, q)) < r * 1.6)
        };
        let mut best = None;
        for turn in 0..12 {
            let side = if turn % 2 == 0 { 1.0 } else { -1.0 };
            let a = angle + side * (turn as f32 / 2.0).ceil() * (TAU / 12.0);
            let q = [at[0] + a.cos() * far, at[1] + a.sin() * far + pull];
            if inside(q) {
                best = best.or(Some((q, a)));
                if !near(q) {
                    best = Some((q, a));
                    break;
                }
            }
        }
        let (q, a) = best.unwrap_or(([WIDE / 2.0, 0.5], angle));
        (at, angle) = (q, a);
        let mut t = Target { ms: p.ms, at, length: 0, to: at, number };
        // Jamais deux trajets de suite : ils cachent le rythme.
        since += 1;
        if p.held_ms >= HOLD && since > 4 {
            let end = picks.get(i + 4).map_or(map.duration_ms, |n| n.ms.saturating_sub(180));
            t.length = p.held_ms.min(1500).min(end.saturating_sub(p.ms));
            let far = (t.length as f32 / 1000.0 * speed * 0.7).clamp(r * 3.0, 0.5);
            let ends = (0..16).map(|i| {
                let a = angle + i as f32 * TAU / 16.0;
                [at[0] + a.cos() * far, at[1] + a.sin() * far]
            });
            match ends.into_iter().find(|q| inside(*q)) {
                Some(q) => t.to = q,
                None => t.length = 0,
            }
        }
        at = t.to;
        free = t.ms + t.length;
        if t.length > 0 {
            (skip, since) = (free + 180, 0);
        }
        out.push(t);
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum State {
    Coming,
    /// Trajet en cours : dernier instant vu et durée réellement suivie, en millisecondes.
    Following {
        seen: f64,
        kept: f64,
    },
    Done(Grade),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub index: usize,
    pub at: [f32; 2],
    pub grade: Grade,
    pub gap: f64,
    /// Fin d'un trajet, et non toucher d'une cible.
    pub tail: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Run {
    pub targets: Vec<Target>,
    pub states: Vec<State>,
    pub sheet: Sheet,
    pub level: Level,
    next: usize,
}

impl Run {
    pub fn new(targets: Vec<Target>, level: Level) -> Self {
        Self { states: vec![State::Coming; targets.len()], targets, level, ..Default::default() }
    }

    pub fn over(&self) -> bool {
        self.states.iter().all(|s| matches!(s, State::Done(_)))
    }

    pub fn end(&self) -> f64 {
        self.targets.iter().map(Target::end).fold(0.0, f64::max)
    }

    /// Cibles à dessiner à l'instant `ms`, de la plus proche à la plus lointaine.
    pub fn visible(&self, ms: f64) -> impl Iterator<Item = (usize, &Target, State)> {
        let show = ms + approach(self.level);
        self.targets
            .iter()
            .enumerate()
            .skip(self.next)
            .take_while(move |(_, t)| f64::from(t.ms) <= show)
            .map(|(i, t)| (i, t, self.states[i]))
            .filter(|(_, _, s)| !matches!(s, State::Done(_)))
    }

    /// Clic ou toucher en `at` à l'instant `ms`.
    pub fn press(&mut self, at: [f32; 2], ms: f64) -> Option<Hit> {
        let r = radius(self.level) * 1.08;
        for i in self.next..self.targets.len() {
            let t = self.targets[i];
            let gap = ms - f64::from(t.ms);
            if gap < -self.level.windows()[1] {
                break;
            }
            if self.states[i] != State::Coming || distance(t.at, at) > r {
                continue;
            }
            if let Some(grade) = Grade::of(gap, self.level) {
                self.states[i] = if t.length > 0 {
                    State::Following { seen: ms, kept: (ms - f64::from(t.ms)).max(0.0) }
                } else {
                    State::Done(grade)
                };
                self.sheet.note(grade, gap);
                return Some(Hit { index: i, at: t.at, grade, gap, tail: false });
            }
        }
        None
    }

    /// Fait passer le temps. `hand` : place de la souris ou du doigt s'il appuie.
    pub fn advance(&mut self, ms: f64, hand: Option<[f32; 2]>) -> Vec<Hit> {
        let wide = self.level.windows()[1];
        let reach = radius(self.level) * LOOSE;
        let mut news = Vec::new();
        for i in self.next..self.targets.len() {
            let t = self.targets[i];
            let gap = ms - f64::from(t.ms);
            if gap < 0.0 {
                break;
            }
            match self.states[i] {
                State::Coming if gap > wide => {
                    self.states[i] = State::Done(Grade::Miss);
                    self.sheet.note(Grade::Miss, 0.0);
                    news.push(Hit { index: i, at: t.at, grade: Grade::Miss, gap, tail: false });
                }
                State::Following { seen, mut kept } => {
                    let now = ms.min(t.end());
                    if hand.is_some_and(|h| distance(h, t.ball(now)) <= reach) {
                        kept += (now - seen).max(0.0);
                    }
                    self.states[i] = State::Following { seen: now, kept };
                    if ms >= t.end() {
                        let share = kept / f64::from(t.length);
                        let grade = match share {
                            s if s >= 0.75 => Grade::Perfect,
                            s if s >= 0.35 => Grade::Good,
                            _ => Grade::Miss,
                        };
                        self.states[i] = State::Done(grade);
                        match grade {
                            Grade::Perfect => self.sheet.bonus(),
                            Grade::Good => {}
                            Grade::Miss => self.sheet.combo = 0,
                        }
                        news.push(Hit { index: i, at: t.to, grade, gap: 0.0, tail: true });
                    }
                }
                _ => {}
            }
        }
        while matches!(self.states.get(self.next), Some(State::Done(_))) {
            self.next += 1;
        }
        news
    }

    /// Démonstration : place de la main à l'instant `ms`, et cibles touchées.
    pub fn demo(&mut self, ms: f64) -> ([f32; 2], Vec<Hit>) {
        let mut hits = Vec::new();
        for i in self.next..self.targets.len() {
            let t = self.targets[i];
            if f64::from(t.ms) > ms {
                break;
            }
            if self.states[i] == State::Coming {
                hits.extend(self.press(t.at, f64::from(t.ms)));
            }
        }
        let hand = self.hand(ms);
        hits.extend(self.advance(ms, Some(hand)));
        (hand, hits)
    }

    /// Chemin sans à-coups d'une cible à la suivante.
    fn hand(&self, ms: f64) -> [f32; 2] {
        let i = self.targets.partition_point(|t| f64::from(t.ms) <= ms);
        let before = i.checked_sub(1).map(|k| &self.targets[k]);
        let Some(next) = self.targets.get(i) else {
            return before.map_or([WIDE / 2.0, 0.5], |t| t.ball(ms));
        };
        let (from, left) = match before {
            Some(t) if ms < t.end() => return t.ball(ms),
            Some(t) => (t.to, t.end()),
            None => ([WIDE / 2.0, 0.5], f64::from(next.ms) - 800.0),
        };
        let k = ((ms - left) / (f64::from(next.ms) - left).max(1.0)).clamp(0.0, 1.0) as f32;
        let k = k * k * (3.0 - 2.0 * k);
        [0, 1].map(|c| from[c] + (next.at[c] - from[c]) * k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::song;

    #[test]
    fn targets_stay_in_the_field_and_within_reach() {
        let map = song();
        let mut last = 0;
        for level in Level::ALL {
            let c = chart(&map, level);
            assert_eq!(c, chart(&map, level));
            assert!(c.len() > last, "{level:?} : {}", c.len());
            last = c.len();
            let r = radius(level);
            for p in c.iter().flat_map(|t| [t.at, t.to]) {
                assert!(p[0] >= r && p[0] <= WIDE - r && p[1] >= r && p[1] <= 1.0 - r, "{level:?} : {p:?}");
            }
            for w in c.windows(2) {
                let secs = (f64::from(w[1].ms) - w[0].end()) as f32 / 1000.0;
                assert!(secs >= 0.15, "{level:?} : {w:?}");
                let speed = distance(w[0].to, w[1].at) / secs;
                assert!(speed < 2.6, "{level:?} : {speed} par seconde");
            }
            // Le terrain est vraiment utilisé.
            let spread = |k: usize| {
                let v = c.iter().map(|t| t.at[k]);
                v.clone().fold(0.0, f32::max) - v.fold(9.0, f32::min)
            };
            assert!(spread(0) > 0.6 && spread(1) > 0.4, "{level:?} : {} × {}", spread(0), spread(1));
        }
        assert!(chart(&map, Level::Normal).iter().any(|t| t.length > 0), "aucun trajet");
    }

    fn simple() -> Run {
        let t = |ms, at, length, to| Target { ms, at, length, to, number: 1 };
        let list = vec![
            t(1000, [0.3, 0.3], 0, [0.3, 0.3]),
            t(1600, [0.6, 0.5], 1000, [0.9, 0.5]),
            t(3000, [0.2, 0.8], 0, [0.2, 0.8]),
        ];
        Run::new(list, Level::Normal)
    }

    #[test]
    fn place_and_time_both_count() {
        let mut r = simple();
        assert_eq!(r.press([0.3, 0.3], 700.0), None, "trop tôt");
        assert_eq!(r.press([0.5, 0.3], 1000.0), None, "à côté");
        assert_eq!(r.press([0.32, 0.31], 1080.0).unwrap().grade, Grade::Good);
        assert_eq!(r.press([0.6, 0.5], 1600.0).unwrap().grade, Grade::Perfect);
        // Le trajet est suivi jusqu'au bout, avec un peu de retard.
        for i in 1..=100 {
            let ms = 1600.0 + f64::from(i) * 10.0;
            let hand = r.targets[1].ball(ms - 60.0);
            let news = r.advance(ms, Some(hand));
            assert_eq!(news.len(), usize::from(i == 100), "{ms}");
        }
        assert_eq!(r.sheet.score, 50 + 100 + 50);
        assert_eq!(r.advance(3200.0, None)[0].grade, Grade::Miss);
        assert!(r.over());
        assert_eq!((r.sheet.counts, r.sheet.combo), ([1, 1, 1], 0));
    }

    #[test]
    fn letting_go_of_a_path_breaks_the_streak() {
        let mut r = simple();
        r.press([0.3, 0.3], 1000.0);
        r.press([0.6, 0.5], 1600.0);
        let mut last = Vec::new();
        for i in 1..=100 {
            last = r.advance(1600.0 + f64::from(i) * 10.0, None);
        }
        assert_eq!((last[0].grade, last[0].tail, r.sheet.combo), (Grade::Miss, true, 0));
        assert_eq!(r.sheet.longest, 2);
    }

    #[test]
    fn the_demo_reaches_every_target() {
        for level in Level::ALL {
            let mut r = Run::new(chart(&song(), level), level);
            for i in 0..4000 {
                r.demo(f64::from(i) * 16.7);
            }
            let n = r.targets.len() as u32;
            assert_eq!((r.over(), r.sheet.counts, r.sheet.combo), (true, [n, 0, 0], n), "{level:?}");
        }
    }
}
