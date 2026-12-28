//! « Pistes » : des notes défilent vers une ligne. À la guitare, on tient la frette puis on gratte ;
//! en direct, la touche suffit.

use crate::pick::{self, Pick, pitch};
use crate::{Dice, Grade, Level, Life, Sheet};
use m36_analyse::TrackMap;

pub const MOST: usize = 5;
/// Écarts minimaux entre deux notes selon le niveau, en millisecondes.
const GAPS: [u32; 4] = [440, 260, 150, 95];
/// Une note plus courte ne se tient pas.
const HOLD: u32 = 350;
/// Écart d'une note parfaite, en millisecondes.
pub const WINDOW: f64 = 120.0;
/// Au-delà, la note compte encore, pour un peu moins de points : plus tôt, ou plus tard.
const EARLY: f64 = 230.0;
const LATE: f64 = 170.0;
/// Part de l'écart avec la note d'avant où la suivante s'accepte déjà.
const SHARE: f64 = 0.75;
/// Points d'une frette : parfaite, ou un peu à côté.
const WORTH: [u64; 2] = [50, 30];
/// Gratter juste avant de poser les doigts compte encore.
const PATIENCE: f64 = 90.0;
/// Gratter une note liée déjà jouée n'est pas une faute.
const FORGIVE: f64 = 150.0;
/// Une énergie pleine dure huit mesures.
const LASTS: f64 = 32.0;
const PHRASE: f32 = 0.25;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Note {
    pub ms: u32,
    /// Frettes à tenir, une par bit, la première à gauche.
    pub frets: u8,
    /// Durée à tenir, zéro pour une note simple.
    pub length: u32,
    /// Se joue sans gratter après une note réussie.
    pub linked: bool,
    /// Suite d'étoiles à laquelle elle appartient.
    pub star: Option<u16>,
}

impl Note {
    pub fn lanes(self) -> impl Iterator<Item = usize> {
        (0..MOST).filter(move |l| self.frets & (1 << l) != 0)
    }

    /// Vrai si ces frettes tenues jouent la note. Une note simple accepte des doigts plus à gauche.
    pub fn fits(self, held: u8) -> bool {
        if self.frets.count_ones() == 1 {
            held & self.frets != 0 && held < self.frets << 1
        } else {
            held == self.frets
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Chart {
    pub lanes: usize,
    pub notes: Vec<Note>,
    /// Durée d'un temps, en millisecondes.
    pub beat: f64,
}

impl Default for Chart {
    fn default() -> Self {
        Self { lanes: 0, notes: Vec::new(), beat: 500.0 }
    }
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
    let beat = if map.on_beat() && map.bpm > 30.0 { 60_000.0 / f64::from(map.bpm) } else { 500.0 };
    // Notes assez proches pour se lier : les croches en « Difficile », les doubles en « Expert ».
    let close = (beat * [0.0, 0.3, 0.55, 0.36][level as usize]).clamp(0.0, 330.0) as u32;
    let mut out = Chart { lanes, notes: Vec::with_capacity(picks.len()), beat };
    let (mut last, mut same) = (usize::MAX, 0);
    let (mut skip, mut since) = (0, 4);
    for p in &picks {
        // Une note tenue prend la place de celles qu'elle recouvre.
        if p.ms < skip {
            continue;
        }
        let ms = p.ms;
        let mut lane = home(pitch(&p.onset), p, &mut dice);
        same = if lane == last { same + 1 } else { 0 };
        // Le même son répété se promène sur les pistes voisines.
        if same >= 2 {
            let step = if dice.unit() < 0.5 { 1 } else { lanes - 1 };
            (lane, same) = ((lane + step) % lanes, 0);
        }
        last = lane;
        since += 1;
        let long = p.held_ms >= HOLD && since > [2, 4, 6, 9][level as usize];
        let length = if long { p.held_ms.min(2600) } else { 0 };
        if long {
            (skip, since) = (ms + length + 110, 0);
        }
        // Accords : sur les premiers temps, partout au niveau expert.
        let chord = match level {
            Level::Easy => false,
            Level::Normal => p.beat == Some(0) && dice.unit() < 0.35,
            Level::Hard => p.beat.is_none_or(|b| b % 2 == 0) && p.step == 0 && dice.unit() < 0.5,
            Level::Expert => p.step % 2 == 0 && dice.unit() < 0.6,
        };
        let mut frets = 1u8 << lane;
        if let Some(t) = p.twin.filter(|_| chord) {
            let mut other = home(pitch(&t), p, &mut dice);
            if other == lane {
                other = (lane + 1 + (dice.unit() * (lanes - 1) as f32) as usize) % lanes;
            }
            frets |= 1 << other;
            if level == Level::Expert && p.beat == Some(0) && dice.unit() < 0.45 {
                let third = (lane.min(other) + 1..=lane.max(other)).find(|l| frets & (1 << l) == 0);
                frets |= 1 << third.unwrap_or((lane.max(other) + 1) % lanes);
            }
        }
        let linked = out.notes.last().is_some_and(|b| {
            let near = ms - (b.ms + b.length) <= close;
            near && b.length == 0 && frets.count_ones() == 1 && b.frets & frets == 0
        });
        out.notes.push(Note { ms, frets, length, linked, star: None });
    }
    stars(map, &mut out.notes);
    out
}

/// Suites d'étoiles : deux mesures toutes les vingt secondes environ.
fn stars(map: &TrackMap, notes: &mut [Note]) {
    let (mut from, mut id) = (8_000, 0u16);
    loop {
        let bar = |n: &Note| map.on_beat() && map.at(f64::from(n.ms) / 1000.0).bar_phase > 0.1;
        let Some(first) = notes.iter().position(|n| n.ms >= from && !bar(n)) else { return };
        let long = if map.on_beat() { (480_000.0 / map.bpm.max(60.0)) as u32 } else { 4000 };
        let end = notes.partition_point(|n| n.ms < notes[first].ms + long).min(first + 16);
        if end - first >= 3 {
            notes[first..end].iter_mut().for_each(|n| n.star = Some(id));
            id += 1;
        }
        from = notes[first].ms + long + 14_000;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum State {
    Coming,
    /// Touchée et tenue jusqu'à cet instant.
    Held {
        seen: f64,
    },
    Done(Grade),
}

/// Ce qui vient d'arriver, pour l'image et le son.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    /// Note jouée ; un peu à côté du temps, son écart en millisecondes.
    Hit {
        frets: u8,
        off: Option<f64>,
    },
    Miss {
        frets: u8,
    },
    /// Grattage à vide.
    Wrong,
    /// Suite d'étoiles réussie : un quart d'énergie.
    Phrase,
    /// L'énergie commence ou s'éteint.
    Power(bool),
}

/// Bilan propre à ce jeu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    pub wrong: u32,
    pub phrases: u32,
    pub powers: u32,
    pub links: u32,
}

/// Une partie en cours.
#[derive(Debug, Clone)]
pub struct Run {
    pub chart: Chart,
    pub states: Vec<State>,
    pub sheet: Sheet,
    pub life: Life,
    pub tally: Tally,
    /// Énergie d'étoile, de 0 à 1, et vrai pendant qu'elle brûle.
    pub energy: f32,
    pub power: bool,
    /// Frettes tenues.
    pub held: u8,
    pub vibrato: bool,
    level: Level,
    /// Première note pas encore jugée.
    next: usize,
    clock: f64,
    /// Grattage qui attend les doigts.
    strum: Option<f64>,
    /// Dernière note liée jouée sans gratter.
    link: f64,
    /// Touches déjà pressées d'un accord, en jeu direct.
    part: u8,
    /// Fraction de point des notes tenues.
    rest: f64,
}

impl Default for Run {
    fn default() -> Self {
        Self::new(Chart::default(), Level::Normal, false)
    }
}

impl Run {
    pub fn new(chart: Chart, level: Level, safe: bool) -> Self {
        Self {
            states: vec![State::Coming; chart.notes.len()],
            chart,
            level,
            life: Life { value: 0.6, safe },
            sheet: Sheet::lenient(),
            tally: Tally::default(),
            energy: 0.0,
            power: false,
            held: 0,
            vibrato: false,
            next: 0,
            clock: 0.0,
            strum: None,
            link: f64::MIN,
            part: 0,
            rest: 0.0,
        }
    }

    pub fn over(&self) -> bool {
        self.sheet.lost || self.next >= self.chart.notes.len()
    }

    /// Fin de la dernière note, en millisecondes.
    pub fn end(&self) -> f64 {
        self.chart.notes.iter().map(|n| n.ms + n.length).max().map_or(0.0, f64::from)
    }

    /// De 1 à 4 selon la série, doublé par l'énergie.
    pub fn multiplier(&self) -> u32 {
        self.sheet.multiplier() * if self.power { 2 } else { 1 }
    }

    /// Vrai si cette suite d'étoiles est encore sans faute.
    pub fn starry(&self, n: &Note) -> bool {
        n.star.is_some_and(|id| {
            let from = self.chart.notes.partition_point(|x| x.ms + 20_000 < n.ms);
            let same = |x: &(&Note, &State)| x.0.star == Some(id);
            !self.chart.notes[from..]
                .iter()
                .zip(&self.states[from..])
                .take_while(|x| x.0.ms <= n.ms + 20_000)
                .filter(same)
                .any(|x| *x.1 == State::Done(Grade::Miss))
        })
    }

    fn waiting(&self) -> impl Iterator<Item = usize> + '_ {
        (self.next..self.chart.notes.len()).filter(|i| self.states[*i] == State::Coming)
    }

    /// Prochaine note à jouer.
    fn first(&self) -> Option<(usize, Note)> {
        self.waiting().next().map(|i| (i, self.chart.notes[i]))
    }

    fn gap(&self, i: usize, ms: f64) -> f64 {
        ms - f64::from(self.chart.notes[i].ms)
    }

    /// Note que ce geste vise : la première dans la zone parfaite, sinon la plus proche autour.
    fn aim(&self, ms: f64, fits: impl Fn(&Note) -> bool) -> Option<usize> {
        let mut near = None;
        for i in self.waiting().take_while(|i| self.gap(*i, ms) >= -EARLY) {
            let gap = self.gap(i, ms);
            if gap > LATE || !fits(&self.chart.notes[i]) {
                continue;
            }
            if gap.abs() <= WINDOW {
                return Some(i);
            }
            // Dans un passage serré, un geste en avance viserait la note d'avant.
            let before = i.checked_sub(1).map_or(0.0, |k| f64::from(self.chart.notes[k].ms));
            let reach = (f64::from(self.chart.notes[i].ms) - before) * SHARE;
            if -gap <= reach && near.is_none_or(|k| gap.abs() < self.gap(k, ms).abs()) {
                near = Some(i);
            }
        }
        near
    }

    fn land(&mut self, i: usize, gap: f64, out: &mut Vec<Event>) {
        let n = self.chart.notes[i];
        let off = (gap.abs() > WINDOW).then_some(gap);
        let grade = if off.is_some() { Grade::Good } else { Grade::Perfect };
        // La note tenue avant celle-ci s'arrête ici.
        self.drop_held();
        self.states[i] =
            if n.length > 0 { State::Held { seen: f64::from(n.ms) } } else { State::Done(grade) };
        self.sheet.count(grade, gap);
        self.sheet.score +=
            WORTH[grade as usize] * u64::from(n.frets.count_ones()) * u64::from(self.multiplier());
        self.life.add(if self.power { 0.028 } else { 0.014 });
        (self.strum, self.part) = (None, 0);
        out.push(Event::Hit { frets: n.frets, off });
        let last = n.star.is_some() && self.chart.notes.get(i + 1).is_none_or(|m| m.star != n.star);
        if last && self.starry(&n) {
            self.energy = (self.energy + PHRASE).min(1.0);
            self.tally.phrases += 1;
            out.push(Event::Phrase);
        }
    }

    fn fail(&mut self, i: usize, out: &mut Vec<Event>) {
        self.states[i] = State::Done(Grade::Miss);
        self.sheet.count(Grade::Miss, 0.0);
        self.sheet.lost |= self.life.add(-[0.03, 0.036, 0.042, 0.046][self.level as usize]);
        self.part = 0;
        out.push(Event::Miss { frets: self.chart.notes[i].frets });
    }

    fn wrong(&mut self, out: &mut Vec<Event>) {
        self.strum = None;
        self.sheet.combo = 0;
        self.tally.wrong += 1;
        self.sheet.lost |= self.life.add(-0.02);
        out.push(Event::Wrong);
    }

    /// Une frette se pose ou se lève, à la guitare.
    pub fn fret(&mut self, lane: usize, down: bool, ms: f64) -> Vec<Event> {
        let bit = 1u8 << lane;
        self.held = if down { self.held | bit } else { self.held & !bit };
        let mut out = Vec::new();
        if self.strum.is_some() && self.pluck(ms, &mut out) {
            return out;
        }
        self.slide(ms, EARLY, &mut out);
        out
    }

    /// À la guitare, une note sautée est perdue.
    fn skip(&mut self, i: usize, out: &mut Vec<Event>) {
        let skipped: Vec<usize> = self.waiting().take_while(|k| *k < i).collect();
        skipped.into_iter().for_each(|k| self.fail(k, out));
    }

    /// Joue la note liée qui attend, si les doigts sont bons.
    fn slide(&mut self, ms: f64, early: f64, out: &mut Vec<Event>) {
        let Some((i, n)) = self.first() else { return };
        let gap = self.gap(i, ms);
        if n.linked && self.sheet.combo > 0 && gap >= -early && gap <= WINDOW && n.fits(self.held) {
            // Liée, elle se prend d'avance : jamais moins de points.
            self.land(i, gap.max(-WINDOW), out);
            self.tally.links += 1;
            self.link = ms;
        }
    }

    fn pluck(&mut self, ms: f64, out: &mut Vec<Event>) -> bool {
        let found = self.aim(ms, |n| n.fits(self.held));
        if let Some(i) = found {
            self.skip(i, out);
            self.land(i, self.gap(i, ms), out);
        }
        found.is_some()
    }

    /// Un coup de médiator.
    pub fn strum(&mut self, ms: f64) -> Vec<Event> {
        let mut out = Vec::new();
        if self.strum.is_some() {
            self.wrong(&mut out);
        }
        if !self.pluck(ms, &mut out) && ms - self.link > FORGIVE {
            self.strum = Some(ms);
        }
        out
    }

    /// En jeu direct, une touche s'enfonce : frette et médiator à la fois.
    pub fn tap(&mut self, lane: usize, ms: f64) -> Vec<Event> {
        let bit = 1u8 << lane;
        self.held |= bit;
        let mut out = Vec::new();
        match self.aim(ms, |n| n.frets & bit != 0) {
            Some(i) => {
                self.part = self.part & self.chart.notes[i].frets | bit;
                if self.part == self.chart.notes[i].frets {
                    self.land(i, self.gap(i, ms), &mut out);
                }
            }
            // Appuyer au hasard ne coûte que dans les niveaux élevés.
            None if self.level >= Level::Hard => self.wrong(&mut out),
            None => {}
        }
        out
    }

    pub fn lift(&mut self, lane: usize) {
        self.held &= !(1 << lane);
    }

    /// Déclenche l'énergie d'étoile, si la jauge est au moins à moitié.
    pub fn ignite(&mut self) -> Option<Event> {
        if self.power || self.energy < 0.499 {
            return None;
        }
        self.power = true;
        self.tally.powers += 1;
        Some(Event::Power(true))
    }

    /// Note tenue en ce moment.
    pub fn sustained(&self) -> Option<usize> {
        let from = self.next.saturating_sub(1);
        (from..self.chart.notes.len())
            .take_while(|i| f64::from(self.chart.notes[*i].ms) <= self.clock + EARLY)
            .find(|i| matches!(self.states[*i], State::Held { .. }))
    }

    fn drop_held(&mut self) {
        if let Some(i) = self.sustained() {
            self.states[i] = State::Done(Grade::Perfect);
        }
    }

    /// Fait passer le temps.
    pub fn advance(&mut self, ms: f64) -> Vec<Event> {
        let mut out = Vec::new();
        if self.sheet.lost {
            return out;
        }
        let dt = (ms - self.clock).clamp(0.0, 250.0);
        self.clock = ms;
        if self.power {
            self.energy -= (dt / self.chart.beat / LASTS) as f32;
            if self.energy <= 0.0 {
                (self.energy, self.power) = (0.0, false);
                out.push(Event::Power(false));
            }
        }
        // Une frette déjà posée joue la note liée à son instant.
        self.slide(ms, 0.0, &mut out);
        let late: Vec<usize> = self.waiting().take_while(|i| self.gap(*i, ms) > LATE).collect();
        late.into_iter().for_each(|i| self.fail(i, &mut out));
        if self.strum.is_some_and(|s| ms - s > PATIENCE) {
            self.wrong(&mut out);
        }
        self.sustain(ms);
        while matches!(self.states.get(self.next), Some(State::Done(_))) {
            self.next += 1;
        }
        out
    }

    /// Vrai quand le vibrato agit : une note longue est tenue.
    pub fn swaying(&self) -> bool {
        let held = |i: usize| self.held & self.chart.notes[i].frets == self.chart.notes[i].frets;
        self.vibrato && self.sustained().is_some_and(held)
    }

    fn sustain(&mut self, ms: f64) {
        let Some(i) = self.sustained() else { return };
        let State::Held { seen } = self.states[i] else { return };
        let n = self.chart.notes[i];
        let end = f64::from(n.ms + n.length);
        let now = ms.min(end);
        let on = self.held & n.frets == n.frets;
        if on {
            // Vingt-cinq points par temps et par frette.
            let gain = (now - seen).max(0.0) / self.chart.beat;
            self.rest += gain * 25.0 * f64::from(n.frets.count_ones()) * f64::from(self.multiplier());
            self.sheet.score += self.rest as u64;
            self.rest = self.rest.fract();
            if self.vibrato && self.starry(&n) {
                self.energy = (self.energy + gain as f32 * 0.045).min(1.0);
            }
        }
        self.states[i] = if on && ms < end { State::Held { seen: now } } else { State::Done(Grade::Perfect) };
    }

    /// Démonstration : gestes parfaits jusqu'à l'instant `ms`.
    pub fn demo(&mut self, ms: f64) -> Vec<Event> {
        let mut out = Vec::new();
        while let Some((i, n)) = self.first().filter(|(_, n)| f64::from(n.ms) <= ms) {
            self.held = n.frets;
            self.land(i, 0.0, &mut out);
        }
        self.vibrato = self.sustained().is_some();
        if self.energy >= 0.5 {
            out.extend(self.ignite());
        }
        // Les doigts se posent un peu avant la note suivante.
        if self.sustained().is_none()
            && let Some((_, n)) = self.first()
        {
            self.held = if f64::from(n.ms) - ms < 130.0 { n.frets } else { self.held };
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
                n.lanes().for_each(|l| used[l] += 1);
                // Chaque note tombe sur une attaque réelle.
                assert!(map.onsets.iter().any(|o| o.ms == n.ms), "{n:?}");
                assert!((1..=3).contains(&n.frets.count_ones()));
                assert!(!n.linked || n.frets.count_ones() == 1, "un accord ne se lie pas");
            }
            assert!(used.iter().all(|u| *u * 20 > c.notes.len()), "{level:?} : {used:?}");
            for w in c.notes.windows(2) {
                assert!(w[1].ms >= w[0].ms + w[0].length + 95, "{level:?} : {w:?}");
                assert!(!w[1].linked || w[0].frets & w[1].frets == 0);
            }
            let phrases = c.notes.iter().filter_map(|n| n.star).max().unwrap_or(0);
            assert!(phrases >= 1, "{level:?} : trop peu d'étoiles");
        }
        let easy = chart(&map, Level::Easy);
        assert!(easy.notes.iter().all(|n| n.ms % 500 == 0), "le niveau facile reste sur les temps");
        assert!(easy.notes.iter().all(|n| n.frets.count_ones() == 1));
        assert!(easy.notes.iter().any(|n| n.length > 0), "aucune note tenue");
        let count = |l: Level, f: fn(&Note) -> bool| chart(&map, l).notes.iter().filter(|n| f(n)).count();
        assert!(count(Level::Normal, |n| n.frets.count_ones() == 2) > 0);
        assert!(count(Level::Hard, |n| n.linked) > 10 && count(Level::Expert, |n| n.linked) > 20);
        assert!(count(Level::Expert, |n| n.frets.count_ones() == 3) > 0);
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
        let c = chart(&TrackMap { duration_ms: 9000, ..Default::default() }, Level::Normal);
        assert!(c.notes.is_empty() && Run::new(c, Level::Normal, false).over());
    }

    fn note(ms: u32, frets: u8) -> Note {
        Note { ms, frets, length: 0, linked: false, star: None }
    }

    fn run(notes: Vec<Note>) -> Run {
        Run::new(Chart { lanes: 5, notes, beat: 500.0 }, Level::Hard, false)
    }

    /// Pose exactement ces frettes.
    fn hands(r: &mut Run, frets: u8, ms: f64) -> Vec<Event> {
        let was = r.held;
        let lanes = (0..MOST).filter(|l| (was ^ frets) & (1 << l) != 0);
        lanes.flat_map(|l| r.fret(l, frets & (1 << l) != 0, ms)).collect()
    }

    #[test]
    fn a_note_needs_the_fret_and_the_strum() {
        let mut r = run(vec![note(1000, 0b00100), note(2000, 0b00110), note(3000, 0b00001)]);
        assert!(hands(&mut r, 0b00101, 900.0).is_empty(), "une frette plus basse ne gêne pas");
        assert!(matches!(r.strum(1090.0)[..], [Event::Hit { frets: 4, .. }]));
        // Tôt ou tard dans la zone parfaite : les mêmes points.
        assert_eq!((r.sheet.score, r.sheet.combo), (50, 1));
        hands(&mut r, 0b00111, 1950.0);
        assert!(r.strum(2000.0).is_empty() && r.advance(2085.0).is_empty());
        assert!(matches!(r.advance(2091.0)[..], [Event::Wrong]), "un accord doit être exact");
        hands(&mut r, 0b00110, 2100.0);
        assert!(matches!(r.strum(2110.0)[..], [Event::Hit { frets: 6, .. }]));
        assert_eq!((r.sheet.score, r.sheet.combo), (50 + 100, 1));
        // Gratter d'abord, poser le doigt aussitôt après.
        hands(&mut r, 0, 2500.0);
        assert!(r.strum(2990.0).is_empty());
        assert!(matches!(hands(&mut r, 1, 3020.0)[..], [Event::Hit { frets: 1, .. }]));
        assert_eq!((r.tally.wrong, r.sheet.counts), (1, [3, 0, 0, 0]));
        r.advance(3300.0);
        assert!(r.over());
    }

    #[test]
    fn linked_notes_play_without_a_strum_but_only_in_a_streak() {
        let list = vec![
            note(1000, 0b00001),
            Note { linked: true, ..note(1200, 0b00010) },
            Note { linked: true, ..note(1400, 0b00001) },
            note(1600, 0b00001),
        ];
        let mut r = run(list.clone());
        hands(&mut r, 1, 950.0);
        r.strum(1000.0);
        // En avance de 170 ms : elle passe. Gratter en plus n'est pas une faute.
        assert!(matches!(r.fret(1, true, 1030.0)[..], [Event::Hit { frets: 2, .. }]));
        assert!(r.strum(1080.0).is_empty() && r.advance(1190.0).is_empty());
        // On relâche : la note plus basse, déjà tenue, sonne.
        assert!(matches!(r.fret(1, false, 1390.0)[..], [Event::Hit { frets: 1, .. }]));
        // La suivante n'est pas liée : la tenir ne suffit pas.
        assert!(r.advance(1650.0).is_empty());
        assert!(matches!(r.advance(1771.0)[..], [Event::Miss { .. }]));
        assert_eq!((r.tally.links, r.tally.wrong, r.sheet.longest), (2, 0, 3));
        // Tenue d'avance, elle attend son instant.
        let mut r = run(list.clone());
        hands(&mut r, 1, 950.0);
        r.strum(1000.0);
        r.states[2] = State::Done(Grade::Perfect);
        r.held = 0b10;
        assert!(r.advance(1190.0).is_empty() && r.advance(1200.0).len() == 1);
        // Sans série, il faut gratter.
        let mut r = run(list);
        r.advance(1180.0);
        assert!(r.fret(1, true, 1200.0).is_empty());
        assert_eq!(r.strum(1210.0).len(), 1);
    }

    #[test]
    fn a_held_note_pays_while_held() {
        let long = Note { length: 1000, ..note(1000, 0b00100) };
        let mut r = run(vec![long]);
        hands(&mut r, 4, 900.0);
        r.strum(1000.0);
        (0..=30).for_each(|i| drop(r.advance(1000.0 + f64::from(i) * 16.7)));
        let half = r.sheet.score;
        assert!((74..=76).contains(&half), "un temps tenu : {half}");
        r.fret(2, false, 1510.0);
        (0..=40).for_each(|i| drop(r.advance(1510.0 + f64::from(i) * 16.7)));
        assert!(r.sheet.score - half <= 1 && r.over() && r.sheet.combo == 1);
    }

    #[test]
    fn stars_fill_the_gauge_and_the_power_doubles() {
        let star = |i: u32| Note { star: Some((i / 4) as u16), ..note(1000 + i * 200, 1) };
        let mut r = run((0..8).map(star).chain([note(3000, 1), note(20_000, 1)]).collect());
        let mut news = Vec::new();
        for i in 0..8 {
            assert!(r.ignite().is_none(), "trop tôt");
            news.extend(r.tap(0, f64::from(1000 + i * 200)));
            r.advance(f64::from(1000 + i * 200) + 10.0);
        }
        assert_eq!(news.iter().filter(|e| **e == Event::Phrase).count(), 2);
        assert_eq!((r.energy, r.ignite()), (0.5, Some(Event::Power(true))));
        let before = r.sheet.score;
        r.tap(0, 3000.0);
        assert_eq!((r.multiplier(), r.sheet.score - before), (2, 100));
        // Une demi-jauge dure quatre mesures, soit huit secondes ici.
        let mut ms = 3000.0;
        while r.power {
            ms += 16.0;
            r.advance(ms);
        }
        assert!((7000.0..8600.0).contains(&(ms - 2410.0)), "{ms}");
        // Une étoile manquée : la suite ne donne rien.
        let mut r = run((0..4).map(star).collect());
        (0..3).for_each(|i| drop(r.tap(0, f64::from(1000 + i * 200))));
        r.advance(2000.0);
        assert_eq!((r.energy, r.starry(&r.chart.notes[0])), (0.0, false));
    }

    #[test]
    fn the_multiplier_climbs_and_a_miss_resets_it() {
        let mut r = run((0..42).map(|i| note(1000 + i * 200, 1)).collect());
        let mut seen = Vec::new();
        for i in 0..41 {
            r.tap(0, f64::from(1000 + i * 200));
            seen.push(r.multiplier());
        }
        assert_eq!([seen[8], seen[9], seen[19], seen[29], seen[40]], [1, 2, 3, 4, 4]);
        r.advance(12_000.0);
        assert_eq!((r.multiplier(), r.sheet.counts), (1, [41, 0, 0, 1]));
    }

    #[test]
    fn an_empty_rock_meter_stops_the_song() {
        let c = chart(&song(), Level::Normal);
        let mut r = Run::new(c.clone(), Level::Normal, false);
        let mut ms = 0.0;
        while !r.over() {
            ms += 16.0;
            r.advance(ms);
        }
        assert!(r.sheet.lost && ms < 20_000.0, "{ms}");
        let mut r = Run::new(c, Level::Normal, true);
        (0..5000).for_each(|i| drop(r.advance(f64::from(i) * 16.0)));
        assert!(r.over() && !r.sheet.lost);
    }

    #[test]
    fn an_early_or_late_press_counts_for_a_little_less() {
        let one = |ms: f64| {
            let mut r = run(vec![note(1000, 0b00001), note(3000, 0b00001)]);
            let news = r.tap(0, ms);
            (news.first().copied(), r.sheet.score, r.sheet.combo)
        };
        for ms in [881.0, 1000.0, 1119.0] {
            assert_eq!(one(ms), (Some(Event::Hit { frets: 1, off: None }), 50, 1), "{ms}");
        }
        for ms in [775.0, 1165.0] {
            let off = Some(ms - 1000.0);
            assert_eq!(one(ms), (Some(Event::Hit { frets: 1, off }), 30, 1), "{ms}");
        }
        assert_eq!(one(760.0).0, Some(Event::Wrong));
        // Même chose à la guitare, et le bilan reste bon.
        let mut r = run((0..20).map(|i| note(1000 + i * 600, 1)).collect());
        hands(&mut r, 1, 500.0);
        (0..20).for_each(|i| assert_eq!(r.strum(f64::from(1000 + i * 600) - 200.0).len(), 1));
        assert_eq!((r.sheet.counts, r.sheet.longest, r.sheet.stars()), ([0, 20, 0, 0], 20, 2));
    }

    #[test]
    fn a_press_never_steals_another_note() {
        // Dans un passage serré, seule la zone parfaite compte : la note d'avant garde sa place.
        let mut r = run(vec![note(1000, 0b00001), note(1150, 0b00010), note(1300, 0b00100)]);
        assert_eq!(r.tap(2, 1100.0), [Event::Wrong]);
        // Une note jouée avant sa voisine ne la fait pas perdre.
        assert_eq!(r.tap(1, 1060.0).len(), 1);
        assert_eq!(r.tap(0, 1070.0).len(), 1);
        assert_eq!(r.tap(2, 1290.0).len(), 1);
        assert_eq!(r.sheet.counts, [3, 0, 0, 0]);
        // La première note encore jouable passe avant la suivante.
        let mut r = run((0..6).map(|i| note(1000 + i * 100, 1)).collect());
        (0..6).for_each(|i| drop(r.tap(0, f64::from(1000 + i * 100) + 80.0)));
        assert_eq!(r.sheet.counts, [6, 0, 0, 0]);
    }

    #[test]
    fn tapping_chords_needs_every_lane() {
        let mut r = run(vec![note(1000, 0b00101), note(1500, 0b00010)]);
        assert!(r.tap(0, 990.0).is_empty());
        assert!(matches!(r.tap(2, 1020.0)[..], [Event::Hit { frets: 5, .. }]));
        assert!(matches!(r.tap(4, 1500.0)[..], [Event::Wrong]));
        assert_eq!(r.tap(1, 1510.0).len(), 1);
    }

    #[test]
    fn the_demo_is_perfect() {
        for level in Level::ALL {
            let c = chart(&song(), level);
            let mut r = Run::new(c.clone(), level, false);
            let mut hits = 0;
            for i in 0..4000 {
                let news = r.demo(f64::from(i) * 16.7);
                hits += news.iter().filter(|e| matches!(e, Event::Hit { .. })).count();
            }
            assert!(r.over());
            assert_eq!((hits, r.sheet.counts), (c.notes.len(), [c.notes.len() as u32, 0, 0, 0]));
            assert_eq!((r.sheet.accuracy(), r.sheet.stars(), r.tally.wrong), (1.0, 5, 0));
            assert!(r.tally.phrases >= 2 && r.tally.powers >= 1, "{level:?} : {:?}", r.tally);
        }
    }
}
