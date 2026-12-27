//! Capture de l'image, et titre posé dessus.

use crate::app::App;
use egui::{Align2, Color32, FontId, Rect, Ui, vec2};
use m36_visuals::clock;
use std::path::{Path, PathBuf};

/// Bords de `rect` en pixels de la fenêtre : gauche, haut, droite, bas.
pub fn pixels_of(rect: Rect, ctx: &egui::Context) -> [usize; 4] {
    let k = ctx.pixels_per_point();
    [rect.min.x, rect.min.y, rect.max.x, rect.max.y].map(|v| (v * k).round().max(0.0) as usize)
}

/// Enregistre une partie d'une image de la fenêtre.
fn save(img: &egui::ColorImage, crop: [usize; 4], path: &Path) -> Result<(), String> {
    let [w, h] = img.resolution();
    let [x0, y0, x1, y1] = crop;
    let (x0, y0) = (x0.min(w), y0.min(h));
    let (x1, y1) = (x1.clamp(x0, w), y1.clamp(y0, h));
    if x1 == x0 || y1 == y0 {
        return Err("image vide".into());
    }
    let bytes: Vec<u8> = (y0..y1)
        .flat_map(|y| img.pixels()[y * w + x0..y * w + x1].iter().flat_map(|p| [p.r(), p.g(), p.b()]))
        .collect();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let size = ((x1 - x0) as u32, (y1 - y0) as u32);
    image::save_buffer(path, &bytes, size.0, size.1, image::ExtendedColorType::Rgb8)
        .map_err(|e| e.to_string())
}

impl App {
    /// Nom d'un nouveau fichier de capture, d'après le titre joué.
    pub fn view_file(&self, ext: &str) -> PathBuf {
        let title = self.state.track.as_ref().map_or("36MusicPC", |t| t.title.as_str());
        let title = m36_core::library::organize::sanitize(title);
        self.library.paths.captures().join(format!("{title}-{}.{ext}", m36_core::library::now()))
    }

    pub fn take_shot(&mut self, ctx: &egui::Context) {
        let Some(left) = self.vue.shot else { return };
        ctx.request_repaint();
        if left > 0 {
            self.vue.shot = Some(left - 1);
            return;
        }
        self.vue.shot = None;
        let Some(rect) = self.vue.rect else {
            self.error("Affichez d'abord le visualiseur");
            return;
        };
        let path = self.view_file("png");
        let pixels = pixels_of(rect, ctx);
        let (jobs, again) = (self.jobs.0.clone(), ctx.clone());
        ctx.request_screenshot(move |img| {
            let r = save(&img, pixels, &path);
            let _ = jobs.send(Box::new(move |app: &mut App| match r {
                Ok(()) => app.info(format!("Image enregistrée : {}", path.display())),
                Err(e) => app.error(format!("Capture impossible : {e}")),
            }));
            again.request_repaint();
        });
    }

    /// Titre, artiste et temps, en bas à gauche de l'image.
    pub fn view_info(&self, ui: &Ui, rect: Rect) {
        let Some(t) = &self.state.track else { return };
        let size = (rect.height() * 0.035).clamp(13.0, 30.0);
        let time = format!("{} / {}", clock(self.place), clock(self.state.duration));
        let mut at = rect.left_bottom() + vec2(size, -size);
        for (text, k, a) in
            [(time.as_str(), 0.8, 190), (t.artist.as_str(), 0.9, 220), (t.title.as_str(), 1.3, 255)]
        {
            let font = FontId::proportional(size * k);
            let p = ui.painter().with_clip_rect(rect);
            p.text(
                at + vec2(1.5, 1.5),
                Align2::LEFT_BOTTOM,
                text,
                font.clone(),
                Color32::from_black_alpha(170),
            );
            p.text(at, Align2::LEFT_BOTTOM, text, font, Color32::from_white_alpha(a));
            at.y -= size * k * 1.35;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_view_is_saved() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("captures/a.png");
        let mut pixels = vec![Color32::BLACK; 200];
        pixels[3 * 20 + 5] = Color32::RED;
        let img = egui::ColorImage::new([20, 10], pixels);
        save(&img, [5, 3, 500, 9], &path).unwrap();
        let back = image::open(&path).unwrap().to_rgb8();
        assert_eq!((back.dimensions(), back.get_pixel(0, 0).0), ((15, 6), [255, 0, 0]));
        assert!(save(&img, [30, 3, 40, 9], &path).is_err());
    }
}
