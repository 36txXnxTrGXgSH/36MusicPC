//! « Cibles » : cercles à toucher, glissés à suivre et roues à tourner, au bon endroit et au bon
//! moment.

use crate::pick::{self, pitch};
use crate::tune::{Mods, Tuning};
use crate::{Dice, Grade, Level, Life, Sheet};
use m36_analyse::TrackMap;
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};
use std::ops::Range;

/// Le terrain mesure `WIDE` sur 1.
pub const WIDE: f32 = 4.0 / 3.0;
pub const CENTER: [f32; 2] = [WIDE / 2.0, 0.5];
const GAPS: [u32; 4] = [620, 400, 250, 160];
const HOLD: u32 = 450;
/// Rayon du cercle de suivi, en rayons de cercle.
pub const LOOSE: f32 = 2.4;
/// Une roue ne compte pas au-delà de 477 tours par minute.
const FASTEST: f32 = 477.0 / 60.0;
/// Durée d'une roue, et temps au moins entre deux, en millisecondes.
const WHEEL: [u32; 2] = [2600, 40_000];

/// Façon de jouer à « Cibles ».
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    #[default]
    Circles,
    Drum,
    Catch,
}

impl Style {
    pub const ALL: [Self; 3] = [Self::Circles, Self::Drum, Self::Catch];

    pub fn name(self) -> &'static str {
        ["Cercles", "Tambour", "Récolte"][self as usize]
    }

    pub fn text(self) -> &'static str {
        [
            "Des cercles à toucher, des glissés à suivre, des roues à tourner.",
            "Des notes défilent : le centre pour les rouges, le bord pour les bleues.",
            "Des fruits tombent en musique : déplacez le plateau pour les attraper.",
        ][self as usize]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    pub ms: u32,
    pub at: [f32; 2],
    /// Durée du glissé ou de la roue ; zéro pour un cercle.
    pub length: u32,
    /// Bout du trajet, et point vers lequel il se courbe.
    pub to: [f32; 2],
    pub bend: [f32; 2],
    /// Nombre de passages sur le trajet : au-delà d'un, une flèche renvoie.
    pub laps: u8,
    /// Une roue à tourner autour du centre.
    pub wheel: bool,
    /// Numéro dans la suite, à partir de 1.
    pub number: u8,
}

impl Target {
    pub fn circle(ms: u32, at: [f32; 2], number: u8) -> Self {
        Self { ms, at, length: 0, to: at, bend: at, laps: 1, wheel: false, number }
    }

    pub fn end(&self) -> f64 {
        f64::from(self.ms + self.length)
    }

    pub fn path(&self) -> bool {
        self.length > 0 && !self.wheel
    }

    /// Point du trajet, de 0 à 1.
    pub fn along(&self, k: f32) -> [f32; 2] {
        let (a, b, c) = ((1.0 - k) * (1.0 - k), 2.0 * k * (1.0 - k), k * k);
        [0, 1].map(|i| self.at[i] * a + self.bend[i] * b + self.to[i] * c)
    }

    /// Passages déjà faits, avec leur fraction.
    pub fn lap(&self, ms: f64) -> f32 {
        let k = (ms - f64::from(self.ms)) / f64::from(self.length.max(1));
        k.clamp(0.0, 1.0) as f32 * f32::from(self.laps)
    }

    /// Place de la bille à l'instant `ms`.
    pub fn ball(&self, ms: f64) -> [f32; 2] {
        let lap = self.lap(ms);
        let k = lap % 2.0;
        self.along(if k > 1.0 { 2.0 - k } else { k })
    }

    /// Où la main se trouve à la fin.
    pub fn exit(&self) -> [f32; 2] {
        if self.wheel { CENTER } else { self.ball(self.end()) }
    }

    /// Étapes du glissé : la bille doit y être suivie. La dernière est la fin, les retours en sont.
    pub fn steps(&self) -> u32 {
        let lap = self.length / u32::from(self.laps.max(1));
        u32::from(self.laps) * ((lap + 175) / 350).max(1)
    }
}

pub fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Suite de mouvements d'une mesure.
#[derive(Clone, Copy)]
enum Walk {
    Arc(f32),
    ZigZag,
    Drift,
}

/// Une roue remplit la montée qui précède un passage plus fort.
fn wheels(map: &TrackMap) -> Vec<Range<u32>> {
    let mut out: Vec<Range<u32>> = Vec::new();
    for w in map.sections.windows(2) {
        let end = w[1].start_ms.saturating_sub(450);
        let from = end.saturating_sub(WHEEL[0]);
        let far = out.last().is_none_or(|r| from > r.end + WHEEL[1]);
        if w[1].level > w[0].level && from > 12_000 && from > w[0].start_ms && far {
            out.push(from..end);
        }
    }
    out
}

/// Parcours d'un morceau. Même carte et même niveau : même parcours.
pub fn chart(map: &TrackMap, level: Level) -> Vec<Target> {
    let r = Tuning::new(level, Mods::default()).radius();
    let mut picks = pick::choose(map, level, GAPS);
    let turns = wheels(map);
    picks.retain(|p| !turns.iter().any(|w| p.ms + 500 > w.start && p.ms < w.end + 420));
    let mut wheels = turns.into_iter().peekable();
    let mut dice = Dice(map.seed ^ (0x100 + level as u64));
    let mut heights: Vec<u32> = picks.iter().map(|p| pitch(&p.onset)).collect();
    heights.sort_unstable();
    let inside = |p: [f32; 2]| (r..=WIDE - r).contains(&p[0]) && (r..=1.0 - r).contains(&p[1]);
    let mut out: Vec<Target> = Vec::with_capacity(picks.len());
    let (mut at, mut angle) = (CENTER, dice.unit() * TAU);
    let mut walk = Walk::Drift;
    let (mut free, mut number) = (0u32, 0u8);
    let (mut skip, mut since) = (0, 4);
    for (i, p) in picks.iter().enumerate() {
        while let Some(w) = wheels.next_if(|w| w.start < p.ms) {
            let wheel = Target { length: w.end - w.start, wheel: true, ..Target::circle(w.start, CENTER, 1) };
            out.push(wheel);
            (at, free, number) = (CENTER, w.end, 8);
        }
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
        let far = (pause * speed).clamp(r * 1.5, 0.6);
        angle += match walk {
            Walk::Arc(k) => k,
            Walk::ZigZag => PI - 0.6 * (dice.unit() + 0.4),
            Walk::Drift => (dice.unit() - 0.5) * 2.2,
        };
        // Un son grave tire vers le bas, un son aigu vers le haut.
        let rank = heights.partition_point(|h| *h < pitch(&p.onset)) as f32 / heights.len() as f32;
        let pull = (0.8 - rank * 0.6 - at[1]) * 0.25 * far;
        let near = |q: [f32; 2]| {
            out.iter().rev().take(4).any(|t| distance(t.at, q).min(distance(t.to, q)) < r * 1.4)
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
        let (q, a) = best.unwrap_or((CENTER, angle));
        (at, angle) = (q, a);
        let mut t = Target::circle(p.ms, at, number);
        // Jamais deux trajets de suite : ils cachent le rythme.
        since += 1;
        if p.held_ms >= HOLD && since > 4 {
            let end = picks.get(i + 4).map_or(map.duration_ms, |n| n.ms.saturating_sub(180));
            t.length = p.held_ms.min(1500).min(end.saturating_sub(p.ms));
            if t.length >= 800 && dice.unit() < 0.45 {
                t.laps = if t.length >= 1200 && dice.unit() < 0.4 { 3 } else { 2 };
            }
            let lap = t.length as f32 / 1000.0 / f32::from(t.laps);
            let far = (lap * speed * 0.7).clamp(r * 2.2, 0.5);
            let curve = (dice.unit() - 0.5) * 1.1;
            let found = (0..16).find_map(|i| {
                let a = angle + i as f32 * TAU / 16.0;
                let (dx, dy) = (a.cos() * far, a.sin() * far);
                t.to = [at[0] + dx, at[1] + dy];
                t.bend = [at[0] + dx * 0.5 - dy * curve, at[1] + dy * 0.5 + dx * curve];
                (1..=4).all(|k| inside(t.along(k as f32 / 4.0))).then_some(t)
            });
            t = found.unwrap_or(Target::circle(p.ms, at, number));
        }
        at = t.exit();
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
    /// Glissé en cours : étape attendue, étapes suivies, tête touchée, bille tenue.
    Following {
        next: u32,
        got: u32,
        head: Option<Grade>,
        held: bool,
    },
    /// Roue en cours : dernier angle de la main, angle parcouru, tours déjà payés.
    Turning {
        angle: Option<f32>,
        turned: f32,
        paid: u32,
    },
    Done(Grade),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub index: usize,
    pub at: [f32; 2],
    /// Rien : tête, étape d'un glissé ou tour de roue.
    pub grade: Option<Grade>,
    pub gap: f64,
    /// Fin d'une suite entière en « Parfait ».
    pub full: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Run {
    pub targets: Vec<Target>,
    pub states: Vec<State>,
    pub sheet: Sheet,
    pub life: Life,
    pub level: Level,
    pub mods: Mods,
    pub tune: Tuning,
    /// La tête d'un glissé compte selon sa précision.
    pub strict: bool,
    /// Moments forts : l'image s'anime, les règles ne changent pas.
    pub peaks: Vec<Range<u32>>,
    next: usize,
    clock: f64,
    /// Vrai tant que la suite numérotée est parfaite.
    clean: bool,
}

/// Points d'un objet selon la série.
pub fn points(worth: u64, combo: u32, level: Level, mods: Mods) -> u64 {
    let hard = [2.0, 3.0, 4.0, 5.0][level as usize];
    (worth as f64 * (1.0 + f64::from(combo.saturating_sub(1)) * hard / 25.0) * mods.factor()) as u64
}

pub fn hot(peaks: &[Range<u32>], ms: f64) -> bool {
    peaks.iter().any(|p| (f64::from(p.start)..f64::from(p.end)).contains(&ms))
}

impl Run {
    pub fn new(targets: Vec<Target>, level: Level, mods: Mods) -> Self {
        Self {
            states: vec![State::Coming; targets.len()],
            targets,
            level,
            mods,
            tune: Tuning::new(level, mods),
            life: Life { value: 1.0, safe: mods.has(crate::tune::Mod::Safe) },
            clean: true,
            ..Default::default()
        }
    }

    pub fn over(&self) -> bool {
        self.sheet.lost || self.states[self.next..].iter().all(|s| matches!(s, State::Done(_)))
    }

    pub fn end(&self) -> f64 {
        self.targets.iter().map(Target::end).fold(0.0, f64::max)
    }

    /// Cibles à dessiner à l'instant `ms`, de la plus proche à la plus lointaine.
    pub fn visible(&self, ms: f64) -> impl Iterator<Item = (usize, &Target, State)> {
        let show = ms + self.tune.approach();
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
        let r = self.tune.radius() * 1.05;
        for i in self.next..self.targets.len() {
            let t = self.targets[i];
            let gap = ms - f64::from(t.ms);
            if gap < -self.tune.windows()[2] {
                break;
            }
            let free = match self.states[i] {
                State::Coming => true,
                // La tête peut encore se toucher après son instant.
                State::Following { next: 1, head: None, .. } => true,
                _ => false,
            };
            if !free || t.wheel || distance(t.at, at) > r {
                continue;
            }
            let Some(grade) = self.tune.grade(gap) else { continue };
            if t.path() {
                self.states[i] = State::Following { next: 1, got: 0, head: Some(grade), held: true };
                self.sheet.step();
                self.sheet.score += self.worth(30);
                return Some(Hit { index: i, at: t.at, grade: None, gap, full: false });
            }
            return Some(self.settle(i, grade, gap));
        }
        None
    }

    fn worth(&self, base: u64) -> u64 {
        points(base, 1, self.level, self.mods)
    }

    /// Juge un objet.
    fn settle(&mut self, i: usize, grade: Grade, gap: f64) -> Hit {
        let t = self.targets[i];
        self.states[i] = State::Done(grade);
        self.sheet.count(grade, gap);
        self.sheet.score += points(grade.worth(), self.sheet.combo, self.level, self.mods);
        if t.number == 1 {
            self.clean = true;
        }
        self.clean &= grade == Grade::Perfect;
        let last = self.targets.get(i + 1).is_none_or(|n| n.number == 1);
        let full = last && self.clean && !t.wheel;
        let care = self.tune.care(grade) + if full { 0.06 } else { 0.0 };
        self.sheet.lost |= self.life.add(care);
        Hit { index: i, at: t.exit(), grade: Some(grade), gap, full }
    }

    /// Fait passer le temps. `hand` : place de la souris ou du doigt ; `held` : vrai s'il appuie.
    pub fn advance(&mut self, ms: f64, hand: [f32; 2], held: bool) -> Vec<Hit> {
        let mut news = Vec::new();
        if self.sheet.lost {
            return news;
        }
        let dt = (ms - self.clock).clamp(0.0, 250.0) as f32 / 1000.0;
        self.clock = ms;
        // La santé baisse seulement quand il y a de quoi la remonter.
        if self.visible(ms).next().is_some() {
            self.sheet.lost |= self.life.add(-self.tune.drain() * dt);
        }
        for i in self.next..self.targets.len() {
            let t = self.targets[i];
            if ms < f64::from(t.ms) || self.sheet.lost {
                break;
            }
            if t.wheel {
                self.turn(i, ms, dt, hand, held, &mut news);
            } else if t.path() {
                self.follow(i, ms, hand, held, &mut news);
            } else if self.states[i] == State::Coming && ms - f64::from(t.ms) > self.tune.windows()[2] {
                news.push(self.settle(i, Grade::Miss, 0.0));
            }
        }
        while matches!(self.states.get(self.next), Some(State::Done(_))) {
            self.next += 1;
        }
        news
    }

    fn follow(&mut self, i: usize, ms: f64, hand: [f32; 2], held: bool, news: &mut Vec<Hit>) {
        let t = self.targets[i];
        let late = ms - f64::from(t.ms);
        let (mut next, mut got, mut head) = match self.states[i] {
            State::Following { next, got, head, .. } => (next, got, head),
            State::Done(_) => return,
            _ => (1, 0, None),
        };
        let count = t.steps();
        let on = held && distance(hand, t.ball(ms)) <= self.tune.radius() * LOOSE;
        let limit = self.tune.windows()[2].min(f64::from(t.length));
        if head.is_none() && next == 1 && late > limit {
            // Tête manquée : la série casse, la suite du glissé compte encore.
            self.sheet.combo = 0;
            self.clean = false;
            head = Some(Grade::Miss);
        }
        while next <= count && late >= f64::from(t.length) * f64::from(next) / f64::from(count) {
            let last = next == count;
            if on {
                got += 1;
                self.sheet.step();
                self.sheet.score += self.worth(if last { 30 } else { 10 });
                if !last {
                    news.push(Hit { index: i, at: t.ball(ms), grade: None, gap: 0.0, full: false });
                }
            } else if !last {
                self.sheet.combo = 0;
            }
            next += 1;
        }
        self.states[i] = State::Following { next, got, head, held: on };
        if next > count {
            let touched = head.filter(|h| *h != Grade::Miss);
            let share = (got + u32::from(touched.is_some())) as f32 / (count + 1) as f32;
            let mut grade = match share {
                s if s >= 0.999 => Grade::Perfect,
                s if s >= 0.5 => Grade::Good,
                s if s > 0.0 => Grade::Fair,
                _ => Grade::Miss,
            };
            if self.strict && grade != Grade::Miss {
                grade = grade.max(touched.unwrap_or(Grade::Fair));
            }
            news.push(self.settle(i, grade, 0.0));
        }
    }

    fn turn(&mut self, i: usize, ms: f64, dt: f32, hand: [f32; 2], held: bool, news: &mut Vec<Hit>) {
        let t = self.targets[i];
        let (old, mut turned, mut paid) = match self.states[i] {
            State::Turning { angle, turned, paid } => (angle, turned, paid),
            State::Done(_) => return,
            _ => (None, 0.0, 0),
        };
        let angle = held.then(|| (hand[1] - CENTER[1]).atan2(hand[0] - CENTER[0]));
        if let (Some(a), Some(b)) = (old, angle) {
            let step = (b - a + PI).rem_euclid(TAU) - PI;
            turned += step.abs().min(FASTEST * TAU * dt) * step.signum();
        }
        let (done, need) = (turned.abs() / TAU, self.need(&t));
        while (paid + 1) as f32 <= done {
            paid += 1;
            // Au-delà du plein, chaque tour rapporte bien plus et soigne.
            let extra = paid as f32 > need;
            self.sheet.score += self.worth(if extra { 1000 } else { 100 });
            if extra {
                self.life.add(0.03);
            }
            news.push(Hit { index: i, at: CENTER, grade: None, gap: 0.0, full: extra });
        }
        self.states[i] = State::Turning { angle, turned, paid };
        if ms >= t.end() {
            let grade = match done / need {
                s if s >= 1.0 => Grade::Perfect,
                s if s >= 0.85 => Grade::Good,
                s if s >= 0.6 => Grade::Fair,
                _ => Grade::Miss,
            };
            news.push(self.settle(i, grade, 0.0));
        }
    }

    /// Tours demandés par une roue.
    pub fn need(&self, t: &Target) -> f32 {
        (self.tune.spin() * t.length as f32 / 1000.0).max(1.0)
    }

    /// Démonstration : place de la main à l'instant `ms`, et cibles touchées.
    pub fn demo(&mut self, ms: f64) -> ([f32; 2], Vec<Hit>) {
        let mut hits = Vec::new();
        for i in self.next..self.targets.len() {
            let t = self.targets[i];
            if f64::from(t.ms) > ms {
                break;
            }
            if self.states[i] == State::Coming && !t.wheel {
                hits.extend(self.press(t.at, f64::from(t.ms)));
            }
        }
        let hand = self.hand(ms);
        hits.extend(self.advance(ms, hand, true));
        (hand, hits)
    }

    /// Chemin sans à-coups d'une cible à la suivante.
    fn hand(&self, ms: f64) -> [f32; 2] {
        let i = self.targets.partition_point(|t| f64::from(t.ms) <= ms);
        let during = |t: &Target| {
            if t.wheel {
                let a = (ms.min(t.end()) - f64::from(t.ms)) as f32 / 1000.0 * 4.2 * TAU;
                [CENTER[0] + a.cos() * 0.2, CENTER[1] + a.sin() * 0.2]
            } else {
                t.ball(ms)
            }
        };
        let before = i.checked_sub(1).map(|k| &self.targets[k]);
        let Some(next) = self.targets.get(i) else { return before.map_or(CENTER, during) };
        let (from, left) = match before {
            Some(t) if ms < t.end() => return during(t),
            Some(t) => (t.exit(), t.end()),
            None => (CENTER, f64::from(next.ms) - 800.0),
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
    use crate::tune::Mod;

    #[test]
    fn targets_stay_in_the_field_and_within_reach() {
        let map = song();
        let mut last = 0;
        for level in Level::ALL {
            let c = chart(&map, level);
            assert_eq!(c, chart(&map, level));
            assert!(c.len() > last, "{level:?} : {}", c.len());
            last = c.len();
            let r = Tuning::new(level, Mods::default()).radius();
            for p in c.iter().flat_map(|t| [0.0, 0.25, 0.5, 0.75, 1.0].map(|k| t.along(k))) {
                let ok = p[0] >= r && p[0] <= WIDE - r && p[1] >= r && p[1] <= 1.0 - r;
                assert!(ok, "{level:?} : {p:?}");
            }
            for w in c.windows(2) {
                let secs = (f64::from(w[1].ms) - w[0].end()) as f32 / 1000.0;
                assert!(secs >= 0.15, "{level:?} : {w:?}");
                let speed = distance(w[0].exit(), w[1].at) / secs;
                assert!(speed < 2.6, "{level:?} : {speed} par seconde");
            }
            // Le terrain est vraiment utilisé.
            let spread = |k: usize| {
                let v = c.iter().map(|t| t.at[k]);
                v.clone().fold(0.0, f32::max) - v.fold(9.0, f32::min)
            };
            assert!(spread(0) > 0.6 && spread(1) > 0.4, "{level:?} : {} × {}", spread(0), spread(1));
        }
        let c = chart(&map, Level::Normal);
        assert!(c.iter().any(Target::path) && c.iter().filter(|t| t.wheel).count() == 1);
        assert!(c.iter().any(|t| t.laps > 1), "aucun retour");
    }

    fn simple() -> Run {
        let path =
            Target { length: 1000, to: [0.9, 0.5], bend: [0.75, 0.5], ..Target::circle(1600, [0.6, 0.5], 1) };
        let list = vec![Target::circle(1000, [0.3, 0.3], 1), path, Target::circle(3000, [0.2, 0.8], 2)];
        Run::new(list, Level::Normal, Mods::default())
    }

    #[test]
    fn place_and_time_both_count() {
        let mut r = simple();
        // Précision 4 : 56, 108 et 160 ms.
        assert_eq!(r.press([0.3, 0.3], 830.0), None, "trop tôt");
        assert_eq!(r.press([0.5, 0.3], 1000.0), None, "à côté");
        assert_eq!(r.press([0.32, 0.31], 1080.0).unwrap().grade, Some(Grade::Good));
        assert_eq!(r.press([0.6, 0.5], 1600.0).unwrap().grade, None);
        // Le trajet est suivi jusqu'au bout, avec un peu de retard.
        let mut last = Vec::new();
        for i in 1..=100 {
            let ms = 1600.0 + f64::from(i) * 10.0;
            let hand = r.targets[1].ball(ms - 60.0);
            last = r.advance(ms, hand, true);
        }
        assert_eq!(last.last().unwrap().grade, Some(Grade::Perfect));
        // Un cercle, une tête, trois étapes, puis le jugement du glissé.
        assert_eq!((r.sheet.combo, r.sheet.counts), (6, [1, 1, 0, 0]));
        assert_eq!(r.sheet.score, 100 + 30 + 10 + 10 + 30 + 300 * (25 + 5 * 3) / 25);
        assert_eq!(r.advance(3200.0, CENTER, false)[0].grade, Some(Grade::Miss));
        assert!(r.over());
        assert_eq!((r.sheet.counts, r.sheet.combo), ([1, 1, 0, 1], 0));
    }

    #[test]
    fn a_late_head_still_gives_the_full_value_unless_strict() {
        for (strict, want) in [(false, Grade::Perfect), (true, Grade::Fair)] {
            let mut r = Run { strict, ..simple() };
            r.press([0.3, 0.3], 1000.0);
            r.advance(1700.0, [0.6, 0.5], false);
            assert!(r.press([0.6, 0.5], 1750.0).is_some(), "150 ms de retard : jugement 50");
            let mut last = None;
            for i in 16..=100 {
                let ms = 1600.0 + f64::from(i) * 10.0;
                last = r.advance(ms, r.targets[1].ball(ms), true).last().copied().or(last);
            }
            assert_eq!(last.unwrap().grade, Some(want));
        }
    }

    #[test]
    fn letting_go_of_a_path_breaks_the_streak() {
        let mut r = simple();
        r.press([0.3, 0.3], 1000.0);
        r.press([0.6, 0.5], 1600.0);
        let mut last = Vec::new();
        for i in 1..=100 {
            last = r.advance(1600.0 + f64::from(i) * 10.0, CENTER, false);
        }
        // Seule la tête compte : 50, et la série est repartie de zéro.
        assert_eq!((last[0].grade, r.sheet.combo, r.sheet.longest), (Some(Grade::Fair), 1, 2));
    }

    #[test]
    fn a_wheel_wants_turns_and_pays_the_extra_ones() {
        let wheel = Target { length: 3000, wheel: true, ..Target::circle(1000, CENTER, 1) };
        let turn = |rate: f64, held: bool| {
            let mut r = Run::new(vec![wheel], Level::Normal, Mods::default());
            for i in 0..=250 {
                let ms = 1000.0 + f64::from(i) * 12.5;
                let a = (ms / 1000.0 * rate) as f32 * TAU;
                r.advance(ms, [CENTER[0] + a.cos() * 0.2, CENTER[1] + a.sin() * 0.2], held);
            }
            assert!(r.over());
            (r.states[0], r.sheet.score)
        };
        // Précision 4 : 1,8 tour par seconde, soit 5,4 tours.
        assert_eq!(turn(1.9, true).0, State::Done(Grade::Perfect));
        assert_eq!(turn(1.6, true).0, State::Done(Grade::Good));
        assert_eq!(turn(1.9, false).0, State::Done(Grade::Miss));
        assert!(turn(5.0, true).1 > turn(1.9, true).1 + 8000);
        // Tourner plus vite que la limite ne sert à rien.
        assert!(turn(14.0, true).1 <= turn(7.9, true).1 + 1200);
    }

    #[test]
    fn neglect_empties_the_gauge_and_ends_the_game() {
        let c = chart(&song(), Level::Hard);
        let mut r = Run::new(c.clone(), Level::Hard, Mods::default());
        let mut ms = 0.0;
        while !r.over() {
            ms += 16.0;
            r.advance(ms, CENTER, false);
        }
        assert!(r.sheet.lost && ms < 15_000.0 && r.sheet.stars() == 0, "{ms}");
        let mut m = Mods::default();
        m.toggle(Mod::Safe);
        let mut r = Run::new(c, Level::Hard, m);
        (0..5000).for_each(|i| drop(r.advance(f64::from(i) * 16.0, CENTER, false)));
        assert!(!r.sheet.lost && r.over());
    }

    #[test]
    fn the_demo_reaches_every_target() {
        for level in Level::ALL {
            let mut hard = Mods::default();
            hard.toggle(Mod::Hard);
            for mods in [Mods::default(), hard] {
                let mut r = Run::new(chart(&song(), level), level, mods);
                let mut full = 0;
                for i in 0..4000 {
                    full +=
                        r.demo(f64::from(i) * 16.7).1.iter().filter(|h| h.full && h.grade.is_some()).count();
                }
                let n = r.targets.len() as u32;
                assert_eq!((r.over(), r.sheet.counts), (true, [n, 0, 0, 0]), "{level:?}");
                assert!(r.sheet.combo >= n && full > 3 && r.life.value > 0.9);
            }
        }
    }

    #[test]
    fn peaks_are_the_strongest_part() {
        let peaks = pick::peaks(&song());
        assert_eq!((peaks.len(), peaks[0].clone()), (1, 40_000..62_000));
        assert!(hot(&peaks, 45_000.0) && !hot(&peaks, 20_000.0));
    }
}
