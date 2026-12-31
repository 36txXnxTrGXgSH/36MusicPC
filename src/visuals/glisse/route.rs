//! La route de « Glisse », née du morceau : calme, elle monte et ralentit ; intense, elle plonge.

use glam::{Quat, Vec3, vec3};
use m36_analyse::TrackMap;
use m36_analyse::map::WAVE_RATE;

/// Écart entre deux points de la route, en millisecondes.
pub const STEP: f64 = 50.0;
/// Route avant le début du morceau et après sa fin.
const BEFORE: f64 = 6000.0;
const AFTER: f64 = 12_000.0;
/// Hauteur minimale de la route au-dessus du sol, en mètres.
const CLEAR: f32 = 9.0;
/// Rayon du virage le plus serré, en mètres.
const WIDEST: f32 = 235.0;

#[derive(Debug, Clone, Copy, Default)]
struct Node {
    at: Vec3,
    bank: f32,
    heat: f32,
    /// Distance depuis le début, en mètres.
    run: f32,
    /// Temps écoulés, avec leur fraction ; les mesures tombent sur les multiples de quatre.
    beat: f32,
    ground: f32,
}

/// Un endroit de la route : place, directions, et ce que la musique y fait.
#[derive(Debug, Clone, Copy)]
pub struct Pose {
    pub at: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub ahead: Vec3,
    /// Intensité, de 0 (calme) à 1.
    pub heat: f32,
    pub run: f32,
    pub beat: f32,
    pub ground: f32,
}

pub struct Route {
    nodes: Vec<Node>,
    pub seed: u64,
    /// Débuts des sections, en millisecondes : une porte s'y dresse.
    pub gates: Vec<f64>,
}

/// Moyenne glissante sur `reach` voisins de chaque côté.
fn smooth(v: &[f32], reach: usize) -> Vec<f32> {
    let mut sum = 0.0f64;
    let sums: Vec<f64> = std::iter::once(0.0)
        .chain(v.iter().map(|x| {
            sum += f64::from(*x);
            sum
        }))
        .collect();
    (0..v.len())
        .map(|i| {
            let (a, b) = (i.saturating_sub(reach), (i + reach + 1).min(v.len()));
            ((sums[b] - sums[a]) / (b - a) as f64) as f32
        })
        .collect()
}

impl Route {
    /// `speed` : vitesse choisie par le joueur, autour de 1. `steep` : même calme, le morceau file.
    pub fn new(map: &TrackMap, speed: f32, steep: bool) -> Self {
        // Le tempo donne l'allure de base ; l'intensité accélère ou ralentit ensuite.
        let drive = if map.on_beat() { (map.bpm / 120.0).powf(0.7).clamp(0.65, 1.45) } else { 1.0 };
        let drive = if steep { drive.max(1.1) } else { drive };
        let count = ((f64::from(map.duration_ms) + BEFORE + AFTER) / STEP) as usize + 2;
        let ms = |i: usize| i as f64 * STEP - BEFORE;
        let raw: Vec<f32> = (0..count)
            .map(|i| {
                let t = (ms(i) / 1000.0).clamp(0.0, f64::from(map.duration_ms) / 1000.0);
                let w = map.wave.get((t * f64::from(WAVE_RATE)) as usize).copied().unwrap_or([0; 3]);
                let loud = (f32::from(w[0]) * 0.5 + f32::from(w[1]) * 0.35 + f32::from(w[2]) * 0.15) / 255.0;
                // Avant le début et après la fin, la route prolonge ce qu'elle touche.
                map.at(t).level * 0.55 + loud * 0.6
            })
            .collect();
        // Chaque morceau utilise toute l'échelle, du plus calme au plus intense.
        let slow = smooth(&smooth(&raw, 16), 10);
        let mut sorted = slow.clone();
        sorted.sort_unstable_by(f32::total_cmp);
        let rank = |k: f32| sorted[((sorted.len() - 1) as f32 * k) as usize];
        let (low, high) = (rank(0.06), rank(0.96));
        let span = (high - low).max(0.12);
        let least = if steep { 0.6 } else { 0.0 };
        let heat: Vec<f32> =
            slow.iter().map(|v| least + ((v - low) / span).clamp(0.0, 1.0) * (1.0 - least)).collect();
        let mean = if steep { 0.35 } else { heat.iter().sum::<f32>() / heat.len() as f32 };
        let bumps = smooth(&raw, 3);
        let phase = |k: u32| (map.seed.rotate_left(k * 9) % 1000) as f32 / 1000.0 * std::f32::consts::TAU;

        let mut nodes = Vec::with_capacity(count);
        let (mut at, mut yaw, mut run) = (Vec3::ZERO, 0.0f32, 0.0f32);
        let dt = STEP as f32 / 1000.0;
        for i in 0..count {
            let (t, h) = (ms(i) as f32 / 1000.0, heat[i]);
            let pace = (22.0 + 42.0 * h.powf(1.2)) * drive * speed.clamp(0.5, 2.0);
            let turn = (0.13 * (t * 0.57 + phase(0)).sin()
                + 0.12 * (t * 0.93 + phase(1)).sin()
                + 0.06 * (t * 1.9 + phase(2)).sin())
                * (0.75 + 0.3 * h);
            // Jamais de virage serré : le décor, posé de chaque côté, se replierait sur lui-même.
            let most = pace / WIDEST;
            let turn = most * (turn / most).tanh();
            let pitch = (mean - h) * 0.42 + 0.03 * (t * 0.7 + phase(3)).sin();
            let bump = (bumps[i] - slow[i]) * 5.0;
            let m = map.at(f64::from(t));
            let beat = if t < 0.0 {
                t * 2.0
            } else {
                (m.beat + 4 - usize::from(map.downbeat % 4)) as f32 + m.beat_phase
            };
            nodes.push(Node {
                at: at + vec3(0.0, bump, 0.0),
                bank: -turn * 1.1,
                heat: h,
                run,
                beat,
                ground: 0.0,
            });
            yaw += turn * dt;
            let step = pace * dt;
            at += vec3(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos()) * step;
            run += step;
        }
        // Le sol suit la route de loin, sans jamais la toucher.
        let reach = 90;
        let floor: Vec<f32> = (0..count)
            .map(|i| {
                let near = &nodes[i.saturating_sub(reach)..(i + reach).min(count)];
                near.iter().map(|n| n.at.y).fold(f32::MAX, f32::min) - CLEAR
            })
            .collect();
        for (n, g) in nodes.iter_mut().zip(smooth(&floor, reach / 2)) {
            n.ground = g;
        }
        let gates = map.sections.iter().skip(1).map(|s| f64::from(s.start_ms)).collect();
        Self { nodes, seed: map.seed, gates }
    }

    fn node(&self, ms: f64) -> Node {
        let k = ((ms + BEFORE) / STEP).clamp(0.0, (self.nodes.len() - 2) as f64);
        let (i, f) = (k as usize, k.fract() as f32);
        let (a, b) = (self.nodes[i], self.nodes[i + 1]);
        let mix = |x: f32, y: f32| x + (y - x) * f;
        Node {
            at: a.at.lerp(b.at, f),
            bank: mix(a.bank, b.bank),
            heat: mix(a.heat, b.heat),
            run: mix(a.run, b.run),
            // La mesure repart à chaque saut : pas de retour en arrière entre deux points.
            beat: if b.beat >= a.beat { mix(a.beat, b.beat) } else { b.beat },
            ground: mix(a.ground, b.ground),
        }
    }

    pub fn pose(&self, ms: f64) -> Pose {
        let n = self.node(ms);
        let ahead = (self.node(ms + STEP).at - self.node(ms - STEP).at).normalize_or(Vec3::Z);
        let flat = Vec3::Y.cross(ahead).normalize_or(Vec3::X);
        let right = Quat::from_axis_angle(ahead, n.bank) * flat;
        Pose {
            at: n.at,
            right,
            up: ahead.cross(right),
            ahead,
            heat: n.heat,
            run: n.run,
            beat: n.beat,
            ground: n.ground,
        }
    }

    /// Instant où la route atteint cette distance.
    pub fn when(&self, run: f32) -> f64 {
        let i = self.nodes.partition_point(|n| n.run <= run).clamp(1, self.nodes.len() - 1);
        let (a, b) = (self.nodes[i - 1], self.nodes[i]);
        let f = ((run - a.run) / (b.run - a.run).max(0.001)).clamp(0.0, 1.0);
        (i as f64 - 1.0 + f64::from(f)) * STEP - BEFORE
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use m36_analyse::Mood;
    use m36_analyse::map::{Onset, Section, VERSION};

    /// Deux minutes : calme, montée, refrain, calme.
    pub fn song() -> TrackMap {
        let part = |start_ms, mood, level| Section { start_ms, mood, group: 0, level, trust: 230 };
        let loud = |i: usize| match i as f32 / WAVE_RATE / 30.0 {
            x if x < 1.0 => 50,
            x if x < 2.0 => 120,
            x if x < 3.0 => 230,
            _ => 60,
        };
        TrackMap {
            version: VERSION,
            duration_ms: 120_000,
            bpm: 120.0,
            steady: 1.0,
            beats_ms: (0..240).map(|i| i * 500).collect(),
            downbeat: 1,
            onsets: (0..460)
                .map(|i| Onset {
                    ms: 1000 + i * 250,
                    band: (i % 2) as u8,
                    force: 120 + (i * 37 % 90) as u8,
                    height: (i * 53 % 200) as u8,
                    dry: true,
                })
                .collect(),
            key: -1,
            key_strength: 0.0,
            sections: vec![
                part(0, Mood::Calm, 60),
                part(30_000, Mood::Rise, 140),
                part(60_000, Mood::Full, 240),
                part(90_000, Mood::Calm, 70),
            ],
            wave: (0..(120.0 * WAVE_RATE) as usize).map(|i| [loud(i); 3]).collect(),
            seed: 7,
            ..Default::default()
        }
    }

    #[test]
    fn the_road_follows_the_music() {
        let r = Route::new(&song(), 1.0, false);
        let slope = |ms: f64| r.pose(ms).ahead.y;
        assert!(slope(15_000.0) > 0.02, "un passage calme monte : {}", slope(15_000.0));
        assert!(slope(75_000.0) < -0.05, "un refrain plonge : {}", slope(75_000.0));
        let pace = |ms: f64| r.pose(ms + 500.0).run - r.pose(ms - 500.0).run;
        assert!(pace(75_000.0) > pace(15_000.0) * 1.6, "{} {}", pace(75_000.0), pace(15_000.0));
    }

    #[test]
    fn the_tempo_sets_the_pace_and_a_steep_road_never_rests() {
        let pace = |bpm: f32, steep| {
            let mut m = song();
            m.bpm = bpm;
            let r = Route::new(&m, 1.0, steep);
            (r.pose(20_000.0).run - r.pose(10_000.0).run) / 10.0
        };
        assert!(pace(160.0, false) > pace(120.0, false) * 1.15);
        assert!(pace(80.0, false) < pace(120.0, false) * 0.8);
        assert!(pace(80.0, true) > pace(80.0, false) * 2.0);
        assert!(Route::new(&song(), 1.0, true).pose(15_000.0).ahead.y < 0.0, "elle descend toujours");
    }

    #[test]
    fn the_road_is_smooth_and_above_the_ground() {
        let r = Route::new(&song(), 1.0, false);
        let mut last = r.pose(-3000.0);
        for i in 0..12_500 {
            let p = r.pose(-3000.0 + f64::from(i) * 10.0);
            // En dix millisecondes, la route avance d'un pas régulier et tourne à peine.
            assert!(p.at.distance(last.at) < 1.0 && p.ahead.dot(last.ahead) > 0.999, "à {i}");
            assert!((p.right.dot(p.up)).abs() < 0.001 && (p.up.length() - 1.0).abs() < 0.001);
            assert!(p.at.y - p.ground > 3.0, "à {i} : {} pour un sol à {}", p.at.y, p.ground);
            last = p;
        }
    }

    #[test]
    fn distance_and_time_agree() {
        let r = Route::new(&song(), 1.0, false);
        for ms in [-2000.0, 0.0, 31_234.0, 88_000.0] {
            assert!((r.when(r.pose(ms).run) - ms).abs() < 2.0);
        }
        // Les mesures tombent sur les multiples de quatre : premier temps fort au deuxième temps.
        assert!((r.pose(500.0).beat - 4.0).abs() < 0.2, "{}", r.pose(500.0).beat);
    }
}
