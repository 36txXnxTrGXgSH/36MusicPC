//! Mélangeur temps réel. Aucune allocation ni attente dans `render`.

use super::blips::{Blips, Voice};
use super::dsp::{AtomicF32, Biquad, Equalizer, Limiter, volume_curve};
use super::scratch::{Feed, Platter, Scratch};
use super::tap::Tap;
use parking_lot::Mutex;
use rtrb::{Consumer, Producer};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::Instant;

/// Platine 0 = lecture principale ; 1 à 4 = table de mixage.
pub const DECKS: usize = 5;
const BLOCK: usize = 1024;
/// Rampe anti-clic, en trames.
const RAMP: f32 = 1.0 / 128.0;

/// État d'une platine, partagé entre moteur, interface et rappel audio.
#[derive(Debug)]
pub struct DeckShared {
    /// Trames réellement jouées depuis le début du flux.
    pub played: AtomicU64,
    /// Les trames antérieures à cette position sont jetées sans être jouées.
    pub discard_until: AtomicU64,
    pub playing: AtomicBool,
    /// Vrai pour du DoP : aucun traitement ne doit toucher aux échantillons.
    pub bypass: AtomicBool,
    pub gain: AtomicF32,
    pub pan: AtomicF32,
    pub low: AtomicF32,
    pub mid: AtomicF32,
    pub high: AtomicF32,
    /// −1 = passe-bas fermé, 0 = neutre, +1 = passe-haut.
    pub filter: AtomicF32,
    pub level: AtomicF32,
    pub scratch: Scratch,
}

impl Default for DeckShared {
    fn default() -> Self {
        Self {
            played: AtomicU64::new(0),
            discard_until: AtomicU64::new(0),
            playing: AtomicBool::new(false),
            bypass: AtomicBool::new(false),
            gain: AtomicF32::new(1.0),
            pan: AtomicF32::default(),
            low: AtomicF32::default(),
            mid: AtomicF32::default(),
            high: AtomicF32::default(),
            filter: AtomicF32::default(),
            level: AtomicF32::default(),
            scratch: Scratch::default(),
        }
    }
}

/// Réglages généraux partagés.
#[derive(Debug)]
pub struct MasterShared {
    /// Position du curseur, 0 à 1.
    pub volume: AtomicF32,
    pub mute: AtomicBool,
    pub eq_on: AtomicBool,
    pub eq: [AtomicF32; 10],
    pub preamp: AtomicF32,
    pub recording: AtomicBool,
    /// Où copier le son pendant une diffusion sur le réseau.
    pub cast: Mutex<Option<Producer<f32>>>,
    /// L'appareil joue : l'ordinateur se tait.
    pub casting: AtomicBool,
    pub underruns: AtomicU32,
    /// Sons brefs posés sur la musique : jeux et calage.
    pub blips: Blips,
}

/// Microsecondes écoulées depuis le premier appel.
pub fn micros() -> u64 {
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);
    START.elapsed().as_micros() as u64
}

impl Default for MasterShared {
    fn default() -> Self {
        Self {
            volume: AtomicF32::new(1.0),
            mute: AtomicBool::new(false),
            eq_on: AtomicBool::new(false),
            eq: Default::default(),
            preamp: AtomicF32::new(1.0),
            recording: AtomicBool::new(false),
            cast: Mutex::new(None),
            casting: AtomicBool::new(false),
            underruns: AtomicU32::new(0),
            blips: Blips::default(),
        }
    }
}

struct Deck {
    shared: Arc<DeckShared>,
    ring: Consumer<f32>,
    /// Trames sorties du tampon : le disque tenu à la main peut en rejouer d'anciennes.
    taken: u64,
    platter: Option<Platter>,
    gate: f32,
    gain: [f32; 2],
    tone: [Biquad; 3],
    tone_db: [f32; 3],
    filter: Biquad,
    filter_pos: f32,
}

impl Deck {
    /// Jette les trames périmées après un déplacement.
    fn discard(&mut self) {
        let until = self.shared.discard_until.load(Ordering::Acquire);
        if until > self.taken {
            let n = ((until - self.taken) as usize).min(self.ring.slots() / 2);
            if let Ok(chunk) = self.ring.read_chunk(n * 2) {
                chunk.commit_all();
                self.taken += n as u64;
                self.shared.played.store(self.taken, Ordering::Release);
            }
        }
    }

    fn discarding(&self) -> bool {
        self.shared.discard_until.load(Ordering::Acquire) > self.taken
    }

    /// Prend la bande que le moteur prête, ou la rend.
    fn trade(&mut self) {
        let s = &self.shared.scratch;
        let wanted = s.on.load(Ordering::Acquire) && !self.shared.bypass.load(Ordering::Relaxed);
        if wanted == self.platter.is_some() {
            return;
        }
        let Some(mut slot) = s.slot.try_lock() else { return };
        if wanted {
            let Some(tape) = slot.take() else { return };
            let until = self.shared.discard_until.load(Ordering::Acquire).min(self.taken);
            self.platter = Some(Platter::new(tape, self.taken, until, self.gate, Platter::grabs(s)));
        } else if let Some(p) = self.platter.take() {
            // Ce que le disque n'avait pas encore rejoué est passé : le moteur s'y replace avant.
            self.gate = p.speed().clamp(0.0, 1.0);
            *slot = Some(p.into_tape());
            self.shared.played.store(self.taken, Ordering::Release);
        }
        s.ready.store(wanted, Ordering::Release);
    }

    /// Remplit `buf` et renvoie le nombre de trames utiles.
    fn pull(&mut self, buf: &mut [f32], rate: u32) -> usize {
        self.trade();
        if let Some(p) = &mut self.platter {
            let mut feed = Feed {
                ring: &mut self.ring,
                taken: &mut self.taken,
                playing: self.shared.playing.load(Ordering::Relaxed),
                until: self.shared.discard_until.load(Ordering::Acquire),
                rate,
            };
            let n = p.spin(buf, &self.shared.scratch, &mut feed);
            let lag = self.taken.saturating_sub(p.heard());
            self.shared.scratch.lag.store(lag as u32, Ordering::Relaxed);
            self.shared.played.store(p.heard(), Ordering::Release);
            return n;
        }
        let frames = buf.len() / 2;
        let mut done = 0;
        while done < frames {
            let discarding = self.discarding();
            let open = self.shared.playing.load(Ordering::Relaxed) && !discarding;
            if self.gate <= 0.0 && !open {
                if discarding {
                    self.discard();
                    if !self.discarding() && self.shared.playing.load(Ordering::Relaxed) {
                        continue;
                    }
                }
                break;
            }
            let ramping = if open { self.gate < 1.0 } else { true };
            let mut want = frames - done;
            if ramping {
                let steps = if open { (1.0 - self.gate) / RAMP } else { self.gate / RAMP };
                want = want.min((steps.ceil() as usize).max(1));
            }
            let mut n = want.min(self.ring.slots() / 2);
            if discarding {
                let until = self.shared.discard_until.load(Ordering::Acquire);
                n = n.min(until.saturating_sub(self.taken) as usize);
            }
            if n == 0 {
                // Rien à fondre : on ferme la porte d'un coup.
                if !open {
                    self.gate = 0.0;
                    continue;
                }
                break;
            }
            let slice = &mut buf[done * 2..(done + n) * 2];
            if self.ring.pop_entire_slice(slice).is_err() {
                break;
            }
            if ramping {
                let step = if open { RAMP } else { -RAMP };
                for f in slice.as_chunks_mut::<2>().0 {
                    self.gate = (self.gate + step).clamp(0.0, 1.0);
                    f[0] *= self.gate;
                    f[1] *= self.gate;
                }
            }
            self.taken += n as u64;
            self.shared.played.store(self.taken, Ordering::Release);
            done += n;
        }
        done
    }

    fn shape(&mut self, buf: &mut [f32], rate: u32) {
        let s = &self.shared;
        let tone = [s.low.get(), s.mid.get(), s.high.get()];
        let r = f64::from(rate);
        for (i, db) in tone.into_iter().enumerate() {
            if db != self.tone_db[i] {
                let v = f64::from(db);
                match i {
                    0 => self.tone[0].shelf(r, 250.0, v, false),
                    1 => self.tone[1].peaking(r, 1000.0, 0.7, v),
                    _ => self.tone[2].shelf(r, 4000.0, v, true),
                }
                self.tone_db[i] = db;
            }
            if db != 0.0 {
                self.tone[i].process(buf);
            }
        }
        let pos = s.filter.get();
        if pos.abs() > 0.02 {
            if pos != self.filter_pos {
                let x = f64::from(pos.abs());
                if pos < 0.0 {
                    self.filter.lowpass(r, 20_000.0 * (0.005f64).powf(x), 0.9);
                } else {
                    self.filter.highpass(r, 20.0 * 400f64.powf(x), 0.9);
                }
            }
            self.filter.process(buf);
        } else if self.filter_pos != 0.0 {
            self.filter.reset();
        }
        self.filter_pos = if pos.abs() > 0.02 { pos } else { 0.0 };

        let (g, pan) = (s.gain.get(), s.pan.get());
        let target = [g * (1.0 - pan.max(0.0)), g * (1.0 + pan.min(0.0))];
        let mut peak = 0f32;
        for f in buf.as_chunks_mut::<2>().0 {
            for c in 0..2 {
                let d = target[c] - self.gain[c];
                // Glissement court, puis valeur exacte pour rester transparent.
                self.gain[c] = if d.abs() < 1e-4 { target[c] } else { self.gain[c] + d * 0.004 };
                f[c] *= self.gain[c];
                peak = peak.max(f[c].abs());
            }
        }
        s.level.set(peak.max(s.level.get() * 0.9));
    }
}

pub struct Mixer {
    decks: Vec<Deck>,
    master: Arc<MasterShared>,
    tap: Arc<Tap>,
    recorder: Producer<f32>,
    eq: Equalizer,
    limiter: Limiter,
    volume: f32,
    rate: u32,
    buf: Vec<f32>,
    voice: Voice,
}

impl Mixer {
    pub fn new(
        decks: Vec<(Arc<DeckShared>, Consumer<f32>)>,
        master: Arc<MasterShared>,
        tap: Arc<Tap>,
        recorder: Producer<f32>,
    ) -> Self {
        let decks = decks
            .into_iter()
            .map(|(shared, ring)| Deck {
                gain: [shared.gain.get(); 2],
                taken: shared.played.load(Ordering::Relaxed),
                platter: None,
                shared,
                ring,
                gate: 0.0,
                tone: Default::default(),
                tone_db: [0.0; 3],
                filter: Biquad::default(),
                filter_pos: 0.0,
            })
            .collect();
        Self {
            decks,
            volume: volume_curve(master.volume.get()),
            master,
            tap,
            recorder,
            eq: Equalizer::default(),
            limiter: Limiter::default(),
            rate: 48_000,
            buf: vec![0.0; BLOCK * 2],
            voice: Voice::default(),
        }
    }

    pub fn set_rate(&mut self, rate: u32) {
        self.rate = rate;
        self.tap.rate.store(rate, Ordering::Relaxed);
        for d in &mut self.decks {
            d.tone_db = [f32::NAN; 3];
            d.filter_pos = 0.0;
        }
    }

    /// Jette les trames périmées quand aucune sortie n'est ouverte.
    pub fn flush(&mut self) {
        for d in &mut self.decks {
            d.gate = 0.0;
            d.trade();
            if let Some(p) = &mut d.platter {
                p.follow(&mut Feed {
                    ring: &mut d.ring,
                    taken: &mut d.taken,
                    playing: false,
                    until: d.shared.discard_until.load(Ordering::Acquire),
                    rate: self.rate,
                });
                d.shared.played.store(p.heard(), Ordering::Release);
            } else {
                d.discard();
            }
        }
    }

    /// Remplit `out` (stéréo entrelacée).
    pub fn render(&mut self, out: &mut [f32]) {
        for block in out.chunks_mut(BLOCK * 2) {
            self.render_block(block);
        }
    }

    fn render_block(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        let bypass = self.decks[0].shared.bypass.load(Ordering::Relaxed);
        if bypass {
            self.decks[0].pull(out, self.rate);
            return;
        }
        for d in &mut self.decks {
            let buf = &mut self.buf[..out.len()];
            let playing = d.shared.playing.load(Ordering::Relaxed);
            let n = d.pull(buf, self.rate);
            if n == 0 {
                d.shared.level.set(d.shared.level.get() * 0.9);
                continue;
            }
            if playing && n * 2 < buf.len() && !d.shared.scratch.held.load(Ordering::Relaxed) {
                self.master.underruns.fetch_add(1, Ordering::Relaxed);
            }
            d.shape(&mut buf[..n * 2], self.rate);
            for (o, s) in out.iter_mut().zip(&buf[..n * 2]) {
                *o += s;
            }
        }
        if self.master.eq_on.load(Ordering::Relaxed) {
            let gains = std::array::from_fn(|i| self.master.eq[i].get());
            self.eq.configure(self.rate, gains);
            let pre = self.master.preamp.get();
            if pre != 1.0 {
                out.iter_mut().for_each(|s| *s *= pre);
            }
            self.eq.process(out);
        }
        self.limiter.process(out, self.rate);
        // Avant le volume : l'image et l'enregistrement ne dépendent pas du niveau d'écoute.
        self.tap.write(out);
        if self.master.recording.load(Ordering::Relaxed) {
            let _ = self.recorder.push_entire_slice(out);
        }
        // Sans attendre : le verrou n'est pris ailleurs qu'au début et à la fin d'une diffusion.
        if let Some(mut c) = self.master.cast.try_lock()
            && let Some(c) = c.as_mut()
        {
            let _ = c.push_entire_slice(out);
        }
        self.voice.play(&self.master.blips, out, self.rate);
        let mute = self.master.mute.load(Ordering::Relaxed) || self.master.casting.load(Ordering::Relaxed);
        let target = if mute { 0.0 } else { volume_curve(self.master.volume.get()) };
        if self.volume == target && target == 1.0 {
            return;
        }
        for f in out.as_chunks_mut::<2>().0 {
            let d = target - self.volume;
            self.volume = if d.abs() < 1e-4 { target } else { self.volume + d * 0.004 };
            f[0] *= self.volume;
            f[1] *= self.volume;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::blips::Sound;
    use super::*;
    use rtrb::RingBuffer;

    fn setup() -> (Mixer, Producer<f32>, Arc<DeckShared>, Arc<MasterShared>) {
        let (p, c) = RingBuffer::new(1 << 16);
        let (rec, _) = RingBuffer::new(16);
        let (d, m) = (Arc::new(DeckShared::default()), Arc::new(MasterShared::default()));
        let mixer = Mixer::new(vec![(d.clone(), c)], m.clone(), Arc::default(), rec);
        (mixer, p, d, m)
    }

    #[test]
    fn full_volume_is_transparent_after_the_ramp() {
        let (mut mixer, mut p, d, _) = setup();
        let src: Vec<f32> = (0..8000).map(|i| (i as f32 * 0.01).sin() * 0.7).collect();
        p.push_entire_slice(&src).unwrap();
        d.playing.store(true, Ordering::Relaxed);
        let mut out = vec![0.0; 8000];
        mixer.render(&mut out);
        assert_eq!(out[300..], src[300..]);
        assert_eq!(d.played.load(Ordering::Relaxed), 4000);
    }

    #[test]
    fn seek_discards_old_frames_without_a_click() {
        let (mut mixer, mut p, d, _) = setup();
        p.push_entire_slice(&vec![0.5; 20_000]).unwrap();
        p.push_entire_slice(&vec![-0.5; 20_000]).unwrap();
        d.playing.store(true, Ordering::Relaxed);
        let mut out = vec![0.0; 2000];
        mixer.render(&mut out);
        d.discard_until.store(10_000, Ordering::Release);
        let mut out = vec![0.0; 4000];
        mixer.render(&mut out);
        assert!(out[0] > 0.0 && *out.last().unwrap() == -0.5);
        let jump = out.windows(3).map(|w| (w[2] - w[0]).abs()).fold(0f32, f32::max);
        assert!(jump < 0.02, "saut de {jump}");
    }

    #[test]
    fn pause_fades_then_stops_consuming() {
        let (mut mixer, mut p, d, _) = setup();
        p.push_entire_slice(&vec![0.5; 40_000]).unwrap();
        d.playing.store(true, Ordering::Relaxed);
        let mut out = vec![0.0; 2000];
        mixer.render(&mut out);
        d.playing.store(false, Ordering::Relaxed);
        mixer.render(&mut out);
        assert_eq!(*out.last().unwrap(), 0.0);
        let played = d.played.load(Ordering::Relaxed);
        mixer.render(&mut out);
        assert_eq!(d.played.load(Ordering::Relaxed), played);
    }

    #[test]
    fn short_sounds_sit_on_the_music_and_go_away() {
        let (mut mixer, _p, _, m) = setup();
        let mut out = vec![0.0; 4096];
        mixer.render(&mut out);
        assert!(out.iter().all(|s| *s == 0.0));
        m.blips.ask(Sound::Tap);
        mixer.render(&mut out);
        assert!(out.iter().any(|s| s.abs() > 0.1));
        out.resize(9600, 0.0);
        mixer.render(&mut out);
        mixer.render(&mut out);
        assert!(out.iter().all(|s| *s == 0.0), "le son de touche ne s'arrête pas");
        // Dix battements par seconde, à intervalles exacts.
        m.blips.metronome.store(100, Ordering::Relaxed);
        out.resize(96_000, 0.0);
        mixer.render(&mut out);
        let quiet = |i: usize| out[i.saturating_sub(200) * 2..i * 2].iter().all(|s| s.abs() < 1e-3);
        let starts: Vec<usize> = (0..48_000).filter(|i| out[i * 2].abs() >= 1e-3 && quiet(*i)).collect();
        assert_eq!(starts.len(), 10, "{starts:?}");
        assert!(starts.windows(2).all(|w| w[1] - w[0] == 4800), "{starts:?}");
        assert!(m.blips.beat_at.load(Ordering::Relaxed) > 0);
    }

    #[test]
    fn mute_reaches_silence() {
        let (mut mixer, mut p, d, m) = setup();
        p.push_entire_slice(&vec![0.5; 40_000]).unwrap();
        d.playing.store(true, Ordering::Relaxed);
        m.mute.store(true, Ordering::Relaxed);
        let mut out = vec![0.0; 20_000];
        mixer.render(&mut out);
        assert_eq!(*out.last().unwrap(), 0.0);
    }
}
