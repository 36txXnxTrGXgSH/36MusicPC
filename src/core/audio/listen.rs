//! Fil d'analyse : écoute la prise de son et publie une description à jour toutes les 5 ms.
//!
//! Il dort quand personne ne regarde : un visualiseur masqué ne coûte rien.

use super::dsp::AtomicF32;
use super::tap::Tap;
use m36_analyse::share::Shared;
use m36_analyse::{Extractor, SoundFrame};
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const STEP: Duration = Duration::from_millis(5);
/// Sans demande depuis ce délai, le fil s'endort.
const PATIENCE: Duration = Duration::from_millis(1500);

#[derive(Default)]
struct State {
    frame: Shared<SoundFrame>,
    stop: AtomicBool,
    playing: AtomicBool,
    /// Nombre de demandes : l'interface l'augmente à chaque image animée.
    wanted: AtomicU32,
    /// Vrai si la voix compte aussi.
    sung: AtomicBool,
    /// Durée moyenne d'une analyse, en millisecondes.
    cost: AtomicF32,
}

pub struct Listener {
    state: Arc<State>,
    thread: Option<JoinHandle<()>>,
    spare: Box<SoundFrame>,
    pub frame: Box<SoundFrame>,
}

impl Listener {
    pub fn start(tap: Arc<Tap>) -> Self {
        let state = Arc::new(State::default());
        let shared = state.clone();
        let thread = std::thread::Builder::new().name("ecoute".into()).spawn(move || run(&tap, &shared));
        if let Err(e) = &thread {
            tracing::error!("analyse du son impossible : {e}");
        }
        Self { state, thread: thread.ok(), spare: Box::default(), frame: Box::default() }
    }

    /// À appeler à chaque image animée : tient le fil éveillé et prend la dernière analyse.
    pub fn refresh(&mut self, playing: bool) {
        self.state.playing.store(playing, Ordering::Relaxed);
        self.state.wanted.fetch_add(1, Ordering::Relaxed);
        if let Some(t) = &self.thread {
            t.thread().unpark();
        }
        self.state.frame.read(&mut self.frame, &mut self.spare);
    }

    /// Écarte la voix de ce que voient les animations, ou la laisse.
    pub fn skip_voice(&self, on: bool) {
        self.state.sung.store(!on, Ordering::Relaxed);
    }

    /// Temps passé par analyse, en millisecondes.
    pub fn cost(&self) -> f32 {
        self.state.cost.get()
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.state.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            t.thread().unpark();
            let _ = t.join();
        }
    }
}

fn run(tap: &Tap, s: &State) {
    let mut ear = Box::<Extractor>::default();
    let mut block = Vec::with_capacity(1 << 16);
    let mut line = VecDeque::new();
    let (mut cursor, mut wanted) = (0, s.wanted.load(Ordering::Relaxed));
    let (mut asked, mut heard, mut last) = (Instant::now(), Instant::now(), Instant::now());
    while !s.stop.load(Ordering::Relaxed) {
        let w = s.wanted.load(Ordering::Relaxed);
        if w != wanted {
            (wanted, asked) = (w, Instant::now());
        } else if asked.elapsed() > PATIENCE {
            std::thread::park_timeout(Duration::from_secs(2));
            last = Instant::now();
            continue;
        }
        tap.pull(&mut cursor, &mut block);
        hold_back(&mut line, &mut block, tap.late.get(), tap.rate.load(Ordering::Relaxed));
        if s.playing.load(Ordering::Relaxed) && !block.is_empty() {
            heard = Instant::now();
        } else if !s.playing.load(Ordering::Relaxed) || heard.elapsed() > Duration::from_millis(150) {
            ear.silence();
            block.clear();
        }
        let dt = last.elapsed().as_secs_f32().min(0.1);
        last = Instant::now();
        let rate = tap.rate.load(Ordering::Relaxed).max(8000) as f32;
        ear.skip_voice = !s.sung.load(Ordering::Relaxed);
        ear.push(&block, rate);
        s.frame.publish(ear.update(rate, dt));
        let ms = last.elapsed().as_secs_f32() * 1000.0;
        s.cost.set(s.cost.get() + (ms - s.cost.get()) * 0.02);
        std::thread::sleep(STEP);
    }
}

/// Retient le son autant que l'appareil qui le joue, pour que l'image suive ce que l'on entend.
fn hold_back(line: &mut VecDeque<[f32; 2]>, block: &mut Vec<[f32; 2]>, late: f32, rate: u32) {
    if late <= 0.0 {
        if line.capacity() > 0 {
            *line = VecDeque::new();
        }
        return;
    }
    line.extend(block.iter());
    let keep = (late.min(15.0) * rate as f32) as usize;
    let out = line.len().saturating_sub(keep);
    block.clear();
    block.extend(line.drain(..out));
    // Un retard qui raccourcit ne rejoue pas tout d'un coup.
    let most = rate as usize / 4;
    if block.len() > most {
        block.drain(..block.len() - most);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_late_speaker_delays_the_picture() {
        let (mut line, mut out) = (VecDeque::new(), Vec::new());
        for i in 0..300 {
            let mut block = vec![[i as f32; 2]; 10];
            hold_back(&mut line, &mut block, 1.0, 1000);
            out.extend(block);
        }
        // Une seconde retenue sur trois : les deux premières sont passées, dans l'ordre.
        assert_eq!((out.len(), out[0][0], out[1999][0]), (2000, 0.0, 199.0));
        let mut block = vec![[7.0; 2]; 10];
        hold_back(&mut line, &mut block, 0.0, 1000);
        assert_eq!((block.len(), line.capacity()), (10, 0));
    }

    #[test]
    fn hears_plays_rests_and_stops() {
        let tap = Arc::new(Tap::default());
        let mut l = Listener::start(tap.clone());
        let tone: Vec<f32> = (0..4800)
            .flat_map(|i| [(i as f32 / 48_000.0 * 440.0 * std::f32::consts::TAU).sin() * 0.5; 2])
            .collect();
        let until = Instant::now() + Duration::from_secs(5);
        while l.frame.rms[0] < 0.3 && Instant::now() < until {
            tap.write(&tone);
            l.refresh(true);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(l.frame.rms[0] > 0.3 && l.frame.energy > 0.0, "{}", l.frame.rms[0]);
        while l.frame.energy > 0.02 && Instant::now() < until {
            l.refresh(false);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(l.frame.energy <= 0.02);
        assert!(l.cost() < 5.0, "{} ms par analyse", l.cost());
        let at = Instant::now();
        drop(l);
        assert!(at.elapsed() < Duration::from_millis(500));
    }
}
