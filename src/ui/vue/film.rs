//! Vidéo de la vue : ce que montre l'écran, avec le son joué.

use super::shot::pixels_of;
use crate::app::App;
use m36_core::video::{FPS, Recorder};
use m36_visuals::clock;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// Le message de départ disparaît avant la première image.
const DELAY: Duration = Duration::from_millis(1700);
/// Images demandées et pas encore reçues : au-delà, la carte graphique est en retard.
const WAITING: u32 = 3;

pub struct Film {
    path: PathBuf,
    start: Instant,
    recorder: Option<Recorder>,
    next: Instant,
    waiting: Arc<AtomicU32>,
    /// Dernière fois que la vue était affichée.
    seen: Instant,
}

impl Film {
    /// Vrai si l'image affichée part dans le fichier.
    pub fn rolling(&self) -> bool {
        self.recorder.is_some()
    }

    pub fn time(&self) -> String {
        clock(self.recorder.as_ref().map_or(0.0, |r| r.reel.started.elapsed().as_secs_f64()))
    }
}

impl App {
    pub fn toggle_film(&mut self) {
        if self.vue.film.is_some() {
            self.end_film(None);
            return;
        }
        let path = self.view_file("mp4");
        let now = Instant::now();
        self.vue.film = Some(Film {
            path,
            start: now + DELAY,
            recorder: None,
            next: now,
            waiting: Arc::default(),
            seen: now,
        });
        self.hint("La vidéo va commencer. Ctrl+Maj+R pour l'arrêter.");
    }

    /// Prend l'image en cours si c'est son tour. À appeler en fin de dessin.
    pub fn film(&mut self, ctx: &egui::Context) {
        let Some(film) = &mut self.vue.film else { return };
        ctx.request_repaint_after(Duration::from_millis(1000 / u64::from(FPS)));
        let now = Instant::now();
        if self.vue.rect.is_some() {
            film.seen = now;
        } else if film.recorder.is_none() {
            self.vue.film = None;
            self.error("Affichez d'abord le visualiseur");
            return;
        }
        if now.duration_since(film.seen) > Duration::from_millis(500) {
            self.end_film(Some("La vue n'est plus affichée : la vidéo est terminée."));
            return;
        }
        let Some(rect) = self.vue.rect.filter(|_| now >= film.start) else { return };
        let crop = pixels_of(rect, ctx);
        if film.recorder.is_none() {
            let size = [crop[2] - crop[0], crop[3] - crop[1]];
            match Recorder::start(&film.path, size, self.player.engine().tap.clone()) {
                Ok(r) => {
                    (film.recorder, film.next) = (Some(r), now);
                    self.toasts.clear();
                }
                Err(e) => {
                    self.vue.film = None;
                    self.error(format!("Vidéo impossible : {e}"));
                    return;
                }
            }
        }
        let Some(r) = &film.recorder else { return };
        if r.failed() {
            self.end_film(None);
            return;
        }
        // Une marge d'un quart d'image : la cadence de l'écran ne tombe pas juste.
        let step = Duration::from_secs(1) / FPS;
        if now + step / 4 < film.next || film.waiting.load(Ordering::Relaxed) >= WAITING {
            return;
        }
        film.next = (film.next + step).max(now);
        film.waiting.fetch_add(1, Ordering::Relaxed);
        let (reel, waiting) = (r.reel.clone(), film.waiting.clone());
        ctx.request_screenshot(move |img| {
            reel.push(bytemuck::cast_slice(img.pixels()), img.width(), crop, now);
            waiting.fetch_sub(1, Ordering::Relaxed);
        });
    }

    /// Arrête la vidéo et termine le fichier en arrière-plan.
    pub fn end_film(&mut self, note: Option<&str>) {
        let Some(film) = self.vue.film.take() else { return };
        // Les messages retenus pendant la vidéo s'affichent maintenant.
        let until = Instant::now() + Duration::from_secs(4);
        self.toasts.iter_mut().for_each(|t| t.until = until);
        let Some(r) = film.recorder else {
            self.hint("Vidéo annulée");
            return;
        };
        if let Some(n) = note {
            self.info(n);
        }
        let lost = r.reel.lost.clone();
        self.background(
            move || r.finish(),
            move |app, r| {
                if let Some(path) = app.check(r) {
                    app.info(format!("Vidéo enregistrée : {}", path.display()));
                    let n = lost.load(Ordering::Relaxed);
                    if n > FPS {
                        app.info(format!(
                            "{n} images ont été répétées : le PC ne suivait pas. Une fenêtre plus petite aidera."
                        ));
                    }
                }
            },
        );
    }

    /// Fermeture de l'application : le fichier doit rester lisible.
    pub fn close_film(&mut self) {
        if let Some(r) = self.vue.film.take().and_then(|f| f.recorder)
            && let Err(e) = r.finish()
        {
            tracing::warn!("vidéo non terminée : {e}");
        }
    }
}
