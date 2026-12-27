//! MIDI basique : un petit synthétiseur intégré, sans banque de sons à installer.

use super::{Source, SourceInfo};
use crate::{CoreError, Result};
use midly::{MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};
use std::path::Path;

const RATE: u32 = 44_100;
const CHUNK: usize = 1024;
const MAX_VOICES: usize = 64;
/// Durée acceptée, en secondes.
const LONGEST: f64 = 4.0 * 3600.0;

#[derive(Debug, Clone, Copy)]
enum Event {
    On { ch: u8, key: u8, vel: u8 },
    Off { ch: u8, key: u8 },
    Program { ch: u8, program: u8 },
    Volume { ch: u8, value: u8 },
    Pan { ch: u8, value: u8 },
}

struct Voice {
    ch: u8,
    key: u8,
    phase: f32,
    step: f32,
    amp: f32,
    env: f32,
    decay: f32,
    release: Option<f32>,
    family: u8,
    noise: u32,
    age: u32,
}

pub struct MidiSource {
    info: SourceInfo,
    events: Vec<(u64, Event)>,
    next: usize,
    frame: u64,
    end: u64,
    voices: Vec<Voice>,
    program: [u8; 16],
    volume: [f32; 16],
    pan: [f32; 16],
}

impl MidiSource {
    pub fn open(path: &Path) -> Result<Self> {
        let bytes = std::fs::read(path)?;
        Self::parse(&bytes)
    }

    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let smf = Smf::parse(bytes).map_err(|e| CoreError::Decode(e.to_string()))?;
        let mut raw: Vec<(u64, TrackEventKind)> = Vec::new();
        for track in &smf.tracks {
            let mut tick = 0u64;
            for e in track {
                tick += u64::from(e.delta.as_int());
                raw.push((tick, e.kind));
            }
        }
        raw.sort_by_key(|(t, _)| *t);

        let mut secs_per_tick = match smf.header.timing {
            Timing::Metrical(tpb) => 0.5 / f64::from(tpb.as_int().max(1)),
            Timing::Timecode(fps, sub) => 1.0 / (f64::from(fps.as_f32()) * f64::from(sub.max(1))),
        };
        let metrical = match smf.header.timing {
            Timing::Metrical(tpb) => Some(f64::from(tpb.as_int().max(1))),
            Timing::Timecode(..) => None,
        };
        let (mut time, mut last, mut events) = (0f64, 0u64, Vec::new());
        for (tick, kind) in raw {
            time += (tick - last) as f64 * secs_per_tick;
            last = tick;
            // Un seul nombre faux peut annoncer des années de silence.
            if time > LONGEST {
                break;
            }
            let at = (time * f64::from(RATE)) as u64;
            match kind {
                TrackEventKind::Meta(MetaMessage::Tempo(us)) => {
                    if let Some(tpb) = metrical {
                        secs_per_tick = f64::from(us.as_int()) / 1e6 / tpb;
                    }
                }
                TrackEventKind::Midi { channel, message } => {
                    let ch = channel.as_int();
                    let e = match message {
                        MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => {
                            Event::On { ch, key: key.as_int(), vel: vel.as_int() }
                        }
                        MidiMessage::NoteOn { key, .. } | MidiMessage::NoteOff { key, .. } => {
                            Event::Off { ch, key: key.as_int() }
                        }
                        MidiMessage::ProgramChange { program } => {
                            Event::Program { ch, program: program.as_int() }
                        }
                        MidiMessage::Controller { controller, value } => match controller.as_int() {
                            7 => Event::Volume { ch, value: value.as_int() },
                            10 => Event::Pan { ch, value: value.as_int() },
                            _ => continue,
                        },
                        _ => continue,
                    };
                    events.push((at, e));
                }
                _ => {}
            }
        }
        let end = events.last().map_or(0, |(t, _)| *t) + u64::from(RATE) * 3 / 2;
        Ok(Self {
            info: SourceInfo {
                codec: "MIDI".into(),
                sample_rate: RATE,
                channels: 2,
                duration: Some(end as f64 / f64::from(RATE)),
                ..Default::default()
            },
            events,
            next: 0,
            frame: 0,
            end,
            voices: Vec::new(),
            program: [0; 16],
            volume: [0.8; 16],
            pan: [0.5; 16],
        })
    }

    fn apply(&mut self, event: Event, sounding: bool) {
        match event {
            Event::Program { ch, program } => self.program[usize::from(ch)] = program,
            Event::Volume { ch, value } => self.volume[usize::from(ch)] = f32::from(value) / 127.0,
            Event::Pan { ch, value } => self.pan[usize::from(ch)] = f32::from(value) / 127.0,
            Event::Off { ch, key } => {
                for v in self.voices.iter_mut().filter(|v| v.ch == ch && v.key == key) {
                    if ch != 9 && v.release.is_none() {
                        v.release = Some(0.9994);
                    }
                }
            }
            Event::On { ch, key, vel } if sounding => {
                if self.voices.len() >= MAX_VOICES {
                    self.voices.remove(0);
                }
                let freq = if ch == 9 {
                    if key < 41 { 60.0 } else { 180.0 }
                } else {
                    440.0 * 2f32.powf((f32::from(key) - 69.0) / 12.0)
                };
                let family = if ch == 9 { 255 } else { self.program[usize::from(ch)] / 8 };
                // Cordes, cuivres, orgues et nappes tiennent ; pianos et guitares s'éteignent.
                let decay = match family {
                    255 if key < 41 => 0.9997,
                    255 => 0.9990,
                    0 | 1 | 3 | 4 | 13 | 14 => 0.99997,
                    _ => 1.0,
                };
                self.voices.push(Voice {
                    ch,
                    key,
                    phase: 0.0,
                    step: freq / RATE as f32,
                    amp: (f32::from(vel) / 127.0).powi(2) * 0.22,
                    env: 1.0,
                    decay,
                    release: None,
                    family,
                    noise: 0x9E37_79B9 ^ (u32::from(key) << 8) | 1,
                    age: 0,
                });
            }
            Event::On { .. } => {}
        }
    }
}

impl Voice {
    fn sample(&mut self) -> f32 {
        self.phase = (self.phase + self.step).fract();
        self.age += 1;
        self.env *= self.release.unwrap_or(self.decay);
        let attack = (self.age as f32 / 180.0).min(1.0);
        let p = self.phase;
        let sine = |k: f32| (p * k * std::f32::consts::TAU).sin();
        let wave = match self.family {
            255 => {
                self.noise ^= self.noise << 13;
                self.noise ^= self.noise >> 17;
                self.noise ^= self.noise << 5;
                let n = self.noise as f32 / u32::MAX as f32 * 2.0 - 1.0;
                if self.key < 41 { sine(1.0) * 1.8 } else { n * 0.6 + sine(1.0) * 0.4 }
            }
            0 | 1 => sine(1.0) + 0.45 * sine(2.0) * self.env + 0.2 * sine(3.0) * self.env,
            2 => 0.7 * sine(1.0) + 0.5 * sine(2.0) + 0.35 * sine(4.0),
            4 => sine(1.0) + 0.5 * sine(2.0),
            5 | 6 | 11 => 0.7 * sine(1.0) + 0.35 * sine(2.0) + 0.23 * sine(3.0) + 0.17 * sine(4.0),
            7 | 8 => 0.6 * sine(1.0) + 0.45 * sine(2.0) + 0.4 * sine(3.0) + 0.2 * sine(5.0),
            9 => sine(1.0) + 0.1 * sine(2.0),
            10 => 0.8 * sine(1.0) + 0.27 * sine(3.0) + 0.16 * sine(5.0),
            _ => 0.8 * sine(1.0) + 0.4 * sine(2.0) + 0.27 * sine(3.0),
        };
        wave * self.amp * self.env * attack
    }
}

impl Source for MidiSource {
    fn info(&self) -> &SourceInfo {
        &self.info
    }

    fn read(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        if self.frame >= self.end {
            return Ok(false);
        }
        for _ in 0..CHUNK.min((self.end - self.frame) as usize) {
            while let Some(&(at, e)) = self.events.get(self.next).filter(|(t, _)| *t <= self.frame) {
                let _ = at;
                self.apply(e, true);
                self.next += 1;
            }
            let (mut l, mut r) = (0f32, 0f32);
            for v in &mut self.voices {
                let ch = usize::from(v.ch);
                let s = v.sample() * self.volume[ch];
                l += s * (1.0 - self.pan[ch]).sqrt();
                r += s * self.pan[ch].sqrt();
            }
            self.voices.retain(|v| v.env > 0.001);
            out.extend([l, r]);
            self.frame += 1;
        }
        Ok(true)
    }

    fn seek(&mut self, secs: f64) -> Result<()> {
        self.voices.clear();
        self.frame = ((secs.max(0.0) * f64::from(RATE)) as u64).min(self.end);
        self.next = 0;
        while let Some(&(_, e)) = self.events.get(self.next).filter(|(t, _)| *t < self.frame) {
            self.apply(e, false);
            self.next += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_false_delay_does_not_last_for_years() {
        let mut b = b"MThd\0\0\0\x06\0\0\0\x01\0\x01MTrk\0\0\0\x0F".to_vec();
        b.extend([0x00, 0x90, 69, 100, 0xFF, 0xFF, 0xFF, 0x7F, 0x80, 69, 0, 0x00, 0xFF, 0x2F, 0x00]);
        let s = MidiSource::parse(&b).unwrap();
        assert!(s.info().duration.unwrap() < LONGEST + 2.0);
    }

    #[test]
    fn a_single_note_sounds_at_its_pitch() {
        // Une noire de la 440 au tempo par défaut.
        let mut b = b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk\0\0\0\x0C".to_vec();
        b.extend([0x00, 0x90, 69, 100, 0x60, 0x80, 69, 0, 0x00, 0xFF, 0x2F, 0x00]);
        let mut s = MidiSource::parse(&b).unwrap();
        assert!((s.info().duration.unwrap() - 2.0).abs() < 0.01);
        let mut out = Vec::new();
        while s.read(&mut out).unwrap() {}
        let left: Vec<f32> = out.iter().step_by(2).copied().skip(2000).take(11_025).collect();
        let crossings = left.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        assert!((105..=115).contains(&crossings), "{crossings}");
        s.seek(1.9).unwrap();
        out.clear();
        while s.read(&mut out).unwrap() {}
        assert!(out.iter().all(|v| *v == 0.0));
    }
}
