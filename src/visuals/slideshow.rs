//! Diaporama : vos images, animées par la musique.

use super::climate::Climate;
use super::cue::{Cue, Notes, Play};
use super::deal::{Among, Deal, Memory, has, mark};
use super::gpu::{self, Photos};
use super::photo::{PILE, Photo, Pile, pair};
use super::{Frame, Info, Visualizer, pictures};
use egui::{Color32, FontId, Rect, Ui, Vec2, vec2};
use m36_analyse::Pulse;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

/// La première entrée choisit pour chaque image ; les suivantes sont dans l'ordre du shader. Un nom vide
/// est un effet retiré : sa place reste, car les réglages retiennent les rangs.
pub const STYLES: [&str; gpu::EFFECTS + 1] = [
    "Automatique",
    "Mouvement simple",
    "Silhouette en spectre",
    "Aura du sujet",
    "Contours néon",
    "Cercle",
    "Barres",
    "",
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
    "",
    "Buée sur le miroir",
    "Miroir essuyé",
    "Page tournée",
    "Page déchirée",
    "Peinture",
    "Vieux téléviseur",
    "Mur de téléviseurs",
    "",
    "Planètes d'images",
    "Cinéma en plein air",
    "Fenêtre du train",
    "Mur d'affiches",
    "Marée",
    "Cercle d'incantation",
    "Impact dessiné",
    "Fumée au ralenti",
    "Explosion dessinée",
    "Traînées",
    "Contours à la craie",
    "Projecteurs",
    "Trois couleurs",
    "Lumière noire",
    "Lampe torche",
    "Persiennes",
    "Rideau de scène",
    "Nuit d'orage",
    "Grotte",
    "Musée",
];
/// Les effets, rangés pour le menu : titre du rayon, puis indices dans `STYLES`.
pub const SHELVES: [(&str, &[usize]); 10] = [
    ("Image entière", &[1, 12, 25, 21, 8, 30, 11, 31, 26]),
    ("Manga et BD", &[32, 35, 36, 33, 34]),
    ("Dessin animé", &[55, 56, 57, 58, 59]),
    ("Lumières", &[60, 61, 62, 63, 64, 65, 66, 67]),
    ("Contours", &[2, 3, 4, 5, 6, 20, 18]),
    ("Matières", &[41, 42, 43, 44, 45]),
    ("Découpée", &[13, 14, 15, 16, 9, 10]),
    ("Décors", &[54, 46, 50, 51, 53]),
    ("Plusieurs images", &[17, 19, 22, 23, 24, 29, 27, 28, 52, 47, 49, 68]),
    ("Jeux", &[37, 38, 39]),
];
/// Images dont un effet se sert en plus de celle de l'écran : la suivante, les vignettes.
const AFTER: u8 = 1;
const SMALL: u8 = 2;
/// Rang du « Cinéma en plein air ».
const OPEN_AIR: usize = 49;
const NEEDS: [u8; gpu::EFFECTS] = [
    0, 0, 0, 0, 0, 0, 0, AFTER, 0, AFTER, AFTER, 0, 0, AFTER, 0, AFTER, SMALL, AFTER, SMALL, 0, 0, SMALL,
    SMALL, SMALL, AFTER, AFTER, SMALL, SMALL, SMALL, 0, 0, 0, 0, AFTER, 0, 0, SMALL, SMALL, SMALL, 0, 0, 0,
    AFTER, AFTER, 0, 0, SMALL, 0, SMALL, 0, 0, SMALL, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, SMALL,
];
pub const PARTICLES: [&str; 6] = ["Aucune", "Poussière", "Neige", "Pluie", "Braises", "Lucioles"];
pub const TRANSITIONS: [&str; 6] = ["Fondu", "Plongée", "Glitch", "Brûlure", "Balayage", "Spectre"];
/// Effets qui ne valent que sur une image au sujet net, et ceux qui n'en veulent pas.
const WITH: [usize; 3] = [1, 2, 25];
const WITHOUT: [usize; 7] = [3, 5, 8, 10, 11, 12, 19];
/// Entrées du menu décochées d'office : trop simples, ou doublées par une version plus belle.
const SPARE: [usize; 5] = [1, 8, 10, 30, 31];

/// Vrai si cet effet du menu existe encore.
pub fn kept(i: usize) -> bool {
    STYLES.get(i).is_some_and(|n| !n.is_empty())
}

/// Effets cochés tant que l'auditeur n'a rien changé.
pub fn usual() -> Among {
    (1..STYLES.len()).filter(|i| kept(*i) && !SPARE.contains(i)).fold(0, |m, i| m | 1 << i)
}

/// Effets parmi lesquels tirer celui d'une image. `many` : le dossier a de quoi remplir les effets à
/// plusieurs images ; une image sur trois en porte un.
fn candidates(among: Among, outlined: bool, many: bool, turn: usize) -> Vec<usize> {
    let all = (1..STYLES.len()).filter(|i| kept(*i));
    let ticked: Vec<usize> = all.clone().filter(|i| has(among, *i)).map(|i| i - 1).collect();
    let small = |s: &usize| NEEDS[*s] & SMALL != 0;
    let fits = |s: &usize| {
        let wrong: &[usize] = if outlined { &WITHOUT } else { &WITH };
        !wrong.contains(s) && (many || !small(s))
    };
    let good: Vec<usize> = ticked.iter().copied().filter(fits).collect();
    let part: Vec<usize> = good.iter().copied().filter(|s| small(s) == (turn % 3 == 2)).collect();
    [part, good, ticked].into_iter().find(|l| !l.is_empty()).unwrap_or_else(|| all.map(|i| i - 1).collect())
}

/// Secondes entre deux événements d'un effet, au moins et au plus ; `own` : ceux déjà passés sur
/// cette image.
fn gap(style: usize, own: f32) -> [f32; 2] {
    match style {
        // La première carte part vite ; ensuite, le temps de voir son effet et d'en piocher une autre.
        TABLE if own < 0.5 => [1.9, 3.2],
        TABLE => [8.2, 12.0],
        // Les cases s'ouvrent vite, puis la page reste.
        33 if own < 7.0 => [0.34, 0.7],
        33 => [2.0, 5.0],
        35 => [0.8, 4.0],
        // Les lames s'écartent, restent ouvertes, se referment : le temps de les voir.
        14 => [3.2, 5.8],
        // Un miroir essuyé le reste un moment ; une page se déchire par étapes.
        WIPED => [7.5, 12.0],
        TEAR => [1.7, 3.6],
        54 => [1.6, 4.0],
        // Une fumée ou une explosion se regarde jusqu'au bout.
        SMOKE => [5.0, 8.0],
        BLAST => [5.5, 9.0],
        58 => [2.0, 5.0],
        61 | 63 => [2.4, 5.5],
        64 => [7.0, 11.0],
        // Entre deux éclairs, le temps que l'œil perde l'image.
        65 => [2.0, 5.0],
        66 => [3.0, 6.0],
        MUSEUM => [3.6, 6.5],
        _ => [1.15, 4.0],
    }
}

const TABLE: usize = 28;
/// Effets d'une carte posée sur la table, dans l'ordre de `poses.wgsl`.
pub const POSES: [&str; 13] = [
    "brûlée",
    "cœurs",
    "poison",
    "électrique",
    "notes de musique",
    "bulles d'alcool",
    "lumière divine",
    "enfer",
    "ténèbres",
    "plante",
    "glace",
    "pixels",
    "galaxie",
];
const WIPED: usize = 41;
const PAGE: usize = 42;
const TEAR: usize = 43;
const CIRCLE: usize = 53;
const SMOKE: usize = 55;
const BLAST: usize = 56;
const LAMP: usize = 62;
const MUSEUM: usize = 67;

/// Durée d'un changement d'image pour les effets qui le mettent eux-mêmes en scène : leur décor
/// continue, seule l'image change.
fn relay(style: usize) -> Option<f32> {
    match style {
        36..=38 => Some(2.6),
        40 | 41 => Some(2.4),
        PAGE => Some(1.5),
        TEAR => Some(1.9),
        44 => Some(1.2),
        // Un tunnel, une vague ou un coup de brosse le temps de changer.
        45 | 46 => Some(1.1),
        48..=50 => Some(1.8),
        51 => Some(2.2),
        // La grande vague, puis l'image que le sable prend en séchant.
        52 => Some(5.0),
        // La salle prend la place de l'image d'avant, puis l'invocation commence.
        CIRCLE => Some(0.9),
        SMOKE => Some(2.6),
        BLAST => Some(2.4),
        // Dans le noir, l'image change sans qu'on la voie partir.
        59..=66 => Some(1.4),
        MUSEUM => Some(2.0),
        _ => None,
    }
}

/// Vignettes qu'un jeu montre en ce moment, une par bit : en remplacer une se verrait.
fn on_screen(play: Play, time: f64, travel: f64) -> u16 {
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
    }
}

/// Effets où l'image de l'écran est trop petite, ou absente, pour porter un mot : il se pose dessus.
const OVER: [u8; 12] = [4, 9, 16, 17, 18, 21, 23, 28, 33, 46, 48, MUSEUM as u8];

/// Vrai si un mot peut être posé dans la photo même, derrière son sujet.
pub(crate) fn carries(part: u8) -> bool {
    !OVER.contains(&part)
}

/// Jeu dont un effet reprend les notes.
pub(crate) fn play(style: usize) -> Option<Play> {
    [Play::Lanes, Play::Aim, Play::Glide].get(style.checked_sub(36)?).copied()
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
    /// Rang dans `files` de l'image montrée, et de celle qui se prépare.
    at: usize,
    ahead: usize,
    deal: Deal,
    memory: Memory,
    /// Effet automatique de l'image montrée, et celui de la suivante.
    auto: Option<usize>,
    plan: Option<usize>,
    /// Tirage des cartes de la table, et effet de la dernière posée.
    cards: Deal,
    pose: usize,
    /// La musique était arrêtée à la dernière image.
    held: bool,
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
    /// Où éclaire la lampe torche, de 0 à 1 dans chaque sens.
    lamp: Vec2,
}

const FADE: f32 = 1.3;

impl Slideshow {
    fn open(&mut self, dir: Option<PathBuf>, first: Option<PathBuf>, file: Option<PathBuf>) {
        let files = dir.as_deref().map(pictures::list).unwrap_or_default();
        let mut memory = std::mem::take(&mut self.memory);
        if !memory.is_from(file.as_ref()) {
            memory = Memory::open(file);
        }
        let start = first.as_deref().map_or(0, mark);
        // Au lancement, le diaporama reprend après la dernière image vue ; une autre image choisie pour
        // commencer passe devant.
        let seen = files.iter().position(|f| memory.first == start && mark(f) == memory.last);
        let next = seen
            .map(|i| i + 1)
            .or_else(|| first.as_ref().and_then(|f| files.iter().position(|x| x == f)))
            .unwrap_or(0);
        memory.first = start;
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
            memory,
            deal: std::mem::take(&mut self.deal),
            cards: std::mem::take(&mut self.cards),
            pose: self.pose,
            auto: self.auto,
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
            self.ahead = self.next % self.files.len();
            let path = self.files[self.ahead].clone();
            self.next = self.ahead + 1;
            let (tx, rx) = channel();
            std::thread::spawn(move || {
                let _ = tx.send(Photo::load(&path));
            });
            self.loading = Some(rx);
        }
    }

    /// Effet automatique d'une image : coché, à son avantage sur elle, jamais celui de son dernier
    /// passage, et autre que celui de l'écran.
    fn draw(&mut self, among: Among, image: usize, turn: usize, outlined: bool) -> usize {
        let list = candidates(among, outlined, self.files.len() >= 4, turn);
        let worn = self.files.get(image).map(|f| self.memory.of(mark(f))).unwrap_or_default();
        let mut avoid = worn;
        avoid.insert(avoid.len().min(1), self.last.unwrap_or(gpu::EFFECTS));
        self.deal.draw(&list, &avoid).unwrap_or(0)
    }
}

/// La lampe torche suit la souris quand elle bouge sur l'image ; sinon, elle cherche toute seule.
fn lamp(at: Vec2, f: &Frame<'_>) -> Vec2 {
    let t = f.time as f32 * 0.31;
    let alone = vec2(0.5 + 0.34 * (t * 1.13).sin(), 0.46 + 0.26 * (t * 1.71 + 0.8).sin());
    if at == Vec2::ZERO {
        return alone;
    }
    let (to, quick) = f.pointer.map_or((alone, 1.6), |p| (p, 9.0));
    at + (to - at) * (1.0 - (-f.dt * quick).exp())
}

/// Effet posé : celui de l'auditeur, ou le choix automatique.
fn posed(wanted: usize, auto: usize, outlined: bool) -> usize {
    match wanted.checked_sub(1).unwrap_or(auto) {
        // Sans sujet net, les effets de silhouette suivent tous les contours de l'image.
        1 | 2 if !outlined => 3,
        s => s.min(gpu::EFFECTS - 1),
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

    fn varies(&self) -> bool {
        true
    }

    fn usual(&self) -> Among {
        usual()
    }

    fn shader(&mut self, f: &Frame<'_>) -> Option<gpu::Shader> {
        let o = f.options;
        if self.dir != o.slideshow_dir || self.first != o.slideshow_first {
            self.open(o.slideshow_dir.clone(), o.slideshow_first.clone(), o.slideshow_memory.clone());
        }
        if !self.readable() {
            return None;
        }
        self.preload();
        self.held = f.held;
        self.age += f.dt;
        let secs = o.slideshow_secs.max(2.0);
        // Au rythme : seizième frappe, avec un minimum de deux secondes ; un drop suffit à lui seul.
        let enough = if f.sound.source == Pulse::Drop.index() { 1 } else { 16 };
        let beats = f.sound.beat_count.wrapping_sub(self.last_beats);
        let due = if f.held {
            false
        } else if o.slideshow_on_beat && f.playing {
            (beats >= enough && self.age > 2.0) || self.age > secs * 3.0
        } else {
            self.age > secs
        };
        // Un effet décoché laisse sa place aussitôt.
        let (wanted, among) = (if kept(f.look.variant) { f.look.variant } else { 0 }, f.look.among);
        let ticked = |s: Option<usize>| s.filter(|s| kept(s + 1) && (wanted != 0 || has(among, s + 1)));
        (self.auto, self.plan) = (ticked(self.auto), ticked(self.plan));
        // L'effet de l'image suivante se prépare pendant celle-ci : le changement n'attend rien.
        let coming = self.ready.as_ref().map(|p| p.field.length > 0.0).map(|outlined| {
            let plan = self.plan.unwrap_or_else(|| self.draw(among, self.ahead, self.count + 1, outlined));
            self.plan = Some(plan);
            posed(wanted, plan, outlined)
        });
        let prepared = self.shown.is_none() || coming.is_some_and(|s| gpu::is_ready(gpu::style_key(s)));
        self.waited += f.dt;
        if (due || self.shown.is_none())
            && (prepared || self.age > secs * 3.0 + 4.0)
            && let Some(p) = self.ready.take()
        {
            if let (Some(pile), Some(old)) = (&self.pile, &self.shown) {
                let busy = self.last.and_then(play).map_or(0, |p| on_screen(p, f.time, f.path.travel));
                let turn = |i: usize| (self.count + i) % PILE as usize;
                let free = (0..PILE as usize).map(turn).find(|i| busy >> i & 1 == 0);
                pile.renew(free.unwrap_or(turn(0)) as u32, old.clone());
            }
            self.previous = self.shown.replace(p);
            (self.at, self.auto) = (self.ahead, self.plan.take());
            self.worn = self.own;
            self.count += 1;
            self.age = 0.0;
            self.last_beats = f.sound.beat_count;
            // Un miroir qu'on vient d'essuyer le reste : l'image change derrière lui.
            if self.count == 1 {
                self.cue = Cue::from(self.deal.roll(4096));
            }
            if self.last != Some(WIPED) || self.cue.since() > 7.5 {
                self.cue.fresh();
            }
            self.own = 0.0;
        }
        let outlined = self.shown.as_ref()?.field.length > 0.0;
        let auto = self.auto.unwrap_or_else(|| self.draw(among, self.at, self.count, outlined));
        self.auto = Some(auto);
        let style = posed(wanted, auto, outlined);
        if (self.last != Some(style) || self.age == 0.0)
            && let Some(f) = self.files.get(self.at)
        {
            self.memory.note(mark(f), auto);
        }
        // Tant que l'effet reste le même, son décor continue : seule l'image change.
        if self.age == 0.0 {
            self.seamless = relay(style).is_some() && self.last == Some(style);
        }
        let own = relay(style).filter(|_| self.seamless || matches!(style, PAGE | TEAR | CIRCLE | BLAST));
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
        // Chaque carte posée tire son effet : jamais deux fois de suite le même.
        if cue[3] != self.own && style == TABLE {
            let all: Vec<usize> = (0..POSES.len()).collect();
            self.pose = self.cards.draw(&all, &[self.pose]).unwrap_or(0);
        }
        self.own = cue[3];
        let (notes, mut hand) = play(style).map(|p| self.notes.near(f, p)).unwrap_or_default();
        if style == LAMP {
            self.lamp = lamp(self.lamp, f);
            hand = self.lamp.into();
        }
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
            turn: self.count,
            cue,
            notes,
            hand,
            sky,
            share: (self.age / stay).min(4.0),
            worn: self.worn,
            pose: self.pose,
        };
        let shader = gpu::photo(scene, f, [colors[0], colors[1], f.palette.background]);
        if step >= 1.0 {
            self.previous = None;
        }
        Some(shader)
    }

    fn rest(&mut self) {
        // La prochaine image sera celle qui suit la dernière vue. En pause, la même revient, telle quelle.
        if self.shown.is_some() {
            self.next = self.at + usize::from(!self.held);
            self.plan = if self.held { self.auto } else { None };
        }
        self.memory.save();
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
            // Le panneau peut être étroit : le message passe à la ligne au lieu d'être coupé.
            let gray = Color32::from_gray(170);
            let width = (rect.width() - 24.0).max(40.0);
            let mut job = egui::text::LayoutJob::simple(text.into(), FontId::proportional(18.0), gray, width);
            job.halign = egui::Align::Center;
            let g = ui.painter().layout_job(job);
            ui.painter().galley(rect.center() - vec2(0.0, g.size().y / 2.0), g, gray);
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
        assert_eq!(seen, (0..STYLES.len()).filter(|i| kept(*i)).collect::<Vec<_>>());
        // Une place retirée n'est plus proposée nulle part, ni cochée.
        assert!(!usual_has_gone() && !kept(7) && !kept(40) && !kept(48) && kept(68));
        // Les deux derniers rayons réunissent les effets à vignettes, et eux seuls.
        for (i, (name, list)) in SHELVES.iter().enumerate() {
            assert!(list.iter().all(|v| (NEEDS[v - 1] & SMALL != 0) == (i + 2 >= SHELVES.len())), "{name}");
        }
        for list in [&WITH[..], &WITHOUT] {
            assert!(list.iter().all(|s| *s < gpu::EFFECTS && NEEDS[*s] & SMALL == 0), "{list:?}");
        }
    }

    fn usual_has_gone() -> bool {
        (1..STYLES.len()).any(|i| !kept(i) && has(usual(), i))
    }

    /// Un dossier d'images minuscules et de quoi le montrer.
    fn folder(count: u8) -> (tempfile::TempDir, crate::Options) {
        let d = tempfile::tempdir().unwrap();
        for i in 0..count {
            let img = image::RgbaImage::from_pixel(48, 32, image::Rgba([40 + i * 20, 90, 160, 255]));
            img.save(d.path().join(format!("{i}.png"))).unwrap();
        }
        let options = crate::Options {
            slideshow_dir: Some(d.path().into()),
            slideshow_secs: 3.0,
            slideshow_memory: Some(d.path().join("memoire.bin")),
            ..Default::default()
        };
        (d, options)
    }

    /// Joue jusqu'à ce que `count` images soient passées ; rend le rang de chacune et son effet.
    fn play(s: &mut Slideshow, o: &crate::Options, among: Among, count: usize) -> Vec<(usize, usize)> {
        let sound = m36_analyse::SoundFrame::default();
        let look = crate::Look { among, ..Default::default() };
        let (mut out, start) = (Vec::new(), std::time::Instant::now());
        while out.len() < count && start.elapsed().as_secs() < 40 {
            let f = Frame { dt: 1.0, ..crate::engine::bench::frame(1.0, &sound, o, look, 0) };
            let shown = s.count;
            s.shader(&f);
            if s.count != shown {
                out.push((s.at, s.last.unwrap()));
            } else if s.ready.is_none() {
                std::thread::sleep(std::time::Duration::from_micros(200));
            }
        }
        out
    }

    #[test]
    fn an_image_never_comes_back_with_the_same_effect() {
        let (_d, o) = folder(5);
        let mut last = [usize::MAX; 5];
        let mut kinds = std::collections::HashSet::new();
        let mut at = None;
        // Trois lancements de suite : la mémoire passe de l'un à l'autre.
        for run in 0..3 {
            let mut s = Slideshow::default();
            let seen = play(&mut s, &o, usual(), 25);
            assert_eq!(seen.len(), 25);
            // Le premier part de la première image ; les suivants reprennent après la dernière vue.
            assert_eq!(seen[0].0, at.map_or(0, |a: usize| (a + 1) % 5), "lancement {run}");
            at = seen.last().map(|s| s.0);
            for (image, style) in seen {
                assert_ne!(last[image], style, "image {image}, lancement {run}");
                assert!(has(usual(), style + 1));
                last[image] = style;
                kinds.insert(style);
            }
        }
        assert!(kinds.len() >= 25, "{} effets en 75 images", kinds.len());
    }

    #[test]
    fn only_ticked_effects_come_up() {
        let (_d, o) = folder(5);
        let mut s = Slideshow::default();
        // « Liquide », « Mur de blocs 3D » et « Collage », qui montre plusieurs images.
        let among = 1 << 25 | 1 << 9 | 1 << 28;
        let seen = play(&mut s, &o, among, 12);
        assert!(seen.iter().all(|s| [24, 8, 27].contains(&s.1)), "{seen:?}");
        // Un effet qui veut un sujet sert quand même s'il est seul coché.
        let seen = play(&mut s, &o, 1 << 26, 3);
        assert!(seen.iter().all(|s| s.1 == 25), "{seen:?}");
        // Un effet retiré que d'anciens réglages cochent encore ne revient pas.
        let seen = play(&mut s, &o, 1 << 7 | 1 << 40 | 1 << 48 | 1 << 25, 3);
        assert!(seen.iter().all(|s| s.1 == 24), "{seen:?}");
        // Dans un petit dossier, les effets à plusieurs images laissent la place.
        assert!(candidates(usual(), true, false, 2).iter().all(|s| NEEDS[*s] & SMALL == 0));
        assert!(candidates(usual(), true, true, 2).iter().all(|s| NEEDS[*s] & SMALL != 0));
        assert_eq!(candidates(0, true, true, 0).len(), gpu::EFFECTS - 3);
    }

    /// Les cartes ne suivent jamais la musique ; seul le cercle du tapis le fait.
    #[test]
    fn cards_never_follow_the_music() {
        let poses = include_str!("shaders/photo/poses.wgsl");
        let table = include_str!("shaders/photo/table.wgsl");
        for word in ["u.beat", "u.bass", "u.energy", "u.up", "band(", "wave(", "peak("] {
            assert!(!poses.contains(word), "{word} dans les effets de pose");
            assert_eq!(table.matches(word).count(), usize::from(word == "band("), "{word} dans la table");
        }
        // Autant d'effets écrits que de noms, tous tirés, jamais deux fois de suite le même.
        assert!(poses.contains(&format!("case {}:", POSES.len() - 2)) && !poses.contains("case 13"));
        let mut cards = Deal::with(9);
        let all: Vec<usize> = (0..POSES.len()).collect();
        let (mut last, mut seen) = (0, std::collections::HashSet::new());
        for _ in 0..60 {
            let pose = cards.draw(&all, &[last]).unwrap();
            assert_ne!(pose, last);
            last = pose;
            seen.insert(pose);
        }
        assert_eq!(seen.len(), POSES.len());
        // Le temps de voir l'effet avant la carte suivante.
        assert!(gap(TABLE, 1.0)[0] > 5.3 + 1.3 + 1.3);
    }

    /// Musique arrêtée : ni changement d'image, ni mouvement, même longtemps après.
    #[test]
    fn nothing_moves_while_the_music_is_held() {
        let (_d, o) = folder(5);
        let mut s = Slideshow::default();
        play(&mut s, &o, usual(), 3);
        let sound = m36_analyse::SoundFrame::default();
        let look = crate::Look { among: usual(), ..Default::default() };
        let still = Frame {
            dt: 0.0,
            held: true,
            playing: false,
            ..crate::engine::bench::frame(1.0, &sound, &o, look, 0)
        };
        let (image, style) = (s.at, s.last);
        // Les images déjà demandées finissent d'arriver ; ensuite, plus rien ne bouge.
        let settled = |s: &Slideshow| {
            s.ready.is_some() && s.pile.as_ref().is_none_or(|p| p.ready() == super::super::photo::PILE)
        };
        for _ in 0..4000 {
            s.shader(&still);
            if settled(&s) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let first = s.shader(&still).unwrap().uniforms;
        for _ in 0..4000 {
            let now = s.shader(&still).unwrap().uniforms;
            assert!(bytemuck::bytes_of(&now) == bytemuck::bytes_of(&first));
        }
        // La vue fermée puis rouverte en pause montre la même image, avec le même effet.
        s.rest();
        for _ in 0..4000 {
            s.shader(&still);
            if s.shown.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert_eq!((s.at, s.last), (image, style));
    }

    /// Chaque effet dit vrai sur les images dont il a besoin.
    #[test]
    fn needs_match_the_shaders() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("shaders/photo");
        let source = include_str!("gpu.rs");
        for (style, needs) in NEEDS.iter().enumerate() {
            let line = source.split(&format!("        {style} => wgsl!(\"photo/")).nth(1);
            let name = line.map_or("simple.wgsl", |l| l.split('"').next().unwrap());
            let text = std::fs::read_to_string(dir.join(name)).unwrap();
            let uses = |words: &[&str]| words.iter().any(|w| text.contains(w));
            assert_eq!(needs & AFTER != 0, uses(&["coming(", "(after,", "next_sheet("]), "{name}");
            assert_eq!(needs & SMALL != 0, uses(&["tile("]), "{name}");
        }
    }
}
