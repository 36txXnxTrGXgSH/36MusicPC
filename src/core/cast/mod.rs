//! Diffusion sur un appareil proche : enceinte Bluetooth, télévision ou enceinte du réseau local, autre
//! sortie de Windows. Rien ne part sans un clic : la recherche commence quand l'auditeur ouvre la liste et
//! s'arrête avec elle, et seules des adresses du réseau local sont contactées.

mod bluetooth;
pub mod dlna;
mod server;

use crate::audio::dsp::{AtomicF32, volume_curve};
use crate::audio::engine;
use crate::audio::mixer::MasterShared;
use crate::audio::output::{self, OutputConfig};
use crate::audio::tap::Tap;
use crossbeam_channel::Sender;
use dlna::Renderer;
use parking_lot::Mutex;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Durée d'une recherche : un appareil Bluetooth met une dizaine de secondes à répondre.
const SEARCH: Duration = Duration::from_secs(25);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Way {
    /// Sortie audio déjà connue de Windows.
    Windows,
    Bluetooth,
    /// Télévision, enceinte ou ampli du réseau local (norme UPnP, dite DLNA).
    Wifi,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Near {
    Ready,
    /// Déjà associé à ce PC, mais pas relié en ce moment.
    Known,
    /// À proximité, jamais associé.
    New,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub detail: String,
    pub way: Way,
    pub near: Near,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Status {
    /// Le son sort de l'ordinateur, comme d'habitude.
    #[default]
    Off,
    Linking {
        id: String,
        name: String,
    },
    On {
        id: String,
        name: String,
        way: Way,
    },
}

impl Status {
    pub fn id(&self) -> Option<&str> {
        match self {
            Self::Off => None,
            Self::Linking { id, .. } | Self::On { id, .. } => Some(id),
        }
    }
}

/// Ce que montre la liste.
#[derive(Debug, Clone, Default)]
pub struct View {
    pub devices: Vec<Device>,
    pub searching: bool,
    /// Vrai si ce PC a le Bluetooth ; inconnu avant la première recherche.
    pub bluetooth: Option<bool>,
    pub status: Status,
    pub error: Option<String>,
}

#[derive(Default)]
struct State {
    view: View,
    renderers: Vec<Renderer>,
    /// Recherches encore en cours.
    running: usize,
    /// Réglages de sortie de l'auditeur, retrouvés à la fin.
    home: OutputConfig,
}

/// Réglages partagés avec le fil qui parle à l'appareil.
#[derive(Default)]
struct Remote {
    /// Volume de l'appareil, de 0 à 1, quand il se règle à distance.
    level: AtomicF32,
    mute: AtomicBool,
    steers: AtomicBool,
    changed: AtomicBool,
    /// Retard du son de l'appareil sur l'ordinateur, en secondes.
    late: AtomicF32,
}

struct Core {
    state: Mutex<State>,
    remote: Remote,
    /// Augmente à chaque nouvelle demande : les fils des demandes passées s'arrêtent.
    search: AtomicU64,
    link: AtomicU64,
    master: Arc<MasterShared>,
    tap: Arc<Tap>,
    engine: Sender<engine::Command>,
}

/// Point d'entrée de la diffusion, tenu par le lecteur.
pub struct Caster(Arc<Core>);

fn spawn(name: &str, f: impl FnOnce() + Send + 'static) -> bool {
    match std::thread::Builder::new().name(name.into()).spawn(f) {
        Ok(_) => true,
        Err(e) => {
            tracing::error!("fil {name} : {e}");
            false
        }
    }
}

impl Caster {
    pub fn new(
        master: Arc<MasterShared>,
        tap: Arc<Tap>,
        engine: Sender<engine::Command>,
        home: OutputConfig,
    ) -> Self {
        Self(Arc::new(Core {
            state: Mutex::new(State { home, ..Default::default() }),
            remote: Remote::default(),
            search: AtomicU64::new(0),
            link: AtomicU64::new(0),
            master,
            tap,
            engine,
        }))
    }

    pub fn view(&self) -> View {
        self.0.state.lock().view.clone()
    }

    pub fn searching(&self) -> bool {
        self.0.state.lock().view.searching
    }

    pub fn is_on(&self) -> bool {
        matches!(self.0.state.lock().view.status, Status::On { .. })
    }

    /// Cherche les appareils proches, pendant une trentaine de secondes au plus.
    pub fn search(&self) {
        let round = self.0.search.fetch_add(1, Ordering::AcqRel) + 1;
        {
            let mut s = self.0.state.lock();
            s.view.error = None;
            s.running = 3;
            s.view.searching = true;
        }
        type Hunt = fn(&Arc<Core>, &dyn Fn() -> bool);
        let hunts: [(&str, Hunt); 3] = [
            ("sorties", Core::list_outputs),
            ("bluetooth", Core::hunt_bluetooth),
            ("reseau", Core::hunt_wifi),
        ];
        for (name, hunt) in hunts {
            let core = self.0.clone();
            let started = Instant::now();
            let ok = spawn(name, move || {
                let go = || core.search.load(Ordering::Acquire) == round && started.elapsed() < SEARCH;
                hunt(&core, &go);
                core.hunted(round);
            });
            if !ok {
                self.0.hunted(round);
            }
        }
    }

    /// Remplit la liste sans rien chercher, pour les images de la documentation.
    pub fn show_example(&self, devices: Vec<Device>) {
        let mut s = self.0.state.lock();
        (s.view.devices, s.view.bluetooth) = (devices, Some(true));
    }

    pub fn stop_search(&self) {
        self.0.search.fetch_add(1, Ordering::AcqRel);
        let mut s = self.0.state.lock();
        (s.running, s.view.searching) = (0, false);
    }

    /// Envoie la musique vers cet appareil de la liste.
    pub fn send(&self, id: &str) {
        let round = self.0.link.fetch_add(1, Ordering::AcqRel) + 1;
        let mut s = self.0.state.lock();
        let Some(d) = s.view.devices.iter().find(|d| d.id == id).cloned() else { return };
        let renderer = s.renderers.iter().find(|r| r.id == id).cloned();
        s.view.error = None;
        s.view.status = Status::Linking { id: d.id.clone(), name: d.name.clone() };
        drop(s);
        let core = self.0.clone();
        let ok = spawn("diffusion", move || {
            let go = || core.link.load(Ordering::Acquire) == round;
            let done = match (d.way, renderer) {
                (Way::Wifi, Some(r)) => core.play_wifi(&d, &r, &go),
                (Way::Bluetooth, _) => core.play_bluetooth(&d, &go),
                _ => {
                    core.route(&d, d.id.clone(), &go);
                    Ok(())
                }
            };
            // Une demande plus récente a déjà pris la suite.
            if go()
                && let Err(e) = done
            {
                core.go_home(Some(e));
            }
        });
        if !ok {
            self.0.go_home(Some("Diffusion impossible.".into()));
        }
    }

    /// Le son revient sur l'ordinateur.
    pub fn stop(&self) {
        self.0.link.fetch_add(1, Ordering::AcqRel);
        self.0.go_home(None);
    }

    /// Réglage de sortie choisi par l'auditeur : il vaut tout de suite, ou à la fin d'une diffusion.
    pub fn set_home(&self, output: OutputConfig) {
        let mut s = self.0.state.lock();
        s.home = output;
        let wifi = matches!(s.view.status, Status::On { way: Way::Wifi, .. });
        if !wifi {
            self.0.link.fetch_add(1, Ordering::AcqRel);
            s.view.status = Status::Off;
        }
        let cfg = if wifi { shared(&s.home) } else { s.home.clone() };
        drop(s);
        let _ = self.0.engine.send(engine::Command::SetOutput(cfg));
    }

    /// La sortie choisie pour la diffusion ne répond plus : retour à celle de l'auditeur. Rend son nom.
    pub fn lost(&self) -> Option<String> {
        let name = match &self.0.state.lock().view.status {
            Status::On { name, way: Way::Windows | Way::Bluetooth, .. } => name.clone(),
            _ => return None,
        };
        self.stop();
        Some(name)
    }

    /// Volume de l'appareil, s'il se règle d'ici.
    pub fn volume(&self) -> Option<(f32, bool)> {
        let r = &self.0.remote;
        r.steers.load(Ordering::Acquire).then(|| (r.level.get(), r.mute.load(Ordering::Relaxed)))
    }

    pub fn set_volume(&self, level: Option<f32>, mute: Option<bool>) {
        let r = &self.0.remote;
        if let Some(v) = level {
            r.level.set(v.clamp(0.0, 1.0));
        }
        if let Some(m) = mute {
            r.mute.store(m, Ordering::Relaxed);
        }
        r.changed.store(true, Ordering::Release);
    }

    /// Secondes entre ce que calcule l'ordinateur et ce que l'on entend.
    pub fn late(&self) -> f64 {
        f64::from(self.0.remote.late.get())
    }
}

impl Drop for Caster {
    fn drop(&mut self) {
        self.0.search.fetch_add(1, Ordering::AcqRel);
        self.0.link.fetch_add(1, Ordering::AcqRel);
        // L'appareil reçoit l'ordre de s'arrêter avant la fermeture du programme.
        let until = Instant::now() + Duration::from_millis(1500);
        while self.0.master.casting.load(Ordering::Acquire) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// Même sortie, en mode partagé : le mode exclusif changerait de cadence à chaque titre.
fn shared(c: &OutputConfig) -> OutputConfig {
    OutputConfig { device: c.device.clone(), exclusive: false, dop: false }
}

impl Core {
    fn hunted(&self, round: u64) {
        let mut s = self.state.lock();
        if self.search.load(Ordering::Acquire) == round {
            s.running = s.running.saturating_sub(1);
            s.view.searching = s.running > 0;
        }
    }

    /// Ajoute un appareil, ou met à jour sa ligne.
    fn found(&self, d: Device) {
        let list = &mut self.state.lock().view.devices;
        match list.iter_mut().find(|x| x.id == d.id) {
            Some(x) => *x = d,
            None => list.push(d),
        }
        list.sort_by_key(|x| (x.way, x.name.to_lowercase()));
    }

    fn list_outputs(self: &Arc<Self>, _: &dyn Fn() -> bool) {
        let known = output::devices();
        let default = output::default_device_id();
        self.state.lock().view.devices.retain(|d| d.way != Way::Windows);
        for d in known {
            let detail = if default.as_ref() == Some(&d.id) { "Sortie habituelle de Windows" } else { "" };
            self.found(Device {
                id: d.id,
                name: d.name,
                detail: detail.into(),
                way: Way::Windows,
                near: Near::Ready,
            });
        }
    }

    fn hunt_bluetooth(self: &Arc<Self>, go: &dyn Fn() -> bool) {
        let me = self.clone();
        let present = bluetooth::search(go, move |d| me.found(d));
        if let Err(e) = &present {
            tracing::info!("recherche Bluetooth : {e}");
        }
        self.state.lock().view.bluetooth = Some(present.unwrap_or(false));
    }

    fn hunt_wifi(self: &Arc<Self>, go: &dyn Fn() -> bool) {
        dlna::search(go, |r| {
            let d = Device {
                id: r.id.clone(),
                name: r.name.clone(),
                detail: r.model.clone(),
                way: Way::Wifi,
                near: Near::Ready,
            };
            let mut s = self.state.lock();
            s.renderers.retain(|x| x.id != r.id);
            s.renderers.push(r);
            drop(s);
            self.found(d);
        });
    }

    fn set_status(&self, status: Status, go: &dyn Fn() -> bool) {
        let mut s = self.state.lock();
        if go() {
            s.view.status = status;
        }
    }

    /// Fait sortir le son par une autre sortie de Windows, sans toucher aux réglages.
    fn route(&self, d: &Device, endpoint: String, go: &dyn Fn() -> bool) {
        if !go() {
            return;
        }
        let cfg = OutputConfig { device: Some(endpoint), exclusive: false, dop: false };
        let _ = self.engine.send(engine::Command::SetOutput(cfg));
        self.set_status(Status::On { id: d.id.clone(), name: d.name.clone(), way: d.way }, go);
    }

    fn go_home(&self, error: Option<String>) {
        let mut s = self.state.lock();
        s.view.status = Status::Off;
        if let Some(e) = &error {
            tracing::warn!("diffusion : {e}");
        }
        s.view.error = error;
        let home = s.home.clone();
        drop(s);
        let _ = self.engine.send(engine::Command::SetOutput(home));
    }

    fn play_bluetooth(&self, d: &Device, go: &dyn Fn() -> bool) -> Result<(), String> {
        let endpoint = bluetooth::link(d, go)?;
        if go() {
            self.found(Device { near: Near::Ready, detail: "Relié".into(), ..d.clone() });
        }
        self.route(d, endpoint, go);
        Ok(())
    }

    /// Envoie la musique à un appareil du réseau, jusqu'à l'arrêt demandé.
    fn play_wifi(&self, d: &Device, r: &Renderer, go: &dyn Fn() -> bool) -> Result<(), String> {
        let home = self.state.lock().home.clone();
        let _ = self.engine.send(engine::Command::SetOutput(shared(&home)));
        let failed = |e: crate::CoreError| format!("{} ne répond pas comme prévu : {e}", d.name);
        let result = loop {
            let rate = self.tap.rate.load(Ordering::Relaxed);
            let mut feed = server::Feed::open(r.addr, rate).map_err(failed)?;
            *self.master.cast.lock() = feed.take_writer();
            let ended = self.follow(d, r, &feed, go);
            *self.master.cast.lock() = None;
            r.stop();
            match ended {
                // La cadence de l'ordinateur a changé, ou le flux est arrivé au bout : on recommence.
                Ok(Ended::Again) if go() => {}
                Ok(Ended::Again | Ended::Asked) => break Ok(()),
                Ok(Ended::Remote) => {
                    break Err(format!("{} a arrêté la lecture. Le son revient sur l'ordinateur.", d.name));
                }
                Err(e) => break Err(e),
            }
        };
        self.remote.steers.store(false, Ordering::Release);
        self.remote.late.set(0.0);
        self.tap.late.set(0.0);
        self.master.casting.store(false, Ordering::Release);
        result
    }

    fn follow(
        &self,
        d: &Device,
        r: &Renderer,
        feed: &server::Feed,
        go: &dyn Fn() -> bool,
    ) -> Result<Ended, String> {
        // L'appareil dit ce qu'il sait lire ; on essaie dans l'ordre jusqu'à ce qu'il vienne chercher le son.
        let mut tried = None;
        let mut playing = false;
        for format in r.formats(feed.rate) {
            if !go() {
                return Ok(Ended::Asked);
            }
            feed.prepare(format.clone());
            tried = r.play(&feed.url(), &format).err();
            let until = Instant::now() + Duration::from_secs(9);
            while tried.is_none() && Instant::now() < until && go() && !playing {
                playing = feed.seconds() > 0.5;
                std::thread::sleep(Duration::from_millis(50));
            }
            if playing {
                break;
            }
            r.stop();
        }
        if !go() {
            return Ok(Ended::Asked);
        }
        if !playing {
            return Err(match tried {
                Some(e) => format!("{} refuse la musique : {e}", d.name),
                None => format!(
                    "{} n'est pas venu chercher la musique. Si Windows a demandé d'autoriser 36MusicPC sur le \
                     réseau, acceptez pour les réseaux privés, puis réessayez.",
                    d.name
                ),
            });
        }
        // Le volume de l'appareil reste celui qu'il avait : rien ne sort trop fort.
        if !self.remote.steers.load(Ordering::Acquire)
            && let Some(v) = r.volume()
        {
            self.remote.level.set(v);
            self.remote.mute.store(false, Ordering::Relaxed);
            self.remote.changed.store(false, Ordering::Relaxed);
            self.remote.steers.store(true, Ordering::Release);
        }
        self.master.casting.store(true, Ordering::Release);
        self.set_status(Status::On { id: d.id.clone(), name: d.name.clone(), way: Way::Wifi }, go);
        let (mut asked, mut silent) = (Instant::now(), 0);
        let mut late = Late::default();
        while go() {
            std::thread::sleep(Duration::from_millis(40));
            let steers = self.remote.steers.load(Ordering::Acquire);
            if steers && self.remote.changed.swap(false, Ordering::AcqRel) {
                let mute = self.remote.mute.load(Ordering::Relaxed);
                r.set_volume(if mute { 0.0 } else { self.remote.level.get() });
            }
            let mute = self.master.mute.load(Ordering::Relaxed);
            feed.gain.set(match (steers, mute) {
                (true, _) => 1.0,
                (false, true) => 0.0,
                (false, false) => volume_curve(self.master.volume.get()),
            });
            if self.tap.rate.load(Ordering::Relaxed) != feed.rate {
                return Ok(Ended::Again);
            }
            if asked.elapsed() < Duration::from_millis(950) {
                continue;
            }
            asked = Instant::now();
            if let Some(v) = r.position().and_then(|p| late.hear(feed.seconds(), p)) {
                self.remote.late.set(v);
                self.tap.late.set(v);
            }
            // Arrêté depuis l'appareil ou sa télécommande.
            silent = if feed.connected() && !r.stopped() { 0 } else { silent + 1 };
            if silent >= 5 {
                return Ok(if feed.finished() { Ended::Again } else { Ended::Remote });
            }
        }
        Ok(Ended::Asked)
    }
}

enum Ended {
    Asked,
    Again,
    Remote,
}

/// Retard de l'appareil. Il n'annonce que des secondes entières : le plus petit écart vu est le bon.
#[derive(Default)]
struct Late {
    seen: std::collections::VecDeque<f32>,
    last: Option<f64>,
}

impl Late {
    fn hear(&mut self, sent: f64, position: f64) -> Option<f32> {
        // Certains appareils ne donnent pas la position d'un flux : elle reste à zéro.
        let moving = self.last.is_some_and(|l| position > l);
        self.last = Some(position);
        if !moving || position <= 0.0 {
            return None;
        }
        self.seen.push_back((sent - position) as f32);
        if self.seen.len() > 20 {
            self.seen.pop_front();
        }
        (self.seen.len() > 3)
            .then(|| self.seen.iter().copied().fold(f32::MAX, f32::min))
            .filter(|v| (0.05..15.0).contains(v))
    }
}

#[cfg(test)]
mod tests;
