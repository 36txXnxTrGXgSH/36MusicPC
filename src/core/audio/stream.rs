//! Chaîne d'un titre : vitesse, hauteur, puis rééchantillonnage vers la sortie.

use super::stretch::Stretch;
use crate::{CoreError, Result};
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{
    Async, Fft, FixedAsync, FixedSync, Resampler, SincInterpolationParameters, SincInterpolationType,
    WindowFunction,
};
use serde::{Deserialize, Serialize};

const CHUNK: usize = 1024;

/// Vitesse et hauteur demandées.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tempo {
    pub speed: f64,
    pub semitones: f64,
    /// Faux : la hauteur suit la vitesse, comme sur une platine.
    pub keep_pitch: bool,
}

impl Default for Tempo {
    fn default() -> Self {
        Self { speed: 1.0, semitones: 0.0, keep_pitch: true }
    }
}

impl Tempo {
    fn pitch_ratio(&self) -> f64 {
        let shift = 2f64.powf(self.semitones / 12.0);
        if self.keep_pitch { shift } else { shift * self.speed }
    }
    fn stretch(&self) -> f64 {
        self.speed / self.pitch_ratio()
    }
    pub fn is_neutral(&self) -> bool {
        (self.speed - 1.0).abs() < 1e-6 && self.semitones.abs() < 1e-6
    }
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

struct Resample {
    inner: Box<dyn Resampler<f32>>,
    ratio: f64,
    input: Vec<f32>,
    scratch: Vec<f32>,
    /// Trames de retard du filtre, à retirer au début.
    drop: usize,
    total_in: u64,
    total_out: u64,
}

impl Resample {
    fn new(in_rate: u32, out_rate: u32, pitch: f64) -> Result<Self> {
        let err = |e: rubato::ResamplerConstructionError| CoreError::Output(e.to_string());
        let ratio = f64::from(out_rate) / (f64::from(in_rate) * pitch);
        let inner: Box<dyn Resampler<f32>> = if (pitch - 1.0).abs() < 1e-9 {
            // Un nombre pair de blocs élémentaires donne un retard entier, donc une phase exacte.
            let unit = (in_rate / gcd(in_rate, out_rate)) as usize;
            let chunk = (CHUNK * 2).div_ceil(unit).next_multiple_of(2) * unit;
            Box::new(
                Fft::<f32>::new_custom(
                    in_rate as usize,
                    out_rate as usize,
                    chunk,
                    1,
                    2,
                    WindowFunction::BlackmanHarris2,
                    FixedSync::Input,
                )
                .map_err(err)?,
            )
        } else {
            let p = SincInterpolationParameters::new(128, WindowFunction::BlackmanHarris2)
                .oversampling_factor(256)
                .interpolation(SincInterpolationType::Linear);
            Box::new(Async::<f32>::new_sinc(ratio, 1.1, &p, CHUNK, 2, FixedAsync::Input).map_err(err)?)
        };
        Ok(Self {
            drop: inner.output_delay(),
            scratch: vec![0.0; inner.output_frames_max() * 2],
            inner,
            ratio,
            input: Vec::new(),
            total_in: 0,
            total_out: 0,
        })
    }

    fn run(&mut self, out: &mut Vec<f32>) -> Result<()> {
        let err = |e: String| CoreError::Output(e);
        let mut used = 0;
        loop {
            let need = self.inner.input_frames_next();
            let left = &self.input[used * 2..];
            if left.len() / 2 < need {
                break;
            }
            let src = InterleavedSlice::new(left, 2, need).map_err(|e| err(e.to_string()))?;
            let cap = self.scratch.len() / 2;
            let mut dst =
                InterleavedSlice::new_mut(&mut self.scratch[..], 2, cap).map_err(|e| err(e.to_string()))?;
            let (read, written) =
                self.inner.process_into_buffer(&src, &mut dst, None).map_err(|e| err(e.to_string()))?;
            used += read;
            let skip = self.drop.min(written);
            self.drop -= skip;
            out.extend_from_slice(&self.scratch[skip * 2..written * 2]);
            self.total_out += (written - skip) as u64;
        }
        self.input.drain(..used * 2);
        Ok(())
    }

    fn push(&mut self, input: &[f32], out: &mut Vec<f32>) -> Result<()> {
        self.total_in += input.len() as u64 / 2;
        self.input.extend_from_slice(input);
        self.run(out)
    }

    /// Complète par du silence puis coupe à la longueur exacte.
    fn finish(&mut self, out: &mut Vec<f32>) -> Result<()> {
        let target = (self.total_in as f64 * self.ratio).round() as u64;
        while self.total_out < target {
            let pad = self.inner.input_frames_next() * 2;
            self.input.resize(self.input.len() + pad, 0.0);
            self.run(out)?;
        }
        let extra = (self.total_out - target) as usize * 2;
        out.truncate(out.len().saturating_sub(extra));
        Ok(())
    }
}

/// Traite les échantillons d'un titre jusqu'à la fréquence de sortie.
pub struct Chain {
    pub in_rate: u32,
    pub out_rate: u32,
    pub tempo: Tempo,
    stretch: Option<Stretch>,
    resample: Option<Resample>,
    mid: Vec<f32>,
}

impl Chain {
    pub fn new(in_rate: u32, out_rate: u32, tempo: Tempo) -> Result<Self> {
        let pitch = tempo.pitch_ratio();
        let needs_resample = in_rate != out_rate || (pitch - 1.0).abs() > 1e-9;
        Ok(Self {
            in_rate,
            out_rate,
            tempo,
            stretch: ((tempo.stretch() - 1.0).abs() > 1e-9).then(|| Stretch::new(in_rate, tempo.stretch())),
            resample: needs_resample.then(|| Resample::new(in_rate, out_rate, pitch)).transpose()?,
            mid: Vec::new(),
        })
    }

    pub fn push(&mut self, input: &[f32], out: &mut Vec<f32>) -> Result<()> {
        let block = match &mut self.stretch {
            Some(s) => {
                self.mid.clear();
                s.push(input, &mut self.mid);
                &self.mid[..]
            }
            None => input,
        };
        match &mut self.resample {
            Some(r) => r.push(block, out),
            None => {
                out.extend_from_slice(block);
                Ok(())
            }
        }
    }

    pub fn finish(&mut self, out: &mut Vec<f32>) -> Result<()> {
        if let Some(s) = &mut self.stretch {
            self.mid.clear();
            s.finish(&mut self.mid);
            match &mut self.resample {
                Some(r) => r.push(&self.mid, out)?,
                None => out.extend_from_slice(&self.mid),
            }
        }
        match &mut self.resample {
            Some(r) => r.finish(out),
            None => Ok(()),
        }
    }

    /// Trames encore retenues dans la chaîne, exprimées à la sortie.
    pub fn pending_out(&self) -> u64 {
        self.resample
            .as_ref()
            .map_or(0, |r| ((r.total_in as f64 * r.ratio).round() as u64).saturating_sub(r.total_out))
    }

    /// Vrai si la chaîne peut continuer telle quelle avec un titre à cette fréquence.
    pub fn accepts(&self, in_rate: u32) -> bool {
        self.in_rate == in_rate && self.stretch.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(in_rate: u32, out_rate: u32, tempo: Tempo, freq: f32) -> Vec<f32> {
        let src: Vec<f32> = (0..in_rate)
            .flat_map(|i| {
                let v = (i as f32 / in_rate as f32 * freq * std::f32::consts::TAU).sin() * 0.5;
                [v, v]
            })
            .collect();
        let mut c = Chain::new(in_rate, out_rate, tempo).unwrap();
        let mut out = Vec::new();
        for b in src.chunks(3000) {
            c.push(b, &mut out).unwrap();
        }
        c.finish(&mut out).unwrap();
        out
    }

    #[test]
    fn neutral_chain_is_bit_exact() {
        let out = run(48_000, 48_000, Tempo::default(), 440.0);
        assert_eq!(out.len(), 96_000);
        let expected = (100f32 / 48_000.0 * 440.0 * std::f32::consts::TAU).sin() * 0.5;
        assert_eq!(out[200], expected);
    }

    #[test]
    fn resampling_keeps_length_and_phase() {
        for (i, o) in [(44_100, 48_000), (96_000, 48_000), (48_000, 44_100), (352_800, 48_000)] {
            let out = run(i, o, Tempo::default(), 440.0);
            assert_eq!(out.len(), o as usize * 2, "{i}→{o}");
            for n in [5000usize, 20_000, 30_000] {
                let e = (n as f64 / f64::from(o) * 440.0 * std::f64::consts::TAU).sin() * 0.5;
                assert!((f64::from(out[n * 2]) - e).abs() < 2e-3, "{i}→{o} à {n}");
            }
        }
    }

    #[test]
    fn pitch_shift_moves_frequency_only() {
        let out = run(44_100, 48_000, Tempo { semitones: 12.0, ..Default::default() }, 440.0);
        assert!((out.len() as f64 / 96_000.0 - 1.0).abs() < 0.08);
        let left: Vec<f32> = out.iter().step_by(2).copied().skip(10_000).take(24_000).collect();
        let n = left.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        assert!((435..=445).contains(&n), "{n}");
    }
}
