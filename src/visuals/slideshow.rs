//! Diaporama : vos images, animées par la musique.

use super::climate::Climate;
use super::cue::{Cue, Notes, Play};
use super::gpu::{self, Photos};
use super::photo::{PILE, Photo, Pile, pair};
use super::{Frame, Info, Visualizer, pictures};
use egui::{Align2, Color32, FontId, Rect, Ui, vec2};
use m36_analyse::Pulse;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

/// La première entrée choisit pour chaque image ; les suivantes sont dans l'ordre du shader.
pub const STYLES: [&str; gpu::EFFECTS + 1] = [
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
    "Mosaïque",
    "Éclatement",
    "Tranches",
    "Vitrail",
    "Fenêtres",
    "Forme vivante",
    "Carrousel",
    "Image dans le spectre",
    "Cadre qui respire",
    "Tunnel d'images",
    "Mur de pochettes",
    "Éventail de cartes",
    "Liquide",
    "Double exposition",
    "Éclairs d'images",
    "Collage",
    "Table de jeu",
    "Glitch classique",
    "Cassette classique",
    "Choc d'animé",
    "Grain de BD",
    "Page de BD",
    "Zoom rythmé",
    "Séisme",
    "Jeu : Pistes",
    "Jeu : Cibles",
    "Jeu : Glisse",
    "Jeu : Tambour",
    "Buée sur le miroir",
    "Miroir essuyé",
    "Page tournée",
    "Page déchirée",
    "Peinture",
    "Vieux téléviseur",
    "Mur de téléviseurs",
    "Apesanteur",
    "Planètes d'images",
    "Cinéma en plein air",
    "Fenêtre du train",
    "Mur d'affiches",
    "Marée",
];
/// Les effets, rangés pour le menu : titre du rayon, puis indices dans `STYLES`.
pub const SHELVES: [(&str, &[usize]); 8] = [
    ("Image entière", &[1, 7, 12, 25, 21, 8, 30, 11, 31, 26]),
    ("Manga et BD", &[32, 35, 36, 33, 34]),
    ("Contours", &[2, 3, 4, 5, 6, 20, 18]),
    ("Matières", &[41, 42, 43, 44, 45]),
    ("Découpée", &[13, 14, 15, 16, 9, 10]),
    ("Décors", &[46, 50, 51, 53]),
    ("Plusieurs images", &[17, 19, 22, 23, 24, 29, 27, 28, 52, 47, 48, 49]),
    ("Jeux", &[37, 38, 39, 40]),
];
/// Images dont un effet se sert en plus de celle de l'écran : la suivante, les vignettes.
const AFTER: u8 = 1;
const SMALL: u8 = 2;
/// Rang du « Cinéma en plein air ».
const OPEN_AIR: usize = 49;
const NEEDS: [u8; gpu::EFFECTS] = [
    0, 0, 0, 0, 0, 0, 0, AFTER, 0, AFTER, AFTER, 0, 0, AFTER, AFTER, AFTER, SMALL, AFTER, SMALL, 0, 0, SMALL,
    SMALL, SMALL, AFTER, AFTER, SMALL, SMALL, SMALL, 0, 0, 0, 0, AFTER, 0, 0, SMALL, SMALL, SMALL, SMALL, 0,
    0, AFTER, AFTER, 0, 0, SMALL, SMALL, SMALL, 0, 0, SMALL, 0,
];
pub const PARTICLES: [&str; 6] = ["Aucune", "Poussière", "Neige", "Pluie", "Braises", "Lucioles"];
pub const TRANSITIONS: [&str; 6] = ["Fondu", "Plongée", "Glitch", "Brûlure", "Balayage", "Spectre"];
/// Styles proposés d'office, avec un sujet net et sans.
const WITH: [usize; 25] =
    [1, 31, 42, 25, 45, 6, 44, 33, 17, 49, 2, 41, 34, 15, 52, 4, 43, 32, 24, 50, 20, 40, 35, 13, 14];
const WITHOUT: [usize; 28] = [
    3, 34, 44, 12, 50, 5, 42, 33, 19, 45, 11, 41, 31, 15, 52, 4, 43, 32, 24, 49, 8, 40, 14, 35, 10, 13, 17,
    20,
];
/// S'y ajoutent, dans un dossier d'au moins quatre images, ceux qui en montrent plusieurs.
const MANY: [usize; 16] = [16, 28, 51, 21, 36, 47, 23, 26, 38, 46, 18, 37, 48, 27, 22, 39];

/// Secondes entre deux événements d'un effet, au moins et au plus ; `own` : ceux déjà passés sur
/// cette image.
fn gap(style: usize, own: f32) -> [f32; 2] {
    match style {
        // Le temps de poser la carte, de la brûler et d'en piocher une autre.
        28 => [3.6, 6.0],
        // Les cases s'ouvrent vite, puis la page reste.
        33 if own < 7.0 => [0.34, 0.7],
        33 => [2.0, 5.0],
        35 => [0.8, 4.0],
        // Un miroir essuyé le reste un moment ; une page se déchire par étapes.
        WIPED => [7.5, 12.0],
        TEAR => [1.7, 3.6],
        _ => [1.15, 4.0],
    }
}

const WIPED: usize = 41;
const PAGE: usize = 42;
const TEAR: usize = 43;

/// Durée d'un changement d'image pour les effets qui le mettent eux-mêmes en scène : leur décor
/// continue, seule l'image change.
fn relay(style: usize) -> Option<f32> {
    match style {
        36..=39 => Some(2.6),
        40 | 41 => Some(2.4),
        PAGE => Some(1.5),
        TEAR => Some(1.9),
        44 => Some(1.2),
        // Un tunnel, une vague ou un coup de brosse le temps de changer.
        45 | 46 => Some(1.1),
        47..=50 => Some(1.8),
        51 | 52 => Some(2.2),
        _ => None,
    }
}

/// Vignettes qu'un jeu montre en ce moment, une par bit : en remplacer une se verrait.
fn on_screen(play: Play, time: f64, travel: f64, turn: usize) -> u16 {
    // Même tirage que dans les shaders : rang du panneau et côté de la route.
    let mark = |id: f64, side: f64| {
        let h = (id * 0.3125 + side * 0.22 + 0.5).rem_euclid(1.0);
        1u16 << ((h * 16.0) as u16).min(15)
    };
    let row = |first: f64, count: i32| {
        (0..count).fold(0, |m, i| {
            let id = first + f64::from(i);
            m | mark(id, -1.0) | mark(id, 1.0)
        })
    };
    let time = time % 3600.0;
    match play {
        Play::Lanes => row((time * 5.6 / 2.1 * 0.55 / 1.55).floor(), 6),
        Play::Glide => row((time * 8.5 / 6.5).floor() + 1.0, 6),
        Play::Aim => [-1.0, 1.0].into_iter().fold(0, |m, side| {
            let run = side * (time * 0.10 + travel % 8192.0 * 0.02);
            (-3..=3).fold(m, |m, i| m | mark((run + f64::from(i) * 0.9).floor(), side))
        }),
        // Les danseurs tirent leur carte au rang de l'image, l'un après l'autre.
        Play::Drum => {
            let of = |turn: usize| {
                (0..3).fold(0, |m, k| {
                    let id = f64::from(k) + (turn % 96) as f64 * 0.2;
                    m | mark(id, -1.0) | mark(id, 1.0)
                })
            };
            of(turn) | of(turn + 1)
        }
    }
}

/// Jeu dont un effet reprend les notes.
pub(crate) fn play(style: usize) -> Option<Play> {
    [Play::Lanes, Play::Aim, Play::Glide, Play::Drum].get(style.checked_sub(36)?).copied()
}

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
    /// Depuis quand la suivante est prête.
    waited: f32,
    pile: Option<Arc<Pile>>,
    loading: Option<Receiver<Option<Photo>>>,
    age: f32,
    last_beats: u32,
    count: usize,
    cue: Cue,
    /// Événements déjà passés sur cette image.
    own: f32,
    /// Effet de l'image d'avant, et ce qu'elle avait connu.
    last: Option<usize>,
    worn: f32,
    seamless: bool,
    notes: Notes,
    climate: Climate,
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
                    self.waited = 0.0;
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

    /// Effet de la `count`-ième image, celui de l'auditeur ou le suivant de la liste.
    fn style(&self, wanted: usize, count: usize, photo: &Photo) -> usize {
        let outlined = photo.field.length > 0.0;
        match wanted {
            0 if self.files.len() >= 4 && count % 3 == 2 => MANY[count / 3 % MANY.len()],
            0 if outlined => WITH[count % WITH.len()],
            0 => WITHOUT[count % WITHOUT.len()],
            // Sans sujet net, les effets de silhouette suivent tous les contours de l'image.
            2 | 3 if !outlined => 3,
            v => v - 1,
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
        // Au rythme : seizième frappe, avec un minimum de deux secondes ; un drop suffit à lui seul.
        let enough = if f.sound.source == Pulse::Drop.index() { 1 } else { 16 };
        let beats = f.sound.beat_count.wrapping_sub(self.last_beats);
        let due = if o.slideshow_on_beat && f.playing {
            (beats >= enough && self.age > 2.0) || self.age > secs * 3.0
        } else {
            self.age > secs
        };
        // L'effet de l'image suivante se prépare pendant celle-ci : le changement n'attend rien.
        let coming = self.ready.as_ref().map(|p| self.style(f.look.variant, self.count + 1, p));
        let prepared = self.shown.is_none() || coming.is_some_and(|s| gpu::is_ready(gpu::style_key(s)));
        self.waited += f.dt;
        if (due || self.shown.is_none())
            && (prepared || self.age > secs * 3.0 + 4.0)
            && let Some(p) = self.ready.take()
        {
            if let (Some(pile), Some(old)) = (&self.pile, &self.shown) {
                let busy =
                    self.last.and_then(play).map_or(0, |p| on_screen(p, f.time, f.path.travel, self.count));
                let turn = |i: usize| (self.count + i) % PILE as usize;
                let free = (0..PILE as usize).map(turn).find(|i| busy >> i & 1 == 0);
                pile.renew(free.unwrap_or(turn(0)) as u32, old.clone());
            }
            self.previous = self.shown.replace(p);
            self.worn = self.own;
            self.count += 1;
            self.age = 0.0;
            self.last_beats = f.sound.beat_count;
            // Un miroir qu'on vient d'essuyer le reste : l'image change derrière lui.
            if self.last != Some(WIPED) || self.cue.since() > 7.5 {
                self.cue.fresh();
            }
            self.own = 0.0;
        }
        let photo = self.shown.as_ref()?;
        let style = self.style(f.look.variant, self.count, photo);
        // Tant que l'effet reste le même, son décor continue : seule l'image change.
        if self.age == 0.0 {
            self.seamless = relay(style).is_some() && self.last == Some(style);
        }
        let own = relay(style).filter(|_| self.seamless || matches!(style, PAGE | TEAR));
        self.last = Some(style);
        let step = if self.previous.is_some() { self.age / own.unwrap_or(FADE) } else { 1.0 };
        // Durée attendue de l'image, pour ce qui doit être fini avant la suivante.
        let bpm = if f.sound.bpm > 40.0 { f.sound.bpm } else { 110.0 };
        let stay = if o.slideshow_on_beat { (960.0 / bpm).clamp(3.0, secs * 3.0) } else { secs };
        // Les vignettes se lisent dès qu'un effet peut en avoir besoin, et partent avec lui.
        let small = NEEDS[style] & SMALL != 0 || (f.look.variant == 0 && self.files.len() >= 4);
        if !small {
            self.pile = None;
        } else if self.pile.as_ref().is_none_or(|p| p.is_lost()) {
            self.pile = Some(Pile::open(&self.files, self.next));
        }
        let cue = self.cue.step(f, gap(style, self.own));
        self.own = cue[3];
        let (notes, hand) = play(style).map(|p| self.notes.near(f, p)).unwrap_or_default();
        let mut sky = self.climate.step(f);
        // Le cinéma en plein air ne joue que la nuit tombée.
        if style == OPEN_AIR {
            sky.hour = (0.90 + 0.10 * (f.time * 0.017).sin() as f32).fract();
            (sky.cloud, sky.rain, sky.wet) = (sky.cloud * 0.4, 0.0, 0.0);
        }
        let photo = self.shown.as_ref()?;
        let k = self.count as f32 * 2.4;
        let colors =
            if f.look.from_image { pair(photo.dominant) } else { [f.palette.accent, f.palette.secondary] };
        let field = &photo.field;
        let scene = gpu::PhotoScene {
            photos: Photos {
                now: photo.clone(),
                before: self.previous.as_ref().filter(|_| step < 1.0).unwrap_or(photo).clone(),
                after: self.ready.as_ref().filter(|_| NEEDS[style] & AFTER != 0).cloned(),
                pile: self.pile.clone(),
                stills: [photo.step(f.dt), self.previous.as_ref().and_then(|p| p.step(f.dt))],
                seamless: self.seamless,
            },
            style,
            age: self.age.min(3600.0),
            step: step.min(1.0),
            drift: vec2(k.cos(), k.sin()),
            // La neige et la poussière se perdraient sur une planche, un tapis ou des notes.
            particles: o.particles.unwrap_or(if matches!(style, 28 | 32 | 33 | 36..) {
                0
            } else {
                [1, 5, 4][self.count % 3]
            }),
            transition: match own {
                Some(_) => TRANSITIONS.len(),
                None => o.transition.unwrap_or(self.count % TRANSITIONS.len()),
            },
            seed: (self.count % 96) as f32,
            center: vec2(field.center[0], field.center[1]),
            arrival: (self.waited / 0.8).min(1.0),
            next: coming,
            cue,
            notes,
            hand,
            sky,
            share: (self.age / stay).min(4.0),
            worn: self.worn,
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
        self.pile = None;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_effect_has_its_place() {
        assert_eq!(STYLES.len(), gpu::EFFECTS + 1);
        // « Automatique » est à part.
        let mut seen: Vec<usize> = SHELVES.iter().flat_map(|s| s.1.iter().copied()).chain([0]).collect();
        seen.sort_unstable();
        assert_eq!(seen, (0..STYLES.len()).collect::<Vec<_>>());
        // Les deux derniers rayons réunissent les effets à vignettes, et eux seuls.
        for (i, (name, list)) in SHELVES.iter().enumerate() {
            assert!(list.iter().all(|v| (NEEDS[v - 1] & SMALL != 0) == (i + 2 >= SHELVES.len())), "{name}");
        }
        for (list, needs) in [(&WITH[..], 0), (&WITHOUT, 0), (&MANY, SMALL)] {
            assert!(list.iter().all(|s| *s < gpu::EFFECTS && NEEDS[*s] & SMALL == needs), "{list:?}");
        }
    }

    /// Chaque effet dit vrai sur les images dont il a besoin.
    #[test]
    fn needs_match_the_shaders() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("shaders/photo");
        let source = include_str!("gpu.rs");
        for (style, needs) in NEEDS.iter().enumerate() {
            let line = source.split(&format!("        {style} => wgsl!(\"photo/")).nth(1);
            let name = line.map_or("maree.wgsl", |l| l.split('"').next().unwrap());
            let text = std::fs::read_to_string(dir.join(name)).unwrap();
            let uses = |words: &[&str]| words.iter().any(|w| text.contains(w));
            assert_eq!(needs & AFTER != 0, uses(&["coming(", "(after,", "next_sheet("]), "{name}");
            assert_eq!(needs & SMALL != 0, uses(&["tile("]), "{name}");
        }
    }
}
