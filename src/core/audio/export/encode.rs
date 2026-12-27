//! Encodeurs de Windows : MP3, AAC et WMA, quand un fondu interdit la simple copie.
//! Contient du code `unsafe`, limité aux appels COM.

use super::{Span, frames, mp4, pcm};
use crate::audio::decode::{self, OpenOptions};
use crate::audio::mf::{err, startup};
use crate::{CoreError, Result};
use std::path::Path;
use windows::Win32::Media::MediaFoundation::*;
use windows::core::{GUID, HSTRING, Interface};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Codec {
    Mp3,
    Aac,
    Wma,
}

/// Description d'un son PCM 16 bits.
pub fn pcm_type(rate: u32, channels: u32) -> windows::core::Result<IMFMediaType> {
    // SAFETY : création et réglage d'un objet COM local.
    unsafe {
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        t.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
        t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, rate)?;
        t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, channels)?;
        t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
        t.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, channels * 2)?;
        t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, rate * channels * 2)?;
        t.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1)?;
        Ok(t)
    }
}

/// Description AAC ; Windows l'écrit de 96 à 192 kb/s, à 44,1 ou 48 kHz.
pub fn aac_type(rate: u32, channels: u32, bitrate: u32) -> windows::core::Result<IMFMediaType> {
    let bytes = [12_000, 16_000, 20_000, 24_000].into_iter().find(|b| b * 8 >= bitrate).unwrap_or(24_000);
    // SAFETY : création et réglage d'un objet COM local.
    unsafe {
        let t = pcm_type(rate, channels)?;
        t.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_AAC)?;
        t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, bytes)?;
        t.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 1)?;
        t.SetUINT32(&MF_MT_AAC_PAYLOAD_TYPE, 0)?;
        Ok(t)
    }
}

/// Réglage proposé par l'encodeur le plus proche du débit voulu, par excès.
fn nearest(subtype: &GUID, rate: u32, channels: u32, bitrate: u32) -> Result<IMFMediaType> {
    let none = || CoreError::UnsupportedFormat("réglage refusé par l'encodeur de Windows".into());
    // SAFETY : parcours d'une collection COM ; les objets sont comptés par `windows`.
    unsafe {
        let list = MFTranscodeGetAudioOutputAvailableTypes(subtype, MFT_ENUM_FLAG_ALL.0 as u32, None)
            .map_err(|_| none())?;
        let mut best: Option<(u32, IMFMediaType)> = None;
        for i in 0..list.GetElementCount().map_err(err)? {
            let t: IMFMediaType = list.GetElement(i).map_err(err)?.cast().map_err(err)?;
            let get = |k: &GUID| t.GetUINT32(k).unwrap_or(0);
            if get(&MF_MT_AUDIO_SAMPLES_PER_SECOND) != rate || get(&MF_MT_AUDIO_NUM_CHANNELS) != channels {
                continue;
            }
            let bits = get(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND) * 8;
            // Un débit insuffisant coûte plus cher qu'un débit trop fort.
            let gap = if bits >= bitrate { bits - bitrate } else { (bitrate - bits) * 4 };
            if best.as_ref().is_none_or(|b| gap < b.0) {
                best = Some((gap, t));
            }
        }
        best.map(|b| b.1).ok_or_else(none)
    }
}

/// Bloc d'octets daté, prêt pour l'écrivain de Windows. Temps en centaines de nanosecondes.
pub fn sample(bytes: &[u8], time: i64, length: i64) -> windows::core::Result<IMFSample> {
    // SAFETY : la zone verrouillée fait au moins `bytes.len()` octets et n'est utilisée que là.
    unsafe {
        let buffer = MFCreateMemoryBuffer(bytes.len() as u32)?;
        let mut ptr = std::ptr::null_mut();
        buffer.Lock(&mut ptr, None, None)?;
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
        buffer.Unlock()?;
        buffer.SetCurrentLength(bytes.len() as u32)?;
        let s = MFCreateSample()?;
        s.AddBuffer(&buffer)?;
        s.SetSampleTime(time)?;
        s.SetSampleDuration(length)?;
        Ok(s)
    }
}

/// Écrit des échantillons 16 bits entrelacés avec un encodeur de Windows.
fn write(out: &Path, codec: Codec, rate: u32, channels: u32, bitrate: u32, pcm: &[i16]) -> Result<()> {
    startup()?;
    let (container, kind) = match codec {
        Codec::Mp3 => (MFTranscodeContainerType_MP3, nearest(&MFAudioFormat_MP3, rate, channels, bitrate)?),
        Codec::Wma => {
            (MFTranscodeContainerType_ASF, nearest(&MFAudioFormat_WMAudioV9, rate, channels, bitrate)?)
        }
        Codec::Aac => {
            if ![44_100, 48_000].contains(&rate) || channels > 2 {
                return Err(CoreError::UnsupportedFormat("AAC à cette fréquence".into()));
            }
            (MFTranscodeContainerType_MPEG4, aac_type(rate, channels, bitrate).map_err(err)?)
        }
    };
    let run = || -> windows::core::Result<()> {
        // SAFETY : objets COM locaux ; les pointeurs passés vivent pendant les appels.
        unsafe {
            let mut settings = None;
            MFCreateAttributes(&mut settings, 1)?;
            if let Some(s) = &settings {
                s.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &container)?;
            }
            let writer = MFCreateSinkWriterFromURL(&HSTRING::from(out.as_os_str()), None, settings.as_ref())?;
            let stream = writer.AddStream(&kind)?;
            writer.SetInputMediaType(stream, &pcm_type(rate, channels)?, None)?;
            writer.BeginWriting()?;
            let step = rate as usize / 2 * channels as usize;
            let at = |frame: usize| (frame as i64 * 10_000_000) / i64::from(rate);
            for (i, part) in pcm.chunks(step).enumerate() {
                let start = i * step / channels as usize;
                let end = start + part.len() / channels as usize;
                let bytes: Vec<u8> = part.iter().flat_map(|s| s.to_le_bytes()).collect();
                writer.WriteSample(stream, &sample(&bytes, at(start), at(end) - at(start))?)?;
            }
            writer.Finalize()
        }
    };
    run().map_err(|e| CoreError::UnsupportedFormat(format!("encodeur de Windows : {}", e.message())))
}

/// Retard d'une version décodée sur son modèle, en trames, par corrélation.
fn lag(model: &[f32], decoded: &[f32], most: usize) -> usize {
    const LOOK: usize = 8192;
    // Un passage bien sonore : le début peut être muet à cause du fondu.
    let power = |a: usize| model[a..(a + LOOK).min(model.len())].iter().map(|v| v * v).sum::<f32>();
    let top = model.len().saturating_sub(LOOK).min(1 << 18);
    let at = (0..=top).step_by(4096).fold((0, 0.0), |b, a| if power(a) > b.1 { (a, power(a)) } else { b }).0;
    let look = &model[at..(at + LOOK).min(model.len())];
    let mut best = (0, f64::MIN);
    for d in 0..=most {
        let Some(other) = decoded.get(at + d..at + d + look.len()) else { break };
        let c: f64 = look.iter().zip(other).map(|(a, b)| f64::from(a * b)).sum();
        if c > best.1 * 1.000_001 {
            best = (d, c);
        }
    }
    best.0
}

/// Encode l'extrait, fondus compris, puis retire le retard ajouté par l'encodeur.
pub fn encode(path: &Path, span: &Span, codec: Codec, bitrate: u32, out: &Path) -> Result<()> {
    let mut samples: Vec<i16> = Vec::new();
    let info = pcm::read(path, span, &mut |info, _, block| {
        let n = usize::from(info.channels);
        if n > 2 {
            return Err(CoreError::UnsupportedFormat("plus de deux canaux".into()));
        }
        samples.extend(block.iter().map(|s| pcm::narrow(*s, 16) as i16));
        Ok(())
    })?;
    let (rate, channels) = (info.sample_rate, usize::from(info.channels));
    let frames = samples.len() / channels;
    let model: Vec<f32> = samples.chunks(channels).map(|f| f.iter().map(|s| f32::from(*s)).sum()).collect();
    if codec == Codec::Wma {
        return write(out, codec, rate, channels as u32, bitrate, &samples);
    }
    // Un peu de silence en plus : la fin ne reste pas dans l'encodeur.
    samples.resize(samples.len() + 8192 * channels, 0);
    let ext = if codec == Codec::Mp3 { "mp3" } else { "m4a" };
    let tmp = out.with_extension(format!("36tmp.{ext}"));
    let made = write(&tmp, codec, rate, channels as u32, bitrate, &samples).and_then(|()| {
        let mut source = decode::open(&tmp, OpenOptions::default())?;
        let mut stereo = Vec::new();
        while stereo.len() < 2 * (frames + 8192).min(1 << 19) && source.read(&mut stereo)? {}
        let decoded: Vec<f32> = stereo.as_chunks::<2>().0.iter().map(|f| f[0] + f[1]).collect();
        let start = lag(&model, &decoded, 6000) as f64 / f64::from(rate);
        let part = Span { start, end: start + frames as f64 / f64::from(rate), ..Default::default() };
        if codec == Codec::Mp3 { frames::mp3(&tmp, &part, out) } else { mp4::aac(&tmp, &part, out) }
    });
    let _ = std::fs::remove_file(&tmp);
    made
}
