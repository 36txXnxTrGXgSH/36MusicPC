//! Difficulté de « Cibles » et ses modificateurs.

use crate::{Grade, Level};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mod {
    Easy,
    Half,
    Safe,
    Hard,
    Hidden,
    Double,
    Lamp,
}

impl Mod {
    pub const ALL: [Self; 7] =
        [Self::Easy, Self::Half, Self::Safe, Self::Hard, Self::Hidden, Self::Double, Self::Lamp];

    pub fn name(self) -> &'static str {
        ["Facile", "Demi-vitesse", "Sans échec", "Difficile", "Caché", "Double vitesse", "Lampe"]
            [self as usize]
    }

    pub fn text(self) -> &'static str {
        [
            "Cercles plus grands, plus lents, jugement plus large.",
            "La musique et le jeu ralentissent d'un quart.",
            "La barre de santé peut se vider : la partie continue.",
            "Cercles plus petits, plus rapides, jugement plus strict.",
            "Pas d'anneau, et les cercles s'effacent avant l'instant à jouer.",
            "La musique et le jeu accélèrent de moitié.",
            "On ne voit qu'autour de la main ; la lumière se resserre avec la série.",
        ][self as usize]
    }

    /// Effet sur le score.
    pub fn factor(self) -> f64 {
        [0.5, 0.3, 0.5, 1.06, 1.06, 1.12, 1.12][self as usize]
    }

    /// Celui qui ne peut pas aller avec.
    fn rival(self) -> Option<Self> {
        match self {
            Self::Easy => Some(Self::Hard),
            Self::Hard => Some(Self::Easy),
            Self::Half => Some(Self::Double),
            Self::Double => Some(Self::Half),
            _ => None,
        }
    }
}

/// Modificateurs choisis.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Mods(u8);

impl Mods {
    pub fn has(self, m: Mod) -> bool {
        self.0 & (1 << m as u8) != 0
    }

    pub fn toggle(&mut self, m: Mod) {
        self.0 ^= 1 << m as u8;
        if let Some(r) = m.rival().filter(|_| self.has(m)) {
            self.0 &= !(1 << r as u8);
        }
    }

    pub fn factor(self) -> f64 {
        Mod::ALL.into_iter().filter(|m| self.has(*m)).map(Mod::factor).product()
    }

    /// Vitesse du morceau.
    pub fn speed(self) -> f64 {
        if self.has(Mod::Double) {
            1.5
        } else if self.has(Mod::Half) {
            0.75
        } else {
            1.0
        }
    }
}

/// Réglages chiffrés d'une partie, de 0 à 10.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Tuning {
    /// Précision demandée.
    pub strict: f64,
    /// Vitesse d'apparition.
    pub quick: f64,
    /// Petitesse des cercles.
    pub small: f64,
    /// Sévérité de la barre de santé.
    pub harsh: f64,
}

impl Tuning {
    pub fn new(level: Level, mods: Mods) -> Self {
        let i = level as usize;
        let mut t = Self {
            strict: [2.0, 4.0, 6.5, 8.5][i],
            quick: [3.0, 5.0, 8.0, 9.3][i],
            small: [3.0, 3.5, 4.0, 4.3][i],
            harsh: [2.0, 4.0, 5.0, 6.0][i],
        };
        let (k, s) = if mods.has(Mod::Hard) {
            (1.4, 1.3)
        } else if mods.has(Mod::Easy) {
            (0.5, 0.5)
        } else {
            (1.0, 1.0)
        };
        for v in [&mut t.strict, &mut t.quick, &mut t.harsh] {
            *v = (*v * k).min(10.0);
        }
        t.small = (t.small * s).min(10.0);
        t
    }

    /// Écarts permis pour 300, 100 et 50, en millisecondes du morceau : à double vitesse, ils
    /// durent donc un tiers de moins pour le joueur.
    pub fn windows(&self) -> [f64; 3] {
        [80.0 - 6.0 * self.strict, 140.0 - 8.0 * self.strict, 200.0 - 10.0 * self.strict]
    }

    pub fn grade(&self, gap: f64) -> Option<Grade> {
        let i = self.windows().iter().position(|w| gap.abs() <= *w)?;
        Some([Grade::Perfect, Grade::Good, Grade::Fair][i])
    }

    /// Durée d'apparition avant l'instant à jouer, en millisecondes.
    pub fn approach(&self) -> f64 {
        if self.quick < 5.0 { 1800.0 - 120.0 * self.quick } else { 1200.0 - 150.0 * (self.quick - 5.0) }
    }

    /// Rayon des cercles, sur une hauteur de terrain de 1.
    pub fn radius(&self) -> f32 {
        ((54.4 - 4.48 * self.small) / 384.0) as f32
    }

    /// Tours par seconde demandés par une roue.
    pub fn spin(&self) -> f32 {
        (1.0 + 0.2 * self.strict) as f32
    }

    /// Santé perdue par seconde, puis rendue ou retirée par chaque jugement.
    pub fn drain(&self) -> f32 {
        (0.012 + 0.006 * self.harsh) as f32
    }

    pub fn care(&self, g: Grade) -> f32 {
        [0.05, 0.02, 0.004, -(0.05 + 0.015 * self.harsh as f32)][g as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_follow_the_written_table() {
        for (od, want) in
            [(0.0, [80.0, 140.0, 200.0]), (5.0, [50.0, 100.0, 150.0]), (10.0, [20.0, 60.0, 100.0])]
        {
            assert_eq!(Tuning { strict: od, ..Default::default() }.windows(), want);
        }
        for (ar, want) in [(0.0, 1800.0), (5.0, 1200.0), (10.0, 450.0)] {
            assert_eq!(Tuning { quick: ar, ..Default::default() }.approach(), want);
        }
        let t = Tuning { strict: 5.0, ..Default::default() };
        let grades = [0.0, -50.0, 51.0, -100.0, 149.0].map(|g| t.grade(g).unwrap());
        use Grade::{Fair, Good, Perfect};
        assert_eq!(grades, [Perfect, Perfect, Good, Good, Fair]);
        assert_eq!(t.grade(151.0), None);
    }

    #[test]
    fn modifiers_change_the_numbers_and_exclude_each_other() {
        let mut m = Mods::default();
        assert_eq!((m.factor(), m.speed()), (1.0, 1.0));
        m.toggle(Mod::Hard);
        assert_eq!(Tuning::new(Level::Expert, m).strict, 10.0);
        assert!((Tuning::new(Level::Normal, m).strict - 5.6).abs() < 1e-9);
        m.toggle(Mod::Easy);
        assert!(m.has(Mod::Easy) && !m.has(Mod::Hard));
        assert_eq!(Tuning::new(Level::Normal, m).strict, 2.0);
        m.toggle(Mod::Double);
        assert_eq!((m.speed(), m.factor()), (1.5, 0.56));
        m.toggle(Mod::Half);
        assert_eq!(m.speed(), 0.75);
        [Mod::Half, Mod::Easy].into_iter().for_each(|x| m.toggle(x));
        assert_eq!(m, Mods::default());
        // Chaque niveau est plus dur que le précédent.
        for w in Level::ALL.windows(2) {
            let [a, b] = [w[0], w[1]].map(|l| Tuning::new(l, m));
            assert!(a.approach() > b.approach() && a.radius() > b.radius() && a.drain() < b.drain());
        }
    }
}
