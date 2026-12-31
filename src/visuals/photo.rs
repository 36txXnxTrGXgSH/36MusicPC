//! Photo prête pour la carte graphique : réductions successives et silhouette du sujet.

use crate::film::{Film, Still};
use crate::subject::{self, Field};
use crate::{mix, pictures};
use egui::Color32;
use image::RgbaImage;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub struct Photo {
    pub id: u64,
    /// Du plus grand au plus petit, chaque niveau deux fois plus petit que le précédent.
    pub levels: Vec<RgbaImage>,
    pub field: Field,
    pub dominant: Color32,
    /// Suite de l'image, si elle est animée.
    film: Option<Mutex<Film>>,
}

/// Plus grand côté d'une image fixe, et d'une image animée : celle-ci est renvoyée sans cesse à la
/// carte graphique.
const LARGEST: u32 = 2560;
const LARGEST_FILM: u32 = 1280;

impl Photo {
    pub fn load(path: &Path) -> Option<Self> {
        let film = Film::open(path, |img| {
            let big = img.width().max(img.height()) > LARGEST_FILM;
            let img = if big {
                image::DynamicImage::from(img).thumbnail(LARGEST_FILM, LARGEST_FILM).to_rgba8()
            } else {
                img
            };
            levels(flatten(img))
        });
        let Some((film, first)) = film else { return Some(Self::new(pictures::load(path, LARGEST)?)) };
        // Le contour du sujet est celui de la première image.
        Some(Self { film: Some(Mutex::new(film)), ..Self::new(first.levels[0].clone()) })
    }

    /// Image suivante d'une animation, quand son tour arrive.
    pub fn step(&self, dt: f32) -> Option<Arc<Still>> {
        self.film.as_ref()?.lock().unwrap_or_else(|e| e.into_inner()).step(dt)
    }

    pub fn new(img: RgbaImage) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let field = subject::analyze(&img);
        let img = flatten(img);
        let dominant = pictures::dominant(img.pixels().step_by(7).map(|p| [p[0], p[1], p[2]]));
        Self { id: NEXT.fetch_add(1, Ordering::Relaxed), levels: levels(img), field, dominant, film: None }
    }

    pub fn aspect(&self) -> f32 {
        self.levels[0].width() as f32 / self.levels[0].height() as f32
    }
}

/// Vignettes d'une pile, et leur côté.
pub const PILE: u32 = 16;
pub const TILE: u32 = 1024;

/// Une vignette carrée et ses réductions, avec sa place dans la pile.
type Square = (u32, Vec<RgbaImage>);

/// Vignettes du dossier, pour les effets qui montrent plusieurs images à la fois. Elles ne vivent
/// que sur la carte graphique : une fois envoyées, elles ne prennent plus de mémoire ici.
#[derive(Default)]
pub struct Pile {
    pub id: u64,
    waiting: Mutex<Vec<Square>>,
    ready: AtomicU32,
    lost: AtomicBool,
}

impl Pile {
    /// Lit seize images réparties dans le dossier, à partir de la `first`. La lecture s'arrête
    /// d'elle-même quand la pile n'est plus utilisée.
    pub fn open(files: &[PathBuf], first: usize) -> Arc<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let pile = Arc::new(Self { id: NEXT.fetch_add(1, Ordering::Relaxed), ..Default::default() });
        let step = (files.len() / PILE as usize).max(1);
        let list: Vec<_> =
            files.iter().cycle().skip(first).step_by(step).take(files.len()).cloned().collect();
        let weak = Arc::downgrade(&pile);
        std::thread::spawn(move || {
            let mut found = 0;
            // Un dossier de moins de seize images les répète.
            for path in list.iter().cycle().take(list.len().max(PILE as usize) * 2) {
                let Some(pile) = weak.upgrade().filter(|_| found < PILE) else { return };
                if let Some(img) = pictures::load(path, TILE * 2) {
                    pile.add(found, &flatten(img));
                    found += 1;
                    pile.ready.store(found, Ordering::Release);
                }
            }
        });
        pile
    }

    fn add(&self, place: u32, img: &RgbaImage) {
        let small = square(img);
        self.waiting.lock().unwrap_or_else(|e| e.into_inner()).push((place, small));
    }

    /// Une image qui vient de quitter l'écran remplace une vignette.
    pub fn renew(self: &Arc<Self>, place: u32, photo: Arc<Photo>) {
        if self.ready() == PILE {
            let pile = self.clone();
            std::thread::spawn(move || {
                let big = |l: &&RgbaImage| l.width().min(l.height()) >= TILE;
                let level = photo.levels.iter().rev().find(big).unwrap_or(&photo.levels[0]);
                pile.add(place % PILE, level);
            });
        }
    }

    pub fn ready(&self) -> u32 {
        self.ready.load(Ordering::Acquire)
    }

    pub(crate) fn take(&self) -> Vec<Square> {
        std::mem::take(&mut *self.waiting.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// La carte graphique n'a plus ces vignettes : il faut une nouvelle pile.
    pub(crate) fn lose(&self) {
        self.lost.store(true, Ordering::Release);
    }

    pub fn is_lost(&self) -> bool {
        self.lost.load(Ordering::Acquire)
    }
}

/// Le milieu d'une image, carré, et ses réductions. Une image en hauteur est prise un peu plus
/// haut : les visages y sont.
fn square(img: &RgbaImage) -> Vec<RgbaImage> {
    let (w, h) = img.dimensions();
    let side = w.min(h).max(1);
    let part = image::imageops::crop_imm(img, (w - side) / 2, (h - side) / 3, side, side).to_image();
    let kind = image::imageops::FilterType::Triangle;
    let mut levels = levels(image::imageops::resize(&part, TILE, TILE, kind));
    // Tous les niveaux jusqu'au point unique : la texture les attend.
    while levels.last().is_some_and(|l| l.width() > 1) {
        let last = &levels[levels.len() - 1];
        levels.push(image::imageops::thumbnail(last, last.width() / 2, last.height() / 2));
    }
    levels
}

/// Une image détourée se pose sur un fond sombre.
fn flatten(mut img: RgbaImage) -> RgbaImage {
    for p in img.pixels_mut().filter(|p| p[3] < 255) {
        let a = f32::from(p[3]) / 255.0;
        for (c, b) in p.0.iter_mut().zip([22.0, 22.0, 30.0]) {
            *c = (f32::from(*c) * a + b * (1.0 - a)) as u8;
        }
        p[3] = 255;
    }
    img
}

/// L'image puis ses réductions de moitié.
fn levels(img: RgbaImage) -> Vec<RgbaImage> {
    let mut levels = vec![img];
    while let Some((w, h)) = levels.last().map(|l| l.dimensions()).filter(|(w, h)| *w.min(h) >= 8) {
        let next = image::imageops::thumbnail(&levels[levels.len() - 1], w / 2, h / 2);
        levels.push(next);
    }
    levels
}

/// Deux couleurs lumineuses tirées d'une image, même très sombre.
pub fn pair(c: Color32) -> [Color32; 2] {
    let max = f32::from(c.r().max(c.g()).max(c.b())).max(1.0);
    if (max - f32::from(c.r().min(c.g()).min(c.b()))) / max < 0.12 {
        // Image grise : un bleu glacé et un doré se voient là où du blanc se perdrait.
        return [Color32::from_rgb(120, 200, 255), Color32::from_rgb(255, 196, 120)];
    }
    let vivid = |v: u8| ((f32::from(v) / max).powf(1.4) * 255.0) as u8;
    let a = Color32::from_rgb(vivid(c.r()), vivid(c.g()), vivid(c.b()));
    // Voisine sur le cercle des teintes : contraste sans discordance.
    let b = Color32::from_rgb(a.b(), a.r(), a.g());
    [a, mix(a, b, 0.55)]
}

/// Nombre à virgule sur 16 bits ; les valeurs minuscules deviennent zéro.
pub fn half(v: f32) -> u16 {
    let b = v.to_bits();
    let sign = (b >> 16 & 0x8000) as u16;
    let e = (b >> 23 & 0xff) as i32 - 112;
    match e {
        ..=0 => sign,
        31.. => sign | 0x7bff,
        _ => sign | (e as u16) << 10 | (b >> 13 & 0x3ff) as u16,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Une photo claire, et un personnage sombre debout au milieu.
    pub fn standing() -> Photo {
        Photo::new(RgbaImage::from_fn(1280, 720, |x, y| {
            let body = x.abs_diff(640) < 110 && y > 230;
            let head = x.abs_diff(640).pow(2) + y.abs_diff(170).pow(2) < 90 * 90;
            image::Rgba(if body || head { [30, 20, 24, 255] } else { [190, 205, 220, 255] })
        }))
    }

    #[test]
    fn half_floats_and_levels() {
        assert_eq!((half(1.0), half(-2.0), half(0.0), half(0.5)), (0x3c00, 0xc000, 0, 0x3800));
        let p = Photo::new(RgbaImage::from_pixel(400, 100, image::Rgba([10, 60, 20, 255])));
        assert_eq!(p.aspect(), 4.0);
        assert!(p.levels.len() >= 4 && p.levels[1].dimensions() == (200, 50));
        assert!(pair(p.dominant)[0].g() > 200);
        assert!(p.step(9.0).is_none());
    }

    #[test]
    fn a_pile_fills_itself_from_a_small_folder() {
        let d = tempfile::tempdir().unwrap();
        let files: Vec<PathBuf> = (0..3u8)
            .map(|i| {
                let path = d.path().join(format!("{i}.png"));
                RgbaImage::from_pixel(60, 90, image::Rgba([i * 90, 40, 20, 255])).save(&path).unwrap();
                path
            })
            .chain([d.path().join("absente.png")])
            .collect();
        let pile = Pile::open(&files, 1);
        let mut got = Vec::new();
        for _ in 0..4000 {
            got.extend(pile.take());
            if pile.ready() == PILE {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        got.extend(pile.take());
        assert_eq!(got.iter().map(|g| g.0).collect::<Vec<_>>(), (0..PILE).collect::<Vec<_>>());
        assert!(got.iter().all(|g| g.1.len() == 11 && g.1[0].dimensions() == (TILE, TILE)));
        let reds: std::collections::BTreeSet<u8> = got.iter().map(|g| g.1[0].get_pixel(9, 9)[0]).collect();
        assert_eq!(reds.len(), 3);
        // Une fois prises, les vignettes ne restent pas en mémoire.
        assert!(pile.take().is_empty() && !pile.is_lost());
        // Un dossier sans image lisible ne tourne pas sans fin.
        let none = Pile::open(&[d.path().join("absente.png")], 0);
        std::thread::sleep(std::time::Duration::from_millis(30));
        assert_eq!((none.ready(), Arc::strong_count(&none)), (0, 1));
        assert_eq!(Pile::open(&[], 0).ready(), 0);
    }

    #[test]
    fn an_animated_picture_moves() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("a.gif");
        crate::film::tests::gif(&path, 6, 40);
        let p = Photo::load(&path).unwrap();
        let next = (0..2000).find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(1));
            p.step(0.01)
        });
        let next = next.unwrap();
        // Mêmes tailles à tous les niveaux : la texture se remplit sans être recréée.
        let sizes = |l: &[RgbaImage]| l.iter().map(|x| x.dimensions()).collect::<Vec<_>>();
        assert_eq!(sizes(&next.levels), sizes(&p.levels));
        assert_ne!(next.levels[0], p.levels[0]);
    }
}
