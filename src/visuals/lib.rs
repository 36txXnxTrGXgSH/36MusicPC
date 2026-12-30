//! Visualiseurs : chaque mode est un `Visualizer` inscrit dans `registry()`.

mod ambience;
mod avatar;
mod cards;
mod climate;
mod cue;
pub mod engine;
pub mod film;
pub mod glisse;
pub mod gpu;
mod letters;
mod lyrics;
pub mod photo;
pub mod pictures;
mod platform;
pub mod slideshow;
pub mod subject;
pub mod vinyl;
mod vu;
mod world;

use egui::{Color32, Rect, TextureId, Ui};
use engine::pace::Tier;
use m36_analyse::{Moment, SoundFrame, TrackMap};
use m36_core::avatar::AvatarState;
use m36_core::library::artist::ArtistInfo;
use m36_core::library::lyrics::Lyrics;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub background: Color32,
    pub surface: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub accent: Color32,
    pub secondary: Color32,
}

/// Pochette prête à dessiner, avec sa taille d'origine et sa couleur dominante.
#[derive(Debug, Clone, Copy)]
pub struct Cover {
    pub texture: TextureId,
    pub size: egui::Vec2,
    pub dominant: Color32,
}

#[derive(Debug, Clone, Default)]
pub struct Options {
    pub slideshow_dir: Option<PathBuf>,
    pub slideshow_secs: f32,
    pub slideshow_on_beat: bool,
    /// Image par laquelle commencer.
    pub slideshow_first: Option<PathBuf>,
    pub slideshow_title: bool,
    /// Indices dans `slideshow::PARTICLES` et `TRANSITIONS` ; `None` varie à chaque image.
    pub particles: Option<usize>,
    pub transition: Option<usize>,
}

/// Apparence choisie pour un visualiseur ; ses couleurs sont déjà dans la palette.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub variant: usize,
    pub intensity: f32,
    /// Couleurs prises dans l'image montrée plutôt que dans la palette.
    pub from_image: bool,
}

/// Le disque du vinyle sous la main.
#[derive(Debug, Clone, Copy, Default)]
pub struct Hand {
    /// Faux tant que le son ne suit pas le disque : il tourne alors tout seul.
    pub ready: bool,
    pub held: bool,
    /// Tours faits par le disque, et vitesse : 1 pour la lecture normale, négative en arrière.
    pub turn: f32,
    pub speed: f32,
    /// Écart cumulé avec la vitesse normale, en tours.
    pub slip: f32,
    /// Ouverture du fader, de 0 à 1.
    pub fader: f32,
    /// Ambiance du scratch, de 0 à 1 ; elle retombe quand le disque est relâché.
    pub heat: f32,
    /// Secondes depuis le dernier changement de sens.
    pub flip: f32,
    /// Doigt posé sur le disque, en rayons depuis le centre.
    pub at: Option<egui::Vec2>,
}

/// Tout ce qu'un visualiseur peut montrer à cet instant.
#[derive(Clone, Copy)]
pub struct Frame<'a> {
    pub sound: &'a SoundFrame,
    pub dt: f32,
    pub time: f64,
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    pub title: &'a str,
    pub artist: &'a str,
    pub album: &'a str,
    pub genre: &'a str,
    pub year: Option<i32>,
    pub quality: &'a str,
    pub cover: Option<Cover>,
    pub lyrics: Option<&'a Lyrics>,
    pub artist_info: Option<&'a ArtistInfo>,
    pub stream: Option<&'a str>,
    pub avatar: AvatarState,
    pub palette: Palette,
    pub options: &'a Options,
    pub look: Look,
    /// Carte du morceau, dès qu'elle est prête, et où l'on en est dessus.
    pub map: Option<&'a TrackMap>,
    pub moment: Moment,
    pub tier: &'a Tier,
    /// Vrai si rien n'est dessiné dessous : le visualiseur peint alors son fond.
    pub backdrop: bool,
    pub path: Path,
    pub hand: Hand,
}

/// Chemin d'une couche dans un monde 3D : il avance plus vite sur une musique vive.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Path {
    /// Distingue deux couches qui montrent le même monde.
    pub id: u64,
    pub travel: f64,
}

impl Frame<'_> {
    /// Tirage fixe pour un morceau, de 0 à 1 : tiré du son si la carte est prête, sinon du titre.
    pub fn seed(&self) -> f32 {
        let s = self.map.map_or_else(
            || self.title.bytes().fold(7u64, |h, b| h.wrapping_mul(131).wrapping_add(u64::from(b))),
            |m| m.seed,
        );
        (s.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 44) as f32 / (1u64 << 20) as f32
    }
}

/// Rayon où se range une animation ou une scène dans les menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Family {
    Classic,
    Flat,
    Deep,
    Eras,
    Pixels,
    Words,
    /// Scènes de l'utilisateur, et celles d'avant les familles.
    #[default]
    Own,
}

impl Family {
    pub const ALL: [Self; 7] =
        [Self::Classic, Self::Flat, Self::Deep, Self::Eras, Self::Pixels, Self::Words, Self::Own];

    pub fn name(self) -> &'static str {
        match self {
            Self::Classic => "Classiques",
            Self::Flat => "Animations 2D",
            Self::Deep => "Animations 3D",
            Self::Eras => "Époques",
            Self::Pixels => "Jeu vidéo",
            Self::Words => "Images et textes",
            Self::Own => "Mes scènes",
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            Self::Classic => "Pochette, spectre, ondes, aiguilles et platine",
            Self::Flat => "Matières et lumières qui suivent la musique",
            Self::Deep => "Mondes et objets en relief ; elles demandent plus à la carte graphique",
            Self::Eras => "Les années 70, 80, 2000 et les vieux écrans",
            Self::Pixels => "Un héros qui court au rythme du morceau",
            Self::Words => "Vos images, les paroles et les fiches",
            Self::Own => "Vos copies et vos créations",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Info {
    pub family: Family,
    /// Identifiant enregistré dans la configuration.
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    /// Vrai si l'image bouge et doit être redessinée en continu.
    pub animated: bool,
    /// Dessiné par l'interface, au-dessus des couches calculées par la carte graphique.
    pub drawn: bool,
}

pub trait Visualizer: Send {
    fn info(&self) -> Info;
    /// Noms des variantes, la première par défaut.
    fn variants(&self) -> &'static [&'static str] {
        &[]
    }
    /// Part calculée par la carte graphique, s'il y en a une.
    fn shader(&mut self, _: &Frame<'_>) -> Option<gpu::Shader> {
        None
    }
    /// Plus à l'écran depuis un moment : le moment de rendre ce qui pèse.
    fn rest(&mut self) {}
    /// Part dessinée par l'interface : seule, ou au-dessus de la précédente.
    fn paint(&mut self, _: &mut Ui, _: Rect, _: &Frame<'_>) {}
}

/// Tous les modes, dans l'ordre du menu.
pub fn registry() -> Vec<Box<dyn Visualizer>> {
    use gpu::{Kind, ShaderVisual};
    // Rangées par famille : c'est aussi l'ordre de « Visualiseur suivant ».
    vec![
        Box::new(cards::CoverCard),
        Box::new(ShaderVisual::new(Kind::Spectrum)),
        Box::new(ShaderVisual::new(Kind::Waves)),
        Box::new(vu::VuMeters::default()),
        Box::new(vinyl::Vinyl::default()),
        Box::new(ambience::Ambience),
        Box::new(ShaderVisual::new(Kind::Particles)),
        Box::new(ShaderVisual::new(Kind::Milk)),
        Box::new(ShaderVisual::new(Kind::Fractal)),
        Box::new(ShaderVisual::new(Kind::Elements)),
        Box::new(ShaderVisual::new(Kind::Galaxy)),
        Box::new(ShaderVisual::new(Kind::Organic)),
        Box::new(ShaderVisual::new(Kind::Modern)),
        Box::new(ShaderVisual::new(Kind::Mist)),
        Box::new(ShaderVisual::new(Kind::Paint)),
        Box::new(ShaderVisual::new(Kind::Posters)),
        Box::new(ShaderVisual::new(Kind::Gazers)),
        Box::new(ShaderVisual::new(Kind::Train)),
        Box::new(ShaderVisual::new(Kind::Shore)),
        Box::new(ShaderVisual::new(Kind::Terrain)),
        Box::new(ShaderVisual::new(Kind::City)),
        Box::new(ShaderVisual::new(Kind::Tunnel)),
        Box::new(ShaderVisual::new(Kind::Sculpture)),
        Box::new(ShaderVisual::new(Kind::House)),
        Box::new(ShaderVisual::new(Kind::Orbit)),
        Box::new(ShaderVisual::new(Kind::Planets)),
        Box::new(ShaderVisual::new(Kind::Land)),
        Box::new(ShaderVisual::new(Kind::Swarm)),
        Box::new(ShaderVisual::new(Kind::Solid)),
        Box::new(ShaderVisual::new(Kind::Grid)),
        Box::new(ShaderVisual::new(Kind::Seventies)),
        Box::new(ShaderVisual::new(Kind::Eighties)),
        Box::new(ShaderVisual::new(Kind::Y2k)),
        Box::new(ShaderVisual::new(Kind::Tube)),
        Box::new(platform::Platform::default()),
        Box::new(ShaderVisual::new(Kind::Retro)),
        Box::new(slideshow::Slideshow::default()),
        Box::new(lyrics::LyricsView::default()),
        Box::new(cards::ArtistCard),
        Box::new(cards::RadioCard),
        Box::new(avatar::Face::default()),
    ]
}

/// Mélange deux couleurs ; `t` de 0 à 1.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// Plus grand rectangle de ces proportions contenu dans `rect`.
pub fn fit(rect: Rect, size: egui::Vec2) -> Rect {
    let k = (rect.width() / size.x.max(1.0)).min(rect.height() / size.y.max(1.0));
    Rect::from_center_size(rect.center(), size * k)
}

/// Portion de texture qui remplit une zone sans déformation.
pub fn cover_uv(zone: egui::Vec2, image: egui::Vec2) -> Rect {
    let (z, i) = (zone.x / zone.y.max(1.0), image.x / image.y.max(1.0));
    let size = if i > z { egui::vec2(z / i, 1.0) } else { egui::vec2(1.0, i / z) };
    Rect::from_center_size(egui::pos2(0.5, 0.5), size)
}

/// Temps lisible : 3:07 ou 1:02:45.
pub fn clock(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_are_unique_and_complete() {
        let ids: Vec<_> = registry().iter().map(|v| v.info().id).collect();
        let unique: std::collections::HashSet<_> = ids.iter().collect();
        assert_eq!(unique.len(), ids.len());
        assert!(ids.len() >= 10 && ids[0] == "pochette");
    }

    #[test]
    fn geometry_and_clock() {
        let r = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(200.0, 100.0));
        assert_eq!(fit(r, egui::vec2(50.0, 50.0)).width(), 100.0);
        assert_eq!(cover_uv(egui::vec2(200.0, 100.0), egui::vec2(10.0, 10.0)).height(), 0.5);
        assert_eq!((clock(187.9), clock(3765.0)), ("3:07".into(), "1:02:45".into()));
    }
}
