//! Calage : le jeu apprend quand le joueur entend et voit vraiment chaque note.

use super::pad::{Knob, Layout};
use super::{Next, Phase, WHITE, card};
use crate::app::App;
use crate::fonts::bold;
use crate::theme::mix;
use crate::widgets::{dim, primary};
use egui::{Color32, Event, Key, Rect, RichText, TouchPhase, Ui, pos2};
use m36_core::audio::mixer::micros;
use m36_core::playback::{Command, PlaybackController};
use m36_jeux::delay::{ENOUGH, Taps};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// Retards supposés tant que rien n'est mesuré : le son traverse deux tampons de Windows.
pub const USUAL: [f64; 2] = [25.0, 0.0];
/// Écart entre deux battements, en millisecondes.
const BEAT: u32 = 600;

pub struct DelayTest {
    pub taps: Taps,
    /// Retard du son déjà mesuré : l'image est alors à l'essai.
    sound: Option<f64>,
    flash: Instant,
}

impl App {
    pub(super) fn metronome(&self, on: bool) {
        let blips = &self.player.engine().master.blips;
        blips.metronome.store(if on { BEAT } else { 0 }, Ordering::Relaxed);
        blips.beat_at.store(0, Ordering::Relaxed);
    }

    /// Retards du son et de l'image pour la sortie audio en service.
    pub(super) fn delays(&self) -> [f64; 2] {
        self.config.games.delays.get(&self.arcade.device).copied().unwrap_or(USUAL)
    }

    pub(super) fn start_delay(&mut self) -> Phase {
        self.player.execute(Command::Pause);
        self.metronome(true);
        Phase::Delay(DelayTest { taps: Taps::default(), sound: None, flash: Instant::now() })
    }

    pub(super) fn game_delay(&mut self, ui: &mut Ui, rect: Rect, d: &mut DelayTest) -> Option<Next> {
        ui.ctx().request_repaint();
        let t = self.theme.clone();
        let period = f64::from(BEAT);
        let beat = Duration::from_millis(u64::from(BEAT));
        if d.sound.is_some() && d.flash.elapsed() >= beat {
            d.flash += beat;
        }
        let events = ui.input(|i| i.events.clone());
        let knobs = self.arcade.pad.as_mut().map(|p| p.poll(Layout::Direct(5))).unwrap_or_default();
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
