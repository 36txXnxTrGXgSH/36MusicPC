//! Dernière trame publiée, sans verrou ni `unsafe`. Un seul fil écrit, plusieurs peuvent lire.

use bytemuck::Pod;
#[cfg(loom)]
use loom::sync::atomic::{AtomicU32, Ordering, fence};
use std::marker::PhantomData;
#[cfg(not(loom))]
use std::sync::atomic::{AtomicU32, Ordering, fence};

pub struct Shared<T> {
    /// Impair pendant une écriture : le lecteur recommence.
    turn: AtomicU32,
    data: Box<[AtomicU32]>,
    _t: PhantomData<fn(T) -> T>,
}

impl<T: Pod> Default for Shared<T> {
    fn default() -> Self {
        let zero = T::zeroed();
        let words: &[u32] = bytemuck::cast_slice(std::slice::from_ref(&zero));
        Self {
            turn: AtomicU32::new(0),
            data: words.iter().map(|w| AtomicU32::new(*w)).collect(),
            _t: PhantomData,
        }
    }
}

impl<T: Pod> Shared<T> {
    pub fn publish(&self, v: &T) {
        let words: &[u32] = bytemuck::cast_slice(std::slice::from_ref(v));
        let t = self.turn.load(Ordering::Relaxed);
        self.turn.store(t.wrapping_add(1), Ordering::Relaxed);
        fence(Ordering::Release);
        for (d, w) in self.data.iter().zip(words) {
            d.store(*w, Ordering::Relaxed);
        }
        self.turn.store(t.wrapping_add(2), Ordering::Release);
    }

    /// Copie la dernière trame dans `out`. Faux si une écriture a croisé chaque essai ; le
    /// contenu de `out` est alors à remplacer par la trame précédente.
    fn copy(&self, out: &mut T) -> bool {
        let words: &mut [u32] = bytemuck::cast_slice_mut(std::slice::from_mut(out));
        for _ in 0..4 {
            let t = self.turn.load(Ordering::Acquire);
            if t % 2 == 1 {
                std::hint::spin_loop();
                continue;
            }
            for (w, d) in words.iter_mut().zip(&self.data) {
                *w = d.load(Ordering::Relaxed);
            }
            fence(Ordering::Acquire);
            if self.turn.load(Ordering::Relaxed) == t {
                return true;
            }
        }
        false
    }

    /// Met `frame` à jour. `spare` sert de brouillon : une lecture ratée ne se voit jamais.
    pub fn read(&self, frame: &mut T, spare: &mut T) -> bool {
        let ok = self.copy(spare);
        if ok {
            *frame = *spare;
        }
        ok
    }
}

#[cfg(all(test, not(loom)))]
mod tests {
    use super::*;

    #[test]
    fn a_reader_never_sees_a_mixed_frame() {
        let s = Shared::<[f32; 256]>::default();
        let done = std::sync::atomic::AtomicBool::new(false);
        std::thread::scope(|sc| {
            sc.spawn(|| {
                let (mut f, mut spare) = ([0.0; 256], [0.0; 256]);
                let mut seen = 0;
                while !done.load(Ordering::Relaxed) || seen == 0 {
                    if s.read(&mut f, &mut spare) {
                        seen += 1;
                    }
                    assert!(f.iter().all(|v| *v == f[0]));
                }
            });
            (1..300_000).for_each(|i| s.publish(&[i as f32; 256]));
            done.store(true, Ordering::Relaxed);
        });
        let (mut f, mut spare) = ([0.0; 256], [0.0; 256]);
        assert!(s.read(&mut f, &mut spare) && f[255] == 299_999.0);
    }
}

/// `RUSTFLAGS="--cfg loom" cargo test -p m36-analyse --release loom`
#[cfg(all(test, loom))]
mod tests {
    use super::*;
    use bytemuck::Zeroable;

    #[repr(C)]
    #[derive(Clone, Copy, Pod, Zeroable)]
    struct Probe([u32; 2]);

    #[test]
    fn loom_every_interleaving_is_whole() {
        loom::model(|| {
            let s = loom::sync::Arc::new(Shared::<Probe>::default());
            let w = s.clone();
            let t = loom::thread::spawn(move || {
                w.publish(&Probe([1, 1]));
                w.publish(&Probe([2, 2]));
            });
            let (mut f, mut spare) = (Probe([0, 0]), Probe([0, 0]));
            s.read(&mut f, &mut spare);
            assert_eq!(f.0[0], f.0[1]);
            assert!(t.join().is_ok());
        });
    }
}
