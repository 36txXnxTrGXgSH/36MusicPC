//! Scènes : des couches empilées, décrites dans des fichiers RON lisibles et modifiables.

use super::rules::When;
use crate::Family;
use m36_analyse::SoundFrame;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Au-delà, l'image devient confuse et la carte graphique peine.
pub const MOST: usize = 8;

/// Façon de poser une couche sur celles du dessous.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Blend {
    /// Cache ce qui est dessous.
    #[default]
    Replace,
    Add,
    Screen,
    Multiply,
    /// Le noir de la couche devient transparent.
    Alpha,
    /// La couche ne se voit pas : sa lumière révèle ce qui est dessous.
    Mask,
    /// La couche ne se voit pas : elle déforme ce qui est dessous.
    React,
}

impl Blend {
    pub const ALL: [(Self, &'static str); 7] = [
        (Self::Replace, "Remplacer"),
        (Self::Add, "Ajouter"),
        (Self::Screen, "Éclaircir"),
        (Self::Multiply, "Multiplier"),
        (Self::Alpha, "Transparence"),
        (Self::Mask, "Masque"),
        (Self::React, "Réaction"),
    ];
}

/// Ce qu'une couche écoute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Source {
    #[default]
    All,
    Low,
    Mid,
    High,
    /// Une des sept bandes du niveau 2, de 0 (sub-bass) à 6 (brillance).
    Band(u8),
}

impl Source {
    pub const ALL: [Self; 11] = [
        Self::All,
        Self::Low,
        Self::Mid,
        Self::High,
        Self::Band(0),
        Self::Band(1),
        Self::Band(2),
        Self::Band(3),
        Self::Band(4),
        Self::Band(5),
        Self::Band(6),
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::All => "Tout",
            Self::Low => "Graves",
            Self::Mid => "Médiums",
            Self::High => "Aigus",
            Self::Band(i) => m36_analyse::bands::LEVEL2[usize::from(i).min(6)],
        }
    }

    /// Limites en Hz.
    fn range(self) -> (f32, f32) {
        let e = m36_analyse::bands::LEVEL2_EDGES;
        match self {
            Self::All => (35.0, 16_000.0),
            Self::Low => (35.0, 500.0),
            Self::Mid => (500.0, 4000.0),
            Self::High => (4000.0, 16_000.0),
            Self::Band(i) => {
                let i = usize::from(i).min(6);
                (e[i].max(35.0), e[i + 1].min(16_000.0))
            }
        }
    }

    /// Niveau et attaque de cette partie du son.
    pub fn level(self, f: &SoundFrame) -> (f32, f32) {
        match self {
            Self::All => (f.bass, f.beat),
            Self::Low => (f.level1[0], f.onsets[0]),
            Self::Mid => (f.level1[1], f.onsets[1]),
            Self::High => (f.level1[2], f.onsets[2]),
            Self::Band(i) => {
                let i = usize::from(i).min(6);
                (f.level2[i], f.onsets[[0, 0, 0, 1, 1, 2, 2][i]])
            }
        }
    }
}

/// Symétrie appliquée à une couche.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Mirror {
    #[default]
    None,
    Sides,
    Water,
    Four,
    Star,
}

impl Mirror {
    pub const ALL: [(Self, &'static str); 5] = [
        (Self::None, "Aucune"),
        (Self::Sides, "Gauche et droite"),
        (Self::Water, "Haut et bas"),
        (Self::Four, "Quatre coins"),
        (Self::Star, "Étoile"),
    ];
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layer {
    /// Identifiant d'un visualiseur.
    pub animation: String,
    pub variant: usize,
    pub blend: Blend,
    pub opacity: f32,
    pub listens: Source,
    /// Temps de montée et de descente, en secondes. Zéro : la réaction d'origine.
    pub attack: f32,
    pub release: f32,
    /// Décalage, de −1 (gauche) à 1 (droite).
    pub pan: f32,
    pub zoom: f32,
    pub mirror: Mirror,
    pub invert: bool,
    pub speed: f32,
    pub intensity: f32,
    /// Couleur vive, seconde et fond. Sinon, celles choisies pour cette animation.
    pub colors: Option<[[u8; 3]; 3]>,
    pub mute: bool,
    pub solo: bool,
}

impl Default for Layer {
    fn default() -> Self {
        Self {
            animation: "spectre".into(),
            variant: 0,
            blend: Blend::Replace,
            opacity: 1.0,
            listens: Source::All,
            attack: 0.0,
            release: 0.0,
            pan: 0.0,
            zoom: 1.0,
            mirror: Mirror::None,
            invert: false,
            speed: 1.0,
            intensity: 1.0,
            colors: None,
            mute: false,
            solo: false,
        }
    }
}

impl Layer {
    pub fn new(animation: &str) -> Self {
        Self { animation: animation.into(), ..Default::default() }
    }

    /// Ramène chaque réglage dans ses bornes : un fichier écrit à la main peut contenir n'importe quoi.
    fn tidy(&mut self) {
        let fix = |v: &mut f32, a: f32, b: f32, d: f32| *v = if v.is_finite() { v.clamp(a, b) } else { d };
        fix(&mut self.opacity, 0.0, 1.0, 1.0);
        fix(&mut self.attack, 0.0, 2.0, 0.0);
        fix(&mut self.release, 0.0, 4.0, 0.0);
        fix(&mut self.pan, -1.0, 1.0, 0.0);
        fix(&mut self.zoom, 0.25, 4.0, 1.0);
        fix(&mut self.speed, 0.1, 4.0, 1.0);
        fix(&mut self.intensity, 0.2, 2.5, 1.0);
        if let Source::Band(i) = &mut self.listens {
            *i = (*i).min(6);
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scene {
    pub name: String,
    pub description: String,
    pub family: Family,
    /// Durée du fondu à l'arrivée, en secondes.
    pub crossfade: f32,
    /// Halo lumineux, de 0 à 1.
    pub glow: f32,
    /// Moments où le choix automatique peut prendre cette scène.
    pub when: Option<When>,
    pub layers: Vec<Layer>,
}

impl Scene {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut s: Self = ron::from_str(text).map_err(|e| e.to_string())?;
        if s.layers.is_empty() {
            return Err("aucune couche".into());
        }
        s.layers.truncate(MOST);
        s.layers.iter_mut().for_each(Layer::tidy);
        s.crossfade = if s.crossfade.is_finite() { s.crossfade.clamp(0.0, 10.0) } else { 1.0 };
        s.glow = if s.glow.is_finite() { s.glow.clamp(0.0, 1.0) } else { 0.0 };
        Ok(s)
    }

    pub fn write(&self) -> Result<String, String> {
        let pretty = ron::ser::PrettyConfig::new().struct_names(false);
        ron::ser::to_string_pretty(self, pretty).map_err(|e| e.to_string())
    }

    /// Couches visibles, avec leur rang d'origine : muettes écartées, solo prioritaire.
    pub fn active(&self) -> impl Iterator<Item = (usize, &Layer)> {
        let solo = self.layers.iter().any(|l| l.solo && !l.mute);
        self.layers.iter().enumerate().filter(move |(_, l)| !l.mute && l.opacity > 0.0 && (!solo || l.solo))
    }
}

const GIVEN: [&str; 29] = [
    include_str!("scenes/route-de-nuit.ron"),
    include_str!("scenes/aurore.ron"),
    include_str!("scenes/feu-de-camp.ron"),
    include_str!("scenes/plongee.ron"),
    include_str!("scenes/ville-neon.ron"),
    include_str!("scenes/cristal.ron"),
    include_str!("scenes/voie-lactee.ron"),
    include_str!("scenes/soiree-80.ron"),
    include_str!("scenes/an-2000.ron"),
    include_str!("scenes/salon-70.ron"),
    include_str!("scenes/galerie.ron"),
    include_str!("scenes/serre.ron"),
    include_str!("scenes/vallee.ron"),
    include_str!("scenes/archipel.ron"),
    include_str!("scenes/metropole.ron"),
    include_str!("scenes/feux-artifice.ron"),
    include_str!("scenes/constellations.ron"),
    include_str!("scenes/courants.ron"),
    include_str!("scenes/colisee.ron"),
    include_str!("scenes/onde-de-choc.ron"),
    include_str!("scenes/noyau.ron"),
    include_str!("scenes/platine.ron"),
    include_str!("scenes/vinyle-dansant.ron"),
    include_str!("scenes/tempete.ron"),
    include_str!("scenes/kaleidoscope.ron"),
    include_str!("scenes/pochette-vivante.ron"),
    include_str!("scenes/karaoke.ron"),
    include_str!("scenes/ecran-partage.ron"),
    include_str!("scenes/course-neon.ron"),
];

/// Scènes fournies.
pub fn builtin() -> Vec<Scene> {
    // Un essai vérifie que chacune se lit : une erreur ici ne peut pas arriver chez l'utilisateur.
    GIVEN.iter().filter_map(|t| Scene::parse(t).ok()).collect()
}

/// Scènes de l'utilisateur. Un fichier illisible est signalé, pas les autres.
pub fn load_dir(dir: &Path) -> (Vec<(PathBuf, Scene)>, Vec<String>) {
    let (mut scenes, mut errors) = (Vec::new(), Vec::new());
    let Ok(entries) = std::fs::read_dir(dir) else { return (scenes, errors) };
    let mut files: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    files.retain(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ron")));
    files.sort();
    for p in files {
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| Scene::parse(&t)) {
            Ok(mut s) => {
                if s.name.trim().is_empty() {
                    s.name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                }
                scenes.push((p, s));
            }
            Err(e) => errors.push(format!("{name} : {e}")),
        }
    }
    (scenes, errors)
}

/// Une couche n'entend que sa partie du son, à sa propre vitesse de réaction.
#[derive(Debug, Clone)]
pub struct Heard {
    bands: [f32; 64],
    level: f32,
    energy: f32,
    pulse: f32,
    count: u32,
    since: f32,
    fresh: bool,
}

impl Default for Heard {
    fn default() -> Self {
        Self { bands: [0.0; 64], level: 0.0, energy: 0.0, pulse: 0.0, count: 0, since: 1.0, fresh: true }
    }
}

impl Heard {
    /// Trame transformée pour cette couche.
    pub fn listen(&mut self, f: &SoundFrame, l: &Layer, dt: f32) -> SoundFrame {
        let mut out = *f;
        if l.listens == Source::All && l.attack <= 0.0 && l.release <= 0.0 {
            return out;
        }
        let place = |hz: f32| (hz / 35.0).ln() / (16_000f32 / 35.0).ln() * 63.0;
        let (a, b) = l.listens.range();
        let (a, b) = (place(a).clamp(0.0, 62.0), place(b).clamp(1.0, 63.0));
        // La zone écoutée occupe tout le spectre montré.
        let bands: [f32; 64] = std::array::from_fn(|i| {
            let x = a + (b - a) * i as f32 / 63.0;
            let k = (x as usize).min(62);
            f.bands[k] + (f.bands[k + 1] - f.bands[k]) * (x - k as f32)
        });
        out.peaks = std::array::from_fn(|i| f.peaks[(a + (b - a) * i as f32 / 63.0) as usize]);
        let (level, pulse) = l.listens.level(f);
        let energy = bands.iter().sum::<f32>() / 64.0;
        if std::mem::take(&mut self.fresh) {
            (self.bands, self.level, self.energy, self.pulse) = (bands, level, energy, pulse);
        }
        let ease = |old: f32, new: f32| {
            let time = if new > old { l.attack } else { l.release };
            if time <= 0.001 { new } else { old + (new - old) * (1.0 - (-dt / time).exp()) }
        };
        for (o, n) in self.bands.iter_mut().zip(bands) {
            *o = ease(*o, n);
        }
        self.level = ease(self.level, level);
        self.energy = ease(self.energy, energy);
        let old = self.pulse;
        self.pulse = ease(self.pulse, pulse);
        self.since += dt;
        if l.listens != Source::All && self.pulse > 0.6 && old <= 0.6 {
            (self.count, self.since) = (self.count.wrapping_add(1), 0.0);
        }
        (out.bands, out.bass, out.energy, out.beat) = (self.bands, self.level, self.energy, self.pulse);
        if l.listens != Source::All {
            (out.beat_count, out.since) = (self.count, self.since);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scene_survives_a_round_trip() {
        for text in GIVEN {
            Scene::parse(text).unwrap_or_else(|e| panic!("{e} dans {text}"));
        }
        let all = builtin();
        let ids: Vec<_> = crate::registry().iter().map(|v| (v.info().id, v.variants().len())).collect();
        for s in &all {
            assert_eq!(&Scene::parse(&s.write().unwrap()).unwrap(), s);
            assert!(!s.description.is_empty() && s.when.is_some(), "{}", s.name);
            assert_eq!(s.layers[0].blend, Blend::Replace, "{} : la première couche fait le fond", s.name);
            for l in &s.layers {
                let known = ids.iter().find(|(id, _)| *id == l.animation);
                assert!(known.is_some_and(|k| l.variant < k.1.max(1)), "{} : {}", s.name, l.animation);
            }
        }
        let names: std::collections::HashSet<_> = all.iter().map(|s| &s.name).collect();
        assert_eq!(names.len(), all.len());
    }

    #[test]
    fn a_handwritten_file_is_tolerated_or_refused() {
        let s = Scene::parse("(name: \"Essai\", layers: [(animation: \"ondes\", opacity: 9.0, zoom: -3.0, listens: Band(40))])")
            .unwrap();
        let l = &s.layers[0];
        assert_eq!((l.opacity, l.zoom, l.listens), (1.0, 0.25, Source::Band(6)));
        assert!(Scene::parse("(name: \"Vide\")").is_err());
        assert!(Scene::parse("n'importe quoi").is_err());
        let many = format!("(layers: [{}])", "(animation: \"ondes\"),".repeat(30));
        assert_eq!(Scene::parse(&many).unwrap().layers.len(), MOST);
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("bon.ron"), "(layers: [(animation: \"ondes\")])").unwrap();
        std::fs::write(d.path().join("faux.ron"), "(((").unwrap();
        let (good, bad) = load_dir(d.path());
        assert_eq!((good.len(), good[0].1.name.as_str(), bad.len()), (1, "bon", 1));
        assert!(load_dir(&d.path().join("absent")).0.is_empty());
    }

    #[test]
    fn mute_and_solo() {
        let layer = |mute, solo, opacity| Layer { mute, solo, opacity, ..Layer::new("ondes") };
        let mut s = Scene {
            layers: vec![layer(false, false, 1.0), layer(true, false, 1.0), layer(false, false, 0.0)],
            ..Default::default()
        };
        let ranks = |s: &Scene| s.active().map(|(i, _)| i).collect::<Vec<_>>();
        assert_eq!(ranks(&s), [0]);
        s.layers.push(layer(false, true, 1.0));
        assert_eq!(ranks(&s), [3]);
        s.layers[3].mute = true;
        assert_eq!(ranks(&s), [0], "un solo muet ne compte pas");
    }

    #[test]
    fn a_layer_hears_only_its_part_at_its_pace() {
        let mut f = SoundFrame::default();
        f.bands[..20].fill(0.9);
        (f.level1, f.onsets) = ([0.9, 0.1, 0.0], [1.0, 0.0, 0.0]);
        let mut low = Heard::default();
        let l = Layer { listens: Source::Low, ..Default::default() };
        let h = low.listen(&f, &l, 0.016);
        assert!(h.energy > 0.6 && h.beat == 1.0, "{} {}", h.energy, h.beat);
        let mut high = Heard::default();
        let h = high.listen(&f, &Layer { listens: Source::High, ..Default::default() }, 0.016);
        assert!(h.energy < 0.01 && h.beat == 0.0);
        // Montée lente : la moitié du chemin environ après un temps d'attaque de 0,1 s.
        let slow = Layer { listens: Source::Low, attack: 0.1, release: 0.5, ..Default::default() };
        let mut h = Heard::default();
        h.listen(&SoundFrame::default(), &slow, 0.016);
        let mut last = 0.0;
        for _ in 0..6 {
            last = h.listen(&f, &slow, 0.0167).bass;
        }
        assert!((0.45..0.7).contains(&last), "{last}");
        // Tout écouter sans réglage : la trame d'origine, inchangée.
        let same = Heard::default().listen(&f, &Layer::default(), 0.016);
        assert_eq!(bytemuck::bytes_of(&same), bytemuck::bytes_of(&f));
    }
}
