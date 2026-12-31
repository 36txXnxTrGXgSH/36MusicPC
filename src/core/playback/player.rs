//! Le lecteur : relie la file, le moteur audio et la bibliothèque.

use super::queue::{Queue, QueueItem};
use super::{Command, PlaybackController, PlayerState};
use crate::Result;
use crate::audio::dsp;
use crate::audio::engine::{self, Capture, EngineHandle, Event, Media, PlayItem};
use crate::audio::output::OutputConfig;
use crate::audio::stream::Tempo;
use crate::cast::Caster;
use crate::config::{AudioConfig, Normalize};
use crate::library::{Library, Track};
use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, unbounded};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

/// Référence de sonie ReplayGain 2.
const TARGET_LUFS: f32 = -18.0;

/// Messages destinés à l'utilisateur.
#[derive(Debug, Clone, PartialEq)]
pub enum Notice {
    Info(String),
    Error(String),
}

struct Inner {
    queue: Queue,
    stream: Option<String>,
    tempo: Tempo,
    loop_range: Option<(f64, f64)>,
    normalize: Normalize,
    output: String,
    /// Titre dont l'écoute est en cours de comptage.
    listening: Option<(u64, i64)>,
    listened: f64,
    failures: usize,
}

pub struct Player {
    /// Diffusion sur un appareil proche. Fermée avant le moteur.
    pub cast: Caster,
    engine: EngineHandle,
    library: Arc<Library>,
    inner: Mutex<Inner>,
    notices: (Sender<Notice>, Receiver<Notice>),
}

#[derive(Debug, Serialize, Deserialize)]
struct Session {
    tracks: Vec<i64>,
    current: usize,
    position: f64,
}

impl Player {
    pub fn start(library: Arc<Library>, config: &AudioConfig) -> Result<Arc<Self>> {
        Self::start_with(library, config, None)
    }

    pub fn start_with(
        library: Arc<Library>,
        config: &AudioConfig,
        capture: Option<Capture>,
    ) -> Result<Arc<Self>> {
        let engine = EngineHandle::start_with(config.output.clone(), capture)?;
        let mut queue = Queue::default();
        queue.repeat = config.repeat;
        queue.set_shuffle(config.shuffle);
        let (master, tap) = (engine.master.clone(), engine.tap.clone());
        let player = Arc::new(Self {
            cast: Caster::new(master, tap, engine.sender(), config.output.clone()),
            engine,
            library,
            inner: Mutex::new(Inner {
                queue,
                stream: None,
                tempo: Tempo::default(),
                loop_range: None,
                normalize: config.normalize,
                output: String::new(),
                listening: None,
                listened: 0.0,
                failures: 0,
            }),
            notices: unbounded(),
        });
        player.engine.master.volume.set(config.volume);
        player.engine.master.mute.store(config.mute, Ordering::Relaxed);
        player.set_equalizer(config.eq_on, config.eq);
        player.set_crossfade(config.crossfade);
        player.execute(Command::SetTempo(config.tempo));
        let weak = Arc::downgrade(&player);
        let events = player.engine.events.clone();
        std::thread::Builder::new().name("lecteur".into()).spawn(move || Self::listen(&weak, &events))?;
        Ok(player)
    }

    /// Suit les événements du moteur : la lecture avance même si l'interface est réduite.
    fn listen(player: &Weak<Self>, events: &Receiver<Event>) {
        let mut last = Instant::now();
        loop {
            let event = events.recv_timeout(Duration::from_millis(500));
            let Some(p) = player.upgrade() else { return };
            let dt = last.elapsed().as_secs_f64();
            last = Instant::now();
            if p.engine.decks[0].playing.load(Ordering::Relaxed) {
                p.inner.lock().listened += dt;
            }
            match event {
                Ok(e) => p.on_event(e),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn on_event(&self, event: Event) {
        let mut i = self.inner.lock();
        match event {
            Event::Started { deck: 0, token } => {
                i.queue.started(token);
                i.failures = 0;
                self.close_listen(&mut i);
                if let Some(c) = i.queue.current().filter(|c| c.token == token) {
                    i.listening = Some((token, c.track));
                }
                i.loop_range = None;
                self.sync_next(&mut i);
            }
            Event::Ended { deck: 0 } => {
                self.close_listen(&mut i);
                // Fin de file : le premier titre est prêt à repartir, en pause.
                if i.stream.is_none() {
                    let first = i.queue.items().first().map(|x| x.token);
                    if let Some(t) = first
                        && i.queue.jump(t)
                    {
                        self.load_current(&mut i, false, 0.0);
                    }
                }
            }
            Event::Failed { deck: 0, token, message } => {
                let name = self.name_of(&i, token);
                self.notify(Notice::Error(format!("{name} : {message}")));
                let current = i.queue.current().is_some_and(|c| c.token == token);
                i.queue.mark_bad(token);
                i.failures += 1;
                if current && i.failures <= i.queue.items().len() {
                    if i.queue.skip().is_some() {
                        self.load_current(&mut i, true, 0.0);
                    }
                } else {
                    self.sync_next(&mut i);
                }
            }
            Event::Failed { message, .. } => self.notify(Notice::Error(message)),
            Event::Output { description, .. } => i.output = description,
            Event::OutputFailed(m) => match self.cast.lost() {
                Some(name) => {
                    self.notify(Notice::Info(format!("{name} ne répond plus : retour sur l'ordinateur")));
                }
                None => self.notify(Notice::Error(m)),
            },
            Event::Recorded(path) => {
                self.notify(Notice::Info(format!("Mix enregistré : {}", path.display())));
            }
            Event::Started { .. } | Event::Ended { .. } => {}
        }
    }

    fn name_of(&self, i: &Inner, token: u64) -> String {
        i.queue
            .index_of(token)
            .and_then(|k| self.library.snapshot().get(i.queue.items()[k].track).cloned())
            .map_or_else(|| "Lecture impossible".into(), |t| t.title.clone())
    }

    /// Compte l'écoute du titre quitté : la moitié, ou quatre minutes.
    fn close_listen(&self, i: &mut Inner) {
        let listened = std::mem::take(&mut i.listened);
        let Some((_, id)) = i.listening.take() else { return };
        let snapshot = self.library.snapshot();
        let Some(t) = snapshot.get(id) else { return };
        let counted = listened >= (t.duration * 0.5).min(240.0) && listened > 0.5;
        if !counted && !(1.0..30.0).contains(&listened) {
            return;
        }
        if let Err(e) = self.library.record_listen(id, listened, counted) {
            tracing::warn!("écoute non enregistrée : {e}");
        }
    }

    pub fn notify(&self, n: Notice) {
        let _ = self.notices.0.send(n);
    }

    pub fn notices(&self) -> Vec<Notice> {
        self.notices.1.try_iter().collect()
    }

    pub fn engine(&self) -> &EngineHandle {
        &self.engine
    }

    pub fn library(&self) -> &Arc<Library> {
        &self.library
    }

    /// Titres de la file, et rang du titre en cours.
    pub fn queue(&self) -> (Vec<QueueItem>, Option<usize>) {
        let i = self.inner.lock();
        (i.queue.items().to_vec(), i.queue.current_index())
    }

    /// Gain de normalisation d'un titre, borné par sa crête.
    pub fn gain_for(&self, t: &Track, mode: Normalize) -> f32 {
        if mode == Normalize::Off {
            return 0.0;
        }
        let s = self.library.snapshot();
        let f = s.features.get(&t.id);
        let measured = f.filter(|f| f.lufs > -60.0).map(|f| TARGET_LUFS - f.lufs);
        let album = (mode == Normalize::Album).then_some(t.gain_album).flatten();
        let gain = album.or(t.gain_track).or(measured).unwrap_or(0.0).clamp(-24.0, 12.0);
        let peak = t.peak.or(f.map(|f| f.peak)).filter(|p| *p > 0.01).unwrap_or(1.0);
        gain.min((-dsp::gain_to_db(peak)).max(0.0))
    }

    fn play_item(&self, i: &Inner, item: QueueItem, start: f64) -> Option<PlayItem> {
        let s = self.library.snapshot();
        let t = s.get(item.track)?;
        let previous = i.queue.current().and_then(|c| s.get(c.track).cloned());
        Some(PlayItem {
            token: item.token,
            media: Media::File(t.path.clone()),
            gain_db: self.gain_for(t, i.normalize),
            start,
            follows_album: previous.is_some_and(|p| t.follows(&p)),
        })
    }

    fn sync_next(&self, i: &mut Inner) {
        if i.stream.is_some() {
            return;
        }
        let next = i.queue.peek_next().and_then(|n| self.play_item(i, n, 0.0));
        self.engine.send(engine::Command::SetNext(next));
    }

    fn load_current(&self, i: &mut Inner, play: bool, start: f64) {
        i.stream = None;
        let Some(c) = i.queue.current() else {
            self.engine.send(engine::Command::Stop(0));
            return;
        };
        match self.play_item(i, c, start) {
            Some(item) => {
                self.engine.send(engine::Command::Load { deck: 0, item, play });
                self.sync_next(i);
            }
            None => {
                // Titre retiré de la bibliothèque depuis : on passe au suivant.
                i.queue.mark_bad(c.token);
                if i.queue.skip().is_some() {
                    self.load_current(i, play, 0.0);
                }
            }
        }
    }

    pub fn set_equalizer(&self, on: bool, gains: [f32; 10]) {
        let m = &self.engine.master;
        for (a, g) in m.eq.iter().zip(gains) {
            a.set(g);
        }
        // Le préampli compense la bande la plus haute : l'égaliseur ne peut pas saturer.
        let top = gains.iter().fold(0f32, |a, b| a.max(*b));
        m.preamp.set(if top > 0.0 { dsp::db_to_gain(-top) } else { 1.0 });
        m.eq_on.store(on, Ordering::Relaxed);
    }

    pub fn set_crossfade(&self, secs: f64) {
        self.engine.send(engine::Command::SetCrossfade(secs));
    }

    pub fn set_output(&self, config: OutputConfig) {
        self.cast.set_home(config);
    }

    pub fn set_normalize(&self, mode: Normalize) {
        let mut i = self.inner.lock();
        if i.normalize == mode {
            return;
        }
        i.normalize = mode;
        if i.queue.current().is_some() && i.stream.is_none() {
            let s = self.engine.status(0);
            self.load_current(&mut i, s.playing, s.position);
        }
    }

    pub fn start_recording(&self) -> PathBuf {
        let path = self.library.paths.mixes().join(format!("mix-{}.wav", crate::library::now()));
        self.engine.send(engine::Command::StartRecord(path.clone()));
        path
    }

    pub fn stop_recording(&self) {
        self.engine.send(engine::Command::StopRecord);
    }

    pub fn is_recording(&self) -> bool {
        self.engine.master.recording.load(Ordering::Relaxed)
    }

    /// Mémorise la file et la position pour la prochaine ouverture.
    pub fn save_session(&self) -> Result<()> {
        let mut i = self.inner.lock();
        self.close_listen(&mut i);
        let session = Session {
            tracks: i.queue.items().iter().map(|x| x.track).collect(),
            current: i.queue.current_index().unwrap_or(0),
            position: if i.stream.is_some() { 0.0 } else { self.engine.status(0).position },
        };
        self.library.set_value("session", &serde_json::to_string(&session)?)
    }

    /// Restaure la dernière session, en pause.
    pub fn restore_session(&self) -> Result<()> {
        let Some(text) = self.library.get_value("session")? else { return Ok(()) };
        let mut s: Session = serde_json::from_str(&text)?;
        let snapshot = self.library.snapshot();
        let wanted = s.tracks.get(s.current).copied();
        s.tracks.retain(|id| snapshot.get(*id).is_some());
        let at = wanted.and_then(|w| s.tracks.iter().position(|t| *t == w));
        if s.tracks.is_empty() {
            return Ok(());
        }
        let mut i = self.inner.lock();
        i.queue.set(&s.tracks, at.unwrap_or(0));
        self.load_current(&mut i, false, if at.is_some() { s.position } else { 0.0 });
        Ok(())
    }
}

impl PlaybackController for Player {
    fn execute(&self, command: Command) {
        use engine::Command as E;
        let master = &self.engine.master;
        let far = self.cast.volume();
        let mut i = self.inner.lock();
        match command {
            Command::Play => self.engine.send(E::Play(0)),
            Command::Pause => self.engine.send(E::Pause(0)),
            Command::Toggle => {
                let playing = self.engine.decks[0].playing.load(Ordering::Relaxed);
                self.engine.send(if playing { E::Pause(0) } else { E::Play(0) });
            }
            Command::Stop => {
                self.close_listen(&mut i);
                i.stream = None;
                self.engine.send(E::Pause(0));
                self.engine.send(E::Seek { deck: 0, secs: 0.0 });
            }
            Command::Next => {
                if i.queue.skip().is_some() {
                    self.load_current(&mut i, true, 0.0);
                }
            }
            Command::Previous => {
                // Comme sur un iPod : d'abord revenir au début, puis au titre précédent.
                if self.engine.status(0).position > 3.0 || i.queue.back().is_none() {
                    self.engine.send(E::Seek { deck: 0, secs: 0.0 });
                } else {
                    self.load_current(&mut i, true, 0.0);
                }
            }
            Command::Seek(secs) => self.engine.send(E::Seek { deck: 0, secs }),
            Command::SeekBy(d) => {
                let s = self.engine.status(0);
                let to = (s.position + d).clamp(0.0, s.duration.unwrap_or(f64::MAX));
                self.engine.send(E::Seek { deck: 0, secs: to });
            }
            // Pendant une diffusion, le curseur est celui de l'appareil.
            Command::SetVolume(v) if far.is_some() => self.cast.set_volume(Some(v), Some(false)),
            Command::ChangeVolume(d) if let Some((v, mute)) = far => {
                self.cast.set_volume(Some(v + d), Some(mute && d <= 0.0));
            }
            Command::SetMute(on) if far.is_some() => self.cast.set_volume(None, Some(on)),
            Command::ToggleMute if let Some((_, mute)) = far => self.cast.set_volume(None, Some(!mute)),
            Command::SetVolume(v) => {
                master.volume.set(v.clamp(0.0, 1.0));
                master.mute.store(false, Ordering::Relaxed);
            }
            Command::ChangeVolume(d) => {
                master.volume.set((master.volume.get() + d).clamp(0.0, 1.0));
                if d > 0.0 {
                    master.mute.store(false, Ordering::Relaxed);
                }
            }
            Command::SetMute(on) => master.mute.store(on, Ordering::Relaxed),
            Command::ToggleMute => {
                master.mute.fetch_xor(true, Ordering::Relaxed);
            }
            Command::SetShuffle(on) => {
                i.queue.set_shuffle(on);
                self.sync_next(&mut i);
            }
            Command::SetRepeat(r) => {
                i.queue.repeat = r;
                self.sync_next(&mut i);
            }
            Command::SetTempo(t) => {
                i.tempo =
                    Tempo { speed: t.speed.clamp(0.25, 4.0), semitones: t.semitones.clamp(-12.0, 12.0), ..t };
                self.engine.send(E::SetTempo { deck: 0, tempo: i.tempo });
            }
            Command::SetLoop(range) => {
                i.loop_range = range;
                self.engine.send(E::SetLoop { deck: 0, range });
            }
            Command::PlayTracks { ids, start } => {
                if !ids.is_empty() {
                    i.failures = 0;
                    i.queue.set(&ids, start);
                    self.load_current(&mut i, true, 0.0);
                }
            }
            Command::ShuffleTracks(ids) => {
                if !ids.is_empty() {
                    let start = crate::library::smart::random_seed() as usize % ids.len();
                    i.failures = 0;
                    i.queue.set_shuffle(true);
                    i.queue.set(&ids, start);
                    self.load_current(&mut i, true, 0.0);
                }
            }
            Command::PlayNext(ids) | Command::Enqueue(ids) if i.queue.items().is_empty() => {
                i.queue.set(&ids, 0);
                self.load_current(&mut i, true, 0.0);
            }
            Command::PlayNext(ids) => {
                i.queue.play_next(&ids);
                self.sync_next(&mut i);
            }
            Command::Enqueue(ids) => {
                i.queue.append(&ids);
                self.sync_next(&mut i);
            }
            Command::JumpTo(token) => {
                if i.queue.jump(token) {
                    self.load_current(&mut i, true, 0.0);
                }
            }
            Command::RemoveFromQueue(token) => {
                let playing = self.engine.decks[0].playing.load(Ordering::Relaxed);
                if i.queue.remove(token) {
                    self.load_current(&mut i, playing, 0.0);
                } else {
                    self.sync_next(&mut i);
                }
            }
            Command::MoveInQueue { from, to } => {
                i.queue.move_item(from, to);
                self.sync_next(&mut i);
            }
            Command::ClearQueue => {
                self.close_listen(&mut i);
                i.queue.clear();
                i.stream = None;
                self.engine.send(E::Stop(0));
            }
            Command::PlayStream(url) => {
                self.close_listen(&mut i);
                i.stream = Some(url.clone());
                let item = PlayItem {
                    token: u64::MAX,
                    media: Media::Stream(url),
                    gain_db: 0.0,
                    start: 0.0,
                    follows_album: false,
                };
                self.engine.send(E::Load { deck: 0, item, play: true });
            }
        }
    }

    fn state(&self) -> PlayerState {
        let s = self.engine.status(0);
        let far = self.cast.volume();
        let i = self.inner.lock();
        let snapshot = self.library.snapshot();
        let track = match i.stream {
            Some(_) => None,
            None => i.queue.current().and_then(|c| snapshot.get(c.track).cloned()),
        };
        // Juste après un changement, le moteur décrit encore l'ancien titre.
        let current = i.queue.current().map(|c| c.token);
        let fresh = i.stream.is_some() || (s.token.is_some() && s.token == current);
        let known = track.as_ref().map_or(0.0, |t| t.duration);
        PlayerState {
            playing: s.playing,
            stream: i.stream.clone(),
            // Ce que l'on entend, si l'appareil a du retard.
            position: if fresh { (s.position - self.cast.late() * i.tempo.speed).max(0.0) } else { 0.0 },
            duration: s.duration.filter(|_| fresh).unwrap_or(known),
            info: s.info,
            track,
            volume: far.map_or_else(|| self.engine.master.volume.get(), |f| f.0),
            mute: far.map_or_else(|| self.engine.master.mute.load(Ordering::Relaxed), |f| f.1),
            shuffle: i.queue.is_shuffled(),
            repeat: i.queue.repeat,
            tempo: i.tempo,
            loop_range: i.loop_range,
            queue_version: i.queue.version,
            output: i.output.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::tests::{id_of, sample};

    fn player(lib: Library) -> Arc<Player> {
        let sink = Arc::new(Mutex::new(Vec::new()));
        Player::start_with(Arc::new(lib), &AudioConfig::default(), Some((48_000, sink))).unwrap()
    }
    fn until(what: &str, f: impl Fn() -> bool) {
        for _ in 0..500 {
            if f() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("jamais atteint : {what}");
    }
    fn title(p: &Player) -> String {
        p.state().track.map(|t| t.title.clone()).unwrap_or_default()
    }

    #[test]
    fn plays_through_the_queue_and_rewinds() {
        let (_d, lib, _) = sample();
        let ids = vec![id_of(&lib, "Aube"), id_of(&lib, "Brume")];
        let p = player(lib);
        p.execute(Command::PlayTracks { ids, start: 0 });
        until("second titre", || title(&p) == "Brume" && p.state().playing);
        until("retour au début, en pause", || title(&p) == "Aube" && !p.state().playing);
    }

    #[test]
    fn unreadable_file_is_skipped_with_a_notice() {
        let (_d, lib, music) = sample();
        let ids = vec![id_of(&lib, "Aube"), id_of(&lib, "Déluge")];
        std::fs::remove_file(music.join("0.wav")).unwrap();
        let p = player(lib);
        p.execute(Command::PlayTracks { ids, start: 0 });
        until("titre suivant", || title(&p) == "Déluge" && p.state().playing);
        assert!(matches!(&p.notices()[0], Notice::Error(m) if m.contains("Aube")));
    }

    #[test]
    fn session_survives_a_restart() {
        let (d, lib, _) = sample();
        let ids = vec![id_of(&lib, "Aube"), id_of(&lib, "Déluge")];
        let p = player(lib);
        p.execute(Command::PlayTracks { ids, start: 1 });
        p.execute(Command::Pause);
        p.execute(Command::Seek(2.0));
        until("position", || (p.state().position - 2.0).abs() < 0.05);
        p.save_session().unwrap();
        drop(p);
        let paths = crate::paths::AppPaths::at(d.path().join("donnees")).unwrap();
        let p = player(Library::open(paths).unwrap());
        p.restore_session().unwrap();
        until("reprise", || title(&p) == "Déluge" && (p.state().position - 2.0).abs() < 0.05);
        assert!(!p.state().playing);
    }

    #[test]
    fn normalisation_is_bounded_by_the_peak() {
        let (_d, lib, _) = sample();
        let p = player(lib);
        let t = Track { gain_track: Some(9.0), peak: Some(0.5), ..Default::default() };
        assert!((p.gain_for(&t, Normalize::Track) - 6.02).abs() < 0.01);
        assert_eq!(p.gain_for(&t, Normalize::Off), 0.0);
        let t = Track { gain_track: Some(-7.0), ..Default::default() };
        assert_eq!(p.gain_for(&t, Normalize::Track), -7.0);
    }
}
