//! Prise de son : le dernier signal joué, pour l'analyse. Sans verrou.

use super::dsp::AtomicF32;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

/// Échantillons gardés : 0,34 s en stéréo à 192 kHz, 1,4 s à 48 kHz.
const SIZE: usize = 1 << 17;

/// Tampon circulaire écrit par le rappel audio, lu par le fil d'analyse.
pub struct Tap {
    data: Box<[AtomicF32]>,
    pos: AtomicUsize,
    pub rate: AtomicU32,
    /// Retard de l'appareil qui diffuse, en secondes : l'image l'attend.
    pub late: AtomicF32,
}

impl Default for Tap {
    fn default() -> Self {
        Self {
            data: (0..SIZE).map(|_| AtomicF32::default()).collect(),
            pos: AtomicUsize::new(0),
            rate: AtomicU32::new(48_000),
            late: AtomicF32::default(),
        }
    }
}

impl Tap {
    pub fn write(&self, stereo: &[f32]) {
        let start = self.pos.load(Ordering::Relaxed);
        for (i, s) in stereo.iter().enumerate() {
            self.data[(start + i) % SIZE].set(*s);
        }
        self.pos.store(start + stereo.len(), Ordering::Release);
    }

    /// Remplit `out` avec ce qui a été joué depuis `cursor`. Un lecteur trop en retard saute au
    /// son récent plutôt que de lire une zone en cours d'écriture.
    pub fn pull(&self, cursor: &mut usize, out: &mut Vec<[f32; 2]>) {
        let end = self.pos.load(Ordering::Acquire) & !1;
        let start = (*cursor).max(end.saturating_sub(SIZE / 2)).min(end);
        out.clear();
        out.extend((start..end).step_by(2).map(|i| [0, 1].map(|c| self.data[(i + c) % SIZE].get())));
        *cursor = end;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reader_gets_each_sample_once() {
        let tap = Tap::default();
        let (mut cursor, mut out) = (0, Vec::new());
        tap.write(&[1.0, 2.0, 3.0, 4.0]);
        tap.pull(&mut cursor, &mut out);
        assert_eq!(out, [[1.0, 2.0], [3.0, 4.0]]);
        tap.pull(&mut cursor, &mut out);
        assert!(out.is_empty());
        // Un lecteur dépassé garde la fin.
        let long: Vec<f32> = (0..SIZE * 3).map(|i| i as f32).collect();
        long.chunks(1000).for_each(|c| tap.write(c));
        tap.pull(&mut cursor, &mut out);
        assert_eq!((out.len(), out[out.len() - 1][1]), (SIZE / 4, (SIZE * 3 - 1) as f32));
    }
}
