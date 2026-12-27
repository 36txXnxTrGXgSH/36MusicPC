//! « Glisse » : une route née du morceau, trois voies, des blocs à ramasser.
//!
//! Les blocs pris s'empilent dans une grille. Trois de la même couleur côte à côte disparaissent et
//! rapportent ; une colonne trop pleine se vide pour rien.

use crate::pick::{self, pitch};
use crate::{Dice, Level, Sheet};
use m36_analyse::TrackMap;
use serde::{Deserialize, Serialize};

pub const LANES: usize = 3;
pub const ROWS: usize = 7;
/// Couleurs possibles, des plus froides aux plus chaudes. Les chaudes rapportent davantage.
pub const COLORS: usize = 5;
/// Écarts minimaux entre deux rangées de blocs selon le niveau, en millisecondes.
const GAPS: [u32; 4] = [560, 330, 215, 150];
/// Un groupe complet reste ce temps-là : un bloc de plus l'agrandit encore.
pub const SETTLE: f64 = 650.0;
/// Écart entre le véhicule et le milieu d'une voie, en voies, pour prendre un bloc.
const REACH: f32 = 0.62;
/// Temps pour changer d'une voie sans se presser, en millisecondes.
const CROSS: u32 = 230;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rules {
    /// Assembler les couleurs.
    #[default]
    Match,
    /// Prendre les blocs colorés, éviter les gris.
    Dodge,
}

impl Rules {
    pub const ALL: [Self; 2] = [Self::Match, Self::Dodge];

    pub fn name(self) -> &'static str {
        ["Assortir", "Esquiver"][self as usize]
    }

    pub fn text(self) -> &'static str {
        [
            "Trois blocs de la même couleur côte à côte disparaissent et rapportent.",
            "Prenez les blocs colorés, évitez les gris.",
        ][self as usize]
    }
}

/// Décor de la route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    /// Choisi d'après le morceau.
    #[default]
    Auto,
    Space,
    Neon,
    Ocean,
    City,
    Peaks,
    Desert,
    Deep,
    Volcano,
}

impl Place {
    pub const ALL: [Self; 9] = [
        Self::Auto,
        Self::Space,
        Self::Neon,
        Self::Ocean,
        Self::City,
        Self::Peaks,
        Self::Desert,
        Self::Deep,
        Self::Volcano,
    ];

    pub fn name(self) -> &'static str {
        [
            "Selon la musique",
            "Espace",
            "Néon",
            "Océan",
            "Ville de nuit",
            "Montagnes",
            "Désert",
            "Fonds marins",
            "Volcan",
        ][self as usize]
    }

    /// Le décor à montrer : un morceau garde toujours le même.
    pub fn settle(self, map: &TrackMap) -> Self {
        if self != Self::Auto {
            return self;
        }
        let n = map.sections.len().max(1) as f32;
        let level = map.sections.iter().map(|s| f32::from(s.level) / 255.0).sum::<f32>() / n;
        let drive = level * 0.6 + ((map.bpm - 70.0) / 100.0).clamp(0.0, 1.0) * 0.4;
        let calm = [Self::Ocean, Self::Deep, Self::Peaks];
        let even = [Self::Desert, Self::Space, Self::City];
        let wild = [Self::Neon, Self::Volcano, Self::City];
        let set = if drive < 0.4 {
            calm
        } else if drive < 0.62 {
            even
        } else {
            wild
        };
        set[(map.seed % 3) as usize]
    }
}

/// Véhicule du joueur. Tous se conduisent pareil : seul le plaisir change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Craft {
    #[default]
    Arrow,
    Bike,
    Racer,
    Shuttle,
    Saucer,
    Board,
}

impl Craft {
    pub const ALL: [Self; 6] =
        [Self::Arrow, Self::Bike, Self::Racer, Self::Shuttle, Self::Saucer, Self::Board];

    pub fn name(self) -> &'static str {
        ["Flèche", "Moto", "Bolide", "Navette", "Soucoupe", "Planche"][self as usize]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block {
    pub ms: u32,
    pub lane: u8,
    /// Rien : un bloc gris.
    pub color: Option<u8>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Chart {
    pub blocks: Vec<Block>,
    /// Trajet toujours possible : voie à tenir à partir de cet instant.
    pub path: Vec<(u32, u8)>,
}

/// Nombre de couleurs en jeu.
pub fn colors(level: Level, rules: Rules) -> usize {
    match rules {
        Rules::Match => [2, 3, 4, 5][level as usize],
        Rules::Dodge => 1,
    }
}

/// Blocs d'un morceau. Même carte, même niveau, même règle : mêmes blocs.
pub fn chart(map: &TrackMap, level: Level, rules: Rules) -> Chart {
    let picks = pick::choose(map, level, GAPS);
    let mut dice = Dice(map.seed ^ 0x61_1D_E5 ^ ((level as u64) << 8) ^ ((rules as u64) << 16));
    let n = colors(level, rules);
    let mut out = Chart::default();
    let mut heights: Vec<u32> = picks.iter().map(|p| pitch(&p.onset)).collect();
    heights.sort_unstable();
    let (mut lane, mut last) = (1usize, 0u32);
    let (mut color, mut bar) = (0u8, u32::MAX);
    for p in &picks {
        // Le trajet suit la hauteur du son, d'une voie à la fois.
        let rank = heights.partition_point(|h| *h < pitch(&p.onset)) as f32 / heights.len().max(1) as f32;
        let wish =
            ((rank + (dice.unit() - 0.5) * 0.5) * LANES as f32).clamp(0.0, LANES as f32 - 0.1) as usize;
        let steps = ((p.ms - last) / CROSS).min(2) as usize;
        let was = lane;
        lane = if wish > lane { lane + (wish - lane).min(steps) } else { lane - (lane - wish).min(steps) };
        if lane != was || out.path.is_empty() {
            out.path
                .push((last.max(p.ms.saturating_sub(CROSS * lane.abs_diff(was).max(1) as u32)), lane as u8));
        }
        last = p.ms;
        let mut put =
            |lane: usize, color: Option<u8>| out.blocks.push(Block { ms: p.ms, lane: lane as u8, color });
        // Un passage intense donne des couleurs chaudes ; chaque mesure a la sienne.
        let heat = map.at(f64::from(p.ms) / 1000.0).level;
        let now = p.beat.map_or(p.ms / 2000, |_| map.at(f64::from(p.ms) / 1000.0).bar as u32);
        if now != bar {
            bar = now;
            let warm = (heat * 0.75 + dice.unit() * 0.5) * n as f32;
            color = (warm as usize).min(n - 1) as u8;
        }
        let shade = |dice: &mut Dice| {
            if dice.unit() < 0.24 { (dice.unit() * n as f32) as u8 } else { color }
        };
        let others = [(lane + 1) % LANES, (lane + 2) % LANES];
        match rules {
            Rules::Match => {
                let own = shade(&mut dice);
                put(lane, Some(own));
                // Une autre couleur à côté : il faut choisir.
                if dice.unit() < [0.25, 0.4, 0.55, 0.7][level as usize] {
                    let k = usize::from(dice.unit() < 0.5);
                    put(others[k], Some(shade(&mut dice)));
                }
            }
            Rules::Dodge => {
                let grey = [0.35, 0.5, 0.65, 0.8][level as usize];
                if dice.unit() < 0.78 {
                    put(lane, Some(0));
                }
                for o in others {
                    if dice.unit() < grey {
                        put(o, None);
                    }
                }
            }
        }
    }
    out.blocks.sort_by_key(|b| (b.ms, b.lane));
    out
}

/// Une case occupée de la grille.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    pub color: Option<u8>,
    /// Instant où son groupe disparaîtra.
    pub until: Option<f64>,
}

/// Colonnes de la grille, du fond vers le véhicule.
pub type Grid = [Vec<Cell>; LANES];

/// Ce qui vient d'arriver, pour l'image et le son.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    Taken {
        lane: u8,
        color: Option<u8>,
    },
    /// Un groupe disparaît : nombre de blocs et points.
    Cleared {
        lane: u8,
        color: u8,
        count: u32,
        points: u64,
    },
    /// Colonne trop pleine.
    Spilled {
        lane: u8,
    },
}

/// Bilan propre à ce jeu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    pub taken: u32,
    pub cleared: u32,
    pub largest: u32,
    pub spills: u32,
    pub greys: u32,
    pub missed: u32,
}

#[derive(Debug, Clone, Default)]
pub struct Run {
    pub chart: Chart,
    pub grid: Grid,
    pub sheet: Sheet,
    pub tally: Tally,
    pub rules: Rules,
    next: usize,
}

/// Cases du groupe de même couleur autour de `(lane, row)`.
fn group(grid: &Grid, lane: usize, row: usize) -> Vec<(usize, usize)> {
    let Some(color) = grid[lane].get(row).and_then(|c| c.color) else { return Vec::new() };
    let mut seen = vec![(lane, row)];
    let mut i = 0;
    while let Some(&(l, r)) = seen.get(i) {
        i += 1;
        let near = [(l.wrapping_sub(1), r), (l + 1, r), (l, r.wrapping_sub(1)), (l, r + 1)];
        for (a, b) in near {
            let same = grid.get(a).and_then(|c| c.get(b)).is_some_and(|c| c.color == Some(color));
            if same && !seen.contains(&(a, b)) {
                seen.push((a, b));
            }
        }
    }
    seen
}

impl Run {
    pub fn new(chart: Chart, rules: Rules) -> Self {
        let mut run = Self { chart, rules, ..Default::default() };
        run.sheet.par = Some(run.par());
        run
    }

    pub fn over(&self) -> bool {
        self.next >= self.chart.blocks.len() && self.grid.iter().flatten().all(|c| c.until.is_none())
    }

    pub fn end(&self) -> f64 {
        self.chart.blocks.last().map_or(0.0, |b| f64::from(b.ms) + SETTLE)
    }

    /// Blocs pas encore atteints.
    pub fn coming(&self) -> &[Block] {
        &self.chart.blocks[self.next.min(self.chart.blocks.len())..]
    }

    /// Fait passer le temps ; `x` : place du véhicule en voies, 0 à gauche, 2 à droite.
    pub fn advance(&mut self, ms: f64, x: f32) -> Vec<Event> {
        let mut out = Vec::new();
        while let Some(&b) = self.chart.blocks.get(self.next).filter(|b| f64::from(b.ms) <= ms) {
            // Les groupes finis avant ce bloc libèrent leur place d'abord.
            self.settle(f64::from(b.ms), &mut out);
            self.next += 1;
            if (x - f32::from(b.lane)).abs() < REACH {
                self.take(b, &mut out);
            } else if self.rules == Rules::Dodge && b.color.is_some() {
                self.tally.missed += 1;
            }
        }
        self.settle(ms, &mut out);
        out
    }

    fn take(&mut self, b: Block, out: &mut Vec<Event>) {
        let lane = usize::from(b.lane);
        out.push(Event::Taken { lane: b.lane, color: b.color });
        if self.grid[lane].len() >= ROWS {
            self.grid[lane].clear();
            self.tally.spills += 1;
            self.sheet.combo = 0;
            out.push(Event::Spilled { lane: b.lane });
        }
        self.grid[lane].push(Cell { color: b.color, until: None });
        match b.color {
            None => {
                self.tally.greys += 1;
                self.sheet.combo = 0;
            }
            Some(c) => {
                self.tally.taken += 1;
                self.sheet.score += 10 * (u64::from(c) + 1);
                self.join(f64::from(b.ms));
            }
        }
    }

    /// Marque les groupes d'au moins trois blocs ; un groupe agrandi repart pour un délai entier.
    fn join(&mut self, ms: f64) {
        for lane in 0..LANES {
            for row in 0..self.grid[lane].len() {
                if self.grid[lane][row].until.is_some() {
                    continue;
                }
                let g = group(&self.grid, lane, row);
                if g.len() >= 3 {
                    for (l, r) in g {
                        self.grid[l][r].until = Some(ms + SETTLE);
                    }
                }
            }
        }
    }

    /// Retire les groupes arrivés au bout de leur délai. La chute peut en former d'autres.
    fn settle(&mut self, ms: f64, out: &mut Vec<Event>) {
        loop {
            let done = |c: &Cell| c.until.is_some_and(|t| t <= ms);
            let first = (0..LANES).find_map(|l| self.grid[l].iter().position(done).map(|r| (l, r)));
            let Some((lane, row)) = first else { return };
            let when = self.grid[lane][row].until.unwrap_or(ms);
            let color = self.grid[lane][row].color.unwrap_or(0);
            let mut gone = group(&self.grid, lane, row);
            let count = gone.len() as u32;
            // Un gris collé au groupe part avec lui.
            for l in 0..LANES {
                for r in 0..self.grid[l].len() {
                    let grey = self.grid[l][r].color.is_none();
                    let near = gone[..count as usize].iter().any(|(a, b)| a.abs_diff(l) + b.abs_diff(r) == 1);
                    if grey && near {
                        gone.push((l, r));
                    }
                }
            }
            gone.sort_unstable_by_key(|(l, r)| (*l, std::cmp::Reverse(*r)));
            for (l, r) in gone {
                self.grid[l].remove(r);
            }
            self.sheet.combo += 1;
            self.sheet.longest = self.sheet.longest.max(self.sheet.combo);
            let n = u64::from(count);
            let points = 10 * (u64::from(color) + 1) * n * n * u64::from(self.sheet.multiplier());
            self.sheet.score += points;
            self.tally.cleared += count;
            self.tally.largest = self.tally.largest.max(count);
            out.push(Event::Cleared { lane: lane as u8, color, count, points });
            self.join(when);
        }
    }

    /// Voie qu'un bon joueur viserait maintenant.
    pub fn advice(&self, ms: f64, x: f32) -> u8 {
        if self.rules == Rules::Dodge {
            let i = self.chart.path.partition_point(|p| f64::from(p.0) <= ms);
            return self.chart.path.get(i.saturating_sub(1)).map_or(1, |p| p.1);
        }
        let Some(first) = self.coming().first() else { return x.round().clamp(0.0, 2.0) as u8 };
        let row: Vec<&Block> = self.coming().iter().take_while(|b| b.ms == first.ms).collect();
        let near = x.round().clamp(0.0, 2.0) as i32;
        let value = |lane: usize| -> i32 {
            let away = (lane as i32 - near).abs();
            if f64::from(first.ms) - ms < f64::from(away * CROSS as i32) * 0.6 {
                return i32::MIN;
            }
            let Some(b) = row.iter().find(|b| usize::from(b.lane) == lane) else { return -away };
            let height = self.grid[lane].len();
            if height >= ROWS {
                return -100 - away;
            }
            let mut g = self.grid.clone();
            g[lane].push(Cell { color: b.color, until: None });
            let size = group(&g, lane, height).len() as i32;
            size * 10 - (height as i32 - 3).max(0) * 4 - away
        };
        (0..LANES).max_by_key(|l| value(*l)).unwrap_or(1) as u8
    }

    /// Score d'une partie bien jouée : il sert d'étalon aux étoiles.
    fn par(&self) -> u64 {
        let mut r = Self { chart: self.chart.clone(), rules: self.rules, ..Default::default() };
        let mut x = 1.0f32;
        let mut last = 0.0;
        while let Some(b) = r.coming().first().copied() {
            let ms = f64::from(b.ms);
            // Assez tôt pour changer de voie, assez tard pour connaître la grille.
            let at = (ms - f64::from(CROSS) * 1.3).max(last);
            r.settle(at, &mut Vec::new());
            x = f32::from(r.advice(at, x));
            r.advance(ms, x);
            last = ms;
        }
        r.advance(r.end() + SETTLE * 4.0, x);
        r.sheet.score
    }
}

/// Véhicule : il rejoint la voie visée sans à-coup.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ship {
    /// Place et voie visée, de 0 à 2.
    pub x: f32,
    pub aim: f32,
    speed: f32,
}

impl Default for Ship {
    fn default() -> Self {
        Self { x: 1.0, aim: 1.0, speed: 0.0 }
    }
}

impl Ship {
    /// Change d'une voie : vers la gauche si `step` est négatif.
    pub fn shift(&mut self, step: i32) {
        self.aim = (self.aim.round() + step as f32).clamp(0.0, LANES as f32 - 1.0);
    }

    pub fn point(&mut self, x: f32) {
        self.aim = x.clamp(0.0, LANES as f32 - 1.0);
    }

    pub fn step(&mut self, dt: f32) {
        // Ressort amorti, par petits pas : la même réponse à 30 et à 165 images par seconde.
        let n = (dt / 0.004).ceil().max(1.0);
        let h = dt / n;
        for _ in 0..n as usize {
            self.speed += ((self.aim - self.x) * 900.0 - self.speed * 60.0) * h;
            self.x += self.speed * h;
        }
    }

    /// Penché dans le virage, de −1 à 1.
    pub fn lean(&self) -> f32 {
        (self.speed / 9.0).clamp(-1.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::song;

    #[test]
    fn charts_are_fair_and_repeatable() {
        let map = song();
        for rules in Rules::ALL {
            let mut last = 0;
            for level in Level::ALL {
                let c = chart(&map, level, rules);
                assert_eq!(c, chart(&map, level, rules));
                assert!(c.blocks.len() > last, "{rules:?} {level:?} : {} après {last}", c.blocks.len());
                last = c.blocks.len();
                assert!(c.blocks.iter().all(|b| usize::from(b.lane) < LANES));
                let n = colors(level, rules);
                assert!(c.blocks.iter().flat_map(|b| b.color).all(|x| usize::from(x) < n));
                // Deux blocs ne tombent jamais au même endroit, et une voie reste toujours libre de gris.
                for w in c.blocks.chunk_by(|a, b| a.ms == b.ms) {
                    let lanes: std::collections::HashSet<_> = w.iter().map(|b| b.lane).collect();
                    assert_eq!(lanes.len(), w.len());
                    assert!(w.iter().filter(|b| b.color.is_none()).count() < LANES);
                }
            }
        }
        assert_ne!(chart(&map, Level::Hard, Rules::Match), chart(&map, Level::Hard, Rules::Dodge));
        assert!(chart(&map, Level::Hard, Rules::Match).blocks.iter().all(|b| b.color.is_some()));
    }

    /// Joue tout le morceau avec un véhicule réel, à la cadence donnée.
    fn play(level: Level, rules: Rules, fps: f64) -> Run {
        let mut run = Run::new(chart(&song(), level, rules), rules);
        let mut ship = Ship::default();
        let mut ms = 0.0;
        while !run.over() && ms < 200_000.0 {
            ms += 1000.0 / fps;
            let lane = run.advice(ms, ship.x);
            ship.point(f32::from(lane));
            ship.step(1.0 / fps as f32);
            run.advance(ms, ship.x);
        }
        run
    }

    #[test]
    fn a_perfect_path_exists_when_dodging() {
        for level in Level::ALL {
            for fps in [30.0, 60.0] {
                let r = play(level, Rules::Dodge, fps);
                assert_eq!((r.tally.greys, r.tally.missed), (0, 0), "{level:?} à {fps} images/s");
                assert!(r.sheet.stars() == 5 && r.sheet.score > 500, "{level:?} : {:?}", r.sheet);
            }
        }
    }

    #[test]
    fn matching_pays_and_the_demo_is_good() {
        for level in Level::ALL {
            let r = play(level, Rules::Match, 60.0);
            assert!(r.tally.cleared * 2 > r.tally.taken, "{level:?} : {:?}", r.tally);
            assert!(r.sheet.stars() >= 3, "{level:?} : {:?} {:?}", r.sheet, r.tally);
            assert!(r.tally.largest >= 3);
        }
    }

    fn drop(run: &mut Run, blocks: &[(u32, u8, Option<u8>)]) -> Vec<Event> {
        let from = run.chart.blocks.len();
        run.chart.blocks.extend(blocks.iter().map(|b| Block { ms: b.0, lane: b.1, color: b.2 }));
        let mut out = Vec::new();
        let fresh = run.chart.blocks[from..].to_vec();
        for b in fresh {
            out.extend(run.advance(f64::from(b.ms), f32::from(b.lane)));
        }
        out
    }

    #[test]
    fn three_neighbours_clear_and_more_pay_more() {
        let mut r = Run::default();
        drop(&mut r, &[(100, 0, Some(1)), (200, 1, Some(1))]);
        assert!(r.grid.iter().flatten().all(|c| c.until.is_none()));
        drop(&mut r, &[(300, 2, Some(1))]);
        assert!(r.grid.iter().flatten().all(|c| c.until == Some(950.0)));
        // Un quatrième bloc à temps agrandit le groupe et relance son délai.
        drop(&mut r, &[(900, 0, Some(1))]);
        assert!(r.advance(1500.0, 1.0).is_empty());
        let out = r.advance(1551.0, 1.0);
        assert!(matches!(out[..], [Event::Cleared { color: 1, count: 4, points: 320, .. }]), "{out:?}");
        assert!(r.grid.iter().all(Vec::is_empty) && r.over());
        assert_eq!((r.tally.cleared, r.tally.largest, r.sheet.score), (4, 4, 4 * 20 + 320));
    }

    #[test]
    fn a_full_column_spills_and_breaks_the_chain() {
        let mut r = Run::default();
        let blocks: Vec<_> = (0..8).map(|i| (100 + i * 100, 0u8, Some((i % 2) as u8))).collect();
        r.sheet.combo = 3;
        let out = drop(&mut r, &blocks);
        assert!(out.contains(&Event::Spilled { lane: 0 }));
        assert_eq!((r.grid[0].len(), r.tally.spills, r.sheet.combo), (1, 1, 0));
    }

    #[test]
    fn a_grey_block_leaves_with_its_neighbours() {
        let mut r = Run { rules: Rules::Dodge, ..Default::default() };
        drop(&mut r, &[(100, 1, None), (200, 1, Some(0)), (300, 0, Some(0)), (400, 0, Some(0))]);
        assert_eq!((r.tally.greys, r.grid[1].len()), (1, 2));
        r.advance(2000.0, 1.0);
        assert!(r.grid.iter().all(Vec::is_empty), "{:?}", r.grid);
    }

    #[test]
    fn the_ship_answers_the_same_at_any_rate() {
        let run = |fps: f32| {
            let mut s = Ship::default();
            s.shift(1);
            (0..(0.2 * fps) as usize).for_each(|_| s.step(1.0 / fps));
            s.x
        };
        assert!(run(30.0) > 1.9 && (run(30.0) - run(165.0)).abs() < 0.05, "{} {}", run(30.0), run(165.0));
        let mut s = Ship::default();
        (0..5).for_each(|_| s.shift(-1));
        assert_eq!(s.aim, 0.0);
    }

    #[test]
    fn silence_gives_an_empty_road() {
        let c = chart(&TrackMap { duration_ms: 9000, ..Default::default() }, Level::Normal, Rules::Match);
        assert!(Run::new(c, Rules::Match).over());
    }
}
