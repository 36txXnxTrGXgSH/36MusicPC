//! Mesure de ce que l'application consomme sur un ordinateur donné (`--mesure dossier`) : elle
//! enchaîne ses vues comme en usage normal, sans rien forcer, puis écrit un rapport.
//!
//! Un fil à part relève les compteurs : l'interface n'est réveillée qu'au changement d'étape, pour
//! que le repos mesuré soit un vrai repos.

use crate::app::App;
use crate::model::{GroupKind, View};
use crate::usage;
use egui_wgpu::wgpu::{AdapterInfo, DeviceType};
use m36_core::config::{Mode, Quality};
use m36_core::playback::queue::Repeat;
use m36_core::playback::{Command, PlaybackController};
use m36_jeux::{Game, Level};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

type Test = fn(&App) -> bool;
type Setup = Box<dyn Fn(&mut App, &egui::Context)>;

struct Step {
    name: String,
    setup: Setup,
    /// Attente avant de mesurer, en secondes : la qualité automatique trouve son palier.
    settle: f32,
    secs: f32,
    /// Commence dès que c'est vrai, et s'arrête dès que c'est vrai.
    ready: Option<Test>,
    done: Option<Test>,
}

#[derive(Clone, Copy, Default)]
struct Sample {
    gpu: f32,
    clock: f32,
    cpu: f32,
    /// Tous les programmes de l'ordinateur.
    pc: f32,
    ram: f32,
}

#[derive(Default)]
struct Live {
    on: AtomicBool,
    samples: Mutex<Vec<Sample>>,
}

#[derive(Default, Clone)]
struct Row {
    name: String,
    gpu: (f32, f32),
    clock: f32,
    cpu: (f32, f32),
    pc: f32,
    ram: f32,
    video: f32,
    fps: f32,
    /// Durée dépassée par une image sur vingt, en millisecondes.
    late: f32,
    /// Calcul des couches par la carte graphique, par image, en millisecondes.
    layers: f32,
    quality: &'static str,
    /// Une animation bougeait, et rien ne la cachait.
    moving: bool,
    size: [u32; 2],
    secs: f32,
    /// Travail des fils, en part d'un seul cœur.
    threads: Vec<(String, f32)>,
}

#[derive(PartialEq)]
enum Phase {
    New,
    Settle,
    Run,
    Shot,
}

pub struct Measure {
    dir: PathBuf,
    born: Instant,
    first: Option<Duration>,
    card: Option<AdapterInfo>,
    steps: Vec<Step>,
    at: usize,
    phase: Phase,
    since: Instant,
    last: Instant,
    frames: Vec<f32>,
    threads: HashMap<u32, (String, u64)>,
    live: Arc<Live>,
    rows: Vec<Row>,
    notes: Vec<String>,
    /// Titres restant à analyser au début de l'étape.
    left: usize,
    screen: String,
    pending: Arc<AtomicUsize>,
    written: bool,
    /// Fenêtre réduite depuis.
    reduced: Option<Instant>,
    /// Une autre fenêtre a caché la nôtre pendant l'étape.
    covered: bool,
}

/// Lit le morceau le plus long en boucle : il ne finit pas pendant une mesure.
fn play(a: &mut App) {
    let long = a.snapshot.tracks.iter().max_by(|x, y| x.duration.total_cmp(&y.duration)).map(|t| t.id);
    if let Some(id) = long {
        a.player.execute(Command::PlayTracks { ids: vec![id], start: 0 });
        a.player.execute(Command::SetRepeat(Repeat::One));
    }
}

fn steps() -> Vec<Step> {
    let mut all: Vec<Step> = Vec::new();
    let mut add = |name: &str, setup: Setup| {
        all.push(Step { name: name.into(), setup, settle: 4.0, secs: 6.0, ready: None, done: None });
        all.len() - 1
    };
    let loading = add("Chargement de la musique", Box::new(|_, _| {}));
    let analysis = add(
        "Analyse en arrière-plan",
        Box::new(|a, _| {
            a.loading.done = None;
            a.analysis.enabled.store(true, Ordering::Relaxed);
        }),
    );
    add(
        "Repos",
        Box::new(|a, _| {
            a.analysis.enabled.store(false, Ordering::Relaxed);
            (a.loading.done, a.dialog) = (None, None);
        }),
    );
    add("Lecture, liste des albums", Box::new(|a, _| play(a)));
    let show = |id: &'static str| -> Setup {
        Box::new(move |a, _| {
            a.choose_visual(id);
            a.go(View::Visual);
        })
    };
    for (id, name) in [
        ("spectre", "2D : spectre"),
        ("vinyle", "2D : vinyle"),
        ("alchimie", "2D : alchimie"),
        ("annees-80", "2D : années 80"),
        ("plateforme", "2D : plateforme"),
        ("buee", "2D : buée"),
        ("plage", "2D : plage"),
    ] {
        add(name, show(id));
    }
    for (id, name) in [
        ("tunnel", "3D : tunnel"),
        ("paysage", "3D : paysage"),
        ("monde", "3D : monde"),
        ("objet", "3D : objet"),
        ("maison", "3D : maison"),
    ] {
        add(name, show(id));
    }
    add("Scène à plusieurs couches", Box::new(|a, _| a.choose_scene(Some("Ville néon".into()))));
    add(
        "3D : monde, qualité minimale",
        Box::new(|a, _| {
            a.choose_visual("monde");
            a.config.ui.quality = Quality::Low;
        }),
    );
    let game = add(
        "Jeu : Glisse",
        Box::new(|a, _| {
            a.config.ui.quality = Quality::Auto;
            play(a);
            (a.config.games.game, a.config.games.level) = (Game::Glide, Level::Normal);
            a.toggle_game();
        }),
    );
    add(
        "Fenêtre agrandie : albums",
        Box::new(|a, ctx| {
            a.go(View::Groups(GroupKind::Album));
            play(a);
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
        }),
    );
    add("Fenêtre agrandie : spectre", show("spectre"));
    add("Fenêtre agrandie : monde 3D", show("monde"));
    add(
        "Repos, à la fin",
        Box::new(|a, ctx| {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
            a.player.execute(Command::Pause);
            a.go(View::Groups(GroupKind::Album));
        }),
    );
    let last = all.len() - 1;
    // La mémoire des animations est rendue après quelques secondes sans elles.
    all[last].settle = 11.0;
    all[loading] = Step {
        settle: 0.0,
        secs: 90.0,
        done: Some(|a| a.loading.since.is_none() && !a.snapshot.tracks.is_empty()),
        ..std::mem::replace(&mut all[loading], blank())
    };
    all[analysis] = Step {
        settle: 14.0,
        secs: 40.0,
        ready: Some(|a| a.analysis.remaining.load(Ordering::Relaxed) > 0),
        done: Some(|a| a.analysis.remaining.load(Ordering::Relaxed) == 0),
        ..std::mem::replace(&mut all[analysis], blank())
    };
    // La carte du morceau, puis le décompte.
    (all[game].settle, all[game].secs) = (7.0, 9.0);
    all
}

/// Effets du diaporama, en qualité maximale : `M36_EFFETS=tous`, ou leurs numéros (`1,9,16`), et
/// `M36_IMAGES` pour le dossier. `M36_GRAND=1` agrandit la fenêtre, `M36_PALIER=0` fixe le palier.
fn effects(wanted: &str) -> Vec<Step> {
    // L'attente couvre deux changements de palier.
    let list: Vec<usize> = wanted.split(',').filter_map(|w| w.trim().parse().ok()).collect();
    let mut all: Vec<Step> = steps().into_iter().take(1).collect();
    let step =
        |name: &str, setup: Setup| Step { name: name.into(), setup, settle: 4.5, secs: 2.5, ..blank() };
    all.push(step(
        "Lecture, liste des albums",
        Box::new(|a, ctx| {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(std::env::var_os("M36_GRAND").is_some()));
            a.vue.fixed = std::env::var("M36_PALIER").ok().and_then(|v| v.parse().ok());
            a.analysis.enabled.store(false, Ordering::Relaxed);
            (a.loading.done, a.dialog) = (None, None);
            a.config.ui.slideshow_dir = std::env::var_os("M36_IMAGES").map(PathBuf::from);
            a.config.ui.quality = Quality::High;
            play(a);
        }),
    ));
    for (i, name) in m36_visuals::slideshow::STYLES.iter().enumerate().skip(1) {
        if name.is_empty() || (!list.is_empty() && !list.contains(&i)) {
            continue;
        }
        all.push(step(
            name,
            Box::new(move |a, _| {
                let look = m36_core::config::VisualLook { variant: i, ..a.look("diaporama") };
                a.config.ui.looks.insert("diaporama".into(), look);
                a.choose_visual("diaporama");
                a.go(View::Visual);
            }),
        ));
    }
    all
}

/// Animations au choix, en qualité automatique : `M36_VUES=plage,train+texte`. Chacune est relevée deux fois
/// de suite : la mémoire prise par sa construction doit être rendue à la seconde.
fn views(wanted: &str) -> Vec<Step> {
    let mut all: Vec<Step> = steps().into_iter().take(1).collect();
    let step = |name: String, setup: Setup| Step { name, setup, settle: 4.0, secs: 4.0, ..blank() };
    all.push(step(
        "Lecture, liste des albums".into(),
        Box::new(|a, _| {
            a.analysis.enabled.store(false, Ordering::Relaxed);
            (a.loading.done, a.dialog) = (None, None);
            play(a);
        }),
    ));
    for id in wanted.split(',').map(|w| w.trim().to_string()).filter(|w| !w.is_empty()) {
        all.push(step(
            id.clone(),
            Box::new(move |a, _| {
                a.config.ui.text.on = id.ends_with("+texte");
                a.choose_visual(id.trim_end_matches("+texte"));
                a.go(View::Visual);
            }),
        ));
        all.push(step("  la même, ensuite".into(), Box::new(|_, _| {})));
    }
    all
}

fn blank() -> Step {
    Step { name: String::new(), setup: Box::new(|_, _| {}), settle: 0.0, secs: 0.0, ready: None, done: None }
}

fn watch(live: &Arc<Live>) {
    let live = live.clone();
    let _ = std::thread::Builder::new().name("mesure".into()).spawn(move || {
        let (mut meter, mut pc) = (usage::Meter::default(), usage::Whole::default());
        // Le dernier détenteur : la mesure est finie.
        while Arc::strong_count(&live) > 1 {
            std::thread::sleep(Duration::from_millis(500));
            let (u, pc) = (meter.read(0.4), pc.read());
            if let Some(u) = u.filter(|_| live.on.load(Ordering::Relaxed)) {
                let (gpu, cpu, clock) = (u.gpu * 100.0, u.cpu * 100.0, u.clock * 100.0);
                let s = Sample { gpu, clock, cpu, pc: pc * 100.0, ram: usage::memory() };
                live.samples.lock().unwrap_or_else(PoisonError::into_inner).push(s);
            }
        }
    });
}

impl Measure {
    pub fn new(dir: PathBuf, born: Instant, card: Option<AdapterInfo>) -> Self {
        let live = Arc::<Live>::default();
        watch(&live);
        usage::stay_awake();
        Self {
            dir,
            born,
            first: None,
            card,
            steps: match (std::env::var("M36_EFFETS"), std::env::var("M36_VUES")) {
                (Ok(w), _) => effects(&w),
                (_, Ok(w)) => views(&w),
                _ => steps(),
            },
            at: 0,
            phase: Phase::New,
            since: Instant::now(),
            last: Instant::now(),
            frames: Vec::new(),
            threads: HashMap::new(),
            live,
            rows: Vec::new(),
            notes: Vec::new(),
            left: 0,
            screen: String::new(),
            pending: Arc::default(),
            written: false,
            reduced: None,
            covered: false,
        }
    }

    /// Une fenêtre réduite ne dessine plus rien : elle se rouvre, et l'étape recommence.
    pub fn keep_open(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().minimized) != Some(true) {
            self.reduced = None;
            return;
        }
        if self.reduced.get_or_insert_with(Instant::now).elapsed() < Duration::from_secs(3) {
            return;
        }
        self.reduced = None;
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        if matches!(self.phase, Phase::Settle | Phase::Run) {
            (self.phase, self.since) = (Phase::Settle, Instant::now());
            let name = self.steps.get(self.at).map_or("", |s| &s.name);
            self.notes.push(format!("Fenêtre réduite pendant l'étape « {name} », recommencée."));
        }
    }

    pub fn step(&mut self, app: &mut App, ctx: &egui::Context) {
        let dt = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        self.first.get_or_insert_with(|| self.born.elapsed());
        let Some(step) = self.steps.get(self.at) else {
            self.finish();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        };
        let passed = self.since.elapsed().as_secs_f32();
        let mut wait = 0.0;
        match self.phase {
            Phase::New => {
                (step.setup)(app, ctx);
                let title =
                    format!("36MusicPC — test {} sur {} : {}", self.at + 1, self.steps.len(), step.name);
                tracing::info!("{title}");
                ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
                (self.phase, self.since) = (Phase::Settle, Instant::now());
            }
            Phase::Settle => {
                // Le jeu attend la carte du morceau, puis se joue seul.
                if app.view == View::Game && !app.arcade.busy() {
                    app.demo_game();
                }
                if passed >= step.settle || step.ready.is_some_and(|r| r(app)) {
                    self.left = app.analysis.remaining.load(Ordering::Relaxed);
                    self.frames.clear();
                    self.covered = false;
                    self.live.samples.lock().unwrap_or_else(PoisonError::into_inner).clear();
                    self.live.on.store(true, Ordering::Relaxed);
                    self.threads = usage::threads();
                    (self.phase, self.since) = (Phase::Run, Instant::now());
                } else {
                    // Guetter réveille l'interface : assez rarement pour ne pas fausser la mesure.
                    wait = match step.ready {
                        Some(_) => 1.0,
                        None if app.view == View::Game => 0.2,
                        None => step.settle - passed,
                    };
                }
            }
            Phase::Run => {
                self.frames.push(dt);
                self.covered |= app.vue.covered.0;
                if passed >= step.secs || step.done.is_some_and(|d| d(app)) {
                    self.live.on.store(false, Ordering::Relaxed);
                    let row = self.row(app, ctx, passed);
                    self.note(app, &row);
                    self.rows.push(row);
                    self.save();
                    let file = format!("{:02}.png", self.at + 1);
                    crate::capture::store(ctx, self.dir.join("images").join(file), self.pending.clone());
                    self.phase = Phase::Shot;
                } else {
                    wait = if step.done.is_some() { 1.0 } else { step.secs - passed };
                }
            }
            Phase::Shot => {
                if self.pending.load(Ordering::Acquire) == 0 {
                    self.at += 1;
                    self.phase = Phase::New;
                } else {
                    wait = 0.05;
                }
            }
        }
        ctx.request_repaint_after(Duration::from_secs_f32(wait.max(0.0)));
    }

    fn row(&self, app: &App, ctx: &egui::Context, secs: f32) -> Row {
        let samples = self.live.samples.lock().unwrap_or_else(PoisonError::into_inner).clone();
        // Le premier relevé couvre encore la fin de l'attente.
        let s = if samples.len() > 2 { &samples[1..] } else { &samples[..] };
        let of = |f: fn(&Sample) -> f32| {
            let mean = s.iter().map(f).fold(0.0, |a, b| a + b) / s.len().max(1) as f32;
            (mean, s.iter().map(f).fold(0.0, f32::max))
        };
        let mut late = self.frames.clone();
        late.sort_by(f32::total_cmp);
        let after = usage::threads();
        let mut work: HashMap<&str, f32> = HashMap::new();
        for (id, (name, t)) in &after {
            let before = self.threads.get(id).map_or(0, |b| b.1);
            *work.entry(name).or_default() += t.saturating_sub(before) as f32 / 1e7 / secs * 100.0;
        }
        let mut threads: Vec<_> =
            work.into_iter().filter(|w| w.1 >= 0.5).map(|(n, w)| (n.to_string(), w)).collect();
        threads.sort_by(|a, b| b.1.total_cmp(&a.1));
        let area = ctx.content_rect().size() * ctx.pixels_per_point();
        let still = app.vue.software && app.config.ui.quality == Quality::Auto;
        let drawn = app.animated_before();
        Row {
            name: self.steps[self.at].name.clone(),
            gpu: of(|s| s.gpu),
            clock: of(|s| s.clock).0,
            cpu: of(|s| s.cpu),
            pc: of(|s| s.pc).0,
            ram: of(|s| s.ram).1.max(usage::memory()),
            video: usage::video(),
            fps: self.frames.len() as f32 / secs.max(0.1),
            late: late.get(late.len() * 19 / 20).copied().unwrap_or(0.0) * 1000.0,
            layers: if drawn { m36_visuals::engine::timing::costs().iter().map(|c| c.1).sum() } else { 0.0 },
            quality: match drawn {
                _ if self.covered => "fenêtre cachée",
                _ if still && app.view == View::Visual => "pochette",
                true => app.vue.tier().name,
                false => "—",
            },
            moving: drawn && !self.covered,
            size: [area.x.round() as u32, area.y.round() as u32],
            secs,
            threads,
        }
    }

    fn note(&mut self, app: &App, row: &Row) {
        if self.screen.is_empty() {
            let ppp = app.ctx.pixels_per_point();
            if let Some(m) = app.ctx.input(|i| i.viewport().monitor_size) {
                self.screen = format!("{:.0} × {:.0}, échelle {:.0} %", m.x * ppp, m.y * ppp, ppp * 100.0);
            }
        }
        let step = &self.steps[self.at];
        if step.ready.is_some() && self.left > 0 {
            let n = self.left - app.analysis.remaining.load(Ordering::Relaxed).min(self.left);
            let all = &app.snapshot.tracks;
            let heard = all.iter().map(|t| t.duration).sum::<f64>() / all.len().max(1) as f64 * n as f64;
            let speed = heard / f64::from(row.secs.max(0.1));
            self.notes.push(format!(
                "Analyse en arrière-plan : {n} titres en {:.0} s, soit {speed:.0} fois le temps réel. Pour 1 000 titres de 4 minutes : environ {:.0} min, une seule fois.",
                row.secs,
                1000.0 * 240.0 / speed.max(0.1) / 60.0
            ));
        } else if step.done.is_some() {
            self.notes.push(format!(
                "Chargement : {} titres en {:.1} s.",
                app.snapshot.tracks.len(),
                self.born.elapsed().as_secs_f32()
            ));
        }
    }

    pub fn finish(&mut self) {
        if !std::mem::replace(&mut self.written, true) {
            self.save();
        }
    }

    /// Réécrit après chaque étape : un arrêt brutal laisse ce qui était déjà mesuré.
    fn save(&self) {
        let r = std::fs::write(self.dir.join("rapport.txt"), self.report())
            .and_then(|()| std::fs::write(self.dir.join("mesures.csv"), self.table()));
        if let Err(e) = r {
            tracing::error!("rapport : {e}");
        }
    }

    fn table(&self) -> String {
        let mut t = String::from(
            "\u{feff}etape;carte %;carte max %;frequence %;processeur %;processeur max %;ordinateur %;memoire Mo;memoire video Mo;images/s;95e centile ms;couches ms;qualite;largeur;hauteur;secondes;fils (% d'un coeur)\r\n",
        );
        for r in &self.rows {
            let fils: Vec<_> = r.threads.iter().map(|(n, v)| format!("{n} {v:.1}")).collect();
            let _ = write!(
                t,
                "{};{:.1};{:.1};{:.0};{:.1};{:.1};{:.1};{:.0};{:.0};{:.1};{:.1};{:.2};{};{};{};{:.1};{}\r\n",
                r.name,
                r.gpu.0,
                r.gpu.1,
                r.clock,
                r.cpu.0,
                r.cpu.1,
                r.pc,
                r.ram,
                r.video,
                r.fps,
                r.late,
                r.layers,
                r.quality,
                r.size[0],
                r.size[1],
                r.secs,
                fils.join(" | ")
            );
        }
        t
    }

    fn report(&self) -> String {
        let mut t = String::from("\u{feff}");
        let mut line = |s: String| {
            t.push_str(&s);
            t.push_str("\r\n");
        };
        line(format!("36MusicPC {} — mesure de consommation", env!("CARGO_PKG_VERSION")));
        let state = if self.rows.len() == self.steps.len() { "complet" } else { "INCOMPLET" };
        line(format!("Test {state} : étapes mesurées, {} sur {}", self.rows.len(), self.steps.len()));
        line(String::new());
        line("L'ORDINATEUR".into());
        usage::computer().into_iter().for_each(&mut line);
        if !self.screen.is_empty() {
            line(format!("Écran : {}", self.screen));
        }
        match &self.card {
            Some(c) => line(format!(
                "Carte utilisée : {} ({:?}, {:?}), pilote {} {}",
                c.name, c.device_type, c.backend, c.driver, c.driver_info
            )),
            None => line("Carte utilisée : inconnue".into()),
        }
        if let Some(f) = self.first {
            line(format!("Première image après {:.1} s", f.as_secs_f32()));
        }
        self.notes.iter().cloned().for_each(&mut line);
        line(String::new());
        line("CE QUE 36MUSICPC CONSOMME".into());
        line("Carte et processeur : moyenne (au plus), en % comme dans le Gestionnaire des tâches, à la fréquence du moment. Fréquence : celle de la carte, en % de son maximum. PC : tous les programmes ensemble.".into());
        line(String::new());
        line(format!(
            "{:<32}{:>15}{:>11}{:>15}{:>7}{:>9}{:>9}{:>8}  {}",
            "Étape", "Carte", "Fréquence", "Processeur", "PC", "Mémoire", "Vidéo", "Images", "Qualité"
        ));
        for r in &self.rows {
            line(format!(
                "{:<32}{:>15}{:>11}{:>15}{:>7}{:>9}{:>9}{:>8}  {}",
                r.name,
                format!("{:.1} ({:.0})", r.gpu.0, r.gpu.1),
                format!("{:.0} %", r.clock),
                format!("{:.1} ({:.0})", r.cpu.0, r.cpu.1),
                format!("{:.0}", r.pc),
                format!("{:.0} Mo", r.ram),
                format!("{:.0} Mo", r.video),
                format!("{:.0}/s", r.fps),
                r.quality
            ));
        }
        let said = verdict(&self.rows, self.card.as_ref());
        if !said.is_empty() {
            line(String::new());
            line("À RETENIR".into());
            said.into_iter().map(|s| format!("- {s}")).for_each(&mut line);
        }
        line(String::new());
        line("DÉTAIL DU TRAVAIL DU PROCESSEUR (en % d'un seul cœur)".into());
        for r in &self.rows {
            let work: Vec<_> = r.threads.iter().take(6).map(|(n, v)| format!("{n} {v:.0}")).collect();
            line(format!("{:<32}{}", r.name, if work.is_empty() { "—".into() } else { work.join(", ") }));
        }
        t
    }
}

/// Ce qui ressort des chiffres, en clair.
fn verdict(rows: &[Row], card: Option<&AdapterInfo>) -> Vec<String> {
    let mut out = Vec::new();
    let software = card.is_some_and(|c| c.device_type == DeviceType::Cpu);
    if software {
        out.push("Aucune carte graphique utilisable : le processeur dessine tout. Un pilote graphique manque sans doute.".into());
    }
    let names = |f: &dyn Fn(&Row) -> bool| {
        rows.iter().filter(|r| f(r)).map(|r| r.name.as_str()).collect::<Vec<_>>().join(", ")
    };
    for (what, list) in [
        ("Saccadé (moins de 24 images par seconde)", names(&|r| r.moving && r.fps < 24.0)),
        ("Carte graphique à plus de 40 %", names(&|r| !software && r.gpu.0 > 40.0)),
        ("Processeur à plus de 25 %", names(&|r| r.cpu.0 > 25.0)),
        ("Mémoire au-delà de 300 Mo", names(&|r| r.ram > 300.0)),
        ("L'ordinateur était déjà occupé par d'autres programmes", names(&|r| r.pc - r.cpu.0 > 30.0)),
    ] {
        if !list.is_empty() {
            out.push(format!("{what} : {list}."));
        }
    }
    if out.is_empty() && !rows.is_empty() {
        out.push("Rien d'anormal : l'application est restée légère et fluide.".into());
    }
    out
}

/// Fenêtre ordinaire, mais au-dessus des autres : cachée, elle se mettrait au repos.
pub fn window(v: egui::ViewportBuilder) -> egui::ViewportBuilder {
    v.with_always_on_top()
}

/// Réglages d'une première installation, en silence.
pub fn settle(config: &mut m36_core::config::Config) {
    *config = Default::default();
    config.audio.mute = true;
    config.library.analyze = false;
    (config.ui.asked_default, config.ui.mode) = (true, Mode::Classic);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_verdict_names_what_is_heavy() {
        let row = |name: &str, gpu, cpu, fps| Row {
            name: name.into(),
            gpu: (gpu, gpu),
            cpu: (cpu, cpu),
            pc: cpu,
            fps,
            moving: true,
            ..Default::default()
        };
        assert!(verdict(&[row("a", 5.0, 2.0, 60.0)], None)[0].starts_with("Rien d'anormal"));
        let v = verdict(&[row("a", 80.0, 2.0, 12.0), row("b", 5.0, 50.0, 60.0)], None);
        assert_eq!(v.len(), 3);
        assert!(v[0].contains(": a.") && v[1].contains(": a.") && v[2].contains(": b."));
    }

    #[test]
    fn every_step_is_named_and_lasts_a_few_minutes_at_most() {
        let all = steps();
        assert!(all.iter().all(|s| !s.name.is_empty() && s.secs > 0.0));
        assert!(all.iter().map(|s| s.settle + s.secs).sum::<f32>() < 390.0);
    }
}
