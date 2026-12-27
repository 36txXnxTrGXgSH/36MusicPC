//! « Pistes » : des notes défilent vers une ligne, une touche par piste.

use crate::pick::{self, Pick, pitch};
use crate::{Dice, Grade, Level, Sheet};
use m36_analyse::TrackMap;

pub const MOST: usize = 5;
/// Écarts minimaux entre deux notes selon le niveau, en millisecondes.
const GAPS: [u32; 4] = [440, 260, 150, 95];
/// Une note plus courte ne se tient pas.
const HOLD: u32 = 350;
/// Relâcher un peu avant la fin compte quand même.
const EARLY: f64 = 130.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Note {
    pub ms: u32,
    pub lane: u8,
    /// Durée à tenir, zéro pour une note simple.
    pub length: u32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Chart {
    pub lanes: usize,
    pub notes: Vec<Note>,
}

pub fn lanes(level: Level) -> usize {
    [3, 4, 5, 5][level as usize]
}

/// Partition d'un morceau. Même carte et même niveau : même partition.
pub fn chart(map: &TrackMap, level: Level) -> Chart {
    let lanes = lanes(level);
    let picks = pick::choose(map, level, GAPS);
    let mut dice = Dice(map.seed ^ level as u64);
    // Chaque piste reçoit une part égale des hauteurs : graves à gauche, aigus à droite.
    let mut heights: Vec<u32> = picks.iter().map(|p| pitch(&p.onset)).collect();
    heights.sort_unstable();
    // Un son répété occupe toute sa part, selon la place dans la mesure : le même passage donne
    // le même motif, qui s'apprend.
    let home = |v: u32, p: &Pick, dice: &mut Dice| {
        let part = match p.beat {
            Some(b) => {
                let turn = Dice(map.seed.wrapping_add(u64::from(p.group))).roll() % 16;
                let k = u64::from(b * 4 + p.step);
                ((k * 7 + turn) % 16) as f32 / 16.0 + 0.03
            }
            None => dice.unit(),
        };
        let (a, b) = (heights.partition_point(|h| *h < v), heights.partition_point(|h| *h <= v));
        let rank = a as f32 + part * (b - a) as f32;
        ((rank / heights.len().max(1) as f32 * lanes as f32) as usize).min(lanes - 1)
    };
    let mut out = Chart { lanes, notes: Vec::with_capacity(picks.len()) };
    let (mut last, mut same) = (usize::MAX, 0);
    // Une piste est occupée jusqu'à la fin de sa note tenue.
    let (mut busy, mut holding) = ([0u32; MOST], 0);
    for p in picks {
        let ms = p.ms;
        let mut lane = home(pitch(&p.onset), &p, &mut dice);
        same = if lane == last { same + 1 } else { 0 };
        // Le même son répété se promène sur les pistes voisines.
        if same >= 2 || busy[lane] > ms {
            let step = if dice.unit() < 0.5 { 1 } else { lanes - 1 };
            lane = (lane + step) % lanes;
            if busy[lane] > ms {
                lane = (0..lanes).min_by_key(|l| busy[*l]).unwrap_or(lane);
            }
            same = 0;
        }
        last = lane;
        // Une seule note tenue à la fois.
        let length = if p.held_ms >= HOLD && ms >= holding { p.held_ms.min(3000) } else { 0 };
        holding = holding.max(ms + length);
        busy[lane] = ms + length + 60;
        out.notes.push(Note { ms, lane: lane as u8, length });
        // Deux touches ensemble : sur les premiers temps, partout au niveau expert.
        let double = match level {
            Level::Easy => false,
            Level::Normal => p.beat == Some(0) && dice.unit() < 0.35,
            Level::Hard => p.beat.is_none_or(|b| b % 2 == 0) && dice.unit() < 0.6,
            Level::Expert => dice.unit() < 0.8,
        };
        if let Some(t) = p.twin.filter(|_| double) {
            let mut other = home(pitch(&t), &p, &mut dice);
            if other == lane {
                other = (lane + 1 + (dice.unit() * (lanes - 1) as f32) as usize) % lanes;
            }
            if busy[other] <= ms {
                busy[other] = ms + 60;
                out.notes.push(Note { ms, lane: other as u8, length: 0 });
            }
        }
    }
    out.notes.sort_by_key(|n| (n.ms, n.lane));
    out
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum State {
    Coming,
    /// Touchée et tenue.
    Held,
    Done(Grade),
}

/// Ce qui vient d'arriver, pour l'image et le son.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub lane: u8,
    pub grade: Grade,
    /// Écart en millisecondes : négatif, en avance.
    pub gap: f64,
}

/// Une partie en cours.
#[derive(Debug, Clone, Default)]
pub struct Run {
    pub chart: Chart,
    pub states: Vec<State>,
    pub sheet: Sheet,
    level: Level,
    /// Première note pas encore jugée.
    next: usize,
}

impl Run {
    pub fn new(chart: Chart, level: Level) -> Self {
        Self { states: vec![State::Coming; chart.notes.len()], chart, level, ..Default::default() }
    }

    pub fn over(&self) -> bool {
        self.states.iter().all(|s| matches!(s, State::Done(_)))
    }

    /// Fin de la dernière note, en millisecondes.
    pub fn end(&self) -> f64 {
        self.chart.notes.iter().map(|n| n.ms + n.length).max().map_or(0.0, f64::from)
    }

    /// Une touche s'enfonce à l'instant `ms`.
    pub fn press(&mut self, lane: u8, ms: f64) -> Option<Hit> {
        let [_, wide] = self.level.windows();
        for i in self.next..self.chart.notes.len() {
            let n = self.chart.notes[i];
            let gap = ms - f64::from(n.ms);
            if gap < -wide {
                break;
            }
            if n.lane != lane || self.states[i] != State::Coming {
                continue;
            }
            if let Some(grade) = Grade::of(gap, self.level) {
                self.states[i] = if n.length > 0 { State::Held } else { State::Done(grade) };
                self.sheet.note(grade, gap);
                return Some(Hit { lane, grade, gap });
            }
        }
        // Appuyer au hasard casse la série dans les niveaux élevés.
        if self.level >= Level::Hard {
            self.sheet.combo = 0;
        }
        None
    }

    /// Une touche se relève à l'instant `ms`. Vrai si une note tenue va jusqu'au bout.
    pub fn release(&mut self, lane: u8, ms: f64) -> bool {
        let Some(i) = self.held(lane) else { return false };
        let n = self.chart.notes[i];
        let full = ms >= f64::from(n.ms + n.length) - EARLY;
        self.finish(i, full);
        full
    }

    fn held(&self, lane: u8) -> Option<usize> {
        self.states
            .iter()
            .enumerate()
            .skip(self.next)
            .find(|(i, s)| **s == State::Held && self.chart.notes[*i].lane == lane)
            .map(|(i, _)| i)
    }

    fn finish(&mut self, i: usize, full: bool) {
        self.states[i] = State::Done(if full { Grade::Perfect } else { Grade::Good });
        if full {
            self.sheet.bonus();
        }
    }

    /// Fait passer le temps : les notes dépassées sont ratées, les notes tenues se terminent.
    pub fn advance(&mut self, ms: f64) -> Vec<Hit> {
        let [_, wide] = self.level.windows();
        let mut missed = Vec::new();
        for i in self.next..self.chart.notes.len() {
            let n = self.chart.notes[i];
            let gap = ms - f64::from(n.ms);
            if gap < 0.0 {
                break;
            }
            match self.states[i] {
                State::Coming if gap > wide => {
                    self.states[i] = State::Done(Grade::Miss);
                    self.sheet.note(Grade::Miss, 0.0);
                    missed.push(Hit { lane: n.lane, grade: Grade::Miss, gap });
                }
                State::Held if gap >= f64::from(n.length) => self.finish(i, true),
                _ => {}
            }
        }
        while matches!(self.states.get(self.next), Some(State::Done(_))) {
            self.next += 1;
        }
        missed
    }

    /// Démonstration : gestes parfaits jusqu'à l'instant `ms`. Rend les notes touchées.
    pub fn demo(&mut self, ms: f64) -> Vec<Hit> {
        let mut hits = Vec::new();
        for i in self.next..self.chart.notes.len() {
            let n = self.chart.notes[i];
            if f64::from(n.ms) > ms {
                break;
            }
            if self.states[i] == State::Coming {
                hits.extend(self.press(n.lane, f64::from(n.ms)));
            }
        }
        self.advance(ms);
        hits
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::song;

    #[test]
    fn charts_are_playable_and_repeatable() {
        let map = song();
        let mut last = 0;
        for level in Level::ALL {
            let c = chart(&map, level);
            assert_eq!(c, chart(&map, level), "{level:?}");
            assert!(c.notes.len() > last, "{level:?} : {} après {last}", c.notes.len());
            last = c.notes.len();
            let mut used = vec![0; c.lanes];
            for n in &c.notes {
                used[usize::from(n.lane)] += 1;
                // Chaque note tombe sur une attaque réelle.
                assert!(map.onsets.iter().any(|o| o.ms == n.ms), "{n:?}");
            }
            assert!(used.iter().all(|u| *u * 20 > c.notes.len()), "{level:?} : {used:?}");
            for lane in 0..c.lanes as u8 {
                let own: Vec<_> = c.notes.iter().filter(|n| n.lane == lane).collect();
                for p in own.windows(2) {
                    let free = p[0].ms + p[0].length;
                    assert!(p[1].ms >= free + 60, "{level:?} : {p:?}");
                }
            }
            // Jamais plus de deux touches à la fois.
            assert!(c.notes.windows(3).all(|w| w[0].ms != w[2].ms));
        }
        let easy = chart(&map, Level::Easy);
        assert!(easy.notes.iter().all(|n| n.ms % 500 == 0), "le niveau facile reste sur les temps");
        assert!(easy.notes.windows(2).all(|w| w[1].ms - w[0].ms >= 440));
        assert!(chart(&map, Level::Expert).notes.windows(2).any(|w| w[0].ms == w[1].ms));
        assert!(easy.notes.iter().any(|n| n.length > 0), "aucune note tenue");
        let mut other = song();
        other.seed = 7;
        assert_ne!(chart(&other, Level::Expert), chart(&map, Level::Expert));
    }

    #[test]
    fn irregular_music_still_gives_notes() {
        let mut map = song();
        (map.steady, map.beats_ms) = (0.0, Vec::new());
        for level in Level::ALL {
            let c = chart(&map, level);
            assert!(c.notes.len() > 40, "{level:?} : {}", c.notes.len());
        }
        let empty = Chart { lanes: 4, notes: Vec::new() };
        assert_eq!(chart(&TrackMap { duration_ms: 9000, ..Default::default() }, Level::Normal), empty);
        assert!(Run::new(empty, Level::Normal).over());
    }

    fn simple(level: Level) -> Run {
        let note = |ms, lane, length| Note { ms, lane, length };
        Run::new(
            Chart { lanes: 4, notes: vec![note(1000, 0, 0), note(1500, 1, 0), note(2000, 2, 800)] },
            level,
        )
    }

    #[test]
    fn gestures_are_judged_by_their_gap() {
        let mut r = simple(Level::Normal);
        assert_eq!(r.press(0, 800.0), None);
        assert_eq!(r.press(1, 1000.0), None);
        let hit = r.press(0, 1020.0).unwrap();
        assert_eq!((hit.grade, hit.gap), (Grade::Perfect, 20.0));
        assert_eq!(r.press(0, 1021.0), None, "une note ne se touche qu'une fois");
        assert_eq!(r.press(1, 1420.0).unwrap().grade, Grade::Good);
        assert_eq!(r.press(2, 2000.0).unwrap().grade, Grade::Perfect);
        assert_eq!(r.states[2], State::Held);
        assert!(r.advance(2500.0).is_empty());
        assert!(r.release(2, 2700.0) && r.over());
        assert_eq!((r.sheet.score, r.sheet.combo, r.sheet.counts), (100 + 50 + 100 + 50, 3, [2, 1, 0]));
        assert!((r.sheet.drift() + 20.0).abs() < 1e-9);
    }

    #[test]
    fn missing_and_letting_go_cost() {
        let mut r = simple(Level::Normal);
        assert!(r.advance(1100.0).is_empty());
        let missed = r.advance(1200.0);
        assert_eq!((missed.len(), missed[0].grade), (1, Grade::Miss));
        r.press(1, 1500.0);
        r.press(2, 2000.0);
        let before = r.sheet.score;
        assert!(!r.release(2, 2300.0));
        assert_eq!((r.sheet.score, r.over()), (before, true));
        assert_eq!(r.sheet.accuracy(), 2.0 / 3.0);
        // Une touche au hasard casse la série seulement dans les niveaux élevés.
        for (level, combo) in [(Level::Normal, 1), (Level::Hard, 0)] {
            let mut r = simple(level);
            r.press(0, 1000.0);
            r.press(3, 1010.0);
            assert_eq!(r.sheet.combo, combo, "{level:?}");
        }
    }

    #[test]
    fn the_demo_is_perfect() {
        let c = chart(&song(), Level::Expert);
        let mut r = Run::new(c.clone(), Level::Expert);
        let mut hits = 0;
        for i in 0..4000 {
            hits += r.demo(f64::from(i) * 16.7).len();
        }
        assert!(r.over());
        assert_eq!((hits, r.sheet.counts), (c.notes.len(), [c.notes.len() as u32, 0, 0]));
        assert_eq!((r.sheet.accuracy(), r.sheet.stars()), (1.0, 5));
        assert_eq!(r.sheet.longest as usize, hits);
    }
}
