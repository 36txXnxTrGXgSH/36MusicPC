//! Lettres pour la carte graphique : chaque lettre devient une carte des distances à son contour, tirée
//! des polices de Windows. Un contour, une lueur ou une épaisseur se calculent alors à toute taille.

use crate::photo::half;
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, MetadataProvider};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

/// Une police proposée. `weight` et `width` règlent une police variable ; `grow` épaissit chaque lettre,
/// en cadratins, ce qui arrondit ses angles ; `gap` écarte les lettres.
pub struct Face {
    pub name: &'static str,
    /// Dans l'ordre de préférence.
    files: &'static [&'static str],
    weight: f32,
    width: f32,
    grow: f32,
    gap: f32,
}

const fn face(name: &'static str, files: &'static [&'static str]) -> Face {
    Face { name, files, weight: 0.0, width: 100.0, grow: 0.0, gap: 0.02 }
}

/// Les réglages gardent le rang d'une police : les nouvelles s'ajoutent à la fin.
pub const FONTS: [Face; 18] = [
    face("Épaisse", &["seguibl.ttf", "ariblk.ttf"]),
    face("Affiche", &["impact.ttf", "seguibl.ttf"]),
    Face { weight: 600.0, ..face("Technique", &["bahnschrift.ttf", "segoeuib.ttf"]) },
    face("Ronde", &["comicbd.ttf", "LHANDW.TTF"]),
    face("Machine à écrire", &["courbd.ttf", "consolab.ttf"]),
    face("Livre", &["georgiab.ttf", "timesbd.ttf"]),
    face("Pinceau", &["segoescb.ttf", "segoeprb.ttf"]),
    face("Au feutre", &["Inkfree.ttf", "segoeprb.ttf"]),
    face("Console", &["consolab.ttf", "courbd.ttf"]),
    face("Mélange", &[]),
    Face { weight: 700.0, width: 75.0, ..face("Étroite", &["bahnschrift.ttf", "impact.ttf"]) },
    Face { weight: 300.0, gap: 0.09, ..face("Tube", &["bahnschrift.ttf", "segoeuil.ttf"]) },
    Face { weight: 500.0, grow: 0.052, gap: 0.04, ..face("Arrondie", &["bahnschrift.ttf", "segoeuib.ttf"]) },
    Face { grow: 0.007, ..face("Élégante", &["Gabriola.ttf", "segoesc.ttf"]) },
    face("Penchée", &["seguibli.ttf", "ariblk.ttf"]),
    face("Journal", &["framd.ttf", "arialbd.ttf"]),
    Face { gap: 0.05, ..face("Gravée", &["constanb.ttf", "georgiab.ttf"]) },
    face("Romantique", &["palabi.ttf", "georgiaz.ttf"]),
];
/// Rang de « Mélange » : chaque lettre prend une autre police.
pub const MIXED: usize = 9;

/// Police de la lettre `i` dans « Mélange ».
fn mixed(i: usize) -> usize {
    [0, 10, 16, 2, 17, 14, 5, 12, 1, 4, 15][i * 4 % 11]
}

/// Pour les lettres qu'une police n'a pas : latin, japonais et chinois, coréen, symboles.
const SPARE: [&str; 5] = ["seguibl.ttf", "arialbd.ttf", "YuGothB.ttc", "malgunbd.ttf", "seguisym.ttf"];

/// Lettres d'un mot, au plus, et lettres en réserve pour les effets qui brouillent le texte.
pub const MOST: usize = 32;
pub const EXTRAS: usize = 8;
const SCRAMBLE: &str = "#%&@X78?";
/// Marge autour d'une lettre dans sa case, en cadratins.
const PAD: f32 = 0.14;
const WIDEST: usize = 2048;

/// Une lettre : sa place dans le mot et sa case dans la planche.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glyph {
    /// Centre et demi-taille de la case, en cadratins depuis le milieu du mot, vers le bas.
    pub at: [f32; 4],
    /// Coin et taille de la case dans la planche, de 0 à 1.
    pub source: [f32; 4],
}

/// Un mot prêt à dessiner.
pub struct Sheet {
    pub id: u64,
    pub size: [u32; 2],
    /// Distances en cadratins, négatives dans la lettre, sur 16 bits.
    pub data: Vec<u16>,
    pub glyphs: Vec<Glyph>,
    /// Les dernières lettres, en réserve, ne sont pas dans le mot.
    pub extras: usize,
    /// Largeur et hauteur du mot, en cadratins.
    pub width: f32,
    pub height: f32,
    pub lines: usize,
    /// Où chercher la lettre la plus proche sans les essayer toutes.
    pub rows: Rows,
}

/// Par ligne : milieu, demi-hauteur, bord gauche, colonnes par cadratin ; puis la lettre la plus proche
/// du milieu de chaque colonne, un octet chacune.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Rows {
    rows: [[f32; 4]; ROWS],
    cols: [[u32; 4]; ROWS * COLS / 16],
}

/// Lignes d'un mot, au plus, et colonnes de repérage par ligne.
const ROWS: usize = 3;
const COLS: usize = 64;

impl Rows {
    fn new(glyphs: &[Glyph], ends: &[usize]) -> Self {
        let mut all = Self::default();
        let mut from = 0;
        for (row, end) in ends.iter().enumerate().take(ROWS) {
            let line = &glyphs[from..*end];
            let edge =
                |k: usize, s: f32| line.iter().map(move |g| s * g.at[k] + g.at[k + 2]).fold(-1e6, f32::max);
            let (left, right, top, bottom) = (-edge(0, -1.0), edge(0, 1.0), -edge(1, -1.0), edge(1, 1.0));
            let step = (right - left).max(0.01) / COLS as f32;
            all.rows[row] = [(top + bottom) * 0.5, (bottom - top) * 0.5, left, 1.0 / step];
            for c in 0..COLS {
                let x = left + (c as f32 + 0.5) * step;
                let to = |g: &Glyph| (x - g.at[0]).abs() - g.at[2];
                let near =
                    (0..line.len()).min_by(|a, b| to(&line[*a]).total_cmp(&to(&line[*b]))).unwrap_or(0);
                let at = row * COLS + c;
                all.cols[at / 16][at / 4 % 4] |= ((from + near) as u32) << (at % 4 * 8);
            }
            from = *end;
        }
        all
    }
}

type Point = [f32; 2];

#[derive(Default)]
struct Pen {
    at: Point,
    start: Point,
    lines: Vec<[Point; 2]>,
}

impl Pen {
    fn line(&mut self, to: Point) {
        if to != self.at {
            self.lines.push([self.at, to]);
        }
        self.at = to;
    }

    fn curve(&mut self, length: f32, f: impl Fn(f32) -> Point) {
        let steps = ((length * 26.0) as usize).clamp(3, 24);
        for i in 1..=steps {
            self.line(f(i as f32 / steps as f32));
        }
    }
}

fn far(a: Point, b: Point) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

// Le haut d'une police est en haut ; ici, y descend.
impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.close();
        (self.at, self.start) = ([x, -y], [x, -y]);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.line([x, -y]);
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let (a, c, b) = (self.at, [cx, -cy], [x, -y]);
        self.curve(far(a, c) + far(c, b), |t| {
            std::array::from_fn(|k| {
                let s = 1.0 - t;
                s * s * a[k] + 2.0 * s * t * c[k] + t * t * b[k]
            })
        });
    }
    fn curve_to(&mut self, c0: f32, c1: f32, d0: f32, d1: f32, x: f32, y: f32) {
        let (a, c, d, b) = (self.at, [c0, -c1], [d0, -d1], [x, -y]);
        self.curve(far(a, c) + far(c, d) + far(d, b), |t| {
            std::array::from_fn(|k| {
                let s = 1.0 - t;
                s * s * s * a[k] + 3.0 * s * s * t * c[k] + 3.0 * s * t * t * d[k] + t * t * t * b[k]
            })
        });
    }
    fn close(&mut self) {
        self.line(self.start);
    }
}

/// Tours du contour autour d'un point : non nul dans la lettre.
fn winding(lines: &[[Point; 2]], p: Point) -> i32 {
    lines
        .iter()
        .filter(|[a, b]| (a[1] <= p[1]) != (b[1] <= p[1]))
        .map(|[a, b]| {
            let x = a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if x <= p[0] { 0 } else { if b[1] > a[1] { 1 } else { -1 } }
        })
        .sum()
}

/// Un bord coupé partout où un autre le croise.
fn pieces([a, b]: [Point; 2], lines: &[[Point; 2]]) -> Vec<[Point; 2]> {
    let d = [b[0] - a[0], b[1] - a[1]];
    let mut cuts = vec![0.0, 1.0];
    for [p, q] in lines {
        let e = [q[0] - p[0], q[1] - p[1]];
        let area = d[0] * e[1] - d[1] * e[0];
        if area.abs() < 1e-9 {
            continue;
        }
        let v = [p[0] - a[0], p[1] - a[1]];
        let (t, u) = ((v[0] * e[1] - v[1] * e[0]) / area, (v[0] * d[1] - v[1] * d[0]) / area);
        if (0.001..0.999).contains(&t) && (-0.001..=1.001).contains(&u) {
            cuts.push(t);
        }
    }
    cuts.sort_by(f32::total_cmp);
    let at = |t: f32| [a[0] + d[0] * t, a[1] + d[1] * t];
    cuts.windows(2).filter(|w| w[1] - w[0] > 1e-4).map(|w| [at(w[0]), at(w[1])]).collect()
}

/// Dans une police faite de traits qui se recouvrent, les bords cachés à l'intérieur ne comptent pas.
fn visible(lines: &[[Point; 2]]) -> Vec<[Point; 2]> {
    let inside = |[a, b]: &[Point; 2]| {
        let l = far(*a, *b).max(1e-6);
        let n = [(b[1] - a[1]) / l * 0.0005, (a[0] - b[0]) / l * 0.0005];
        let m = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
        winding(lines, [m[0] + n[0], m[1] + n[1]]) != 0 && winding(lines, [m[0] - n[0], m[1] - n[1]]) != 0
    };
    let kept: Vec<_> = lines.iter().flat_map(|l| pieces(*l, lines)).filter(|l| !inside(l)).collect();
    if kept.is_empty() { lines.to_vec() } else { kept }
}

fn distance(p: Point, [a, b]: &[Point; 2]) -> f32 {
    let (d, v) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let t = ((v[0] * d[0] + v[1] * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-12)).clamp(0.0, 1.0);
    (v[0] - t * d[0]).powi(2) + (v[1] - t * d[1]).powi(2)
}

/// Une lettre dessinée : tous ses traits, ceux qui se voient, et son cadre en cadratins.
struct Shape {
    lines: Vec<[Point; 2]>,
    edges: Vec<[Point; 2]>,
    min: Point,
    max: Point,
    /// Épaisseur ajoutée tout autour, comprise dans le cadre.
    grow: f32,
}

impl Shape {
    fn new(lines: Vec<[Point; 2]>, grow: f32) -> Self {
        let edges = visible(&lines);
        let all = || lines.iter().flatten();
        let low = |k: usize| all().map(|p| p[k]).fold(f32::MAX, f32::min);
        let high = |k: usize| all().map(|p| p[k]).fold(f32::MIN, f32::max);
        let (min, max) = ([low(0) - grow, low(1) - grow], [high(0) + grow, high(1) + grow]);
        Self { min, max, edges, lines, grow }
    }

    /// Distances sur une grille de `w` par `h` points, `scale` par cadratin.
    fn field(&self, w: usize, h: usize, scale: f32) -> Vec<f32> {
        const BLOCK: usize = 16;
        let at = |x: f32, y: f32| [self.min[0] - PAD + x / scale, self.min[1] - PAD + y / scale];
        let mut out = vec![0.0; w * h];
        let mut near = Vec::new();
        for by in (0..h).step_by(BLOCK) {
            for bx in (0..w).step_by(BLOCK) {
                // Seuls les traits proches de ce carré peuvent être les plus proches d'un de ses points.
                let mid = at((bx + BLOCK / 2) as f32, (by + BLOCK / 2) as f32);
                let to = |l: &[Point; 2]| distance(mid, l).sqrt();
                let least = self.edges.iter().map(to).fold(f32::MAX, f32::min);
                let reach = least + 1.5 * BLOCK as f32 / scale;
                near.clear();
                near.extend(self.edges.iter().filter(|l| to(l) <= reach));
                for y in by..(by + BLOCK).min(h) {
                    for x in bx..(bx + BLOCK).min(w) {
                        let p = at(x as f32 + 0.5, y as f32 + 0.5);
                        out[y * w + x] = near.iter().map(|l| distance(p, l)).fold(f32::MAX, f32::min).sqrt();
                    }
                }
            }
        }
        let mut cross: Vec<(f32, i32)> = Vec::new();
        for y in 0..h {
            let line = at(0.0, y as f32 + 0.5)[1];
            cross.clear();
            for [a, b] in self.lines.iter().filter(|[a, b]| (a[1] <= line) != (b[1] <= line)) {
                let x = a[0] + (line - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
                cross.push((x, if b[1] > a[1] { 1 } else { -1 }));
            }
            cross.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (mut k, mut turns) = (0, 0);
            for x in 0..w {
                let here = at(x as f32 + 0.5, 0.0)[0];
                while k < cross.len() && cross[k].0 <= here {
                    turns += cross[k].1;
                    k += 1;
                }
                if turns != 0 {
                    out[y * w + x] = -out[y * w + x];
                }
            }
        }
        out.iter_mut().for_each(|d| *d -= self.grow);
        out
    }
}

/// Polices lues sur le disque, le temps de préparer un mot.
struct Library {
    dir: PathBuf,
    files: HashMap<&'static str, Option<Vec<u8>>>,
}

impl Library {
    fn new() -> Self {
        let root = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
        Self { dir: PathBuf::from(root).join("Fonts"), files: HashMap::new() }
    }

    /// Contour d'une lettre et son avance, dans la première police qui la connaît.
    fn shape(&mut self, face: &Face, c: char) -> Option<(Vec<[Point; 2]>, f32)> {
        for name in face.files.iter().chain(&SPARE) {
            let dir = &self.dir;
            let data = self.files.entry(name).or_insert_with(|| std::fs::read(dir.join(name)).ok());
            let Some(font) = data.as_ref().and_then(|d| FontRef::from_index(d, 0).ok()) else { continue };
            let Some(id) = font.charmap().map(c) else { continue };
            // Une police variable prend sa graisse et sa largeur ; les autres ignorent ces réglages.
            let axes = [("wght", face.weight), ("wdth", face.width)];
            let location = if face.weight > 0.0 { font.axes().location(axes) } else { Default::default() };
            let (size, place) = (Size::new(1.0), LocationRef::from(&location));
            let advance = font.glyph_metrics(size, place).advance_width(id).unwrap_or(0.5);
            let mut pen = Pen::default();
            let Some(outline) = font.outline_glyphs().get(id) else { continue };
            if outline.draw(DrawSettings::unhinted(size, place), &mut pen).is_ok() {
                pen.close();
                return Some((pen.lines, advance));
            }
        }
        None
    }
}

/// Coupe un texte en `most` lignes au plus, pour que les lettres soient les plus grandes possible.
fn split(text: &str, most: usize, width: impl Fn(&str) -> f32) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut best = (0.0, vec![words.join(" ")]);
    for count in 1..=words.len().min(most) {
        // Toutes les coupes possibles, en deux ou trois morceaux.
        for a in 1..=words.len() {
            for b in a..=words.len() {
                let cuts = [&words[..a], &words[a..b], &words[b..]];
                let lines: Vec<String> = cuts.iter().filter(|c| !c.is_empty()).map(|c| c.join(" ")).collect();
                if lines.len() != count {
                    continue;
                }
                let widest = lines.iter().map(|l| width(l)).fold(0.1, f32::max);
                let size = (1.7 / widest).min(0.42 / (0.72 + 0.95 * (count - 1) as f32));
                if size > best.0 * 1.12 {
                    best = (size, lines);
                }
            }
        }
    }
    best.1
}

/// Prépare un mot dans une police de `FONTS`, en `most` lignes au plus. `scramble` ajoute les lettres
/// de réserve. `None` si rien n'est dessinable.
pub fn build(text: &str, font: usize, most: usize, scramble: bool) -> Option<Sheet> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let mut fonts = Library::new();
    let face = |i: usize| &FONTS[if font == MIXED { mixed(i) } else { font.min(FONTS.len() - 1) }];
    let text: String = text.chars().filter(|c| !c.is_control()).take(MOST + 8).collect();
    let mut known: HashMap<(usize, char), Option<(usize, f32)>> = HashMap::new();
    let mut shapes: Vec<Shape> = Vec::new();
    let mut find = |i: usize, c: char, shapes: &mut Vec<Shape>| {
        let key = (if font == MIXED { mixed(i) } else { 0 }, c);
        *known.entry(key).or_insert_with(|| {
            let own = face(i);
            let (lines, advance) = fonts.shape(own, c)?;
            let advance = advance + 1.6 * own.grow + own.gap;
            if lines.is_empty() {
                return Some((usize::MAX, advance.max(0.2)));
            }
            shapes.push(Shape::new(lines, own.grow));
            Some((shapes.len() - 1, advance))
        })
    };
    let mut advance = |s: &str, shapes: &mut Vec<Shape>| -> f32 {
        s.chars().enumerate().filter_map(|(i, c)| find(i, c, shapes)).map(|g| g.1).sum()
    };
    let widths: HashMap<String, f32> =
        text.split_whitespace().map(|w| (w.to_string(), advance(w, &mut shapes))).collect();
    let lines = split(&text, most.clamp(1, ROWS), |l| {
        l.split(' ').filter_map(|w| widths.get(w)).map(|w| w + 0.28).sum::<f32>() - 0.28
    });
    let leading = 0.95;
    let mut places: Vec<(usize, Point)> = Vec::new();
    let mut width = 0.0f32;
    let mut ends = Vec::new();
    for (row, line) in lines.iter().enumerate() {
        let from = places.len();
        let mut x = 0.0;
        for (i, c) in line.chars().enumerate() {
            let Some((k, w)) = find(i, c, &mut shapes) else { continue };
            if k != usize::MAX && places.len() < MOST {
                places.push((k, [x, row as f32 * leading]));
            }
            x += w;
        }
        // Centrage sur ce qui se voit, pas sur les blancs des bords.
        let left = places.get(from).map_or(0.0, |p| p.1[0] + shapes[p.0].min[0]);
        let right = places[from..].last().map_or(0.0, |p| p.1[0] + shapes[p.0].max[0]);
        width = width.max(right - left);
        for p in &mut places[from..] {
            p.1[0] -= (left + right) * 0.5;
        }
        if places.len() > from {
            ends.push(places.len());
        }
    }
    if places.is_empty() {
        return None;
    }
    let top = places.iter().map(|p| p.1[1] + shapes[p.0].min[1]).fold(f32::MAX, f32::min);
    let bottom = places.iter().map(|p| p.1[1] + shapes[p.0].max[1]).fold(f32::MIN, f32::max);
    for p in &mut places {
        p.1[1] -= (top + bottom) * 0.5;
    }
    let mut extras = 0;
    if scramble {
        for (i, c) in SCRAMBLE.chars().enumerate() {
            if let Some((k, _)) = find(i, c, &mut shapes).filter(|g| g.0 != usize::MAX) {
                let s = &shapes[k];
                let mid = [(s.min[0] + s.max[0]) * -0.5, (s.min[1] + s.max[1]) * -0.5];
                places.push((k, mid));
                extras += 1;
            }
        }
    }

    // Un mot court s'affiche en plus grand : ses lettres sont plus fines.
    let scale: f32 = match places.len() - extras {
        0..=6 => 320.0,
        7..=12 => 256.0,
        _ => 192.0,
    };
    let cells: Vec<[usize; 2]> = shapes
        .iter()
        .map(|s| std::array::from_fn(|k| ((s.max[k] - s.min[k] + 2.0 * PAD) * scale).ceil() as usize))
        .collect();
    let (mut corners, mut x, mut y, mut tall, mut wide) = (Vec::new(), 0, 0, 0, 0);
    for [w, h] in &cells {
        if x + w > WIDEST {
            (x, y, tall) = (0, y + tall, 0);
        }
        corners.push([x, y]);
        x += w;
        tall = tall.max(*h);
        wide = wide.max(x);
    }
    let size = [wide.max(1), (y + tall).max(1)];
    let mut data = vec![half(1.0); size[0] * size[1]];
    let fields: Vec<Vec<f32>> = std::thread::scope(|s| {
        let work: Vec<_> = shapes
            .iter()
            .zip(&cells)
            .collect::<Vec<_>>()
            .chunks(shapes.len().div_ceil(3).max(1))
            .map(|part| {
                let part = part.to_vec();
                s.spawn(move || part.iter().map(|(s, [w, h])| s.field(*w, *h, scale)).collect::<Vec<_>>())
            })
            .collect();
        work.into_iter().flat_map(|w| w.join().unwrap_or_default()).collect()
    });
    for ((field, [w, _]), [cx, cy]) in fields.iter().zip(&cells).zip(&corners) {
        for (row, line) in field.chunks(*w).enumerate() {
            let from = (cy + row) * size[0] + cx;
            for (o, v) in data[from..from + w].iter_mut().zip(line) {
                *o = half(*v);
            }
        }
    }
    let glyphs: Vec<Glyph> = places
        .iter()
        .map(|(k, [x, y])| {
            let ([w, h], [cx, cy], s) = (cells[*k], corners[*k], &shapes[*k]);
            let hold = [w as f32 / scale * 0.5, h as f32 / scale * 0.5];
            let to = |v: usize, side: usize| v as f32 / size[side] as f32;
            Glyph {
                at: [x + s.min[0] - PAD + hold[0], y + s.min[1] - PAD + hold[1], hold[0], hold[1]],
                source: [to(cx, 0), to(cy, 1), to(w, 0), to(h, 1)],
            }
        })
        .collect();
    Some(Sheet {
        id: NEXT.fetch_add(1, Ordering::Relaxed),
        size: size.map(|v| v as u32),
        data,
        rows: Rows::new(&glyphs, &ends),
        glyphs,
        extras,
        width,
        height: bottom - top,
        lines: ends.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un carré de côté 1, avec un second carré qui le recouvre à moitié.
    fn squares() -> Vec<[Point; 2]> {
        let square = |x: f32| {
            let c = [[x, 0.0], [x + 1.0, 0.0], [x + 1.0, 1.0], [x, 1.0]];
            (0..4).map(move |i| [c[i], c[(i + 1) % 4]])
        };
        // Les bords du haut et du bas sont coupés en deux, comme le seraient des courbes.
        let cut = |[a, b]: [Point; 2]| {
            let m = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
            [[a, m], [m, b]]
        };
        square(0.0).chain(square(0.5)).flat_map(cut).collect()
    }

    #[test]
    fn distances_are_exact_and_hidden_edges_vanish() {
        let s = Shape::new(squares(), 0.0);
        assert_eq!((s.min, s.max), ([0.0, 0.0], [1.5, 1.0]));
        let (scale, w, h) = (64.0, 114, 82);
        let f = s.field(w, h, scale);
        let at = |x: f32, y: f32| f[((y + PAD) * scale) as usize * w + ((x + PAD) * scale) as usize];
        // Au milieu, là où les deux carrés se recouvrent, seul le bord de l'ensemble compte.
        assert!((at(0.75, 0.5) + 0.5).abs() < 0.02, "{}", at(0.75, 0.5));
        assert!((at(-0.08, 0.5) - 0.08).abs() < 0.02 && at(0.25, 0.1) < -0.08);
    }

    #[test]
    fn a_word_is_laid_out_and_centred() {
        let s = build("AMOUR", 0, 3, false).unwrap();
        assert_eq!((s.glyphs.len(), s.lines, s.extras), (5, 1, 0));
        assert!(s.width > 2.0 && s.height > 0.5 && s.height < 1.0, "{} {}", s.width, s.height);
        let ink = |g: &Glyph| [g.at[0] - g.at[2] + PAD, g.at[0] + g.at[2] - PAD];
        let (left, right) = (ink(&s.glyphs[0])[0], ink(&s.glyphs[4])[1]);
        assert!((left + right).abs() < 0.02, "{left} {right}");
        assert!(s.glyphs.windows(2).all(|g| g[1].at[0] > g[0].at[0]));
        assert_eq!(s.data.len(), (s.size[0] * s.size[1]) as usize);
        assert!(s.data.iter().any(|v| v >> 15 == 1), "aucun point dans une lettre");
    }

    #[test]
    fn long_texts_break_and_odd_ones_are_safe() {
        let s = build("une phrase vraiment longue", 5, 3, false).unwrap();
        assert!(s.lines > 1);
        assert_eq!(build("une phrase vraiment longue", 5, 1, false).unwrap().lines, 1);
        // Au milieu de chaque lettre, sa ligne et sa colonne la désignent, elle ou sa voisine.
        for (i, g) in s.glyphs.iter().enumerate() {
            let row = (0..s.lines)
                .min_by(|a, b| {
                    let to = |r: &usize| (s.rows.rows[*r][0] - g.at[1]).abs();
                    to(a).total_cmp(&to(b))
                })
                .unwrap();
            let r = s.rows.rows[row];
            let at = row * COLS + (((g.at[0] - r[2]) * r[3]) as usize).min(COLS - 1);
            let found = s.rows.cols[at / 16][at / 4 % 4] >> (at % 4 * 8) & 255;
            assert!(found.abs_diff(i as u32) <= 1, "lettre {i} : {found}");
        }
        assert_eq!(build("GO", 1, 3, true).unwrap().extras, EXTRAS);
        assert!(build("", 0, 3, false).is_none() && build("   ", 0, 3, false).is_none());
        assert!(build("\u{0}\u{7}", 0, 3, false).is_none());
        let many = build(&"mot ".repeat(60), 0, 3, false).unwrap();
        assert!(many.glyphs.len() <= MOST);
        for (font, face) in FONTS.iter().enumerate() {
            assert!(build("Été 東京", font, 3, false).is_some(), "{}", face.name);
        }
    }

    /// `M36_SORTIE=dossier` : les distances en image, et le temps passé.
    #[test]
    #[ignore = "produit des images"]
    fn letters_in_pictures() {
        let Some(out) = std::env::var_os("M36_SORTIE").map(PathBuf::from) else { return };
        for (font, Face { name, .. }) in FONTS.iter().enumerate() {
            let at = std::time::Instant::now();
            let s = build("Rythme Été", font, 3, false).unwrap();
            println!("{name} : {} ms, {:?}, {} lignes", at.elapsed().as_millis(), s.size, s.lines);
            let img = image::GrayImage::from_fn(s.size[0], s.size[1], |x, y| {
                let v = s.data[(y * s.size[0] + x) as usize];
                image::Luma([if v >> 15 == 1 { 255 } else { 40 }])
            });
            img.save(out.join(format!("lettres-{font}.png"))).unwrap();
        }
    }

    /// Dans toutes les polices, une lettre est dehors sur les bords de son cadre, et la distance ne
    /// saute jamais plus qu'un pas d'un point à son voisin : ni trait parasite, ni bord oublié.
    #[test]
    fn fields_have_no_seam() {
        let mut fonts = Library::new();
        let mut wrong = Vec::new();
        for face in FONTS.iter().filter(|f| !f.files.is_empty()) {
            let name = face.name;
            for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZÉÈÀÇ0123456789@&?!aeglmrst".chars() {
                let Some((lines, _)) = fonts.shape(face, c) else { continue };
                let (shape, scale) = (Shape::new(lines, face.grow), 96.0);
                let [w, h] =
                    [0, 1].map(|k| ((shape.max[k] - shape.min[k] + 2.0 * PAD) * scale).ceil() as usize);
                let f = shape.field(w, h, scale);
                let at = |x: usize, y: usize| f[y * w + x];
                let border = (0..h).any(|y| at(0, y) < 0.0 || at(w - 1, y) < 0.0);
                let jump = (0..h).flat_map(|y| (1..w).map(move |x| (x, y))).find(|&(x, y)| {
                    (at(x, y) - at(x - 1, y)).abs() > 1.6 / scale
                        || y > 0 && (at(x, y) - at(x, y - 1)).abs() > 1.6 / scale
                });
                if border || jump.is_some() {
                    wrong.push(format!("{name} {c} : bord {border}, saut {jump:?} sur {w}x{h}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{} : {:#?}", wrong.len(), &wrong[..wrong.len().min(40)]);
    }
}
