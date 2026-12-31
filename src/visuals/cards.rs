//! Modes sobres : pochette, fiche d'artiste, flux.

use super::{Frame, Info, Visualizer, clock, cover_uv, mix};
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Stroke, StrokeKind, Ui, pos2, vec2};

/// Dessine la pochette, ou une note de musique si elle manque.
pub(crate) fn draw_cover(ui: &Ui, rect: Rect, f: &Frame<'_>, radius: f32) {
    let p = ui.painter();
    let r = CornerRadius::same(radius as u8);
    if let Some(c) = f.cover {
        egui::Image::from_texture((c.texture, c.size))
            .uv(cover_uv(rect.size(), c.size))
            .corner_radius(r)
            .paint_at(ui, rect);
    } else {
        p.rect_filled(rect, r, mix(f.palette.surface, f.palette.accent, 0.18));
        let color = mix(f.palette.surface, f.palette.accent, 0.7);
        let (c, s) = (rect.center(), rect.width() * 0.09);
        let stroke = Stroke::new((s * 0.35).max(1.5), color);
        let (a, b) = (c + vec2(-s, s * 1.4), c + vec2(s * 1.3, s));
        p.circle_filled(a, s * 0.75, color);
        p.circle_filled(b, s * 0.75, color);
        p.line_segment([a + vec2(s * 0.6, 0.0), a + vec2(s * 0.6, -s * 3.0)], stroke);
        p.line_segment([b + vec2(s * 0.6, 0.0), b + vec2(s * 0.6, -s * 3.0)], stroke);
        p.line_segment([a + vec2(s * 0.6, -s * 3.0), b + vec2(s * 0.6, -s * 3.0)], stroke);
    }
}

/// Texte centré, coupé avec « … » s'il dépasse.
pub(crate) fn centered(ui: &Ui, at: Pos2, width: f32, text: &str, size: f32, color: Color32) {
    let mut job = egui::text::LayoutJob::simple_singleline(text.into(), FontId::proportional(size), color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    let g = ui.painter().layout_job(job);
    ui.painter().galley(pos2(at.x - g.size().x / 2.0, at.y), g, color);
}

pub struct CoverCard;

impl Visualizer for CoverCard {
    fn info(&self) -> Info {
        Info {
            family: crate::Family::Classic,
            id: "pochette",
            name: "Pochette",
            description: "Pochette et informations du titre",
            animated: false,
            drawn: true,
        }
    }

    fn paint(&mut self, ui: &mut Ui, rect: Rect, f: &Frame<'_>) {
        let p = &f.palette;
        if f.backdrop {
            ui.painter().rect_filled(rect, 0.0, p.background);
        }
        let text = (rect.height() * 0.045).clamp(13.0, 34.0);
        let side = (rect.width() * 0.8).min(rect.height() - text * 6.5).max(40.0);
        let top = rect.center().y - (side + text * 5.0) / 2.0;
        let cover = Rect::from_min_size(pos2(rect.center().x - side / 2.0, top), vec2(side, side));
        for i in 1..=6 {
            let grow = i as f32 * side * 0.006;
            ui.painter().rect_filled(
                cover.expand(grow).translate(vec2(0.0, side * 0.015)),
                8.0 + grow,
                Color32::from_black_alpha(11),
            );
        }
        draw_cover(ui, cover, f, 8.0);
        let x = rect.center().x;
        let w = rect.width() * 0.9;
        let y = cover.bottom() + text * 0.9;
        centered(ui, pos2(x, y), w, f.title, text * 1.15, p.title);
        centered(ui, pos2(x, y + text * 1.6), w, f.artist, text * 0.92, p.accent);
        let album = match f.year {
            Some(y) if !f.album.is_empty() => format!("{} · {y}", f.album),
            _ => f.album.to_string(),
        };
        centered(ui, pos2(x, y + text * 2.9), w, &album, text * 0.8, p.text_dim);
        centered(ui, pos2(x, y + text * 4.0), w, f.quality, text * 0.68, p.text_dim);
    }
}

pub struct ArtistCard;

impl Visualizer for ArtistCard {
    fn info(&self) -> Info {
        Info {
            family: crate::Family::Words,
            id: "artiste",
            name: "Artiste",
            description: "Vos notes et ce que contient votre bibliothèque",
            animated: false,
            drawn: true,
        }
    }

    fn paint(&mut self, ui: &mut Ui, rect: Rect, f: &Frame<'_>) {
        let p = f.palette;
        if f.backdrop {
            ui.painter().rect_filled(rect, 0.0, p.background);
        }
        let mut child =
            ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(rect.width() * 0.07, 24.0))));
        egui::ScrollArea::vertical().id_salt("artiste").show(&mut child, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(96.0, 96.0), egui::Sense::hover());
                draw_cover(ui, r, f, 48.0);
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.add_space(18.0);
                    ui.label(egui::RichText::new(f.artist).size(26.0).strong().color(p.text));
                    if let Some(i) = f.artist_info {
                        let genres = i.genres.join(", ");
                        ui.label(egui::RichText::new(genres).color(p.accent));
                        let plural = |n: usize| if n > 1 { "s" } else { "" };
                        ui.label(
                            egui::RichText::new(format!(
                                "{} titre{} · {} album{} · {} écoute{}",
                                i.tracks,
                                plural(i.tracks),
                                i.albums.len(),
                                plural(i.albums.len()),
                                i.plays,
                                plural(i.plays as usize)
                            ))
                            .color(p.text_dim),
                        );
                    }
                });
            });
            let Some(i) = f.artist_info else { return };
            ui.add_space(18.0);
            let bio = i.biography.as_deref().unwrap_or(
                "Aucune note pour cet artiste. Vous pouvez en écrire depuis le menu du titre : \
                 elle reste sur cet ordinateur.",
            );
            let color = if i.biography.is_some() { p.text } else { p.text_dim };
            ui.label(egui::RichText::new(bio).size(15.0).color(color));
            if !i.albums.is_empty() {
                ui.add_space(18.0);
                ui.label(egui::RichText::new("Albums").size(17.0).strong().color(p.text));
                for (year, album, _) in &i.albums {
                    ui.horizontal(|ui| {
                        let y = year.map_or_else(|| "—".into(), |y| y.to_string());
                        ui.label(egui::RichText::new(y).monospace().color(p.text_dim));
                        ui.label(egui::RichText::new(album).color(p.text));
                    });
                }
            }
        });
    }
}

pub struct RadioCard;

impl Visualizer for RadioCard {
    fn info(&self) -> Info {
        Info {
            family: crate::Family::Words,
            id: "flux",
            name: "Flux local",
            description: "Cadran pour les flux de votre réseau",
            animated: true,
            drawn: true,
        }
    }

    fn paint(&mut self, ui: &mut Ui, rect: Rect, f: &Frame<'_>) {
        let c = f.palette;
        let p = ui.painter();
        if f.backdrop {
            p.rect_filled(rect, 0.0, c.background);
        }
        let dial = Rect::from_center_size(
            rect.center(),
            vec2(rect.width() * 0.86, (rect.height() * 0.42).min(260.0)),
        );
        p.rect(dial, 14.0, c.surface, Stroke::new(1.5, mix(c.surface, c.text, 0.25)), StrokeKind::Inside);
        // Graduations du cadran, éclairées par le spectre.
        let inner = dial.shrink2(vec2(dial.width() * 0.05, dial.height() * 0.2));
        for i in 0..=80 {
            let t = i as f32 / 80.0;
            let x = inner.left() + inner.width() * t;
            let v = f.sound.bands[(t * 63.0) as usize];
            let h = if i % 10 == 0 { 0.34 } else { 0.18 } + v * 0.4;
            let col = mix(mix(c.surface, c.text, 0.35), c.accent, v);
            p.line_segment(
                [pos2(x, inner.top()), pos2(x, inner.top() + inner.height() * h)],
                Stroke::new(1.5, col),
            );
        }
        let sweep = if f.stream.is_some() { 0.5 + 0.004 * (f.time * 2.0).sin() as f32 } else { 0.02 };
        let x = inner.left() + inner.width() * sweep;
        p.line_segment([pos2(x, inner.top() - 8.0), pos2(x, inner.bottom())], Stroke::new(3.0, c.accent));
        let (title, sub) = match f.stream {
            Some(url) => (url.to_string(), format!("En direct depuis {}", clock(f.position))),
            None => ("Aucun flux".into(), "Ctrl+K, puis « Ouvrir un flux local »".into()),
        };
        centered(
            ui,
            pos2(dial.center().x, dial.bottom() - dial.height() * 0.34),
            dial.width() * 0.9,
            &title,
            20.0,
            c.text,
        );
        centered(
            ui,
            pos2(dial.center().x, dial.bottom() - dial.height() * 0.17),
            dial.width() * 0.9,
            &sub,
            14.0,
            c.text_dim,
        );
        ui.painter().text(
            pos2(rect.center().x, dial.bottom() + 16.0),
            Align2::CENTER_TOP,
            f.quality,
            FontId::proportional(13.0),
            c.text_dim,
        );
    }
}
