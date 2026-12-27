//! Contrats du futur serveur. Volontairement sans implémentation : voir `specs/server.md`.

use crate::Result;
use crate::playback::PlaybackController;
use std::io::Read;
use std::ops::Range;
use std::sync::Arc;

/// Pilotage à distance : relaie des `Command` vers le lecteur et diffuse `PlayerState`.
pub trait RemoteControlBackend: Send {
    fn start(&mut self, controller: Arc<dyn PlaybackController>) -> Result<()>;
    fn stop(&mut self) -> Result<()>;
}

/// Envoi d'un titre vers un autre appareil, en entier ou par plage d'octets.
pub trait StreamingBackend: Send {
    fn content_type(&self, track_id: i64) -> Result<String>;
    fn open(&self, track_id: i64, range: Option<Range<u64>>) -> Result<Box<dyn Read + Send>>;
}
