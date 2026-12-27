//! VU-mètres à aiguille, avec la balistique lente des appareils d'époque.

use super::{Frame, Info, Visualizer};
use egui::{Align2, Color32, FontId, Rect, Stroke, StrokeKind, Ui, pos2, vec2};

#[derive(Default)]
pub struct VuMeters {
    needle: [f32; 2],
    speed: [f32; 2],
    peak: [f32; 2],
}

/// Position de l'aiguille (0 à 1) pour un niveau en VU ; 0 VU = −14 dBFS efficaces.
fn deflection(vu: f32) -> f32 {
    ((10f32.powf(vu / 20.0)) / 10f32.powf(3.0 / 20.0)).clamp(0.0, 1.08)
}

impl Visualizer for VuMeters {
    fn info(&self) -> Info {
        Info {
            family: crate::Family::Classic,
            id: "vumetres",
            name: "VU-mètres",
            description: "Aiguilles analogiques, façon ampli des années 70",
            animated: true,
            drawn: true,
        }
    }

    fn variants(&self) -> &'static [&'static str] {
        &["Ivoire", "Bleu nuit", "Vert studio", "Vos couleurs"]
    }

    fn paint(&mut self, ui: &mut Ui, rect: Rect, f: &Frame<'_>) {
        let p = ui.painter();
        // Cadran, encre, zone rouge, lueur de l'ampoule.
        let rgb = Color32::from_rgb;
        let (paper, ink, red, glow) = match f.look.variant {
            1 => (rgb(8, 34, 74), rgb(150, 214, 255), rgb(255, 92, 84), rgb(40, 130, 255)),
            2 => (rgb(14, 40, 22), rgb(160, 255, 170), rgb(255, 120, 70), rgb(50, 220, 90)),
            3 => {
                let a = f.palette.accent;
                (
                    super::mix(a, Color32::BLACK, 0.82),
                    super::mix(a, Color32::WHITE, 0.45),
                    f.palette.secondary,
                    a,
                )
            }
            _ => (rgb(244, 226, 182), rgb(52, 38, 24), rgb(196, 42, 28), rgb(255, 170, 60)),
        };
        let needle = if f.look.variant == 0 { rgb(20, 14, 10) } else { super::mix(ink, Color32::WHITE, 0.5) };
        p.rect_filled(rect, 0.0, Color32::from_rgb(24, 20, 17));
        let wide = rect.width() > rect.height() * 1.3;
        let cell = if wide {
            vec2(rect.width() / 2.0, rect.height())
        } else {
            vec2(rect.width(), rect.height() / 2.0)
        };
        for c in 0..2 {
            let vu = 20.0 * f.sound.rms[c].max(1e-5).log10() + 14.0;
            let target = deflection(vu);
            // Ressort amorti : environ 300 ms pour atteindre la valeur.
            let dt = f.dt.min(0.05);
            self.speed[c] += ((target - self.needle[c]) * 190.0 - self.speed[c] * 21.0) * dt;
            self.needle[c] = (self.needle[c] + self.speed[c] * dt).clamp(-0.02, 1.1);
            self.peak[c] = if vu > 0.0 { 1.0 } else { (self.peak[c] - dt * 2.5).max(0.0) };

            let origin =
                rect.min + if wide { vec2(cell.x * c as f32, 0.0) } else { vec2(0.0, cell.y * c as f32) };
            let area = super::fit(Rect::from_min_size(origin, cell).shrink(cell.x * 0.05), vec2(1.6, 1.0));
            p.rect_filled(area.expand(7.0), 12.0, Color32::from_rgb(58, 48, 40));
            p.rect_filled(area, 7.0, paper);
            // Éclairage chaud venant du bas.
            for i in 0..14 {
                let t = i as f32 / 14.0;
                let y = area.bottom() - area.height() * t;
                let strip =
                    Rect::from_min_max(pos2(area.left(), y - area.height() / 14.0), pos2(area.right(), y));
                p.rect_filled(strip, 0.0, glow.gamma_multiply((1.0 - t) * 0.18));
            }
            let pivot = pos2(area.center().x, area.bottom() + area.height() * 0.22);
            let len = area.height() * 0.98;
            let at = |t: f32, r: f32| {
                let a = (-47.0 + 94.0 * t).to_radians();
                pivot + vec2(a.sin(), -a.cos()) * len * r
            };
            let font = |k: f32| FontId::proportional(area.height() * k);
            for (v, text) in [
                (-20.0, "20"),
                (-10.0, "10"),
                (-7.0, "7"),
                (-5.0, "5"),
                (-3.0, "3"),
                (-2.0, "2"),
                (-1.0, "1"),
                (0.0, "0"),
                (1.0, "1"),
                (2.0, "2"),
                (3.0, "3"),
            ] {
                let t = deflection(v);
                let color = if v > 0.0 { red } else { ink };
                p.line_segment([at(t, 0.90), at(t, 0.97)], Stroke::new(area.height() * 0.008, color));
                p.text(at(t, 1.04), Align2::CENTER_CENTER, text, font(0.065), color);
            }
            let arc = |from: f32, to: f32| {
                (0..=40).map(|i| at(from + (to - from) * i as f32 / 40.0, 0.90)).collect::<Vec<_>>()
            };
            p.line(arc(0.0, deflection(0.0)), Stroke::new(area.height() * 0.008, ink));
            p.line(arc(deflection(0.0), 1.0), Stroke::new(area.height() * 0.028, red));
            p.text(
                area.center() + vec2(0.0, area.height() * 0.12),
                Align2::CENTER_CENTER,
                "VU",
                font(0.13),
                ink,
            );
            let side = if c == 0 { "GAUCHE" } else { "DROITE" };
            p.text(
                area.left_bottom() + vec2(area.width() * 0.05, -area.height() * 0.05),
                Align2::LEFT_BOTTOM,
                side,
                font(0.055),
                ink,
            );
            let clip = p.with_clip_rect(area);
            let (tip, base) = (at(self.needle[c], 0.95), at(self.needle[c], 0.2));
            clip.line_segment(
                [base + vec2(4.0, 5.0), tip + vec2(4.0, 5.0)],
                Stroke::new(area.height() * 0.008, Color32::from_black_alpha(50)),
            );
            clip.line_segment([base, tip], Stroke::new(area.height() * 0.009, needle));
            clip.circle_filled(
                pos2(area.center().x, area.bottom()),
                area.height() * 0.09,
                Color32::from_rgb(40, 32, 26),
            );
            let lamp =
                super::mix(Color32::from_rgb(92, 30, 22), Color32::from_rgb(255, 64, 40), self.peak[c]);
            p.circle_filled(
                area.right_top() + vec2(-area.width() * 0.06, area.height() * 0.1),
                area.height() * 0.028,
                lamp,
            );
            p.rect_stroke(area, 7.0, Stroke::new(2.0, Color32::from_black_alpha(140)), StrokeKind::Inside);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::deflection;

    #[test]
    fn scale_ends_at_plus_three() {
        assert!((deflection(3.0) - 1.0).abs() < 1e-6);
        assert!((0.68..0.73).contains(&deflection(0.0)));
        assert!(deflection(-60.0) < 0.01);
    }
}
