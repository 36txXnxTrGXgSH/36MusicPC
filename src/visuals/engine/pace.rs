//! Qualité automatique : baisse vite quand la carte graphique ne suit plus ou travaille au-delà de
//! la part accordée, remonte lentement.
//!
//! Rien ne dit pourquoi une image tarde : un jeu, une IA locale ou une scène trop lourde. Dans tous
//! les cas, la bonne réponse est de demander moins.

use std::collections::HashMap;

/// Ce qu'un palier autorise.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tier {
    pub name: &'static str,
    /// Points calculés au plus. Une fenêtre plus grande est agrandie depuis cette taille.
    pub pixels: f32,
    /// Part des particules et des objets.
    pub amount: f32,
    /// Halo et flou.
    pub effects: bool,
    /// Trente images par seconde au plus.
    pub slow: bool,
}

pub const TIERS: [Tier; 6] = [
    Tier { name: "Maximale", pixels: f32::MAX, amount: 1.0, effects: true, slow: false },
    Tier { name: "Haute", pixels: 2.1e6, amount: 0.8, effects: true, slow: false },
    Tier { name: "Moyenne", pixels: 1.2e6, amount: 0.6, effects: true, slow: false },
    Tier { name: "Légère", pixels: 1.2e6, amount: 0.5, effects: true, slow: true },
    Tier { name: "Économe", pixels: 0.6e6, amount: 0.4, effects: false, slow: true },
    Tier { name: "Minimale", pixels: 0.3e6, amount: 0.3, effects: false, slow: true },
];
/// Paliers des choix « Moyenne » et « Minimale ».
pub const MEDIUM: usize = 2;
pub const LOW: usize = 5;

impl Tier {
    /// Finesse de calcul pour une image de cette taille à l'écran.
    pub fn scale(&self, size: [f32; 2]) -> f32 {
        (self.pixels / (size[0] * size[1]).max(1.0)).sqrt().min(1.0)
    }

    /// Travail demandé par rapport au palier maximal.
    fn work(&self, area: f32) -> f32 {
        // La pose à l'écran et l'interface coûtent autant à tous les paliers.
        (0.12 + 0.88 * self.pixels.min(area) / area.max(1.0)) * if self.slow { 0.5 } else { 1.0 }
    }
}

/// Durée de surcharge avant de baisser, en secondes.
const PATIENCE: f32 = 0.8;
/// Dépassement toléré de la part accordée, en secondes.
const HEAVY: f32 = 0.9;
const FIRST_WAIT: f32 = 15.0;
const LONGEST_WAIT: f32 = 240.0;

#[derive(Debug, Clone)]
pub struct Pace {
    tier: usize,
    average: f32,
    late: f32,
    calm: f32,
    /// Temps calme exigé avant de remonter ; il double après chaque remontée manquée.
    wait: f32,
    since_rise: f32,
    /// Part de la carte graphique : mesurée, lissée, et depuis quand elle dépasse la limite.
    load: Option<f32>,
    heavy: f32,
    /// Palier qui convenait à chaque animation : il est repris sans nouvel essai.
    known: HashMap<String, usize>,
    name: String,
    /// Dernières durées d'image, pour l'affichage de contrôle.
    recent: [f32; 120],
    at: usize,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            tier: 0,
            average: 1.0 / 60.0,
            late: 0.0,
            calm: 0.0,
            wait: FIRST_WAIT,
            since_rise: f32::MAX,
            load: None,
            heavy: 0.0,
            known: HashMap::new(),
            name: String::new(),
            recent: [0.0; 120],
            at: 0,
        }
    }
}

impl Pace {
    pub fn tier(&self) -> usize {
        self.tier
    }

    /// Repart d'un palier choisi à la main.
    pub fn set(&mut self, tier: usize) {
        self.tier = tier.min(TIERS.len() - 1);
        (self.late, self.calm, self.wait) = (0.0, 0.0, FIRST_WAIT);
        (self.load, self.heavy) = (None, 0.0);
    }

    /// Une autre animation s'affiche : le palier qui lui convenait revient aussitôt. Sinon, une
    /// grande fenêtre commence plus bas : plein écran, la première seconde coûterait trop cher.
    pub fn enter(&mut self, name: &str, area: f32, limit: f32) {
        if self.name == name {
            return;
        }
        if !self.name.is_empty() {
            self.known.insert(std::mem::take(&mut self.name), self.tier);
        }
        self.name = name.into();
        let first = match limit {
            _ if area <= TIERS[1].pixels => 0,
            l if l <= 0.1 => 3,
            l if l <= 0.2 => 2,
            _ => 1,
        };
        let known = self.known.get(name).copied();
        self.set(known.unwrap_or(first));
        if known.is_none() {
            // Ce départ n'est qu'une supposition : une animation légère remonte vite.
            self.wait = 4.0;
        }
    }

    /// Part de la carte graphique prise par la dernière image mesurée, de 0 à 1 ; `limit` : la part
    /// accordée ; `area` : points à l'écran.
    pub fn weigh(&mut self, load: f32, limit: f32, area: f32, secs: f32) {
        let old = self.load.unwrap_or(load);
        let load = old + (load - old) * (secs * 2.0).min(1.0);
        self.load = Some(load);
        self.heavy = if load > limit { self.heavy + secs } else { 0.0 };
        // En grand, afficher l'image coûte plus que la calculer : la réduire encore se verrait
        // sans presque rien économiser.
        let floor = if area > TIERS[1].pixels { 3 } else { 4 };
        if self.heavy > HEAVY && self.tier < floor {
            // Plusieurs crans d'un coup si le dépassement est grand : l'image ne change qu'une fois.
            let now = TIERS[self.tier].work(area);
            let fits = |t: &usize| load * TIERS[*t].work(area) / now <= limit * 0.95;
            let next = (self.tier + 1..floor).find(fits).unwrap_or(floor);
            tracing::debug!("palier {} : {:.1} % de la carte", TIERS[next].name, load * 100.0);
            self.drop_to(next);
            (self.heavy, self.load) = (0.0, None);
        }
    }

    /// Vrai si le palier au-dessus tiendrait dans la part accordée.
    fn room(&self, limit: f32, area: f32) -> bool {
        let Some(load) = self.load.filter(|_| self.tier > 0) else { return self.tier > 0 };
        load * TIERS[self.tier - 1].work(area) / TIERS[self.tier].work(area) < limit * 0.8
    }

    fn drop_to(&mut self, tier: usize) {
        if self.since_rise < 8.0 {
            self.wait = (self.wait * 2.0).min(LONGEST_WAIT);
        }
        (self.tier, self.late, self.calm) = (tier, 0.0, 0.0);
        // Le nouveau palier part sans le passé du précédent.
        self.average = if TIERS[tier].slow { 1.0 / 32.0 } else { 1.0 / 60.0 };
    }

    /// À chaque image animée. `dt` : durée réelle depuis la précédente ; `slow` : la cadence est
    /// volontairement limitée à trente images par seconde ; `auto` : part accordée et points à
    /// l'écran, si le palier peut changer.
    pub fn step(&mut self, dt: f32, slow: bool, auto: Option<(f32, f32)>) {
        self.recent[self.at] = dt;
        self.at = (self.at + 1) % self.recent.len();
        // Une longue pause est un changement de fenêtre, pas une surcharge.
        if dt > 0.4 {
            return;
        }
        self.average += (dt - self.average) * 0.1;
        self.since_rise += dt;
        let Some((share, area)) = auto else { return };
        let slow = slow || TIERS[self.tier].slow;
        let limit = if slow { 1.0 / 24.0 } else { 1.0 / 48.0 };
        if self.average > limit {
            self.calm = 0.0;
            self.late += dt;
            if self.late > PATIENCE && self.tier + 1 < TIERS.len() {
                self.drop_to(self.tier + 1);
            }
        } else {
            self.late = (self.late - dt).max(0.0);
            self.calm += dt;
            if self.calm > self.wait && self.room(share, area) {
                self.tier -= 1;
                (self.calm, self.since_rise, self.load) = (0.0, 0.0, None);
            }
        }
    }

    /// Images par seconde : moyenne et pire cas des deux dernières secondes.
    pub fn rates(&self) -> (f32, f32) {
        let seen = || self.recent.iter().filter(|d| **d > 0.0);
        let n = seen().count();
        if n == 0 {
            return (0.0, 0.0);
        }
        let mean = seen().sum::<f32>() / n as f32;
        (1.0 / mean, 1.0 / seen().copied().fold(0f32, f32::max))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cinq pour cent de la carte, en 1080p.
    const AUTO: Option<(f32, f32)> = Some((0.05, 2.0e6));

    fn run(p: &mut Pace, dt: f32, secs: f32) {
        (0..(secs / dt) as usize).for_each(|_| p.step(dt, false, AUTO));
    }

    #[test]
    fn drops_fast_and_climbs_slowly() {
        let mut p = Pace::default();
        run(&mut p, 1.0 / 60.0, 30.0);
        assert_eq!(p.tier(), 0);
        run(&mut p, 1.0 / 30.0, 1.6);
        assert_eq!(p.tier(), 1, "une seconde et demie de retard suffit");
        run(&mut p, 1.0 / 12.0, 12.0);
        assert_eq!(p.tier(), TIERS.len() - 1);
        run(&mut p, 1.0 / 33.0, 10.0);
        assert_eq!(p.tier(), TIERS.len() - 1, "pas de remontée hâtive");
        run(&mut p, 1.0 / 60.0, 90.0);
        assert_eq!(p.tier(), 0);
    }

    #[test]
    fn a_failed_climb_waits_longer() {
        let mut p = Pace::default();
        let mut climbs = 0;
        let mut old = 0;
        // Une carte chargée dix minutes : le palier 1 tient, pas le 0.
        for _ in 0..(600 * 60) {
            p.step(if p.tier() == 0 { 1.0 / 35.0 } else { 1.0 / 60.0 }, false, AUTO);
            climbs += usize::from(p.tier() < old);
            old = p.tier();
        }
        assert!(climbs <= 6, "{climbs} remontées : l'image changerait sans cesse");
    }

    #[test]
    fn pauses_and_manual_choice_are_respected() {
        let mut p = Pace::default();
        (0..50).for_each(|_| p.step(0.9, false, AUTO));
        assert_eq!(p.tier(), 0);
        p.set(2);
        (0..600).for_each(|_| p.step(1.0 / 10.0, false, None));
        assert_eq!(p.tier(), 2);
        let (mean, worst) = p.rates();
        assert!((mean - 10.0).abs() < 0.1 && (worst - 10.0).abs() < 0.1);
        // Trente images par seconde voulues ne sont pas une surcharge.
        p.set(0);
        (0..600).for_each(|_| p.step(1.0 / 30.0, true, AUTO));
        assert_eq!(p.tier(), 0);
    }

    /// Une carte simulée : la charge suit le travail demandé. `full` : sa part au palier maximal.
    fn simulate(p: &mut Pace, full: f32, area: f32, secs: f32) -> Vec<(f32, f32)> {
        let mut seen = Vec::new();
        for _ in 0..(secs * 60.0) as usize {
            let t = TIERS[p.tier()];
            let load = full * t.work(area);
            p.weigh(load, 0.05, area, 1.0 / 60.0);
            p.step(if t.slow { 1.0 / 30.0 } else { 1.0 / 60.0 }, false, Some((0.05, area)));
            seen.push((load, p.tier() as f32));
        }
        seen
    }

    #[test]
    fn the_load_stays_under_its_share() {
        let wide = 3440.0 * 1440.0;
        for full in [0.02, 0.08, 0.2, 0.4] {
            let mut p = Pace::default();
            p.enter("essai", wide, 0.05);
            let seen = simulate(&mut p, full, wide, 240.0);
            let late = &seen[600..];
            let mean = late.iter().map(|s| s.0).sum::<f32>() / late.len() as f32;
            let changes = late.windows(2).filter(|w| w[0].1 != w[1].1).count();
            // Au plancher, l'image reste nette même si la part est dépassée.
            assert!(mean < 0.053 || p.tier() == 3, "{full} : {mean}");
            assert!(changes <= 2, "{full} : {changes} changements, l'image sauterait");
        }
        // Une animation légère garde toute sa finesse, une fenêtre moyenne aussi.
        let mut p = Pace::default();
        p.enter("essai", 1.0e6, 0.05);
        simulate(&mut p, 0.03, 1.0e6, 60.0);
        assert_eq!((p.tier(), TIERS[1].scale([1280.0, 720.0])), (0, 1.0));
        assert!(TIERS[1].scale([3440.0, 1440.0]) < 0.7);
    }

    #[test]
    fn each_animation_finds_its_own_tier_again() {
        let wide = 3440.0 * 1440.0;
        let mut p = Pace::default();
        p.enter("lourde", wide, 0.05);
        simulate(&mut p, 0.4, wide, 20.0);
        let heavy = p.tier();
        p.enter("légère", wide, 0.05);
        assert!(heavy == 3 && p.tier() == 3, "{heavy}");
        simulate(&mut p, 0.02, wide, 20.0);
        assert!(p.tier() < 2, "une animation légère remonte : {}", p.tier());
        p.enter("sans limite", wide, 1.0);
        assert_eq!(p.tier(), 1);
        p.enter("lourde", wide, 0.05);
        assert_eq!(p.tier(), heavy);
    }
}
