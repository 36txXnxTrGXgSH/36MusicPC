//! Échantillons entiers d'un extrait, et copie directe des fichiers WAV et AIFF.

use super::Span;
use crate::audio::decode::{self, OpenOptions, SymphoniaSource};
use crate::audio::{Source, SourceInfo};
use crate::{CoreError, Result};
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;

/// Fondus d'entrée et de sortie, en trames.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Fade {
    pub rise: u64,
    pub fall: u64,
    pub total: u64,
}

impl Fade {
    pub fn new(span: &Span, rate: u32) -> Self {
        let (a, b) = span.frames(rate);
        let of = |secs: f64| (secs.max(0.0) * f64::from(rate)).round() as u64;
        Self { rise: of(span.fade_in).min(b - a), fall: of(span.fade_out).min(b - a), total: b - a }
    }

    /// Vrai si le fondu change une trame de `at..at + len`.
    pub fn touches(&self, at: u64, len: u64) -> bool {
        at < self.rise || at + len > self.total - self.fall
    }

    pub fn gain(&self, frame: u64) -> f64 {
        let curve = |x: f64| 0.5 - 0.5 * (x.clamp(0.0, 1.0) * std::f64::consts::PI).cos();
        let mut g = 1.0;
        if frame < self.rise {
            g *= curve(frame as f64 / self.rise as f64);
        }
        let left = self.total.saturating_sub(frame + 1);
        if left < self.fall {
            g *= curve(left as f64 / self.fall as f64);
        }
        g
    }

    /// Applique le fondu à un bloc d'entiers entrelacés commençant à la trame `at`.
    pub fn apply(&self, block: &mut [i32], channels: usize, at: u64) {
        if !self.touches(at, (block.len() / channels.max(1)) as u64) {
            return;
        }
        for (i, f) in block.chunks_mut(channels.max(1)).enumerate() {
            let g = self.gain(at + i as u64);
            f.iter_mut().for_each(|s| *s = (f64::from(*s) * g).round() as i32);
        }
    }
}

/// Ramène un entier sur 32 bits à `bits`. Exact si les bits retirés sont nuls.
pub fn narrow(v: i32, bits: u32) -> i32 {
    let drop = 32 - bits.clamp(1, 32);
    if drop == 0 { v } else { v.saturating_add(1 << (drop - 1)) >> drop }
}

/// Reçoit chaque bloc : description du son, première trame, échantillons.
type Each<'a> = dyn FnMut(&SourceInfo, u64, &[i32]) -> Result<()> + 'a;
/// Ajoute le bloc suivant ; faux à la fin.
type Next = dyn FnMut(&mut Vec<i32>) -> Result<(bool, SourceInfo)>;

/// Décode `span` dans les canaux d'origine. Chaque bloc arrive en entiers sur 32 bits entrelacés,
/// avec sa première trame ; les fondus sont déjà appliqués. Renvoie ce que l'on sait du son.
pub fn read(path: &Path, span: &Span, each: &mut Each<'_>) -> Result<SourceInfo> {
    let native = !matches!(
        decode::extension(path).as_deref(),
        Some("dsf" | "dff" | "mid" | "midi" | "ape" | "wma" | "asf")
    );
    let mut source: Box<Next> = match native.then(|| SymphoniaSource::file(path)) {
        Some(Ok(mut s)) => {
            s.seek(span.start)?;
            Box::new(move |out| Ok((s.read_ints(out)?, s.info().clone())))
        }
        _ => {
            let mut s = decode::open(path, OpenOptions::default())?;
            s.seek(span.start)?;
            let mono = s.info().channels == 1;
            let mut floats = Vec::new();
            Box::new(move |out| {
                floats.clear();
                let more = s.read(&mut floats)?;
                let step = if mono { 2 } else { 1 };
                out.extend(floats.iter().step_by(step).map(|v| (f64::from(*v) * 2_147_483_648.0) as i32));
                // Ces décodeurs rendent toujours deux canaux.
                Ok((more, SourceInfo { channels: if mono { 1 } else { 2 }, ..s.info().clone() }))
            })
        }
    };
    let mut block = Vec::new();
    let (mut more, mut info) = source(&mut block)?;
    let fade = Fade::new(span, info.sample_rate);
    let mut at = 0;
    loop {
        let channels = usize::from(info.channels.max(1));
        let left = usize::try_from(fade.total - at).unwrap_or(usize::MAX).saturating_mul(channels);
        block.truncate(left);
        fade.apply(&mut block, channels, at);
        if !block.is_empty() {
            each(&info, at, &block)?;
        }
        at += (block.len() / channels) as u64;
        if !more || at >= fade.total {
            break;
        }
        block.clear();
        (more, info) = source(&mut block)?;
    }
    if at == 0 {
        return Err(CoreError::Invalid("l'extrait est vide".into()));
    }
    Ok(info)
}

/// Écrit l'extrait en WAV entier.
pub fn write_wav(path: &Path, span: &Span, out: &Path) -> Result<()> {
    let bad = |e: hound::Error| CoreError::Invalid(format!("écriture du WAV : {e}"));
    let mut writer = None;
    read(path, span, &mut |info, _, block| {
        if writer.is_none() {
            let spec = hound::WavSpec {
                channels: info.channels,
                sample_rate: info.sample_rate,
                bits_per_sample: depth(info) as u16,
                sample_format: hound::SampleFormat::Int,
            };
            writer = Some((hound::WavWriter::create(out, spec).map_err(bad)?, depth(info)));
        }
        if let Some((w, bits)) = &mut writer {
            for s in block {
                w.write_sample(narrow(*s, *bits)).map_err(bad)?;
            }
        }
        Ok(())
    })?;
    writer.map_or(Ok(()), |(w, _)| w.finalize().map_err(bad))
}

/// Profondeur à écrire : celle de la source, ou 24 bits si elle n'en a pas.
pub fn depth(info: &SourceInfo) -> u32 {
    match info.bits {
        Some(b @ (8 | 16 | 24)) if info.lossless => b,
        Some(b) if info.lossless && b < 16 => 16,
        _ => 24,
    }
}

/// Comment lire un échantillon rangé dans le fichier.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Cell {
    /// Entier de n octets ; vrai si le poids fort vient d'abord.
    Int(usize, bool),
    /// WAV 8 bits : zéro au milieu.
    Offset8,
    Float32(bool),
    Float64(bool),
}

impl Cell {
    fn size(self) -> usize {
        match self {
            Self::Int(n, _) => n,
            Self::Offset8 => 1,
            Self::Float32(_) => 4,
            Self::Float64(_) => 8,
        }
    }

    fn scale(self, b: &mut [u8], g: f64) {
        match self {
            Self::Int(n, big) => {
                let mut wide = [0u8; 4];
                for i in 0..n {
                    wide[4 - n + i] = if big { b[n - 1 - i] } else { b[i] };
                }
                let shift = 32 - 8 * n as u32;
                let v = f64::from(i32::from_le_bytes(wide) >> shift) * g;
                let wide = (v.round() as i32).to_le_bytes();
                for i in 0..n {
                    b[if big { n - 1 - i } else { i }] = wide[i];
                }
            }
            Self::Offset8 => b[0] = ((f64::from(b[0]) - 128.0) * g + 128.0).round() as u8,
            Self::Float32(big) => {
                let raw = [b[0], b[1], b[2], b[3]];
                let v = if big { f32::from_be_bytes(raw) } else { f32::from_le_bytes(raw) };
                let v = (f64::from(v) * g) as f32;
                b.copy_from_slice(&if big { v.to_be_bytes() } else { v.to_le_bytes() });
            }
            Self::Float64(big) => {
                let raw = [b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]];
                let v = if big { f64::from_be_bytes(raw) } else { f64::from_le_bytes(raw) } * g;
                b.copy_from_slice(&if big { v.to_be_bytes() } else { v.to_le_bytes() });
            }
        }
    }
}

struct Layout {
    /// Description du son, recopiée telle quelle (hors nombre de trames).
    format: Vec<u8>,
    version: Option<Vec<u8>>,
    kind: [u8; 4],
    data: u64,
    frames: u64,
    channels: usize,
    rate: u32,
    cell: Cell,
}

fn unsupported() -> CoreError {
    CoreError::UnsupportedFormat("WAV ou AIFF compressé".into())
}

/// Parcourt les blocs d'un fichier RIFF ou FORM.
fn layout(f: &mut (impl Read + Seek)) -> Result<Layout> {
    let end = f.seek(SeekFrom::End(0))?;
    f.seek(SeekFrom::Start(0))?;
    let mut head = [0u8; 12];
    f.read_exact(&mut head)?;
    let kind = [head[8], head[9], head[10], head[11]];
    let big = match (&head[..4], &kind) {
        (b"RIFF" | b"RF64", b"WAVE") => false,
        (b"FORM", b"AIFF" | b"AIFC") => true,
        _ => return Err(unsupported()),
    };
    let (mut format, mut version, mut data) = (None, None, None);
    let mut at = 12u64;
    while at + 8 <= end && (format.is_none() || data.is_none()) {
        f.seek(SeekFrom::Start(at))?;
        let mut h = [0u8; 8];
        f.read_exact(&mut h)?;
        let raw = [h[4], h[5], h[6], h[7]];
        let len = u64::from(if big { u32::from_be_bytes(raw) } else { u32::from_le_bytes(raw) });
        let mut body = |max: u64| -> Result<Vec<u8>> {
            let mut v = vec![0; len.min(max) as usize];
            f.read_exact(&mut v)?;
            Ok(v)
        };
        match &h[..4] {
            b"fmt " | b"COMM" => format = Some(body(4096)?),
            b"FVER" => version = Some(body(64)?),
            b"data" => {
                // Longueur inconnue ou de plus de 4 Go : jusqu'à la fin du fichier.
                let rest = end - at - 8;
                data = Some((at + 8, if len == 0 || len >= 0xffff_ff00 { rest } else { len.min(rest) }));
            }
            b"SSND" => {
                let h = body(8)?;
                let skip = u64::from(u32::from_be_bytes([h[0], h[1], h[2], h[3]]));
                data = Some((at + 16 + skip, len.saturating_sub(8 + skip).min(end.saturating_sub(at + 16))));
            }
            _ => {}
        }
        at += 8 + len + (len & 1);
    }
    let (Some(format), Some((data, bytes))) = (format, data) else { return Err(unsupported()) };
    let u16_at = |i: usize| {
        let b = [format.get(i).copied().unwrap_or(0), format.get(i + 1).copied().unwrap_or(0)];
        if big { u16::from_be_bytes(b) } else { u16::from_le_bytes(b) }
    };
    let (channels, rate, cell);
    if big {
        channels = usize::from(u16_at(0));
        let bytes = usize::from(u16_at(6)).div_ceil(8);
        // Fréquence en virgule flottante sur 80 bits.
        let exp = i32::from(u16_at(8) & 0x7fff) - 16_383;
        let top = u32::from(u16_at(10)) << 16 | u32::from(u16_at(12));
        rate = (f64::from(top) * 2f64.powi(exp - 31)).round() as u32;
        let code = if &kind == b"AIFC" { format.get(18..22).unwrap_or_default() } else { b"NONE" };
        cell = match code {
            b"NONE" | b"twos" | b"in16" | b"in24" | b"in32" => Cell::Int(bytes, true),
            b"sowt" => Cell::Int(bytes, false),
            b"fl32" | b"FL32" => Cell::Float32(true),
            b"fl64" | b"FL64" => Cell::Float64(true),
            _ => return Err(unsupported()),
        };
    } else {
        channels = usize::from(u16_at(2));
        rate = u32::from(u16_at(4)) | u32::from(u16_at(6)) << 16;
        let bytes = usize::from(u16_at(14)).div_ceil(8);
        let code = if u16_at(0) == 0xfffe { u16_at(24) } else { u16_at(0) };
        cell = match (code, bytes) {
            (1, 1) => Cell::Offset8,
            (1, n) => Cell::Int(n, false),
            (3, 4) => Cell::Float32(false),
            (3, 8) => Cell::Float64(false),
            _ => return Err(unsupported()),
        };
        if usize::from(u16_at(12)) != channels * cell.size() {
            return Err(unsupported());
        }
    }
    if channels == 0 || rate == 0 || !(1..=8).contains(&cell.size()) || matches!(cell, Cell::Int(5.., _)) {
        return Err(unsupported());
    }
    let frames = bytes / (channels * cell.size()) as u64;
    Ok(Layout { format, version, kind, data, frames, channels, rate, cell })
}

/// Copie les octets du son ; seules les trames d'un fondu sont recalculées.
pub fn copy(path: &Path, span: &Span, out: &Path) -> Result<()> {
    let mut f = BufReader::new(File::open(path)?);
    let l = layout(&mut f)?;
    let fade = Fade::new(span, l.rate);
    let (start, _) = span.frames(l.rate);
    let step = l.channels * l.cell.size();
    let frames = fade.total.min(l.frames.saturating_sub(start));
    let bytes = frames * step as u64;
    if frames == 0 {
        return Err(CoreError::Invalid("l'extrait est vide".into()));
    }
    // Au-delà de 4 Go, ces formats ne savent plus dire leur longueur.
    let small = u32::try_from(bytes + 4096).map_err(|_| unsupported())? - 4096;
    let pad = small & 1;
    let mut w = BufWriter::new(File::create(out)?);
    if &l.kind == b"WAVE" {
        let fmt = l.format.len() as u32;
        w.write_all(b"RIFF")?;
        w.write_all(&(4 + 8 + fmt + (fmt & 1) + 8 + small + pad).to_le_bytes())?;
        w.write_all(b"WAVEfmt ")?;
        w.write_all(&fmt.to_le_bytes())?;
        w.write_all(&l.format)?;
        w.write_all(&[0][..(fmt & 1) as usize])?;
        w.write_all(b"data")?;
        w.write_all(&small.to_le_bytes())?;
    } else {
        let mut comm = l.format.clone();
        comm.get_mut(2..6).ok_or_else(unsupported)?.copy_from_slice(&(frames as u32).to_be_bytes());
        let mut body = l.kind.to_vec();
        let mut chunk = |id: &[u8], data: &[u8]| {
            body.extend(id);
            body.extend((data.len() as u32).to_be_bytes());
            body.extend(data);
            body.resize(body.len().next_multiple_of(2), 0);
        };
        if let Some(v) = &l.version {
            chunk(b"FVER", v);
        }
        chunk(b"COMM", &comm);
        body.extend(b"SSND");
        body.extend((small + 8).to_be_bytes());
        body.extend([0; 8]);
        w.write_all(b"FORM")?;
        w.write_all(&(body.len() as u32 + small + pad).to_be_bytes())?;
        w.write_all(&body)?;
    }
    f.seek(SeekFrom::Start(l.data + start * step as u64))?;
    let mut at = 0u64;
    let mut block = vec![0u8; step * 4096];
    while at < frames {
        let n = (frames - at).min(4096);
        let part = &mut block[..n as usize * step];
        f.read_exact(part)?;
        if fade.touches(at, n) {
            for (i, frame) in part.chunks_mut(step).enumerate() {
                let g = fade.gain(at + i as u64);
                if g < 1.0 {
                    frame.chunks_mut(l.cell.size()).for_each(|c| l.cell.scale(c, g));
                }
            }
        }
        w.write_all(part)?;
        at += n;
    }
    w.write_all(&[0][..pad as usize])?;
    w.flush()?;
    Ok(())
}
