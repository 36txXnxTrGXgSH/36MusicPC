//! Calage : écart entre un métronome et les appuis du joueur.

/// Appuis à écarter au début : le joueur cherche le rythme.
const WARMUP: usize = 2;
pub const ENOUGH: usize = 8;

#[derive(Debug, Clone, Default)]
pub struct Taps(Vec<f64>);

impl Taps {
    /// Ajoute un appui, `since` millisecondes après le dernier battement d'un métronome de `period`.
    pub fn add(&mut self, since: f64, period: f64) {
        // Un appui juste avant le battement suivant est en avance, pas très en retard.
        let gap = if since > period * 0.7 { since - period } else { since };
        self.0.push(gap);
    }

    pub fn count(&self) -> usize {
        self.0.len()
    }

    /// Valeur médiane et écart typique autour d'elle, une fois assez d'appuis reçus.
    pub fn result(&self) -> Option<(f64, f64)> {
        let mut v = self.0.get(WARMUP..).filter(|v| v.len() + WARMUP >= ENOUGH)?.to_vec();
        let middle = |v: &mut Vec<f64>| {
            v.sort_by(f64::total_cmp);
            (v[(v.len() - 1) / 2] + v[v.len() / 2]) / 2.0
        };
        let m = middle(&mut v);
        let mut away: Vec<f64> = v.iter().map(|x| (x - m).abs()).collect();
        Some((m, middle(&mut away)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_median_ignores_the_start_and_stray_taps() {
        let mut t = Taps::default();
        for since in [300.0, 5.0, 82.0, 78.0, 80.0] {
            t.add(since, 500.0);
        }
        assert_eq!((t.result(), t.count()), (None, 5));
        for since in [490.0, 81.0, 79.0] {
            t.add(since, 500.0);
        }
        let (m, spread) = t.result().unwrap();
        assert!((m - 79.5).abs() < 0.01 && spread < 3.0, "{m} {spread}");
        // En avance sur le battement.
        let mut t = Taps::default();
        (0..10).for_each(|_| t.add(480.0, 500.0));
        assert_eq!(t.result(), Some((-20.0, 0.0)));
    }
}
