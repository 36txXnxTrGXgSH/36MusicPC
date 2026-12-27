//! Image du jeu « Pistes » : un tapis en perspective où les notes avancent.

use super::fx::{Fx, grade_color};
use crate::theme::mix;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};
use m36_analyse::TrackMap;
use m36_jeux::lanes::{Run, State};
use m36_jeux::{Grade, Level};

pub const COLORS: [Color32; 5] = [
    Color32::from_rgb(57, 217, 138),
    Color32::from_rgb(255, 92, 122),
    Color32::from_rgb(255, 209, 102),
    Color32::from_rgb(77, 171, 247),
    Color32::from_rgb(177, 151, 252),
];

/// Rapport entre la largeur du tapis au fond et devant.
const FAR: f32 = 0.17;

/// Durée visible du tapis, en millisecondes.
pub fn look_ahead(level: Level, speed: f32) -> f64 {
    [2300.0, 2000.0, 1700.0, 1450.0][level as usize] / f64::from(speed.clamp(0.5, 2.0))
}

/// Le tapis, projeté dans `rect`.
#[derive(Clone, Copy)]
pub struct Road {
    center: f32,
    /// Ligne de frappe et point de fuite.
    strike: f32,
    vanish: f32,
    half: f32,
    lanes: usize,
    bottom: f32,
}

impl Road {
    pub fn new(rect: Rect, lanes: usize) -> Self {
        let strike = rect.top() + rect.height() * 0.82;
        let top = rect.top() + rect.height() * 0.06;
        Self {
            center: rect.center().x,
            strike,
            vanish: (top - strike * FAR) / (1.0 - FAR),
            half: (rect.width() * 0.4).min(rect.height() * 0.115 * lanes as f32),
            lanes,
            bottom: rect.bottom(),
        }
    }

    /// Échelle à la profondeur `t` : 0 sur la ligne de frappe, 1 au fond.
    fn scale(t: f32) -> f32 {
        1.0 / (1.0 + (1.0 / FAR - 1.0) * t.max(-0.05))
    }

    /// Point du tapis : `x` en pistes, `t` en profondeur.
    fn at(&self, x: f32, t: f32) -> Pos2 {
        let k = Self::scale(t);
        let side = (x / self.lanes as f32 * 2.0 - 1.0) * self.half;
        pos2(self.center + side * k, self.vanish + (self.strike - self.vanish) * k)
    }

    fn quad(&self, x: [f32; 2], t: [f32; 2]) -> Vec<Pos2> {
        vec![self.at(x[0], t[0]), self.at(x[1], t[0]), self.at(x[1], t[1]), self.at(x[0], t[1])]
    }

    pub fn target(&self, lane: usize) -> Pos2 {
        self.at(lane as f32 + 0.5, 0.0)
    }

    /// Piste sous un doigt ou la souris, dans la moitié basse.
    pub fn lane_at(&self, p: Pos2) -> Option<usize> {
        let x = ((p.x - self.center) / self.half + 1.0) / 2.0 * self.lanes as f32;
        let low = p.y > self.strike - (self.bottom - self.vanish) * 0.35;
        (low && x > -0.5 && x < self.lanes as f32 + 0.5).then(|| (x.max(0.0) as usize).min(self.lanes - 1))
    }
}

pub struct Scene<'a> {
    pub run: &'a Run,
    pub map: &'a TrackMap,
    /// Instant dessiné, en millisecondes.
    pub ms: f64,
    pub look: f64,
    pub down: &'a [bool; 5],
    pub text: Color32,
    /// Touche de chaque piste.
    pub keys: &'a [(egui::Key, String)],
}

pub fn draw(p: &Painter, road: &Road, s: &Scene<'_>, fx: &Fx) {
    let n = road.lanes;
    let depth = |ms: f64| ((ms - s.ms) / s.look) as f32;
    let fade = |t: f32| (1.0 - ((t - 0.75) / 0.25).clamp(0.0, 1.0)).powi(2);
    p.add(Shape::convex_polygon(
        road.quad([0.0, n as f32], [-0.045, 1.0]),
        Color32::from_black_alpha(150),
        Stroke::NONE,
    ));
    for (lane, color) in COLORS.iter().enumerate().take(n) {
        let glow = fx.flash[lane].max(if s.down[lane] { 0.45 } else { 0.0 });
        if glow > 0.02 {
            p.add(Shape::convex_polygon(
                road.quad([lane as f32, lane as f32 + 1.0], [0.0, 0.55]),
                color.gamma_multiply(0.22 * glow),
                Stroke::NONE,
            ));
        }
    }
    // Temps et mesures.
    let first = s.map.beats_ms.partition_point(|b| f64::from(*b) < s.ms);
    for (i, b) in s.map.beats_ms.iter().enumerate().skip(first) {
        let t = depth(f64::from(*b));
        if t > 1.0 {
            break;
        }
        let bar = i % 4 == usize::from(s.map.downbeat % 4);
        let a = fade(t) * if bar { 0.38 } else { 0.14 };
        let line = [road.at(0.0, t), road.at(n as f32, t)];
        p.line_segment(line, Stroke::new(if bar { 2.0 } else { 1.0 }, s.text.gamma_multiply(a)));
    }
    for x in 0..=n {
        let line = [road.at(x as f32, -0.045), road.at(x as f32, 1.0)];
        p.line_segment(line, Stroke::new(1.0, s.text.gamma_multiply(0.2)));
    }
    let size = road.half / n as f32;
    // Ligne de frappe : une touche par piste.
    for (lane, (_, name)) in s.keys.iter().enumerate().take(n) {
        let c = road.target(lane);
        let color = COLORS[lane];
        let press = if s.down[lane] { 0.86 } else { 1.0 };
        let half = vec2(size * 0.84, size * 0.34) * press;
        p.add(Shape::ellipse_filled(c, half, Color32::from_black_alpha(190)));
        let fill = if s.down[lane] { 0.55 } else { 0.14 + 0.5 * fx.flash[lane] };
        p.add(Shape::ellipse_filled(c, half * 0.9, color.gamma_multiply(fill)));
        p.add(Shape::ellipse_stroke(c, half, Stroke::new(2.5, color)));
        let font = FontId::proportional((size * 0.3).clamp(11.0, 20.0));
        p.text(c + vec2(0.0, half.y + font.size * 1.1), Align2::CENTER_CENTER, name, font, s.text);
    }
    // Du fond vers le joueur : les notes proches passent devant.
    let end = s.run.chart.notes.partition_point(|x| f64::from(x.ms) <= s.ms + s.look);
    for i in (0..end).rev() {
        let (note, state) = (s.run.chart.notes[i], s.run.states[i]);
        let gone = f64::from(note.ms + note.length) < s.ms - 260.0;
        if gone && f64::from(note.ms) + 4000.0 < s.ms {
            break;
        }
        let missed = state == State::Done(Grade::Miss);
        if gone || (matches!(state, State::Done(_)) && !missed) {
            continue;
        }
        let lane = usize::from(note.lane);
        let base = if missed { Color32::from_gray(90) } else { COLORS[lane] };
        let t = depth(f64::from(note.ms));
        let held = state == State::Held;
        if note.length > 0 {
            let from = if held { 0.0 } else { t.max(-0.045) };
            let to = depth(f64::from(note.ms + note.length)).min(1.0);
            if to > from {
                let x = [lane as f32 + 0.36, lane as f32 + 0.64];
                let alpha = if held { 0.95 } else { 0.55 };
                p.add(Shape::convex_polygon(
                    road.quad(x, [from, to]),
                    base.gamma_multiply(alpha),
                    Stroke::NONE,
                ));
            }
        }
        if held || t < -0.045 {
            continue;
        }
        let k = Road::scale(t);
        let a = fade(t);
        let c = road.at(lane as f32 + 0.5, t);
        let half = vec2(size * 0.78, size * 0.3) * k;
        let lift = vec2(0.0, -size * 0.1 * k);
        p.add(Shape::ellipse_filled(c, half, mix(base, Color32::BLACK, 0.55).gamma_multiply(a)));
        p.add(Shape::ellipse_filled(c + lift, half, base.gamma_multiply(a)));
        p.add(Shape::ellipse_filled(c + lift, half * 0.42, Color32::WHITE.gamma_multiply(a * 0.85)));
    }
    if let Some((grade, age, _)) = fx.word {
        let at = pos2(road.center, road.strike - size * 1.7 - age * 26.0);
        let font = FontId::proportional((size * 0.62).clamp(20.0, 44.0));
        p.text(at, Align2::CENTER_CENTER, grade.name(), font, grade_color(grade).gamma_multiply(1.0 - age));
    }
}
