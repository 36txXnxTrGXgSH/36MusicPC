//! Le temps qu'il fait dans les animations : l'heure, la météo et le lieu glissent de l'un à l'autre
//! sans jamais sauter, et le style de la musique en décide.

use super::Frame;
use m36_analyse::hits::{DROP, KICK};

/// Secondes d'une journée entière.
const DAY: f32 = 200.0;
/// Un nouveau lieu paraît à l'horizon ce temps avant qu'on y entre.
pub const AHEAD: f32 = 14.0;

/// Lieux traversés, dans l'ordre de `decor.wgsl`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Country,
    Paradise,
    City,
    Dark,
    Gothic,
}

impl Place {
    pub const ALL: [Self; 5] = [Self::Country, Self::Paradise, Self::City, Self::Dark, Self::Gothic];
}

/// Le ciel et le lieu à un instant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sky {
    /// 0 à minuit, 0,5 à midi.
    pub hour: f32,
    pub cloud: f32,
    pub rain: f32,
    /// Dernier éclair : son numéro, et les secondes depuis lui.
    pub bolt: (u32, f32),
    /// Sol mouillé : il sèche lentement après la pluie.
    pub wet: f32,
    pub from: Place,
    pub to: Place,
    /// Secondes avant d'entrer dans `to` ; négatif une fois dedans.
    pub border: f32,
}

impl Default for Sky {
    fn default() -> Self {
        Self {
            hour: 0.5,
            cloud: 0.15,
            rain: 0.0,
            bolt: (0, 60.0),
            wet: 0.0,
            from: Place::Country,
            to: Place::Country,
            border: -30.0,
        }
    }
}

impl Sky {
    /// Comme le shader les attend.
    pub fn pack(&self) -> [[f32; 4]; 2] {
        let bolt = (self.bolt.0 % 256) as f32 + (self.bolt.1 / 64.0).min(0.99);
        [
            [self.hour, self.cloud, self.rain, bolt],
            [self.from as u8 as f32, self.to as u8 as f32, self.border.max(-60.0), self.wet],
        ]
    }

    /// 0 la nuit, 1 le jour.
    pub fn day(&self) -> f32 {
        let t = ((self.high() + 0.22) / 0.5).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    /// Hauteur du soleil : −1 à minuit, 1 à midi.
    pub fn high(&self) -> f32 {
        -(self.hour * std::f32::consts::TAU).cos()
    }

    /// Lueur du matin et du soir ; un ciel couvert l'éteint.
    pub fn dusk(&self) -> f32 {
        (-(self.high() - 0.04).powi(2) * 8.0).exp() * (1.0 - 0.8 * self.cloud)
    }

    /// Lueur de l'éclair : vive, brève, jamais blanche.
    pub fn flash(&self) -> f32 {
        let t = self.bolt.1;
        if t > 0.7 { 0.0 } else { (-t * 7.0).exp() * if (0.08..0.13).contains(&t) { 0.35 } else { 1.0 } }
    }
}

/// Préférences d'un style : lieux dans l'ordre de `Place`, puis soleil, gris, pluie et orage.
struct Taste {
    places: [f32; 5],
    weather: [f32; 4],
}

const fn taste(places: [f32; 5], weather: [f32; 4]) -> Taste {
    Taste { places, weather }
}

/// Le premier qui correspond l'emporte : du plus précis au plus large.
const TASTES: [(&[&str], Taste); 8] = [
    (
        &["metal", "punk", "hard", "goth", "doom", "indus", "grunge", "core"],
        taste([0.3, 0.1, 0.6, 2.0, 2.2], [0.3, 1.0, 1.0, 2.2]),
    ),
    (
        &["rap", "hip", "r&b", "rnb", "trap", "drill", "grime", "urban"],
        taste([0.2, 0.5, 3.0, 0.8, 0.2], [1.0, 1.2, 1.2, 0.6]),
    ),
    (
        &["electro", "techno", "house", "trance", "dubstep", "bass", "synth", "edm", "dance"],
        taste([0.3, 1.2, 2.4, 0.8, 0.6], [1.2, 0.6, 1.0, 0.9]),
    ),
    (&["rock", "alternativ", "indie", "indé"], taste([1.3, 0.5, 1.5, 1.2, 0.7], [1.0, 1.0, 0.8, 1.2])),
    (&["jazz", "blues", "soul", "lounge"], taste([0.6, 0.7, 2.0, 0.6, 0.6], [0.8, 1.2, 1.6, 0.3])),
    (
        &["reggae", "latin", "salsa", "zouk", "samba", "bossa", "disco", "funk", "ska", "pop", "afro"],
        taste([1.2, 3.0, 1.2, 0.2, 0.2], [3.0, 0.6, 0.5, 0.3]),
    ),
    (
        &["classi", "baroque", "opera", "opéra", "soundtrack", "bande", "score"],
        taste([1.6, 0.9, 0.4, 1.0, 2.2], [1.2, 1.0, 1.0, 0.8]),
    ),
    (
        &["ambient", "folk", "country", "acousti", "chanson", "variété", "new age"],
        taste([3.0, 1.2, 0.8, 0.4, 0.5], [1.8, 1.0, 1.0, 0.3]),
    ),
];

/// Ce que l'écoute dit d'un titre sans genre.
#[derive(Debug, Default)]
struct Heard {
    loud: f32,
    minor: f32,
    noise: f32,
}

impl Heard {
    fn taste(&self) -> Taste {
        let (l, m, major) = (self.loud, self.minor, 1.0 - self.minor);
        taste(
            [
                0.5 + major + 0.6 * (1.0 - l),
                0.3 + 1.6 * major,
                0.7 + 1.2 * l,
                0.2 + m + 0.5 * l,
                0.2 + m + self.noise,
            ],
            [0.4 + 2.0 * major, 0.6 + 0.6 * m, 0.4 + 0.9 * m, 0.1 + 1.6 * l * l],
        )
    }
}

/// Fait passer les heures, le temps et les lieux.
#[derive(Debug, Default)]
pub struct Climate {
    sky: Option<Sky>,
    heard: Heard,
    at: f64,
    section: usize,
    /// Temps visé : nuages, pluie, orage ; et secondes avant d'en changer.
    aim: [f32; 3],
    left: f32,
    /// Secondes passées dans le lieu avant de repartir.
    stay: f32,
    strikes: [u32; 2],
    dice: u64,
}

impl Climate {
    fn roll(&mut self) -> f32 {
        self.dice = self.dice.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(0x1405_7B7E_F767_814F);
        ((self.dice ^ (self.dice >> 29)) >> 33 & 0xFFFF) as f32 / 65536.0
    }

    /// Tire un rang selon ses chances ; `not` ne sort jamais.
    fn pick(&mut self, chances: &[f32], not: Option<usize>) -> usize {
        let weight = |i: usize| if Some(i) == not { 0.0 } else { chances[i] };
        let mut k = self.roll() * (0..chances.len()).map(weight).sum::<f32>();
        for i in 0..chances.len() {
            k -= weight(i);
            if k < 0.0 {
                return i;
            }
        }
        usize::from(not == Some(0))
    }

    pub fn step(&mut self, f: &Frame<'_>) -> Sky {
        // En pause, le temps des animations s'arrête : le ciel aussi.
        let dt = (f.time - self.at).clamp(0.0, 0.25) as f32;
        self.at = f.time;
        let slow = 1.0 - (-dt / 6.0).exp();
        let h = &mut self.heard;
        h.loud += (f.sound.energy - h.loud) * slow;
        h.noise += (f.sound.noise - h.noise) * slow;
        h.minor += (if f.sound.key >= 12 { 1.0 } else { 0.0 } - h.minor) * slow;
        let genre = f.genre.to_lowercase();
        let known = TASTES.iter().find(|t| !genre.is_empty() && t.0.iter().any(|w| genre.contains(w)));
        let own = self.heard.taste();
        let taste = known.map_or(&own, |t| &t.1);
        let mut sky = match self.sky {
            Some(s) => s,
            None => {
                self.dice = (f.seed() * 1e6) as u64 + 1;
                let to = Place::ALL[self.pick(&taste.places, None)];
                self.stay = 26.0;
                // Le premier voyage commence en fin d'après-midi : la nuit suit bientôt.
                Sky { hour: 0.64, from: to, to, border: -1.0, ..Sky::default() }
            }
        };
        sky.hour = (sky.hour + dt / DAY).fract();
        let turned = f.moment.section != self.section;
        self.section = f.moment.section;

        // La météo change avec les parties du morceau, sinon au bout d'une minute.
        self.left -= dt;
        if self.left <= 0.0 || (turned && self.left < 26.0) {
            self.aim = [[0.12, 0.0, 0.0], [0.85, 0.0, 0.0], [0.9, 0.7, 0.0], [1.0, 1.0, 1.0]]
                [self.pick(&taste.weather, None)];
            self.left = 42.0 + 24.0 * self.roll();
        }
        sky.cloud += (self.aim[0] - sky.cloud) * (1.0 - (-dt / 5.0).exp());
        // Il ne pleut que sous les nuages.
        let falls = self.aim[1] * ((sky.cloud - 0.45) * 4.0).clamp(0.0, 1.0);
        sky.rain += (falls - sky.rain) * (1.0 - (-dt / 3.5).exp());
        sky.wet = if sky.rain > 0.15 { sky.wet + dt / 7.0 } else { sky.wet - dt / 28.0 }.clamp(0.0, 1.0);

        // Les éclairs tombent sur les coups forts, jamais plus d'un par seconde.
        let count = [f.sound.hit_count[DROP], f.sound.hit_count[KICK]];
        let struck = [0, 1].map(|i| count[i] != self.strikes[i]);
        self.strikes = count;
        sky.bolt.1 = (sky.bolt.1 + dt).min(60.0);
        if self.aim[2] > 0.5 && sky.cloud > 0.75 && sky.bolt.1 > 1.4 {
            let chance = self.roll();
            if struck[0] || (struck[1] && chance < 0.2) || sky.bolt.1 > 9.0 + 5.0 * chance {
                sky.bolt = (sky.bolt.0.wrapping_add(1), 0.0);
            }
        }

        // Le lieu suivant s'annonce au loin, puis on y entre.
        sky.border = (sky.border - dt).max(-600.0);
        if sky.border < -self.stay && (turned || sky.border < -self.stay - 18.0) {
            sky.from = sky.to;
            sky.to = Place::ALL[self.pick(&taste.places, Some(sky.from as usize))];
            sky.border = AHEAD;
            self.stay = 20.0 + 10.0 * self.roll();
        }
        self.sky = Some(sky);
        sky
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::bench;
    use crate::{Look, Options};

    /// Joue `secs` secondes à trente images par seconde ; rend le ciel de chaque image.
    fn play(genre: &'static str, secs: u32) -> Vec<Sky> {
        let (options, mut climate) = (Options::default(), Climate::default());
        let look = Look { variant: 0, intensity: 1.0, from_image: false, ..Default::default() };
        (0..secs * 30)
            .map(|i| {
                let t = f64::from(i) / 30.0;
                let mut sound = bench::sound(t);
                sound.hit_count[KICK] = (t * 2.0) as u32;
                let mut f = Frame { genre, ..bench::frame(t, &sound, &options, look, 0) };
                f.moment.section = (t / 25.0) as usize;
                climate.step(&f)
            })
            .collect()
    }

    #[test]
    fn nothing_ever_jumps() {
        for genre in ["", "Metal", "Reggae"] {
            for w in play(genre, 600).windows(2) {
                let (a, b) = (w[0], w[1]);
                let hour = (b.hour - a.hour).rem_euclid(1.0);
                assert!(hour < 0.002 && (a.day() - b.day()).abs() < 0.02, "{a:?} {b:?}");
                assert!((a.cloud - b.cloud).abs() < 0.02 && (a.rain - b.rain).abs() < 0.02);
                assert!((a.wet - b.wet).abs() < 0.02);
                // Un lieu ne change qu'à l'horizon, quand on est bien installé dans le précédent.
                if a.to != b.to {
                    assert!(b.from == a.to && b.border >= AHEAD - 0.1 && a.border < -15.0);
                }
            }
        }
    }

    #[test]
    fn a_long_play_sees_everything() {
        let all = play("", 900);
        assert!(all.iter().any(|s| s.day() < 0.02) && all.iter().any(|s| s.day() > 0.98));
        assert!(all.iter().any(|s| s.rain > 0.5) && all.iter().any(|s| s.cloud < 0.2));
        let places: std::collections::HashSet<u8> = all.iter().map(|s| s.to as u8).collect();
        assert!(places.len() >= 4, "{places:?}");
        for w in all.windows(2).filter(|w| w[1].bolt.0 != w[0].bolt.0) {
            assert!(w[0].bolt.1 > 1.0, "deux éclairs dans la même seconde");
        }
    }

    #[test]
    fn the_style_chooses_the_scenery() {
        let share = |genre, place: Place| {
            let all = play(genre, 1500);
            all.iter().filter(|s| s.to == place).count() as f32 / all.len() as f32
        };
        assert!(share("Heavy Metal", Place::Gothic) + share("Heavy Metal", Place::Dark) > 0.5);
        assert!(share("Reggae", Place::Paradise) > share("Heavy Metal", Place::Paradise));
        let storm = |genre| play(genre, 1500).last().map_or(0, |s| s.bolt.0);
        assert!(storm("Metal") > storm("Reggae"));
    }
}
