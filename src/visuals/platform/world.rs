//! Le monde déjà posé : une file de cases que rien ne refait. Un autre morceau, une avance rapide ou un
//! autre tempo ne changent que les cases encore hors de vue, à droite de l'écran.

use super::env::Env;
use super::level::{Kind, Level, Slot, hash};
use m36_analyse::Mood;
use std::collections::VecDeque;

/// Marge gardée de chaque côté de l'écran, en pixels.
pub const MARGIN: i64 = 170;
/// Distance du bord droit où le fondu d'un décor ne se voit pas encore.
const UNSEEN: i64 = 76;

/// Une case posée, valable pour toujours.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    pub slot: Slot,
    /// Bord gauche dans le monde, et largeur, en pixels.
    pub left: i64,
    pub wide: i32,
    pub env: Env,
    pub mood: Mood,
    /// Une arche s'y dresse.
    pub arch: bool,
    /// Tirage propre à la case.
    dice: u64,
}

impl Cell {
    pub fn chance(&self, part: i64, salt: u64) -> f32 {
        hash(self.dice, part, salt)
    }

    /// Hauteur du sol, en pixels, sous une colonne de la case ; rien au-dessus d'un trou.
    pub fn floor(&self, x: i32) -> Option<i32> {
        if self.slot.kind == Kind::Gap && (x - self.wide / 2).abs() < self.wide * 7 / 32 {
            return None;
        }
        Some(self.slot.ground[usize::from(x >= self.wide / 2)])
    }

    /// Où le héros se pose en quittant la case : sur le sol, ou sur le métronome qui l'y attend.
    fn landing(&self) -> i32 {
        self.slot.ground[1] + if self.slot.kind == Kind::Stomp { 11 } else { 0 }
    }
}

/// Ce que joue le lecteur à cet instant.
pub struct Now<'a> {
    pub level: Level<'a>,
    pub secs: f64,
    /// Horloge de l'animation : elle avance toujours.
    pub clock: f64,
    /// Largeur des nouvelles cases.
    pub wide: i32,
    /// Pixels à montrer à gauche et à droite du héros.
    pub reach: [i32; 2],
}

#[derive(Default)]
pub struct World {
    cells: VecDeque<Cell>,
    /// Rang de la première case gardée.
    first: i64,
    /// Rang d'une case du monde, moins celui de la case du morceau.
    offset: i64,
    /// Retard à rattraper en douceur après un raccord, en temps.
    slack: f64,
    /// Temps parcourus depuis le début du monde.
    pub beat: f64,
    clock: f64,
    song: Option<(u64, bool)>,
    section: usize,
}

impl World {
    /// Avance jusqu'à maintenant. `env` donne le décor d'une case atteinte dans tant de secondes.
    pub fn step(&mut self, n: &Now<'_>, env: impl Fn(f32) -> Env) {
        let bpm = n.level.map.map_or(120.0, |m| f64::from(m.bpm)).clamp(40.0, 240.0);
        let raw = n.level.beat(n.secs);
        let dt = (n.clock - self.clock).max(0.0);
        self.clock = n.clock;
        let song = Some((n.level.seed, n.level.map.is_some()));
        let due = self.beat + dt * bpm / 60.0;
        self.slack *= (-dt / 0.8).exp();
        let there = raw + self.offset as f64 + self.slack;
        if self.cells.is_empty() {
            // Départ : le monde commence un peu avant le héros.
            self.offset = 0;
            self.slack = 0.0;
            self.beat = raw;
            self.first = raw.floor() as i64 - 1 - i64::from(n.reach[0] / n.wide.max(1)) - 4;
            self.section = n.level.section(raw.floor() as i64);
        } else if song != self.song || (there - due).abs() > 0.6 {
            // Autre morceau ou autre endroit : la course continue, sur le même temps de la mesure.
            let from = if (self.beat - due).abs() > 2.0 { self.beat } else { due };
            self.offset = (from - raw).round() as i64;
            self.slack = from - raw - self.offset as f64;
            self.beat = from;
        } else {
            // Une correction ne fait jamais reculer.
            self.beat = there.max(self.beat);
        }
        self.song = song;
        while self.cells.back().is_none_or(|c| c.left + i64::from(c.wide) < self.right(n)) {
            self.grow(n, bpm, &env);
        }
        // Un décor choisi à l'instant prend tout de suite les cases qu'on ne voit pas encore.
        let edge = self.scroll() as i64 + i64::from(n.reach[1]) + UNSEEN;
        let start = self.first;
        for (i, c) in self.cells.iter_mut().enumerate().filter(|(_, c)| c.left >= edge) {
            let wait = ((start + i as i64) as f64 - self.beat) * 60.0 / bpm;
            c.env = env(wait.max(0.0) as f32);
        }
        let left = self.scroll() as i64 - i64::from(n.reach[0]) - MARGIN;
        while self.cells.len() > 4 && self.cells[1].left < left {
            self.cells.pop_front();
            self.first += 1;
        }
    }

    fn right(&self, n: &Now<'_>) -> i64 {
        // Tant que la case du héros n'existe pas, il faut avancer.
        if self.first + (self.cells.len() as i64) <= self.beat.floor() as i64 + 1 {
            return i64::MAX;
        }
        self.scroll() as i64 + i64::from(n.reach[1]) + MARGIN
    }

    fn grow(&mut self, n: &Now<'_>, bpm: f64, env: &impl Fn(f32) -> Env) {
        let rank = self.first + self.cells.len() as i64;
        let i = rank - self.offset;
        let mut slot = n.level.slot(i);
        let last = self.cells.back().copied();
        if let Some(p) = last {
            // Raccord : le sol reprend à la hauteur où la case d'avant l'a laissé.
            if slot.ground[0] != p.slot.ground[1] {
                slot.ground[0] = p.slot.ground[1];
                let bare = matches!(slot.kind, Kind::Gap | Kind::Stomp);
                if slot.ground[0] != slot.ground[1] && !bare {
                    slot.kind = Kind::Run;
                }
            }
            let bounce = p.slot.kind == Kind::Stomp;
            if bounce && slot.kind == Kind::Stomp {
                slot.kind = Kind::Run;
            }
            let obstacle = !matches!(slot.kind, Kind::Run | Kind::Notes);
            slot.jump = obstacle || bounce || slot.ground[0] != slot.ground[1];
        }
        let secs = ((rank as f64 - self.beat) * 60.0 / bpm) as f32;
        let env = if last.is_some() { env(secs.max(0.0)) } else { env(0.0) };
        let section = n.level.section(i);
        self.cells.push_back(Cell {
            slot,
            left: last.map_or(0, |p| p.left + i64::from(p.wide)),
            wide: n.wide,
            env,
            mood: n.level.mood(i),
            arch: last.is_some() && section != self.section,
            dice: (hash(n.level.seed, i, 40).to_bits() as u64) << 20 ^ rank as u64,
        });
        self.section = section;
    }

    fn at(&self, rank: i64) -> &Cell {
        &self.cells[(rank - self.first).clamp(0, self.cells.len() as i64 - 1) as usize]
    }

    /// Chemin parcouru par le héros, en pixels.
    pub fn scroll(&self) -> f64 {
        self.scroll_at(self.beat)
    }

    fn scroll_at(&self, beat: f64) -> f64 {
        let c = self.at(beat.floor() as i64);
        c.left as f64 + beat.rem_euclid(1.0) * f64::from(c.wide)
    }

    /// Cases posées, avec leur rang.
    pub fn cells(&self) -> impl Iterator<Item = (i64, &Cell)> {
        (self.first..).zip(&self.cells)
    }

    pub fn here(&self) -> &Cell {
        self.at(self.beat.floor() as i64)
    }

    pub fn before(&self) -> &Cell {
        self.at(self.beat.floor() as i64 - 1)
    }

    /// Hauteur du sol à une place du monde ; `None` au-dessus d'un trou.
    pub fn floor(&self, x: i64) -> Option<i32> {
        let i = self.cells.partition_point(|c| c.left <= x).checked_sub(1)?;
        self.cells[i].floor((x - self.cells[i].left) as i32)
    }

    /// Hauteur des pieds du héros il y a `ago` temps, et vrai s'il est en l'air.
    pub fn hero(&self, ago: f64) -> (f32, bool) {
        let beat = self.beat - ago;
        let i = beat.floor() as i64;
        let t = beat.rem_euclid(1.0) as f32;
        let c = self.at(i);
        if !c.slot.jump {
            return (c.slot.ground[0] as f32, false);
        }
        let from = c.slot.ground[0].max(self.at(i - 1).landing().min(c.slot.ground[0] + 11)) as f32;
        let to = c.landing() as f32;
        (from + (to - from) * t + c.slot.height * 4.0 * t * (1.0 - t), true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use m36_analyse::TrackMap;

    fn map(bpm: f32, seed: u64) -> TrackMap {
        let gap = 60_000.0 / bpm;
        TrackMap {
            duration_ms: 180_000,
            bpm,
            steady: 1.0,
            beats_ms: (0..(170_000.0 / gap) as u32).map(|i| 700 + (i as f32 * gap) as u32).collect(),
            downbeat: 1,
            seed,
            ..Default::default()
        }
    }

    fn now(map: Option<&TrackMap>, secs: f64, clock: f64) -> Now<'_> {
        let wide = super::super::stride(map.map_or(120.0, |m| m.bpm));
        Now { level: Level { seed: map.map_or(9, |m| m.seed), map }, secs, clock, wide, reach: [130, 254] }
    }

    #[test]
    fn the_hero_never_cuts_through_the_ground() {
        for seed in 0..40 {
            let m = map(120.0, seed);
            let mut w = World::default();
            let mut last: Option<f32> = None;
            for k in 0..60 * 32 {
                let t = f64::from(k) / 64.0;
                w.step(&now(Some(&m), t, t), |_| Env::Meadow);
                let (y, _) = w.hero(0.0);
                let half = usize::from(w.beat.rem_euclid(1.0) >= 0.5);
                let ground = w.here().slot.ground[half] as f32;
                assert!(y >= ground - 1.0, "graine {seed}, {t} s : {y} sous {ground}");
                assert!(last.is_none_or(|l| (y - l).abs() < 9.0), "graine {seed}, {t} s : saut brusque");
                last = Some(y);
            }
        }
    }

    /// Autre morceau, avance rapide, retour, carte qui arrive en retard : ce qui est à l'écran reste, et
    /// la course ne recule ni ne bondit jamais.
    #[test]
    fn the_level_is_never_reloaded() {
        let songs = [None, Some(map(120.0, 3)), Some(map(92.0, 4)), Some(map(174.0, 5)), Some(map(70.0, 6))];
        let mut w = World::default();
        let mut seen: Vec<(i64, Option<i32>)> = Vec::new();
        let (mut scroll, mut foot) = (None, None);
        let mut envs = std::collections::HashSet::new();
        for k in 0..60 * 150 {
            let clock = f64::from(k) / 60.0;
            // Un autre morceau toutes les 23 s, et un saut dans le morceau toutes les 7 s.
            let song = songs[(clock / 23.0) as usize % 5].as_ref();
            let secs = clock % 23.0 + [0.0, 61.3, 17.9, 90.2][(clock / 7.0) as usize % 4];
            let place = Env::ALL[(clock / 20.0) as usize % Env::ALL.len()];
            w.step(&now(song, secs, clock), |_| place);
            let x = w.scroll();
            let step = scroll.map_or(1.0, |s| x - s);
            assert!((0.0..12.0).contains(&step), "à {clock} s : {step} pixels d'un coup");
            scroll = Some(x);
            let (y, _) = w.hero(0.0);
            assert!(foot.is_none_or(|f: f32| (y - f).abs() < 13.0), "à {clock} s : héros déplacé");
            foot = Some(y);
            for (at, tall) in &seen {
                if *at > x as i64 - 130 {
                    assert_eq!(w.floor(*at), *tall, "à {clock} s : le sol a changé sous les yeux");
                }
            }
            seen = (0..48).map(|i| x as i64 - 130 + i * 8).map(|at| (at, w.floor(at))).collect();
            envs.insert(format!("{:?}", w.here().env));
            // Le sol se suit d'une case à l'autre, et la file reste courte.
            let cells: Vec<_> = w.cells().map(|c| *c.1).collect();
            assert!(cells.windows(2).all(|p| p[0].slot.ground[1] == p[1].slot.ground[0]));
            assert!(cells.len() < 40);
        }
        assert!(envs.len() >= 6, "{envs:?}");
    }

    #[test]
    fn landings_stay_on_the_beat_after_a_seam() {
        let (a, b) = (map(120.0, 1), map(100.0, 2));
        let mut w = World::default();
        for k in 0..60 * 20 {
            let t = f64::from(k) / 60.0;
            if t < 8.0 {
                w.step(&now(Some(&a), t, t), |_| Env::Meadow);
            } else {
                w.step(&now(Some(&b), t - 8.0, t), |_| Env::Meadow);
            }
        }
        // Six secondes après le raccord, le héros se pose de nouveau sur les temps du morceau.
        let raw = Level { seed: 2, map: Some(&b) }.beat(19.0 / 60.0 + 11.0 + 0.65);
        assert!(((w.beat - raw).rem_euclid(1.0) - 0.0).abs() < 1.0 && w.slack.abs() < 0.001, "{}", w.slack);
    }
}
