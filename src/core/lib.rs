//! Cœur de 36MusicPC : audio, lecture, bibliothèque. Aucune dépendance à l'interface.

pub mod audio;
pub mod avatar;
pub mod cast;
pub mod config;
pub mod error;
pub mod inbox;
pub mod library;
pub mod paths;
pub mod playback;
pub mod remote_traits;
pub mod video;

pub use error::{CoreError, Result};
