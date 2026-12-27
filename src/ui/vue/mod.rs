//! Ce qui entoure l'image : cadence, contrôle, reprise.

mod control;
pub mod film;
pub mod guard;
pub mod menu;
pub mod scenes;
pub mod shelves;
mod shot;
pub mod table;

use crate::app::App;
use m36_analyse::Moment;
use m36_core::config::{Fps, Mode, Quality};
use m36_core::library::carte::{self, Maps};
use m36_visuals::engine::pace::{self, Pace, TIERS, Tier};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// État de la vue de lecture.
pub struct View {
    pub sound: m36_core::audio::listen::Listener,
    pub maps: Maps,
    pub map: Option<Arc<m36_analyse::TrackMap>>,
    pub moment: Moment,
    pub pace: Pace,
    pub control: bool,
    pub stages: scenes::Stages,
    /// Place de l'image à l'écran, si elle est affichée.
    pub rect: Option<egui::Rect>,
    /// Capture demandée : images à attendre encore.
    pub shot: Option<u8>,
    /// Vidéo en préparation ou en cours.
    pub film: Option<film::Film>,
    /// Commandes verrouillées, et temps d'appui sur Échap.
    pub locked: Option<f32>,
    /// Un menu était ouvert à la fin de l'image précédente.
    pub popup: bool,
    /// Aucune carte graphique : Windows dessine avec le processeur.
    pub software: bool,
    pub meter: crate::usage::Meter,
    /// Élan des animations : il retombe à zéro quand la musique s'arrête.
    pub life: f32,
    paused_for: f32,
    /// Une autre fenêtre cache la nôtre, et dernière vérification.
    pub covered: (bool, Option<Instant>),
    /// Dernière animation dessinée : passé un délai, sa mémoire est rendue.
    pub shown: Option<Instant>,
    clock: Clock,
    memory: (Option<Instant>, f32),
}

impl View {
    pub fn new(sound: m36_core::audio::listen::Listener, maps: Maps, scenes: PathBuf) -> Self {
        Self {
            sound,
            maps,
            map: None,
            moment: Moment::default(),
            pace: Pace::default(),
            control: false,
            stages: scenes::Stages::load(scenes),
            rect: None,
            shot: None,
            film: None,
            locked: None,
            popup: false,
            software: false,
            meter: Default::default(),
            life: 1.0,
            paused_for: 0.0,
            covered: (false, None),
            shown: None,
            clock: Clock::default(),
            memory: (None, 0.0),
        }
    }

    pub fn tier(&self) -> &'static Tier {
        &TIERS[self.pace.tier()]
    }
}

/// Position de lecture sans marches : le moteur ne la met à jour qu'à chaque bloc de son.
#[derive(Default)]
struct Clock {
    shown: f64,
    track: Option<i64>,
}

impl Clock {
    fn step(&mut self, track: Option<i64>, position: f64, dt: f64, playing: bool, speed: f64) -> f64 {
        let guess = self.shown + if playing { dt * speed } else { 0.0 };
        let gap = position - guess;
        self.shown =
            if self.track != track || gap.abs() > 0.12 || !playing { position } else { guess + gap * 0.08 };
        self.track = track;
        self.shown
    }
}

impl App {
    /// Met à jour le son et la carte du morceau. À appeler avant de dessiner.
    pub fn listen(&mut self) {
        let track = self.state.track.clone();
        let id = track.as_ref().map(|t| t.id);
        let at = self.vue.clock.step(
            id,
            self.state.position,
            f64::from(self.dt),
            self.state.playing,
            self.state.tempo.speed,
        );
        self.place = at;
        let trial = self.trial();
        // Un monde en relief a droit au double.
        let share =
            self.config.ui.gpu_limit * if self.engine.deep() || self.arcade.deep() { 2.0 } else { 1.0 };
        let v = &mut self.vue;
        // La ligne de temps montre la forme d'onde même sans visualiseur.
        v.map = track.as_ref().and_then(|t| v.maps.of(t));
        if !self.animated {
            return;
        }
        v.sound.refresh(self.state.playing);
        if let Some(t) = track.filter(|t| v.maps.settled(t.id)) {
            // La carte du titre suivant se prépare pendant celui-ci.
            let (items, current) = self.player.queue();
            let next = current.and_then(|c| items.get(c + 1)).and_then(|i| self.snapshot.get(i.track));
            if let Some(n) = next.filter(|n| n.id != t.id) {
                v.maps.prepare(n);
            }
        }
        v.moment = v.map.as_ref().map(|m| m.at(at)).unwrap_or_default();
        if let Some(m) = &v.map
            && self.state.playing
        {
            carte::follow(&mut v.sound.frame, m, &v.moment);
        }
        let auto = self.config.ui.quality == Quality::Auto && !trial;
        match self.config.ui.quality {
            Quality::Auto => {}
            Quality::High if v.pace.tier() != 0 => v.pace.set(0),
            Quality::Medium if v.pace.tier() != pace::MEDIUM => v.pace.set(pace::MEDIUM),
            Quality::Low if v.pace.tier() != pace::LOW => v.pace.set(pace::LOW),
            _ => {}
        }
        // Une fenêtre d'essai cachée est ralentie par Windows : elle ne juge pas la carte.
        let limit = share.clamp(1.0, 100.0) / 100.0;
        let ppp = self.ctx.pixels_per_point();
        let area = v.rect.map_or(1.0, |r| r.area() * ppp * ppp);
        if auto {
            let name = match &self.config.ui.scene {
                _ if self.arcade.deep() => "jeu".into(),
                Some(s) => format!("scène {s}"),
                None => {
                    let id = &self.config.ui.visual;
                    format!("{id} {}", self.config.ui.looks.get(id).map_or(0, |l| l.variant))
                }
            };
            v.pace.enter(&name, area, limit);
            if let Some(u) = v.meter.read(0.4) {
                v.pace.weigh(u.gpu, limit, area, u.secs);
            }
        }
        v.pace.step(self.dt, self.config.ui.fps == Fps::Thirty, auto.then_some((limit, area)));
    }

    /// La musique s'arrête : les animations ralentissent, puis se figent et ne coûtent plus rien.
    pub fn breathe(&mut self) {
        let v = &mut self.vue;
        v.paused_for = if self.state.playing { 0.0 } else { v.paused_for + self.dt };
        let awake = self.state.playing || !self.config.ui.rest || v.paused_for < 2.0 || v.film.is_some();
        let step = self.dt / if awake { 0.4 } else { 2.5 };
        v.life = (v.life + if awake { step } else { -step }).clamp(0.0, 1.0);
    }

    /// Cherche deux fois par seconde si une autre fenêtre cache entièrement la nôtre.
    pub fn watch_cover(&mut self, frame: &eframe::Frame) {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if self.trial() || self.vue.film.is_some() {
            self.vue.covered = (false, None);
            return;
        }
        if self.vue.covered.1.is_some_and(|t| t.elapsed() < Duration::from_millis(500)) {
            return;
        }
        let window = frame.window_handle().ok().and_then(|h| match h.as_raw() {
            RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
            _ => None,
        });
        let hidden = window.is_some_and(|w| {
            crate::usage::covered(windows::Win32::Foundation::HWND(w as *mut core::ffi::c_void))
        });
        self.vue.covered = (hidden, Some(Instant::now()));
    }

    /// Vrai si l'image occupe la vue : les touches simples s'adressent à elle.
    pub fn view_shown(&self) -> bool {
        match self.config.ui.mode {
            Mode::Classic => self.view == crate::model::View::Visual,
            Mode::Touch => self.touch.is_playing(),
        }
    }

    /// Commandes verrouillées : seul un appui long sur Échap les rend.
    pub fn stay_locked(&mut self, ctx: &egui::Context) -> bool {
        let Some(held) = &mut self.vue.locked else { return false };
        let (down, dt) = ctx.input(|i| (i.key_down(egui::Key::Escape), i.unstable_dt.min(0.1)));
        *held = if down { *held + dt } else { 0.0 };
        if *held < 0.8 {
            return true;
        }
        self.vue.locked = None;
        self.info("Commandes déverrouillées");
        // L'appui en cours ne quitte pas en plus le plein écran.
        ctx.input_mut(|i| i.events.clear());
        true
    }

    /// Demande l'image suivante, au rythme choisi.
    pub fn schedule(&self, ctx: &egui::Context) {
        if self.vue.covered.0 {
            // Personne ne voit l'image : il suffit de guetter le retour de la fenêtre.
            ctx.request_repaint_after(Duration::from_millis(400));
            return;
        }
        let slow = self.config.ui.fps == Fps::Thirty || self.vue.tier().slow;
        // L'écran fixe le rythme exact ; ces délais écartent seulement les images de trop.
        let gap = match self.config.ui.fps {
            _ if slow => 28.0,
            Fps::Screen => 0.0,
            // Soixante sur un écran à 60 Hz, 55 à 165 Hz : une image sur trois, donc régulières.
            _ => 13.0,
        };
        let left = gap / 1000.0 - self.last_paint().elapsed().as_secs_f32();
        if left <= 0.001 {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_secs_f32(left));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_is_smooth_and_jumps_when_needed() {
        let mut c = Clock::default();
        let dt = 1.0 / 60.0;
        let mut old = c.step(Some(1), 0.0, dt, true, 1.0);
        for i in 1..600 {
            // Position par marches de 10 ms, comme la carte son.
            let real = (i as f64 * dt * 100.0).floor() / 100.0;
            let now = c.step(Some(1), real, dt, true, 1.0);
            assert!(now >= old && now - old < 0.025, "{old} → {now}");
            assert!((now - i as f64 * dt).abs() < 0.02);
            old = now;
        }
        assert_eq!(c.step(Some(1), 90.0, dt, true, 1.0), 90.0);
        assert_eq!(c.step(Some(2), 0.0, dt, true, 1.0), 0.0);
        assert_eq!(c.step(Some(2), 0.05, dt, false, 1.0), 0.05);
    }
}
