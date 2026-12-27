//! Ambiance : fond mouvant aux couleurs de la pochette.

use super::cards::{centered, draw_cover};
use super::{Frame, Info, Visualizer, gpu, mix};
use egui::{Color32, Rect, Ui, pos2, vec2};

pub struct Ambience;

impl Visualizer for Ambience {
    fn info(&self) -> Info {
        Info {
            family: crate::Family::Classic,
            id: "ambiance",
            name: "Ambiance",
            description: "Fond mouvant aux couleurs de la pochette",
            animated: true,
            drawn: false,
        }
    }

    fn variants(&self) -> &'static [&'static str] {
        gpu::Kind::Ambience.variants()
    }

    fn shader(&mut self, f: &Frame<'_>) -> Option<gpu::Shader> {
        let own = f.look.from_image.then_some(f.cover).flatten();
        let base = own.map_or(f.palette.accent, |c| c.dominant);
        let second = if own.is_some() { mix(base, f.palette.secondary, 0.5) } else { f.palette.secondary };
        Some(gpu::shader(gpu::Kind::Ambience, f, [base, second, mix(base, Color32::BLACK, 0.6)]))
    }

    fn paint(&mut self, ui: &mut Ui, rect: Rect, f: &Frame<'_>) {
        let side = (rect.height() * 0.46).min(rect.width() * 0.5) * (1.0 + 0.015 * f.sound.beat);
        let cover = Rect::from_center_size(rect.center() - vec2(0.0, rect.height() * 0.07), vec2(side, side));
        for i in 1..=10 {
            let g = i as f32 * side * 0.012;
            ui.painter().rect_filled(cover.expand(g), 10.0 + g, Color32::from_black_alpha(9));
        }
        draw_cover(ui, cover, f, 10.0);
        let size = (rect.height() * 0.045).clamp(14.0, 38.0);
        let w = rect.width() * 0.9;
        centered(ui, pos2(rect.center().x, cover.bottom() + size), w, f.title, size * 1.1, Color32::WHITE);
        centered(
            ui,
            pos2(rect.center().x, cover.bottom() + size * 2.6),
            w,
            f.artist,
            size * 0.8,
            Color32::from_white_alpha(210),
        );
    }
}
