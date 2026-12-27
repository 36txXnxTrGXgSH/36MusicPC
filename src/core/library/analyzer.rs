//! Analyse sonore en arrière-plan des titres qui n'en ont pas encore.

use super::Library;
use crate::audio::analysis;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Weak};
use std::time::Duration;
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN};

/// Deux fils au plus : l'analyse ne doit gêner ni un jeu ni la lecture.
const WORKERS: usize = 2;

#[derive(Debug, Default)]
pub struct AnalyzerState {
    pub enabled: AtomicBool,
    pub stop: AtomicBool,
    pub remaining: AtomicUsize,
}

pub fn start(lib: &Arc<Library>, state: Arc<AnalyzerState>) {
    let lib = Arc::downgrade(lib);
    let _ = std::thread::Builder::new().name("analyse-sonore".into()).spawn(move || {
        let mut failed = std::collections::HashSet::new();
        while !state.stop.load(Ordering::Relaxed) {
            if state.enabled.load(Ordering::Relaxed) {
                pass(&lib, &state, &mut failed);
            }
            for _ in 0..20 {
                if state.stop.load(Ordering::Relaxed) || lib.strong_count() == 0 {
                    return;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        }
    });
}

fn pass(lib: &Weak<Library>, state: &AnalyzerState, failed: &mut std::collections::HashSet<i64>) {
    let Some(lib) = lib.upgrade() else { return };
    let s = lib.snapshot();
    let todo: Vec<_> = s
        .tracks
        .iter()
        .filter(|t| !s.features.contains_key(&t.id) && !failed.contains(&t.id))
        .cloned()
        .collect();
    state.remaining.store(todo.len(), Ordering::Relaxed);
    if todo.is_empty() {
        return;
    }
    let next = AtomicUsize::new(0);
    let go = || state.enabled.load(Ordering::Relaxed) && !state.stop.load(Ordering::Relaxed);
    let bad = parking_lot::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..WORKERS {
            scope.spawn(|| {
                lower_priority();
                while let Some(t) = todo.get(next.fetch_add(1, Ordering::Relaxed)).filter(|_| go()) {
                    match analysis::analyze(&t.path, &go) {
                        Ok(f) => {
                            if let Err(e) = lib.save_features(t.id, &f) {
                                tracing::warn!("analyse non enregistrée : {e}");
                            }
                        }
                        Err(_) if !go() => return,
                        Err(e) => {
                            tracing::debug!("{} non analysé : {e}", t.path.display());
                            bad.lock().push(t.id);
                        }
                    }
                    state.remaining.fetch_sub(1, Ordering::Relaxed);
                }
            });
        }
        // Publie régulièrement les résultats pour la recherche de titres proches.
        let mut seen = todo.len();
        while go() && state.remaining.load(Ordering::Relaxed) > 0 {
            std::thread::sleep(Duration::from_millis(300));
            let left = state.remaining.load(Ordering::Relaxed);
            if seen - left >= 100 {
                seen = left;
                let _ = lib.reload();
            }
            if next.load(Ordering::Relaxed) >= todo.len() + WORKERS {
                break;
            }
        }
    });
    failed.extend(bad.into_inner());
    let _ = lib.reload();
}

fn lower_priority() {
    // SAFETY : agit sur le fil courant seulement, sans condition préalable.
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN);
    }
}
