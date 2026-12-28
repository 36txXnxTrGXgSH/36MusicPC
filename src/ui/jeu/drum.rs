//! Image de « Tambour » : une file de notes qui défile vers une cible, et le tambour en dessous.

use super::fx::{Fx, GOLD};
use crate::theme::mix;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};
use m36_jeux::Level;
use m36_jeux::drum::{Run, State};
use m36_jeux::tune::Mod;

pub const CENTER: Color32 = Color32::from_rgb(238, 82, 60);
pub const RIM: Color32 = Color32::from_rgb(72, 158, 240);

/// Bande des notes, cible et tambour.
#[derive(Clone, Copy)]
pub struct Lane {
    pub band: Rect,
    pub target: Pos2,
    pub skin: Pos2,
    /// Rayon d'une petite note, et du tambour.
    pub note: f32,
    pub big: f32,
}

impl Lane {
    pub fn new(view: Rect) -> Self {
        let h = (view.height() * 0.24).min(view.width() * 0.16);
        let y = view.top() + view.height() * 0.38;
        let band = Rect::from_min_max(pos2(view.left(), y - h / 2.0), pos2(view.right(), y + h / 2.0));
        let big = (view.height() * 0.17).min(view.width() * 0.2);
        Self {
            band,
            target: pos2(view.left() + (view.width() * 0.17).max(h * 0.7), y),
            skin: pos2(view.center().x, view.bottom() - big * 1.25),
            note: h * 0.25,
            big,
        }
    }

    /// Vrai si ce point est sur le bord du tambour ; rien au-dessus de la bande.
    pub fn rim_at(&self, p: Pos2) -> Option<bool> {
        (p.y > self.band.top()).then(|| self.skin.distance(p) > self.big * 0.68)
    }
}

/// Durée visible de la bande, en millisecondes.
pub fn look_ahead(level: Level, bpm: f32, speed: f32) -> f64 {
    let quick = if bpm > 30.0 { (120.0 / bpm).powf(0.5).clamp(0.7, 1.3) } else { 1.0 };
    f64::from([2900.0, 2400.0, 2000.0, 1700.0][level as usize] * quick / speed.clamp(0.5, 3.0))
}

/// `hits` : lueur du centre et du bord ; `hot` : moment fort.
pub fn draw(p: &Painter, l: &Lane, run: &Run, [ms, look]: [f64; 2], hits: [f32; 2], hot: f32, fx: &Fx) {
    let fill = mix(Color32::from_rgb(16, 17, 24), GOLD, 0.16 * hot);
    p.rect_filled(l.band, 0.0, fill.gamma_multiply(0.92));
    for y in [l.band.top(), l.band.bottom()] {
        let edge = Stroke::new(3.0 + 3.0 * hot, mix(Color32::from_gray(90), GOLD, hot));
        p.line_segment([pos2(l.band.left(), y), pos2(l.band.right(), y)], edge);
    }
    let r = l.note;
    let glow = hits[0].max(hits[1]);
    if glow > 0.01 {
        let color = if hits[0] >= hits[1] { CENTER } else { RIM };
        p.circle_filled(l.target, r * 2.2, color.gamma_multiply(0.35 * glow));
    }
    p.circle_stroke(l.target, r, Stroke::new(3.0, Color32::from_gray(190)));
    p.circle_stroke(l.target, r * 1.55, Stroke::new(2.0, Color32::from_gray(110)));
    let wide = l.band.right() - l.target.x;
    let x = |at: f64| l.target.x + ((at - ms) / look) as f32 * wide;
    let end = run.notes.partition_point(|n| f64::from(n.ms) <= ms + look * 1.1);
    for i in (0..end).rev() {
        let n = run.notes[i];
        if f64::from(n.ms + n.length) + 700.0 < ms {
            break;
        }
        if run.states[i] != State::Coming {
            continue;
        }
        let at = pos2(x(f64::from(n.ms)), l.target.y);
        let far = ((at.x - l.target.x) / wide).clamp(0.0, 1.0);
        let a = if run.mods.has(Mod::Hidden) { ((far - 0.12) / 0.3).clamp(0.0, 1.0) } else { 1.0 };
        let size = r * if n.big { 1.5 } else { 1.0 };
        if n.length > 0 {
            let to = pos2(x(f64::from(n.ms + n.length)), l.target.y);
            p.line_segment([at, to], Stroke::new(size * 1.8, Color32::WHITE));
            p.circle_filled(to, size * 0.9, Color32::WHITE);
            p.circle_filled(at, size * 1.1, Color32::WHITE);
            p.line_segment([at, to], Stroke::new(size * 1.5, GOLD));
            p.circle_filled(to, size * 0.75, GOLD);
            p.circle_filled(at, size * 0.95, GOLD);
            continue;
        }
        let color = if n.rim { RIM } else { CENTER };
        p.circle_filled(at, size, Color32::WHITE.gamma_multiply(a));
        p.circle_filled(at, size * 0.86, color.gamma_multiply(a));
        // La forme dit aussi la couleur : un anneau pour le bord, un disque pour le centre.
        if n.rim {
            p.circle_stroke(at, size * 0.5, Stroke::new(size * 0.14, Color32::WHITE.gamma_multiply(a * 0.9)));
        } else {
            p.circle_filled(at, size * 0.34, Color32::WHITE.gamma_multiply(a * 0.9));
        }
    }
    // Le tambour.
    let (c, big) = (l.skin, l.big);
    p.circle_filled(c, big, mix(Color32::from_rgb(30, 52, 78), RIM, hits[1]));
    p.circle_filled(c, big * 0.68, mix(Color32::from_rgb(226, 206, 178), CENTER, hits[0] * 0.8));
    p.circle_stroke(c, big, Stroke::new(big * 0.05, Color32::from_gray(20)));
    p.circle_stroke(c, big * 0.68, Stroke::new(big * 0.035, Color32::from_gray(20)));
    p.add(Shape::line_segment(
        [c - vec2(0.0, big), c + vec2(0.0, big)],
        Stroke::new(big * 0.02, Color32::from_black_alpha(120)),
    ));
    let font = FontId::proportional((r * 0.75).clamp(16.0, 34.0));
    fx.draw_word(p, font.size, Some(l.target - vec2(0.0, l.band.height() * 0.62)));
}

/// Touches rappelées sur le tambour.
pub fn labels(p: &Painter, l: &Lane, keys: &[(egui::Key, String)]) {
    for (x, (_, name)) in [-0.84, -0.34, 0.34, 0.84].into_iter().zip(keys) {
        let rim = x < -0.7 || x > 0.7;
        let color = if rim { Color32::from_gray(225) } else { Color32::from_gray(40) };
        let font = FontId::proportional((l.big * 0.13).clamp(11.0, 20.0));
        p.text(l.skin + vec2(x * l.big, 0.0), Align2::CENTER_CENTER, name, font, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_and_the_edge_are_told_apart() {
        let l = Lane::new(Rect::from_min_size(pos2(0.0, 0.0), vec2(1360.0, 820.0)));
        assert_eq!(l.rim_at(l.skin), Some(false));
        assert_eq!(l.rim_at(l.skin + vec2(l.big * 0.9, 0.0)), Some(true));
        assert_eq!(l.rim_at(pos2(400.0, 20.0)), None);
        assert!(l.skin.y - l.big > l.band.bottom() && l.skin.y + l.big < 820.0);
    }
}
