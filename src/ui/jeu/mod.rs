//! Jeux de rythme : menu, partie, résultats et calage. Les règles sont dans `m36-jeux` ; ici,
//! seulement l'horloge, les commandes et l'image.

mod aim;
mod catch;
mod delay;
mod drum;
mod fx;
mod glide;
mod keys;
mod lanes;
mod menu;
mod pad;
mod play;
mod results;
mod stage;

use crate::app::App;
use crate::model::View;
use crate::theme::{Theme, mix};
use delay::DelayTest;
use egui::{Align2, Color32, Frame, Key, Margin, Rect, Ui, vec2};
use fx::Fx;
use m36_analyse::TrackMap;
use m36_core::audio::output::default_device_id;
use m36_core::audio::stream::Tempo;
use m36_core::config::GamesConfig;
use m36_core::playback::{Command, PlaybackController};
use m36_jeux::glide::{Place, Rules};
use m36_jeux::tune::Mods;
use m36_jeux::{Best, Game, Level, Life, Sheet, pick, score};
use m36_visuals::glisse::route::Route;
use pad::{Knob, Layout, Pad};
use play::Hands;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Secondes avant la première note.
const LEAD: f32 = 2.4;
/// Largeur du menu, et de la vue à partir de laquelle il laisse place à un aperçu.
const MENU: f32 = 560.0;
const WIDE_MENU: f32 = 1050.0;
const WHITE: Color32 = Color32::from_rgb(240, 242, 246);

enum Board {
    Lanes(m36_jeux::lanes::Run),
    Aim(m36_jeux::aim::Run),
    Drum(m36_jeux::drum::Run),
    Catch(m36_jeux::catch::Run),
    Glide(Box<glide::Track>),
}

/// La même question à la partie en cours, quel que soit le jeu.
macro_rules! ask {
    ($board:expr, $run:ident => $answer:expr) => {
        match $board {
            Board::Lanes($run) => $answer,
            Board::Aim($run) => $answer,
            Board::Drum($run) => $answer,
            Board::Catch($run) => $answer,
            Board::Glide(t) => {
                let $run = &t.run;
                $answer
            }
        }
    };
}

impl Board {
    fn new(
        map: &TrackMap,
        g: &GamesConfig,
        steep: bool,
        routes: &mut Option<(glide::Form, Arc<Route>)>,
    ) -> Self {
        use m36_jeux::aim::Style;
        use m36_jeux::{aim, catch, drum, lanes};
        let (level, mods) = (g.level, g.mods);
        match (g.game, g.style) {
            (Game::Lanes, _) => Self::Lanes(lanes::Run::new(lanes::chart(map, level), level, g.safe)),
            (Game::Aim, Style::Circles) => {
                let mut run = aim::Run::new(aim::chart(map, level), level, mods);
                (run.strict, run.peaks) = (g.strict, pick::peaks(map));
                Self::Aim(run)
            }
            (Game::Aim, Style::Drum) => {
                let mut run = drum::Run::new(drum::chart(map, level), level, mods);
                run.peaks = pick::peaks(map);
                Self::Drum(run)
            }
            (Game::Aim, Style::Catch) => {
                let falls = catch::chart(&aim::chart(map, level), map.seed);
                let mut run = catch::Run::new(falls, level, mods);
                run.peaks = pick::peaks(map);
                Self::Catch(run)
            }
            (Game::Glide, _) => Self::Glide(Box::new(glide::Track::new(map, level, g, steep, routes))),
        }
    }

    fn sheet(&self) -> &Sheet {
        ask!(self, r => &r.sheet)
    }

    fn over(&self) -> bool {
        ask!(self, r => r.over())
    }

    fn end(&self) -> f64 {
        ask!(self, r => r.end())
    }

    fn life(&self) -> Option<Life> {
        match self {
            Self::Lanes(r) => Some(r.life),
            Self::Aim(r) => Some(r.life),
            Self::Drum(r) => Some(r.life),
            Self::Catch(r) => Some(r.life),
            Self::Glide(_) => None,
        }
    }

    fn game(&self) -> Game {
        match self {
            Self::Lanes(_) => Game::Lanes,
            Self::Glide(_) => Game::Glide,
            _ => Game::Aim,
        }
    }
}

struct Round {
    track: i64,
    title: String,
    map: Arc<TrackMap>,
    board: Board,
    level: Level,
    mods: Mods,
    /// Variante jouée, et sa place dans les classements.
    label: String,
    kind: String,
    ranked: bool,
    guitar: bool,
    keys: keys::Set,
    demo: bool,
    /// Secondes avant que le titre parte ou reparte.
    wait: f32,
    begun: bool,
    paused: bool,
    /// Position du titre au passage précédent, en millisecondes.
    last: f64,
    /// Secondes sans lecture alors que la partie est lancée.
    quiet: f32,
    hands: Hands,
}

#[derive(Default)]
enum Phase {
    #[default]
    Menu,
    Round(Box<Round>),
    /// Et la place de la partie dans le classement, si elle y entre.
    Results(Box<Round>, Option<usize>),
    Delay(DelayTest),
    Keys(keys::Page),
    Help,
}

/// Ce qui change l'aperçu : morceau, niveau, règle, décor, vitesse, puis mode fer et route raide.
type Wish = (u64, Level, Rules, Place, u32, [bool; 2]);

pub struct Arcade {
    phase: Phase,
    fx: Fx,
    pad: Option<Pad>,
    /// Meilleurs résultats du titre affiché.
    best: (Option<u64>, BTreeMap<String, Vec<Best>>),
    device: String,
    /// Vue des jeux ouverte, et musique à reprendre en la quittant.
    open: bool,
    resume: bool,
    /// Dernière route calculée.
    routes: Option<(glide::Form, Arc<Route>)>,
    /// Aperçu du menu, et instant montré.
    preview: Option<(Wish, f64, glide::Track)>,
    /// Vitesse choisie par l'auditeur, à rendre après une partie accélérée ou ralentie.
    pub tempo: Option<Tempo>,
    /// Morceau dont les tags ont été lus, et s'ils demandent une route raide.
    steep: (Option<i64>, bool),
    /// Jauge d'énergie à l'écran : un doigt peut la toucher.
    energy: Rect,
    /// Dernière image 3D du jeu : passé un délai, sa mémoire est rendue.
    drawn: Option<Instant>,
}

impl Default for Arcade {
    fn default() -> Self {
        Self {
            phase: Phase::Menu,
            fx: Fx::default(),
            pad: None,
            best: (None, BTreeMap::new()),
            device: String::new(),
            open: false,
            resume: false,
            routes: None,
            preview: None,
            tempo: None,
            steep: (None, false),
            energy: Rect::NOTHING,
            drawn: None,
        }
    }
}

impl Arcade {
    // `score`, `life`, `paused`, `tested`, `aim` et `waits` servent aux essais des gestes.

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

    pub fn life(&self) -> Option<f32> {
        match &self.phase {
            Phase::Round(r) | Phase::Results(r, _) => r.board.life().map(|l| l.value),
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

/// Nom de la variante réglée.
fn label(g: &GamesConfig) -> String {
    match g.game {
        Game::Lanes => if g.direct { "Direct" } else { "Guitare" }.into(),
        Game::Aim => g.style.name().into(),
        Game::Glide => format!("{}{}", g.rules.name(), if g.iron { ", mode fer" } else { "" }),
    }
}

/// Classement où va une partie : jeu, variante et niveau.
fn kind(g: &GamesConfig, level: Level) -> String {
    let way = match g.game {
        Game::Lanes => if g.direct { "direct" } else { "guitare" }.into(),
        Game::Aim => format!("{:?}", g.style),
        Game::Glide => format!("{:?}{}", g.rules, if g.iron { "-fer" } else { "" }),
    };
    format!("{:?}-{way}-{level:?}", g.game).to_lowercase()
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
            self.arcade.phase = Phase::Results(r, None);
        }
    }

    pub fn try_delay(&mut self) {
        self.arcade.phase = self.start_delay();
    }

    pub fn help_game(&mut self) {
        self.arcade.phase = Phase::Help;
    }

    pub fn edit_game_keys(&mut self) {
        let set = keys::Set::of(&self.config.games);
        self.arcade.phase = Phase::Keys(keys::Page { set, wait: Some(1) });
    }

    /// Range le jeu si une autre vue s'affiche.
    pub fn watch_game(&mut self) {
        if self.view == View::Game || !self.arcade.open {
            return;
        }
        self.arcade.open = false;
        self.calm_game();
        if self.arcade.busy() {
            self.metronome(false);
            self.arcade.phase = Phase::Menu;
        }
        // La musique jouait avant les jeux : elle continue après.
        if self.arcade.resume && !self.state.playing {
            self.player.execute(Command::Play);
        }
    }

    /// Vitesse du morceau pendant une partie ; à 1, celle de l'auditeur revient.
    fn game_tempo(&mut self, speed: f64) {
        let own = self.arcade.tempo.unwrap_or(self.state.tempo);
        if speed != 1.0 {
            self.arcade.tempo = Some(own);
            self.player.execute(Command::SetTempo(Tempo { speed: own.speed * speed, ..own }));
        } else if self.arcade.tempo.take().is_some() {
            self.player.execute(Command::SetTempo(own));
        }
    }

    /// Hors d'une partie, la musique reprend sa vitesse et sa hauteur, et son écho s'éteint.
    fn calm_game(&mut self) {
        self.game_tempo(1.0);
        let blips = &self.player.engine().master.blips;
        blips.hall.set(0.0);
        blips.bend.set(0.0);
    }

    pub fn game_view(&mut self, ui: &mut Ui) {
        let rect = ui.max_rect();
        let mut phase = std::mem::take(&mut self.arcade.phase);
        self.game_back(ui, rect, &phase);
        self.arcade.fx.step(self.dt);
        let next = match &mut phase {
            Phase::Menu => self.game_menu(ui),
            Phase::Round(r) => self.game_round(ui, rect, r),
            Phase::Results(r, place) => self.game_results(ui, r, *place),
            Phase::Delay(d) => self.game_delay(ui, rect, d),
            Phase::Keys(p) => self.game_keys(ui, p),
            Phase::Help => self.game_help(ui),
        };
        self.arcade.phase = match (next, phase) {
            (Some(Next::Results), Phase::Round(r)) => {
                let place = self.keep_best(&r);
                Phase::Results(r, place)
            }
            (Some(Next::Menu | Next::Results), _) => Phase::Menu,
            (Some(Next::Round(r)), _) => Phase::Round(r),
            (Some(Next::Delay), _) => self.start_delay(),
            (Some(Next::Help), _) => Phase::Help,
            (Some(Next::Keys(set)), _) => Phase::Keys(keys::Page { set, wait: None }),
            (None, phase) => phase,
        };
        if !matches!(self.arcade.phase, Phase::Round(_)) && self.arcade.open {
            self.calm_game();
        }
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
            Phase::Menu | Phase::Help if self.config.games.game == Game::Glide => {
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
        for (k, down) in self.arcade.pad.as_mut().map(|p| p.poll(Layout::Direct(5))).unwrap_or_default() {
            match k {
                _ if !down => {}
                Knob::Fire | Knob::Start => n.ok = true,
                Knob::Back => n.back = true,
                Knob::Left => n.x -= 1,
                Knob::Right => n.x += 1,
                Knob::Up => n.y -= 1,
                Knob::Down => n.y += 1,
                Knob::Lane(_) | Knob::Strum | Knob::Power => {}
            }
        }
        if self.dialog.is_some() { Nav::default() } else { n }
    }

    // --- Scores --------------------------------------------------------------------------

    fn load_best(&mut self, seed: u64) {
        if self.arcade.best.0 != Some(seed) {
            let text = self.library.get_value(&format!("scores:{seed:016x}")).ok().flatten();
            let known = text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            self.arcade.best = (Some(seed), known);
        }
    }

    /// Range la partie dans le classement du titre ; rend sa place si elle y entre.
    fn keep_best(&mut self, r: &Round) -> Option<usize> {
        self.load_best(r.map.seed);
        let new = Best::from(r.board.sheet());
        if r.demo || !r.ranked || new.score == 0 || r.board.sheet().lost {
            return None;
        }
        let list = self.arcade.best.1.entry(r.kind.clone()).or_default();
        let place = score::rank(list, new)?;
        if let Ok(text) = serde_json::to_string(&self.arcade.best.1) {
            let r = self.library.set_value(&format!("scores:{:016x}", r.map.seed), &text);
            self.check(r);
        }
        Some(place)
    }

    fn new_round(&mut self, map: Arc<TrackMap>, demo: bool) -> Option<Next> {
        let track = self.state.track.clone()?;
        let steep = self.config.games.game == Game::Glide && self.steep();
        let g = &self.config.games;
        let board = Board::new(&map, g, steep, &mut self.arcade.routes);
        if board.over() {
            self.error("Ce morceau n'a pas assez de notes marquées pour ce niveau");
            return None;
        }
        let mods = if g.game == Game::Aim { g.mods } else { Mods::default() };
        let round = Round {
            track: track.id,
            title: track.title.clone(),
            map,
            board,
            level: g.level,
            mods,
            label: label(g),
            kind: kind(g, g.level),
            // En « Esquive », seule la perte des boucliers fait échouer ; le mode fer passe avant.
            ranked: !g.safe
                || !(g.game == Game::Lanes || (g.game == Game::Glide && g.rules == Rules::Avoid && !g.iron)),
            guitar: g.game == Game::Lanes && !g.direct,
            keys: keys::Set::of(g),
            demo,
            wait: LEAD,
            begun: false,
            paused: false,
            last: 0.0,
            quiet: 0.0,
            hands: Hands { at: m36_jeux::aim::CENTER, ..Default::default() },
        };
        if self.state.loop_range.is_some() {
            self.player.execute(Command::SetLoop(None));
        }
        self.player.execute(Command::Pause);
        self.player.execute(Command::Seek(0.0));
        self.game_tempo(mods.speed());
        self.arcade.fx = Fx::default();
        Some(Next::Round(Box::new(round)))
    }
}

enum Next {
    Menu,
    Help,
    Keys(keys::Set),
    Round(Box<Round>),
    Results,
    Delay,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_grouped() {
        assert_eq!((thousands(7).as_str(), thousands(1_234_567).as_str()), ("7", "1\u{202f}234\u{202f}567"));
    }

    #[test]
    fn each_way_to_play_has_its_own_ranking() {
        let mut g = GamesConfig::default();
        let mut seen = std::collections::BTreeSet::new();
        for game in Game::ALL {
            g.game = game;
            for direct in [false, true] {
                for style in m36_jeux::aim::Style::ALL {
                    for rules in Rules::ALL {
                        (g.direct, g.style, g.rules) = (direct, style, rules);
                        seen.insert(kind(&g, Level::Hard));
                    }
                }
            }
        }
        assert_eq!(seen.len(), 2 + 3 + 6, "{seen:?}");
        assert!(seen.contains("aim-circles-hard") && seen.contains("lanes-guitare-hard"));
    }
}
