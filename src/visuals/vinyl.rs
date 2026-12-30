//! Platine vinyle : la pochette sert d'étiquette, le bras suit la lecture, et le disque suit la main.

use super::{Frame, Info, Visualizer, gpu, mix};
use egui::epaint::{Mesh, Vertex};
use egui::{Color32, Pos2, Rect, Shape, Stroke, Ui, Vec2, pos2, vec2};
use std::f32::consts::{PI, TAU};

/// Largeur du meuble sur sa hauteur.
const WIDE: f32 = 1.28;

#[derive(Default)]
pub struct Vinyl {
    /// Tours faits, vitesse et glissement quand le son ne suit pas la main.
    turn: f32,
    speed: f32,
    slip: f32,
    arm: f32,
    /// Le meuble est dessiné par la carte graphique ; sur une scène, le disque flotte.
    deck: bool,
}

fn polar(c: Pos2, r: f32, a: f32) -> Pos2 {
    c + vec2(a.cos(), a.sin()) * r
}

/// Meuble, centre et rayon du disque dans la vue.
pub fn disc(rect: Rect) -> (Rect, Pos2, f32) {
    let h = rect.height().min(rect.width() * 0.96 / WIDE) * 0.94;
    let deck = Rect::from_center_size(rect.center(), vec2(h * WIDE / 0.94, h));
    (deck, pos2(deck.left() + deck.width() * 0.42, deck.center().y), h * 0.44)
}

/// Pièce de métal ronde et allongée le long d'une ligne, claire au milieu, au bord lissé.
fn tube(p: &egui::Painter, line: &[Pos2], half: f32, light: Color32, dark: Color32) {
    let mut mesh = Mesh::default();
    let clear = |c: Color32| Color32::from_rgba_premultiplied(0, 0, 0, 0).lerp_to_gamma(c, 0.0);
    let steps: [(f32, Color32); 6] = [
        (-half - 0.8, clear(dark)),
        (-half, dark),
        (-half * 0.35, light),
        (half * 0.1, mix(light, dark, 0.35)),
        (half, dark),
        (half + 0.8, clear(dark)),
    ];
    for (i, at) in line.iter().enumerate() {
        let from = line[i.saturating_sub(1)];
        let to = line[(i + 1).min(line.len() - 1)];
        let side = (to - from).normalized().rot90();
        let first = mesh.vertices.len() as u32;
        for (d, c) in steps {
            mesh.colored_vertex(*at + side * d, c);
        }
        if i > 0 {
            for k in 0..steps.len() as u32 - 1 {
                let (a, b) = (first - steps.len() as u32 + k, first + k);
                mesh.add_triangle(a, a + 1, b);
                mesh.add_triangle(a + 1, b + 1, b);
            }
        }
    }
    p.add(Shape::mesh(mesh));
}

fn curve(a: Pos2, b: Pos2, c: Pos2, d: Pos2) -> Vec<Pos2> {
    (0..=20)
        .map(|i| {
            let t = i as f32 / 20.0;
            let s = 1.0 - t;
            let v = a.to_vec2() * (s * s * s)
                + b.to_vec2() * (3.0 * s * s * t)
                + c.to_vec2() * (3.0 * s * t * t)
                + d.to_vec2() * (t * t * t);
            v.to_pos2()
        })
        .collect()
}

impl Vinyl {
    /// Pochette ronde qui tourne avec le plateau.
    fn label(&self, p: &egui::Painter, center: Pos2, label: f32, angle: f32, f: &Frame<'_>, light: Color32) {
        let Some(cover) = f.cover else { return };
        let mut mesh = Mesh::with_texture(cover.texture);
        let uv = super::cover_uv(Vec2::splat(1.0), cover.size);
        mesh.vertices.push(Vertex { pos: center, uv: uv.center(), color: light });
        const N: u32 = 96;
        for i in 0..N {
            let a = i as f32 / N as f32 * TAU;
            let d = vec2(a.cos(), a.sin());
            mesh.vertices.push(Vertex {
                pos: polar(center, label, a + angle),
                uv: uv.center() + d * uv.size() * 0.5,
                color: light,
            });
            mesh.add_triangle(0, i + 1, (i + 1) % N + 1);
        }
        p.add(Shape::mesh(mesh));
    }

    /// Place du diamant : au repos hors du disque, puis sur le sillon courant.
    fn needle(&self, deck: Rect, center: Pos2, radius: f32) -> Pos2 {
        let rest = pos2(deck.right() - deck.width() * 0.10, deck.bottom() - deck.height() * 0.14);
        let groove = |t: f32| polar(center, radius * (0.95 - 0.47 * t), 0.30);
        if self.arm < 0.25 {
            rest + (groove(0.0) - rest) * (self.arm / 0.25)
        } else {
            groove((self.arm - 0.25) / 0.75)
        }
    }

    /// Avance le disque et le bras d'une image.
    fn turn(&mut self, f: &Frame<'_>) {
        if f.hand.ready {
            (self.turn, self.speed, self.slip) = (f.hand.turn, f.hand.speed, f.hand.slip);
        } else {
            // Inertie du plateau : il démarre et s'arrête en douceur.
            let target = if f.playing { 1.0 } else { 0.0 };
            self.speed += (target - self.speed) * (f.dt * 2.2).min(1.0);
            self.turn = (self.turn + self.speed * f.dt * 33.333 / 60.0).fract();
            self.slip = (self.slip + (self.speed - 1.0) * f.dt * 33.333 / 60.0).fract();
        }
        let progress = if f.duration > 0.0 { (f.position / f.duration) as f32 } else { 0.0 };
        let wanted = if f.playing || f.hand.held { 0.25 + 0.75 * progress } else { 0.0 };
        self.arm += (wanted - self.arm) * (f.dt * 2.5).min(1.0);
    }
}

impl Visualizer for Vinyl {
    fn info(&self) -> Info {
        Info {
            family: crate::Family::Classic,
            id: "vinyle",
            name: "Vinyle",
            description: "Une platine 33 tours : prenez le disque en main pour scratcher",
            animated: true,
            drawn: true,
        }
    }

    fn variants(&self) -> &'static [&'static str] {
        gpu::Kind::Deck.variants()
    }

    fn shader(&mut self, f: &Frame<'_>) -> Option<gpu::Shader> {
        self.turn(f);
        self.deck = f.backdrop;
        if !self.deck {
            return None;
        }
        // Diamant et doigt, en rayons depuis le centre du disque : la taille de la vue n'y change rien.
        let (deck, center, radius) = disc(Rect::from_min_size(Pos2::ZERO, vec2(WIDE, 1.0)));
        let needle = (self.needle(deck, center, radius) - center) / radius;
        let h = f.hand;
        let finger = h.at.unwrap_or_default();
        let mut s = gpu::shader(gpu::Kind::Deck, f, [f.palette.accent, f.palette.secondary, Color32::BLACK]);
        let u = &mut s.uniforms;
        u.view = [
            [self.turn, self.speed, h.heat, if h.ready { h.fader } else { 1.0 }],
            [needle.x, -needle.y, finger.x, -finger.y],
            [f32::from(u8::from(h.held)), h.flip, self.slip, f32::from(u8::from(f.playing))],
            [0.0; 4],
        ];
        Some(s)
    }

    fn paint(&mut self, ui: &mut Ui, rect: Rect, f: &Frame<'_>) {
        let c = f.palette;
        let p = ui.painter();
        let (deck, mut center, radius) = disc(rect);
        let angle = self.turn * TAU;
        let picture = f.look.variant == 2 && f.cover.is_some();
        let label = radius * if picture { 0.985 } else { 0.36 };
        // Posé sur une scène, le disque flotte : ni meuble ni bras.
        if !self.deck {
            center = deck.center();
            p.circle_filled(
                center + vec2(0.0, radius * 0.02),
                radius * 1.045,
                Color32::from_black_alpha(110),
            );
            p.circle_filled(center, radius * 1.03, Color32::from_gray(90));
            let black = Color32::from_gray(14);
            let wax = if f.look.variant == 1 { mix(c.accent, Color32::BLACK, 0.25) } else { black };
            p.circle_filled(center, radius, wax);
        }
        // Lumière reçue : celle de la lampe, puis celle de la salle quand le disque est tenu.
        let hot = f.hand.heat.clamp(0.0, 1.0);
        let club = mix(Color32::WHITE, if f.hand.speed >= 0.0 { c.accent } else { c.secondary }, 0.35);
        let light = mix(Color32::from_rgb(255, 246, 232), mix(club, Color32::BLACK, 0.22), hot);
        self.label(p, center, label, angle, f, light);
        if picture || !self.deck {
            for i in 0..34 {
                let r = radius * (0.42 + 0.56 * i as f32 / 34.0);
                let dark = if i % 9 == 0 { 40 } else { 26 };
                p.circle_stroke(center, r, Stroke::new(0.8, Color32::from_black_alpha(dark)));
            }
            // Reflets fixes : c'est le disque qui tourne, pas la lumière.
            for (a, width) in [(-0.9f32, 0.30f32), (2.24, 0.30)] {
                let mut mesh = Mesh::default();
                for k in 0..=12 {
                    let t = k as f32 / 12.0;
                    let alpha = ((t * PI).sin() * 30.0) as u8;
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
        }
        if !picture && !self.deck {
            self.label(p, center, label, angle, f, light);
        }
        if f.cover.is_none() {
            p.circle_filled(center, label, mix(c.accent, Color32::BLACK, 0.12));
            p.circle_stroke(center, label * 0.86, Stroke::new(1.0, Color32::from_white_alpha(70)));
            p.circle_filled(polar(center, label * 0.6, angle), label * 0.09, c.surface);
        }
        p.circle_stroke(center, label, Stroke::new(1.5, Color32::from_black_alpha(120)));
        p.circle_filled(center + vec2(1.0, 1.5), radius * 0.026, Color32::from_black_alpha(120));
        p.circle_filled(center, radius * 0.022, Color32::from_gray(215));
        if self.deck {
            self.draw_arm(p, deck, center, radius, light, hot);
        }
    }
}

impl Vinyl {
    /// Bras en S : pivot en haut à droite, diamant posé sur le sillon courant.
    fn draw_arm(&self, p: &egui::Painter, deck: Rect, center: Pos2, radius: f32, light: Color32, hot: f32) {
        let tip = self.needle(deck, center, radius);
        let pivot = pos2(deck.right() - deck.width() * 0.125, deck.top() + deck.height() * 0.17);
        let to = (tip - pivot).normalized();
        let side = to.rot90();
        let long = (tip - pivot).length();
        let metal = |g: u8| mix(Color32::from_gray(g), light, 0.25).gamma_multiply(1.0 - 0.25 * hot);
        let (bright, dark) = (metal(236), metal(78));
        let heel = tip - to * radius * 0.17 + side * radius * 0.012;
        let bow = side * long * 0.075;
        let body = curve(pivot, pivot + to * long * 0.34 - bow, pivot + to * long * 0.60 + bow, heel);
        let back = pivot - to * radius * 0.235;
        let thick = radius * 0.0165;
        // Ombre portée, floue parce que le bras est au-dessus du disque.
        let away = vec2(radius * 0.030, radius * 0.045);
        for (grow, alpha) in [(2.6, 16), (1.8, 24), (1.1, 34)] {
            let shade = Color32::from_black_alpha(alpha);
            let moved: Vec<Pos2> = body.iter().map(|x| *x + away).collect();
            p.add(Shape::line(moved, Stroke::new(thick * 2.0 * grow, shade)));
            p.line_segment([heel + away, tip + away * 0.4], Stroke::new(thick * 2.8 * grow, shade));
            p.circle_filled(pivot + away, radius * (0.10 + 0.02 * grow), shade);
        }
        // Socle, contrepoids, tube, cellule.
        for (r, g) in [(0.118, 38), (0.108, 92), (0.100, 58), (0.070, 150), (0.062, 104)] {
            p.circle_filled(pivot, radius * r, metal(g));
        }
        tube(p, &[pivot, back], thick * 0.9, bright, dark);
        let weight = [back + to * radius * 0.075, back - to * radius * 0.015];
        tube(p, &weight, radius * 0.048, metal(150), metal(30));
        tube(p, &body, thick, bright, dark);
        p.circle_filled(pivot, radius * 0.036, metal(186));
        p.circle_filled(pivot, radius * 0.016, metal(60));
        tube(p, &[heel - to * radius * 0.03, heel + to * radius * 0.02], thick * 1.5, metal(200), metal(70));
        let shell = [heel + to * radius * 0.01, tip - to * radius * 0.012];
        tube(p, &shell, radius * 0.034, metal(84), metal(20));
        let lift = heel + to * radius * 0.05;
        p.line_segment(
            [lift + side * radius * 0.03, lift + side * radius * 0.085 - to * radius * 0.02],
            Stroke::new(thick * 0.7, metal(190)),
        );
        p.circle_filled(tip, radius * 0.0075, mix(Color32::WHITE, light, 0.4));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_disc_stays_in_the_view() {
        for size in [vec2(3440.0, 1440.0), vec2(1920.0, 1080.0), vec2(320.0, 700.0), vec2(300.0, 200.0)] {
            let rect = Rect::from_min_size(pos2(40.0, 30.0), size);
            let (deck, center, radius) = disc(rect);
            assert!(rect.contains_rect(deck), "{size:?} {deck:?}");
            assert!(deck.contains_rect(Rect::from_center_size(center, Vec2::splat(radius * 2.0))));
        }
    }
}
