//! Carte de chargement de la bibliothèque : avancement, puis bilan qui attend d'être lu.

use crate::app::App;
use crate::model::{GroupKind, count_tracks};
use crate::widgets::{self, dim};
use egui::{Align2, Frame, Margin, RichText, vec2};
use m36_core::library::scan::Report;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Loading {
    pub since: Option<Instant>,
    /// Demandé par l'utilisateur : la carte s'affiche même si rien ne change.
    pub asked: bool,
    /// Un dossier a été ajouté pendant l'analyse : la relancer ensuite.
    pub again: bool,
    pub hidden: bool,
    pub done: Option<(String, String)>,
}

fn short(d: Duration) -> String {
    match d.as_secs() {
        s @ 0..60 => format!("{} s", s.max(1)),
        s => format!("{} min {:02} s", s / 60, s % 60),
    }
}

/// Durée restante, une fois la vitesse connue.
fn remaining(elapsed: Duration, done: usize, total: usize) -> Option<Duration> {
    (done >= 50 && elapsed.as_secs() >= 3 && total > done)
        .then(|| elapsed.mul_f64((total - done) as f64 / done as f64))
}

impl App {
    pub fn loading_finished(&mut self, r: &Report) {
        let took = self.loading.since.take().map_or(Duration::ZERO, |s| s.elapsed());
        tracing::info!(
            "analyse terminée : {} ajoutés, {} illisibles, {} s",
            r.added,
            r.failed.len(),
            took.as_secs()
        );
        let show = self.loading.asked || r.added >= 20;
        if !show {
            return;
        }
        self.snapshot = self.library.snapshot();
        let albums = self.groups_of(GroupKind::Album).len();
        let artists = self.groups_of(GroupKind::Artist).len();
        let mut detail = format!(
            "{}, {albums} album{}, {artists} artiste{}.",
            count_tracks(self.snapshot.tracks.len()),
            if albums > 1 { "s" } else { "" },
            if artists > 1 { "s" } else { "" },
        );
        detail += &match r.added {
            0 => " Rien de nouveau.".to_string(),
            n => format!(
                " {} en {}.",
                if n > 1 { format!("{n} ajoutés") } else { "1 ajouté".into() },
                short(took)
            ),
        };
        if !r.failed.is_empty() {
            detail += &format!(" {} illisibles, détaillés dans le journal.", r.failed.len());
        }
        self.loading.done = Some(("Bibliothèque chargée".into(), detail));
        self.loading.hidden = false;
        self.loading.asked = false;
    }

    pub fn show_loading(&mut self, ctx: &egui::Context) {
        let t = self.theme.clone();
        let (found, total, done) = (
            self.scan.found.load(Ordering::Relaxed),
            self.scan.total.load(Ordering::Relaxed),
            self.scan.done.load(Ordering::Relaxed),
        );
        let running = self.loading.since.filter(|_| self.loading.asked || total >= 20);
        if self.loading.hidden || (running.is_none() && self.loading.done.is_none()) {
            return;
        }
        egui::Area::new(egui::Id::unique("chargement"))
            .anchor(Align2::RIGHT_BOTTOM, vec2(-16.0, -104.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                Frame::window(ui.style()).inner_margin(Margin::same(16)).show(ui, |ui| {
                    ui.set_width(330.0);
                    if let Some(since) = running {
                        ui.label(RichText::new("Chargement de votre bibliothèque").strong());
                        ui.add_space(6.0);
                        let v = done as f32 / total.max(1) as f32;
                        ui.add(egui::ProgressBar::new(v).desired_height(8.0).fill(t.primary));
                        ui.add_space(4.0);
                        dim(
                            ui,
                            &t,
                            if total == 0 {
                                format!("Recherche des fichiers… {found} trouvés")
                            } else if done >= total {
                                "Enregistrement…".into()
                            } else {
                                let left = remaining(since.elapsed(), done, total)
                                    .map(|d| format!(" · encore {} environ", short(d)));
                                format!("{done} titres lus sur {total}{}", left.unwrap_or_default())
                            },
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui.button("Masquer").on_hover_text("Le chargement continue.").clicked() {
                                self.loading.hidden = true;
                            }
                            if ui.button("Arrêter").clicked() {
                                self.loading.again = false;
                                self.scan.cancel.store(true, Ordering::Relaxed);
                            }
                        });
                    } else if let Some((title, detail)) = self.loading.done.clone() {
                        ui.label(RichText::new(title).strong());
                        ui.add_space(4.0);
                        dim(ui, &t, detail);
                        ui.add_space(8.0);
                        if widgets::primary(ui, &t, "OK").clicked() {
                            self.loading.done = None;
                        }
                    }
                });
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remaining_time_waits_for_a_reliable_speed() {
        let s = Duration::from_secs;
        assert_eq!(remaining(s(1), 100, 1000), None);
        assert_eq!(remaining(s(10), 10, 1000), None);
        assert_eq!(remaining(s(10), 100, 400), Some(s(30)));
        assert_eq!((short(s(0)), short(s(111))), ("1 s".into(), "1 min 51 s".into()));
    }
}
