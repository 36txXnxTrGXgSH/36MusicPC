//! Petits composants communs, dessinés selon le thème.

use crate::fonts::{bold, icons};
use crate::theme::{Controls, Theme, mix};
use egui::epaint::Mesh;
use egui::{
    Align2, Color32, CornerRadius, FontId, Rect, Response, Role, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};

/// Bouton rond ou carré avec un symbole et une bulle d'aide.
pub fn icon_button(ui: &mut Ui, t: &Theme, glyph: &str, size: f32, on: bool, help: &str) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(size * 1.9), Sense::click());
    let color = if !ui.is_enabled() {
        mix(t.background, t.text_dim, 0.5)
    } else if on {
        t.accent
    } else {
        t.text
    };
    if r.hovered() || r.has_focus() {
        ui.painter().rect_filled(rect, t.corner(), mix(t.surface, t.text, 0.10));
    }
    if r.has_focus() {
        ui.painter().rect_stroke(rect, t.corner(), Stroke::new(1.5, t.accent), StrokeKind::Inside);
    }
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, glyph, icons(size), color);
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, help));
    r.on_hover_text(help)
}

/// Grand bouton de lecture.
pub fn play_button(ui: &mut Ui, t: &Theme, playing: bool, diameter: f32) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::click());
    let c = rect.center();
    let fill = if r.is_pointer_button_down_on() {
        mix(t.primary, Color32::BLACK, 0.18)
    } else if r.hovered() {
        mix(t.primary, Color32::WHITE, 0.12)
    } else {
        t.primary
    };
    let radius = diameter / 2.0;
    match t.controls {
        Controls::Skeuo => {
            ui.painter().circle_filled(c + vec2(0.0, 1.5), radius, Color32::from_black_alpha(120));
            ui.painter().circle_filled(c, radius, mix(fill, Color32::BLACK, 0.35));
            ui.painter().circle_filled(c, radius * 0.92, fill);
            // Reflet sur la moitié haute, comme un bouton de verre.
            let gloss =
                Rect::from_center_size(c - vec2(0.0, radius * 0.42), vec2(radius * 1.3, radius * 0.75));
            ui.painter().add(egui::epaint::EllipseShape::filled(
                gloss.center(),
                gloss.size() / 2.0,
                Color32::from_white_alpha(60),
            ));
        }
        Controls::Flat => {
            ui.painter().rect_filled(rect, t.corner(), fill);
        }
        Controls::Rounded => {
            ui.painter().circle_filled(c, radius, fill);
        }
    }
    if r.has_focus() {
        ui.painter().circle_stroke(c, radius + 2.0, Stroke::new(1.5, t.text));
    }
    let glyph = if playing { crate::fonts::icon::PAUSE } else { crate::fonts::icon::PLAY };
    ui.painter().text(c, Align2::CENTER_CENTER, glyph, icons(diameter * 0.42), t.on(t.primary));
    let help = if playing { "Pause (Espace)" } else { "Lecture (Espace)" };
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, help));
    r.on_hover_text(help)
}

/// Curseur horizontal fin. Rend la nouvelle valeur (0 à 1) pendant et après le geste.
pub fn slider(
    ui: &mut Ui,
    t: &Theme,
    width: f32,
    value: f32,
    marks: &[f32],
    label: &str,
) -> (Response, Option<f32>) {
    let (rect, mut r) = ui.allocate_exact_size(vec2(width, 20.0), Sense::click_and_drag());
    let track = Rect::from_center_size(rect.center(), vec2((width - 12.0).max(1.0), 4.0));
    let mut picked = None;
    if (r.dragged() || r.clicked())
        && let Some(p) = r.interact_pointer_pos()
    {
        picked = Some(((p.x - track.left()) / track.width()).clamp(0.0, 1.0));
    }
    if r.has_focus() {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                r.id,
                egui::EventFilter { horizontal_arrows: true, ..Default::default() },
            );
        });
        let step = ui.input(|i| {
            i.num_presses(egui::Key::ArrowRight) as f32 - i.num_presses(egui::Key::ArrowLeft) as f32
        });
        if step != 0.0 {
            picked = Some((value + step * 0.02).clamp(0.0, 1.0));
        }
    }
    let shown = picked.unwrap_or(value).clamp(0.0, 1.0);
    let radius = if t.controls == Controls::Flat { 0.0 } else { 2.0 };
    ui.painter().rect_filled(track, radius, mix(t.surface, t.text, 0.22));
    let x = track.left() + track.width() * shown;
    ui.painter().rect_filled(Rect::from_min_max(track.min, pos2(x, track.bottom())), radius, t.primary);
    for m in marks {
        let x = track.left() + track.width() * m.clamp(0.0, 1.0);
        ui.painter().rect_filled(
            Rect::from_center_size(pos2(x, track.center().y), vec2(3.0, 12.0)),
            1.0,
            t.secondary,
        );
    }
    let active = r.hovered() || r.dragged() || r.has_focus();
    let knob = pos2(x, track.center().y);
    if active || t.controls == Controls::Skeuo {
        let size = if active { 7.0 } else { 6.0 };
        if t.controls == Controls::Skeuo {
            ui.painter().circle_filled(knob + vec2(0.0, 1.0), size, Color32::from_black_alpha(110));
        }
        ui.painter().circle_filled(
            knob,
            size,
            mix(t.primary, Color32::WHITE, if t.dark { 0.55 } else { 0.0 }),
        );
    }
    if r.has_focus() {
        ui.painter().circle_stroke(knob, 9.0, Stroke::new(1.5, t.text));
    }
    if picked.is_some() {
        r.mark_changed();
    }
    r.widget_info(|| WidgetInfo::slider(true, f64::from(shown), label));
    (r, picked)
}

/// Dégradé vertical, pour les barres au style « verre ».
pub fn gradient(ui: &Ui, rect: Rect, top: Color32, bottom: Color32) {
    let mut m = Mesh::default();
    m.colored_vertex(rect.left_top(), top);
    m.colored_vertex(rect.right_top(), top);
    m.colored_vertex(rect.right_bottom(), bottom);
    m.colored_vertex(rect.left_bottom(), bottom);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    ui.painter().add(Shape::mesh(m));
}

/// Fond de barre : aplat, ou verre bombé pour les thèmes à relief.
pub fn bar_background(ui: &Ui, t: &Theme, rect: Rect) {
    if t.controls == Controls::Skeuo {
        let mid = Rect::from_min_max(rect.min, pos2(rect.right(), rect.center().y));
        gradient(ui, rect, mix(t.surface, Color32::WHITE, 0.10), mix(t.surface, Color32::BLACK, 0.35));
        gradient(ui, mid, Color32::from_white_alpha(22), Color32::from_white_alpha(6));
    } else {
        ui.painter().rect_filled(rect, 0.0, t.surface);
    }
}

pub fn cover(ui: &Ui, t: &Theme, rect: Rect, cover: Option<m36_visuals::Cover>, radius: f32) {
    let r = CornerRadius::same(radius.min(24.0) as u8);
    match cover {
        Some(c) => egui::Image::from_texture((c.texture, c.size))
            .uv(m36_visuals::cover_uv(rect.size(), c.size))
            .corner_radius(r)
            .paint_at(ui, rect),
        None => {
            ui.painter().rect_filled(rect, r, mix(t.surface, t.primary, 0.16));
            let glyph = crate::fonts::icon::TITLE;
            let color = mix(t.surface, t.primary, 0.65);
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                glyph,
                icons(rect.height() * 0.36),
                color,
            );
        }
    }
}

/// Texte sur une ligne, coupé par « … » à la largeur donnée. Rend la largeur dessinée.
pub fn line(ui: &Ui, at: egui::Pos2, width: f32, text: &str, font: FontId, color: Color32) -> f32 {
    let mut job = egui::text::LayoutJob::simple_singleline(text.into(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(1.0));
    let g = ui.painter().layout_job(job);
    let w = g.size().x;
    ui.painter().galley(at, g, color);
    w
}

/// Comme `line`, centré en hauteur sur `at`, quelle que soit la police.
pub fn line_mid(ui: &Ui, at: egui::Pos2, width: f32, text: &str, font: FontId, color: Color32) -> f32 {
    let mut job = egui::text::LayoutJob::simple_singleline(text.into(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(1.0));
    let g = ui.painter().layout_job(job);
    let size = g.size();
    ui.painter().galley(pos2(at.x, at.y - size.y / 2.0), g, color);
    size.x
}

pub fn heading(ui: &mut Ui, text: &str) -> Response {
    let size = ui.text_style_height(&egui::TextStyle::Heading) * 0.8;
    ui.label(egui::RichText::new(text).font(bold(size)))
}

pub fn section(ui: &mut Ui, t: &Theme, text: &str) {
    ui.add_space(10.0);
    ui.label(egui::RichText::new(text).font(bold(t.font_size * 1.05)));
    ui.add_space(2.0);
}

pub fn dim(ui: &mut Ui, t: &Theme, text: impl Into<String>) -> Response {
    ui.label(egui::RichText::new(text).color(t.text_dim))
}

/// Bouton d'action principale.
pub fn primary(ui: &mut Ui, t: &Theme, text: &str) -> Response {
    let text = egui::RichText::new(text).color(t.on(t.primary));
    ui.add(egui::Button::new(text).fill(t.primary).stroke(Stroke::NONE))
}

/// Ce qui vient d'être cliqué sur un effet : son nom, ou sa case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picked {
    Name,
    Tick,
}

/// Un effet et sa case. Le nom le garde seul à l'écran ; la case dit si le choix automatique peut le
/// prendre. `live` : ce choix est en cours, les cases comptent.
pub fn effect(ui: &mut Ui, t: &Theme, name: &str, chosen: bool, ticked: bool, live: bool) -> Option<Picked> {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let g = ui.painter().layout_no_wrap(name.into(), font, t.text);
    let height = ui.spacing().interact_size.y;
    let (rect, r) = ui.allocate_exact_size(vec2(g.size().x + height + 10.0, height), Sense::click());
    let side = Rect::from_min_size(rect.min, Vec2::splat(height));
    let tick = ui.interact(side, r.id.with("case"), Sense::click());
    let p = ui.painter();
    if chosen {
        p.rect_filled(rect, 5.0, t.primary.gamma_multiply(0.45));
    } else if r.hovered() {
        p.rect_filled(rect, 5.0, t.text.gamma_multiply(0.09));
    }
    let on = if live { t.accent } else { t.text_dim };
    let square = Rect::from_center_size(side.center(), Vec2::splat(13.0));
    if ticked {
        p.rect_filled(square, 3.0, on.gamma_multiply(if live { 1.0 } else { 0.55 }));
        let ink = if live { t.on(t.accent) } else { t.background };
        p.text(square.center(), Align2::CENTER_CENTER, crate::fonts::icon::CHECK, icons(9.5), ink);
    }
    let edge = if tick.hovered() || tick.has_focus() { t.text } else { on.gamma_multiply(0.75) };
    p.rect_stroke(square, 3.0, Stroke::new(1.2, edge), StrokeKind::Inside);
    if r.has_focus() {
        p.rect_stroke(rect, 5.0, Stroke::new(1.5, t.accent), StrokeKind::Inside);
    }
    let ink = if chosen || (live && ticked) { t.text } else { mix(t.text_dim, t.text, 0.45) };
    p.galley(pos2(side.right() + 2.0, rect.center().y - g.size().y / 2.0), g, ink);
    r.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, chosen, name));
    tick.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, ticked, format!("{name} en automatique")));
    let help = if ticked { "Affiché en automatique" } else { "Jamais affiché en automatique" };
    if tick.on_hover_text(help).clicked() {
        return Some(Picked::Tick);
    }
    r.clicked().then_some(Picked::Name)
}

/// Cinq étoiles cliquables ; cliquer sur la note actuelle l'efface.
pub fn stars(ui: &mut Ui, t: &Theme, rating: u8, size: f32) -> Option<u8> {
    let (rect, r) = ui.allocate_exact_size(vec2(size * 5.6, size * 1.2), Sense::click());
    let step = rect.width() / 5.0;
    let hover = r.hover_pos().map(|p| (((p.x - rect.left()) / step) as u8 + 1).min(5));
    let shown = hover.unwrap_or(rating);
    for i in 0..5u8 {
        let on = i < shown;
        let at = pos2(rect.left() + step * (f32::from(i) + 0.5), rect.center().y);
        let glyph = if on { crate::fonts::icon::STAR } else { crate::fonts::icon::STAR_EMPTY };
        let color = if on { t.accent } else { mix(t.background, t.text, 0.28) };
        ui.painter().text(at, Align2::CENTER_CENTER, glyph, icons(size), color);
    }
    r.widget_info(|| WidgetInfo::slider(true, f64::from(rating), "Note"));
    let clicked = r.clicked().then_some(hover).flatten();
    clicked.map(|n| if n == rating { 0 } else { n })
}
