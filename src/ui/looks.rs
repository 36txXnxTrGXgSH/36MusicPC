//! Apparence des visualiseurs : variante, couleurs, vitesse, et choix des images du diaporama.

use crate::app::App;
use crate::help;
use crate::model::View;
use crate::rank::Rank;
use crate::theme::{Theme, contrast};
use crate::widgets::{self, dim, section};
use crate::words::{Effects, LAST, shelves};
use egui::{Color32, ComboBox, Rect, ScrollArea, Sense, Slider, Stroke, StrokeKind, Ui, vec2};
use m36_core::audio::scratch::Style;
use m36_core::config::{Mode, VisualColors, VisualLook};
use m36_visuals::photo::pair;
use m36_visuals::slideshow::{PARTICLES, SHELVES, STYLES, TRANSITIONS};
use m36_visuals::{Look, Palette, pictures};
use std::path::PathBuf;

/// Trios prêts à l'emploi : couleur vive, couleur seconde, fond.
pub const PRESETS: [(&str, [[u8; 3]; 3]); 12] = [
    ("Néon", [[255, 45, 180], [40, 220, 255], [12, 6, 30]]),
    ("Coucher de soleil", [[255, 140, 50], [220, 40, 110], [36, 10, 40]]),
    ("Océan", [[60, 220, 230], [30, 90, 220], [4, 16, 40]]),
    ("Feu", [[255, 190, 40], [235, 50, 20], [24, 6, 4]]),
    ("Forêt", [[150, 230, 90], [20, 140, 90], [6, 22, 14]]),
    ("Glace", [[215, 245, 255], [90, 170, 255], [8, 18, 36]]),
    ("Or", [[255, 215, 120], [180, 110, 30], [18, 12, 6]]),
    ("Améthyste", [[200, 130, 255], [90, 50, 210], [16, 8, 34]]),
    ("Rouge et noir", [[255, 40, 50], [120, 10, 24], [8, 4, 6]]),
    ("Menthe", [[140, 255, 210], [255, 130, 170], [10, 24, 24]]),
    ("Terminal", [[90, 255, 120], [20, 130, 50], [2, 12, 4]]),
    ("Noir et blanc", [[255, 255, 255], [150, 150, 158], [8, 8, 10]]),
];

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// Couleur vive de teinte `h`, de 0 à 1.
fn hue(h: f32) -> Color32 {
    egui::ecolor::Hsva::new(h.rem_euclid(1.0), 0.78, 1.0, 1.0).into()
}

/// Pastille d'une palette. Vrai si elle vient d'être choisie.
pub fn swatch(ui: &mut Ui, t: &Theme, name: &str, c: [[u8; 3]; 3], on: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(25.0, 25.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(r, 6.0, rgb(c[2]));
    let left = Rect::from_min_max(r.min + vec2(4.0, 4.0), r.max - vec2(12.5, 4.0));
    p.rect_filled(left, 3.0, rgb(c[0]));
    p.rect_filled(left.translate(vec2(8.5, 0.0)), 3.0, rgb(c[1]));
    if on || resp.hovered() {
        let stroke = Stroke::new(2.0, if on { t.accent } else { t.text_dim });
        p.rect_stroke(r, 6.0, stroke, StrokeKind::Inside);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
    resp.on_hover_text(name).clicked()
}

impl App {
    pub fn look(&self, id: &str) -> VisualLook {
        let mut l = self.config.ui.looks.get(id).cloned().unwrap_or_else(|| VisualLook::initial(id));
        // Un effet retiré depuis laisse la main au choix automatique.
        if id == "diaporama" && !m36_visuals::slideshow::kept(l.variant) {
            l.variant = 0;
        }
        l
    }

    /// Réglages du visualiseur traduits en couleurs. `cover` : couleur dominante de la pochette.
    pub fn resolve_look(&self, id: &str, cover: Option<Color32>) -> (Look, Palette, f32) {
        let l = self.look(id);
        let mut p = self.theme.palette();
        match l.colors {
            VisualColors::Theme | VisualColors::Invert => {}
            VisualColors::Image => {
                if let Some(c) = cover {
                    [p.accent, p.secondary] = pair(c);
                }
            }
            VisualColors::Rainbow => {
                let h = (self.visual_time * 0.03) as f32;
                (p.accent, p.secondary) = (hue(h), hue(h + 0.38));
            }
            VisualColors::Key => {
                // Les douze notes font le tour des teintes par quintes : deux tonalités voisines
                // ont des couleurs voisines. Le mineur est plus sombre.
                let key = self.vue.sound.frame.key;
                if key >= 0 {
                    let h = (key % 12 * 7 % 12) as f32 / 12.0;
                    (p.accent, p.secondary) = (hue(h), hue(h + if key >= 12 { 0.12 } else { 0.42 }));
                }
            }
            VisualColors::Custom => {
                [p.accent, p.secondary, p.background] = l.custom.map(rgb);
            }
        }
        // La qualité du titre se lit aussi sur la pochette, si le fond choisi le permet.
        let ink = self.ranks.or(self.state.track.as_ref().map(|t| Rank::of(t)), p.text);
        if contrast(ink, p.background) >= 4.5 {
            p.title = ink;
        }
        let look = Look {
            variant: l.variant,
            intensity: l.intensity,
            from_image: l.colors == VisualColors::Image,
            among: self.among(id),
        };
        (look, p, l.speed)
    }

    /// Mots posés sur les animations : leur effet et leurs couleurs sont ceux de l'animation « Texte ».
    pub fn text_settings(&self, cover: Option<Color32>) -> m36_visuals::text::Settings {
        let (look, palette, speed) = self.resolve_look("texte", cover);
        // Sans choix de couleurs, celles de l'animation dessous.
        let wanted = self.look("texte").colors;
        let own = !matches!(wanted, VisualColors::Theme | VisualColors::Invert);
        m36_visuals::text::Settings {
            text: self.config.ui.text.clone(),
            style: look.variant,
            force: look.intensity,
            speed,
            among: look.among,
            colors: own.then_some([palette.accent, palette.secondary]),
            invert: wanted == VisualColors::Invert,
        }
    }

    pub fn show_looks(&mut self, ctx: &egui::Context) {
        if !self.looks_open || self.config.ui.mode == Mode::Touch {
            return;
        }
        let t = self.theme.clone();
        let mut open = true;
        let id = self.look_id().to_string();
        let (name, variants) = match self.scene_name() {
            Some(n) => (n.to_string(), &[][..]),
            None => (self.name_of(&id).to_string(), self.variants_of(&id)),
        };
        egui::Window::new(format!("Apparence : {name}"))
            .id(egui::Id::unique("apparence"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(412.0)
            .default_pos(ctx.content_rect().right_top() + vec2(-430.0, 16.0))
            .show(ctx, |ui| {
                ui.set_width(380.0);
                let most = (ctx.content_rect().height() - 110.0).max(160.0);
                let area = ScrollArea::vertical().max_height(most).min_scrolled_height(most);
                area.show(ui, |ui| self.look_body(ui, &t, &id, variants));
            });
        self.looks_open &= open;
    }

    fn look_body(&mut self, ui: &mut Ui, t: &Theme, id: &str, variants: &[&str]) {
        let before = self.look(id);
        let mut l = before.clone();
        if id == "diaporama" {
            section(ui, t, "Effet");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut l.variant, 0, "Automatique : un autre à chaque image");
                help::info(ui, t, "Automatique", help::TICKS);
            });
            ui.add_space(4.0);
            let effects = Effects { names: &STYLES, usual: self.usual(id) };
            if !shelves(ui, t, "rayon des effets", &SHELVES, &effects, &mut l, 3.0) {
                self.hint(LAST);
            }
        } else if id == "texte" {
            self.words_section(ui, t, id, Some(&mut l));
        } else if !variants.is_empty() {
            section(ui, t, "Variante");
            let own = self.varies(id);
            ui.horizontal(|ui| {
                if own {
                    // La première variante est déjà ce choix : « Voyage » passe d'un décor à l'autre.
                    ui.selectable_value(&mut l.variant, 0, format!("Automatique : {}", variants[0]));
                } else if ui.selectable_label(l.auto, "Automatique : une autre à chaque passage").clicked() {
                    l.auto = true;
                }
                help::info(ui, t, "Automatique", help::TICKS);
            });
            ui.add_space(4.0);
            let effects = Effects { names: variants, usual: self.usual(id) };
            if !effects.plain(ui, t, own, &mut l) {
                self.hint(LAST);
            }
        }
        section(ui, t, "Couleurs");
        ui.horizontal_wrapped(|ui| {
            let image = if id == "diaporama" { "De l'image" } else { "De la pochette" };
            for (c, name) in [
                (VisualColors::Theme, "Du thème"),
                (VisualColors::Image, image),
                (VisualColors::Key, "De la tonalité"),
                (VisualColors::Rainbow, "Arc-en-ciel"),
                (VisualColors::Custom, "Au choix"),
            ] {
                ui.selectable_value(&mut l.colors, c, name);
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for (name, c) in PRESETS {
                let on = l.colors == VisualColors::Custom && l.custom == c;
                if swatch(ui, t, name, c, on) {
                    (l.colors, l.custom) = (VisualColors::Custom, c);
                }
            }
        });
        if l.colors == VisualColors::Custom {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for (c, name) in l.custom.iter_mut().zip(["Vive", "Seconde", "Fond"]) {
                    ui.color_edit_button_srgb(c);
                    ui.label(name);
                    ui.add_space(8.0);
                }
            });
        }
        ui.add_space(6.0);
        egui::Grid::new("apparence").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
            ui.label("Vitesse");
            ui.add(Slider::new(&mut l.speed, 0.2..=3.0).step_by(0.1).suffix(" ×").fixed_decimals(1));
            ui.end_row();
            ui.label("Intensité");
            ui.add(Slider::new(&mut l.intensity, 0.3..=2.0).step_by(0.1).suffix(" ×").fixed_decimals(1));
            ui.end_row();
        });
        if id == "vinyle" {
            section(ui, t, "Scratch");
            let u = &mut self.config.ui;
            ui.checkbox(&mut u.scratch, "Tenir le disque à la main").on_hover_text(help::SCRATCH);
            ui.add_enabled_ui(u.scratch, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Fader");
                    for style in Style::ALL {
                        let r = ui.selectable_value(&mut u.scratch_style, style, style.label());
                        r.on_hover_text(help::fader(style));
                    }
                });
            });
        }
        if id != "texte" {
            self.words_section(ui, t, id, None);
        }
        self.pulse_section(ui, t);
        if id == "diaporama" {
            section(ui, t, "Diaporama");
            self.slideshow_options(ui);
            if ui.button("Choisir les images…").clicked() {
                self.pick_pictures();
            }
        }
        ui.add_space(6.0);
        if ui.button("Revenir à l'origine").clicked() {
            l = VisualLook::initial(id);
        }
        if l != before {
            self.config.ui.looks.insert(id.into(), l);
        }
    }

    fn slideshow_options(&mut self, ui: &mut Ui) {
        let u = &mut self.config.ui;
        egui::Grid::new("diapo-options").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
            for (label, value, names) in [
                ("Particules", &mut u.particles, &PARTICLES[..]),
                ("Transition", &mut u.transition, &TRANSITIONS[..]),
            ] {
                ui.label(label);
                let shown = value.and_then(|i| names.get(i)).copied().unwrap_or("Varie à chaque image");
                ComboBox::from_id_salt(label).selected_text(shown).width(190.0).show_ui(ui, |ui| {
                    ui.selectable_value(value, None, "Varie à chaque image");
                    for (i, n) in names.iter().enumerate() {
                        ui.selectable_value(value, Some(i), *n);
                    }
                });
                ui.end_row();
            }
            ui.label("Titre du morceau");
            ui.checkbox(&mut u.slideshow_title, "Affiché sur l'image");
            ui.end_row();
        });
    }

    /// Choix d'une image, visible dans la boîte de Windows : tout son dossier est utilisé.
    pub fn pick_pictures(&mut self) {
        let start = self.config.ui.slideshow_dir.clone();
        self.background(
            move || {
                let mut d = rfd::FileDialog::new()
                    .set_title("Choisissez une image : tout son dossier sera utilisé")
                    .add_filter("Images", &pictures::extensions());
                if let Some(s) = start {
                    d = d.set_directory(s);
                }
                d.pick_file()
            },
            |app, f: Option<PathBuf>| {
                if let Some(f) = f {
                    app.set_pictures(f.parent().map(Into::into), Some(f));
                }
            },
        );
    }

    pub fn set_pictures(&mut self, dir: Option<PathBuf>, first: Option<PathBuf>) {
        self.config.ui.slideshow_dir = dir;
        self.config.ui.slideshow_first = first;
        self.gallery = Default::default();
    }

    pub fn slideshow_settings(&mut self, ui: &mut Ui, t: &Theme) {
        section(ui, t, "Diaporama");
        ui.horizontal(|ui| {
            if ui
                .button("Choisir les images…")
                .on_hover_text("Les images sont visibles pendant le choix. Prenez-en une : tout son dossier sera utilisé.")
                .clicked()
            {
                self.pick_pictures();
            }
            if ui.button("Choisir un dossier…").clicked() {
                self.background(
                    || rfd::FileDialog::new().pick_folder(),
                    |app, d| {
                        if d.is_some() {
                            app.set_pictures(d, None);
                        }
                    },
                );
            }
            if self.config.ui.slideshow_dir.is_some() && ui.button("Effets et couleurs…").clicked() {
                self.choose_visual("diaporama");
                self.looks_open = true;
                self.go(View::Visual);
            }
        });
        self.pictures_gallery(ui, t);
        ui.add_space(6.0);
        egui::Grid::new("diaporama").num_columns(2).spacing([20.0, 10.0]).show(ui, |ui| {
            help::label(ui, t, "Changer d'image", help::BEATS);
            let u = &mut self.config.ui;
            ui.horizontal(|ui| {
                ui.selectable_value(&mut u.slideshow_on_beat, false, "à intervalle fixe");
                ui.selectable_value(&mut u.slideshow_on_beat, true, "au rythme de la musique");
            });
            ui.end_row();
            ui.label("Intervalle");
            ui.add(
                Slider::new(&mut u.slideshow_secs, 3.0..=60.0).step_by(1.0).suffix(" s").fixed_decimals(0),
            );
            ui.end_row();
        });
    }

    /// Vignettes du dossier choisi. Un clic lance le diaporama par cette image.
    fn pictures_gallery(&mut self, ui: &mut Ui, t: &Theme) {
        let Some(dir) = self.config.ui.slideshow_dir.clone() else {
            dim(ui, t, "Aucune image choisie.");
            return;
        };
        if self.gallery.0.as_ref() != Some(&dir) || self.gallery.2.is_none_or(|a| a.elapsed().as_secs() > 10)
        {
            self.gallery = (Some(dir.clone()), pictures::list(&dir), Some(std::time::Instant::now()));
        }
        let files = self.gallery.1.clone();
        let n = files.len();
        let count = match n {
            0 => "aucune image dans ce dossier".to_string(),
            1 => "1 image".into(),
            _ => format!("{n} images"),
        };
        dim(ui, t, format!("{} · {count}", dir.display()));
        if n == 0 {
            return;
        }
        let gap = 8.0;
        let columns = ((ui.available_width() + gap) / (112.0 + gap)).floor().max(1.0) as usize;
        let w = (ui.available_width() - 14.0 - gap * (columns - 1) as f32) / columns as f32;
        let size = vec2(w, w * 0.62);
        let mut start = None;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(gap, gap);
            ScrollArea::vertical().id_salt("galerie").max_height(size.y * 3.0 + gap * 2.5).show_rows(
                ui,
                size.y,
                n.div_ceil(columns),
                |ui, rows| {
                    for row in rows {
                        ui.horizontal(|ui| {
                            for f in files.iter().skip(row * columns).take(columns) {
                                let (r, resp) = ui.allocate_exact_size(size, Sense::click());
                                let cover = self.covers.get(f.to_str(), false);
                                widgets::cover(ui, t, r, cover, 6.0);
                                let first = self.config.ui.slideshow_first.as_ref() == Some(f);
                                if resp.hovered() || first {
                                    let c = if first { t.accent } else { t.text };
                                    ui.painter().rect_stroke(r, 6.0, Stroke::new(2.0, c), StrokeKind::Inside);
                                }
                                let name = f.file_name().unwrap_or_default().to_string_lossy();
                                resp.widget_info(|| {
                                    egui::WidgetInfo::labeled(egui::Role::Button, true, name.to_string())
                                });
                                if resp
                                    .on_hover_text(format!("{name}\nCliquez pour commencer par cette image"))
                                    .clicked()
                                {
                                    start = Some(f.clone());
                                }
                            }
                        });
                    }
                },
            );
        });
        if start.is_some() {
            self.config.ui.slideshow_first = start;
            self.choose_visual("diaporama");
            self.go(View::Visual);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_distinct_and_backgrounds_dark() {
        let unique: std::collections::HashSet<_> = PRESETS.iter().map(|p| p.1).collect();
        assert_eq!(unique.len(), PRESETS.len());
        assert!(PRESETS.iter().all(|p| !m36_visuals::gpu::is_light(rgb(p.1[2]))));
        assert!(hue(0.0).r() > 200 && hue(1.34).g() > 200);
    }
}
