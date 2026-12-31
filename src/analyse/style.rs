//! Style d'un morceau : il décide de ce que l'on écoute d'abord et de la souplesse des mouvements.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Style {
    /// Rien de tranché : chanson, pop, variété.
    #[default]
    Pop,
    Electronic,
    Rock,
    HipHop,
    Acoustic,
    Orchestral,
    Ambient,
}

/// Ce que l'on mesure sur le morceau entier pour deviner son style.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Traits {
    /// Confiance dans le tempo, de 0 à 1.
    pub trust: f32,
    /// Coups de batterie par minute.
    pub drums: f32,
    /// Écart entre l'extrême grave et le reste : la basse d'une boîte de nuit.
    pub deep: f32,
    /// Écart entre passages forts et doux.
    pub range: f32,
    /// Part de bruit tenu dans les médiums : guitares saturées.
    pub grit: f32,
    /// Part des aigus.
    pub air: f32,
    /// Présence moyenne de la voix.
    pub voice: f32,
    /// Agitation des aigus d'une trame à l'autre.
    pub busy: f32,
    /// Niveau moyen des passages audibles.
    pub loud: f32,
}

impl Style {
    pub const ALL: [Self; 7] = [
        Self::Pop,
        Self::Electronic,
        Self::Rock,
        Self::HipHop,
        Self::Acoustic,
        Self::Orchestral,
        Self::Ambient,
    ];

    pub fn name(self) -> &'static str {
        [
            "Pop et variété",
            "Électronique",
            "Rock et métal",
            "Rap et R&B",
            "Acoustique et jazz",
            "Orchestre",
            "Ambiance",
        ][self as usize]
    }

    /// Style d'une étiquette de genre, si elle dit quelque chose.
    pub fn from_tag(genre: &str) -> Option<Self> {
        let g = genre.to_lowercase();
        // Le premier mot reconnu l'emporte : du plus précis au plus vague.
        const WORDS: [(&[&str], Style); 7] = [
            (&["ambient", "ambiance", "drone", "new age", "relax", "meditation", "sleep"], Style::Ambient),
            (
                &[
                    "classi",
                    "orchest",
                    "symph",
                    "opera",
                    "opéra",
                    "baroque",
                    "soundtrack",
                    "score",
                    "film",
                    "epic",
                    "trailer",
                ],
                Style::Orchestral,
            ),
            (
                &[
                    "hip hop", "hip-hop", "hiphop", "rap", "trap", "r&b", "rnb", "drill", "soul", "funk",
                    "reggae",
                ],
                Style::HipHop,
            ),
            (
                &[
                    "electro",
                    "électro",
                    "edm",
                    "house",
                    "techno",
                    "trance",
                    "dubstep",
                    "drum",
                    "bass",
                    "dance",
                    "hardstyle",
                    "garage",
                    "synth",
                    "idm",
                    "breakbeat",
                    "phonk",
                ],
                Style::Electronic,
            ),
            (&["metal", "métal", "rock", "punk", "grunge", "hardcore", "emo"], Style::Rock),
            (
                &[
                    "acousti", "folk", "jazz", "blues", "piano", "guitar", "country", "singer", "bossa",
                    "celt",
                ],
                Style::Acoustic,
            ),
            (&["pop", "chanson", "variété", "variete", "disco", "schlager"], Style::Pop),
        ];
        WORDS.iter().find(|(words, _)| words.iter().any(|w| g.contains(w))).map(|w| w.1)
    }

    /// Vitesse à laquelle retombe un coup : sèche sur une boîte à rythmes, longue sur un orchestre.
    pub fn decay(self) -> f32 {
        match self {
            Self::Electronic => 5.6,
            Self::Rock => 5.4,
            Self::HipHop | Self::Pop => 5.0,
            Self::Acoustic => 3.6,
            Self::Orchestral => 2.6,
            Self::Ambient => 2.0,
        }
    }

    /// Temps que met un coup à atteindre son plus fort, en secondes : l'attaque de l'enveloppe.
    pub fn attack(self) -> f32 {
        match self {
            Self::Electronic | Self::Rock | Self::HipHop | Self::Pop => 0.0,
            Self::Acoustic => 0.03,
            Self::Orchestral => 0.09,
            Self::Ambient => 0.25,
        }
    }

    /// Enveloppe d'un coup reçu il y a `since` secondes : monte, puis retombe.
    pub fn envelope(self, since: f32) -> f32 {
        let a = self.attack();
        if since < a { (since / a).max(0.15) } else { (-(since - a) * self.decay()).exp() }
    }

    /// Part laissée aux grands mouvements d'intensité plutôt qu'aux coups, de 0 à 1.
    pub fn swell(self) -> f32 {
        match self {
            Self::Electronic => 0.15,
            Self::Rock | Self::HipHop => 0.2,
            Self::Pop => 0.3,
            Self::Acoustic => 0.6,
            Self::Orchestral | Self::Ambient => 1.0,
        }
    }

    /// Style deviné au son, quand l'étiquette ne dit rien.
    ///
    /// Poids appris sur 73 morceaux de style connu. En validation croisée, deux sur trois sont bien
    /// rangés ; les erreurs restent entre voisins (rock, rap, électronique, pop), qui bougent presque
    /// pareil, alors que l'orchestre est reconnu neuf fois sur dix. Un choix serré donne donc « Pop ».
    pub fn guess(t: &Traits) -> Self {
        const WEIGHTS: [(Style, [f32; 9], f32); 6] = [
            (Style::Pop, [3.658, -0.001, 1.110, 4.933, -0.353, -1.771, 1.513, 5.016, -0.821], -4.248),
            (
                Style::Electronic,
                [-0.337, -0.019, 3.871, -3.421, -0.106, 10.604, -4.217, 92.563, 3.154],
                3.031,
            ),
            (Style::Rock, [0.040, 0.007, -1.615, -1.815, 1.131, 5.085, 1.857, -184.641, 15.896], -5.805),
            (Style::HipHop, [-0.351, 0.006, 6.604, 0.799, 19.475, 6.562, 3.182, 121.441, 0.868], -6.369),
            (
                Style::Acoustic,
                [0.429, 0.003, -11.501, -5.233, -13.846, -10.832, 0.960, 20.096, -9.809],
                4.136,
            ),
            (
                Style::Orchestral,
                [-3.439, 0.004, 1.531, 4.737, -6.302, -9.648, -3.295, -54.474, -9.289],
                9.254,
            ),
        ];
        let x = [t.trust, t.drums, t.deep, t.range, t.grit, t.air, t.voice, t.busy, t.loud];
        let mut scores = WEIGHTS.map(|(s, w, b)| (w.iter().zip(x).map(|(w, x)| w * x).sum::<f32>() + b, s));
        scores.sort_by(|a, b| b.0.total_cmp(&a.0));
        let [(first, style), (second, _), ..] = scores;
        match style {
            // Un orchestre sans pulsation ni aigus : une nappe.
            Self::Orchestral if t.trust < 0.3 && t.air < -0.25 => Self::Ambient,
            Self::Orchestral | Self::Acoustic => style,
            _ if first - second < 0.25 => Self::Pop,
            _ => style,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_give_a_style() {
        for (tag, style) in [
            ("Dubstep", Some(Style::Electronic)),
            ("Hard Rock", Some(Style::Rock)),
            ("Rap français", Some(Style::HipHop)),
            ("Original Motion Picture Soundtrack", Some(Style::Orchestral)),
            ("Jazz", Some(Style::Acoustic)),
            ("Dark Ambient", Some(Style::Ambient)),
            ("Variété", Some(Style::Pop)),
            ("Autre", None),
            ("", None),
        ] {
            assert_eq!(Style::from_tag(tag), style, "{tag}");
        }
        // L'enveloppe : un coup sec d'un côté, un souffle de l'autre.
        assert!(Style::Electronic.envelope(0.0) == 1.0 && Style::Orchestral.envelope(0.0) < 0.2);
        assert!(Style::Electronic.envelope(0.4) < 0.15 && Style::Orchestral.envelope(0.4) > 0.4);
        // Un club, puis un orchestre : les moyennes des morceaux qui ont servi à régler les poids.
        let club = Traits {
            trust: 0.9,
            drums: 120.0,
            deep: 0.04,
            range: 0.2,
            grit: -0.01,
            air: -0.03,
            voice: 0.3,
            busy: 0.04,
            loud: 0.66,
        };
        let hall = Traits {
            trust: 0.4,
            drums: 160.0,
            deep: 0.01,
            range: 0.42,
            grit: -0.07,
            air: -0.21,
            voice: 0.2,
            busy: 0.025,
            loud: 0.53,
        };
        assert_eq!((Style::guess(&club), Style::guess(&hall)), (Style::Electronic, Style::Orchestral));
        assert!(Style::ALL.iter().enumerate().all(|(i, s)| *s as usize == i));
    }
}
