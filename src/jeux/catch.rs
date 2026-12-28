//! « Récolte » : des fruits tombent en musique, un plateau les attrape.

use crate::aim::{Target, WIDE, points};
use crate::tune::{Mod, Mods, Tuning};
use crate::{Dice, Grade, Level, Life, Sheet};
use std::ops::Range;

/// Vitesses du plateau, en largeurs de terrain par seconde : au pas, puis en élan.
pub const WALK: f32 = 0.95;
pub const DASH: f32 = 2.4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Fruit,
    /// Petit fruit le long d'un trajet.
    Drop,
    /// En prime : le manquer ne coûte rien.
    Banana,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fall {
    pub ms: u32,
    /// De 0 à 1.
    pub x: f32,
    pub kind: Kind,
}

/// Fruits d'un parcours de « Cercles » : la hauteur devient du temps.
pub fn chart(targets: &[Target], seed: u64) -> Vec<Fall> {
    let mut dice = Dice(seed ^ 0xF0_17);
    let mut out = Vec::new();
    for t in targets {
        let mut put = |ms: u32, x: f32, kind| out.push(Fall { ms, x, kind });
        if t.wheel {
            (0..t.length / 110).for_each(|i| put(t.ms + i * 110, 0.05 + 0.9 * dice.unit(), Kind::Banana));
            continue;
        }
        put(t.ms, t.at[0] / WIDE, Kind::Fruit);
        if t.path() {
            let n = t.steps() * 2;
            for i in 1..=n {
                let ms = t.ms + t.length * i / n;
                let kind = if i == n { Kind::Fruit } else { Kind::Drop };
                put(ms, t.ball(f64::from(ms))[0] / WIDE, kind);
            }
        }
    }
    out
}

/// Demi-largeur du plateau.
pub fn half(tune: &Tuning) -> f32 {
    tune.radius() * 0.95
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub fall: Fall,
    pub caught: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Run {
    pub falls: Vec<Fall>,
    pub sheet: Sheet,
    pub life: Life,
    pub level: Level,
    pub mods: Mods,
    pub tune: Tuning,
    pub peaks: Vec<Range<u32>>,
    /// Place du plateau, de 0 à 1.
    pub x: f32,
    next: usize,
}

impl Run {
    pub fn new(falls: Vec<Fall>, level: Level, mods: Mods) -> Self {
        Self {
            falls,
            level,
            mods,
            tune: Tuning::new(level, mods),
            life: Life { value: 1.0, safe: mods.has(Mod::Safe) },
            x: 0.5,
            ..Default::default()
        }
    }

    pub fn over(&self) -> bool {
        self.sheet.lost || self.next >= self.falls.len()
    }

    pub fn end(&self) -> f64 {
        self.falls.last().map_or(0.0, |f| f64::from(f.ms))
    }

    pub fn coming(&self) -> &[Fall] {
        &self.falls[self.next.min(self.falls.len())..]
    }

    /// Va vers `aim` sans dépasser la vitesse permise.
    pub fn go(&mut self, aim: f32, dt: f32) {
        self.x = (self.x + (aim - self.x).clamp(-DASH * dt, DASH * dt)).clamp(0.0, 1.0);
    }

    /// Marche dans un sens, de −1 à 1.
    pub fn walk(&mut self, way: f32, dash: bool, dt: f32) {
        self.x = (self.x + way * dt * if dash { DASH } else { WALK }).clamp(0.0, 1.0);
    }

    pub fn advance(&mut self, ms: f64) -> Vec<Hit> {
        let mut out = Vec::new();
        while let Some(f) = self.coming().first().copied().filter(|f| f64::from(f.ms) <= ms) {
            if self.sheet.lost {
                break;
            }
            self.next += 1;
            let caught = (f.x - self.x).abs() <= half(&self.tune) + 0.012;
            let share = [1.0, 0.25, 0.0][f.kind as usize];
            match (caught, f.kind) {
                (true, Kind::Banana) => {
                    self.sheet.score += points(110, 1, self.level, self.mods);
                    self.life.add(0.01);
                }
                (false, Kind::Banana) => {}
                (true, kind) => {
                    self.sheet.count(Grade::Perfect, 0.0);
                    let worth = if kind == Kind::Drop { 30 } else { 300 };
                    self.sheet.score += points(worth, self.sheet.combo, self.level, self.mods);
                    self.life.add(self.tune.care(Grade::Perfect) * share);
                }
                (false, _) => {
                    self.sheet.count(Grade::Miss, 0.0);
                    self.sheet.lost |= self.life.add(self.tune.care(Grade::Miss) * share);
                }
            }
            out.push(Hit { fall: f, caught });
        }
        out
    }

    /// Démonstration : le plateau vise le prochain fruit.
    pub fn demo(&mut self, ms: f64, dt: f32) -> Vec<Hit> {
        if let Some(f) = self.coming().first().copied() {
            self.go(f.x, dt);
        }
        self.advance(ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aim;
    use crate::fake::song;

    #[test]
    fn every_fruit_can_be_caught() {
        for level in Level::ALL {
            let falls = chart(&aim::chart(&song(), level), 42);
            assert!(falls.windows(2).all(|w| w[0].ms <= w[1].ms), "{level:?}");
            assert!(falls.iter().all(|f| (0.0..=1.0).contains(&f.x)));
            let needed = falls.iter().filter(|f| f.kind != Kind::Banana).count() as u32;
            let mut r = Run::new(falls, level, Mods::default());
            (0..4000).for_each(|i| drop(r.demo(f64::from(i) * 16.7, 0.0167)));
            assert!(r.over() && !r.sheet.lost);
            assert_eq!(r.sheet.counts, [needed, 0, 0, 0], "{level:?}");
        }
    }

    #[test]
    fn standing_still_loses_and_bananas_are_free() {
        let falls = chart(&aim::chart(&song(), Level::Hard), 42);
        let mut r = Run::new(falls, Level::Hard, Mods::default());
        r.x = 0.0;
        (0..4000).for_each(|i| drop(r.advance(f64::from(i) * 16.7)));
        assert!(r.sheet.lost);
        let banana = Fall { ms: 100, x: 0.9, kind: Kind::Banana };
        let mut r = Run::new(vec![banana], Level::Hard, Mods::default());
        assert!(!r.advance(200.0)[0].caught && r.sheet.total() == 0 && r.life.value == 1.0);
    }
}
