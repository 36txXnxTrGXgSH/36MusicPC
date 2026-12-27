//! Table de mixage : quatre platines indépendantes de la lecture principale.

use super::player::Player;
use crate::audio::engine::{Command, DeckStatus, Media, PlayItem};
use crate::audio::stream::Tempo;
use crate::library::Track;
use parking_lot::Mutex;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

pub const DJ_DECKS: usize = 4;

/// Réglages d'une platine, tels que l'interface les montre.
#[derive(Debug, Clone, PartialEq)]
pub struct Channel {
    pub track: Option<Arc<Track>>,
    pub volume: f32,
    pub pan: f32,
    pub low: f32,
    pub mid: f32,
    pub high: f32,
    pub filter: f32,
    pub tempo: Tempo,
    pub loop_range: Option<(f64, f64)>,
}

impl Default for Channel {
    fn default() -> Self {
        Self {
            track: None,
            volume: 0.8,
            pan: 0.0,
            low: 0.0,
            mid: 0.0,
            high: 0.0,
            filter: 0.0,
            tempo: Tempo { keep_pitch: false, ..Default::default() },
            loop_range: None,
        }
    }
}

pub struct Console {
    player: Arc<Player>,
    channels: Mutex<[Channel; DJ_DECKS]>,
    crossfader: Mutex<f32>,
    token: AtomicU64,
}

/// Courbe à puissance constante : (côté A, côté B) pour un curseur de −1 à 1.
fn crossfade(x: f32) -> (f32, f32) {
    let a = (x.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    // Au centre, les deux côtés restent à plein volume, comme sur une table réelle.
    let boost = std::f32::consts::SQRT_2;
    ((a.cos() * boost).min(1.0), (a.sin() * boost).min(1.0))
}

impl Console {
    pub fn new(player: Arc<Player>) -> Self {
        let c = Self {
            player,
            channels: Mutex::default(),
            crossfader: Mutex::new(0.0),
            token: AtomicU64::new(1),
        };
        c.push_all();
        c
    }

    fn engine_deck(deck: usize) -> usize {
        deck + 1
    }

    pub fn channel(&self, deck: usize) -> Channel {
        self.channels.lock().get(deck).cloned().unwrap_or_default()
    }

    pub fn status(&self, deck: usize) -> DeckStatus {
        self.player.engine().status(Self::engine_deck(deck))
    }

    pub fn level(&self, deck: usize) -> f32 {
        self.player.engine().decks.get(Self::engine_deck(deck)).map_or(0.0, |d| d.level.get())
    }

    pub fn load(&self, deck: usize, track: Arc<Track>) {
        let item = PlayItem {
            token: self.token.fetch_add(1, Ordering::Relaxed),
            media: Media::File(track.path.clone()),
            gain_db: 0.0,
            start: 0.0,
            follows_album: false,
        };
        if let Some(c) = self.channels.lock().get_mut(deck) {
            c.track = Some(track);
            c.loop_range = None;
        }
        let d = Self::engine_deck(deck);
        self.player.engine().send(Command::SetLoop { deck: d, range: None });
        self.player.engine().send(Command::Load { deck: d, item, play: false });
    }

    pub fn toggle(&self, deck: usize) {
        let d = Self::engine_deck(deck);
        let playing = self.status(deck).playing;
        self.player.engine().send(if playing { Command::Pause(d) } else { Command::Play(d) });
    }

    pub fn seek(&self, deck: usize, secs: f64) {
        self.player.engine().send(Command::Seek { deck: Self::engine_deck(deck), secs });
    }

    pub fn eject(&self, deck: usize) {
        self.player.engine().send(Command::Stop(Self::engine_deck(deck)));
        if let Some(c) = self.channels.lock().get_mut(deck) {
            c.track = None;
            c.loop_range = None;
        }
    }

    /// Applique des réglages modifiés par l'interface.
    pub fn update(&self, deck: usize, new: Channel) {
        let d = Self::engine_deck(deck);
        {
            let mut all = self.channels.lock();
            let Some(old) = all.get_mut(deck) else { return };
            if old.tempo != new.tempo {
                self.player.engine().send(Command::SetTempo { deck: d, tempo: new.tempo });
            }
            if old.loop_range != new.loop_range {
                self.player.engine().send(Command::SetLoop { deck: d, range: new.loop_range });
            }
            *old = new;
        }
        self.push_all();
    }

    pub fn crossfader(&self) -> f32 {
        *self.crossfader.lock()
    }

    pub fn set_crossfader(&self, x: f32) {
        *self.crossfader.lock() = x.clamp(-1.0, 1.0);
        self.push_all();
    }

    /// Platines 1 et 3 à gauche du crossfader, 2 et 4 à droite.
    fn push_all(&self) {
        let (a, b) = crossfade(*self.crossfader.lock());
        for (i, c) in self.channels.lock().iter().enumerate() {
            let Some(d) = self.player.engine().decks.get(Self::engine_deck(i)) else { continue };
            let side = if i % 2 == 0 { a } else { b };
            d.gain.set(c.volume * c.volume * side);
            d.pan.set(c.pan);
            d.low.set(c.low);
            d.mid.set(c.mid);
            d.high.set(c.high);
            d.filter.set(c.filter);
        }
    }

    /// Cale le tempo d'une platine sur une autre. Faux si un tempo n'est pas encore connu.
    pub fn sync(&self, deck: usize, to: usize) -> bool {
        let s = self.player.library().snapshot();
        let bpm = |d: usize| {
            let c = self.channel(d);
            let f = s.features.get(&c.track?.id)?;
            (f.bpm > 0.0).then(|| f64::from(f.bpm) * if d == to { c.tempo.speed } else { 1.0 })
        };
        let (Some(mine), Some(target)) = (bpm(deck), bpm(to)) else { return false };
        let mut speed = target / mine;
        // Un tempo double ou moitié se cale aussi bien.
        while speed > 1.42 {
            speed /= 2.0;
        }
        while speed < 0.71 {
            speed *= 2.0;
        }
        let mut c = self.channel(deck);
        c.tempo.speed = speed;
        self.update(deck, c);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::analysis::Features;
    use crate::config::AudioConfig;
    use crate::library::tests::{id_of, sample};

    #[test]
    fn crossfader_and_sync() {
        assert_eq!(crossfade(-1.0), (1.0, 0.0));
        let (a, b) = crossfade(0.0);
        assert!(a > 0.999 && b > 0.999);
        assert!(crossfade(1.0).0 < 1e-6);

        let (_d, lib, _) = sample();
        let (x, y) = (id_of(&lib, "Aube"), id_of(&lib, "Brume"));
        for (id, bpm) in [(x, 120.0), (y, 63.0)] {
            lib.save_features(id, &Features { bpm, ..Default::default() }).unwrap();
        }
        lib.reload().unwrap();
        let sink = Arc::new(Mutex::new(Vec::new()));
        let lib = Arc::new(lib);
        let p = Player::start_with(lib.clone(), &AudioConfig::default(), Some((48_000, sink)));
        let c = Console::new(p.unwrap());
        c.load(0, lib.snapshot().get(x).unwrap().clone());
        assert!(!c.sync(1, 0));
        c.load(1, lib.snapshot().get(y).unwrap().clone());
        assert!(c.sync(1, 0));
        assert!((c.channel(1).tempo.speed - 120.0 / 126.0).abs() < 1e-3);
    }
}
