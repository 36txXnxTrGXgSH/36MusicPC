//! Diaporama : vos images, animées par la musique.

use super::gpu::{self, Photos};
use super::photo::{Photo, pair};
use super::{Frame, Info, Visualizer, pictures};
use egui::{Align2, Color32, FontId, Rect, Ui, vec2};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

/// La première entrée choisit pour chaque image ; les suivantes sont dans l'ordre du shader.
const STYLES: [&str; 13] = [
    "Automatique",
    "Mouvement simple",
    "Silhouette en spectre",
    "Aura du sujet",
    "Contours néon",
    "Cercle",
    "Barres",
    "Profondeur 3D",
    "Glitch",
    "Mur de blocs 3D",
    "Kaléidoscope",
    "Cassette vidéo",
    "Reflet sur l'eau",
];
pub const PARTICLES: [&str; 6] = ["Aucune", "Poussière", "Neige", "Pluie", "Braises", "Lucioles"];
pub const TRANSITIONS: [&str; 5] = ["Fondu", "Plongée", "Glitch", "Brûlure", "Balayage"];
/// Styles proposés d'office, avec un sujet net et sans.
const WITH: [usize; 5] = [1, 6, 2, 4, 1];
const WITHOUT: [usize; 6] = [3, 5, 11, 4, 8, 10];

#[derive(Default)]
pub struct Slideshow {
    dir: Option<PathBuf>,
    first: Option<PathBuf>,
    files: Vec<PathBuf>,
    next: usize,
    failed: usize,
    shown: Option<Arc<Photo>>,
    previous: Option<Arc<Photo>>,
    ready: Option<Arc<Photo>>,
    loading: Option<Receiver<Option<Photo>>>,
    age: f32,
    last_beats: u32,
    count: usize,
}

const FADE: f32 = 1.3;

impl Slideshow {
    fn open(&mut self, dir: Option<PathBuf>, first: Option<PathBuf>) {
        let files = dir.as_deref().map(pictures::list).unwrap_or_default();
        let next = first.as_ref().and_then(|f| files.iter().position(|x| x == f)).unwrap_or(0);
        // L'image à l'écran y reste jusqu'à l'arrivée de la suivante.
        let shown = self.shown.take();
        *self = Self {
            dir,
            first,
            files,
            next,
            shown,
            age: f32::MAX / 4.0,
            count: self.count,
            ..Default::default()
        };
    }

    /// Faux si aucune image du dossier ne s'ouvre.
    fn readable(&self) -> bool {
        !self.files.is_empty() && (self.failed < self.files.len() || self.shown.is_some())
    }

    fn preload(&mut self) {
        if let Some(rx) = &self.loading {
            match rx.try_recv() {
                Ok(p) => {
                    self.failed = if p.is_some() { 0 } else { self.failed + 1 };
                    self.ready = p.map(Arc::new);
                    self.loading = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.failed += 1;
                    self.loading = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        } else if self.ready.is_none() && self.failed < self.files.len() {
            // Une seule image : inutile de la relire sans fin.
            if self.files.len() == 1 && self.shown.is_some() {
                return;
            }
            let path = self.files[self.next % self.files.len()].clone();
            self.next += 1;
            let (tx, rx) = channel();
            std::thread::spawn(move || {
                let _ = tx.send(Photo::load(&path));
            });
            self.loading = Some(rx);
        }
    }
}

impl Visualizer for Slideshow {
    fn info(&self) -> Info {
        Info {
            family: crate::Family::Words,
            id: "diaporama",
            name: "Diaporama",
            description: "Vos images, animées par la musique",
            animated: true,
            drawn: false,
        }
    }

    fn variants(&self) -> &'static [&'static str] {
        &STYLES
    }

    fn shader(&mut self, f: &Frame<'_>) -> Option<gpu::Shader> {
        let o = f.options;
        if self.dir != o.slideshow_dir || self.first != o.slideshow_first {
            self.open(o.slideshow_dir.clone(), o.slideshow_first.clone());
        }
        if !self.readable() {
            return None;
        }
        self.preload();
        self.age += f.dt;
        let secs = o.slideshow_secs.max(2.0);
        // Au rythme : seizième temps fort, avec un minimum de deux secondes.
        let beats = f.sound.beat_count.wrapping_sub(self.last_beats);
        let due = if o.slideshow_on_beat && f.playing {
            (beats >= 16 && self.age > 2.0) || self.age > secs * 3.0
        } else {
            self.age > secs
        };
        if (due || self.shown.is_none())
            && let Some(p) = self.ready.take()
        {
            self.previous = self.shown.replace(p);
            self.count += 1;
            self.age = 0.0;
            self.last_beats = f.sound.beat_count;
        }
        let photo = self.shown.as_ref()?;
        let step = if self.previous.is_some() { self.age / FADE } else { 1.0 };
        let outlined = photo.field.length > 0.0;
        let style = match f.look.variant {
            0 if outlined => WITH[self.count % WITH.len()],
            0 => WITHOUT[self.count % WITHOUT.len()],
            // Sans sujet net, les effets de silhouette suivent tous les contours de l'image.
            2 | 3 if !outlined => 3,
            v => v - 1,
        };
        let k = self.count as f32 * 2.4;
        let colors =
            if f.look.from_image { pair(photo.dominant) } else { [f.palette.accent, f.palette.secondary] };
        let field = &photo.field;
        let scene = gpu::PhotoScene {
            photos: Photos {
                now: photo.clone(),
                before: self.previous.as_ref().filter(|_| step < 1.0).unwrap_or(photo).clone(),
                stills: [photo.step(f.dt), self.previous.as_ref().and_then(|p| p.step(f.dt))],
            },
            style,
            age: self.age.min(3600.0),
            step: step.min(1.0),
            drift: vec2(k.cos(), k.sin()),
            particles: o.particles.unwrap_or([1, 5, 4][self.count % 3]),
            transition: o.transition.unwrap_or(self.count % TRANSITIONS.len()),
            seed: (self.count % 97) as f32,
            center: vec2(field.center[0], field.center[1]),
        };
        let shader = gpu::photo(scene, f, [colors[0], colors[1], f.palette.background]);
        if step >= 1.0 {
            self.previous = None;
        }
        Some(shader)
    }

    fn rest(&mut self) {
        // La prochaine image sera celle qui suit la dernière vue.
        (self.shown, self.previous, self.ready, self.loading) = (None, None, None, None);
        self.age = f32::MAX / 4.0;
    }

    fn paint(&mut self, ui: &mut Ui, rect: Rect, f: &Frame<'_>) {
        let o = f.options;
        if !self.readable() || self.shown.is_none() {
            if f.backdrop {
                ui.painter().rect_filled(rect, 0.0, Color32::BLACK);
            }
            let text = match (&self.dir, self.readable()) {
                (None, _) => "Choisissez vos images dans Réglages → Affichage",
                (_, true) => "Préparation…",
                _ => "Aucune image lisible dans ce dossier",
            };
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                text,
                FontId::proportional(18.0),
                Color32::from_gray(170),
            );
            return;
        }
        if o.slideshow_title && !f.title.is_empty() {
            title(ui, rect, f);
        }
    }
}

/// Titre et artiste en bas à gauche, comme sur les chaînes musicales.
fn title(ui: &Ui, rect: Rect, f: &Frame<'_>) {
    let size = (rect.height() * 0.050).clamp(12.0, 46.0);
    let at = rect.left_bottom() + vec2(size * 1.1, -size * 2.0);
    let width = rect.width() - size * 2.2;
    // Voile en bas : le titre reste lisible sur une image claire.
    let mut veil = egui::Mesh::default();
    for (y, alpha) in [(rect.bottom() - size * 5.0, 0), (rect.bottom(), 170)] {
        veil.colored_vertex(egui::pos2(rect.left(), y), Color32::from_black_alpha(alpha));
        veil.colored_vertex(egui::pos2(rect.right(), y), Color32::from_black_alpha(alpha));
    }
    veil.add_triangle(0, 1, 2);
    veil.add_triangle(1, 2, 3);
    ui.painter().add(veil);
    for (text, y, k, alpha) in [(f.title, 0.0, 1.0, 255), (f.artist, size * 1.05, 0.62, 205)] {
        for (off, c) in [
            (vec2(0.0, size * 0.05), Color32::from_black_alpha(170)),
            (vec2(0.0, 0.0), Color32::from_white_alpha(alpha)),
        ] {
            let mut job =
                egui::text::LayoutJob::simple_singleline(text.into(), FontId::proportional(size * k), c);
            job.wrap = egui::text::TextWrapping::truncate_at_width(width);
            let g = ui.painter().layout_job(job);
            ui.painter().galley(at + vec2(0.0, y - size * 0.5) + off, g, c);
        }
    }
}
