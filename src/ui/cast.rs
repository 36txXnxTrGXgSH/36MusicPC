//! Fenêtre « Diffuser sur un appareil » : sorties de Windows, Bluetooth et réseau local.

use crate::app::App;
use crate::fonts::{icon, icons};
use crate::theme::Theme;
use crate::widgets::{self, dim};
use egui::{Align, Layout, RichText, ScrollArea, Sense, Ui, vec2};
use m36_core::cast::{Device, Near, Status, View, Way};

/// Rangées de la fenêtre, une par façon de relier un appareil.
const SHELVES: [(Way, &str, &str); 3] = [
    (Way::Wifi, "Wi-Fi et réseau local", "Aucune télévision ni enceinte trouvée pour l'instant."),
    (
        Way::Bluetooth,
        "Bluetooth",
        "Aucune enceinte ni casque à portée. Allumez l'appareil, ou mettez-le en mode association.",
    ),
    (Way::Windows, "Sorties de cet ordinateur", ""),
];

impl App {
    pub fn cast_dialog(&mut self, ui: &mut Ui, t: &Theme) {
        let view = self.player.cast.view();
        ui.set_width(460.0);
        ui.horizontal(|ui| {
            match &view.status {
                Status::Off => {
                    dim(ui, t, "La musique sort de cet ordinateur.");
                }
                Status::Linking { name, .. } => {
                    ui.spinner();
                    ui.label(format!("Connexion à {name}…"));
                }
                Status::On { name, .. } => {
                    ui.label(RichText::new(format!("En cours sur {name}")).color(t.accent).strong());
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if view.status != Status::Off && widgets::primary(ui, t, "Revenir à l'ordinateur").clicked()
                {
                    self.player.cast.stop();
                }
            });
        });
        if let Some(e) = &view.error {
            ui.add_space(4.0);
            ui.label(RichText::new(e).color(t.secondary));
        }
        ui.add_space(6.0);
        ScrollArea::vertical().max_height(400.0).auto_shrink([false, true]).show(ui, |ui| {
            for (way, name, none) in SHELVES {
                self.cast_shelf(ui, t, &view, way, name, none);
            }
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if view.searching {
                ui.spinner();
                dim(ui, t, "Recherche des appareils proches…");
            } else if ui.button("Chercher encore").clicked() {
                self.player.cast.search();
            }
        });
        ui.add_space(4.0);
        dim(
            ui,
            t,
            "La recherche n'a lieu que pendant que cette fenêtre est ouverte, et ne quitte pas votre réseau. \
             Pour une télévision ou une enceinte Wi-Fi, Windows peut demander d'autoriser 36MusicPC : acceptez \
             pour les réseaux privés, l'appareil vient chercher la musique sur cet ordinateur.",
        );
        if view.searching || matches!(view.status, Status::Linking { .. }) {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
        }
    }

    fn cast_shelf(&mut self, ui: &mut Ui, t: &Theme, view: &View, way: Way, name: &str, none: &str) {
        ui.add_space(6.0);
        ui.label(RichText::new(name).size(t.font_size * 0.92).color(t.text_dim));
        ui.add_space(2.0);
        // Une enceinte Bluetooth reliée est aussi une sortie de Windows : une seule ligne suffit.
        let twin = |d: &Device| {
            way == Way::Windows
                && view
                    .devices
                    .iter()
                    .any(|b| b.way == Way::Bluetooth && b.near == Near::Ready && d.name.contains(&b.name))
        };
        let mut empty = true;
        for d in view.devices.iter().filter(|d| d.way == way && !twin(d)) {
            empty = false;
            self.cast_row(ui, t, d, &view.status);
        }
        if !empty {
            return;
        }
        let text = match (way, view.bluetooth) {
            (Way::Bluetooth, Some(false)) => "Le Bluetooth de cet ordinateur est absent ou éteint.",
            _ if view.searching => "Recherche…",
            _ => none,
        };
        dim(ui, t, text);
    }

    fn cast_row(&mut self, ui: &mut Ui, t: &Theme, d: &Device, status: &Status) {
        let chosen = status.id() == Some(&d.id);
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), t.font_size * 2.9), Sense::click());
        if chosen {
            ui.painter().rect_filled(rect, t.corner(), t.selected());
        } else if r.hovered() || r.has_focus() {
            ui.painter().rect_filled(rect, t.corner(), t.hover());
        }
        let glyph = match d.way {
            Way::Wifi => icon::CAST,
            Way::Bluetooth => icon::BLUETOOTH,
            Way::Windows => icon::SPEAKER,
        };
        let color = if chosen { t.accent } else { t.text };
        ui.painter().text(
            rect.left_center() + vec2(20.0, 0.0),
            egui::Align2::CENTER_CENTER,
            glyph,
            icons(17.0),
            color,
        );
        let action = match (chosen, status) {
            (true, Status::On { .. }) => "En cours",
            (true, _) => "Connexion…",
            _ if d.near == Near::New => "Associer",
            _ => "Diffuser",
        };
        let font = egui::FontId::new(t.font_size * 0.9, t.family());
        let label = ui.painter().text(
            rect.right_center() - vec2(12.0, 0.0),
            egui::Align2::RIGHT_CENTER,
            action,
            font.clone(),
            if chosen { t.accent } else { t.text_dim },
        );
        let left = rect.left() + 42.0;
        let room = label.left() - left - 12.0;
        let name = egui::FontId::new(t.font_size, t.family());
        if d.detail.is_empty() {
            widgets::line(
                ui,
                egui::pos2(left, rect.center().y - t.font_size * 0.65),
                room,
                &d.name,
                name,
                color,
            );
        } else {
            widgets::line(ui, egui::pos2(left, rect.top() + 4.0), room, &d.name, name, color);
            let at = egui::pos2(left, rect.top() + 5.0 + t.font_size * 1.35);
            widgets::line(ui, at, room, &d.detail, font, t.text_dim);
        }
        r.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Button,
                true,
                format!("{action} : {}, {}", d.name, d.detail),
            )
        });
        if r.clicked() && !chosen {
            self.player.cast.send(&d.id);
        }
    }
}
