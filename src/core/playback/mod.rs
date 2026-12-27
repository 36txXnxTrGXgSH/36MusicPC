//! Pilotage de la lecture, indépendant de l'interface.

pub mod dj;
pub mod player;
pub mod queue;

use crate::audio::SourceInfo;
use crate::audio::stream::Tempo;
use crate::library::Track;
use queue::Repeat;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Tout ce que l'on peut demander au lecteur, d'où que vienne la demande.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum Command {
    Play,
    Pause,
    Toggle,
    Stop,
    Next,
    Previous,
    Seek(f64),
    SeekBy(f64),
    SetVolume(f32),
    ChangeVolume(f32),
    SetMute(bool),
    ToggleMute,
    SetShuffle(bool),
    SetRepeat(Repeat),
    SetTempo(Tempo),
    /// Boucle A/B en secondes.
    SetLoop(Option<(f64, f64)>),
    /// Remplace la file ; `start` est un indice dans `ids`.
    PlayTracks {
        ids: Vec<i64>,
        start: usize,
    },
    /// Remplace la file par ces titres mélangés.
    ShuffleTracks(Vec<i64>),
    PlayNext(Vec<i64>),
    Enqueue(Vec<i64>),
    JumpTo(u64),
    RemoveFromQueue(u64),
    MoveInQueue {
        from: usize,
        to: usize,
    },
    ClearQueue,
    PlayStream(String),
}

/// Photo de l'état du lecteur.
#[derive(Debug, Clone, Default, Serialize)]
pub struct PlayerState {
    pub playing: bool,
    pub track: Option<Arc<Track>>,
    /// Adresse du flux local en cours, s'il y en a un.
    pub stream: Option<String>,
    pub position: f64,
    pub duration: f64,
    pub info: SourceInfo,
    pub volume: f32,
    pub mute: bool,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub tempo: Tempo,
    pub loop_range: Option<(f64, f64)>,
    pub queue_version: u64,
    pub output: String,
}

/// Contrat public du lecteur, commun à l'interface, à la voix et au futur serveur.
pub trait PlaybackController: Send + Sync {
    fn execute(&self, command: Command);
    fn state(&self) -> PlayerState;
}
