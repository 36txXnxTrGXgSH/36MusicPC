//! Paroles synchronisées, avec remplissage progressif façon karaoké.

use super::{Frame, Info, Visualizer, mix};
use egui::{Align2, Color32, FontId, Rect, Ui, pos2, vec2};

#[derive(Default)]
pub struct LyricsView {
    scroll: f32,
}

impl Visualizer for LyricsView {
    fn info(&self) -> Info {
        Info {
            family: crate::Family::Words,
            id: "paroles",
            name: "Paroles",
            description: "Paroles synchronisées (.lrc) et karaoké",
            animated: true,
            drawn: true,
        }
    }

    fn paint(&mut self, ui: &mut Ui, rect: Rect, f: &Frame<'_>) {
        let c = f.palette;
        if f.backdrop {
            ui.painter().rect_filled(rect, 0.0, c.background);
        }
        let size = (rect.height() * 0.05).clamp(15.0, 40.0);
        let Some(l) = f.lyrics else {
            let p = ui.painter();
            p.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "Pas de paroles pour ce titre",
                FontId::proportional(20.0),
                c.text_dim,
            );
            p.text(
                rect.center() + vec2(0.0, 30.0),
                Align2::CENTER_CENTER,
                "Déposez un fichier .lrc du même nom à côté du morceau",
                FontId::proportional(14.0),
                c.text_dim,
            );
            return;
        };
        let width = rect.width() * 0.88;
        let layout = |text: &str, size: f32, color: Color32| {
            let mut job =
                egui::text::LayoutJob::simple(text.into(), FontId::proportional(size), color, width);
            job.halign = egui::Align::Center;
            ui.painter().layout_job(job)
        };
        if !l.synced {
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(20.0)));
            egui::ScrollArea::vertical().id_salt("paroles").show(&mut child, |ui| {
                ui.vertical_centered(|ui| {
                    for line in &l.lines {
                        ui.label(egui::RichText::new(&line.text).size(size * 0.6).color(c.text));
                    }
                });
            });
            return;
        }
        let current = l.current(f.position);
        let target = current.map_or(0.0, |i| i as f32);
        // Glissement doux ; saut direct après un déplacement dans le titre.
        self.scroll = if (target - self.scroll).abs() > 6.0 {
            target
        } else {
            self.scroll + (target - self.scroll) * (f.real * 6.0).min(1.0)
        };
        let p = ui.painter().with_clip_rect(rect);
        let step = size * 2.1;
        for (i, line) in l.lines.iter().enumerate() {
            let offset = (i as f32 - self.scroll) * step;
            let y = rect.center().y + offset;
            if y < rect.top() - step || y > rect.bottom() + step {
                continue;
            }
            let active = Some(i) == current;
            let far = (offset.abs() / (rect.height() * 0.5)).min(1.0);
            let text = if line.text.is_empty() { "♪" } else { &line.text };
            let k = if active { 1.0 } else { 0.72 };
            let dim = mix(c.background, c.text, if active { 0.55 } else { 0.42 * (1.0 - far) + 0.08 });
            let g = layout(text, size * k, dim);
            let at = pos2(rect.center().x, y - g.size().y / 2.0);
            let bounds = g.rect.translate(at.to_vec2());
            p.galley(at, g, dim);
            if active {
                // Même texte en couleur vive, découpé à la partie déjà chantée.
                let sung = l.progress(i, f.position);
                let lit = layout(text, size * k, c.accent);
                let clip = Rect::from_min_max(
                    bounds.min - vec2(2.0, 4.0),
                    pos2(bounds.left() + bounds.width() * sung, bounds.bottom() + 4.0),
                );
                p.with_clip_rect(clip.intersect(rect)).galley(at, lit, c.accent);
            }
        }
    }
}
