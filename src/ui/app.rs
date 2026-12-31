//! État de l'application et boucle principale. Le dessin est dans les autres modules.

use crate::covers::Covers;
use crate::dialogs::Dialog;
use crate::media::SystemMedia;
use crate::model::{self, Group, GroupKind, List, View};
use crate::theme::{Theme, ThemeStore};
use crate::touch::Touch;
use crate::vue::scenes::LOOK;
use crate::{Result, UiError, fonts};
use crossbeam_channel::{Receiver, Sender, unbounded};
use eframe::egui_wgpu;
use egui::{Rect, Ui};
use m36_core::audio::listen::Listener;
use m36_core::config::{Config, Mode, Quality};
use m36_core::library::analyzer::{self, AnalyzerState};
use m36_core::library::artist::{self, ArtistInfo};
use m36_core::library::carte::Maps;
use m36_core::library::lyrics::{self, Lyrics};
use m36_core::library::playlists::Playlist;
use m36_core::library::watch::{self, FolderWatch};
use m36_core::library::{Library, Snapshot, Track, duplicates, scan, search};
use m36_core::playback::dj::Console;
use m36_core::playback::player::{Notice, Player};
use m36_core::playback::{Command, PlaybackController, PlayerState};
use m36_ia::assistant::Assistant;
use m36_ia::tools::{Screen, ScreenRequest};
use m36_visuals::Look;
use m36_visuals::engine::Engine;
use m36_visuals::engine::scene::Layer;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// Sans animation à l'écran depuis ce délai, leur mémoire est rendue.
const UNUSED: Duration = Duration::from_secs(8);

pub struct Options {
    pub library: Arc<Library>,
    pub config: Config,
    /// Mode d'essai : fenêtre sans focus, vues capturées en PNG, puis fermeture.
    pub capture: Option<PathBuf>,
    /// Joue une suite de clics et de touches simulés, vérifie leur effet, puis ferme.
    pub gestures: bool,
    /// Dossier où écrire la mesure de consommation, puis fermeture.
    pub measure: Option<PathBuf>,
    /// Lancement du programme, pour mesurer le temps jusqu'à la première image.
    pub born: Instant,
    /// Nombre de relances après une perte de la carte graphique, et lecture à reprendre.
    pub resumed: u32,
    pub play: bool,
    /// Fichiers ou dossiers à ouvrir au démarrage.
    pub open: Vec<PathBuf>,
}

/// Une scène, dans la liste des affichages que connaît l'assistant.
const SCENE: &str = "scene:";

/// Travail terminé hors de l'interface, à appliquer sur son fil.
pub type Job = Box<dyn FnOnce(&mut App) + Send>;

pub struct Toast {
    pub text: String,
    pub error: bool,
    pub until: Instant,
    /// Rappel bref d'un réglage : le suivant prend sa place.
    hint: bool,
}

pub struct App {
    pub ctx: egui::Context,
    pub library: Arc<Library>,
    pub player: Arc<Player>,
    pub console: Console,
    pub assistant: Assistant,
    pub config: Config,
    saved: Config,
    dirty_since: Option<Instant>,
    pub themes: ThemeStore,
    pub theme: Theme,
    theme_key: Option<(String, bool)>,
    pub covers: Covers,
    pub vue: crate::vue::View,
    pub extract: crate::extract::Saving,
    pub turntable: crate::platine::Turntable,
    pub arcade: crate::jeu::Arcade,
    /// Position de lecture lissée, pour les animations.
    pub place: f64,
    pub engine: Engine,
    pub state: PlayerState,
    pub snapshot: Arc<Snapshot>,
    asian: bool,
    checked_version: u64,
    pub view: View,
    pub history: Vec<View>,
    pub list: List,
    pub search: String,
    pub focus_search: bool,
    pub groups: HashMap<GroupKind, (u64, Arc<Vec<Group>>)>,
    pub playlists: Vec<Playlist>,
    pub list_version: u64,
    pub dialog: Option<Dialog>,
    pub toasts: Vec<Toast>,
    pub talking: bool,
    pub fullscreen: bool,
    pub panel_tab: crate::classic::PanelTab,
    pub settings_tab: crate::settings::Tab,
    pub settings_cache: crate::settings::Cache,
    pub touch: Touch,
    pub scan: Arc<scan::Progress>,
    pub analysis: Arc<AnalyzerState>,
    watcher: Option<FolderWatch>,
    watched: Option<Vec<PathBuf>>,
    pub jobs: (Sender<Job>, Receiver<Job>),
    media: Option<SystemMedia>,
    lyrics: (Option<i64>, Option<Lyrics>),
    pub artist: (String, u64, Option<ArtistInfo>),
    pub dt: f32,
    last_paint: Instant,
    /// Vrai si un visualiseur animé est à l'écran pendant cette image.
    pub animated: bool,
    moving: bool,
    /// Le programme se limite à deux cœurs.
    few_cores: bool,
    capture: Option<crate::capture::Capture>,
    gestures: Option<crate::gestures::Gestures>,
    measure: Option<crate::measure::Measure>,
    pub loading: crate::loading::Loading,
    pub looks_open: bool,
    pub mini: crate::mini::Mini,
    pub ranks: crate::rank::Ranks,
    /// Temps des visualiseurs, selon la vitesse choisie.
    pub visual_time: f64,
    /// Dossier du diaporama, ses images et l'heure de lecture.
    pub gallery: (Option<PathBuf>, Vec<PathBuf>, Option<Instant>),
    born: Option<Instant>,
    /// Dernière ouverture depuis l'Explorateur : les fichiers d'une même sélection arrivent un par un.
    opened: Option<Instant>,
}

pub fn run(options: Options) -> Result<()> {
    tracing::debug!("bibliothèque ouverte : {:.0} Mo", crate::usage::memory());
    let small = options.capture.is_some() || options.gestures;
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("36MusicPC")
        .with_app_id("36musicpc")
        .with_inner_size([1360.0, 820.0])
        .with_min_inner_size([520.0, 420.0]);
    if small {
        // Un écran resté en 640 × 480 rétrécirait la fenêtre des essais.
        viewport = viewport
            .with_active(false)
            .with_taskbar(false)
            .with_decorations(false)
            .with_clamp_size_to_monitor_size(false);
        // « M36_TAILLE=520x420 » : les mêmes essais dans une autre fenêtre.
        let size = std::env::var("M36_TAILLE").ok();
        let size = size.as_deref().and_then(|s| s.split_once('x'));
        if let Some((Ok(w), Ok(h))) = size.map(|(w, h)| (w.parse::<f32>(), h.parse::<f32>())) {
            viewport = viewport.with_inner_size([w, h]);
        }
    }
    if options.measure.is_some() {
        viewport = crate::measure::window(viewport);
    }
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icone.png")) {
        viewport = viewport.with_icon(icon);
    }
    let native = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: graphics(),
        persist_window: false,
        centered: true,
        ..Default::default()
    };
    eframe::run_native("36MusicPC", native, Box::new(|cc| Ok(Box::new(App::new(cc, options)?))))
        .map_err(|e| UiError::Window(e.to_string()))
}

/// Vulkan seul s'il répond : charger aussi DirectX 12 coûte une vingtaine de mégaoctets pour rien.
fn backends() -> egui_wgpu::wgpu::Backends {
    use egui_wgpu::wgpu::{Backends, DeviceType, Instance, InstanceDescriptor};
    if let Some(b) = Backends::from_env() {
        return b;
    }
    if std::env::var_os("M36_CARTE").is_none() {
        let mut d = InstanceDescriptor::new_without_display_handle();
        d.backends = Backends::VULKAN;
        let at = Instant::now();
        let found = pollster::block_on(Instance::new(d).enumerate_adapters(Backends::VULKAN));
        tracing::debug!("Vulkan : {} cartes en {} ms", found.len(), at.elapsed().as_millis());
        if found.iter().any(|a| a.get_info().device_type != DeviceType::Cpu) {
            return Backends::VULKAN;
        }
    }
    Backends::PRIMARY | Backends::GL
}

/// Carte graphique par défaut d'egui, avec la mesure du temps par couche si elle existe.
fn graphics() -> egui_wgpu::WgpuConfiguration {
    let mut c = egui_wgpu::WgpuConfiguration::default();
    if let egui_wgpu::WgpuSetup::CreateNew(new) = &mut c.wgpu_setup {
        new.instance_descriptor.backends = backends();
        let usual = new.device_descriptor.clone();
        // Essai sans carte graphique : « M36_CARTE=basic » prend le rendu logiciel de Windows.
        if let Ok(name) = std::env::var("M36_CARTE") {
            new.native_adapter_selector = Some(Arc::new(move |all, _| {
                let wanted = name.to_lowercase();
                all.iter()
                    .find(|a| a.get_info().name.to_lowercase().contains(&wanted))
                    .cloned()
                    .ok_or_else(|| format!("aucune carte « {wanted} »"))
            }));
        }
        new.device_descriptor = Arc::new(move |adapter| {
            let mut d = usual(adapter);
            use egui_wgpu::wgpu::Features;
            d.required_features |=
                adapter.features() & (Features::TIMESTAMP_QUERY | Features::RG11B10UFLOAT_RENDERABLE);
            // Réserver par petits blocs : 256 Mo d'avance ne servent à rien à un lecteur de musique.
            d.memory_hints = egui_wgpu::wgpu::MemoryHints::Manual {
                suballocated_device_memory_block_size: 4 << 20..64 << 20,
            };
            d
        });
    }
    c
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, o: Options) -> Result<Self> {
        let ctx = cc.egui_ctx.clone();
        fonts::install(&ctx, false);
        if let Some(state) = &cc.wgpu_render_state {
            m36_visuals::engine::init(state);
        }
        tracing::debug!("fenêtre prête : {:.0} Mo", crate::usage::memory());
        let player = Player::start(o.library.clone(), &o.config.audio)?;
        if let Err(e) = player.restore_session() {
            tracing::warn!("reprise de la file : {e}");
        }
        let media = SystemMedia::new(cc, player.clone());
        let analysis = Arc::new(AnalyzerState::default());
        analysis
            .enabled
            .store(o.config.library.analyze && o.capture.is_none() && !o.gestures, Ordering::Relaxed);
        analyzer::start(&o.library, analysis.clone());
        let themes = ThemeStore::load(&o.library.paths.themes());
        let theme = themes.resolve(&o.config.ui.theme, true);
        let ranks = crate::rank::Ranks::new(&theme, o.config.ui.quality_colors);
        let engine = Engine::new(m36_visuals::registry());
        let mut vue = crate::vue::View::new(
            Listener::start(player.engine().tap.clone()),
            Maps::start(&o.library),
            o.library.paths.scenes(),
        );
        vue.software = cc
            .wgpu_render_state
            .as_ref()
            .is_some_and(|s| s.adapter.get_info().device_type == egui_wgpu::wgpu::DeviceType::Cpu);
        let card = cc.wgpu_render_state.as_ref().map(|s| s.adapter.get_info());
        tracing::debug!("lecteur prêt : {:.0} Mo", crate::usage::memory());
        let screen = Screen {
            visuals: engine
                .visuals
                .iter()
                .map(|v| (v.info().id.to_string(), v.info().name.to_string()))
                .chain(vue.stages.all.iter().map(|s| (format!("{SCENE}{}", s.name), s.name.clone())))
                .collect(),
            themes: themes.all.iter().map(|t| t.name.clone()).collect(),
        };
        if let Some(state) = &cc.wgpu_render_state {
            // Une mesure interrompue ne se relance pas : son rapport dit où elle s'est arrêtée.
            let tries = if o.measure.is_some() { crate::vue::guard::LIMIT } else { o.resumed };
            crate::vue::guard::watch(&state.device, player.clone(), tries);
        }
        let mut app = Self {
            born: Some(o.born),
            covers: Covers::new(ctx.clone(), o.library.paths.covers()),
            console: Console::new(player.clone()),
            assistant: Assistant::start(player.clone(), o.config.voice.clone(), screen),
            snapshot: o.library.snapshot(),
            playlists: o.library.playlists().unwrap_or_default(),
            saved: o.config.clone(),
            config: o.config,
            state: player.state(),
            library: o.library,
            player,
            ctx,
            dirty_since: None,
            themes,
            theme,
            theme_key: None,
            vue,
            extract: Default::default(),
            turntable: Default::default(),
            arcade: Default::default(),
            place: 0.0,
            engine,
            asian: false,
            checked_version: 0,
            view: View::Groups(GroupKind::Album),
            history: Vec::new(),
            list: List::default(),
            search: String::new(),
            focus_search: false,
            groups: HashMap::new(),
            list_version: 0,
            dialog: None,
            toasts: Vec::new(),
            talking: false,
            fullscreen: false,
            panel_tab: Default::default(),
            settings_tab: Default::default(),
            settings_cache: Default::default(),
            touch: Touch::default(),
            scan: Arc::default(),
            analysis,
            watcher: None,
            watched: None,
            jobs: unbounded(),
            media,
            lyrics: (None, None),
            artist: Default::default(),
            dt: 0.016,
            last_paint: Instant::now(),
            animated: false,
            moving: false,
            few_cores: false,
            capture: o.capture.map(crate::capture::Capture::new),
            gestures: o.gestures.then(crate::gestures::Gestures::new),
            measure: o.measure.map(|d| crate::measure::Measure::new(d, o.born, card)),
            loading: Default::default(),
            looks_open: false,
            mini: Default::default(),
            ranks,
            visual_time: 0.0,
            gallery: Default::default(),
            opened: None,
        };
        if app.capture.is_none() && app.library.folders().is_ok_and(|f| !f.is_empty()) {
            app.start_scan(false);
        }
        if o.play {
            app.player.execute(Command::Play);
        }
        if !app.trial() {
            app.open_paths(o.open, true);
            if !app.config.ui.asked_default {
                app.config.ui.asked_default = true;
                app.dialog = Some(Dialog::DefaultApp);
            }
        }
        if app.config.ui.kiosk && app.config.ui.mode == Mode::Touch {
            app.set_fullscreen(&cc.egui_ctx, true);
        }
        if app.vue.software && app.config.ui.quality == Quality::Auto {
            app.info(
                "Aucune carte graphique : la pochette remplace les animations. Choisissez une qualité dans Réglages → Affichage pour les afficher quand même.",
            );
        }
        Ok(app)
    }

    /// Essai automatique : rien n'est enregistré, rien ne tourne en fond.
    pub fn trial(&self) -> bool {
        self.capture.is_some() || self.gestures.is_some()
    }

    /// Vrai si une animation bougeait à l'image précédente.
    pub fn animated_before(&self) -> bool {
        self.moving
    }

    pub fn measuring(&self) -> bool {
        self.measure.is_some()
    }

    /// Début de l'image en cours.
    pub fn last_paint(&self) -> Instant {
        self.last_paint
    }

    // --- Messages et travaux -------------------------------------------------------------

    pub fn info(&mut self, text: impl Into<String>) {
        self.toast(text.into(), false);
    }

    /// Nom du réglage qui vient de changer.
    pub fn hint(&mut self, text: impl Into<String>) {
        self.toasts.retain(|t| !t.hint);
        self.toast(text.into(), false);
        if let Some(t) = self.toasts.last_mut() {
            (t.hint, t.until) = (true, Instant::now() + Duration::from_millis(1600));
        }
    }

    pub fn error(&mut self, e: impl std::fmt::Display) {
        tracing::warn!("{e}");
        self.toast(e.to_string(), true);
    }

    fn toast(&mut self, text: String, error: bool) {
        // Le même message répété ne s'empile pas.
        self.toasts.retain(|t| t.text != text);
        let secs = if error { 8 } else { 4 };
        self.toasts.push(Toast {
            text,
            error,
            until: Instant::now() + Duration::from_secs(secs),
            hint: false,
        });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    /// Montre l'erreur s'il y en a une, sinon rend la valeur.
    pub fn check<T, E: std::fmt::Display>(&mut self, r: std::result::Result<T, E>) -> Option<T> {
        r.map_err(|e| self.error(e)).ok()
    }

    /// Exécute `work` hors de l'interface puis `done` dessus.
    pub fn background<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> T + Send + 'static,
        done: impl FnOnce(&mut App, T) + Send + 'static,
    ) {
        let (tx, ctx) = (self.jobs.0.clone(), self.ctx.clone());
        let spawned = std::thread::Builder::new().name("travail".into()).spawn(move || {
            let r = work();
            let _ = tx.send(Box::new(move |app| done(app, r)));
            ctx.request_repaint();
        });
        if let Err(e) = spawned {
            tracing::error!("{e}");
        }
    }

    // --- Bibliothèque --------------------------------------------------------------------

    pub fn pick_folder(&mut self) {
        self.background(
            || rfd::FileDialog::new().set_title("Choisir un dossier de musique").pick_folder(),
            |app, dir| {
                if let Some(d) = dir {
                    app.add_folder(&d);
                }
            },
        );
    }

    pub fn add_folder(&mut self, dir: &std::path::Path) {
        let r = self.library.add_folder(dir);
        if self.check(r).is_some() {
            self.start_scan(true);
        }
    }

    /// Ouvre des fichiers et des dossiers venus de Windows. Un dossier rejoint la bibliothèque ;
    /// un fichier se lit tout de suite, ou s'ajoute à la file.
    pub fn open_paths(&mut self, paths: Vec<PathBuf>, play: bool) {
        let (dirs, files): (Vec<_>, Vec<_>) = paths.into_iter().partition(|p| p.is_dir());
        for d in &dirs {
            self.add_folder(d);
        }
        let count = files.len();
        let files: Vec<_> = files.into_iter().filter(|f| m36_core::audio::decode::is_audio(f)).collect();
        if files.len() < count {
            self.error("Seuls les fichiers audio peuvent être lus");
        }
        if files.is_empty() {
            return;
        }
        let lib = self.library.clone();
        self.background(
            move || lib.open_files(&files),
            move |app, (ids, failed)| {
                if let Some((p, e)) = failed.first() {
                    app.error(format!("{} : {e}", p.file_name().unwrap_or_default().to_string_lossy()));
                }
                if ids.is_empty() {
                    return;
                }
                app.snapshot = app.library.snapshot();
                // Une sélection de l'Explorateur arrive en plusieurs envois : la suite va dans la file.
                let same = app.opened.is_some_and(|t| t.elapsed() < Duration::from_secs(3));
                if play && !same {
                    app.player.execute(Command::PlayTracks { ids, start: 0 });
                } else {
                    app.player.execute(Command::Enqueue(ids.clone()));
                    if !play {
                        app.info(format!("{} dans la file", model::count_tracks(ids.len())));
                    }
                }
                if play {
                    app.opened = Some(Instant::now());
                }
            },
        );
    }

    /// Relit les dossiers. `asked` : l'utilisateur attend un bilan.
    pub fn start_scan(&mut self, asked: bool) {
        self.loading.asked |= asked;
        if asked {
            self.loading.hidden = false;
        }
        if self.loading.since.is_some() {
            self.loading.again = true;
            return;
        }
        self.loading.since = Some(Instant::now());
        let (lib, progress) = (self.library.clone(), self.scan.clone());
        self.background(
            move || scan::scan(&lib, &progress),
            |app, r| {
                if std::mem::take(&mut app.loading.again) {
                    app.loading.since = None;
                    app.check(r);
                    app.start_scan(false);
                    return;
                }
                let Some(r) = app.check(r) else {
                    app.loading.since = None;
                    return;
                };
                app.reload_playlists();
                app.loading_finished(&r);
                let mut parts = Vec::new();
                for (n, what) in [
                    (r.added, "ajouté"),
                    (r.updated, "mis à jour"),
                    (r.moved, "déplacé"),
                    (r.removed, "retiré"),
                ] {
                    if n > 0 {
                        let s = if n > 1 && what != "mis à jour" { "s" } else { "" };
                        parts.push(format!("{} {what}{s}", model::count_tracks(n)));
                    }
                }
                if !parts.is_empty() && r.added < 20 {
                    app.info(parts.join(", "));
                }
                if !r.failed.is_empty() {
                    app.error(format!("{} fichiers illisibles, voir le journal", r.failed.len()));
                    for (p, e) in &r.failed {
                        tracing::warn!("illisible : {} : {e}", p.display());
                    }
                }
                for d in &r.offline {
                    app.error(format!("Dossier absent : {}", d.display()));
                }
            },
        );
    }

    /// Applique un changement d'affichage demandé par l'IA locale.
    fn apply_request(&mut self, r: ScreenRequest) {
        match r {
            ScreenRequest::Theme(name) => self.config.ui.theme = name,
            ScreenRequest::Visual(id) => {
                match id.strip_prefix(SCENE) {
                    Some(name) => self.choose_scene(Some(name.into())),
                    None => self.choose_visual(&id),
                }
                if self.config.ui.mode == Mode::Touch {
                    self.touch.show_playing();
                } else {
                    self.go(View::Visual);
                }
            }
            ScreenRequest::Touch(on) => self.config.ui.mode = if on { Mode::Touch } else { Mode::Classic },
            ScreenRequest::Equalizer(bands) => {
                self.config.audio.eq_on = true;
                self.config.audio.eq = bands;
                self.player.set_equalizer(true, bands);
            }
        }
    }

    pub fn reload_playlists(&mut self) {
        let r = self.library.playlists();
        if let Some(p) = self.check(r) {
            self.playlists = p;
        }
        self.list_version += 1;
    }

    pub fn import_playlist(&mut self) {
        let lib = self.library.clone();
        self.background(
            move || {
                let file = rfd::FileDialog::new().add_filter("Playlist", &["m3u", "m3u8"]).pick_file()?;
                Some(lib.import_playlist(&file))
            },
            |app, r| {
                let Some(r) = r else { return };
                if let Some((id, missing)) = app.check(r) {
                    app.reload_playlists();
                    app.go(View::Playlist(id));
                    if missing > 0 {
                        app.info(format!("{} absents de la bibliothèque", model::count_tracks(missing)));
                    }
                }
            },
        );
    }

    pub fn export_playlist(&mut self, name: &str, ids: Vec<i64>) {
        let (lib, name) = (self.library.clone(), m36_core::library::organize::sanitize(name));
        self.background(
            move || {
                let to = rfd::FileDialog::new()
                    .set_file_name(format!("{name}.m3u8"))
                    .add_filter("Playlist", &["m3u8"])
                    .save_file()?;
                Some(lib.export_playlist(&ids, &to))
            },
            |app, r| {
                if let Some(r) = r
                    && app.check(r).is_some()
                {
                    app.info("Playlist exportée");
                }
            },
        );
    }

    pub fn set_favorite(&mut self, ids: &[i64], on: bool) {
        for id in ids {
            let r = self.library.set_favorite(*id, on);
            if self.check(r).is_none() {
                return;
            }
        }
    }

    pub fn toggle_recording(&mut self) {
        if self.player.is_recording() {
            self.player.stop_recording();
            self.info("Enregistrement terminé");
        } else {
            let p = self.player.start_recording();
            self.info(format!("Enregistrement dans {}", p.display()));
        }
    }

    pub fn find_duplicates(&mut self) {
        let s = self.snapshot.clone();
        self.background(
            move || duplicates::find(&s.tracks),
            |app, groups| {
                if app.view == View::Duplicates {
                    app.info(match groups.len() {
                        0 => "Aucun doublon trouvé".into(),
                        n => format!("{n} groupes de doublons"),
                    });
                    app.list.sort.clear();
                    app.list.set(groups.into_iter().flatten().collect());
                }
            },
        );
    }

    // --- Navigation ----------------------------------------------------------------------

    pub fn go(&mut self, view: View) {
        if view == self.view {
            return;
        }
        let old = std::mem::replace(&mut self.view, view);
        self.history.push(old);
        if self.history.len() > 50 {
            self.history.remove(0);
        }
        self.enter();
    }

    pub fn back(&mut self) {
        if let Some(v) = self.history.pop() {
            self.view = v;
            self.enter();
        }
    }

    fn enter(&mut self) {
        self.list = List::default();
        self.search.clear();
        if self.view == View::Duplicates {
            self.find_duplicates();
        }
    }

    pub fn set_fullscreen(&mut self, ctx: &egui::Context, on: bool) {
        self.fullscreen = on;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
    }

    pub fn groups_of(&mut self, kind: GroupKind) -> Arc<Vec<Group>> {
        let version = self.snapshot.version;
        if let Some((v, g)) = self.groups.get(&kind)
            && *v == version
        {
            return g.clone();
        }
        let g = Arc::new(model::groups(&self.snapshot.tracks, kind));
        self.groups.insert(kind, (version, g.clone()));
        g
    }

    /// Titres d'une vue, avant recherche et tri.
    pub fn tracks_of(&mut self, view: &View) -> Vec<Arc<Track>> {
        let s = self.snapshot.clone();
        let by_ids = |ids: Vec<i64>| ids.into_iter().filter_map(|i| s.get(i).cloned()).collect::<Vec<_>>();
        match view {
            // L'ordre des albums est déjà calculé pour la grille.
            View::Tracks => by_ids(
                self.groups_of(GroupKind::Album).iter().flat_map(|g| g.tracks.iter().copied()).collect(),
            ),
            View::Group(k, key) => model::group_tracks(&s, *k, key),
            View::Favorites => s.tracks.iter().filter(|t| t.favorite).cloned().collect(),
            View::Played => {
                let r = self.library.history(500);
                let mut seen = std::collections::HashSet::new();
                let ids = self.check(r).unwrap_or_default().into_iter().map(|(id, _)| id);
                by_ids(ids.filter(|id| seen.insert(*id)).collect())
            }
            View::Added => {
                let mut v = s.tracks.clone();
                v.sort_by_key(|t| std::cmp::Reverse(t.added_at));
                v.truncate(300);
                v
            }
            View::Rare => {
                let r = self.library.rarely_played(500);
                by_ids(self.check(r).unwrap_or_default())
            }
            View::Similar(id) => by_ids(self.library.similar(*id, 60).into_iter().map(|x| x.0).collect()),
            View::Playlist(id) => match self.playlists.iter().find(|p| p.id == *id).cloned() {
                Some(Playlist { rules: Some(r), .. }) => r.evaluate(&s),
                Some(_) => {
                    let r = self.library.playlist_tracks(*id);
                    by_ids(self.check(r).unwrap_or_default())
                }
                None => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    /// Recalcule la liste si la vue, la recherche ou la bibliothèque a changé.
    pub fn refresh_list(&mut self) {
        let key = (self.view.clone(), self.search.clone(), self.snapshot.version, self.list_version);
        if self.list.key.as_ref() == Some(&key) {
            return;
        }
        if self.view == View::Duplicates {
            // Les doublons viennent d'un calcul à part : on met seulement les titres à jour.
            let s = self.snapshot.clone();
            let rows = self.list.rows.iter().filter_map(|t| s.get(t.id).cloned()).collect();
            self.list.set(rows);
        } else {
            let view = self.view.clone();
            let mut rows = self.tracks_of(&view);
            if !self.search.trim().is_empty() {
                rows = search::search(&rows, &self.search);
            }
            self.list.set(rows);
        }
        self.list.key = Some(key);
    }

    pub fn play_list_from(&mut self, index: usize) {
        self.player.execute(Command::PlayTracks { ids: self.list.ids(), start: index });
    }

    pub fn load_deck(&mut self, deck: usize, track: Arc<Track>) {
        self.console.load(deck, track);
        self.go(View::Mixer);
    }

    // --- Visualiseurs --------------------------------------------------------------------

    pub fn visual_index(&self) -> usize {
        self.engine.find(&self.config.ui.visual).unwrap_or(0)
    }

    /// Dessine la scène ou le visualiseur choisi, ou celui donné par `forced`.
    pub fn paint_visual(&mut self, ui: &mut Ui, rect: Rect, forced: Option<&str>) {
        if forced.is_none() {
            self.direct();
        }
        // Sans carte graphique, une animation bloquerait l'ordinateur ; une qualité choisie à la
        // main l'autorise quand même.
        let still = self.vue.software && self.config.ui.quality == Quality::Auto;
        let forced = if still { Some("pochette") } else { forced };
        let scene = self.staged(forced);
        let uses = |id: &str| scene.active().any(|(_, l)| l.animation == id);
        let track = self.state.track.clone();
        let id = track.as_ref().map(|t| t.id);
        if uses("paroles") && self.lyrics.0 != id {
            self.lyrics = (id, track.as_ref().and_then(|t| lyrics::load(&t.path)));
        }
        let artist_name = track.as_ref().map(|t| t.album_owner().to_string()).unwrap_or_default();
        if uses("artiste") && (self.artist.0 != artist_name || self.artist.1 != self.snapshot.version) {
            let i =
                (!artist_name.is_empty()).then(|| artist::load(&self.library, &self.snapshot, &artist_name));
            self.artist = (artist_name, self.snapshot.version, i);
        }
        let cover = track.as_ref().and_then(|t| self.covers.track(t, true));
        let mut text = self.text_settings(cover.map(|c| c.dominant));
        // Ni sur le terrain d'un jeu, ni sur une pochette imposée.
        text.text.on &= forced.is_none() && self.view != View::Game;
        let options = m36_visuals::Options {
            slideshow_dir: self.config.ui.slideshow_dir.clone(),
            slideshow_secs: self.config.ui.slideshow_secs,
            slideshow_on_beat: self.config.ui.slideshow_on_beat,
            slideshow_first: self.config.ui.slideshow_first.clone(),
            slideshow_memory: (!self.trial()).then(|| self.library.paths.slideshow()),
            slideshow_title: self.config.ui.slideshow_title,
            particles: self.config.ui.particles,
            transition: self.config.ui.transition,
            react: self.config.ui.react,
            text,
        };
        // En pause, le temps des animations ralentit puis s'arrête.
        let dt = self.dt * self.flow();
        self.visual_time += f64::from(dt);
        let dominant = cover.map(|c| c.dominant);
        let staged = scene.name == self.scene_name().unwrap_or_default();
        let (look, palette, speed) =
            self.resolve_look(if staged { LOOK } else { &scene.layers[0].animation }, dominant);
        // Dans une scène, les couleurs communes tiennent les couches ensemble.
        let looks = |l: &Layer| {
            let mut p = palette;
            if let Some(c) = l.colors {
                [p.accent, p.secondary, p.background] = c.map(crate::looks::rgb);
            }
            let k = Look { variant: l.variant, intensity: look.intensity * l.intensity, ..look };
            (k, p, speed * l.speed)
        };
        let taken = still || forced.is_some() || self.view == View::Game;
        let hand =
            if !taken && self.plays_vinyl(&scene) { self.scratch(ui, rect) } else { Default::default() };
        let quality = self.state.info.quality();
        let pointer = ui.input(|i| {
            let p = i.pointer.hover_pos().filter(|p| rect.contains(*p));
            p.filter(|_| i.pointer.time_since_last_movement() < 2.5).map(|p| (p - rect.min) / rect.size())
        });
        let avatar = self.assistant.view().state;
        let empty = "Rien en lecture";
        let frame = m36_visuals::Frame {
            sound: &self.vue.sound.frame,
            dt,
            real: self.dt,
            held: self.held(),
            time: self.visual_time,
            playing: self.state.playing,
            position: self.place,
            duration: self.state.duration,
            title: track.as_ref().map_or(self.state.stream.as_deref().unwrap_or(empty), |t| &t.title),
            artist: track.as_ref().map_or("", |t| &t.artist),
            album: track.as_ref().map_or("", |t| &t.album),
            genre: track.as_ref().map_or("", |t| &t.genre),
            year: track.as_ref().and_then(|t| t.year),
            quality: if track.is_some() || self.state.stream.is_some() { &quality } else { "" },
            cover,
            lyrics: self.lyrics.1.as_ref().filter(|_| self.lyrics.0 == id),
            artist_info: self.artist.2.as_ref(),
            stream: self.state.stream.as_deref(),
            avatar,
            palette,
            options: &options,
            look,
            map: self.vue.map.as_deref(),
            moment: self.vue.moment,
            tier: self.vue.tier(),
            backdrop: true,
            path: Default::default(),
            hand,
            pointer,
        };
        let mut engine = std::mem::take(&mut self.engine);
        engine.paint(ui, rect, &scene, &frame, &looks);
        self.animated |= engine.fading || (engine.animated && dt > 0.0) || self.turntable.busy();
        self.engine = engine;
        self.fader_bar(ui, rect, hand);
        self.vue.rect = Some(rect);
        self.vue.shown = Some(Instant::now());
        if self.config.ui.view_info && forced.is_none() && self.view != View::Game {
            self.view_info(ui, rect);
        }
    }

    // --- Entretien à chaque passage ------------------------------------------------------

    fn sync_theme(&mut self, ctx: &egui::Context) {
        let dark = ctx.system_theme() != Some(egui::Theme::Light);
        let key = (self.config.ui.theme.clone(), dark);
        if self.theme_key.as_ref() != Some(&key) {
            self.theme = self.themes.resolve(&key.0, dark);
            self.theme.apply(ctx);
            self.theme_key = Some(key);
            self.sync_ranks();
        }
        let zoom = self.config.ui.scale.clamp(0.8, 2.0);
        if (ctx.zoom_factor() - zoom).abs() > 0.001 {
            ctx.set_zoom_factor(zoom);
        }
    }

    pub fn sync_ranks(&mut self) {
        self.ranks = crate::rank::Ranks::new(&self.theme, self.config.ui.quality_colors);
    }

    pub fn refresh_theme(&mut self) {
        self.theme_key = None;
    }

    fn sync_config(&mut self) {
        // Pendant l'écoute vocale, le volume baissé n'est pas celui de l'utilisateur.
        if !self.assistant.view().listening {
            let a = &mut self.config.audio;
            (a.shuffle, a.repeat) = (self.state.shuffle, self.state.repeat);
            // Pendant une diffusion, c'est le volume de l'appareil.
            if self.player.cast.volume().is_none() {
                (a.volume, a.mute) = (self.state.volume, self.state.mute);
            }
            // La vitesse d'une partie n'est pas un réglage de l'auditeur.
            a.tempo = self.arcade.tempo.unwrap_or(self.state.tempo);
        }
        if self.config == self.saved {
            self.dirty_since = None;
            return;
        }
        let since = *self.dirty_since.get_or_insert_with(Instant::now);
        if since.elapsed() > Duration::from_millis(800) {
            self.save_config();
        }
    }

    fn save_config(&mut self) {
        let r = self.config.save(&self.library.paths.config());
        self.check(r);
        self.saved = self.config.clone();
        self.dirty_since = None;
    }

    fn sync_watcher(&mut self) {
        let wanted = self.config.library.watch.then(|| self.library.folders().unwrap_or_default());
        if wanted != self.watched {
            self.watcher = wanted.as_ref().filter(|f| !f.is_empty()).and_then(|f| {
                watch::watch(f, Duration::from_secs(3))
                    .inspect_err(|e| tracing::warn!("surveillance des dossiers : {e}"))
                    .ok()
            });
            self.watched = wanted;
        }
        if self.watcher.as_ref().is_some_and(|w| w.changed.try_recv().is_ok()) {
            self.start_scan(false);
        }
    }
}

impl eframe::App for App {
    /// Appelé même quand la fenêtre est réduite.
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.watch_cover(frame);
        // Plus d'animation à l'écran : la carte graphique retrouve toute sa mémoire.
        if self.vue.shown.is_some_and(|t| t.elapsed() > UNUSED) {
            self.vue.shown = None;
            if let Some(state) = frame.wgpu_render_state() {
                m36_visuals::engine::release(state);
            }
            self.engine.rest();
        }
        self.rest_game(frame);
        while let Ok(job) = self.jobs.1.try_recv() {
            job(self);
        }
        self.state = self.player.state();
        self.snapshot = self.library.snapshot();
        if self.checked_version != self.snapshot.version {
            self.checked_version = self.snapshot.version;
            if !self.asian
                && self.snapshot.tracks.iter().any(|t| {
                    fonts::is_asian(&t.title) || fonts::is_asian(&t.artist) || fonts::is_asian(&t.album)
                })
            {
                self.asian = true;
                fonts::install(ctx, true);
            }
        }
        for n in self.player.notices() {
            match n {
                Notice::Info(t) => self.info(t),
                Notice::Error(t) => self.error(t),
            }
        }
        if !self.trial()
            && let Some(paths) = m36_core::inbox::take(&self.library.paths)
        {
            // Un fichier ouvert se joue dans le mini lecteur ; l'application relancée rend la grande fenêtre.
            if self.mini.open && paths.is_empty() {
                self.leave_mini(ctx);
            } else if !self.mini.open {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
            self.open_paths(paths, true);
        }
        while let Some(r) = self.assistant.screen_request() {
            self.apply_request(r);
        }
        let lib = self.library.clone();
        if let Some(m) = &mut self.media {
            m.update(&self.state, |t| lib.cover_path(t));
        }
        if !self.trial() {
            self.sync_watcher();
            self.sync_config();
            self.vue.stages.save_when_idle();
        }
        if let Some(m) = &mut self.measure {
            m.keep_open(ctx);
        }
        self.sync_theme(ctx);
        let active = self.state.playing || self.scan.running.load(Ordering::Relaxed);
        let still = self.vue.software && self.config.ui.quality == Quality::Auto && self.view != View::Game;
        if self.few_cores != still {
            self.few_cores = still;
            crate::usage::few_cores(still);
        }
        // Chaque image dessinée par le processeur lui coûte cher : les secondes suffisent.
        let wait = match (still, active) {
            (false, true) => 250,
            (false, false) | (true, true) => 1000,
            (true, false) => 2000,
        };
        ctx.request_repaint_after(Duration::from_millis(wait));
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if let Some(mut g) = self.gestures.take() {
            g.step(self, ctx, raw);
            self.gestures = Some(g);
        }
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.dt = self.last_paint.elapsed().as_secs_f32().clamp(0.001, 0.1);
        self.last_paint = Instant::now();
        if let Some(born) = self.born.take_if(|_| ctx.cumulative_pass_nr() > 0) {
            // La première image vient d'être envoyée à l'écran.
            tracing::info!(
                "première image en {} ms, {:.0} Mo de mémoire",
                born.elapsed().as_millis(),
                crate::usage::memory()
            );
        }
        self.covers.poll();
        // Cachée, la fenêtre n'est appelée que pour le mini lecteur : rien d'autre à dessiner.
        if self.mini.away() {
            self.show_mini(&ctx);
            return;
        }
        self.breathe();
        self.listen();
        self.moving = std::mem::take(&mut self.animated);
        self.vue.rect = None;
        if let Some(mut c) = self.capture.take() {
            c.step(self, &ctx);
            self.capture = Some(c);
        }
        if let Some(mut m) = self.measure.take() {
            m.step(self, &ctx);
            self.measure = Some(m);
        }
        self.handle_shortcuts(&ctx);
        // Dépôt depuis l'Explorateur : dans la file si elle est affichée, sinon lecture immédiate.
        let dropped: Vec<_> =
            ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !dropped.is_empty() {
            let queue = self.queue_visible();
            self.open_paths(dropped, !queue);
        }
        self.watch_game();
        self.leave_turntable();
        match self.config.ui.mode {
            _ if self.view == View::Game => self.game_view(ui),
            Mode::Classic => self.classic(ui),
            Mode::Touch => self.touch_mode(ui),
        }
        self.show_mini(&ctx);
        self.show_dialog(&ctx);
        if !self.arcade.playing() {
            self.show_loading(&ctx);
        }
        self.show_looks(&ctx);
        self.show_control(&ctx);
        self.take_shot(&ctx);
        self.film(&ctx);
        self.drop_hint(&ctx);
        self.show_toasts(&ctx);
        let filmed = self.vue.film.as_ref().is_some_and(|f| f.rolling());
        self.toasts.retain(|t| filmed || t.until > Instant::now());
        // Échap ferme d'abord le menu ouvert, sans quitter la vue.
        self.vue.popup = ctx.any_popup_open();
        let voice = self.assistant.view();
        if self.animated || voice.listening || self.touch.moving() {
            self.schedule(&ctx);
        } else if self.covers.is_loading() {
            ctx.request_repaint_after(Duration::from_millis(60));
        }
    }

    fn on_exit(&mut self) {
        self.analysis.stop.store(true, Ordering::Relaxed);
        self.scan.cancel.store(true, Ordering::Relaxed);
        self.player.stop_recording();
        self.close_film();
        self.engine.rest();
        if let Some(m) = &mut self.measure {
            m.finish();
        }
        if !self.trial() {
            self.save_config();
            self.vue.stages.flush();
            if let Err(e) = self.player.save_session() {
                tracing::warn!("file non enregistrée : {e}");
            }
        }
    }
}
