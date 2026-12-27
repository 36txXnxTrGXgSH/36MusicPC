//! Fil de l'assistant : écoute, comprend, agit, répond. L'interface ne fait que lire son état.

use crate::brain::{self, Reply};
use crate::local::Local;
use crate::mic::{Detector, Microphone, RATE, Speech};
use crate::rules::{self, Intent};
use crate::stt::Transcriber;
use crate::tools::{Screen, ScreenRequest, Tools};
use crate::{IaError, Models, Result, tts};
use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, unbounded};
use m36_core::avatar::AvatarState;
use m36_core::config::VoiceConfig;
use m36_core::playback::player::Player;
use m36_core::playback::{Command, PlaybackController};
use parking_lot::Mutex;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default)]
pub struct View {
    pub state: AvatarState,
    /// Dernière phrase entendue ou écrite.
    pub heard: String,
    pub reply: String,
    /// Change à chaque réponse, pour l'afficher une fois.
    pub serial: u64,
    /// Niveau du micro, de 0 à 1.
    pub level: f32,
    pub listening: bool,
}

enum Message {
    Listen { hold: bool },
    Release,
    Text(String),
    Configure(VoiceConfig),
}

pub struct Assistant {
    tx: Sender<Message>,
    view: Arc<Mutex<View>>,
    models_dir: std::path::PathBuf,
    requests: Receiver<ScreenRequest>,
}

impl Assistant {
    pub fn start(player: Arc<Player>, config: VoiceConfig, screen: Screen) -> Self {
        let (tx, rx) = unbounded();
        let (ask, requests) = unbounded();
        let view = Arc::new(Mutex::new(View::default()));
        let models_dir = player.library().paths.models();
        let worker = Worker {
            player,
            config,
            view: view.clone(),
            mic: None,
            detector: Detector::default(),
            heard: Vec::new(),
            session: None,
            ducked: None,
            transcriber: None,
            local: None,
            screen,
            ask,
            used: Instant::now(),
            retry: None,
        };
        let spawned = std::thread::Builder::new().name("assistant".into()).spawn(move || worker.run(&rx));
        if let Err(e) = spawned {
            tracing::error!("assistant indisponible : {e}");
        }
        Self { tx, view, models_dir, requests }
    }

    /// Ouvre le micro. `hold` : jusqu'à `release` ; sinon jusqu'à la fin de la phrase.
    pub fn listen(&self, hold: bool) {
        let _ = self.tx.send(Message::Listen { hold });
    }

    pub fn release(&self) {
        let _ = self.tx.send(Message::Release);
    }

    pub fn submit(&self, text: impl Into<String>) {
        let _ = self.tx.send(Message::Text(text.into()));
    }

    pub fn configure(&self, config: VoiceConfig) {
        let _ = self.tx.send(Message::Configure(config));
    }

    pub fn view(&self) -> View {
        self.view.lock().clone()
    }

    /// Changement d'affichage demandé par l'IA, à appliquer par l'interface.
    pub fn screen_request(&self) -> Option<ScreenRequest> {
        self.requests.try_recv().ok()
    }

    pub fn models(&self) -> Models {
        Models::find(&self.models_dir)
    }
}

struct Session {
    hold: bool,
    since: Instant,
}

struct Worker {
    player: Arc<Player>,
    config: VoiceConfig,
    view: Arc<Mutex<View>>,
    mic: Option<Microphone>,
    detector: Detector,
    heard: Vec<f32>,
    session: Option<Session>,
    /// Volume d'avant l'écoute.
    ducked: Option<f32>,
    transcriber: Option<Transcriber>,
    local: Option<Local>,
    screen: Screen,
    ask: Sender<ScreenRequest>,
    used: Instant,
    retry: Option<Instant>,
}

const UNLOAD: Duration = Duration::from_secs(300);
/// Mots d'une commande que les règles traitent seules.
const SIMPLE: usize = 5;
const LONGEST: Duration = Duration::from_secs(15);

impl Worker {
    fn run(mut self, rx: &Receiver<Message>) {
        loop {
            let busy = self.mic.is_some() || self.config.wake;
            let wait = Duration::from_millis(if busy { 30 } else { 1000 });
            match rx.recv_timeout(wait) {
                Ok(Message::Listen { hold }) => self.begin(hold),
                Ok(Message::Release) => {
                    if self.session.as_ref().is_some_and(|s| s.hold) {
                        self.finish();
                    }
                }
                Ok(Message::Text(t)) => self.answer(&t),
                Ok(Message::Configure(c)) => {
                    if c.microphone != self.config.microphone || !c.wake {
                        self.mic = None;
                    }
                    if (&c.server, &c.model) != (&self.config.server, &self.config.model) {
                        self.local = None;
                    }
                    self.retry = None;
                    self.config = c;
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            self.pump();
            if self.used.elapsed() > UNLOAD {
                self.transcriber = None;
                if let Some(l) = &mut self.local {
                    l.forget();
                }
            }
        }
        self.unduck();
    }

    fn set(&self, state: AvatarState) {
        self.view.lock().state = state;
    }

    fn reply(&self, r: Reply) {
        {
            let mut v = self.view.lock();
            v.reply.clone_from(&r.text);
            v.serial += 1;
            v.state = AvatarState::Speaking;
        }
        if self.config.speak
            && let Err(e) = tts::speak(&r.text)
        {
            tracing::warn!("{e}");
        }
        self.set(r.mood.map_or(AvatarState::Idle, AvatarState::Feeling));
    }

    fn fail(&self, e: &IaError) {
        tracing::warn!("assistant : {e}");
        self.reply(Reply { text: e.to_string(), mood: None });
    }

    fn open_mic(&mut self) -> Result<()> {
        if self.mic.is_none() {
            let models = Models::find(&self.player.library().paths.models());
            if models.whisper.is_none() {
                return Err(IaError::MissingModel(
                    "placez un modèle whisper (ggml-small.bin) dans le dossier modeles".into(),
                ));
            }
            self.mic = Some(Microphone::open(self.config.microphone.as_deref())?);
            self.detector = Detector::default();
        }
        Ok(())
    }

    fn begin(&mut self, hold: bool) {
        if let Err(e) = self.open_mic() {
            self.fail(&e);
            return;
        }
        self.heard.clear();
        self.session = Some(Session { hold, since: Instant::now() });
        // La musique baisse pendant l'écoute pour ne pas gêner la reconnaissance.
        let v = self.player.state().volume;
        self.ducked.get_or_insert(v);
        self.player.execute(Command::SetVolume(v * 0.35));
        let mut view = self.view.lock();
        view.listening = true;
        view.state = AvatarState::Listening;
    }

    fn unduck(&mut self) {
        if let Some(v) = self.ducked.take() {
            self.player.execute(Command::SetVolume(v));
        }
    }

    fn pump(&mut self) {
        if self.mic.is_none() {
            if self.config.wake && self.retry.is_none_or(|t| t < Instant::now()) {
                match self.open_mic() {
                    Ok(()) => {}
                    Err(e) => {
                        // Un seul message, puis un nouvel essai discret chaque minute.
                        if self.retry.is_none() {
                            self.fail(&e);
                        }
                        self.retry = Some(Instant::now() + Duration::from_secs(60));
                    }
                }
            }
            return;
        }
        let mut state = Speech::Silence;
        while let Some(block) = self.mic.as_ref().and_then(|m| m.samples.try_recv().ok()) {
            self.heard.extend_from_slice(&block);
            state = self.detector.push(&block);
            if state == Speech::Ended {
                break;
            }
        }
        self.view.lock().level = (self.detector.level * 6.0).min(1.0);
        let done =
            self.session.as_ref().map(|s| s.since.elapsed() > LONGEST || (!s.hold && state == Speech::Ended));
        match done {
            Some(true) => self.finish(),
            Some(false) => {}
            None if state == Speech::Ended => self.wake(),
            None if state == Speech::Silence => {
                // Hors parole, on garde une demi-seconde pour ne pas couper le premier mot.
                let extra = self.heard.len().saturating_sub(RATE as usize / 2);
                self.heard.drain(..extra);
            }
            None => {
                // Une longue suite sans pause est de la musique ou une conversation : on l'oublie.
                if self.heard.len() > RATE as usize * 12 {
                    self.heard.clear();
                    self.detector = Detector::default();
                }
            }
        }
    }

    fn finish(&mut self) {
        self.session = None;
        if !self.config.wake {
            self.mic = None;
        }
        self.view.lock().listening = false;
        self.unduck();
        let audio = std::mem::take(&mut self.heard);
        if audio.len() < RATE as usize / 4 {
            self.set(AvatarState::Idle);
            return;
        }
        self.set(AvatarState::Thinking);
        match self.transcribe(&audio) {
            Ok(t) if t.is_empty() => self.reply(Reply { text: "Je n'ai rien entendu.".into(), mood: None }),
            Ok(t) => self.answer(&t),
            Err(e) => self.fail(&e),
        }
    }

    fn wake(&mut self) {
        let audio = std::mem::take(&mut self.heard);
        match self.transcribe(&audio) {
            Ok(t) => match rules::after_wake_word(&t, &self.config.wake_word) {
                Some(rest) if rest.is_empty() => self.begin(false),
                Some(rest) => self.answer(&rest),
                None => {}
            },
            Err(e) => {
                self.config.wake = false;
                self.mic = None;
                self.fail(&e);
            }
        }
    }

    fn transcribe(&mut self, audio: &[f32]) -> Result<String> {
        self.used = Instant::now();
        let lib = self.player.library();
        if self.transcriber.is_none() {
            let model = Models::find(&lib.paths.models())
                .whisper
                .ok_or_else(|| IaError::MissingModel("whisper (ggml-small.bin)".into()))?;
            self.transcriber = Some(Transcriber::load(&model)?);
        }
        let lists: Vec<_> =
            lib.playlists().unwrap_or_default().into_iter().take(12).map(|p| p.name).collect();
        let hint = format!(
            "{}, titre suivant, pause, baisse le volume, lance la playlist {}.",
            self.config.wake_word,
            lists.join(", ")
        );
        let started = Instant::now();
        let text = self.transcriber.as_ref().map_or(Ok(String::new()), |t| t.transcribe(audio, &hint))?;
        tracing::debug!("transcription en {:?}", started.elapsed());
        Ok(text)
    }

    /// Réponse de l'IA locale, si l'utilisateur en a choisi une.
    fn ask_local(&mut self, text: &str) -> Option<Result<String>> {
        self.used = Instant::now();
        let server = self.config.server.as_deref()?;
        let local = self.local.get_or_insert_with(|| Local::new(server, self.config.model.as_deref()));
        let ask = &self.ask;
        let tools = Tools {
            player: &self.player,
            screen: &self.screen,
            send: &|r| {
                let _ = ask.send(r);
            },
        };
        Some(local.ask(text, &tools))
    }

    fn answer(&mut self, text: &str) {
        {
            let mut v = self.view.lock();
            v.heard = text.to_string();
            v.state = AvatarState::Thinking;
        }
        let intent = rules::parse(text);
        // Une commande courte et sûre n'attend pas l'IA. Le reste lui est confié si elle est là.
        let simple = matches!(intent, Some(Intent::Player(_) | Intent::Help))
            && text.split_whitespace().count() <= SIMPLE;
        if !simple {
            match self.ask_local(text) {
                Some(Ok(text)) => {
                    let mood = brain::current(&self.player).map(|(_, f)| brain::mood(f.as_deref()));
                    self.reply(Reply { text, mood });
                    return;
                }
                Some(Err(e)) if intent.is_none() => {
                    self.fail(&e);
                    return;
                }
                Some(Err(e)) => tracing::warn!("IA locale : {e}"),
                None => {}
            }
        }
        let reply = match intent {
            Some(i) => brain::run(&i, &self.player),
            None => {
                Reply { text: format!("Je n'ai pas compris « {text} ». Dites « aide »."), mood: None }
            }
        };
        self.reply(reply);
    }
}
