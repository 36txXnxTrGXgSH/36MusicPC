//! Lancement de 36MusicPC : dossiers, journal, instance unique, puis fenêtre.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use m36_core::config::Config;
use m36_core::inbox;
use m36_core::library::{Library, scan};
use m36_core::paths::AppPaths;
use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Args {
    data: Option<PathBuf>,
    capture: Option<PathBuf>,
    gestures: bool,
    measure: Option<PathBuf>,
    /// Relances après une perte de la carte graphique.
    resumed: u32,
    play: bool,
    /// Fichiers à lire, dossiers à ajouter à la bibliothèque.
    open: Vec<PathBuf>,
}

fn args() -> Args {
    let mut out = Args::default();
    let mut list = std::env::args_os().skip(1);
    while let Some(a) = list.next() {
        match a.to_str() {
            Some("--donnees") => out.data = list.next().map(Into::into),
            Some("--capture") => out.capture = list.next().map(Into::into),
            Some("--gestes") => out.gestures = true,
            Some("--mesure") => out.measure = list.next().map(Into::into),
            Some("--lecture") => out.play = true,
            Some(m36_ui::RESUME) => {
                out.resumed = list.next().and_then(|n| n.to_str()?.parse().ok()).unwrap_or(1);
            }
            _ => out.open.push(a.into()),
        }
    }
    out
}

fn start_log(paths: &AppPaths) {
    // Un journal par lancement : le précédent est gardé, pas plus.
    let path = paths.log();
    let _ = std::fs::rename(&path, path.with_extension("ancien.log"));
    let filter = tracing_subscriber::EnvFilter::try_from_env("M36_LOG")
        .unwrap_or_else(|_| "warn,wgpu_hal=off,m36_core=info,m36_ui=info,m36_ia=info".into());
    let builder = tracing_subscriber::fmt().with_env_filter(filter).with_ansi(false);
    if let Ok(file) = std::fs::File::create(&path) {
        let _ = builder.with_writer(Mutex::new(file)).try_init();
    }
    std::panic::set_hook(Box::new(|info| tracing::error!("arrêt imprévu : {info}")));
}

fn run() -> Result<(), String> {
    m36_core::paths::ignore_nearby_dlls();
    let born = std::time::Instant::now();
    let args = args();
    let paths = match &args.data {
        Some(d) => AppPaths::at(d),
        None => AppPaths::locate(),
    }
    .map_err(|e| e.to_string())?;
    // Deux lancements sur les mêmes données se gêneraient : ce fichier n'accepte qu'un détenteur.
    let take = || {
        std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .open(paths.root().join("verrou"))
    };
    let mut lock = take();
    // Relance : l'ancien programme n'a peut-être pas fini de se fermer.
    for _ in 0..if args.resumed > 0 { 100 } else { 0 } {
        if lock.is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        lock = take();
    }
    let Ok(_lock) = lock else {
        // Déjà ouvert : lui confier les fichiers et le faire passer devant.
        m36_ui::assoc::yield_foreground();
        return inbox::send(&paths, &args.open).map_err(|e| e.to_string());
    };
    start_log(&paths);
    let mut config = Config::load(&paths.config());
    let library = Arc::new(Library::open(paths).map_err(|e| e.to_string())?);
    if args.capture.is_some() || args.gestures {
        for f in args.open.iter().filter(|f| f.is_dir()) {
            library.add_folder(f).map_err(|e| e.to_string())?;
        }
        // Essais silencieux.
        config.audio.mute = true;
        if let Some(dir) = &args.capture {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            scan::scan(&library, &Default::default()).map_err(|e| e.to_string())?;
        }
    }
    let mut open = args.open;
    if let Some(dir) = &args.measure {
        std::fs::create_dir_all(dir.join("images")).map_err(|e| e.to_string())?;
        // Le chargement fait partie de la mesure : c'est l'application qui le lance.
        for f in std::mem::take(&mut open).iter().filter(|f| f.is_dir()) {
            library.add_folder(f).map_err(|e| e.to_string())?;
        }
        m36_ui::measure::settle(&mut config);
    }
    m36_ui::run(m36_ui::Options {
        library,
        config,
        capture: args.capture,
        gestures: args.gestures,
        measure: args.measure,
        born,
        resumed: args.resumed,
        play: args.play,
        open,
    })
    .map_err(|e| e.to_string())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            tracing::error!("{e}");
            m36_ui::show_error(&e);
            ExitCode::FAILURE
        }
    }
}
