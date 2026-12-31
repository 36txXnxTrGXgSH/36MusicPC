//! Actions communes : menus, raccourcis et palette de commandes passent tous par ici.

use crate::app::App;
use crate::dialogs::Dialog;
use crate::model::{GroupKind, View};
use egui::{Key, Modifiers};
use m36_core::config::Mode;
use m36_core::playback::queue::Repeat;
use m36_core::playback::{Command, PlaybackController};

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Player(Command),
    Go(View),
    Search,
    Palette,
    ToggleMode,
    ToggleShuffle,
    CycleRepeat,
    ToggleVisual,
    NextVisual,
    Fullscreen,
    ToggleControl,
    NextScene,
    StepVariant(isize),
    NextColors,
    LayerTable,
    /// Table ouverte, depuis le petit panneau.
    OpenLayers,
    ToggleLayer(usize),
    ViewInfo,
    /// Mots posés sur l'animation.
    ToggleText,
    Snapshot,
    Film,
    Game,
    Lock,
    TogglePanel,
    Favorite,
    ShuffleAll,
    AddFolder,
    Scan,
    NewPlaylist,
    NewSmartPlaylist,
    ImportPlaylist,
    OpenStream,
    Equalizer,
    Tempo,
    ThemeEditor,
    ToggleRecording,
    MiniPlayer,
    Cast,
    LoopStart,
    LoopEnd,
    ClearLoop,
    LoopDialog,
    Voice,
    SetTheme(String),
}

/// (action, nom, raccourci affiché)
pub fn catalog() -> Vec<(Action, &'static str, &'static str)> {
    use Action::*;
    use Command as C;
    vec![
        (Player(C::Toggle), "Lecture ou pause", "Espace"),
        (Player(C::Next), "Titre suivant", "Ctrl+→"),
        (Player(C::Previous), "Titre précédent", "Ctrl+←"),
        (Player(C::SeekBy(5.0)), "Avancer de 5 secondes", "→"),
        (Player(C::SeekBy(-5.0)), "Reculer de 5 secondes", "←"),
        (Player(C::ChangeVolume(0.05)), "Monter le volume", "Ctrl+↑"),
        (Player(C::ChangeVolume(-0.05)), "Baisser le volume", "Ctrl+↓"),
        (Player(C::ToggleMute), "Couper ou rétablir le son", "M"),
        (Player(C::ClearQueue), "Vider la file de lecture", ""),
        (ToggleShuffle, "Lecture aléatoire", ""),
        (CycleRepeat, "Répétition", ""),
        (ShuffleAll, "Mélanger toute la bibliothèque", ""),
        (Favorite, "Ajouter le titre en cours aux favoris, ou l'en retirer", ""),
        (Search, "Rechercher", "Ctrl+F"),
        (Palette, "Palette de commandes", "Ctrl+K"),
        (Go(View::Groups(GroupKind::Album)), "Aller aux albums", ""),
        (Go(View::Groups(GroupKind::Artist)), "Aller aux artistes", ""),
        (Go(View::Tracks), "Aller aux titres", ""),
        (Go(View::Groups(GroupKind::Genre)), "Aller aux genres", ""),
        (Go(View::Groups(GroupKind::Year)), "Aller aux années", ""),
        (Go(View::Favorites), "Aller aux favoris", ""),
        (Go(View::Played), "Aller aux titres écoutés récemment", ""),
        (Go(View::Added), "Aller aux ajouts récents", ""),
        (Go(View::Rare), "Aller aux titres peu écoutés", ""),
        (Go(View::Duplicates), "Chercher les doublons", ""),
        (Go(View::Mixer), "Ouvrir la table de mixage", ""),
        (Go(View::Settings), "Réglages", "Ctrl+,"),
        (ToggleVisual, "Afficher le visualiseur", "F"),
        (NextVisual, "Visualiseur suivant", "Maj+F"),
        (Fullscreen, "Plein écran", "F11"),
        (NextScene, "Scène suivante", "G"),
        (StepVariant(1), "Variante suivante", "V"),
        (StepVariant(-1), "Variante précédente", "Maj+V"),
        (NextColors, "Couleurs suivantes du visualiseur", "C"),
        (LayerTable, "Table visuelle : régler les couches de l'image", "L"),
        (ToggleLayer(0), "Cacher ou montrer une couche", "1 à 8"),
        (ViewInfo, "Titre et temps sur l'image", "I"),
        (ToggleText, "Texte animé sur l'image", "T"),
        (Game, "Jeux de rythme : Pistes, Cibles et Glisse", "J"),
        (Snapshot, "Enregistrer l'image affichée", "Ctrl+Maj+S"),
        (Film, "Filmer l'animation, ou arrêter la vidéo", "Ctrl+Maj+R"),
        (Lock, "Verrouiller les commandes en plein écran", "Ctrl+L"),
        (ToggleMode, "Mode tactile ou classique", "Ctrl+T"),
        (TogglePanel, "Afficher ou cacher le panneau À l'écoute", "Ctrl+P"),
        (MiniPlayer, "Mini lecteur", "Ctrl+M"),
        (Cast, "Diffuser sur un appareil", ""),
        (Equalizer, "Égaliseur", "Ctrl+E"),
        (Tempo, "Vitesse et tonalité", ""),
        (LoopStart, "Début de la boucle ici", "A"),
        (LoopEnd, "Fin de la boucle ici", "B"),
        (ClearLoop, "Retirer la boucle", "Maj+A"),
        (LoopDialog, "Boucle et extrait à enregistrer", "Ctrl+B"),
        (AddFolder, "Ajouter un dossier de musique", ""),
        (Scan, "Analyser les dossiers", "F5"),
        (NewPlaylist, "Nouvelle playlist", "Ctrl+N"),
        (NewSmartPlaylist, "Nouvelle playlist intelligente", ""),
        (ImportPlaylist, "Importer une playlist M3U", ""),
        (OpenStream, "Ouvrir un flux local", ""),
        (ThemeEditor, "Éditeur de thème", ""),
        (ToggleRecording, "Enregistrer ce qui est joué", ""),
        (ToggleControl, "Affichage de contrôle : cadence et analyse", "F3"),
        (Voice, "Parler à l'assistant", "F9"),
    ]
}

const CTRL: Modifiers = Modifiers::COMMAND;
const NONE: Modifiers = Modifiers::NONE;

/// (modificateurs, touche, action, autorisé pendant la saisie de texte)
fn shortcuts() -> Vec<(Modifiers, Key, Action, bool)> {
    use Action::*;
    use Command as C;
    vec![
        (CTRL, Key::F, Search, true),
        (CTRL, Key::K, Palette, true),
        (CTRL, Key::T, ToggleMode, true),
        (CTRL, Key::P, TogglePanel, true),
        (CTRL, Key::E, Equalizer, true),
        (CTRL, Key::M, MiniPlayer, true),
        (CTRL, Key::N, NewPlaylist, true),
        (CTRL, Key::Comma, Go(View::Settings), true),
        (NONE, Key::F5, Scan, true),
        (NONE, Key::F11, Fullscreen, true),
        (NONE, Key::F3, ToggleControl, true),
        (CTRL | Modifiers::SHIFT, Key::S, Snapshot, true),
        (CTRL | Modifiers::SHIFT, Key::R, Film, true),
        (CTRL, Key::L, Lock, true),
        (CTRL, Key::B, LoopDialog, true),
        (Modifiers::SHIFT, Key::A, ClearLoop, false),
        (NONE, Key::A, LoopStart, false),
        (NONE, Key::J, Game, false),
        (NONE, Key::B, LoopEnd, false),
        (CTRL, Key::ArrowUp, Player(C::ChangeVolume(0.05)), true),
        (CTRL, Key::ArrowDown, Player(C::ChangeVolume(-0.05)), true),
        (CTRL, Key::ArrowRight, Player(C::Next), false),
        (CTRL, Key::ArrowLeft, Player(C::Previous), false),
        (Modifiers::SHIFT, Key::F, NextVisual, false),
        (NONE, Key::F, ToggleVisual, false),
        (NONE, Key::M, Player(C::ToggleMute), false),
        (NONE, Key::Space, Player(C::Toggle), false),
        (NONE, Key::ArrowRight, Player(C::SeekBy(5.0)), false),
        (NONE, Key::ArrowLeft, Player(C::SeekBy(-5.0)), false),
    ]
}

/// Touches simples, actives seulement devant l'image en grand.
fn view_shortcuts() -> Vec<(Modifiers, Key, Action)> {
    use Action::*;
    vec![
        (NONE, Key::G, NextScene),
        (Modifiers::SHIFT, Key::V, StepVariant(-1)),
        (NONE, Key::V, StepVariant(1)),
        (NONE, Key::C, NextColors),
        (NONE, Key::L, LayerTable),
        (NONE, Key::I, ViewInfo),
        (NONE, Key::T, ToggleText),
    ]
}

const DIGITS: [Key; 8] =
    [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8];

/// Chiffre pressé, d'après la place de la touche : sur un clavier français, « 1 » donne « & ».
fn digit(ctx: &egui::Context) -> Option<usize> {
    ctx.input(|i| {
        i.events.iter().find_map(|e| match e {
            egui::Event::Key { key, physical_key, pressed: true, repeat: false, modifiers }
                if !modifiers.command && !modifiers.alt =>
            {
                DIGITS.iter().position(|d| *d == physical_key.unwrap_or(*key))
            }
            _ => None,
        })
    })
}

impl App {
    pub fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.stay_locked(ctx) {
            return;
        }
        let typing = ctx.egui_wants_keyboard_input();
        let focused = ctx.memory(|m| m.focused().is_some());
        for (m, key, action, always) in shortcuts() {
            // Un bouton choisi au clavier garde Espace et les flèches pour lui.
            let plain = matches!(key, Key::Space | Key::ArrowLeft | Key::ArrowRight) && m == NONE;
            if (typing && !always) || (focused && plain) {
                continue;
            }
            // Devant un jeu, les touches simples sont pour lui.
            if self.view == View::Game && !always && (action != Action::Game || self.arcade.busy()) {
                continue;
            }
            if ctx.input_mut(|i| i.consume_key(m, key)) {
                self.perform(ctx, action);
            }
        }
        if self.view_shown() && !typing && self.dialog.is_none() {
            for (m, key, action) in view_shortcuts() {
                if ctx.input_mut(|i| i.consume_key(m, key)) {
                    self.perform(ctx, action);
                }
            }
            if let Some(i) = digit(ctx) {
                self.toggle_layer(i);
            }
        }
        // F9 : parler tant que la touche est tenue.
        let down = ctx.input(|i| i.key_down(Key::F9));
        if down != self.talking {
            self.talking = down;
            if down {
                self.assistant.listen(true);
            } else {
                self.assistant.release();
            }
        }
    }

    pub fn perform(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::Player(c) => self.player.execute(c),
            Action::Go(v) => self.go(v),
            Action::Search => {
                if !self.view.is_list() {
                    self.go(View::Tracks);
                }
                self.focus_search = true;
            }
            Action::Palette => self.dialog = Some(Dialog::palette()),
            Action::ToggleMode => {
                self.config.ui.mode = match self.config.ui.mode {
                    Mode::Classic => Mode::Touch,
                    Mode::Touch => Mode::Classic,
                };
                let kiosk = self.config.ui.kiosk && self.config.ui.mode == Mode::Touch;
                self.set_fullscreen(ctx, kiosk);
            }
            Action::ToggleShuffle => self.player.execute(Command::SetShuffle(!self.state.shuffle)),
            Action::CycleRepeat => self.player.execute(Command::SetRepeat(match self.state.repeat {
                Repeat::Off => Repeat::All,
                Repeat::All => Repeat::One,
                Repeat::One => Repeat::Off,
            })),
            Action::ToggleVisual => {
                if self.view == View::Visual {
                    self.back();
                } else {
                    self.go(View::Visual);
                }
            }
            Action::NextVisual => {
                let i = (self.visual_index() + 1) % self.engine.visuals.len();
                let id = self.engine.visuals[i].info().id;
                self.choose_visual(id);
            }
            Action::Fullscreen => self.set_fullscreen(ctx, !self.fullscreen),
            Action::ToggleControl => self.vue.control ^= true,
            Action::NextScene => self.next_scene(),
            Action::StepVariant(n) => self.step_variant(n),
            Action::NextColors => self.next_colors(),
            Action::LayerTable => {
                self.config.ui.layer_table ^= true;
                if self.config.ui.layer_table && self.config.ui.mode == Mode::Classic {
                    self.go(View::Visual);
                }
            }
            Action::OpenLayers => {
                self.config.ui.layer_table = true;
                self.go(View::Visual);
            }
            Action::ToggleLayer(i) => self.toggle_layer(i),
            Action::ViewInfo => self.config.ui.view_info ^= true,
            Action::ToggleText => {
                let on = !self.config.ui.text.on;
                self.config.ui.text.on = on;
                self.hint(if on {
                    "Texte affiché : vos mots se règlent dans l'apparence"
                } else {
                    "Texte retiré"
                });
            }
            // Deux images d'attente : le menu a le temps de se fermer.
            Action::Game => self.toggle_game(),
            Action::Film => self.toggle_film(),
            Action::Snapshot => self.vue.shot = Some(2),
            Action::MiniPlayer => self.toggle_mini(ctx),
            Action::Cast => {
                self.player.cast.search();
                self.dialog = Some(Dialog::Cast);
            }
            Action::Lock => {
                if self.config.ui.mode == Mode::Classic {
                    self.go(View::Visual);
                }
                self.set_fullscreen(ctx, true);
                self.vue.locked = Some(0.0);
                self.info("Commandes verrouillées. Gardez Échap enfoncé pour déverrouiller.");
            }
            Action::TogglePanel => self.config.ui.now_playing ^= true,
            Action::Favorite => {
                if let Some(t) = self.state.track.clone() {
                    self.set_favorite(&[t.id], !t.favorite);
                }
            }
            Action::ShuffleAll => {
                let ids = self.snapshot.tracks.iter().map(|t| t.id).collect();
                self.player.execute(Command::ShuffleTracks(ids));
            }
            Action::AddFolder => self.pick_folder(),
            Action::Scan => self.start_scan(true),
            Action::NewPlaylist => self.dialog = Some(Dialog::new_playlist(Vec::new())),
            Action::NewSmartPlaylist => self.dialog = Some(Dialog::smart(None, "", Default::default())),
            Action::ImportPlaylist => self.import_playlist(),
            Action::OpenStream => self.dialog = Some(Dialog::Stream { url: String::new() }),
            Action::Equalizer => self.dialog = Some(Dialog::Equalizer),
            Action::Tempo => self.dialog = Some(Dialog::Tempo),
            Action::ThemeEditor => self.dialog = Some(Dialog::theme(&self.theme)),
            Action::LoopStart => self.mark_loop(false),
            Action::LoopEnd => self.mark_loop(true),
            Action::ClearLoop => self.clear_loop(),
            Action::LoopDialog => self.dialog = Some(Dialog::Loop(Default::default())),
            Action::ToggleRecording => self.toggle_recording(),
            Action::Voice => self.assistant.listen(false),
            Action::SetTheme(name) => self.config.ui.theme = name,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shortcut_is_listed_and_unique() {
        let known = catalog();
        let mut seen = std::collections::HashSet::new();
        for (m, k, a, _) in shortcuts() {
            assert!(seen.insert((m.ctrl, m.command, m.shift, k)), "doublon : {k:?}");
            let entry = known.iter().find(|(x, _, _)| *x == a);
            assert!(entry.is_some_and(|e| !e.2.is_empty()), "raccourci sans aide : {a:?}");
        }
        for (m, k, a) in view_shortcuts() {
            assert!(seen.insert((m.ctrl, m.command, m.shift, k)), "doublon : {k:?}");
            assert!(known.iter().any(|(x, _, s)| *x == a && !s.is_empty()), "raccourci sans aide : {a:?}");
        }
    }
}
