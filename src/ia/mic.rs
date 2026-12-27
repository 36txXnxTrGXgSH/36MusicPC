//! Microphone en 16 kHz mono et détection de parole.

use crate::{IaError, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crossbeam_channel::{Receiver, bounded};

pub const RATE: u32 = 16_000;

/// Ramène un signal entrelacé à 16 kHz mono par moyenne glissante : suffisant pour la parole.
struct ToSpeech {
    channels: usize,
    step: f64,
    left: f64,
    sum: f64,
    weight: f64,
}

impl ToSpeech {
    fn new(rate: u32, channels: usize) -> Self {
        let step = f64::from(rate) / f64::from(RATE);
        Self { channels: channels.max(1), step, left: step, sum: 0.0, weight: 0.0 }
    }

    fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        for f in input.chunks_exact(self.channels) {
            let v = f64::from(f.iter().sum::<f32>()) / self.channels as f64;
            let mut rest = 1.0;
            while rest >= self.left {
                self.sum += v * self.left;
                self.weight += self.left;
                rest -= self.left;
                out.push((self.sum / self.weight) as f32);
                (self.sum, self.weight, self.left) = (0.0, 0.0, self.step);
            }
            self.sum += v * rest;
            self.weight += rest;
            self.left -= rest;
        }
    }
}

/// Micro ouvert ; le fermer = le laisser tomber.
pub struct Microphone {
    _stream: cpal::Stream,
    pub samples: Receiver<Vec<f32>>,
}

impl Microphone {
    pub fn open(name: Option<&str>) -> Result<Self> {
        let err = |e: cpal::Error| IaError::Microphone(e.to_string());
        let host = cpal::default_host();
        let device = name
            .and_then(|n| host.input_devices().ok()?.find(|d| label(d).as_deref() == Some(n)))
            .or_else(|| host.default_input_device())
            .ok_or_else(|| IaError::Microphone("aucun micro branché".into()))?;
        let config: cpal::StreamConfig = device.default_input_config().map_err(err)?.into();
        let mut conv = ToSpeech::new(config.sample_rate, usize::from(config.channels));
        // Une minute d'avance ; au-delà, le plus récent est perdu plutôt que la mémoire.
        let (tx, samples) = bounded(6000);
        let stream = device
            .build_input_stream::<f32, _, _>(
                config,
                move |data: &[f32], _| {
                    let mut out = Vec::with_capacity(data.len() / 2);
                    conv.push(data, &mut out);
                    let _ = tx.try_send(out);
                },
                |e| tracing::warn!("microphone : {e}"),
                None,
            )
            .map_err(err)?;
        stream.play().map_err(err)?;
        Ok(Self { _stream: stream, samples })
    }
}

fn label(d: &cpal::Device) -> Option<String> {
    d.description().ok().map(|x| x.name().to_string())
}

pub fn microphones() -> Vec<String> {
    cpal::default_host().input_devices().map(|l| l.filter_map(|d| label(&d)).collect()).unwrap_or_default()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speech {
    Silence,
    Talking,
    /// La phrase vient de se terminer.
    Ended,
}

/// Repère la parole au-dessus d'un bruit de fond qui s'ajuste seul.
#[derive(Debug, Clone)]
pub struct Detector {
    floor: f32,
    talking: bool,
    loud: u32,
    quiet: u32,
    rest: Vec<f32>,
    pub level: f32,
}

const FRAME: usize = 320;
/// Silence qui clôt une phrase : 0,9 s.
const HANG: u32 = 45;

impl Default for Detector {
    fn default() -> Self {
        Self { floor: 0.006, talking: false, loud: 0, quiet: 0, rest: Vec::new(), level: 0.0 }
    }
}

impl Detector {
    pub fn push(&mut self, samples: &[f32]) -> Speech {
        self.rest.extend_from_slice(samples);
        let mut ended = false;
        let full = self.rest.len() / FRAME * FRAME;
        for frame in self.rest[..full].as_chunks::<FRAME>().0 {
            let rms = (frame.iter().map(|x| x * x).sum::<f32>() / FRAME as f32).sqrt();
            self.level = rms;
            let voice = rms > (self.floor * 3.0).max(0.008);
            if voice {
                self.loud += 1;
                self.quiet = 0;
                // Un bruit constant finit par rejoindre le fond.
                self.floor += (rms - self.floor) * 0.002;
            } else {
                self.quiet += 1;
                self.floor += (rms - self.floor) * 0.05;
                if self.quiet > 6 {
                    self.loud = 0;
                }
            }
            if !self.talking && self.loud >= 5 {
                self.talking = true;
            }
            if self.talking && self.quiet >= HANG {
                self.talking = false;
                ended = true;
            }
        }
        self.rest.drain(..full);
        match (ended, self.talking) {
            (true, _) => Speech::Ended,
            (_, true) => Speech::Talking,
            _ => Speech::Silence,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: u32, secs: f32, level: f32, channels: usize) -> Vec<f32> {
        (0..(rate as f32 * secs) as usize)
            .flat_map(|i| {
                let v = (i as f32 / rate as f32 * 300.0 * std::f32::consts::TAU).sin() * level;
                std::iter::repeat_n(v, channels)
            })
            .collect()
    }

    #[test]
    fn converts_common_rates() {
        for (rate, ch) in [(48_000, 2), (44_100, 1), (16_000, 1), (96_000, 4), (8_000, 1)] {
            let mut out = Vec::new();
            ToSpeech::new(rate, ch).push(&tone(rate, 1.0, 0.5, ch), &mut out);
            assert!((out.len() as i64 - 16_000).abs() < 4, "{rate} → {}", out.len());
            let rms = (out.iter().map(|x| x * x).sum::<f32>() / out.len() as f32).sqrt();
            assert!((rms - 0.353).abs() < 0.02, "{rate} → {rms}");
        }
    }

    #[test]
    fn detects_the_end_of_a_sentence() {
        let mut d = Detector::default();
        assert_eq!(d.push(&tone(RATE, 1.0, 0.002, 1)), Speech::Silence);
        assert_eq!(d.push(&tone(RATE, 0.8, 0.2, 1)), Speech::Talking);
        assert_eq!(d.push(&tone(RATE, 0.4, 0.002, 1)), Speech::Talking);
        assert_eq!(d.push(&tone(RATE, 0.8, 0.002, 1)), Speech::Ended);
        assert_eq!(d.push(&tone(RATE, 0.2, 0.002, 1)), Speech::Silence);
    }
}
