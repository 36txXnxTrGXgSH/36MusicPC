//! Mode classique : barre latérale, liste, transport en bas, panneau « À l'écoute ».

use crate::actions::Action;
use crate::app::App;
use crate::dialogs::Dialog;
use crate::extract;
use crate::fonts::{bold, icon, icons};
use crate::help;
use crate::mini;
use crate::model::{Column, GroupKind, View, count_tracks, group_key, long_duration};
use crate::rank::{Rank, Ranks};
use crate::theme::mix;
use crate::widgets::{self, dim, icon_button, line};
use egui::{
    Align, Align2, Color32, CursorIcon, FontId, Frame, Key, Layout, Margin, Panel, Rect, RichText,
    ScrollArea, Sense, Stroke, Ui, pos2, vec2,
};
use egui_extras::{Column as Width, TableBuilder};
use m36_core::config::Density;
use m36_core::library::Track;
use m36_core::playback::queue::Repeat;
use m36_core::playback::{Command, PlaybackController};
use m36_visuals::clock;
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// Hauteur de la barre du bas : une seule ligne.
const BAR: f32 = 56.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PanelTab {
    #[default]
    Visual,
    Queue,
    Lyrics,
}

/// Liseré d'une pochette, carrée ou ronde.
pub fn edge(ui: &Ui, rect: Rect, round: bool, radius: f32, color: Color32, width: f32) {
    let line = Stroke::new(width, color);
    if round {
        let r = rect.width() * 0.46 + width * 0.5 + 1.0;
        ui.painter().circle_stroke(rect.center(), r, line);
    } else {
        let corner = egui::CornerRadius::same(radius.min(24.0) as u8);
        ui.painter().rect_stroke(rect, corner, line, egui::StrokeKind::Middle);
    }
}

/// Titres en cours de glissement.
#[derive(Clone)]
struct DragTracks {
    ids: Vec<i64>,
    label: String,
}

/// Élément de la file en cours de glissement.
#[derive(Clone, Copy)]
struct DragQueue(usize);

impl App {
    pub fn classic(&mut self, ui: &mut Ui) {
        let t = self.theme.clone();
        if self.view == View::Visual && self.fullscreen {
            self.fullscreen_visual(ui);
            return;
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) && self.dialog.is_none() && !self.vue.popup {
            if self.fullscreen {
                let ctx = ui.ctx().clone();
                self.set_fullscreen(&ctx, false);
            } else if self.view == View::Visual {
                self.back();
            }
        }
        Panel::bottom("transport")
            .exact_size(BAR)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::NONE)
            .show(ui, |ui| self.transport(ui));
        let width = ui.available_width();
        if width > 640.0 {
            Panel::left("barre")
                .default_size(220.0)
                .size_range(170.0..=340.0)
                .frame(Frame::NONE.fill(t.sidebar).inner_margin(Margin::symmetric(8, 10)))
                .show(ui, |ui| self.sidebar(ui));
        }
        if self.config.ui.now_playing
            && self.view != View::Visual
            && self.view != View::Mixer
            && width > 980.0
        {
            Panel::right("ecoute")
                .default_size(300.0)
                .size_range(230.0..=620.0)
                .frame(Frame::NONE.fill(t.sidebar).inner_margin(Margin::same(10)))
                .show(ui, |ui| self.now_panel(ui));
        }
        let margin = if self.view == View::Visual { Margin::ZERO } else { Margin::symmetric(16, 10) };
        egui::CentralPanel::default().frame(Frame::NONE.fill(t.background).inner_margin(margin)).show(
            ui,
            |ui| match self.view.clone() {
                View::Visual => self.visual_view(ui),
                View::Mixer => self.mixer(ui),
                View::Settings => self.settings(ui),
                View::Groups(k) => self.grid(ui, k),
                _ => self.list_view(ui),
            },
        );
        self.drag_label(ui);
    }

    /// Étiquette qui suit la souris pendant un glissement.
    fn drag_label(&self, ui: &Ui) {
        if let (Some(d), Some(p)) =
            (egui::DragAndDrop::payload::<DragTracks>(ui.ctx()), ui.ctx().pointer_latest_pos())
        {
            let t = &self.theme;
            let painter =
                ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("glisse")));
            let g = painter.layout_no_wrap(
                d.label.clone(),
                FontId::new(t.font_size, t.family()),
                t.on(t.primary),
            );
            let rect = Rect::from_min_size(p + vec2(14.0, 8.0), g.size() + vec2(20.0, 10.0));
            painter.rect_filled(rect, t.corner(), t.primary);
            painter.galley(rect.min + vec2(10.0, 5.0), g, Color32::WHITE);
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
    }

    // --- Barre latérale ------------------------------------------------------------------

    fn side_item(
        &mut self,
        ui: &mut Ui,
        view: &View,
        glyph: &str,
        label: &str,
        count: Option<usize>,
    ) -> egui::Response {
        let t = self.theme.clone();
        let active = self.view == *view
            || matches!((&self.view, view), (View::Group(a, _), View::Groups(b)) if a == b);
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
        let fill = if active {
            mix(t.sidebar, t.primary, if t.dark { 0.26 } else { 0.18 })
        } else if r.hovered() || r.has_focus() {
            mix(t.sidebar, t.text, 0.08)
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, t.corner(), fill);
        if r.has_focus() {
            ui.painter().rect_stroke(rect, t.corner(), Stroke::new(1.5, t.accent), egui::StrokeKind::Inside);
        }
        let color = if active { t.text } else { mix(t.text_dim, t.text, 0.55) };
        ui.painter().text(
            rect.left_center() + vec2(18.0, 0.0),
            Align2::CENTER_CENTER,
            glyph,
            icons(15.0),
            if active { t.accent } else { color },
        );
        let mut room = rect.width() - 42.0;
        if let Some(n) = count {
            let g = ui.painter().text(
                rect.right_center() - vec2(8.0, 0.0),
                Align2::RIGHT_CENTER,
                n,
                FontId::new(t.font_size * 0.82, t.family()),
                t.text_dim,
            );
            room -= g.width() + 12.0;
        }
        let font = FontId::new(t.font_size, t.family());
        widgets::line_mid(ui, pos2(rect.left() + 36.0, rect.center().y), room, label, font, color);
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, active, label));
        match view {
            _ if !r.clicked() => {}
            View::Game => self.toggle_game(),
            _ => self.go(view.clone()),
        }
        r
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        let t = self.theme.clone();
        ui.spacing_mut().item_spacing.y = 2.0;
        // Les réglages restent en bas, quelle que soit la longueur des playlists.
        Panel::bottom("barre-bas").resizable(false).show_separator_line(false).frame(Frame::NONE).show(
            ui,
            |ui| {
                let left = self.analysis.remaining.load(Ordering::Relaxed);
                if self.loading.since.is_some() {
                    let (done, total) =
                        (self.scan.done.load(Ordering::Relaxed), self.scan.total.load(Ordering::Relaxed));
                    ui.add_space(6.0);
                    dim(ui, &t, format!("Analyse des dossiers : {done} / {total}"));
                    ui.add(egui::ProgressBar::new(done as f32 / total.max(1) as f32).desired_height(5.0));
                    ui.add_space(4.0);
                } else if left > 0 && self.config.library.analyze {
                    dim(ui, &t, format!("Étude du son : {left} restants")).on_hover_text(
                        "Tempo, énergie et volume de chaque titre, calculés doucement en arrière-plan",
                    );
                    ui.add_space(4.0);
                }
                self.side_item(ui, &View::Mixer, icon::MIXER, "Table de mixage", None);
                self.side_item(ui, &View::Game, icon::GAME, "Jeux", None);
                self.side_item(ui, &View::Settings, icon::SETTINGS, "Réglages", None);
            },
        );
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let s = self.snapshot.clone();
            let head = |ui: &mut Ui, text: &str| {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.label(RichText::new(text).font(bold(t.font_size * 0.86)).color(t.text_dim));
                });
                ui.add_space(2.0);
            };
            head(ui, "Bibliothèque");
            self.side_item(ui, &View::Groups(GroupKind::Album), icon::ALBUM, "Albums", None);
            self.side_item(ui, &View::Groups(GroupKind::Artist), icon::ARTIST, "Artistes", None);
            self.side_item(ui, &View::Tracks, icon::TITLE, "Titres", Some(s.tracks.len()));
            self.side_item(ui, &View::Groups(GroupKind::Genre), icon::GENRE, "Genres", None);
            self.side_item(ui, &View::Groups(GroupKind::Year), icon::YEAR, "Années", None);
            head(ui, "Pour vous");
            let fav = self.side_item(ui, &View::Favorites, icon::HEART, "Favoris", None);
            if let Some(d) = fav.dnd_release_payload::<DragTracks>() {
                self.set_favorite(&d.ids, true);
                self.info(format!("{} dans les favoris", count_tracks(d.ids.len())));
            }
            self.side_item(ui, &View::Played, icon::HISTORY, "Écoutés récemment", None);
            self.side_item(ui, &View::Added, icon::ADDED, "Ajoutés récemment", None);
            self.side_item(ui, &View::Rare, icon::RARE, "Peu écoutés", None);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(RichText::new("Playlists").font(bold(t.font_size * 0.86)).color(t.text_dim));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let r = icon_button(ui, &t, icon::ADD, 12.0, false, "Nouvelle playlist");
                    egui::Popup::menu(&r).show(|ui| {
                        if ui.button("Nouvelle playlist").clicked() {
                            self.dialog = Some(Dialog::new_playlist(Vec::new()));
                        }
                        if ui.button("Nouvelle playlist intelligente").clicked() {
                            self.dialog = Some(Dialog::smart(None, "", Default::default()));
                        }
                        if ui.button("Importer un fichier M3U…").clicked() {
                            self.import_playlist();
                        }
                    });
                });
            });
            for p in self.playlists.clone() {
                let glyph = if p.rules.is_some() { icon::SMART } else { icon::PLAYLIST };
                let count = p.rules.is_none().then_some(p.count);
                let r = self.side_item(ui, &View::Playlist(p.id), glyph, &p.name, count);
                if p.rules.is_none() {
                    if r.dnd_hover_payload::<DragTracks>().is_some() {
                        ui.painter().rect_stroke(
                            r.rect,
                            t.corner(),
                            Stroke::new(1.5, t.accent),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if let Some(d) = r.dnd_release_payload::<DragTracks>() {
                        self.add_to_playlist(p.id, &p.name, &d.ids);
                    }
                }
                r.context_menu(|ui| self.playlist_menu(ui, &p));
            }
        });
    }

    fn playlist_menu(&mut self, ui: &mut Ui, p: &m36_core::library::playlists::Playlist) {
        let view = View::Playlist(p.id);
        if ui.button("Lire").clicked() {
            let ids = self.tracks_of(&view).iter().map(|t| t.id).collect();
            self.player.execute(Command::PlayTracks { ids, start: 0 });
        }
        if ui.button("Lecture aléatoire").clicked() {
            let ids = self.tracks_of(&view).iter().map(|t| t.id).collect();
            self.player.execute(Command::ShuffleTracks(ids));
        }
        ui.separator();
        if let Some(r) = &p.rules
            && ui.button("Modifier les règles…").clicked()
        {
            self.dialog = Some(Dialog::smart(Some(p.id), &p.name, r.clone()));
        }
        if ui.button("Renommer…").clicked() {
            self.dialog = Some(Dialog::RenamePlaylist { id: p.id, name: p.name.clone() });
        }
        if ui.button("Exporter en M3U…").clicked() {
            let ids = self.tracks_of(&view).iter().map(|t| t.id).collect();
            self.export_playlist(&p.name, ids);
        }
        if ui.button("Supprimer…").clicked() {
            self.dialog = Some(Dialog::DeletePlaylist { id: p.id, name: p.name.clone() });
        }
    }

    pub fn add_to_playlist(&mut self, id: i64, name: &str, ids: &[i64]) {
        let r = self.library.add_to_playlist(id, ids);
        if self.check(r).is_some() {
            self.reload_playlists();
            self.info(format!("{} dans « {name} »", count_tracks(ids.len())));
        }
    }

    // --- En-tête commun ------------------------------------------------------------------

    pub fn top_bar(&mut self, ui: &mut Ui, title: &str, subtitle: &str) {
        let t = self.theme.clone();
        ui.horizontal(|ui| {
            ui.set_height(38.0);
            if !self.history.is_empty() && icon_button(ui, &t, icon::BACK, 14.0, false, "Retour").clicked() {
                self.back();
            }
            let right = 330.0f32.min(ui.available_width() * 0.6);
            let room = (ui.available_width() - right).max(60.0);
            let size = t.font_size * 1.5;
            let (rect, _) = ui.allocate_exact_size(vec2(room, 38.0), Sense::hover());
            let w =
                widgets::line_mid(ui, pos2(rect.left(), rect.center().y), room, title, bold(size), t.text);
            widgets::line_mid(
                ui,
                pos2(rect.left() + w + 12.0, rect.center().y + 3.0),
                room - w - 12.0,
                subtitle,
                FontId::new(t.font_size * 0.92, t.family()),
                t.text_dim,
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let v = self.assistant.view();
                if icon_button(ui, &t, icon::MIC, 15.0, v.listening, "Parler à l'assistant (F9)").clicked() {
                    self.assistant.listen(false);
                }
                let edit = egui::TextEdit::singleline(&mut self.search)
                    .hint_text("Rechercher (Ctrl+F)")
                    .desired_width((ui.available_width() - 12.0).min(280.0));
                let r = ui.add(edit);
                if std::mem::take(&mut self.focus_search) {
                    r.request_focus();
                }
                if r.changed() && !self.view.is_list() && !self.search.is_empty() {
                    // Chercher depuis une grille passe à la liste des titres sans perdre la saisie.
                    let q = std::mem::take(&mut self.search);
                    self.go(View::Tracks);
                    self.search = q;
                    self.focus_search = true;
                }
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !self.search.is_empty() {
                    self.refresh_list();
                    if !self.list.rows.is_empty() {
                        self.play_list_from(0);
                    }
                }
                // egui retire le focus dès l'appui sur Échap.
                if (r.has_focus() || r.lost_focus()) && ui.input(|i| i.key_pressed(Key::Escape)) {
                    self.search.clear();
                }
            });
        });
    }

    // --- Grille d'albums, d'artistes, de genres et d'années -------------------------------

    fn grid(&mut self, ui: &mut Ui, kind: GroupKind) {
        let t = self.theme.clone();
        let ranks = self.ranks;
        let groups = self.groups_of(kind);
        let name = match kind {
            GroupKind::Album => "Albums",
            GroupKind::Artist => "Artistes",
            GroupKind::Genre => "Genres",
            GroupKind::Year => "Années",
        };
        self.top_bar(ui, name, &format!("{}", groups.len()));
        ui.add_space(6.0);
        if groups.is_empty() {
            self.welcome(ui);
            return;
        }
        let wanted = match self.config.ui.density {
            Density::Compact => 128.0,
            Density::Normal => 160.0,
            Density::Airy => 200.0,
        };
        let gap = 16.0;
        let width = ui.available_width() - 14.0;
        let columns = ((width + gap) / (wanted + gap)).floor().max(1.0);
        let side = (width - gap * (columns - 1.0)) / columns;
        let columns = columns as usize;
        let height = side + t.font_size * 3.4;
        let rows = groups.len().div_ceil(columns);
        ui.spacing_mut().item_spacing = vec2(gap, gap);
        ScrollArea::vertical().auto_shrink(false).show_rows(ui, height, rows, |ui, range| {
            for row in range {
                ui.horizontal(|ui| {
                    for g in groups.iter().skip(row * columns).take(columns) {
                        let (rect, r) = ui.allocate_exact_size(vec2(side, height), Sense::click_and_drag());
                        if !ui.is_rect_visible(rect) {
                            continue;
                        }
                        let round = kind == GroupKind::Artist;
                        let art = Rect::from_min_size(rect.min, vec2(side, side));
                        let hot = r.hovered() || r.has_focus();
                        if hot {
                            ui.painter().rect_filled(rect.expand(6.0), t.corner(), t.hover());
                        }
                        let cover = self.covers.get(g.cover.as_deref(), false);
                        if round {
                            // Pochette ronde pour distinguer un artiste d'un album.
                            let c = art.shrink(side * 0.04);
                            let img =
                                cover.map(|c| (c.texture, m36_visuals::cover_uv(vec2(1.0, 1.0), c.size)));
                            match img {
                                Some((tex, uv)) => disc(ui, c, tex, uv),
                                None => {
                                    ui.painter().circle_filled(
                                        c.center(),
                                        c.width() / 2.0,
                                        mix(t.surface, t.primary, 0.18),
                                    );
                                    ui.painter().text(
                                        c.center(),
                                        Align2::CENTER_CENTER,
                                        icon::ARTIST,
                                        icons(side * 0.3),
                                        mix(t.surface, t.primary, 0.7),
                                    );
                                }
                            }
                        } else {
                            widgets::cover(ui, &t, art, cover, t.radius);
                        }
                        // Liseré de la qualité, quand tous les titres se valent.
                        if let Some(c) = ranks.edge(g.rank) {
                            edge(ui, art, round, t.radius, c, 2.0);
                        }
                        let button =
                            Rect::from_center_size(art.right_bottom() - vec2(28.0, 28.0), vec2(40.0, 40.0));
                        let mut played = false;
                        if hot {
                            let mut b = ui.new_child(egui::UiBuilder::new().max_rect(button));
                            played =
                                widgets::play_button(&mut b, &t, false, 40.0).on_hover_text("Lire").clicked();
                        }
                        line(
                            ui,
                            pos2(rect.left(), art.bottom() + 7.0),
                            side,
                            &g.title,
                            FontId::new(t.font_size, t.family()),
                            ranks.or(g.rank, t.text),
                        );
                        line(
                            ui,
                            pos2(rect.left(), art.bottom() + 9.0 + t.font_size * 1.35),
                            side,
                            &g.subtitle,
                            FontId::new(t.font_size * 0.88, t.family()),
                            t.text_dim,
                        );
                        r.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::Role::Button,
                                true,
                                format!("{}, {}", g.title, g.subtitle),
                            )
                        });
                        let r = match g.rank.filter(|_| self.config.ui.quality_colors) {
                            Some(q) => r.on_hover_text(format!("Qualité : {}", q.name().to_lowercase())),
                            None => r,
                        };
                        if r.drag_started() {
                            r.dnd_set_drag_payload(DragTracks {
                                ids: g.tracks.clone(),
                                label: format!("{} · {}", g.title, count_tracks(g.tracks.len())),
                            });
                        }
                        if played {
                            self.player.execute(Command::PlayTracks { ids: g.tracks.clone(), start: 0 });
                        } else if r.clicked() {
                            self.go(View::Group(kind, g.key.clone()));
                        }
                        r.context_menu(|ui| {
                            let tracks: Vec<_> =
                                g.tracks.iter().filter_map(|i| self.snapshot.get(*i).cloned()).collect();
                            self.tracks_menu(ui, &tracks, None);
                        });
                    }
                });
            }
        });
    }

    fn welcome(&mut self, ui: &mut Ui) {
        let t = self.theme.clone();
        ui.add_space(ui.available_height() * 0.22);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(icon::ALBUM).font(icons(56.0)).color(t.accent));
            ui.add_space(10.0);
            widgets::heading(ui, "Ajoutez votre musique");
            dim(ui, &t, "Choisissez un dossier : 36MusicPC le parcourt et le tient à jour. Vos fichiers ne sont pas modifiés.");
            ui.add_space(12.0);
            if widgets::primary(ui, &t, "Choisir un dossier…").clicked() {
                self.pick_folder();
            }
            let music = std::env::var_os("USERPROFILE").map(|p| std::path::PathBuf::from(p).join("Music"));
            if let Some(m) = music.filter(|m| m.is_dir())
                && ui.button("Utiliser le dossier Musique de Windows").clicked()
            {
                self.add_folder(&m);
            }
        });
    }

    // --- Liste de titres -----------------------------------------------------------------

    fn list_header(&mut self, ui: &mut Ui) {
        let t = self.theme.clone();
        let view = self.view.clone();
        let summary =
            format!("{} · {}", count_tracks(self.list.rows.len()), long_duration(self.list.total_secs));
        let first = self.list.rows.first().cloned();
        let playlist = match &view {
            View::Playlist(id) => self.playlists.iter().find(|p| p.id == *id).cloned(),
            _ => None,
        };
        let (title, detail) = match &view {
            View::Tracks => ("Titres".to_string(), String::new()),
            View::Favorites => ("Favoris".into(), String::new()),
            View::Played => ("Écoutés récemment".into(), String::new()),
            View::Added => ("Ajoutés récemment".into(), String::new()),
            View::Rare => ("Peu écoutés".into(), String::new()),
            View::Duplicates => ("Doublons".into(), String::new()),
            View::Similar(id) => (
                "Titres proches".into(),
                self.snapshot.get(*id).map(|x| format!("de « {} »", x.title)).unwrap_or_default(),
            ),
            View::Playlist(_) => {
                (playlist.as_ref().map(|p| p.name.clone()).unwrap_or_default(), String::new())
            }
            View::Group(k, key) => {
                let g = self.groups_of(*k).iter().find(|g| g.key == *key).cloned();
                g.map(|g| (g.title, if *k == GroupKind::Album { g.subtitle } else { String::new() }))
                    .unwrap_or_default()
            }
            _ => Default::default(),
        };
        if let View::Group(kind, _) = &view {
            self.top_bar(ui, "", "");
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(132.0, 132.0), Sense::hover());
                let c = self.list.rows.iter().find_map(|x| x.cover.clone());
                let c = self.covers.get(c.as_deref(), true);
                widgets::cover(ui, &t, rect, c, t.radius);
                let rank = Rank::shared(self.list.rows.iter().map(|x| x.as_ref()));
                if let Some(c) = self.ranks.edge(rank) {
                    edge(ui, rect, false, t.radius, c, 2.0);
                }
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.add_space(6.0);
                    ui.add(egui::Label::new(RichText::new(&title).font(bold(t.font_size * 1.9))).truncate());
                    if *kind == GroupKind::Album
                        && let Some(f) = &first
                    {
                        if ui.link(RichText::new(&detail).size(t.font_size * 1.1).color(t.accent)).clicked() {
                            self.go(View::Group(GroupKind::Artist, group_key(GroupKind::Artist, f)));
                        }
                        let extra: Vec<String> = [
                            f.year.map(|y| y.to_string()),
                            (!f.genre.is_empty()).then(|| f.genre.clone()),
                            Some(summary.clone()),
                        ]
                        .into_iter()
                        .flatten()
                        .collect();
                        dim(ui, &t, extra.join(" · "));
                    } else {
                        dim(ui, &t, &summary);
                    }
                    ui.add_space(6.0);
                    self.play_buttons(ui);
                });
            });
        } else {
            self.top_bar(
                ui,
                &title,
                &[detail, summary].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" · "),
            );
            ui.horizontal(|ui| {
                self.play_buttons(ui);
                if let Some(p) = &playlist
                    && let Some(r) = &p.rules
                    && ui.button("Modifier les règles…").clicked()
                {
                    self.dialog = Some(Dialog::smart(Some(p.id), &p.name, r.clone()));
                }
                if view == View::Duplicates {
                    dim(ui, &t, "Même artiste, même titre, même durée. Rien n'est supprimé.");
                }
            });
        }
        ui.add_space(6.0);
    }

    fn play_buttons(&mut self, ui: &mut Ui) {
        let t = self.theme.clone();
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!self.list.rows.is_empty(), |ui| {
                if widgets::primary(ui, &t, "Lire").clicked() {
                    self.play_list_from(0);
                }
                if ui.button("Lecture aléatoire").clicked() {
                    self.player.execute(Command::ShuffleTracks(self.list.ids()));
                }
            });
        });
    }

    fn list_view(&mut self, ui: &mut Ui) {
        self.refresh_list();
        self.list_header(ui);
        let t = self.theme.clone();
        if self.list.rows.is_empty() {
            if self.snapshot.tracks.is_empty() {
                self.welcome(ui);
                return;
            }
            ui.add_space(50.0);
            ui.vertical_centered(|ui| {
                let text = match &self.view {
                    _ if !self.search.is_empty() => "Aucun titre ne correspond à cette recherche.",
                    View::Playlist(_) => {
                        "Cette playlist est vide. Glissez-y des titres, ou faites un clic droit sur un titre."
                    }
                    View::Favorites => "Cliquez sur le cœur d'un titre pour le retrouver ici.",
                    View::Similar(_) => "Ce titre n'est pas encore étudié. Réessayez un peu plus tard.",
                    _ => "Rien à montrer pour l'instant.",
                };
                dim(ui, &t, text);
                // La recherche porte sur la vue ouverte : proposer d'élargir.
                if !self.search.is_empty() && self.view != View::Tracks {
                    ui.add_space(8.0);
                    if ui.button("Chercher dans toute la bibliothèque").clicked() {
                        let q = std::mem::take(&mut self.search);
                        self.go(View::Tracks);
                        self.search = q;
                    }
                }
            });
            return;
        }
        self.list_keys(ui);
        let height = match self.config.ui.density {
            Density::Compact => t.font_size * 1.65,
            Density::Normal => t.font_size * 2.15,
            Density::Airy => t.font_size * 2.9,
        };
        let width = ui.available_width();
        let columns: Vec<Column> = Column::ALL.into_iter().filter(|c| width >= c.min_list_width()).collect();
        let ranks = self.ranks;
        let rows = std::mem::take(&mut self.list.rows);
        let current = self.state.track.as_ref().map(|x| x.id);
        let mut events = Vec::new();
        let scroll = self.list.scroll_to.take();
        ui.scope(|ui| {
            ui.visuals_mut().selection.bg_fill = t.selected();
            ui.visuals_mut().selection.stroke.color = t.text;
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut table = TableBuilder::new(ui)
                // Une largeur différente garde ses propres réglages de colonnes.
                .id_salt(("titres", columns.len()))
                .sense(Sense::click_and_drag())
                .striped(false)
                .auto_shrink(false)
                .cell_layout(Layout::left_to_right(Align::Center));
            for c in &columns {
                table = table.column(match c {
                    Column::Number => Width::exact(44.0),
                    Column::Title => Width::remainder().at_least(140.0).clip(true),
                    Column::Artist | Column::Album => {
                        Width::initial(width * 0.19).at_least(80.0).clip(true).resizable(true)
                    }
                    Column::Genre => Width::initial(110.0).at_least(50.0).clip(true).resizable(true),
                    Column::Duration => Width::exact(66.0),
                    Column::Year => Width::exact(62.0),
                    Column::Plays => Width::exact(72.0),
                    Column::Rating => Width::exact(96.0),
                    Column::Quality => Width::initial(170.0).at_least(80.0).clip(true).resizable(true),
                });
            }
            if let Some(i) = scroll {
                table = table.scroll_to_row(i, None);
            }
            table
                .header(28.0, |mut h| {
                    for c in &columns {
                        h.col(|ui| {
                            let order = self.list.sort.iter().position(|(x, _)| x == c);
                            let mut label = c.label().to_string();
                            if let Some(i) = order {
                                label.push_str(if self.list.sort[i].1 { " ▾" } else { " ▴" });
                                if self.list.sort.len() > 1 {
                                    label.push_str(&format!(" {}", i + 1));
                                }
                            }
                            let color = if order.is_some() { t.accent } else { t.text_dim };
                            let r = ui.add(
                                egui::Label::new(RichText::new(label).size(t.font_size * 0.88).color(color))
                                    .sense(Sense::click())
                                    .truncate(),
                            );
                            let r = r
                                .on_hover_text("Trier. Maj+clic ajoute un critère.")
                                .on_hover_cursor(CursorIcon::PointingHand);
                            if r.clicked() {
                                events.push(Event::Sort(*c, ui.input(|i| i.modifiers.shift)));
                            }
                        });
                    }
                })
                .body(|body| {
                    body.rows(height, rows.len(), |mut row| {
                        let i = row.index();
                        let track = &rows[i];
                        let playing = current == Some(track.id);
                        row.set_selected(self.list.selected.contains(&track.id));
                        for c in &columns {
                            row.col(|ui| {
                                cell(ui, (&t, &ranks), *c, track, (playing, self.state.playing), &mut events)
                            });
                        }
                        let r = row.response();
                        if r.clicked() || r.secondary_clicked() || r.drag_started() {
                            events.push(Event::Row(i, r.clicked()));
                        }
                        if r.double_clicked() {
                            events.push(Event::Play(i));
                        }
                        if r.drag_started() {
                            // Glisser un titre hors sélection n'emporte que lui.
                            let ids = if self.list.selected.contains(&track.id) {
                                rows.iter()
                                    .filter(|x| self.list.selected.contains(&x.id))
                                    .map(|x| x.id)
                                    .collect()
                            } else {
                                vec![track.id]
                            };
                            let label =
                                if ids.len() == 1 { track.title.clone() } else { count_tracks(ids.len()) };
                            r.dnd_set_drag_payload(DragTracks { ids, label });
                        }
                        if self.can_reorder() && r.dnd_hover_payload::<DragTracks>().is_some() {
                            events.push(Event::Hover(r.rect));
                        }
                        if self.can_reorder()
                            && let Some(d) = r.dnd_release_payload::<DragTracks>()
                        {
                            events.push(Event::Drop(i, d.ids.clone()));
                        }
                        r.context_menu(|ui| {
                            let sel: Vec<_> = if self.list.selected.contains(&track.id) {
                                rows.iter().filter(|x| self.list.selected.contains(&x.id)).cloned().collect()
                            } else {
                                vec![track.clone()]
                            };
                            let from = match self.view {
                                View::Playlist(id)
                                    if self.playlists.iter().any(|p| p.id == id && p.rules.is_none()) =>
                                {
                                    Some(id)
                                }
                                _ => None,
                            };
                            self.tracks_menu(ui, &sel, from);
                        });
                    });
                });
        });
        // Une action du menu a pu changer de vue : la liste d'origine n'est rendue que si elle l'attend.
        if self.list.rows.is_empty() && self.list.key.is_some() {
            self.list.rows = rows;
        }
        let m = ui.input(|i| i.modifiers);
        for e in events {
            match e {
                Event::Sort(c, add) => self.list.click_header(c, add),
                Event::Row(i, clicked) => {
                    let inside = self.list.rows.get(i).is_some_and(|x| self.list.selected.contains(&x.id));
                    if clicked || !inside {
                        self.list.click(i, m.command && clicked, m.shift && clicked);
                    }
                }
                Event::Play(i) => self.play_list_from(i),
                Event::Favorite(id, on) => self.set_favorite(&[id], on),
                Event::Rate(id, n) => {
                    let r = self.library.set_rating(id, n);
                    self.check(r);
                }
                Event::Hover(r) => {
                    ui.painter().hline(r.x_range(), r.top(), Stroke::new(2.0, t.accent));
                }
                Event::Drop(i, ids) => self.reorder_playlist(i, &ids),
            }
        }
    }

    /// L'ordre d'une playlist se change à la souris, sans tri ni recherche en cours.
    fn can_reorder(&self) -> bool {
        self.list.sort.is_empty()
            && self.search.is_empty()
            && matches!(self.view, View::Playlist(id) if self.playlists.iter().any(|p| p.id == id && p.rules.is_none()))
    }

    fn reorder_playlist(&mut self, before: usize, moved: &[i64]) {
        let View::Playlist(id) = self.view else { return };
        let ids = self.list.ids();
        let keep = |v: &[i64]| v.iter().copied().filter(|x| !moved.contains(x)).collect::<Vec<_>>();
        let mut order = keep(&ids[..before]);
        order.extend(moved.iter().filter(|x| ids.contains(x)));
        order.extend(keep(&ids[before..]));
        let r = self.library.set_playlist_tracks(id, &order);
        self.check(r);
        self.reload_playlists();
    }

    fn list_keys(&mut self, ui: &Ui) {
        if ui.ctx().egui_wants_keyboard_input() || self.dialog.is_some() {
            return;
        }
        let (up, down, page_up, page_down, enter, delete, all, shift) = ui.input_mut(|i| {
            let shift = i.modifiers.shift;
            let bare = !i.modifiers.command;
            (
                bare && i.key_pressed(Key::ArrowUp),
                bare && i.key_pressed(Key::ArrowDown),
                i.key_pressed(Key::PageUp),
                i.key_pressed(Key::PageDown),
                i.key_pressed(Key::Enter),
                i.key_pressed(Key::Delete),
                i.consume_key(egui::Modifiers::COMMAND, Key::A),
                shift,
            )
        });
        for (on, d) in [(up, -1), (down, 1), (page_up, -15), (page_down, 15)] {
            if on {
                self.list.step(d, shift);
            }
        }
        if enter && let Some(i) = self.list.cursor {
            self.play_list_from(i);
        }
        if all {
            self.list.selected = self.list.rows.iter().map(|t| t.id).collect();
        }
        if delete && let View::Playlist(id) = self.view {
            let ids: Vec<i64> = self.list.selected.iter().copied().collect();
            self.remove_from_playlist(id, &ids);
        }
    }

    fn remove_from_playlist(&mut self, id: i64, ids: &[i64]) {
        if !self.playlists.iter().any(|p| p.id == id && p.rules.is_none()) {
            return;
        }
        let r = self.library.playlist_tracks(id);
        if let Some(all) = self.check(r) {
            let keep: Vec<i64> = all.into_iter().filter(|x| !ids.contains(x)).collect();
            let r = self.library.set_playlist_tracks(id, &keep);
            self.check(r);
            self.reload_playlists();
        }
    }

    /// Menu du clic droit sur un ou plusieurs titres.
    pub fn tracks_menu(&mut self, ui: &mut Ui, tracks: &[Arc<Track>], playlist: Option<i64>) {
        let Some(first) = tracks.first().cloned() else { return };
        let ids = || tracks.iter().map(|t| t.id).collect::<Vec<_>>();
        ui.set_min_width(230.0);
        if ui.button("Lire").clicked() {
            self.player.execute(Command::PlayTracks { ids: ids(), start: 0 });
        }
        if ui.button("Lire ensuite").clicked() {
            self.player.execute(Command::PlayNext(ids()));
        }
        if ui.button("Ajouter à la file").clicked() {
            self.player.execute(Command::Enqueue(ids()));
        }
        ui.menu_button("Ajouter à une playlist", |ui| {
            if ui.button("Nouvelle playlist…").clicked() {
                self.dialog = Some(Dialog::new_playlist(ids()));
            }
            ui.separator();
            ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for p in self.playlists.clone().iter().filter(|p| p.rules.is_none()) {
                    if ui.button(&p.name).clicked() {
                        self.add_to_playlist(p.id, &p.name, &ids());
                    }
                }
            });
        });
        if let Some(id) = playlist
            && ui.button("Retirer de la playlist").clicked()
        {
            self.remove_from_playlist(id, &ids());
        }
        ui.separator();
        let all_favorite = tracks.iter().all(|t| t.favorite);
        if ui.button(if all_favorite { "Retirer des favoris" } else { "Ajouter aux favoris" }).clicked() {
            self.set_favorite(&ids(), !all_favorite);
        }
        ui.menu_button("Note", |ui| {
            for n in 0..=5u8 {
                let label = if n == 0 { "Sans note".to_string() } else { "★".repeat(n.into()) };
                if ui.button(label).clicked() {
                    for id in ids() {
                        let r = self.library.set_rating(id, n);
                        self.check(r);
                    }
                }
            }
        });
        if tracks.len() == 1 {
            if ui.button("Titres proches").clicked() {
                self.go(View::Similar(first.id));
            }
            ui.menu_button("Aller à", |ui| {
                if ui.button("Album").clicked() {
                    self.go(View::Group(GroupKind::Album, group_key(GroupKind::Album, &first)));
                }
                if ui.button("Artiste").clicked() {
                    self.go(View::Group(GroupKind::Artist, group_key(GroupKind::Artist, &first)));
                }
            });
            ui.menu_button("Charger sur une platine", |ui| {
                for d in 0..m36_core::playback::dj::DJ_DECKS {
                    if ui.button(format!("Platine {}", d + 1)).clicked() {
                        self.load_deck(d, first.clone());
                    }
                }
            });
        }
        ui.separator();
        if ui.button("Modifier les informations…").clicked() {
            self.dialog = Some(Dialog::tags(tracks.to_vec()));
        }
        if ui.button("Renommer ou ranger les fichiers…").clicked() {
            self.dialog = Some(Dialog::organize(self, tracks.to_vec()));
        }
        if tracks.len() == 1 {
            if ui.button("Notes sur l'artiste…").clicked() {
                self.dialog = Some(Dialog::biography(self, first.album_owner()));
            }
            if ui.button("Montrer dans l'Explorateur").clicked() {
                show_in_explorer(&first.path);
            }
        }
    }

    // --- Transport -----------------------------------------------------------------------

    /// Tout sur une ligne : pochette et titre, commandes, temps, volume, puis le reste sous « … ».
    fn transport(&mut self, ui: &mut Ui) {
        let t = self.theme.clone();
        let rect = ui.max_rect();
        widgets::bar_background(ui, &t, rect);
        ui.painter().hline(rect.x_range(), rect.top(), Stroke::new(1.0, t.line()));
        let s = self.state.clone();
        let width = rect.width();
        // Quand la place manque : le titre raccourcit, puis le cœur et l'ordre de lecture s'effacent.
        let (full, tight) = (width > 760.0, width < 620.0);
        let mut x = rect.left() + 8.0;

        let art = mini::centered(x, rect, vec2(40.0, 40.0));
        let cover = s.track.as_ref().and_then(|x| self.covers.track(x, false));
        widgets::cover(ui, &t, art, cover, t.radius * 0.6);
        let open = ui.interact(art, ui.scope_id().with("mini"), Sense::click());
        open.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Mini lecteur"));
        let open = open.on_hover_text("Mini lecteur (Ctrl+M)");
        let ctx = ui.ctx().clone();
        if open.clicked() {
            self.perform(&ctx, Action::MiniPlayer);
        }
        open.context_menu(|ui| {
            for (name, key, action) in [
                ("Mini lecteur", "Ctrl+M", Action::MiniPlayer),
                ("Afficher le visualiseur", "F", Action::ToggleVisual),
            ] {
                if ui.add(egui::Button::new(name).shortcut_text(key)).clicked() {
                    self.perform(&ctx, action);
                    ui.close();
                }
            }
        });
        x = art.right() + 10.0;
        let (title, artist) = match (&s.track, &s.stream) {
            (Some(x), _) => (x.title.clone(), x.artist.clone()),
            (None, Some(u)) => ("Flux local".into(), u.clone()),
            _ => ("36MusicPC".into(), "Rien en lecture".into()),
        };
        let heart = full && s.track.is_some();
        let room = if tight { 74.0 } else { (width * 0.17).clamp(100.0, 250.0) };
        let color = self.ranks.or(s.track.as_ref().map(|t| Rank::of(t)), t.text);
        let top = rect.center().y - t.font_size * 1.32;
        line(ui, pos2(x, top), room, &title, bold(t.font_size), color);
        let small = FontId::new(t.font_size * 0.88, t.family());
        line(ui, pos2(x, top + t.font_size * 1.36), room, &artist, small, t.text_dim);
        if s.track.is_some() || s.stream.is_some() {
            let zone = Rect::from_min_size(pos2(x, rect.top() + 6.0), vec2(room, BAR - 12.0));
            let r = ui.interact(zone, ui.scope_id().with("qualite"), Sense::hover());
            let text = format!("{}\n\n{}", s.info.quality(), help::quality(&s.info.codec, s.info.lossless));
            help::bubble(r, &title, &text);
        }
        x += room + 6.0;
        let left = Rect::from_min_max(pos2(x, rect.top()), pos2(rect.right() - 6.0, rect.bottom()));
        let middle = Layout::left_to_right(Align::Center);
        let mut row = ui.new_child(egui::UiBuilder::new().max_rect(left).layout(middle));
        row.spacing_mut().item_spacing.x = 3.0;
        self.transport_row(&mut row, heart, full, tight);
    }

    fn transport_row(&mut self, ui: &mut Ui, heart: bool, full: bool, tight: bool) {
        let t = self.theme.clone();
        let s = self.state.clone();
        let player = self.player.clone();
        let ctx = ui.ctx().clone();
        let end = ui.max_rect().right();
        if heart && let Some(x) = &s.track {
            let (g, h) = if x.favorite {
                (icon::HEART_ON, "Retirer des favoris")
            } else {
                (icon::HEART, "Ajouter aux favoris")
            };
            if icon_button(ui, &t, g, 14.0, x.favorite, h).clicked() {
                self.set_favorite(&[x.id], !x.favorite);
            }
        }
        if full && icon_button(ui, &t, icon::SHUFFLE, 14.0, s.shuffle, "Lecture aléatoire").clicked() {
            player.execute(Command::SetShuffle(!s.shuffle));
        }
        if icon_button(ui, &t, icon::PREVIOUS, 16.0, false, "Titre précédent (Ctrl+←)").clicked() {
            player.execute(Command::Previous);
        }
        if widgets::play_button(ui, &t, s.playing, 38.0).clicked() {
            player.execute(Command::Toggle);
        }
        if icon_button(ui, &t, icon::NEXT, 16.0, false, "Titre suivant (Ctrl+→)").clicked() {
            player.execute(Command::Next);
        }
        let (g, help) = match s.repeat {
            Repeat::Off => (icon::REPEAT, "Répétition : non"),
            Repeat::All => (icon::REPEAT, "Répétition : toute la file"),
            Repeat::One => (icon::REPEAT_ONE, "Répétition : ce titre"),
        };
        if full && icon_button(ui, &t, g, 14.0, s.repeat != Repeat::Off, help).clicked() {
            self.perform(&ctx, Action::CycleRepeat);
        }
        // À droite : volume, panneau et « … ». La ligne de temps prend tout le reste.
        let slide = if tight { 48.0 } else { 84.0 };
        // Fenêtre étroite : le panneau n'y tient pas et le temps écoulé cède sa place à la ligne de temps.
        let buttons = if tight { 2.0 } else { 3.0 };
        let right = slide + buttons * 28.5 + (buttons + 1.0) * 3.0 + 6.0;
        let clock_ = if tight { 40.0 } else { 46.0 };
        let font = FontId::new(t.font_size * 0.84, egui::FontFamily::Monospace);
        let time = |ui: &mut Ui, v: f64, align| {
            let (r, _) = ui.allocate_exact_size(vec2(clock_, 24.0), Sense::hover());
            let at = if align == Align2::RIGHT_CENTER { r.right_center() } else { r.left_center() };
            ui.painter().text(at, align, clock(v), font.clone(), t.text_dim);
        };
        if !tight {
            time(ui, s.position, Align2::RIGHT_CENTER);
        }
        let bar = (end - ui.cursor().left() - right - clock_ - 6.0).max(30.0);
        let (rect, _) = ui.allocate_exact_size(vec2(bar, 28.0), Sense::hover());
        let map = self.vue.map.clone();
        let line = extract::Timeline {
            map: map.as_deref(),
            position: self.place,
            duration: s.duration,
            range: s.loop_range,
            window: (0.0, s.duration),
            snap: self.config.ui.loop_snap,
            grip: 7.0,
            beats: false,
        };
        let (r, picked) = extract::timeline(ui, &t, rect, ui.scope_id().with("temps"), &line);
        self.apply(picked);
        if s.duration > 0.0 {
            r.context_menu(|ui| self.loop_menu(ui));
        }
        time(ui, s.duration, Align2::LEFT_CENTER);
        mini::volume(ui, &t, slide, (s.volume, s.mute), &player);
        let help = "Panneau À l'écoute (Ctrl+P)";
        if !tight && icon_button(ui, &t, icon::PANEL, 14.0, self.config.ui.now_playing, help).clicked() {
            self.perform(&ctx, Action::TogglePanel);
        }
        self.more_menu(ui, full);
    }

    /// Bouton « … » : ce qui sert moins souvent. Il s'allume quand l'un d'eux est en service.
    fn more_menu(&mut self, ui: &mut Ui, full: bool) {
        let t = self.theme.clone();
        let ctx = ui.ctx().clone();
        let s = self.state.clone();
        let recording = self.player.is_recording();
        let (eq, tempo) = (self.config.audio.eq_on, !s.tempo.is_neutral());
        let cast = self.player.cast.is_on();
        let on = recording || eq || tempo || cast;
        let r = icon_button(ui, &t, icon::MORE, 15.0, on, "Diffuser, enregistrer, égaliseur, vitesse");
        if recording {
            let red = Color32::from_rgb(230, 60, 60);
            ui.painter().circle_filled(r.rect.right_top() + vec2(-6.0, 6.0), 3.5, red);
        }
        egui::Popup::menu(&r).show(|ui| {
            ui.set_min_width(230.0);
            let mut item = |ui: &mut Ui, glyph: &str, name: &str, on: bool, action: Action| {
                let label = RichText::new(name).color(if on { t.accent } else { t.text });
                let icon = RichText::new(glyph).font(icons(13.0)).color(if on { t.accent } else { t.text });
                if ui.add(egui::Button::new((icon, label)).min_size(vec2(220.0, 28.0))).clicked() {
                    self.perform(&ctx, action);
                    ui.close();
                }
            };
            item(ui, icon::CAST, "Diffuser sur un appareil", cast, Action::Cast);
            let record = if recording { "Arrêter l'enregistrement" } else { "Enregistrer ce qui est joué" };
            item(ui, icon::RECORD, record, recording, Action::ToggleRecording);
            item(ui, icon::EQUALIZER, "Égaliseur", eq, Action::Equalizer);
            item(ui, icon::SPEED, "Vitesse et tonalité", tempo, Action::Tempo);
            if !full {
                ui.separator();
                item(ui, icon::SHUFFLE, "Lecture aléatoire", s.shuffle, Action::ToggleShuffle);
                item(ui, icon::REPEAT, "Répétition", s.repeat != Repeat::Off, Action::CycleRepeat);
            }
        });
    }

    /// Clic droit sur la ligne de temps.
    fn loop_menu(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        for (text, key, action) in [
            ("Début de la boucle ici", "A", Action::LoopStart),
            ("Fin de la boucle ici", "B", Action::LoopEnd),
            ("Retirer la boucle", "Maj+A", Action::ClearLoop),
            ("Boucle et extrait…", "Ctrl+B", Action::LoopDialog),
        ] {
            let on = action != Action::ClearLoop || self.state.loop_range.is_some();
            if ui.add_enabled(on, egui::Button::new(text).shortcut_text(key)).clicked() {
                self.perform(&ctx, action);
                ui.close();
            }
        }
    }

    // --- Panneau « À l'écoute » ----------------------------------------------------------

    fn now_panel(&mut self, ui: &mut Ui) {
        let t = self.theme.clone();
        ui.horizontal(|ui| {
            for (tab, label) in
                [(PanelTab::Visual, "À l'écoute"), (PanelTab::Queue, "File"), (PanelTab::Lyrics, "Paroles")]
            {
                let on = self.panel_tab == tab;
                let text = RichText::new(label).color(if on { t.accent } else { t.text_dim });
                if ui.add(egui::Button::new(text).frame(false)).clicked() {
                    self.panel_tab = tab;
                }
            }
        });
        ui.add_space(4.0);
        match self.panel_tab {
            PanelTab::Queue => self.queue_list(ui),
            PanelTab::Lyrics => {
                let r = ui.available_rect_before_wrap();
                self.framed_visual(ui, r, Some("paroles"));
            }
            PanelTab::Visual => {
                let mut r = ui.available_rect_before_wrap();
                r.set_height(r.height().min(r.width() * 1.5) - 34.0);
                self.framed_visual(ui, r, None);
                self.visual_zone(ui, r);
                ui.allocate_rect(r, Sense::hover());
                self.visual_picker(ui);
            }
        }
    }

    fn framed_visual(&mut self, ui: &mut Ui, rect: Rect, forced: Option<&str>) {
        let clip = ui.clip_rect();
        ui.set_clip_rect(rect.intersect(clip));
        self.paint_visual(ui, rect, forced);
        ui.set_clip_rect(clip);
    }

    /// Zone de l'image : double-clic pour le plein écran, clic droit pour le menu.
    fn visual_zone(&mut self, ui: &Ui, rect: Rect) -> egui::Response {
        let zone = ui.interact(rect, ui.scope_id().with("zone"), Sense::click());
        self.visual_menu(&zone);
        zone
    }

    fn visual_picker(&mut self, ui: &mut Ui) {
        let t = self.theme.clone();
        let current = self.engine.visuals[self.visual_index()].info();
        let scene = self.scene_name().map(String::from);
        let auto = self.config.ui.scene_auto;
        ui.horizontal(|ui| {
            let shown = scene.clone().unwrap_or_else(|| current.name.into());
            egui::containers::menu::MenuButton::new((shown, RichText::new(icon::DOWN).font(icons(9.0)))).ui(
                ui,
                |ui| {
                    ui.set_min_width(200.0);
                    let help = "La scène change avec les passages du morceau";
                    if crate::vue::menu::choice(ui, auto, "Selon la musique", help) {
                        (self.config.ui.scene_auto, self.config.ui.scene) = (true, None);
                    }
                    ui.separator();
                    self.family_menus(ui, crate::vue::shelves::Shown::Both);
                },
            );
            if let Some(f) = &self.vue.film {
                let red = Color32::from_rgb(214, 48, 49);
                let text = RichText::new(format!("Arrêter la vidéo  {}", f.time())).color(Color32::WHITE);
                if ui.add(egui::Button::new(text).fill(red)).on_hover_text("Ctrl+Maj+R").clicked() {
                    self.end_film(None);
                }
            }
            if icon_button(ui, &t, icon::PALETTE, 14.0, self.looks_open, "Variantes et couleurs").clicked() {
                self.looks_open = !self.looks_open;
            }
            let big = self.view == View::Visual;
            if icon_button(ui, &t, icon::MIXER, 14.0, big && self.config.ui.layer_table, "Table visuelle (L)")
                .clicked()
            {
                let ctx = ui.ctx().clone();
                self.perform(&ctx, if big { Action::LayerTable } else { Action::OpenLayers });
            }
            let help = if big { "Plein écran (F11)" } else { "Agrandir (F)" };
            if icon_button(ui, &t, icon::FULLSCREEN, 14.0, false, help).clicked() {
                let ctx = ui.ctx().clone();
                self.perform(&ctx, if big { Action::Fullscreen } else { Action::ToggleVisual });
            }
            if big && icon_button(ui, &t, icon::CLOSE, 13.0, false, "Fermer (F)").clicked() {
                self.back();
            }
        });
    }

    fn visual_view(&mut self, ui: &mut Ui) {
        let mut r = ui.max_rect();
        let bar = Rect::from_min_max(pos2(r.left(), r.bottom() - 44.0), r.max);
        r.max.y = bar.top();
        if self.config.ui.layer_table && r.height() > crate::vue::table::HEIGHT + 160.0 {
            let table = Rect::from_min_max(pos2(r.left(), r.bottom() - crate::vue::table::HEIGHT), r.max);
            r.max.y = table.top();
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(table.shrink2(vec2(12.0, 6.0))));
            self.layer_table(&mut child);
        }
        self.framed_visual(ui, r, None);
        let zone = self.visual_zone(ui, r);
        if zone.double_clicked() && !self.turntable.over(zone.interact_pointer_pos()) {
            let ctx = ui.ctx().clone();
            self.set_fullscreen(&ctx, true);
        }
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(bar.shrink2(vec2(12.0, 6.0))));
        self.visual_picker(&mut child);
    }

    fn fullscreen_visual(&mut self, ui: &mut Ui) {
        let rect = ui.max_rect();
        self.paint_visual(ui, rect, None);
        let ctx = ui.ctx().clone();
        if self.vue.locked.is_some() {
            ctx.set_cursor_icon(CursorIcon::None);
            return;
        }
        let zone = self.visual_zone(ui, rect);
        // Pendant une vidéo, les commandes restent cachées : elles passeraient dans l'image.
        if self.vue.film.as_ref().is_some_and(|f| f.rolling()) {
            ctx.set_cursor_icon(CursorIcon::None);
            if !self.vue.popup && ui.input(|i| i.key_pressed(Key::Escape)) {
                self.end_film(None);
            }
            return;
        }
        let twice = zone.double_clicked() && !self.turntable.over(zone.interact_pointer_pos());
        if twice || (!self.vue.popup && ui.input(|i| i.key_pressed(Key::Escape))) {
            self.set_fullscreen(&ctx, false);
            return;
        }
        // Les commandes n'apparaissent que lorsque la souris bouge.
        let idle = ui.input(|i| i.pointer.time_since_last_movement());
        if idle < 2.5 {
            let bar = Rect::from_min_max(pos2(rect.left(), rect.bottom() - BAR), rect.max);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(bar));
            self.transport(&mut child);
            if self.config.ui.layer_table {
                let top = bar.top() - crate::vue::table::HEIGHT;
                self.floating_table(ui, Rect::from_min_max(pos2(rect.left(), top), bar.right_top()));
            }
        } else if !zone.context_menu_opened() {
            ctx.set_cursor_icon(CursorIcon::None);
        }
    }

    // --- File de lecture -----------------------------------------------------------------

    pub fn queue_list(&mut self, ui: &mut Ui) {
        let t = self.theme.clone();
        let (items, current) = self.player.queue();
        ui.horizontal(|ui| {
            dim(ui, &t, count_tracks(items.len()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !items.is_empty() {
                    if ui.small_button("Vider").clicked() {
                        self.player.execute(Command::ClearQueue);
                    }
                    if ui
                        .small_button("Enregistrer…")
                        .on_hover_text("Créer une playlist avec cette file")
                        .clicked()
                    {
                        self.dialog = Some(Dialog::new_playlist(items.iter().map(|i| i.track).collect()));
                    }
                }
            });
        });
        // Tout le panneau reçoit les dépôts, y compris le texte d'une file vide.
        let zone = ui.available_rect_before_wrap();
        if items.is_empty() {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| dim(ui, &t, "La file est vide. Glissez des titres ici."));
        }
        let s = self.snapshot.clone();
        let ranks = self.ranks;
        let height = t.font_size * 3.0;
        let mut drop_at = None;
        ui.spacing_mut().item_spacing.y = 2.0;
        ScrollArea::vertical().auto_shrink(false).show_rows(ui, height, items.len(), |ui, range| {
            for i in range {
                let item = &items[i];
                let (rect, r) =
                    ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
                let now = current == Some(i);
                if now {
                    ui.painter().rect_filled(rect, t.corner(), mix(t.sidebar, t.primary, 0.22));
                } else if r.hovered() {
                    ui.painter().rect_filled(rect, t.corner(), mix(t.sidebar, t.text, 0.07));
                }
                let Some(x) = s.get(item.track) else { continue };
                let past = current.is_some_and(|c| i < c);
                let color = ranks.or(Some(Rank::of(x)), if now { t.accent } else { t.text });
                let color = if past { mix(color, t.sidebar, 0.42) } else { color };
                let room = rect.width() - 76.0;
                line(
                    ui,
                    rect.min + vec2(8.0, 4.0),
                    room,
                    &x.title,
                    FontId::new(t.font_size * 0.96, t.family()),
                    color,
                );
                line(
                    ui,
                    rect.min + vec2(8.0, 5.0 + t.font_size * 1.3),
                    room,
                    &x.artist,
                    FontId::new(t.font_size * 0.84, t.family()),
                    t.text_dim,
                );
                if r.hovered() {
                    let b = Rect::from_center_size(rect.right_center() - vec2(20.0, 0.0), vec2(26.0, 26.0));
                    let mut u = ui.new_child(egui::UiBuilder::new().max_rect(b));
                    if icon_button(&mut u, &t, icon::CLOSE, 11.0, false, "Retirer de la file").clicked() {
                        self.player.execute(Command::RemoveFromQueue(item.token));
                    }
                } else {
                    ui.painter().text(
                        rect.right_center() - vec2(8.0, 0.0),
                        Align2::RIGHT_CENTER,
                        clock(x.duration),
                        FontId::new(t.font_size * 0.82, t.family()),
                        t.text_dim,
                    );
                }
                r.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{}, {}", x.title, x.artist))
                });
                if r.double_clicked() {
                    self.player.execute(Command::JumpTo(item.token));
                }
                if r.drag_started() {
                    r.dnd_set_drag_payload(DragQueue(i));
                }
                let over = r.dnd_hover_payload::<DragQueue>().is_some()
                    || r.dnd_hover_payload::<DragTracks>().is_some();
                if over && let Some(p) = ui.ctx().pointer_latest_pos() {
                    let after = p.y > rect.center().y;
                    let y = if after { rect.bottom() } else { rect.top() };
                    ui.painter().hline(rect.x_range(), y, Stroke::new(2.0, t.accent));
                    drop_at = Some(if after { i + 1 } else { i });
                }
                r.context_menu(|ui| self.tracks_menu(ui, std::slice::from_ref(x), None));
            }
        });
        // Le dépôt peut aussi viser le vide sous la dernière ligne.
        let released = ui.input(|i| i.pointer.any_released());
        let inside = ui.ctx().pointer_latest_pos().is_some_and(|p| zone.contains(p));
        if inside && items.is_empty() && egui::DragAndDrop::has_payload_of_type::<DragTracks>(ui.ctx()) {
            let around = zone.shrink(4.0);
            ui.painter().rect_stroke(
                around,
                t.corner(),
                Stroke::new(2.0, t.accent),
                egui::StrokeKind::Inside,
            );
        }
        if released && inside {
            let at = drop_at.unwrap_or(items.len());
            // `take_payload` vide le glissement même si le type diffère : vérifier avant de prendre.
            if egui::DragAndDrop::has_payload_of_type::<DragQueue>(ui.ctx())
                && let Some(d) = egui::DragAndDrop::take_payload::<DragQueue>(ui.ctx())
            {
                let to = if at > d.0 { at - 1 } else { at };
                self.player.execute(Command::MoveInQueue { from: d.0, to });
            } else if let Some(d) = egui::DragAndDrop::take_payload::<DragTracks>(ui.ctx()) {
                let before = items.len();
                self.player.execute(Command::Enqueue(d.ids.clone()));
                for (k, _) in d.ids.iter().enumerate().filter(|_| at < before) {
                    self.player.execute(Command::MoveInQueue { from: before + k, to: at + k });
                }
            }
        }
    }

    // --- Messages ------------------------------------------------------------------------

    /// La file est-elle à l'écran ?
    pub fn queue_visible(&self) -> bool {
        self.config.ui.mode == m36_core::config::Mode::Classic
            && self.config.ui.now_playing
            && self.panel_tab == PanelTab::Queue
            && self.view != View::Visual
            && !self.fullscreen
    }

    /// Annonce ce que fera le dépôt des fichiers tenus au-dessus de la fenêtre.
    pub fn drop_hint(&self, ctx: &egui::Context) {
        let files =
            ctx.input(|i| i.raw.hovered_files.iter().filter_map(|f| f.path.clone()).collect::<Vec<_>>());
        if files.is_empty() {
            return;
        }
        let text = if files.iter().all(|f| f.is_dir()) {
            "Déposez pour ajouter ce dossier à la bibliothèque"
        } else if self.queue_visible() {
            "Déposez pour ajouter à la file"
        } else {
            "Déposez pour lire"
        };
        let t = &self.theme;
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("depot")));
        let all = ctx.content_rect();
        p.rect_filled(all, 0.0, Color32::from_black_alpha(150));
        p.rect_stroke(all.shrink(10.0), t.corner(), Stroke::new(3.0, t.primary), egui::StrokeKind::Inside);
        p.text(all.center(), Align2::CENTER_CENTER, text, bold(24.0), Color32::WHITE);
    }

    pub fn show_toasts(&mut self, ctx: &egui::Context) {
        let t = self.theme.clone();
        let voice = self.assistant.view();
        if voice.serial != self.settings_cache.voice_serial {
            self.settings_cache.voice_serial = voice.serial;
            self.info(voice.reply.clone());
            // L'IA a pu créer ou remplir une playlist.
            self.reload_playlists();
        }
        // Pendant une vidéo, les messages attendent : ils passeraient dans l'image.
        let filmed = self.vue.film.as_ref().is_some_and(|f| f.rolling()) || self.arcade.playing();
        if (self.toasts.is_empty() || filmed) && !voice.listening {
            return;
        }
        egui::Area::new(egui::Id::unique("messages"))
            .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -BAR - 14.0))
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    if voice.listening {
                        Frame::popup(ui.style()).inner_margin(Margin::symmetric(18, 12)).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(icon::MIC).font(icons(18.0)).color(t.accent));
                                ui.label("J'écoute…");
                                ui.add(
                                    egui::ProgressBar::new(voice.level)
                                        .desired_width(120.0)
                                        .desired_height(6.0),
                                );
                            });
                        });
                    }
                    for m in &self.toasts {
                        Frame::popup(ui.style()).inner_margin(Margin::symmetric(16, 10)).show(ui, |ui| {
                            ui.set_max_width(560.0);
                            let color = if m.error {
                                mix(Color32::from_rgb(230, 70, 60), t.text, if t.dark { 0.35 } else { 0.25 })
                            } else {
                                t.text
                            };
                            ui.label(RichText::new(&m.text).color(color));
                        });
                    }
                });
            });
    }
}

enum Event {
    Sort(Column, bool),
    Row(usize, bool),
    Play(usize),
    Favorite(i64, bool),
    Rate(i64, u8),
    Hover(Rect),
    Drop(usize, Vec<i64>),
}

fn cell(
    ui: &mut Ui,
    (t, ranks): (&crate::theme::Theme, &Ranks),
    c: Column,
    x: &Track,
    (current, playing): (bool, bool),
    events: &mut Vec<Event>,
) {
    let text = |ui: &mut Ui, s: String, color: Color32| {
        ui.add(egui::Label::new(RichText::new(s).color(color)).truncate().selectable(false));
    };
    match c {
        Column::Number if current => {
            let g = if playing { icon::VOLUME } else { icon::PAUSE };
            ui.add_space(8.0);
            ui.label(RichText::new(g).font(icons(12.0)).color(t.accent));
        }
        Column::Number => {
            ui.add_space(8.0);
            text(ui, x.track_no.map(|n| n.to_string()).unwrap_or_default(), t.text_dim);
        }
        Column::Title => {
            let hovered = ui.rect_contains_pointer(ui.max_rect());
            let heart = x.favorite || hovered;
            let width = ui.available_width() - if heart { 30.0 } else { 0.0 };
            ui.allocate_ui(vec2(width.max(10.0), ui.available_height()), |ui| {
                ui.set_width(width.max(10.0));
                // La couleur dit la qualité ; le titre en cours se reconnaît aussi à son caractère gras.
                let color = ranks.or(Some(Rank::of(x)), if current { t.accent } else { t.text });
                let mut title = RichText::new(&x.title).color(color);
                if current {
                    title = title.font(bold(t.font_size));
                }
                ui.add(egui::Label::new(title).truncate().selectable(false));
            });
            if heart {
                let g = if x.favorite { icon::HEART_ON } else { icon::HEART };
                let color = if x.favorite { t.accent } else { t.text_dim };
                let r = ui.add(
                    egui::Label::new(RichText::new(g).font(icons(12.0)).color(color)).sense(Sense::click()),
                );
                if r.on_hover_text(if x.favorite { "Retirer des favoris" } else { "Ajouter aux favoris" })
                    .clicked()
                {
                    events.push(Event::Favorite(x.id, !x.favorite));
                }
            }
        }
        Column::Artist => text(ui, x.artist.clone(), mix(t.text_dim, t.text, 0.5)),
        Column::Album => text(ui, x.album.clone(), mix(t.text_dim, t.text, 0.5)),
        Column::Genre => text(ui, x.genre.clone(), t.text_dim),
        Column::Duration => text(ui, clock(x.duration), t.text_dim),
        Column::Year => text(ui, x.year.map(|y| y.to_string()).unwrap_or_default(), t.text_dim),
        Column::Plays => text(ui, if x.plays > 0 { x.plays.to_string() } else { String::new() }, t.text_dim),
        Column::Rating => {
            if (x.rating > 0 || ui.rect_contains_pointer(ui.max_rect()))
                && let Some(n) = widgets::stars(ui, t, x.rating, 13.0)
            {
                events.push(Event::Rate(x.id, n));
            }
        }
        Column::Quality => {
            let mut parts = vec![x.codec.clone()];
            if x.lossless
                && let Some(b) = x.bits
            {
                parts.push(format!("{b} bits"));
            }
            if x.sample_rate > 0 && (x.lossless || x.sample_rate != 44_100) {
                parts.push(m36_core::audio::format_rate(x.sample_rate));
            }
            if !x.lossless
                && let Some(b) = x.bitrate
            {
                parts.push(format!("{b} kbit/s"));
            }
            text(ui, parts.join(" · "), ranks.or(Some(Rank::of(x)), t.text_dim));
        }
    }
}

/// Image découpée en disque.
fn disc(ui: &Ui, rect: Rect, texture: egui::TextureId, uv: Rect) {
    let mut m = egui::Mesh::with_texture(texture);
    let mut add = |d: egui::Vec2| {
        m.vertices.push(egui::epaint::Vertex {
            pos: rect.center() + d * rect.width() * 0.5,
            uv: uv.center() + d * uv.size() * 0.5,
            color: Color32::WHITE,
        });
    };
    const N: u32 = 64;
    add(vec2(0.0, 0.0));
    for i in 0..N {
        let a = i as f32 / N as f32 * std::f32::consts::TAU;
        add(vec2(a.cos(), a.sin()));
    }
    for i in 0..N {
        m.add_triangle(0, i + 1, (i + 1) % N + 1);
    }
    ui.painter().add(egui::Shape::mesh(m));
}

pub fn show_in_explorer(path: &std::path::Path) {
    use std::os::windows::process::CommandExt;
    // `raw_arg` : l'Explorateur attend /select,"chemin" sans guillemets autour de l'option.
    let r = std::process::Command::new(m36_core::paths::explorer())
        .raw_arg(format!("/select,\"{}\"", path.display()))
        .spawn();
    if let Err(e) = r {
        tracing::warn!("Explorateur : {e}");
    }
}
