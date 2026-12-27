//! Le jeu « Glisse » à l'écran : conduite, image 3D, choix du décor et du véhicule.

use super::keys::{self, Set};
use super::pad::{Knob, Pad};
use super::{Arcade, WHITE};
use crate::app::App;
use crate::fonts::bold;
use egui::{Align2, Color32, Event, Painter, Pos2, Rect, Ui, vec2};
use m36_analyse::TrackMap;
use m36_core::config::GamesConfig;
use m36_jeux::Level;
use m36_jeux::glide::{self, Craft, LANES, Place, Rules, Run, Ship};
use m36_visuals::glisse::{self, Burst, Scene, route::Route};
use std::sync::Arc;
use std::time::Instant;

/// Images calculées en 3D : au moins un peu moins d'un million de pixels, jamais plus que 1080p.
const PIXELS: [f32; 2] = [0.9e6, 1920.0 * 1080.0];
/// Largeur d'une voie à l'écran, à hauteur du véhicule, en part de la hauteur.
const LANE: f32 = 0.125;

/// Points qui montent et s'effacent.
struct Pop {
    points: u64,
    lane: u8,
    age: f32,
}

/// Une partie, ou l'aperçu du menu.
pub struct Track {
    pub run: Run,
    pub ship: Ship,
    route: Arc<Route>,
    place: Place,
    bursts: Vec<Burst>,
    pops: Vec<Pop>,
    /// Horloge des petits mouvements, en secondes.
    time: f32,
}

/// Ce qui change la route : morceau et vitesse.
pub type Shape = (u64, u32);

pub fn pace(level: Level, speed: f32) -> f32 {
    [0.8, 0.95, 1.1, 1.25][level as usize] * speed.clamp(0.5, 2.0)
}

impl Track {
    pub fn new(
        map: &TrackMap,
        level: Level,
        g: &GamesConfig,
        routes: &mut Option<(Shape, Arc<Route>)>,
    ) -> Self {
        let speed = pace(level, g.speed);
        let shape = (map.seed, (speed * 100.0) as u32);
        // La même route sert à l'aperçu, à la partie et à la suivante.
        let route = match routes {
            Some((s, r)) if *s == shape => r.clone(),
            _ => routes.insert((shape, Arc::new(Route::new(map, speed)))).1.clone(),
        };
        Self {
            run: Run::new(glide::chart(map, level, g.rules), g.rules),
            ship: Ship::default(),
            route,
            place: g.place.settle(map),
            bursts: Vec::new(),
            pops: Vec::new(),
            time: 0.0,
        }
    }

    /// Avance jusqu'à `ms` ; rend le nombre de blocs pris.
    pub fn play(&mut self, ms: f64, dt: f32, demo: bool) -> u32 {
        if demo {
            self.ship.point(f32::from(self.run.advice(ms, self.ship.x)));
        }
        self.ship.step(dt);
        self.time += dt;
        self.bursts.iter_mut().for_each(|b| b.age += dt);
        self.bursts.retain(|b| b.age < 1.0);
        self.pops.iter_mut().for_each(|p| p.age += dt);
        self.pops.retain(|p| p.age < 1.0);
        let mut taken = 0;
        for e in self.run.advance(ms, self.ship.x) {
            match e {
                glide::Event::Taken { .. } => taken += 1,
                glide::Event::Cleared { lane, color, count, points } => {
                    self.bursts.push(Burst { lane, color, count, age: 0.0 });
                    self.pops.push(Pop { points, lane, age: 0.0 });
                }
                glide::Event::Spilled { .. } => {}
            }
        }
        taken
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
        dt: f32,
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
                        _ => {}
                    }
                }
                Event::Touch { pos, .. } => self.ship.point(Self::lane_at(rect, *pos)),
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
                _ => {}
            }
        }
        let stick = pad.map_or(0.0, |p| p.stick()[0]);
        if stick.abs() > 0.2 {
            self.ship.point(self.ship.aim + stick * dt * 7.0);
        }
    }

    /// Points gagnés, au-dessus de la grille.
    fn draw_pops(&self, p: &Painter, rect: Rect) {
        for pop in &self.pops {
            let x = (f32::from(pop.lane) - (LANES as f32 - 1.0) / 2.0) * rect.height() * LANE;
            let at = rect.center() + vec2(x, rect.height() * (0.14 - pop.age * 0.12));
            let font =
                bold((rect.height() * 0.035).clamp(18.0, 44.0) * (1.0 + (0.2 - pop.age).max(0.0) * 2.0));
            let text = format!("+{}", super::thousands(pop.points));
            let fade = (1.0 - pop.age).min(0.6) / 0.6;
            p.text(
                at + vec2(2.0, 2.0),
                Align2::CENTER_CENTER,
                &text,
                font.clone(),
                Color32::from_black_alpha((160.0 * fade) as u8),
            );
            p.text(at, Align2::CENTER_CENTER, text, font, WHITE.gamma_multiply(fade));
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
            place: t.place,
            craft: g.craft,
            paint: g.paint.map_or(self.theme.primary, crate::looks::rgb),
            music: if self.state.playing {
                [f.level1[0], f.level1[1], f.level1[2], f.beat]
            } else {
                [0.2, 0.2, 0.2, 0.0]
            },
            time: t.time,
            bursts: &t.bursts,
            pixels: tier.pixels.clamp(PIXELS[0], PIXELS[1]),
            rich: tier.effects,
        };
        glisse::paint(p, rect, &scene);
        t.draw_pops(p, rect);
        self.vue.rect = Some(rect);
        self.arcade.drawn = Some(Instant::now());
    }

    /// Aperçu du menu : le véhicule suit la musique tout seul.
    pub(super) fn preview_glide(&mut self, ui: &Ui, rect: Rect) -> bool {
        let Some(map) = self.vue.map.clone() else { return false };
        let g = &self.config.games;
        let ms = self.place * 1000.0;
        let wish = (map.seed, g.level, g.rules, g.place, (g.speed * 100.0) as u32);
        let fresh = |a: &Arcade| a.preview.as_ref().is_some_and(|p| p.0 == wish && ms > p.1 - 500.0);
        if !fresh(&self.arcade) {
            let track = Track::new(&map, g.level, g, &mut self.arcade.routes);
            self.arcade.preview = Some((wish, ms, track));
        }
        let Some((wish, _, mut track)) = self.arcade.preview.take() else { return false };
        let dt = if self.state.playing { self.dt } else { 0.0 };
        track.play(ms, dt, true);
        self.paint_glide(&ui.painter().with_clip_rect(rect), rect, &track, ms);
        self.arcade.preview = Some((wish, ms, track));
        self.animated |= self.state.playing;
        true
    }

    /// Règle, décor et véhicule, dans le menu des jeux.
    pub(super) fn glide_options(&mut self, ui: &mut Ui) {
        let g = &mut self.config.games;
        egui::Grid::new("glisse").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
            ui.label("Règle");
            ui.horizontal(|ui| {
                for r in Rules::ALL {
                    ui.selectable_value(&mut g.rules, r, r.name()).on_hover_text(r.text());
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
    format!(
        "Touches : {} et {}, ou {} et {} ; voies directes : {}, {}, {}. Souris, doigt et manette aussi.",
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
