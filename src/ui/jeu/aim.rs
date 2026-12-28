//! Image du jeu « Cibles » : cercles, glissés et roues.

use super::fx::{Fx, GOLD};
use crate::fonts::bold;
use crate::theme::mix;
use egui::{Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};
use m36_jeux::aim::{CENTER, LOOSE, Run, State, Target, WIDE};
use m36_jeux::tune::Mod;
use std::f32::consts::TAU;

/// Terrain centré dans la vue.
#[derive(Clone, Copy)]
pub struct Field {
    pub rect: Rect,
}

impl Field {
    pub fn new(view: Rect) -> Self {
        let h = (view.height() * 0.8).min(view.width() * 0.92 / WIDE);
        Self {
            rect: Rect::from_center_size(view.center() + vec2(0.0, view.height() * 0.03), vec2(h * WIDE, h)),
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

/// Trajet d'un glissé, en points de l'écran.
fn path(f: &Field, t: &Target) -> Vec<Pos2> {
    (0..=18).map(|i| f.place(t.along(i as f32 / 18.0))).collect()
}

/// Opacité d'un objet : il apparaît en fondu ; « Caché », il s'efface avant son instant.
fn alpha(run: &Run, left: f64) -> f32 {
    let shown = (1.0 - left / run.tune.approach()) as f32;
    if run.mods.has(Mod::Hidden) {
        (shown * 2.5).min((0.7 - shown) / 0.3).clamp(0.0, 1.0)
    } else {
        (shown * 2.6).clamp(0.0, 1.0)
    }
}

/// `beat` : battement en cours, de 1 à 0 ; `hot` : moment fort.
pub fn draw(p: &Painter, f: &Field, run: &Run, ms: f64, colors: [Color32; 2], hot: f32, fx: &Fx) {
    let unit = f.rect.height();
    let r = run.tune.radius() * unit;
    let ahead = run.tune.approach();
    let ground = f.rect.expand(r * 0.6);
    p.rect_filled(ground, 18.0, Color32::from_black_alpha(90));
    if hot > 0.0 {
        let edge = Stroke::new(2.0 + 4.0 * hot, mix(colors[0], GOLD, 0.5).gamma_multiply(0.25 + 0.5 * hot));
        p.rect_stroke(ground, 18.0, edge, egui::StrokeKind::Outside);
    }
    let list: Vec<_> = run.visible(ms).collect();
    // Chemin vers la cible suivante.
    for w in list.windows(2) {
        let (a, b) = (f.place(w[0].1.exit()), f.place(w[1].1.at));
        let gap = b - a;
        if w[1].1.number > 1 && gap.length() > r * 2.4 {
            let d = gap.normalized() * (r * 1.15);
            p.line_segment([a + d, b - d], Stroke::new(2.0, Color32::from_white_alpha(46)));
        }
    }
    for (i, t, state) in list.into_iter().rev() {
        if t.wheel {
            wheel(p, f, run, i, ms, colors);
            continue;
        }
        let left = f64::from(t.ms) - ms;
        let following = matches!(state, State::Following { .. });
        let a = if following { 1.0 } else { alpha(run, left) };
        let color = mix(colors[0], colors[1], f32::from(t.number - 1) / 8.0);
        if t.path() {
            track(p, f, run, t, ms, color, a.max(if left < 0.0 { 0.6 } else { 0.0 }));
        }
        let c = f.place(t.at);
        if let State::Following { held, .. } = state {
            let ball = f.place(t.ball(ms));
            let loose = Stroke::new(3.0, if held { GOLD } else { Color32::from_white_alpha(70) });
            p.circle_stroke(ball, r * LOOSE * if held { 1.0 } else { 0.7 }, loose);
            p.circle_filled(ball, r * 0.9, color);
            p.circle_stroke(ball, r * 0.9, Stroke::new(3.0, Color32::WHITE));
            if !matches!(state, State::Following { next: 1, head: None, .. }) {
                continue;
            }
        }
        p.circle_filled(c, r, mix(color, Color32::BLACK, 0.35).gamma_multiply(a));
        p.circle_filled(c, r * 0.8, color.gamma_multiply(a));
        p.circle_stroke(c, r, Stroke::new((r * 0.12).max(2.0), Color32::WHITE.gamma_multiply(a)));
        let font = FontId::proportional(r * 0.95);
        p.text(c, Align2::CENTER_CENTER, t.number.to_string(), font, Color32::WHITE.gamma_multiply(a));
        if left > 0.0 && !run.mods.has(Mod::Hidden) {
            let ring = r * (1.0 + 2.4 * (left / ahead) as f32);
            p.circle_stroke(c, ring, Stroke::new(3.0, color.gamma_multiply(a * 0.95)));
        }
    }
    if let Some(w) = &fx.word {
        if w.ring {
            let edge = Stroke::new(4.0 * (1.0 - w.age), w.color.gamma_multiply(1.0 - w.age));
            p.circle_stroke(w.at, r * (1.0 + w.age * 0.9), edge);
        }
        fx.draw_word(p, (r * 0.7).clamp(16.0, 34.0), Some(w.at - vec2(0.0, r * 1.4)));
    }
}

/// Tuyau d'un glissé, ses étapes et sa flèche de retour.
fn track(p: &Painter, f: &Field, run: &Run, t: &Target, ms: f64, color: Color32, a: f32) {
    let r = run.tune.radius() * f.rect.height();
    let line = path(f, t);
    let ends = [line[0], line[line.len() - 1]];
    for (wide, c) in [(1.9, Color32::from_gray(150)), (1.66, mix(color, Color32::BLACK, 0.74))] {
        let c = c.gamma_multiply(a);
        p.add(Shape::line(line.clone(), Stroke::new(r * wide, c)));
        for e in ends {
            p.circle_filled(e, r * wide / 2.0, c);
        }
    }
    let lap = t.lap(ms);
    let laps = f32::from(t.laps);
    // Étapes restantes du passage en cours.
    let per = t.steps() / u32::from(t.laps);
    for i in 1..per {
        let k = i as f32 / per as f32;
        let on = lap % 2.0;
        let ahead = if on <= 1.0 { k > on } else { k < 2.0 - on };
        if ahead {
            p.circle_filled(f.place(t.along(k)), r * 0.16, Color32::WHITE.gamma_multiply(a * 0.8));
        }
    }
    if lap.floor() + 1.0 < laps {
        let far = (lap as u32).is_multiple_of(2);
        let (tip, near) = if far { (ends[1], line[line.len() - 3]) } else { (ends[0], line[2]) };
        let way = (near - tip).normalized();
        let side = way.rot90();
        let pulse = 1.0 + 0.12 * (ms / 90.0).sin() as f32;
        let at = |x: f32, y: f32| tip + (way * x + side * y) * r * pulse;
        let edge = Stroke::new(r * 0.2, Color32::WHITE.gamma_multiply(a));
        p.add(Shape::line(vec![at(-0.2, -0.45), at(0.35, 0.0), at(-0.2, 0.45)], edge));
    }
}

fn wheel(p: &Painter, f: &Field, run: &Run, i: usize, ms: f64, colors: [Color32; 2]) {
    let t = &run.targets[i];
    let c = f.place(CENTER);
    let unit = f.rect.height();
    let left = f64::from(t.ms) - ms;
    let a = (1.0 - left / run.tune.approach()).clamp(0.0, 1.0) as f32;
    let (turned, paid) = match run.states[i] {
        State::Turning { turned, paid, .. } => (turned, paid),
        _ => (0.0, 0),
    };
    let need = run.need(t);
    let done = turned.abs() / TAU / need;
    let big = unit * 0.36;
    p.circle_filled(c, big, Color32::from_black_alpha((150.0 * a) as u8));
    p.circle_stroke(c, big, Stroke::new(4.0, Color32::from_white_alpha((90.0 * a) as u8)));
    // Le temps qui reste resserre l'anneau.
    let time = ((t.end() - ms) / f64::from(t.length)).clamp(0.0, 1.0) as f32;
    p.circle_stroke(c, big * (0.12 + 0.88 * time), Stroke::new(3.0, colors[1].gamma_multiply(a)));
    let full = done >= 1.0;
    let color = if full { GOLD } else { colors[0] };
    let n = (done.min(1.0) * 60.0) as usize;
    let dot = |k: f32, r: f32| c + vec2((k - TAU / 4.0).cos(), (k - TAU / 4.0).sin()) * r;
    if n > 1 {
        let arc = (0..=n).map(|k| dot(k as f32 * TAU / 60.0, big * 1.06)).collect();
        p.add(Shape::line(arc, Stroke::new(big * 0.09, color.gamma_multiply(a))));
    }
    for k in 0..3 {
        let b = turned + k as f32 * TAU / 3.0;
        p.line_segment(
            [dot(b, big * 0.25), dot(b, big * 0.86)],
            Stroke::new(big * 0.06, color.gamma_multiply(a * 0.8)),
        );
        p.circle_filled(dot(b, big * 0.86), big * 0.06, Color32::WHITE.gamma_multiply(a));
    }
    let white = Color32::WHITE.gamma_multiply(a);
    let (text, size) = if full {
        (format!("+{}", 1000 * u64::from(paid.saturating_sub(need as u32))), 0.2)
    } else {
        ("Tournez !".into(), 0.15)
    };
    p.circle_filled(c, big * 0.24, Color32::from_black_alpha((170.0 * a) as u8));
    p.text(
        c - vec2(0.0, big * 1.26),
        Align2::CENTER_CENTER,
        text,
        bold(big * size),
        if full { GOLD } else { white },
    );
}

/// « Lampe » : tout est noir, sauf autour de la main. Le cercle se resserre avec la série.
pub fn lamp(p: &Painter, rect: Rect, at: Pos2, combo: u32) {
    let r = rect.height()
        * if combo >= 100 {
            0.15
        } else if combo >= 50 {
            0.19
        } else {
            0.24
        };
    let far = rect.width() + rect.height();
    let mut mesh = Mesh::default();
    let dark = Color32::from_black_alpha(250);
    let n = 40u32;
    for i in 0..=n {
        let a = i as f32 * TAU / n as f32;
        let d = vec2(a.cos(), a.sin());
        for (k, c) in [(r, Color32::TRANSPARENT), (r * 1.35, dark), (far, dark)] {
            mesh.colored_vertex(at + d * k, c);
        }
        if i > 0 {
            let v = i * 3;
            for q in 0..2 {
                mesh.add_triangle(v - 3 + q, v - 2 + q, v + q);
                mesh.add_triangle(v - 2 + q, v + q, v + 1 + q);
            }
        }
    }
    p.add(Shape::mesh(mesh));
}

/// Main de la démonstration ou de la manette.
pub fn hand(p: &Painter, at: Pos2, color: Color32) {
    p.add(Shape::circle_filled(at, 13.0, color.gamma_multiply(0.35)));
    p.add(Shape::circle_filled(at, 7.0, Color32::WHITE));
}

/// Barre de santé, en haut au milieu.
pub fn health(p: &Painter, rect: Rect, life: f32, colors: [Color32; 2], time: f32) {
    let size = vec2((rect.width() * 0.34).clamp(180.0, 620.0), (rect.height() * 0.018).max(9.0));
    let bar = Rect::from_center_size(pos2(rect.center().x, rect.top() + rect.height() * 0.035 + 8.0), size);
    let r = size.y / 2.0;
    p.rect_filled(bar.expand(3.0), r + 3.0, Color32::from_black_alpha(170));
    let low = life < 0.3;
    let alert = Color32::from_rgb(255, 80, 80);
    let color = if low {
        mix(alert, Color32::WHITE, 0.25 + 0.25 * (time * 9.0).sin())
    } else {
        mix(colors[0], Color32::WHITE, 0.2)
    };
    let full = Rect::from_min_size(bar.min, vec2(bar.width() * life, bar.height()));
    p.rect_filled(full, r, color);
    p.circle_filled(pos2(full.right(), bar.center().y), size.y * 0.85, Color32::WHITE);
}

/// Fond : deux ambiances qui ne se montrent jamais ensemble. Tant que tout va bien, l'animation
/// reste visible et colorée ; en danger, elle s'éteint sous un voile rouge.
pub fn mood(p: &Painter, rect: Rect, life: f32, hit: f32, color: Color32) {
    if life > 0.45 {
        if hit > 0.0 {
            // Une touche réussie fait respirer le bas de l'image.
            let mut mesh = Mesh::default();
            let top = rect.bottom() - rect.height() * 0.3;
            let glow = color.gamma_multiply(0.16 * hit);
            for (y, c) in [(top, Color32::TRANSPARENT), (rect.bottom(), glow)] {
                mesh.colored_vertex(pos2(rect.left(), y), c);
                mesh.colored_vertex(pos2(rect.right(), y), c);
            }
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(1, 2, 3);
            p.add(Shape::mesh(mesh));
        }
    } else {
        let k = 1.0 - life / 0.45;
        p.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(40, 2, 8, (90.0 + 110.0 * k) as u8));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn hidden_circles_vanish_before_their_time() {
        use m36_jeux::Level;
        use m36_jeux::tune::Mods;
        let mut mods = Mods::default();
        let plain = Run::new(Vec::new(), Level::Normal, mods);
        mods.toggle(Mod::Hidden);
        let hidden = Run::new(Vec::new(), Level::Normal, mods);
        let ahead = plain.tune.approach();
        assert_eq!((alpha(&plain, 0.0), alpha(&hidden, ahead * 0.3)), (1.0, 0.0));
        assert!(alpha(&hidden, ahead * 0.6) > 0.9);
    }
}
