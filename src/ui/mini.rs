//! Mini lecteur : une petite fenêtre avec la lecture et le volume. Elle prend la place de la grande, qui
//! disparaît tant qu'elle est là, et ne se redessine que si quelque chose change.

use crate::app::App;
use crate::fonts::icon;
use crate::theme::{Theme, mix};
use crate::widgets::{self, icon_button};
use egui::{
    Context, Key, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, ViewportBuilder, ViewportCommand,
    ViewportId, WindowLevel, pos2, vec2,
};
use m36_core::config::Pin;
use m36_core::playback::player::Player;
use m36_core::playback::{Command, PlaybackController};
use m36_visuals::Cover;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub const SIZE: Vec2 = vec2(318.0, 60.0);

pub fn id() -> ViewportId {
    ViewportId::from_hash_of("mini lecteur")
}

/// Ce que l'auditeur a demandé depuis la petite fenêtre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    /// Revenir à la grande fenêtre.
    Back,
}

/// Ce qui se voit ; un changement redessine la petite fenêtre.
#[derive(Clone, Default, PartialEq)]
struct Shown {
    theme: Option<Theme>,
    cover: Option<(egui::TextureId, [u32; 2], egui::Color32)>,
    title: String,
    playing: bool,
    volume: f32,
    mute: bool,
    pin: Pin,
}

#[derive(Default)]
struct Shared {
    shown: Shown,
    asked: Option<Asked>,
    place: Option<Pos2>,
    /// Image de la petite fenêtre à enregistrer, pendant les essais.
    shot: Option<std::path::PathBuf>,
}

#[derive(Default)]
pub struct Mini {
    pub open: bool,
    /// La grande fenêtre a laissé la place.
    away: bool,
    /// Place à l'ouverture : la fenêtre se déplace ensuite toute seule.
    start: Option<Pos2>,
    shared: Arc<Mutex<Shared>>,
}

fn lock(s: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    s.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Mini {
    pub fn shoot(&self, ctx: &Context, to: std::path::PathBuf) {
        lock(&self.shared).shot = Some(to);
        ctx.request_repaint_of(id());
    }

    /// Vrai si la grande fenêtre a laissé la place.
    pub fn away(&self) -> bool {
        self.open && self.away
    }

    pub fn pin(&self) -> Pin {
        lock(&self.shared).shown.pin
    }
}

/// Vrai si la petite fenêtre serait visible à cette place.
fn on_screen(at: Pos2, scale: f32) -> bool {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONULL, MonitorFromPoint};
    let p = (at + SIZE / 2.0).to_vec2() * scale;
    // SAFETY: simple question à Windows, sans pointeur.
    unsafe { !MonitorFromPoint(POINT { x: p.x as i32, y: p.y as i32 }, MONITOR_DEFAULTTONULL).is_invalid() }
}

impl App {
    pub fn toggle_mini(&mut self, ctx: &Context) {
        if self.mini.open {
            self.leave_mini(ctx);
            return;
        }
        // La grande fenêtre va disparaître : ni vidéo en cours, ni partie.
        let busy = if self.vue.film.as_ref().is_some_and(|f| f.rolling()) {
            Some("Arrêtez d'abord la vidéo : elle filme cette fenêtre")
        } else {
            self.arcade.playing().then_some("Terminez d'abord la partie")
        };
        if let Some(why) = busy {
            self.info(why);
            return;
        }
        let kept = self.config.ui.mini_place.map(|p| pos2(p[0], p[1]));
        let main = ctx.input(|i| i.viewport().outer_rect);
        // La première fois, juste au-dessus de la pochette.
        let near = main.map(|r| pos2(r.left() + 24.0, r.bottom() - SIZE.y - 84.0));
        self.mini.start = kept.filter(|p| on_screen(*p, ctx.pixels_per_point())).or(near);
        let mut s = lock(&self.mini.shared);
        *s = Shared::default();
        s.shown.pin = self.config.ui.mini_pin;
        drop(s);
        (self.mini.open, self.mini.away) = (true, false);
    }

    /// Ferme la petite fenêtre et rend la grande, telle qu'elle était.
    pub fn leave_mini(&mut self, ctx: &Context) {
        self.mini.open = false;
        if std::mem::take(&mut self.mini.away) {
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Visible(true));
        }
        ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Focus);
    }

    /// Montre la petite fenêtre et suit ce qui s'y passe.
    pub fn show_mini(&mut self, ctx: &Context) {
        if !self.mini.open {
            return;
        }
        let s = &self.state;
        let cover = s.track.as_ref().and_then(|t| self.covers.track(t, false));
        let mut shared = lock(&self.mini.shared);
        let next = Shown {
            theme: Some(self.theme.clone()),
            cover: cover.map(|c| (c.texture, [c.size.x as u32, c.size.y as u32], c.dominant)),
            title: match &s.track {
                Some(t) if t.artist.is_empty() => t.title.clone(),
                Some(t) => format!("{} — {}", t.title, t.artist),
                None => "Rien en lecture".into(),
            },
            playing: s.playing,
            volume: s.volume,
            mute: s.mute,
            pin: shared.shown.pin,
        };
        if shared.shown != next {
            shared.shown = next;
            ctx.request_repaint_of(id());
        }
        let (asked, pin, place) = (shared.asked.take(), shared.shown.pin, shared.place);
        drop(shared);
        self.config.ui.mini_pin = pin;
        self.config.ui.mini_place = place.map(|p| [p.x.round(), p.y.round()]).or(self.config.ui.mini_place);
        if asked.is_some() {
            self.leave_mini(ctx);
            return;
        }
        // La petite fenêtre est à l'écran : la grande s'efface, barre des tâches comprise.
        if place.is_some() && !self.mini.away {
            self.mini.away = true;
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Visible(false));
        }
        let level = if pin == Pin::Free { WindowLevel::Normal } else { WindowLevel::AlwaysOnTop };
        let mut window = ViewportBuilder::default()
            .with_title("36MusicPC — mini lecteur")
            .with_app_id("36musicpc")
            .with_inner_size(SIZE)
            .with_min_inner_size(SIZE)
            .with_resizable(false)
            .with_decorations(false)
            .with_maximize_button(false)
            .with_window_level(level);
        if let Some(p) = self.mini.start {
            window = window.with_position(p);
        }
        if self.trial() {
            window = window.with_active(false).with_taskbar(false);
        }
        let (shared, player) = (self.mini.shared.clone(), self.player.clone());
        ctx.show_viewport_deferred(id(), window, move |ui, _| draw(ui, &shared, &player));
    }
}

fn draw(ui: &mut Ui, shared: &Mutex<Shared>, player: &Player) {
    let mut s = lock(shared);
    let Some(t) = s.shown.theme.clone() else { return };
    let ctx = ui.ctx().clone();
    let rect = ui.max_rect();
    widgets::bar_background(ui, &t, rect);
    // Le fond déplace la fenêtre, sauf quand l'épingle la bloque. Le déplacement attend un vrai geste :
    // Windows rend ensuite le bouton au même endroit de la fenêtre, et un appui aussitôt suivi d'un
    // déplacement passait pour un clic sur la pochette, qui ferme le mini lecteur.
    let ground = ui.interact(rect, ui.scope_id().with("fond"), Sense::click_and_drag());
    if ground.drag_started() && s.shown.pin != Pin::Locked {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(8.0, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let ui = &mut row;
    ui.spacing_mut().item_spacing.x = 3.0;
    let (art, r) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::click());
    let cover = s.shown.cover.map(|(texture, [w, h], dominant)| Cover {
        texture,
        size: vec2(w as f32, h as f32),
        dominant,
    });
    widgets::cover(ui, &t, art, cover, t.radius * 0.6);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Ouvrir la grande fenêtre"));
    if r.on_hover_text(format!("{}\nCliquer : revenir à la grande fenêtre", s.shown.title)).clicked() {
        s.asked = Some(Asked::Back);
    }
    ui.add_space(5.0);
    if icon_button(ui, &t, icon::PREVIOUS, 15.0, false, "Titre précédent").clicked() {
        player.execute(Command::Previous);
    }
    if widgets::play_button(ui, &t, s.shown.playing, 36.0).clicked() {
        player.execute(Command::Toggle);
    }
    if icon_button(ui, &t, icon::NEXT, 15.0, false, "Titre suivant").clicked() {
        player.execute(Command::Next);
    }
    ui.add_space(3.0);
    volume(ui, &t, 58.0, (s.shown.volume, s.shown.mute), player);
    ui.add_space(3.0);
    let (glyph, help) = match s.shown.pin {
        Pin::Free => (icon::PIN, "Garder au premier plan"),
        Pin::Top => (icon::PINNED, "Au premier plan, déplaçable. Cliquer pour bloquer sa place"),
        Pin::Locked => (icon::LOCK, "Au premier plan et bloquée. Cliquer pour la libérer"),
    };
    if icon_button(ui, &t, glyph, 13.0, s.shown.pin != Pin::Free, help).clicked() {
        s.shown.pin = s.shown.pin.next();
    }
    if icon_button(ui, &t, icon::CLOSE, 10.0, false, "Quitter le mini lecteur").clicked() {
        s.asked = Some(Asked::Back);
    }
    if ui.input(|i| i.key_pressed(Key::Space)) && ctx.memory(|m| m.focused().is_none()) {
        player.execute(Command::Toggle);
    }
    let edge = if s.shown.pin == Pin::Free { t.line() } else { mix(t.surface, t.accent, 0.6) };
    ui.painter().with_clip_rect(rect).rect_stroke(rect, 0.0, Stroke::new(1.0, edge), StrokeKind::Inside);
    if let Some(to) = s.shot.take() {
        crate::capture::store(&ctx, to, Arc::default());
    }
    let (at, closed) = ctx.input(|i| (i.viewport().outer_rect, i.viewport().close_requested()));
    s.place = at.map(|r| r.min).or(s.place);
    if closed {
        s.asked = Some(Asked::Back);
    }
    // Une demande est suivie par la grande fenêtre, même réduite.
    if s.asked.is_some() || ground.drag_stopped() || ctx.input(|i| i.pointer.any_released()) {
        ctx.request_repaint_of(ViewportId::ROOT);
    }
}

/// Curseur du volume et son bouton, partagés avec la barre du bas.
pub fn volume(ui: &mut Ui, t: &Theme, width: f32, (volume, mute): (f32, bool), player: &Player) {
    let glyph = if mute || volume <= 0.0 {
        icon::MUTE
    } else if volume < 0.4 {
        icon::VOLUME_LOW
    } else {
        icon::VOLUME
    };
    if icon_button(ui, t, glyph, 15.0, false, "Couper le son (M)").clicked() {
        player.execute(Command::ToggleMute);
    }
    let (r, picked) = widgets::slider(ui, t, width, if mute { 0.0 } else { volume }, &[], "Volume");
    if let Some(v) = picked {
        player.execute(Command::SetVolume(v));
        player.execute(Command::SetMute(false));
    }
    if r.hovered() {
        let d = ui.input(|i| i.smooth_scroll_delta().y);
        if d != 0.0 {
            player.execute(Command::ChangeVolume(d / 1500.0));
        }
    }
    r.on_hover_text(format!("Volume : {:.0} %", volume * 100.0));
}

/// Place d'un élément dans une barre d'une ligne.
pub fn centered(at: f32, rect: Rect, size: Vec2) -> Rect {
    Rect::from_min_size(pos2(at, rect.center().y - size.y / 2.0), size)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, RawInput};

    /// La petite fenêtre, sans écran : elle reçoit des gestes et rend ce qu'elle a demandé.
    struct Bench {
        ctx: Context,
        shared: Mutex<Shared>,
        player: Arc<Player>,
        time: f64,
        _dir: tempfile::TempDir,
    }

    impl Bench {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let library =
                m36_core::library::Library::open(m36_core::paths::AppPaths::at(dir.path()).unwrap()).unwrap();
            let sink = Arc::new(parking_lot::Mutex::new(Vec::new()));
            let audio = m36_core::config::AudioConfig::default();
            let player = Player::start_with(Arc::new(library), &audio, Some((48_000, sink))).unwrap();
            let ctx = Context::default();
            crate::fonts::install(&ctx, false);
            let mut shared = Shared::default();
            shared.shown.theme = Some(crate::theme::builtin().remove(0));
            let mut b = Self { ctx, shared: Mutex::new(shared), player, time: 0.0, _dir: dir };
            for _ in 0..3 {
                b.step(vec![]);
            }
            b
        }

        /// Une image avec ces gestes ; vrai si la fenêtre a demandé à suivre la souris.
        fn step(&mut self, events: Vec<Event>) -> bool {
            self.time += 0.02;
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, SIZE));
            let raw = RawInput { screen_rect, time: Some(self.time), events, ..Default::default() };
            let mut out = self.ctx.run_ui(raw, |ui| draw(ui, &self.shared, &self.player));
            out.textures_delta.clear();
            out.viewport_output.values().any(|v| v.commands.contains(&ViewportCommand::StartDrag))
        }

        fn button(pos: Pos2, pressed: bool) -> Event {
            Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
        }
    }

    /// Saisi n'importe où, le mini lecteur se déplace et reste ouvert. Windows ramène le pointeur au même
    /// point de la fenêtre : c'est ce qui passait pour un clic.
    #[test]
    fn dragging_never_closes_it() {
        for x in [28.0, 92.0, 119.0, 263.0, 296.0] {
            let mut b = Bench::new();
            let at = pos2(x, 6.0 + 24.0);
            b.step(vec![Event::PointerMoved(at)]);
            assert!(!b.step(vec![Bench::button(at, true)]), "rien ne bouge avant un vrai geste, x {x}");
            let mut follows = b.step(vec![Event::PointerMoved(at + vec2(5.0, 2.0))]);
            follows |= b.step(vec![Event::PointerMoved(at + vec2(11.0, 4.0))]);
            // Pendant le déplacement, la fenêtre suit : vu d'elle, le pointeur ne bouge plus.
            follows |= b.step(vec![Event::PointerMoved(at)]);
            b.step(vec![Bench::button(at, false)]);
            b.step(vec![]);
            let s = lock(&b.shared);
            assert!(s.asked.is_none(), "le déplacement a fermé le mini lecteur, x {x}");
            assert_eq!(s.shown.pin, Pin::Free);
            assert!(follows, "la fenêtre n'a pas suivi la souris, x {x}");
        }
    }

    #[test]
    fn a_click_on_the_cover_or_the_cross_goes_back() {
        for x in [28.0, 296.0] {
            let mut b = Bench::new();
            let at = pos2(x, 30.0);
            b.step(vec![Event::PointerMoved(at)]);
            b.step(vec![Bench::button(at, true)]);
            b.step(vec![Bench::button(at, false)]);
            b.step(vec![]);
            assert_eq!(lock(&b.shared).asked, Some(Asked::Back), "x {x}");
        }
    }

    #[test]
    fn a_locked_one_stays_where_it_is() {
        let mut b = Bench::new();
        lock(&b.shared).shown.pin = Pin::Locked;
        let at = pos2(28.0, 30.0);
        b.step(vec![Event::PointerMoved(at)]);
        b.step(vec![Bench::button(at, true)]);
        let moved = (1..8).any(|i| b.step(vec![Event::PointerMoved(at + vec2(i as f32 * 5.0, 0.0))]));
        assert!(!moved);
    }
}
