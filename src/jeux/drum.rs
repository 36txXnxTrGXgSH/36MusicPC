//! « Tambour » : une seule file de notes, le centre pour les rouges, le bord pour les bleues.

use crate::aim::{hot, points};
use crate::pick::{self, pitch};
use crate::tune::{Mod, Mods, Tuning};
use crate::{Grade, Level, Life, Sheet};
use m36_analyse::TrackMap;
use std::ops::Range;

const GAPS: [u32; 4] = [420, 240, 160, 105];
/// Temps laissé pour doubler une grosse note, en millisecondes.
const TWICE: f64 = 45.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Note {
    pub ms: u32,
    /// Bleue : à frapper sur le bord.
    pub rim: bool,
    /// Grosse note : deux frappes ensemble doublent ses points.
    pub big: bool,
    /// Roulement : durée pendant laquelle chaque frappe rapporte.
    pub length: u32,
}

/// Partition d'un morceau.
pub fn chart(map: &TrackMap, level: Level) -> Vec<Note> {
    let picks = pick::choose(map, level, GAPS);
    // Quatre notes sur dix sont bleues, les plus aiguës ; à hauteur égale, la place dans la mesure
    // décide.
    let tone = |p: &pick::Pick| (pitch(&p.onset), p.beat.unwrap_or(0) % 2, p.step);
    let mut tones: Vec<_> = picks.iter().map(tone).collect();
    tones.sort_unstable();
    let limit = tones.get(tones.len() * 6 / 10).copied().unwrap_or_default();
    let mut out: Vec<Note> = Vec::with_capacity(picks.len());
    let (mut skip, mut since) = (0, 0);
    for p in picks.iter().filter(|p| p.ms >= 700) {
        if p.ms < skip {
            continue;
        }
        since += 1;
        let roll = p.held_ms >= 700 && since > [8, 12, 20, 32][level as usize];
        let length = if roll { p.held_ms.min(1800) } else { 0 };
        if roll {
            (skip, since) = (p.ms + length + 200, 0);
        }
        let big = !roll && p.beat == Some(0) && p.onset.force > 170 && p.twin.is_some();
        out.push(Note { ms: p.ms, rim: tone(p) >= limit && tone(p) > tones[0], big, length });
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum State {
    Coming,
    Done(Grade),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub rim: bool,
    /// Rien : une frappe de roulement, ou la seconde d'une grosse note.
    pub grade: Option<Grade>,
    pub gap: f64,
}

#[derive(Debug, Clone, Default)]
pub struct Run {
    pub notes: Vec<Note>,
    pub states: Vec<State>,
    pub sheet: Sheet,
    pub life: Life,
    pub level: Level,
    pub mods: Mods,
    pub tune: Tuning,
    pub peaks: Vec<Range<u32>>,
    next: usize,
    /// Grosse note déjà frappée une fois : couleur, instant et points.
    pair: Option<(bool, f64, u64)>,
}

impl Run {
    pub fn new(notes: Vec<Note>, level: Level, mods: Mods) -> Self {
        Self {
            states: vec![State::Coming; notes.len()],
            notes,
            level,
            mods,
            tune: Tuning::new(level, mods),
            life: Life { value: 1.0, safe: mods.has(Mod::Safe) },
            ..Default::default()
        }
    }

    pub fn over(&self) -> bool {
        self.sheet.lost || self.next >= self.notes.len()
    }

    pub fn end(&self) -> f64 {
        self.notes.last().map_or(0.0, |n| f64::from(n.ms + n.length))
    }

    /// Vingt pour cent de plus pendant un moment fort.
    fn pay(&mut self, worth: u64, ms: f64) -> u64 {
        let p = points(worth, self.sheet.combo.min(100), self.level, self.mods);
        let p = if hot(&self.peaks, ms) { p * 6 / 5 } else { p };
        self.sheet.score += p;
        p
    }

    fn settle(&mut self, i: usize, grade: Grade, gap: f64) {
        self.states[i] = State::Done(grade);
        self.sheet.count(grade, gap);
        self.sheet.lost |= self.life.add(self.tune.care(grade) * 0.8);
    }

    /// Une frappe, au centre ou sur le bord.
    pub fn strike(&mut self, rim: bool, ms: f64) -> Option<Hit> {
        if let Some((side, at, p)) = self.pair.take()
            && side == rim
            && ms - at <= TWICE
        {
            self.sheet.score += p;
            return Some(Hit { rim, grade: None, gap: 0.0 });
        }
        let [_, wide, _] = self.tune.windows();
        for i in self.next..self.notes.len() {
            let n = self.notes[i];
            let gap = ms - f64::from(n.ms);
            if gap < -wide {
                return None;
            }
            if self.states[i] != State::Coming {
                continue;
            }
            if n.length > 0 {
                if gap < 0.0 || gap > f64::from(n.length) {
                    continue;
                }
                self.pay(100, ms);
                return Some(Hit { rim, grade: None, gap: 0.0 });
            }
            if gap > wide {
                continue;
            }
            // Une mauvaise couleur vaut un raté, comme une frappe trop loin.
            let grade = match self.tune.grade(gap) {
                Some(g @ (Grade::Perfect | Grade::Good)) if n.rim == rim => g,
                _ => Grade::Miss,
            };
            self.settle(i, grade, if grade == Grade::Miss { 0.0 } else { gap });
            let p = self.pay(grade.worth(), ms);
            if n.big && grade != Grade::Miss {
                self.pair = Some((rim, ms, p));
            }
            return Some(Hit { rim, grade: Some(grade), gap });
        }
        None
    }

    pub fn advance(&mut self, ms: f64) -> Vec<Hit> {
        let mut out = Vec::new();
        let [_, wide, _] = self.tune.windows();
        while let Some(n) = self.notes.get(self.next).copied().filter(|_| !self.sheet.lost) {
            let gone = f64::from(n.ms + n.length) + if n.length > 0 { 0.0 } else { wide };
            if self.states[self.next] == State::Coming {
                if ms <= gone {
                    break;
                }
                if n.length > 0 {
                    // Un roulement ne se rate pas.
                    self.states[self.next] = State::Done(Grade::Perfect);
                } else {
                    self.settle(self.next, Grade::Miss, 0.0);
                    out.push(Hit { rim: n.rim, grade: Some(Grade::Miss), gap: 0.0 });
                }
            }
            self.next += 1;
        }
        out
    }

    /// Démonstration : frappes justes jusqu'à l'instant `ms`.
    pub fn demo(&mut self, ms: f64) -> Vec<Hit> {
        let mut out = Vec::new();
        for i in self.next..self.notes.len() {
            let n = self.notes[i];
            if f64::from(n.ms) > ms {
                break;
            }
            if self.states[i] != State::Coming {
                continue;
            }
            if n.length > 0 {
                // Huit frappes par seconde.
                if (ms / 125.0) as u64 != ((ms - 17.0) / 125.0) as u64 {
                    out.extend(self.strike(false, ms));
                }
                continue;
            }
            out.extend(self.strike(n.rim, f64::from(n.ms)));
            if n.big {
                out.extend(self.strike(n.rim, f64::from(n.ms)));
            }
        }
        out.extend(self.advance(ms));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::song;

    #[test]
    fn both_colors_are_used_and_the_demo_is_perfect() {
        let mut last = 0;
        for level in Level::ALL {
            let c = chart(&song(), level);
            assert!(c.len() > last, "{level:?} : {}", c.len());
            last = c.len();
            let rims = c.iter().filter(|n| n.rim).count();
            assert!(rims * 8 > c.len() && rims < c.len(), "{level:?} : {rims} bleues sur {}", c.len());
            assert!(c.windows(2).all(|w| w[1].ms >= w[0].ms + w[0].length + 100));
            let judged = c.iter().filter(|n| n.length == 0).count() as u32;
            let mut r = Run::new(c, level, Mods::default());
            (0..4000).for_each(|i| drop(r.demo(f64::from(i) * 16.7)));
            assert!(r.over());
            assert_eq!(r.sheet.counts, [judged, 0, 0, 0], "{level:?}");
        }
        assert!(chart(&song(), Level::Hard).iter().any(|n| n.big));
        assert!(chart(&song(), Level::Normal).iter().any(|n| n.length > 0));
    }

    fn one(note: Note, peaks: Vec<Range<u32>>) -> Run {
        Run { peaks, ..Run::new(vec![note], Level::Normal, Mods::default()) }
    }

    #[test]
    fn color_time_and_strong_moments_count() {
        let note = Note { ms: 1000, rim: true, big: false, length: 0 };
        let mut r = one(note, Vec::new());
        assert_eq!(r.strike(true, 800.0), None);
        assert_eq!(r.strike(true, 1010.0).unwrap().grade, Some(Grade::Perfect));
        let plain = r.sheet.score;
        let mut r = one(note, vec![0..2000, 5000..6000]);
        r.strike(true, 1010.0);
        assert_eq!((plain, r.sheet.score), (300, 360));
        let mut r = one(note, Vec::new());
        assert_eq!(r.strike(false, 1000.0).unwrap().grade, Some(Grade::Miss));
        let mut r = one(note, Vec::new());
        assert_eq!((r.advance(1200.0).len(), r.sheet.counts[3]), (1, 1));
    }

    #[test]
    fn a_big_note_struck_twice_pays_twice() {
        let note = Note { ms: 1000, rim: false, big: true, length: 0 };
        let mut r = one(note, Vec::new());
        r.strike(false, 1000.0);
        r.strike(false, 1020.0);
        assert_eq!((r.sheet.score, r.sheet.combo), (600, 1));
        let mut r = one(Note { length: 1000, big: false, ..note }, Vec::new());
        for i in 0..5 {
            r.strike(i % 2 == 0, 1100.0 + f64::from(i) * 100.0);
        }
        assert_eq!(r.sheet.score, 500);
    }
}
