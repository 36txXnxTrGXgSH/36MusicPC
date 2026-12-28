//! Ce que suivent les animations : le choix, et un voyant par source qui bat avec elle.

use crate::app::App;
use crate::help;
use crate::theme::Theme;
use crate::widgets::{dim, section};
use egui::{Color32, Role, Sense, Ui, WidgetInfo, pos2, vec2};
use m36_analyse::Pulse;

pub fn text(p: Pulse) -> &'static str {
    match p {
        Pulse::Auto => "Dans chaque passage, la source qui porte le mieux le rythme",
        Pulse::Beat => "Un battement régulier au tempo du morceau, même si rien n'y frappe",
        Pulse::Kick => "Les coups sourds de la batterie",
        Pulse::Snare => "Les claquements secs, souvent aux temps deux et quatre",
        Pulse::Drums => "Grosse caisse et caisse claire ensemble",
        Pulse::Hat => "Les petites cymbales aiguës, rapides",
        Pulse::Bass => "Les notes de basse",
        Pulse::Voice => "Les notes chantées ou jouées dans les médiums",
        Pulse::Drop => "Les gros retours de basse. Chacun accélère aussi l'animation un instant",
    }
}

impl App {
    /// Frappes par minute d'une source dans ce titre, si sa carte est prête.
    fn pulse_rate(&self, p: Pulse) -> Option<f32> {
        self.vue.map.as_ref().map(|m| m.rate(p))
    }

    /// Source suivie à l'instant : celle du passage, quand le choix est automatique.
    pub fn pulse_now(&self) -> Pulse {
        Pulse::from_index(self.vue.sound.frame.source)
    }

    pub fn pulse_section(&mut self, ui: &mut Ui, t: &Theme) {
        section(ui, t, "Rythme suivi");
        let mut wanted = self.config.ui.pulse;
        let sound = &self.vue.sound.frame;
        let lights = Pulse::ALL.map(|p| match p.kinds() {
            [] if p == wanted => sound.beat,
            [] => 0.0,
            k => k.iter().map(|k| sound.hits[*k]).fold(0.0, f32::max),
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for (p, light) in Pulse::ALL.into_iter().zip(lights) {
                let rate = self.pulse_rate(p).map(|r| format!("\n{r:.0} par minute dans ce titre"));
                let tip = format!("{}{}", text(p), rate.unwrap_or_default());
                if chip(ui, t, p.name(), wanted == p, light).on_hover_text(tip).clicked() {
                    wanted = p;
                }
            }
        });
        self.config.ui.pulse = wanted;
        let now = self.pulse_now();
        let rate = self.pulse_rate(now).map_or(String::new(), |r| format!(", {r:.0} par minute"));
        let line = match wanted {
            _ if !self.state.playing => "Les voyants battent pendant la lecture.".into(),
            Pulse::Auto if now == Pulse::Auto => "En attente de la première frappe.".into(),
            Pulse::Auto => format!("En ce moment : {}{rate}.", now.name().to_lowercase()),
            _ => format!("{}{rate}.", text(wanted)),
        };
        help::label(ui, t, &line, help::PULSE);
        if self.state.playing && self.vue.map.is_none() {
            dim(ui, t, "Titre en cours d'analyse : le rythme est deviné à l'écoute.");
        }
    }
}

/// Une source : son voyant, son nom.
fn chip(ui: &mut Ui, t: &Theme, name: &str, on: bool, light: f32) -> egui::Response {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let ink = if on { t.text } else { t.text_dim };
    let g = ui.painter().layout_no_wrap(name.into(), font, ink);
    let size = vec2(g.size().x + 30.0, ui.spacing().interact_size.y.max(g.size().y + 6.0));
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter();
    let fill = if on {
        t.primary.gamma_multiply(0.30)
    } else if resp.hovered() {
        t.text.gamma_multiply(0.10)
    } else {
        t.text.gamma_multiply(0.04)
    };
    p.rect_filled(r, 6.0, fill);
    let at = pos2(r.left() + 12.0, r.center().y);
    p.circle_filled(at, 3.5, t.text.gamma_multiply(0.18));
    if light > 0.02 {
        p.circle_filled(at, 3.5 + 2.0 * light, t.accent.gamma_multiply(light));
        p.circle_filled(at, 3.0, Color32::WHITE.gamma_multiply(light * 0.8));
    }
    p.galley(pos2(r.left() + 22.0, r.center().y - g.size().y * 0.5), g, ink);
    resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, name));
    resp
}
