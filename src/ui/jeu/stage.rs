//! La scène de « Pistes » : un guitariste et son public, dessinés en quelques traits.

use super::fx::GOLD;
use super::lanes::POWER;
use crate::theme::mix;
use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};

/// Ce que vivent le guitariste et le public.
pub struct Mood {
    /// Secondes, et battement en cours de 1 à 0.
    pub time: f32,
    pub beat: f32,
    pub joy: f32,
    pub shame: f32,
    pub power: bool,
    /// Santé, de 0 à 1.
    pub life: f32,
    pub color: Color32,
}

/// Projecteurs, public et guitariste. `free` : place libre à gauche du manche.
pub fn draw(p: &Painter, rect: Rect, free: [f32; 2], m: &Mood) {
    let light = if m.power { POWER } else { mix(m.color, GOLD, 0.35) };
    let mid = pos2((free[0] + free[1]) / 2.0, rect.top() + rect.height() * 0.6);
    beam(
        p,
        pos2(mid.x - rect.width() * 0.05, rect.top()),
        mid,
        rect.height() * 0.15,
        light,
        0.10 + 0.08 * m.beat,
    );
    crowd(p, rect, m);
    let tall = (rect.height() * 0.42).min((free[1] - free[0]) * 1.35);
    if tall > 90.0 {
        player(p, mid, tall, m, light);
    }
}

fn beam(p: &Painter, from: Pos2, to: Pos2, wide: f32, color: Color32, alpha: f32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(from, color.gamma_multiply(alpha * 1.6));
    mesh.colored_vertex(to - vec2(wide, 0.0), color.gamma_multiply(alpha * 0.2));
    mesh.colored_vertex(to + vec2(wide, 0.0), color.gamma_multiply(alpha * 0.2));
    mesh.add_triangle(0, 1, 2);
    p.add(Shape::mesh(mesh));
    let floor = vec2(wide * 1.1, wide * 0.22);
    p.add(Shape::ellipse_filled(to, floor, color.gamma_multiply(alpha * 0.9)));
}

/// Têtes et bras au premier plan. Plus le public est content, plus les bras se lèvent.
fn crowd(p: &Painter, rect: Rect, m: &Mood) {
    let skin = Color32::from_rgb(10, 11, 17);
    let r = rect.height() * 0.021;
    let joy = ((m.life - 0.25) * 1.5).clamp(0.0, 1.0);
    for row in 0..2 {
        let step = r * 3.6;
        let n = (rect.width() / step) as i32 + 1;
        for i in 0..n {
            let seed = (i * 7 + row * 3) as f32;
            let x = rect.left() + (i as f32 + 0.5 * row as f32) * step + (seed * 1.7).sin() * r * 0.6;
            let hop = m.beat * r * (0.3 + joy) * (0.6 + 0.4 * (seed * 2.3).sin());
            let y = rect.bottom() - r * (3.4 - row as f32 * 1.7) + (seed * 1.3).cos() * r * 0.4 - hop;
            let head = pos2(x, y);
            let shade = mix(skin, m.color, 0.05 + 0.04 * (1 - row) as f32);
            p.circle_filled(head, r, shade);
            p.rect_filled(
                Rect::from_center_size(head + vec2(0.0, r * 2.4), vec2(r * 2.6, r * 3.2)),
                r,
                shade,
            );
            if (seed * 3.1).sin() * 0.5 + 0.5 < joy {
                let wave = (m.time * 3.0 + seed).sin() * r * 0.8;
                let arm = Stroke::new(r * 0.55, shade);
                for side in [-1.0, 1.0] {
                    let hand = head + vec2(side * r * 1.5 + wave, -r * (1.6 + 1.6 * joy));
                    p.line_segment([head + vec2(side * r * 1.2, r * 1.2), hand], arm);
                    p.circle_filled(hand, r * 0.38, shade);
                }
            }
        }
    }
}

/// Le guitariste, de `tall` pixels, debout sur `foot`.
fn player(p: &Painter, foot: Pos2, tall: f32, m: &Mood, light: Color32) {
    let u = tall / 8.0;
    // Une erreur le fige, la réussite le fait bouger, l'énergie le fait sauter.
    let life = 1.0 - m.shame;
    let swing = (m.time * 4.2).sin() * 0.25 * life;
    let jump = if m.power { (m.time * 5.5).sin().abs() * 0.9 } else { m.beat * 0.16 * life };
    let at = |x: f32, y: f32| foot + vec2(x, -y) * u;
    let lift = vec2(0.0, -jump * u);
    let cloth = Color32::from_rgb(34, 36, 48);
    let shirt = mix(m.color, Color32::BLACK, 0.35);
    let skin = Color32::from_rgb(214, 160, 124);
    let limb = |a: Pos2, b: Pos2, w: f32, c: Color32| {
        p.line_segment([a, b], Stroke::new(w * u, c));
        p.circle_filled(b, w * u / 2.0, c);
        p.circle_filled(a, w * u / 2.0, c);
    };
    let hip = at(0.0, 3.3) + lift;
    let bend = 0.3 + 0.2 * m.beat * life;
    for side in [-1.0f32, 1.0] {
        let tuck = if m.power { jump * 0.7 } else { 0.0 };
        let knee =
            at(side * (0.75 + tuck * 0.5), 1.75 + tuck * 0.3) + lift + vec2(side * bend * u * 0.4, 0.0);
        let heel = at(side * (0.95 - tuck * 0.4), 0.15 + tuck * 0.4) + lift;
        limb(hip + vec2(side * 0.3 * u, 0.0), knee, 0.62, cloth);
        limb(knee, heel, 0.5, cloth);
        limb(heel, heel + vec2(side * 0.45 * u, 0.0), 0.36, Color32::from_gray(210));
    }
    let neck = at(swing * 0.8 + m.shame * 0.25, 5.75) + lift;
    limb(hip, neck - vec2(0.0, -0.45 * u), 1.35, shirt);
    // La tête : elle suit le temps, ou se baisse après une erreur.
    let nod = Vec2::angled(-1.35 + swing * 0.5 + m.shame * 0.75) * u * (0.95 - 0.12 * m.beat * life);
    let head = neck + nod;
    limb(neck, head, 0.4, skin);
    let hair = Color32::from_rgb(46, 30, 26);
    for i in 0..5 {
        let a = 2.3 + i as f32 * 0.5 + swing * 1.4;
        limb(head, head + Vec2::angled(-a) * u * (0.72 + 0.12 * (i % 2) as f32), 0.42, hair);
    }
    p.circle_filled(head, u * 0.56, skin);
    let side = vec2(0.2 * u, 0.0);
    if m.shame > 0.25 {
        // Gêné : yeux fermés, bouche tombante, joues rouges.
        p.line_segment([head - side * 1.4, head - side * 0.4], Stroke::new(u * 0.09, hair));
        p.line_segment([head + side * 0.4, head + side * 1.4], Stroke::new(u * 0.09, hair));
        p.circle_filled(head + vec2(0.3, 0.2) * u, u * 0.1, Color32::from_rgb(232, 110, 100));
        p.line_segment(
            [head + vec2(-0.14, 0.34) * u, head + vec2(0.16, 0.28) * u],
            Stroke::new(u * 0.09, hair),
        );
    } else {
        p.circle_filled(head - side, u * 0.08, hair);
        p.circle_filled(head + side, u * 0.08, hair);
        let grin = 0.12 + 0.12 * m.joy.max(f32::from(u8::from(m.power)));
        p.add(Shape::ellipse_filled(
            head + vec2(0.0, 0.26) * u,
            vec2(0.2, grin) * u,
            Color32::from_rgb(120, 30, 40),
        ));
    }
    // La guitare, relevée quand tout va bien, dressée pendant l'énergie.
    let tilt = match () {
        () if m.power => -1.05 + 0.3 * (m.time * 5.0).sin(),
        () => -0.35 - 0.3 * m.joy + 0.35 * m.shame + swing * 0.3,
    };
    let way = Vec2::angled(tilt);
    let body = hip + vec2(-0.35, -0.75) * u;
    let nut = body + way * u * 3.5;
    let paint = if m.power { POWER } else { light };
    if m.power {
        p.line_segment([body, nut], Stroke::new(u * 0.9, POWER.gamma_multiply(0.25)));
    }
    limb(body, nut, 0.24, Color32::from_rgb(96, 62, 40));
    limb(nut, nut + way * u * 0.55, 0.42, paint);
    for (k, r) in [(-0.45, 0.74), (0.35, 0.58)] {
        p.circle_filled(body + way * u * k, u * r, paint);
    }
    p.circle_filled(body + way * u * 0.1, u * 0.24, Color32::from_gray(24));
    let left = body + way * u * (2.6 - 0.5 * (m.time * 3.0).sin() * life);
    let pick =
        body + way * u * 0.1 + way.rot90() * u * (0.3 * (m.time * 17.0).sin() * m.joy.max(0.15) * life);
    let front = neck + vec2(0.55, 0.45) * u;
    limb(front, front.lerp(left, 0.5) + vec2(0.25, 0.4) * u, 0.4, shirt);
    limb(front.lerp(left, 0.5) + vec2(0.25, 0.4) * u, left, 0.34, skin);
    let back = neck + vec2(-0.55, 0.45) * u;
    if m.shame > 0.45 {
        // Une main sur la nuque.
        let elbow = back + vec2(-0.9, -0.5) * u;
        limb(back, elbow, 0.4, shirt);
        limb(elbow, head + vec2(-0.45, -0.1) * u, 0.34, skin);
    } else {
        let elbow = back.lerp(pick, 0.5) + vec2(-0.75, 0.25) * u;
        limb(back, elbow, 0.4, shirt);
        limb(elbow, pick, 0.34, skin);
    }
}
