//! Silhouette du sujet d'une image, trouvée sans modèle : le fond se reconnaît aux couleurs des bords,
//! puis deux répartitions de couleurs se disputent les pixels. Sert à placer le spectre autour du sujet.

use image::RgbaImage;

/// Champ de distance à la silhouette, et position le long de son contour.
#[derive(Debug, Clone)]
pub struct Field {
    pub size: [u32; 2],
    /// Par pixel : distance signée (en hauteurs d'image, négative dedans), cosinus et sinus de la
    /// position sur le contour, force des arêtes de l'image.
    pub data: Vec<[f32; 4]>,
    /// Longueur du contour, en hauteurs d'image. Zéro : aucun sujet net.
    pub length: f32,
    /// Centre et rayon moyen du sujet, en hauteurs d'image depuis le coin haut gauche.
    pub center: [f32; 2],
}

const SIDE: u32 = 360;

fn oklab(p: &image::Rgba<u8>) -> [f32; 3] {
    let f = |v: u8| (f32::from(v) / 255.0).powf(2.2);
    let (r, g, b) = (f(p[0]), f(p[1]), f(p[2]));
    let l = (0.4122 * r + 0.5363 * g + 0.0515 * b).cbrt();
    let m = (0.2119 * r + 0.6807 * g + 0.1074 * b).cbrt();
    let s = (0.0883 * r + 0.2817 * g + 0.6300 * b).cbrt();
    [
        0.2105 * l + 0.7936 * m - 0.0041 * s,
        // Les teintes comptent davantage que la clarté : une ombre n'est pas un objet.
        1.8 * (1.9780 * l - 2.4286 * m + 0.4506 * s),
        1.8 * (0.0259 * l + 0.7828 * m - 0.8087 * s),
    ]
}

fn d2(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum()
}

struct Grid {
    w: usize,
    h: usize,
}

impl Grid {
    fn blur(&self, v: &[f32], r: usize) -> Vec<f32> {
        let pass = |v: &[f32], step: usize, len: usize, lines: usize, jump: usize| {
            let mut out = vec![0.0; v.len()];
            for l in 0..lines {
                let at = |i: isize| v[l * jump + i.clamp(0, len as isize - 1) as usize * step];
                let r = r as isize;
                let mut sum: f32 = (-r..=r).map(at).sum();
                for i in 0..len as isize {
                    out[l * jump + i as usize * step] = sum / (2 * r + 1) as f32;
                    sum += at(i + r + 1) - at(i - r);
                }
            }
            out
        };
        let mut v = v.to_vec();
        for _ in 0..2 {
            v = pass(&v, 1, self.w, self.h, self.w);
            v = pass(&v, self.w, self.h, self.w, 1);
        }
        v
    }
}

/// Couleurs principales du pourtour, sans le bas : le sujet y touche souvent.
fn border(lab: &[[f32; 3]], g: &Grid) -> Vec<[f32; 3]> {
    let m = (g.w.min(g.h) / 24).max(2);
    let mut px = Vec::new();
    for y in 0..g.h {
        for x in 0..g.w {
            if y < m || ((x < m || x >= g.w - m) && y < g.h * 9 / 10) {
                px.push(lab[y * g.w + x]);
            }
        }
    }
    let mut k = vec![px[px.len() / 2]];
    while k.len() < 7 {
        let far = |p: &[f32; 3]| k.iter().map(|c| d2(*p, *c)).fold(f32::MAX, f32::min);
        let Some(p) = px.iter().step_by(3).max_by(|a, b| far(a).total_cmp(&far(b))) else { break };
        k.push(*p);
    }
    let mut count = vec![0usize; k.len()];
    for _ in 0..8 {
        let mut sum = vec![[0.0f32; 3]; k.len()];
        count = vec![0; k.len()];
        for p in &px {
            let i = (0..k.len()).min_by(|a, b| d2(*p, k[*a]).total_cmp(&d2(*p, k[*b]))).unwrap_or(0);
            (0..3).for_each(|c| sum[i][c] += p[c]);
            count[i] += 1;
        }
        for i in 0..k.len() {
            if count[i] > 0 {
                k[i] = sum[i].map(|v| v / count[i] as f32);
            }
        }
    }
    let min = px.len() / 40;
    k.into_iter().zip(count).filter(|(_, n)| *n > min).map(|(c, _)| c).collect()
}

/// Probabilité d'appartenir au sujet, et netteté du résultat de 0 à 1.
fn segment(lab: &[[f32; 3]], g: &Grid) -> (Vec<f32>, f32) {
    let n = lab.len();
    let back = border(lab, g);
    let dist: Vec<f32> =
        lab.iter().map(|p| back.iter().map(|b| d2(*p, *b)).fold(f32::MAX, f32::min).sqrt()).collect();
    let dist = g.blur(&dist, 2);
    let mut sorted = dist.clone();
    sorted.sort_by(f32::total_cmp);
    let high = sorted[n * 95 / 100].max(0.02);
    let prior: Vec<f32> = (0..n)
        .map(|i| {
            let x = (i % g.w) as f32 / g.w as f32 - 0.5;
            let y = (i / g.w) as f32 / g.h as f32 - 0.55;
            (-(x * x) / 0.09 - (y * y) / 0.22).exp()
        })
        .collect();
    let mut p: Vec<f32> =
        (0..n).map(|i| ((dist[i] / high) * (0.35 + 0.85 * prior[i])).clamp(0.02, 0.98)).collect();

    // Ressemblance entre voisins : une frontière suit les arêtes de l'image.
    let steps = [1isize, g.w as isize, g.w as isize + 1, g.w as isize - 1];
    let diff = |i: usize, s: isize| {
        let j = i as isize + s;
        (j >= 0 && (j as usize) < n).then(|| d2(lab[i], lab[j as usize]))
    };
    let mean = (0..n).step_by(5).filter_map(|i| diff(i, 1)).sum::<f32>() / (n / 5) as f32;
    let beta = 1.0 / (2.0 * mean).max(1e-6);
    let link: Vec<[f32; 4]> =
        (0..n).map(|i| steps.map(|s| diff(i, s).map_or(0.0, |d| (-beta * d).exp()))).collect();

    const B: usize = 14;
    let bin = |c: [f32; 3]| {
        let q = |v: f32, lo: f32, hi: f32| (((v - lo) / (hi - lo)).clamp(0.0, 0.999) * B as f32) as usize;
        q(c[0], 0.0, 1.0) * B * B + q(c[1], -0.45, 0.45) * B + q(c[2], -0.45, 0.45)
    };
    let bins: Vec<usize> = lab.iter().map(|c| bin(*c)).collect();
    for _ in 0..5 {
        let mut hist = vec![[1e-4f32; 2]; B * B * B];
        for i in 0..n {
            let q = ((p[i] - 0.5) * 3.0 + 0.5).clamp(0.0, 1.0);
            hist[bins[i]][0] += q;
            hist[bins[i]][1] += 1.0 - q;
        }
        // Lissage dans l'espace des couleurs : deux teintes voisines votent ensemble.
        for s in [1, B, B * B] {
            let old = hist.clone();
            for i in 0..hist.len() {
                for c in 0..2 {
                    let near = old[i.saturating_sub(s)][c] + old[(i + s).min(old.len() - 1)][c];
                    hist[i][c] = old[i][c] * 0.5 + near * 0.25;
                }
            }
        }
        let total = hist.iter().fold([0.0f32; 2], |a, h| [a[0] + h[0], a[1] + h[1]]);
        let unary: Vec<f32> = (0..n)
            .map(|i| {
                let h = hist[bins[i]];
                let color = ((h[0] / total[0]) / (h[1] / total[1])).ln().clamp(-3.0, 3.0);
                color + 1.6 * (prior[i] - 0.42)
            })
            .collect();
        for _ in 0..24 {
            let mut force = unary.clone();
            for (i, l) in link.iter().enumerate() {
                for (k, s) in steps.iter().enumerate() {
                    if l[k] > 0.0 {
                        let j = (i as isize + s) as usize;
                        force[i] += l[k] * 1.5 * (2.0 * p[j] - 1.0);
                        force[j] += l[k] * 1.5 * (2.0 * p[i] - 1.0);
                    }
                }
            }
            p.iter_mut().zip(&force).for_each(|(p, f)| *p = 1.0 / (1.0 + (-f).exp()));
        }
    }
    let keep = largest(&g.blur(&p, 2), g);
    let area = keep.iter().filter(|k| **k > 0.5).count() as f32 / n as f32;
    let edge = (0..n).filter(|i| {
        let (x, y) = (i % g.w, i / g.w);
        y == 0 || ((x == 0 || x == g.w - 1) && y < g.h * 9 / 10)
    });
    let (mut on, mut all) = (0, 0);
    edge.for_each(|i| {
        all += 1;
        on += usize::from(keep[i] > 0.5);
    });
    let touch = on as f32 / all as f32;
    // Contraste mesuré de part et d'autre de la frontière.
    let (mut sum, mut sharp, mut m) = (0.0, 0, 0);
    for y in 4..g.h - 4 {
        for x in 4..g.w - 4 {
            let i = y * g.w + x;
            for s in [1, g.w] {
                if (keep[i] > 0.5) != (keep[i + s] > 0.5) {
                    let d = d2(lab[i - 3 * s], lab[i + 4 * s]).sqrt();
                    sum += d;
                    sharp += usize::from(d > 0.09);
                    m += 1;
                }
            }
        }
    }
    let contrast = sum / m.max(1) as f32;
    let sharp = sharp as f32 / m.max(1) as f32;
    // Une silhouette tient en un bloc ; une découpe hasardeuse a un pourtour démesuré.
    let compact = 12.57 * area * n as f32 / ((m * m) as f32).max(1.0);
    let round = |v: f32, a: f32, b: f32| ((v - a) / (b - a)).clamp(0.0, 1.0);
    let score = round(area, 0.015, 0.04)
        * round(area, 0.62, 0.5)
        * round(touch, 0.30, 0.16)
        * round(contrast, 0.05, 0.11)
        * round(sharp, 0.60, 0.72)
        * f32::from(compact > 0.055);
    (keep, score)
}

/// Garde les grandes taches et bouche leurs trous.
fn largest(p: &[f32], g: &Grid) -> Vec<f32> {
    let parts = |on: &dyn Fn(usize) -> bool| {
        let mut id = vec![0u32; p.len()];
        let mut sizes = vec![(0usize, false)];
        let mut stack = Vec::new();
        for i in 0..p.len() {
            if id[i] != 0 || !on(i) {
                continue;
            }
            let k = sizes.len() as u32;
            sizes.push((0, false));
            id[i] = k;
            stack.push(i);
            while let Some(i) = stack.pop() {
                let (x, y) = (i % g.w, i / g.w);
                let s = &mut sizes[k as usize];
                s.0 += 1;
                s.1 |= x == 0 || y == 0 || x == g.w - 1 || y == g.h - 1;
                let mut visit = |ok: bool, j: usize| {
                    if ok && id[j] == 0 && on(j) {
                        id[j] = k;
                        stack.push(j);
                    }
                };
                visit(x > 0, i.wrapping_sub(1));
                visit(x + 1 < g.w, i + 1);
                visit(y > 0, i.wrapping_sub(g.w));
                visit(y + 1 < g.h, i + g.w);
            }
        }
        (id, sizes)
    };
    let (id, sizes) = parts(&|i| p[i] > 0.5);
    let max = sizes.iter().map(|s| s.0).max().unwrap_or(0);
    let kept: Vec<bool> = id.iter().map(|k| *k > 0 && sizes[*k as usize].0 * 4 >= max).collect();
    let (id, sizes) = parts(&|i| !kept[i]);
    let hole = |k: u32| k > 0 && !sizes[k as usize].1 && sizes[k as usize].0 < p.len() / 30;
    kept.iter().zip(&id).map(|(k, i)| if *k || hole(*i) { 1.0 } else { 0.0 }).collect()
}

/// Suit chaque contour dans l'ordre ; rend les points et leur position cumulée.
fn trace(on: &[bool], g: &Grid) -> Vec<Vec<(usize, usize)>> {
    const D: [(isize, isize); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
    let at = |x: isize, y: isize| {
        x >= 0 && y >= 0 && x < g.w as isize && y < g.h as isize && on[y as usize * g.w + x as usize]
    };
    let mut seen = vec![false; on.len()];
    let mut all = Vec::new();
    for y in 0..g.h as isize {
        for x in 0..g.w as isize {
            let i = y as usize * g.w + x as usize;
            if !at(x, y) || at(x - 1, y) || seen[i] {
                continue;
            }
            let (mut cx, mut cy, mut dir) = (x, y, 6usize);
            let mut path = Vec::new();
            for _ in 0..on.len() {
                seen[cy as usize * g.w + cx as usize] = true;
                path.push((cx as usize, cy as usize));
                let Some(d) = (0..8).map(|k| (dir + 6 + k) % 8).find(|d| at(cx + D[*d].0, cy + D[*d].1))
                else {
                    break;
                };
                (cx, cy, dir) = (cx + D[d].0, cy + D[d].1, d);
                if (cx, cy) == (x, y) {
                    break;
                }
            }
            if path.len() > 40 {
                all.push(path);
            }
        }
    }
    all
}

pub fn analyze(img: &RgbaImage) -> Field {
    let k = (SIDE as f32 / img.width().max(img.height()) as f32).min(1.0);
    let (w, h) = (((img.width() as f32 * k) as u32).max(16), ((img.height() as f32 * k) as u32).max(16));
    let small = image::imageops::thumbnail(img, w, h);
    let g = Grid { w: w as usize, h: h as usize };
    let n = g.w * g.h;
    let lab: Vec<_> = small.pixels().map(oklab).collect();

    // Une image détourée donne sa silhouette sans rien deviner.
    let clear = small.pixels().filter(|p| p[3] < 100).count() as f32 / n as f32;
    let (mask, score) = if (0.03..0.97).contains(&clear) {
        (small.pixels().map(|p| f32::from(p[3] > 127)).collect(), 1.0)
    } else {
        segment(&lab, &g)
    };
    let soft = g.blur(&mask, 2);
    let on: Vec<bool> = soft.iter().map(|v| *v > 0.5).collect();

    let light: Vec<f32> = lab.iter().map(|c| c[0]).collect();
    let edge = |i: usize| {
        let (x, y) = (i % g.w, i / g.w);
        if x == 0 || y == 0 || x + 1 == g.w || y + 1 == g.h {
            return 0.0;
        }
        let v = |dx: isize, dy: isize| light[((y as isize + dy) * g.w as isize + x as isize + dx) as usize];
        let gx = v(1, -1) + 2.0 * v(1, 0) + v(1, 1) - v(-1, -1) - 2.0 * v(-1, 0) - v(-1, 1);
        let gy = v(-1, 1) + 2.0 * v(0, 1) + v(1, 1) - v(-1, -1) - 2.0 * v(0, -1) - v(1, -1);
        (gx * gx + gy * gy).sqrt()
    };
    let mut data: Vec<[f32; 4]> = (0..n).map(|i| [1.0, 1.0, 0.0, edge(i)]).collect();
    let paths = if score > 0.25 { trace(&on, &g) } else { Vec::new() };
    let total: usize = paths.iter().map(Vec::len).sum();
    if total < 60 {
        return Field { size: [w, h], data, length: 0.0, center: [w as f32 / h as f32 / 2.0, 0.5] };
    }

    // Chaque pixel reçoit le point de contour le plus proche, par propagations croisées.
    let mut near = vec![(i32::MAX / 4, i32::MAX / 4, 0.0f32); n];
    for (count, (x, y)) in paths.iter().flatten().enumerate() {
        near[y * g.w + x] = (*x as i32, *y as i32, count as f32 / total as f32);
    }
    let cost = |i: usize, c: (i32, i32, f32)| {
        let (dx, dy) = (f64::from((i % g.w) as i32 - c.0), f64::from((i / g.w) as i32 - c.1));
        dx * dx + dy * dy
    };
    for _ in 0..2 {
        for back in [false, true] {
            for q in 0..n {
                let i = if back { n - 1 - q } else { q };
                let (x, y) = ((i % g.w) as isize, (i / g.w) as isize);
                for (dx, dy) in [(-1, 0), (0, -1), (-1, -1), (1, -1), (1, 0), (0, 1), (1, 1), (-1, 1)] {
                    let (x, y) = (x + dx, y + dy);
                    if x >= 0 && y >= 0 && x < g.w as isize && y < g.h as isize {
                        let c = near[y as usize * g.w + x as usize];
                        if cost(i, c) < cost(i, near[i]) {
                            near[i] = c;
                        }
                    }
                }
            }
        }
    }
    let (mut cx, mut cy, mut area) = (0.0f32, 0.0f32, 0.0f32);
    for i in 0..n {
        let d = cost(i, near[i]).sqrt() as f32 / h as f32;
        let turn = near[i].2 * std::f32::consts::TAU;
        data[i] = [if on[i] { -d } else { d }, turn.cos(), turn.sin(), data[i][3]];
        if on[i] {
            cx += (i % g.w) as f32;
            cy += (i / g.w) as f32;
            area += 1.0;
        }
    }
    let s = h as f32 * area.max(1.0);
    Field { size: [w, h], data, length: total as f32 / h as f32, center: [cx / s, cy / s] }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn disc(alpha: bool) -> RgbaImage {
        RgbaImage::from_fn(300, 200, |x, y| {
            let inside = (x as f32 - 150.0).hypot(y as f32 - 100.0) < 50.0;
            let n = (x * 7 + y * 13) as u8 % 9;
            match (inside, alpha) {
                (true, _) => Rgba([220, 60 + n, 40, 255]),
                (false, true) => Rgba([0, 0, 0, 0]),
                (false, false) => Rgba([20 + n, 40, 90 + n, 255]),
            }
        })
    }

    #[test]
    fn a_clear_subject_is_outlined() {
        for alpha in [false, true] {
            let f = analyze(&disc(alpha));
            let at = |x: usize, y: usize| f.data[y * f.size[0] as usize + x];
            assert!(f.length > 0.0, "sujet manqué (transparence {alpha})");
            assert!((f.center[0] - 0.75).abs() < 0.03 && (f.center[1] - 0.5).abs() < 0.03, "{:?}", f.center);
            assert!((at(150, 100)[0] + 0.25).abs() < 0.03, "{}", at(150, 100)[0]);
            assert!((at(150, 20)[0] - 0.15).abs() < 0.03, "{}", at(150, 20)[0]);
            // Des côtés opposés du disque sont à des positions opposées du contour.
            let (a, b) = (at(150, 20), at(150, 180));
            assert!(a[1] * b[1] + a[2] * b[2] < -0.8);
        }
    }

    #[test]
    fn a_plain_image_has_no_subject() {
        let img = RgbaImage::from_fn(200, 120, |x, y| Rgba([(x / 2) as u8, y as u8, 80, 255]));
        assert_eq!(analyze(&img).length, 0.0);
    }

    /// Planche de contrôle : M36_IMAGES=<dossier> M36_SORTIE=<dossier>
    #[test]
    #[ignore = "demande un dossier d'images"]
    fn show_subjects() {
        let out = std::path::PathBuf::from(std::env::var("M36_SORTIE").unwrap());
        for (i, p) in crate::pictures::list(std::env::var("M36_IMAGES").unwrap().as_ref()).iter().enumerate()
        {
            let img = crate::pictures::load(p, 1600).unwrap();
            let t = std::time::Instant::now();
            let f = analyze(&img);
            println!("{i} {:?} {:.2} {} ms", f.size, f.length, t.elapsed().as_millis());
            let mut s = image::imageops::thumbnail(&img, f.size[0], f.size[1]);
            for (p, d) in s.pixels_mut().zip(&f.data) {
                if f.length > 0.0 && d[0].abs() < 0.008 {
                    *p = Rgba([0, 255, 90, 255]);
                } else if f.length == 0.0 || d[0] > 0.0 {
                    p.0 = [p[0] / 3, p[1] / 3, p[2] / 3, 255];
                }
            }
            s.save(out.join(format!("{i:02}.png"))).unwrap();
        }
    }
}
