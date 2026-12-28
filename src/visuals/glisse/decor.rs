//! Décors posés le long de la route, et véhicules.

use super::forms::{Form, Kit, blend, block, bright, matte, metal, put, rgb, times, windows};
use super::route::Route;
use super::trip::Here;
use glam::{Affine3A, Mat3A, Quat, Vec3, Vec3A, vec2, vec3};
use m36_jeux::Dice;
use m36_jeux::glide::{Craft, Place};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

/// Longueur de route entre deux rangées d'objets, en mètres.
const EVERY: f32 = 13.0;

/// Lumière et couleurs d'un décor.
pub struct Mood {
    pub low: [f32; 3],
    pub high: [f32; 3],
    pub sun: [f32; 3],
    pub toward: Vec3,
    pub ambient: f32,
    /// Distance où la brume l'emporte, en mètres.
    pub clear: f32,
    soil: [f32; 3],
    soil2: [f32; 3],
}

/// Les deux couleurs du sol d'un décor.
pub fn soils(place: Place) -> [[f32; 3]; 2] {
    let m = palette(place);
    [m.soil, m.soil2]
}

/// Lumière du moment : l'heure, les nuages, et le passage d'un décor au suivant.
pub fn mood(h: &Here) -> Mood {
    let (a, b) = (lit(h.from, h), lit(h.to, h));
    let mix = |x: f32, y: f32| x + (y - x) * h.share;
    Mood {
        low: blend(a.low, b.low, h.share),
        high: blend(a.high, b.high, h.share),
        sun: blend(a.sun, b.sun, h.share),
        toward: a.toward.lerp(b.toward, h.share).normalize_or(Vec3::Y),
        ambient: mix(a.ambient, b.ambient),
        clear: mix(a.clear, b.clear),
        ..a
    }
}

/// Vrai là où le jour se lève : les autres décors ont leur propre lumière.
fn open(place: Place) -> bool {
    matches!(place, Place::Ocean | Place::Peaks | Place::Desert)
}

fn lit(place: Place, h: &Here) -> Mood {
    let mut m = palette(place);
    let wet = !matches!(place, Place::Auto | Place::Space | Place::Deep);
    if open(place) {
        let (night, dusk) = (h.night(), h.dusk());
        let tone = |c, dark, warm, k: f32| blend(blend(c, rgb(dark), night * 0.94), rgb(warm), dusk * k);
        m.low = tone(m.low, 0x1c2a5c, 0xff8a4a, 0.72);
        m.high = tone(m.high, 0x070b20, 0x5a4a9c, 0.50);
        m.sun = blend(blend(m.sun, times(rgb(0x9ab4ff), 0.42), night), times(rgb(0xff9a50), 1.3), dusk * 0.6);
        // Le soleil descend, la lune monte.
        m.toward.y *= h.high.abs().powf(0.7).max(0.04) * 1.25;
        m.toward = m.toward.normalize();
        let grey = rgb(0x8c97a6).map(|v| v * (1.0 - 0.88 * night));
        m.low = blend(m.low, grey, h.cloud * 0.62);
        m.high = blend(m.high, times(grey, 0.62), h.cloud * 0.62);
        m.sun = times(m.sun, 1.0 - 0.62 * h.cloud);
    }
    if wet {
        m.clear *= 1.0 - 0.25 * h.rain;
    }
    m
}

fn palette(place: Place) -> Mood {
    let m = |low, high, (sun, power), toward: [f32; 3], ambient, clear, soil, soil2| Mood {
        low: rgb(low),
        high: rgb(high),
        sun: times(rgb(sun), power),
        toward: Vec3::from(toward).normalize(),
        ambient,
        clear,
        soil: rgb(soil),
        soil2: rgb(soil2),
    };
    match place {
        Place::Auto | Place::Space => {
            m(0x140c2c, 0x05050f, (0xffe9d0, 1.5), [0.7, 0.6, 0.25], 6.0, 420.0, 0, 0)
        }
        Place::Neon => {
            m(0x5a0f6e, 0x0a0524, (0xff5fb0, 0.7), [0.0, 0.18, 1.0], 1.6, 330.0, 0x0a0420, 0x18d8ff)
        }
        Place::Ocean => {
            m(0xffb48a, 0x3f7fd0, (0xffd9a0, 1.5), [0.25, 0.16, 1.0], 0.7, 380.0, 0x04364d, 0x0f8f98)
        }
        Place::City => {
            m(0x2c1c4a, 0x070818, (0x9fb4ff, 0.5), [0.5, 0.42, 1.0], 2.6, 300.0, 0x0b0c16, 0x1b1c28)
        }
        Place::Peaks => {
            m(0xcfe2f4, 0x4a8fe0, (0xfff0d8, 1.5), [-0.55, 0.5, 0.7], 0.62, 360.0, 0xf2f6ff, 0x5b6068)
        }
        Place::Desert => {
            m(0xffd3a0, 0x5aa0dc, (0xffdcae, 1.7), [0.5, 0.34, 0.9], 0.5, 380.0, 0xe0a060, 0xc77a45)
        }
        Place::Deep => {
            m(0x0a6f8c, 0x2fb6c4, (0x9ff2ff, 0.8), [0.2, 1.0, 0.3], 0.9, 165.0, 0xb9a878, 0x5d8f80)
        }
        Place::Volcano => {
            m(0x5c1a10, 0x140a10, (0xff7a3a, 0.8), [0.1, 0.28, 1.0], 1.6, 300.0, 0x2b2427, 0x3a2a28)
        }
    }
}

// --- Relief : la même formule que dans `glisse.wgsl` ----------------------------------------

fn hash(x: f32, y: f32) -> f32 {
    let f = |v: f32| (v * 0.1031) - (v * 0.1031).floor();
    let q = [f(x), f(y), f(x)];
    let d = q[0] * (q[1] + 33.33) + q[1] * (q[2] + 33.33) + q[2] * (q[0] + 33.33);
    let v = (q[0] + d + q[1] + d) * (q[2] + d);
    v - v.floor()
}

fn noise(x: f32, y: f32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let s = |f: f32| f * f * (3.0 - 2.0 * f);
    let (u, v) = (s(x - i), s(y - j));
    let mix = |a: f32, b: f32, k: f32| a + (b - a) * k;
    mix(mix(hash(i, j), hash(i + 1.0, j), u), mix(hash(i, j + 1.0), hash(i + 1.0, j + 1.0), u), v)
}

fn fbm(x: f32, y: f32) -> f32 {
    let turn = |p: glam::Vec2| vec2(1.6 * p.x - 1.2 * p.y, 1.2 * p.x + 1.6 * p.y);
    let q = turn(vec2(x, y));
    let r = turn(q);
    noise(x, y) * 0.55 + noise(q.x, q.y) * 0.29 + noise(r.x, r.y) * 0.16
}

fn height(place: Place, x: f32, z: f32, side: f32) -> f32 {
    let k = ((side.abs() - 9.0) / 66.0).clamp(0.0, 1.0);
    let far = k * k * (3.0 - 2.0 * k);
    match place {
        Place::Neon => noise(x * 0.035, z * 0.035).powi(2) * 60.0 * far * far,
        Place::Peaks => {
            (fbm(x * 0.013, z * 0.013).powf(1.6) * 150.0 + noise(x * 0.12, z * 0.12) * 3.0) * far - 2.0
        }
        Place::Desert => {
            let n = noise(x * 0.03, z * 0.03);
            (1.0 - (noise(x * 0.017 + n, z * 0.017 + n) * 2.0 - 1.0).abs()) * 17.0 * far
        }
        Place::Deep => fbm(x * 0.03, z * 0.03) * 26.0 * far + noise(x * 0.3, z * 0.3) * 0.5,
        Place::Volcano => {
            ((fbm(x * 0.028, z * 0.028) - 0.5).abs() * 88.0 + noise(x * 0.16, z * 0.16) * 2.5) * far
        }
        _ => 0.0,
    }
}

// --- Décors ---------------------------------------------------------------------------------

/// Graves, médiums, aigus, et battement.
pub type Music = [f32; 4];

pub struct Walk<'a> {
    pub route: &'a Route,
    pub here: Here,
    /// Distance parcourue, et secondes écoulées.
    pub run: f32,
    pub time: f32,
    pub music: Music,
    /// Portée de la vue, en mètres.
    pub reach: f32,
    /// Demi-largeur de la route.
    pub half: f32,
}

fn frame(right: Vec3, up: Vec3, ahead: Vec3, at: Vec3) -> Affine3A {
    Affine3A {
        matrix3: Mat3A::from_cols(right.into(), up.into(), ahead.into()),
        translation: Vec3A::from(at),
    }
}

impl Walk<'_> {
    /// Relief à une place, entre deux décors au besoin.
    fn relief(&self, x: f32, z: f32, side: f32, run: f32) -> f32 {
        let k = self.here.ground(run);
        let of = |p: Place, k: f32| if k > 0.0 { height(p, x, z, side) * k } else { 0.0 };
        of(self.here.from, 1.0 - k) + of(self.here.to, k)
    }
}

pub fn scenery(kit: &mut Kit, w: &Walk<'_>) {
    let first = ((w.run - 14.0) / EVERY).ceil() as i64;
    for k in 0..(w.reach / EVERY) as i64 {
        let k = first + k;
        let run = k as f32 * EVERY;
        let place = w.here.place(run);
        let pose = w.route.pose(w.route.when(run));
        let flat = Vec3::Y.cross(pose.ahead).normalize_or(Vec3::X);
        let ahead = flat.cross(Vec3::Y);
        for side in [-1.0f32, 1.0] {
            let mut d =
                Dice(w.route.seed ^ (k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ side.to_bits() as u64);
            d.unit();
            let base = |out: f32| {
                let at = pose.at + flat * (side * out);
                let y = pose.ground + w.relief(at.x, at.z, out, run);
                frame(flat, Vec3::Y, ahead, vec3(at.x, y, at.z))
            };
            object(kit, w, place, [k, side as i64], &mut d, &base);
        }
        // La route tient sur des piliers, là où il y a un sol.
        let pillars = matches!(place, Place::City | Place::Ocean | Place::Desert | Place::Neon);
        if pillars && k % 3 == 0 {
            let tall = pose.at.y - pose.ground;
            let color = if place == Place::Desert { rgb(0x9a6a48) } else { rgb(0x20222e) };
            let at = frame(flat, Vec3::Y, ahead, vec3(pose.at.x, pose.ground - 2.0, pose.at.z));
            kit.set(Form::Tube, &at, [0.0; 3], [0.9, tall + 1.4, 0.9], matte(color));
        }
    }
    for ms in &w.route.gates {
        let p = w.route.pose(*ms);
        if p.run < w.run - 6.0 || p.run > w.run + w.reach {
            continue;
        }
        let base = frame(p.right, p.up, p.ahead, p.at);
        let color = super::warm(p.heat);
        let size = 8.5 + w.music[3] * 0.5;
        kit.set(
            Form::Ring,
            &base,
            [0.0, 1.0, 0.0],
            [size, size, size],
            bright(color, 1.2 + w.music[3] * 2.0),
        );
        kit.set(
            Form::Ring,
            &base,
            [0.0, 1.0, 2.0],
            [size * 0.93; 3],
            bright(blend(color, [1.0; 3], 0.5), 0.3),
        );
    }
    motes(kit, w);
}

fn object(
    kit: &mut Kit,
    w: &Walk<'_>,
    place: Place,
    [k, side]: [i64; 2],
    d: &mut Dice,
    base: &dyn Fn(f32) -> Affine3A,
) {
    let side = side as f32;
    let t = w.time;
    let [bass, mid, high, beat] = w.music;
    let (a, b, c, e) = (d.unit(), d.unit(), d.unit(), d.unit());
    let spin = Quat::from_rotation_y(a * TAU);
    match place {
        Place::Auto | Place::Space => {
            let up = 9.0 + (b - 0.4) * 46.0;
            let base = base(16.0 + c * 90.0);
            if e < 0.75 {
                // Rochers qui tournent sur eux-mêmes.
                let r = 0.8 + a * a * 7.0;
                let axis = vec3(a - 0.5, b - 0.5, c - 0.5).normalize_or(Vec3::Y);
                let turn = Quat::from_axis_angle(axis, t * (0.15 + b * 0.5) + a * 9.0);
                let color = blend(rgb(0x5c5470), rgb(0x8a7262), c);
                let size = [r, r * (0.6 + b * 0.4), r * 0.8];
                kit.add(Form::Gem, put(&base, [0.0, up, 0.0], turn, size), matte(color));
                kit.add(
                    Form::Block,
                    put(&base, [0.0, up, 0.0], turn, times(size, 0.62)),
                    matte(times(color, 0.8)),
                );
            } else if e < 0.87 {
                // Cristaux.
                let color = [rgb(0x7d5cff), rgb(0x2fd8ff), rgb(0xff4fa8)][(a * 2.99) as usize];
                for i in 0..3 {
                    let i = i as f32;
                    let turn = Quat::from_rotation_z((i - 1.0) * 0.6) * spin;
                    let at = [(i - 1.0) * 1.2, up, 0.0];
                    kit.add(
                        Form::Gem,
                        put(&base, at, turn, [0.8, 3.4 - i * 0.6, 0.8]),
                        block(color, 0.6 + bass),
                    );
                }
            } else if e > 0.965 {
                // Station : un anneau autour d'un moyeu.
                let turn = Quat::from_rotation_y(0.7 * side) * Quat::from_rotation_z(t * 0.25);
                let at = put(&base, [side * 26.0, up, 0.0], turn, [1.0; 3]);
                kit.set(Form::Ring, &at, [0.0; 3], [13.0, 13.0, 22.0], metal(rgb(0x9aa4b8)));
                kit.set(Form::Block, &at, [0.0; 3], [2.0, 2.0, 5.0], metal(rgb(0xc8ccd8)));
                kit.set(Form::Cube, &at, [0.0; 3], [12.6, 0.4, 0.4], metal(rgb(0x8088a0)));
                kit.set(Form::Cube, &at, [0.0; 3], [0.4, 12.6, 0.4], metal(rgb(0x8088a0)));
                kit.set(Form::Ball, &at, [0.0, 0.0, -5.4], [0.9; 3], bright(rgb(0x5fd8ff), 1.0 + beat * 2.0));
            }
        }
        Place::Neon => {
            let color = [rgb(0xff2f92), rgb(0x18d8ff), rgb(0x8a4bff), rgb(0xffb020)][(a * 3.99) as usize];
            if k % 2 == 0 {
                // Colonnes qui montent avec les fréquences.
                let level = [bass, mid, high][(k.rem_euclid(6) / 2) as usize];
                let base = base(13.0);
                let tall = 3.0 + level * 13.0;
                kit.set(
                    Form::Cube,
                    &base,
                    [0.0, tall, 0.0],
                    [0.9, tall, 0.9],
                    block(times(color, 0.35), 0.15),
                );
                kit.set(
                    Form::Cube,
                    &base,
                    [0.0, tall * 2.0 + 0.3, 0.0],
                    [1.0, 0.25, 1.0],
                    bright(color, 1.0 + level * 2.0),
                );
            } else if b < 0.6 {
                let base = base(26.0 + c * 40.0);
                let r = 4.0 + e * 9.0;
                kit.add(
                    Form::Pyramid,
                    put(&base, [0.0, -0.5, 0.0], spin, [r, r * 1.3, r]),
                    metal(rgb(0x2a1450)),
                );
                kit.halo(&base, [0.0, r * 1.3, 0.0], [r * 0.3; 3], color, 0.25 + beat * 0.4);
            } else {
                let base = base(24.0 + c * 30.0);
                let turn = Quat::from_rotation_y(t * 0.7 + a * 6.0);
                let at = [0.0, 14.0 + b * 12.0, 0.0];
                kit.add(Form::Gem, put(&base, at, turn, [2.2, 3.2, 2.2]), block(color, 0.4 + mid));
            }
        }
        Place::Ocean => {
            if e < 0.30 {
                // Île et palmiers.
                let base = base(30.0 + c * 60.0);
                let r = 8.0 + a * 8.0;
                kit.set(Form::Ball, &base, [0.0, -1.0, 0.0], [r, 2.6, r * 0.8], matte(rgb(0xe8cf9a)));
                kit.set(Form::Ball, &base, [0.0, -0.6, 0.0], [r * 0.7, 3.4, r * 0.55], matte(rgb(0x4f9a4a)));
                for i in 0..2 {
                    let i = i as f32;
                    let sway = (t * 0.9 + a * 6.0 + i).sin() * 0.04;
                    let lean = Quat::from_rotation_z(0.18 - i * 0.4 + sway);
                    let foot = put(&base, [i * 4.0 - 2.0, 2.0, 0.0], lean, [1.0; 3]);
                    let tall = 7.0 + b * 3.0 - i;
                    kit.set(Form::Tube, &foot, [0.0; 3], [0.28, tall, 0.28], matte(rgb(0x7d5a3a)));
                    for leaf in 0..6 {
                        let turn = Quat::from_rotation_y(leaf as f32 * 1.047 + a)
                            * Quat::from_rotation_x(0.45 + sway * 2.0);
                        let m = put(&foot, [0.0, tall, 0.0], turn, [1.0; 3]);
                        kit.set(Form::Gem, &m, [0.0, 0.0, 1.9], [0.45, 0.1, 2.1], matte(rgb(0x2f8f46)));
                    }
                }
            } else if e < 0.42 {
                // Phare.
                let base = base(24.0 + c * 30.0);
                kit.set(Form::Gem, &base, [0.0, -0.5, 0.0], [5.0, 3.5, 5.0], matte(rgb(0x5f5f63)));
                for i in 0..4 {
                    let i = i as f32;
                    let color = if i as i32 % 2 == 0 { rgb(0xf2f2ee) } else { rgb(0xd0403a) };
                    kit.set(
                        Form::Tube,
                        &base,
                        [0.0, 2.0 + i * 3.4, 0.0],
                        [1.6 - i * 0.18, 3.4, 1.6 - i * 0.18],
                        matte(color),
                    );
                }
                kit.set(Form::Tube, &base, [0.0, 15.6, 0.0], [0.9, 1.4, 0.9], bright(rgb(0xffe6a0), 2.0));
                kit.set(Form::Cone, &base, [0.0, 17.0, 0.0], [1.3, 1.2, 1.3], matte(rgb(0xb03030)));
                let turn = Quat::from_rotation_y(t * 1.1 + a * 6.0);
                kit.glow(put(&base, [0.0, 16.3, 0.0], turn, [22.0, 0.9, 0.9]), rgb(0xffe6a0), 0.12);
            } else if e < 0.56 {
                // Voilier.
                let base = base(16.0 + c * 40.0);
                let roll =
                    Quat::from_rotation_y(a * TAU) * Quat::from_rotation_z((t * 1.1 + a * 9.0).sin() * 0.09);
                let m = put(&base, [0.0, (t * 0.9 + b * 6.0).sin() * 0.25, 0.0], roll, [1.0; 3]);
                kit.set(Form::Delta, &m, [0.0, 0.5, 0.0], [1.3, -1.2, 3.6], matte(rgb(0xf4efe6)));
                kit.set(Form::Tube, &m, [0.0, 0.4, 0.2], [0.09, 7.5, 0.09], matte(rgb(0x8a6a4a)));
                let sail = [rgb(0xffffff), rgb(0xff8a5c), rgb(0x4fb8c8)][(b * 2.99) as usize];
                kit.add(
                    Form::Pyramid,
                    put(&m, [0.0, 1.2, -1.0], Quat::from_rotation_y(0.78), [1.7, 6.0, 0.10]),
                    matte(sail),
                );
            } else if e < 0.70 {
                // Dauphins : un saut à chaque phrase.
                let base = base(13.0 + c * 14.0);
                let phase = (t * 0.55 + a * 3.0).fract() * 2.0;
                if phase < 1.0 {
                    let up = (phase * PI).sin() * 4.5 - 0.6;
                    let turn = Quat::from_rotation_x((phase - 0.5) * 2.2);
                    let m = put(&base, [0.0, up, phase * 8.0 - 4.0], turn, [1.0; 3]);
                    kit.set(Form::Ball, &m, [0.0; 3], [0.55, 0.6, 1.9], metal(rgb(0x5a7488)));
                    kit.set(Form::Delta, &m, [0.0, 0.5, -0.1], [0.12, 0.8, 0.5], metal(rgb(0x4a6478)));
                    kit.set(Form::Delta, &m, [0.0, 0.0, -2.0], [0.9, 0.12, 0.5], metal(rgb(0x4a6478)));
                }
            }
        }
        Place::City => {
            let base1 = base(17.0 + a * 4.0);
            let tall = 9.0 + b * b * 34.0;
            let color = blend(rgb(0x1a1c2c), rgb(0x3a3048), c);
            kit.set(Form::Cube, &base1, [0.0, tall, 0.0], [5.2, tall, 5.4], windows(color, a, 1.0));
            let base2 = base(38.0 + c * 14.0);
            let tall2 = 18.0 + e * e * 52.0;
            kit.set(
                Form::Cube,
                &base2,
                [0.0, tall2, 0.0],
                [7.0, tall2, 5.8],
                windows(times(color, 0.8), c, 0.6),
            );
            if tall > 24.0 {
                kit.set(Form::Tube, &base1, [0.0, tall * 2.0, 0.0], [0.2, 9.0, 0.2], matte(rgb(0x555560)));
                let blink = f32::from((t * 0.8 + a * 5.0).fract() < 0.4);
                kit.halo(&base1, [0.0, tall * 2.0 + 9.0, 0.0], [1.3; 3], rgb(0xff3030), blink * 1.8);
            }
            if e > 0.55 {
                // Enseigne verticale.
                let color = [rgb(0xff2f7a), rgb(0x20e0ff), rgb(0xffc040), rgb(0x7dff70)][(c * 3.99) as usize];
                let y = 11.0 + b * 8.0;
                kit.set(
                    Form::Cube,
                    &base1,
                    [-side * 5.6, y, -3.0],
                    [0.25, 4.2, 1.1],
                    bright(times(color, 0.5), 0.5 + mid * 2.2),
                );
            }
            if k % 2 == 0 {
                // Lampadaire de la voie rapide.
                let p = w.route.pose(w.route.when(k as f32 * EVERY));
                let m = frame(p.right, p.up, p.ahead, p.at);
                kit.set(
                    Form::Tube,
                    &m,
                    [side * (w.half + 1.15), -0.5, 0.0],
                    [0.09, 5.6, 0.09],
                    metal(rgb(0x606472)),
                );
                kit.set(
                    Form::Cube,
                    &m,
                    [side * (w.half + 0.55), 5.1, 0.0],
                    [0.7, 0.06, 0.12],
                    bright(rgb(0xffd9a0), 1.2),
                );
                kit.halo(&m, [side * (w.half + 0.35), 5.0, 0.0], [0.9; 3], rgb(0xffc070), 0.12);
            }
        }
        Place::Peaks => {
            for i in 0..3 {
                let (x, y) = (d.unit(), d.unit());
                let base = base(11.0 + x * x * 75.0);
                let tall = 4.0 + y * 7.0;
                let at = [0.0, -0.6, i as f32 * 4.0];
                if y < 0.12 {
                    let turn = Quat::from_rotation_y(x * 40.0);
                    kit.add(Form::Gem, put(&base, at, turn, [2.6, 2.2, 2.0]), matte(rgb(0x6a6e76)));
                    continue;
                }
                kit.set(Form::Tube, &base, at, [0.3, tall * 0.35, 0.3], matte(rgb(0x5a4030)));
                let green = blend(rgb(0x1f4a38), rgb(0x3b6b4a), x);
                for j in 0..3 {
                    let j = j as f32;
                    let r = tall * (0.30 - j * 0.07);
                    let y = at[1] + tall * (0.22 + j * 0.24);
                    kit.set(Form::Cone, &base, [0.0, y, at[2]], [r, tall * 0.38, r], matte(green));
                    kit.set(
                        Form::Cone,
                        &base,
                        [0.0, y + tall * 0.16, at[2]],
                        [r * 0.6, tall * 0.23, r * 0.6],
                        matte(rgb(0xeaf2ff)),
                    );
                }
            }
        }
        Place::Desert => {
            if e < 0.42 {
                // Cactus.
                let base = base(11.0 + c * 26.0);
                let tall = 3.0 + b * 3.5;
                let green = blend(rgb(0x3f7a45), rgb(0x6a9a50), a);
                kit.set(Form::Tube, &base, [0.0, -0.5, 0.0], [0.55, tall + 0.5, 0.55], matte(green));
                kit.set(Form::Ball, &base, [0.0, tall, 0.0], [0.55; 3], matte(green));
                for (s, y) in [(-1.0, 0.45), (1.0, 0.6)] {
                    let arm = put(&base, [s * 1.2, tall * y, 0.0], spin * Quat::IDENTITY, [1.0; 3]);
                    kit.set(Form::Tube, &arm, [0.0, 0.0, 0.0], [0.34, tall * 0.33, 0.34], matte(green));
                    kit.set(Form::Ball, &arm, [0.0, tall * 0.33, 0.0], [0.34; 3], matte(green));
                    kit.set(Form::Cube, &base, [s * 0.7, tall * y, 0.0], [0.7, 0.26, 0.26], matte(green));
                }
            } else if e < 0.60 {
                // Butte en couches.
                let base = base(48.0 + c * 60.0);
                for i in 0..4 {
                    let i = i as f32;
                    let r = 15.0 - i * 2.6 + a * 4.0;
                    let color = [rgb(0xb4603a), rgb(0xd08850), rgb(0x9c4e34), rgb(0xc87848)][i as usize];
                    let at = [0.0, -3.0 + i * 7.0, 0.0];
                    kit.add(Form::Tube, put(&base, at, spin, [r, 7.2, r * 0.8]), matte(color));
                }
            } else if e < 0.68 {
                let base = base(42.0 + c * 50.0);
                let r = 14.0 + b * 12.0;
                kit.set(Form::Pyramid, &base, [0.0, -3.0, 0.0], [r, r * 0.95, r], matte(rgb(0xdca868)));
            } else if e < 0.80 {
                let base = base(12.0 + c * 30.0);
                let r = 1.0 + a * 2.2;
                kit.add(Form::Gem, put(&base, [0.0, 0.2, 0.0], spin, [r * 1.4, r, r]), matte(rgb(0xa8623e)));
            }
        }
        Place::Deep => {
            let base1 = base(10.0 + c * 32.0);
            if e < 0.40 {
                // Coraux.
                let color = [rgb(0xff6f7d), rgb(0xffa04a), rgb(0xc060e8), rgb(0xffd860)][(a * 3.99) as usize];
                for i in 0..5 {
                    let i = i as f32;
                    let turn =
                        Quat::from_rotation_y(i * 1.25 + b * 6.0) * Quat::from_rotation_z(0.25 + 0.12 * i);
                    kit.add(
                        Form::Tube,
                        put(&base1, [0.0, -0.4, 0.0], turn, [0.35, 3.0 + (i * 2.1).sin().abs() * 3.0, 0.35]),
                        matte(color),
                    );
                    let top = turn * Vec3::Y * (3.0 + (i * 2.1).sin().abs() * 3.0);
                    kit.set(
                        Form::Ball,
                        &base1,
                        [top.x, top.y - 0.4, top.z],
                        [0.6; 3],
                        matte(blend(color, [1.0; 3], 0.3)),
                    );
                }
            } else if e < 0.72 {
                // Algues qui ondulent.
                for i in 0..4 {
                    let i = i as f32;
                    let mut m = put(&base1, [i * 1.1 - 1.6, -0.4, (i * 3.7).sin()], Quat::IDENTITY, [1.0; 3]);
                    for j in 0..5 {
                        let bend = (t * 1.1 + i + j as f32 * 0.7 + a * 9.0).sin() * 0.16;
                        m = put(
                            &m,
                            [0.0, if j == 0 { 0.0 } else { 2.2 }, 0.0],
                            Quat::from_rotation_z(bend),
                            [1.0; 3],
                        );
                        let wide = 0.5 - j as f32 * 0.07;
                        kit.set(
                            Form::Tube,
                            &m,
                            [0.0; 3],
                            [wide, 2.3, 0.08],
                            matte(blend(rgb(0x1f7a4a), rgb(0x7ac050), j as f32 / 5.0)),
                        );
                    }
                }
            } else {
                kit.add(Form::Gem, put(&base1, [0.0, 0.3, 0.0], spin, [3.0, 2.4, 2.2]), matte(rgb(0x3f5a60)));
            }
            if b < 0.28 {
                // Méduse.
                let base = base(9.0 + c * 14.0);
                let pulse = (t * 2.2 + a * 9.0).sin();
                let at = [0.0, 11.0 + a * 10.0 + pulse * 0.5, 0.0];
                let color = blend(rgb(0xff7ad8), rgb(0x70d8ff), a);
                kit.halo(
                    &base,
                    at,
                    [1.7 - pulse * 0.2, 1.2 + pulse * 0.15, 1.7 - pulse * 0.2],
                    color,
                    0.35 + bass * 0.4,
                );
                for i in 0..4 {
                    let x = i as f32 * 0.5 - 0.75;
                    kit.halo(&base, [x, at[1] - 2.0, 0.0], [0.16, 2.0, 0.16], color, 0.3);
                }
            } else if b > 0.66 {
                // Banc de poissons.
                let base = base(8.0 + a * 16.0);
                let color = [rgb(0xffb030), rgb(0x40c8ff), rgb(0xff6060)][(c * 2.99) as usize];
                for i in 0..7 {
                    let i = i as f32;
                    let swim = t * 0.6 + a * 9.0;
                    let at = [
                        (i * 2.4 + swim).sin() * 2.4,
                        9.0 + c * 12.0 + (i * 1.7).cos() * 1.3,
                        (i * 1.1).cos() * 3.0 + swim.sin() * 3.0,
                    ];
                    let turn = Quat::from_rotation_y((t * 7.0 + i).sin() * 0.25);
                    kit.add(Form::Gem, put(&base, at, turn, [0.13, 0.36, 0.7]), metal(color));
                    kit.add(
                        Form::Gem,
                        put(&base, [at[0], at[1], at[2] - 0.75], turn, [0.05, 0.32, 0.25]),
                        metal(color),
                    );
                }
            }
        }
        Place::Volcano => {
            if e < 0.45 {
                // Orgues de basalte.
                let base = base(11.0 + c * 34.0);
                for i in 0..5 {
                    let i = i as f32;
                    let tall = 3.0 + (i * 2.3 + a * 9.0).sin().abs() * 9.0;
                    let at = [(i * 1.7).cos() * 2.0, -1.0, (i * 2.9).sin() * 2.0];
                    kit.set(Form::Tube, &base, at, [1.15, tall, 1.15], metal(rgb(0x35302f)));
                }
            } else if e < 0.62 {
                // Cheminée de lave.
                let base = base(20.0 + c * 40.0);
                let r = 4.0 + a * 4.0;
                kit.set(Form::Cone, &base, [0.0, -1.0, 0.0], [r, r * 1.5, r], matte(rgb(0x2a2022)));
                kit.set(
                    Form::Ball,
                    &base,
                    [0.0, r * 1.36, 0.0],
                    [r * 0.13; 3],
                    bright(rgb(0xff6a18), 2.0 + bass * 3.0),
                );
                kit.halo(
                    &base,
                    [0.0, r * 1.6, 0.0],
                    [r * 0.7, r * (0.6 + bass * 0.6), r * 0.7],
                    rgb(0xff4008),
                    0.10 + bass * 0.16,
                );
            } else if e < 0.85 {
                let base = base(12.0 + c * 22.0);
                let r = 1.4 + a * 2.6;
                kit.add(Form::Gem, put(&base, [0.0, 0.0, 0.0], spin, [r, r * 1.5, r]), metal(rgb(0x1c181c)));
            }
        }
    }
}

/// Poussière d'étoiles, neige, bulles, braises : ce qui donne la vitesse.
/// Ce qui flotte au bord de la route. Le long d'un passage, chaque grain suit le décor où il se trouve.
fn motes(kit: &mut Kit, w: &Walk<'_>) {
    let here = w.here.place(w.run + 65.0);
    for place in [w.here.from, w.here.to].into_iter().take(1 + usize::from(w.here.from != w.here.to)) {
        let (every, color, size, long, power) = match place {
            Place::Auto | Place::Space => (3.0, 0xbcd0ff, 0.05, 1.6, 0.8),
            Place::Neon => (4.0, 0xff70d0, 0.05, 2.2, 0.9),
            Place::Peaks => (1.6, 0xffffff, 0.10, 0.10, 0.9),
            Place::Deep => (2.6, 0xc8f8ff, 0.16, 0.16, 0.8),
            Place::Volcano => (1.8, 0xff7a20, 0.09, 0.09, 2.2),
            _ => continue,
        };
        let first = (w.run / every).ceil() as i64;
        for k in first..first + (130.0 / every) as i64 {
            let run = k as f32 * every;
            if w.here.place(run) != place {
                continue;
            }
            let mut d = Dice(w.route.seed ^ (k as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93));
            let [a, b, c] = [d.unit(), d.unit(), d.unit()];
            let p = w.route.pose(w.route.when(run));
            let base = frame(p.right, p.up, p.ahead, p.at);
            let x = if a < 0.5 { -5.0 - a * 28.0 } else { 5.0 + (a - 0.5) * 28.0 };
            let drift = match place {
                Place::Peaks => 13.0 - (w.time * 1.6 + b * 16.0) % 16.0,
                Place::Deep => (w.time * 1.2 + b * 16.0) % 16.0 - 4.0,
                Place::Volcano => (w.time * 2.4 + b * 18.0) % 18.0 - 6.0,
                _ => b * 15.0 - 3.0,
            };
            let sway = (w.time * 1.3 + c * 20.0).sin() * if long > 1.0 { 0.0 } else { 0.7 };
            kit.halo(&base, [x + sway, drift, 0.0], [size, size, long], rgb(color), power * (0.6 + c));
        }
    }
    // Pluie, sous les ciels qui en donnent.
    let wet = matches!(here, Place::Neon | Place::Ocean | Place::City | Place::Desert);
    let drops = if wet { (w.here.rain * 120.0) as i64 } else { 0 };
    let first = (w.run / 0.7).ceil() as i64;
    for k in first..first + drops {
        let mut d = Dice(w.route.seed ^ (k as u64).wrapping_mul(0xA076_1D64_78BD_642F));
        let [a, b, c] = [d.unit(), d.unit(), d.unit()];
        let p = w.route.pose(w.route.when(k as f32 * 0.7));
        let base = frame(p.right, p.up, p.ahead, p.at);
        let y = 15.0 - (w.time * 26.0 + b * 20.0) % 20.0;
        kit.halo(&base, [(a - 0.5) * 34.0, y, 0.0], [0.025, 0.85, 0.025], rgb(0xb4ccee), 0.5 + 0.5 * c);
    }
}

// --- Véhicules -------------------------------------------------------------------------------

/// Construit le véhicule dans `base`, l'avant vers `z`, long d'environ trois mètres.
pub fn craft(kit: &mut Kit, base: &Affine3A, craft: Craft, paint: [f32; 3], push: f32, time: f32) {
    let (dark, pale) = (rgb(0x22242e), rgb(0xe4e8f0));
    let glass = metal(rgb(0x1a3448));
    let flame = blend(paint, rgb(0x28a8ff), 0.8);
    let body = metal(paint);
    let flicker = 0.85 + 0.15 * (time * 47.0).sin();
    let jet = |kit: &mut Kit, x: f32, y: f32, z: f32, r: f32| {
        kit.set(
            Form::Ball,
            base,
            [x, y, z],
            [r, r, r * 0.6],
            bright(blend(flame, [1.0; 3], 0.3), 0.8 + push),
        );
        let long = (0.7 + push * 1.5) * flicker;
        kit.halo(base, [x, y, z - long * 0.7], [r * 1.5, r * 1.5, long], flame, 0.4 + push * 0.45);
    };
    match craft {
        Craft::Arrow => {
            kit.set(Form::Delta, base, [0.0, 0.0, 0.1], [0.42, 0.34, 1.75], metal(pale));
            kit.set(Form::Delta, base, [0.0, -0.02, -0.55], [1.35, 0.12, 0.95], body);
            kit.set(Form::Delta, base, [0.0, 0.2, 0.15], [0.17, 0.2, 0.6], glass);
            for s in [-1.0, 1.0] {
                let fin =
                    put(base, [s * 0.62, 0.05, -1.15], Quat::from_rotation_z(-s * 0.35), [0.05, 0.55, 0.42]);
                kit.add(Form::Delta, fin, body);
                kit.set(Form::Cube, base, [s * 0.98, 0.0, -1.35], [0.32, 0.025, 0.04], bright(flame, 1.0));
                jet(kit, s * 0.34, 0.06, -1.5, 0.15);
            }
        }
        Craft::Bike => {
            for z in [-0.95, 0.95] {
                let wheel = put(base, [0.0, 0.0, z], Quat::from_rotation_y(FRAC_PI_2), [0.46; 3]);
                kit.add(
                    Form::Ring,
                    wheel * Affine3A::from_scale(vec3(1.0, 1.0, 3.4)),
                    bright(flame, 0.8 + push),
                );
                let hub = put(base, [0.13, 0.0, z], Quat::from_rotation_z(FRAC_PI_2), [0.4, 0.26, 0.4]);
                kit.add(Form::Tube, hub, metal(dark));
            }
            kit.set(Form::Block, base, [0.0, 0.32, 0.0], [0.17, 0.22, 0.85], body);
            kit.add(
                Form::Delta,
                put(base, [0.0, 0.42, 0.62], Quat::from_rotation_x(0.35), [0.2, 0.26, 0.62]),
                metal(pale),
            );
            kit.set(Form::Block, base, [0.0, 0.5, -0.75], [0.12, 0.09, 0.42], metal(dark));
            // Pilote penché sur le guidon.
            let rider = matte(dark);
            kit.add(
                Form::Block,
                put(base, [0.0, 0.8, -0.12], Quat::from_rotation_x(0.85), [0.2, 0.42, 0.15]),
                rider,
            );
            kit.set(Form::Ball, base, [0.0, 1.12, 0.34], [0.19, 0.2, 0.23], body);
            kit.set(Form::Ball, base, [0.0, 1.12, 0.44], [0.15, 0.09, 0.16], glass);
            for s in [-1.0, 1.0] {
                kit.add(
                    Form::Cube,
                    put(base, [s * 0.24, 0.72, 0.36], Quat::from_rotation_x(0.55), [0.05, 0.05, 0.36]),
                    rider,
                );
                kit.add(
                    Form::Cube,
                    put(base, [s * 0.2, 0.36, -0.3], Quat::from_rotation_x(-0.6), [0.07, 0.3, 0.09]),
                    rider,
                );
            }
            jet(kit, 0.0, 0.3, -1.05, 0.1);
        }
        Craft::Racer => {
            kit.set(Form::Block, base, [0.0, 0.12, -0.2], [0.52, 0.2, 1.15], body);
            kit.set(Form::Delta, base, [0.0, 0.05, 1.05], [0.6, 0.22, 0.75], body);
            kit.set(Form::Ball, base, [0.0, 0.3, -0.15], [0.34, 0.27, 0.62], glass);
            kit.set(Form::Cube, base, [0.0, 0.335, -0.9], [0.08, 0.03, 0.5], metal(pale));
            kit.set(Form::Cube, base, [0.0, 0.55, -1.35], [0.85, 0.035, 0.2], metal(dark));
            for s in [-1.0, 1.0] {
                kit.set(Form::Cube, base, [s * 0.8, 0.45, -1.35], [0.03, 0.18, 0.24], body);
                kit.set(
                    Form::Cube,
                    base,
                    [s * 0.32, 0.16, -1.36],
                    [0.13, 0.05, 0.03],
                    bright(rgb(0xff2828), 1.6),
                );
                kit.set(
                    Form::Cube,
                    base,
                    [s * 0.38, 0.12, 1.25],
                    [0.1, 0.04, 0.2],
                    bright(rgb(0xfff2d0), 1.2),
                );
                for z in [-0.95, 0.85] {
                    let wheel =
                        put(base, [s * 0.74, 0.0, z], Quat::from_rotation_z(FRAC_PI_2), [0.36, 0.3, 0.36]);
                    kit.add(
                        Form::Tube,
                        wheel * Affine3A::from_translation(vec3(0.0, -0.5, 0.0)),
                        matte(rgb(0x15161a)),
                    );
                    let rim = put(base, [s * 0.9, 0.0, z], Quat::from_rotation_y(FRAC_PI_2), [0.21; 3]);
                    kit.add(Form::Ring, rim, bright(flame, 0.4));
                }
            }
            jet(kit, 0.0, 0.05, -1.4, 0.13);
        }
        Craft::Shuttle => {
            let lay = Quat::from_rotation_x(FRAC_PI_2);
            kit.add(Form::Tube, put(base, [0.0, 0.1, -1.2], lay, [0.34, 1.9, 0.34]), metal(pale));
            kit.add(Form::Cone, put(base, [0.0, 0.1, 0.7], lay, [0.34, 0.85, 0.34]), body);
            kit.set(Form::Ball, base, [0.0, 0.32, 0.55], [0.18, 0.15, 0.36], glass);
            kit.set(Form::Delta, base, [0.0, -0.05, -0.75], [1.15, 0.1, 0.8], metal(pale));
            kit.set(Form::Delta, base, [0.0, 0.35, -1.0], [0.06, 0.75, 0.42], body);
            for s in [-1.0, 1.0] {
                kit.add(Form::Tube, put(base, [s * 0.52, -0.02, -1.35], lay, [0.17, 1.2, 0.17]), body);
                kit.add(
                    Form::Cone,
                    put(base, [s * 0.52, -0.02, -0.15], lay, [0.17, 0.35, 0.17]),
                    metal(pale),
                );
                jet(kit, s * 0.52, -0.02, -1.4, 0.14);
            }
            jet(kit, 0.0, 0.1, -1.25, 0.24);
        }
        Craft::Saucer => {
            kit.set(Form::Ball, base, [0.0, 0.05, 0.0], [1.35, 0.24, 1.35], metal(pale));
            kit.add(
                Form::Ring,
                put(base, [0.0, 0.05, 0.0], Quat::from_rotation_x(FRAC_PI_2), [1.3; 3]),
                body,
            );
            kit.set(Form::Ball, base, [0.0, 0.24, 0.0], [0.56, 0.5, 0.56], glass);
            for i in 0..8 {
                let a = i as f32 * FRAC_PI_4 + time * 1.6;
                let on = 0.4 + push * 1.2 + if i % 2 == 0 { 0.6 } else { 0.0 };
                kit.set(
                    Form::Ball,
                    base,
                    [a.cos() * 1.02, -0.09, a.sin() * 1.02],
                    [0.1; 3],
                    bright(flame, on),
                );
            }
            kit.halo(base, [0.0, -0.42, 0.0], [0.95, 0.42, 0.95], flame, 0.9 + push);
        }
        Craft::Board => {
            kit.set(Form::Block, base, [0.0, 0.0, 0.0], [0.33, 0.05, 1.2], body);
            kit.add(
                Form::Block,
                put(base, [0.0, 0.1, 1.3], Quat::from_rotation_x(-0.45), [0.32, 0.045, 0.3]),
                body,
            );
            kit.set(Form::Cube, base, [0.0, 0.06, 0.0], [0.05, 0.012, 1.1], bright(flame, 0.8 + push));
            // Surfeur de profil, genoux pliés.
            let (skin, cloth) = (matte(rgb(0xd09a70)), matte(dark));
            for (z, lean) in [(0.42, -0.28), (-0.42, 0.28)] {
                kit.add(
                    Form::Block,
                    put(base, [0.0, 0.42, z * 0.8], Quat::from_rotation_x(lean), [0.1, 0.36, 0.11]),
                    cloth,
                );
                kit.set(Form::Block, base, [0.04, 0.09, z], [0.18, 0.06, 0.1], matte(pale));
            }
            kit.add(
                Form::Block,
                put(base, [0.0, 1.0, 0.03], Quat::from_rotation_z(0.18), [0.16, 0.36, 0.22]),
                metal(paint),
            );
            kit.set(Form::Ball, base, [-0.08, 1.55, 0.06], [0.17, 0.2, 0.18], skin);
            kit.set(Form::Ball, base, [-0.08, 1.63, 0.04], [0.185, 0.15, 0.2], cloth);
            for (z, lean) in [(0.48, 1.05), (-0.42, -1.05)] {
                kit.add(
                    Form::Block,
                    put(base, [0.0, 1.12, z], Quat::from_rotation_x(lean), [0.06, 0.34, 0.06]),
                    skin,
                );
            }
            kit.halo(base, [0.0, -0.16, 0.0], [0.4, 0.14, 1.25], flame, 1.2 + push);
            jet(kit, 0.0, 0.0, -1.2, 0.09);
        }
    }
}
