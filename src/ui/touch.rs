//! Mode tactile : écran et molette circulaire de 36Music.

use crate::actions::Action;
use crate::app::App;
use crate::extract::{Timeline, timeline};
use crate::fonts::{bold, icon, icons};
use crate::model::{GroupKind, View, group_key};
use crate::rank::Rank;
use crate::theme::{Controls, Theme, mix};
use crate::widgets::{self, line};
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use m36_core::config::Mode;
use m36_core::playback::queue::Repeat;
use m36_core::playback::{Command, PlaybackController};
use m36_visuals::{Family, clock};
use std::f32::consts::{PI, TAU};
use std::time::Instant;

/// Crans par tour de molette.
const DETENTS: f32 = 24.0;

#[derive(Debug, Clone, PartialEq)]
enum Page {
    Root,
    Variants(&'static str),
    Groups(GroupKind),
    Tracks(View, String),
    Playlists,
    Themes,
    Visuals,
    Family(Family),
    Scenes,
    Actions(i64),
    AddTo(i64),
    Playing,
}

#[derive(Debug, Clone)]
enum Target {
    Open(Page),
    Variant(&'static str, usize),
    /// Une autre variante à chaque passage du morceau.
    Turns(&'static str),
    Do(Action),
    /// Lire la page entière à partir de ce titre.
    Play(usize),
    PlayNext(i64),
    Enqueue(i64),
    Favorite(i64, bool),
    AddTo(i64, i64),
    Visual(&'static str),
    /// `None` : selon la musique.
    Scene(Option<String>),
}

#[derive(Debug, Clone)]
struct Entry {
    label: String,
    detail: String,
    cover: Option<String>,
    track: Option<i64>,
    target: Target,
    rank: Option<Rank>,
}

struct Level {
    page: Page,
    index: usize,
}

pub struct Touch {
    stack: Vec<Level>,
    /// Lignes de la page affichée, gardées tant que rien ne change.
    entries: (Option<(Page, u64, u64)>, Vec<Entry>),
    scroll: f32,
    turning: Option<f32>,
    turned: f32,
    pressed: Option<Instant>,
    long_done: bool,
    volume_until: Option<Instant>,
    swipe: f32,
    /// Distance du glissement en cours : egui ne la donne plus au relâchement.
    slide: Vec2,
    settling: bool,
}

impl Default for Touch {
    fn default() -> Self {
        Self {
            stack: vec![Level { page: Page::Root, index: 0 }],
            entries: (None, Vec::new()),
            scroll: 0.0,
            turning: None,
            turned: 0.0,
            pressed: None,
            long_done: false,
            volume_until: None,
            swipe: 0.0,
            slide: Vec2::ZERO,
            settling: false,
        }
    }
}

impl Touch {
    pub fn show_playing(&mut self) {
        self.stack.truncate(1);
        self.stack.push(Level { page: Page::Playing, index: 0 });
    }

    pub fn show_menu(&mut self) {
        self.stack.truncate(1);
    }

    /// Vrai tant qu'un mouvement est en cours à l'écran.
    pub fn moving(&self) -> bool {
        self.settling
            || self.pressed.is_some()
            || self.turning.is_some()
            || self.volume_until.is_some_and(|t| t > Instant::now())
    }

    fn page(&self) -> Page {
        self.stack.last().map_or(Page::Root, |l| l.page.clone())
    }

    pub fn is_playing(&self) -> bool {
        self.page() == Page::Playing
    }

    pub fn at_root(&self) -> bool {
        self.page() == Page::Root
    }

    pub fn index(&self) -> usize {
        self.stack.last().map_or(0, |l| l.index)
    }

    fn step(&mut self, delta: i32, count: usize) {
        if let Some(l) = self.stack.last_mut() {
            l.index = (l.index as i64 + i64::from(delta)).clamp(0, count.max(1) as i64 - 1) as usize;
        }
    }

    /// Ajoute une rotation en radians et rend le nombre de crans franchis.
    fn turn(&mut self, delta: f32, sensitivity: f32) -> i32 {
        let step = TAU / DETENTS / sensitivity.clamp(0.25, 4.0);
        self.turned += delta;
        let n = (self.turned / step).trunc();
        self.turned -= n * step;
        n as i32
    }
}

/// Écart entre deux angles, ramené entre −π et π.
fn angle_delta(from: f32, to: f32) -> f32 {
    let d = (to - from) % TAU;
    if d > PI {
        d - TAU
    } else if d < -PI {
        d + TAU
    } else {
        d
    }
}

fn entry(label: impl Into<String>, target: Target) -> Entry {
    Entry { label: label.into(), detail: String::new(), cover: None, track: None, target, rank: None }
}

impl App {
    fn touch_entries(&mut self, page: &Page) -> Vec<Entry> {
        let open = |l: &str, p: Page| entry(l, Target::Open(p));
        let list = |l: &str, v: View| entry(l, Target::Open(Page::Tracks(v, l.into())));
        match page {
            Page::Root => vec![
                open("À l'écoute", Page::Playing),
                open("Albums", Page::Groups(GroupKind::Album)),
                open("Artistes", Page::Groups(GroupKind::Artist)),
                list("Titres", View::Tracks),
                open("Playlists", Page::Playlists),
                open("Genres", Page::Groups(GroupKind::Genre)),
                open("Années", Page::Groups(GroupKind::Year)),
                list("Favoris", View::Favorites),
                list("Écoutés récemment", View::Played),
                list("Ajoutés récemment", View::Added),
                list("Peu écoutés", View::Rare),
                entry("Mélanger tout", Target::Do(Action::ShuffleAll)),
                open("Visualiseur", Page::Visuals),
                entry("Jeux", Target::Do(Action::Game)),
                entry("Diffuser sur un appareil", Target::Do(Action::Cast)),
                open("Thème", Page::Themes),
                entry("Parler à l'assistant", Target::Do(Action::Voice)),
                entry("Plein écran", Target::Do(Action::Fullscreen)),
                entry("Mode classique", Target::Do(Action::ToggleMode)),
            ],
            Page::Groups(k) => self
                .groups_of(*k)
                .iter()
                .map(|g| Entry {
                    label: g.title.clone(),
                    detail: g.subtitle.clone(),
                    cover: g.cover.clone(),
                    track: None,
                    target: Target::Open(Page::Tracks(View::Group(*k, g.key.clone()), g.title.clone())),
                    rank: g.rank,
                })
                .collect(),
            Page::Playlists => self
                .playlists
                .iter()
                .map(|p| entry(&p.name, Target::Open(Page::Tracks(View::Playlist(p.id), p.name.clone()))))
                .collect(),
            Page::Tracks(v, _) => {
                let v = v.clone();
                self.tracks_of(&v)
                    .iter()
                    .enumerate()
                    .map(|(i, t)| Entry {
                        label: t.title.clone(),
                        detail: t.artist.clone(),
                        cover: t.cover.clone(),
                        track: Some(t.id),
                        target: Target::Play(i),
                        rank: Some(Rank::of(t)),
                    })
                    .collect()
            }
            Page::Themes => {
                std::iter::once(entry("Automatique", Target::Do(Action::SetTheme(crate::theme::AUTO.into()))))
                    .chain(
                        self.themes
                            .all
                            .iter()
                            .map(|t| entry(&t.name, Target::Do(Action::SetTheme(t.name.clone())))),
                    )
                    .collect()
            }
            Page::Visuals => {
                let mut scenes = open("Scènes", Page::Scenes);
                scenes.detail = "Plusieurs couches qui suivent la musique".into();
                let families = Family::ALL
                    .into_iter()
                    .filter(|f| !(self.animations_in(*f).is_empty() && self.scenes_in(*f).is_empty()));
                let families = families.map(|f| {
                    let mut e = open(f.name(), Page::Family(f));
                    e.detail = f.text().into();
                    e
                });
                std::iter::once(scenes).chain(families).collect()
            }
            Page::Family(f) => {
                let simple = self.animations_in(*f).into_iter().map(|i| {
                    let mut e = entry(i.name, Target::Visual(i.id));
                    e.detail = i.description.into();
                    e
                });
                let scenes = self.scenes_in(*f).into_iter().map(|s| {
                    let mut e = entry(&s.name, Target::Scene(Some(s.name.clone())));
                    e.detail = s.text;
                    e
                });
                simple.chain(scenes).collect()
            }
            Page::Scenes => {
                let mut auto = entry("Selon la musique", Target::Scene(None));
                auto.detail = "La scène change avec les passages du morceau".into();
                let each = self.vue.stages.all.iter().map(|s| {
                    let mut e = entry(&s.name, Target::Scene(Some(s.name.clone())));
                    e.detail = s.description.clone();
                    e
                });
                std::iter::once(auto).chain(each).collect()
            }
            Page::Variants(id) => {
                let names = self.variants_of(id);
                let all = names.iter().enumerate().map(|(i, n)| entry(*n, Target::Variant(id, i)));
                let auto = (!self.varies(id)).then(|| entry("Automatique", Target::Turns(id)));
                auto.into_iter().chain(all).collect()
            }
            Page::Actions(id) => {
                let Some(t) = self.snapshot.get(*id).cloned() else { return Vec::new() };
                vec![
                    entry("Lire ensuite", Target::PlayNext(*id)),
                    entry("Ajouter à la file", Target::Enqueue(*id)),
                    entry(
                        if t.favorite { "Retirer des favoris" } else { "Ajouter aux favoris" },
                        Target::Favorite(*id, !t.favorite),
                    ),
                    open("Ajouter à une playlist", Page::AddTo(*id)),
                    list("Titres proches", View::Similar(*id)),
                    entry(
                        "Aller à l'album",
                        Target::Open(Page::Tracks(
                            View::Group(GroupKind::Album, group_key(GroupKind::Album, &t)),
                            t.album.clone(),
                        )),
                    ),
                    entry(
                        "Aller à l'artiste",
                        Target::Open(Page::Tracks(
                            View::Group(GroupKind::Artist, group_key(GroupKind::Artist, &t)),
                            t.album_owner().into(),
                        )),
                    ),
                ]
            }
            Page::AddTo(id) => self
                .playlists
                .iter()
                .filter(|p| p.rules.is_none())
                .map(|p| entry(&p.name, Target::AddTo(p.id, *id)))
                .collect(),
            Page::Playing => Vec::new(),
        }
    }

    fn page_title(&self, page: &Page) -> String {
        match page {
            Page::Root => "36Music".into(),
            Page::Groups(GroupKind::Album) => "Albums".into(),
            Page::Groups(GroupKind::Artist) => "Artistes".into(),
            Page::Groups(GroupKind::Genre) => "Genres".into(),
            Page::Groups(GroupKind::Year) => "Années".into(),
            Page::Tracks(_, name) => name.clone(),
            Page::Playlists => "Playlists".into(),
            Page::Themes => "Thème".into(),
            Page::Visuals => "Visualiseur".into(),
            Page::Family(f) => f.name().into(),
            Page::Variants(_) => "Variante".into(),
            Page::Scenes => "Scènes".into(),
            Page::Actions(id) => self.snapshot.get(*id).map(|t| t.title.clone()).unwrap_or_default(),
            Page::AddTo(_) => "Ajouter à".into(),
            Page::Playing => "À l'écoute".into(),
        }
    }

    pub fn touch_mode(&mut self, ui: &mut Ui) {
        let t = self.theme.clone();
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, t.background);
        let page = self.touch.page();
        let key = (page.clone(), self.snapshot.version, self.list_version);
        if self.touch.entries.0.as_ref() != Some(&key) {
            self.touch.entries = (Some(key), self.touch_entries(&page));
            let n = self.touch.entries.1.len();
            self.touch.step(0, n);
            self.touch.scroll = self.touch.index() as f32;
        }
        let area = full.shrink((full.width().min(full.height()) * 0.025).max(10.0));
        // Paysage : écran à gauche, molette à droite. Portrait : écran en haut.
        let (screen, pad) = if area.width() > area.height() * 1.15 {
            let w = (area.height() * 0.98).min(area.width() * 0.46);
            let x = area.right() - w;
            (
                Rect::from_min_max(area.min, pos2(x - 16.0, area.bottom())),
                Rect::from_min_max(pos2(x, area.top()), area.max),
            )
        } else {
            let h = (area.width() * 0.98).min(area.height() * 0.52);
            let y = area.bottom() - h;
            (
                Rect::from_min_max(area.min, pos2(area.right(), y - 14.0)),
                Rect::from_min_max(pos2(area.left(), y), area.max),
            )
        };
        let radius = (t.radius * 1.6).max(4.0);
        ui.painter().rect_filled(screen, radius, t.surface);
        ui.painter().rect_stroke(screen, radius, Stroke::new(1.5, t.line()), StrokeKind::Inside);
        let inner = screen.shrink(2.0);
        let clip = ui.clip_rect();
        ui.set_clip_rect(inner);
        if page == Page::Playing {
            self.touch_playing(ui, &t, inner);
        } else {
            self.touch_menu(ui, &t, inner, &page);
        }
        ui.set_clip_rect(clip);
        self.wheel(ui, &t, pad);
        self.touch_keys(ui);
    }

    // --- Écran ---------------------------------------------------------------------------

    fn touch_menu(&mut self, ui: &mut Ui, t: &Theme, rect: Rect, page: &Page) {
        let size = (rect.height() / 15.0).clamp(17.0, 30.0);
        let head = Rect::from_min_size(rect.min, vec2(rect.width(), size * 2.1));
        ui.painter().rect_filled(head, 0.0, mix(t.surface, t.text, 0.06));
        ui.painter().text(
            head.center(),
            Align2::CENTER_CENTER,
            self.page_title(page),
            bold(size * 0.9),
            t.text,
        );
        if self.state.playing {
            ui.painter().text(
                head.right_center() - vec2(18.0, 0.0),
                Align2::CENTER_CENTER,
                icon::PLAY,
                icons(size * 0.6),
                t.accent,
            );
        }
        let body = Rect::from_min_max(pos2(rect.left(), head.bottom()), rect.max);
        let entries = std::mem::take(&mut self.touch.entries.1);
        if entries.is_empty() {
            ui.painter().text(
                body.center(),
                Align2::CENTER_CENTER,
                "Rien ici pour l'instant",
                FontId::new(size * 0.85, t.family()),
                t.text_dim,
            );
        }
        let tall = entries.iter().any(|e| !e.detail.is_empty());
        let row = if tall { size * 2.7 } else { size * 2.0 };
        let visible = body.height() / row;
        let index = self.touch.index();
        // La ligne choisie reste près du centre ; le défilement la rejoint en douceur.
        let max = (entries.len() as f32 - visible).max(0.0);
        let wanted = (index as f32 - visible / 2.0 + 0.5).clamp(0.0, max);
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        self.touch.scroll += (wanted - self.touch.scroll) * (dt * 14.0).min(1.0);
        self.touch.settling = (wanted - self.touch.scroll).abs() > 0.01;
        if !self.touch.settling {
            self.touch.scroll = wanted;
        }
        let r = ui.interact(body, ui.scope_id().with("menu-tactile"), Sense::click_and_drag());
        if r.dragged() {
            self.touch.slide = r.total_drag_delta().unwrap_or(self.touch.slide);
        }
        let mut open = None;
        let clip = ui.clip_rect();
        ui.set_clip_rect(body);
        let first = self.touch.scroll.floor().max(0.0) as usize;
        for (i, e) in entries.iter().enumerate().skip(first).take(visible.ceil() as usize + 2) {
            let y = body.top() + (i as f32 - self.touch.scroll) * row;
            let line_rect = Rect::from_min_size(pos2(body.left(), y), vec2(body.width(), row));
            let on = i == index;
            if on {
                ui.painter().rect_filled(line_rect.shrink2(vec2(6.0, 1.0)), t.corner(), t.primary);
            }
            let color = if on { t.on(t.primary) } else { self.ranks.or(e.rank, t.text) };
            let sub = if on { mix(t.primary, color, 0.82) } else { t.text_dim };
            let mut x = body.left() + 20.0;
            if e.cover.is_some()
                || e.track.is_some()
                || matches!(e.target, Target::Open(Page::Tracks(View::Group(..), _))) && tall
            {
                let c = Rect::from_min_size(pos2(x - 6.0, y + row * 0.1), Vec2::splat(row * 0.8));
                let img = self.covers.get(e.cover.as_deref(), false);
                widgets::cover(ui, t, c, img, t.radius * 0.5);
                if let Some(q) = self.ranks.edge(e.rank).filter(|_| e.track.is_none()) {
                    crate::classic::edge(ui, c, false, t.radius * 0.5, q, 1.5);
                }
                x = c.right() + 14.0;
            }
            let more = matches!(e.target, Target::Open(_));
            let room = body.right() - x - if more { 44.0 } else { 18.0 };
            let font = FontId::new(size * 0.95, t.family());
            if e.detail.is_empty() {
                line(ui, pos2(x, y + (row - size * 1.3) / 2.0), room, &e.label, font, color);
            } else {
                line(ui, pos2(x, y + row * 0.14), room, &e.label, font, color);
                line(ui, pos2(x, y + row * 0.56), room, &e.detail, FontId::new(size * 0.72, t.family()), sub);
            }
            if more {
                ui.painter().text(
                    line_rect.right_center() - vec2(24.0, 0.0),
                    Align2::CENTER_CENTER,
                    "›",
                    FontId::new(size * 1.2, t.family()),
                    sub,
                );
            }
            if r.clicked() && r.interact_pointer_pos().is_some_and(|p| line_rect.contains(p)) {
                open = Some(i);
            }
            if r.long_touched() && r.interact_pointer_pos().is_some_and(|p| line_rect.contains(p)) {
                open = None;
                self.touch.pressed = None;
                if let Some(id) = e.track {
                    self.touch.stack.push(Level { page: Page::Actions(id), index: 0 });
                }
            }
        }
        ui.set_clip_rect(clip);
        // Glisser verticalement fait défiler ; glisser vers la droite revient en arrière.
        if r.dragged() {
            self.touch.swipe += r.drag_delta().y;
            let n = (self.touch.swipe / row).trunc();
            self.touch.swipe -= n * row;
            self.touch.step(-n as i32, entries.len());
        }
        let wheel = if r.hovered() { ui.input(|i| i.smooth_scroll_delta().y) } else { 0.0 };
        if wheel != 0.0 {
            self.touch.swipe += wheel;
            let n = (self.touch.swipe / row).trunc();
            self.touch.swipe -= n * row;
            self.touch.step(-n as i32, entries.len());
        }
        let d = self.touch.slide;
        let back = r.drag_stopped() && d.x > 90.0 && d.x > d.y.abs() * 2.0;
        if r.drag_stopped() {
            self.touch.swipe = 0.0;
        }
        if self.touch.entries.1.is_empty() {
            self.touch.entries.1 = entries;
        }
        if let Some(i) = open {
            self.touch.step(i as i32 - index as i32, usize::MAX >> 1);
            self.touch_select();
        } else if back {
            self.touch_back();
        }
    }

    fn touch_playing(&mut self, ui: &mut Ui, t: &Theme, rect: Rect) {
        let s = self.state.clone();
        let size = (rect.height() / 17.0).clamp(15.0, 28.0);
        let foot = size * 3.0;
        let x = rect.center().x;
        let r = ui.interact(rect, ui.scope_id().with("lecture-tactile"), Sense::click_and_drag());
        if r.dragged() && !self.turntable.holding() {
            self.touch.slide = r.total_drag_delta().unwrap_or(self.touch.slide);
        }
        if self.scene_name().is_none() && !self.config.ui.scene_auto && self.config.ui.visual == "pochette" {
            let top = rect.top() + size * 0.7;
            let (title, artist) = match &s.track {
                Some(x) => (x.title.clone(), x.artist.clone()),
                None => ("Rien en lecture".into(), String::new()),
            };
            let w = rect.width() - 30.0;
            let color = self.ranks.or(s.track.as_ref().map(|t| Rank::of(t)), t.text);
            centered(ui, pos2(x, top), w, &title, bold(size), color);
            centered(
                ui,
                pos2(x, top + size * 1.4),
                w,
                &artist,
                FontId::new(size * 0.8, t.family()),
                t.text_dim,
            );
            let from = top + size * 2.8;
            let to = rect.bottom() - foot - size * 1.6;
            let side = (to - from).min(w).max(30.0);
            // La pochette suit le doigt pendant un glissement.
            let shift = if r.dragged() { r.total_drag_delta().map_or(0.0, |d| d.x * 0.6) } else { 0.0 };
            let art = Rect::from_center_size(pos2(x + shift, (from + to) / 2.0), Vec2::splat(side));
            let cover = s.track.as_ref().and_then(|x| self.covers.track(x, true));
            widgets::cover(ui, t, art, cover, t.radius);
            let mut info = s.info.quality();
            if let Some(y) = s.track.as_ref().and_then(|x| x.year) {
                info = format!("{y} · {info}");
            }
            if s.track.is_some() {
                centered(
                    ui,
                    pos2(x, to + size * 0.45),
                    w,
                    &info,
                    FontId::new(size * 0.66, t.family()),
                    t.text_dim,
                );
            }
        } else {
            let zone = Rect::from_min_max(rect.min, pos2(rect.right(), rect.bottom() - foot));
            let clip = ui.clip_rect();
            ui.set_clip_rect(zone);
            self.paint_visual(ui, zone, None);
            ui.set_clip_rect(clip);
            self.visual_menu(&r);
        }
        // Barre du bas : position, ou volume juste après l'avoir réglé.
        let showing_volume = self.touch.volume_until.is_some_and(|u| u > Instant::now());
        let bar = Rect::from_min_size(
            pos2(rect.left() + 20.0, rect.bottom() - foot + size * 0.5),
            vec2(rect.width() - 40.0, 8.0),
        );
        let wide = bar.expand2(vec2(6.0, 9.0));
        if showing_volume {
            ui.painter().rect_filled(bar, 4.0, mix(t.surface, t.text, 0.18));
            let on = vec2(bar.width() * s.volume.clamp(0.0, 1.0), bar.height());
            ui.painter().rect_filled(Rect::from_min_size(bar.min, on), 4.0, t.secondary);
        } else {
            let map = self.vue.map.clone();
            let line = Timeline {
                map: map.as_deref(),
                position: s.position,
                duration: s.duration,
                range: s.loop_range,
                window: (0.0, s.duration),
                snap: self.config.ui.loop_snap,
                grip: 16.0,
                beats: false,
            };
            let (_, picked) = timeline(ui, t, wide, ui.scope_id().with("barre-tactile"), &line);
            self.apply(picked);
        }
        let small = FontId::new(size * 0.72, t.family());
        let y = wide.bottom() + size * 0.1;
        if showing_volume {
            ui.painter().text(
                pos2(x, y),
                Align2::CENTER_TOP,
                format!("Volume {:.0} %", s.volume * 100.0),
                small,
                t.text,
            );
        } else {
            ui.painter().text(
                pos2(bar.left(), y),
                Align2::LEFT_TOP,
                clock(s.position),
                small.clone(),
                t.text_dim,
            );
            ui.painter().text(
                pos2(bar.right(), y),
                Align2::RIGHT_TOP,
                format!("−{}", clock(s.duration - s.position)),
                small,
                t.text_dim,
            );
        }
        // Gestes : gauche et droite changent de titre, le bas revient au menu.
        if self.turntable.holding() {
            self.touch.slide = Vec2::ZERO;
        }
        if r.drag_stopped() {
            let d = std::mem::take(&mut self.touch.slide);
            if d.x.abs() > 80.0 && d.x.abs() > d.y.abs() * 1.5 {
                self.player.execute(if d.x < 0.0 { Command::Next } else { Command::Previous });
            } else if d.y > 90.0 {
                self.touch_back();
            }
        } else if r.clicked() && !self.turntable.picked {
            self.player.execute(Command::Toggle);
        }
    }

    // --- Molette -------------------------------------------------------------------------

    fn wheel(&mut self, ui: &mut Ui, t: &Theme, pad: Rect) {
        let c = pad.center();
        let radius = pad.width().min(pad.height()) * 0.40;
        let hub = radius * 0.36;
        let p = ui.painter().clone();
        if t.controls == Controls::Skeuo {
            p.circle_filled(c + vec2(0.0, 4.0), radius + 2.0, Color32::from_black_alpha(110));
        }
        p.circle_filled(c, radius, t.wheel);
        p.circle_stroke(c, radius, Stroke::new(1.5, mix(t.wheel, t.wheel_text, 0.16)));
        if t.controls == Controls::Skeuo {
            p.circle_stroke(c, radius * 0.985, Stroke::new(1.5, Color32::from_white_alpha(40)));
        }
        let r = ui.interact(
            Rect::from_center_size(c, Vec2::splat(radius * 2.0)),
            ui.scope_id().with("molette"),
            Sense::click_and_drag(),
        );
        let from_center = |q: Pos2| (q - c).length();
        let down = r.is_pointer_button_down_on();
        let pos = r.interact_pointer_pos();
        let label = FontId::new(radius * 0.13, egui::FontFamily::Name("bold".into()));
        let ring = (radius + hub) / 2.0;
        let sector = pos.filter(|q| from_center(*q) > hub && from_center(*q) < radius).map(|q| {
            let d = q - c;
            if d.x.abs() > d.y.abs() {
                if d.x < 0.0 { 3 } else { 1 }
            } else if d.y < 0.0 {
                0
            } else {
                2
            }
        });
        let tint = |i: i32| {
            if down && sector == Some(i) && self.touch.turning.is_none() { t.accent } else { t.wheel_text }
        };
        p.text(c - vec2(0.0, ring), Align2::CENTER_CENTER, "MENU", label, tint(0));
        p.text(c + vec2(ring, 0.0), Align2::CENTER_CENTER, icon::NEXT, icons(radius * 0.17), tint(1));
        let g = if self.state.playing { icon::PAUSE } else { icon::PLAY };
        p.text(c + vec2(0.0, ring), Align2::CENTER_CENTER, g, icons(radius * 0.17), tint(2));
        p.text(c - vec2(ring, 0.0), Align2::CENTER_CENTER, icon::PREVIOUS, icons(radius * 0.17), tint(3));
        let on_hub = pos.is_some_and(|q| from_center(q) <= hub);
        let press = down && on_hub;
        p.circle_filled(c, hub, if press { mix(t.surface, t.primary, 0.35) } else { t.surface });
        p.circle_stroke(c, hub, Stroke::new(1.5, mix(t.wheel, t.wheel_text, 0.2)));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Molette"));

        // Rotation : on suit l'angle du doigt autour du centre.
        if r.dragged()
            && let Some(q) = pos
        {
            if from_center(q) > hub * 0.7 {
                let a = (q - c).angle();
                if let Some(last) = self.touch.turning {
                    let n = self.touch.turn(angle_delta(last, a), self.config.ui.wheel_sensitivity);
                    self.detents(n);
                }
                self.touch.turning = Some(a);
            }
        } else if !r.dragged() {
            self.touch.turning = None;
            self.touch.turned = 0.0;
        }
        // La molette de la souris fait tourner celle de l'écran.
        if r.hovered() {
            let d = ui.input(|i| i.smooth_scroll_delta().y);
            if d != 0.0 {
                let n = self.touch.turn(-d * 0.005, 1.0);
                self.detents(n);
            }
        }
        // Appui long au centre : actions du titre.
        if press && !r.dragged() {
            let since = *self.touch.pressed.get_or_insert_with(Instant::now);
            if since.elapsed().as_millis() > 550 && !self.touch.long_done {
                self.touch.long_done = true;
                self.touch_actions();
            }
        } else if !down {
            self.touch.pressed = None;
        }
        if r.clicked() {
            if std::mem::take(&mut self.touch.long_done) {
                return;
            }
            if on_hub {
                self.touch_select();
            } else {
                match sector {
                    Some(0) => self.touch_back(),
                    Some(1) => self.player.execute(Command::Next),
                    Some(2) => self.player.execute(Command::Toggle),
                    Some(3) => self.player.execute(Command::Previous),
                    _ => {}
                }
            }
        } else if !down {
            self.touch.long_done = false;
        }

        // Quatre boutons ronds dans les coins, comme sur le téléphone.
        let small = radius * 0.17;
        let k = radius * 1.0;
        let s = self.state.clone();
        let favorite = s.track.as_ref().is_some_and(|x| x.favorite);
        let repeat = if s.repeat == Repeat::One { icon::REPEAT_ONE } else { icon::REPEAT };
        for (dx, dy, g, on, help, action) in [
            (-1.0, -1.0, icon::SHUFFLE, s.shuffle, "Aléatoire", Action::ToggleShuffle),
            (1.0, -1.0, repeat, s.repeat != Repeat::Off, "Répétition", Action::CycleRepeat),
            (
                -1.0,
                1.0,
                if favorite { icon::HEART_ON } else { icon::HEART },
                favorite,
                "Favori",
                Action::Favorite,
            ),
            (1.0, 1.0, icon::VISUAL, false, "Visualiseur suivant", Action::NextVisual),
        ] {
            let q = c + vec2(dx, dy) * k * 0.94;
            let b = ui.interact(
                Rect::from_center_size(q, Vec2::splat(small * 2.0)),
                ui.scope_id().with(help),
                Sense::click(),
            );
            let fill = if b.is_pointer_button_down_on() { mix(t.wheel, t.primary, 0.4) } else { t.wheel };
            p.circle_filled(q, small, fill);
            p.text(
                q,
                Align2::CENTER_CENTER,
                g,
                icons(small * 0.85),
                if on { t.accent } else { t.wheel_text },
            );
            b.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, help));
            if b.on_hover_text(help).clicked() {
                let ctx = ui.ctx().clone();
                self.perform(&ctx, action);
            }
        }
    }

    fn detents(&mut self, n: i32) {
        if n == 0 {
            return;
        }
        if self.touch.page() == Page::Playing {
            self.player.execute(Command::ChangeVolume(n as f32 * 0.02));
            self.touch.volume_until = Some(Instant::now() + std::time::Duration::from_millis(1500));
        } else {
            let count = self.touch.entries.1.len();
            // Tourner vite dans une longue liste avance plus vite.
            let boost = if n.abs() > 2 && count > 200 { 6 } else { 1 };
            self.touch.step(n * boost, count);
        }
    }

    fn touch_back(&mut self) {
        if self.touch.stack.len() > 1 {
            self.touch.stack.pop();
        }
    }

    fn touch_actions(&mut self) {
        let id = match self.touch.page() {
            Page::Playing => self.state.track.as_ref().map(|t| t.id),
            _ => self.touch.entries.1.get(self.touch.index()).and_then(|e| e.track),
        };
        if let Some(id) = id {
            self.touch.stack.push(Level { page: Page::Actions(id), index: 0 });
        }
    }

    fn touch_select(&mut self) {
        if self.touch.page() == Page::Playing {
            self.player.execute(Command::Toggle);
            return;
        }
        let Some(e) = self.touch.entries.1.get(self.touch.index()).cloned() else { return };
        let done = |app: &mut Self, text: &str| {
            app.info(text);
            app.touch_back();
        };
        match e.target {
            Target::Open(p) => self.touch.stack.push(Level { page: p, index: 0 }),
            Target::Do(a) => {
                let ctx = self.ctx.clone();
                let playing = a == Action::ShuffleAll;
                self.perform(&ctx, a);
                if playing {
                    self.touch.show_playing();
                }
            }
            Target::Play(start) => {
                let ids = self.touch.entries.1.iter().filter_map(|e| e.track).collect();
                self.player.execute(Command::PlayTracks { ids, start });
                self.touch.stack.push(Level { page: Page::Playing, index: 0 });
            }
            Target::PlayNext(id) => {
                self.player.execute(Command::PlayNext(vec![id]));
                done(self, "Lu ensuite");
            }
            Target::Enqueue(id) => {
                self.player.execute(Command::Enqueue(vec![id]));
                done(self, "Ajouté à la file");
            }
            Target::Favorite(id, on) => {
                self.set_favorite(&[id], on);
                done(self, if on { "Ajouté aux favoris" } else { "Retiré des favoris" });
            }
            Target::AddTo(playlist, id) => {
                self.add_to_playlist(playlist, &e.label, &[id]);
                self.touch_back();
            }
            Target::Visual(id) => {
                self.choose_visual(id);
                let varied = !self.variants_of(id).is_empty();
                let look = self.look(id);
                // Sans choix automatique à elle, l'animation en a un en tête de liste.
                let index = if look.auto { 0 } else { look.variant + usize::from(!self.varies(id)) };
                let (page, index) = if varied { (Page::Variants(id), index) } else { (Page::Playing, 0) };
                self.touch.stack.push(Level { page, index });
            }
            Target::Scene(name) => {
                self.config.ui.scene_auto = name.is_none();
                self.config.ui.scene = name;
                self.touch.stack.push(Level { page: Page::Playing, index: 0 });
            }
            Target::Variant(id, variant) => {
                let look = m36_core::config::VisualLook { variant, auto: false, ..self.look(id) };
                self.config.ui.looks.insert(id.into(), look);
                self.touch.stack.push(Level { page: Page::Playing, index: 0 });
            }
            Target::Turns(id) => {
                let look = m36_core::config::VisualLook { auto: true, ..self.look(id) };
                self.config.ui.looks.insert(id.into(), look);
                self.touch.stack.push(Level { page: Page::Playing, index: 0 });
            }
        }
    }

    fn touch_keys(&mut self, ui: &Ui) {
        if self.dialog.is_some() || ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let (up, down, enter, back) = ui.input(|i| {
            let bare = !i.modifiers.command;
            (
                bare && i.key_pressed(egui::Key::ArrowUp),
                bare && i.key_pressed(egui::Key::ArrowDown),
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Backspace),
            )
        });
        if up {
            self.detents(if self.touch.page() == Page::Playing { 1 } else { -1 });
        }
        if down {
            self.detents(if self.touch.page() == Page::Playing { -1 } else { 1 });
        }
        if enter {
            self.touch_select();
        }
        if back {
            // Depuis l'accueil en plein écran, Échap rend la fenêtre.
            if self.touch.stack.len() == 1 && self.fullscreen {
                let ctx = ui.ctx().clone();
                self.set_fullscreen(&ctx, false);
                self.config.ui.mode = Mode::Touch;
            }
            self.touch_back();
        }
    }
}

fn centered(ui: &Ui, at: Pos2, width: f32, text: &str, font: FontId, color: Color32) {
    let mut job = egui::text::LayoutJob::simple_singleline(text.into(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    let g = ui.painter().layout_job(job);
    ui.painter().galley(pos2(at.x - g.size().x / 2.0, at.y), g, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_turn_is_24_steps_either_way() {
        let mut t = Touch::default();
        let mut total = 0;
        let mut last = 3.0f32;
        for i in 1..=360 {
            // Passage par ±π compris.
            let a = angle_delta(0.0, 3.0 + (i as f32).to_radians());
            total += t.turn(angle_delta(last, a), 1.0);
            last = a;
        }
        assert!((23..=24).contains(&total), "{total}");
        let mut t = Touch::default();
        let back: i32 = (0..360).map(|_| t.turn(-1f32.to_radians(), 1.0)).sum();
        assert!((-24..=-23).contains(&back), "{back}");
    }

    #[test]
    fn selection_stays_inside_the_list() {
        let mut t = Touch::default();
        t.step(-5, 10);
        assert_eq!(t.index(), 0);
        t.step(50, 10);
        assert_eq!(t.index(), 9);
        t.step(1, 0);
        assert_eq!(t.index(), 0);
    }
}
