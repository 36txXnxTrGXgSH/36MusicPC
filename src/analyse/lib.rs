//! Analyse du son, sans rien de Windows ni d'affichage.
//!
//! Deux voies complémentaires : `live` décrit l'instant présent, `map` connaît tout le morceau.

pub mod bands;
pub mod events;
pub mod hits;
pub mod live;
pub mod map;
mod rhythm;
pub mod share;
mod spectrum;
pub mod style;
pub mod tonal;
mod voice;

pub use bands::Bands;
pub use events::Feel;
pub use hits::Pulse;
pub use live::{Extractor, SoundFrame};
pub use map::{Moment, Mood, TrackMap};
pub use rhythm::tempo;
pub use style::Style;

/// Bandes logarithmiques du spectre affiché, de 35 Hz à 16 kHz.
pub const BANDS: usize = 64;
