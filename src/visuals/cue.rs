//! Mise en scène du diaporama : les événements (une carte, une case, un choc) tombent sur une frappe
//! connue d'avance, et les notes des jeux arrivent en mesure.

use super::Frame;
use m36_analyse::hits::DROP;
use m36_analyse::{Pulse, TrackMap};
use m36_jeux::glide::{self, Rules};
use m36_jeux::{Level, aim, drum, lanes};

/// Avant le prochain événement, quand rien ne le prévoit.
const FAR: f32 = 99.0;

/// Où l'on en est entre deux événements.
#[derive(Debug, Default)]
pub struct Cue {
    turn: u32,
    /// Événements depuis l'arrivée de l'image.
    own: u32,
    since: f32,
    /// Temps restant avant le prochain, s'il est prévu.
    until: Option<f32>,
    at: f64,
    beats: u32,
    drops: u32,
}

impl Cue {
    /// Les tirages des shaders partent du numéro de l'événement : `turn` les change à chaque lancement.
    pub fn from(turn: usize) -> Self {
        Self { turn: turn as u32, ..Default::default() }
    }

    /// Une nouvelle image arrive : c'est un événement.
    pub fn fresh(&mut self) {
        self.turn = self.turn.wrapping_add(1);
        (self.own, self.since, self.until) = (0, 0.0, None);
    }

    /// Secondes depuis le dernier événement.
    pub fn since(&self) -> f32 {
        self.since
    }

    /// Fait passer le temps. `least` et `most` : secondes entre deux événements. Rend leur numéro,
    /// les secondes depuis le dernier, avant le prochain, et leur nombre pour cette image.
    pub fn step(&mut self, f: &Frame<'_>, [least, most]: [f32; 2]) -> [f32; 4] {
        self.since += f.dt;
        let jump = (f.position - self.at).abs() > 0.8;
        self.at = f.position;
        let (beat, drop) = (f.sound.beat_count != self.beats, f.sound.hit_count[DROP] != self.drops);
        (self.beats, self.drops) = (f.sound.beat_count, f.sound.hit_count[DROP]);
        if !f.playing || jump {
            self.until = None;
        } else if let Some(left) = &mut self.until {
            *left -= f.dt;
            if *left <= 0.0 {
                self.turn = self.turn.wrapping_add(1);
                self.own += 1;
                (self.since, self.until) = (0.0, None);
            }
        }
        if f.playing && self.until.is_none() {
            let wait = (least - self.since).max(0.05);
            let last = (most - self.since).max(wait);
            self.until = match f.map {
                Some(m) => {
                    let (a, b) = (f.position + f64::from(wait), f.position + f64::from(last));
                    let found = m.accent(Pulse::from_index(f.sound.source), a, b);
                    Some(found.map_or(last, |t| (t - f.position) as f32))
                }
                // Sans carte, l'événement tombe sur un des temps qui suivent une frappe entendue.
                None if beat || drop || self.since > most => {
                    let beat = 60.0 / if f.sound.bpm > 40.0 { f.sound.bpm } else { 110.0 };
                    Some(beat * (wait / beat).ceil())
                }
                None => None,
            };
        }
        let until = self.until.unwrap_or(FAR);
        [(self.turn % 4096) as f32, self.since.min(600.0), until, self.own as f32]
    }
}

/// Jeu dont un effet reprend les notes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Play {
    Lanes,
    Aim,
    Glide,
    Drum,
}

/// Notes envoyées à la carte graphique, et temps montré devant et derrière, en secondes.
pub const MOST: usize = 16;
const AHEAD: f64 = 3.4;
const BEHIND: f64 = 0.6;

/// Notes d'un morceau, comme dans les jeux, rangées pour un shader.
#[derive(Debug, Default)]
pub struct Notes {
    of: Option<(u64, Play)>,
    /// Instant, durée, et ce que c'est : voir `pack`.
    list: Vec<(f64, f64, f32)>,
    /// Trajet de la main ou du véhicule : instant et place.
    path: Vec<(f64, [f32; 2])>,
}

/// Une note en un nombre : `kind` de 0 à 63, puis la durée par pas de vingt millisecondes.
fn pack(kind: u32, length: u32) -> f32 {
    (kind + 64 * (length / 20).min(200)) as f32
}

impl Notes {
    fn load(&mut self, map: &TrackMap, play: Play) {
        if self.of == Some((map.seed, play)) {
            return;
        }
        *self = Self { of: Some((map.seed, play)), ..Default::default() };
        let secs = |ms: u32| f64::from(ms) / 1000.0;
        match play {
            Play::Lanes => {
                for n in lanes::chart(map, Level::Hard).notes {
                    let each = n.lanes().map(|l| (secs(n.ms), secs(n.length), pack(l as u32, n.length)));
                    self.list.extend(each);
                }
            }
            Play::Drum => {
                let kind = |n: &drum::Note| u32::from(n.rim) + 2 * u32::from(n.big);
                let all = drum::chart(map, Level::Normal);
                self.list.extend(all.iter().map(|n| (secs(n.ms), secs(n.length), pack(kind(n), n.length))));
            }
            Play::Glide => {
                let c = glide::chart(map, Level::Normal, Rules::Match);
                let kind = |b: &glide::Block| u32::from(b.lane) + 4 * b.color.map_or(0, |c| 1 + u32::from(c));
                self.list.extend(c.blocks.iter().map(|b| (secs(b.ms), 0.0, pack(kind(b), 0))));
                self.path = c.path.iter().map(|p| (secs(p.0) + 0.2, [f32::from(p.1), 0.0])).collect();
            }
            Play::Aim => {
                for t in aim::chart(map, Level::Normal).iter().filter(|t| !t.wheel) {
                    let to = |v: f32, w: f32| (v / w * 255.0).round().clamp(0.0, 255.0);
                    let place = to(t.at[0], aim::WIDE) + 256.0 * to(t.at[1], 1.0);
                    self.list.push((secs(t.ms), 0.0, place + 65536.0 * f32::from(t.number % 32)));
                    self.path.push((secs(t.ms), t.at));
                }
            }
        }
    }

    /// Notes proches de l'instant présent : secondes avant chacune, et ce qu'elle est ; puis la place
    /// de la main.
    pub fn near(&mut self, f: &Frame<'_>, play: Play) -> ([[f32; 4]; MOST / 2], [f32; 2]) {
        let mut out = [[FAR, 0.0, FAR, 0.0]; MOST / 2];
        let mut put = |i: usize, dt: f32, what: f32| {
            out[i / 2][i % 2 * 2..][..2].copy_from_slice(&[dt, what]);
        };
        let Some(map) = f.map.filter(|m| !m.onsets.is_empty()) else {
            // Sans carte, des notes de remplissage arrivent sur les temps.
            let beat = 60.0 / if f.sound.bpm > 40.0 { f.sound.bpm } else { 110.0 };
            for i in 0..8u32 {
                let n = f.sound.beat_count.wrapping_add(i);
                let h = n.wrapping_mul(2_654_435_761) >> 16;
                let what = match play {
                    Play::Lanes => h % 5,
                    Play::Drum => h % 2,
                    Play::Glide => h % 3 + 4 * (1 + h / 7 % 6),
                    Play::Aim => 40 + h % 170 + 256 * (40 + h / 11 % 170) + 65536 * (1 + n % 4),
                };
                put(i as usize, beat * i as f32 - f.sound.since.min(beat), what as f32);
            }
            return (out, [1.0, 0.5]);
        };
        self.load(map, play);
        let now = f.position;
        // Une note tenue compte jusqu'à sa fin.
        let from = self.list.partition_point(|n| n.0 < now - 5.0);
        let shown = self.list[from..].iter().filter(|n| n.0 + n.1 > now - BEHIND);
        for (i, n) in shown.take_while(|n| n.0 < now + AHEAD).take(MOST).enumerate() {
            put(i, (n.0 - now) as f32, n.2);
        }
        (out, self.hand(now, play))
    }

    /// La main va d'une cible à l'autre ; le véhicule change de voie juste avant ses blocs.
    fn hand(&self, now: f64, play: Play) -> [f32; 2] {
        let k = self.path.partition_point(|p| p.0 <= now);
        let last = k.checked_sub(1).and_then(|k| self.path.get(k));
        let (Some(a), Some(b)) = (last.or(self.path.first()), self.path.get(k).or(self.path.last())) else {
            return [1.0, 0.5];
        };
        let gap = (b.0 - a.0).max(1e-3);
        let quick = if play == Play::Glide { 0.28 } else { gap.min(0.55) };
        let t = (1.0 - (b.0 - now).max(0.0) / quick).clamp(0.0, 1.0) as f32;
        let t = t * t * (3.0 - 2.0 * t);
        std::array::from_fn(|i| a.1[i] + (b.1[i] - a.1[i]) * t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Options;
    use crate::engine::bench;
    use crate::glisse::route::tests::song;
    use m36_analyse::SoundFrame;
    use m36_analyse::hits::{KICK, SNARE};

    fn look() -> crate::Look {
        crate::Look { variant: 0, intensity: 1.0, from_image: false, ..Default::default() }
    }

    /// Joue vingt secondes à soixante images par seconde ; rend l'instant de chaque événement.
    fn events(map: Option<&TrackMap>, pulse: Pulse, gap: [f32; 2]) -> Vec<f64> {
        let (options, mut cue, mut out) = (Options::default(), Cue::default(), Vec::new());
        cue.fresh();
        let mut last = cue.turn as f32;
        for i in 0..1200 {
            let t = 10.0 + f64::from(i) / 60.0;
            let mut sound = SoundFrame { bpm: 120.0, beat_count: (t * 2.0) as u32, ..Default::default() };
            sound.source = pulse.index();
            let frame =
                Frame { dt: 1.0 / 60.0, position: t, map, ..bench::frame(t, &sound, &options, look(), 0) };
            let [turn, since, until, own] = cue.step(&frame, gap);
            assert!(since >= 0.0 && until >= 0.0 && own >= 0.0);
            if turn != last {
                last = turn;
                out.push(t);
            }
        }
        out
    }

    #[test]
    fn events_land_on_the_followed_strikes() {
        let mut map = song();
        map.hits[KICK] = (0..120).map(|i| i * 1000).collect();
        map.hits[SNARE] = (0..120).map(|i| i * 1000 + 480).collect();
        for (pulse, off) in [(Pulse::Kick, 0.0), (Pulse::Snare, 0.48)] {
            let seen = events(Some(&map), pulse, [1.6, 3.0]);
            assert!((6..=11).contains(&seen.len()), "{pulse:?} : {seen:?}");
            for t in &seen {
                let away = (t - off - (t - off).round()).abs();
                assert!(away < 0.035, "{pulse:?} : {t} loin d'une frappe");
            }
            assert!(seen.windows(2).all(|w| w[1] - w[0] > 1.55 && w[1] - w[0] < 3.1), "{seen:?}");
        }
        // Sans carte, ou sans frappe à suivre, l'image vit quand même.
        assert!(events(None, Pulse::Auto, [1.6, 3.0]).len() >= 6);
        assert!(events(Some(&TrackMap::default()), Pulse::Snare, [1.6, 3.0]).len() >= 6);
    }

    #[test]
    fn game_notes_arrive_in_order_and_the_hand_follows() {
        let map = song();
        let (options, sound) = (Options::default(), SoundFrame::default());
        for play in [Play::Lanes, Play::Aim, Play::Glide, Play::Drum] {
            let mut notes = Notes::default();
            let mut most = 0;
            for i in 0..400 {
                let t = 5.0 + f64::from(i) * 0.1;
                let frame =
                    Frame { position: t, map: Some(&map), ..bench::frame(t, &sound, &options, look(), 0) };
                let (list, hand) = notes.near(&frame, play);
                let flat: Vec<[f32; 2]> = list.iter().flat_map(|n| [[n[0], n[1]], [n[2], n[3]]]).collect();
                let shown: Vec<_> = flat.iter().take_while(|n| n[0] < FAR).collect();
                most = most.max(shown.len());
                assert!(shown.windows(2).all(|w| w[0][0] <= w[1][0]), "{play:?} : {shown:?}");
                assert!(shown.iter().all(|n| n[0] <= AHEAD as f32 && n[1] >= 0.0));
                assert!(hand.iter().all(|v| (0.0..=2.0).contains(v)), "{play:?} : {hand:?}");
            }
            assert!(most >= 5, "{play:?} : {most} notes au plus");
            // Sans carte, quelques notes de remplissage.
            let frame = bench::frame(5.0, &sound, &options, look(), 0);
            let (list, _) = notes.near(&Frame { map: None, ..frame }, play);
            assert!(list[0][0] < FAR);
        }
    }
}
