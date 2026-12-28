//! Toile en gros pixels et personnages, dessinés pour ce lecteur.

use egui::Color32;

pub const INK: Color32 = c(0x1c1630);

pub const fn c(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub struct Canvas {
    pub w: i32,
    pub h: i32,
    pub px: Vec<Color32>,
    /// Lumière du moment, sur 256 : elle teinte tout ce qui est dessiné.
    pub tint: [u16; 3],
}

/// Plein jour : les couleurs telles quelles.
pub const PLAIN: [u16; 3] = [256; 3];

impl Canvas {
    pub fn new(w: usize, h: usize) -> Self {
        Self { w: w as i32, h: h as i32, px: vec![Color32::TRANSPARENT; w * h], tint: PLAIN }
    }

    fn lit(&self, color: Color32) -> Color32 {
        if self.tint == PLAIN {
            return color;
        }
        let [r, g, b] = [(color.r(), 0), (color.g(), 1), (color.b(), 2)]
            .map(|(v, i)| ((u32::from(v) * u32::from(self.tint[i])) >> 8).min(255) as u8);
        Color32::from_rgb(r, g, b)
    }

    /// Dessine sans la teinte du moment : ce qui éclaire par soi-même.
    pub fn glow(&mut self, f: impl FnOnce(&mut Self)) {
        let tint = std::mem::replace(&mut self.tint, PLAIN);
        f(self);
        self.tint = tint;
    }

    /// Éclaire un point déjà dessiné.
    pub fn shine(&mut self, x: i32, y: i32, color: Color32, k: f32) {
        if (0..self.w).contains(&x) && (0..self.h).contains(&y) {
            let p = &mut self.px[(y * self.w + x) as usize];
            *p = crate::mix(*p, color, k);
        }
    }

    pub fn dot(&mut self, x: i32, y: i32, color: Color32) {
        if (0..self.w).contains(&x) && (0..self.h).contains(&y) {
            self.px[(y * self.w + x) as usize] = self.lit(color);
        }
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Color32) {
        let color = self.lit(color);
        let (a, b) = (x.clamp(0, self.w), (x + w).clamp(0, self.w));
        for y in y.clamp(0, self.h)..(y + h).clamp(0, self.h) {
            let row = (y * self.w) as usize;
            if a < b {
                self.px[row + a as usize..row + b as usize].fill(color);
            }
        }
    }

    /// Rectangle cerné.
    pub fn frame(&mut self, x: i32, y: i32, w: i32, h: i32, color: Color32) {
        self.rect(x, y, w, h, INK);
        self.rect(x + 1, y + 1, w - 2, h - 2, color);
    }

    pub fn disc(&mut self, x: i32, y: i32, r: i32, color: Color32) {
        for dy in -r..=r {
            let half = f64::from(r * r + r - dy * dy).max(0.0).sqrt() as i32;
            self.rect(x - half, y + dy, half * 2 + 1, 1, color);
        }
    }

    /// Dégradé tramé, comme sur les vieilles consoles.
    pub fn sky(&mut self, top: Color32, bottom: Color32) {
        const STEPS: i32 = 14;
        for y in 0..self.h {
            let k = y * STEPS * 4 / self.h.max(1);
            let (step, part) = (k / 4, k % 4);
            let color = |s: i32| crate::mix(top, bottom, s as f32 / STEPS as f32);
            let (a, b) = (color(step), color((step + 1).min(STEPS)));
            let row = &mut self.px[(y * self.w) as usize..((y + 1) * self.w) as usize];
            row.fill(a);
            // La trame se densifie en approchant de la bande suivante.
            let every = [0, 4, 2, 2][part as usize];
            if every > 0 && (part == 3 || y % 2 == 0) {
                row.iter_mut().skip((y % 2) as usize).step_by(every).for_each(|p| *p = b);
            }
        }
    }

    /// Dessin posé par son coin haut gauche, écrasé ou retourné à volonté.
    pub fn sprite(&mut self, s: &[&str], x: i32, y: i32, look: &Look<'_>) {
        let (w, h) = (s.first().map_or(0, |r| r.len()) as i32, s.len() as i32);
        let (ow, oh) = ((w as f32 * look.wide).round() as i32, (h as f32 * look.tall).round() as i32);
        for j in 0..oh {
            let row = s[(j * h / oh.max(1)) as usize].as_bytes();
            for i in 0..ow {
                let u = (i * w / ow.max(1)) as usize;
                let u = if look.flip { w as usize - 1 - u } else { u };
                let k = row.get(u).copied().unwrap_or(b'.');
                if k != b'.' {
                    self.dot(x + i + (w - ow) / 2, y + j + h - oh, (look.ink)(k));
                }
            }
        }
    }
}

/// Façon de poser un dessin.
pub struct Look<'a> {
    pub ink: &'a dyn Fn(u8) -> Color32,
    pub wide: f32,
    pub tall: f32,
    pub flip: bool,
}

/// Couleurs communes ; `main` habille le héros, `skin` teinte la créature.
pub fn ink(k: u8, main: Color32) -> Color32 {
    match k {
        b'K' => INK,
        b'H' => c(0x5a3f8f),
        b'h' => c(0x8c6fd0),
        b'S' => c(0xf6cfa4),
        b's' => c(0xd99a6c),
        b'O' => c(0xff5d5d),
        b'W' => c(0xffffff),
        b'C' => main,
        b'c' => crate::mix(main, INK, 0.35),
        b'P' => c(0x3b62b5),
        b'p' => c(0x2a4585),
        b'B' => c(0xa35a2f),
        b'b' => c(0x7a3f22),
        b'Y' => c(0xffcf3f),
        b'y' => c(0xe0912a),
        b'V' => c(0x8f56d8),
        b'v' => c(0x6a3aa8),
        b'G' => c(0x54c45a),
        _ => Color32::TRANSPARENT,
    }
}

const HEAD: [&str; 10] = [
    "....KKKKKK......",
    "...KHHHHHHKK....",
    "..KHhhHHHHHHK...",
    "..KHhHHHHHHHHK..",
    ".KOOKHHHSSSHHK..",
    ".KOWOKHSSKSKSK..",
    ".KOWOKSSSKSKSK..",
    ".KOOOKSSSSSSSK..",
    "..KKKSSSSSsSK...",
    "...KKKSSSSKK....",
];

/// Héros : course en trois images, puis saut.
pub fn hero(pose: usize) -> Vec<&'static str> {
    let rest: &[&str] = match pose {
        0 => &[
            "..KCCCKKKKCK....",
            ".KCCCCCCCCCKK...",
            ".KcCCCCcCCKSSK..",
            "..KcCCCcCKKSSK..",
            "..KKccccKK.KK...",
            "..KPPPPPPPK.....",
            ".KPPPPKPPPPK....",
            ".KPPKK.KKPPPK...",
            "KBBK.....KBBBK..",
            "KBBBK....KBBK...",
            ".KKK......KK....",
        ],
        1 => &[
            "..KCCCKKKKCK....",
            "..KCCCCCCCCK....",
            "..KcCCSSCCCK....",
            "..KcCCSSCCK.....",
            "...KcccccK......",
            "...KPPPPPPK.....",
            "...KPPPPPPK.....",
            "....KPPPPK......",
            "....KBBBBK......",
            "....KBBBBBK.....",
            ".....KKKKK......",
        ],
        2 => &[
            "..KCCCKKKKCK....",
            ".KCCCCCCCCCK....",
            "KSSCCCCcCCCK....",
            "KSSKcCCcCCK.....",
            ".KKKccccKK......",
            "..KPPPPPPPK.....",
            "..KPPPKPPPK.....",
            ".KPPPK.KPPPK....",
            ".KBBK...KBBK....",
            ".KBBBK..KBBBK...",
            "..KKK....KKK....",
        ],
        _ => &[
            "..KCCCKKKKCKSSK.",
            ".KCCCCCCCCCCSSK.",
            ".KcCCCCcCCCCKK..",
            "..KcCCCcCCKK....",
            "..KKccccKK......",
            "..KPPPPPPPKKK...",
            ".KPPPPPPPPPBBK..",
            "KBBKPPPKKPPBBK..",
            "KBBBKKK..KKKK...",
            ".KKK............",
            "................",
        ],
    };
    HEAD.iter().chain(rest).copied().collect()
}

/// Métronome sur pattes : deux pas.
pub const FOE: [[&str; 16]; 2] = [
    [
        ".......KK.......",
        "......KYYK......",
        ".....KYYYYK.....",
        ".....KYYYYK.....",
        "....KYYYYYYK....",
        "....KWWKYWWK....",
        "...KYWKKYWKKK...",
        "...KYWWWYWWWK...",
        "..KYYYYYYYYYYK..",
        "..KYYKKKKKKYYK..",
        ".KYYYYYYYYYYYYK.",
        ".KbbbbbbbbbbbbK.",
        ".KKKKKKKKKKKKKK.",
        "..KBBK....KBBK..",
        ".KBBBK....KBBBK.",
        ".KKKK......KKKK.",
    ],
    [
        ".......KK.......",
        "......KYYK......",
        ".....KYYYYK.....",
        ".....KYYYYK.....",
        "....KYYYYYYK....",
        "....KWWKYWWK....",
        "...KYWKKYWKKK...",
        "...KYWWWYWWWK...",
        "..KYYYYYYYYYYK..",
        "..KYYKKKKKKYYK..",
        ".KYYYYYYYYYYYYK.",
        ".KbbbbbbbbbbbbK.",
        ".KKKKKKKKKKKKKK.",
        "....KBBKKBBK....",
        "...KBBBKKBBBK...",
        "...KKKK..KKKK...",
    ],
];

/// Croche volante : ailes hautes, ailes basses.
pub const FLYER: [[&str; 10]; 2] = [
    [
        "K..............K",
        "KK....KKKK....KK",
        "KVK..KVVVVK..KVK",
        "KVVKKVVVVVVKKVVK",
        "KvVVVWKVVWKVVVvK",
        ".KvVVWKVVWKVVvK.",
        "..KKVVVVVVVVKK..",
        "....KVKKKKVK....",
        ".....KKVVKK.....",
        ".......KK.......",
    ],
    [
        "......KKKK......",
        ".....KVVVVK.....",
        "..KKKVVVVVVKKK..",
        ".KVVVWKVVWKVVVK.",
        "KVVVVWKVVWKVVVVK",
        "KVvKVVVVVVVVKvVK",
        "KvK.KVKKKKVK.KvK",
        "KK...KKVVKK...KK",
        "K......KK......K",
        "................",
    ],
];

pub const NOTE: [&str; 11] = [
    "....KKKKK.",
    "....KYYYYK",
    "....KYWYYK",
    "....KYKKYK",
    "....KYK.KK",
    "....KYK...",
    ".KKKKYK...",
    "KYYYYYK...",
    "KYWYYyK...",
    "KYYYyK....",
    ".KKKK.....",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawings_are_rectangles_of_known_colors() {
        let check = |name: &str, s: &[&str]| {
            let w = s[0].len();
            for (i, row) in s.iter().enumerate() {
                assert_eq!(row.len(), w, "{name}, ligne {i}");
                let known = |b: u8| b == b'.' || ink(b, c(0xff0000)) != Color32::TRANSPARENT;
                assert!(row.bytes().all(known), "{name}, ligne {i} : {row}");
            }
        };
        (0..4).for_each(|i| check("héros", &hero(i)));
        FOE.iter().for_each(|s| check("métronome", s));
        FLYER.iter().for_each(|s| check("croche", s));
        check("note", &NOTE);
    }

    #[test]
    fn nothing_is_drawn_outside_the_canvas() {
        let mut a = Canvas::new(20, 10);
        a.rect(-5, -5, 100, 100, INK);
        a.disc(0, 0, 40, c(0xffffff));
        a.disc(300, -40, 5, INK);
        let look = Look { ink: &|k| ink(k, INK), wide: 1.0, tall: 0.5, flip: true };
        a.sprite(&NOTE, -4, 5, &look);
        assert_eq!(a.px.len(), 200);
    }
}
