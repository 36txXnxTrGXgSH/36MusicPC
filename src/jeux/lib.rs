//! Jeux de rythme : partition, jugement et score. Aucun affichage, aucun son, aucune horloge :
//! tout se calcule à partir de la carte du morceau et des temps donnés, donc tout se vérifie.

pub mod aim;
pub mod delay;
pub mod glide;
pub mod lanes;
pub mod pick;
pub mod score;

use serde::{Deserialize, Serialize};

pub use score::{Best, Grade, Sheet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Easy,
    #[default]
    Normal,
    Hard,
    Expert,
}

impl Level {
    pub const ALL: [Self; 4] = [Self::Easy, Self::Normal, Self::Hard, Self::Expert];

    pub fn name(self) -> &'static str {
        ["Facile", "Normal", "Difficile", "Expert"][self as usize]
    }

    /// Écart toléré, en millisecondes, pour « parfait » et « bien ».
    pub fn windows(self) -> [f64; 2] {
        [[65.0, 130.0], [55.0, 110.0], [45.0, 95.0], [38.0, 80.0]][self as usize]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Game {
    /// Des notes défilent vers une ligne, une touche par piste.
    #[default]
    Lanes,
    /// Des cercles à toucher au bon moment.
    Aim,
    /// Une route née du morceau, des blocs à ramasser.
    Glide,
}

impl Game {
    pub const ALL: [Self; 3] = [Self::Lanes, Self::Aim, Self::Glide];

    pub fn name(self) -> &'static str {
        ["Pistes", "Cibles", "Glisse"][self as usize]
    }
}

/// Tirage au sort reproductible (splitmix64).
#[derive(Debug, Clone)]
pub struct Dice(pub u64);

impl Dice {
    pub fn roll(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// De 0 à 1, sans atteindre 1.
    pub fn unit(&mut self) -> f32 {
        (self.roll() >> 40) as f32 / (1u64 << 24) as f32
    }
}

#[cfg(test)]
pub(crate) mod fake {
    use m36_analyse::map::{Onset, Section, VERSION, WAVE_RATE};
    use m36_analyse::{Mood, TrackMap};

    /// Une minute à 120 BPM : grosse caisse sur les temps, caisse claire à contretemps, charleston
    /// en doubles croches, note tenue à chaque mesure.
    pub fn song() -> TrackMap {
        let mut onsets = Vec::new();
        for i in 0..480u32 {
            let ms = 1000 + i * 125;
            let mut add = |band, force, height, dry| onsets.push(Onset { ms, band, force, height, dry });
            add(2, 70 + (i * 37 % 50) as u8, 200 + (i % 5) as u8, true);
            if i % 4 == 0 {
                add(0, 200, 20, true);
            }
            if i % 8 == 4 {
                add(1, 180, 110, true);
            }
            if i % 16 == 0 {
                add(1, 150, 90 + (i % 7) as u8 * 6, false);
            }
        }
        TrackMap {
            version: VERSION,
            duration_ms: 62_000,
            bpm: 120.0,
            steady: 1.0,
            beats_ms: (0..122).map(|i| i * 500).collect(),
            downbeat: 2,
            onsets,
            sections: vec![Section { start_ms: 0, mood: Mood::Full, group: 0, level: 200 }],
            wave: vec![[120; 3]; (62.0 * WAVE_RATE) as usize],
            seed: 42,
            ..Default::default()
        }
    }
}
