//! Réglages enregistrés dans `config.toml`. Tout champ absent reprend sa valeur par défaut.

use crate::audio::output::OutputConfig;
use crate::audio::stream::Tempo;
use crate::playback::queue::Repeat;
use crate::{CoreError, Result};
use m36_analyse::Pulse;
use m36_jeux::aim::Style;
use m36_jeux::glide::{Craft, Place, Rules};
use m36_jeux::tune::Mods;
use m36_jeux::{Game, Level};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub ui: UiConfig,
    pub audio: AudioConfig,
    pub voice: VoiceConfig,
    pub library: LibraryConfig,
    pub games: GamesConfig,
}

/// Réglages des jeux. Les scores sont dans la base, avec les titres.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GamesConfig {
    pub game: Game,
    pub level: Level,
    /// Son bref à chaque note touchée.
    pub sounds: bool,
    /// Éclats et secousses.
    pub effects: bool,
    /// Vitesse de défilement des notes.
    pub speed: f32,
    /// Retards du son et de l'image en millisecondes, par sortie audio.
    pub delays: BTreeMap<String, [f64; 2]>,
    /// « Cibles » : façon de jouer, modificateurs, et tête des glissés jugée comme un cercle.
    pub style: Style,
    pub mods: Mods,
    pub strict: bool,
    /// « Pistes » : une touche par piste, sans gratter ; et partie qui continue jauge vide.
    pub direct: bool,
    pub safe: bool,
    /// « Glisse » : le premier débordement termine la partie ; route toujours rapide.
    pub iron: bool,
    pub steep: bool,
    /// « Glisse » : règle, décor, véhicule et sa couleur ; sans couleur, celle du thème.
    pub rules: Rules,
    pub place: Place,
    pub craft: Craft,
    pub paint: Option<[u8; 3]>,
    /// Touches choisies par le joueur, pour chaque jeu de touches.
    pub keys: BTreeMap<String, Vec<GameKey>>,
}

/// Une touche, désignée par sa place sur le clavier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameKey {
    pub key: String,
    /// Ce qui est écrit dessus.
    pub shown: String,
}

impl Default for GamesConfig {
    fn default() -> Self {
        Self {
            game: Game::Lanes,
            level: Level::Normal,
            sounds: true,
            effects: true,
            speed: 1.0,
            delays: BTreeMap::new(),
            style: Style::Circles,
            mods: Mods::default(),
            strict: false,
            direct: false,
            safe: false,
            iron: false,
            steep: false,
            rules: Rules::Match,
            place: Place::Auto,
            craft: Craft::Arrow,
            paint: None,
            keys: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Classic,
    Touch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Density {
    Compact,
    #[default]
    Normal,
    Airy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VisualColors {
    #[default]
    Theme,
    /// Celles de la pochette, ou de l'image pour le diaporama.
    Image,
    Rainbow,
    /// Couleur tirée de la tonalité du morceau.
    Key,
    Custom,
    /// Pour un mot posé sur une photo : le contraire de l'image à cet endroit.
    Invert,
}

/// Finesse des animations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    /// S'adapte à ce que la carte graphique peut donner.
    #[default]
    Auto,
    High,
    Medium,
    Low,
}

/// Cadence des animations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fps {
    Thirty,
    #[default]
    Sixty,
    /// Celle de l'écran, même à 165 Hz.
    Screen,
}

/// Apparence d'un visualiseur.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VisualLook {
    pub variant: usize,
    /// La variante change toute seule, à chaque passage du morceau.
    pub auto: bool,
    /// Effets dont la case du choix automatique n'est pas dans son état d'origine, par leur rang.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub flipped: Vec<usize>,
    pub colors: VisualColors,
    /// Couleur vive, couleur seconde, fond.
    pub custom: [[u8; 3]; 3],
    pub speed: f32,
    pub intensity: f32,
    /// Symétrie, par son rang dans la liste ; zéro : aucune.
    pub mirror: usize,
    pub invert: bool,
}

impl Default for VisualLook {
    fn default() -> Self {
        Self {
            variant: 0,
            auto: false,
            flipped: Vec::new(),
            colors: VisualColors::Theme,
            custom: [[255, 45, 180], [40, 220, 255], [12, 6, 30]],
            speed: 1.0,
            intensity: 1.0,
            mirror: 0,
            invert: false,
        }
    }
}

impl VisualLook {
    /// Apparence d'origine d'un visualiseur.
    pub fn initial(id: &str) -> Self {
        // Chaque époque a ses couleurs ; les autres suivent la pochette ou le thème.
        let era = match id {
            "annees-2000" => Some([[150, 235, 60], [40, 140, 255], [8, 14, 30]]),
            "annees-80" => Some([[255, 60, 170], [40, 215, 255], [16, 6, 38]]),
            "annees-70" => Some([[244, 148, 40], [196, 62, 28], [66, 30, 18]]),
            "organique" => Some([[236, 190, 96], [70, 150, 110], [12, 24, 22]]),
            _ => None,
        };
        let colors = match (era, id) {
            (Some(_), _) => VisualColors::Custom,
            (_, "diaporama" | "ambiance" | "scene" | "moderne") => VisualColors::Image,
            // Les mondes 3D prennent la couleur de la tonalité jouée.
            (_, "monde" | "nuee" | "grille" | "objet") => VisualColors::Key,
            _ => VisualColors::Theme,
        };
        let usual = Self::default();
        Self { colors, custom: era.unwrap_or(usual.custom), ..usual }
    }
}

/// Hauteur des mots sur l'image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextPlace {
    /// Au milieu ; dans une photo, là où le sujet le cache en partie.
    #[default]
    Auto,
    Top,
    Middle,
    Bottom,
}

/// Mots animés par les basses. Leur effet et leurs couleurs sont dans l'apparence de « texte ».
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextConfig {
    /// Posés sur les autres animations.
    pub on: bool,
    /// Séparés par des virgules ou des retours à la ligne. Vide : le titre et l'artiste.
    pub words: String,
    /// Dans le désordre plutôt que l'un après l'autre.
    pub shuffle: bool,
    /// Un mot en permanence ; dans le diaporama, un par image. Sinon, de temps en temps.
    pub always: bool,
    /// Basses avant le mot suivant, hors du diaporama.
    pub every: u32,
    /// Derrière le sujet des photos.
    pub behind: bool,
    /// Derrière la photo elle-même, qui rétrécit pour le laisser dépasser.
    pub back: bool,
    pub size: f32,
    pub place: TextPlace,
    /// Rang dans la liste des polices ; vide : celle qui va à l'effet.
    pub font: Option<usize>,
    pub caps: bool,
}

impl Default for TextConfig {
    fn default() -> Self {
        Self {
            on: false,
            words: String::new(),
            shuffle: false,
            always: true,
            every: 8,
            behind: true,
            back: false,
            size: 1.0,
            place: TextPlace::Auto,
            font: None,
            caps: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    pub mode: Mode,
    /// Nom du thème, ou « auto » pour suivre Windows.
    pub theme: String,
    pub density: Density,
    pub scale: f32,
    pub now_playing: bool,
    pub visual: String,
    pub kiosk: bool,
    pub slideshow_dir: Option<PathBuf>,
    pub slideshow_secs: f32,
    pub slideshow_on_beat: bool,
    pub wheel_sensitivity: f32,
    /// L'ouverture des fichiers audio par 36MusicPC a déjà été proposée.
    pub asked_default: bool,
    /// Image par laquelle commence le diaporama.
    pub slideshow_first: Option<PathBuf>,
    pub slideshow_title: bool,
    pub particles: Option<usize>,
    pub transition: Option<usize>,
    /// Par identifiant de visualiseur ; absent : apparence d'origine.
    pub looks: BTreeMap<String, VisualLook>,
    pub quality: Quality,
    /// Part de la carte graphique accordée aux animations en qualité automatique, en pour cent.
    pub gpu_limit: f32,
    /// Ce que suivent les animations.
    pub pulse: Pulse,
    /// Style de musique, pour doser les réactions. Vide : celui du morceau.
    pub style: Option<m36_analyse::Style>,
    /// La voix n'agit pas sur les animations.
    pub skip_voice: bool,
    /// Montées, drops et pauses agissent sur toutes les animations.
    pub react: bool,
    pub text: TextConfig,
    /// Les animations s'arrêtent avec la musique.
    pub rest: bool,
    pub fps: Fps,
    /// Scène en couches montrée à la place du visualiseur simple.
    pub scene: Option<String>,
    /// La scène suit la musique.
    pub scene_auto: bool,
    /// Table visuelle ouverte sous l'image.
    pub layer_table: bool,
    /// Titre, artiste et temps posés sur l'image.
    pub view_info: bool,
    /// Les repères de boucle se posent sur les temps.
    pub loop_snap: bool,
    /// Le disque du vinyle se tient à la main.
    pub scratch: bool,
    /// Ce que fait le fader pendant un scratch.
    pub scratch_style: crate::audio::scratch::Style,
    /// Le titre prend la couleur de sa qualité.
    pub quality_colors: bool,
    /// Mini lecteur : son épingle et sa dernière place à l'écran.
    pub mini_pin: Pin,
    pub mini_place: Option<[f32; 2]>,
}

/// Épingle du mini lecteur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pin {
    /// Une fenêtre comme les autres.
    #[default]
    Free,
    /// Toujours au premier plan, mais déplaçable.
    Top,
    /// Au premier plan, et sa place ne bouge plus.
    Locked,
}

impl Pin {
    pub fn next(self) -> Self {
        match self {
            Self::Free => Self::Top,
            Self::Top => Self::Locked,
            Self::Locked => Self::Free,
        }
    }
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            mode: Mode::Classic,
            theme: "auto".into(),
            density: Density::Normal,
            scale: 1.0,
            now_playing: true,
            visual: "pochette".into(),
            kiosk: false,
            slideshow_dir: None,
            slideshow_secs: 8.0,
            slideshow_on_beat: false,
            wheel_sensitivity: 1.0,
            asked_default: false,
            slideshow_first: None,
            slideshow_title: true,
            particles: None,
            transition: None,
            looks: BTreeMap::new(),
            quality: Quality::Auto,
            gpu_limit: 5.0,
            pulse: Pulse::Auto,
            style: None,
            skip_voice: true,
            react: true,
            text: TextConfig::default(),
            rest: true,
            fps: Fps::Sixty,
            scene: None,
            scene_auto: false,
            layer_table: false,
            view_info: false,
            loop_snap: true,
            scratch: true,
            scratch_style: Default::default(),
            quality_colors: true,
            mini_pin: Pin::Free,
            mini_place: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Normalize {
    #[default]
    Off,
    Track,
    Album,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioConfig {
    pub volume: f32,
    pub mute: bool,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub crossfade: f64,
    pub normalize: Normalize,
    pub eq_on: bool,
    pub eq: [f32; 10],
    pub tempo: Tempo,
    pub output: OutputConfig,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            volume: 0.8,
            mute: false,
            shuffle: false,
            repeat: Repeat::Off,
            crossfade: 0.0,
            normalize: Normalize::Off,
            eq_on: false,
            eq: [0.0; 10],
            tempo: Tempo::default(),
            output: OutputConfig::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VoiceConfig {
    /// Écoute permanente du mot d'éveil ; sinon le micro ne s'ouvre que sur demande.
    pub wake: bool,
    pub wake_word: String,
    /// Réponses lues à voix haute.
    pub speak: bool,
    /// Adresse d'une IA déjà ouverte sur ce PC ; aucune par défaut.
    pub server: Option<String>,
    /// Son modèle, ou le premier qu'elle propose.
    pub model: Option<String>,
    pub microphone: Option<String>,
}

impl Default for VoiceConfig {
    fn default() -> Self {
        Self {
            wake: false,
            wake_word: "musique".into(),
            speak: false,
            server: None,
            model: None,
            microphone: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryConfig {
    pub watch: bool,
    /// Analyse sonore en arrière-plan (tempo, énergie, sonie).
    pub analyze: bool,
    pub rename_mask: String,
    pub organize_mask: String,
}

impl Default for LibraryConfig {
    fn default() -> Self {
        Self {
            watch: true,
            analyze: true,
            rename_mask: "{piste} - {titre}".into(),
            organize_mask: "{artiste}/{album}/{piste} - {titre}".into(),
        }
    }
}

impl Config {
    /// Un fichier absent donne les réglages par défaut ; un fichier abîmé est mis de côté.
    pub fn load(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else { return Self::default() };
        match toml::from_str(&text) {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!("config.toml illisible, mis de côté : {e}");
                let _ = std::fs::rename(path, path.with_extension("toml.abime"));
                Self::default()
            }
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let text = toml::to_string_pretty(self).map_err(|e| CoreError::Config(e.to_string()))?;
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(tmp, path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_partial_and_broken_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        assert_eq!(Config::load(&path), Config::default());
        let mut c = Config::default();
        c.ui.theme = "Néon Audio".into();
        c.audio.eq[3] = 2.5;
        c.audio.output.device = Some("wasapi:x".into());
        c.save(&path).unwrap();
        assert_eq!(Config::load(&path), c);
        std::fs::write(&path, "[audio]\nvolume = 0.3\n").unwrap();
        assert_eq!(Config::load(&path).audio.volume, 0.3);
        std::fs::write(&path, "ceci n'est pas du toml [").unwrap();
        assert_eq!(Config::load(&path), Config::default());
        assert!(dir.path().join("config.toml.abime").exists());
    }
}
