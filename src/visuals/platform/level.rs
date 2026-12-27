//! Le parcours : une case par temps. Le héros quitte le sol et retombe toujours sur un temps.

use m36_analyse::{Mood, TrackMap};

/// Hauteur d'une marche, en pixels.
pub const STEP: i32 = 16;

fn hash(seed: u64, i: i64, salt: u64) -> f32 {
    let mut z =
        seed ^ (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ salt.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Run,
    /// Notes alignées à ramasser en courant.
    Notes,
    Foe,
    Flyer,
    Pipe,
    Gap,
    /// Enceinte à cogner de la tête.
    Box,
    /// Métronome sur lequel on retombe.
    Stomp,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slot {
    pub kind: Kind,
    /// Hauteur du sol au début de la case, puis au milieu, en pixels.
    pub ground: [i32; 2],
    pub jump: bool,
    /// Hauteur du saut.
    pub height: f32,
}

/// Le parcours d'un morceau. Une même case est toujours la même, où que l'on se place.
#[derive(Clone, Copy)]
pub struct Level<'a> {
    pub seed: u64,
    pub map: Option<&'a TrackMap>,
}

/// Rang, dans la mesure, de la première case.
fn shift(map: &TrackMap) -> i64 {
    (4 - i64::from(map.downbeat % 4)) % 4
}

impl Level<'_> {
    /// Temps écoulés à cet instant : les mesures commencent aux multiples de quatre.
    pub fn beat(&self, secs: f64) -> f64 {
        let Some(m) = self.map.filter(|m| m.beats_ms.len() > 1) else { return secs * 2.0 };
        let ms = secs * 1000.0;
        let last = m.beats_ms.len() - 1;
        let i = m.beats_ms.partition_point(|b| f64::from(*b) <= ms);
        let (from, to) = match i {
            0 => (0, 1),
            i if i > last => (last - 1, last),
            i => (i - 1, i),
        };
        let (a, b) = (f64::from(m.beats_ms[from]), f64::from(m.beats_ms[to]));
        shift(m) as f64 + from as f64 + (ms - a) / (b - a).max(120.0)
    }

    /// Instant d'une case, en secondes.
    pub fn secs(&self, slot: i64) -> f64 {
        let Some(m) = self.map.filter(|m| m.beats_ms.len() > 1) else { return slot as f64 / 2.0 };
        let i = (slot - shift(m)).clamp(0, m.beats_ms.len() as i64 - 1) as usize;
        f64::from(m.beats_ms[i]) / 1000.0
    }

    pub fn mood(&self, slot: i64) -> Mood {
        self.map.map_or(Mood::Rise, |m| m.at(self.secs(slot) + 0.05).mood)
    }

    /// Section du morceau où se trouve la case.
    pub fn section(&self, slot: i64) -> usize {
        self.map.map_or((slot.max(0) / 64) as usize, |m| m.at(self.secs(slot) + 0.05).section)
    }

    fn high(&self, slot: i64) -> i32 {
        let bar = slot.div_euclid(4);
        let base = (hash(self.seed, bar, 1) * 3.4) as i32;
        // Un palier au milieu de certaines mesures.
        let middle = slot.rem_euclid(4) == 2 && hash(self.seed, bar, 2) < 0.4;
        (base + i32::from(middle)) * STEP
    }

    fn wish(&self, slot: i64) -> Kind {
        let busy = match self.mood(slot) {
            Mood::Calm => 0.35,
            Mood::Rise => 0.6,
            Mood::Full => 0.85,
            Mood::Release => 0.45,
        };
        let r = hash(self.seed, slot, 3);
        if hash(self.seed, slot, 4) > busy {
            return if r < 0.55 { Kind::Notes } else { Kind::Run };
        }
        match r {
            r if r < 0.17 => Kind::Foe,
            r if r < 0.28 => Kind::Flyer,
            r if r < 0.44 => Kind::Pipe,
            r if r < 0.60 => Kind::Gap,
            r if r < 0.82 => Kind::Box,
            _ => Kind::Stomp,
        }
    }

    fn kind(&self, slot: i64) -> Kind {
        let wish = self.wish(slot);
        let flat = self.high(slot) == self.high(slot + 1);
        match wish {
            // Une marche suffit à elle seule ; un trou s'y accorde bien.
            Kind::Foe | Kind::Flyer | Kind::Pipe | Kind::Box | Kind::Notes if !flat => Kind::Run,
            // Pas deux fois de suite : le héros doit d'abord retoucher le sol.
            Kind::Stomp if self.wish(slot - 1) == Kind::Stomp => Kind::Run,
            k => k,
        }
    }

    /// Hauteur où le héros se pose au début de la case.
    pub fn landing(&self, slot: i64) -> i32 {
        self.high(slot) + if self.kind(slot - 1) == Kind::Stomp { 11 } else { 0 }
    }

    pub fn slot(&self, i: i64) -> Slot {
        let kind = self.kind(i);
        let ground = [self.high(i), self.high(i + 1)];
        let obstacle = !matches!(kind, Kind::Run | Kind::Notes);
        let bounce = self.kind(i - 1) == Kind::Stomp;
        let height = match kind {
            Kind::Pipe => 52.0,
            Kind::Box | Kind::Flyer => 40.0,
            Kind::Gap => 42.0,
            _ => 34.0,
        };
        Slot { kind, ground, jump: obstacle || bounce || ground[0] != ground[1], height }
    }

    /// Hauteur des pieds du héros, et vrai s'il est en l'air.
    pub fn hero(&self, beat: f64) -> (f32, bool) {
        let i = beat.floor() as i64;
        let t = (beat - i as f64) as f32;
        let s = self.slot(i);
        if !s.jump {
            return (s.ground[0] as f32, false);
        }
        let (a, b) = (self.landing(i) as f32, self.landing(i + 1) as f32);
        (a + (b - a) * t + s.height * 4.0 * t * (1.0 - t), true)
    }

    pub fn chance(&self, slot: i64, salt: u64) -> f32 {
        hash(self.seed, slot, salt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map() -> TrackMap {
        TrackMap {
            duration_ms: 60_000,
            bpm: 120.0,
            steady: 1.0,
            beats_ms: (0..118).map(|i| 700 + i * 500).collect(),
            downbeat: 1,
            seed: 11,
            ..Default::default()
        }
    }

    #[test]
    fn the_hero_never_cuts_through_the_ground() {
        let m = map();
        for seed in 0..40 {
            let l = Level { seed, map: Some(&m) };
            let mut last = l.hero(0.0).0;
            for k in 0..60 * 32 {
                let beat = f64::from(k) / 32.0;
                let (y, _) = l.hero(beat);
                let s = l.slot(beat.floor() as i64);
                let half = beat.fract() >= 0.5;
                let ground = s.ground[usize::from(half)];
                assert!(y >= ground as f32 - 1.0, "graine {seed}, temps {beat} : {y} sous {ground}");
                assert!((y - last).abs() < 9.0, "graine {seed}, temps {beat} : saut brusque");
                last = y;
            }
        }
    }

    #[test]
    fn landings_fall_on_the_beat() {
        let m = map();
        let l = Level { seed: 3, map: Some(&m) };
        // Premier temps fort au deuxième temps : la case 4 commence là.
        assert!((l.beat(1.2) - 4.0).abs() < 0.001 && (l.secs(4) - 1.2).abs() < 0.001);
        for i in 0..100 {
            let (y, _) = l.hero(i as f64 + 1e-6);
            assert!((y - l.landing(i) as f32).abs() < 0.1);
        }
        // Avant le premier temps et après le dernier, la course continue.
        assert!(l.beat(0.0) < l.beat(0.4) && l.beat(59.4) < l.beat(59.9));
    }

    #[test]
    fn a_level_has_everything_and_the_music_fills_it() {
        let m = map();
        let l = Level { seed: 5, map: Some(&m) };
        let seen: std::collections::HashSet<_> = (0..400).map(|i| format!("{:?}", l.slot(i).kind)).collect();
        assert_eq!(seen.len(), 8, "{seen:?}");
        assert_eq!(l.slot(77), l.slot(77));
    }
}
