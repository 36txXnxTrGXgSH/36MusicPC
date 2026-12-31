//! Moteur : un fil qui décode en avance, enchaîne les titres et surveille la sortie.

use super::decode::{self, OpenOptions};
use super::mixer::{DECKS, DeckShared, MasterShared, Mixer};
use super::output::{self, Output, OutputConfig};
use super::scratch::Tape;
use super::stream::{Chain, Tempo};
use super::tap::Tap;
use super::{Source, SourceInfo, dsp, flux};
use crate::{CoreError, Result};
use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, unbounded};
use parking_lot::Mutex;
use rtrb::{Consumer, Producer, RingBuffer};
use serde::Serialize;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

const BLOCK: usize = 1024;
/// Avance de décodage : assez pour absorber le réveil d'un disque dur.
const RING_FRAMES: usize = 1 << 16;
/// Le titre suivant est ouvert ce nombre de secondes avant la fin.
const PREPARE_SECS: f64 = 8.0;

/// Ce qu'il faut lire.
#[derive(Debug, Clone, PartialEq)]
pub enum Media {
    File(PathBuf),
    /// Flux HTTP du réseau local, saisi par l'utilisateur.
    Stream(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlayItem {
    /// Identifie cette lecture précise ; deux passages du même titre ont deux jetons.
    pub token: u64,
    pub media: Media,
    pub gain_db: f32,
    pub start: f64,
    /// Suite directe du titre précédent sur l'album : jamais de fondu.
    pub follows_album: bool,
}

#[derive(Debug, Clone)]
pub enum Command {
    Load {
        deck: usize,
        item: PlayItem,
        play: bool,
    },
    SetNext(Option<PlayItem>),
    Play(usize),
    Pause(usize),
    Stop(usize),
    Seek {
        deck: usize,
        secs: f64,
    },
    SetTempo {
        deck: usize,
        tempo: Tempo,
    },
    SetLoop {
        deck: usize,
        range: Option<(f64, f64)>,
    },
    /// Met le disque de la platine 0 sous la main, ou l'en retire.
    Scratch(bool),
    SetCrossfade(f64),
    SetOutput(OutputConfig),
    StartRecord(PathBuf),
    StopRecord,
    Shutdown,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Started { deck: usize, token: u64 },
    Ended { deck: usize },
    Failed { deck: usize, token: u64, message: String },
    Output { description: String, rate: u32 },
    OutputFailed(String),
    Recorded(PathBuf),
}

/// Repère : à partir de la trame `at`, on entend `item` à la position `secs`.
#[derive(Debug, Clone)]
struct Marker {
    at: u64,
    secs: f64,
    secs_per_frame: f64,
    item: PlayItem,
    info: SourceInfo,
}

type Timeline = Arc<Mutex<VecDeque<Marker>>>;

/// Ce que l'interface affiche d'une platine.
#[derive(Debug, Clone, Default, Serialize)]
pub struct DeckStatus {
    pub token: Option<u64>,
    pub position: f64,
    pub duration: Option<f64>,
    pub info: SourceInfo,
    pub playing: bool,
}

/// Accès au moteur depuis les autres fils.
pub struct EngineHandle {
    tx: Sender<Command>,
    pub events: Receiver<Event>,
    pub decks: Vec<Arc<DeckShared>>,
    pub master: Arc<MasterShared>,
    pub tap: Arc<Tap>,
    timelines: Vec<Timeline>,
    thread: Option<std::thread::JoinHandle<()>>,
}

/// Sortie simulée des tests : tout ce qui serait joué est conservé.
pub type Capture = (u32, Arc<Mutex<Vec<f32>>>);

impl EngineHandle {
    pub fn start(config: OutputConfig) -> Result<Self> {
        Self::start_with(config, None)
    }

    pub fn start_with(config: OutputConfig, capture: Option<Capture>) -> Result<Self> {
        let (tx, rx) = unbounded();
        let (etx, events) = unbounded();
        let master = Arc::new(MasterShared::default());
        let tap = Arc::new(Tap::default());
        let (mut deck_states, mut lanes) = (Vec::new(), Vec::new());
        for _ in 0..DECKS {
            let (producer, consumer) = RingBuffer::new(RING_FRAMES * 2);
            let shared = Arc::new(DeckShared::default());
            lanes.push((shared.clone(), consumer));
            deck_states.push(DeckState::new(shared, producer));
        }
        let (rec_tx, rec_rx) = RingBuffer::new(1 << 19);
        let mixer = Mixer::new(lanes, master.clone(), tap.clone(), rec_tx);
        let decks = deck_states.iter().map(|d| d.shared.clone()).collect();
        let timelines = deck_states.iter().map(|d| d.timeline.clone()).collect();
        let mut engine = Engine {
            rx,
            events: etx,
            decks: deck_states,
            next: None,
            prepared: None,
            mixer: Arc::new(Mutex::new(mixer)),
            master: master.clone(),
            recorder: Arc::new(Mutex::new(rec_rx)),
            record_thread: None,
            crossfade: 0.0,
            config,
            output: None,
            out_rate: capture.as_ref().map_or(48_000, |c| c.0),
            wanted_rate: 0,
            shared_fallback: false,
            retry_at: Instant::now(),
            check_at: Instant::now(),
            idle_since: Instant::now(),
            capture,
            sink: None,
            tape: 0,
            scratch: false,
        };
        let thread = std::thread::Builder::new().name("moteur-audio".into()).spawn(move || engine.run())?;
        Ok(Self { tx, events, decks, master, tap, timelines, thread: Some(thread) })
    }

    pub fn send(&self, command: Command) {
        let _ = self.tx.send(command);
    }

    pub fn sender(&self) -> Sender<Command> {
        self.tx.clone()
    }

    pub fn status(&self, deck: usize) -> DeckStatus {
        let (Some(shared), Some(timeline)) = (self.decks.get(deck), self.timelines.get(deck)) else {
            return DeckStatus::default();
        };
        let played = shared.played.load(Ordering::Acquire);
        let playing = shared.playing.load(Ordering::Relaxed);
        let line = timeline.lock();
        let Some(m) = current_marker(&line, played) else {
            return DeckStatus { playing, ..Default::default() };
        };
        let position = m.secs + played.saturating_sub(m.at) as f64 * m.secs_per_frame;
        DeckStatus {
            token: Some(m.item.token),
            position: m.info.duration.map_or(position, |d| position.min(d)),
            duration: m.info.duration,
            info: m.info.clone(),
            playing,
        }
    }
}

impl Drop for EngineHandle {
    fn drop(&mut self) {
        self.send(Command::Shutdown);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn current_marker(line: &VecDeque<Marker>, played: u64) -> Option<&Marker> {
    line.iter().rev().find(|m| m.at <= played).or_else(|| line.front())
}

/// Un titre en cours de décodage.
struct Pipe {
    item: PlayItem,
    source: Box<dyn Source>,
    chain: Chain,
    gain: f32,
    raw: Vec<f32>,
    out: Vec<f32>,
    /// Trames lues dans le fichier.
    pos: u64,
    eof: bool,
    flushed: bool,
}

impl Pipe {
    fn new(item: PlayItem, mut source: Box<dyn Source>, out_rate: u32, tempo: Tempo) -> Result<Self> {
        let info = source.info().clone();
        let rate = info.sample_rate;
        if rate == 0 {
            return Err(CoreError::Decode("fréquence inconnue".into()));
        }
        let start = item.start.max(0.0);
        if start > 0.0 {
            source.seek(start)?;
        }
        // Le DoP ne supporte ni gain ni changement de vitesse.
        let (gain, tempo) = if info.dop {
            (1.0, Tempo::default())
        } else {
            let g = if item.gain_db == 0.0 { 1.0 } else { dsp::db_to_gain(item.gain_db) };
            (g, tempo)
        };
        Ok(Self {
            chain: Chain::new(rate, out_rate, tempo)?,
            pos: (start * f64::from(rate)) as u64,
            item,
            source,
            gain,
            raw: Vec::new(),
            out: Vec::new(),
            eof: false,
            flushed: false,
        })
    }

    fn rate(&self) -> f64 {
        f64::from(self.source.info().sample_rate)
    }

    fn secs(&self) -> f64 {
        self.pos as f64 / self.rate()
    }

    /// Secondes d'écoute restantes, si la durée est connue.
    fn remaining(&self) -> Option<f64> {
        let left = (self.source.info().duration? - self.secs()).max(0.0) / self.chain.tempo.speed;
        Some(left + self.out.len() as f64 / 2.0 / f64::from(self.chain.out_rate))
    }

    /// Lit un bloc. Renvoie la position de reprise si une boucle A/B vient de se refermer.
    fn read_more(&mut self, range: Option<(f64, f64)>) -> Result<Read> {
        self.raw.clear();
        if !self.source.read(&mut self.raw)? {
            if let Some((a, _)) = range {
                self.source.seek(a)?;
                self.pos = (a * self.rate()) as u64;
                return Ok(Read::Looped(a));
            }
            self.eof = true;
            return Ok(Read::Block);
        }
        if self.raw.is_empty() {
            return Ok(Read::Starved);
        }
        let mut looped = None;
        if let Some((a, b)) = range {
            let end = (b * self.rate()) as u64;
            let frames = self.raw.len() as u64 / 2;
            if self.pos < end && self.pos + frames >= end {
                self.raw.truncate((end - self.pos) as usize * 2);
                looped = Some(a);
            }
        }
        if self.gain != 1.0 {
            self.raw.iter_mut().for_each(|s| *s *= self.gain);
        }
        self.pos += self.raw.len() as u64 / 2;
        self.chain.push(&self.raw, &mut self.out)?;
        if let Some(a) = looped {
            self.source.seek(a)?;
            self.pos = (a * self.rate()) as u64;
            return Ok(Read::Looped(a));
        }
        Ok(Read::Block)
    }
}

enum Read {
    Block,
    Looped(f64),
    Starved,
}

struct Fade {
    pipe: Pipe,
    total: usize,
    done: usize,
}

struct DeckState {
    shared: Arc<DeckShared>,
    producer: Producer<f32>,
    timeline: Timeline,
    written: u64,
    pipe: Option<Pipe>,
    fade: Option<Fade>,
    tempo: Tempo,
    range: Option<(f64, f64)>,
    announced: Option<u64>,
    ended: bool,
}

impl DeckState {
    fn new(shared: Arc<DeckShared>, producer: Producer<f32>) -> Self {
        Self {
            shared,
            producer,
            timeline: Arc::default(),
            written: 0,
            pipe: None,
            fade: None,
            tempo: Tempo::default(),
            range: None,
            announced: None,
            ended: true,
        }
    }

    fn mark(&self, at: u64, secs: f64, pipe: &Pipe) {
        self.timeline.lock().push_back(Marker {
            at,
            secs,
            secs_per_frame: pipe.chain.tempo.speed / f64::from(pipe.chain.out_rate),
            item: pipe.item.clone(),
            info: pipe.source.info().clone(),
        });
    }

    /// Titre et position réellement entendus.
    fn audible(&self) -> Option<(PlayItem, f64)> {
        let played = self.shared.played.load(Ordering::Acquire);
        let line = self.timeline.lock();
        let m = current_marker(&line, played)?;
        let secs = m.secs + played.saturating_sub(m.at) as f64 * m.secs_per_frame;
        Some((m.item.clone(), secs))
    }

    /// Installe un titre et rend caduc tout ce qui attendait dans le tampon.
    fn install(&mut self, pipe: Pipe) {
        self.shared.discard_until.store(self.written, Ordering::Release);
        self.shared.bypass.store(pipe.source.info().dop, Ordering::Relaxed);
        self.timeline.lock().clear();
        self.mark(self.written, pipe.item.start, &pipe);
        self.fade = None;
        self.pipe = Some(pipe);
        self.ended = false;
    }

    fn clear(&mut self) {
        self.shared.playing.store(false, Ordering::Relaxed);
        self.shared.discard_until.store(self.written, Ordering::Release);
        self.timeline.lock().clear();
        (self.pipe, self.fade, self.announced, self.ended) = (None, None, None, true);
    }

    fn push(&mut self, block: &[f32]) {
        // La place a été vérifiée avant de produire le bloc.
        if self.producer.push_entire_slice(block).is_ok() {
            self.written += block.len() as u64 / 2;
        }
    }

    fn drained(&self) -> bool {
        self.shared.played.load(Ordering::Acquire) >= self.written
    }
}

struct Engine {
    rx: Receiver<Command>,
    events: Sender<Event>,
    decks: Vec<DeckState>,
    next: Option<PlayItem>,
    prepared: Option<(PlayItem, Box<dyn Source>)>,
    mixer: Arc<Mutex<Mixer>>,
    master: Arc<MasterShared>,
    recorder: Arc<Mutex<Consumer<f32>>>,
    record_thread: Option<std::thread::JoinHandle<()>>,
    crossfade: f64,
    config: OutputConfig,
    output: Option<Output>,
    out_rate: u32,
    wanted_rate: u32,
    /// Le mode exclusif a échoué : partagé jusqu'au prochain changement de réglage.
    shared_fallback: bool,
    retry_at: Instant,
    check_at: Instant,
    idle_since: Instant,
    capture: Option<Capture>,
    sink: Option<(Arc<std::sync::atomic::AtomicBool>, std::thread::JoinHandle<()>)>,
    /// Fréquence de la bande prêtée au mélangeur, 0 sans bande.
    tape: u32,
    scratch: bool,
}

impl Engine {
    fn run(&mut self) {
        loop {
            let busy = self.any_playing();
            let wait = Duration::from_millis(if busy { 8 } else { 60 });
            match self.rx.recv_timeout(wait) {
                Ok(Command::Shutdown) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(c) => {
                    self.handle(c);
                    while let Ok(c) = self.rx.try_recv() {
                        if matches!(c, Command::Shutdown) {
                            self.shutdown();
                            return;
                        }
                        self.handle(c);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.watch_output();
            self.sort_tape();
            for i in 0..self.decks.len() {
                self.fill(i);
            }
            self.poll();
        }
        self.shutdown();
    }

    fn shutdown(&mut self) {
        self.stop_record();
        if let Some((stop, t)) = self.sink.take() {
            stop.store(true, Ordering::Release);
            let _ = t.join();
        }
        self.output = None;
    }

    fn emit(&self, e: Event) {
        let _ = self.events.send(e);
    }

    fn any_playing(&self) -> bool {
        self.decks.iter().any(|d| d.shared.playing.load(Ordering::Relaxed))
            || self.master.blips.sounding()
            || self.decks[0].shared.scratch.active()
    }

    fn open_media(&self, media: &Media) -> Result<Box<dyn Source>> {
        match media {
            Media::File(path) => {
                let exclusive = self.config.exclusive && !self.shared_fallback;
                decode::open(path, OpenOptions { dop: self.config.dop && exclusive })
            }
            Media::Stream(url) => Ok(Box::new(flux::FluxSource::open(url)?)),
        }
    }

    fn handle(&mut self, command: Command) {
        let n = self.decks.len();
        match command {
            Command::Load { deck, item, play } if deck < n => self.load(deck, item, play),
            Command::SetNext(item) => self.set_next(item),
            Command::Play(d) if d < n && self.decks[d].pipe.is_some() | !self.decks[d].ended => {
                self.ensure_output();
                self.decks[d].shared.playing.store(true, Ordering::Relaxed);
            }
            Command::Pause(d) if d < n => {
                self.decks[d].shared.playing.store(false, Ordering::Relaxed);
            }
            Command::Stop(d) if d < n => {
                self.decks[d].clear();
                if d == 0 {
                    (self.next, self.prepared) = (None, None);
                }
            }
            Command::Seek { deck, secs } if deck < n => self.restart(deck, Some(secs)),
            Command::SetTempo { deck, tempo } if deck < n => {
                if self.decks[deck].tempo != tempo {
                    self.decks[deck].tempo = tempo;
                    self.restart(deck, None);
                }
            }
            Command::SetLoop { deck, range } if deck < n => {
                self.decks[deck].range = range.filter(|(a, b)| b - a > 0.05);
                self.restart(deck, None);
            }
            Command::Scratch(on) => {
                self.scratch = on;
                self.lend_tape(on);
            }
            Command::SetCrossfade(secs) => self.crossfade = secs.clamp(0.0, 12.0),
            Command::SetOutput(cfg) => {
                if cfg != self.config {
                    self.config = cfg;
                    self.shared_fallback = false;
                    self.wanted_rate = 0;
                    self.output = None;
                    self.reopen();
                }
            }
            Command::StartRecord(path) => self.start_record(path),
            Command::StopRecord => self.stop_record(),
            _ => {}
        }
    }

    /// Prête au mélangeur la bande du scratch, ou la reprend.
    fn lend_tape(&mut self, on: bool) {
        let s = self.decks[0].shared.clone();
        let s = &s.scratch;
        if on {
            if self.tape == 0 {
                self.tape = self.out_rate;
                *s.slot.lock() = Some(Tape::new(self.out_rate));
            }
            s.on.store(true, Ordering::Release);
            return;
        }
        s.release();
        if !s.on.load(Ordering::Relaxed) {
            return;
        }
        let file = self.decks[0].audible().is_some_and(|(i, _)| matches!(i.media, Media::File(_)));
        if file && s.ready.load(Ordering::Acquire) && s.lag.swap(0, Ordering::Relaxed) > 0 {
            // Le disque a du retard sur ce qui a été décodé : la lecture reprend là où il en est.
            self.restart(0, None);
        }
        s.on.store(false, Ordering::Release);
    }

    /// Libère la bande rendue ; la remplace si la fréquence de sortie a changé.
    fn sort_tape(&mut self) {
        if self.tape == 0 {
            return;
        }
        let shared = self.decks[0].shared.clone();
        let s = &shared.scratch;
        if s.on.load(Ordering::Relaxed) {
            if self.tape != self.out_rate {
                self.lend_tape(false);
            } else {
                return;
            }
        }
        if s.ready.load(Ordering::Acquire) && self.output.is_none() && self.sink.is_none() {
            self.mixer.lock().flush();
        }
        if !s.ready.load(Ordering::Acquire) {
            *s.slot.lock() = None;
            self.tape = 0;
            if self.scratch {
                self.lend_tape(true);
            }
        }
    }

    fn load(&mut self, deck: usize, item: PlayItem, play: bool) {
        let token = item.token;
        if deck == 0 {
            (self.next, self.prepared) = (None, None);
        }
        match self.open_media(&item.media) {
            Ok(source) => self.install(deck, item, source, play),
            Err(e) => {
                self.decks[deck].clear();
                self.emit(Event::Failed { deck, token, message: e.to_string() });
            }
        }
    }

    fn install(&mut self, deck: usize, item: PlayItem, source: Box<dyn Source>, play: bool) {
        let token = item.token;
        if deck == 0 {
            self.decks[0].range = None;
            self.wanted_rate = source.info().sample_rate;
        }
        // La platine est vidée d'abord : une réouverture de sortie n'a pas à la reconstruire.
        self.decks[deck].clear();
        if play {
            self.ensure_output();
        }
        let tempo = self.decks[deck].tempo;
        match Pipe::new(item, source, self.out_rate, tempo) {
            Ok(pipe) => {
                self.decks[deck].install(pipe);
                self.flush_if_closed();
                self.decks[deck].shared.playing.store(play, Ordering::Relaxed);
            }
            Err(e) => self.emit(Event::Failed { deck, token, message: e.to_string() }),
        }
    }

    fn set_next(&mut self, item: Option<PlayItem>) {
        let newest = self.newest_token(0);
        let audible = self.decks[0].audible().map(|(i, _)| i.token);
        if newest.is_some() && newest != audible {
            // Le titre suivant est déjà en cours de décodage.
            if item.as_ref().map(|i| i.token) == newest {
                return;
            }
            self.restart(0, None);
        }
        if self.prepared.as_ref().map(|(i, _)| i) != item.as_ref() {
            self.prepared = None;
        }
        self.next = item;
    }

    fn newest_token(&self, deck: usize) -> Option<u64> {
        let d = &self.decks[deck];
        d.fade.as_ref().map(|f| f.pipe.item.token).or(d.pipe.as_ref().map(|p| p.item.token))
    }

    /// Reprend la platine à `secs`, ou là où elle en est, avec les réglages actuels.
    fn restart(&mut self, deck: usize, secs: Option<f64>) {
        let Some((mut item, at)) = self.decks[deck].audible() else { return };
        let secs = secs.unwrap_or(at).max(0.0);
        if deck == 0
            && let Some(newest) = self.newest_token(0).filter(|t| *t != item.token)
        {
            let d = &mut self.decks[0];
            let pending = d.fade.take().map(|f| f.pipe).or_else(|| d.pipe.take());
            if let Some(p) = pending.filter(|p| p.item.token == newest) {
                (self.next, self.prepared) = (Some(p.item), None);
            }
        }
        let reuse = self.decks[deck].pipe.take().filter(|p| {
            p.item == item || {
                let mut same = p.item.clone();
                same.start = item.start;
                same == item
            }
        });
        let source = match reuse {
            Some(mut p) => p.source.seek(secs).map(|()| p.source),
            None => Err(CoreError::Invalid(String::new())),
        };
        let source = source.or_else(|_| self.open_media(&item.media));
        item.start = secs;
        let (token, tempo) = (item.token, self.decks[deck].tempo);
        match source.and_then(|s| Pipe::new(item, s, self.out_rate, tempo)) {
            Ok(pipe) => {
                self.decks[deck].install(pipe);
                self.flush_if_closed();
            }
            Err(e) => {
                self.decks[deck].clear();
                self.emit(Event::Failed { deck, token, message: e.to_string() });
            }
        }
    }

    // ----- Sortie -----

    fn flush_if_closed(&self) {
        if self.output.is_none() && self.sink.is_none() {
            self.mixer.lock().flush();
        }
    }

    fn exclusive(&self) -> bool {
        self.config.exclusive && !self.shared_fallback
    }

    fn ensure_output(&mut self) {
        self.idle_since = Instant::now();
        if let Some((rate, data)) = &self.capture {
            if self.sink.is_none() {
                self.sink = Some(spawn_sink(*rate, data.clone(), self.mixer.clone()));
            }
            return;
        }
        let stale = self.exclusive()
            && self.output.as_ref().is_some_and(|o| o.is_exclusive() && !o.is_lost())
            && self.wanted_rate != 0
            && self.output.as_ref().map(|o| o.rate) != Some(self.wanted_rate);
        if self.output.is_none() || stale {
            self.reopen();
        }
    }

    fn reopen(&mut self) {
        if self.capture.is_some() {
            return;
        }
        self.output = None;
        let wanted = if self.wanted_rate == 0 { 48_000 } else { self.wanted_rate };
        let mut cfg = self.config.clone();
        cfg.exclusive = self.exclusive();
        let mut opened = Output::open(&cfg, wanted, &self.mixer);
        if let (Err(e), true) = (&opened, cfg.exclusive) {
            self.emit(Event::OutputFailed(format!("mode exclusif refusé ({e}), retour au partagé")));
            self.shared_fallback = true;
            cfg.exclusive = false;
            opened = Output::open(&cfg, wanted, &self.mixer);
        }
        match opened {
            Ok(o) => {
                let changed = o.rate != self.out_rate;
                self.out_rate = o.rate;
                self.emit(Event::Output { description: o.description.clone(), rate: o.rate });
                self.output = Some(o);
                if changed {
                    self.stop_record();
                    for d in 0..self.decks.len() {
                        self.restart(d, None);
                    }
                }
            }
            Err(e) => {
                self.retry_at = Instant::now() + Duration::from_secs(1);
                self.emit(Event::OutputFailed(e.to_string()));
            }
        }
    }

    /// Rouvre après une perte, suit la sortie par défaut, ferme quand plus rien ne joue.
    fn watch_output(&mut self) {
        if self.capture.is_some() {
            return;
        }
        let now = Instant::now();
        let playing = self.any_playing();
        if playing {
            self.idle_since = now;
        }
        if self.output.as_ref().is_some_and(Output::is_lost) {
            self.output = None;
            self.retry_at = now;
        }
        if self.output.is_none() {
            if playing && now >= self.retry_at {
                self.reopen();
            }
            return;
        }
        if now.duration_since(self.idle_since) > Duration::from_secs(10) {
            // Un flux ouvert empêcherait la mise en veille de l'ordinateur.
            self.output = None;
            return;
        }
        if self.config.device.is_none() && now >= self.check_at {
            self.check_at = now + Duration::from_secs(1);
            let current = self.output.as_ref().map(|o| o.device_id.clone());
            let default = output::default_device_id();
            if default.is_some() && default != current {
                self.reopen();
            }
        }
    }

    // ----- Décodage -----

    fn fill(&mut self, deck: usize) {
        if deck == 0 && self.decks[0].pipe.is_none() && !self.decks[0].ended && self.next.is_some() {
            // Titre très court, déjà décodé en entier quand le suivant a été connu.
            self.prepare();
            if self.can_chain()
                && let Err(e) = self.chain_next(true)
            {
                tracing::warn!("enchaînement impossible : {e}");
            }
        }
        // Borne le travail par tour : une platine ne doit pas affamer les autres.
        for _ in 0..48 {
            if self.decks[deck].producer.slots() < BLOCK * 2 {
                return;
            }
            match self.produce(deck) {
                Ok(true) => {}
                Ok(false) => return,
                Err(e) => {
                    let d = &mut self.decks[deck];
                    let token = d.pipe.as_ref().map_or(0, |p| p.item.token);
                    d.pipe = d.fade.take().map(|f| f.pipe);
                    self.emit(Event::Failed { deck, token, message: e.to_string() });
                    return;
                }
            }
        }
    }

    /// Ouvre le titre suivant un peu avant la fin.
    fn prepare(&mut self) {
        if self.prepared.is_some() {
            return;
        }
        let Some(item) = self.next.take() else { return };
        match self.open_media(&item.media) {
            Ok(s) => {
                self.next = Some(item.clone());
                self.prepared = Some((item, s));
            }
            Err(e) => {
                let token = item.token;
                self.emit(Event::Failed { deck: 0, token, message: e.to_string() });
            }
        }
    }

    /// Le titre préparé peut-il suivre sans rouvrir la sortie ?
    fn can_chain(&self) -> bool {
        let Some((_, s)) = &self.prepared else { return false };
        let i = s.info();
        let bypass = self.decks[0].shared.bypass.load(Ordering::Relaxed);
        i.dop == bypass && (!self.exclusive() || i.sample_rate == self.out_rate)
    }

    /// Produit un bloc. Faux s'il n'y a plus rien à produire pour l'instant.
    fn produce(&mut self, deck: usize) -> Result<bool> {
        let main = deck == 0;
        if self.decks[deck].fade.is_some() {
            return self.produce_fade(deck);
        }
        loop {
            let range = self.decks[deck].range;
            let (len, eof, flushed, remaining) = match &self.decks[deck].pipe {
                Some(p) => (p.out.len() / 2, p.eof, p.flushed, p.remaining()),
                None => return Ok(false),
            };
            if main && range.is_none() {
                let lead = PREPARE_SECS.max(self.crossfade + 2.0);
                if eof || remaining.is_some_and(|r| r < lead) {
                    self.prepare();
                }
                let follows = self.prepared.as_ref().is_some_and(|(i, _)| i.follows_album);
                if self.crossfade > 0.0
                    && !follows
                    && !eof
                    && self.can_chain()
                    && let Some(left) = remaining.filter(|r| *r <= self.crossfade)
                {
                    return self.begin_fade(left);
                }
            }
            if len >= BLOCK {
                let d = &mut self.decks[deck];
                if let Some(p) = &mut d.pipe {
                    let block: Vec<f32> = p.out.drain(..BLOCK * 2).collect();
                    d.push(&block);
                }
                return Ok(true);
            }
            if !eof {
                let d = &mut self.decks[deck];
                let Some(p) = &mut d.pipe else { return Ok(false) };
                match p.read_more(range)? {
                    Read::Block => {}
                    Read::Starved => return Ok(false),
                    Read::Looped(a) => {
                        let at = d.written + p.out.len() as u64 / 2 + p.chain.pending_out();
                        if let Some(p) = &d.pipe {
                            d.mark(at, a, p);
                        }
                    }
                }
                continue;
            }
            if main && self.can_chain() && self.chain_next(flushed)? {
                continue;
            }
            let d = &mut self.decks[deck];
            let Some(p) = &mut d.pipe else { return Ok(false) };
            if !flushed {
                p.chain.finish(&mut p.out)?;
                p.flushed = true;
                continue;
            }
            let rest = std::mem::take(&mut p.out);
            d.pipe = None;
            d.push(&rest);
            return Ok(false);
        }
    }

    /// Enchaîne à l'échantillon près. Faux s'il faut d'abord vider la chaîne du titre courant.
    fn chain_next(&mut self, flushed: bool) -> Result<bool> {
        let tempo = self.decks[0].tempo;
        let out_rate = self.out_rate;
        let d = &mut self.decks[0];
        let Some(rate) = self.prepared.as_ref().map(|(_, s)| s.info().sample_rate) else {
            return Ok(false);
        };
        let shares = d.pipe.as_ref().is_some_and(|p| p.chain.accepts(rate));
        if !flushed && !shares {
            return Ok(false);
        }
        let Some((item, source)) = self.prepared.take() else { return Ok(false) };
        self.next = None;
        let start = item.start;
        let mut pipe = Pipe::new(item, source, out_rate, tempo)?;
        let mut at = d.written;
        if let Some(old) = d.pipe.take() {
            at += old.out.len() as u64 / 2;
            if !flushed {
                // Même fréquence : le filtre continue sans voir la jonction.
                at += old.chain.pending_out();
                pipe.chain = old.chain;
            }
            pipe.out = old.out;
        }
        d.mark(at, start, &pipe);
        d.pipe = Some(pipe);
        Ok(true)
    }

    fn begin_fade(&mut self, left: f64) -> Result<bool> {
        let Some((item, source)) = self.prepared.take() else { return Ok(false) };
        self.next = None;
        let tempo = self.decks[0].tempo;
        let start = item.start;
        let pipe = Pipe::new(item, source, self.out_rate, tempo)?;
        let d = &mut self.decks[0];
        d.mark(d.written, start, &pipe);
        let total = ((left * f64::from(self.out_rate)) as usize).max(1);
        d.fade = Some(Fade { pipe, total, done: 0 });
        self.produce_fade(0)
    }

    fn produce_fade(&mut self, deck: usize) -> Result<bool> {
        let d = &mut self.decks[deck];
        let (Some(a), Some(f)) = (&mut d.pipe, &mut d.fade) else { return Ok(false) };
        for p in [&mut *a, &mut f.pipe] {
            while p.out.len() < BLOCK * 2 && !p.flushed {
                if p.eof {
                    p.chain.finish(&mut p.out)?;
                    p.flushed = true;
                } else if matches!(p.read_more(None)?, Read::Starved) {
                    return Ok(false);
                }
            }
            p.out.resize(p.out.len().max(BLOCK * 2), 0.0);
        }
        let mut block = Vec::with_capacity(BLOCK * 2);
        let tails = a.out.drain(..BLOCK * 2).zip(f.pipe.out.drain(..BLOCK * 2));
        for (i, (x, y)) in tails.enumerate() {
            let t = ((f.done + i / 2) as f32 / f.total as f32).min(1.0);
            let (s, c) = (t * std::f32::consts::FRAC_PI_2).sin_cos();
            block.push(x * c + y * s);
        }
        f.done += BLOCK;
        let over = f.done >= f.total;
        d.push(&block);
        if over {
            d.pipe = d.fade.take().map(|f| f.pipe);
        }
        Ok(true)
    }

    /// Annonce les changements entendus et les fins.
    fn poll(&mut self) {
        for i in 0..self.decks.len() {
            let d = &mut self.decks[i];
            let played = d.shared.played.load(Ordering::Acquire);
            let token = {
                let mut line = d.timeline.lock();
                while line.get(1).is_some_and(|m| m.at <= played) {
                    line.pop_front();
                }
                line.front().map(|m| m.item.token)
            };
            let mut event = None;
            if token.is_some() && token != d.announced {
                d.announced = token;
                event = token.map(|token| Event::Started { deck: i, token });
            }
            let finished = d.pipe.is_none() && !d.ended && d.drained();
            if let Some(e) = event {
                self.emit(e);
            }
            if finished {
                if i == 0 && self.prepared.is_some() {
                    // Fréquence différente en mode exclusif : la sortie est rouverte ici.
                    if let Some((item, source)) = self.prepared.take() {
                        self.next = None;
                        self.install(0, item, source, true);
                        continue;
                    }
                }
                let d = &mut self.decks[i];
                d.ended = true;
                d.shared.playing.store(false, Ordering::Relaxed);
                self.emit(Event::Ended { deck: i });
            }
        }
    }

    // ----- Enregistrement du mix -----

    fn start_record(&mut self, path: PathBuf) {
        self.stop_record();
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: self.out_rate,
            bits_per_sample: 24,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = match hound::WavWriter::create(&path, spec) {
            Ok(w) => w,
            Err(e) => {
                self.emit(Event::OutputFailed(format!("enregistrement impossible : {e}")));
                return;
            }
        };
        let (ring, master, events) = (self.recorder.clone(), self.master.clone(), self.events.clone());
        while ring.lock().pop().is_ok() {}
        master.recording.store(true, Ordering::Release);
        self.record_thread = std::thread::Builder::new()
            .name("enregistrement".into())
            .spawn(move || {
                let mut ring = ring.lock();
                loop {
                    let on = master.recording.load(Ordering::Acquire);
                    while let Ok(s) = ring.pop() {
                        let v = (f64::from(s) * 8_388_607.0).clamp(-8_388_608.0, 8_388_607.0);
                        if writer.write_sample(v as i32).is_err() {
                            master.recording.store(false, Ordering::Release);
                            break;
                        }
                    }
                    if !on {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                if writer.finalize().is_ok() {
                    let _ = events.send(Event::Recorded(path));
                }
            })
            .ok();
    }

    fn stop_record(&mut self) {
        self.master.recording.store(false, Ordering::Release);
        if let Some(t) = self.record_thread.take() {
            let _ = t.join();
        }
    }
}

fn spawn_sink(
    rate: u32,
    data: Arc<Mutex<Vec<f32>>>,
    mixer: Arc<Mutex<Mixer>>,
) -> (Arc<std::sync::atomic::AtomicBool>, std::thread::JoinHandle<()>) {
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = stop.clone();
    mixer.lock().set_rate(rate);
    let thread = std::thread::spawn(move || {
        let mut buf = vec![0.0; 960];
        while !flag.load(Ordering::Acquire) {
            if let Some(mut m) = mixer.try_lock() {
                m.render(&mut buf);
                data.lock().extend_from_slice(&buf);
            }
            // Environ dix fois le temps réel.
            std::thread::sleep(Duration::from_millis(1));
        }
    });
    (stop, thread)
}

#[cfg(test)]
mod tests {
    use super::super::decode::tests::sine_wav;
    use super::*;
    use std::path::Path;

    fn engine(rate: u32) -> (EngineHandle, Arc<Mutex<Vec<f32>>>) {
        let data = Arc::new(Mutex::new(Vec::new()));
        let h = EngineHandle::start_with(OutputConfig::default(), Some((rate, data.clone())));
        (h.unwrap(), data)
    }
    fn item(token: u64, path: &Path) -> PlayItem {
        PlayItem { token, media: Media::File(path.into()), gain_db: 0.0, start: 0.0, follows_album: false }
    }
    fn wait(h: &EngineHandle, want: impl Fn(&Event) -> bool) -> Vec<Event> {
        let mut seen = Vec::new();
        let limit = Instant::now() + Duration::from_secs(10);
        while Instant::now() < limit {
            if let Ok(e) = h.events.recv_timeout(Duration::from_millis(100)) {
                let done = want(&e);
                seen.push(e);
                if done {
                    return seen;
                }
            }
        }
        panic!("événement attendu absent, reçus : {seen:?}");
    }
    fn trimmed(data: &Mutex<Vec<f32>>) -> Vec<f32> {
        let d = data.lock();
        let left: Vec<f32> = d.iter().step_by(2).copied().collect();
        let a = left.iter().position(|v| *v != 0.0).unwrap();
        let b = left.iter().rposition(|v| *v != 0.0).unwrap();
        left[a..=b].to_vec()
    }

    /// Un morceau coupé en deux fichiers doit se rejouer comme s'il était entier.
    #[test]
    fn gapless_join_is_seamless() {
        let dir = tempfile::tempdir().unwrap();
        let whole = sine_wav(dir.path(), "tout.wav", 44_100, 4.0, 441.0);
        let mut r = hound::WavReader::open(&whole).unwrap();
        let samples: Vec<i16> = r.samples::<i16>().map(|s| s.unwrap()).collect();
        let cut = 88_231 * 2;
        for (name, part) in [("a.wav", &samples[..cut]), ("b.wav", &samples[cut..])] {
            let mut w = hound::WavWriter::create(dir.path().join(name), r.spec()).unwrap();
            part.iter().for_each(|s| w.write_sample(*s).unwrap());
            w.finalize().unwrap();
        }
        for rate in [44_100u32, 48_000] {
            let (h, data) = engine(rate);
            h.send(Command::Load { deck: 0, item: item(1, &dir.path().join("a.wav")), play: true });
            h.send(Command::SetNext(Some(item(2, &dir.path().join("b.wav")))));
            let seen = wait(&h, |e| matches!(e, Event::Ended { deck: 0 }));
            assert!(seen.contains(&Event::Started { deck: 0, token: 2 }));
            let out = trimmed(&data);
            let expected = 4.0 * f64::from(rate);
            assert!((out.len() as f64 - expected).abs() < 4.0, "{rate} : {}", out.len());
            // Aucune rupture de pente à la jonction.
            let mid = out.len() / 2;
            let limit = 0.5 * 441.0 * std::f32::consts::TAU / rate as f32 * 1.02;
            for w in out[mid - 2000..mid + 2000].windows(2) {
                assert!((w[1] - w[0]).abs() <= limit, "rupture à {rate}");
            }
        }
    }

    #[test]
    fn crossfade_overlaps_tracks() {
        let dir = tempfile::tempdir().unwrap();
        let a = sine_wav(dir.path(), "a.wav", 48_000, 2.0, 400.0);
        let b = sine_wav(dir.path(), "b.wav", 48_000, 2.0, 600.0);
        let (h, data) = engine(48_000);
        h.send(Command::SetCrossfade(1.0));
        h.send(Command::Load { deck: 0, item: item(1, &a), play: true });
        h.send(Command::SetNext(Some(item(2, &b))));
        wait(&h, |e| matches!(e, Event::Ended { .. }));
        let secs = trimmed(&data).len() as f64 / 48_000.0;
        assert!((secs - 3.0).abs() < 0.06, "{secs}");
    }

    #[test]
    fn seek_loop_and_position() {
        let dir = tempfile::tempdir().unwrap();
        let a = sine_wav(dir.path(), "a.wav", 48_000, 30.0, 400.0);
        let (h, _) = engine(48_000);
        h.send(Command::Load { deck: 0, item: item(1, &a), play: false });
        wait(&h, |e| matches!(e, Event::Started { .. }));
        h.send(Command::Seek { deck: 0, secs: 12.0 });
        std::thread::sleep(Duration::from_millis(150));
        assert!((h.status(0).position - 12.0).abs() < 0.01);
        h.send(Command::SetLoop { deck: 0, range: Some((12.0, 12.5)) });
        h.send(Command::Play(0));
        for _ in 0..20 {
            std::thread::sleep(Duration::from_millis(30));
            let p = h.status(0).position;
            assert!((11.99..=12.52).contains(&p), "hors boucle : {p}");
        }
    }

    /// Le disque remonté à la main garde sa place quand la platine quitte l'écran.
    #[test]
    fn scratching_then_leaving_keeps_the_place() {
        let dir = tempfile::tempdir().unwrap();
        let a = sine_wav(dir.path(), "a.wav", 48_000, 60.0, 400.0);
        let (h, _) = engine(48_000);
        let until = |what: &str, ok: &dyn Fn() -> bool| {
            let start = Instant::now();
            while !ok() {
                assert!(start.elapsed() < Duration::from_secs(5), "{what}");
                std::thread::sleep(Duration::from_millis(2));
            }
        };
        h.send(Command::Load { deck: 0, item: item(1, &a), play: true });
        h.send(Command::Scratch(true));
        let s = &h.decks[0].scratch;
        until("la bande n'arrive pas", &|| s.ready.load(Ordering::Acquire) && h.status(0).position > 6.0);
        s.hold();
        until("le disque ne s'arrête pas", &|| s.speed.get().abs() < 0.001);
        let from = h.status(0).position;
        s.turn(-4.0);
        until("le disque ne remonte pas", &|| (h.status(0).position - from + 4.0).abs() < 0.01);
        h.send(Command::Pause(0));
        std::thread::sleep(Duration::from_millis(30));
        h.send(Command::Scratch(false));
        until("la bande n'est pas rendue", &|| !s.ready.load(Ordering::Acquire));
        std::thread::sleep(Duration::from_millis(60));
        let at = h.status(0).position;
        assert!((at - from + 4.0).abs() < 0.05, "{at} au lieu de {}", from - 4.0);
        until("la bande reste en mémoire", &|| s.slot.lock().is_none());
        h.send(Command::Play(0));
        until("la lecture ne reprend pas", &|| h.status(0).position > at + 0.5);
    }

    #[test]
    fn unreadable_file_is_reported() {
        let (h, _) = engine(48_000);
        h.send(Command::Load { deck: 0, item: item(7, Path::new("absent.flac")), play: true });
        wait(&h, |e| matches!(e, Event::Failed { token: 7, .. }));
    }

    #[test]
    fn changing_the_next_track_late_is_honoured() {
        let dir = tempfile::tempdir().unwrap();
        let a = sine_wav(dir.path(), "a.wav", 48_000, 1.0, 400.0);
        let b = sine_wav(dir.path(), "b.wav", 48_000, 1.0, 500.0);
        let (h, _) = engine(48_000);
        h.send(Command::Load { deck: 0, item: item(1, &a), play: false });
        h.send(Command::SetNext(Some(item(2, &b))));
        std::thread::sleep(Duration::from_millis(200));
        h.send(Command::SetNext(Some(item(3, &b))));
        h.send(Command::Play(0));
        let seen = wait(&h, |e| matches!(e, Event::Ended { .. }));
        assert!(seen.contains(&Event::Started { deck: 0, token: 3 }));
        assert!(!seen.contains(&Event::Started { deck: 0, token: 2 }));
    }
}
