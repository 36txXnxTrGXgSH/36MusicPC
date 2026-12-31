//! Choix automatique : quelle scène convient à ce passage du morceau.

use super::scene::{Scene, Source};
use crate::deal::{Among, Deal, has};
use m36_analyse::{Moment, Mood, SoundFrame, TrackMap};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Une scène reste au moins ce temps à l'écran : l'image ne clignote jamais.
const SHORTEST: f32 = 8.0;
/// Au-delà, une autre scène du même genre prend le relais.
const LONGEST: f32 = 45.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum When {
    Always,
    Bpm(f32, f32),
    /// Partie du son la plus présente : graves, médiums ou aigus.
    Dominant(Source),
    /// Son plus brillant, ou plus sombre, que ce seuil de 0 à 1.
    Bright(f32),
    Dark(f32),
    Minor,
    Major,
    Section(Mood),
    Every(Vec<When>),
    Any(Vec<When>),
    Not(Box<When>),
}

impl When {
    /// `mood` : passage en cours, ou celui qui arrive.
    pub fn holds(&self, f: &SoundFrame, mood: Option<Mood>) -> bool {
        match self {
            Self::Always => true,
            Self::Bpm(a, b) => f.steady > 0.3 && (*a..*b).contains(&f.bpm),
            Self::Dominant(s) => {
                let i = f.dominant();
                match s {
                    Source::Low => i == 0,
                    Source::Mid => i == 1,
                    Source::High => i == 2,
                    _ => true,
                }
            }
            Self::Bright(v) => f.centroid > *v,
            Self::Dark(v) => f.centroid < *v,
            Self::Minor => f.key >= 12,
            Self::Major => (0..12).contains(&f.key),
            // Sans carte, l'intensité du moment en tient lieu.
            Self::Section(m) => match mood {
                Some(x) => x == *m,
                None => match m {
                    Mood::Calm => f.energy < 0.3,
                    Mood::Full => f.energy > 0.45,
                    _ => false,
                },
            },
            Self::Every(all) => all.iter().all(|w| w.holds(f, mood)),
            Self::Any(all) => all.iter().any(|w| w.holds(f, mood)),
            Self::Not(w) => !w.holds(f, mood),
        }
    }

    /// Plus une condition est précise, plus la scène est préférée.
    fn weight(&self) -> u32 {
        match self {
            Self::Always => 0,
            Self::Every(all) => all.iter().map(Self::weight).sum(),
            Self::Any(all) => all.iter().map(Self::weight).min().unwrap_or(0),
            Self::Not(_) => 1,
            _ => 2,
        }
    }
}

/// Moment de changer : un nouveau passage du morceau, ou trop longtemps la même image. Toujours sur
/// un temps fort.
#[derive(Debug, Default)]
struct Timing {
    age: f32,
    last_beat: u32,
    last_section: Option<(u64, usize)>,
    waiting: bool,
}

impl Timing {
    /// Vrai s'il faut changer maintenant. `gone` : ce qui est à l'écran n'existe plus.
    fn due(&mut self, gone: bool, f: &SoundFrame, map: Option<&TrackMap>, m: &Moment, dt: f32) -> bool {
        self.age += dt;
        let beat = f.beat_count != self.last_beat;
        self.last_beat = f.beat_count;
        let section = map.map(|x| (x.seed, m.section));
        if section != self.last_section {
            self.last_section = section;
            self.waiting = true;
        }
        // Sans rythme, le changement n'attend pas indéfiniment.
        let ready = beat || self.age > LONGEST + 4.0 || (self.age > SHORTEST + 4.0 && self.waiting);
        let due = gone || (self.age > SHORTEST && ready && (self.old() || self.waiting));
        self.waiting &= !due;
        due
    }

    fn old(&self) -> bool {
        self.age > LONGEST
    }
}

/// Variante du moment d'une animation en automatique, parmi celles que l'auditeur a cochées.
#[derive(Default)]
pub struct Rota {
    of: String,
    now: usize,
    timing: Timing,
    deal: Deal,
}

impl Rota {
    /// Fait passer le temps ; à appeler une fois par image. `held` : la musique est arrêtée.
    pub fn step(
        &mut self,
        id: &str,
        among: Among,
        f: &SoundFrame,
        map: Option<&TrackMap>,
        m: &Moment,
        (dt, held): (f32, bool),
    ) {
        let ticked: Vec<usize> = (0..128).filter(|i| has(among, *i)).collect();
        let gone = self.of != id || !ticked.contains(&self.now);
        if (held && !gone) || !self.timing.due(gone, f, map, m, dt) {
            return;
        }
        let old = if self.of == id { Some(self.now) } else { None };
        self.of = id.into();
        self.now = self.deal.draw(&ticked, old.as_slice()).unwrap_or(0);
        self.timing.age = 0.0;
    }

    /// Variante à montrer pour cette animation, si elle est bien celle qui tourne.
    pub fn of(&self, id: &str) -> Option<usize> {
        (self.of == id).then_some(self.now)
    }
}

#[derive(Debug, Default)]
pub struct Director {
    current: Option<String>,
    timing: Timing,
    turn: u64,
}

impl Director {
    /// Nom de la scène à montrer. Le changement attend un temps fort.
    pub fn choose(
        &mut self,
        scenes: &[Arc<Scene>],
        f: &SoundFrame,
        map: Option<&TrackMap>,
        m: &Moment,
        dt: f32,
    ) -> Option<&str> {
        let gone = self.current.as_ref().is_none_or(|c| !scenes.iter().any(|s| s.name == *c));
        if self.timing.due(gone, f, map, m, dt) {
            let old = self.timing.old();
            let next = self.pick(scenes, f, map, m, old);
            if next.is_some() && next != self.current {
                self.current = next;
                self.timing.age = 0.0;
            } else if old {
                self.timing.age = SHORTEST;
            }
        }
        self.current.as_deref()
    }

    fn pick(
        &mut self,
        scenes: &[Arc<Scene>],
        f: &SoundFrame,
        map: Option<&TrackMap>,
        m: &Moment,
        change: bool,
    ) -> Option<String> {
        // À moins d'une seconde d'un nouveau passage, c'est lui qui compte.
        let mood = map.map(|_| if m.next_in < 1.0 { m.next.unwrap_or(m.mood) } else { m.mood });
        let fits: Vec<(&Arc<Scene>, u32)> = scenes
            .iter()
            .filter_map(|s| s.when.as_ref().filter(|w| w.holds(f, mood)).map(|w| (s, w.weight())))
            .collect();
        let best = fits.iter().map(|x| x.1).max()?;
        let mut names: Vec<&str> =
            fits.iter().filter(|x| x.1 + 1 >= best).map(|x| x.0.name.as_str()).collect();
        if change || names.len() > 1 {
            names.retain(|n| Some(*n) != self.current.as_deref());
        }
        self.turn += 1;
        // Même morceau, même passage : même scène d'une écoute à l'autre.
        let seed = map.map_or(self.turn, |x| x.seed.wrapping_add(m.section as u64 * 7));
        let i = (seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 33) as usize;
        names.get(i % names.len().max(1)).map(|n| n.to_string()).or_else(|| self.current.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::scene;
    use m36_analyse::map::Section;

    fn builtin() -> Vec<Arc<Scene>> {
        scene::builtin().into_iter().map(Arc::new).collect()
    }

    fn frame(bpm: f32, key: i32, centroid: f32) -> SoundFrame {
        SoundFrame { bpm, steady: 0.5, key, centroid, energy: 0.4, ..Default::default() }
    }

    #[test]
    fn conditions_combine() {
        let f = frame(100.0, 14, 0.3);
        let w =
            When::Every(vec![When::Bpm(80.0, 125.0), When::Minor, When::Not(Box::new(When::Bright(0.5)))]);
        assert!(w.holds(&f, None));
        assert!(!w.holds(&frame(100.0, 2, 0.3), None) && !w.holds(&frame(140.0, 14, 0.3), None));
        assert!(When::Any(vec![When::Major, When::Dark(0.4)]).holds(&f, None));
        assert!(When::Section(Mood::Full).holds(&f, Some(Mood::Full)));
        assert!(!When::Section(Mood::Rise).holds(&f, Some(Mood::Full)));
        assert_eq!(w.weight(), 5);
    }

    /// Pour tout morceau, au moins une scène fournie convient.
    #[test]
    fn there_is_always_a_scene() {
        let scenes = builtin();
        for bpm in [0.0, 70.0, 100.0, 130.0, 175.0] {
            for key in [-1, 3, 15] {
                for mood in Mood::ALL {
                    for centroid in [0.1, 0.5, 0.9] {
                        let f = frame(bpm, key, centroid);
                        let n =
                            scenes.iter().filter(|s| s.when.as_ref().unwrap().holds(&f, Some(mood))).count();
                        assert!(n >= 2, "{bpm} bpm, tonalité {key}, {mood:?}, {centroid} : {n}");
                    }
                }
            }
        }
    }

    #[test]
    fn scenes_change_on_beats_and_never_flicker() {
        let scenes = builtin();
        let map = TrackMap {
            sections: [0u32, 12_000, 14_000, 40_000]
                .iter()
                .enumerate()
                .map(|(i, s)| Section {
                    start_ms: *s,
                    mood: Mood::ALL[i % 4],
                    group: i as u8,
                    level: 200,
                    trust: 230,
                })
                .collect(),
            duration_ms: 90_000,
            seed: 77,
            ..Default::default()
        };
        let run = || {
            let mut d = Director::default();
            let mut changes = Vec::new();
            let mut last = String::new();
            for i in 0..(90 * 60) {
                let t = i as f64 / 60.0;
                let mut f = frame(120.0, 14, 0.4);
                f.beat_count = (t * 2.0) as u32;
                let n = d.choose(&scenes, &f, Some(&map), &map.at(t), 1.0 / 60.0).unwrap().to_string();
                if n != last {
                    changes.push((t, n.clone()));
                    last = n;
                }
            }
            changes
        };
        let a = run();
        assert!(a.len() >= 3, "{a:?}");
        for w in a.windows(2) {
            assert!(w[1].0 - w[0].0 >= f64::from(SHORTEST), "{a:?}");
        }
        for (t, _) in &a[1..] {
            assert!((t * 2.0).fract() < 0.05, "changement hors du temps : {t}");
        }
        assert_eq!(a, run(), "même morceau, mêmes scènes");
    }

    /// En automatique, une variante cochée prend le relais à chaque passage, jamais une autre.
    #[test]
    fn ticked_variants_take_turns() {
        let (mut r, m) = (Rota::default(), Moment::default());
        let among: Among = 0b10110;
        let mut seen = Vec::new();
        for i in 0..(300 * 30) {
            let t = f64::from(i) / 30.0;
            let mut f = frame(120.0, 14, 0.4);
            f.beat_count = (t * 2.0) as u32;
            r.step("maison", among, &f, None, &m, (1.0 / 30.0, false));
            let now = r.of("maison").unwrap();
            assert!(has(among, now));
            if seen.last() != Some(&now) {
                seen.push(now);
            }
        }
        // Cinq minutes sans carte : une variante dure entre 8 et 50 secondes.
        assert!((6..=37).contains(&seen.len()), "{seen:?}");
        assert!([1, 2, 4].iter().all(|v| seen.contains(v)));
        assert_eq!(r.of("spectre"), None);
        // Décochée, elle part aussitôt ; en pause, rien d'autre ne change.
        let now = r.of("maison").unwrap();
        let f = frame(120.0, 14, 0.4);
        r.step("maison", among & !(1 << now), &f, None, &m, (0.0, true));
        let next = r.of("maison").unwrap();
        assert_ne!(next, now);
        for _ in 0..9000 {
            r.step("maison", among, &f, None, &m, (0.1, true));
        }
        assert_eq!(r.of("maison"), Some(next));
    }

    #[test]
    fn a_missing_scene_or_no_rule_is_not_fatal() {
        let mut d = Director::default();
        let f = SoundFrame::default();
        assert_eq!(d.choose(&[], &f, None, &Moment::default(), 0.1), None);
        let plain = vec![Arc::new(Scene { name: "Sans règle".into(), ..Default::default() })];
        assert_eq!(d.choose(&plain, &f, None, &Moment::default(), 0.1), None);
    }
}
