//! Jugement, score et jauge de vie.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Grade {
    Perfect,
    Good,
    Fair,
    Miss,
}

impl Grade {
    pub fn name(self) -> &'static str {
        ["Parfait", "Bien", "Juste", "Raté"][self as usize]
    }

    /// Valeur de base d'un objet.
    pub fn worth(self) -> u64 {
        [300, 100, 50, 0][self as usize]
    }
}

/// Feuille de score d'une partie.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sheet {
    pub score: u64,
    pub combo: u32,
    pub longest: u32,
    /// Parfaits, biens, justes, ratés.
    pub counts: [u32; 4],
    /// Somme des écarts des gestes réussis, en millisecondes : négatif, en avance.
    drift: f64,
    /// Score d'une partie bien jouée, pour un jeu qui ne juge pas chaque geste.
    pub par: Option<u64>,
    /// Un « Bien » vaut plus de la moitié d'un « Parfait », et non le tiers.
    lenient: bool,
    /// Partie perdue avant la fin du morceau.
    pub lost: bool,
}

impl Sheet {
    /// Pour un jeu où un geste un peu à côté reste un bon geste.
    pub fn lenient() -> Self {
        Self { lenient: true, ..Default::default() }
    }

    pub fn multiplier(&self) -> u32 {
        (self.combo / 10 + 1).min(4)
    }

    /// Un pas de plus dans la série.
    pub fn step(&mut self) {
        self.combo += 1;
        self.longest = self.longest.max(self.combo);
    }

    /// Compte un objet jugé ; les points sont à la charge du jeu.
    pub fn count(&mut self, grade: Grade, gap: f64) {
        self.counts[grade as usize] += 1;
        if grade == Grade::Miss {
            self.combo = 0;
        } else {
            self.step();
            self.drift += gap;
        }
    }

    pub fn total(&self) -> u32 {
        self.counts.iter().sum()
    }

    fn landed(&self) -> u32 {
        self.total() - self.counts[Grade::Miss as usize]
    }

    /// De 0 à 1.
    pub fn accuracy(&self) -> f32 {
        if let Some(par) = self.par {
            return (self.score as f32 / par.max(1) as f32).min(1.0);
        }
        let [a, b, c, _] = self.counts.map(|n| n as f32);
        let good = if self.lenient { 0.6 } else { 1.0 / 3.0 };
        (a + b * good + c / 6.0) / self.total().max(1) as f32
    }

    pub fn stars(&self) -> u8 {
        if self.lost || (self.total() == 0 && self.par.is_none()) {
            return 0;
        }
        let steps =
            if self.par.is_some() { [0.15, 0.3, 0.5, 0.7, 0.9] } else { [0.4, 0.6, 0.75, 0.88, 0.96] };
        steps.iter().filter(|v| self.accuracy() >= **v).count() as u8
    }

    /// Écart moyen des gestes réussis, en millisecondes.
    pub fn drift(&self) -> f64 {
        self.drift / f64::from(self.landed().max(1))
    }
}

/// Jauge de vie, de 0 à 1. Vide, la partie est perdue, sauf en « Sans échec ».
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Life {
    pub value: f32,
    pub safe: bool,
}

impl Default for Life {
    fn default() -> Self {
        Self { value: 1.0, safe: false }
    }
}

impl Life {
    /// Ajoute ou retire ; vrai si la partie est perdue.
    pub fn add(&mut self, v: f32) -> bool {
        self.value = (self.value + v).clamp(0.0, 1.0);
        self.value <= 0.0 && !self.safe
    }

    /// 0 : rouge, 1 : jaune, 2 : vert.
    pub fn zone(&self) -> usize {
        usize::from(self.value > 0.34) + usize::from(self.value > 0.67)
    }
}

/// Meilleur résultat gardé pour un titre, un jeu et un niveau.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Best {
    pub score: u64,
    pub accuracy: f32,
    pub longest: u32,
    pub stars: u8,
}

impl From<&Sheet> for Best {
    fn from(s: &Sheet) -> Self {
        Self { score: s.score, accuracy: s.accuracy(), longest: s.longest, stars: s.stars() }
    }
}

/// Nombre de résultats gardés dans un classement.
pub const KEPT: usize = 5;

/// Range un résultat dans un classement ; rend sa place, à partir de 1, s'il y entre.
pub fn rank(list: &mut Vec<Best>, new: Best) -> Option<usize> {
    let at = list.partition_point(|b| b.score >= new.score);
    list.insert(at, new);
    list.truncate(KEPT);
    (at < KEPT).then_some(at + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precision_and_streak() {
        let mut s = Sheet::default();
        for (g, gap) in [(Grade::Perfect, 10.0), (Grade::Good, 60.0), (Grade::Fair, -10.0)] {
            s.count(g, gap);
        }
        assert_eq!((s.combo, s.longest, s.drift()), (3, 3, 20.0));
        s.count(Grade::Miss, 0.0);
        assert_eq!((s.combo, s.longest, s.counts), (0, 3, [1, 1, 1, 1]));
        assert!((s.accuracy() - 1.5 / 4.0).abs() < 1e-6);
        s.lenient = true;
        assert!((s.accuracy() - (1.6 + 1.0 / 6.0) / 4.0).abs() < 1e-6);
        let steps = [(0, 1), (9, 1), (10, 2), (19, 2), (20, 3), (30, 4), (500, 4)];
        for (combo, k) in steps {
            assert_eq!(Sheet { combo, ..Default::default() }.multiplier(), k, "{combo}");
        }
    }

    #[test]
    fn an_empty_gauge_ends_the_game_unless_safe() {
        let mut l = Life::default();
        assert!(!l.add(-0.5) && l.zone() == 1 && !l.add(-0.4) && l.zone() == 0);
        assert!(l.add(-0.2));
        let mut l = Life { safe: true, ..Default::default() };
        assert!(!l.add(-3.0) && l.value == 0.0);
    }

    #[test]
    fn the_board_keeps_the_five_best() {
        let mut list = Vec::new();
        let best = |score| Best { score, ..Default::default() };
        let places: Vec<_> =
            [50, 80, 60, 10, 20, 15, 5, 90].into_iter().map(|s| rank(&mut list, best(s))).collect();
        assert_eq!(places, [Some(1), Some(1), Some(2), Some(4), Some(4), Some(5), None, Some(1)]);
        assert_eq!(list.iter().map(|b| b.score).collect::<Vec<_>>(), [90, 80, 60, 50, 20]);
    }
}
