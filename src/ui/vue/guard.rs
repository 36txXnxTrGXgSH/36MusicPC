//! Carte graphique perdue : egui ne sait pas la reprendre. L'écoute est enregistrée, puis
//! l'application se relance là où elle en était.

use m36_core::playback::PlaybackController;
use m36_core::playback::player::Player;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Argument de relance, suivi du nombre de reprises déjà faites.
pub const RESUME: &str = "--reprise";
/// Au-delà, le problème ne vient pas d'un incident passager.
pub const LIMIT: u32 = 3;

pub fn watch(device: &egui_wgpu::wgpu::Device, player: Arc<Player>, resumed: u32) {
    let done = AtomicBool::new(false);
    // M36_PERTE=3 : simule l'incident après trois secondes, pour l'essayer (débogage seulement).
    #[cfg(debug_assertions)]
    if let Some(secs) = std::env::var("M36_PERTE").ok().and_then(|s| s.parse().ok()).filter(|_| resumed == 0)
    {
        let player = player.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(secs));
            leave(&player, "perte simulée", 0);
        });
    }
    device.set_device_lost_callback(move |reason, message| {
        // La fermeture normale détruit aussi la carte : elle n'est pas un incident.
        if reason == egui_wgpu::wgpu::DeviceLostReason::Destroyed || done.swap(true, Ordering::AcqRel) {
            return;
        }
        leave(&player, &message, resumed);
    });
}

fn leave(player: &Player, message: &str, resumed: u32) {
    tracing::error!("carte graphique perdue : {message}");
    if let Err(e) = player.save_session() {
        tracing::error!("file non enregistrée : {e}");
    }
    if resumed < LIMIT {
        relaunch(resumed + 1, player.state().playing);
    }
    std::process::exit(3);
}

fn relaunch(count: u32, playing: bool) {
    let Ok(exe) = std::env::current_exe() else { return };
    // Les arguments d'origine restent, sauf une reprise précédente et les fichiers déjà ouverts.
    let mut args = Vec::new();
    let mut old = std::env::args_os().skip(1);
    while let Some(a) = old.next() {
        if a == "--donnees" {
            args.push(a);
            args.extend(old.next());
        }
    }
    args.extend([RESUME.into(), count.to_string().into()]);
    if playing {
        args.push("--lecture".into());
    }
    if let Err(e) = std::process::Command::new(exe).args(args).spawn() {
        tracing::error!("relance impossible : {e}");
    }
}
