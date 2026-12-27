//! Table visuelle : une tranche par couche, sous l'image.

use crate::app::App;
use crate::fonts::icon;
use crate::theme::mix;
use crate::widgets::icon_button;
use egui::{ComboBox, Frame, Margin, Rect, RichText, ScrollArea, Slider, Stroke, Ui, vec2};
use m36_visuals::engine::scene::{Blend, Layer, MOST, Mirror, Scene, Source};

pub const HEIGHT: f32 = 300.0;
const WIDTH: f32 = 218.0;

/// Ce qu'une tranche demande à la scène.
enum Move {
    Left(usize),
    Right(usize),
    Remove(usize),
}

impl App {
    pub fn layer_table(&mut self, ui: &mut Ui) {
        let t = self.theme.clone();
        let stage = self.staged(None);
        let mut scene = (*stage).clone();
        let mut moved = None;
        let back = mix(t.background, t.surface, 0.5);
        ScrollArea::horizontal().id_salt("table-visuelle").auto_shrink([false, true]).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                self.scene_strip(ui, &mut scene);
                let count = scene.layers.len();
                for i in 0..count {
                    let edge = if scene.layers[i].solo { t.accent } else { mix(back, t.text, 0.12) };
                    let muted = scene.layers[i].mute;
                    Frame::NONE
                        .fill(if muted { mix(back, t.background, 0.7) } else { back })
                        .stroke(Stroke::new(1.0, edge))
                        .corner_radius(t.corner())
                        .inner_margin(Margin::same(8))
                        .show(ui, |ui| {
                            ui.push_id(i, |ui| {
                                ui.vertical(|ui| {
                                    ui.set_width(WIDTH);
                                    if let Some(m) = self.strip(ui, &mut scene.layers[i], i, count) {
                                        moved = Some(m);
                                    }
                                });
                            });
                        });
                }
                if count < MOST {
                    ui.vertical(|ui| {
                        ui.add_space(8.0);
                        self.add_layer_menu(ui);
                    });
                }
            });
        });
        match moved {
            Some(Move::Left(i)) if i > 0 => scene.layers.swap(i, i - 1),
            Some(Move::Right(i)) if i + 1 < scene.layers.len() => scene.layers.swap(i, i + 1),
            Some(Move::Remove(i)) if scene.layers.len() > 1 => {
                scene.layers.remove(i);
            }
            _ => {}
        }
        // Le menu « Ajouter » a déjà modifié la scène ; ne pas revenir en arrière.
        if scene != *stage && std::sync::Arc::ptr_eq(&stage, &self.staged(None)) {
            self.edit_scene(|s| {
                scene.name = s.name.clone();
                *s = scene;
            });
        }
    }

    fn scene_strip(&mut self, ui: &mut Ui, scene: &mut Scene) {
        ui.vertical(|ui| {
            ui.set_width(WIDTH);
            let name = self.scene_name().map(String::from);
            let shown = name.clone().unwrap_or_else(|| "Animation simple".into());
            ui.label(RichText::new(shown).strong());
            ui.add_space(4.0);
            ComboBox::from_id_salt("scene").selected_text("Changer de scène").width(WIDTH - 10.0).show_ui(
                ui,
                |ui| {
                    if ui.selectable_label(self.config.ui.scene_auto, "Selon la musique").clicked() {
                        (self.config.ui.scene_auto, self.config.ui.scene) = (true, None);
                    }
                    let names: Vec<_> = self.vue.stages.all.iter().map(|s| s.name.clone()).collect();
                    for n in names {
                        if ui.selectable_label(name.as_ref() == Some(&n), &n).clicked() {
                            self.choose_scene(Some(n));
                        }
                    }
                },
            );
            ui.add_space(6.0);
            egui::Grid::new("scene-reglages").num_columns(2).spacing(vec2(8.0, 6.0)).show(ui, |ui| {
                ui.label("Halo");
                ui.add(Slider::new(&mut scene.glow, 0.0..=1.0).show_value(false));
                ui.end_row();
                ui.label("Fondu");
                ui.add(Slider::new(&mut scene.crossfade, 0.0..=5.0).show_value(false))
                    .on_hover_text("Durée du passage vers cette scène, jusqu'à 5 secondes");
                ui.end_row();
            });
            ui.add_space(6.0);
            if ui.button("Enregistrer une copie").clicked() {
                self.copy_scene();
            }
        });
    }

    fn strip(&self, ui: &mut Ui, l: &mut Layer, i: usize, count: usize) -> Option<Move> {
        let t = &self.theme;
        let mut moved = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.label(RichText::new(format!("{}", i + 1)).color(t.text_dim));
            ui.toggle_value(&mut l.mute, "Muet").on_hover_text(format!("Cacher cette couche ({})", i + 1));
            ui.toggle_value(&mut l.solo, "Solo").on_hover_text("Ne montrer que cette couche");
            ui.add_enabled_ui(i > 0, |ui| {
                if icon_button(ui, t, icon::BACK, 9.0, false, "Plus loin").clicked() {
                    moved = Some(Move::Left(i));
                }
            });
            ui.add_enabled_ui(i + 1 < count, |ui| {
                if icon_button(ui, t, icon::FORWARD, 9.0, false, "Plus près").clicked() {
                    moved = Some(Move::Right(i));
                }
            });
            ui.add_enabled_ui(count > 1, |ui| {
                if icon_button(ui, t, icon::CLOSE, 9.0, false, "Retirer la couche").clicked() {
                    moved = Some(Move::Remove(i));
                }
            });
        });
        let wide = WIDTH - 8.0;
        let half = wide / 2.0 - 4.0;
        let shown = egui::Button::new(self.name_of(&l.animation)).min_size(vec2(wide, 0.0)).truncate();
        egui::containers::menu::MenuButton::from_button(shown).ui(ui, |ui| {
            if let Some(id) = self.pick_animation(ui) {
                (l.animation, l.variant) = (id.into(), 0);
            }
        });
        let variants = self.variants_of(&l.animation);
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!variants.is_empty(), |ui| {
                let shown = variants.get(l.variant).copied().unwrap_or("—");
                ComboBox::from_id_salt("variante").selected_text(shown).width(half).truncate().show_ui(
                    ui,
                    |ui| {
                        for (i, n) in variants.iter().enumerate() {
                            ui.selectable_value(&mut l.variant, i, *n);
                        }
                    },
                );
            });
            let shown = Mirror::ALL.iter().find(|m| m.0 == l.mirror).map_or("", |m| m.1);
            let shown = if l.mirror == Mirror::None { "Sans miroir" } else { shown };
            ComboBox::from_id_salt("miroir").selected_text(shown).width(half).truncate().show_ui(ui, |ui| {
                for (m, n) in Mirror::ALL {
                    ui.selectable_value(&mut l.mirror, m, n);
                }
            });
        });
        ui.horizontal(|ui| {
            let shown = Blend::ALL.iter().find(|b| b.0 == l.blend).map_or("", |b| b.1);
            ComboBox::from_id_salt("melange").selected_text(shown).width(half).truncate().show_ui(ui, |ui| {
                for (b, n) in Blend::ALL {
                    ui.selectable_value(&mut l.blend, b, n);
                }
            });
            ComboBox::from_id_salt("ecoute").selected_text(l.listens.name()).width(half).truncate().show_ui(
                ui,
                |ui| {
                    for s in Source::ALL {
                        ui.selectable_value(&mut l.listens, s, s.name());
                    }
                },
            );
        });
        egui::Grid::new("curseurs").num_columns(2).spacing(vec2(8.0, 3.0)).show(ui, |ui| {
            ui.spacing_mut().slider_width = 116.0;
            let mut row = |name: &str, help: &str, s: Slider<'_>| {
                ui.label(name);
                ui.add(s.show_value(false)).on_hover_text(help);
                ui.end_row();
            };
            row("Opacité", "Présence de la couche", Slider::new(&mut l.opacity, 0.0..=1.0));
            row("Position", "De gauche à droite", Slider::new(&mut l.pan, -1.0..=1.0));
            row("Taille", "Agrandissement", Slider::new(&mut l.zoom, 0.25..=4.0).logarithmic(true));
            row("Montée", "Temps de réaction quand le son monte", Slider::new(&mut l.attack, 0.0..=1.0));
            row("Descente", "Temps de retombée", Slider::new(&mut l.release, 0.0..=2.0));
        });
        moved
    }

    /// En plein écran, la table flotte au-dessus de l'image.
    pub fn floating_table(&mut self, ui: &mut Ui, rect: Rect) {
        let fill = self.theme.background.gamma_multiply(0.88);
        ui.painter().rect_filled(rect, 0.0, fill);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(8.0)));
        self.layer_table(&mut child);
    }
}
