//! Jugement et score.

use crate::Level;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grade {
    Perfect,
    Good,
    Miss,
}

impl Grade {
    pub fn name(self) -> &'static str {
        ["Parfait", "Bien", "Raté"][self as usize]
    }

    /// Note d'un écart en millisecondes ; rien si le geste est trop loin.
    pub fn of(gap: f64, level: Level) -> Option<Self> {
        let [perfect, good] = level.windows();
        match gap.abs() {
            g if g <= perfect => Some(Self::Perfect),
            g if g <= good => Some(Self::Good),
            _ => None,
        }
    }
}

/// Feuille de score d'une partie.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sheet {
    pub score: u64,
    pub combo: u32,
    pub longest: u32,
    /// Parfaits, biens, ratés.
    pub counts: [u32; 3],
    /// Somme des écarts des gestes réussis, en millisecondes : négatif, en avance.
    drift: f64,
    /// Score d'une partie bien jouée, pour un jeu qui ne juge pas chaque geste.
    pub par: Option<u64>,
}

impl Sheet {
    pub fn multiplier(&self) -> u32 {
        match self.combo {
            0..=9 => 1,
            10..=24 => 2,
            25..=49 => 3,
            _ => 4,
        }
    }

    pub fn note(&mut self, grade: Grade, gap: f64) {
        self.counts[grade as usize] += 1;
        if grade == Grade::Miss {
            self.combo = 0;
            return;
        }
        self.combo += 1;
        self.longest = self.longest.max(self.combo);
        self.drift += gap;
        self.score += u64::from(self.multiplier()) * if grade == Grade::Perfect { 100 } else { 50 };
    }

    /// Note tenue jusqu'au bout.
    pub fn bonus(&mut self) {
        self.score += u64::from(self.multiplier()) * 50;
    }

    pub fn total(&self) -> u32 {
        self.counts.iter().sum()
    }

    /// De 0 à 1.
    pub fn accuracy(&self) -> f32 {
        if let Some(par) = self.par {
            return (self.score as f32 / par.max(1) as f32).min(1.0);
        }
        let n = self.total().max(1) as f32;
        (self.counts[0] as f32 + self.counts[1] as f32 * 0.5) / n
    }

    pub fn stars(&self) -> u8 {
        if self.total() == 0 && self.par.is_none() {
            return 0;
        }
        let steps =
            if self.par.is_some() { [0.15, 0.3, 0.5, 0.7, 0.9] } else { [0.4, 0.6, 0.75, 0.88, 0.96] };
        steps.iter().filter(|v| self.accuracy() >= **v).count() as u8
    }

    /// Écart moyen des gestes réussis, en millisecondes.
    pub fn drift(&self) -> f64 {
        self.drift / f64::from((self.counts[0] + self.counts[1]).max(1))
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
