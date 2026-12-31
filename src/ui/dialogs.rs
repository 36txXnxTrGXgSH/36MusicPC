//! Fenêtres de dialogue : palette, playlists, étiquettes, rangement, égaliseur, thème.

use crate::actions::{self, Action};
use crate::app::App;
use crate::fonts::icon;
use crate::help;
use crate::model::{GroupKind, View, count_tracks};
use crate::theme::{Controls, Font, Theme, ThemeStore};
use crate::widgets::{self, dim, icon_button, primary};
use egui::{Key, RichText, ScrollArea, Slider, Ui, vec2};
use m36_core::audio::dsp::{EQ_BANDS, EQ_PRESETS};
use m36_core::audio::stream::Tempo;
use m36_core::library::organize::{self, Move};
use m36_core::library::search::fold;
use m36_core::library::smart::{Field, Op, Order, Rule, SmartRules};
use m36_core::library::tags::{self, TagEdit};
use m36_core::library::{Track, artist, search};
use m36_core::playback::{Command, PlaybackController};
use std::path::PathBuf;
use std::sync::Arc;

/// Champ d'étiquette : vide et `mixed` quand les titres choisis diffèrent.
#[derive(Default, Clone)]
pub struct TagField {
    text: String,
    original: String,
    mixed: bool,
}

impl TagField {
    fn of(tracks: &[Arc<Track>], f: impl Fn(&Track) -> String) -> Self {
        let first = tracks.first().map(|t| f(t)).unwrap_or_default();
        let mixed = tracks.iter().any(|t| f(t) != first);
        let text = if mixed { String::new() } else { first };
        Self { original: text.clone(), text, mixed }
    }

    fn change(&self) -> Option<String> {
        (self.text != self.original).then(|| self.text.trim().to_string())
    }

    fn number<T: std::str::FromStr>(&self, name: &str) -> Result<Option<Option<T>>, String> {
        match self.change() {
            None => Ok(None),
            Some(s) if s.is_empty() => Ok(Some(None)),
            Some(s) => {
                s.parse().map(|n| Some(Some(n))).map_err(|_| format!("{name} : « {s} » n'est pas un nombre"))
            }
        }
    }
}

pub struct TagForm {
    title: TagField,
    artist: TagField,
    album_artist: TagField,
    album: TagField,
    genre: TagField,
    year: TagField,
    track: TagField,
    disc: TagField,
    cover: Option<(PathBuf, Vec<u8>)>,
}

impl TagForm {
    fn edit(&self) -> Result<TagEdit, String> {
        Ok(TagEdit {
            title: self.title.change(),
            artist: self.artist.change(),
            album_artist: self.album_artist.change(),
            album: self.album.change(),
            genre: self.genre.change(),
            year: self.year.number("Année")?,
            track_no: self.track.number("Piste")?,
            disc_no: self.disc.number("Disque")?,
            cover: self.cover.as_ref().map(|c| c.1.clone()),
        })
    }
}

pub struct OrganizeForm {
    tracks: Vec<Arc<Track>>,
    mask: String,
    /// Dossier de rangement ; vide = renommer sur place.
    root: Option<PathBuf>,
    folders: Vec<PathBuf>,
    preview: Result<Vec<Move>, String>,
    stale: bool,
}

pub enum Dialog {
    Palette {
        query: String,
        index: usize,
    },
    NewPlaylist {
        name: String,
        tracks: Vec<i64>,
    },
    RenamePlaylist {
        id: i64,
        name: String,
    },
    DeletePlaylist {
        id: i64,
        name: String,
    },
    Smart {
        id: Option<i64>,
        name: String,
        rules: SmartRules,
    },
    Stream {
        url: String,
    },
    Equalizer,
    Tempo,
    /// Boucle A→B et extrait à enregistrer.
    Loop(Box<crate::extract::ExtractForm>),
    Theme {
        theme: Box<Theme>,
        before: Box<Theme>,
    },
    Tags {
        tracks: Vec<Arc<Track>>,
        form: Box<TagForm>,
    },
    Organize(Box<OrganizeForm>),
    Biography {
        name: String,
        text: String,
    },
    /// Enceinte Bluetooth, télévision ou enceinte du réseau.
    Cast,
    /// Proposé une fois, au premier lancement.
    DefaultApp,
}

pub fn example_rules() -> SmartRules {
    SmartRules {
        match_all: true,
        rules: vec![
            Rule { field: Field::Plays, op: Op::Less, value: "3".into() },
            Rule { field: Field::PlayedDays, op: Op::Greater, value: "60".into() },
        ],
        limit: Some(100),
        order: Order::Random,
    }
}

impl Dialog {
    pub fn palette() -> Self {
        Self::Palette { query: String::new(), index: 0 }
    }

    pub fn new_playlist(tracks: Vec<i64>) -> Self {
        Self::NewPlaylist { name: String::new(), tracks }
    }

    pub fn smart(id: Option<i64>, name: &str, mut rules: SmartRules) -> Self {
        if rules.rules.is_empty() {
            rules.match_all = true;
            rules.rules.push(Rule { field: Field::Genre, op: Op::Contains, value: String::new() });
        }
        Self::Smart { id, name: name.into(), rules }
    }

    pub fn theme(current: &Theme) -> Self {
        let mut t = current.clone();
        if ThemeStore::is_builtin(&t.name) {
            t.name = format!("{} (perso)", t.name);
        }
        Self::Theme { theme: Box::new(t), before: Box::new(current.clone()) }
    }

    pub fn tags(tracks: Vec<Arc<Track>>) -> Self {
        let num = |n: Option<u32>| n.map(|n| n.to_string()).unwrap_or_default();
        let form = TagForm {
            title: TagField::of(&tracks, |t| t.title.clone()),
            artist: TagField::of(&tracks, |t| t.artist.clone()),
            album_artist: TagField::of(&tracks, |t| t.album_artist.clone()),
            album: TagField::of(&tracks, |t| t.album.clone()),
            genre: TagField::of(&tracks, |t| t.genre.clone()),
            year: TagField::of(&tracks, |t| t.year.map(|y| y.to_string()).unwrap_or_default()),
            track: TagField::of(&tracks, |t| num(t.track_no)),
            disc: TagField::of(&tracks, |t| num(t.disc_no)),
            cover: None,
        };
        Self::Tags { tracks, form: Box::new(form) }
    }

    pub fn organize(app: &App, tracks: Vec<Arc<Track>>) -> Self {
        Self::Organize(Box::new(OrganizeForm {
            tracks,
            mask: app.config.library.rename_mask.clone(),
            root: None,
            folders: app.library.folders().unwrap_or_default(),
            preview: Ok(Vec::new()),
            stale: true,
        }))
    }

    pub fn biography(app: &App, name: &str) -> Self {
        let info = artist::load(&app.library, &app.snapshot, name);
        Self::Biography { name: name.into(), text: info.biography.unwrap_or_default() }
    }

    fn title(&self) -> String {
        match self {
            Self::Palette { .. } => "Commandes".into(),
            Self::NewPlaylist { .. } => "Nouvelle playlist".into(),
            Self::RenamePlaylist { .. } => "Renommer la playlist".into(),
            Self::DeletePlaylist { .. } => "Supprimer la playlist".into(),
            Self::Smart { .. } => "Playlist intelligente".into(),
            Self::Stream { .. } => "Ouvrir un flux local".into(),
            Self::Equalizer => "Égaliseur".into(),
            Self::Tempo => "Vitesse et tonalité".into(),
            Self::Loop(_) => "Boucle et extrait".into(),
            Self::Theme { .. } => "Éditeur de thème".into(),
            Self::Tags { tracks, .. } => match tracks.as_slice() {
                [t] => format!("Informations : {}", t.title),
                many => format!("Informations de {}", count_tracks(many.len())),
            },
            Self::Organize(_) => "Renommer ou ranger les fichiers".into(),
            Self::Cast => "Diffuser sur un appareil".into(),
            Self::Biography { name, .. } => format!("Notes sur {name}"),
            Self::DefaultApp => "Ouvrir vos musiques avec 36MusicPC ?".into(),
        }
    }

    /// Fenêtre libre, qui laisse voir et utiliser le reste.
    fn floating(&self) -> bool {
        matches!(self, Self::Equalizer | Self::Tempo | Self::Loop(_) | Self::Theme { .. } | Self::Cast)
    }
}

impl App {
    pub fn show_dialog(&mut self, ctx: &egui::Context) {
        // La recherche d'appareils s'arrête avec sa fenêtre.
        if !matches!(self.dialog, Some(Dialog::Cast)) && self.player.cast.searching() {
            self.player.cast.stop_search();
        }
        let Some(mut d) = self.dialog.take() else { return };
        let t = self.theme.clone();
        let mut open = true;
        let mut keep = true;
        // Une fenêtre basse fait défiler le contenu plutôt que de le couper.
        let room = ctx.content_rect().height();
        let palette = matches!(d, Dialog::Palette { .. });
        if d.floating() {
            let wide = matches!(d, Dialog::Loop(_));
            let width = if wide {
                580.0
            } else if matches!(d, Dialog::Cast) {
                500.0
            } else {
                420.0
            };
            egui::Window::new(d.title())
                .id(egui::Id::unique(("fenetre", width as u32)))
                .vscroll(room < 640.0)
                .max_height(room - 90.0)
                .open(&mut open)
                .resizable(false)
                .collapsible(false)
                .default_pos(ctx.content_rect().right_top() + vec2(-width, 70.0))
                .show(ctx, |ui| keep = self.dialog_body(ui, &t, &mut d));
        } else {
            let modal = egui::Modal::new(egui::Id::unique("dialogue"))
                .frame(egui::Frame::window(&ctx.global_style()))
                .show(ctx, |ui| {
                    ui.set_width(d.width().min(ctx.content_rect().width() - 40.0));
                    let mut body = |ui: &mut Ui| {
                        if !matches!(d, Dialog::Palette { .. }) {
                            widgets::heading(ui, &d.title());
                            ui.add_space(8.0);
                        }
                        keep = self.dialog_body(ui, &t, &mut d);
                    };
                    // La palette fait déjà défiler sa liste.
                    if room < 560.0 && !palette {
                        egui::ScrollArea::vertical().max_height(room - 60.0).show(ui, body);
                    } else {
                        body(ui);
                    }
                });
            open = !modal.should_close();
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            open = false;
        }
        if open && keep {
            // Une action a pu ouvrir une autre fenêtre : elle passe devant.
            if self.dialog.is_none() {
                self.dialog = Some(d);
            }
        } else if let Dialog::Theme { .. } = d {
            // Fermer sans enregistrer rend le thème d'avant.
            self.refresh_theme();
        }
    }

    /// Rend faux quand la fenêtre a terminé son travail.
    fn dialog_body(&mut self, ui: &mut Ui, t: &Theme, d: &mut Dialog) -> bool {
        match d {
            Dialog::Cast => {
                self.cast_dialog(ui, t);
                true
            }
            Dialog::Palette { query, index } => self.palette_body(ui, t, query, index),
            Dialog::NewPlaylist { name, tracks } => {
                if !tracks.is_empty() {
                    dim(ui, t, format!("Avec {}.", count_tracks(tracks.len())));
                }
                match name_form(ui, t, name, "Créer") {
                    Some(true) => {
                        let r = self.library.create_playlist(name.trim(), None);
                        if let Some(id) = self.check(r) {
                            if !tracks.is_empty() {
                                let r = self.library.set_playlist_tracks(id, tracks);
                                self.check(r);
                            }
                            self.reload_playlists();
                            self.go(View::Playlist(id));
                        }
                        false
                    }
                    Some(false) => false,
                    None => true,
                }
            }
            Dialog::RenamePlaylist { id, name } => match name_form(ui, t, name, "Renommer") {
                Some(true) => {
                    let r = self.library.rename_playlist(*id, name.trim());
                    self.check(r);
                    self.reload_playlists();
                    false
                }
                Some(false) => false,
                None => true,
            },
            Dialog::DeletePlaylist { id, name } => {
                ui.label(format!("Supprimer « {name} » ? Les fichiers de musique restent en place."));
                ui.add_space(12.0);
                match buttons(ui, t, "Supprimer", true) {
                    Some(true) => {
                        let r = self.library.delete_playlist(*id);
                        self.check(r);
                        if self.view == View::Playlist(*id) {
                            self.go(View::Groups(GroupKind::Album));
                        }
                        self.history.retain(|v| *v != View::Playlist(*id));
                        self.reload_playlists();
                        false
                    }
                    Some(false) => false,
                    None => true,
                }
            }
            Dialog::Smart { id, name, rules } => self.smart_body(ui, t, *id, name, rules),
            Dialog::Stream { url } => {
                dim(
                    ui,
                    t,
                    "Adresse d'un flux HTTP sur votre réseau, par exemple http://192.168.1.20:8000/radio. Les adresses Internet sont refusées.",
                );
                ui.add_space(6.0);
                match name_form(ui, t, url, "Ouvrir") {
                    Some(true) => {
                        self.player.execute(Command::PlayStream(url.trim().into()));
                        self.config.ui.visual = "flux".into();
                        false
                    }
                    Some(false) => false,
                    None => true,
                }
            }
            Dialog::DefaultApp => {
                ui.label("Un double-clic sur un fichier audio dans l'Explorateur lancera alors 36MusicPC.");
                ui.add_space(6.0);
                dim(
                    ui,
                    t,
                    "Windows demande votre accord : dans la page qui s'ouvre, cliquez sur « Définir par défaut ». Ce choix reste modifiable dans Réglages → Bibliothèque.",
                );
                ui.add_space(12.0);
                let mut keep = true;
                ui.horizontal(|ui| {
                    if primary(ui, t, "Choisir 36MusicPC").clicked() {
                        self.become_default();
                        keep = false;
                    }
                    if ui.button("Plus tard").clicked() {
                        keep = false;
                    }
                });
                keep
            }
            Dialog::Equalizer => {
                self.equalizer(ui, t);
                true
            }
            Dialog::Tempo => {
                self.tempo(ui, t);
                true
            }
            Dialog::Loop(form) => {
                self.loop_body(ui, t, form);
                true
            }
            Dialog::Theme { theme, before } => self.theme_body(ui, theme, before),
            Dialog::Tags { tracks, form } => self.tags_body(ui, t, tracks, form),
            Dialog::Organize(form) => self.organize_body(ui, t, form),
            Dialog::Biography { name, text } => {
                dim(
                    ui,
                    t,
                    "Ces notes restent sur cet ordinateur et s'affichent dans le visualiseur « Artiste ».",
                );
                ui.add_space(6.0);
                ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    ui.add(egui::TextEdit::multiline(text).desired_rows(10).desired_width(f32::INFINITY));
                });
                ui.add_space(10.0);
                match buttons(ui, t, "Enregistrer", true) {
                    Some(true) => {
                        let r = artist::save_biography(&self.library, name, text);
                        self.check(r);
                        self.artist = Default::default();
                        false
                    }
                    Some(false) => false,
                    None => true,
                }
            }
        }
    }

    // --- Palette -------------------------------------------------------------------------

    fn palette_body(&mut self, ui: &mut Ui, t: &Theme, query: &mut String, index: &mut usize) -> bool {
        let r = ui.add(
            egui::TextEdit::singleline(query)
                .hint_text("Une commande, un titre, ou une phrase : « joue du jazz »")
                .desired_width(f32::INFINITY)
                .font(egui::FontId::new(t.font_size * 1.15, t.family()))
                .margin(vec2(10.0, 8.0)),
        );
        r.request_focus();
        if r.changed() {
            *index = 0;
        }
        enum Pick {
            Do(Action),
            Play(Arc<Track>),
            Ask,
        }
        let q = fold(query);
        let words: Vec<&str> = q.split_whitespace().collect();
        let fits = |label: &str| {
            let l = fold(label);
            words.iter().all(|w| l.contains(w))
        };
        let mut picks: Vec<(Pick, String, String)> = actions::catalog()
            .into_iter()
            .filter(|(a, l, _)| *a != Action::Palette && fits(l))
            .map(|(a, l, k)| (Pick::Do(a), l.to_string(), k.to_string()))
            .collect();
        if !q.is_empty() {
            for th in self.themes.all.iter().filter(|x| fits(&format!("thème {}", x.name))) {
                picks.push((
                    Pick::Do(Action::SetTheme(th.name.clone())),
                    format!("Thème : {}", th.name),
                    String::new(),
                ));
            }
            for p in self.playlists.iter().filter(|p| fits(&p.name)) {
                picks.push((Pick::Do(Action::Go(View::Playlist(p.id))), p.name.clone(), "Playlist".into()));
            }
            for x in search::search(&self.snapshot.tracks, query).into_iter().take(8) {
                picks.push((Pick::Play(x.clone()), format!("{} — {}", x.title, x.artist), "Titre".into()));
            }
            picks.push((Pick::Ask, format!("Demander : « {} »", query.trim()), "Assistant".into()));
        }
        let (up, down, enter) = ui.input(|i| {
            (i.key_pressed(Key::ArrowUp), i.key_pressed(Key::ArrowDown), i.key_pressed(Key::Enter))
        });
        if down {
            *index += 1;
        }
        if up {
            *index = index.saturating_sub(1);
        }
        *index = (*index).min(picks.len().saturating_sub(1));
        let mut chosen = enter.then_some(*index);
        ui.add_space(6.0);
        ScrollArea::vertical().max_height(380.0).auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for (i, (_, label, hint)) in picks.iter().enumerate() {
                let (rect, r) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 32.0), egui::Sense::click());
                let on = i == *index;
                if on || r.hovered() {
                    ui.painter().rect_filled(rect, t.corner(), if on { t.selected() } else { t.hover() });
                }
                let hint_w = ui
                    .painter()
                    .text(
                        rect.right_center() - vec2(10.0, 0.0),
                        egui::Align2::RIGHT_CENTER,
                        hint,
                        egui::FontId::new(t.font_size * 0.85, t.family()),
                        t.text_dim,
                    )
                    .width();
                widgets::line_mid(
                    ui,
                    rect.left_center() + vec2(10.0, 0.0),
                    rect.width() - hint_w - 30.0,
                    label,
                    egui::FontId::new(t.font_size, t.family()),
                    t.text,
                );
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
                if r.clicked() {
                    chosen = Some(i);
                }
                if on && (up || down) {
                    r.scroll_to_me(None);
                }
            }
        });
        let Some((pick, ..)) = chosen.and_then(|i| (i < picks.len()).then(|| picks.swap_remove(i))) else {
            return true;
        };
        match pick {
            Pick::Do(a) => {
                let ctx = ui.ctx().clone();
                self.perform(&ctx, a);
            }
            Pick::Play(x) => self.player.execute(Command::PlayTracks { ids: vec![x.id], start: 0 }),
            Pick::Ask => self.assistant.submit(query.trim()),
        }
        false
    }

    // --- Playlist intelligente -----------------------------------------------------------

    fn smart_body(
        &mut self,
        ui: &mut Ui,
        t: &Theme,
        id: Option<i64>,
        name: &mut String,
        rules: &mut SmartRules,
    ) -> bool {
        ui.horizontal(|ui| {
            let l = ui.label("Nom");
            ui.add(egui::TextEdit::singleline(name).desired_width(f32::INFINITY)).labelled_by(l.id);
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label("Garder les titres qui respectent");
            ui.selectable_value(&mut rules.match_all, true, "toutes les règles");
            ui.selectable_value(&mut rules.match_all, false, "au moins une règle");
        });
        ui.add_space(4.0);
        let mut remove = None;
        ScrollArea::vertical().max_height(260.0).auto_shrink([false, true]).show(ui, |ui| {
            for (i, r) in rules.rules.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    let name_of = |f: Field| Field::ALL.iter().find(|x| x.0 == f).map_or("", |x| x.1);
                    egui::ComboBox::from_id_salt(("champ", i))
                        .width(190.0)
                        .height(400.0)
                        .selected_text(name_of(r.field))
                        .show_ui(ui, |ui| {
                            for (f, l) in Field::ALL {
                                ui.selectable_value(&mut r.field, f, l);
                            }
                        });
                    let op_name = Op::ALL.iter().find(|x| x.0 == r.op).map_or("", |x| x.1);
                    egui::ComboBox::from_id_salt(("test", i)).width(130.0).selected_text(op_name).show_ui(
                        ui,
                        |ui| {
                            for (o, l) in Op::ALL {
                                ui.selectable_value(&mut r.op, o, l);
                            }
                        },
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut r.value)
                            .desired_width((ui.available_width() - 44.0).max(60.0))
                            .hint_text("valeur"),
                    );
                    if icon_button(ui, t, icon::CLOSE, 11.0, false, "Retirer cette règle").clicked() {
                        remove = Some(i);
                    }
                });
            }
        });
        if let Some(i) = remove {
            rules.rules.remove(i);
        }
        if ui.button("Ajouter une règle").clicked() {
            rules.rules.push(Rule { field: Field::Artist, op: Op::Contains, value: String::new() });
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let mut limited = rules.limit.is_some();
            ui.checkbox(&mut limited, "Au plus");
            let mut n = rules.limit.unwrap_or(100);
            ui.add_enabled(limited, egui::DragValue::new(&mut n).range(1..=10_000).suffix(" titres"));
            rules.limit = limited.then_some(n);
            ui.label("Ordre");
            let order = Order::ALL.iter().find(|x| x.0 == rules.order).map_or("", |x| x.1);
            egui::ComboBox::from_id_salt("ordre").width(170.0).selected_text(order).show_ui(ui, |ui| {
                for (o, l) in Order::ALL {
                    ui.selectable_value(&mut rules.order, o, l);
                }
            });
        });
        ui.add_space(6.0);
        dim(ui, t, format!("{} pour l'instant", count_tracks(rules.evaluate(&self.snapshot).len())));
        ui.add_space(8.0);
        match buttons(ui, t, if id.is_some() { "Enregistrer" } else { "Créer" }, !name.trim().is_empty()) {
            Some(true) => {
                let r = match id {
                    Some(i) => self
                        .library
                        .update_rules(i, rules)
                        .and_then(|()| self.library.rename_playlist(i, name.trim()))
                        .map(|()| i),
                    None => self.library.create_playlist(name.trim(), Some(rules)),
                };
                if let Some(i) = self.check(r) {
                    self.reload_playlists();
                    self.go(View::Playlist(i));
                }
                false
            }
            Some(false) => false,
            None => true,
        }
    }

    // --- Égaliseur, vitesse, boucle --------------------------------------------------------

    pub fn equalizer(&mut self, ui: &mut Ui, t: &Theme) {
        let a = &mut self.config.audio;
        let before = (a.eq_on, a.eq);
        ui.horizontal(|ui| {
            ui.checkbox(&mut a.eq_on, "Activé");
            help::info(ui, t, "Égaliseur", help::EQUALIZER);
            let current = EQ_PRESETS.iter().find(|p| p.1 == a.eq).map_or("Personnalisé", |p| p.0);
            egui::ComboBox::from_id_salt("preset").selected_text(current).width(150.0).height(400.0).show_ui(
                ui,
                |ui| {
                    for (n, v) in EQ_PRESETS {
                        if ui.selectable_label(a.eq == *v, *n).clicked() {
                            a.eq = *v;
                            a.eq_on = true;
                        }
                    }
                },
            );
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.spacing_mut().slider_width = 150.0;
            for (v, f) in a.eq.iter_mut().zip(EQ_BANDS) {
                ui.vertical(|ui| {
                    ui.set_width(34.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(format!("{v:+.0}")).size(t.font_size * 0.8).color(t.text_dim));
                        let r = ui.add(
                            Slider::new(v, -12.0..=12.0).vertical().show_value(false).trailing_fill(false),
                        );
                        if r.changed() {
                            a.eq_on = true;
                        }
                        if r.double_clicked() {
                            *v = 0.0;
                        }
                        let label = if f >= 1000.0 { format!("{}k", f / 1000.0) } else { format!("{f}") };
                        ui.label(RichText::new(label).size(t.font_size * 0.8));
                    });
                });
            }
        });
        if before != (a.eq_on, a.eq) {
            self.player.set_equalizer(a.eq_on, a.eq);
        }
    }

    fn tempo(&mut self, ui: &mut Ui, t: &Theme) {
        let mut tempo = self.state.tempo;
        egui::Grid::new("tempo").num_columns(2).spacing([14.0, 10.0]).show(ui, |ui| {
            help::label(ui, t, "Vitesse", help::TEMPO);
            ui.add(Slider::new(&mut tempo.speed, 0.5..=2.0).step_by(0.01).suffix(" ×").fixed_decimals(2));
            ui.end_row();
            help::label(ui, t, "Tonalité", help::PITCH);
            ui.add_enabled(
                tempo.keep_pitch,
                Slider::new(&mut tempo.semitones, -12.0..=12.0).step_by(0.5).suffix(" demi-tons"),
            );
            ui.end_row();
            ui.label("");
            let r = ui.checkbox(&mut tempo.keep_pitch, "Garder la hauteur du son");
            help::bubble(r, "Garder la hauteur", help::KEEP_PITCH);
            ui.end_row();
        });
        if ui.button("Remettre à la normale").clicked() {
            tempo = Tempo::default();
        }
        if tempo != self.state.tempo {
            self.player.execute(Command::SetTempo(tempo));
        }
        ui.add_space(10.0);
        help::label(ui, t, "Boucle A/B", help::LOOP);
        if ui.button("Boucle et extrait… (Ctrl+B)").clicked() {
            self.dialog = Some(Dialog::Loop(Default::default()));
        }
    }

    // --- Thème ---------------------------------------------------------------------------

    fn theme_body(&mut self, ui: &mut Ui, theme: &mut Theme, before: &mut Theme) -> bool {
        let old = theme.clone();
        ui.set_width(330.0);
        ui.horizontal(|ui| {
            let l = ui.label("Nom");
            ui.add(egui::TextEdit::singleline(&mut theme.name).desired_width(f32::INFINITY))
                .labelled_by(l.id);
        });
        ui.add_space(4.0);
        egui::Grid::new("couleurs").num_columns(4).spacing([12.0, 6.0]).show(ui, |ui| {
            let colors: [(&str, &mut egui::Color32); 10] = [
                ("Fond", &mut theme.background),
                ("Surfaces", &mut theme.surface),
                ("Barre latérale", &mut theme.sidebar),
                ("Texte", &mut theme.text),
                ("Texte discret", &mut theme.text_dim),
                ("Couleur principale", &mut theme.primary),
                ("Couleur seconde", &mut theme.secondary),
                ("Accent", &mut theme.accent),
                ("Molette", &mut theme.wheel),
                ("Texte molette", &mut theme.wheel_text),
            ];
            for (i, (label, c)) in colors.into_iter().enumerate() {
                let l = ui.label(label);
                egui::color_picker::color_edit_button_srgba(ui, c, egui::color_picker::Alpha::Opaque)
                    .labelled_by(l.id);
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
        ui.add_space(4.0);
        ui.checkbox(&mut theme.dark, "Thème sombre");
        ui.horizontal(|ui| {
            ui.label("Commandes");
            for (c, l) in
                [(Controls::Rounded, "Arrondies"), (Controls::Flat, "Plates"), (Controls::Skeuo, "Relief")]
            {
                ui.selectable_value(&mut theme.controls, c, l);
            }
        });
        ui.horizontal(|ui| {
            ui.label("Police");
            for (f, l) in [(Font::Sans, "Segoe UI"), (Font::Serif, "Georgia"), (Font::Mono, "Consolas")] {
                ui.selectable_value(&mut theme.font, f, l);
            }
        });
        ui.add(
            Slider::new(&mut theme.font_size, 11.0..=20.0)
                .step_by(0.5)
                .fixed_decimals(1)
                .text("Taille du texte"),
        );
        ui.add(Slider::new(&mut theme.radius, 0.0..=20.0).step_by(1.0).fixed_decimals(0).text("Arrondi"));
        let low: Vec<_> = theme.contrasts().into_iter().filter(|c| c.1 < 4.5).map(|c| c.0).collect();
        if !low.is_empty() {
            let mut names = low;
            names.sort_unstable();
            names.dedup();
            ui.add_space(4.0);
            ui.label(RichText::new(format!("Peu lisible : {}", names.join(", "))).color(theme.secondary));
        }
        if *theme != old {
            self.theme = theme.clone();
            self.theme.apply(ui.ctx());
            self.sync_ranks();
        }
        ui.add_space(8.0);
        let mut keep = true;
        ui.horizontal(|ui| {
            if primary(ui, theme, "Enregistrer").clicked() {
                let r = self.themes.save(theme);
                if self.check(r).is_some() {
                    self.config.ui.theme = theme.name.trim().into();
                    self.info("Thème enregistré");
                    keep = false;
                }
            }
            if ui.button("Annuler").clicked() {
                self.theme = before.clone();
                self.sync_ranks();
                keep = false;
            }
            if ui.button("Exporter…").clicked() {
                let t = theme.clone();
                self.background(
                    move || {
                        let to = rfd::FileDialog::new()
                            .set_file_name(format!("{}.json", organize::sanitize(&t.name)))
                            .save_file()?;
                        Some(crate::theme::write(&t, &to))
                    },
                    |app, r| {
                        if let Some(r) = r {
                            app.check(r);
                        }
                    },
                );
            }
        });
        keep
    }

    // --- Étiquettes ----------------------------------------------------------------------

    fn tags_body(&mut self, ui: &mut Ui, t: &Theme, tracks: &[Arc<Track>], form: &mut TagForm) -> bool {
        if tracks.len() > 1 {
            dim(ui, t, "Un champ laissé tel quel n'est pas modifié.");
            ui.add_space(6.0);
        }
        egui::Grid::new("etiquettes").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
            for (label, f, short) in [
                ("Titre", &mut form.title, false),
                ("Artiste", &mut form.artist, false),
                ("Artiste de l'album", &mut form.album_artist, false),
                ("Album", &mut form.album, false),
                ("Genre", &mut form.genre, false),
                ("Année", &mut form.year, true),
                ("Piste", &mut form.track, true),
                ("Disque", &mut form.disc, true),
            ] {
                let l = ui.label(label);
                let hint = if f.mixed { "(valeurs différentes)" } else { "" };
                ui.add(egui::TextEdit::singleline(&mut f.text).hint_text(hint).desired_width(if short {
                    90.0
                } else {
                    340.0
                }))
                .labelled_by(l.id);
                ui.end_row();
            }
            ui.label("Pochette");
            ui.horizontal(|ui| {
                if ui.button("Choisir une image…").clicked()
                    && let Some(p) =
                        rfd::FileDialog::new().add_filter("Image", &["jpg", "jpeg", "png"]).pick_file()
                {
                    let r = std::fs::read(&p);
                    if let Some(bytes) = self.check(r) {
                        form.cover = Some((p, bytes));
                    }
                }
                if let Some((p, _)) = &form.cover {
                    dim(ui, t, p.file_name().unwrap_or_default().to_string_lossy());
                }
            });
            ui.end_row();
        });
        ui.add_space(12.0);
        match buttons(ui, t, "Enregistrer dans les fichiers", true) {
            Some(true) => match form.edit() {
                Err(e) => {
                    self.error(e);
                    true
                }
                Ok(e) if e == TagEdit::default() => false,
                Ok(edit) => {
                    let paths: Vec<PathBuf> = tracks.iter().map(|t| t.path.clone()).collect();
                    self.background(
                        move || {
                            paths
                                .iter()
                                .filter_map(|p| {
                                    tags::write(p, &edit).err().map(|e| format!("{} : {e}", p.display()))
                                })
                                .collect::<Vec<_>>()
                        },
                        |app, errors| {
                            match errors.first() {
                                Some(e) => app.error(format!("{} non modifié(s). {e}", errors.len())),
                                None => app.info("Informations enregistrées"),
                            }
                            app.start_scan(false);
                        },
                    );
                    false
                }
            },
            Some(false) => false,
            None => true,
        }
    }

    // --- Rangement -----------------------------------------------------------------------

    fn organize_body(&mut self, ui: &mut Ui, t: &Theme, f: &mut OrganizeForm) -> bool {
        let mut move_mode = f.root.is_some();
        ui.horizontal(|ui| {
            if ui.selectable_label(!move_mode, "Renommer sur place").clicked() && move_mode {
                move_mode = false;
                f.root = None;
                f.mask.clone_from(&self.config.library.rename_mask);
                f.stale = true;
            }
            ui.add_enabled_ui(!f.folders.is_empty(), |ui| {
                if ui.selectable_label(move_mode, "Ranger dans un dossier").clicked() && !move_mode {
                    move_mode = true;
                    f.root = f.folders.first().cloned();
                    f.mask.clone_from(&self.config.library.organize_mask);
                    f.stale = true;
                }
            });
        });
        if let Some(root) = &mut f.root {
            let before = root.clone();
            egui::ComboBox::from_id_salt("racine")
                .width(ui.available_width() - 10.0)
                .selected_text(root.display().to_string())
                .show_ui(ui, |ui| {
                    for d in &f.folders {
                        ui.selectable_value(root, d.clone(), d.display().to_string());
                    }
                });
            f.stale |= *root != before;
        }
        let r = ui.add(
            egui::TextEdit::singleline(&mut f.mask)
                .desired_width(f32::INFINITY)
                .font(egui::TextStyle::Monospace),
        );
        f.stale |= r.changed();
        dim(ui, t, "Champs : {piste} {titre} {artiste} {album} {annee} {genre}. Le signe / crée un dossier.");
        if std::mem::take(&mut f.stale) {
            f.preview = organize::plan(&f.tracks, &f.mask, f.root.as_deref()).map_err(|e| e.to_string());
        }
        ui.add_space(8.0);
        let mut count = 0;
        match &f.preview {
            Err(e) => {
                ui.label(RichText::new(e).color(t.secondary));
            }
            Ok(moves) => {
                count = moves.iter().filter(|m| m.blocked.is_none()).count();
                ui.label(format!("{count} sur {} à déplacer ou renommer", f.tracks.len()));
                ScrollArea::vertical().max_height(260.0).auto_shrink([false, true]).show_rows(
                    ui,
                    40.0,
                    moves.len(),
                    |ui, range| {
                        for m in &moves[range] {
                            let short = |p: &std::path::Path| match &f.root {
                                Some(r) => p.strip_prefix(r).unwrap_or(p).display().to_string(),
                                None => p.file_name().unwrap_or_default().to_string_lossy().into_owned(),
                            };
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.set_height(38.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(short(&m.from))
                                            .size(t.font_size * 0.88)
                                            .color(t.text_dim),
                                    )
                                    .truncate(),
                                );
                                let to = match &m.blocked {
                                    Some(why) => {
                                        RichText::new(format!("laissé en place : {why}")).color(t.secondary)
                                    }
                                    None => RichText::new(format!("→ {}", short(&m.to))),
                                };
                                ui.add(egui::Label::new(to).truncate());
                            });
                        }
                    },
                );
            }
        }
        ui.add_space(10.0);
        match buttons(ui, t, &format!("Appliquer à {count} fichiers"), count > 0) {
            Some(true) => {
                let l = &mut self.config.library;
                *(if f.root.is_some() { &mut l.organize_mask } else { &mut l.rename_mask }) = f.mask.clone();
                let moves = f.preview.clone().unwrap_or_default();
                let lib = self.library.clone();
                self.background(
                    move || organize::apply(&lib, &moves),
                    |app, r| {
                        if let Some((n, failed)) = app.check(r) {
                            app.info(format!(
                                "{n} fichiers traités. Annulation possible dans Réglages → Bibliothèque."
                            ));
                            if let Some((p, e)) = failed.first() {
                                app.error(format!("{} échecs, dont {} : {e}", failed.len(), p.display()));
                            }
                        }
                    },
                );
                false
            }
            Some(false) => false,
            None => true,
        }
    }
}

impl Dialog {
    fn width(&self) -> f32 {
        match self {
            Self::Organize(_) | Self::Smart { .. } => 660.0,
            Self::Palette { .. } => 600.0,
            Self::Tags { .. } | Self::Biography { .. } => 520.0,
            _ => 420.0,
        }
    }
}

/// Boutons du bas : `Some(true)` validé, `Some(false)` annulé.
fn buttons(ui: &mut Ui, t: &Theme, ok: &str, enabled: bool) -> Option<bool> {
    let mut out = None;
    ui.horizontal(|ui| {
        ui.add_enabled_ui(enabled, |ui| {
            if primary(ui, t, ok).clicked() {
                out = Some(true);
            }
        });
        if ui.button("Annuler").clicked() {
            out = Some(false);
        }
    });
    out
}

/// Champ unique avec validation par Entrée.
fn name_form(ui: &mut Ui, t: &Theme, text: &mut String, ok: &str) -> Option<bool> {
    let r = ui.add(egui::TextEdit::singleline(text).desired_width(f32::INFINITY));
    if ui.memory(|m| m.focused().is_none()) && !r.lost_focus() {
        r.request_focus();
    }
    let valid = !text.trim().is_empty();
    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    ui.add_space(12.0);
    let b = buttons(ui, t, ok, valid);
    if enter && valid { Some(true) } else { b }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_changed_tags_are_written() {
        let t = |title: &str, year| {
            Arc::new(Track { title: title.into(), album: "X".into(), year, ..Default::default() })
        };
        let tracks = vec![t("a", Some(1999)), t("b", Some(1999))];
        let Dialog::Tags { mut form, .. } = Dialog::tags(tracks) else { panic!() };
        assert!(form.title.mixed && !form.album.mixed);
        assert_eq!(form.edit().unwrap(), TagEdit::default());
        form.year.text = String::new();
        form.album.text = " Y ".into();
        let e = form.edit().unwrap();
        assert_eq!((e.title, e.album.as_deref(), e.year), (None, Some("Y"), Some(None)));
        form.track.text = "douze".into();
        assert!(form.edit().is_err());
    }
}
