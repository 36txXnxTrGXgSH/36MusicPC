//! Le jeu « Glisse » à l'écran : conduite, image 3D, choix du décor et du véhicule.

use super::fx::GOLD;
use super::keys::{self, Set};
use super::pad::{Knob, Pad};
use super::{Arcade, WHITE};
use crate::app::App;
use crate::fonts::bold;
use egui::{Align2, Color32, Event, Painter, PointerButton, Pos2, Rect, Shape, Stroke, Ui, pos2, vec2};
use m36_analyse::TrackMap;
use m36_core::config::GamesConfig;
use m36_core::library::tags;
use m36_jeux::Level;
use m36_jeux::glide::{self, Craft, LANES, Place, Rules, Run, Ship};
use m36_visuals::glisse::{self, Burst, Scene, route::Route, trip::Trip};
use std::sync::Arc;
use std::time::Instant;

/// Images calculées en 3D : au moins un peu moins d'un million de pixels, jamais plus que 1080p.
const PIXELS: [f32; 2] = [0.9e6, 1920.0 * 1080.0];
/// Largeur d'une voie à l'écran, à hauteur du véhicule, en part de la hauteur.
const LANE: f32 = 0.125;

/// Boucliers de l'« Esquive ».
const SHIELD: Color32 = Color32::from_rgb(120, 214, 255);
const DANGER: Color32 = Color32::from_rgb(255, 110, 100);

/// Écrit dans les tags d'un fichier, ce mot raidit sa route.
const STEEP: &str = "[as-steep]";

/// Points ou mot qui montent et s'effacent.
struct Pop {
    text: String,
    /// Écart au milieu, en voies.
    x: f32,
    color: Color32,
    age: f32,
}

/// Ce qu'un passage du temps a donné.
#[derive(Default)]
pub struct News {
    pub taken: u32,
    pub cleared: bool,
    pub spilled: bool,
    pub clean: bool,
    /// « Esquive » : choc, bloc frôlé ou bouclier regagné.
    pub shock: bool,
    pub close: bool,
}

/// Une partie, ou l'aperçu du menu.
pub struct Track {
    pub run: Run,
    pub ship: Ship,
    route: Arc<Route>,
    trip: Trip,
    bursts: Vec<Burst>,
    pops: Vec<Pop>,
    /// Horloge des petits mouvements, en secondes.
    time: f32,
    /// Voile de l'aperçu quand le morceau change : il s'ouvre au lieu de sauter.
    veil: f32,
}

/// Ce qui change la route : morceau, vitesse et raideur.
pub type Form = (u64, u32, bool);

pub fn pace(level: Level, speed: f32) -> f32 {
    [0.8, 0.95, 1.1, 1.25][level as usize] * speed.clamp(0.5, 2.0)
}

impl Track {
    pub fn new(
        map: &TrackMap,
        level: Level,
        g: &GamesConfig,
        steep: bool,
        routes: &mut Option<(Form, Arc<Route>)>,
    ) -> Self {
        let speed = pace(level, g.speed);
        let shape = (map.seed, (speed * 100.0) as u32, steep);
        // La même route sert à l'aperçu, à la partie et à la suivante.
        let route = match routes {
            Some((s, r)) if *s == shape => r.clone(),
            _ => routes.insert((shape, Arc::new(Route::new(map, speed, steep)))).1.clone(),
        };
        // Au niveau facile, un bas-côté vide permet d'éviter un bloc ; le mode fer n'en a pas.
        let mut ship = Ship::default();
        ship.wide = level == Level::Easy && !g.iron && g.rules != Rules::Avoid;
        let mut run = Run::new(glide::chart(map, level, g.rules), g.rules);
        (run.iron, run.safe) = (g.iron, g.safe);
        let trip = Trip::new(g.place, map, &route);
        Self { run, ship, route, trip, bursts: Vec::new(), pops: Vec::new(), time: 0.0, veil: 0.0 }
    }

    /// Emploie le pouvoir du véhicule.
    fn act(&mut self, back: bool, ms: f64) {
        if self.run.act(self.ship.x, back, ms).is_some() {
            let text = match self.run.rules {
                Rules::Porter if back => "Reposé",
                Rules::Porter => "Mis de côté",
                Rules::Eraser => "Couleur effacée",
                _ => "Mélange",
            };
            self.say(text.into(), 0.0, WHITE);
        }
    }

    fn say(&mut self, text: String, x: f32, color: Color32) {
        self.pops.push(Pop { text, x, color, age: 0.0 });
    }

    /// Avance jusqu'à `ms`.
    pub fn play(&mut self, ms: f64, dt: f32, demo: bool) -> News {
        if demo {
            self.ship.point(f32::from(self.run.advice(ms, self.ship.x)));
            if let Some(back) = self.run.hint(self.ship.x) {
                self.act(back, ms);
            }
        }
        self.ship.step(dt);
        self.time += dt;
        self.bursts.iter_mut().for_each(|b| b.age += dt);
        self.bursts.retain(|b| b.age < 1.0);
        self.pops.iter_mut().for_each(|p| p.age += dt);
        self.pops.retain(|p| p.age < 1.0);
        let mut news = News::default();
        for e in self.run.advance(ms, self.ship.x) {
            match e {
                glide::Event::Taken { .. } => news.taken += 1,
                glide::Event::Cleared { lane, color, count, points } => {
                    news.cleared = true;
                    self.bursts.push(Burst { lane, color, count, age: 0.0 });
                    let x = f32::from(lane) - (LANES as f32 - 1.0) / 2.0;
                    self.say(format!("+{}", super::thousands(points)), x, WHITE);
                }
                glide::Event::Spilled { .. } => {
                    news.spilled = true;
                    self.say("Débordement !".into(), 0.0, DANGER);
                }
                glide::Event::Clean { points } => {
                    news.clean = true;
                    let text = if self.run.rules == Rules::Avoid { "Sans un choc" } else { "Fin nette" };
                    self.say(format!("{text} ! +{}", super::thousands(points)), 0.0, GOLD);
                }
                glide::Event::Shock { lane } => {
                    news.shock = true;
                    self.bursts.push(Burst { lane, color: glide::COLORS as u8 - 1, count: 9, age: 0.0 });
                    self.say("Choc !".into(), 0.0, DANGER);
                }
                glide::Event::Close { lane, points } => {
                    news.close = true;
                    let x = f32::from(lane) - (LANES as f32 - 1.0) / 2.0;
                    self.say(format!("Frôlé ! +{points}"), x, GOLD);
                }
                glide::Event::Shield => {
                    news.close = true;
                    self.say("Bouclier regagné".into(), 0.0, SHIELD);
                }
                glide::Event::Power => {}
            }
        }
        news
    }

    /// Voie sous la souris ou le doigt.
    fn lane_at(rect: Rect, at: Pos2) -> f32 {
        1.0 + (at.x - rect.center().x) / (rect.height() * LANE)
    }

    /// Applique les commandes du joueur.
    pub fn steer(
        &mut self,
        ui: &Ui,
        rect: Rect,
        keys: &[(egui::Key, String)],
        pad: Option<&Pad>,
        knobs: &[(Knob, bool)],
        [ms, dt]: [f64; 2],
    ) {
        let (events, moved) = ui.input(|i| (i.events.clone(), i.pointer.delta().x != 0.0));
        for e in &events {
            match e {
                Event::Key { key, physical_key, pressed: true, repeat: false, .. } => {
                    let k = physical_key.unwrap_or(*key);
                    match keys.iter().position(|x| x.0 == k) {
                        Some(0 | 2) => self.ship.shift(-1),
                        Some(1 | 3) => self.ship.shift(1),
                        Some(i @ 4..=6) => self.ship.point(i as f32 - 4.0),
                        Some(i @ 7..=8) => self.act(i == 8, ms),
                        _ => {}
                    }
                }
                Event::Touch { pos, .. } => self.ship.point(Self::lane_at(rect, *pos)),
                Event::PointerButton { button, pressed: true, .. } if self.run.rules.power() => {
                    self.act(*button == PointerButton::Secondary, ms);
                }
                _ => {}
            }
        }
        if moved && let Some(at) = ui.input(|i| i.pointer.latest_pos()) {
            self.ship.point(Self::lane_at(rect, at));
        }
        for (k, down) in knobs {
            match k {
                Knob::Left if *down => self.ship.shift(-1),
                Knob::Right if *down => self.ship.shift(1),
                Knob::Fire | Knob::Back if *down => self.act(*k == Knob::Back, ms),
                _ => {}
            }
        }
        let stick = pad.map_or(0.0, |p| p.stick()[0]);
        if stick.abs() > 0.2 {
            self.ship.point(self.ship.aim + stick * dt as f32 * 7.0);
        }
    }

    /// Points gagnés, au-dessus de la grille.
    fn draw_pops(&self, p: &Painter, rect: Rect) {
        for pop in &self.pops {
            let x = pop.x * rect.height() * LANE;
            let at = rect.center() + vec2(x, rect.height() * (0.14 - pop.age * 0.12));
            let font =
                bold((rect.height() * 0.035).clamp(18.0, 44.0) * (1.0 + (0.2 - pop.age).max(0.0) * 2.0));
            let fade = (1.0 - pop.age).min(0.6) / 0.6;
            p.text(
                at + vec2(2.0, 2.0),
                Align2::CENTER_CENTER,
                &pop.text,
                font.clone(),
                Color32::from_black_alpha((160.0 * fade) as u8),
            );
            p.text(at, Align2::CENTER_CENTER, &pop.text, font, pop.color.gamma_multiply(fade));
        }
    }

    /// Pouvoirs prêts ou blocs mis de côté, et temps de blocage restant.
    pub fn draw_state(&self, p: &Painter, rect: Rect, ms: f64) {
        let u = (rect.height() * 0.032).clamp(18.0, 40.0);
        let base = pos2(rect.right() - u, rect.bottom() - u);
        let slot = |i: usize| Rect::from_center_size(base - vec2(i as f32 * u * 1.35 + u, u), vec2(u, u));
        let edge = Stroke::new(2.0, Color32::from_white_alpha(120));
        let count = match self.run.rules {
            Rules::Porter => glide::STASH,
            Rules::Eraser | Rules::Shuffle => 2,
            Rules::Avoid if !self.run.iron => glide::SHIELDS as usize,
            _ => 0,
        };
        for i in 0..count {
            let place = count - 1 - i;
            if self.run.rules == Rules::Avoid {
                // Un écusson par bouclier restant.
                let (c, r) = (slot(place).center(), u * 0.5);
                let shape = [[-0.8, -0.8], [0.0, -1.0], [0.8, -0.8], [0.7, 0.25], [0.0, 1.0], [-0.7, 0.25]];
                let shape = shape.map(|[x, y]| c + vec2(x, y) * r).to_vec();
                let on = i < self.run.shields as usize;
                let fill = if on { SHIELD } else { Color32::from_black_alpha(150) };
                p.add(Shape::convex_polygon(shape, fill, edge));
                continue;
            }
            p.rect_filled(slot(place), u * 0.2, Color32::from_black_alpha(150));
            let fill = if self.run.rules == Rules::Porter {
                self.run.stash.get(i).map(|c| {
                    let [r, g, b] = glisse::warm(f32::from(*c) / (glide::COLORS as f32 - 1.0));
                    let byte = |v: f32| (v.powf(1.0 / 2.2) * 255.0) as u8;
                    Color32::from_rgb(byte(r), byte(g), byte(b))
                })
            } else {
                (i < self.run.charges as usize).then_some(GOLD)
            };
            if let Some(c) = fill {
                p.rect_filled(slot(place).shrink(u * 0.12), u * 0.16, c);
            }
            p.rect_stroke(slot(place), u * 0.2, edge, egui::StrokeKind::Inside);
        }
        let stuck = self.run.stuck(ms) / 1000.0;
        if stuck > 0.0 && !self.run.sheet.lost && self.run.rules != Rules::Avoid {
            let text = format!("Bloqué {stuck:.1} s").replace('.', ",");
            let at = pos2(rect.center().x, rect.top() + rect.height() * 0.3);
            p.text(at, Align2::CENTER_CENTER, text, bold(u * 1.2), Color32::from_rgb(255, 120, 100));
        }
    }
}

impl App {
    /// Dessine la route à l'instant `ms`.
    pub(super) fn paint_glide(&mut self, p: &Painter, rect: Rect, t: &Track, ms: f64) {
        let f = &self.vue.sound.frame;
        let g = &self.config.games;
        let tier = self.vue.tier();
        let scene = Scene {
            route: &t.route,
            run: &t.run,
            ship: &t.ship,
            ms,
            trip: &t.trip,
            craft: g.craft,
            paint: g.paint.map_or(self.theme.primary, crate::looks::rgb),
            music: if self.state.playing {
                [f.level1[0], f.level1[1], f.level1[2], f.beat]
            } else {
                [0.2, 0.2, 0.2, 0.0]
            },
            time: t.time,
            bursts: &t.bursts,
            wide: t.ship.wide,
            pixels: tier.pixels.clamp(PIXELS[0], PIXELS[1]),
            rich: tier.effects,
        };
        glisse::paint(p, rect, &scene);
        t.draw_pops(p, rect);
        t.draw_state(p, rect, ms);
        self.vue.rect = Some(rect);
        self.arcade.drawn = Some(Instant::now());
    }

    /// Aperçu du menu : le véhicule suit la musique tout seul.
    pub(super) fn preview_glide(&mut self, ui: &Ui, rect: Rect) -> bool {
        let Some(map) = self.vue.map.clone() else { return false };
        let ms = self.place * 1000.0;
        let steep = self.steep();
        let g = &self.config.games;
        let ways = [g.iron, steep];
        let wish = (map.seed, g.level, g.rules, g.place, (g.speed * 100.0) as u32, ways);
        let fresh = |a: &Arcade| a.preview.as_ref().is_some_and(|p| p.0 == wish && (ms - p.1).abs() < 1500.0);
        if !fresh(&self.arcade) {
            let mut track = Track::new(&map, g.level, g, steep, &mut self.arcade.routes);
            // L'aperçu commence où en est la musique et ne se perd jamais.
            track.run.join_at(ms);
            (track.run.iron, track.run.safe, track.veil) = (false, true, 1.0);
            self.arcade.preview = Some((wish, ms, track));
        }
        let Some((wish, _, mut track)) = self.arcade.preview.take() else { return false };
        let dt = if self.state.playing { self.dt } else { 0.0 };
        track.play(ms, dt, true);
        let p = ui.painter().with_clip_rect(rect);
        self.paint_glide(&p, rect, &track, ms);
        if track.veil > 0.0 {
            p.rect_filled(rect, 0.0, Color32::from_black_alpha((track.veil * 255.0) as u8));
            track.veil = (track.veil - self.dt * 1.8).max(0.0);
            ui.ctx().request_repaint();
        }
        self.arcade.preview = Some((wish, ms, track));
        self.animated |= self.state.playing;
        true
    }

    /// Vrai si la route doit rester rapide : choix du joueur, ou mot dans les tags du fichier.
    pub(super) fn steep(&mut self) -> bool {
        let Some(track) = &self.state.track else { return self.config.games.steep };
        if self.arcade.steep.0 != Some(track.id) {
            self.arcade.steep = (Some(track.id), tags::mentions(&track.path, STEEP));
        }
        self.config.games.steep || self.arcade.steep.1
    }

    /// Règle, décor et véhicule, dans le menu des jeux.
    pub(super) fn glide_options(&mut self, ui: &mut Ui) {
        let g = &mut self.config.games;
        egui::Grid::new("glisse").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
            ui.label("Règle");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for r in Rules::ALL {
                    ui.selectable_value(&mut g.rules, r, r.name()).on_hover_text(r.text());
                }
            });
            ui.end_row();
            ui.label("Défi");
            ui.horizontal(|ui| {
                ui.checkbox(&mut g.iron, "Mode fer").on_hover_text(
                    "Le premier débordement, ou le premier choc en Esquive, termine la partie. La route n'a pas \
                     de bas-côtés.",
                );
                ui.checkbox(&mut g.steep, "Route raide").on_hover_text(
                    "Même un morceau calme file en descente. Le mot [as-steep] dans les tags d'un \
                     fichier fait de même pour lui seul.",
                );
                if g.rules == Rules::Avoid && !g.iron {
                    ui.checkbox(&mut g.safe, "Sans échec")
                        .on_hover_text("Sans bouclier, la partie continue. Le score n'est pas classé.");
                }
            });
            ui.end_row();
            ui.label("Véhicule");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for c in Craft::ALL {
                    ui.selectable_value(&mut g.craft, c, c.name());
                }
            });
            ui.end_row();
            ui.label("Couleur");
            ui.horizontal(|ui| {
                let theme = self.theme.primary;
                let mut c = g.paint.unwrap_or([theme.r(), theme.g(), theme.b()]);
                if ui.color_edit_button_srgb(&mut c).changed() {
                    g.paint = Some(c);
                }
                let mut same = g.paint.is_none();
                if ui.checkbox(&mut same, "Celle du thème").changed() {
                    g.paint = if same { None } else { Some(c) };
                }
            });
            ui.end_row();
            ui.label("Décor");
            egui::ComboBox::from_id_salt("décor").width(190.0).selected_text(g.place.name()).show_ui(
                ui,
                |ui| {
                    for p in Place::ALL {
                        ui.selectable_value(&mut g.place, p, p.name());
                    }
                },
            );
            ui.end_row();
        });
    }

    /// Rend la mémoire du rendu 3D quand le jeu n'est plus à l'écran.
    pub fn rest_game(&mut self, frame: &eframe::Frame) {
        if self.arcade.drawn.is_some_and(|t| t.elapsed().as_secs() >= 4) {
            self.arcade.drawn = None;
            (self.arcade.routes, self.arcade.preview) = (None, None);
            if let Some(state) = frame.wgpu_render_state() {
                glisse::release(state);
            }
        }
    }
}

pub fn commands(g: &GamesConfig) -> String {
    let k = keys::bound(&g.keys, Set::Glide);
    let n = |i: usize| k[i].1.as_str();
    let power = match g.rules {
        Rules::Porter => format!(" Mettre de côté : {} ou clic. Reposer : {} ou clic droit.", n(7), n(8)),
        r if r.power() => format!(" Pouvoir : {} ou clic.", n(7)),
        _ => String::new(),
    };
    format!(
        "Voies : {} et {}, ou {} et {} ; directes : {}, {}, {}. Souris, doigt, manette aussi.{power}",
        n(0),
        n(1),
        n(2),
        n(3),
        n(4),
        n(5),
        n(6)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn the_mouse_reaches_every_lane() {
        let rect = Rect::from_min_size(pos2(100.0, 0.0), vec2(1360.0, 820.0));
        let at = |x: f32| Track::lane_at(rect, pos2(rect.center().x + x, 500.0));
        assert_eq!(at(0.0), 1.0);
        assert!((at(-820.0 * LANE)).abs() < 0.01 && (at(820.0 * LANE) - 2.0).abs() < 0.01);
    }
}
