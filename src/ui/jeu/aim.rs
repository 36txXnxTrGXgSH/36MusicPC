//! Image du jeu « Cibles » : cercles à toucher quand l'anneau se referme.

use super::fx::{Fx, grade_color};
use crate::theme::mix;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, vec2};
use m36_jeux::Grade;
use m36_jeux::aim::{Run, State, WIDE, approach, radius};

/// Terrain centré dans la vue.
#[derive(Clone, Copy)]
pub struct Field {
    pub rect: Rect,
}

impl Field {
    pub fn new(view: Rect) -> Self {
        let h = (view.height() * 0.8).min(view.width() * 0.92 / WIDE);
        Self {
            rect: Rect::from_center_size(view.center() + vec2(0.0, view.height() * 0.02), vec2(h * WIDE, h)),
        }
    }

    pub fn place(&self, p: [f32; 2]) -> Pos2 {
        self.rect.min + vec2(p[0], p[1]) * self.rect.height()
    }

    pub fn find(&self, p: Pos2) -> [f32; 2] {
        let d = (p - self.rect.min) / self.rect.height();
        [d.x, d.y]
    }
}

pub fn draw(p: &Painter, f: &Field, run: &Run, ms: f64, colors: [Color32; 2], fx: &Fx) {
    let unit = f.rect.height();
    let r = radius(run.level) * unit;
    let ahead = approach(run.level);
    p.rect_filled(f.rect.expand(r * 0.6), 18.0, Color32::from_black_alpha(90));
    let list: Vec<_> = run.visible(ms).collect();
    // Chemin vers la cible suivante.
    for w in list.windows(2) {
        let (a, b) = (f.place(w[0].1.to), f.place(w[1].1.at));
        let gap = b - a;
        if w[1].1.number > 1 && gap.length() > r * 2.4 {
            let d = gap.normalized() * (r * 1.15);
            p.line_segment([a + d, b - d], Stroke::new(2.0, Color32::from_white_alpha(46)));
        }
    }
    for (_, t, state) in list.into_iter().rev() {
        let left = f64::from(t.ms) - ms;
        let shown = (1.0 - left / ahead).clamp(0.0, 1.0) as f32;
        let alpha = (shown * 2.6).min(1.0);
        let color = mix(colors[0], colors[1], f32::from(t.number - 1) / 8.0);
        let c = f.place(t.at);
        if t.length > 0 {
            let to = f.place(t.to);
            let edge = Stroke::new(r * 1.9, Color32::WHITE.gamma_multiply(alpha * 0.45));
            let body = Stroke::new(r * 1.68, mix(color, Color32::BLACK, 0.7).gamma_multiply(alpha));
            for s in [edge, body] {
                p.line_segment([c, to], s);
                p.circle_filled(c, s.width / 2.0, s.color);
                p.circle_filled(to, s.width / 2.0, s.color);
            }
        }
        if let State::Following { .. } = state {
            let ball = f.place(t.ball(ms));
            p.circle_stroke(ball, r * 1.9, Stroke::new(2.0, color.gamma_multiply(0.7)));
            p.circle_filled(ball, r * 0.9, color);
            p.circle_stroke(ball, r * 0.9, Stroke::new(3.0, Color32::WHITE));
            continue;
        }
        p.circle_filled(c, r, mix(color, Color32::BLACK, 0.35).gamma_multiply(alpha));
        p.circle_filled(c, r * 0.8, color.gamma_multiply(alpha));
        p.circle_stroke(c, r, Stroke::new((r * 0.12).max(2.0), Color32::WHITE.gamma_multiply(alpha)));
        let font = FontId::proportional(r * 0.95);
        p.text(c, Align2::CENTER_CENTER, t.number.to_string(), font, Color32::WHITE.gamma_multiply(alpha));
        if left > 0.0 {
            let ring = r * (1.0 + 2.4 * (left / ahead) as f32);
            p.circle_stroke(c, ring, Stroke::new(3.0, color.gamma_multiply(alpha * 0.95)));
        }
    }
    if let Some((grade, age, at)) = fx.word {
        let color = grade_color(grade).gamma_multiply(1.0 - age);
        if grade != Grade::Miss {
            p.circle_stroke(at, r * (1.0 + age * 0.9), Stroke::new(4.0 * (1.0 - age), color));
        }
        let font = FontId::proportional((r * 0.7).clamp(16.0, 34.0));
        p.text(at - vec2(0.0, r * 1.4 + age * 18.0), Align2::CENTER_CENTER, grade.name(), font, color);
    }
}

/// Main de la démonstration ou de la manette.
pub fn hand(p: &Painter, at: Pos2, color: Color32) {
    p.add(Shape::circle_filled(at, 13.0, color.gamma_multiply(0.35)));
    p.add(Shape::circle_filled(at, 7.0, Color32::WHITE));
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn the_field_fits_and_maps_both_ways() {
        for size in [vec2(1360.0, 820.0), vec2(600.0, 900.0), vec2(2560.0, 1080.0)] {
            let view = Rect::from_min_size(pos2(30.0, 10.0), size);
            let f = Field::new(view);
            assert!(view.contains_rect(f.rect), "{size:?}");
            let p = f.place([0.4, 0.9]);
            let back = f.find(p);
            assert!((back[0] - 0.4).abs() < 1e-4 && (back[1] - 0.9).abs() < 1e-4);
        }
    }
}
