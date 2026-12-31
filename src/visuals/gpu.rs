//! Shaders des visualiseurs : leur source, leur construction et leurs données.
//! L'empilement et l'affichage sont dans `engine::compose`.

use super::climate::{Climate, Sky};
use super::cue::Cue;
use super::film::Still;
use super::photo::{PILE, Photo, Pile, TILE, half};
use super::text::{self, Lettering, Press, Use};
use super::world::{Pipes, Worlds};
use super::{Family, Frame, Info, Path, Visualizer, letters};
use bytemuck::{Pod, Zeroable};
use egui::Color32;
use egui_wgpu::wgpu;
use m36_analyse::hits::{BASS, DROP, HAT, KICK, SNARE, TUNE};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Délai avant de rendre la mémoire d'une animation qui n'est plus à l'écran.
const UNUSED: Duration = Duration::from_secs(12);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Spectrum,
    Waves,
    Particles,
    Milk,
    Ambience,
    Terrain,
    Tunnel,
    Sculpture,
    City,
    Fractal,
    Elements,
    Retro,
    Galaxy,
    Y2k,
    Eighties,
    Seventies,
    Modern,
    Organic,
    Land,
    Swarm,
    Solid,
    Grid,
    Mist,
    Paint,
    House,
    Tube,
    Posters,
    Orbit,
    Planets,
    Gazers,
    Train,
    Shore,
    Deck,
    /// Trucages du dessin animé, puis lumières qui révèlent une scène.
    Cel,
    Stage,
    /// Mots animés : l'effet et l'usage sont dans `Key::part`.
    Text,
    Photo,
}

/// Texte d'un shader. En développement, il est relu sur le disque et s'applique à chaud.
type Text = std::borrow::Cow<'static, str>;

#[cfg(debug_assertions)]
fn text(path: &str, built: &'static str) -> Text {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("shaders").join(path);
    std::fs::read_to_string(file).map_or(Text::Borrowed(built), Text::Owned)
}

#[cfg(not(debug_assertions))]
fn text(_: &str, built: &'static str) -> Text {
    Text::Borrowed(built)
}

macro_rules! wgsl {
    ($path:literal) => {
        text($path, include_str!(concat!("shaders/", $path)))
    };
}

/// Dernière modification des shaders, pour les reconstruire pendant qu'on les écrit.
#[cfg(debug_assertions)]
fn edited() -> Option<std::time::SystemTime> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("shaders");
    let dirs = [root.clone(), root.join("photo"), root.join("world"), root.join("text")];
    let files = dirs.iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten();
    files.filter_map(|f| f.metadata().ok()?.modified().ok()).max()
}

/// Faux si la carte graphique ne sait pas faire tourner les mondes 3D.
static WORLDS: AtomicBool = AtomicBool::new(true);

pub(crate) fn compose_text() -> Text {
    wgsl!("compose.wgsl")
}

pub(crate) fn show_text() -> Text {
    wgsl!("show.wgsl")
}

pub(crate) fn shrink_text() -> Text {
    wgsl!("shrink.wgsl")
}

/// Shader d'un effet de texte, dans l'ordre de `text::EFFECTS`.
fn lettering(effect: usize) -> Text {
    match effect {
        0 => wgsl!("text/gresille.wgsl"),
        1 => wgsl!("text/arc.wgsl"),
        2 => wgsl!("text/aurore.wgsl"),
        3 => wgsl!("text/anneaux.wgsl"),
        4 => wgsl!("text/flash.wgsl"),
        5 => wgsl!("text/double.wgsl"),
        6 => wgsl!("text/epines.wgsl"),
        7 => wgsl!("text/enseigne.wgsl"),
        8 => wgsl!("text/relief.wgsl"),
        9 => wgsl!("text/chrome.wgsl"),
        10 => wgsl!("text/ronde.wgsl"),
        11 => wgsl!("text/generique.wgsl"),
        12 => wgsl!("text/volets.wgsl"),
        13 => wgsl!("text/hologramme.wgsl"),
        14 => wgsl!("text/pixels.wgsl"),
        15 => wgsl!("text/combat.wgsl"),
        16 => wgsl!("text/blocs.wgsl"),
        17 => wgsl!("text/terminal.wgsl"),
        18 => wgsl!("text/decodage.wgsl"),
        19 => wgsl!("text/onomatopee.wgsl"),
        20 => wgsl!("text/graffiti.wgsl"),
        21 => wgsl!("text/affiche.wgsl"),
        22 => wgsl!("text/feu.wgsl"),
        23 => wgsl!("text/liquide.wgsl"),
        24 => wgsl!("text/eclats.wgsl"),
        25 => wgsl!("text/tranches.wgsl"),
        26 => wgsl!("text/glitch.wgsl"),
        _ => wgsl!("text/projecteurs.wgsl"),
    }
}

pub(crate) fn allow_worlds(on: bool) {
    WORLDS.store(on, Ordering::Relaxed);
}

impl Kind {
    pub fn is_world(self) -> bool {
        matches!(self, Self::Land | Self::Swarm | Self::Solid | Self::Grid)
    }

    /// Ce qui remplace un monde 3D, et sa variante, sur une carte graphique limitée.
    fn simpler(self, variant: usize) -> (Self, usize) {
        match self {
            Self::Land => [(Self::Terrain, 1), (Self::Terrain, 2), (Self::City, 1)][variant.min(2)],
            Self::Swarm => (Self::Particles, variant),
            Self::Solid => (Self::Sculpture, variant),
            Self::Grid => (Self::City, 0),
            _ => (self, variant),
        }
    }

    pub const ALL: [Self; 37] = [
        Self::Spectrum,
        Self::Waves,
        Self::Particles,
        Self::Milk,
        Self::Ambience,
        Self::Terrain,
        Self::Tunnel,
        Self::Sculpture,
        Self::City,
        Self::Fractal,
        Self::Elements,
        Self::Retro,
        Self::Galaxy,
        Self::Y2k,
        Self::Eighties,
        Self::Seventies,
        Self::Modern,
        Self::Organic,
        Self::Land,
        Self::Swarm,
        Self::Solid,
        Self::Grid,
        Self::Mist,
        Self::Paint,
        Self::House,
        Self::Tube,
        Self::Posters,
        Self::Orbit,
        Self::Planets,
        Self::Gazers,
        Self::Train,
        Self::Shore,
        Self::Deck,
        Self::Cel,
        Self::Stage,
        Self::Text,
        Self::Photo,
    ];

    /// Noms des variantes, dans l'ordre des `case` du shader.
    pub fn variants(self) -> &'static [&'static str] {
        match self {
            Self::Spectrum => &["Segments", "Miroir", "Cercle", "Collines", "Points lumineux"],
            Self::Waves => &["Rubans", "Oscilloscope", "Reliefs", "Anneaux"],
            Self::Particles => &["Étoiles", "Hyperespace", "Lucioles", "Tourbillon"],
            Self::Milk => &["Classique", "Spirale", "Kaléidoscope", "Fumée"],
            Self::Ambience => &["Nuages", "Aurore", "Lampe à lave", "Dunes"],
            Self::Terrain => &["Route des années 80", "Montagnes", "Océan"],
            Self::Tunnel => &["Anneaux", "Hexagones", "Trou de ver"],
            Self::Sculpture => &["Sphère vivante", "Cristal", "Ruban torsadé", "Métal liquide"],
            Self::City => &["Tours de spectre", "Ville la nuit"],
            Self::Fractal => &["Mandala", "Cathédrale", "Julia"],
            Self::Elements => &["Feu", "Éclairs", "Encre", "Boule de plasma"],
            Self::Retro => &["Pluie de code", "Téléviseur", "Radar"],
            Self::Galaxy => &["Galaxie", "Nébuleuse", "Trou noir"],
            Self::Y2k => &["Barres miroir", "Afficheur", "Bulles", "Halo tournant"],
            Self::Eighties => &["Soleil et grille", "Triangles de néon", "Arcade", "Lasers"],
            Self::Seventies => &["Cercles", "Rubans", "Spirale", "Papier peint"],
            Self::Modern => &["Dégradé", "Vent", "Trame de points", "Verre cannelé"],
            Self::Organic => &["Liquide", "Orgue", "Tournesol", "Cellules"],
            Self::Land => &["Montagnes", "Archipel", "Ville filaire"],
            Self::Swarm => &["Pluie", "Explosion", "Constellation", "Fluide"],
            Self::Solid => &["Sphère", "Vinyle", "Nœud"],
            Self::Grid => &["Plaine", "Vague", "Colisée"],
            Self::Mist => &["Buée", "Miroir essuyé", "Dessins au doigt"],
            Self::Paint => &["Gestes", "Éclaboussures", "Aquarelle", "Formes"],
            Self::House => &["Jour et nuit", "Nuit de fête", "Belle journée", "Orage"],
            Self::Tube => &["Salon", "Mur de postes", "Plein écran"],
            Self::Posters => &["Mur de rue", "Grand panneau", "Colonne"],
            Self::Orbit => &["Hublot", "Coupole", "Grande baie"],
            Self::Planets => &["Vue d'ensemble", "Voyage", "Alignement"],
            Self::Gazers => &["Colline", "Toit en ville", "Ponton"],
            Self::Train => &["À vapeur", "Rapide", "À la fenêtre"],
            Self::Shore => &["Grande plage", "Île", "Nuit lumineuse"],
            Self::Deck => &["Disque noir", "Disque coloré", "Disque illustré"],
            Self::Cel => &["Duel", "Fumée au ralenti", "Explosions", "Traînées"],
            Self::Stage => &["Fresque fluo", "Concert", "Grotte peinte", "Vitrail", "Aquarium"],
            Self::Text | Self::Photo => &[],
        }
    }

    fn source(self) -> Text {
        match self {
            Self::Spectrum => wgsl!("spectrum.wgsl"),
            Self::Waves => wgsl!("waves.wgsl"),
            Self::Particles => wgsl!("particles.wgsl"),
            Self::Milk => wgsl!("milk_show.wgsl"),
            Self::Ambience => wgsl!("ambience.wgsl"),
            Self::Terrain => wgsl!("terrain.wgsl"),
            Self::Tunnel => wgsl!("tunnel.wgsl"),
            Self::Sculpture => wgsl!("sculpture.wgsl"),
            Self::City => wgsl!("city.wgsl"),
            Self::Fractal => wgsl!("fractal.wgsl"),
            Self::Elements => wgsl!("elements.wgsl"),
            Self::Retro => wgsl!("retro.wgsl"),
            Self::Galaxy => wgsl!("galaxy.wgsl"),
            Self::Y2k => wgsl!("y2k.wgsl"),
            Self::Eighties => wgsl!("eighties.wgsl"),
            Self::Seventies => wgsl!("seventies.wgsl"),
            Self::Modern => wgsl!("modern.wgsl"),
            Self::Organic => wgsl!("organic.wgsl"),
            Self::Land => wgsl!("world/land.wgsl"),
            Self::Swarm => wgsl!("world/swarm.wgsl"),
            Self::Solid => wgsl!("world/solid.wgsl"),
            Self::Grid => wgsl!("world/grid.wgsl"),
            Self::Mist => wgsl!("mist.wgsl"),
            Self::Paint => wgsl!("paint.wgsl"),
            Self::House => wgsl!("house.wgsl"),
            Self::Tube => wgsl!("tube.wgsl"),
            Self::Posters => wgsl!("posters.wgsl"),
            Self::Orbit => wgsl!("orbit.wgsl"),
            Self::Planets => wgsl!("planets.wgsl"),
            Self::Gazers => wgsl!("gazers.wgsl"),
            Self::Train => wgsl!("train.wgsl"),
            Self::Shore => wgsl!("shore.wgsl"),
            Self::Deck => wgsl!("deck.wgsl"),
            Self::Cel => wgsl!("cel.wgsl"),
            Self::Stage => wgsl!("scenes_lumiere.wgsl"),
            Self::Text => wgsl!("text/base.wgsl"),
            Self::Photo => wgsl!("photo/base.wgsl"),
        }
    }
}

/// Images intermédiaires : dix bits par couleur, sans bandes visibles, au poids d'une image simple.
pub(crate) const CANVAS: wgpu::TextureFormat = wgpu::TextureFormat::Rgb10a2Unorm;
const FEEDBACK: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// Un effet du diaporama par shader : chacun se construit vite, à la première utilisation.
pub(crate) const EFFECTS: usize = 68;

fn effect(part: u8) -> Text {
    match usize::from(part) % EFFECTS {
        0 => wgsl!("photo/simple.wgsl"),
        1 => wgsl!("photo/silhouette.wgsl"),
        2 => wgsl!("photo/aura.wgsl"),
        3 => wgsl!("photo/neon.wgsl"),
        4 => wgsl!("photo/cercle.wgsl"),
        5 => wgsl!("photo/barres.wgsl"),
        7 => wgsl!("photo/glitch.wgsl"),
        8 => wgsl!("photo/blocs.wgsl"),
        9 => wgsl!("photo/kaleidoscope.wgsl"),
        10 => wgsl!("photo/cassette.wgsl"),
        11 => wgsl!("photo/eau.wgsl"),
        12 => wgsl!("photo/mosaique.wgsl"),
        13 => wgsl!("photo/eclatement.wgsl"),
        14 => wgsl!("photo/tranches.wgsl"),
        15 => wgsl!("photo/vitrail.wgsl"),
        16 => wgsl!("photo/fenetres.wgsl"),
        17 => wgsl!("photo/forme.wgsl"),
        18 => wgsl!("photo/carrousel.wgsl"),
        19 => wgsl!("photo/spectre.wgsl"),
        20 => wgsl!("photo/cadre.wgsl"),
        21 => wgsl!("photo/tunnel.wgsl"),
        22 => wgsl!("photo/mur.wgsl"),
        23 => wgsl!("photo/eventail.wgsl"),
        24 => wgsl!("photo/liquide.wgsl"),
        25 => wgsl!("photo/double.wgsl"),
        26 => wgsl!("photo/eclairs.wgsl"),
        27 => wgsl!("photo/collage.wgsl"),
        28 => wgsl!("photo/table.wgsl"),
        29 => wgsl!("photo/glitch_classique.wgsl"),
        30 => wgsl!("photo/cassette_classique.wgsl"),
        31 => wgsl!("photo/choc.wgsl"),
        32 => wgsl!("photo/grain_bd.wgsl"),
        33 => wgsl!("photo/page_bd.wgsl"),
        34 => wgsl!("photo/zoom.wgsl"),
        35 => wgsl!("photo/seisme.wgsl"),
        36 => wgsl!("photo/jeu_pistes.wgsl"),
        37 => wgsl!("photo/jeu_cibles.wgsl"),
        38 => wgsl!("photo/jeu_glisse.wgsl"),
        40 => wgsl!("photo/buee.wgsl"),
        41 => wgsl!("photo/essuie.wgsl"),
        42 => wgsl!("photo/page_tournee.wgsl"),
        43 => wgsl!("photo/page_dechiree.wgsl"),
        44 => wgsl!("photo/peinture.wgsl"),
        45 => wgsl!("photo/televiseur.wgsl"),
        46 => wgsl!("photo/mur_ecrans.wgsl"),
        48 => wgsl!("photo/planetes.wgsl"),
        49 => wgsl!("photo/plein_air.wgsl"),
        50 => wgsl!("photo/wagon.wgsl"),
        51 => wgsl!("photo/affiches.wgsl"),
        52 => wgsl!("photo/maree.wgsl"),
        53 => wgsl!("photo/incantation.wgsl"),
        54 => wgsl!("photo/impact.wgsl"),
        55 => wgsl!("photo/fumee.wgsl"),
        56 => wgsl!("photo/explosion.wgsl"),
        57 => wgsl!("photo/trainees.wgsl"),
        58 => wgsl!("photo/craie.wgsl"),
        59 => wgsl!("photo/projecteurs.wgsl"),
        60 => wgsl!("photo/trois_couleurs.wgsl"),
        61 => wgsl!("photo/lumiere_noire.wgsl"),
        62 => wgsl!("photo/lampe.wgsl"),
        63 => wgsl!("photo/persiennes.wgsl"),
        64 => wgsl!("photo/rideau.wgsl"),
        65 => wgsl!("photo/orage.wgsl"),
        66 => wgsl!("photo/grotte.wgsl"),
        67 => wgsl!("photo/musee.wgsl"),
        // Les places retirées n'arrivent jamais à l'écran.
        _ => wgsl!("photo/simple.wgsl"),
    }
}

/// Un shader à construire ; `part` distingue les effets du diaporama.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key {
    pub kind: Kind,
    pub part: u8,
}

impl Key {
    fn source(self) -> String {
        let own = self.kind.source();
        let with = |parts: &[Text]| with_common(&parts.join("\n"));
        match self.kind {
            Kind::Photo => {
                let mut parts = vec![wgsl!("tools.wgsl"), own];
                // Ce que partagent les jeux, puis les deux miroirs.
                match self.part {
                    36..=38 => parts.extend([wgsl!("sky.wgsl"), wgsl!("photo/decor.wgsl")]),
                    28 => parts.push(wgsl!("photo/poses.wgsl")),
                    40 | 41 => parts.extend([wgsl!("steam.wgsl"), wgsl!("photo/miroir.wgsl")]),
                    42 | 43 => parts.push(wgsl!("photo/papier.wgsl")),
                    45 | 46 => parts.extend([wgsl!("letters.wgsl"), wgsl!("set.wgsl")]),
                    48 => parts.push(wgsl!("earth.wgsl")),
                    49 => parts.extend([wgsl!("sky.wgsl"), wgsl!("people.wgsl")]),
                    50 => parts.extend([wgsl!("sky.wgsl"), wgsl!("rail.wgsl")]),
                    51 => parts.extend([wgsl!("letters.wgsl"), wgsl!("wall.wgsl")]),
                    52 => parts.extend([wgsl!("sky.wgsl"), wgsl!("coast.wgsl")]),
                    54..=58 => parts.push(wgsl!("trucages.wgsl")),
                    59..=67 => parts.push(wgsl!("lumieres.wgsl")),
                    _ => {}
                }
                parts.push(effect(self.part));
                with(&parts)
            }
            Kind::Text => {
                let own = lettering(Use::of(self.part).1);
                // Un effet peut remplacer la pose des lettres et le décor ; sinon, ceux de base.
                let given = |name: &str, usual: &'static str| {
                    Text::Borrowed(if own.contains(name) { "" } else { usual })
                };
                let pose =
                    given("fn pose(", "fn pose(i: i32) -> vec4f { return vec4f(0.0, 0.0, 0.0, 1.0); }");
                let set = given("fn decor(", "fn decor(uv: vec2f) -> vec3f { return room(uv); }");
                let floor = given("fn ground(", "fn ground() -> f32 { return 0.80; }");
                with(&[wgsl!("text/base.wgsl"), pose, set, floor, own])
            }
            Kind::Mist => with(&[wgsl!("tools.wgsl"), wgsl!("steam.wgsl"), own]),
            Kind::Paint => with(&[wgsl!("tools.wgsl"), own]),
            Kind::House => with(&[wgsl!("tools.wgsl"), wgsl!("sky.wgsl"), own]),
            Kind::Tube => with(&[wgsl!("tools.wgsl"), wgsl!("letters.wgsl"), wgsl!("set.wgsl"), own]),
            Kind::Posters => with(&[
                wgsl!("tools.wgsl"),
                wgsl!("sky.wgsl"),
                wgsl!("letters.wgsl"),
                wgsl!("wall.wgsl"),
                own,
            ]),
            Kind::Orbit | Kind::Planets => {
                with(&[wgsl!("tools.wgsl"), wgsl!("letters.wgsl"), wgsl!("earth.wgsl"), own])
            }
            Kind::Gazers => with(&[wgsl!("tools.wgsl"), wgsl!("sky.wgsl"), wgsl!("people.wgsl"), own]),
            Kind::Train => with(&[
                wgsl!("tools.wgsl"),
                wgsl!("sky.wgsl"),
                wgsl!("letters.wgsl"),
                wgsl!("rail.wgsl"),
                own,
            ]),
            Kind::Shore => with(&[wgsl!("tools.wgsl"), wgsl!("sky.wgsl"), wgsl!("coast.wgsl"), own]),
            Kind::Deck => with(&[wgsl!("tools.wgsl"), own]),
            Kind::Cel => with(&[wgsl!("tools.wgsl"), wgsl!("trucages.wgsl"), own]),
            Kind::Stage => with(&[wgsl!("tools.wgsl"), wgsl!("lumieres.wgsl"), own]),
            k if k.is_world() => with(&[wgsl!("world/base.wgsl"), own]),
            _ => with(&[own]),
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct Uniforms {
    pub size: [f32; 2],
    pub time: f32,
    pub beat: f32,
    pub energy: f32,
    pub bass: f32,
    pub left: f32,
    pub right: f32,
    pub accent: [f32; 4],
    pub second: [f32; 4],
    pub back: [f32; 4],
    pub look: [f32; 4],
    pub photo: [f32; 4],
    pub drift: [f32; 4],
    pub subject: [f32; 4],
    pub bands: [f32; 64],
    pub wave: [f32; 256],
    pub layer: [f32; 4],
    pub shape: [f32; 4],
    pub level1: [f32; 4],
    pub level2: [[f32; 4]; 2],
    pub onset: [f32; 4],
    pub notes: [[f32; 4]; 3],
    pub place: [f32; 4],
    pub track: [f32; 4],
    pub walk: [f32; 4],
    pub peaks: [f32; 64],
    pub go: [f32; 4],
    pub ground: [f32; 4],
    pub eye: [f32; 4],
    pub side: [f32; 4],
    pub up: [f32; 4],
    pub ahead: [f32; 4],
    pub view: [[f32; 4]; 4],
    pub before: [[f32; 4]; 4],
    pub sky: [f32; 4],
    pub land: [f32; 4],
}

/// Images d'un effet du diaporama.
pub struct Photos {
    pub now: Arc<Photo>,
    /// La précédente, pendant une transition ; sinon la même.
    pub before: Arc<Photo>,
    /// La suivante et les vignettes du dossier, pour les effets qui les montrent.
    pub after: Option<Arc<Photo>>,
    pub pile: Option<Arc<Pile>>,
    /// Nouvelle image d'une animation, pour chacune.
    pub stills: [Option<Arc<Still>>; 2],
    /// Le décor continue d'une image à l'autre : c'est la photo d'avant qu'il faut garder, pas l'écran.
    pub seamless: bool,
}

/// Ce qu'un visualiseur demande à la carte graphique.
pub struct Shader {
    pub(crate) key: Key,
    pub(crate) uniforms: Uniforms,
    pub(crate) photos: Option<Photos>,
    pub(crate) path: Path,
    /// Shader à construire dès maintenant : l'effet de la prochaine image.
    pub(crate) next: Option<Key>,
    /// Mot de l'animation « Texte », ou posé dans la photo du diaporama.
    pub(crate) words: Option<Box<Lettering>>,
    /// Rang de l'image du diaporama.
    pub(crate) turn: Option<usize>,
}

/// Une image du diaporama et ce qui l'entoure.
pub struct PhotoScene {
    pub photos: Photos,
    pub style: usize,
    pub age: f32,
    /// Avancement de la transition, de 0 à 1.
    pub step: f32,
    pub drift: egui::Vec2,
    pub particles: usize,
    pub transition: usize,
    pub seed: f32,
    pub center: egui::Vec2,
    /// Arrivée de l'image suivante, de 0 à 1.
    pub arrival: f32,
    /// Effet de l'image suivante, à préparer.
    pub next: Option<usize>,
    /// Combien d'images sont déjà passées.
    pub turn: usize,
    /// Événement en cours (`cue::Cue`), notes d'un jeu et place de la main.
    pub cue: [f32; 4],
    pub notes: [[f32; 4]; 8],
    pub hand: [f32; 2],
    pub sky: Sky,
    /// Part du temps d'affichage déjà passée, et événements qu'avait connus l'image d'avant.
    pub share: f32,
    pub worn: f32,
    /// Effet de la carte posée sur la table de jeu.
    pub pose: usize,
}

pub(crate) fn rgba(c: Color32) -> [f32; 4] {
    [c.r(), c.g(), c.b(), 255].map(|v| f32::from(v) / 255.0)
}

fn uniforms(f: &Frame<'_>, colors: [Color32; 3]) -> Uniforms {
    let s = f.sound;
    let step = s.wave.len() / 256;
    let gain = 0.35 / s.rms[0].max(s.rms[1]).max(0.12);
    let m = &f.moment;
    let four = |i: usize| std::array::from_fn(|k| s.chroma[i * 4 + k]);
    let l = s.level2;
    let [sky, land] = Sky::default().pack();
    Uniforms {
        size: [1.0; 2],
        // Repli toutes les heures : un f32 perdrait sinon sa précision.
        time: (f.time % 3600.0) as f32,
        beat: s.beat,
        energy: s.energy,
        bass: s.bass,
        left: s.rms[0],
        right: s.rms[1],
        accent: rgba(colors[0]),
        second: rgba(colors[1]),
        back: rgba(colors[2]),
        look: [f.look.variant as f32, f.look.intensity, 0.0, 1.0],
        photo: [1.0; 4],
        drift: [0.0; 4],
        subject: [0.0, 0.0, 0.0, (s.beat_count % 1024) as f32],
        bands: s.bands,
        wave: std::array::from_fn(|i| {
            let w = s.wave[i * step];
            ((w[0] + w[1]) * 0.5 * gain).clamp(-1.0, 1.0)
        }),
        layer: [0.0, 1.0, 0.0, 1.0],
        shape: [0.0, 0.0, f.tier.amount, s.since],
        level1: [s.level1[0], s.level1[1], s.level1[2], m.mood as u8 as f32],
        level2: [[l[0], l[1], l[2], l[3]], [l[4], l[5], l[6], s.flux]],
        onset: [s.onsets[0], s.onsets[1], s.onsets[2], s.centroid],
        notes: [four(0), four(1), four(2)],
        place: [m.beat_phase, m.bar_phase, m.progress, m.next_in.min(600.0)],
        track: [f.seed(), s.key as f32, m.level, s.noise],
        walk: [
            if f.duration > 0.0 { (f.position / f.duration).clamp(0.0, 1.0) as f32 } else { 0.0 },
            (m.bar % 4096) as f32,
            (m.section % 256) as f32,
            f32::from(f.map.is_some()),
        ],
        peaks: s.peaks,
        go: [(f.path.travel % 8192.0) as f32, f.dt, if s.bpm > 30.0 { s.bpm } else { 100.0 }, 0.0],
        side: [0.0, 0.0, 0.0, f32::from(f.tier.effects)],
        sky,
        land,
        // La caméra et le terrain sont placés au moment du dessin.
        ..Uniforms::zeroed()
    }
}

/// Demande un shader avec les couleurs données : vive, seconde, fond.
pub fn shader(kind: Kind, f: &Frame<'_>, colors: [Color32; 3]) -> Shader {
    let mut u = uniforms(f, colors);
    let mut kind = kind;
    if kind.is_world() && !WORLDS.load(Ordering::Relaxed) {
        let (other, variant) = kind.simpler(f.look.variant);
        (kind, u.look[0]) = (other, variant as f32);
    }
    Shader {
        key: Key { kind, part: 0 },
        uniforms: u,
        photos: None,
        path: f.path,
        next: None,
        words: None,
        turn: None,
    }
}

pub fn photo(s: PhotoScene, f: &Frame<'_>, colors: [Color32; 3]) -> Shader {
    let mut u = uniforms(f, colors);
    let field = &s.photos.now.field;
    u.look = [s.style as f32, f.look.intensity, s.age, s.step];
    u.photo = [s.photos.now.aspect(), s.photos.before.aspect(), field.length, s.seed];
    u.drift = [s.drift.x, s.drift.y, s.particles as f32, s.transition as f32];
    u.subject = [s.center.x, s.center.y, f32::from(field.length > 0.0), u.subject[3]];
    let p = &s.photos;
    let ready = p.pile.as_ref().map_or(0, |p| p.ready());
    let (after, arrival) = p.after.as_ref().map_or((u.photo[0], 0.0), |a| (a.aspect(), s.arrival));
    u.ground = [after, ready as f32, arrival, 0.0];
    // Champs des mondes 3D, libres ici.
    let h = f.sound.hits;
    (u.eye, u.up) = (s.cue, [h[KICK], h[SNARE], h[HAT], h[BASS]]);
    u.ahead = [h[TUNE], h[DROP], f.sound.surge, s.share];
    u.side = [s.hand[0], s.hand[1], s.worn, s.pose as f32];
    [u.sky, u.land] = s.sky.pack();
    if super::slideshow::play(s.style).is_some() {
        u.view.copy_from_slice(&s.notes[..4]);
        u.before.copy_from_slice(&s.notes[4..]);
    } else {
        [u.view, u.before] = letters::pack(f.title, f.artist, f.year);
    }
    Shader {
        key: style_key(s.style),
        uniforms: u,
        photos: Some(s.photos),
        path: Path::default(),
        next: s.next.map(style_key),
        words: None,
        turn: Some(s.turn),
    }
}

/// Shader d'un effet du diaporama.
pub(crate) fn style_key(style: usize) -> Key {
    Key { kind: Kind::Photo, part: style.min(EFFECTS - 1) as u8 }
}

impl Shader {
    /// Place de la photo réduite devant son mot : coin et taille, en parts de l'écran.
    pub(crate) fn card(&self) -> Option<[f32; 4]> {
        self.words.as_ref().and_then(|w| w.card)
    }
}

/// Un shader construit.
enum Built {
    Flat(wgpu::RenderPipeline),
    /// L'alchimie et sa déformation.
    Milk(wgpu::RenderPipeline, wgpu::RenderPipeline),
    World(Box<Pipes>),
}

static READY: Mutex<Option<HashSet<Key>>> = Mutex::new(None);

fn ready_set() -> MutexGuard<'static, Option<HashSet<Key>>> {
    READY.lock().unwrap_or_else(|e| e.into_inner())
}

/// Vrai si ce shader est construit : la scène peut apparaître.
pub(crate) fn is_ready(key: Key) -> bool {
    ready_set().as_ref().is_some_and(|s| s.contains(&key))
}

/// Les shaders viennent d'être rendus : ils se reconstruiront à la demande.
pub(crate) fn forget_ready() {
    *ready_set() = None;
}

/// Emplacements de données : un par couche, plus les passes communes.
pub(crate) const SLOTS: usize = 32;
/// Les derniers : le mot posé dans une photo, celui posé sur l'écran ; le tout dernier sert au fondu.
pub(crate) const PHOTO_SLOT: usize = SLOTS - 2;
pub(crate) const SCREEN_SLOT: usize = SLOTS - 3;

/// Shaders construits, photos et données, partagés par toutes les couches.
pub(crate) struct Bank {
    /// Construits à la première utilisation : le démarrage n'en attend aucun.
    pipelines: HashMap<Key, Built>,
    /// Dernier usage de chacun ; oublié trop longtemps, il rend sa mémoire.
    used: HashMap<Key, Instant>,
    building: Vec<(Key, Mutex<Receiver<Built>>)>,
    pub simple: wgpu::PipelineLayout,
    textured: wgpu::PipelineLayout,
    pictured: wgpu::PipelineLayout,
    photo_layout: wgpu::BindGroupLayout,
    pub uniform_layout: wgpu::BindGroupLayout,
    /// Photos présentes sur la carte graphique, la plus récente en dernier.
    photos: Vec<(u64, [wgpu::TextureView; 2])>,
    photo_group: Option<([u64; 7], wgpu::BindGroup)>,
    /// Vignettes sur la carte graphique, et leur pile. La première, minuscule, sert quand un effet
    /// n'en demande pas.
    blank: wgpu::TextureView,
    pile: Option<(u64, wgpu::TextureView)>,
    /// L'écran tel qu'il était avant un changement d'image : sa transition, son contenu.
    still: Option<([u64; 2], wgpu::TextureView)>,
    /// Image du diaporama dans la première image de travail, si elle y est seule.
    shown: Option<u64>,
    pub uniform: wgpu::Buffer,
    pub stride: u32,
    pub group: wgpu::BindGroup,
    texture_layout: wgpu::BindGroupLayout,
    pub sampler: wgpu::Sampler,
    feedback: Option<Feedback>,
    pub worlds: Worlds,
    pub press: Press,
    lettered: wgpu::PipelineLayout,
    /// Format de la fenêtre.
    screen: wgpu::TextureFormat,
    #[cfg(debug_assertions)]
    seen: (Instant, Option<std::time::SystemTime>),
}

struct Feedback {
    size: [u32; 2],
    views: [wgpu::TextureView; 2],
    groups: [wgpu::BindGroup; 2],
    /// Indice de l'image la plus récente.
    latest: usize,
}

pub(crate) fn picture(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

pub(crate) fn filtering(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

pub(crate) fn view_entry(binding: u32, v: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) }
}

pub(crate) fn layout(device: &wgpu::Device, groups: &[&wgpu::BindGroupLayout]) -> wgpu::PipelineLayout {
    let groups: Vec<_> = groups.iter().map(|g| Some(*g)).collect();
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("visuels"),
        bind_group_layouts: &groups,
        immediate_size: 0,
    })
}

/// `over` : le dessin se pose sur ce qui est là, sa couleur étant déjà multipliée par sa part opaque.
pub(crate) fn build(
    device: &wgpu::Device,
    source: &str,
    entry: &str,
    layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
    over: bool,
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("visuels"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("visuels"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: over.then_some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// Source complète d'un shader commun au moteur.
pub(crate) fn with_common(source: &str) -> String {
    format!("{}\n{source}", wgsl!("common.wgsl"))
}

pub(crate) fn texture(
    device: &wgpu::Device,
    label: &'static str,
    size: [u32; 2],
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: size[0].max(1), height: size[1].max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

/// Passe plein cadre vers `view`.
pub(crate) fn pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    clear: Option<wgpu::Color>,
    timing: Option<wgpu::RenderPassTimestampWrites<'_>>,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("visuels"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(clear.unwrap_or(wgpu::Color::BLACK)),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: timing,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

/// Partage la mesure entre deux passes : le début à la première, la fin à la seconde.
fn split<'a>(
    timing: Option<wgpu::RenderPassTimestampWrites<'a>>,
    two: bool,
) -> [Option<wgpu::RenderPassTimestampWrites<'a>>; 2] {
    let Some(t) = timing else { return [None, None] };
    if !two {
        return [None, Some(t)];
    }
    let (from, to) = (t.beginning_of_pass_write_index, t.end_of_pass_write_index);
    let part = |a, b| wgpu::RenderPassTimestampWrites {
        query_set: t.query_set,
        beginning_of_pass_write_index: a,
        end_of_pass_write_index: b,
    };
    [Some(part(from, None)), Some(part(None, to))]
}

/// Passe qui garde ce que contient `view`.
pub(crate) fn pass_over<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    timing: Option<wgpu::RenderPassTimestampWrites<'_>>,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("visuels.mots"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: timing,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

impl Bank {
    pub fn new(device: &wgpu::Device, screen: wgpu::TextureFormat) -> Self {
        let size = size_of::<Uniforms>() as u64;
        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("visuels.uniformes"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT | wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: std::num::NonZeroU64::new(size),
                },
                count: None,
            }],
        });
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("visuels.image"),
            entries: &[picture(0), filtering(1)],
        });
        let photo_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("visuels.photos"),
            entries: &[
                picture(0),
                picture(1),
                picture(2),
                filtering(3),
                picture(4),
                wgpu::BindGroupLayoutEntry {
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    ..picture(5)
                },
            ],
        });
        let align = u64::from(device.limits().min_uniform_buffer_offset_alignment);
        let stride = size.div_ceil(align) * align;
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("visuels.uniformes"),
            size: stride * SLOTS as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("visuels.uniformes"),
            layout: &uniform_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &uniform,
                    offset: 0,
                    size: std::num::NonZeroU64::new(size),
                }),
            }],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let press = Press::new(device, &sampler);
        Self {
            lettered: layout(device, &[&uniform_layout, &press.layout]),
            press,
            screen,
            worlds: Worlds::new(device, &uniform_layout, &sampler),
            #[cfg(debug_assertions)]
            seen: (Instant::now(), edited()),
            pipelines: HashMap::new(),
            used: HashMap::new(),
            building: Vec::new(),
            simple: layout(device, &[&uniform_layout]),
            textured: layout(device, &[&uniform_layout, &texture_layout]),
            pictured: layout(device, &[&uniform_layout, &photo_layout]),
            photo_layout,
            uniform_layout,
            photos: Vec::new(),
            photo_group: None,
            blank: shelf(device, 1, 1),
            pile: None,
            still: None,
            shown: None,
            uniform,
            stride: stride as u32,
            group,
            texture_layout,
            sampler,
            feedback: None,
        }
    }

    /// Reconstruit les shaders modifiés sur le disque. Un shader faux est signalé et laissé de côté.
    #[cfg(debug_assertions)]
    pub fn reload(&mut self) {
        if self.seen.0.elapsed().as_millis() < 700 {
            return;
        }
        let at = edited();
        let changed = at > self.seen.1;
        self.seen = (Instant::now(), at);
        if !changed {
            return;
        }
        let keys: Vec<Key> = self.pipelines.keys().copied().collect();
        for key in keys {
            match validate(&key.source()) {
                Ok(()) => {
                    self.pipelines.remove(&key);
                    ready_set().get_or_insert_default().remove(&key);
                }
                Err(e) => tracing::error!("{key:?}\n{e}"),
            }
        }
    }

    /// Rend ce qui n'a pas servi depuis `UNUSED`. Un shader oublié se reconstruit à part, comme la
    /// première fois.
    pub fn tidy(&mut self) {
        let now = Instant::now();
        let old: Vec<Key> = self.used.iter().filter(|u| now - *u.1 > UNUSED).map(|u| *u.0).collect();
        for key in old {
            self.used.remove(&key);
            if self.pipelines.remove(&key).is_some()
                && let Some(set) = ready_set().as_mut()
            {
                set.remove(&key);
            }
        }
        let shown = |kind| self.used.keys().any(|k| k.kind == kind);
        if !shown(Kind::Photo) {
            (self.photo_group, self.photos, self.pile, self.still) = (None, Vec::new(), None, None);
            self.press.keep(|_| false);
        }
        self.press.tidy();
        if !shown(Kind::Milk) {
            self.feedback = None;
        }
        self.worlds.tidy();
    }

    /// Vrai si le shader est prêt. Sinon, sa construction se fait à part : l'interface n'attend
    /// jamais. `done` est appelé quand il l'est.
    pub fn ready(&mut self, device: &wgpu::Device, key: Key, done: impl FnOnce() + Send + 'static) -> bool {
        self.used.insert(key, Instant::now());
        self.building.retain_mut(|(k, rx)| {
            match rx.get_mut().unwrap_or_else(|e| e.into_inner()).try_recv() {
                Ok(built) => {
                    self.pipelines.insert(*k, built);
                    ready_set().get_or_insert_default().insert(*k);
                    false
                }
                Err(e) => e == TryRecvError::Empty,
            }
        });
        if self.pipelines.contains_key(&key) {
            return true;
        }
        if self.building.iter().any(|(k, _)| *k == key) {
            return false;
        }
        let worlds = self.worlds.layouts.clone();
        let layout = match key.kind {
            Kind::Milk => &self.textured,
            Kind::Photo => &self.pictured,
            Kind::Text => &self.lettered,
            _ => &self.simple,
        };
        let (device, layout) = (device.clone(), layout.clone());
        let (tx, rx) = channel();
        let screen = self.screen;
        std::thread::spawn(move || {
            let at = Instant::now();
            let source = key.source();
            let built = if key.kind.is_world() {
                Built::World(Box::new(worlds.build(&device, key.kind, &source, CANVAS)))
            } else if key.kind == Kind::Text {
                let (entry, format, over) = Use::of(key.part).0.target(screen);
                Built::Flat(build(&device, &source, entry, &layout, format, over))
            } else {
                let shown = build(&device, &source, "fs", &layout, CANVAS, false);
                if key.kind == Kind::Milk {
                    let source = with_common(&wgsl!("milk.wgsl"));
                    Built::Milk(shown, build(&device, &source, "fs", &layout, FEEDBACK, false))
                } else {
                    Built::Flat(shown)
                }
            };
            tracing::info!("visuel {key:?} prêt en {} ms", at.elapsed().as_millis());
            let _ = tx.send(built);
            done();
        });
        self.building.push((key, Mutex::new(rx)));
        false
    }

    /// Envoie ce dont la couche a besoin, puis la dessine dans `view`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        s: &Shader,
        size: [f32; 2],
        slot: u32,
        view: &wgpu::TextureView,
        timing: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) {
        if let Some(p) = &s.photos {
            let words = s.words.as_deref().filter(|w| w.card.is_none());
            self.load_photos(device, queue, encoder, p, words);
        }
        let offset = slot * self.stride;
        if s.key.kind == Kind::Text {
            self.write(device, queue, encoder, s, size, slot, view, timing);
            return;
        }
        if s.key.kind == Kind::Milk {
            self.warp(device, encoder, size, offset);
        }
        let pipeline = match self.pipelines.get(&s.key) {
            Some(Built::Flat(p) | Built::Milk(p, _)) => p,
            Some(Built::World(pipes)) => {
                let (kind, group) = (s.key.kind, (&self.group, offset));
                self.worlds.draw(device, encoder, pipes, (kind, s), size, group, view, timing);
                return;
            }
            None => return,
        };
        let extra = match s.key.kind {
            Kind::Milk => self.feedback.as_ref().map(|f| &f.groups[f.latest]),
            Kind::Photo => self.photo_group.as_ref().map(|g| &g.1),
            _ => None,
        };
        // Une photo réduite se pose sur son décor et son mot, mesurés avec elle.
        let card = s.card();
        let [first, last] = split(timing, card.is_some());
        if let (Some(p), Some(l), Some(_)) = (&s.photos, &s.words, card)
            && let Some(Built::Flat(back)) = self.pipelines.get(&Use::Back.key(l.effect))
            && let Some((_, [image, field])) = self.photos.iter().find(|(id, _)| *id == p.now.id)
        {
            let table = l.placed(size[0] / size[1]).0;
            self.press.load(device, queue, l, &table, Some((p.now.id, Some(field), image)), text::ON_PHOTO);
            let mut pass = pass(encoder, view, None, first);
            pass.set_pipeline(back);
            pass.set_bind_group(0, &self.group, &[PHOTO_SLOT as u32 * self.stride]);
            self.press.draw(&mut pass, l.sheet.id, p.now.id, text::ON_PHOTO);
        } else {
            drop(first.map(|t| pass(encoder, view, None, Some(t))));
        }
        let mut pass =
            if card.is_some() { pass_over(encoder, view, last) } else { pass(encoder, view, None, last) };
        if let Some([x, y, w, h]) = card {
            let [x, w] = [x, w].map(|v| (v * size[0]).round());
            let [y, h] = [y, h].map(|v| (v * size[1]).round());
            pass.set_viewport(x, y, w.max(1.0), h.max(1.0), 0.0, 1.0);
        }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.group, &[offset]);
        if let Some(g) = extra {
            pass.set_bind_group(1, g, &[]);
        }
        pass.draw(0..3, 0..1);
    }

    /// Une couche de texte, avec son décor.
    #[allow(clippy::too_many_arguments)]
    fn write(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        s: &Shader,
        size: [f32; 2],
        slot: u32,
        view: &wgpu::TextureView,
        timing: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) {
        let place = slot as usize % text::ON_PHOTO;
        if let Some(l) = &s.words {
            self.press.load(device, queue, l, &l.placed(size[0] / size[1]).0, None, place);
        }
        let mut pass = pass(encoder, view, None, timing);
        if let (Some(Built::Flat(p)), Some(l)) = (self.pipelines.get(&s.key), &s.words) {
            pass.set_pipeline(p);
            pass.set_bind_group(0, &self.group, &[slot * self.stride]);
            self.press.draw(&mut pass, l.sheet.id, 0, place);
        }
    }

    /// Prépare un mot à poser sur l'écran : données, lettres, et l'image dessous s'il en prend les
    /// couleurs contraires. Vrai s'il peut être dessiné.
    pub fn load_caption(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        l: &Lettering,
        u: &Uniforms,
        table: &text::Table,
        under: Option<text::Under<'_>>,
    ) -> bool {
        let at = u64::from(self.stride) * SCREEN_SLOT as u64;
        queue.write_buffer(&self.uniform, at, bytemuck::bytes_of(u));
        self.press.load(device, queue, l, table, under, text::ON_SCREEN);
        self.pipelines.contains_key(&Use::Over.key(l.effect))
    }

    /// Pose ce mot dans la passe en cours.
    pub fn draw_caption(&self, pass: &mut wgpu::RenderPass<'_>, effect: usize, [sheet, under]: [u64; 2]) {
        if let Some(Built::Flat(p)) = self.pipelines.get(&Use::Over.key(effect)) {
            pass.set_pipeline(p);
            pass.set_bind_group(0, &self.group, &[SCREEN_SLOT as u32 * self.stride]);
            self.press.draw(pass, sheet, under, text::ON_SCREEN);
        }
    }

    fn warp(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, s: [f32; 2], offset: u32) {
        // Résolution réduite : la déformation reste douce et le coût modéré.
        let k = (1280.0 / s[0].max(s[1])).min(1.0);
        let size = [(s[0] * k).max(8.0) as u32, (s[1] * k).max(8.0) as u32];
        self.feedback(device, size);
        let key = Key { kind: Kind::Milk, part: 0 };
        if let (Some(f), Some(Built::Milk(_, warp))) = (&mut self.feedback, self.pipelines.get(&key)) {
            let mut pass = pass(encoder, &f.views[1 - f.latest], None, None);
            pass.set_pipeline(warp);
            pass.set_bind_group(0, &self.group, &[offset]);
            pass.set_bind_group(1, &f.groups[f.latest], &[]);
            pass.draw(0..3, 0..1);
            drop(pass);
            f.latest = 1 - f.latest;
        }
    }

    /// Envoie les photos encore absentes de la carte graphique, y pose le mot et prépare leur groupe.
    fn load_photos(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        p: &Photos,
        words: Option<&Lettering>,
    ) {
        let after = p.after.as_ref().unwrap_or(&p.now);
        // L'écran d'avant remplace la photo d'avant : celle-ci peut partir.
        let held = self.still.as_ref().is_some_and(|s| s.0 == [p.now.id, p.before.id]);
        let before = if held { &p.now } else { &p.before };
        if let Some(pile) = &p.pile {
            self.load_pile(device, queue, pile);
        }
        for p in [before, &p.now, after] {
            if !self.photos.iter().any(|(id, _)| *id == p.id) {
                let f = &p.field;
                let field: Vec<u16> = f.data.iter().flatten().map(|v| half(*v)).collect();
                let levels: Vec<_> =
                    p.levels.iter().map(|l| (l.width(), l.height(), l.as_raw().as_slice())).collect();
                let image = upload(device, queue, wgpu::TextureFormat::Rgba8Unorm, &levels);
                let field =
                    upload(device, queue, FEEDBACK, &[(f.size[0], f.size[1], bytemuck::cast_slice(&field))]);
                self.photos.push((p.id, [image, field]));
            }
        }
        self.photos.retain(|(id, _)| [before.id, p.now.id, after.id].contains(id));
        if p.pile.is_none() {
            self.pile = None;
        }
        for (p, still) in [&p.now, &p.before].into_iter().zip(&p.stills) {
            if let Some(s) = still
                && let Some((_, v)) = self.photos.iter().find(|(id, _)| *id == p.id)
            {
                let levels = s.levels.iter().map(|l| (l.width(), l.height(), l.as_raw().as_slice()));
                fill(queue, v[0].texture(), 0, levels);
            }
        }
        // Un mot parti rend la photo à elle-même ; celle d'avant garde le sien le temps du fondu.
        let (now, last) = (p.now.id, before.id);
        self.press.keep(|id| (id == now && words.is_some()) || (id == last && last != now));
        if let Some(l) = words
            && let Some(Built::Flat(pipe)) = self.pipelines.get(&Use::Photo.key(l.effect))
            && let Some((_, [image, field])) = self.photos.iter().find(|(id, _)| *id == now)
        {
            let (table, area) = l.placed(p.now.aspect());
            self.press.load(device, queue, l, &table, Some((now, Some(field), image)), text::ON_PHOTO);
            let common = (&self.group, PHOTO_SLOT as u32 * self.stride);
            let moved = p.stills[0].is_some();
            self.press.ink(device, encoder, pipe, common, (now, image.texture()), moved, area, l.sheet.id);
        }
        let pile = p.pile.as_ref().map_or(0, |p| p.id);
        let inked = |id| u64::from(self.press.inked(id).is_some());
        let key = [now, last, after.id, pile, u64::from(held) * p.before.id, inked(now), inked(last)];
        if self.photo_group.as_ref().is_none_or(|(k, _)| *k != key) {
            let find = |id| self.photos.iter().find(|(i, _)| *i == id).map(|p| &p.1);
            let (Some(a), Some(b), Some(c)) = (find(now), find(last), find(after.id)) else {
                return;
            };
            let with_word = |id, plain| self.press.inked(id).unwrap_or(plain);
            let before = self.still.as_ref().filter(|_| held).map_or(with_word(last, &b[0]), |s| &s.1);
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("visuels.photos"),
                layout: &self.photo_layout,
                entries: &[
                    view_entry(0, with_word(now, &a[0])),
                    view_entry(1, before),
                    view_entry(2, &a[1]),
                    view_entry(4, &c[0]),
                    view_entry(5, self.pile.as_ref().map_or(&self.blank, |p| &p.1)),
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
            self.photo_group = Some((key, group));
        }
    }

    /// Envoie les vignettes qui viennent d'être lues.
    fn load_pile(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pile: &Pile) {
        let new = self.pile.as_ref().is_none_or(|p| p.0 != pile.id);
        let fresh = pile.take();
        if new {
            // Des vignettes déjà envoyées puis rendues ne reviendront pas.
            if fresh.len() < pile.ready() as usize {
                pile.lose();
            }
            self.pile = Some((pile.id, shelf(device, TILE, PILE)));
        }
        let Some((_, view)) = &self.pile else { return };
        for (place, levels) in fresh {
            let levels = levels.iter().map(|l| (l.width(), l.height(), l.as_raw().as_slice()));
            fill(queue, view.texture(), place, levels);
        }
    }

    /// Garde l'écran tel qu'il était au moment où l'image change, pour en partir sans à-coup.
    /// `last` : la première image de travail, encore celle d'avant, si la scène est simple.
    pub fn hold(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        s: &Shader,
        last: Option<&wgpu::TextureView>,
    ) -> bool {
        let Some(p) = &s.photos else { return false };
        let pair = [p.now.id, p.before.id];
        if pair[0] == pair[1] || p.seamless {
            self.still = None;
        } else if self.still.as_ref().is_none_or(|x| x.0 != pair) {
            self.still = None;
            if let Some(v) = last.filter(|_| self.shown == Some(p.before.id)) {
                let from = v.texture();
                let to = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("visuels.avant"),
                    size: from.size(),
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: from.format(),
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                encoder.copy_texture_to_texture(from.as_image_copy(), to.as_image_copy(), from.size());
                self.still = Some((pair, to.create_view(&Default::default())));
            }
        }
        self.shown = last.map(|_| p.now.id);
        self.still.is_some()
    }

    /// La première image de travail ne contient plus le diaporama.
    pub fn moved(&mut self) {
        self.shown = None;
        self.press.moved();
    }

    fn feedback(&mut self, device: &wgpu::Device, size: [u32; 2]) {
        if self.feedback.as_ref().is_some_and(|f| f.size == size) {
            return;
        }
        let views = [0, 1].map(|_| texture(device, "visuels.retour", size, FEEDBACK));
        let groups = [0, 1].map(|i: usize| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("visuels.retour"),
                layout: &self.texture_layout,
                entries: &[
                    view_entry(0, &views[i]),
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            })
        });
        self.feedback = Some(Feedback { size, views, groups, latest: 0 });
    }
}

fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    levels: &[(u32, u32, &[u8])],
) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("visuels.photo"),
        size: wgpu::Extent3d { width: levels[0].0, height: levels[0].1, depth_or_array_layers: 1 },
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    fill(queue, &texture, 0, levels.iter().copied());
    texture.create_view(&Default::default())
}

/// Texture pour `count` vignettes carrées et leurs réductions.
fn shelf(device: &wgpu::Device, side: u32, count: u32) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("visuels.vignettes"),
            size: wgpu::Extent3d { width: side, height: side, depth_or_array_layers: count },
            mip_level_count: side.ilog2() + 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        })
}

/// Écrit chaque niveau d'une texture, du plus grand au plus petit.
fn fill<'a>(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    layer: u32,
    levels: impl Iterator<Item = (u32, u32, &'a [u8])>,
) {
    for (i, (w, h, data)) in levels.enumerate() {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: i as u32,
                origin: wgpu::Origin3d { x: 0, y: 0, z: layer },
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(data.len() as u32 / h),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }
}

#[cfg(any(debug_assertions, test))]
pub(crate) fn validate(text: &str) -> Result<(), String> {
    let module = wgpu::naga::front::wgsl::parse_str(text).map_err(|e| e.emit_to_string(text))?;
    wgpu::naga::valid::Validator::new(Default::default(), Default::default())
        .validate(&module)
        .map(|_| ())
        .map_err(|e| e.emit_to_string(text))
}

pub struct ShaderVisual {
    kind: Kind,
    cue: Cue,
    climate: Climate,
}

impl ShaderVisual {
    pub fn new(kind: Kind) -> Self {
        Self { kind, cue: Cue::default(), climate: Climate::default() }
    }
}

impl Visualizer for ShaderVisual {
    fn info(&self) -> Info {
        let (id, name, description) = match self.kind {
            Kind::Spectrum => ("spectre", "Spectre", "Barres de fréquences et leur reflet"),
            Kind::Waves => ("ondes", "Ondes", "Lignes lumineuses portées par le signal"),
            Kind::Particles => ("particules", "Particules", "Champ d'étoiles et anneau spectral"),
            Kind::Milk => ("alchimie", "Alchimie", "Images qui se transforment sans fin"),
            Kind::Ambience => ("ambiance", "Ambiance", "Fond coloré"),
            Kind::Terrain => ("paysage", "Paysage 3D", "Survol d'un relief soulevé par le son"),
            Kind::Tunnel => ("tunnel", "Tunnel 3D", "Plongée sans fin au rythme des temps forts"),
            Kind::Sculpture => ("sculpture", "Sculpture 3D", "Un objet vivant que la musique déforme"),
            Kind::City => ("ville", "Ville 3D", "Des immeubles hauts comme les fréquences"),
            Kind::Fractal => ("fractales", "Fractales", "Géométrie infinie"),
            Kind::Elements => ("elements", "Éléments", "Feu, foudre, encre et plasma"),
            Kind::Retro => ("retro", "Rétro", "Écrans d'autrefois"),
            Kind::Galaxy => ("espace", "Espace", "Galaxie, nébuleuse et trou noir"),
            Kind::Y2k => ("annees-2000", "Années 2000", "Barres brillantes, afficheur et bulles d'eau"),
            Kind::Eighties => ("annees-80", "Années 80", "Soleil rayé, néons, arcade et lasers"),
            Kind::Seventies => ("annees-70", "Années 70", "Cercles, rubans et papier peint aux tons chauds"),
            Kind::Modern => ("moderne", "Moderne", "Dégradés vivants, vent et verre"),
            Kind::Organic => ("organique", "Organique", "Liquide, orgue, tournesol et cellules"),
            Kind::Land => ("monde", "Monde 3D", "Un relief qui se construit avec la musique"),
            Kind::Swarm => ("nuee", "Nuée 3D", "Des milliers de grains portés par le son"),
            Kind::Solid => ("objet", "Objet 3D", "Une matière déformée par le spectre"),
            Kind::Grid => ("grille", "Grille 3D", "Des milliers de blocs hauts comme les notes"),
            Kind::Mist => ("buee", "Buée", "Un miroir de douche embué, à deviner ou à essuyer"),
            Kind::Paint => ("peinture", "Peinture", "Une toile abstraite que la musique peint sans fin"),
            Kind::House => {
                ("maison", "Maison 3D", "Un immeuble vivant, du matin à la nuit, par tous les temps")
            }
            Kind::Tube => {
                ("televiseur", "Vieux téléviseur", "Un poste à tube qui grésille et change de chaîne")
            }
            Kind::Posters => {
                ("affiches", "Affiches", "Des affiches collées, décollées et recouvertes en musique")
            }
            Kind::Orbit => ("hublot", "Hublot 3D", "La Terre vue d'une station spatiale"),
            Kind::Planets => ("planetes", "Système solaire 3D", "Le Soleil et toutes ses planètes"),
            Kind::Gazers => {
                ("contemplation", "Sous le ciel", "Des amis regardent passer les jours et les nuits")
            }
            Kind::Train => ("train", "Train", "Un train qui traverse villes, campagnes et bords de mer"),
            Kind::Shore => ("plage", "Plage", "La mer et le sable vus du ciel, à toute heure"),
            Kind::Deck => ("vinyle", "Vinyle", "Le décor de la platine"),
            Kind::Cel => ("dessin", "Dessin animé", "Impacts, fumées et explosions dessinés image par image"),
            Kind::Stage => {
                ("lumieres", "Lumières de scène", "La lumière révèle une scène cachée dans le noir")
            }
            Kind::Text => ("mots", "Mots", "Texte"),
            Kind::Photo => ("photo", "Photo", "Diaporama"),
        };
        let family = match self.kind {
            Kind::Spectrum | Kind::Waves => Family::Classic,
            k if k.is_world() => Family::Deep,
            Kind::Terrain | Kind::City | Kind::Tunnel | Kind::Sculpture | Kind::House => Family::Deep,
            Kind::Orbit | Kind::Planets => Family::Deep,
            Kind::Seventies | Kind::Eighties | Kind::Y2k | Kind::Retro | Kind::Tube => Family::Eras,
            Kind::Text | Kind::Photo => Family::Words,
            _ => Family::Flat,
        };
        Info { family, id, name, description, animated: true, drawn: false }
    }

    fn variants(&self) -> &'static [&'static str] {
        self.kind.variants()
    }

    fn shader(&mut self, f: &Frame<'_>) -> Option<Shader> {
        let p = &f.palette;
        // Ces scènes ont besoin d'un fond sombre, même avec un thème clair.
        let back = super::mix(p.background, Color32::BLACK, if is_light(p.background) { 0.94 } else { 0.35 });
        let mut s = shader(self.kind, f, [p.accent, p.secondary, back]);
        if let Some(gap) = pause_between(self.kind) {
            let u = &mut s.uniforms;
            u.eye = self.cue.step(f, gap);
            let mut sky = self.climate.step(f);
            keep_hour(self.kind, &mut sky, f);
            [u.sky, u.land] = sky.pack();
            let h = f.sound.hits;
            u.up = [h[KICK], h[SNARE], h[HAT], h[BASS]];
            u.ahead = [h[TUNE], h[DROP], f.sound.surge, 0.0];
            [u.view, u.before] = letters::pack(f.title, f.artist, f.year);
        }
        Some(s)
    }
}

/// Secondes entre deux événements d'une animation mise en scène, au moins et au plus.
fn pause_between(kind: Kind) -> Option<[f32; 2]> {
    Some(match kind {
        // Un miroir reste essuyé un moment ; ailleurs, les événements se suivent de plus près.
        Kind::Mist => [8.0, 12.0],
        Kind::Paint | Kind::House | Kind::Orbit | Kind::Planets | Kind::Shore => [2.0, 5.0],
        Kind::Tube => [3.2, 8.0],
        Kind::Posters => [2.6, 5.5],
        // Le temps de s'asseoir, de s'allonger, de montrer une étoile.
        Kind::Gazers => [2.4, 5.0],
        Kind::Train => [3.0, 7.0],
        Kind::Cel => [2.2, 5.0],
        Kind::Stage => [2.4, 6.0],
        _ => return None,
    })
}

/// Animations mises en scène par le programme : les plus riches.
#[cfg(test)]
pub(crate) fn staged(kind: Kind) -> bool {
    kind == Kind::Deck || pause_between(kind).is_some()
}

/// Certaines variantes tiennent l'heure ou le temps qu'elles annoncent.
fn keep_hour(kind: Kind, sky: &mut Sky, f: &Frame<'_>) {
    let sway = (f.time * 0.021).sin() as f32;
    match (kind, f.look.variant) {
        (Kind::House, 1) => {
            sky.hour = (0.97 + 0.12 * sway).fract();
            (sky.cloud, sky.rain, sky.bolt.1) = (sky.cloud * 0.4, 0.0, 60.0);
        }
        (Kind::House, 2) => {
            sky.hour = 0.5 + 0.17 * sway;
            (sky.cloud, sky.rain, sky.bolt.1) = (0.18 + 0.2 * (0.5 - 0.5 * sway), 0.0, 60.0);
        }
        (Kind::House, 3) => {
            sky.hour = 0.80 + 0.05 * sway;
            (sky.cloud, sky.rain, sky.wet) = (1.0, 1.0, 1.0);
            if sky.bolt.1 > 30.0 {
                // Le ciel commun n'est pas à l'orage : la foudre suit les événements.
                let s = &f.sound;
                sky.bolt = (s.beat_count / 16, s.since + (s.beat_count % 16) as f32 * 60.0 / s.bpm.max(60.0));
            }
        }
        // La mer ne brille que la nuit.
        (Kind::Shore, 2) => {
            sky.hour = (0.99 + 0.07 * sway).fract();
            (sky.cloud, sky.rain, sky.wet) = (sky.cloud * 0.4, 0.0, 0.0);
        }
        // En essai, l'heure et le temps peuvent être imposés pour regarder chaque moment.
        #[cfg(test)]
        _ if std::env::var_os("M36_CIEL").is_some() => *sky = crate::engine::bench::weather(0.0),
        _ => {}
    }
}

pub fn is_light(c: Color32) -> bool {
    f32::from(c.r()) * 0.299 + f32::from(c.g()) * 0.587 + f32::from(c.b()) * 0.114 > 140.0
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Fait comme si ce shader était construit, pour les essais sans carte graphique.
    pub fn mark_ready(key: Key) {
        ready_set().get_or_insert_default().insert(key);
    }

    pub fn keys() -> impl Iterator<Item = Key> {
        Kind::ALL.into_iter().flat_map(|kind| {
            let n = if kind == Kind::Photo { EFFECTS as u8 } else { 1 };
            (0..n).map(move |part| Key { kind, part })
        })
    }

    /// La disposition mémoire doit suivre celle du WGSL (vec4 alignés sur 16 octets).
    #[test]
    fn uniform_layout_matches_the_shader() {
        assert_eq!(size_of::<Uniforms>(), 32 + 48 + 64 + 256 + 1024 + 12 * 16 + 256 + 16 * 16);
        assert_eq!(std::mem::offset_of!(Uniforms, accent), 32);
        assert_eq!(std::mem::offset_of!(Uniforms, bands), 144);
        assert_eq!(std::mem::offset_of!(Uniforms, layer), 1424);
        // Et l'ordre des champs est le même des deux côtés.
        let text = wgsl!("common.wgsl");
        let wgsl = text.split("struct Uniforms {").nth(1).unwrap().split("};").next().unwrap();
        let names: Vec<&str> = wgsl
            .lines()
            .filter(|l| !l.trim().starts_with("//"))
            .flat_map(|l| l.split(", "))
            .filter_map(|f| f.split_once(':').map(|x| x.0.trim()))
            .collect();
        assert_eq!(names[..8], ["size", "time", "beat", "energy", "bass", "left", "right", "accent"]);
        let end = "layer shape level1 level2 onset notes place track walk peaks go ground eye side up ahead view before sky land";
        assert_eq!(names[names.len() - 20..], end.split(' ').collect::<Vec<_>>());
    }

    /// Les mots ne suivent que les basses : ni battement, ni spectre, ni mélodie.
    #[test]
    fn words_follow_the_bass_alone() {
        let own = |path: &str| {
            let text = std::fs::read_to_string(path).unwrap();
            text.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n")
        };
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("shaders/text");
        let mut seen = 0;
        for file in std::fs::read_dir(root).unwrap().flatten() {
            let text = own(&file.path().to_string_lossy());
            for other in ["u.beat", "u.energy", "u.bands", "u.peaks", "u.wave", "u.onset", "u.level", "u.up"]
            {
                assert!(!text.contains(other), "{:?} suit {other}", file.file_name());
            }
            for other in ["band(", "peak(", "wave(", "loopband(", "note(", "sub("] {
                let used = text.match_indices(other).any(|(i, _)| {
                    !text[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_')
                });
                assert!(!used, "{:?} suit {other}", file.file_name());
            }
            seen += 1;
        }
        assert_eq!(seen, text::EFFECTS.len() + 1);
    }

    #[test]
    fn shaders_are_valid_wgsl() {
        let mut all: Vec<(String, String)> = keys().map(|k| (format!("{k:?}"), k.source())).collect();
        for (name, text) in
            [("milk", wgsl!("milk.wgsl")), ("compose", wgsl!("compose.wgsl")), ("show", wgsl!("show.wgsl"))]
        {
            all.push((name.into(), with_common(&text)));
        }
        all.push(("shrink".into(), shrink_text().into_owned()));
        all.extend(
            (0..text::EFFECTS.len())
                .map(|i| (format!("texte {}", text::EFFECTS[i].name), Use::Scene.key(i).source())),
        );
        let errors: Vec<String> = all
            .iter()
            .filter_map(|(name, text)| validate(text).err().map(|e| format!("{name}\n{e}")))
            .collect();
        assert!(errors.is_empty(), "{}", errors.join("\n"));
    }
}
