//! Spectre d'une fenêtre, sans allocation après la création.

use realfft::num_complex::Complex;
use realfft::{RealFftPlanner, RealToComplex};
use std::sync::Arc;

pub struct Spectrum {
    fft: Arc<dyn RealToComplex<f32>>,
    window: Vec<f32>,
    input: Vec<f32>,
    output: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
    /// Énergie par case ; la somme vaut la moyenne des carrés du signal.
    pub power: Vec<f32>,
}

impl Spectrum {
    pub fn new(size: usize) -> Self {
        let fft = RealFftPlanner::new().plan_fft_forward(size);
        Self {
            window: (0..size)
                .map(|i| (i as f32 / size as f32 * std::f32::consts::PI).sin().powi(2))
                .collect(),
            input: fft.make_input_vec(),
            output: fft.make_output_vec(),
            scratch: fft.make_scratch_vec(),
            power: vec![0.0; size / 2 + 1],
            fft,
        }
    }

    pub fn size(&self) -> usize {
        self.window.len()
    }

    /// `frames` : les `size()` dernières trames stéréo.
    pub fn compute(&mut self, frames: &[[f32; 2]]) {
        for ((x, f), w) in self.input.iter_mut().zip(frames).zip(&self.window) {
            *x = (f[0] + f[1]) * 0.5 * w;
        }
        self.run();
    }

    pub fn compute_mono(&mut self, x: &[f32]) {
        for ((x, f), w) in self.input.iter_mut().zip(x).zip(&self.window) {
            *x = f * w;
        }
        self.run();
    }

    fn run(&mut self) {
        // Les tailles viennent du plan lui-même : seul un signal non fini peut poser problème.
        if self.fft.process_with_scratch(&mut self.input, &mut self.output, &mut self.scratch).is_err() {
            self.power.fill(0.0);
            return;
        }
        let n = self.window.len() as f32;
        let k = 16.0 / (3.0 * n * n);
        for (p, c) in self.power.iter_mut().zip(&self.output) {
            let v = c.norm_sqr() * k;
            *p = if v.is_finite() { v } else { 0.0 };
        }
    }
}

/// Amplitude d'un son pur à partir de l'énergie de sa case.
pub fn amplitude(power: f32) -> f32 {
    (power * 3.0).sqrt()
}
