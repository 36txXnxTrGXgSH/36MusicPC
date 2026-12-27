//! Erreurs typées du cœur.

use std::path::PathBuf;

pub type Result<T> = std::result::Result<T, CoreError>;

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("accès au fichier impossible : {0}")]
    Io(#[from] std::io::Error),
    #[error("format non reconnu : {0}")]
    UnsupportedFormat(String),
    #[error("décodage impossible : {0}")]
    Decode(String),
    #[error("sortie audio : {0}")]
    Output(String),
    #[error("base de données : {0}")]
    Database(#[from] rusqlite::Error),
    #[error("tags : {0}")]
    Tags(String),
    #[error("données illisibles : {0}")]
    Json(#[from] serde_json::Error),
    #[error("configuration : {0}")]
    Config(String),
    #[error("fichier introuvable : {0}")]
    NotFound(PathBuf),
    #[error("{0}")]
    Invalid(String),
}
