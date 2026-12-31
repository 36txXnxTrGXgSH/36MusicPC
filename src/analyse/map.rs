//! Carte d'un morceau entier : temps, mesures, attaques, tonalité et sections.
//!
//! Elle s'établit en une passe sur le son décodé, puis se garde. Elle permet d'anticiper : une
//! animation prépare le refrain avant qu'il n'arrive.

use crate::bands;
use crate::events::{self, Event, Feel, Mark};
use crate::hits::{self, ACCENT, KINDS, Pulse, Struck};
use crate::rhythm;
use crate::spectrum::Spectrum;
use crate::style::{Style, Traits};
use crate::tonal::{self, ChromaMap};
use crate::voice::{self, Voice};
use serde::{Deserialize, Serialize};

/// À augmenter dès que le calcul change : les cartes enregistrées sont alors refaites.
pub const VERSION: u8 = 3;
/// Cadence de travail conseillée ; `Builder` accepte toute valeur proche.
pub const RATE: f32 = 22_050.0;
/// Au-delà, l'analyse en direct suffit : un mix de deux heures prendrait trop de mémoire.
pub const LONGEST: f64 = 20.0 * 60.0;
/// Points de la forme d'onde par seconde.
pub const WAVE_RATE: f32 = 20.0;

const WIN: usize = 1024;
const HOP: usize = 256;
/// Trames entre deux écoutes de la voix.
const HEAR: usize = 2;
const LONG: usize = 4096;
/// Énergie fine, pour placer une attaque à quelques millisecondes.
const FINE: usize = 64;
const BINS: usize = 32;
const LOWEST: f32 = 40.0;
const HIGHEST: f32 = 10_000.0;
/// Trames comparées pour mesurer une montée.
const LAG: usize = 2;
/// Bandes des graves (jusqu'à 500 Hz), des médiums (jusqu'à 4 kHz) et des aigus ; et bandes du seul bas
/// du spectre, jusqu'à 160 Hz.
const CUTS: [usize; 4] = [0, 15, 27, BINS];
const DEEP: usize = 8;

/// Intensité d'un passage. Couplet et refrain ne se devinent pas de façon sûre ; ceci, si.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Mood {
    #[default]
    Calm,
    Rise,
    Full,
    Release,
}

impl Mood {
    pub const ALL: [Self; 4] = [Self::Calm, Self::Rise, Self::Full, Self::Release];

    pub fn name(self) -> &'static str {
        ["Calme", "Montée", "Plein", "Relâche"][self as usize]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Section {
    pub start_ms: u32,
    pub mood: Mood,
    /// Deux passages qui se ressemblent portent le même numéro.
    pub group: u8,
    /// Force par rapport au reste du morceau, 0 à 255.
    pub level: u8,
    /// Confiance dans les temps sur ce passage, 0 à 255.
    pub trust: u8,
}

/// Au-dessus, un passage suit la grille des temps ; en dessous, les événements.
pub const SURE: f32 = 0.55;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Onset {
    pub ms: u32,
    /// 0 : graves, 1 : médiums, 2 : aigus.
    pub band: u8,
    pub force: u8,
    /// Hauteur du son qui apparaît, du plus grave au plus aigu.
    pub height: u8,
    /// Vrai si le son retombe aussitôt : percussion plutôt que note tenue.
    pub dry: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TrackMap {
    pub version: u8,
    pub duration_ms: u32,
    pub bpm: f32,
    /// Confiance dans les temps, de 0 à 1, moyenne du morceau.
    pub steady: f32,
    pub beats_ms: Vec<u32>,
    /// Rang, de 0 à 3, du premier temps de mesure.
    pub downbeat: u8,
    pub onsets: Vec<Onset>,
    pub sections: Vec<Section>,
    pub key: i32,
    pub key_strength: f32,
    /// Amplitude des graves, médiums et aigus, `WAVE_RATE` fois par seconde.
    pub wave: Vec<[u8; 3]>,
    /// Tirage au sort propre au son : même morceau, même graine, quel que soit le nom du fichier.
    pub seed: u64,
    /// Instants des frappes de chaque sorte (`hits`).
    pub hits: [Vec<u32>; KINDS],
    /// Grosse caisse et caisse claire réunies.
    pub drums: Vec<u32>,
    /// Frappes suivies quand le choix est automatique.
    pub auto: Vec<Struck>,
    /// Coups de basse, avec leur force.
    pub lows: Vec<Mark>,
    /// Montées, drops, pauses et contretemps, par instant croissant.
    pub events: Vec<Event>,
    /// Volume et présence de la voix, `events::FLOW_RATE` fois par seconde.
    pub flow: Vec<[u8; 2]>,
    /// Style annoncé par l'étiquette, sinon deviné au son.
    pub style: Style,
}

/// La dernière frappe suivie, à un instant donné.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strike {
    pub count: u32,
    /// Secondes depuis elle ; très grand s'il n'y en a pas encore eu.
    pub since: f32,
    /// Avancement vers la suivante, de 0 à 1.
    pub phase: f32,
    pub from: Pulse,
}

/// Où en est le morceau à un instant donné.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Moment {
    pub beat: usize,
    /// Avancement dans le temps en cours, de 0 à 1.
    pub beat_phase: f32,
    pub since_beat: f32,
    /// Avancement dans la mesure, de 0 à 1.
    pub bar_phase: f32,
    pub bar: usize,
    pub section: usize,
    pub mood: Mood,
    pub level: f32,
    /// Confiance dans les temps, ici.
    pub trust: f32,
    /// Avancement dans la section.
    pub progress: f32,
    /// Secondes avant la section suivante, et son intensité.
    pub next_in: f32,
    pub next: Option<Mood>,
}

impl TrackMap {
    /// Vrai si les temps sont assez réguliers pour s'y fier d'un bout à l'autre. Un peu en dessous du
    /// seuil d'un passage : une pause au milieu ne disqualifie pas le morceau.
    pub fn on_beat(&self) -> bool {
        self.steady > SURE - 0.12 && self.beats_ms.len() > 8
    }

    /// Montée, drop, pause, souffle et voix à cet instant.
    pub fn feel(&self, secs: f64) -> Feel {
        events::feel(&self.events, &self.flow, secs)
    }

    /// Dernier coup de basse : son rang, les secondes depuis lui, et sa force de 0 à 1.
    pub fn low(&self, secs: f64) -> (u32, f32, f32) {
        let ms = (secs.max(0.0) * 1000.0) as u32;
        let k = self.lows.partition_point(|l| l.0 <= ms);
        let last = k.checked_sub(1).map(|i| self.lows[i]);
        last.map_or((0, 1e3, 0.0), |l| (k as u32, (ms - l.0) as f32 / 1000.0, f32::from(l.1) / 255.0))
    }

    pub fn at(&self, secs: f64) -> Moment {
        let ms = (secs.max(0.0) * 1000.0) as u32;
        let mut m = Moment::default();
        let i = self.beats_ms.partition_point(|b| *b <= ms);
        if i > 0 {
            let start = self.beats_ms[i - 1];
            let end = self.beats_ms.get(i).copied().unwrap_or(start + (60_000.0 / self.bpm.max(30.0)) as u32);
            m.beat = i - 1;
            m.since_beat = (ms - start) as f32 / 1000.0;
            m.beat_phase = ((ms - start) as f32 / (end - start).max(1) as f32).min(1.0);
            let n = m.beat + 4 - usize::from(self.downbeat % 4);
            m.bar = n / 4;
            m.bar_phase = ((n % 4) as f32 + m.beat_phase) / 4.0;
        }
        let s = self.sections.partition_point(|s| s.start_ms <= ms).saturating_sub(1);
        if let Some(sec) = self.sections.get(s) {
            let next = self.sections.get(s + 1);
            let end = next.map_or(self.duration_ms, |n| n.start_ms).max(sec.start_ms + 1);
            m.section = s;
            m.mood = sec.mood;
            m.level = f32::from(sec.level) / 255.0;
            m.trust = f32::from(sec.trust) / 255.0;
            m.progress = (ms.saturating_sub(sec.start_ms) as f32 / (end - sec.start_ms) as f32).min(1.0);
            m.next_in = end.saturating_sub(ms) as f32 / 1000.0;
            m.next = next.map(|n| n.mood);
        }
        m
    }

    /// Dernière frappe suivie à cet instant.
    pub fn strike(&self, pulse: Pulse, secs: f64) -> Strike {
        let ms = (secs.max(0.0) * 1000.0) as u32;
        let read = |n: usize, at: &dyn Fn(usize) -> u32, from: Pulse| {
            let k = search(n, |i| at(i) <= ms);
            let last = k.checked_sub(1).map(at);
            let next = (k < n).then(|| at(k));
            let since = last.map_or(1e3, |l| (ms - l) as f32 / 1000.0);
            let phase = match (last, next) {
                (Some(a), Some(b)) => (ms - a) as f32 / (b - a).max(1) as f32,
                _ => 0.0,
            };
            Strike { count: k as u32, since, phase, from }
        };
        match pulse {
            Pulse::Auto => {
                let k = self.auto.partition_point(|h| h.0 <= ms);
                let tag = self.auto.get(k.saturating_sub(1)).map_or(0, |h| h.1);
                read(self.auto.len(), &|i| self.auto[i].0, Pulse::from_index(u32::from(tag)))
            }
            Pulse::Beat => read(self.beats_ms.len(), &|i| self.beats_ms[i], pulse),
            Pulse::Drums => read(self.drums.len(), &|i| self.drums[i], pulse),
            _ => {
                let list = &self.hits[pulse.kinds()[0]];
                read(list.len(), &|i| list[i], pulse)
            }
        }
    }

    /// Frappe marquante entre deux instants, en secondes : le premier drop, sinon la première frappe
    /// de cette source. Un choix sans graves n'est pas doublé par les drops.
    pub fn accent(&self, pulse: Pulse, from: f64, to: f64) -> Option<f64> {
        let ms = |s: f64| (s.max(0.0) * 1000.0) as u32;
        let first = |list: &[u32]| {
            let next = list.get(list.partition_point(|h| *h < ms(from)))?;
            (*next <= ms(to)).then(|| f64::from(*next) / 1000.0)
        };
        let deep = !matches!(pulse, Pulse::Snare | Pulse::Hat | Pulse::Tune);
        deep.then(|| first(&self.hits[crate::hits::DROP])).flatten().or_else(|| match pulse {
            Pulse::Auto => {
                let k = self.auto.partition_point(|h| h.0 < ms(from));
                self.auto.get(k).filter(|h| h.0 <= ms(to)).map(|h| f64::from(h.0) / 1000.0)
            }
            Pulse::Beat => first(&self.beats_ms),
            Pulse::Drums => first(&self.drums),
            _ => first(&self.hits[pulse.kinds()[0]]),
        })
    }

    /// Frappes par minute d'une source.
    pub fn rate(&self, pulse: Pulse) -> f32 {
        let n = match pulse {
            Pulse::Auto => self.auto.len(),
            Pulse::Beat => self.beats_ms.len(),
            Pulse::Drums => self.drums.len(),
            _ => self.hits[pulse.kinds()[0]].len(),
        };
        n as f32 * 60_000.0 / self.duration_ms.max(1) as f32
    }

    /// Temps le plus proche, pour l'accroche des repères.
    pub fn nearest_beat(&self, secs: f64) -> Option<f64> {
        let ms = (secs.max(0.0) * 1000.0) as u32;
        let i = self.beats_ms.partition_point(|b| *b <= ms);
        [i.checked_sub(1), Some(i)]
            .into_iter()
            .flatten()
            .filter_map(|k| self.beats_ms.get(k))
            .min_by_key(|b| b.abs_diff(ms))
            .map(|b| f64::from(*b) / 1000.0)
    }
}

pub struct Builder {
    rate: f32,
    short: Spectrum,
    long: Spectrum,
    wide: Spectrum,
    chroma: ChromaMap,
    voice: Voice,
    /// Somme et différence des deux voies.
    buf: Vec<f32>,
    side: Vec<f32>,
    at: usize,
    samples: usize,
    /// Niveaux de 0 à 1 (décibels) par trame.
    frames: Vec<[f32; BINS]>,
    amps: Vec<[f32; 3]>,
    fine: Vec<f32>,
    chromas: Vec<[f32; 12]>,
    /// Toutes les `HEAR` trames : présence de la voix, et part centrée de chaque bande.
    sung: Vec<f32>,
    centre: Vec<[u8; BINS]>,
}

impl Builder {
    pub fn new(rate: f32) -> Self {
        Self {
            rate,
            short: Spectrum::new(WIN),
            long: Spectrum::new(LONG),
            wide: Spectrum::new(LONG),
            chroma: ChromaMap::new(LONG, rate),
            voice: Voice::new(LONG, rate),
            buf: Vec::new(),
            side: Vec::new(),
            at: 0,
            samples: 0,
            frames: Vec::new(),
            amps: Vec::new(),
            fine: Vec::new(),
            chromas: Vec::new(),
            sung: Vec::new(),
            centre: Vec::new(),
        }
    }

    /// Demi-somme et demi-différence des deux voies ; la seconde peut manquer, pour un son en mono.
    pub fn push(&mut self, mid: &[f32], side: &[f32]) {
        let clean = |v: f32| if v.is_finite() { v } else { 0.0 };
        self.samples += mid.len();
        self.buf.extend(mid.iter().map(|v| clean(*v)));
        self.side.extend((0..mid.len()).map(|i| clean(side.get(i).copied().unwrap_or(0.0))));
        while self.buf.len() - self.at >= LONG {
            self.frame();
        }
        if self.at > 1 << 16 {
            self.buf.drain(..self.at);
            self.side.drain(..self.at);
            self.at = 0;
        }
    }

    fn frame(&mut self) {
        let x = &self.buf[self.at..self.at + LONG];
        self.short.compute_mono(&x[..WIN]);
        let step = self.rate / WIN as f32;
        let edge = |i: usize| LOWEST * (HIGHEST / LOWEST).powf(i as f32 / BINS as f32);
        self.frames.push(std::array::from_fn(|i| {
            let e = bands::energy(&self.short.power, step, edge(i), edge(i + 1));
            ((10.0 * e.max(1e-10).log10() + 85.0) / 80.0).clamp(0.0, 1.0)
        }));
        self.amps.push(
            [(20.0, 500.0), (500.0, 4000.0), (4000.0, HIGHEST)]
                .map(|(a, b)| bands::energy(&self.short.power, step, a, b).sqrt()),
        );
        self.fine.extend(
            x[..HOP].as_chunks::<FINE>().0.iter().map(|c| c.iter().map(|v| v * v).sum::<f32>() / FINE as f32),
        );
        if (self.frames.len() - 1).is_multiple_of(HEAR) {
            self.long.compute_mono(x);
            if (self.frames.len() - 1).is_multiple_of(LONG / HOP / 2) {
                self.chromas.push(self.chroma.fold(&self.long.power));
            }
            self.wide.compute_mono(&self.side[self.at..self.at + LONG]);
            let (mid, side) = (&self.long.power, &self.wide.power);
            self.sung.push(self.voice.hear(mid, side, (HEAR * HOP) as f32 / self.rate));
            let step = self.rate / LONG as f32;
            self.centre.push(std::array::from_fn(|i| {
                let of = |p: &[f32]| bands::energy(p, step, edge(i), edge(i + 1));
                let (m, s) = (of(mid), of(side));
                ((1.0 - s / m.max(1e-12)).clamp(0.0, 1.0) * 255.0) as u8
            }));
        }
        self.at += HOP;
    }

    /// `None` si le morceau est trop court ou muet. `known` : style donné par l'étiquette du fichier.
    pub fn finish(mut self, known: Option<Style>) -> Option<TrackMap> {
        let real = self.samples / HOP;
        self.buf.resize(self.buf.len() + LONG, 0.0);
        self.side.resize(self.buf.len(), 0.0);
        while self.frames.len() < real {
            self.frame();
        }
        let fps = self.rate / HOP as f32;
        let loud = self.amps.iter().flatten().copied().fold(0f32, f32::max);
        if (real as f32) < fps * 2.0 || loud < 1e-4 {
            return None;
        }
        // Tout ce qui pilote les animations se mesure sur les instruments, voix écartée.
        let keep = self.instruments();
        let groups = self.flux(&keep);
        let total: Vec<f32> = groups.iter().map(|g| g[0] * 1.5 + g[1] + g[2] * 0.7).collect();
        let (guess, _) = rhythm::tempo(&total, fps, &mut vec![0.0; total.len()]);
        let mut hits = hits::find(&self.frames, &keep, fps).map(|l| {
            let mut l: Vec<u32> = l.into_iter().map(|t| self.instant(t)).collect();
            l.sort_unstable();
            l.dedup();
            l
        });
        let drums = hits::merged(&hits, Pulse::Drums, 0, u32::MAX);
        let beats = self.beats(&total, guess, &drums);
        let bpm = match beats[..] {
            [first, .., last] => 60.0 * fps * (beats.len() - 1) as f32 / (last - first) as f32,
            _ => guess,
        };
        let sum = self.chromas.iter().fold([0f32; 12], |mut s, c| {
            s.iter_mut().zip(c).for_each(|(a, b)| *a += b);
            s
        });
        let (key, key_strength) = tonal::key(&sum).unwrap_or((-1, 0.0));
        let downbeat = self.downbeat(&beats, &groups);
        let beats_ms: Vec<u32> = beats.iter().map(|b| self.ms(*b)).collect();
        let duration_ms = (self.samples as f64 / f64::from(self.rate) * 1000.0) as u32;

        // Confiance dans la grille, tranche par tranche, puis en moyenne.
        let within = |list: &[u32], a: usize, b: usize| {
            let (a, b) = (self.ms(a), self.ms(b));
            let (i, j) = (list.partition_point(|x| *x < a), list.partition_point(|x| *x < b));
            i..j
        };
        // La voix n'est pas écartée ici : au centre avec la batterie, elle emporterait la preuve du rythme.
        let raw = self.flux(&vec![[1.0; BINS]; self.frames.len()]);
        let curve = |w: [f32; 3]| -> Vec<f32> {
            raw.iter().map(|g| g[0] * w[0] + g[1] * w[1] + g[2] * w[2]).collect()
        };
        let curves = [[1.5, 1.0, 0.7], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(curve);
        let trusts = rhythm::trust(curves.each_ref().map(|c| &c[..]), &beats, fps, |a, b| {
            fit(&beats_ms[within(&beats_ms, a, b)], &drums[within(&drums, a, b)])
        });
        let known_trusts: Vec<f32> = trusts.iter().flatten().copied().collect();
        let steady = known_trusts.iter().sum::<f32>() / known_trusts.len().max(1) as f32;
        let mut sections = self.sections(&beats_ms, downbeat);
        let ends: Vec<u32> = sections.iter().skip(1).map(|s| s.start_ms).chain([duration_ms]).collect();
        for (s, end) in sections.iter_mut().zip(ends) {
            // Les tranches dont le milieu tombe dans le passage ; à défaut, la plus proche.
            let middle = |i: usize| ((i as f32 * rhythm::EVERY + rhythm::JUDGED * 0.5) * 1000.0) as u32;
            let inside: Vec<f32> = trusts
                .iter()
                .enumerate()
                .filter(|(i, _)| (s.start_ms..end).contains(&middle(*i)))
                .filter_map(|(_, t)| *t)
                .collect();
            let near = || {
                let i = (s.start_ms as f32 / 1000.0 / rhythm::EVERY) as usize;
                trusts.get(i.min(trusts.len().saturating_sub(1))).copied().flatten().unwrap_or(0.0)
            };
            let t = if inside.is_empty() { near() } else { inside.iter().sum::<f32>() / inside.len() as f32 };
            s.trust = (t * 255.0) as u8;
        }

        let traits = self.traits(steady, drums.len() as f32 * 60_000.0 / duration_ms.max(1) as f32);
        let style = known.unwrap_or_else(|| Style::guess(&traits));
        // Une attaque marque par sa montée et par la force où elle arrive.
        let after = |t: usize, a: usize, b: usize| {
            let f = self.frames.get(t + 1).unwrap_or(&self.frames[t]);
            f[a..b].iter().sum::<f32>() / (b - a) as f32
        };
        let (gap, taste) = events::taste(style);
        let accents: Vec<f32> = groups
            .iter()
            .enumerate()
            .map(|(t, g)| (0..3).map(|k| taste[k] * g[k] * after(t, CUTS[k], CUTS[k + 1]).powi(2)).sum())
            .collect();
        let marks = |force: &[f32], gap: f32, least: f32| -> Vec<Mark> {
            let mut m: Vec<Mark> = events::marks(force, fps, gap, least)
                .into_iter()
                .map(|(t, f)| (self.instant(t), f))
                .collect();
            m.sort_unstable();
            m.dedup_by_key(|m| m.0);
            m
        };
        let accents = marks(&accents, gap, 0.5);
        hits[ACCENT] = accents.iter().map(|m| m.0).collect();
        let deep: Vec<f32> = (0..self.frames.len())
            .map(|t| {
                let old = t.checked_sub(LAG).map_or(&[0.0; BINS], |o| &self.frames[o]);
                let rise = (0..DEEP).map(|b| (self.frames[t][b] - old[b]).max(0.0)).sum::<f32>();
                rise / DEEP as f32 * after(t, 0, DEEP).powi(2)
            })
            .collect();
        let lows = marks(&deep, 0.22, 0.42);

        let (volume, bass) = self.volumes();
        let mut events = events::arcs(&volume, &bass, events::FLOW_RATE, &lows);
        let place = |ms: u32| sections.partition_point(|s| s.start_ms <= ms).saturating_sub(1);
        let sure = |ms: u32| sections.get(place(ms)).is_some_and(|s| f32::from(s.trust) > SURE * 255.0);
        events.extend(events::syncopes(&accents, &beats_ms, sure));
        events.sort_by_key(|e| e.ms);
        Some(TrackMap {
            version: VERSION,
            duration_ms,
            auto: hits::choose(&hits, &beats_ms, &sections, duration_ms),
            drums,
            hits,
            bpm,
            steady,
            beats_ms,
            downbeat,
            onsets: self.onsets(&groups),
            seed: self.seed(&sum),
            flow: self.flow(&volume),
            sections,
            key,
            key_strength,
            wave: self.wave(loud),
            lows,
            events,
            style,
        })
    }

    /// Volume et graves en décibels, `events::FLOW_RATE` fois par seconde.
    fn volumes(&self) -> (Vec<f32>, Vec<f32>) {
        let step = self.rate / HOP as f32 / events::FLOW_RATE;
        let n = (self.frames.len() as f32 / step) as usize;
        let part = |i: usize| (i as f32 * step) as usize..((i + 1) as f32 * step) as usize;
        let db = |v: f32| 10.0 * v.max(1e-9).log10();
        let volume = |i: usize| {
            let a = &self.amps[part(i)];
            db(a.iter().flatten().map(|v| v * v).sum::<f32>() / a.len().max(1) as f32)
        };
        let bass = |i: usize| {
            let f = &self.frames[part(i)];
            f.iter().map(|r| r[..DEEP].iter().sum::<f32>()).sum::<f32>() / (f.len().max(1) * DEEP) as f32
                * 80.0
        };
        ((0..n).map(volume).collect(), (0..n).map(bass).collect())
    }

    /// Souffle du morceau : volume sur deux secondes, ramené entre son plus bas et son plus haut, et voix.
    fn flow(&self, volume: &[f32]) -> Vec<[u8; 2]> {
        let reach = events::FLOW_RATE as usize;
        let slow: Vec<f32> = (0..volume.len())
            .map(|i| {
                let near = &volume[i.saturating_sub(reach)..(i + reach + 1).min(volume.len())];
                near.iter().sum::<f32>() / near.len() as f32
            })
            .collect();
        let top = slow.iter().copied().fold(f32::MIN, f32::max);
        // Un morceau égal ne doit pas paraître respirer : douze décibels d'écart au moins.
        let low = slow.iter().copied().fold(f32::MAX, f32::min).clamp(top - 34.0, top - 12.0);
        let step = self.rate / (HOP * HEAR) as f32 / events::FLOW_RATE;
        slow.iter()
            .enumerate()
            .map(|(i, v)| {
                let sung = self.sung.get((i as f32 * step) as usize + self.lead()).or(self.sung.last());
                [(v - low) / (top - low), sung.copied().unwrap_or(0.0)]
                    .map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8)
            })
            .collect()
    }

    /// Retard de la mesure de voix, en écoutes : elle se souvient des derniers instants.
    fn lead(&self) -> usize {
        (0.40 * self.rate / (HOP * HEAR) as f32) as usize
    }

    /// Part de chaque bande laissée aux instruments, trame par trame : une voix présente retire ce qui
    /// se trouve au centre, sauf dans les graves et l'extrême aigu.
    fn instruments(&self) -> Vec<[f32; BINS]> {
        let zone: [f32; BINS] = std::array::from_fn(|b| {
            voice::reach(LOWEST * (HIGHEST / LOWEST).powf((b as f32 + 0.5) / BINS as f32))
        });
        let lead = self.lead();
        (0..self.frames.len())
            .map(|t| {
                let i = t / HEAR;
                let sung = self.sung.get(i + lead).or(self.sung.last()).copied().unwrap_or(0.0);
                let centre = self.centre.get(i).unwrap_or(&[0; BINS]);
                std::array::from_fn(|b| 1.0 - zone[b] * sung * f32::from(centre[b]) / 255.0)
            })
            .collect()
    }

    /// Ce qui trahit le style d'un morceau, mesuré sur ses passages audibles.
    fn traits(&self, trust: f32, drums: f32) -> Traits {
        let level = |t: usize, a: usize, b: usize| self.frames[t][a..b].iter().sum::<f32>() / (b - a) as f32;
        let mut heard: Vec<(f32, usize)> =
            (0..self.frames.len()).step_by(4).map(|t| (level(t, 0, BINS), t)).collect();
        heard.sort_by(|a, b| a.0.total_cmp(&b.0));
        let loud = &heard[heard.len() / 4..];
        let n = loud.len().max(1) as f32;
        let mean = |a: usize, b: usize| loud.iter().map(|(_, t)| level(*t, a, b)).sum::<f32>() / n;
        let (deep, body, mid, high) = (mean(0, 5), mean(8, 14), mean(16, 23), mean(27, BINS));
        let at = |share: f32| heard[((heard.len() - 1) as f32 * share) as usize].0;
        let lags = |t: usize| (self.frames[t][24] - self.frames[t.saturating_sub(LAG)][24]).abs();
        Traits {
            trust,
            drums,
            deep: deep - body,
            range: at(0.9) - at(0.1),
            grit: mid - body,
            air: high - mid,
            voice: self.sung.iter().sum::<f32>() / self.sung.len().max(1) as f32,
            busy: loud.iter().map(|(_, t)| lags(*t)).sum::<f32>() / n,
            loud: mean(0, BINS),
        }
    }

    /// Place les temps. L'autocorrélation confond volontiers un tempo avec ses deux tiers ou ses trois
    /// quarts, la drum and bass surtout : la batterie tranche entre ces lectures.
    fn beats(&self, total: &[f32], guess: f32, drums: &[u32]) -> Vec<usize> {
        let fps = self.rate / HOP as f32;
        if guess <= 0.0 {
            return Vec::new();
        }
        let mut best = (f32::MIN, Vec::new());
        for k in [1.0, 2.0 / 3.0, 0.75, 4.0 / 3.0, 1.5, 0.5, 2.0] {
            let bpm = guess * k;
            if !(60.0..=200.0).contains(&bpm) {
                continue;
            }
            let beats = rhythm::track(total, fps * 60.0 / bpm);
            let ms: Vec<u32> = beats.iter().map(|b| self.ms(*b)).collect();
            // À accord égal : la première lecture, sans la doubler, et une grille qui tient son tempo.
            let odd = match k {
                1.0 => 0.0,
                2.0 => 0.28,
                _ => 0.05,
            };
            let real = match beats[..] {
                [first, .., last] => 60.0 * fps * (beats.len() - 1) as f32 / (last - first) as f32,
                _ => continue,
            };
            let score = fit(&ms, drums) - odd - (real / bpm - 1.0).abs() * 3.0;
            if score > best.0 {
                best = (score, beats);
            }
        }
        best.1
    }

    /// Instant d'une montée vue à la trame `i` : le son entre dans la fenêtre avant son milieu.
    fn ms(&self, i: usize) -> u32 {
        let at = (i * HOP + WIN) as f32 - WIN as f32 * 0.40;
        (at.max(0.0) / self.rate * 1000.0).round() as u32
    }

    /// Montée du son par trame dans les graves, les médiums et les aigus ; `keep` : part des instruments.
    fn flux(&self, keep: &[[f32; BINS]]) -> Vec<[f32; 3]> {
        (0..self.frames.len())
            .map(|t| {
                let zero = [0.0; BINS];
                let old = if t >= LAG { &self.frames[t - LAG] } else { &zero };
                std::array::from_fn(|g| {
                    let r = CUTS[g]..CUTS[g + 1];
                    let n = r.len() as f32;
                    r.map(|i| (self.frames[t][i] - old[i]).max(0.0) * keep[t][i]).sum::<f32>() / n
                })
            })
            .collect()
    }

    fn onsets(&self, groups: &[[f32; 3]]) -> Vec<Onset> {
        let fps = self.rate / HOP as f32;
        let (around, gap) = ((fps * 0.5) as usize, (fps * 0.08) as usize);
        let mut out = Vec::new();
        for g in 0..3 {
            // Moyenne glissante par sommes cumulées.
            let mut sums = vec![0f32];
            groups.iter().for_each(|v| sums.push(sums[sums.len() - 1] + v[g]));
            let mut last = None::<usize>;
            for t in 0..groups.len() {
                let v = groups[t][g];
                let (a, b) = (t.saturating_sub(around), (t + around).min(groups.len()));
                let mean = (sums[b] - sums[a]) / (b - a) as f32;
                let near = &groups[t.saturating_sub(3)..(t + 4).min(groups.len())];
                if v < mean * 1.6 + 0.045 || near.iter().any(|n| n[g] > v) {
                    continue;
                }
                if last.is_some_and(|l| t - l < gap) {
                    continue;
                }
                last = Some(t);
                out.push(self.describe(t, g, v));
            }
        }
        out.sort_by_key(|o| (o.ms, o.band));
        out
    }

    fn describe(&self, t: usize, band: usize, force: f32) -> Onset {
        let zero = [0.0; BINS];
        let old = if t >= LAG { &self.frames[t - LAG] } else { &zero };
        let now = &self.frames[t];
        let later = self.frames.get(t + 9).unwrap_or(&zero);
        let (mut sum, mut at, mut fall) = (0f32, 0f32, 0f32);
        for i in 0..BINS {
            let rise = (now[i] - old[i]).max(0.0);
            sum += rise;
            at += rise * i as f32;
            fall += (now[i] - later[i]).clamp(0.0, rise);
        }
        Onset {
            ms: self.instant(t),
            band: band as u8,
            force: (force * 700.0).min(255.0) as u8,
            height: (at / sum.max(1e-6) / (BINS - 1) as f32 * 255.0) as u8,
            dry: fall > sum * 0.55,
        }
    }

    /// Instant exact d'une attaque : la plus forte hausse de l'énergie fine autour de la trame.
    fn instant(&self, t: usize) -> u32 {
        let k = HOP / FINE;
        let (a, b) = (t * k, ((t + WIN / HOP) * k).min(self.fine.len()));
        let rise = |i: usize| {
            let before = if i >= 2 { self.fine[i - 1] + self.fine[i - 2] } else { 0.0 };
            let after = self.fine[i] + self.fine.get(i + 1).unwrap_or(&0.0);
            (after + 1e-7) / (before + 1e-7)
        };
        let best = (a..b).max_by(|&x, &y| rise(x).total_cmp(&rise(y)));
        // Sans hausse nette, la trame reste la meilleure estimation.
        best.filter(|i| rise(*i) > 2.0)
            .map_or_else(|| self.ms(t), |i| ((i * FINE) as f32 / self.rate * 1000.0).round() as u32)
    }

    /// Premier temps de mesure : celui où les graves frappent et où l'accord change.
    fn downbeat(&self, beats: &[usize], groups: &[[f32; 3]]) -> u8 {
        let mut score = [0f32; 4];
        let step = LONG / HOP / 2;
        for (i, b) in beats.iter().enumerate() {
            let near = &groups[b.saturating_sub(1)..(b + 2).min(groups.len())];
            score[i % 4] += near.iter().map(|g| g[0]).fold(0f32, f32::max) * 2.0;
            let c = |d: isize| (*b / step).checked_add_signed(d).and_then(|k| self.chromas.get(k));
            if let (Some(p), Some(n)) = (c(-2), c(1)) {
                score[i % 4] += 0.3 * (1.0 - cosine(p, n));
            }
        }
        (0..4).max_by(|&a, &b| score[a].total_cmp(&score[b])).unwrap_or(0) as u8
    }

    fn sections(&self, beats: &[u32], downbeat: u8) -> Vec<Section> {
        const DIM: usize = 21;
        /// Pas d'une demi-seconde ; chaque côté d'une frontière est jugé sur huit secondes.
        const SIDE: usize = 16;
        let fps = self.rate / HOP as f32;
        let step = (fps / 2.0).round() as usize;
        let mut rows: Vec<[f32; DIM]> = self
            .frames
            .chunks(step)
            .enumerate()
            .map(|(i, f)| {
                let mut r = [0f32; DIM];
                for x in f {
                    for (b, v) in x.iter().enumerate() {
                        r[b / 4] += v / (4 * f.len()) as f32;
                    }
                }
                let c = i * step / (LONG / HOP / 2);
                let mut notes = [0f32; 12];
                for x in self.chromas.iter().skip(c).take((step / (LONG / HOP / 2)).max(1)) {
                    notes.iter_mut().zip(x).for_each(|(a, b)| *a += b);
                }
                let len = notes.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
                r[8..20].iter_mut().zip(notes).for_each(|(a, v)| *a = v / len * 0.35);
                let e = self.amps[i * step..].iter().take(f.len()).flatten().map(|a| a * a).sum::<f32>();
                r[20] = 10.0 * (e / f.len() as f32).max(1e-9).log10();
                r
            })
            .collect();
        let loud: Vec<f32> = rows.iter().map(|r| r[20]).collect();
        // Le volume compte autant qu'une grosse différence de timbre : 12 dB valent 1.
        rows.iter_mut().for_each(|r| r[20] = r[20].max(-60.0) / 12.0);

        let n = rows.len();
        let mean = |a: usize, b: usize| -> [f32; DIM] {
            let mut m = [0f32; DIM];
            rows[a..b].iter().for_each(|r| m.iter_mut().zip(r).for_each(|(x, y)| *x += y));
            m.map(|v| v / (b - a).max(1) as f32)
        };
        let gap = |a: &[f32; DIM], b: &[f32; DIM]| -> f32 {
            a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum::<f32>().sqrt()
        };
        let news: Vec<f32> = (0..n)
            .map(|t| {
                if t < 8 || t + 8 > n {
                    return 0.0;
                }
                gap(&mean(t.saturating_sub(SIDE), t), &mean(t, (t + SIDE).min(n)))
            })
            .collect();
        let avg = news.iter().sum::<f32>() / n.max(1) as f32;
        let dev = (news.iter().map(|v| (v - avg).powi(2)).sum::<f32>() / n.max(1) as f32).sqrt();
        let mut cuts = vec![0usize];
        for t in 1..n {
            let near = &news[t.saturating_sub(12)..(t + 13).min(n)];
            let top = news[t] > (avg + dev * 0.4).max(0.22) && near.iter().all(|v| *v <= news[t]);
            if top && t - cuts[cuts.len() - 1] >= 12 {
                cuts.push(t);
            }
        }
        cuts.push(n);

        let parts: Vec<(usize, usize)> = cuts.windows(2).map(|w| (w[0], w[1])).collect();
        let means: Vec<[f32; DIM]> = parts.iter().map(|(a, b)| mean(*a, *b)).collect();
        let level: Vec<f32> =
            parts.iter().map(|(a, b)| loud[*a..*b].iter().sum::<f32>() / (b - a).max(1) as f32).collect();
        let top = level.iter().copied().fold(f32::MIN, f32::max);
        let low = level.iter().copied().fold(f32::MAX, f32::min).max(top - 24.0);
        // Un morceau égal du début à la fin n'a pas de passage calme.
        let range = (top - low).max(5.0);
        let share = |v: f32| (1.0 - (top - v) / range).clamp(0.0, 1.0);

        let mut kinds: Vec<usize> = Vec::new();
        let mut out = Vec::new();
        for (i, (a, b)) in parts.iter().enumerate() {
            let group = kinds.iter().position(|k| gap(&means[*k], &means[i]) < 0.30).unwrap_or_else(|| {
                kinds.push(i);
                kinds.len() - 1
            });
            let here = share(level[i]);
            let next = level.get(i + 1).map(|v| share(*v));
            let before = i.checked_sub(1).map(|p| share(level[p]));
            let third = ((b - a) / 3).max(1);
            let climb = loud[b - third..*b].iter().sum::<f32>() / third as f32
                - loud[*a..a + third].iter().sum::<f32>() / third as f32;
            let mood = if here > 0.72 {
                Mood::Full
            } else if next.is_some_and(|n| n > here + 0.15) && (climb > 3.0 || here > 0.35) {
                Mood::Rise
            } else if here < 0.40 {
                Mood::Calm
            } else if before.is_some_and(|p| p > here + 0.1) {
                Mood::Release
            } else if next.is_some_and(|n| n > here) {
                Mood::Rise
            } else {
                Mood::Calm
            };
            let raw = (*a * step) as f32 / fps * 1000.0;
            out.push(Section {
                start_ms: if i == 0 { 0 } else { snap(raw as u32, beats, downbeat) },
                mood,
                group: group.min(255) as u8,
                level: (here * 255.0) as u8,
                trust: 0,
            });
        }
        out.dedup_by_key(|s| s.start_ms);
        out
    }

    fn wave(&self, top: f32) -> Vec<[u8; 3]> {
        let fps = self.rate / HOP as f32;
        let n = (self.amps.len() as f32 / fps * WAVE_RATE).ceil() as usize;
        (0..n)
            .map(|i| {
                let a = (i as f32 / WAVE_RATE * fps) as usize;
                let b =
                    (((i + 1) as f32 / WAVE_RATE * fps) as usize).clamp(a + 1, self.amps.len().max(a + 1));
                std::array::from_fn(|g| {
                    let m = self.amps.get(a..b).unwrap_or(&[]).iter().map(|v| v[g]).fold(0f32, f32::max);
                    (m / top * 255.0).round() as u8
                })
            })
            .collect()
    }

    /// Empreinte grossière du son. Elle ne dépend que de lui.
    fn seed(&self, notes: &[f32; 12]) -> u64 {
        let top = notes.iter().copied().fold(1e-9, f32::max);
        let n = self.frames.len() as f32;
        let color = (0..BINS).map(|b| (self.frames.iter().map(|f| f[b]).sum::<f32>() / n * 32.0) as u8);
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for v in notes.iter().map(|c| (c / top * 16.0) as u8).chain(color) {
            h = (h ^ u64::from(v)).wrapping_mul(0x0100_0000_01b3);
        }
        h ^ h >> 29
    }
}

/// Accord entre une grille et la batterie, au-delà du hasard : 0 pour une grille quelconque, 1 si tout
/// tombe sur un temps ou un demi-temps.
fn fit(beats: &[u32], drums: &[u32]) -> f32 {
    const NEAR: f32 = 24.0;
    let [first, .., last] = beats else { return 0.0 };
    if drums.len() < 8 {
        return 0.0;
    }
    let period = (last - first) as f32 / (beats.len() - 1) as f32;
    let (mut whole, mut half, mut seen) = (0f32, 0f32, 0f32);
    for d in drums {
        let i = beats.partition_point(|b| b <= d);
        let (Some(a), Some(b)) = (i.checked_sub(1).map(|i| beats[i]), beats.get(i)) else { continue };
        seen += 1.0;
        let (after, before) = ((d - a) as f32, (b - d) as f32);
        let to_beat = after.min(before);
        whole += f32::from(to_beat < NEAR);
        half += f32::from(to_beat < NEAR || (after - before).abs() * 0.5 < NEAR);
    }
    let above = |n: f32, step: f32| {
        let chance = (2.0 * NEAR / step).min(0.95);
        (n / seen.max(1.0) - chance) / (1.0 - chance)
    };
    above(half, period * 0.5) * 0.6 + above(whole, period) * 0.4
}

/// Rang du premier élément qui ne vérifie plus `ok`, dans une suite triée.
fn search(n: usize, ok: impl Fn(usize) -> bool) -> usize {
    let (mut a, mut b) = (0, n);
    while a < b {
        let m = (a + b) / 2;
        if ok(m) { a = m + 1 } else { b = m }
    }
    a
}

/// Début de mesure le plus proche, s'il est à moins de deux secondes.
fn snap(ms: u32, beats: &[u32], downbeat: u8) -> u32 {
    let bars = beats.iter().skip(usize::from(downbeat)).step_by(4);
    bars.min_by_key(|b| b.abs_diff(ms)).copied().filter(|b| b.abs_diff(ms) < 2000).unwrap_or(ms)
}

fn cosine(a: &[f32; 12], b: &[f32; 12]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let len = |v: &[f32; 12]| v.iter().map(|x| x * x).sum::<f32>().sqrt();
    dot / (len(a) * len(b)).max(1e-9)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    /// Batterie à `bpm` ; `level` donne la force à chaque instant ; `root` : fréquence de l'accord.
    fn song(bpm: f32, secs: f32, root: f32, level: impl Fn(f32) -> f32) -> Vec<f32> {
        let mut seed = 7u32;
        let beat = 60.0 / bpm;
        (0..(secs * RATE) as usize)
            .map(|i| {
                let t = i as f32 / RATE;
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let n = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
                let p = t % beat;
                let first = ((t / beat) as usize).is_multiple_of(4);
                let kick = (p * 55.0 * TAU).sin() * (-p * 20.0).exp() * if first { 0.8 } else { 0.35 };
                let hat = n * (-p * 80.0).exp() * 0.25;
                let chord: f32 =
                    [1.0, 1.2599, 1.4983].iter().map(|k| (t * root * k * TAU).sin()).sum::<f32>() * 0.08;
                (kick + hat + chord) * level(t)
            })
            .collect()
    }

    fn map(x: &[f32]) -> TrackMap {
        let mut b = Builder::new(RATE);
        x.chunks(4000).for_each(|c| b.push(c, &[]));
        b.finish(None).unwrap()
    }

    #[test]
    fn beats_bars_and_onsets_are_in_place() {
        for bpm in [90.0, 120.0, 150.0] {
            let m = map(&song(bpm, 30.0, 261.63, |_| 1.0));
            assert!((m.bpm - bpm).abs() < 1.0, "{bpm} → {}", m.bpm);
            assert!(m.on_beat(), "{}", m.steady);
            let beat = 60_000.0 / bpm;
            let off = |ms: u32| {
                let r = ms as f32 % beat;
                r.min(beat - r)
            };
            let inside = &m.beats_ms[1..m.beats_ms.len() - 1];
            let worst = inside.iter().map(|b| off(*b)).fold(0f32, f32::max);
            assert!(worst < 22.0, "temps à {worst} ms près");
            let low: Vec<_> = m.onsets.iter().filter(|o| o.band == 0 && o.ms > 100).collect();
            let near = low.iter().filter(|o| off(o.ms) <= 10.0).count();
            assert!(near * 10 >= low.len() * 9, "{near} attaques sur {} à 10 ms près", low.len());
            assert!(low.len() as f32 >= 28_000.0 / beat, "{}", low.len());
            // Premier temps : là où la grosse caisse frappe le plus fort.
            let first = m.beats_ms[usize::from(m.downbeat)] as f32 / beat;
            assert_eq!(first.round() as usize % 4, 0, "{bpm} : {first}");
        }
    }

    /// Une batterie complète : grosse caisse, caisse claire et charleston aux instants donnés.
    fn kit(secs: f32, kicks: &[f32], snares: &[f32], hats: &[f32]) -> Vec<f32> {
        let mut seed = 7u32;
        let mut out: Vec<f32> =
            (0..(secs * RATE) as usize).map(|i| (i as f32 / RATE * 220.0 * TAU).sin() * 0.03).collect();
        let mut noise = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            seed as f32 / u32::MAX as f32 * 2.0 - 1.0
        };
        // Un vrai enregistrement n'est jamais tout à fait muet.
        out.iter_mut().for_each(|x| *x += noise() * 0.006);
        let mut add = |at: &[f32], sound: &mut dyn FnMut(f32) -> f32| {
            for s in at {
                let from = (s * RATE) as usize;
                for i in 0..(0.3 * RATE) as usize {
                    if let Some(x) = out.get_mut(from + i) {
                        *x += sound(i as f32 / RATE);
                    }
                }
            }
        };
        add(kicks, &mut |t| {
            let click = (t * 2600.0 * TAU).sin() * (-t * 400.0).exp() * 0.25;
            (t * 55.0 * TAU).sin() * (-t * 18.0).exp() * 0.75 + click
        });
        add(snares, &mut |t| {
            (t * 210.0 * TAU).sin() * (-t * 22.0).exp() * 0.35 + noise() * (-t * 16.0).exp() * 0.35
        });
        let (mut a, mut b) = (0.0, 0.0);
        add(hats, &mut |t| {
            // Un bruit privé de ses graves.
            let n = noise();
            let high = n - 2.0 * a + b;
            (b, a) = (a, n);
            high * (-t * 70.0).exp() * 0.07
        });
        out
    }

    #[test]
    fn each_drum_is_told_apart() {
        let every = |from: f32, step: f32| {
            (0..).map(move |i| from + i as f32 * step).take_while(|t| *t < 29.0).collect::<Vec<_>>()
        };
        let (kicks, snares, hats) = (every(1.0, 1.0), every(1.5, 1.0), every(1.25, 0.5));
        let m = map(&kit(30.0, &kicks, &snares, &hats));
        for (pulse, played) in [(Pulse::Kick, &kicks), (Pulse::Snare, &snares), (Pulse::Hat, &hats)] {
            let found = &m.hits[pulse.kinds()[0]];
            let near = |t: f32, list: &[u32]| list.iter().any(|h| (*h as f32 - t * 1000.0).abs() < 35.0);
            let seen = played.iter().filter(|t| near(**t, found)).count();
            let true_ =
                found.iter().filter(|h| played.iter().any(|t| (**h as f32 - t * 1000.0).abs() < 35.0));
            let (true_, all) = (true_.count(), found.len());
            assert!(seen * 10 >= played.len() * 9, "{pulse:?} : {seen} entendues sur {}", played.len());
            assert!(true_ * 10 >= all * 8, "{pulse:?} : {true_} justes sur {all}");
        }
        // La batterie réunit les deux, et le choix automatique suit la musique.
        assert!((m.rate(Pulse::Drums) - 115.0).abs() < 12.0, "{}", m.rate(Pulse::Drums));
        let on = m
            .auto
            .iter()
            .filter(|h| kicks.iter().chain(&snares).any(|t| (h.0 as f32 - t * 1000.0).abs() < 35.0));
        assert!(on.count() * 10 >= m.auto.len() * 9 && m.auto.len() > 25, "{}", m.auto.len());
    }

    #[test]
    fn strikes_and_accents_are_read_from_the_lists() {
        let mut m = TrackMap { duration_ms: 60_000, ..Default::default() };
        m.beats_ms = (0..120).map(|i| i * 500).collect();
        m.hits[crate::hits::SNARE] = vec![2000, 4000, 9000];
        m.hits[crate::hits::DROP] = vec![5000];
        m.auto = vec![(1000, Pulse::Kick.index() as u8), (3000, Pulse::Drop.index() as u8)];
        let s = m.strike(Pulse::Snare, 4.5);
        assert_eq!((s.count, s.from), (2, Pulse::Snare));
        assert!((s.since - 0.5).abs() < 1e-3 && (s.phase - 0.1).abs() < 1e-3);
        assert!(m.strike(Pulse::Snare, 1.0).since > 100.0, "rien n'a encore frappé");
        assert_eq!(
            (m.strike(Pulse::Auto, 1.2).from, m.strike(Pulse::Auto, 3.5).from),
            (Pulse::Kick, Pulse::Drop)
        );
        // Un drop passe avant le reste, sauf si l'on suit un instrument sans graves.
        assert_eq!(m.accent(Pulse::Beat, 3.2, 8.0), Some(5.0));
        assert_eq!(m.accent(Pulse::Snare, 3.2, 8.0), Some(4.0));
        assert_eq!(m.accent(Pulse::Beat, 5.2, 8.0), Some(5.5));
        assert_eq!(m.accent(Pulse::Snare, 5.2, 8.0), None);
        assert_eq!(m.rate(Pulse::Snare), 3.0);
    }

    #[test]
    fn a_track_built_on_drops_is_followed_by_its_drops() {
        // Graves coupés puis lâchés toutes les deux secondes, sur un fond aigu continu.
        let x: Vec<f32> = (0..(40.0 * RATE) as usize)
            .map(|i| {
                let t = i as f32 / RATE;
                let deep = if t % 2.0 < 1.2 { (t * 58.0 * TAU).sin() * 0.7 } else { 0.0 };
                deep + (t * 880.0 * TAU).sin() * 0.12
            })
            .collect();
        let m = map(&x);
        let drops = &m.hits[crate::hits::DROP];
        let near = drops.iter().filter(|d| (**d + 100) % 2000 < 200).count();
        assert!(drops.len() >= 15 && near * 10 >= drops.len() * 9, "{drops:?}");
        let tag = Pulse::Drop.index() as u8;
        assert!(m.auto.iter().filter(|h| h.1 == tag).count() * 2 > m.auto.len(), "{:?}", m.auto);
    }

    #[test]
    fn sections_follow_the_energy() {
        let m = map(&song(120.0, 80.0, 220.0, |t| {
            if t < 20.0 {
                0.06
            } else if t < 40.0 {
                0.06 + (t - 20.0) * 0.022
            } else if t < 64.0 {
                1.0
            } else {
                0.05
            }
        }));
        let at = |s: f64| m.at(s).mood;
        assert_eq!(at(8.0), Mood::Calm, "{:?}", m.sections);
        assert_eq!(at(50.0), Mood::Full, "{:?}", m.sections);
        assert_ne!(at(72.0), Mood::Full, "{:?}", m.sections);
        assert!(m.sections.iter().any(|s| s.start_ms.abs_diff(64_000) < 2500), "{:?}", m.sections);
        let x = m.at(63.0);
        assert!(x.next_in < 4.0 && x.next.is_some(), "{x:?}");
        // Sans contraste, tout le morceau est d'un seul tenant et « plein ».
        let flat = map(&song(120.0, 40.0, 220.0, |_| 1.0));
        assert!(flat.sections.iter().all(|s| s.mood == Mood::Full), "{:?}", flat.sections);
    }

    #[test]
    fn same_sound_same_seed_and_key() {
        let x = song(100.0, 20.0, 261.63, |_| 1.0);
        let (a, b) = (map(&x), map(&x));
        assert_eq!(a, b);
        assert_eq!(tonal::key_name(a.key), "Do majeur");
        assert_ne!(a.seed, map(&song(100.0, 20.0, 311.0, |_| 1.0)).seed);
        assert_eq!(a.wave.len(), 400);
        assert!((a.duration_ms as i32 - 20_000).abs() < 5);
    }

    #[test]
    fn silence_and_scraps_have_no_map() {
        let none = |x: &[f32]| {
            let mut b = Builder::new(RATE);
            b.push(x, &[]);
            b.finish(None).is_none()
        };
        assert!(none(&[]) && none(&[0.5; 3000]) && none(&vec![0.0; 200_000]));
        assert!(!none(
            &vec![f32::NAN; 10].into_iter().chain(song(120.0, 5.0, 220.0, |_| 1.0)).collect::<Vec<_>>()
        ));
        assert_eq!(TrackMap::default().at(12.0), Moment::default());
        assert!(TrackMap::default().nearest_beat(3.0).is_none());
        let m = TrackMap { beats_ms: vec![500, 1000, 1500], ..Default::default() };
        assert_eq!(
            (m.nearest_beat(0.0), m.nearest_beat(1.2), m.nearest_beat(9.0)),
            (Some(0.5), Some(1.0), Some(1.5))
        );
    }

    #[test]
    fn low_strikes_a_drop_and_a_build_are_marked() {
        // Batterie à 120, douce puis pleine à partir de la trentième seconde.
        let m =
            map(&song(
                120.0,
                60.0,
                261.63,
                |t| if t < 30.0 { 0.05 + 0.05 * (t / 30.0).powi(4) } else { 1.0 },
            ));
        let drop = m.events.iter().find(|e| e.kind == crate::events::Kind::Drop).unwrap();
        assert!(drop.ms.abs_diff(30_000) < 60, "{drop:?}");
        assert!(m.feel(29.5).tension > 0.5 && m.feel(30.3).impact > 0.6 && m.feel(50.0).impact < 0.01);
        assert!(m.feel(45.0).swell > 0.8 && m.feel(10.0).swell < 0.3);
        // Un coup de basse par temps, à dix millisecondes près.
        let full: Vec<_> = m.lows.iter().filter(|l| l.0 > 30_100 && l.0 < 59_500).collect();
        let near = full.iter().filter(|l| (l.0 + 10) % 500 < 20).count();
        assert!(near * 10 >= full.len() * 9 && full.len() >= 28, "{near} sur {}", full.len());
        let (count, since, force) = m.low(40.1);
        assert!(count > 0 && since < 0.12 && force > 0.2, "{count} {since} {force}");
        assert!(m.sections.iter().all(|s| f32::from(s.trust) > SURE * 255.0), "{:?}", m.sections);
    }
}
