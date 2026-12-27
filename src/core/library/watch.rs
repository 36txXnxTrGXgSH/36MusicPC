//! Surveillance des dossiers : signale qu'une analyse est utile, une fois le calme revenu.

use crate::{CoreError, Result};
use crossbeam_channel::{Receiver, bounded, unbounded};
use notify::{EventKind, RecursiveMode, Watcher};
use std::path::PathBuf;
use std::time::Duration;

/// Tant qu'il existe, `changed` reçoit un message après chaque série de modifications.
pub struct FolderWatch {
    _watcher: notify::RecommendedWatcher,
    pub changed: Receiver<()>,
}

pub fn watch(folders: &[PathBuf], quiet: Duration) -> Result<FolderWatch> {
    let (raw_tx, raw_rx) = unbounded::<()>();
    let mut watcher = notify::recommended_watcher(move |e: notify::Result<notify::Event>| {
        // Les simples lectures ne comptent pas.
        if e.is_ok_and(|e| !matches!(e.kind, EventKind::Access(_))) {
            let _ = raw_tx.send(());
        }
    })
    .map_err(|e| CoreError::Invalid(e.to_string()))?;
    for f in folders.iter().filter(|f| f.is_dir()) {
        if let Err(e) = watcher.watch(f, RecursiveMode::Recursive) {
            tracing::warn!("{} non surveillé : {e}", f.display());
        }
    }
    let (tx, changed) = bounded(1);
    std::thread::Builder::new().name("surveillance".into()).spawn(move || {
        while raw_rx.recv().is_ok() {
            while raw_rx.recv_timeout(quiet).is_ok() {}
            let _ = tx.try_send(());
        }
    })?;
    Ok(FolderWatch { _watcher: watcher, changed })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_burst_gives_one_signal() {
        let dir = tempfile::tempdir().unwrap();
        let w = watch(&[dir.path().into()], Duration::from_millis(200)).unwrap();
        for i in 0..10 {
            std::fs::write(dir.path().join(format!("{i}.mp3")), b"x").unwrap();
        }
        assert!(w.changed.recv_timeout(Duration::from_secs(5)).is_ok());
        assert!(w.changed.recv_timeout(Duration::from_millis(500)).is_err());
    }
}
