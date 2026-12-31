//! Interface de 36MusicPC : mode classique et mode tactile.

mod actions;
mod app;
pub mod assoc;
mod capture;
mod cast;
mod classic;
mod covers;
mod dialogs;
mod dj;
mod extract;
pub mod fonts;
mod gestures;
mod help;
mod jeu;
mod loading;
mod looks;
pub mod measure;
mod media;
mod mini;
mod model;
mod platine;
mod pulse;
mod rank;
mod settings;
pub mod theme;
mod touch;
mod usage;
mod vue;
mod widgets;
mod words;

pub use app::{Options, run};
pub use vue::guard::RESUME;

#[derive(Debug, thiserror::Error)]
pub enum UiError {
    #[error(transparent)]
    Core(#[from] m36_core::CoreError),
    #[error("fichier : {0}")]
    Io(#[from] std::io::Error),
    #[error("thème : {0}")]
    Theme(String),
    #[error("affichage : {0}")]
    Window(String),
}

pub type Result<T> = std::result::Result<T, UiError>;

/// Message affiché quand la fenêtre principale ne peut pas s'ouvrir.
pub fn show_error(text: &str) {
    rfd::MessageDialog::new()
        .set_title("36MusicPC")
        .set_level(rfd::MessageLevel::Error)
        .set_description(text)
        .show();
}
