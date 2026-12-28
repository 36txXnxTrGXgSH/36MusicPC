//! Choix des attaques à jouer, commun aux deux jeux : les plus marquées, au rythme du niveau.

use crate::Level;
use m36_analyse::TrackMap;
use m36_analyse::map::{Onset, WAVE_RATE};

/// Rien à jouer avant ce délai : le temps de se placer.
const LEAD_MS: u32 = 700;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pick {
    pub ms: u32,
    pub onset: Onset,
    /// Attaque d'un autre registre au même instant.
    pub twin: Option<Onset>,
    /// Durée pendant laquelle le son reste présent, si la note est tenue.
    pub held_ms: u32,
    /// Rang du temps dans la mesure, de 0 à 3, si le rythme est sûr.
    pub beat: Option<u8>,
    /// Quart de temps, de 0 à 3.
    pub step: u8,
    /// Passages semblables du morceau : même numéro.
    pub group: u8,
}

/// Passages les plus intenses, en millisecondes : le refrain, le plus souvent. Quarante pour cent du
/// morceau au plus, sinon rien ne ressort.
pub fn peaks(map: &TrackMap) -> Vec<std::ops::Range<u32>> {
    let end = |i: usize| map.sections.get(i + 1).map_or(map.duration_ms, |n| n.start_ms);
    let mut order: Vec<usize> = (0..map.sections.len()).collect();
    order.sort_by_key(|i| std::cmp::Reverse(map.sections[*i].level));
    let mut left = map.duration_ms / 5 * 2;
    let mut out = Vec::new();
    for i in order {
        let part = map.sections[i].start_ms..end(i);
        let long = part.end.saturating_sub(part.start);
        if long <= left && map.sections[i].level > 90 {
            left -= long;
            out.push(part);
        }
    }
    out.sort_by_key(|p| p.start);
    out
}

/// Hauteur d'une attaque, des graves aux aigus.
pub fn pitch(o: &Onset) -> u32 {
    u32::from(o.band) * 256 + u32::from(o.height)
}

/// Écarts minimaux entre deux notes, en millisecondes.
pub fn choose(map: &TrackMap, level: Level, gaps: [u32; 4]) -> Vec<Pick> {
    let gap = gaps[level as usize];
    let grid = map.on_beat();
    // Attaques regroupées : deux registres à moins de 30 ms ne font qu'un instant.
    let mut spots: Vec<(f32, Pick)> = Vec::new();
    let mut i = 0;
    while i < map.onsets.len() {
        let first = map.onsets[i].ms;
        let end = i + map.onsets[i..].partition_point(|o| o.ms <= first + 30);
        let mut group: Vec<Onset> = map.onsets[i..end].to_vec();
        i = end;
        group.sort_by_key(|o| (std::cmp::Reverse(o.force), o.band));
        let lead = group[0];
        if lead.ms < LEAD_MS || lead.ms + 300 > map.duration_ms {
            continue;
        }
        let (step, beat) = place(map, lead.ms);
        let mut weight = f32::from(lead.force);
        if grid {
            // Les temps passent avant les demi-temps, puis avant les doubles croches.
            let rank = match step {
                Some(0) => 0,
                Some(2) => 1,
                Some(_) => 2,
                None => 3,
            };
            let kept = [1, 2, 3, 4][level as usize];
            if rank >= kept {
                continue;
            }
            weight += [120.0, 70.0, 20.0, 0.0][rank];
        }
        let m = map.at(f64::from(lead.ms) / 1000.0);
        weight *= 0.7 + 0.3 * m.level;
        let twin = group.iter().skip(1).find(|o| o.band != lead.band && o.force > 60).copied();
        let held_ms = held(map, &lead).max(twin.map_or(0, |t| held(map, &t)));
        let group = map.sections.get(m.section).map_or(0, |s| s.group);
        let pick = Pick { ms: lead.ms, onset: lead, twin, held_ms, beat, step: step.unwrap_or(0), group };
        spots.push((weight, pick));
    }
    let mut order: Vec<usize> = (0..spots.len()).collect();
    order.sort_by(|a, b| spots[*b].0.total_cmp(&spots[*a].0).then(a.cmp(b)));
    // Les bruits faibles ne comptent que dans les niveaux élevés.
    let floor =
        order.get(spots.len() / 20).map_or(0.0, |i| spots[*i].0) * [0.35, 0.28, 0.2, 0.12][level as usize];
    let mut taken = vec![false; spots.len()];
    for i in order {
        let ms = spots[i].1.ms;
        let before = taken[..i].iter().rposition(|t| *t).is_none_or(|k| ms - spots[k].1.ms >= gap);
        let after = taken[i + 1..].iter().position(|t| *t).is_none_or(|k| spots[i + 1 + k].1.ms - ms >= gap);
        taken[i] = spots[i].0 >= floor && before && after;
    }
    spots.iter().zip(&taken).filter(|(_, t)| **t).map(|((_, p), _)| *p).collect()
}

/// Place dans le temps, en quarts (0 à 3), et rang du temps dans la mesure.
fn place(map: &TrackMap, ms: u32) -> (Option<u8>, Option<u8>) {
    if !map.on_beat() {
        return (None, None);
    }
    let i = map.beats_ms.partition_point(|b| *b <= ms + 30);
    let (Some(a), Some(b)) = (i.checked_sub(1).and_then(|k| map.beats_ms.get(k)), map.beats_ms.get(i)) else {
        return (None, None);
    };
    let length = f64::from(b - a).max(1.0);
    let at = (f64::from(ms) - f64::from(*a)) / length * 4.0;
    let near = at.round();
    let beat = ((i - 1) % 4 + 4 - usize::from(map.downbeat % 4)) % 4;
    let step = ((at - near).abs() * length / 4.0 <= 38.0).then_some((near.max(0.0) as u8) % 4);
    (step, Some(beat as u8))
}

/// Temps pendant lequel le registre de la note reste à la moitié de son niveau au moins.
fn held(map: &TrackMap, o: &Onset) -> u32 {
    if o.dry {
        return 0;
    }
    let band = usize::from(o.band.min(2));
    let from = (o.ms as f32 / 1000.0 * WAVE_RATE) as usize;
    let Some(rest) = map.wave.get(from..) else { return 0 };
    let peak = rest.iter().take(3).map(|w| w[band]).max().unwrap_or(0);
    let n = rest.iter().skip(1).take(60).take_while(|w| u16::from(w[band]) * 2 >= u16::from(peak)).count();
    (n as f32 / WAVE_RATE * 1000.0) as u32
}
