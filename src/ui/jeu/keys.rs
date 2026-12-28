//! Touches des jeux : celles d'origine, celles du joueur, et la page qui les change.

use super::{Next, card};
use crate::app::App;
use crate::fonts::bold;
use crate::widgets::{dim, primary};
use egui::{Event, Key, RichText, Ui, vec2};
use m36_core::config::{GameKey, GamesConfig};
use m36_jeux::Game;
use std::collections::BTreeMap;

type Saved = BTreeMap<String, Vec<GameKey>>;

/// Un jeu de touches. « Pistes » en a un par nombre de pistes, et un pour la guitare.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Set {
    Three,
    Four,
    Five,
    Guitar,
    Aim,
    Drum,
    Catch,
    Glide,
}

/// Emplacements de la guitare après les cinq frettes.
pub const STRUM: std::ops::Range<usize> = 5..8;

impl Set {
    pub const ALL: [Self; 8] =
        [Self::Guitar, Self::Three, Self::Four, Self::Five, Self::Aim, Self::Drum, Self::Catch, Self::Glide];

    pub fn of(g: &GamesConfig) -> Self {
        match g.game {
            Game::Lanes if !g.direct => Self::Guitar,
            Game::Lanes => match m36_jeux::lanes::lanes(g.level) {
                3 => Self::Three,
                4 => Self::Four,
                _ => Self::Five,
            },
            Game::Aim => [Self::Aim, Self::Drum, Self::Catch][g.style as usize],
            Game::Glide => Self::Glide,
        }
    }

    fn id(self) -> &'static str {
        ["pistes-3", "pistes-4", "pistes-5", "guitare", "cibles", "tambour", "recolte", "glisse"]
            [self as usize]
    }

    fn name(self) -> &'static str {
        ["3 pistes", "4 pistes", "5 pistes", "Guitare", "Cercles", "Tambour", "Récolte", "Glisse"]
            [self as usize]
    }

    /// Touches d'origine. Les lettres choisies sont au même endroit en AZERTY et en QWERTY.
    fn slots(self) -> &'static [(&'static str, Key)] {
        use Key::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, D, Enter, F, G, H, J, K, L, S, Space};
        match self {
            Self::Three => &[
                ("Piste 1", F),
                ("Piste 2", Space),
                ("Piste 3", J),
                ("Énergie d'étoile", Enter),
                ("Vibrato", ArrowRight),
            ],
            Self::Four => &[
                ("Piste 1", D),
                ("Piste 2", F),
                ("Piste 3", J),
                ("Piste 4", K),
                ("Énergie d'étoile", Enter),
                ("Vibrato", ArrowRight),
            ],
            Self::Five => &[
                ("Piste 1", D),
                ("Piste 2", F),
                ("Piste 3", Space),
                ("Piste 4", J),
                ("Piste 5", K),
                ("Énergie d'étoile", Enter),
                ("Vibrato", ArrowRight),
            ],
            Self::Guitar => &[
                ("Frette verte", S),
                ("Frette rouge", D),
                ("Frette jaune", F),
                ("Frette bleue", G),
                ("Frette orange", H),
                ("Gratter", ArrowDown),
                ("Gratter aussi", ArrowUp),
                ("Gratter aussi", Enter),
                ("Énergie d'étoile", Space),
                ("Vibrato", ArrowRight),
            ],
            Self::Aim => &[
                ("Toucher", D),
                ("Toucher aussi", F),
                ("Toucher aussi", Space),
                ("Toucher aussi", J),
                ("Toucher aussi", K),
            ],
            Self::Drum => &[("Bord gauche", D), ("Centre gauche", F), ("Centre droit", J), ("Bord droit", K)],
            Self::Catch => &[("Aller à gauche", ArrowLeft), ("Aller à droite", ArrowRight), ("Élan", Space)],
            Self::Glide => &[
                ("Une voie à gauche", ArrowLeft),
                ("Une voie à droite", ArrowRight),
                ("Une voie à gauche aussi", S),
                ("Une voie à droite aussi", F),
                ("Aller voie de gauche", J),
                ("Aller voie du milieu", K),
                ("Aller voie de droite", L),
                ("Pouvoir du véhicule", Space),
                ("Reposer un bloc", ArrowUp),
            ],
        }
    }
}

/// Nom écrit sur une touche.
pub fn shown(key: Key) -> String {
    match key {
        Key::Space => "Espace".into(),
        Key::Enter => "Entrée".into(),
        Key::Backspace => "Retour".into(),
        Key::Delete => "Suppr".into(),
        Key::Insert => "Inser".into(),
        Key::Home => "Début".into(),
        Key::End => "Fin".into(),
        Key::PageUp => "Page haut".into(),
        Key::PageDown => "Page bas".into(),
        Key::ArrowLeft => "Gauche".into(),
        Key::ArrowRight => "Droite".into(),
        Key::ArrowUp => "Haut".into(),
        Key::ArrowDown => "Bas".into(),
        k => k.symbol_or_name().into(),
    }
}

/// Touches en vigueur, dans l'ordre des emplacements.
pub fn bound(saved: &Saved, set: Set) -> Vec<(Key, String)> {
    let first: Vec<_> = set.slots().iter().map(|s| (s.1, shown(s.1))).collect();
    let Some(list) = saved.get(set.id()) else { return first };
    let mut own: Vec<_> =
        list.iter().filter_map(|k| Some((Key::from_name(&k.key)?, k.shown.clone()))).collect();
    if own.len() == list.len() && own.len() < first.len() {
        // Une commande ajoutée depuis prend sa touche d'origine.
        own.extend_from_slice(&first[own.len()..]);
    }
    let twice = (1..own.len()).any(|i| own[..i].iter().any(|k| k.0 == own[i].0));
    // Un fichier abîmé ou d'une autre version : les touches d'origine.
    if own.len() == first.len() && !twice { own } else { first }
}

/// Change une touche. Si elle servait ailleurs dans le même jeu, les deux s'échangent.
fn assign(saved: &mut Saved, set: Set, slot: usize, key: Key, name: String) {
    let mut list = bound(saved, set);
    let Some(old) = list.get(slot).cloned() else { return };
    if let Some(other) = list.iter_mut().find(|k| k.0 == key) {
        *other = old;
    }
    list[slot] = (key, name);
    let list = list.into_iter().map(|(k, shown)| GameKey { key: k.name().into(), shown }).collect();
    saved.insert(set.id().into(), list);
}

/// Échap met en pause, les touches F sont à l'application.
fn allowed(key: Key) -> bool {
    key != Key::Escape && !matches!(key.name().strip_prefix('F'), Some(n) if n.parse::<u8>().is_ok())
}

pub struct Page {
    pub set: Set,
    /// Emplacement qui attend une touche.
    pub wait: Option<usize>,
}

impl App {
    pub(super) fn game_keys(&mut self, ui: &mut Ui, page: &mut Page) -> Option<Next> {
        let t = self.theme.clone();
        let events = ui.input(|i| i.events.clone());
        for e in &events {
            let Event::Key { key, physical_key, pressed: true, repeat: false, .. } = e else { continue };
            match page.wait {
                Some(_) if *key == Key::Escape => page.wait = None,
                Some(slot) if allowed(*key) => {
                    let place = physical_key.unwrap_or(*key);
                    assign(&mut self.config.games.keys, page.set, slot, place, shown(*key));
                    page.wait = None;
                }
                None if *key == Key::Escape => return Some(Next::Menu),
                _ => {}
            }
        }
        if page.wait.is_some() {
            // La touche attendue ne doit pas aussi presser un bouton.
            ui.ctx().memory_mut(|m| m.focused().into_iter().for_each(|id| m.surrender_focus(id)));
        }
        let mut next = None;
        card(ui, &t, 460.0, |ui| {
            ui.label(RichText::new("Touches des jeux").font(bold(22.0)));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for s in Set::ALL {
                    if ui.selectable_label(page.set == s, s.name()).clicked() {
                        (page.set, page.wait) = (s, None);
                    }
                }
            });
            ui.add_space(8.0);
            let keys = bound(&self.config.games.keys, page.set);
            egui::Grid::new("touches").num_columns(2).spacing([24.0, 8.0]).show(ui, |ui| {
                for (i, ((name, _), (_, key))) in page.set.slots().iter().zip(&keys).enumerate() {
                    ui.label(*name);
                    let waiting = page.wait == Some(i);
                    let text = if waiting { "Appuyez sur une touche…" } else { key.as_str() };
                    let button = egui::Button::new(RichText::new(text).strong()).selected(waiting);
                    if ui.add_sized(vec2(210.0, 28.0), button).clicked() {
                        page.wait = if waiting { None } else { Some(i) };
                    }
                    ui.end_row();
                }
            });
            ui.add_space(8.0);
            dim(ui, &t, "Cliquez sur une touche, puis appuyez sur la nouvelle. Échap : pause du jeu.");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if primary(ui, &t, "Terminé").clicked() {
                    next = Some(Next::Menu);
                }
                let own = self.config.games.keys.contains_key(page.set.id());
                if ui.add_enabled(own, egui::Button::new("Touches d'origine")).clicked() {
                    self.config.games.keys.remove(page.set.id());
                    page.wait = None;
                }
            });
        });
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_change_swap_and_survive_damage() {
        let mut saved = Saved::new();
        for set in Set::ALL {
            let keys = bound(&saved, set);
            assert_eq!(keys.len(), set.slots().len());
            assert!((1..keys.len()).all(|i| keys[..i].iter().all(|k| k.0 != keys[i].0)), "{set:?}");
        }
        assign(&mut saved, Set::Three, 0, Key::A, "Q".into());
        assert_eq!(bound(&saved, Set::Three)[0], (Key::A, "Q".into()));
        // Prendre la touche d'une autre piste : échange.
        assign(&mut saved, Set::Three, 0, Key::J, "J".into());
        let keys: Vec<_> = bound(&saved, Set::Three).into_iter().map(|k| k.0).collect();
        assert_eq!(keys[..3], [Key::J, Key::Space, Key::A]);
        // Les autres jeux n'ont pas bougé.
        assert_eq!(bound(&saved, Set::Four)[0].0, Key::D);
        for list in [
            vec![GameKey { key: "Inconnue".into(), shown: "?".into() }; 3],
            vec![GameKey { key: "J".into(), shown: "J".into() }; 3],
            vec![GameKey { key: "J".into(), shown: "J".into() }; 9],
        ] {
            saved.insert("pistes-3".into(), list);
            assert_eq!(bound(&saved, Set::Three)[0].0, Key::F);
        }
        // Des touches choisies avant l'ajout d'une commande restent valables.
        let old = ["A", "B", "C"].map(|k| GameKey { key: k.into(), shown: k.into() });
        saved.insert("pistes-3".into(), old.to_vec());
        let keys: Vec<_> = bound(&saved, Set::Three).into_iter().map(|k| k.0).collect();
        assert_eq!(keys, [Key::A, Key::B, Key::C, Key::Enter, Key::ArrowRight]);
        assert!(allowed(Key::F) && allowed(Key::Space) && !allowed(Key::F11) && !allowed(Key::Escape));
    }

    #[test]
    fn saved_keys_come_back_from_the_file() {
        let mut g = m36_core::config::GamesConfig::default();
        for (i, key) in [Key::Num1, Key::ArrowUp, Key::Semicolon].into_iter().enumerate() {
            assign(&mut g.keys, Set::Three, i, key, shown(key));
        }
        let text = serde_json::to_string(&g).unwrap();
        let back: m36_core::config::GamesConfig = serde_json::from_str(&text).unwrap();
        assert_eq!(bound(&back.keys, Set::Three), bound(&g.keys, Set::Three));
        assert_eq!(bound(&back.keys, Set::Three)[2].0, Key::Semicolon);
    }
}
