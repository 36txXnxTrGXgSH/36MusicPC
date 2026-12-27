//! Platine vinyle : la pochette sert d'étiquette, le bras suit la lecture.

use super::{Frame, Info, Visualizer, mix};
use egui::epaint::{Mesh, Vertex};
use egui::{Color32, Pos2, Rect, Shape, Stroke, Ui, Vec2, pos2, vec2};
use std::f32::consts::TAU;

#[derive(Default)]
pub struct Vinyl {
    angle: f32,
    speed: f32,
    arm: f32,
}

fn polar(c: Pos2, r: f32, a: f32) -> Pos2 {
    c + vec2(a.cos(), a.sin()) * r
}

impl Vinyl {
    /// Pochette ronde qui tourne avec le plateau.
    fn label(&self, p: &egui::Painter, center: Pos2, label: f32, f: &Frame<'_>) {
        if let Some(cover) = f.cover {
            let mut mesh = Mesh::with_texture(cover.texture);
            let uv = super::cover_uv(Vec2::splat(1.0), cover.size);
            mesh.vertices.push(Vertex { pos: center, uv: uv.center(), color: Color32::WHITE });
            const N: u32 = 72;
            for i in 0..N {
                let a = i as f32 / N as f32 * TAU;
                let d = vec2(a.cos(), a.sin());
                mesh.vertices.push(Vertex {
                    pos: polar(center, label, a + self.angle),
                    uv: uv.center() + d * uv.size() * 0.5,
                    color: Color32::WHITE,
                });
                mesh.add_triangle(0, i + 1, (i + 1) % N + 1);
            }
            p.add(Shape::mesh(mesh));
        }
    }
}

impl Visualizer for Vinyl {
    fn info(&self) -> Info {
        Info {
            family: crate::Family::Classic,
            id: "vinyle",
            name: "Vinyle",
            description: "Platine tournante, 33 tours par minute",
            animated: true,
            drawn: true,
        }
    }

    fn variants(&self) -> &'static [&'static str] {
        &["Disque noir", "Disque coloré", "Disque illustré"]
    }

    fn paint(&mut self, ui: &mut Ui, rect: Rect, f: &Frame<'_>) {
        // Inertie du plateau : il démarre et s'arrête en douceur.
        let target = if f.playing { 1.0 } else { 0.0 };
        self.speed += (target - self.speed) * (f.dt * 2.2).min(1.0);
        self.angle = (self.angle + self.speed * f.dt * TAU * 33.333 / 60.0) % TAU;
        let progress = if f.duration > 0.0 { (f.position / f.duration) as f32 } else { 0.0 };
        let wanted = if f.playing { 0.25 + 0.75 * progress } else { 0.0 };
        self.arm += (wanted - self.arm) * (f.dt * 2.5).min(1.0);

        let c = f.palette;
        let p = ui.painter();
        let wood = mix(c.surface, c.background, 0.4);
        if f.backdrop {
            p.rect_filled(rect, 0.0, c.background);
        }
        let deck =
            Rect::from_center_size(rect.center(), vec2((rect.height() * 1.28).min(rect.width() * 0.96), 0.0));
        let h = deck.width() / 1.28 * 0.94;
        let deck = Rect::from_center_size(rect.center(), vec2(deck.width(), h));
        // Posé sur une scène, le disque flotte : ni meuble ni bras.
        if f.backdrop {
            p.rect_filled(deck, 18.0, wood);
            p.rect_stroke(deck, 18.0, Stroke::new(1.5, mix(wood, c.text, 0.2)), egui::StrokeKind::Inside);
        }

        let center =
            if f.backdrop { pos2(deck.left() + deck.width() * 0.42, deck.center().y) } else { deck.center() };
        let radius = deck.height() * 0.44;
        p.circle_filled(center + vec2(0.0, radius * 0.02), radius * 1.045, Color32::from_black_alpha(110));
        p.circle_filled(center, radius * 1.03, mix(Color32::from_gray(120), wood, 0.3));
        let wax =
            if f.look.variant == 1 { mix(c.accent, Color32::BLACK, 0.25) } else { Color32::from_gray(14) };
        p.circle_filled(center, radius, wax);
        let picture = f.look.variant == 2 && f.cover.is_some();
        let label = radius * if picture { 0.985 } else { 0.36 };
        if picture {
            self.label(p, center, label, f);
        }
        for i in 0..34 {
            let r = radius * (0.42 + 0.56 * i as f32 / 34.0);
            let g = if i % 9 == 0 { 34 } else { 22 };
            let groove =
                if f.look.variant == 0 { Color32::from_gray(g) } else { Color32::from_black_alpha(g + 14) };
            p.circle_stroke(center, r, Stroke::new(0.8, groove));
        }
        // Reflets fixes : c'est le disque qui tourne, pas la lumière.
        for (a, width) in [(-0.9f32, 0.30f32), (2.24, 0.30)] {
            let mut mesh = Mesh::default();
            for k in 0..=12 {
                let t = k as f32 / 12.0;
                let alpha = ((t * std::f32::consts::PI).sin() * 26.0) as u8;
                let dir = a + (t - 0.5) * width * 2.0;
                let i = mesh.vertices.len() as u32;
                for r in [radius * 0.4, radius * 0.985] {
                    mesh.colored_vertex(polar(center, r, dir), Color32::from_white_alpha(alpha));
                }
                if k > 0 {
                    mesh.add_triangle(i - 2, i - 1, i);
                    mesh.add_triangle(i - 1, i, i + 1);
                }
            }
            p.add(Shape::mesh(mesh));
        }

        if !picture {
            self.label(p, center, label, f);
        }
        if f.cover.is_none() {
            p.circle_filled(center, label, c.accent);
            p.circle_filled(polar(center, label * 0.6, self.angle), label * 0.09, c.surface);
        }
        p.circle_stroke(center, label, Stroke::new(1.5, Color32::from_black_alpha(120)));
        p.circle_filled(center, radius * 0.022, Color32::from_gray(215));

        if !f.backdrop {
            return;
        }
        // Bras : pivot en haut à droite, pointe posée sur le sillon courant.
        let pivot = pos2(deck.right() - deck.width() * 0.11, deck.top() + deck.height() * 0.17);
        let rest = pos2(deck.right() - deck.width() * 0.10, deck.bottom() - deck.height() * 0.14);
        let groove = |t: f32| polar(center, radius * (0.95 - 0.50 * t), 0.30);
        let tip = if self.arm < 0.25 {
            rest + (groove(0.0) - rest) * (self.arm / 0.25)
        } else {
            groove((self.arm - 0.25) / 0.75)
        };
        let metal = Color32::from_gray(205);
        let elbow = tip + (pivot - tip) * 0.16 + vec2(radius * 0.035, 0.0);
        let shadow = vec2(4.0, 6.0);
        let thick = radius * 0.028;
        for (off, col) in [(shadow, Color32::from_black_alpha(70)), (Vec2::ZERO, metal)] {
            p.line_segment([pivot + off, elbow + off], Stroke::new(thick, col));
            p.line_segment([elbow + off, tip + off], Stroke::new(thick * 2.1, col));
        }
        p.circle_filled(pivot, radius * 0.115, mix(wood, Color32::BLACK, 0.35));
        p.circle_filled(pivot, radius * 0.075, Color32::from_gray(170));
        p.circle_filled(pivot, radius * 0.035, Color32::from_gray(90));
        let led = if f.playing { c.accent } else { mix(wood, c.text, 0.25) };
        p.circle_filled(
            deck.left_bottom() + vec2(deck.width() * 0.045, -deck.height() * 0.06),
            radius * 0.028,
            led,
        );
    }
}
