//! Image de « Récolte » : des fruits tombent vers un panier.

use super::aim::Field;
use super::fx::Fx;
use crate::theme::mix;
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};
use m36_jeux::catch::{Kind, Run, half};
use m36_jeux::tune::Mod;

/// Couleur, feuille ou non, et allongement de chaque fruit.
const FRUITS: [([u8; 3], [f32; 2]); 5] = [
    ([226, 62, 66], [1.0, 0.94]),
    ([250, 150, 50], [1.0, 1.0]),
    ([130, 200, 74], [0.86, 1.06]),
    ([146, 88, 196], [0.94, 1.02]),
    ([246, 110, 140], [0.96, 1.04]),
];

/// Hauteur du panier dans le terrain.
const FLOOR: f32 = 0.93;

pub fn place(f: &Field, x: f32) -> Pos2 {
    pos2(f.rect.left() + x * f.rect.width(), f.rect.top() + f.rect.height() * FLOOR)
}

fn fruit(p: &Painter, at: Pos2, r: f32, i: usize, a: f32) {
    let (c, [w, h]) = FRUITS[i % FRUITS.len()];
    let color = Color32::from_rgb(c[0], c[1], c[2]);
    let dim = |c: Color32| c.gamma_multiply(a);
    p.add(Shape::ellipse_filled(at, vec2(r * w, r * h), dim(mix(color, Color32::BLACK, 0.35))));
    p.add(Shape::ellipse_filled(at - vec2(r, r) * 0.07, vec2(r * w, r * h) * 0.88, dim(color)));
    p.add(Shape::ellipse_filled(
        at - vec2(r * 0.36, r * 0.4),
        vec2(r * 0.22, r * 0.16),
        dim(Color32::from_white_alpha(170)),
    ));
    let top = at - vec2(0.0, r * h * 0.92);
    p.line_segment(
        [top, top - vec2(-r * 0.1, r * 0.34)],
        Stroke::new(r * 0.13, dim(Color32::from_rgb(94, 66, 44))),
    );
    let leaf = vec![
        top - vec2(0.0, r * 0.08),
        top + vec2(r * 0.3, -r * 0.38),
        top + vec2(r * 0.66, -r * 0.24),
        top + vec2(r * 0.36, -r * 0.02),
    ];
    p.add(Shape::convex_polygon(leaf, dim(Color32::from_rgb(86, 176, 84)), Stroke::NONE));
}

pub fn draw(p: &Painter, f: &Field, run: &Run, ms: f64, color: Color32, hot: f32, fx: &Fx) {
    let ground = f.rect.expand(14.0);
    p.rect_filled(ground, 18.0, Color32::from_black_alpha(90));
    if hot > 0.0 {
        let edge = Stroke::new(2.0 + 4.0 * hot, super::fx::GOLD.gamma_multiply(0.25 + 0.4 * hot));
        p.rect_stroke(ground, 18.0, edge, egui::StrokeKind::Outside);
    }
    let r = run.tune.radius() * f.rect.height() * 0.62;
    let look = run.tune.approach() * 1.35;
    let floor = place(f, 0.0).y;
    p.line_segment(
        [pos2(f.rect.left(), floor + r * 0.9), pos2(f.rect.right(), floor + r * 0.9)],
        Stroke::new(2.0, Color32::from_white_alpha(50)),
    );
    for (i, b) in run.coming().iter().enumerate() {
        let k = ((f64::from(b.ms) - ms) / look) as f32;
        if k > 1.0 {
            break;
        }
        let at = pos2(place(f, b.x).x, floor - k * (floor - f.rect.top()) - r * 0.4);
        let mut a = ((1.0 - k) * 8.0).clamp(0.0, 1.0);
        if run.mods.has(Mod::Hidden) {
            a = a.min(((k - 0.35) / 0.2).clamp(0.0, 1.0));
        }
        // Le même fruit garde sa forme pendant toute sa chute.
        let kind = (run.falls.len() - run.coming().len() + i) * 7 / 3;
        match b.kind {
            Kind::Fruit => fruit(p, at, r, kind, a),
            Kind::Drop => {
                let (c, _) = FRUITS[kind % FRUITS.len()];
                p.circle_filled(at, r * 0.4, Color32::from_rgb(c[0], c[1], c[2]).gamma_multiply(a));
            }
            Kind::Banana => {
                let turn = ms as f32 / 300.0 + b.x * 9.0;
                let arc: Vec<Pos2> = (0..=8)
                    .map(|j| {
                        let t = turn + 0.5 + j as f32 * 0.27;
                        at + vec2(t.cos(), t.sin()) * r * 0.7
                    })
                    .collect();
                p.add(Shape::line(
                    arc,
                    Stroke::new(r * 0.36, Color32::from_rgb(255, 222, 80).gamma_multiply(a)),
                ));
            }
        }
    }
    basket(p, place(f, run.x), half(&run.tune) * f.rect.width(), color, fx);
}

/// Le panier : il s'élargit d'un souffle quand un fruit y tombe.
fn basket(p: &Painter, at: Pos2, half: f32, color: Color32, fx: &Fx) {
    let w = half * (1.0 + 0.05 * fx.flash[0]);
    let h = half * 0.62;
    let top = at + vec2(0.0, h * 0.12);
    let sad = fx.shame;
    let body = mix(mix(color, Color32::BLACK, 0.25), Color32::from_gray(80), sad * 0.6);
    let shape =
        vec![top + vec2(-w, 0.0), top + vec2(w, 0.0), top + vec2(w * 0.72, h), top + vec2(-w * 0.72, h)];
    p.add(Shape::convex_polygon(shape, body, Stroke::new(2.0, Color32::from_black_alpha(160))));
    for i in 1..5 {
        let x = -1.0 + i as f32 * 0.4;
        let line = [top + vec2(x * w, 0.0), top + vec2(x * w * 0.72, h)];
        p.line_segment(line, Stroke::new(1.5, Color32::from_black_alpha(90)));
    }
    let lip = Rect::from_center_size(top, vec2(w * 2.12, h * 0.2));
    p.rect_filled(lip, h * 0.1, mix(color, Color32::WHITE, 0.25 + 0.4 * fx.flash[0]));
    // Deux yeux : le panier regarde vers le haut, ou les ferme après un raté.
    for side in [-0.3, 0.3] {
        let eye = top + vec2(w * side, h * 0.52);
        if sad > 0.3 {
            p.line_segment(
                [eye - vec2(w * 0.07, 0.0), eye + vec2(w * 0.07, 0.0)],
                Stroke::new(2.5, Color32::WHITE),
            );
        } else {
            p.circle_filled(eye, w * 0.09, Color32::WHITE);
            p.circle_filled(eye - vec2(0.0, w * 0.03), w * 0.045, Color32::BLACK);
        }
    }
}
