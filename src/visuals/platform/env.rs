//! Les huit environnements : ciel, plans lointains, sol et décors.

use super::art::{Canvas, INK, c};
use crate::mix;
use egui::Color32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Env {
    Meadow,
    Cave,
    Snow,
    Woods,
    Desert,
    Castle,
    Sky,
    Beach,
}

impl Env {
    pub const ALL: [Self; 8] = [
        Self::Meadow,
        Self::Cave,
        Self::Snow,
        Self::Woods,
        Self::Desert,
        Self::Castle,
        Self::Sky,
        Self::Beach,
    ];
}

/// Couleurs du sol : bordure claire et foncée, terre et ses motifs, tuyaux.
pub struct Soil {
    pub top: [Color32; 2],
    pub body: [Color32; 2],
    pub pipe: Color32,
}

pub fn soil(e: Env) -> Soil {
    let s = |a, b, d, f, p| Soil { top: [c(a), c(b)], body: [c(d), c(f)], pipe: c(p) };
    match e {
        Env::Meadow => s(0x8ee04a, 0x3fa53a, 0xd99a55, 0xb87840, 0x35b050),
        Env::Cave => s(0x8a7fd0, 0x5b4fa0, 0x4a3f78, 0x372e5e, 0xd08a3a),
        Env::Snow => s(0xffffff, 0xb8dcf8, 0x8fa8d8, 0x7088c0, 0x4f8fe0),
        Env::Woods => s(0x4fa878, 0x2a6a58, 0x5a4a5c, 0x463848, 0x8a5fc0),
        Env::Desert => s(0xffe08a, 0xe8a850, 0xd88a48, 0xbc6f38, 0x3fa070),
        Env::Castle => s(0xb8b8c8, 0x80809a, 0x6a6a82, 0x55556c, 0xc04848),
        Env::Sky => s(0xffffff, 0xd8e8ff, 0xf0f4ff, 0xc8dcf8, 0xffb050),
        Env::Beach => s(0xfff0b0, 0xf0c878, 0xe8b868, 0xd09c50, 0xff7a5a),
    }
}

/// Ce qui bouge derrière : chemin parcouru, spectre, temps.
pub struct View<'a> {
    pub scroll: f32,
    pub bands: &'a [f32],
    pub time: f32,
}

impl View<'_> {
    /// Niveau d'un relief, selon sa bande du spectre.
    fn level(&self, k: i64) -> f32 {
        if self.bands.is_empty() {
            return 0.0;
        }
        self.bands[(k * 7).rem_euclid(self.bands.len() as i64 * 3 / 4) as usize]
    }
}

fn pick(k: i64, salt: i64) -> f32 {
    let mut z =
        (k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (salt as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// Rangée d'objets répétés à une vitesse donnée : appelle `f` avec le rang et la place à l'écran.
fn along(w: i32, scroll: f32, speed: f32, every: i32, wide: i32, mut f: impl FnMut(i64, i32)) {
    let shift = (scroll * speed).round() as i64;
    let first = (shift - i64::from(wide)).div_euclid(i64::from(every));
    let last = (shift + i64::from(w + wide)).div_euclid(i64::from(every));
    for k in first..=last {
        f(k, (k * i64::from(every) - shift) as i32);
    }
}

/// Relief continu : pour chaque colonne, la plus haute des bosses voisines.
struct Hills {
    speed: f32,
    every: i32,
    base: i32,
    /// Hauteur au repos, part tirée au sort, part de musique.
    tall: [f32; 3],
    sharp: bool,
    fill: Color32,
    pale: Color32,
    stripes: bool,
}

fn hills(cv: &mut Canvas, v: &View<'_>, h: &Hills) {
    let shift = (v.scroll * h.speed).round() as i64;
    let every = i64::from(h.every);
    let first = shift.div_euclid(every) - 1;
    let tops: Vec<f32> = (0..i64::from(cv.w) / every + 4)
        .map(|i| {
            let k = first + i;
            h.tall[0] + h.tall[1] * pick(k, 1) + h.tall[2] * v.level(k)
        })
        .collect();
    let mut before = None;
    for x in 0..cv.w {
        let at = i64::from(x) + shift;
        let near = (at.div_euclid(every) - first) as usize;
        let mut top = 0.0f32;
        for (i, tall) in tops.iter().enumerate().take(near + 2).skip(near.saturating_sub(1)) {
            let center = (first + i as i64) as f32 + 0.5;
            let d = (at as f32 / h.every as f32 - center) / 0.92;
            if d.abs() < 1.0 {
                top = top.max(tall * if h.sharp { 1.0 - d.abs() } else { (1.0 - d * d).sqrt() });
            }
        }
        let y = h.base - top.round() as i32;
        cv.rect(x, y, 1, cv.h - y, h.fill);
        if h.stripes && at.rem_euclid(24) < 5 {
            cv.rect(x, y, 1, cv.h - y, h.pale);
        }
        cv.rect(x, y, 1, 3, h.pale);
        // Le trait suit la pente : épais là où elle est raide.
        let prev = before.replace(y).unwrap_or(y);
        cv.rect(x, y.min(prev) - 1, 1, (y - prev).abs() + 1, mix(h.fill, INK, 0.55));
    }
}

fn cloud(cv: &mut Canvas, x: i32, y: i32, size: i32, color: Color32, edge: Color32) {
    let puffs = [(-14, 2, 6), (-6, -3, 9), (6, -2, 8), (15, 2, 6)];
    for (grow, color) in [(1, edge), (0, color)] {
        for (dx, dy, r) in puffs {
            cv.disc(x + dx * size / 8, y + dy * size / 8, r * size / 8 + grow, color);
        }
    }
    cv.rect(x - 15 * size / 8, y + 6 * size / 8, 31 * size / 8, 2, edge);
}

fn stars(cv: &mut Canvas, v: &View<'_>, many: i64, low: i32) {
    for k in 0..many {
        let x = (pick(k, 5) * cv.w as f32) as i32;
        let y = (pick(k, 6) * low as f32) as i32;
        let on = (v.time * (1.0 + pick(k, 7) * 2.0) + pick(k, 8) * 6.0).sin();
        cv.dot(x, y, if on > 0.2 { c(0xffffff) } else { c(0x9a9ad0) });
        if on > 0.93 {
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                cv.dot(x + dx, y + dy, c(0xb8c8ff));
            }
        }
    }
}

fn clouds(cv: &mut Canvas, v: &View<'_>, color: Color32, edge: Color32) {
    let w = cv.w;
    along(w, v.scroll + v.time * 24.0, 0.08, 92, 40, |k, x| {
        let y = 18 + (pick(k, 9) * 46.0) as i32;
        cloud(cv, x, y, 6 + (pick(k, 10) * 5.0) as i32, color, edge);
    });
}

/// Fond complet, du ciel aux collines proches. `ground` : hauteur du sol le plus bas.
pub fn backdrop(cv: &mut Canvas, e: Env, v: &View<'_>, ground: i32) {
    let (w, h) = (cv.w, cv.h);
    let base = h - ground;
    match e {
        Env::Meadow => {
            cv.sky(c(0x3f8ff0), c(0xb8ecff));
            clouds(cv, v, c(0xffffff), c(0x9cc8f0));
            let far = [46.0, 34.0, 34.0];
            hills(
                cv,
                v,
                &Hills {
                    speed: 0.16,
                    every: 118,
                    base: base + 6,
                    tall: far,
                    sharp: false,
                    fill: c(0x5cb8a8),
                    pale: c(0x84d8c0),
                    stripes: true,
                },
            );
            let near = [18.0, 22.0, 26.0];
            hills(
                cv,
                v,
                &Hills {
                    speed: 0.36,
                    every: 84,
                    base: base + 8,
                    tall: near,
                    sharp: false,
                    fill: c(0x58b84c),
                    pale: c(0x8cdc60),
                    stripes: false,
                },
            );
            along(w, v.scroll, 0.36, 61, 16, |k, x| {
                if pick(k, 3) < 0.6 {
                    let r = 6 + (pick(k, 4) * 5.0) as i32;
                    tree(cv, x, base + 4, r, c(0x3f9a48), c(0x7cd05c));
                }
            });
        }
        Env::Cave => {
            cv.sky(c(0x120c26), c(0x2c2158));
            let far = [40.0, 60.0, 26.0];
            hills(
                cv,
                v,
                &Hills {
                    speed: 0.14,
                    every: 70,
                    base: base + 6,
                    tall: far,
                    sharp: true,
                    fill: c(0x241b48),
                    pale: c(0x332a62),
                    stripes: false,
                },
            );
            // Stalactites, puis cristaux qui luisent avec leur bande.
            along(w, v.scroll, 0.24, 34, 20, |k, x| {
                let long = 14 + (pick(k, 1) * 46.0) as i32;
                for j in 0..long {
                    let half = (long - j) * 9 / long;
                    cv.rect(x - half, j, half * 2 + 1, 1, if j % 9 < 2 { c(0x4a3f7c) } else { c(0x372d62) });
                }
            });
            along(w, v.scroll, 0.42, 73, 24, |k, x| {
                let glow = v.level(k);
                let color = [c(0x4fe0e8), c(0xe86fd8), c(0x8f7fff)][(pick(k, 2) * 2.99) as usize];
                for (dx, tall, half) in [(-7, 14, 3), (0, 24, 4), (7, 17, 3)] {
                    let tall = tall + (glow * 14.0) as i32;
                    for j in 0..tall {
                        let half = half.min(j / 2 + 1);
                        let y = base + 6 - tall + j;
                        cv.rect(x + dx - half - 1, y, half * 2 + 3, 1, INK);
                        cv.rect(x + dx - half, y, half * 2 + 1, 1, mix(color, INK, 0.45 - glow * 0.4));
                        cv.dot(x + dx - half / 2, y, mix(color, Color32::WHITE, 0.6));
                    }
                }
            });
        }
        Env::Snow => {
            cv.sky(c(0x5a78c8), c(0xdce8ff));
            let far = [70.0, 44.0, 18.0];
            hills(
                cv,
                v,
                &Hills {
                    speed: 0.10,
                    every: 96,
                    base: base + 8,
                    tall: far,
                    sharp: true,
                    fill: c(0x8098d8),
                    pale: c(0xf4f8ff),
                    stripes: false,
                },
            );
            let near = [16.0, 18.0, 24.0];
            hills(
                cv,
                v,
                &Hills {
                    speed: 0.30,
                    every: 92,
                    base: base + 8,
                    tall: near,
                    sharp: false,
                    fill: c(0xc0d8f8),
                    pale: c(0xffffff),
                    stripes: false,
                },
            );
            along(w, v.scroll, 0.30, 47, 20, |k, x| {
                if pick(k, 3) < 0.75 {
                    fir(cv, x, base + 5, 22 + (pick(k, 4) * 18.0) as i32);
                }
            });
        }
        Env::Woods => {
            cv.sky(c(0x0c1238), c(0x35407c));
            stars(cv, v, 60, h / 2);
            let (mx, my) = (w * 3 / 4, 38);
            cv.disc(mx, my, 17, c(0xf8f0c8));
            cv.disc(mx + 6, my - 4, 14, mix(c(0x0c1238), c(0x35407c), 0.2));
            let far = [44.0, 30.0, 30.0];
            hills(
                cv,
                v,
                &Hills {
                    speed: 0.14,
                    every: 104,
                    base: base + 6,
                    tall: far,
                    sharp: false,
                    fill: c(0x222c5e),
                    pale: c(0x303c74),
                    stripes: false,
                },
            );
            along(w, v.scroll, 0.30, 39, 26, |k, x| {
                let wide = 5 + (pick(k, 1) * 5.0) as i32;
                cv.rect(x - wide / 2 - 1, 0, wide + 2, base + 8, c(0x141a3c));
                cv.rect(x - wide / 2, 0, wide, base + 8, c(0x2a2a52));
                let y = (pick(k, 2) * 26.0) as i32;
                cv.disc(x, y, 21, c(0x1c3a50));
                cv.disc(x - 5, y - 4, 13, c(0x26506a));
            });
            // Lucioles.
            along(w, v.scroll, 0.5, 29, 8, |k, x| {
                let y =
                    base - 12 - (pick(k, 3) * 74.0) as i32 + ((v.time * 1.4 + k as f32).sin() * 7.0) as i32;
                if (v.time * 1.9 + k as f32 * 1.3).sin() > -0.2 {
                    cv.disc(x, y, 1 + i32::from(v.level(k) > 0.6), c(0xe8ff80));
                }
            });
        }
        Env::Desert => {
            cv.sky(c(0xf08a4a), c(0xffe0a0));
            cv.disc(w / 3, 56, 20, c(0xfff4c8));
            let far = [30.0, 40.0, 30.0];
            hills(
                cv,
                v,
                &Hills {
                    speed: 0.12,
                    every: 130,
                    base: base + 6,
                    tall: far,
                    sharp: true,
                    fill: c(0xd88858),
                    pale: c(0xf4b070),
                    stripes: false,
                },
            );
            let near = [12.0, 16.0, 26.0];
            hills(
                cv,
                v,
                &Hills {
                    speed: 0.32,
                    every: 108,
                    base: base + 8,
                    tall: near,
                    sharp: false,
                    fill: c(0xf0b868),
                    pale: c(0xffd888),
                    stripes: false,
                },
            );
            along(w, v.scroll, 0.32, 71, 16, |k, x| {
                if pick(k, 3) < 0.6 {
                    cactus(cv, x, base + 3, 14 + (pick(k, 4) * 12.0) as i32, c(0x5aa868));
                }
            });
        }
        Env::Castle => {
            cv.rect(0, 0, w, h, c(0x2c2438));
            let shift = (v.scroll * 0.35).round() as i64;
            for y in (0..h).step_by(12) {
                cv.rect(0, y, w, 1, c(0x211a2c));
                let odd = i64::from(y / 12 % 2) * 14;
                along(w, shift as f32 + odd as f32, 1.0, 28, 2, |k, x| {
                    cv.rect(x, y, 1, 12, c(0x211a2c));
                    if pick(k * 31 + i64::from(y), 2) < 0.12 {
                        cv.rect(x + 1, y + 1, 27, 11, c(0x352c44));
                    }
                });
            }
            along(w, v.scroll, 0.35, 168, 30, |_, x| {
                // Vitrail : ses carreaux suivent le spectre.
                cv.disc(x, 62, 19, INK);
                cv.rect(x - 19, 62, 39, 50, INK);
                for i in 0..5 {
                    let level = v.level(i64::from(i) * 2 + 1);
                    for j in 0..8 {
                        let y = 102 - j * 8;
                        let far = f64::from((62 - y - 6).max(0)).hypot(f64::from(i * 7 - 14)) > 17.0;
                        let on = level * 8.0 > j as f32;
                        let color =
                            [c(0xff5f6a), c(0xffb84a), c(0x5fd07a), c(0x4fb0f0), c(0xb878f0)][i as usize];
                        if !far {
                            cv.rect(x - 17 + i * 7, y, 6, 7, mix(color, INK, if on { 0.0 } else { 0.68 }));
                        }
                    }
                }
            });
            along(w, v.scroll, 0.35, 84, 24, |k, x| {
                if k % 2 != 0 {
                    // Torche.
                    let high =
                        5 + (v.level(k) * 5.0) as i32 + ((v.time * 15.0 + k as f32).sin() * 1.5) as i32;
                    cv.disc(x, 80 - high / 2, high + 7, c(0x4a3040));
                    cv.frame(x - 2, 82, 5, 15, c(0x8a5a38));
                    cv.disc(x, 80 - high / 2, high / 2 + 2, c(0xff8a30));
                    cv.disc(x, 81 - high / 3, high / 3 + 1, c(0xffe070));
                }
            });
        }
        Env::Sky => {
            cv.sky(c(0x6a5fd8), c(0xffc0d8));
            stars(cv, v, 26, h / 3);
            // Arc-en-ciel, une bande de spectre par couleur.
            let colors = [0xff7a8a, 0xffb86a, 0xffec80, 0x8ae89a, 0x7ac0ff, 0xb898ff];
            for (i, color) in colors.into_iter().enumerate() {
                let r = 118 - i as i32 * 6 + (v.level(i as i64 + 1) * 9.0) as i32;
                arc(cv, w / 2, base + 30, r, 5, c(color));
            }
            for (speed, y, size) in [(0.12, base - 34, 13), (0.24, base - 8, 16)] {
                along(w, v.scroll, speed, 78, 50, |k, x| {
                    let y = y - (v.level(k) * 12.0) as i32 + (pick(k, 1) * 16.0) as i32;
                    let color = if size > 14 { c(0xffffff) } else { c(0xffe0f0) };
                    cloud(cv, x, y, size, color, c(0xc8a8e8));
                    cv.rect(x - 38, y + size, 78, h, color);
                });
            }
        }
        Env::Beach => {
            cv.sky(c(0x38a8f0), c(0xd8f8ff));
            clouds(cv, v, c(0xffffff), c(0xa8d8f0));
            cv.disc(w * 4 / 5, 34, 14, c(0xfff0a0));
            let sea = base - 38;
            cv.rect(0, sea, w, h - sea, c(0x2890d0));
            along(w, v.scroll, 0.06, 210, 60, |k, x| {
                let tall = 20 + (pick(k, 1) * 18.0) as i32;
                for j in 0..tall {
                    let half = (f64::from(j) * 26.0).sqrt() as i32 + 3;
                    cv.rect(x - half, sea - tall + j, half * 2, 1, c(0x58a890));
                }
            });
            // Vagues : leur crête suit la musique.
            for row in 0..6 {
                let y = sea + 3 + row * 6;
                let color = mix(c(0x2890d0), c(0x60d8e0), row as f32 / 6.0);
                for x in 0..w {
                    let at = (x as f32 + v.scroll * (0.08 + row as f32 * 0.05)) * 0.09
                        + v.time * (1.0 + row as f32 * 0.2);
                    let up = (at.sin() * (1.5 + v.level(i64::from(row)) * 4.0)) as i32;
                    cv.rect(x, y + up, 1, 7, color);
                    if at.sin() > 0.72 {
                        cv.dot(x, y + up, c(0xffffff));
                    }
                }
            }
            along(w, v.scroll, 0.4, 97, 30, |k, x| {
                if pick(k, 2) < 0.7 {
                    palm(
                        cv,
                        x,
                        base + 6,
                        40 + (pick(k, 3) * 16.0) as i32,
                        (v.time * 1.4 + k as f32).sin() * 2.0,
                    );
                }
            });
        }
    }
}

fn arc(cv: &mut Canvas, x: i32, y: i32, r: i32, thick: i32, color: Color32) {
    for dy in 0..r {
        let half = |r: i32| f64::from((r * r - dy * dy).max(0)).sqrt() as i32;
        let (a, b) = (half(r), half(r - thick));
        cv.rect(x - a, y - dy, a - b, 1, color);
        cv.rect(x + b, y - dy, a - b, 1, color);
    }
}

fn tree(cv: &mut Canvas, x: i32, y: i32, r: i32, dark: Color32, pale: Color32) {
    cv.frame(x - 2, y - r - 5, 5, r + 5, c(0xa06a3a));
    cv.disc(x, y - r * 2 - 2, r + 1, INK);
    cv.disc(x, y - r * 2 - 2, r, dark);
    cv.disc(x - r / 3, y - r * 2 - 2 - r / 3, r / 2, pale);
}

fn fir(cv: &mut Canvas, x: i32, y: i32, tall: i32) {
    cv.frame(x - 2, y - 6, 5, 7, c(0x7a5238));
    for j in 0..tall {
        let third = j % (tall / 3).max(1);
        let half = 2 + third * 7 / (tall / 3).max(1) + j * 5 / tall;
        let y = y - 5 - tall + j;
        cv.rect(x - half - 1, y, half * 2 + 3, 1, INK);
        cv.rect(x - half, y, half * 2 + 1, 1, if third < 4 { c(0xf4f8ff) } else { c(0x3a8068) });
    }
}

fn cactus(cv: &mut Canvas, x: i32, y: i32, tall: i32, color: Color32) {
    for (dx, from, to) in [(0, 0, tall), (-7, tall / 3, tall * 3 / 4), (7, tall / 2, tall - 2)] {
        cv.frame(x + dx - 2, y - to, 6, to - from, color);
        cv.rect(x + dx, y - to + 2, 1, to - from - 3, mix(color, Color32::WHITE, 0.4));
        if dx != 0 {
            cv.rect(x + dx.min(0) + 1, y - from - 4, 7, 3, color);
        }
    }
}

fn palm(cv: &mut Canvas, x: i32, y: i32, tall: i32, sway: f32) {
    let lean = |j: i32| ((j * j) as f32 / (tall * tall) as f32 * (12.0 + sway)) as i32;
    for j in 0..tall {
        let color = if j % 6 < 2 { c(0x8a5c34) } else { c(0xb8824c) };
        cv.rect(x + lean(j) - 3, y - j, 6, 1, INK);
        cv.rect(x + lean(j) - 2, y - j, 4, 1, color);
    }
    let (tx, ty) = (x + lean(tall), y - tall);
    for (grow, color) in [(1, INK), (0, c(0x40b058))] {
        for (dir, drop) in [(-1, 0.9), (1, 0.9), (-1, 0.25), (1, 0.25)] {
            for i in 0..20 {
                let down = (drop * (i * i) as f32 / 16.0 - i as f32 * 0.35 + sway * i as f32 * 0.03) as i32;
                let thick = 4 - i / 6;
                cv.rect(tx + dir * i, ty + down - grow, 1, thick + grow * 2, color);
            }
        }
    }
    cv.disc(tx - 2, ty + 3, 2, c(0x7a4a28));
    cv.disc(tx + 3, ty + 3, 2, c(0x7a4a28));
}

/// Petit décor posé sur le sol, derrière le héros.
pub fn prop(cv: &mut Canvas, e: Env, k: i64, x: i32, y: i32, sway: f32) {
    let r = pick(k, 21);
    let bend = (sway * 2.0) as i32;
    match e {
        Env::Meadow | Env::Beach if r < 0.35 => {
            // Fleur qui balance.
            cv.rect(x, y - 9, 1, 9, c(0x2f8a3a));
            let color = [c(0xff6a8a), c(0xffffff), c(0xffa040)][(pick(k, 22) * 2.99) as usize];
            for (dx, dy) in [(-3, 0), (3, 0), (0, -3), (0, 3)] {
                cv.disc(x + dx + bend, y - 12 + dy, 2, color);
            }
            cv.disc(x + bend, y - 12, 1, c(0xffe060));
        }
        Env::Meadow | Env::Woods => {
            let (dark, pale) =
                if e == Env::Meadow { (c(0x38a040), c(0x80d858)) } else { (c(0x24584c), c(0x3f8a70)) };
            for (grow, color) in [(1, INK), (0, dark)] {
                for (dx, r) in [(-9, 6), (0, 9), (9, 6)] {
                    cv.disc(x + dx, y - r + 2, r + grow, color);
                }
            }
            cv.disc(x - 2, y - 10, 4, pale);
        }
        Env::Snow => {
            // Bonhomme de neige, casque sur les oreilles.
            cv.disc(x, y - 6, 8, INK);
            cv.disc(x, y - 6, 7, c(0xffffff));
            cv.disc(x + bend / 2, y - 17, 6, INK);
            cv.disc(x + bend / 2, y - 17, 5, c(0xffffff));
            let x = x + bend / 2;
            cv.rect(x - 7, y - 19, 2, 5, c(0xe04858));
            cv.rect(x + 6, y - 19, 2, 5, c(0xe04858));
            cv.rect(x - 5, y - 23, 11, 1, c(0xe04858));
            cv.dot(x - 1, y - 18, INK);
            cv.dot(x + 3, y - 18, INK);
            cv.rect(x + 1, y - 16, 4, 1, c(0xff8a30));
        }
        Env::Desert => cactus(cv, x, y, 16 + (r * 10.0) as i32, c(0x3f9858)),
        Env::Cave => {
            let color = if r < 0.5 { c(0xe86fa8) } else { c(0x58c8e8) };
            cv.frame(x - 2, y - 8, 5, 8, c(0xf0e0d0));
            for j in 0..6 {
                let half = 3 + j;
                cv.rect(x - half - 1, y - 14 + j, half * 2 + 3, 1, INK);
                cv.rect(x - half, y - 14 + j, half * 2 + 1, 1, color);
            }
            cv.rect(x - 4, y - 11, 2, 2, c(0xffffff));
            cv.rect(x + 3, y - 12, 2, 2, c(0xffffff));
        }
        Env::Castle => {
            cv.frame(x - 6, y - 26, 13, 26, c(0x8888a0));
            cv.frame(x - 8, y - 30, 17, 5, c(0xa8a8c0));
            cv.frame(x - 8, y - 5, 17, 5, c(0xa8a8c0));
            cv.rect(x - 3, y - 24, 2, 18, c(0xb0b0c8));
        }
        Env::Sky => {
            cv.disc(x, y - 5, 6, c(0xffffff));
            cv.disc(x + 7, y - 3, 4, c(0xffffff));
        }
        Env::Beach => {
            // Parasol.
            cv.rect(x, y - 26, 2, 26, c(0xf0f0f0));
            for j in 0..9 {
                let half = 4 + j + j / 2;
                cv.rect(x - half - 1, y - 32 + j, half * 2 + 4, 1, INK);
                for i in -half..=half + 1 {
                    let color = if (i + 40) / 5 % 2 == 0 { c(0xff5a5a) } else { c(0xffffff) };
                    cv.dot(x + i, y - 32 + j, color);
                }
            }
        }
    }
}

/// Neige, feuilles, bulles : ce qui flotte devant.
pub fn drift(cv: &mut Canvas, e: Env, v: &View<'_>) {
    let (many, color, fall, slide) = match e {
        Env::Snow => (60, c(0xffffff), 26.0, 10.0),
        Env::Woods => (12, c(0x6fd0a0), 12.0, 14.0),
        Env::Desert => (18, c(0xffe8b0), 3.0, 46.0),
        Env::Castle => (16, c(0xff9040), -20.0, 6.0),
        Env::Meadow => (10, c(0xffc0d8), 11.0, 16.0),
        _ => return,
    };
    let (w, h) = (cv.w as f32, cv.h as f32);
    for k in 0..many {
        let depth = 0.6 + pick(k, 31) * 0.8;
        let x = pick(k, 32) * w - v.scroll * 0.7 * depth - v.time * slide * depth
            + (v.time + k as f32).sin() * 5.0;
        let y = pick(k, 33) * h + v.time * fall * depth;
        let (x, y) = (x.rem_euclid(w) as i32, y.rem_euclid(h) as i32);
        cv.rect(x, y, 1 + i32::from(depth > 1.0), 1 + i32::from(depth > 1.0), color);
    }
}
