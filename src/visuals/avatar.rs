//! Visage simple qui suit l'état de l'assistant vocal. Première version de l'IA réactive.

use super::{Frame, Info, Visualizer, mix};
use egui::{Color32, Rect, Stroke, Ui, pos2, vec2};
use m36_core::avatar::AvatarState;

#[derive(Default)]
pub struct Face {
    blink: f32,
    mouth: f32,
    smile: f32,
    look: f32,
}

impl Visualizer for Face {
    fn info(&self) -> Info {
        Info {
            family: crate::Family::Words,
            id: "ia",
            name: "IA réactive",
            description: "Un visage qui écoute, réfléchit et réagit à la musique",
            animated: true,
            drawn: true,
        }
    }

    fn paint(&mut self, ui: &mut Ui, rect: Rect, f: &Frame<'_>) {
        let c = f.palette;
        let p = ui.painter();
        if f.backdrop {
            p.rect_filled(rect, 0.0, mix(c.background, Color32::BLACK, 0.25));
        }
        let t = f.time as f32;
        let (mouth, smile, look, open) = match f.avatar {
            AvatarState::Idle if f.playing => (f.sound.bass * 0.25, 0.35, (t * 0.5).sin() * 0.3, 0.75),
            AvatarState::Idle => (0.0, 0.15, (t * 0.3).sin() * 0.4, 0.85),
            AvatarState::Listening => (0.0, 0.2, 0.0, 1.15),
            AvatarState::Thinking => (0.0, 0.0, 0.8, 0.7),
            AvatarState::Speaking => ((t * 11.0).sin().abs() * 0.6 + 0.1, 0.3, 0.0, 0.95),
            AvatarState::Feeling(v) => (0.05, v, 0.0, 0.8 + 0.2 * v.abs()),
        };
        let ease = (f.real * 9.0).min(1.0);
        self.mouth += (mouth - self.mouth) * ease;
        self.smile += (smile - self.smile) * ease;
        self.look += (look - self.look) * ease;
        // Un clignement bref toutes les quatre secondes environ.
        self.blink = if (t * 0.26).fract() < 0.03 { 0.08 } else { self.blink + (open - self.blink) * ease };

        let r = rect.height().min(rect.width()) * 0.34 * (1.0 + 0.02 * f.sound.beat);
        let center = rect.center() + vec2(0.0, (t * 1.3).sin() * r * 0.02);
        for i in 0..8 {
            let k = i as f32;
            let glow = (22.0 - k * 2.5) * (0.6 + f.sound.energy);
            p.circle_filled(center, r * (1.05 + k * 0.05), c.accent.gamma_multiply(glow / 255.0));
        }
        p.circle_filled(center, r, mix(c.surface, c.accent, 0.12));
        p.circle_stroke(center, r, Stroke::new(r * 0.025, c.accent));
        for side in [-1.0, 1.0] {
            let eye = center + vec2(side * r * 0.36 + self.look * r * 0.08, -r * 0.16);
            let size = vec2(r * 0.2, r * 0.3 * self.blink.max(0.06));
            p.rect_filled(Rect::from_center_size(eye, size), size.x.min(size.y) * 0.5, c.accent);
        }
        let (w, y) = (r * 0.42, center.y + r * 0.38);
        let curve = |lift: f32| {
            (0..=20)
                .map(|i| {
                    let x = i as f32 / 10.0 - 1.0;
                    pos2(center.x + x * w, y + (1.0 - x * x) * r * lift)
                })
                .collect::<Vec<_>>()
        };
        let stroke = Stroke::new(r * 0.045, c.accent);
        p.line(curve(self.smile * 0.3 - self.mouth * 0.12), stroke);
        if self.mouth > 0.03 {
            p.line(curve(self.smile * 0.3 + self.mouth * 0.4), stroke);
        }
    }
}
