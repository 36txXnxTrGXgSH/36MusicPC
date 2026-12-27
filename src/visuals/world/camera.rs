//! Caméra des mondes 3D : jamais immobile, calée sur les mesures, elle change de cadrage toutes les
//! huit mesures ou avec la section.

use crate::gpu::Kind;
use glam::camera::rh::{proj, view};
use glam::{Mat4, Vec3, vec3};

/// Un cadrage à un instant donné.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shot {
    pub eye: Vec3,
    pub aim: Vec3,
    /// Champ de vision vertical, en radians.
    pub fov: f32,
    pub roll: f32,
}

/// Cadrages disponibles pour chaque monde.
const SHOTS: usize = 3;
/// Une mesure pour passer d'un cadrage au suivant ; en secondes, à défaut de tempo.
const MOVE: f32 = 2.6;
/// Durée d'un cadrage quand les mesures sont inconnues.
const LONGEST: f32 = 20.0;
const SHORTEST: f32 = 6.0;

pub const NEAR: f32 = 0.1;
pub const FAR: f32 = 400.0;

impl Shot {
    fn mix(self, b: Self, t: f32) -> Self {
        let f = |a: f32, b: f32| a + (b - a) * t;
        Self {
            eye: self.eye.lerp(b.eye, t),
            aim: self.aim.lerp(b.aim, t),
            fov: f(self.fov, b.fov),
            roll: f(self.roll, b.roll),
        }
    }

    pub fn ahead(&self) -> Vec3 {
        (self.aim - self.eye).normalize_or(Vec3::NEG_Z)
    }

    /// Droite et haut de l'image, à la taille de ce qu'elle couvre à un mètre.
    pub fn sides(&self, ratio: f32) -> (Vec3, Vec3) {
        let ahead = self.ahead();
        let flat = ahead.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = flat.cross(ahead);
        let (s, c) = self.roll.sin_cos();
        let tan = (self.fov * 0.5).tan();
        ((flat * c + up * s) * tan * ratio, (up * c - flat * s) * tan)
    }

    pub fn matrix(&self, ratio: f32) -> Mat4 {
        let (_, up) = self.sides(ratio);
        proj::directx::perspective(self.fov, ratio, NEAR, FAR) * view::look_at_mat4(self.eye, self.aim, up)
    }
}

/// Mouvement doux et sans répétition visible.
fn drift(t: f32, k: f32) -> f32 {
    ((t * 0.31 + k).sin() + (t * 0.173 + k * 2.3).sin() * 0.6 + (t * 0.097 + k * 4.1).sin() * 0.4) * 0.5
}

/// Cadrage `n` d'un monde ; `t` avance avec la musique.
fn shot(kind: Kind, variant: usize, n: usize, t: f32) -> Shot {
    let around = |a: f32, r: f32, y: f32| vec3(a.sin() * r, y, a.cos() * r);
    let (eye, aim, fov): (Vec3, Vec3, f32) = match (kind, variant, n) {
        (Kind::Land, 2, 0) => {
            (vec3(drift(t, 0.0) * 0.9, 4.2, 0.0), vec3(drift(t, 1.0) * 5.0, 3.4, -30.0), 66.0)
        }
        (Kind::Land, 2, 1) => {
            (vec3(drift(t, 2.0) * 0.8, 1.3, 0.0), vec3(drift(t, 3.0) * 3.0, 4.6, -24.0), 78.0)
        }
        (Kind::Land, 2, _) => {
            (vec3(drift(t, 4.0) * 6.0, 19.0, 0.0), vec3(drift(t, 5.0) * 8.0, 0.0, -34.0), 58.0)
        }
        (Kind::Land, v, 0) => {
            let y = if v == 1 { 4.0 } else { 6.0 };
            (
                vec3(drift(t, 0.0) * 1.6, y + drift(t, 6.0) * 0.6, 0.0),
                vec3(drift(t, 1.0) * 9.0, y - 1.2, -34.0),
                58.0,
            )
        }
        (Kind::Land, v, 1) => {
            let y = if v == 1 { 2.3 } else { 3.4 };
            (vec3(drift(t, 2.0) * 1.2, y, 0.0), vec3(drift(t, 3.0) * 7.0, y + 1.6, -26.0), 74.0)
        }
        (Kind::Land, _, _) => {
            (vec3(drift(t, 4.0) * 5.0, 15.5, 0.0), vec3(drift(t, 5.0) * 12.0, 1.5, -44.0), 52.0)
        }
        (Kind::Swarm, 0, _) => {
            let a = t * 0.05 + n as f32 * 1.9;
            (around(a, 9.0, 1.5 + n as f32 * 0.8), vec3(0.0, 2.7 - n as f32 * 0.2, 0.0), 62.0)
        }
        (Kind::Swarm, 1, _) => {
            let a = drift(t, 1.0) * 0.8 + n as f32 * 0.5;
            (around(a, [15.0, 11.5, 18.0][n], [0.2, -2.0, 4.0][n]), vec3(0.0, 0.7, 0.0), 58.0)
        }
        (Kind::Swarm, 2, _) => {
            // Au milieu des étoiles, ou devant elles.
            let a = t * 0.07;
            let eye = around(a, [1.2, 17.0, 3.5][n], [0.3, 4.5, -2.0][n]);
            let aim = if n == 1 { Vec3::ZERO } else { around(a * 1.6 + 1.0, 9.0, drift(t, 2.0) * 1.8) };
            (eye, aim, [68.0, 50.0, 74.0][n])
        }
        (Kind::Swarm, _, _) => {
            (around(t * 0.10, [10.5, 6.5, 9.0][n], [3.6, 1.2, 9.5][n]), Vec3::ZERO, [50.0, 66.0, 54.0][n])
        }
        (Kind::Solid, 1, _) => {
            (around(t * 0.10, [3.7, 2.7, 3.1][n], [2.0, 1.0, 3.3][n]), vec3(0.0, 0.05, 0.0), 44.0)
        }
        (Kind::Solid, _, _) => {
            (around(t * 0.14, [4.4, 3.3, 4.9][n], [0.7, -0.5, 2.2][n]), vec3(0.0, -0.12, 0.0), 44.0)
        }
        (Kind::Grid, 1, _) => {
            let x = [drift(t, 0.0) * 9.0, 19.0, -15.0][n];
            (vec3(x, [9.0, 7.0, 13.0][n], [25.0, 17.0, 13.0][n]), vec3(x * 0.15, 0.5, -4.0), 52.0)
        }
        (Kind::Grid, 2, _) => {
            // Au centre de l'arène, ou au-dessus d'elle.
            let a = t * 0.08;
            if n == 2 {
                (around(a, 25.0, 24.0), vec3(0.0, 2.0, 0.0), 58.0)
            } else {
                let y = [4.5, 1.6][n];
                (around(a, 7.5, y), around(a + 3.3, 14.0, y + [0.6, 3.4][n]), [70.0, 82.0][n])
            }
        }
        _ => (around(t * 0.10, [25.0, 17.0, 14.0][n], [11.0, 5.0, 22.0][n]), vec3(0.0, 0.8, 0.0), 50.0),
    };
    Shot { eye, aim, fov: fov.to_radians(), roll: drift(t, 7.0) * 0.022 }
}

/// Suit la musique d'un cadrage à l'autre.
#[derive(Debug, Clone, Default)]
pub struct Camera {
    now: usize,
    before: usize,
    /// Secondes depuis le changement de cadrage.
    since: f32,
    place: Option<[f32; 2]>,
    /// Élan donné par les attaques, amorti.
    push: f32,
    speed: f32,
}

/// Ce que la caméra entend.
pub struct Cue {
    pub time: f32,
    pub dt: f32,
    pub bar: f32,
    pub section: f32,
    /// Vrai si les mesures sont connues.
    pub mapped: bool,
    pub kick: f32,
    pub beat: f32,
}

impl Camera {
    pub fn follow(&mut self, kind: Kind, variant: usize, c: &Cue) -> Shot {
        let place = [(c.bar / 8.0).floor(), c.section];
        let turned = match self.place {
            Some(p) if c.mapped => p != place && self.since > SHORTEST,
            _ => self.since > LONGEST,
        };
        if turned {
            (self.before, self.now, self.since) = (self.now, (self.now + 1) % SHOTS, 0.0);
        }
        if turned || self.place.is_none() {
            self.place = Some(place);
        }
        self.since += c.dt;
        // Ressort amorti : l'attaque pousse, le retour est doux.
        let dt = c.dt.min(0.05);
        self.speed += (c.kick * c.kick * 9.0 - self.push * 60.0 - self.speed * 11.0) * dt;
        self.push = (self.push + self.speed * dt).clamp(-0.2, 0.3);
        let t = (self.since / MOVE).clamp(0.0, 1.0);
        let t = t * t * (3.0 - 2.0 * t);
        let new = shot(kind, variant, self.now, c.time);
        let mut s = if t < 1.0 { shot(kind, variant, self.before, c.time).mix(new, t) } else { new };
        s.fov *= 1.0 + 0.035 * c.beat;
        if kind != Kind::Land {
            s.eye += (s.aim - s.eye) * self.push * 0.35;
        } else {
            s.eye.y += self.push * 0.8;
        }
        s
    }

    pub fn push(&self) -> f32 {
        self.push.clamp(0.0, 0.3) / 0.15
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORLDS: [Kind; 4] = [Kind::Land, Kind::Swarm, Kind::Solid, Kind::Grid];

    fn cue(t: f32) -> Cue {
        let beat = (-(t * 2.0).fract() * 6.0).exp();
        Cue { time: t, dt: 1.0 / 60.0, bar: (t / 2.0).floor(), section: 0.0, mapped: true, kick: beat, beat }
    }

    #[test]
    fn it_never_stands_still_nor_jumps() {
        for kind in WORLDS {
            for v in 0..kind.variants().len() {
                let mut c = Camera::default();
                let mut last: Option<Shot> = None;
                let mut stuck = 0;
                for i in 0..60 * 60 {
                    let s = c.follow(kind, v, &cue(i as f32 / 60.0));
                    assert!(s.eye.is_finite() && s.fov > 0.4 && s.fov < 1.6, "{kind:?} {v}");
                    if let Some(l) = last {
                        let turn = s.ahead().angle_between(l.ahead());
                        assert!(
                            l.eye.distance(s.eye) < 0.6 && turn < 0.09,
                            "{kind:?} {v} saute à {i} : {turn}"
                        );
                        let still = l.eye.distance(s.eye) + turn < 1e-5;
                        stuck = if still { stuck + 1 } else { 0 };
                        assert!(stuck < 30, "{kind:?} {v} ne bouge plus à {i}");
                    }
                    last = Some(s);
                }
                assert!(c.now != 0 || c.since < 60.0, "{kind:?} {v} garde un seul cadrage");
            }
        }
    }

    #[test]
    fn the_matrix_agrees_with_the_rays() {
        // Le ciel est tracé par rayons, les objets par matrice : les deux doivent coïncider.
        let s = Shot { eye: vec3(1.0, 2.0, 3.0), aim: vec3(-4.0, 1.0, -8.0), fov: 1.0, roll: 0.1 };
        let (right, up) = s.sides(1.6);
        for q in [vec3(0.0, 0.0, 0.0), vec3(0.7, -0.4, 0.0), vec3(-1.0, 1.0, 0.0)] {
            let p = s.eye + (s.ahead() + right * q.x + up * q.y) * 12.0;
            let clip = s.matrix(1.6).project_point3(p);
            assert!((clip.x - q.x).abs() < 1e-3 && (clip.y - q.y).abs() < 1e-3, "{q} → {clip}");
            let z = NEAR * FAR / (FAR - clip.z * (FAR - NEAR));
            assert!((z - 12.0).abs() < 0.02, "profondeur {z}");
        }
    }
}
