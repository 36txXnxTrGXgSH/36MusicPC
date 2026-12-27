//! Bandes de fréquences à deux niveaux.
//!
//! Les limites demandées se contredisaient : 500 à 1 000 Hz était « grave » au niveau 1 et
//! « médium » au niveau 2, et deux sous-bandes traversaient une limite du niveau 1. Choix retenu :
//! le niveau 1 suit le niveau 2, donc `graves = sub-bass + bass + low mids` exactement.
//! Les limites d'origine restent disponibles avec `level1_classic`.
//!
//! L'égalité porte sur les énergies ; les niveaux de 0 à 1 de `SoundFrame` sont des décibels
//! lissés et ne s'additionnent pas.

use bytemuck::{Pod, Zeroable};

/// Neuf bandes élémentaires `[a, b)` : toute limite des deux niveaux en fait partie.
pub const EDGES: [f32; 10] = [20., 60., 250., 500., 1000., 2000., 3000., 4000., 6000., 20_000.];
pub const LEVEL1: [&str; 3] = ["Graves", "Médiums", "Aigus"];
pub const LEVEL2: [&str; 7] =
    ["Sub-bass", "Bass", "Bas médiums", "Médiums", "Hauts médiums", "Présence", "Brillance"];
/// Limites du niveau 2, en Hz.
pub const LEVEL2_EDGES: [f32; 8] = [20., 60., 250., 500., 2000., 4000., 6000., 20_000.];

/// Énergies d'une trame. Chaque fréquence compte une fois et une seule.
#[repr(transparent)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Pod, Zeroable)]
pub struct Bands(pub [f32; 9]);

/// Énergie entre `a` et `b` Hz. `power` : une valeur par case, `step` : largeur d'une case en Hz.
/// Une case à cheval sur une limite se partage au prorata.
pub fn energy(power: &[f32], step: f32, a: f32, b: f32) -> f32 {
    let last = ((b / step + 0.5) as usize).min(power.len().saturating_sub(1));
    ((a / step + 0.5) as usize..=last)
        .map(|k| {
            let (lo, hi) = ((k as f32 - 0.5) * step, (k as f32 + 0.5) * step);
            power[k] * ((hi.min(b) - lo.max(a)) / step).clamp(0.0, 1.0)
        })
        .sum()
}

impl Bands {
    pub fn from_power(power: &[f32], step: f32) -> Self {
        Self(std::array::from_fn(|i| energy(power, step, EDGES[i], EDGES[i + 1])))
    }

    /// Sub-bass, bass, bas médiums, médiums, hauts médiums, présence, brillance.
    pub fn level2(&self) -> [f32; 7] {
        let b = &self.0;
        [b[0], b[1], b[2], b[3] + b[4], b[5] + b[6], b[7], b[8]]
    }

    /// Graves [20, 500), médiums [500, 4 000), aigus [4 000, 20 000) : sommes exactes du niveau 2.
    pub fn level1(&self) -> [f32; 3] {
        let l = self.level2();
        [l[0] + l[1] + l[2], l[3] + l[4], l[5] + l[6]]
    }

    /// Limites d'origine, 1 000 et 3 000 Hz, pour qui les préfère.
    pub fn level1_classic(&self) -> [f32; 3] {
        let s = |r: std::ops::Range<usize>| self.0[r].iter().sum();
        [s(0..4), s(4..6), s(6..9)]
    }
}

/// Bande de niveau 2 d'une fréquence, si elle est audible.
pub fn level2_of(hz: f32) -> Option<usize> {
    LEVEL2_EDGES.windows(2).position(|w| (w[0]..w[1]).contains(&hz))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spectrum::Spectrum;
    use proptest::prelude::*;

    fn tone(hz: f32) -> Bands {
        let x: Vec<[f32; 2]> =
            (0..4096).map(|i| [(std::f32::consts::TAU * hz * i as f32 / 48_000.0).sin(); 2]).collect();
        let mut s = Spectrum::new(4096);
        s.compute(&x);
        Bands::from_power(&s.power, 48_000.0 / 4096.0)
    }

    #[test]
    fn each_tone_lands_in_its_band() {
        let cases = [
            (40., 0, 0),
            (100., 0, 1),
            (400., 0, 2),
            (1000., 1, 3),
            (2500., 1, 4),
            (5000., 2, 5),
            (10_000., 2, 6),
        ];
        for (hz, l1, l2) in cases {
            let b = tone(hz);
            let total: f32 = b.0.iter().sum();
            assert!((total - 0.5).abs() < 0.01, "énergie d'un son pur : {total}");
            assert!(b.level2()[l2] / total > 0.95, "{hz} Hz niveau 2 {:?}", b.level2());
            assert!(b.level1()[l1] / total > 0.95, "{hz} Hz niveau 1");
            assert_eq!(level2_of(hz), Some(l2));
        }
    }

    /// Raison du choix : avec la limite d'origine, 1 kHz se partage entre graves et médiums.
    #[test]
    fn the_requested_edge_splits_one_kilohertz() {
        let b = tone(1000.0);
        let share = b.level1_classic()[0] / b.0.iter().sum::<f32>();
        assert!((0.3..0.7).contains(&share), "{share}");
    }

    #[test]
    fn edges_are_half_open_and_shared_by_both_levels() {
        assert!(LEVEL2_EDGES.iter().all(|e| EDGES.contains(e)));
        assert!(EDGES.windows(2).all(|w| w[0] < w[1]));
        for (i, w) in LEVEL2_EDGES.windows(2).enumerate() {
            assert_eq!((level2_of(w[0]), level2_of(w[1] - 0.01)), (Some(i), Some(i)));
        }
        assert_eq!((level2_of(19.9), level2_of(20_000.0)), (None, None));
    }

    proptest! {
        /// Quel que soit le spectre, rien n'est perdu ni compté deux fois.
        #[test]
        fn levels_hold_the_same_energy(p in prop::collection::vec(0f32..10.0, 2049), rate in 44_100f32..96_000.0) {
            let step = rate / 4096.0;
            let b = Bands::from_power(&p, step);
            let total: f32 = b.0.iter().sum();
            let close = |s: f32| (s - total).abs() <= total * 1e-4;
            prop_assert!(close(b.level2().iter().sum()));
            prop_assert!(close(b.level1().iter().sum()));
            prop_assert!(close(b.level1_classic().iter().sum()));
            let l = b.level2();
            prop_assert!((b.level1()[0] - (l[0] + l[1] + l[2])).abs() <= total * 1e-5);
        }
    }
}
