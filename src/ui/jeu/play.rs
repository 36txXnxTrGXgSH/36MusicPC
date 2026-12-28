//! Une partie en cours : horloge, commandes, image, sons et pause.

use super::fx::GOLD;
use super::pad::{Knob, Layout, Pad};
use super::{Board, Next, Round, WHITE, aim, card, catch, drum, keys, lanes, stage, thousands};
use crate::app::App;
use crate::fonts::bold;
use crate::theme::mix;
use crate::widgets::{dim, primary};
use egui::{
    Align2, Color32, Event, FontId, Key, Painter, PointerButton, Pos2, Rect, RichText, TouchPhase, Ui, pos2,
    vec2,
};
use m36_analyse::TrackMap;
use m36_core::audio::blips::Sound;
use m36_core::config::Fps;
use m36_core::playback::{Command, PlaybackController};
use m36_jeux::lanes::{Event as Note, Run as Guitar};
use m36_jeux::tune::Mod;
use m36_jeux::{Game, Grade, Level};
use std::time::Duration;

/// Secondes avant la reprise après une pause.
const RESUME: f32 = 1.5;

/// Ce que tiennent les mains du joueur.
#[derive(Default)]
pub struct Hands {
    /// Doigts posés et leur piste.
    pub fingers: Vec<(u64, usize)>,
    /// Commandes enfoncées, une par bit.
    pub grips: u32,
    /// Place de la main dans « Cibles ».
    pub at: [f32; 2],
    /// Dans « Récolte », la souris ou le doigt mène le panier.
    pub follow: bool,
    /// Lueurs du tambour : centre et bord.
    pub glow: [f32; 2],
}

/// Tout ce qu'il faut pour jouer et dessiner une image.
struct Turn<'a> {
    p: Painter,
    rect: Rect,
    /// La vue, décalée pendant une secousse.
    view: Rect,
    events: Vec<Event>,
    knobs: Vec<(Knob, bool)>,
    keys: Vec<(Key, String)>,
    map: &'a TrackMap,
    level: Level,
    demo: bool,
    /// Instant jugé et instant dessiné, en millisecondes.
    judged: f64,
    drawn: f64,
    /// Éclats permis.
    rich: bool,
    /// Battement en cours, de 1 à 0.
    beat: f32,
}

impl App {
    fn sound(&self, s: Sound) {
        if self.config.games.sounds {
            self.player.engine().master.blips.ask(s);
        }
    }

    pub(super) fn game_round(&mut self, ui: &mut Ui, rect: Rect, r: &mut Round) -> Option<Next> {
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
        // À double vitesse, une seconde du joueur vaut une seconde et demie du morceau.
        let pace = self.state.tempo.speed.max(0.1);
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
        let ms = if r.begun { place } else { f64::from(-r.wait.max(0.0)) * 1000.0 * pace };
        r.last = ms;
        let [sound, image] = self.delays().map(|d| d * pace);
        let judged = ms - sound;
        if (r.board.over() && judged > r.board.end() + 1100.0)
            || (r.begun && place + 60.0 >= self.state.duration * 1000.0)
        {
            return Some(Next::Results);
        }
        let effects = self.config.games.effects;
        let shift = if effects { self.arcade.fx.offset() } else { vec2(0.0, 0.0) };
        let events = ui.input(|i| i.events.clone());
        let layout = match &r.board {
            Board::Lanes(_) if r.guitar => Layout::Guitar,
            Board::Lanes(x) => Layout::Direct(x.chart.lanes),
            Board::Drum(_) => Layout::Direct(4),
            _ => Layout::Direct(5),
        };
        let knobs = self.arcade.pad.as_mut().map(|p| p.poll(layout)).unwrap_or_default();
        let stop = events.iter().any(|e| matches!(e, Event::Key { key: Key::Escape, pressed: true, .. }))
            || knobs.contains(&(Knob::Start, true))
            || r.quiet > 0.5;
        if stop {
            r.paused = true;
            r.hands = Hands { at: r.hands.at, ..Hands::default() };
            if let Board::Lanes(run) = &mut r.board {
                (run.held, run.vibrato) = (0, false);
            }
            self.player.engine().master.blips.bend.set(0.0);
            self.player.execute(Command::Pause);
            return None;
        }
        let turn = Turn {
            p: ui.painter().with_clip_rect(rect),
            rect,
            view: rect.translate(shift),
            events,
            knobs,
            keys: keys::bound(&self.config.games.keys, r.keys),
            map: &r.map,
            level: r.level,
            demo: r.demo,
            judged,
            drawn: judged + image,
            rich: effects && self.vue.tier().effects,
            beat: self.vue.sound.frame.beat,
        };
        let hands = &mut r.hands;
        match &mut r.board {
            Board::Lanes(run) => self.play_lanes(ui, &turn, run, hands, r.guitar),
            Board::Aim(run) => self.play_aim(ui, &turn, run, hands),
            Board::Drum(run) => self.play_drum(&turn, run, hands),
            Board::Catch(run) => self.play_catch(ui, &turn, run, hands),
            Board::Glide(track) => self.play_glide(ui, &turn, track),
        }
        self.arcade.fx.draw(&turn.p);
        self.game_head(&turn.p, rect, r);
        if r.wait > 0.0 {
            let n = (r.wait.ceil() as u32).to_string();
            let at = rect.center() - vec2(0.0, 40.0);
            turn.p.text(at, Align2::CENTER_CENTER, n, bold(84.0), WHITE);
        }
        if r.board.sheet().lost {
            // Jauge vide : la musique s'arrête net.
            self.player.execute(Command::Pause);
            self.sound(Sound::Boo);
            return Some(Next::Results);
        }
        None
    }

    fn play_lanes(&mut self, ui: &Ui, t: &Turn<'_>, run: &mut Guitar, hands: &mut Hands, guitar: bool) {
        let road = lanes::Road::new(t.view, run.chart.lanes);
        let n = run.chart.lanes;
        let mut news = Vec::new();
        if t.demo {
            news = run.demo(t.judged);
        } else {
            let first = if guitar { 5 } else { n };
            let [power, bar] = if guitar { [8, 9] } else { [first, first + 1] };
            for e in &t.events {
                let Event::Key { key, physical_key, pressed, repeat: false, .. } = e else { continue };
                let k = physical_key.unwrap_or(*key);
                match t.keys.iter().position(|x| x.0 == k) {
                    Some(l) if l < n && guitar => news.extend(run.fret(l, *pressed, t.judged)),
                    Some(l) if l < n && *pressed => news.extend(run.tap(l, t.judged)),
                    Some(l) if l < n => run.lift(l),
                    Some(i) if i == power && *pressed => news.extend(run.ignite()),
                    Some(i) if i == bar => hands.grips = u32::from(*pressed),
                    Some(i) if guitar && keys::STRUM.contains(&i) && *pressed => {
                        news.extend(run.strum(t.judged));
                    }
                    _ => {}
                }
            }
            for (k, down) in &t.knobs {
                match k {
                    Knob::Lane(l) if guitar && *l < n => news.extend(run.fret(*l, *down, t.judged)),
                    Knob::Lane(l) if *l < n && *down => news.extend(run.tap(*l, t.judged)),
                    Knob::Lane(l) if *l < n => run.lift(*l),
                    Knob::Strum if *down => news.extend(run.strum(t.judged)),
                    Knob::Power if *down => news.extend(run.ignite()),
                    _ => {}
                }
            }
            // Un doigt ou la souris joue toujours la note directement.
            for (at, lane, press) in finger_moves(&t.events, &road, &mut hands.fingers) {
                match lane {
                    Some(l) if press => news.extend(run.tap(l, t.judged)),
                    Some(l) => run.lift(l),
                    None if press && self.arcade.energy.contains(at) => news.extend(run.ignite()),
                    None => {}
                }
            }
            run.vibrato = hands.grips != 0 || self.arcade.pad.as_ref().is_some_and(Pad::vibrato);
            news.extend(run.advance(t.judged));
        }
        let middle = pos2(t.view.center().x, t.view.center().y);
        for e in news {
            match e {
                Note::Hit { frets, off } => {
                    for l in (0..n).filter(|l| frets & (1 << l) != 0) {
                        let color = if run.power { lanes::POWER } else { lanes::COLORS[l] };
                        self.arcade.fx.flash[l] = 1.0;
                        if t.rich {
                            self.arcade.fx.burst(road.target(l), color, 8);
                        }
                    }
                    if let Some(gap) = off {
                        let text = if gap < 0.0 { "Un peu tôt" } else { "Un peu tard" };
                        self.arcade.fx.say(text, super::fx::grade_color(Grade::Good), middle);
                    }
                    self.arcade.fx.joy = 1.0;
                    self.sound(Sound::Tap);
                }
                Note::Miss { .. } => {
                    // La corde ne sonne pas : la musique s'étouffe un instant.
                    self.arcade.fx.shame = 1.0;
                    if self.config.games.sounds {
                        self.player.engine().master.blips.dull();
                    }
                }
                Note::Wrong => {
                    self.arcade.fx.shame = 1.0;
                    self.sound(Sound::Wrong);
                }
                Note::Phrase => {
                    self.arcade.fx.say("Étoiles !", lanes::POWER, middle);
                    self.sound(Sound::Soft);
                }
                Note::Power(true) => {
                    self.arcade.fx.say("Énergie d'étoile !", lanes::POWER, middle);
                    self.sound(Sound::Cheer);
                }
                Note::Power(false) => {}
            }
        }
        let blips = &self.player.engine().master.blips;
        blips.hall.set(if run.power && self.config.games.sounds { 0.8 } else { 0.0 });
        blips.bend.set(if run.swaying() && self.config.games.sounds { 1.0 } else { 0.0 });

        let time = ui.input(|i| i.time) as f32;
        let mood = stage::Mood {
            time,
            beat: t.beat,
            joy: self.arcade.fx.joy,
            shame: self.arcade.fx.shame,
            power: run.power,
            life: run.life.value,
            color: self.theme.primary,
        };
        let left = road.sides()[0].x;
        stage::draw(&t.p, t.view, [t.view.left(), left], &mood);
        // Une erreur assombrit toute la scène un instant.
        let dark = (self.arcade.fx.shame * 80.0) as u8;
        t.p.rect_filled(t.rect, 0.0, Color32::from_black_alpha(dark));
        let seconds = (t.map.duration_ms as f32 / 1000.0).max(1.0);
        let dense = run.chart.notes.len() as f32 / seconds;
        let bpm = if t.map.on_beat() { t.map.bpm } else { 0.0 };
        let scene = lanes::Scene {
            run,
            map: t.map,
            ms: t.drawn,
            look: lanes::look_ahead(t.level, bpm, dense, self.config.games.speed),
            text: WHITE,
            keys: &t.keys,
            time,
        };
        lanes::draw(&t.p, &road, &scene, &self.arcade.fx);
        self.arcade.energy = lanes::gauges(&t.p, t.rect, &road, run, time);
    }

    /// Lueur d'un moment fort : elle suit le battement, sans éclair.
    fn heat(&mut self, t: &Turn<'_>, peaks: &[std::ops::Range<u32>], hand: Option<Pos2>) -> f32 {
        let hot = m36_jeux::aim::hot(peaks, t.drawn);
        if t.rich {
            self.arcade.fx.party(hot, t.rect, hand, self.dt);
        }
        if hot { 0.35 + 0.65 * t.beat } else { 0.0 }
    }

    fn play_aim(&mut self, ui: &Ui, t: &Turn<'_>, run: &mut m36_jeux::aim::Run, hands: &mut Hands) {
        let field = aim::Field::new(t.view);
        let mut hits = Vec::new();
        let stick = self.arcade.pad.as_ref().map_or([0.0; 2], Pad::stick);
        if t.demo {
            (hands.at, hits) = run.demo(t.judged);
        } else {
            let unit = field.rect.height();
            hands.at = [0, 1].map(|i| hands.at[i] + stick[i] * self.dt * 1.7);
            if ui.input(|i| i.pointer.delta() != vec2(0.0, 0.0))
                && let Some(at) = ui.input(|i| i.pointer.latest_pos())
            {
                hands.at = field.find(at);
            }
            hands.at = [hands.at[0].clamp(0.0, field.rect.width() / unit), hands.at[1].clamp(0.0, 1.0)];
            for (at, bit, press) in aim_moves(&t.events, &t.knobs, &t.keys) {
                if let Some(at) = at {
                    hands.at = field.find(at);
                }
                if press {
                    hits.extend(run.press(hands.at, t.judged));
                    hands.grips |= bit;
                } else {
                    hands.grips &= !bit;
                }
            }
            hits.extend(run.advance(t.judged, hands.at, hands.grips != 0));
        }
        let colors = [self.theme.primary, self.theme.secondary];
        for h in &hits {
            let at = field.place(h.at);
            match h.grade {
                Some(g) => {
                    self.arcade.fx.hit(g, at, colors[0], None, t.rich);
                    if h.full {
                        self.arcade.fx.say("Série parfaite !", GOLD, at);
                    }
                    if g != Grade::Miss {
                        self.sound(Sound::Tap);
                    }
                }
                None => {
                    self.arcade.fx.joy = 1.0;
                    self.sound(Sound::Soft);
                }
            }
        }
        let hand = field.place(hands.at);
        let hot = self.heat(t, &run.peaks, Some(hand));
        aim::mood(&t.p, t.rect, run.life.value, self.arcade.fx.joy, colors[0]);
        aim::draw(&t.p, &field, run, t.drawn, colors, hot, &self.arcade.fx);
        if run.mods.has(Mod::Lamp) {
            aim::lamp(&t.p, t.rect, hand, run.sheet.combo);
        }
        let time = ui.input(|i| i.time) as f32;
        aim::health(&t.p, t.rect, run.life.value, colors, time);
        if t.demo || stick != [0.0; 2] {
            aim::hand(&t.p, hand, colors[1]);
        }
    }

    fn play_drum(&mut self, t: &Turn<'_>, run: &mut m36_jeux::drum::Run, hands: &mut Hands) {
        let lane = drum::Lane::new(t.view);
        let mut hits = Vec::new();
        if t.demo {
            hits = run.demo(t.judged);
            for h in hits.iter().filter(|h| h.grade != Some(Grade::Miss)) {
                hands.glow[usize::from(h.rim)] = 1.0;
                self.sound(if h.rim { Sound::Rim } else { Sound::Center });
            }
        } else {
            for rim in drum_moves(&t.events, &t.knobs, &t.keys, &lane) {
                hands.glow[usize::from(rim)] = 1.0;
                self.sound(if rim { Sound::Rim } else { Sound::Center });
                hits.extend(run.strike(rim, t.judged));
            }
            hits.extend(run.advance(t.judged));
        }
        hands.glow = hands.glow.map(|g| (g - self.dt * 7.0).max(0.0));
        for h in hits {
            let color = if h.rim { drum::RIM } else { drum::CENTER };
            match h.grade {
                Some(g) => self.arcade.fx.hit(g, lane.target, color, None, t.rich),
                None => self.arcade.fx.joy = 1.0,
            }
        }
        let hot = self.heat(t, &run.peaks, None);
        let colors = [self.theme.primary, self.theme.secondary];
        aim::mood(&t.p, t.rect, run.life.value, self.arcade.fx.joy, colors[0]);
        let bpm = if t.map.on_beat() { t.map.bpm } else { 0.0 };
        let look = drum::look_ahead(t.level, bpm, self.config.games.speed);
        drum::draw(&t.p, &lane, run, [t.drawn, look], hands.glow, hot, &self.arcade.fx);
        if run.mods.has(Mod::Lamp) {
            aim::lamp(&t.p, t.rect, lane.target, run.sheet.combo);
        }
        drum::labels(&t.p, &lane, &t.keys);
        aim::health(&t.p, t.rect, run.life.value, colors, (t.drawn / 1000.0) as f32);
    }

    fn play_catch(&mut self, ui: &Ui, t: &Turn<'_>, run: &mut m36_jeux::catch::Run, hands: &mut Hands) {
        let field = aim::Field::new(t.view);
        let hits = if t.demo {
            run.demo(t.judged, self.dt)
        } else {
            for (at, bit, press) in aim_moves(&t.events, &t.knobs, &t.keys) {
                if at.is_none() {
                    hands.grips = if press { hands.grips | bit } else { hands.grips & !bit };
                }
            }
            let on = |i: u32| hands.grips & (1 << i) != 0;
            let stick = self.arcade.pad.as_ref().map_or(0.0, |p| p.stick()[0]);
            let way = f32::from(u8::from(on(1))) - f32::from(u8::from(on(0))) + stick;
            if way.abs() > 0.1 {
                hands.follow = false;
                run.walk(way.clamp(-1.0, 1.0), on(2) || hands.grips >> 8 != 0, self.dt);
            } else {
                // La souris ou le doigt montre où aller ; les touches reprennent la main.
                hands.follow |= ui.input(|i| i.pointer.delta().x != 0.0);
                if let Some(at) = ui.input(|i| i.pointer.latest_pos()).filter(|_| hands.follow) {
                    run.go((at.x - field.rect.left()) / field.rect.width(), self.dt);
                }
            }
            run.advance(t.judged)
        };
        for h in hits {
            let at = catch::place(&field, h.fall.x);
            if h.caught {
                (self.arcade.fx.joy, self.arcade.fx.flash[0]) = (1.0, 1.0);
                if t.rich {
                    self.arcade.fx.burst(at, GOLD, 5);
                }
                let small = h.fall.kind == m36_jeux::catch::Kind::Drop;
                self.sound(if small { Sound::Soft } else { Sound::Tap });
            } else if h.fall.kind == m36_jeux::catch::Kind::Fruit {
                self.arcade.fx.hit(Grade::Miss, at, WHITE, None, false);
            }
        }
        let plate = catch::place(&field, run.x);
        let hot = self.heat(t, &run.peaks, Some(plate));
        let colors = [self.theme.primary, self.theme.secondary];
        aim::mood(&t.p, t.rect, run.life.value, self.arcade.fx.joy, colors[0]);
        catch::draw(&t.p, &field, run, t.drawn, colors[0], hot, &self.arcade.fx);
        self.arcade.fx.draw_word(&t.p, 24.0, None);
        if run.mods.has(Mod::Lamp) {
            aim::lamp(&t.p, t.rect, plate - vec2(0.0, field.rect.height() * 0.12), run.sheet.combo);
        }
        aim::health(&t.p, t.rect, run.life.value, colors, (t.drawn / 1000.0) as f32);
        ui.ctx().set_cursor_icon(egui::CursorIcon::None);
    }

    fn play_glide(&mut self, ui: &Ui, t: &Turn<'_>, track: &mut super::glide::Track) {
        if !t.demo {
            let time = [t.judged, f64::from(self.dt)];
            track.steer(ui, t.rect, &t.keys, self.arcade.pad.as_ref(), &t.knobs, time);
        }
        let news = track.play(t.judged, self.dt, t.demo);
        if news.taken > 0 {
            self.sound(Sound::Tap);
        }
        if news.cleared || news.close {
            self.sound(Sound::Soft);
        }
        if news.spilled || news.shock {
            self.sound(Sound::Wrong);
        }
        if news.shock && self.config.games.sounds {
            // Le choc étouffe la musique un instant.
            self.player.engine().master.blips.dull();
        }
        if news.clean {
            self.sound(Sound::Cheer);
        }
        self.paint_glide(&t.p, t.rect, track, t.drawn);
        ui.ctx().set_cursor_icon(egui::CursorIcon::None);
    }

    /// Score, série et avancement.
    fn game_head(&self, p: &Painter, rect: Rect, r: &Round) {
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
        let lanes = r.board.game() == Game::Lanes;
        if s.combo > 1 {
            // Le public occupe le bas de « Pistes ».
            let at = if lanes {
                left + vec2(0.0, 74.0 * k)
            } else {
                pos2(rect.left() + 24.0 * k, rect.bottom() - 58.0 * k)
            };
            text(at, Align2::LEFT_TOP, format!("{} à la suite", s.combo), 24.0, WHITE, true);
            if r.board.game() == Game::Glide && s.multiplier() > 1 {
                let color = mix(self.theme.secondary, Color32::WHITE, 0.25);
                text(at, Align2::LEFT_BOTTOM, format!("× {}", s.multiplier()), 40.0, color, true);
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
}

/// Doigts et souris sur le manche : place, piste s'il y en a une, posé ou levé.
fn finger_moves(
    events: &[Event],
    road: &lanes::Road,
    fingers: &mut Vec<(u64, usize)>,
) -> Vec<(Pos2, Option<usize>, bool)> {
    let touch = events.iter().any(|e| matches!(e, Event::Touch { .. }));
    let mut out = Vec::new();
    for e in events {
        let (id, phase, at) = match e {
            Event::Touch { id, phase, pos, .. } => (id.0, *phase, *pos),
            // Le premier doigt imite aussi la souris : il ne compte qu'une fois.
            Event::PointerButton { pos, button: PointerButton::Primary, pressed, .. } if !touch => {
                (u64::MAX, if *pressed { TouchPhase::Start } else { TouchPhase::End }, *pos)
            }
            _ => continue,
        };
        match phase {
            TouchPhase::Start => {
                let lane = road.lane_at(at);
                fingers.extend(lane.map(|l| (id, l)));
                out.push((at, lane, true));
            }
            TouchPhase::End | TouchPhase::Cancel => {
                fingers.retain(|f| {
                    if f.0 == id {
                        out.push((at, Some(f.1), false));
                    }
                    f.0 != id
                });
            }
            TouchPhase::Move => {}
        }
    }
    out
}

/// Frappes du tambour : vrai pour le bord.
fn drum_moves(
    events: &[Event],
    knobs: &[(Knob, bool)],
    keys: &[(Key, String)],
    lane: &drum::Lane,
) -> Vec<bool> {
    let touch = events.iter().any(|e| matches!(e, Event::Touch { .. }));
    let mut out = Vec::new();
    for e in events {
        match e {
            Event::Key { key, physical_key, pressed: true, repeat: false, .. } => {
                let k = physical_key.unwrap_or(*key);
                out.extend(keys.iter().position(|x| x.0 == k).map(|i| i == 0 || i == 3));
            }
            Event::Touch { phase: TouchPhase::Start, pos, .. } => out.extend(lane.rim_at(*pos)),
            Event::PointerButton { pos, button, pressed: true, .. } if !touch => match button {
                PointerButton::Primary => out.extend(lane.rim_at(*pos)),
                PointerButton::Secondary => out.push(true),
                _ => {}
            },
            _ => {}
        }
    }
    out.extend(knobs.iter().filter_map(|(k, d)| match k {
        Knob::Lane(l) if *d => Some(*l == 0 || *l == 3),
        _ => None,
    }));
    out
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn press(key: Key) -> Event {
        Event::Key {
            key: Key::A,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }
    }

    #[test]
    fn fingers_reach_the_right_lane() {
        let view = Rect::from_min_size(pos2(0.0, 0.0), vec2(1360.0, 820.0));
        for n in 3..=5 {
            let road = lanes::Road::new(view, n);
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
            let mut lanes = |events: &[Event]| {
                let moves = finger_moves(events, &road, &mut fingers);
                moves.into_iter().map(|m| (m.1, m.2)).collect::<Vec<_>>()
            };
            let start = [touch(TouchPhase::Start, 0), touch(TouchPhase::Start, 2)];
            assert_eq!(lanes(&start), [(Some(0), true), (Some(2), true)]);
            assert_eq!(lanes(&[touch(TouchPhase::End, 0)]), [(Some(0), false)]);
            assert_eq!(fingers, [(2, 2)]);
        }
    }

    #[test]
    fn drum_keys_and_buttons_find_their_side() {
        let lane = drum::Lane::new(Rect::from_min_size(pos2(0.0, 0.0), vec2(1360.0, 820.0)));
        let keys = keys::bound(&BTreeMap::new(), keys::Set::Drum);
        // La même touche physique, quel que soit le clavier.
        let events: Vec<_> = [Key::D, Key::F, Key::J, Key::K, Key::A].into_iter().map(press).collect();
        assert_eq!(drum_moves(&events, &[], &keys, &lane), [true, false, false, true]);
        let knobs = [(Knob::Lane(1), true), (Knob::Lane(3), true), (Knob::Lane(3), false)];
        assert_eq!(drum_moves(&[], &knobs, &keys, &lane), [false, true]);
    }
}
