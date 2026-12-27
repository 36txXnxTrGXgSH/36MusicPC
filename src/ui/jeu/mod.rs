//! Jeux de rythme : menu, partie, résultats et calage. Les règles sont dans `m36-jeux` ; ici,
//! seulement l'horloge, les commandes et l'image.

mod aim;
mod fx;
mod glide;
mod keys;
mod lanes;
mod pad;

use crate::app::App;
use crate::fonts::{bold, icon, icons};
use crate::model::View;
use crate::theme::{Theme, mix};
use crate::widgets::{dim, primary};
use egui::{
    Align2, Color32, Event, FontId, Frame, Key, Margin, PointerButton, Pos2, Rect, RichText, Sense, Stroke,
    TouchPhase, Ui, pos2, vec2,
};
use fx::Fx;
use m36_analyse::TrackMap;
use m36_core::audio::mixer::micros;
use m36_core::audio::output::default_device_id;
use m36_core::config::{Fps, GamesConfig};
use m36_core::playback::{Command, PlaybackController};
use m36_jeux::delay::{ENOUGH, Taps};
use m36_jeux::glide::{Place, Rules};
use m36_jeux::{Best, Game, Grade, Level, Sheet};
use m36_visuals::glisse::route::Route;
use pad::{Knob, Pad};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// Retards supposés tant que rien n'est mesuré : le son traverse deux tampons de Windows.
const USUAL: [f64; 2] = [25.0, 0.0];
/// Secondes avant la première note, et avant la reprise après une pause.
const LEAD: f32 = 2.4;
const RESUME: f32 = 1.5;
/// Écart entre deux battements du calage, en millisecondes.
const BEAT: u32 = 600;
/// Largeur du menu, et de la vue à partir de laquelle il laisse place à un aperçu.
const MENU: f32 = 560.0;
const WIDE_MENU: f32 = 1050.0;
const WHITE: Color32 = Color32::from_rgb(240, 242, 246);

enum Board {
    Lanes(m36_jeux::lanes::Run),
    Aim(m36_jeux::aim::Run),
    Glide(Box<glide::Track>),
}

impl Board {
    fn new(map: &TrackMap, g: &GamesConfig, routes: &mut Option<(glide::Shape, Arc<Route>)>) -> Self {
        let level = g.level;
        match g.game {
            Game::Lanes => Self::Lanes(m36_jeux::lanes::Run::new(m36_jeux::lanes::chart(map, level), level)),
            Game::Aim => Self::Aim(m36_jeux::aim::Run::new(m36_jeux::aim::chart(map, level), level)),
            Game::Glide => Self::Glide(Box::new(glide::Track::new(map, level, g, routes))),
        }
    }

    fn sheet(&self) -> &Sheet {
        match self {
            Self::Lanes(r) => &r.sheet,
            Self::Aim(r) => &r.sheet,
            Self::Glide(t) => &t.run.sheet,
        }
    }

    fn over(&self) -> bool {
        match self {
            Self::Lanes(r) => r.over(),
            Self::Aim(r) => r.over(),
            Self::Glide(t) => t.run.over(),
        }
    }

    fn end(&self) -> f64 {
        match self {
            Self::Lanes(r) => r.end(),
            Self::Aim(r) => r.end(),
            Self::Glide(t) => t.run.end(),
        }
    }

    fn game(&self) -> Game {
        match self {
            Self::Lanes(_) => Game::Lanes,
            Self::Aim(_) => Game::Aim,
            Self::Glide(_) => Game::Glide,
        }
    }

    /// Règle jouée, pour les jeux qui en ont plusieurs.
    fn rules(&self) -> Option<Rules> {
        if let Self::Glide(t) = self { Some(t.run.rules) } else { None }
    }
}

struct Round {
    track: i64,
    title: String,
    map: Arc<TrackMap>,
    board: Board,
    level: Level,
    demo: bool,
    /// Secondes avant que le titre parte ou reparte.
    wait: f32,
    begun: bool,
    paused: bool,
    /// Position du titre au passage précédent, en millisecondes.
    last: f64,
    /// Secondes sans lecture alors que la partie est lancée.
    quiet: f32,
    down: [bool; 5],
    /// Doigts posés et leur piste.
    fingers: Vec<(u64, usize)>,
    /// Commandes enfoncées dans « Cibles », et place de la main.
    grips: u32,
    hand: [f32; 2],
}

struct DelayTest {
    taps: Taps,
    /// Retard du son déjà mesuré : l'image est alors à l'essai.
    sound: Option<f64>,
    flash: Instant,
}

#[derive(Default)]
enum Phase {
    #[default]
    Menu,
    Round(Box<Round>),
    Results(Box<Round>, bool),
    Delay(DelayTest),
    Keys(keys::Page),
}

/// Ce qui change l'aperçu : morceau, niveau, règle, décor, vitesse.
type Wish = (u64, Level, Rules, Place, u32);

#[derive(Default)]
pub struct Arcade {
    phase: Phase,
    fx: Fx,
    pad: Option<Pad>,
    /// Meilleurs résultats du titre affiché.
    best: (Option<u64>, BTreeMap<String, Best>),
    device: String,
    /// Vue des jeux ouverte, et musique à reprendre en la quittant.
    open: bool,
    resume: bool,
    /// Dernière route calculée.
    routes: Option<(glide::Shape, Arc<Route>)>,
    /// Aperçu du menu, et instant montré.
    preview: Option<(Wish, f64, glide::Track)>,
    /// Dernière image 3D du jeu : passé un délai, sa mémoire est rendue.
    drawn: Option<Instant>,
}

impl Arcade {
    // `score`, `paused`, `tested`, `aim` et `waits` servent aux essais des gestes.

    /// Vrai si les touches simples appartiennent au jeu.
    pub fn busy(&self) -> bool {
        !matches!(self.phase, Phase::Menu)
    }

    /// Vrai pendant une partie : rien ne doit cacher les notes.
    pub fn playing(&self) -> bool {
        matches!(&self.phase, Phase::Round(r) if !r.paused)
    }

    /// Vrai si une image 3D du jeu est à l'écran.
    pub fn deep(&self) -> bool {
        self.open && self.drawn.is_some()
    }

    pub fn score(&self) -> Option<&Sheet> {
        match &self.phase {
            Phase::Round(r) | Phase::Results(r, _) => Some(r.board.sheet()),
            _ => None,
        }
    }

    pub fn paused(&self) -> bool {
        matches!(&self.phase, Phase::Round(r) if r.paused)
    }

    /// Voie visée dans « Glisse ».
    pub fn aim(&self) -> Option<f32> {
        match &self.phase {
            Phase::Round(r) => {
                if let Board::Glide(t) = &r.board {
                    Some(t.ship.aim)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    pub fn waits(&self) -> bool {
        matches!(&self.phase, Phase::Keys(p) if p.wait.is_some())
    }

    pub fn tested(&self) -> usize {
        if let Phase::Delay(d) = &self.phase { d.taps.count() } else { 0 }
    }
}

fn best_key(game: Game, level: Level, rules: Option<Rules>) -> String {
    let rules = rules.map(|r| format!("-{r:?}")).unwrap_or_default();
    format!("{game:?}{rules}-{level:?}").to_lowercase()
}

/// Commandes des menus.
#[derive(Default)]
struct Nav {
    ok: bool,
    back: bool,
    x: i32,
    y: i32,
}

impl App {
    pub fn toggle_game(&mut self) {
        if self.view == View::Game {
            self.back();
        } else {
            self.go(View::Game);
            (self.arcade.open, self.arcade.resume) = (true, self.state.playing);
            self.arcade.device =
                self.config.audio.output.device.clone().or_else(default_device_id).unwrap_or_default();
            self.arcade.pad.get_or_insert_with(Pad::open);
        }
    }

    // Pour les captures d'écran.
    pub fn demo_game(&mut self) {
        if let Some(Next::Round(r)) = self.vue.map.clone().and_then(|m| self.new_round(m, true)) {
            self.arcade.phase = Phase::Round(r);
        }
    }

    pub fn pause_game(&mut self) {
        if let Phase::Round(r) = &mut self.arcade.phase {
            r.paused = true;
            self.player.execute(Command::Pause);
        }
    }

    pub fn end_game(&mut self) {
        if let Phase::Round(r) = std::mem::take(&mut self.arcade.phase) {
            self.arcade.phase = Phase::Results(r, false);
        }
    }

    pub fn try_delay(&mut self) {
        self.arcade.phase = self.start_delay();
    }

    pub fn edit_game_keys(&mut self) {
        let g = &self.config.games;
        self.arcade.phase = Phase::Keys(keys::Page { set: keys::Set::of(g.game, g.level), wait: Some(1) });
    }

    /// Range le jeu si une autre vue s'affiche.
    pub fn watch_game(&mut self) {
        if self.view == View::Game || !self.arcade.open {
            return;
        }
        self.arcade.open = false;
        if self.arcade.busy() {
            self.metronome(false);
            self.arcade.phase = Phase::Menu;
        }
        // La musique jouait avant les jeux : elle continue après.
        if self.arcade.resume && !self.state.playing {
            self.player.execute(Command::Play);
        }
    }

    fn metronome(&self, on: bool) {
        let blips = &self.player.engine().master.blips;
        blips.metronome.store(if on { BEAT } else { 0 }, Ordering::Relaxed);
        blips.beat_at.store(0, Ordering::Relaxed);
    }

    pub fn game_view(&mut self, ui: &mut Ui) {
        let rect = ui.max_rect();
        let mut phase = std::mem::take(&mut self.arcade.phase);
        self.game_back(ui, rect, &phase);
        self.arcade.fx.step(self.dt);
        let next = match &mut phase {
            Phase::Menu => self.game_menu(ui),
            Phase::Round(r) => self.game_round(ui, rect, r),
            Phase::Results(r, record) => self.game_results(ui, r, *record),
            Phase::Delay(d) => self.game_delay(ui, rect, d),
            Phase::Keys(p) => self.game_keys(ui, p),
        };
        self.arcade.phase = match (next, phase) {
            (Some(Next::Results), Phase::Round(r)) => {
                let record = self.keep_best(&r);
                Phase::Results(r, record)
            }
            (Some(Next::Menu | Next::Results), _) => Phase::Menu,
            (Some(Next::Round(r)), _) => Phase::Round(r),
            (Some(Next::Delay), _) => self.start_delay(),
            (Some(Next::Keys(set)), _) => Phase::Keys(keys::Page { set, wait: None }),
            (None, phase) => phase,
        };
        if self.arcade.playing() || matches!(self.arcade.phase, Phase::Delay(_)) {
            self.animated = true;
        } else if self.arcade.pad.as_ref().is_some_and(Pad::connected) {
            // Une manette ne réveille pas la fenêtre : il faut l'écouter.
            ui.ctx().request_repaint_after(Duration::from_millis(40));
        }
    }

    /// Fond de la vue : la route de « Glisse », ou l'animation choisie, assombrie.
    fn game_back(&mut self, ui: &mut Ui, rect: Rect, phase: &Phase) {
        let p = ui.painter().with_clip_rect(rect);
        match phase {
            // Pendant la partie, l'image vient après les commandes : aucun retard.
            Phase::Round(r) if matches!(r.board, Board::Glide(_)) && !r.paused => return,
            Phase::Round(r) | Phase::Results(r, _) => {
                if let Board::Glide(t) = &r.board {
                    self.paint_glide(&p, rect, t, r.last);
                    p.rect_filled(rect, 0.0, Color32::from_black_alpha(110));
                    return;
                }
            }
            Phase::Menu if self.config.games.game == Game::Glide => {
                // Le menu se range à gauche si la place le permet : l'aperçu reste visible.
                let side = if rect.width() > WIDE_MENU { MENU + 60.0 } else { 0.0 };
                let view = Rect::from_min_max(rect.min + vec2(side, 0.0), rect.max);
                if self.preview_glide(ui, view) {
                    let shade = if side > 0.0 { rect.with_max_x(view.left()) } else { rect };
                    let dark = if side > 0.0 {
                        mix(self.theme.background, Color32::BLACK, 0.3)
                    } else {
                        Color32::from_black_alpha(130)
                    };
                    p.rect_filled(shade, 0.0, dark);
                    return;
                }
            }
            _ => {}
        }
        self.paint_visual(ui, rect, None);
        let round = matches!(phase, Phase::Round(r) if !r.paused);
        p.rect_filled(rect, 0.0, Color32::from_black_alpha(if round { 135 } else { 170 }));
    }

    fn nav(&mut self, ui: &Ui) -> Nav {
        let mut n = ui.input(|i| Nav {
            ok: i.key_pressed(Key::Enter),
            back: i.key_pressed(Key::Escape),
            x: i32::from(i.key_pressed(Key::ArrowRight)) - i32::from(i.key_pressed(Key::ArrowLeft)),
            y: i32::from(i.key_pressed(Key::ArrowDown)) - i32::from(i.key_pressed(Key::ArrowUp)),
        });
        if ui.ctx().memory(|m| m.focused().is_some()) {
            // Un bouton choisi au clavier garde ses touches.
            (n.ok, n.x, n.y) = (false, 0, 0);
        }
        for (k, down) in self.arcade.pad.as_mut().map(|p| p.poll(5)).unwrap_or_default() {
            match k {
                _ if !down => {}
                Knob::Fire | Knob::Start => n.ok = true,
                Knob::Back => n.back = true,
                Knob::Left => n.x -= 1,
                Knob::Right => n.x += 1,
                Knob::Up => n.y -= 1,
                Knob::Down => n.y += 1,
                Knob::Lane(_) => {}
            }
        }
        if self.dialog.is_some() { Nav::default() } else { n }
    }

    // --- Menu ----------------------------------------------------------------------------

    fn load_best(&mut self, seed: u64) {
        if self.arcade.best.0 != Some(seed) {
            let text = self.library.get_value(&format!("jeu:{seed:016x}")).ok().flatten();
            let known = text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            self.arcade.best = (Some(seed), known);
        }
    }

    fn keep_best(&mut self, r: &Round) -> bool {
        let new = Best::from(r.board.sheet());
        if r.demo || new.score == 0 {
            return false;
        }
        self.load_best(r.map.seed);
        let key = best_key(r.board.game(), r.level, r.board.rules());
        if self.arcade.best.1.get(&key).is_some_and(|b| b.score >= new.score) {
            return false;
        }
        self.arcade.best.1.insert(key, new);
        if let Ok(text) = serde_json::to_string(&self.arcade.best.1) {
            let r = self.library.set_value(&format!("jeu:{:016x}", r.map.seed), &text);
            self.check(r);
        }
        true
    }

    fn new_round(&mut self, map: Arc<TrackMap>, demo: bool) -> Option<Next> {
        let track = self.state.track.clone()?;
        let level = self.config.games.level;
        let board = Board::new(&map, &self.config.games, &mut self.arcade.routes);
        if board.over() {
            self.error("Ce morceau n'a pas assez de notes marquées pour ce niveau");
            return None;
        }
        if self.state.loop_range.is_some() {
            self.player.execute(Command::SetLoop(None));
        }
        self.player.execute(Command::Pause);
        self.player.execute(Command::Seek(0.0));
        self.arcade.fx = Fx::default();
        Some(Next::Round(Box::new(Round {
            track: track.id,
            title: track.title.clone(),
            map,
            board,
            level,
            demo,
            wait: LEAD,
            begun: false,
            paused: false,
            last: 0.0,
            quiet: 0.0,
            down: [false; 5],
            fingers: Vec::new(),
            grips: 0,
            hand: [m36_jeux::aim::WIDE / 2.0, 0.5],
        })))
    }

    fn game_menu(&mut self, ui: &mut Ui) -> Option<Next> {
        let t = self.theme.clone();
        let nav = self.nav(ui);
        if nav.back {
            let ctx = ui.ctx().clone();
            if self.fullscreen {
                self.set_fullscreen(&ctx, false)
            } else {
                self.back()
            }
            return None;
        }
        let g = &mut self.config.games;
        if nav.x != 0 {
            g.game = Game::ALL[(g.game as i32 + nav.x).clamp(0, 2) as usize];
        }
        g.level = Level::ALL[(g.level as i32 + nav.y).clamp(0, 3) as usize];
        let track = self.state.track.clone();
        let map = self.vue.map.clone();
        if let Some(m) = &map {
            self.load_best(m.seed);
        }
        let mut next = None;
        let side =
            self.config.games.game == Game::Glide && map.is_some() && ui.max_rect().width() > WIDE_MENU;
        card_at(ui, &t, MENU, side, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Jeux").font(bold(24.0)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Fermer").on_hover_text("J ou Échap").clicked() {
                        self.back();
                    }
                });
            });
            match &track {
                Some(tr) => dim(ui, &t, format!("{} — {}", tr.title, tr.artist)),
                None => dim(ui, &t, "Lancez d'abord un titre de votre bibliothèque."),
            };
            ui.add_space(10.0);
            // Une petite fenêtre resserre les cases plutôt que de les couper.
            let gap = ui.spacing().item_spacing.x;
            let part = |ui: &Ui, n: f32| (ui.available_width() - gap * (n - 1.0)) / n;
            let third = part(ui, 3.0);
            ui.horizontal(|ui| {
                for (g, text) in [
                    (Game::Lanes, "Des notes avancent vers vous. Une touche par piste."),
                    (Game::Aim, "Des cercles apparaissent. Touchez-les quand l'anneau se referme."),
                    (Game::Glide, "Une route née du morceau. Assortissez les blocs."),
                ] {
                    if choice(ui, &t, third, [g.name(), text], self.config.games.game == g).clicked() {
                        self.config.games.game = g;
                    }
                }
            });
            ui.add_space(8.0);
            let game = self.config.games.game;
            let quarter = part(ui, 4.0);
            let rules = (game == Game::Glide).then_some(self.config.games.rules);
            ui.horizontal(|ui| {
                for l in Level::ALL {
                    let best = self.arcade.best.1.get(&best_key(game, l, rules)).copied();
                    let best = best.filter(|_| map.is_some());
                    if level_button(ui, &t, quarter, l, best, self.config.games.level == l).clicked() {
                        self.config.games.level = l;
                    }
                }
            });
            ui.add_space(10.0);
            if game == Game::Glide {
                self.glide_options(ui);
                ui.add_space(8.0);
            }
            dim(ui, &t, commands(&self.config.games));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                match &map {
                    Some(m) => {
                        let go = primary(ui, &t, "Jouer").clicked() || nav.ok;
                        let demo = ui.button("Démonstration").clicked();
                        if go || demo {
                            next = self.new_round(m.clone(), demo);
                        }
                    }
                    None if track.as_ref().is_some_and(|x| self.vue.maps.settled(x.id)) => {
                        dim(ui, &t, "Ce titre ne peut pas être analysé : choisissez-en un autre.");
                    }
                    None if track.is_some() => {
                        ui.spinner();
                        dim(ui, &t, "Analyse du morceau…");
                    }
                    None => {}
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let set = self.config.games.delays.get(&self.arcade.device);
                    let text = set.map_or("Caler le son…".into(), |d| format!("Calage : {:.0} ms", d[0]));
                    let help = "À faire une fois par casque ou enceinte, surtout en Bluetooth : \
                                le jeu saura quand vous entendez vraiment chaque note.";
                    if ui.button(text).on_hover_text(help).clicked() {
                        next = Some(Next::Delay);
                    }
                    if ui.button("Touches…").on_hover_text("Choisir les touches de chaque jeu").clicked() {
                        next = Some(Next::Keys(keys::Set::of(game, self.config.games.level)));
                    }
                });
            });
            ui.add_space(8.0);
            let narrow = ui.available_width() < 500.0;
            let rolls = game != Game::Aim;
            let speed = |ui: &mut Ui, v: &mut f32| {
                ui.label("Défilement");
                ui.spacing_mut().slider_width = 90.0;
                ui.add(egui::Slider::new(v, 0.6..=1.8).step_by(0.1).fixed_decimals(1));
            };
            ui.horizontal(|ui| {
                let g = &mut self.config.games;
                ui.checkbox(&mut g.sounds, "Son des touches");
                ui.checkbox(&mut g.effects, "Éclats et secousses");
                if rolls && !narrow {
                    speed(ui, &mut g.speed);
                }
            });
            if rolls && narrow {
                ui.horizontal(|ui| speed(ui, &mut self.config.games.speed));
            }
        });
        next
    }

    // --- Partie --------------------------------------------------------------------------

    fn delays(&self) -> [f64; 2] {
        self.config.games.delays.get(&self.arcade.device).copied().unwrap_or(USUAL)
    }

    fn game_round(&mut self, ui: &mut Ui, rect: Rect, r: &mut Round) -> Option<Next> {
        if self.state.track.as_ref().map(|t| t.id) != Some(r.track) {
            return Some(Next::Results);
        }
        if r.paused {
            // Rien ne bouge : aucune image à redemander.
            return self.game_pause(ui, r);
        }
        // Sur un écran à 165 Hz : une image sur trois, ou sur deux si la carte graphique y a droit.
        let u = &self.config.ui;
        let gap = if u.gpu_limit > 10.0 || u.fps == Fps::Screen { 11 } else { 13 };
        ui.ctx()
            .request_repaint_after(Duration::from_millis(gap).saturating_sub(self.last_paint().elapsed()));
        // Horloge : celle du son joué, sauf pendant le décompte.
        let place = self.place * 1000.0;
        if r.wait > 0.0 {
            r.wait -= self.dt;
            if r.wait <= 0.0 {
                self.player.execute(Command::Play);
                r.begun = true;
                r.quiet = 0.0;
            }
        } else {
            r.quiet = if self.state.playing { 0.0 } else { r.quiet + self.dt };
            if place < r.last - 1500.0 {
                return Some(Next::Results);
            }
        }
        let ms = if r.begun { place } else { f64::from(-r.wait.max(0.0)) * 1000.0 };
        r.last = ms;
        let [sound, image] = self.delays();
        let judged = ms - sound;
        let drawn = judged + image;
        if (r.board.over() && judged > r.board.end() + 1100.0)
            || (r.begun && place + 60.0 >= self.state.duration * 1000.0)
        {
            return Some(Next::Results);
        }
        let effects = self.config.games.effects;
        let tier = self.vue.tier().effects;
        let shift = if effects { self.arcade.fx.offset() } else { vec2(0.0, 0.0) };
        let view = rect.translate(shift);
        let events = ui.input(|i| i.events.clone());
        let lanes = if let Board::Lanes(x) = &r.board { x.chart.lanes } else { 5 };
        let knobs = self.arcade.pad.as_mut().map(|p| p.poll(lanes)).unwrap_or_default();
        let stop = events.iter().any(|e| matches!(e, Event::Key { key: Key::Escape, pressed: true, .. }))
            || knobs.contains(&(Knob::Start, true))
            || r.quiet > 0.5;
        if stop {
            r.paused = true;
            (r.down, r.grips) = ([false; 5], 0);
            r.fingers.clear();
            self.player.execute(Command::Pause);
            return None;
        }
        let p = ui.painter().with_clip_rect(rect);
        let mut sounds = 0;
        let bound = keys::bound(&self.config.games.keys, keys::Set::of(r.board.game(), r.level));
        match &mut r.board {
            Board::Lanes(run) => {
                let road = lanes::Road::new(view, lanes);
                let mut hits = Vec::new();
                if r.demo {
                    hits = run.demo(judged);
                    for (l, d) in r.down.iter_mut().enumerate() {
                        *d =
                            self.arcade.fx.flash.get(l).is_some_and(|f| *f > 0.6)
                                || run.chart.notes.iter().zip(&run.states).any(|(n, s)| {
                                    *s == m36_jeux::lanes::State::Held && usize::from(n.lane) == l
                                });
                    }
                } else {
                    for (lane, press) in lane_moves(&events, &knobs, &road, &bound, &mut r.fingers) {
                        if press {
                            hits.extend(run.press(lane as u8, judged));
                        } else {
                            run.release(lane as u8, judged);
                        }
                        r.down[lane] = press;
                    }
                    hits.extend(run.advance(judged));
                }
                for h in hits {
                    let lane = usize::from(h.lane);
                    sounds += u32::from(h.grade != Grade::Miss);
                    let color = lanes::COLORS[lane];
                    self.arcade.fx.hit(h.grade, road.target(lane), color, Some(lane), effects && tier);
                }
                let scene = lanes::Scene {
                    run,
                    map: &r.map,
                    ms: drawn,
                    look: lanes::look_ahead(r.level, self.config.games.speed),
                    down: &r.down,
                    text: WHITE,
                    keys: &bound,
                };
                lanes::draw(&p, &road, &scene, &self.arcade.fx);
            }
            Board::Aim(run) => {
                let field = aim::Field::new(view);
                let mut hits = Vec::new();
                let stick = self.arcade.pad.as_ref().map_or([0.0; 2], Pad::stick);
                if r.demo {
                    (r.hand, hits) = run.demo(judged);
                } else {
                    let unit = field.rect.height();
                    r.hand = [0, 1].map(|i| r.hand[i] + stick[i] * self.dt * 1.7);
                    if ui.input(|i| i.pointer.delta() != vec2(0.0, 0.0))
                        && let Some(at) = ui.input(|i| i.pointer.latest_pos())
                    {
                        r.hand = field.find(at);
                    }
                    r.hand = [r.hand[0].clamp(0.0, field.rect.width() / unit), r.hand[1].clamp(0.0, 1.0)];
                    for (at, bit, press) in aim_moves(&events, &knobs, &bound) {
                        if let Some(at) = at {
                            r.hand = field.find(at);
                        }
                        if press {
                            hits.extend(run.press(r.hand, judged));
                            r.grips |= bit;
                        } else {
                            r.grips &= !bit;
                        }
                    }
                    hits.extend(run.advance(judged, (r.grips != 0).then_some(r.hand)));
                }
                let colors = [self.theme.primary, self.theme.secondary];
                for h in hits {
                    sounds += u32::from(h.grade != Grade::Miss);
                    let at = field.place(h.at);
                    self.arcade.fx.hit(h.grade, at, colors[0], None, effects && tier);
                }
                aim::draw(&p, &field, run, drawn, colors, &self.arcade.fx);
                if r.demo || stick != [0.0; 2] {
                    aim::hand(&p, field.place(r.hand), colors[1]);
                }
            }
            Board::Glide(track) => {
                if !r.demo {
                    track.steer(ui, rect, &bound, self.arcade.pad.as_ref(), &knobs, self.dt);
                }
                sounds = track.play(judged, self.dt, r.demo);
                self.paint_glide(&p, rect, track, drawn);
                ui.ctx().set_cursor_icon(egui::CursorIcon::None);
            }
        }
        if sounds > 0 && self.config.games.sounds {
            self.player.engine().master.blips.hits.fetch_add(1, Ordering::Relaxed);
        }
        self.arcade.fx.draw(&p);
        self.game_head(&p, rect, r);
        if r.wait > 0.0 {
            let n = (r.wait.ceil() as u32).to_string();
            p.text(rect.center() - vec2(0.0, 40.0), Align2::CENTER_CENTER, n, bold(84.0), WHITE);
        }
        None
    }

    /// Score, série et avancement.
    fn game_head(&self, p: &egui::Painter, rect: Rect, r: &Round) {
        let s = r.board.sheet();
        let k = (rect.height() / 820.0).clamp(0.7, 1.6);
        let total = (self.state.duration * 1000.0).max(1.0);
        let done = (r.last / total).clamp(0.0, 1.0) as f32;
        let bar = Rect::from_min_size(rect.min, vec2(rect.width(), 4.0));
        p.rect_filled(bar, 0.0, Color32::from_white_alpha(30));
        p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * done, 4.0)), 0.0, self.theme.primary);
        let text = |at: Pos2, a: Align2, s: String, size: f32, c: Color32, strong: bool| {
            let font = if strong { bold(size * k) } else { FontId::proportional(size * k) };
            p.text(at + vec2(1.5, 1.5), a, &s, font.clone(), Color32::from_black_alpha(180));
            p.text(at, a, s, font, c);
        };
        let soft = Color32::from_white_alpha(170);
        let left = rect.left_top() + vec2(24.0, 22.0) * k;
        text(left, Align2::LEFT_TOP, thousands(s.score), 34.0, WHITE, true);
        let name = if r.demo { format!("{} — démonstration", r.title) } else { r.title.clone() };
        text(left + vec2(0.0, 44.0 * k), Align2::LEFT_TOP, name, 15.0, soft, false);
        let right = rect.right_top() + vec2(-24.0, 22.0) * k;
        if s.total() > 0 {
            let exact = format!("{:.1} %", s.accuracy() * 100.0).replace('.', ",");
            text(right, Align2::RIGHT_TOP, exact, 28.0, WHITE, true);
        }
        let hint = format!("{} — Échap : pause", r.level.name());
        text(right + vec2(0.0, 44.0 * k), Align2::RIGHT_TOP, hint, 15.0, soft, false);
        if s.combo > 1 {
            let at = pos2(rect.left() + 24.0 * k, rect.bottom() - 26.0 * k);
            text(at, Align2::LEFT_BOTTOM, format!("{} à la suite", s.combo), 26.0, WHITE, true);
            if s.multiplier() > 1 {
                let color = mix(self.theme.secondary, Color32::WHITE, 0.25);
                let up = at - vec2(0.0, 36.0 * k);
                text(up, Align2::LEFT_BOTTOM, format!("× {}", s.multiplier()), 40.0, color, true);
            }
        }
    }

    fn game_pause(&mut self, ui: &mut Ui, r: &mut Round) -> Option<Next> {
        let t = self.theme.clone();
        let nav = self.nav(ui);
        let space = ui.input(|i| i.key_pressed(Key::Space));
        let mut next = None;
        card(ui, &t, 340.0, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Pause").font(bold(24.0)));
                dim(ui, &t, &r.title);
                ui.add_space(12.0);
                if primary(ui, &t, "Reprendre").clicked() || nav.ok || nav.back || space {
                    r.paused = false;
                    r.quiet = 0.0;
                    r.wait = if r.begun { RESUME } else { r.wait.max(RESUME) };
                }
                if ui.button("Recommencer").clicked() {
                    next = self.new_round(r.map.clone(), r.demo);
                }
                if ui.button("Changer de jeu ou de niveau").clicked() {
                    next = Some(Next::Menu);
                }
                if ui.button("Quitter").clicked() {
                    next = Some(Next::Menu);
                    self.back();
                }
            });
        });
        next
    }

    fn game_results(&mut self, ui: &mut Ui, r: &Round, record: bool) -> Option<Next> {
        let t = self.theme.clone();
        let nav = self.nav(ui);
        let s = r.board.sheet();
        let mut next = None;
        card(ui, &t, 420.0, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(&r.title).font(bold(20.0)));
                let rules = r.board.rules().map(|x| format!(" — {}", x.name())).unwrap_or_default();
                dim(ui, &t, format!("{}{rules} — {}", r.board.game().name(), r.level.name()));
                ui.add_space(6.0);
                let stars: String =
                    (0..5).map(|i| if i < s.stars() { icon::STAR } else { icon::STAR_EMPTY }).collect();
                ui.label(RichText::new(stars).font(icons(30.0)).color(t.secondary));
                ui.label(RichText::new(thousands(s.score)).font(bold(40.0)));
                if r.demo {
                    dim(ui, &t, "Démonstration : ce score n'est pas gardé.");
                } else if record {
                    ui.label(RichText::new("Nouveau record").color(t.accent).font(bold(16.0)));
                }
                ui.add_space(8.0);
            });
            egui::Grid::new("resultats").num_columns(2).spacing([40.0, 6.0]).show(ui, |ui| {
                let exact = format!("{:.1} %", s.accuracy() * 100.0).replace('.', ",");
                let rows = if let Board::Glide(g) = &r.board {
                    let y = g.run.tally;
                    let mut rows = vec![
                        ("Blocs pris", y.taken.to_string()),
                        ("Blocs assortis", y.cleared.to_string()),
                        ("Plus grand groupe", y.largest.to_string()),
                        ("Plus longue série", s.longest.to_string()),
                        ("Colonnes débordées", y.spills.to_string()),
                    ];
                    if g.run.rules == Rules::Dodge {
                        rows.push(("Gris touchés", y.greys.to_string()));
                        rows.push(("Blocs manqués", y.missed.to_string()));
                    }
                    rows
                } else {
                    vec![
                        ("Précision", exact),
                        ("Plus longue série", s.longest.to_string()),
                        ("Parfait", s.counts[0].to_string()),
                        ("Bien", s.counts[1].to_string()),
                        ("Raté", s.counts[2].to_string()),
                    ]
                };
                for (name, value) in rows {
                    ui.label(name);
                    ui.label(RichText::new(value).strong());
                    ui.end_row();
                }
            });
            // Un écart constant vient du matériel, pas du joueur.
            let drift = s.drift();
            if !r.demo && s.counts[0] + s.counts[1] >= 20 && drift.abs() > 22.0 {
                ui.add_space(6.0);
                let side = if drift > 0.0 { "en retard" } else { "en avance" };
                dim(
                    ui,
                    &t,
                    format!(
                        "Vos gestes arrivent en moyenne {:.0} ms {side}. Un calage du son peut aider.",
                        drift.abs()
                    ),
                );
                if ui.button("Corriger cet écart").clicked() {
                    let mut d = self.delays();
                    d[0] = (d[0] + drift).clamp(-60.0, 600.0);
                    self.config.games.delays.insert(self.arcade.device.clone(), d);
                    self.info(format!("Calage du son : {:.0} ms", d[0]));
                }
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if primary(ui, &t, "Rejouer").clicked() || nav.ok {
                    let same = self.state.track.as_ref().is_some_and(|x| x.id == r.track);
                    if same {
                        next = self.new_round(r.map.clone(), r.demo);
                    } else {
                        // Le titre suivant a commencé : on joue le nouveau.
                        next = Some(Next::Menu);
                    }
                }
                if ui.button("Menu des jeux").clicked() {
                    next = Some(Next::Menu);
                }
                if ui.button("Quitter").clicked() || nav.back {
                    next = Some(Next::Menu);
                    self.back();
                }
            });
        });
        next
    }

    // --- Calage --------------------------------------------------------------------------

    fn start_delay(&mut self) -> Phase {
        self.player.execute(Command::Pause);
        self.metronome(true);
        Phase::Delay(DelayTest { taps: Taps::default(), sound: None, flash: Instant::now() })
    }

    fn game_delay(&mut self, ui: &mut Ui, rect: Rect, d: &mut DelayTest) -> Option<Next> {
        ui.ctx().request_repaint();
        let t = self.theme.clone();
        let period = f64::from(BEAT);
        let beat = Duration::from_millis(u64::from(BEAT));
        if d.sound.is_some() && d.flash.elapsed() >= beat {
            d.flash += beat;
        }
        let events = ui.input(|i| i.events.clone());
        let knobs = self.arcade.pad.as_mut().map(|p| p.poll(5)).unwrap_or_default();
        let press = events.iter().any(|e| {
            matches!(e, Event::Key { key: Key::Space, pressed: true, repeat: false, .. })
                || matches!(e, Event::Touch { phase: TouchPhase::Start, .. })
        }) || knobs.contains(&(Knob::Fire, true));
        if press && d.taps.result().is_none() {
            let since = if d.sound.is_some() {
                Some(d.flash.elapsed().as_secs_f64() * 1000.0)
            } else {
                let at = self.player.engine().master.blips.beat_at.load(Ordering::Acquire);
                (at > 0).then(|| (micros() as f64 - at as f64) / 1000.0)
            };
            if let Some(s) = since.filter(|s| *s < period * 1.5) {
                d.taps.add(s.max(0.0), period);
            }
        }
        if events.iter().any(|e| matches!(e, Event::Key { key: Key::Escape, pressed: true, .. })) {
            self.metronome(false);
            return Some(Next::Menu);
        }
        if d.sound.is_some() && d.taps.result().is_none() {
            let glow = (1.0 - d.flash.elapsed().as_secs_f32() * 6.0).max(0.0);
            let at = pos2(rect.center().x, rect.top() + rect.height() * 0.2);
            ui.painter().circle_filled(at, 46.0, mix(Color32::from_gray(40), WHITE, glow));
        }
        let mut next = None;
        card(ui, &t, 460.0, |ui| {
            let ear = d.sound.is_none();
            ui.label(RichText::new(if ear { "Caler le son" } else { "Caler l'image" }).font(bold(22.0)));
            let text = if ear {
                "Écoutez le métronome et appuyez sur Espace en même temps que chaque battement."
            } else {
                "Maintenant sans le son : appuyez sur Espace à chaque éclair du rond."
            };
            ui.label(text);
            ui.add_space(8.0);
            match d.taps.result() {
                None => {
                    let share = d.taps.count() as f32 / ENOUGH as f32;
                    ui.add(egui::ProgressBar::new(share).desired_height(8.0));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Annuler").clicked() {
                            next = Some(Next::Menu);
                        }
                        if !ear && ui.button("Passer cette étape").clicked() {
                            next = self.keep_delay(d.sound, 0.0);
                        }
                    });
                }
                Some((found, spread)) => {
                    let found = found.clamp(-60.0, 600.0);
                    ui.label(RichText::new(format!("Décalage : {found:.0} ms")).font(bold(18.0)));
                    if spread > 30.0 {
                        dim(ui, &t, "Vos appuis varient beaucoup : un second essai sera plus sûr.");
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if primary(ui, &t, if ear { "Continuer" } else { "Enregistrer" }).clicked() {
                            if ear {
                                self.metronome(false);
                                (d.sound, d.taps, d.flash) = (Some(found), Taps::default(), Instant::now());
                            } else {
                                next = self.keep_delay(d.sound, found);
                            }
                        }
                        if ui.button("Recommencer").clicked() {
                            d.taps = Taps::default();
                        }
                        if ui.button("Annuler").clicked() {
                            next = Some(Next::Menu);
                        }
                    });
                }
            }
        });
        if next.is_some() {
            self.metronome(false);
        }
        next
    }

    fn keep_delay(&mut self, sound: Option<f64>, image: f64) -> Option<Next> {
        let d = [sound.unwrap_or(USUAL[0]).round(), image.round()];
        self.config.games.delays.insert(self.arcade.device.clone(), d);
        self.info("Calage enregistré pour cette sortie audio");
        Some(Next::Menu)
    }
}

enum Next {
    Menu,
    Keys(keys::Set),
    Round(Box<Round>),
    Results,
    Delay,
}

/// Pistes enfoncées ou relâchées : clavier, manette, doigts et souris.
fn lane_moves(
    events: &[Event],
    knobs: &[(Knob, bool)],
    road: &lanes::Road,
    keys: &[(Key, String)],
    fingers: &mut Vec<(u64, usize)>,
) -> Vec<(usize, bool)> {
    let touch = events.iter().any(|e| matches!(e, Event::Touch { .. }));
    let mut out = Vec::new();
    for e in events {
        match e {
            Event::Key { key, physical_key, pressed, repeat: false, .. } => {
                let k = physical_key.unwrap_or(*key);
                out.extend(keys.iter().position(|x| x.0 == k).map(|l| (l, *pressed)));
            }
            Event::Touch { id, phase, pos, .. } => finger(fingers, &mut out, id.0, *phase, *pos, road),
            // Le premier doigt imite aussi la souris : il ne compte qu'une fois.
            Event::PointerButton { pos, button: PointerButton::Primary, pressed, .. } if !touch => {
                let phase = if *pressed { TouchPhase::Start } else { TouchPhase::End };
                finger(fingers, &mut out, u64::MAX, phase, *pos, road);
            }
            _ => {}
        }
    }
    out.extend(knobs.iter().filter_map(|(k, d)| if let Knob::Lane(l) = k { Some((*l, *d)) } else { None }));
    out
}

fn finger(
    fingers: &mut Vec<(u64, usize)>,
    out: &mut Vec<(usize, bool)>,
    id: u64,
    phase: TouchPhase,
    at: Pos2,
    road: &lanes::Road,
) {
    match phase {
        TouchPhase::Start => {
            if let Some(l) = road.lane_at(at) {
                fingers.push((id, l));
                out.push((l, true));
            }
        }
        TouchPhase::End | TouchPhase::Cancel => {
            fingers.retain(|f| {
                if f.0 == id {
                    out.push((f.1, false));
                }
                f.0 != id
            });
        }
        TouchPhase::Move => {}
    }
}

/// Appuis dans « Cibles » : place si elle est connue, commande, enfoncée ou non.
fn aim_moves(
    events: &[Event],
    knobs: &[(Knob, bool)],
    keys: &[(Key, String)],
) -> Vec<(Option<Pos2>, u32, bool)> {
    let touch = events.iter().any(|e| matches!(e, Event::Touch { .. }));
    let mut out = Vec::new();
    for e in events {
        match e {
            Event::Key { key, physical_key, pressed, repeat: false, .. } => {
                let k = physical_key.unwrap_or(*key);
                out.extend(keys.iter().position(|x| x.0 == k).map(|i| (None, 1 << i, *pressed)));
            }
            Event::Touch { phase, pos, .. } if *phase != TouchPhase::Move => {
                out.push((Some(*pos), 1 << 8, *phase == TouchPhase::Start));
            }
            Event::PointerButton { pos, button: PointerButton::Primary, pressed, .. } if !touch => {
                out.push((Some(*pos), 1 << 9, *pressed));
            }
            _ => {}
        }
    }
    out.extend(knobs.iter().filter(|(k, _)| *k == Knob::Fire).map(|(_, d)| (None, 1 << 10, *d)));
    out
}

fn commands(g: &GamesConfig) -> String {
    let keys = keys::bound(&g.keys, keys::Set::of(g.game, g.level));
    let names = keys.iter().map(|k| k.1.as_str()).collect::<Vec<_>>().join(", ");
    match g.game {
        Game::Lanes => format!("Touches : {names}. Manette, doigts et souris conviennent aussi."),
        Game::Aim => {
            format!("Souris, doigt ou manette pour viser. Clic, ou touches {names} pour toucher.")
        }
        Game::Glide => glide::commands(g),
    }
}

fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    out
}

/// Carte au centre de la vue.
fn card(ui: &Ui, t: &Theme, width: f32, body: impl FnOnce(&mut Ui)) {
    card_at(ui, t, width, false, body);
}

/// Carte au centre, ou contre le bord gauche de la vue.
fn card_at(ui: &Ui, t: &Theme, width: f32, side: bool, body: impl FnOnce(&mut Ui)) {
    let view = ui.max_rect();
    let (align, at) = if side {
        let gap = (MENU + 60.0 - width - 44.0) / 2.0;
        (Align2::LEFT_CENTER, vec2(view.left() + gap, view.center().y - ui.ctx().content_rect().center().y))
    } else {
        (Align2::CENTER_CENTER, vec2(0.0, 0.0))
    };
    egui::Area::new(egui::Id::unique("jeu")).anchor(align, at).order(egui::Order::Middle).show(
        ui.ctx(),
        |ui| {
            Frame::NONE.fill(t.surface).corner_radius(t.corner()).inner_margin(Margin::same(22)).show(
                ui,
                |ui| {
                    ui.set_width(width.min(ui.ctx().content_rect().width() - 60.0));
                    body(ui);
                },
            );
        },
    );
}

fn choice(ui: &mut Ui, t: &Theme, width: f32, [name, text]: [&str; 2], on: bool) -> egui::Response {
    let (rect, r) =
        ui.allocate_exact_size(vec2(width, if width < 240.0 { 96.0 } else { 78.0 }), Sense::click());
    let fill = if on { t.selected() } else { mix(t.surface, t.text, if r.hovered() { 0.10 } else { 0.05 }) };
    ui.painter().rect_filled(rect, t.corner(), fill);
    if on || r.has_focus() {
        let edge = Stroke::new(2.0, if on { t.primary } else { t.text });
        ui.painter().rect_stroke(rect, t.corner(), edge, egui::StrokeKind::Inside);
    }
    let inner = egui::UiBuilder::new().max_rect(rect.shrink2(vec2(14.0, 10.0)));
    let mut child = ui.new_child(inner.layout(egui::Layout::top_down(egui::Align::Min)));
    child.add(egui::Label::new(RichText::new(name).font(bold(17.0)).color(t.text)).selectable(false));
    child.add(egui::Label::new(RichText::new(text).size(12.5).color(t.text_dim)).selectable(false).wrap());
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, name));
    r
}

fn level_button(
    ui: &mut Ui,
    t: &Theme,
    width: f32,
    l: Level,
    best: Option<Best>,
    on: bool,
) -> egui::Response {
    let sub = best
        .map_or("pas de score".into(), |b| format!("{} · {:.0} %", thousands(b.score), b.accuracy * 100.0));
    let (rect, r) = ui.allocate_exact_size(vec2(width, 46.0), Sense::click());
    let fill = if on { t.primary } else { mix(t.surface, t.text, if r.hovered() { 0.12 } else { 0.06 }) };
    let color = if on { t.on(t.primary) } else { t.text };
    let p = ui.painter();
    p.rect_filled(rect, t.corner(), fill);
    if r.has_focus() {
        p.rect_stroke(rect, t.corner(), Stroke::new(2.0, t.text), egui::StrokeKind::Inside);
    }
    let c = rect.center();
    p.text(c - vec2(0.0, 8.0), Align2::CENTER_CENTER, l.name(), bold(14.0), color);
    let small = FontId::proportional(11.5);
    p.text(c + vec2(0.0, 11.0), Align2::CENTER_CENTER, &sub, small, color.gamma_multiply(0.8));
    r.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, format!("{} {sub}", l.name()))
    });
    match best {
        Some(b) => r.on_hover_text(format!("Record : {} étoiles, {} notes à la suite", b.stars, b.longest)),
        None => r,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_grouped() {
        assert_eq!((thousands(7).as_str(), thousands(1_234_567).as_str()), ("7", "1\u{202f}234\u{202f}567"));
    }

    #[test]
    fn fingers_and_keys_reach_the_right_lane() {
        let view = Rect::from_min_size(pos2(0.0, 0.0), vec2(1360.0, 820.0));
        for n in 3..=5 {
            let road = lanes::Road::new(view, n);
            let set = [keys::Set::Three, keys::Set::Four, keys::Set::Five][n - 3];
            let keys = keys::bound(&BTreeMap::new(), set);
            for l in 0..n {
                assert_eq!(road.lane_at(road.target(l)), Some(l));
            }
            assert_eq!(road.lane_at(pos2(680.0, 60.0)), None);
            let mut fingers = Vec::new();
            let touch = |phase, lane: usize| Event::Touch {
                device_id: egui::TouchDeviceId(1),
                id: egui::TouchId(lane as u64),
                phase,
                pos: road.target(lane),
                force: None,
            };
            let start = [touch(TouchPhase::Start, 0), touch(TouchPhase::Start, 2)];
            assert_eq!(lane_moves(&start, &[], &road, &keys, &mut fingers), [(0, true), (2, true)]);
            let end = [touch(TouchPhase::End, 0)];
            assert_eq!(lane_moves(&end, &[], &road, &keys, &mut fingers), [(0, false)]);
            assert_eq!(fingers, [(2, 2)]);
            // La même touche physique, quel que soit le clavier.
            let key = Event::Key {
                key: Key::A,
                physical_key: Some(keys[1].0),
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            };
            assert_eq!(lane_moves(&[key], &[], &road, &keys, &mut fingers), [(1, true)]);
        }
    }
}
