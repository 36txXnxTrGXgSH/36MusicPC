//! Formes simples dont tout est fait : blocs, véhicules, décors.

use bytemuck::{Pod, Zeroable};
use glam::{Affine3A, Quat, Vec3, vec3};
use std::f32::consts::TAU;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct Corner {
    at: [f32; 3],
    normal: [f32; 3],
}

/// Une forme posée dans le monde.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct Piece {
    rows: [[f32; 4]; 3],
    /// Couleur et matière.
    color: [f32; 4],
    /// Éclat, graine, brillance, libre.
    more: [f32; 4],
}

/// Entre −1 et 1 sur chaque axe, sauf les tubes, posés sur leur base et hauts de un.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Form {
    Cube,
    /// Cube aux arêtes coupées.
    Block,
    Tube,
    Cone,
    Pyramid,
    Ball,
    Gem,
    /// Aile en flèche, pointe vers l'avant.
    Delta,
    Ring,
}

impl Form {
    pub const ALL: [Self; 9] = [
        Self::Cube,
        Self::Block,
        Self::Tube,
        Self::Cone,
        Self::Pyramid,
        Self::Ball,
        Self::Gem,
        Self::Delta,
        Self::Ring,
    ];

    pub fn corners(self) -> Vec<Corner> {
        let mut out = Vec::new();
        match self {
            Self::Cube => chamfer(&mut out, 0.0),
            Self::Block => chamfer(&mut out, 0.2),
            Self::Tube => tube(&mut out, 14, 1.0, true),
            Self::Cone => tube(&mut out, 12, 0.0, true),
            Self::Pyramid => tube(&mut out, 4, 0.0, false),
            Self::Ball => ball(&mut out),
            Self::Gem => {
                let axes = [Vec3::X, Vec3::Y, Vec3::Z];
                for i in 0..8 {
                    let s = |k: usize| if i >> k & 1 == 0 { 1.0 } else { -1.0 };
                    face(&mut out, Vec3::ZERO, &[axes[0] * s(0), axes[1] * s(1), axes[2] * s(2)]);
                }
            }
            Self::Delta => {
                let [n, l, r] = [vec3(0.0, 0.0, 1.0), vec3(-1.0, 0.0, -1.0), vec3(1.0, 0.0, -1.0)];
                let [t, b] = [vec3(0.0, 1.0, -0.8), vec3(0.0, -0.4, -0.8)];
                for f in [[n, l, t], [n, t, r], [n, l, b], [n, b, r], [l, r, t], [l, r, b]] {
                    face(&mut out, vec3(0.0, 0.1, -0.6), &f);
                }
            }
            Self::Ring => ring(&mut out),
        }
        out
    }
}

/// Face plane tournée vers l'extérieur de `center`.
fn face(out: &mut Vec<Corner>, center: Vec3, points: &[Vec3]) {
    let normal = (points[1] - points[0]).cross(points[2] - points[0]).normalize_or_zero();
    let normal = if normal.dot(points[0] - center) < 0.0 { -normal } else { normal };
    for i in 1..points.len() - 1 {
        for p in [points[0], points[i], points[i + 1]] {
            out.push(Corner { at: p.into(), normal: normal.into() });
        }
    }
}

fn chamfer(out: &mut Vec<Corner>, c: f32) {
    let k = 1.0 - c;
    let turn = |v: Vec3, axis: usize| match axis {
        0 => v,
        1 => vec3(v.z, v.x, v.y),
        _ => vec3(v.y, v.z, v.x),
    };
    for axis in 0..3 {
        for s in [-1.0, 1.0] {
            let q = [(-k, -k), (k, -k), (k, k), (-k, k)].map(|(a, b)| turn(vec3(s, a, b), axis));
            face(out, Vec3::ZERO, &q);
            if c > 0.0 {
                for t in [-1.0, 1.0] {
                    let q = [vec3(s, k * t, -k), vec3(s, k * t, k), vec3(k * s, t, k), vec3(k * s, t, -k)];
                    face(out, Vec3::ZERO, &q.map(|v| turn(v, axis)));
                }
            }
        }
    }
    if c > 0.0 {
        for i in 0..8 {
            let s = [0, 1, 2].map(|b| if i >> b & 1 == 0 { 1.0 } else { -1.0 });
            let q = [
                vec3(s[0], k * s[1], k * s[2]),
                vec3(k * s[0], s[1], k * s[2]),
                vec3(k * s[0], k * s[1], s[2]),
            ];
            face(out, Vec3::ZERO, &q);
        }
    }
}

fn around(i: usize, n: usize) -> Vec3 {
    let a = (i as f32 + 0.5) / n as f32 * TAU;
    vec3(a.cos(), 0.0, a.sin())
}

fn tube(out: &mut Vec<Corner>, n: usize, top: f32, smooth: bool) {
    for i in 0..n {
        let (a, b) = (around(i, n), around(i + 1, n));
        let (c, d) = (a * top + Vec3::Y, b * top + Vec3::Y);
        let from = out.len();
        face(out, Vec3::Y * 0.4, &[a, b, d]);
        if top > 0.0 {
            face(out, Vec3::Y * 0.4, &[a, d, c]);
            face(out, Vec3::Y * 0.4, &[Vec3::Y, c, d]);
        }
        if smooth {
            for v in &mut out[from..from + if top > 0.0 { 6 } else { 3 }] {
                let flat = vec3(v.at[0], 0.0, v.at[2]);
                let flat = if flat.length() < 0.01 { a + b } else { flat };
                v.normal = (flat.normalize() + Vec3::Y * (1.0 - top)).normalize().into();
            }
        }
        face(out, Vec3::Y * 0.4, &[Vec3::ZERO, a, b]);
    }
}

fn ball(out: &mut Vec<Corner>) {
    let (n, m) = (14, 8);
    let at = |i: usize, j: usize| {
        let (a, b) = (i as f32 / n as f32 * TAU, j as f32 / m as f32 * TAU / 2.0);
        vec3(a.cos() * b.sin(), b.cos(), a.sin() * b.sin())
    };
    for j in 0..m {
        for i in 0..n {
            let q = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            for p in [q[0], q[1], q[2], q[0], q[2], q[3]] {
                out.push(Corner { at: p.into(), normal: p.into() });
            }
        }
    }
}

/// Anneau dressé, de rayon un, face à la route.
fn ring(out: &mut Vec<Corner>) {
    let (n, m, thick) = (40, 6, 0.045);
    let at = |i: usize, j: usize| {
        let (a, b) = (i as f32 / n as f32 * TAU, j as f32 / m as f32 * TAU);
        let out = vec3(a.cos(), a.sin(), 0.0);
        let normal = out * b.cos() + Vec3::Z * b.sin();
        Corner { at: (out + normal * thick).into(), normal: normal.into() }
    };
    for i in 0..n {
        for j in 0..m {
            let q = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            out.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
        }
    }
}

/// Aspect d'une pièce.
#[derive(Debug, Clone, Copy)]
pub struct Skin {
    pub color: [f32; 3],
    kind: f32,
    glow: f32,
    seed: f32,
    shine: f32,
}

pub fn matte(color: [f32; 3]) -> Skin {
    Skin { color, kind: 0.0, glow: 0.0, seed: 0.0, shine: 0.0 }
}

pub fn metal(color: [f32; 3]) -> Skin {
    Skin { shine: 1.0, ..matte(color) }
}

pub fn bright(color: [f32; 3], glow: f32) -> Skin {
    Skin { kind: 3.0, glow, ..matte(color) }
}

pub fn block(color: [f32; 3], glow: f32) -> Skin {
    Skin { kind: 1.0, glow, shine: 0.6, ..matte(color) }
}

pub fn windows(color: [f32; 3], seed: f32, blue: f32) -> Skin {
    Skin { kind: 2.0, glow: blue, seed, ..matte(color) }
}

/// Couleur écrite comme sur le web, convertie en lumière.
pub fn rgb(hex: u32) -> [f32; 3] {
    [16, 8, 0].map(|s| (((hex >> s) & 255) as f32 / 255.0).powf(2.2))
}

pub fn times(c: [f32; 3], k: f32) -> [f32; 3] {
    c.map(|v| v * k)
}

pub fn blend(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * k)
}

/// Toutes les pièces d'une image : pleines, puis lueurs.
#[derive(Default)]
pub struct Kit {
    pub solid: Vec<(Form, Piece)>,
    pub light: Vec<(Form, Piece)>,
}

fn piece(m: Affine3A, s: Skin) -> Piece {
    let (x, y, z, t) = (m.matrix3.x_axis, m.matrix3.y_axis, m.matrix3.z_axis, m.translation);
    Piece {
        rows: [[x.x, y.x, z.x, t.x], [x.y, y.y, z.y, t.y], [x.z, y.z, z.z, t.z]],
        color: [s.color[0], s.color[1], s.color[2], s.kind],
        more: [s.glow, s.seed, s.shine, 0.0],
    }
}

/// Place, orientation et taille d'une pièce dans un repère.
pub fn put(base: &Affine3A, at: [f32; 3], turn: Quat, size: [f32; 3]) -> Affine3A {
    *base * Affine3A::from_scale_rotation_translation(size.into(), turn, at.into())
}

impl Kit {
    pub fn add(&mut self, form: Form, m: Affine3A, s: Skin) {
        self.solid.push((form, piece(m, s)));
    }

    /// Pièce droite dans son repère.
    pub fn set(&mut self, form: Form, base: &Affine3A, at: [f32; 3], size: [f32; 3], s: Skin) {
        self.add(form, put(base, at, Quat::IDENTITY, size), s);
    }

    pub fn glow(&mut self, m: Affine3A, color: [f32; 3], power: f32) {
        self.light.push((Form::Ball, piece(m, bright(color, power))));
    }

    /// Lueur ronde ou allongée.
    pub fn halo(&mut self, base: &Affine3A, at: [f32; 3], size: [f32; 3], color: [f32; 3], power: f32) {
        self.glow(put(base, at, Quat::IDENTITY, size), color, power);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forms_are_closed_and_lit_from_outside() {
        for form in Form::ALL {
            let v = form.corners();
            assert!(v.len() % 3 == 0 && !v.is_empty(), "{form:?}");
            let mut sum = Vec3::ZERO;
            for t in v.chunks(3) {
                let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(t[i].at));
                assert!(a.abs().max_element() < 1.1, "{form:?} : {a}");
                let area = (b - a).cross(c - a);
                for v in t {
                    let normal = Vec3::from(v.normal);
                    assert!((normal.length() - 1.0).abs() < 0.01 || area.length() < 1e-4, "{form:?}");
                    sum += normal * area.length() / 3.0;
                }
            }
            // Les faces d'une forme fermée s'équilibrent.
            assert!(sum.length() < 2.0, "{form:?} : {sum}");
        }
    }

    #[test]
    fn pieces_keep_their_place() {
        let base = Affine3A::from_translation(vec3(10.0, 0.0, 0.0));
        let p = piece(put(&base, [0.0, 2.0, 0.0], Quat::IDENTITY, [1.0, 3.0, 1.0]), matte([1.0; 3]));
        assert_eq!(p.rows, [[1.0, 0.0, 0.0, 10.0], [0.0, 3.0, 0.0, 2.0], [0.0, 0.0, 1.0, 0.0]]);
    }
}
