//! Mots animés : le texte, son ordre, son moment et son effet. Les mêmes réglages servent à
//! l'animation « Texte » et aux mots posés sur toutes les autres.

use crate::app::App;
use crate::help;
use crate::looks::PRESETS;
use crate::theme::Theme;
use crate::widgets::{self, Picked, dim, section};
use egui::{ComboBox, Slider, TextEdit, Ui, vec2};
use m36_core::config::{TextPlace, VisualColors, VisualLook};
use m36_visuals::deal::{Among, has};
use m36_visuals::text;

/// Refus de décocher le dernier effet.
pub const LAST: &str = "Gardez au moins un effet coché";

/// Couleurs proposées pour un mot posé sur une autre animation.
const COLORS: [(VisualColors, &str); 5] = [
    (VisualColors::Theme, "De l'animation"),
    (VisualColors::Invert, "Inversées de l'image"),
    (VisualColors::Image, "De la pochette"),
    (VisualColors::Key, "De la tonalité"),
    (VisualColors::Rainbow, "Arc-en-ciel"),
];

const PLACES: [(TextPlace, &str); 4] = [
    (TextPlace::Auto, "Automatique"),
    (TextPlace::Top, "En haut"),
    (TextPlace::Middle, "Au milieu"),
    (TextPlace::Bottom, "En bas"),
];

/// Largeur des noms de rayons, au plus.
const SHELVES_WIDE: f32 = 600.0;

/// Où passe le mot dans une photo : derrière le sujet, derrière l'image, et le nom du choix.
const DEPTHS: [(bool, bool, &str); 3] =
    [(false, false, "Devant"), (true, false, "Derrière le personnage"), (true, true, "Derrière l'image")];

/// Effets d'une animation et choix automatique parmi eux.
pub struct Effects<'a> {
    pub names: &'a [&'a str],
    /// Cochés d'office.
    pub usual: Among,
}

impl Effects<'_> {
    /// Montre ces effets, chacun avec sa case, et applique le clic à l'apparence. Rend faux si le
    /// dernier effet coché allait être décoché.
    fn list(&self, ui: &mut Ui, t: &Theme, which: &[usize], live: bool, l: &mut VisualLook) -> bool {
        let mut kept = true;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for i in which {
                let ticked = has(ticks(l, self.usual), *i);
                let chosen = !live && l.variant == *i;
                match widgets::effect(ui, t, self.names[*i], chosen, ticked, live) {
                    Some(Picked::Name) => (l.variant, l.auto) = (*i, false),
                    Some(Picked::Tick) => kept = tick(l, self.usual, &[*i], !ticked),
                    None => {}
                }
            }
        });
        kept
    }

    /// Coche ou décoche tout un rayon.
    fn all(&self, ui: &mut Ui, t: &Theme, which: &[usize], l: &mut VisualLook) -> bool {
        let mut kept = true;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            for (name, on) in [("Tout cocher", true), ("Tout décocher", false)] {
                let done = which.iter().all(|i| has(ticks(l, self.usual), *i) == on);
                let text = egui::RichText::new(name).small().color(if done { t.text_dim } else { t.accent });
                if ui.add_enabled(!done, egui::Button::new(text).frame(false)).clicked() {
                    kept = tick(l, self.usual, which, on);
                }
            }
        });
        kept
    }

    /// Variantes d'une animation sans rayons. `own` : la première est son choix automatique.
    pub fn plain(&self, ui: &mut Ui, t: &Theme, own: bool, l: &mut VisualLook) -> bool {
        let which: Vec<usize> = (usize::from(own)..self.names.len()).collect();
        let live = if own { l.variant == 0 } else { l.auto };
        let a = self.list(ui, t, &which, live, l);
        // Avec trois ou quatre variantes, les cocher une à une suffit.
        a & (which.len() < 6 || self.all(ui, t, &which, l))
    }
}

/// Effets cochés d'une apparence. `usual` : ceux qui le sont d'office.
pub fn ticks(l: &VisualLook, usual: Among) -> Among {
    l.flipped.iter().filter(|i| **i < 128).fold(usual, |m, i| m ^ (1 << i))
}

/// Coche ou décoche des effets. Rend faux, sans rien changer, s'il n'en restait aucun.
pub fn tick(l: &mut VisualLook, usual: Among, which: &[usize], on: bool) -> bool {
    let mask = which.iter().fold(0, |m: Among, i| m | 1 << i);
    let now = ticks(l, usual);
    let next = if on { now | mask } else { now & !mask };
    if next == 0 {
        return false;
    }
    l.flipped = (0..128).filter(|i| has(next ^ usual, *i)).collect();
    true
}

/// Choix d'un effet rangé par rayons, un seul ouvert à la fois : la liste entière dépasserait de
/// l'écran. `lines` : hauteur gardée, pour que le reste du menu ne bouge pas. Rend faux si le dernier
/// effet coché allait être décoché.
pub fn shelves(
    ui: &mut Ui,
    t: &Theme,
    key: &str,
    all: &[(&str, &[usize])],
    effects: &Effects<'_>,
    look: &mut VisualLook,
    lines: f32,
) -> bool {
    let chosen = look.variant;
    let key = egui::Id::unique(key);
    let own = all.iter().position(|s| s.1.contains(&chosen)).unwrap_or(0);
    // L'effet a changé ailleurs, au clavier par exemple : son rayon s'ouvre.
    let kept: Option<(usize, usize)> = ui.data(|d| d.get_temp(key));
    let mut shelf = kept.filter(|k| k.0 == chosen).map_or(own, |k| k.1);
    // La marge laisse les noms à gauche de la barre de défilement.
    let edge = egui::Margin { right: 16, ..Default::default() };
    egui::Frame::new().inner_margin(edge).show(ui, |ui| {
        // Sur deux lignes s'il le faut : le panneau laisse voir l'animation qu'il règle.
        ui.set_max_width(SHELVES_WIDE);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(14.0, 2.0);
            for (i, (name, _)) in all.iter().enumerate() {
                let on = shelf == i;
                let text = egui::RichText::new(*name).color(if on { t.primary } else { t.text_dim });
                if ui.add(egui::Button::new(text).frame(false)).clicked() {
                    shelf = i;
                }
            }
        });
    });
    let which = all[shelf.min(all.len() - 1)].1;
    let mut fine = true;
    ui.vertical(|ui| {
        ui.set_min_height(lines * (ui.spacing().interact_size.y + ui.spacing().item_spacing.y));
        fine &= effects.list(ui, t, which, chosen == 0, look);
    });
    fine &= effects.all(ui, t, which, look);
    ui.data_mut(|d| d.insert_temp(key, (look.variant, shelf)));
    fine
}

impl App {
    /// Le texte et ses réglages. `alone` : dans l'animation « Texte », dont l'apparence `look` est déjà
    /// ouverte ; sinon, une case l'ajoute à l'animation affichée.
    pub fn words_section(&mut self, ui: &mut Ui, t: &Theme, id: &str, look: Option<&mut VisualLook>) {
        let alone = look.is_some();
        section(ui, t, if alone { "Mots" } else { "Texte sur l'animation" });
        if !alone {
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.config.ui.text.on, "Ajouter du texte");
                help::info(ui, t, "Ajouter du texte", help::TEXT);
            });
            if !self.config.ui.text.on {
                return;
            }
        }
        let own = self.look("texte").variant;
        let c = &mut self.config.ui.text;
        ui.add(
            TextEdit::multiline(&mut c.words)
                .id(egui::Id::unique("mots"))
                .hint_text("Mot1, Mot2, Mot3…")
                .desired_rows(2)
                .char_limit(2000)
                .desired_width(f32::INFINITY),
        );
        let count = text::parse(&c.words).len();
        let line = match count {
            0 => "Vide : le titre et l'artiste du morceau. Séparez vos mots par des virgules.".into(),
            1 => "Un seul mot, qui revient à chaque fois.".into(),
            n => format!("{n} mots, séparés par des virgules ou des retours à la ligne."),
        };
        dim(ui, t, line);
        ui.add_space(4.0);
        let slides = id == "diaporama";
        let varied = look.as_ref().map_or(own, |l| l.variant) == 0;
        egui::Grid::new("mots-reglages").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
            if count != 1 {
                ui.label("Ordre");
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut c.shuffle, false, "L'un après l'autre");
                    ui.selectable_value(&mut c.shuffle, true, "Au hasard");
                });
                ui.end_row();
            }
            if !alone {
                help::label(ui, t, "Quand", help::TEXT_WHEN);
                ui.horizontal(|ui| {
                    let always = if slides { "À chaque image" } else { "Toujours là" };
                    ui.selectable_value(&mut c.always, true, always);
                    ui.selectable_value(&mut c.always, false, "Au hasard, pas tout le temps");
                });
                ui.end_row();
            }
            if (alone || c.always && !slides) && (count != 1 || varied) {
                ui.label("Changer");
                let every = Slider::new(&mut c.every, 1..=64).logarithmic(true);
                ui.add(every.custom_formatter(|n, _| match n as u32 {
                    1 => "à chaque basse".into(),
                    n => format!("après {n} basses"),
                }));
                ui.end_row();
            }
            ui.label("Place");
            ui.horizontal(|ui| {
                for (p, name) in PLACES {
                    ui.selectable_value(&mut c.place, p, name);
                }
            });
            ui.end_row();
            if slides {
                help::label(ui, t, "Profondeur", help::TEXT_BEHIND);
                ui.horizontal(|ui| {
                    for (behind, back, name) in DEPTHS {
                        let on = (c.back, c.behind || c.back) == (back, behind);
                        if ui.selectable_label(on, name).clicked() {
                            (c.behind, c.back) = (behind, back);
                        }
                    }
                });
                ui.end_row();
            }
            ui.label("Taille");
            ui.add(Slider::new(&mut c.size, 0.4..=1.5).step_by(0.1).suffix(" ×").fixed_decimals(1));
            ui.end_row();
            ui.label("Police");
            ui.horizontal(|ui| {
                let shown = c.font.and_then(|i| text::FONTS.get(i)).map_or("Celle de l'effet", |f| f.name);
                ComboBox::from_id_salt("police des mots").selected_text(shown).width(150.0).show_ui(
                    ui,
                    |ui| {
                        ui.selectable_value(&mut c.font, None, "Celle de l'effet");
                        for (i, f) in text::FONTS.iter().enumerate() {
                            ui.selectable_value(&mut c.font, Some(i), f.name);
                        }
                    },
                );
                ui.checkbox(&mut c.caps, "En capitales");
            });
            ui.end_row();
        });
        ui.add_space(4.0);
        match look {
            Some(l) => self.words_effect(ui, t, l),
            None => {
                let before = self.look("texte");
                let mut l = before.clone();
                self.words_effect(ui, t, &mut l);
                words_colors(ui, &mut l);
                if l != before {
                    self.config.ui.looks.insert("texte".into(), l);
                }
            }
        }
    }

    fn words_effect(&mut self, ui: &mut Ui, t: &Theme, l: &mut VisualLook) {
        section(ui, t, "Effet du texte");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut l.variant, 0, "Automatique : un autre à chaque mot");
            help::info(ui, t, "Automatique", help::TICKS);
        });
        ui.add_space(4.0);
        let effects = Effects { names: &text::STYLES, usual: self.usual("texte") };
        if !shelves(ui, t, "rayon des mots", &text::SHELVES, &effects, l, 2.0) {
            self.hint(LAST);
        }
    }
}

/// Couleurs, vitesse et intensité d'un mot posé sur une autre animation.
fn words_colors(ui: &mut Ui, l: &mut VisualLook) {
    let preset = PRESETS.iter().find(|p| l.colors == VisualColors::Custom && p.1 == l.custom);
    let shown = COLORS.iter().find(|c| c.0 == l.colors).map(|c| c.1).or(preset.map(|p| p.0));
    egui::Grid::new("mots-couleurs").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
        ui.label("Couleurs");
        ComboBox::from_id_salt("couleurs des mots")
            .selected_text(shown.unwrap_or("Au choix"))
            .width(190.0)
            .show_ui(ui, |ui| {
                for (c, name) in COLORS {
                    let r = ui.selectable_value(&mut l.colors, c, name);
                    if c == VisualColors::Invert {
                        r.on_hover_text(help::TEXT_INVERT);
                    }
                }
                for (name, c) in PRESETS {
                    if ui.selectable_label(preset.is_some_and(|p| p.0 == name), name).clicked() {
                        (l.colors, l.custom) = (VisualColors::Custom, c);
                    }
                }
            });
        ui.end_row();
        ui.label("Vitesse");
        ui.add(Slider::new(&mut l.speed, 0.2..=3.0).step_by(0.1).suffix(" ×").fixed_decimals(1));
        ui.end_row();
        ui.label("Intensité");
        ui.add(Slider::new(&mut l.intensity, 0.3..=2.0).step_by(0.1).suffix(" ×").fixed_decimals(1));
        ui.end_row();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxes_are_kept_as_changes_from_the_usual() {
        let (usual, mut l) = (0b1110, VisualLook::default());
        assert_eq!(ticks(&l, usual), usual);
        assert!(tick(&mut l, usual, &[1, 2], false));
        assert_eq!((ticks(&l, usual), l.flipped.clone()), (0b1000, vec![1, 2]));
        // Le dernier effet coché le reste.
        assert!(!tick(&mut l, usual, &[3], false));
        assert_eq!(ticks(&l, usual), 0b1000);
        assert!(tick(&mut l, usual, &[0, 1, 2, 3], true));
        assert_eq!((ticks(&l, usual), l.flipped.clone()), (0b1111, vec![0]));
        // Un effet ajouté par une nouvelle version est coché sans rien demander.
        assert_eq!(ticks(&l, usual | 1 << 40), 0b1111 | 1 << 40);
    }
}
