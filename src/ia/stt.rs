//! Transcription locale par whisper.cpp.

use crate::{IaError, Result};
use std::path::Path;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

pub struct Transcriber {
    context: WhisperContext,
}

fn err(e: whisper_rs::WhisperError) -> IaError {
    IaError::Speech(e.to_string())
}

impl Transcriber {
    pub fn load(model: &Path) -> Result<Self> {
        whisper_rs::install_logging_hooks();
        let context =
            WhisperContext::new_with_params(model, WhisperContextParameters::default()).map_err(err)?;
        Ok(Self { context })
    }

    /// `hint` aide la reconnaissance des noms propres (playlists, artistes).
    pub fn transcribe(&self, samples: &[f32], hint: &str) -> Result<String> {
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_language(Some("fr"));
        params.set_n_threads(std::thread::available_parallelism().map_or(4, |n| n.get() / 2).clamp(2, 8) as i32);
        params.set_no_context(true);
        params.set_single_segment(true);
        params.set_suppress_nst(true);
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        let hint: String = hint.chars().filter(|c| *c != '\0').collect();
        params.set_initial_prompt(&hint);
        // Whisper refuse moins d'une seconde de son.
        let mut audio = samples.to_vec();
        audio.resize(audio.len().max(18_000), 0.0);
        let mut state = self.context.create_state().map_err(err)?;
        state.full(params, &audio).map_err(err)?;
        let text: String =
            state.as_iter().filter_map(|s| s.to_str_lossy().ok().map(|t| t.into_owned())).collect();
        Ok(text.trim().to_string())
    }
}
