//! Réactions communes à toutes les animations : quel événement musical agit sur quel réglage.
//!
//! Chaque animation suit déjà le son à sa façon (spectre, frappes, niveaux). Cette table ajoute ce qui
//! demande de comprendre le morceau : la tension d'une montée, le drop, la pause, le souffle d'un
//! orchestre. Tout est ici, au même endroit ; `specs/rythme.md` en donne la lecture en clair.

use crate::gpu::{Key, Kind};
use m36_analyse::hits::ACCENT;
use m36_analyse::{SoundFrame, Style};

/// Ce que la musique fait, chaque valeur de 0 à 1 (`Swell` et `Slope` de −1 à 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cause {
    /// Montée : la tension grandit jusqu'au drop.
    Tension,
    /// Drop : l'énergie revient d'un coup, puis retombe en trois secondes.
    Impact,
    /// Pause, breakdown.
    Hush,
    /// Syncope, contretemps.
    Offbeat,
    Accent,
    /// Coup de basse, selon sa force.
    Low,
    /// Volume du passage par rapport au reste du morceau.
    Swell,
    /// Crescendo (positif) ou diminuendo (négatif).
    Slope,
}

/// Ce qui change à l'écran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Param {
    /// Vitesse du mouvement et du chemin parcouru.
    Speed,
    /// Amplitude des déformations : le réglage « Intensité ».
    Force,
    Glow,
    Light,
    Color,
    /// Agrandissement de toute l'image, sans à-coup.
    Zoom,
}

/// Une cause, ce qu'elle change, et de combien quand elle est à son plus fort.
const LINKS: [(Cause, Param, f32); 21] = [
    (Cause::Tension, Param::Speed, 0.45),
    (Cause::Tension, Param::Force, 0.15),
    (Cause::Tension, Param::Glow, 0.30),
    (Cause::Tension, Param::Color, 0.18),
    (Cause::Tension, Param::Zoom, 0.030),
    // Le moteur accélère déjà d'un coup sur chaque retour de basse ; ceci prolonge l'élan.
    (Cause::Impact, Param::Speed, 0.25),
    (Cause::Impact, Param::Force, 0.35),
    (Cause::Impact, Param::Glow, 0.80),
    (Cause::Impact, Param::Light, 0.10),
    (Cause::Impact, Param::Color, 0.25),
    // Le drop part de l'agrandissement où la montée l'a laissé, puis relâche.
    (Cause::Impact, Param::Zoom, 0.030),
    (Cause::Hush, Param::Speed, -0.35),
    (Cause::Hush, Param::Force, -0.30),
    (Cause::Hush, Param::Light, -0.14),
    (Cause::Hush, Param::Color, -0.25),
    (Cause::Offbeat, Param::Force, 0.12),
    (Cause::Accent, Param::Glow, 0.12),
    (Cause::Low, Param::Glow, 0.15),
    (Cause::Swell, Param::Force, 0.35),
    (Cause::Swell, Param::Light, 0.10),
    (Cause::Slope, Param::Speed, 0.30),
];

/// Part de chaque cause selon le style : une boîte à rythmes vit de ses drops, un orchestre de son
/// souffle. Dans l'ordre de `Cause`.
fn share(style: Style, cause: Cause) -> f32 {
    let row: [f32; 6] = match style {
        Style::Electronic => [1.0, 1.0, 1.0, 0.8, 0.6, 1.0],
        Style::HipHop => [0.7, 0.7, 0.8, 1.0, 0.7, 1.0],
        Style::Rock => [0.8, 0.8, 0.8, 0.7, 1.0, 0.8],
        Style::Pop => [0.8, 0.8, 0.8, 0.7, 0.7, 0.8],
        Style::Acoustic => [0.4, 0.4, 0.5, 0.4, 0.8, 0.4],
        Style::Orchestral => [0.7, 0.7, 0.6, 0.2, 0.8, 0.3],
        Style::Ambient => [0.3, 0.2, 0.4, 0.0, 0.3, 0.2],
    };
    row.get(cause as usize).copied().unwrap_or_else(|| style.swell())
}

/// Réglages communs du moment. Tout à 1, agrandissement compris : rien ne change.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Motion {
    pub speed: f32,
    pub force: f32,
    pub glow: f32,
    pub light: f32,
    pub color: f32,
    pub zoom: f32,
}

impl Default for Motion {
    fn default() -> Self {
        Self { speed: 1.0, force: 1.0, glow: 1.0, light: 1.0, color: 1.0, zoom: 1.0 }
    }
}

impl Motion {
    /// Réactions au son de l'instant.
    pub fn of(f: &SoundFrame) -> Self {
        let style = Style::ALL.get(f.style as usize).copied().unwrap_or_default();
        let value = |c: Cause| match c {
            Cause::Tension => f.feel.tension,
            Cause::Impact => f.feel.impact,
            Cause::Hush => f.feel.hush,
            Cause::Offbeat => f.feel.offbeat,
            Cause::Accent => f.hits[ACCENT],
            Cause::Low => f.low * f.low_force,
            Cause::Swell => f.feel.swell * 2.0 - 1.0,
            Cause::Slope => f.feel.slope,
        };
        let mut m = Self::default();
        for (cause, param, amount) in LINKS {
            let v = 1.0 + amount * value(cause) * share(style, cause);
            let p = match param {
                Param::Speed => &mut m.speed,
                Param::Force => &mut m.force,
                Param::Glow => &mut m.glow,
                Param::Light => &mut m.light,
                Param::Color => &mut m.color,
                Param::Zoom => &mut m.zoom,
            };
            *p *= if v.is_finite() { v.max(0.0) } else { 1.0 };
        }
        // Un drop n'éblouit pas, une pause ne laisse pas dans le noir.
        m.light = m.light.clamp(0.80, 1.15);
        m
    }

    /// Passage de l'une à l'autre pendant un fondu.
    pub fn mix(self, to: Self, t: f32) -> Self {
        let f = |a: f32, b: f32| a + (b - a) * t;
        Self {
            speed: f(self.speed, to.speed),
            force: f(self.force, to.force),
            glow: f(self.glow, to.glow),
            light: f(self.light, to.light),
            color: f(self.color, to.color),
            zoom: f(self.zoom, to.zoom),
        }
    }

    /// La même, adaptée à ce qui est dessiné. Vos images gardent leurs couleurs et ne sont pas
    /// agrandies, elles y perdraient leur netteté ; l'éventail de cartes reste immobile.
    pub fn on(self, key: Option<Key>) -> Self {
        /// Rang de l'« Éventail de cartes » dans les effets.
        const FAN: u8 = 23;
        match key {
            Some(Key { kind: Kind::Photo, part: FAN }) => Self::default(),
            Some(Key { kind: Kind::Photo, .. }) => Self {
                light: 1.0 + (self.light - 1.0) * 0.5,
                color: 1.0 + (self.color - 1.0) * 0.4,
                zoom: 1.0,
                ..self
            },
            _ => self,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(style: Style, set: impl Fn(&mut SoundFrame)) -> Motion {
        let mut f = SoundFrame { style: style as u32, ..Default::default() };
        f.feel.swell = 0.5;
        set(&mut f);
        Motion::of(&f)
    }

    #[test]
    fn events_move_the_right_settings() {
        assert_eq!(at(Style::Electronic, |_| ()), Motion::default(), "rien ne se passe, rien ne change");
        let build = at(Style::Electronic, |f| f.feel.tension = 1.0);
        let drop = at(Style::Electronic, |f| f.feel.impact = 1.0);
        let pause = at(Style::Electronic, |f| f.feel.hush = 1.0);
        assert!(build.speed > 1.3 && build.zoom == drop.zoom && drop.glow > build.glow);
        assert!(pause.speed < 0.8 && pause.light < 1.0 && pause.color < 1.0);
        // Un orchestre vit de son volume, pas une boîte à rythmes.
        let loud = |s| at(s, |f| f.feel.swell = 1.0).force;
        assert!(loud(Style::Orchestral) > 1.3 && loud(Style::Electronic) < 1.1);
    }

    #[test]
    fn pictures_stay_sharp_and_the_fan_of_cards_stays_still() {
        let m = at(Style::Rock, |f| (f.feel.tension, f.feel.impact) = (1.0, 1.0));
        let photo = |part| Some(Key { kind: Kind::Photo, part });
        assert_eq!(m.on(photo(3)).zoom, 1.0);
        assert_eq!(m.on(photo(23)), Motion::default());
        assert_eq!(crate::slideshow::STYLES[24], "Éventail de cartes");
        assert_eq!(m.on(None), m);
    }

    #[test]
    fn a_broken_measure_changes_nothing() {
        assert_eq!(at(Style::Pop, |f| f.feel.tension = f32::NAN), Motion::default());
    }
}
