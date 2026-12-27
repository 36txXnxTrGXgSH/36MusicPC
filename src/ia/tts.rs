//! Voix de synthèse de Windows, entièrement hors ligne.

use crate::{IaError, Result};
use windows::Media::SpeechSynthesis::SpeechSynthesizer;
use windows::Storage::Streams::DataReader;
use windows::Win32::Media::Audio::{PlaySoundW, SND_MEMORY, SND_NODEFAULT, SND_SYNC};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
use windows::core::{HSTRING, PCWSTR};

fn err(e: windows::core::Error) -> IaError {
    IaError::Voice(e.message())
}

/// Produit un fichier WAV en mémoire.
pub fn synthesize(text: &str) -> Result<Vec<u8>> {
    // SAFETY: initialiser WinRT plusieurs fois sur un même fil est permis ; l'échec est sans effet.
    let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
    let synth = SpeechSynthesizer::new().map_err(err)?;
    let french = SpeechSynthesizer::AllVoices()
        .map_err(err)?
        .into_iter()
        .find(|v| v.Language().is_ok_and(|l| l.to_string_lossy().starts_with("fr")));
    if let Some(v) = french {
        synth.SetVoice(&v).map_err(err)?;
    }
    let stream =
        synth.SynthesizeTextToStreamAsync(&HSTRING::from(text)).and_then(|op| op.join()).map_err(err)?;
    let size = stream.Size().map_err(err)? as u32;
    let reader = DataReader::CreateDataReader(&stream).map_err(err)?;
    reader.LoadAsync(size).and_then(|op| op.join()).map_err(err)?;
    let mut wav = vec![0; size as usize];
    reader.ReadBytes(&mut wav).map_err(err)?;
    Ok(wav)
}

/// Dit le texte et attend la fin.
pub fn speak(text: &str) -> Result<()> {
    let wav = synthesize(text)?;
    // SAFETY: avec SND_MEMORY, le pointeur désigne le WAV ; SND_SYNC garantit qu'il vit jusqu'à la fin.
    let ok = unsafe { PlaySoundW(PCWSTR(wav.as_ptr().cast()), None, SND_MEMORY | SND_SYNC | SND_NODEFAULT) };
    if ok.as_bool() { Ok(()) } else { Err(IaError::Voice("lecture impossible".into())) }
}

#[cfg(test)]
mod tests {
    /// Produit le son sans le jouer.
    #[test]
    fn windows_voice_makes_a_wav() {
        let wav = super::synthesize("Titre suivant.").unwrap();
        assert!(wav.len() > 8000 && wav.starts_with(b"RIFF"));
    }
}
