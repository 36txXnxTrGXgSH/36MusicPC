//! Les animations et les scènes rangées par familles : tous les menus passent par ici.

use super::menu::{choice, item};
use crate::app::App;
use egui::Ui;
use m36_visuals::{Family, Info};

/// Scène d'une famille : nom, description, vrai si elle a été modifiée ou créée ici.
pub struct Staged {
    pub name: String,
    pub text: String,
    pub custom: bool,
}

/// Ce que montre un menu de familles.
#[derive(Clone, Copy, PartialEq)]
pub enum Shown {
    Animations,
    Scenes,
    Both,
}

impl App {
    pub fn animations_in(&self, f: Family) -> Vec<Info> {
        self.engine.visuals.iter().map(|v| v.info()).filter(|i| i.family == f).collect()
    }

    pub fn scenes_in(&self, f: Family) -> Vec<Staged> {
        let stages = &self.vue.stages;
        let each = stages.all.iter().filter(|s| s.family == f);
        each.map(|s| Staged {
            name: s.name.clone(),
            text: s.description.clone(),
            custom: stages.is_custom(&s.name),
        })
        .collect()
    }

    /// Une entrée par famille, qui s'ouvre sur ses animations puis sur ses scènes.
    pub fn family_menus(&mut self, ui: &mut Ui, shown: Shown) {
        let scene = self.scene_name().map(String::from);
        let auto = self.config.ui.scene_auto;
        for f in Family::ALL {
            let animations = if shown == Shown::Scenes { Vec::new() } else { self.animations_in(f) };
            let scenes = if shown == Shown::Animations { Vec::new() } else { self.scenes_in(f) };
            if animations.is_empty() && scenes.is_empty() {
                continue;
            }
            let r = ui.menu_button(f.name(), |ui| {
                ui.set_min_width(190.0);
                egui::ScrollArea::vertical().max_height(460.0).show(ui, |ui| {
                    for i in &animations {
                        let on = scene.is_none() && self.config.ui.visual == i.id;
                        if choice(ui, on, i.name, i.description) {
                            self.choose_visual(i.id);
                        }
                    }
                    if !animations.is_empty() && !scenes.is_empty() {
                        ui.separator();
                        ui.weak("Scènes");
                    }
                    for s in &scenes {
                        let text = if s.custom { format!("{} ✎", s.name) } else { s.name.clone() };
                        if choice(ui, !auto && scene.as_ref() == Some(&s.name), &text, &s.text) {
                            self.choose_scene(Some(s.name.clone()));
                        }
                    }
                });
            });
            r.response.on_hover_text(f.text());
        }
    }

    /// Choix d'une animation par familles ; rend celle qui vient d'être choisie.
    pub fn pick_animation(&self, ui: &mut Ui) -> Option<&'static str> {
        let mut picked = None;
        for f in Family::ALL {
            let list = self.animations_in(f);
            if list.is_empty() {
                continue;
            }
            ui.menu_button(f.name(), |ui| {
                for i in list {
                    if item(ui, i.name, "") {
                        picked = Some(i.id);
                    }
                }
            });
        }
        picked
    }
}
