//! Affichage de contrôle (F3) : cadence, analyse, carte du morceau, mémoire.

use crate::app::App;
use egui::{Color32, FontId, Rect, pos2, vec2};
use m36_analyse::bands::{LEVEL1, LEVEL2};
use m36_analyse::tonal::key_name;
use std::time::Instant;

impl App {
    pub fn show_control(&mut self, ctx: &egui::Context) {
        m36_visuals::engine::timing::measure(self.vue.control || self.measuring());
        if !self.vue.control {
            return;
        }
        if self.vue.memory.0.is_none_or(|t| t.elapsed().as_secs() >= 1) {
            self.vue.memory = (Some(Instant::now()), crate::usage::memory());
            // La qualité automatique mesure déjà ; sinon, c'est ici.
            self.vue.meter.read(0.9);
        }
        let v = &self.vue;
        let f = &v.sound.frame;
        let (mean, worst) = v.pace.rates();
        let mut lines = vec![
            format!("{mean:.0} images/s, {worst:.0} au pire · qualité {}", v.tier().name.to_lowercase()),
            format!(
                "carte graphique {:.1} % · processeur {:.1} % · mémoire {:.0} Mo",
                v.meter.usage.gpu * 100.0,
                v.meter.usage.cpu * 100.0,
                v.memory.1
            ),
            format!("analyse du son {:.2} ms", v.sound.cost()),
        ];
        let costs = m36_visuals::engine::timing::costs();
        if !costs.is_empty() {
            let total: f32 = costs.iter().map(|c| c.1).sum();
            lines.push(format!("couches : {total:.2} ms par image"));
            lines.extend(costs.iter().map(|(n, ms)| format!("    {} : {ms:.2} ms", n.to_lowercase())));
        }
        if let Some(s) = self.scene_name() {
            lines.push(format!("scène : {s}"));
        }
        lines.push(match &v.map {
            Some(m) => format!(
                "carte : {:.1} bpm (sûr à {:.0} %, ici {:.0} %), temps {}, mesure {}",
                m.bpm,
                m.steady * 100.0,
                v.moment.trust * 100.0,
                v.moment.beat + 1,
                v.moment.bar + 1
            ),
            None => format!("en direct : {:.0} bpm ({:.0} %)", f.bpm, f.steady * 100.0),
        });
        lines.push(format!(
            "rythme suivi : {}, {} frappes",
            self.pulse_now().name().to_lowercase(),
            f.beat_count
        ));
        if v.map.is_some() {
            let m = &v.moment;
            let next = m
                .next
                .map_or(String::new(), |n| format!(" → {} dans {:.0} s", n.name().to_lowercase(), m.next_in));
            lines.push(format!("passage : {}{next}", m.mood.name().to_lowercase()));
        }
        let e = &f.feel;
        lines.push(format!(
            "tension {:.0} % · drop {:.0} % · pause {:.0} % · voix {:.0} %",
            e.tension * 100.0,
            e.impact * 100.0,
            e.hush * 100.0,
            e.voice * 100.0
        ));
        let style = m36_analyse::Style::ALL.get(f.style as usize).copied().unwrap_or_default();
        lines.push(format!("style : {} · basse n° {}", style.name().to_lowercase(), f.low_count));
        let key = key_name(f.key);
        lines.push(format!("tonalité : {}", if key.is_empty() { "—" } else { &key }));

        let levels: Vec<(&str, f32)> = LEVEL1
            .iter()
            .copied()
            .zip(f.level1)
            .chain(LEVEL2.iter().copied().zip(f.level2))
            .chain([("Brillance du son", f.centroid), ("Nouveauté", f.flux), ("Bruit", f.noise)])
            .collect();
        egui::Area::new(egui::Id::unique("controle"))
            .fixed_pos(v.rect.unwrap_or(ctx.content_rect()).min + vec2(12.0, 12.0))
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                let font = FontId::proportional(12.5);
                let row = 17.0;
                let size = vec2(330.0, row * (lines.len() + levels.len()) as f32 + 22.0);
                let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                let p = ui.painter();
                p.rect_filled(r, 8.0, Color32::from_black_alpha(225));
                let mut y = r.top() + 8.0;
                let put = |x: f32, y: f32, s: &str| {
                    p.text(pos2(x, y), egui::Align2::LEFT_TOP, s, font.clone(), Color32::from_gray(225));
                };
                for l in &lines {
                    put(r.left() + 10.0, y, l);
                    y += row;
                }
                y += 4.0;
                for (name, value) in &levels {
                    put(r.left() + 10.0, y, name);
                    let bar = Rect::from_min_size(pos2(r.left() + 130.0, y + 4.0), vec2(188.0, 8.0));
                    p.rect_filled(bar, 3.0, Color32::from_white_alpha(22));
                    let full = vec2(bar.width() * value.clamp(0.0, 1.0), 8.0);
                    p.rect_filled(Rect::from_min_size(bar.min, full), 3.0, Color32::from_rgb(90, 200, 250));
                    y += row;
                }
            });
    }
}
