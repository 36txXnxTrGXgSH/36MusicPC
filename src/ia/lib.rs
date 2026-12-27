//! Voix et IA locales. Rien ne quitte l'ordinateur, aucun modèle n'est téléchargé.

pub mod assistant;
pub mod brain;
pub mod local;
pub mod mic;
pub mod rules;
pub mod stt;
pub mod tools;
pub mod tts;

use m36_core::CoreError;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum IaError {
    #[error("modèle absent : {0}")]
    MissingModel(String),
    #[error("microphone : {0}")]
    Microphone(String),
    #[error("reconnaissance vocale : {0}")]
    Speech(String),
    #[error("{0}")]
    Language(String),
    #[error("voix de synthèse : {0}")]
    Voice(String),
    #[error(transparent)]
    Core(#[from] CoreError),
}

pub type Result<T> = std::result::Result<T, IaError>;

/// Rendu du visage. La première version est le mode « IA réactive » des visualiseurs ;
/// un avatar 3D pourra implémenter ce même contrat.
pub trait AvatarRenderer: Send {
    fn set_state(&mut self, state: m36_core::avatar::AvatarState);
}

/// Modèles trouvés dans le dossier `modeles`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Models {
    pub whisper: Option<PathBuf>,
}

impl Models {
    pub fn find(dir: &Path) -> Self {
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
            .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect())
            .unwrap_or_default();
        files.sort();
        let name = |p: &PathBuf| p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        let pick = |test: &dyn Fn(&str) -> bool| files.iter().find(|p| test(&name(p))).cloned();
        Self { whisper: pick(&|n| n.starts_with("ggml") && n.ends_with(".bin")) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_found_by_name() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Models::find(dir.path()), Models::default());
        for f in ["ggml-small.bin", "autre.gguf"] {
            std::fs::write(dir.path().join(f), b"x").unwrap();
        }
        let m = Models::find(dir.path());
        assert!(m.whisper.is_some_and(|p| p.ends_with("ggml-small.bin")));
    }
}
