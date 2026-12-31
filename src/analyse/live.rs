//! Description de l'instant présent, calculée sur son propre fil.

use crate::bands::{self, Bands};
use crate::events::Feel;
use crate::hits::{ACCENT, BASS, DROP, GAPS, HAT, KICK, KINDS, Pulse, SNARE, TUNE};
use crate::map::TrackMap;
use crate::spectrum::{Spectrum, amplitude};
use crate::style::Style;
use crate::tonal::{self, ChromaMap};
use crate::voice::{self, Voice};
use crate::{BANDS, rhythm};
use bytemuck::{Pod, Zeroable};

/// Trames gardées en mémoire : la plus longue fenêtre.
const PAST: usize = 8192;
/// Cadence de la courbe d'attaques servant au tempo, et sa durée en valeurs (8 s).
const PULSE_RATE: f32 = 90.0;
const PULSES: usize = 720;
/// Première bande du spectre affiché pour les médiums et les aigus.
const MIDS: usize = 28;
const HIGHS: usize = 50;

/// Ce que reçoit une animation à chaque image. Que des nombres de 32 bits : se copie tel quel.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct SoundFrame {
    /// Spectre lissé, 0 à 1, bandes logarithmiques de 35 Hz à 16 kHz.
    pub bands: [f32; BANDS],
    pub peaks: [f32; BANDS],
    /// Forme d'onde récente, gauche et droite.
    pub wave: [[f32; 2]; 1024],
    pub rms: [f32; 2],
    pub bass: f32,
    pub energy: f32,
    /// 1 au moment d'une frappe suivie, puis décroît vers 0.
    pub beat: f32,
    pub beat_count: u32,
    /// Secondes depuis cette frappe, et sa source : un rang dans `Pulse::ALL`.
    pub since: f32,
    pub source: u32,
    /// Élan donné par un drop : 1, puis décroît en une à deux secondes.
    pub surge: f32,
    /// Dernier coup de basse : 1, puis décroît ; son rang, les secondes depuis lui, sa force de 0 à 1.
    pub low: f32,
    pub low_count: u32,
    pub low_since: f32,
    pub low_force: f32,
    /// Montée, drop, pause, contretemps, souffle du morceau et voix.
    pub feel: Feel,
    /// Style du morceau : un rang dans `Style::ALL`.
    pub style: u32,
    /// Frappes de chaque sorte (`hits`) : 1, puis décroît.
    pub hits: [f32; KINDS],
    pub hit_count: [u32; KINDS],
    /// Énergies exactes de l'instant : elles s'additionnent d'un niveau à l'autre.
    pub energies: Bands,
    /// Niveaux lissés de 0 à 1 (décibels) : graves, médiums, aigus. Ne s'additionnent pas.
    pub level1: [f32; 3],
    /// Idem, du sub-bass à la brillance.
    pub level2: [f32; 7],
    /// Attaques dans les graves, les médiums et les aigus : 1, puis décroît.
    pub onsets: [f32; 3],
    pub onset_count: [u32; 3],
    /// Force de chaque note, la plus forte à 1.
    pub chroma: [f32; 12],
    /// 0 à 11 en majeur, 12 à 23 en mineur, −1 si inconnue.
    pub key: i32,
    /// Couleur du son, de 0 à 1 : sombre à brillant.
    pub centroid: f32,
    /// De concentré à étalé.
    pub spread: f32,
    /// Fréquence sous laquelle tient 85 % du son, sur la même échelle que `centroid`.
    pub rolloff: f32,
    /// Nouveauté d'un instant à l'autre.
    pub flux: f32,
    /// De la note pure (0) au bruit (1).
    pub noise: f32,
    /// Passages par zéro : bas pour une voix, haut pour des cymbales.
    pub crossings: f32,
    pub bpm: f32,
    /// Confiance dans le tempo, de 0 à 1.
    pub steady: f32,
}

impl Default for SoundFrame {
    fn default() -> Self {
        Self { key: -1, ..Zeroable::zeroed() }
    }
}

impl SoundFrame {
    /// Choisit la frappe que suivent les animations. Avec la carte du morceau, elle est connue et non
    /// devinée ; sans elle, l'écoute en direct suffit. `style` : choisi à la main, sinon celui du morceau.
    pub fn follow(&mut self, pulse: Pulse, style: Option<Style>, map: Option<(&TrackMap, f64)>) {
        let style = style.or(map.map(|(m, _)| m.style)).unwrap_or_default();
        self.style = style as u32;
        const KINDS_OF: [Pulse; KINDS] =
            [Pulse::Kick, Pulse::Snare, Pulse::Hat, Pulse::Bass, Pulse::Tune, Pulse::Drop, Pulse::Accent];
        let fall = |since: f32| (-since * 5.0).exp();
        let since = |v: f32| -v.max(0.006).ln() / 5.0;
        let mut drop = since(self.hits[DROP]);
        if let Some((m, secs)) = map {
            for (k, p) in KINDS_OF.into_iter().enumerate() {
                let s = m.strike(p, secs);
                (self.hits[k], self.hit_count[k]) = (fall(s.since), s.count);
            }
            drop = m.strike(Pulse::Drop, secs).since;
            self.feel = m.feel(secs);
            let (count, since, force) = m.low(secs);
            (self.low, self.low_count, self.low_since, self.low_force) = (fall(since), count, since, force);
            // Une grille incertaine ne sert pas : l'écoute en direct fait mieux.
            if m.on_beat() || !matches!(pulse, Pulse::Beat) {
                let s = m.strike(pulse, secs);
                let up = if s.count > 0 { style.envelope(s.since) } else { 0.0 };
                (self.beat, self.beat_count, self.since) = (up, s.count, s.since.min(60.0));
                self.source = s.from.index();
            }
        } else if let [first, rest @ ..] = pulse.kinds() {
            let near = rest.iter().fold(*first, |a, b| if self.hits[*b] > self.hits[a] { *b } else { a });
            self.beat = self.hits[near];
            self.beat_count = pulse.kinds().iter().fold(0u32, |n, k| n.wrapping_add(self.hit_count[*k]));
            (self.since, self.source) = (since(self.beat), pulse.index());
        } else {
            (self.since, self.source) = (since(self.beat), Pulse::Beat.index());
        }
        if map.is_none() {
            self.feel.impact = (-drop * 1.1).exp();
        }
        self.surge = if matches!(pulse, Pulse::Auto | Pulse::Drop) { (-drop * 1.7).exp() } else { 0.0 };
    }

    /// Bande de niveau 1 la plus présente.
    pub fn dominant(&self) -> usize {
        (0..3).max_by(|&a, &b| self.level1[a].total_cmp(&self.level1[b])).unwrap_or(0)
    }
}

pub struct Extractor {
    spectra: [Spectrum; 4],
    past: Vec<[f32; 2]>,
    /// Vrai pour que les animations n'entendent que les instruments.
    pub skip_voice: bool,
    voice: Option<(f32, Voice)>,
    side: Spectrum,
    side_past: Vec<f32>,
    voice_in: f32,
    /// Part laissée aux instruments, par bande du spectre affiché puis par bande d'énergie.
    keep: [f32; BANDS],
    keep_energies: [f32; 9],
    /// Reste d'une réduction de cadence en cours.
    acc: ([f32; 2], usize),
    chroma: Option<(f32, ChromaMap)>,
    long_chroma: [f32; 12],
    /// Spectre brut des dernières passes, pour mesurer les attaques sur 20 ms.
    raws: [[f32; BANDS]; 4],
    turn: usize,
    flux_mean: [f32; 3],
    flux_dev: [f32; 3],
    since: [f32; 3],
    /// Moyenne, écart et durée depuis la dernière frappe, par sorte.
    struck: [[f32; 3]; KINDS],
    low_avg: f32,
    bass_avg: f32,
    last_beat: f32,
    pulses: [f32; PULSES],
    line: [f32; PULSES],
    centered: [f32; PULSES],
    pulse_at: usize,
    pulse_time: f32,
    pulse_peak: f32,
    tempo_in: f32,
    pub frame: SoundFrame,
}

impl Default for Extractor {
    fn default() -> Self {
        Self {
            spectra: [Spectrum::new(PAST), Spectrum::new(4096), Spectrum::new(2048), Spectrum::new(1024)],
            past: vec![[0.0; 2]; PAST],
            skip_voice: true,
            voice: None,
            side: Spectrum::new(PAST),
            side_past: vec![0.0; PAST],
            voice_in: 0.0,
            keep: [1.0; BANDS],
            keep_energies: [1.0; 9],
            acc: ([0.0; 2], 0),
            chroma: None,
            long_chroma: [0.0; 12],
            raws: [[0.0; BANDS]; 4],
            turn: 0,
            flux_mean: [0.02; 3],
            flux_dev: [0.02; 3],
            since: [1.0; 3],
            struck: [[0.02, 0.02, 1.0]; KINDS],
            low_avg: 0.0,
            bass_avg: 0.0,
            last_beat: 1.0,
            pulses: [0.0; PULSES],
            line: [0.0; PULSES],
            centered: [0.0; PULSES],
            pulse_at: 0,
            pulse_time: 0.0,
            pulse_peak: 0.0,
            tempo_in: 0.0,
            frame: SoundFrame::default(),
        }
    }
}

impl Extractor {
    /// Ajoute du son. Au-delà de 64 kHz, la cadence est réduite : la finesse dans les graves
    /// reste la même quel que soit le fichier.
    pub fn push(&mut self, stereo: &[[f32; 2]], rate: f32) {
        let factor = reduction(rate);
        let kept = (stereo.len() + self.acc.1) / factor;
        if kept < PAST {
            self.past.copy_within(kept.., 0);
        }
        // Un bloc plus long que la mémoire ne garde que sa fin.
        let mut at = PAST as isize - kept as isize;
        for f in stereo {
            for (a, v) in self.acc.0.iter_mut().zip(f) {
                *a += if v.is_finite() { *v } else { 0.0 };
            }
            self.acc.1 += 1;
            if self.acc.1 == factor {
                if let Some(p) = usize::try_from(at).ok().and_then(|i| self.past.get_mut(i)) {
                    *p = self.acc.0.map(|v| v / factor as f32);
                }
                at += 1;
                self.acc = ([0.0; 2], 0);
            }
        }
    }

    /// Oublie le son reçu : lecture arrêtée ou déplacée.
    pub fn silence(&mut self) {
        self.past.fill([0.0; 2]);
    }

    /// Analyse les dernières trames. `dt` : durée depuis l'appel précédent.
    pub fn update(&mut self, rate: f32, dt: f32) -> &SoundFrame {
        let rate = rate / reduction(rate) as f32;
        for s in &mut self.spectra {
            let n = s.size();
            s.compute(&self.past[PAST - n..]);
        }
        self.sung(rate, dt);
        let raw = self.spectrum(rate, dt);
        self.loudness(rate, dt);
        self.color(rate);
        self.attacks(&raw, dt);
        self.notes(rate, dt);
        self.pulse(dt);
        &self.frame
    }

    /// Cherche la voix, et ce qu'il faut lui retirer dans chaque bande.
    fn sung(&mut self, rate: f32, dt: f32) {
        if self.voice.as_ref().is_none_or(|(r, _)| *r != rate) {
            self.voice = Some((rate, Voice::new(PAST, rate)));
        }
        self.voice_in += dt;
        let Some((_, v)) = self.voice.as_mut().filter(|_| self.voice_in >= voice::EVERY) else { return };
        let dt = std::mem::take(&mut self.voice_in);
        self.side_past.iter_mut().zip(&self.past).for_each(|(s, p)| *s = (p[0] - p[1]) * 0.5);
        self.side.compute_mono(&self.side_past);
        let (mid, side) = (&self.spectra[0].power, &self.side.power);
        let presence = v.hear(mid, side, dt);
        self.frame.feel.voice = presence;
        let step = rate / PAST as f32;
        let part = |a: f32, b: f32| {
            let (m, s) = (bands::energy(mid, step, a, b), bands::energy(side, step, a, b));
            1.0 - voice::reach((a * b).sqrt()) * presence * (1.0 - s / m.max(1e-12)).clamp(0.0, 1.0)
        };
        if self.skip_voice {
            self.keep = std::array::from_fn(|i| part(edge(i), edge(i + 1)));
            self.keep_energies = std::array::from_fn(|i| part(bands::EDGES[i], bands::EDGES[i + 1]));
        } else {
            (self.keep, self.keep_energies) = ([1.0; BANDS], [1.0; 9]);
        }
    }

    /// Spectre affiché. Fenêtre longue dans les graves, courte dans les aigus : chaque zone a la
    /// finesse ou la rapidité qui lui convient.
    fn spectrum(&mut self, rate: f32, dt: f32) -> [f32; BANDS] {
        let f = &mut self.frame;
        let fall = (-dt * 7.0).exp();
        let mut raw = [0f32; BANDS];
        for (i, r) in raw.iter_mut().enumerate() {
            // Un bruit monte de 3 dB par case quand la fenêtre raccourcit de moitié.
            let (s, noise) = match edge(i) {
                ..400.0 => (&self.spectra[1], 0.0),
                ..2500.0 => (&self.spectra[2], -1.5),
                _ => (&self.spectra[3], -3.0),
            };
            let last = s.power.len() as f32 - 2.0;
            let bin = |hz: f32| (hz / rate * s.size() as f32).clamp(1.0, last) as usize;
            let (lo, hi) = (bin(edge(i)), bin(edge(i + 1)));
            let top = s.power[lo..=hi.max(lo)].iter().copied().fold(0f32, f32::max);
            // −70 à −5 dB ramenés sur 0 à 1, avec une pente qui compense la chute des aigus.
            let db =
                20.0 * (amplitude(top) * self.keep[i].sqrt()).max(1e-7).log10() + noise + i as f32 * 0.25;
            *r = ((db + 70.0) / 65.0).clamp(0.0, 1.0);
            f.bands[i] = r.max(f.bands[i] * fall);
            f.peaks[i] = f.bands[i].max(f.peaks[i] - dt * 0.35);
        }
        f.bass = f.bands[..12].iter().sum::<f32>() / 12.0;
        f.energy = f.bands.iter().sum::<f32>() / BANDS as f32;
        raw
    }

    fn loudness(&mut self, rate: f32, dt: f32) {
        let f = &mut self.frame;
        let n = f.wave.len();
        f.wave.copy_from_slice(&self.past[PAST - n..]);
        let recent = &self.past[PAST - 2048..];
        for c in 0..2 {
            f.rms[c] = (recent.iter().map(|s| s[c] * s[c]).sum::<f32>() / recent.len() as f32).sqrt();
        }
        for (i, e) in f.energies.0.iter_mut().enumerate() {
            let s = &self.spectra[[1, 1, 1, 2, 2, 2, 2, 3, 3][i]];
            let step = rate / s.size() as f32;
            *e = bands::energy(&s.power, step, bands::EDGES[i], bands::EDGES[i + 1]) * self.keep_energies[i];
        }
        let fall = (-dt * 6.0).exp();
        // Les aigus portent moins d'énergie : la pente les ramène à la hauteur des graves.
        let level = |e: f32, lift: f32| ((10.0 * e.max(1e-9).log10() + 52.0 + lift) / 46.0).clamp(0.0, 1.0);
        for (l, (e, lift)) in f.level1.iter_mut().zip(f.energies.level1().into_iter().zip([0.0, 6.0, 14.0])) {
            *l = level(e, lift).max(*l * fall);
        }
        let lifts = [2.0, 0.0, 5.0, 6.0, 11.0, 16.0, 15.0];
        for (l, (e, lift)) in f.level2.iter_mut().zip(f.energies.level2().into_iter().zip(lifts)) {
            *l = level(e, lift).max(*l * fall);
        }
    }

    fn color(&mut self, rate: f32) {
        let s = &self.spectra[2];
        let step = rate / s.size() as f32;
        let last = ((16_000.0 / step) as usize).min(s.power.len() - 1);
        let first = ((35.0 / step) as usize).max(1);
        let place = |k: usize| ((k as f32 * step / 35.0).ln() / (16_000f32 / 35.0).ln()).clamp(0.0, 1.0);
        let (mut sum, mut at, mut sq, mut logs) = (0f32, 0f32, 0f32, 0f32);
        for k in first..=last {
            let a = s.power[k].sqrt();
            sum += a;
            at += a * place(k);
            sq += a * place(k) * place(k);
            logs += (a + 1e-9).ln();
        }
        let f = &mut self.frame;
        if sum < 1e-4 {
            (f.centroid, f.spread, f.rolloff, f.noise) = (0.0, 0.0, 0.0, 0.0);
        } else {
            let c = at / sum;
            f.centroid = c;
            f.spread = ((sq / sum - c * c).max(0.0).sqrt() * 3.0).min(1.0);
            let n = (last - first + 1) as f32;
            f.noise = ((logs / n).exp() / (sum / n)).clamp(0.0, 1.0);
            let total: f32 = s.power[first..=last].iter().sum();
            let mut seen = 0.0;
            f.rolloff = (first..=last)
                .find(|k| {
                    seen += s.power[*k];
                    seen >= total * 0.85
                })
                .map_or(0.0, place);
        }
        let x = &self.past[PAST - 1024..];
        let signs = x.windows(2).filter(|w| (w[0][0] + w[0][1] >= 0.0) != (w[1][0] + w[1][1] >= 0.0)).count();
        f.crossings = (signs as f32 / 512.0).min(1.0);
    }

    fn attacks(&mut self, raw: &[f32; BANDS], dt: f32) {
        // Comparaison avec la plus ancienne des quatre passes précédentes, environ 20 ms avant.
        let old = self.raws[self.turn];
        self.raws[self.turn] = *raw;
        self.turn = (self.turn + 1) % self.raws.len();
        let f = &mut self.frame;
        let rise = |r: std::ops::Range<usize>| {
            let n = r.len() as f32;
            r.map(|i| (raw[i] - old[i]).max(0.0)).sum::<f32>() / n
        };
        let flux = [rise(0..MIDS), rise(MIDS..HIGHS), rise(HIGHS..BANDS)];
        f.flux = (flux.iter().sum::<f32>() * 2.0).min(1.0);
        for (i, v) in flux.into_iter().enumerate() {
            self.since[i] += dt;
            f.onsets[i] *= (-dt * 8.0).exp();
            if v > self.flux_mean[i] + self.flux_dev[i] * 1.8 + 0.035 && self.since[i] > 0.09 {
                f.onsets[i] = 1.0;
                f.onset_count[i] = f.onset_count[i].wrapping_add(1);
                self.since[i] = 0.0;
            }
            let k = (dt * 1.5).min(1.0);
            self.flux_dev[i] += ((v - self.flux_mean[i]).abs() - self.flux_dev[i]) * k;
            self.flux_mean[i] += (v - self.flux_mean[i]) * k;
        }
        // Mêmes indices que `hits` : le bas seul, un bruit large, le haut seul, le bas sans claquement.
        let (low, body, mid, air) = (rise(0..14), rise(20..28), rise(36..50), rise(55..BANDS));
        let mut raws = [0.0; KINDS];
        raws[KICK] = low;
        raws[SNARE] = if body > mid * 0.25 { mid } else { 0.0 };
        raws[HAT] = if body < air * 0.5 { air } else { 0.0 };
        raws[BASS] = if mid < low * 0.4 { rise(0..18) } else { 0.0 };
        raws[TUNE] = (26..44).map(|i| (raw[i] - old[i]).max(0.0) * self.keep[i]).sum::<f32>() / 18.0;
        raws[ACCENT] = flux[0] * 0.5 + flux[1] * 0.35 + flux[2] * 0.15;
        let deep = f.bands[..12].iter().sum::<f32>() / 12.0;
        raws[DROP] = if deep > 0.7 { (deep - self.low_avg - 0.14).max(0.0) } else { 0.0 };
        self.low_avg += (deep - self.low_avg) * (dt * 3.5).min(1.0);
        for (k, v) in raws.into_iter().enumerate() {
            let [mean, dev, since] = &mut self.struck[k];
            *since += dt;
            f.hits[k] *= (-dt * 5.0).exp();
            if v > *mean + *dev * 2.0 + 0.04 && *since > GAPS[k] {
                (f.hits[k], *since) = (1.0, 0.0);
                f.hit_count[k] = f.hit_count[k].wrapping_add(1);
            }
            let slow = (dt * 1.5).min(1.0);
            *dev += ((v - *mean).abs() - *dev) * slow;
            *mean += (v - *mean) * slow;
        }
        // Coups de basse en direct ; la carte du morceau les remplace dès qu'elle est prête.
        f.low_since += dt;
        f.low = (-f.low_since * 5.0).exp();
        let fresh = [KICK, BASS, DROP].iter().any(|k| f.hits[*k] == 1.0);
        if fresh && f.low_since > GAPS[KICK] {
            (f.low, f.low_since, f.low_force) = (1.0, 0.0, (0.35 + low * 3.0).min(1.0));
            f.low_count = f.low_count.wrapping_add(1);
        }
        let swell = f.feel.swell + (f.energy * 1.6 - f.feel.swell) * (dt * 0.8).min(1.0);
        f.feel.slope = ((f.energy * 1.6 - swell) * 2.0).clamp(-1.0, 1.0);
        f.feel.swell = swell.clamp(0.0, 1.0);

        self.pulse_peak = self.pulse_peak.max(flux[0] * 1.5 + flux[1] + flux[2] * 0.7);

        self.last_beat += dt;
        f.beat *= (-dt * 5.0).exp();
        let mag = f.bass * f.bass;
        if mag > self.bass_avg * 1.18 + 0.01 && self.last_beat > 0.24 {
            f.beat = 1.0;
            f.beat_count = f.beat_count.wrapping_add(1);
            self.last_beat = 0.0;
        }
        self.bass_avg += (mag - self.bass_avg) * (dt * 2.5).min(1.0);
    }

    fn notes(&mut self, rate: f32, dt: f32) {
        if self.chroma.as_ref().is_none_or(|(r, _)| *r != rate) {
            self.chroma = Some((rate, ChromaMap::new(PAST, rate)));
        }
        let Some((_, map)) = &self.chroma else { return };
        let now = map.fold(&self.spectra[0].power);
        let top = now.iter().copied().fold(0f32, f32::max);
        let f = &mut self.frame;
        let k = (dt * 12.0).min(1.0);
        for ((c, l), n) in f.chroma.iter_mut().zip(&mut self.long_chroma).zip(now) {
            let n = if top > 1e-4 { n / top } else { 0.0 };
            *c += (n - *c) * k;
            // La tonalité se juge sur une dizaine de secondes.
            *l += (n - *l) * (dt * 0.12).min(1.0);
        }
        f.key = tonal::key(&self.long_chroma).filter(|(_, s)| *s > 0.55).map_or(-1, |(k, _)| k);
    }

    fn pulse(&mut self, dt: f32) {
        self.pulse_time += dt;
        while self.pulse_time >= 1.0 / PULSE_RATE {
            self.pulse_time -= 1.0 / PULSE_RATE;
            self.pulses[self.pulse_at] = std::mem::take(&mut self.pulse_peak);
            self.pulse_at = (self.pulse_at + 1) % PULSES;
        }
        self.tempo_in -= dt;
        if self.tempo_in <= 0.0 {
            self.tempo_in = 1.0;
            let (new, old) = self.pulses.split_at(self.pulse_at);
            self.line[..old.len()].copy_from_slice(old);
            self.line[old.len()..].copy_from_slice(new);
            let (bpm, steady) = rhythm::tempo(&self.line, PULSE_RATE, &mut self.centered);
            (self.frame.bpm, self.frame.steady) = (bpm, steady);
        }
    }
}

/// Bord inférieur d'une bande du spectre affiché.
fn edge(k: usize) -> f32 {
    35.0 * (16_000f32 / 35.0).powf(k as f32 / BANDS as f32)
}

fn reduction(rate: f32) -> usize {
    ((rate / 48_000.0).round() as usize).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    fn feed(e: &mut Extractor, rate: f32, secs: f32, mut f: impl FnMut(f32) -> f32) {
        let hop = (rate * 0.005) as usize;
        let mut block = Vec::new();
        for n in 0..(secs * rate) as usize {
            let v = f(n as f32 / rate);
            block.push([v, v]);
            if block.len() == hop {
                e.push(&block, rate);
                e.update(rate, hop as f32 / rate);
                block.clear();
            }
        }
    }

    /// Un bruit reproductible.
    fn noise() -> impl FnMut() -> f32 {
        let mut seed = 1u32;
        move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            seed as f32 / u32::MAX as f32 * 2.0 - 1.0
        }
    }

    #[test]
    fn a_tone_lights_its_own_band_at_any_rate() {
        for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
            for hz in [100.0, 1000.0, 5000.0] {
                let mut e = Extractor::default();
                feed(&mut e, rate, 0.5, |t| (t * hz * TAU).sin() * 0.5);
                let f = &e.frame;
                let top = (0..BANDS).max_by(|&x, &y| f.bands[x].total_cmp(&f.bands[y])).unwrap();
                let expected = ((hz / 35.0).ln() / (16_000f32 / 35.0).ln() * BANDS as f32) as usize;
                assert!(top.abs_diff(expected) <= 2, "{hz} Hz à {rate} : {top} au lieu de {expected}");
                assert!((f.rms[0] - 0.3535).abs() < 0.02, "{}", f.rms[0]);
                let total: f32 = f.energies.0.iter().sum();
                let l = bands::level2_of(hz).unwrap();
                assert!(f.energies.level2()[l] / total > 0.95, "{hz} Hz à {rate}");
            }
        }
    }

    #[test]
    fn silence_fades_out_and_bad_samples_do_no_harm() {
        let mut e = Extractor::default();
        feed(&mut e, 48_000.0, 0.3, |t| (t * 440.0 * TAU).sin());
        e.push(&[[f32::NAN, f32::INFINITY]; 64], 48_000.0);
        e.update(48_000.0, 0.005);
        assert!(e.frame.bands.iter().all(|b| b.is_finite()) && e.frame.energy.is_finite());
        e.silence();
        (0..200).for_each(|_| {
            e.update(48_000.0, 0.05);
        });
        let f = &e.frame;
        assert!(f.energy < 0.01 && f.level1.iter().chain(&f.level2).all(|l| *l < 0.01));
        // Un bloc plus long que la mémoire, une cadence étrange.
        e.push(&vec![[0.1; 2]; 50_000], 8_000.0);
        e.update(8_000.0, 0.05);
        assert!(e.frame.rms[0] > 0.0);
    }

    #[test]
    fn drums_give_attacks_and_tempo() {
        let mut e = Extractor::default();
        let mut n = noise();
        feed(&mut e, 48_000.0, 12.0, |t| {
            let p = t % 0.5;
            (p * 60.0 * TAU).sin() * (-p * 18.0).exp() * 0.8 + n() * (-p * 90.0).exp() * 0.3
        });
        let f = &e.frame;
        assert!((f.bpm - 120.0).abs() < 1.6, "{}", f.bpm);
        assert!(f.steady > 0.3);
        assert!((21..=27).contains(&f.onset_count[0]), "graves : {:?}", f.onset_count);
        assert!((21..=27).contains(&f.onset_count[2]), "aigus : {:?}", f.onset_count);
    }

    #[test]
    fn timbre_tells_a_note_from_noise() {
        let mut low = Extractor::default();
        feed(&mut low, 48_000.0, 0.4, |t| (t * 110.0 * TAU).sin() * 0.5);
        let mut hiss = Extractor::default();
        let mut n = noise();
        feed(&mut hiss, 48_000.0, 0.4, |_| n() * 0.5);
        let (a, b) = (&low.frame, &hiss.frame);
        assert!(a.noise < 0.1 && b.noise > 0.6, "{} {}", a.noise, b.noise);
        assert!(a.centroid < 0.35 && b.centroid > 0.7, "{} {}", a.centroid, b.centroid);
        assert!(a.crossings < 0.05 && b.crossings > 0.7);
        assert!(a.rolloff < b.rolloff && a.dominant() == 0);
    }

    #[test]
    fn live_key_follows_a_chord() {
        let mut e = Extractor::default();
        feed(&mut e, 48_000.0, 6.0, |t| {
            [220.0, 261.63, 329.63].iter().map(|f| (t * f * TAU).sin() * 0.2).sum()
        });
        assert_eq!(tonal::key_name(e.frame.key), "La mineur");
    }
}
