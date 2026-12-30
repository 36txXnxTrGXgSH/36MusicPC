//! Audio : décodage, traitement, mélange et sortie.

pub mod analysis;
pub mod blips;
pub mod decode;
pub mod dsd;
pub mod dsp;
pub mod engine;
pub mod export;
pub mod flux;
pub mod listen;
pub mod mf;
pub mod midi;
pub mod mixer;
pub mod output;
pub mod scratch;
pub mod stream;
pub mod stretch;
pub mod tap;
pub mod wasapi_exclusive;

use crate::Result;
use serde::{Deserialize, Serialize};

/// Ce que l'on sait d'un flux ouvert.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SourceInfo {
    pub codec: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub bits: Option<u32>,
    pub duration: Option<f64>,
    pub lossless: bool,
    /// Vrai si les échantillons transportent du DSD (DoP) : aucun traitement n'est alors permis.
    pub dop: bool,
}

impl SourceInfo {
    /// Résumé affiché sous le titre : « FLAC · 24 bits · 96 kHz ».
    pub fn quality(&self) -> String {
        let mut parts = vec![self.codec.clone()];
        if let Some(b) = self.bits.filter(|_| self.lossless) {
            parts.push(format!("{b} bits"));
        }
        parts.push(format_rate(self.sample_rate));
        parts.join(" · ")
    }
}

/// « 44,1 kHz », « 96 kHz », « 2,82 MHz ».
pub fn format_rate(rate: u32) -> String {
    let (value, unit) =
        if rate >= 1_000_000 { (f64::from(rate) / 1e6, "MHz") } else { (f64::from(rate) / 1e3, "kHz") };
    let text = format!("{value:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    format!("{} {unit}", text.replace('.', ","))
}

/// Un flux décodé, toujours en stéréo f32 entrelacée à la fréquence `info().sample_rate`.
pub trait Source: Send {
    fn info(&self) -> &SourceInfo;
    /// Ajoute des échantillons à `out`. Renvoie `false` quand il n'y a plus rien à lire.
    fn read(&mut self, out: &mut Vec<f32>) -> Result<bool>;
    /// Se place à l'échantillon près, en secondes depuis le début.
    fn seek(&mut self, secs: f64) -> Result<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_is_readable() {
        let info = SourceInfo {
            codec: "FLAC".into(),
            sample_rate: 44_100,
            channels: 2,
            bits: Some(16),
            lossless: true,
            ..Default::default()
        };
        assert_eq!(info.quality(), "FLAC · 16 bits · 44,1 kHz");
        assert_eq!(format_rate(192_000), "192 kHz");
        assert_eq!(format_rate(2_822_400), "2,82 MHz");
    }
}
