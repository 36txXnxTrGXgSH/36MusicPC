//! Le voyage d'une partie : les décors que la route traverse, l'heure et le temps qu'il y fait. Tout est
//! fixé au départ : on avance dedans, rien ne se recharge.

use super::route::Route;
use m36_analyse::TrackMap;
use m36_jeux::Dice;
use m36_jeux::glide::Place;
use std::f32::consts::TAU;

/// Longueur du passage d'un sol à l'autre, en mètres.
pub const FADE: f32 = 170.0;
/// Route entre deux passages, en mètres : on n'en voit jamais deux à la fois.
const APART: f32 = 1100.0;
/// Durée d'un décor, en secondes : au moins, puis au plus.
const STAY: [f32; 2] = [28.0, 62.0];
/// Durée d'un jour et de sa nuit, en secondes.
const DAY: f32 = 210.0;

pub struct Trip {
    /// Où commence chaque décor, en mètres.
    legs: Vec<(f32, Place)>,
    seed: u64,
}

/// Ce qu'on voit d'un endroit de la route.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Here {
    pub from: Place,
    pub to: Place,
    /// Où l'on passe de l'un à l'autre, en mètres.
    pub border: f32,
    /// Part du ciel suivant déjà là.
    pub share: f32,
    /// Hauteur du soleil, de −1 à 1.
    pub high: f32,
    pub cloud: f32,
    pub rain: f32,
}

pub fn ease(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

impl Here {
    /// Part du sol suivant, à une distance donnée.
    pub fn ground(&self, run: f32) -> f32 {
        ease(self.border - FADE / 2.0, self.border + FADE / 2.0, run)
    }

    pub fn place(&self, run: f32) -> Place {
        if run < self.border { self.from } else { self.to }
    }

    pub fn night(&self) -> f32 {
        1.0 - ease(-0.16, 0.24, self.high)
    }

    pub fn dusk(&self) -> f32 {
        (-(self.high - 0.05).powi(2) * 9.0).exp() * (1.0 - 0.7 * self.cloud)
    }
}

impl Trip {
    /// Un seul décor, choisi par le joueur : l'heure et le temps y changent quand même.
    pub fn fixed(place: Place, seed: u64) -> Self {
        Self { legs: vec![(f32::MIN, place)], seed }
    }

    /// Selon la musique : un nouveau décor à chaque grande section.
    pub fn new(place: Place, map: &TrackMap, route: &Route) -> Self {
        let mut trip = Self::fixed(place.settle(map), map.seed);
        if place != Place::Auto {
            return trip;
        }
        let end = map.duration_ms as f32 / 1000.0;
        let starts: Vec<f32> = map.sections.iter().map(|s| s.start_ms as f32 / 1000.0).collect();
        let (mut last, mut from) = (0.0, route.pose(0.0).run);
        let mut seen = vec![trip.legs[0].1];
        loop {
            // La section qui vient, ou à défaut le milieu d'une longue plage.
            let next = starts.iter().copied().find(|s| *s >= last + STAY[0]).unwrap_or(f32::MAX);
            let mut secs = next.min(last + STAY[1]);
            while route.pose(f64::from(secs) * 1000.0).run < from + APART && secs < end {
                secs += 1.0;
            }
            if secs > end - 12.0 {
                return trip;
            }
            let at = map.at(f64::from(secs) + 2.0);
            let choice = Place::fits(map, at.level);
            let fresh = |p: &&Place| !seen.contains(p);
            let all = choice.iter().chain(&Place::ALL[1..]);
            let place = all.clone().find(fresh).or_else(|| all.clone().find(|p| Some(*p) != seen.last()));
            let Some(place) = place.copied() else { return trip };
            if seen.len() >= 8 {
                seen.drain(..5);
            }
            seen.push(place);
            from = route.pose(f64::from(secs) * 1000.0).run;
            trip.legs.push((from, place));
            last = secs;
        }
    }

    /// Couverture du ciel dans une tranche de temps.
    fn cover(&self, i: i64) -> f32 {
        let mut d = Dice(self.seed ^ (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x51);
        d.unit();
        d.unit()
    }

    pub fn here(&self, run: f32, ms: f64) -> Here {
        let secs = (ms / 1000.0) as f32;
        let next = self.legs.iter().skip(1).position(|l| run < l.0 + FADE);
        let i = next.unwrap_or(self.legs.len() - 1);
        let from = self.legs[i].1;
        let (border, to) = self.legs.get(i + 1).copied().unwrap_or((f32::MAX, from));
        // Le départ se fait le matin ou l'après-midi.
        let hour = 0.32 + (self.seed % 7) as f32 * 0.05 + secs / DAY;
        let slot = secs / 34.0;
        let (a, b) = (self.cover(slot.floor() as i64), self.cover(slot.floor() as i64 + 1));
        let cloud = a + (b - a) * ease(0.5, 1.0, slot - slot.floor());
        Here {
            from,
            to,
            border,
            share: if to == from { 0.0 } else { ease(border - 260.0, border + FADE * 0.6, run) },
            high: -(hour * TAU).cos(),
            cloud: ease(0.35, 0.95, cloud),
            rain: ease(0.66, 0.92, cloud),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::route::tests::song;
    use super::*;

    #[test]
    fn the_journey_goes_through_many_places_without_a_jump() {
        let map = song();
        let route = Route::new(&map, 1.0, false);
        let trip = Trip::new(Place::Auto, &map, &route);
        assert!(trip.legs.len() >= 3, "{:?}", trip.legs);
        assert!(trip.legs.windows(2).skip(1).all(|p| p[1].0 - p[0].0 >= APART * 0.99));
        assert!(trip.legs.windows(2).all(|p| p[0].1 != p[1].1));
        // Dix mètres sous les roues : sol, ciel, heure et nuages avancent par petits pas.
        let state = |ms: f64| {
            let run = route.pose(ms).run;
            let h = trip.here(run, ms);
            (h, h.ground(run))
        };
        let mut last = state(0.0);
        for i in 1..(f64::from(map.duration_ms) / 50.0) as i32 {
            let now = state(f64::from(i) * 50.0);
            let (a, b) = (last.0, now.0);
            assert!((a.high - b.high).abs() < 0.01 && (a.cloud - b.cloud).abs() < 0.04);
            if a.border == b.border {
                assert!((a.share - b.share).abs() < 0.06 && (last.1 - now.1).abs() < 0.06);
            } else {
                // Le suivant a pris toute la place avant de devenir le décor courant.
                assert_eq!((a.to, b.share), (b.from, 0.0));
                assert!(a.share > 0.999 && last.1 > 0.999, "{} {}", a.share, last.1);
            }
            last = now;
        }
    }

    #[test]
    fn a_chosen_place_stays() {
        let map = song();
        let route = Route::new(&map, 1.0, false);
        let trip = Trip::new(Place::Ocean, &map, &route);
        let h = trip.here(route.pose(90_000.0).run, 90_000.0);
        assert_eq!((h.from, h.to, h.share), (Place::Ocean, Place::Ocean, 0.0));
        assert_eq!(h.ground(5000.0), 0.0);
    }
}
