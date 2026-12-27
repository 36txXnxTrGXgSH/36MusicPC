//! Images animées : GIF, WebP et PNG animés.
//!
//! Un fil décode quelques images d'avance puis attend : une longue animation ne remplit pas la
//! mémoire, et une animation masquée ne coûte rien. Une courte est gardée entière.

use image::codecs::gif::GifDecoder;
use image::codecs::png::PngDecoder;
use image::codecs::webp::WebPDecoder;
use image::{AnimationDecoder, Frames, ImageDecoder, ImageFormat, ImageReader, RgbaImage};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};

/// Images prêtes d'avance.
const AHEAD: usize = 4;
/// Mémoire au-dessous de laquelle l'animation est gardée entière.
const KEPT: usize = 64 << 20;

/// Une image de l'animation et ses réductions.
pub struct Still {
    pub levels: Vec<RgbaImage>,
    /// Durée d'affichage, en secondes.
    pub secs: f32,
}

pub struct Film {
    rx: Receiver<Arc<Still>>,
    left: f32,
    /// L'image suivante n'était pas prête : le temps attend avec elle.
    waiting: bool,
}

impl Film {
    /// Ouvre une image animée ; rend aussi sa première image. `None` si elle ne bouge pas.
    /// `prepare` transforme chaque image décodée en niveaux prêts à envoyer.
    pub fn open(
        path: &Path,
        prepare: impl Fn(RgbaImage) -> Vec<RgbaImage> + Send + 'static,
    ) -> Option<(Self, Arc<Still>)> {
        // Deux images suffisent à savoir qu'elle bouge.
        if frames(path)?.take(2).filter(Result::is_ok).count() < 2 {
            return None;
        }
        let (tx, rx) = sync_channel(AHEAD);
        let path = path.to_path_buf();
        std::thread::Builder::new()
            .name("animation".into())
            .spawn(move || play(&path, &prepare, &tx))
            .ok()?;
        let first = rx.recv().ok()?;
        Some((Self { rx, left: first.secs, waiting: false }, first))
    }

    /// Fait avancer le temps ; rend l'image à montrer si elle change. Un décodage en retard
    /// ralentit l'animation au lieu de sauter des images.
    pub fn step(&mut self, dt: f32) -> Option<Arc<Still>> {
        if !std::mem::take(&mut self.waiting) {
            self.left -= dt;
        }
        let mut shown = None;
        while self.left <= 0.0 {
            match self.rx.try_recv() {
                Ok(s) => {
                    self.left += s.secs;
                    shown = Some(s);
                }
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => {
                    (self.left, self.waiting) = (0.0, true);
                    break;
                }
            }
        }
        shown
    }
}

/// Images d'un fichier animé, déjà superposées.
pub(crate) fn frames(path: &Path) -> Option<Frames<'static>> {
    let r: ImageReader<BufReader<File>> = ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    let format = r.format()?;
    let r = r.into_inner();
    /// Plus grand qu'un écran 8K : l'image reste fixe, au lieu de remplir la mémoire à chaque trame.
    fn fits(d: &impl ImageDecoder) -> bool {
        let (w, h) = d.dimensions();
        u64::from(w) * u64::from(h) <= 40_000_000
    }
    match format {
        ImageFormat::Gif => Some(GifDecoder::new(r).ok().filter(fits)?.into_frames()),
        ImageFormat::WebP => {
            let d = WebPDecoder::new(r).ok().filter(fits)?;
            d.has_animation().then(|| d.into_frames())
        }
        ImageFormat::Png => {
            let d = PngDecoder::new(r).ok().filter(fits)?;
            if d.is_apng().ok()? { Some(d.apng().ok()?.into_frames()) } else { None }
        }
        _ => None,
    }
}

fn play(path: &Path, prepare: &dyn Fn(RgbaImage) -> Vec<RgbaImage>, tx: &SyncSender<Arc<Still>>) {
    let mut kept = Some(Vec::new());
    let mut size = 0;
    loop {
        let Some(all) = frames(path) else { return };
        let mut n = 0;
        for f in all {
            // Une fin abîmée n'empêche pas de montrer le début.
            let Ok(f) = f else { break };
            let (num, den) = f.delay().numer_denom_ms();
            let ms = num as f32 / den.max(1) as f32;
            // Comme les navigateurs : une durée nulle ou minuscule vaut un dixième de seconde.
            let secs = if ms <= 10.0 { 0.1 } else { ms / 1000.0 };
            let s = Arc::new(Still { levels: prepare(f.into_buffer()), secs });
            size += s.levels.iter().map(|l| l.as_raw().len()).sum::<usize>();
            if size > KEPT {
                kept = None;
            }
            if let Some(k) = &mut kept {
                k.push(s.clone());
            }
            if tx.send(s).is_err() {
                return;
            }
            n += 1;
        }
        if n < 2 {
            return;
        }
        if let Some(k) = kept {
            while k.iter().all(|s| tx.send(s.clone()).is_ok()) {}
            return;
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use image::{Delay, Frame, Rgba};
    use std::time::Duration;

    /// GIF de `n` images dont la couleur change, `ms` par image.
    pub fn gif(path: &Path, n: u8, ms: u64) {
        let mut e = image::codecs::gif::GifEncoder::new(File::create(path).unwrap());
        e.set_repeat(image::codecs::gif::Repeat::Infinite).unwrap();
        for i in 0..n {
            let img = RgbaImage::from_pixel(64, 40, Rgba([if i % 2 == 0 { 230 } else { 20 }, 40, 40, 255]));
            let delay = Delay::from_saturating_duration(Duration::from_millis(ms));
            e.encode_frame(Frame::from_parts(img, 0, 0, delay)).unwrap();
        }
    }

    fn next(f: &mut Film, dt: f32) -> Arc<Still> {
        for _ in 0..2000 {
            if let Some(s) = f.step(dt) {
                return s;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("aucune image");
    }

    #[test]
    fn a_gif_plays_and_loops() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.gif");
        gif(&p, 4, 50);
        let (mut f, first) = Film::open(&p, |i| vec![i]).unwrap();
        assert!(first.levels[0].get_pixel(5, 5)[0] > 200 && (first.secs - 0.05).abs() < 0.001);
        assert!(f.step(0.02).is_none(), "l'image reste le temps prévu");
        // Deux tours complets, dans l'ordre.
        for i in 1..9 {
            let red = next(&mut f, 0.05).levels[0].get_pixel(5, 5)[0] > 200;
            assert_eq!(red, i % 2 == 0, "image {i}");
        }
        drop(f);
    }

    #[test]
    fn animated_webp_and_png_play_too() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("essais");
        for name in ["anime.webp", "anime.png"] {
            let (mut f, first) = Film::open(&dir.join(name), |i| vec![i]).unwrap_or_else(|| panic!("{name}"));
            assert!((first.secs - 0.08).abs() < 0.001, "{name}");
            let main = |s: &Still| (0..3).max_by_key(|c| s.levels[0].get_pixel(4, 4)[*c]).unwrap();
            let seen = [
                main(&first),
                main(&next(&mut f, 0.08)),
                main(&next(&mut f, 0.08)),
                main(&next(&mut f, 0.08)),
            ];
            assert_eq!(seen, [0, 1, 2, 0], "{name}");
        }
    }

    #[test]
    fn still_and_broken_pictures_are_not_films() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.gif");
        gif(&p, 1, 50);
        assert!(Film::open(&p, |i| vec![i]).is_none());
        for e in ["png", "webp", "jpg"] {
            let p = d.path().join(format!("a.{e}"));
            image::RgbImage::new(20, 20).save(&p).unwrap();
            assert!(Film::open(&p, |i| vec![i]).is_none(), "{e}");
        }
        std::fs::write(d.path().join("b.gif"), b"GIF89a").unwrap();
        assert!(Film::open(&d.path().join("b.gif"), |i| vec![i]).is_none());
        assert!(Film::open(&d.path().join("absent.webp"), |i| vec![i]).is_none());
    }

    #[test]
    fn a_long_film_stays_light() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("long.gif");
        gif(&p, 30, 20);
        // Images gonflées : l'animation dépasse la mémoire permise et se relit depuis le fichier.
        let (mut f, _) = Film::open(&p, |_| vec![RgbaImage::new(1200, 800)]).unwrap();
        for _ in 0..70 {
            next(&mut f, 0.02);
        }
    }
}
