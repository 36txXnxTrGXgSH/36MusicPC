//! Clic droit sur l'image : tout ce qui change la vue, avec ses raccourcis.

use crate::actions::Action;
use crate::app::App;
use crate::looks::PRESETS;
use crate::vue::shelves::Shown;
use egui::{Response, Ui, vec2};
use m36_analyse::Pulse;
use m36_core::config::{Fps, Quality, VisualColors, VisualLook};
use m36_visuals::engine::scene::{Blend, Layer, MOST, Mirror};
use m36_visuals::text;

/// Visualiseurs qui ont leur place directe dans « Affichage ».
const DIRECT: [&str; 4] = ["pochette", "diaporama", "vinyle", "paroles"];

pub fn item(ui: &mut Ui, text: &str, key: &str) -> bool {
    let b = egui::Button::new(text).shortcut_text(key);
    let done = ui.add(b).clicked();
    if done {
        ui.close();
    }
    done
}

pub fn choice(ui: &mut Ui, on: bool, text: &str, help: &str) -> bool {
    let r = ui.radio(on, text);
    let done = r.clicked();
    if !help.is_empty() {
        r.on_hover_text(help);
    }
    if done {
        ui.close();
    }
    done
}

impl App {
    pub fn visual_menu(&mut self, r: &Response) {
        // Pendant un scratch, le bouton droit coupe le son.
        if self.turntable.holding() {
            return;
        }
        r.context_menu(|ui| {
            ui.set_min_width(230.0);
            self.menu_body(ui);
        });
    }

    fn menu_body(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let act = |app: &mut App, ui: &mut Ui, text: &str, key: &str, a: Action| {
            if item(ui, text, key) {
                app.perform(&ctx, a);
            }
        };
        ui.menu_button("Affichage", |ui| {
            let scene = self.scene_name().map(String::from);
            for id in DIRECT {
                let on = scene.is_none() && self.config.ui.visual == id;
                if choice(ui, on, self.name_of(id), "") {
                    self.choose_visual(id);
                }
            }
            if choice(ui, scene.as_deref() == Some("Écran partagé"), "Écran partagé", "") {
                self.choose_scene(Some("Écran partagé".into()));
            }
            ui.separator();
            self.family_menus(ui, Shown::Animations);
            ui.separator();
            act(self, ui, "Suivant", "Maj+F", Action::NextVisual);
            act(self, ui, "Agrandir ou réduire", "F", Action::ToggleVisual);
        });
        ui.menu_button("Scène", |ui| self.scene_menu(ui));
        ui.menu_button("Variante", |ui| {
            let stage = self.staged(None);
            let first = stage.layers.first().cloned().unwrap_or_default();
            let names = self.variants_of(&first.animation);
            let id = first.animation.clone();
            let turns = self.scene().is_none() && self.look(&id).auto;
            if names.len() > 1 && self.scene().is_none() && !self.varies(&id) {
                if choice(ui, turns, "Automatique", "") {
                    self.change_look(|l| l.auto = true);
                }
                ui.separator();
            }
            let mut each = |ui: &mut Ui, i: usize| {
                if names.get(i).is_some_and(|n| choice(ui, !turns && first.variant == i, n, "")) {
                    self.set_variant(i);
                }
            };
            let shelves: &[(&str, &[usize])] = match first.animation.as_str() {
                "diaporama" => &m36_visuals::slideshow::SHELVES,
                "texte" => &text::SHELVES,
                _ => &[],
            };
            if shelves.is_empty() {
                (0..names.len()).for_each(|i| each(ui, i));
            } else {
                each(ui, 0);
                for (shelf, list) in shelves {
                    ui.menu_button(*shelf, |ui| list.iter().for_each(|i| each(ui, *i)));
                }
            }
            act(self, ui, "Variante suivante", "V", Action::StepVariant(1));
            ui.separator();
            ui.menu_button("Symétrie", |ui| {
                for (i, (m, name)) in Mirror::ALL.into_iter().enumerate() {
                    if choice(ui, first.mirror == m, name, "") {
                        if self.scene().is_some() {
                            self.edit_scene(|s| s.layers[0].mirror = m);
                        } else {
                            self.change_look(|l| l.mirror = i);
                        }
                    }
                }
            });
            let mut invert = first.invert;
            if ui.checkbox(&mut invert, "Couleurs inversées").changed() {
                if self.scene().is_some() {
                    self.edit_scene(|s| s.layers[0].invert = invert);
                } else {
                    self.change_look(|l| l.invert = invert);
                }
            }
            let mut look = self.look(self.look_id());
            let before = look.clone();
            for (name, v, max) in [("Intensité", &mut look.intensity, 2.0), ("Vitesse", &mut look.speed, 3.0)]
            {
                ui.add(egui::Slider::new(v, 0.2..=max).text(name).fixed_decimals(1));
            }
            if look != before {
                self.change_look(|x| *x = look);
            }
        });
        ui.menu_button("Texte", |ui| self.words_menu(ui));
        ui.menu_button("Rythme suivi", |ui| {
            for p in Pulse::ALL {
                if choice(ui, self.config.ui.pulse == p, p.name(), crate::pulse::text(p)) {
                    self.config.ui.pulse = p;
                }
            }
        });
        ui.menu_button("Couleurs", |ui| self.colors_menu(ui));
        ui.menu_button("Couches", |ui| {
            let stage = self.staged(None);
            for (i, l) in stage.layers.iter().enumerate() {
                let mut on = !l.mute;
                let text = format!("{}  {}", i + 1, self.name_of(&l.animation));
                if ui.checkbox(&mut on, text).changed() {
                    self.edit_scene(|s| s.layers[i].mute = !on);
                }
            }
            ui.separator();
            ui.add_enabled_ui(stage.layers.len() < MOST, |ui| self.add_layer_menu(ui));
            act(self, ui, "Table visuelle", "L", Action::LayerTable);
        });
        ui.menu_button("Informations", |ui| {
            let mut on = self.config.ui.view_info;
            if ui.checkbox(&mut on, "Titre, artiste et temps").changed() {
                self.config.ui.view_info = on;
            }
            let stage = self.staged(None);
            let at = stage.layers.iter().position(|l| l.animation == "paroles");
            let mut lyrics = at.is_some_and(|i| !stage.layers[i].mute);
            if ui.checkbox(&mut lyrics, "Paroles sur l'image").changed() {
                self.edit_scene(|s| match at {
                    Some(i) => s.layers[i].mute = !lyrics,
                    None if s.layers.len() < MOST => s.layers.push(over("paroles")),
                    None => {}
                });
            }
        });
        ui.menu_button("Plein écran", |ui| {
            let full = if self.fullscreen { "Quitter le plein écran" } else { "Plein écran" };
            act(self, ui, full, "F11", Action::Fullscreen);
            act(self, ui, "Verrouiller les commandes", "Ctrl+L", Action::Lock);
        });
        act(self, ui, "Jeux…", "J", Action::Game);
        ui.menu_button("Capture", |ui| {
            act(self, ui, "Enregistrer l'image", "Ctrl+Maj+S", Action::Snapshot);
            let film = if self.vue.film.is_some() { "Arrêter la vidéo" } else { "Filmer la vue" };
            act(self, ui, film, "Ctrl+Maj+R", Action::Film);
            act(self, ui, "Extrait audio A→B…", "Ctrl+B", Action::LoopDialog);
            if item(ui, "Ouvrir le dossier des captures", "") {
                crate::settings::open_folder(&self.library.paths.captures());
            }
        });
        ui.menu_button("Qualité", |ui| {
            let u = &mut self.config.ui;
            for (q, name) in [
                (Quality::Auto, "Automatique"),
                (Quality::High, "Maximale"),
                (Quality::Medium, "Moyenne"),
                (Quality::Low, "Minimale"),
            ] {
                if choice(ui, u.quality == q, name, "") {
                    u.quality = q;
                }
            }
            ui.add_enabled_ui(u.quality == Quality::Auto, |ui| {
                ui.menu_button("Carte graphique au plus", |ui| {
                    for (v, name) in crate::help::SHARES {
                        if choice(ui, u.gpu_limit == v, name, crate::help::SHARE) {
                            u.gpu_limit = v;
                        }
                    }
                });
            });
            ui.checkbox(&mut u.rest, "S'arrêter avec la musique");
            ui.separator();
            for (f, name) in [
                (Fps::Thirty, "30 images par seconde"),
                (Fps::Sixty, "60 images par seconde"),
                (Fps::Screen, "Cadence de l'écran"),
            ] {
                if choice(ui, u.fps == f, name, "") {
                    u.fps = f;
                }
            }
            ui.separator();
            act(self, ui, "Affichage de contrôle", "F3", Action::ToggleControl);
        });
        ui.separator();
        ui.menu_button("Réinitialiser", |ui| {
            if item(ui, "Cette vue", "") {
                self.reset_view();
            }
            if item(ui, "Toutes les vues", "") {
                self.config.ui.looks.clear();
                self.choose_scene(None);
                self.info("Chaque visualiseur a retrouvé son apparence d'origine");
            }
        });
    }

    fn scene_menu(&mut self, ui: &mut Ui) {
        let now = self.scene_name().map(String::from);
        let auto = self.config.ui.scene_auto;
        if choice(ui, auto, "Selon la musique", "") {
            (self.config.ui.scene_auto, self.config.ui.scene) = (true, None);
        }
        if choice(ui, now.is_none() && !auto, "Aucune : animation simple", "") {
            self.choose_scene(None);
        }
        ui.separator();
        self.family_menus(ui, Shown::Scenes);
        ui.separator();
        let ctx = ui.ctx().clone();
        if item(ui, "Scène suivante", "G") {
            self.perform(&ctx, Action::NextScene);
        }
        if item(ui, "Enregistrer une copie", "") {
            self.copy_scene();
        }
        if let Some(n) = now.filter(|n| self.vue.stages.is_custom(n)) {
            let given = m36_visuals::engine::scene::builtin().iter().any(|s| s.name == n);
            if item(ui, if given { "Revenir à la scène d'origine" } else { "Supprimer cette scène" }, "") {
                self.vue.stages.forget(&n);
            }
        }
        if item(ui, "Ouvrir le dossier des scènes", "") {
            crate::settings::open_folder(&self.library.paths.scenes());
        }
    }

    /// Mots posés sur l'animation : les afficher, et avec quel effet.
    fn words_menu(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if choice(ui, self.config.ui.text.on, "Sur l'animation (touche T)", crate::help::TEXT) {
            self.perform(&ctx, Action::ToggleText);
        }
        if choice(ui, self.scene().is_none() && self.config.ui.visual == "texte", "Seul à l'écran", "") {
            self.choose_visual("texte");
        }
        ui.separator();
        let now = self.look("texte").variant;
        let mut wanted = None;
        let mut each = |ui: &mut Ui, i: usize| {
            if choice(ui, now == i, text::STYLES[i], "") {
                wanted = Some(i);
            }
        };
        each(ui, 0);
        for (shelf, list) in text::SHELVES {
            ui.menu_button(shelf, |ui| list.iter().for_each(|i| each(ui, *i)));
        }
        if let Some(variant) = wanted {
            let look = m36_core::config::VisualLook { variant, ..self.look("texte") };
            self.config.ui.looks.insert("texte".into(), look);
        }
        ui.separator();
        if item(ui, "Mots et réglages…", "") {
            self.looks_open = true;
        }
    }

    fn colors_menu(&mut self, ui: &mut Ui) {
        let l = self.look(self.look_id());
        for (c, name) in [
            (VisualColors::Theme, "Du thème"),
            (VisualColors::Image, "De la pochette"),
            (VisualColors::Key, "De la tonalité"),
            (VisualColors::Rainbow, "Arc-en-ciel"),
        ] {
            if choice(ui, l.colors == c, name, "") {
                self.change_look(|l| l.colors = c);
            }
        }
        ui.separator();
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
            egui::Grid::new("palettes").num_columns(6).spacing(vec2(5.0, 5.0)).show(ui, |ui| {
                for (i, (name, c)) in PRESETS.into_iter().enumerate() {
                    if crate::looks::swatch(
                        ui,
                        &self.theme,
                        name,
                        c,
                        l.colors == VisualColors::Custom && l.custom == c,
                    ) {
                        self.change_look(|l| (l.colors, l.custom) = (VisualColors::Custom, c));
                    }
                    if i % 6 == 5 {
                        ui.end_row();
                    }
                }
            });
        });
        ui.separator();
        if item(ui, "Couleurs suivantes", "C") {
            self.next_colors();
        }
        if item(ui, "Plus de réglages…", "") {
            self.looks_open = true;
        }
    }

    pub fn add_layer_menu(&mut self, ui: &mut Ui) {
        ui.menu_button("Ajouter une couche", |ui| {
            if let Some(id) = self.pick_animation(ui) {
                self.edit_scene(|s| s.layers.push(over(id)));
            }
        });
    }

    /// Couleurs du thème, de la pochette, de la tonalité, arc-en-ciel, puis chaque palette.
    pub fn next_colors(&mut self) {
        use VisualColors::*;
        let l = self.look(self.look_id());
        let base = [Theme, Image, Key, Rainbow];
        let at = match l.colors {
            Custom => base.len() + PRESETS.iter().position(|p| p.1 == l.custom).unwrap_or(PRESETS.len()),
            c => base.iter().position(|b| *b == c).unwrap_or(0),
        };
        let next = (at + 1) % (base.len() + PRESETS.len());
        let name = if let Some(c) = base.get(next) {
            self.change_look(|l| l.colors = *c);
            ["Couleurs du thème", "Couleurs de la pochette", "Couleurs de la tonalité", "Arc-en-ciel"][next]
        } else {
            let (name, c) = PRESETS[next - base.len()];
            self.change_look(|l| (l.colors, l.custom) = (Custom, c));
            name
        };
        self.hint(name);
    }

    pub fn choose_visual(&mut self, id: &str) {
        self.config.ui.visual = id.into();
        self.choose_scene(None);
    }

    fn reset_view(&mut self) {
        let id = self.look_id().to_string();
        self.config.ui.looks.insert(id.clone(), VisualLook::initial(&id));
        if let Some(n) = self.scene_name().map(String::from)
            && self.vue.stages.is_custom(&n)
            && m36_visuals::engine::scene::builtin().iter().any(|s| s.name == n)
        {
            self.vue.stages.forget(&n);
        }
    }
}

/// Une nouvelle couche se pose en transparence : elle ne cache pas ce qui est déjà là.
fn over(id: &str) -> Layer {
    let drawn = ["pochette", "paroles", "vinyle", "vu", "ia", "artiste", "flux"].contains(&id);
    Layer { blend: if drawn { Blend::Alpha } else { Blend::Screen }, ..Layer::new(id) }
}
