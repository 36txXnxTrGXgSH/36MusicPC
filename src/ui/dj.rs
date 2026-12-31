//! Table de mixage : quatre platines, crossfader, enregistrement.

use crate::app::App;
use crate::fonts::{bold, icon};
use crate::help;
use crate::theme::{Theme, mix};
use crate::widgets::{self, dim, icon_button, line};
use egui::{Align2, Color32, FontId, Frame, Margin, Rect, Sense, Slider, Stroke, Ui, pos2, vec2};
use m36_core::library::search;
use m36_core::playback::PlaybackController;
use m36_core::playback::dj::DJ_DECKS;
use m36_visuals::clock;

impl App {
    pub fn mixer(&mut self, ui: &mut Ui) {
        let t = self.theme.clone();
        ui.horizontal(|ui| {
            if !self.history.is_empty() && icon_button(ui, &t, icon::BACK, 14.0, false, "Retour").clicked() {
                self.back();
            }
            widgets::heading(ui, "Table de mixage");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let on = self.player.is_recording();
                if ui
                    .selectable_label(on, if on { "Arrêter l'enregistrement" } else { "Enregistrer le mix" })
                    .clicked()
                {
                    self.toggle_recording();
                }
                if self.state.playing {
                    if ui.button("Mettre la lecture en pause").clicked() {
                        self.player.execute(m36_core::playback::Command::Pause);
                    }
                    if ui.available_width() > 280.0 {
                        dim(ui, &t, "La lecture principale continue dessous.");
                    }
                }
            });
        });
        ui.add_space(8.0);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let gap = 12.0;
            // Fenêtre étroite : une platine par ligne.
            let across = if ui.available_width() < 640.0 { 1 } else { 2 };
            let width = ((ui.available_width() - 14.0 + gap) / across as f32 - gap).max(300.0);
            for row in 0..DJ_DECKS / across {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for deck in row * across..(row + 1) * across {
                        ui.push_id(deck, |ui| self.deck(ui, &t, deck, width));
                    }
                });
                ui.add_space(4.0);
            }
            ui.vertical_centered(|ui| {
                let (r, picked) = widgets::slider(
                    ui,
                    &t,
                    360.0,
                    (self.console.crossfader() + 1.0) / 2.0,
                    &[0.5],
                    "Crossfader",
                );
                if let Some(v) = picked {
                    self.console.set_crossfader(v * 2.0 - 1.0);
                }
                if r.double_clicked() {
                    self.console.set_crossfader(0.0);
                }
                dim(ui, &t, "Platines 1 et 3   ◂   crossfader   ▸   Platines 2 et 4");
            });
        });
        if self.console_playing() {
            ui.ctx().request_repaint();
        }
    }

    fn console_playing(&self) -> bool {
        (0..DJ_DECKS).any(|d| self.console.status(d).playing)
    }

    fn deck(&mut self, ui: &mut Ui, t: &Theme, d: usize, width: f32) {
        let before = self.console.channel(d);
        let mut c = before.clone();
        let status = self.console.status(d);
        Frame::new().fill(t.surface).corner_radius(t.corner()).inner_margin(Margin::same(12)).show(
            ui,
            |ui| {
                ui.set_width(width - 24.0);
                ui.vertical(|ui| {
                    let (head, _) = ui.allocate_exact_size(vec2(width - 24.0, 46.0), Sense::hover());
                    let art = Rect::from_min_size(head.min, vec2(46.0, 46.0));
                    let cover = c.track.as_ref().and_then(|x| self.covers.track(x, false));
                    if c.track.is_some() {
                        widgets::cover(ui, t, art, cover, t.radius * 0.6);
                    } else {
                        ui.painter().rect_filled(art, t.corner(), mix(t.surface, t.text, 0.08));
                    }
                    ui.painter().text(
                        art.center(),
                        Align2::CENTER_CENTER,
                        d + 1,
                        bold(20.0),
                        if c.track.is_some() { Color32::WHITE } else { t.text_dim },
                    );
                    let snapshot = self.snapshot.clone();
                    let bpm = c
                        .track
                        .as_ref()
                        .and_then(|x| snapshot.features.get(&x.id))
                        .filter(|f| f.bpm > 0.0)
                        .map(|f| f64::from(f.bpm) * c.tempo.speed);
                    let room = head.width() - 56.0 - 84.0;
                    let (title, artist) =
                        c.track.as_ref().map_or(("Platine vide", "Choisissez un titre ci-dessous"), |x| {
                            (&x.title, &x.artist)
                        });
                    let rank = c.track.as_ref().map(|x| crate::rank::Rank::of(x));
                    let color = self.ranks.or(rank, t.text);
                    line(ui, art.right_top() + vec2(10.0, 3.0), room, title, bold(t.font_size), color);
                    line(
                        ui,
                        art.right_top() + vec2(10.0, 5.0 + t.font_size * 1.4),
                        room,
                        artist,
                        FontId::new(t.font_size * 0.9, t.family()),
                        t.text_dim,
                    );
                    if let Some(b) = bpm {
                        ui.painter().text(
                            head.right_top() + vec2(0.0, 2.0),
                            Align2::RIGHT_TOP,
                            format!("{b:.1}"),
                            bold(t.font_size * 1.3),
                            t.accent,
                        );
                        ui.painter().text(
                            head.right_bottom(),
                            Align2::RIGHT_BOTTOM,
                            "BPM",
                            FontId::new(t.font_size * 0.8, t.family()),
                            t.text_dim,
                        );
                    }
                    let duration = status.duration.unwrap_or(0.0);
                    ui.horizontal(|ui| {
                        if widgets::play_button(ui, t, status.playing, 36.0).clicked() && c.track.is_some() {
                            self.console.toggle(d);
                        }
                        let v = if duration > 0.0 { (status.position / duration) as f32 } else { 0.0 };
                        let marks: Vec<f32> = c
                            .loop_range
                            .filter(|_| duration > 0.0)
                            .map(|(a, b)| vec![(a / duration) as f32, (b / duration) as f32])
                            .unwrap_or_default();
                        let (_, picked) = widgets::slider(
                            ui,
                            t,
                            (width - 24.0 - 36.0 - 120.0).max(60.0),
                            v,
                            &marks,
                            "Position",
                        );
                        if let Some(p) = picked
                            && duration > 0.0
                        {
                            self.console.seek(d, f64::from(p) * duration);
                        }
                        ui.label(
                            egui::RichText::new(format!("{} / {}", clock(status.position), clock(duration)))
                                .monospace()
                                .size(t.font_size * 0.85)
                                .color(t.text_dim),
                        );
                    });
                    // Niveau de sortie de la platine.
                    let (meter, _) = ui.allocate_exact_size(vec2(width - 24.0, 5.0), Sense::hover());
                    ui.painter().rect_filled(meter, 2.0, mix(t.surface, t.text, 0.10));
                    let level = self.console.level(d).clamp(0.0, 1.0);
                    let color = if level > 0.95 { t.secondary } else { t.primary };
                    ui.painter().rect_filled(
                        Rect::from_min_max(
                            meter.min,
                            pos2(meter.left() + meter.width() * level, meter.bottom()),
                        ),
                        2.0,
                        color,
                    );
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Charger…").clicked() {
                            ui.data_mut(|m| m.insert_temp(egui::Id::unique(("choix", d)), String::new()));
                        }
                        ui.add_enabled_ui(c.track.is_some(), |ui| {
                            if ui
                                .button("Caler le tempo")
                                .on_hover_text("Sur l'autre platine en lecture")
                                .clicked()
                            {
                                let target =
                                    (0..DJ_DECKS).find(|o| *o != d && self.console.status(*o).playing);
                                match target {
                                    Some(o) if self.console.sync(d, o) => c = self.console.channel(d),
                                    Some(_) => self.info("Tempo encore inconnu : ce titre n'est pas étudié"),
                                    None => self.info("Lancez d'abord une autre platine"),
                                }
                            }
                            let beat = bpm.map_or(0.5, |b| 60.0 / b * c.tempo.speed);
                            ui.label("Boucle");
                            for n in [4.0, 8.0, 16.0] {
                                let on = c.loop_range.is_some_and(|(a, b)| (b - a - beat * n).abs() < 0.01);
                                if ui
                                    .selectable_label(on, format!("{n}"))
                                    .on_hover_text(format!("Boucle de {n} temps"))
                                    .clicked()
                                {
                                    c.loop_range = if on {
                                        None
                                    } else {
                                        Some((status.position, (status.position + beat * n).min(duration)))
                                    };
                                }
                            }
                            if icon_button(ui, t, icon::CLOSE, 11.0, false, "Vider la platine").clicked() {
                                self.console.eject(d);
                                c = self.console.channel(d);
                            }
                        });
                    });
                    self.deck_picker(ui, t, d, &mut c);
                    egui::Grid::new("reglages").num_columns(4).spacing([10.0, 6.0]).show(ui, |ui| {
                        ui.spacing_mut().slider_width = ((width - 24.0) / 2.0 - 150.0).clamp(60.0, 240.0);
                        ui.label("Volume");
                        ui.add(
                            Slider::new(&mut c.volume, 0.0..=1.0)
                                .custom_formatter(|v, _| format!("{:.0} %", v * 100.0)),
                        );
                        help::bubble(ui.label("Aigus"), "Aigus", help::MIX_EQ);
                        ui.add(band(&mut c.high));
                        ui.end_row();
                        help::bubble(ui.label("Tempo"), "Tempo", help::MIX_TEMPO);
                        let mut p = (c.tempo.speed - 1.0) * 100.0;
                        if ui.add(Slider::new(&mut p, -16.0..=16.0).suffix(" %").fixed_decimals(1)).changed()
                        {
                            c.tempo.speed = 1.0 + p / 100.0;
                        }
                        help::bubble(ui.label("Médiums"), "Médiums", help::MIX_EQ);
                        ui.add(band(&mut c.mid));
                        ui.end_row();
                        help::bubble(ui.label("Balance"), "Balance", help::MIX_PAN);
                        ui.add(Slider::new(&mut c.pan, -1.0..=1.0).fixed_decimals(1));
                        help::bubble(ui.label("Graves"), "Graves", help::MIX_EQ);
                        ui.add(band(&mut c.low));
                        ui.end_row();
                        help::bubble(ui.label("Filtre"), "Filtre", help::MIX_FILTER);
                        ui.add(Slider::new(&mut c.filter, -1.0..=1.0).fixed_decimals(1))
                            .on_hover_text("À gauche : passe-bas. À droite : passe-haut.");
                        ui.label("");
                        ui.checkbox(&mut c.tempo.keep_pitch, "Garder la hauteur");
                        ui.end_row();
                    });
                });
            },
        );
        if status.playing {
            let r = ui.min_rect();
            ui.painter().rect_stroke(r, t.corner(), Stroke::new(1.5, t.primary), egui::StrokeKind::Inside);
        }
        if c != before && c.track == self.console.channel(d).track {
            self.console.update(d, c);
        }
    }

    /// Recherche d'un titre à charger, sous les boutons de la platine.
    fn deck_picker(&mut self, ui: &mut Ui, t: &Theme, d: usize, c: &mut m36_core::playback::dj::Channel) {
        let id = egui::Id::unique(("choix", d));
        let Some(mut q) = ui.data(|m| m.get_temp::<String>(id)) else { return };
        let r = ui.add(
            egui::TextEdit::singleline(&mut q).hint_text("Artiste ou titre").desired_width(f32::INFINITY),
        );
        if ui.memory(|m| m.focused().is_none()) {
            r.request_focus();
        }
        let mut close = ui.input(|i| i.key_pressed(egui::Key::Escape));
        for x in search::search(&self.snapshot.tracks, &q).into_iter().take(6) {
            let label = format!("{} — {}", x.title, x.artist);
            if ui.add(egui::Button::new(label).frame(false).truncate()).clicked() {
                self.console.load(d, x);
                *c = self.console.channel(d);
                close = true;
            }
        }
        dim(ui, t, "Un clic droit sur un titre permet aussi de le charger ici.");
        ui.data_mut(|m| {
            if close {
                m.remove::<String>(id);
            } else {
                m.insert_temp(id, q);
            }
        });
    }
}

fn band(v: &mut f32) -> Slider<'_> {
    Slider::new(v, -24.0..=12.0).suffix(" dB").fixed_decimals(0)
}
