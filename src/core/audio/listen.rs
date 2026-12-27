//! Fil d'analyse : écoute la prise de son et publie une description à jour toutes les 5 ms.
//!
//! Il dort quand personne ne regarde : un visualiseur masqué ne coûte rien.

use super::dsp::AtomicF32;
use super::tap::Tap;
use m36_analyse::share::Shared;
use m36_analyse::{Extractor, SoundFrame};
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
        if s.playing.load(Ordering::Relaxed) && !block.is_empty() {
            heard = Instant::now();
        } else if !s.playing.load(Ordering::Relaxed) || heard.elapsed() > Duration::from_millis(150) {
            ear.silence();
            block.clear();
        }
        let dt = last.elapsed().as_secs_f32().min(0.1);
        last = Instant::now();
        let rate = tap.rate.load(Ordering::Relaxed).max(8000) as f32;
        ear.push(&block, rate);
        s.frame.publish(ear.update(rate, dt));
        let ms = last.elapsed().as_secs_f32() * 1000.0;
        s.cost.set(s.cost.get() + (ms - s.cost.get()) * 0.02);
        std::thread::sleep(STEP);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
