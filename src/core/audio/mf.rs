//! Media Foundation : WMA et codecs fournis par Windows.
//! Contient du code `unsafe`, limité aux appels COM.

use super::decode::push_stereo;
use super::{Source, SourceInfo};
use crate::{CoreError, Result};
use std::io::Read;
use std::path::Path;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::CoIncrementMTAUsage;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::core::{GUID, HSTRING};

const AUDIO: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;

pub struct MfSource {
    reader: IMFSourceReader,
    info: SourceInfo,
    /// Trames à retirer après un déplacement ; calculé au premier bloc reçu.
    seek_target: Option<f64>,
}

// SAFETY : le lecteur est créé dans l'appartement multithread, où ses méthodes peuvent être
// appelées depuis n'importe quel fil ; `&mut self` interdit les appels simultanés.
unsafe impl Send for MfSource {}

pub(super) fn err(e: windows::core::Error) -> CoreError {
    CoreError::Decode(e.message())
}

pub(crate) fn startup() -> Result<()> {
    static START: std::sync::OnceLock<std::result::Result<(), String>> = std::sync::OnceLock::new();
    START
        .get_or_init(|| {
            // SAFETY : initialisations du processus, sans précondition.
            unsafe {
                CoIncrementMTAUsage().map_err(|e| e.message())?;
                MFStartup(MF_VERSION, MFSTARTUP_LITE).map_err(|e| e.message())
            }
        })
        .clone()
        .map_err(CoreError::Decode)
}

/// Une liste de diffusion nommée comme un morceau : Windows pourrait suivre ses adresses.
fn is_text(path: &Path) -> bool {
    let mut b = Vec::new();
    let read = std::fs::File::open(path).and_then(|f| f.take(256).read_to_end(&mut b));
    read.is_ok() && !b.iter().any(|c| *c < 9 || (14..32).contains(c))
}

impl MfSource {
    pub fn open(path: &Path) -> Result<Self> {
        if is_text(path) {
            return Err(CoreError::UnsupportedFormat("texte".into()));
        }
        startup()?;
        let url = HSTRING::from(path.as_os_str());
        // SAFETY : tous les pointeurs passés sont valides pendant l'appel.
        unsafe {
            let reader = MFCreateSourceReaderFromURL(&url, None).map_err(err)?;
            let native = reader.GetNativeMediaType(AUDIO, 0).map_err(err)?;
            let subtype = native.GetGUID(&MF_MT_SUBTYPE).map_err(err)?;
            let bits = native.GetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE).ok().filter(|b| *b > 0);

            let wanted = MFCreateMediaType().map_err(err)?;
            wanted.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio).map_err(err)?;
            wanted.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float).map_err(err)?;
            reader.SetCurrentMediaType(AUDIO, None, &wanted).map_err(err)?;
            let got = reader.GetCurrentMediaType(AUDIO).map_err(err)?;
            let sample_rate = got.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND).map_err(err)?;
            let channels = got.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS).map_err(err)?;
            let duration = reader
                .GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION)
                .ok()
                .and_then(|v| u64::try_from(&v).ok())
                .map(|t| t as f64 / 1e7);

            let lossless = subtype == MFAudioFormat_WMAudio_Lossless;
            let codec = if lossless {
                "WMA sans perte"
            } else if [MFAudioFormat_WMAudioV8, MFAudioFormat_WMAudioV9].contains(&subtype) {
                "WMA"
            } else if subtype == MFAudioFormat_AAC {
                "AAC"
            } else {
                "Audio Windows"
            };
            Ok(Self {
                reader,
                info: SourceInfo {
                    codec: codec.into(),
                    sample_rate,
                    channels: channels as u16,
                    bits,
                    duration,
                    lossless,
                    dop: false,
                },
                seek_target: None,
            })
        }
    }
}

impl Source for MfSource {
    fn info(&self) -> &SourceInfo {
        &self.info
    }

    fn read(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        loop {
            let (mut flags, mut time, mut sample) = (0u32, 0i64, None);
            // SAFETY : les pointeurs désignent des variables locales vivantes.
            unsafe {
                self.reader
                    .ReadSample(AUDIO, 0, None, Some(&mut flags), Some(&mut time), Some(&mut sample))
                    .map_err(err)?;
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                return Ok(false);
            }
            let Some(sample) = sample else { continue };
            let channels = usize::from(self.info.channels.max(1));
            // SAFETY : la zone verrouillée reste valide jusqu'à `Unlock`, et contient des f32
            // alignés (format négocié à l'ouverture).
            let floats: Vec<f32> = unsafe {
                let buffer = sample.ConvertToContiguousBuffer().map_err(err)?;
                let (mut ptr, mut len) = (std::ptr::null_mut(), 0u32);
                buffer.Lock(&mut ptr, None, Some(&mut len)).map_err(err)?;
                let bytes = std::slice::from_raw_parts(ptr, len as usize);
                let v = bytes.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
                buffer.Unlock().map_err(err)?;
                v
            };
            let mut start = 0;
            if let Some(target) = self.seek_target {
                let late = target - time as f64 / 1e7;
                start = (late.max(0.0) * f64::from(self.info.sample_rate)) as usize * channels;
                if start >= floats.len() {
                    continue;
                }
                self.seek_target = None;
            }
            push_stereo(&floats[start..], channels, out);
            return Ok(true);
        }
    }

    fn seek(&mut self, secs: f64) -> Result<()> {
        let position = PROPVARIANT::from((secs.max(0.0) * 1e7) as i64);
        // SAFETY : `position` vit pendant l'appel ; un GUID nul désigne des unités de 100 ns.
        unsafe { self.reader.SetCurrentPosition(&GUID::zeroed(), &position).map_err(err)? };
        self.seek_target = Some(secs);
        Ok(())
    }
}
