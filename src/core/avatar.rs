//! États du futur visage animé. Ici, car la voix les produit et les visuels les affichent.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AvatarState {
    #[default]
    Idle,
    Listening,
    Thinking,
    Speaking,
    /// Ressenti sur la musique : de −1 (mélancolique) à 1 (joyeux).
    Feeling(f32),
}
