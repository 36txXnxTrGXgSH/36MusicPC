//! « Glisse » : une route née du morceau, trois voies, des blocs à ramasser.
//!
//! Les blocs pris s'empilent dans une grille. Trois de la même couleur côte à côte disparaissent et
//! rapportent ; une colonne qui déborde se vide pour rien et bloque le véhicule un moment.

use crate::pick::{self, pitch};
use crate::{Dice, Level, Sheet};
use m36_analyse::TrackMap;
use serde::{Deserialize, Serialize};

pub const LANES: usize = 3;
pub const ROWS: usize = 7;
/// Violet, bleu, vert, jaune, orange, rouge : les chaudes rapportent davantage.
pub const COLORS: usize = 6;
/// Écarts minimaux entre deux rangées de blocs selon le niveau, en millisecondes.
const GAPS: [u32; 4] = [560, 330, 215, 150];
/// Un groupe complet reste ce temps-là : un bloc de plus l'agrandit encore.
pub const SETTLE: f64 = 650.0;
/// Après un débordement, le véhicule ne prend plus rien pendant ce temps, en millisecondes.
pub const FROZEN: f64 = 3000.0;
/// Blocs que le Porteur met de côté, et blocs pris pour regagner un pouvoir.
pub const STASH: usize = 3;
pub const CHARGE: u32 = 14;
/// Pouvoirs gardés au plus.
const CHARGES: u32 = 2;
/// Écart entre le véhicule et le milieu d'une voie, en voies, pour prendre un bloc.
const REACH: f32 = 0.62;
/// Temps pour changer d'une voie sans se presser, en millisecondes.
const CROSS: u32 = 230;
/// « Esquive » : écart, en voies, sous lequel un bloc touche, puis frôle le véhicule.
const TOUCH: f32 = 0.5;
const CLOSE: f32 = 0.86;
/// Boucliers au départ, et rangées de suite pour en regagner un.
pub const SHIELDS: u32 = 3;
pub const REPAIR: u32 = 30;
/// Après un choc, plus rien ne touche pendant ce temps, en millisecondes.
pub const DAZED: f64 = 1000.0;
/// Rangées passées sur la même voie avant qu'un bloc n'oblige à en changer.
const REST: [u32; 4] = [4, 3, 3, 2];

/// Règle, ou caractère du véhicule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rules {
    /// Assembler les couleurs, sans pouvoir.
    #[default]
    Match,
    /// Une seule couleur, et des gris à éviter.
    #[serde(alias = "dodge")]
    Mono,
    /// Met des blocs de côté et les repose.
    Porter,
    /// Efface une couleur de la grille.
    Eraser,
    /// Rebat la grille.
    Shuffle,
    /// Aucun bloc à prendre : on les évite tous.
    Avoid,
}

impl Rules {
    pub const ALL: [Self; 6] =
        [Self::Match, Self::Avoid, Self::Mono, Self::Porter, Self::Eraser, Self::Shuffle];

    pub fn name(self) -> &'static str {
        ["Assortir", "Mono", "Porteur", "Gomme", "Mélangeur", "Esquive"][self as usize]
    }

    pub fn text(self) -> &'static str {
        [
            "Trois blocs voisins de la même couleur disparaissent et rapportent.",
            "Prenez les blocs colorés, évitez les gris : ils ne s'éliminent pas et encombrent la grille.",
            "Mettez de côté le dernier bloc de votre voie, trois au plus, et reposez-les où il faut.",
            "Effacez de la grille toute la couleur du dernier bloc de votre voie.",
            "Rebattez les blocs de la grille pour former des groupes.",
            "Évitez tous les blocs. Trois boucliers ; frôler un bloc rapporte une prime.",
        ][self as usize]
    }

    /// Vrai si le véhicule a un pouvoir.
    pub fn power(self) -> bool {
        !matches!(self, Self::Match | Self::Mono | Self::Avoid)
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
        Self::fits(map, level)[(map.seed % 3) as usize]
    }

    /// Les décors qui vont à un passage, selon son intensité et le tempo.
    pub fn fits(map: &TrackMap, level: f32) -> [Self; 3] {
        let drive = level * 0.6 + ((map.bpm - 70.0) / 100.0).clamp(0.0, 1.0) * 0.4;
        let calm = [Self::Ocean, Self::Deep, Self::Peaks];
        let even = [Self::Desert, Self::Space, Self::City];
        let wild = [Self::Neon, Self::Volcano, Self::City];
        if drive < 0.4 {
            calm
        } else if drive < 0.62 {
            even
        } else {
            wild
        }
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

/// Couleurs en jeu, des froides aux chaudes.
pub fn colors(level: Level, rules: Rules) -> &'static [u8] {
    match (rules, level) {
        (Rules::Avoid, _) => &[],
        (Rules::Mono, _) => &[0],
        (_, Level::Easy) => &[1, 3, 5],
        (_, Level::Normal) => &[0, 1, 3, 5],
        (_, Level::Hard) => &[0, 1, 2, 3, 5],
        (_, Level::Expert) => &[0, 1, 2, 3, 4, 5],
    }
}

/// Blocs d'un morceau. Même carte, même niveau, même règle : mêmes blocs.
pub fn chart(map: &TrackMap, level: Level, rules: Rules) -> Chart {
    let picks = pick::choose(map, level, GAPS);
    let mut dice = Dice(map.seed ^ 0x61_1D_E5 ^ ((level as u64) << 8) ^ ((rules as u64) << 16));
    let set = colors(level, rules);
    let n = set.len();
    let mut out = Chart::default();
    // Force de chaque attaque par rapport aux autres : elle fait la couleur.
    let mut forces: Vec<u8> = picks.iter().map(|p| p.onset.force).collect();
    forces.sort_unstable();
    let mut heights: Vec<u32> = picks.iter().map(|p| pitch(&p.onset)).collect();
    heights.sort_unstable();
    let (mut lane, mut last) = (1usize, 0u32);
    let (mut color, mut bar) = (0u8, u32::MAX);
    let mut stay = 0u32;
    for p in &picks {
        // Le trajet suit la hauteur du son, d'une voie à la fois.
        let rank = heights.partition_point(|h| *h < pitch(&p.onset)) as f32 / heights.len().max(1) as f32;
        let mut wish =
            ((rank + (dice.unit() - 0.5) * 0.5) * LANES as f32).clamp(0.0, LANES as f32 - 0.1) as usize;
        if rules == Rules::Avoid && stay >= REST[level as usize] {
            // Personne ne reste à l'abri sur une voie.
            wish = if lane == 1 { usize::from(dice.unit() < 0.5) * 2 } else { 1 };
        }
        let steps = ((p.ms - last) / CROSS).min(2) as usize;
        let was = lane;
        lane = if wish > lane { lane + (wish - lane).min(steps) } else { lane - (lane - wish).min(steps) };
        stay = if lane == was { stay + 1 } else { 0 };
        if lane != was || out.path.is_empty() {
            out.path
                .push((last.max(p.ms.saturating_sub(CROSS * lane.abs_diff(was).max(1) as u32)), lane as u8));
        }
        last = p.ms;
        let mut put =
            |lane: usize, color: Option<u8>| out.blocks.push(Block { ms: p.ms, lane: lane as u8, color });
        // Une attaque forte dans un passage intense donne une couleur chaude. Une mesure garde la
        // sienne, sinon rien ne s'assemble.
        let heat = map.at(f64::from(p.ms) / 1000.0).level;
        let now = p.beat.map_or(p.ms / 2000, |_| map.at(f64::from(p.ms) / 1000.0).bar as u32);
        if now != bar && n > 0 {
            bar = now;
            let rank = forces.partition_point(|f| *f < p.onset.force) as f32 / forces.len() as f32;
            let warm = (heat * 0.65 + rank * 0.45 + (dice.unit() - 0.5) * 0.35) * n as f32;
            color = set[(warm.max(0.0) as usize).min(n - 1)];
        }
        let shade = |dice: &mut Dice| {
            if dice.unit() < 0.24 { set[(dice.unit() * n as f32) as usize] } else { color }
        };
        let others = [(lane + 1) % LANES, (lane + 2) % LANES];
        match rules {
            Rules::Avoid => {
                // La voie quittée se ferme toujours ; une rangée porte au moins un bloc.
                let full = [0.3, 0.5, 0.7, 0.85][level as usize];
                let shut = others.into_iter().find(|o| *o == was).unwrap_or(others[dice.roll() as usize % 2]);
                put(shut, None);
                if dice.unit() < full {
                    others.into_iter().filter(|o| *o != shut).for_each(|o| put(o, None));
                }
            }
            _ if rules != Rules::Mono => {
                let own = shade(&mut dice);
                put(lane, Some(own));
                // Une autre couleur à côté : il faut choisir.
                if dice.unit() < [0.25, 0.4, 0.55, 0.7][level as usize] {
                    let k = usize::from(dice.unit() < 0.5);
                    put(others[k], Some(shade(&mut dice)));
                }
            }
            _ => {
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
    /// Colonne trop pleine : le véhicule est bloqué.
    Spilled {
        lane: u8,
    },
    /// Un pouvoir vient de servir.
    Power,
    /// « Esquive » : choc sur cette voie, bloc frôlé avec sa prime, bouclier regagné.
    Shock {
        lane: u8,
    },
    Close {
        lane: u8,
        points: u64,
    },
    Shield,
    /// Grille vide à la fin : points de plus.
    Clean {
        points: u64,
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
    pub powers: u32,
    /// Grille vide à la fin, ou pas un choc en « Esquive ».
    pub clean: bool,
    /// « Esquive » : rangées passées, blocs frôlés et chocs.
    pub passed: u32,
    pub close: u32,
    pub shocks: u32,
}

#[derive(Debug, Clone, Default)]
pub struct Run {
    pub chart: Chart,
    pub grid: Grid,
    pub sheet: Sheet,
    pub tally: Tally,
    pub rules: Rules,
    /// Le premier débordement termine la partie, et la route n'a pas de bas-côtés.
    pub iron: bool,
    /// Blocs mis de côté par le Porteur.
    pub stash: Vec<u8>,
    /// Pouvoirs prêts, et blocs pris depuis le dernier gagné.
    pub charges: u32,
    filled: u32,
    /// Le véhicule ne prend rien avant cet instant ; en « Esquive », rien ne le touche.
    frozen: f64,
    /// Boucliers restants, et partie qui continue sans eux.
    pub shields: u32,
    pub safe: bool,
    /// Rangées passées depuis le dernier choc ou le dernier bouclier regagné.
    calm: u32,
    next: usize,
    ended: bool,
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
        let mut run = Self { chart, rules, charges: 1, shields: SHIELDS, ..Default::default() };
        run.sheet.par = Some(run.par());
        run
    }

    pub fn over(&self) -> bool {
        self.sheet.lost || self.still()
    }

    /// Plus un bloc à venir ni un groupe à compter.
    fn still(&self) -> bool {
        self.next >= self.chart.blocks.len() && self.grid.iter().flatten().all(|c| c.until.is_none())
    }

    pub fn end(&self) -> f64 {
        self.chart.blocks.last().map_or(0.0, |b| f64::from(b.ms) + SETTLE)
    }

    /// Millisecondes de blocage restantes. Pendant le décompte, l'horloge est négative : rien n'est bloqué.
    pub fn stuck(&self, ms: f64) -> f64 {
        if self.frozen > 0.0 { (self.frozen - ms).max(0.0) } else { 0.0 }
    }

    /// Entre dans le morceau en cours de route, sans juger ce qui précède.
    pub fn join_at(&mut self, ms: f64) {
        self.next = self.chart.blocks.partition_point(|b| f64::from(b.ms) <= ms);
    }

    /// Blocs pas encore atteints.
    pub fn coming(&self) -> &[Block] {
        &self.chart.blocks[self.next.min(self.chart.blocks.len())..]
    }

    /// Fait passer le temps ; `x` : place du véhicule en voies, 0 à gauche, 2 à droite.
    pub fn advance(&mut self, ms: f64, x: f32) -> Vec<Event> {
        let mut out = Vec::new();
        if self.rules == Rules::Avoid {
            self.dodge(ms, x, &mut out);
            return out;
        }
        while let Some(&b) = self.chart.blocks.get(self.next).filter(|b| f64::from(b.ms) <= ms) {
            // Les groupes finis avant ce bloc libèrent leur place d'abord.
            if self.sheet.lost {
                break;
            }
            self.settle(f64::from(b.ms), &mut out);
            self.next += 1;
            let free = f64::from(b.ms) >= self.frozen;
            if free && (x - f32::from(b.lane)).abs() < REACH {
                self.take(b, &mut out);
            } else if self.rules == Rules::Mono && b.color.is_some() {
                self.tally.missed += 1;
            }
        }
        self.settle(ms, &mut out);
        if !self.ended && !self.chart.blocks.is_empty() && self.still() && !self.sheet.lost {
            self.ended = true;
            if self.grid.iter().all(Vec::is_empty) && self.tally.cleared > 0 {
                let points = self.sheet.score / 4;
                self.sheet.score += points;
                self.tally.clean = true;
                out.push(Event::Clean { points });
            }
        }
        out
    }

    /// « Esquive » : juge les rangées atteintes.
    fn dodge(&mut self, ms: f64, x: f32, out: &mut Vec<Event>) {
        while let Some(first) = self.coming().first().filter(|b| f64::from(b.ms) <= ms).copied() {
            if self.sheet.lost {
                return;
            }
            let row = self.coming().partition_point(|b| b.ms <= first.ms);
            let gap = |b: &Block| (x - f32::from(b.lane)).abs();
            let near = self.coming()[..row].iter().copied().min_by(|a, b| gap(a).total_cmp(&gap(b)));
            self.next += row;
            let when = f64::from(first.ms);
            let Some(b) = near.filter(|_| when >= self.frozen) else { continue };
            if gap(&b) < TOUCH {
                self.tally.shocks += 1;
                (self.sheet.combo, self.calm, self.frozen) = (0, 0, when + DAZED);
                self.sheet.lost = self.iron || (self.shields == 0 && !self.safe);
                self.shields = self.shields.saturating_sub(1);
                out.push(Event::Shock { lane: b.lane });
                continue;
            }
            self.tally.passed += 1;
            self.sheet.step();
            let k = u64::from(self.sheet.multiplier());
            self.sheet.score += 10 * row as u64 * k;
            if gap(&b) < CLOSE {
                self.tally.close += 1;
                self.sheet.score += 25 * k;
                out.push(Event::Close { lane: b.lane, points: 25 * k });
            }
            self.calm += 1;
            if self.calm >= REPAIR {
                self.calm = 0;
                if self.shields < SHIELDS && !self.iron {
                    self.shields += 1;
                    out.push(Event::Shield);
                }
            }
        }
        if !self.ended && !self.chart.blocks.is_empty() && self.still() && !self.sheet.lost {
            self.ended = true;
            if self.tally.shocks == 0 {
                let points = self.sheet.score / 4;
                self.sheet.score += points;
                self.tally.clean = true;
                out.push(Event::Clean { points });
            }
        }
    }

    /// Emploie le pouvoir du véhicule sur sa voie ; `back` : le Porteur repose un bloc.
    pub fn act(&mut self, x: f32, back: bool, ms: f64) -> Option<Event> {
        let lane = x.round().clamp(0.0, LANES as f32 - 1.0) as usize;
        let free = |c: &Cell| c.until.is_none();
        match self.rules {
            Rules::Porter if back => {
                if self.grid[lane].len() >= ROWS {
                    return None;
                }
                let color = Some(self.stash.pop()?);
                self.grid[lane].push(Cell { color, until: None });
                self.join(ms);
            }
            Rules::Porter => {
                let top = self.grid[lane].last().filter(|c| free(c) && self.stash.len() < STASH)?;
                self.stash.push(top.color?);
                self.grid[lane].pop();
            }
            Rules::Eraser | Rules::Shuffle if self.charges > 0 => {
                if self.rules == Rules::Eraser {
                    // La voie du véhicule d'abord, sinon la plus haute.
                    let high = (0..LANES).max_by_key(|l| self.grid[*l].len())?;
                    let from = if self.grid[lane].is_empty() { high } else { lane };
                    let color = self.grid[from].iter().rev().find(|c| free(c))?.color;
                    self.grid.iter_mut().for_each(|c| c.retain(|c| !free(c) || c.color != color));
                } else {
                    let mut cells: Vec<Option<u8>> =
                        self.grid.iter().flatten().filter(|c| free(c)).map(|c| c.color).collect();
                    if cells.len() < 2 {
                        return None;
                    }
                    let mut dice = Dice(ms.to_bits());
                    (1..cells.len()).rev().for_each(|i| cells.swap(i, dice.roll() as usize % (i + 1)));
                    for c in self.grid.iter_mut().flatten().filter(|c| free(c)) {
                        c.color = cells.pop().flatten();
                    }
                }
                self.charges -= 1;
                self.join(ms);
            }
            _ => return None,
        }
        self.tally.powers += 1;
        Some(Event::Power)
    }

    /// Vrai si une bonne occasion d'employer le pouvoir se présente ; `Some(true)` : reposer.
    pub fn hint(&self, x: f32) -> Option<bool> {
        let lane = x.round().clamp(0.0, LANES as f32 - 1.0) as usize;
        let height = self.grid[lane].len();
        let settled = self.grid.iter().flatten().all(|c| c.until.is_none());
        match self.rules {
            Rules::Porter if !self.stash.is_empty() && height < ROWS => {
                let mut g = self.grid.clone();
                g[lane].push(Cell { color: self.stash.last().copied(), until: None });
                if group(&g, lane, height).len() >= 3 {
                    return Some(true);
                }
                None
            }
            // Un bloc seul en haut d'une colonne chargée gêne : il part de côté.
            Rules::Porter if height >= 4 && settled && self.stash.is_empty() => {
                (group(&self.grid, lane, height - 1).len() == 1).then_some(false)
            }
            Rules::Eraser | Rules::Shuffle if self.charges > 0 && settled => {
                self.grid.iter().any(|c| c.len() + 2 >= ROWS).then_some(false)
            }
            _ => None,
        }
    }

    fn take(&mut self, b: Block, out: &mut Vec<Event>) {
        let lane = usize::from(b.lane);
        out.push(Event::Taken { lane: b.lane, color: b.color });
        if self.grid[lane].len() >= ROWS {
            // Un groupe déjà formé compte tout de suite et fait de la place.
            let now = f64::from(b.ms);
            self.grid[lane].iter_mut().filter_map(|c| c.until.as_mut()).for_each(|t| *t = t.min(now));
            self.settle(now, out);
        }
        if self.grid[lane].len() >= ROWS {
            // Le bloc de trop se perd avec la colonne.
            self.grid[lane].clear();
            self.tally.spills += 1;
            self.sheet.combo = 0;
            self.frozen = f64::from(b.ms) + FROZEN;
            self.sheet.lost = self.iron;
            out.push(Event::Spilled { lane: b.lane });
            return;
        }
        self.grid[lane].push(Cell { color: b.color, until: None });
        match b.color {
            None => {
                self.tally.greys += 1;
                self.sheet.combo = 0;
            }
            Some(c) => {
                self.tally.taken += 1;
                self.filled += 1;
                if self.filled >= CHARGE {
                    (self.filled, self.charges) = (0, (self.charges + 1).min(CHARGES));
                }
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
        if matches!(self.rules, Rules::Mono | Rules::Avoid) {
            let i = self.chart.path.partition_point(|p| f64::from(p.0) <= ms);
            return self.chart.path.get(i.saturating_sub(1)).map_or(1, |p| p.1);
        }
        let near = x.round().clamp(0.0, 2.0) as u8;
        look(&self.grid, self.coming(), near, ms, 3).1
    }

    /// Score d'une partie bien jouée : il sert d'étalon aux étoiles.
    fn par(&self) -> u64 {
        let mut r = Self { chart: self.chart.clone(), rules: self.rules, safe: true, ..Default::default() };
        let guided = matches!(self.rules, Rules::Mono | Rules::Avoid);
        let mut x = 1.0f32;
        let mut last = 0.0;
        while let Some(b) = r.coming().first().copied() {
            let ms = f64::from(b.ms);
            // Assez tôt pour changer de voie, assez tard pour connaître la grille.
            let at = (ms - f64::from(CROSS) * 1.3).max(last);
            r.settle(at, &mut Vec::new());
            // Le trajet tracé d'avance change de voie juste à temps.
            x = f32::from(r.advice(if guided { ms } else { at }, x));
            r.advance(ms, x);
            last = ms;
        }
        r.advance(r.end() + SETTLE * 4.0, x);
        r.sheet.score * 4 / 5
    }
}

/// Meilleure voie en regardant quelques rangées devant, avec sa valeur.
fn look(grid: &[Vec<Cell>; LANES], next: &[Block], near: u8, ms: f64, depth: u8) -> (i32, u8) {
    let Some(first) = next.first().filter(|_| depth > 0) else { return (0, near) };
    let row = &next[..next.partition_point(|b| b.ms <= first.ms)];
    let when = f64::from(first.ms);
    let mut best = (i32::MIN, near);
    for lane in 0..LANES as u8 {
        let away = lane.abs_diff(near);
        if when - ms < f64::from(u32::from(away) * CROSS) * 0.6 {
            continue;
        }
        let mut value = -i32::from(away);
        let mut g = grid.clone();
        let column = &mut g[usize::from(lane)];
        if let Some(b) = row.iter().find(|b| b.lane == lane) {
            let height = column.len();
            if height >= ROWS {
                value -= 300;
                column.clear();
            } else {
                column.push(Cell { color: b.color, until: None });
                let size = group(&g, usize::from(lane), height).len() as i32;
                let warm = i32::from(b.color.unwrap_or(0));
                value += if size > 2 { size * (4 + warm) * 2 } else { size * size * 3 };
                value -= (height as i32 - 2).max(0) * 5;
            }
        }
        value += look(&g, &next[row.len()..], lane, when, depth - 1).0 * 3 / 4;
        if value > best.0 {
            best = (value, lane);
        }
    }
    best
}

/// Véhicule : il rejoint la voie visée sans à-coup.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ship {
    /// Place et voie visée, de 0 à 2 ; avec des bas-côtés, une voie vide de plus de chaque côté.
    pub x: f32,
    pub aim: f32,
    pub wide: bool,
    speed: f32,
}

impl Default for Ship {
    fn default() -> Self {
        Self { x: 1.0, aim: 1.0, wide: false, speed: 0.0 }
    }
}

impl Ship {
    /// Change d'une voie : vers la gauche si `step` est négatif.
    pub fn shift(&mut self, step: i32) {
        self.point(self.aim.round() + step as f32);
    }

    pub fn point(&mut self, x: f32) {
        let edge = if self.wide { 1.0 } else { 0.0 };
        self.aim = x.clamp(-edge, LANES as f32 - 1.0 + edge);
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
                let set = colors(level, rules);
                let used: std::collections::BTreeSet<u8> = c.blocks.iter().flat_map(|b| b.color).collect();
                assert_eq!(used.into_iter().collect::<Vec<_>>(), set, "{rules:?} {level:?}");
                // Deux blocs ne tombent jamais au même endroit, et une voie reste toujours libre de gris.
                for w in c.blocks.chunk_by(|a, b| a.ms == b.ms) {
                    let lanes: std::collections::HashSet<_> = w.iter().map(|b| b.lane).collect();
                    assert_eq!(lanes.len(), w.len());
                    assert!(w.iter().filter(|b| b.color.is_none()).count() < LANES);
                }
            }
        }
        assert_ne!(chart(&map, Level::Hard, Rules::Match), chart(&map, Level::Hard, Rules::Mono));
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
            if let Some(back) = run.hint(ship.x) {
                run.act(ship.x, back, ms);
            }
            run.advance(ms, ship.x);
        }
        run
    }

    #[test]
    fn a_perfect_path_exists_when_dodging() {
        for level in Level::ALL {
            for fps in [30.0, 60.0] {
                let r = play(level, Rules::Avoid, fps);
                assert_eq!((r.tally.shocks, r.shields), (0, SHIELDS), "{level:?} à {fps} images/s");
                assert!(r.tally.clean && r.sheet.stars() == 5, "{level:?} : {:?}", r.sheet);
                let r = play(level, Rules::Mono, fps);
                assert_eq!((r.tally.greys, r.tally.missed), (0, 0), "{level:?} à {fps} images/s");
                assert!(r.sheet.stars() == 5 && r.sheet.score > 500, "{level:?} : {:?}", r.sheet);
            }
        }
    }

    #[test]
    fn matching_pays_and_the_demo_is_good() {
        for level in Level::ALL {
            for rules in Rules::ALL.into_iter().filter(|r| !matches!(r, Rules::Mono | Rules::Avoid)) {
                let r = play(level, rules, 60.0);
                assert!(r.tally.cleared * 2 > r.tally.taken, "{rules:?} {level:?} : {:?}", r.tally);
                assert!(r.sheet.stars() >= 3, "{rules:?} {level:?} : {:?} {:?}", r.sheet, r.tally);
                assert!(r.tally.largest >= 3 && r.tally.spills == 0, "{rules:?} {level:?} : {:?}", r.tally);
            }
        }
    }

    fn drop(run: &mut Run, blocks: &[(u32, u8, Option<u8>)]) -> Vec<Event> {
        let from = run.chart.blocks.len();
        run.ended = false;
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
        assert!(matches!(out[0], Event::Cleared { color: 1, count: 4, points: 320, .. }), "{out:?}");
        assert_eq!(out[1..], [Event::Clean { points: 100 }]);
        assert!(r.grid.iter().all(Vec::is_empty) && r.over());
        // Grille vide à la fin : un quart de plus.
        assert!(r.tally.clean);
        assert_eq!((r.tally.cleared, r.tally.largest, r.sheet.score), (4, 4, (4 * 20 + 320) * 5 / 4));
    }

    #[test]
    fn a_full_column_spills_and_freezes_the_ship() {
        let blocks: Vec<_> = (0..8).map(|i| (100 + i * 100, 0u8, Some((i % 2) as u8))).collect();
        let mut r = Run::default();
        r.sheet.combo = 3;
        let out = drop(&mut r, &blocks);
        assert!(out.contains(&Event::Spilled { lane: 0 }));
        assert_eq!((r.grid[0].len(), r.tally.spills, r.sheet.combo), (0, 1, 0));
        // Débordement à 800 : rien ne se prend avant 3800.
        assert!(drop(&mut r, &[(3700, 0, Some(1))]).is_empty());
        assert_eq!(drop(&mut r, &[(3800, 0, Some(1))]).len(), 1);
        assert!(!r.sheet.lost);
        let mut r = Run { iron: true, ..Default::default() };
        drop(&mut r, &blocks);
        assert!(r.sheet.lost && r.over() && r.sheet.stars() == 0);
    }

    #[test]
    fn a_grey_block_never_leaves() {
        let mut r = Run { rules: Rules::Mono, ..Default::default() };
        drop(&mut r, &[(100, 1, None), (200, 1, Some(0)), (300, 0, Some(0)), (400, 0, Some(0))]);
        assert_eq!((r.tally.greys, r.grid[1].len()), (1, 2));
        r.advance(2000.0, 1.0);
        assert_eq!(r.grid.each_ref().map(Vec::len), [0, 1, 0]);
        assert!(!r.tally.clean);
    }

    #[test]
    fn dodging_pays_and_shocks_cost_a_shield() {
        // Une rangée toutes les 500 ms, un bloc à gauche ; le véhicule est où l'on veut.
        let chart = |n: u32| Chart {
            blocks: (0..n).map(|i| Block { ms: 1000 + i * 500, lane: 0, color: None }).collect(),
            path: vec![(0, 2)],
        };
        let at = |i: u32| f64::from(1000 + i * 500);
        let mut r = Run::new(chart(40), Rules::Avoid);
        assert_eq!(r.stuck(-1500.0), 0.0, "libre pendant le décompte");
        let mut late = r.clone();
        late.join_at(at(20));
        assert!(late.advance(at(20), 0.0).is_empty() && late.coming().len() == 19);
        assert!(r.advance(at(0), 1.0).is_empty(), "une voie plus loin : rien à signaler");
        assert_eq!((r.sheet.score, r.sheet.combo), (10, 1));
        assert_eq!(r.advance(at(1), 0.7), [Event::Close { lane: 0, points: 25 }]);
        assert_eq!(r.advance(at(2), 0.4), [Event::Shock { lane: 0 }]);
        assert_eq!((r.shields, r.sheet.combo, r.sheet.lost), (SHIELDS - 1, 0, false));
        assert_eq!((r.stuck(at(2) + 400.0), r.stuck(at(5))), (DAZED - 400.0, 0.0));
        // Étourdi une seconde : le bloc suivant ne compte ni en bien ni en mal.
        assert!(r.advance(at(3), 0.0).is_empty());
        assert_eq!(r.tally.shocks, 1);
        // Trente rangées de suite rendent un bouclier.
        let news: Vec<_> = (4..34).flat_map(|i| r.advance(at(i), 1.0)).collect();
        assert_eq!((news, r.shields, r.sheet.multiplier()), (vec![Event::Shield], SHIELDS, 4));
        for i in 34..40 {
            r.advance(at(i), 1.0);
        }
        assert!(r.over() && !r.tally.clean && r.grid.iter().all(Vec::is_empty));

        let crash = |iron, safe| {
            let mut r = Run { iron, safe, ..Run::new(chart(40), Rules::Avoid) };
            for i in 0..40 {
                r.advance(at(i), 0.0);
            }
            (r.sheet.lost, r.tally.shocks)
        };
        assert_eq!(crash(false, false), (true, SHIELDS + 1));
        assert_eq!(crash(true, false), (true, 1));
        assert_eq!(crash(false, true), (false, 20));
    }

    #[test]
    fn no_lane_stays_safe_when_dodging() {
        for level in Level::ALL {
            for lane in 0..LANES {
                let mut r = Run::new(chart(&song(), level, Rules::Avoid), Rules::Avoid);
                let end = r.end();
                for i in 0..(end / 16.0) as u32 {
                    r.advance(f64::from(i) * 16.0, lane as f32);
                }
                assert!(r.sheet.lost, "{level:?} : la voie {lane} est sans danger");
            }
        }
    }

    #[test]
    fn each_power_does_its_own_work() {
        let fill = |rules| {
            let mut r = Run { rules, charges: 1, ..Default::default() };
            let blocks = [(100, 0, Some(1)), (200, 0, Some(2)), (300, 1, Some(1)), (400, 2, Some(3))];
            drop(&mut r, &blocks);
            r
        };
        let colors = |r: &Run| {
            r.grid.iter().map(|c| c.iter().flat_map(|c| c.color).collect()).collect::<Vec<Vec<u8>>>()
        };
        let mut r = fill(Rules::Porter);
        assert_eq!(r.act(0.0, false, 500.0), Some(Event::Power));
        assert_eq!((colors(&r), &r.stash), (vec![vec![1], vec![1], vec![3]], &vec![2]));
        r.act(2.0, true, 600.0);
        assert_eq!(colors(&r)[2], [3, 2]);
        assert_eq!(r.act(2.0, true, 600.0), None, "plus rien de côté");
        let mut r = fill(Rules::Eraser);
        r.act(1.0, false, 500.0);
        assert_eq!(colors(&r), [vec![2], vec![], vec![3]]);
        assert_eq!(r.act(0.0, false, 500.0), None, "un seul pouvoir");
        // Quatorze blocs plus tard, le pouvoir revient.
        r.chart.blocks.clear();
        r.next = 0;
        let more: Vec<_> = (0..14).map(|i| (1000 + i * 1000, (i % 3) as u8, Some(4))).collect();
        drop(&mut r, &more);
        assert_eq!(r.charges, 1);
        let mut r = fill(Rules::Shuffle);
        assert!(r.act(0.0, false, 500.0).is_some());
        let mut all: Vec<u8> = colors(&r).concat();
        all.sort_unstable();
        assert_eq!((all, r.charges), (vec![1, 1, 2, 3], 0));
        assert_eq!(fill(Rules::Match).act(0.0, false, 500.0), None);
    }

    #[test]
    fn old_settings_are_still_read() {
        let read = |s: &str| serde_json::from_str::<Rules>(s).unwrap();
        assert_eq!(
            (read("\"dodge\""), read("\"match\""), read("\"eraser\""), read("\"avoid\"")),
            (Rules::Mono, Rules::Match, Rules::Eraser, Rules::Avoid)
        );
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
        // Avec des bas-côtés, une voie vide de plus permet d'éviter un bloc.
        s.wide = true;
        (0..5).for_each(|_| s.shift(-1));
        assert_eq!(s.aim, -1.0);
    }

    #[test]
    fn silence_gives_an_empty_road() {
        let c = chart(&TrackMap { duration_ms: 9000, ..Default::default() }, Level::Normal, Rules::Match);
        assert!(Run::new(c, Rules::Match).over());
    }
}
