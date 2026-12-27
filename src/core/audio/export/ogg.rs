//! Ogg Vorbis et Opus : copie des paquets, début et fin notés à l'échantillon près.

use super::Span;
use crate::audio::decode;
use crate::{CoreError, Result};
use ogg::{PacketReader, PacketWriteEndInfo, PacketWriter};
use std::collections::VecDeque;
use std::fs::File;
use std::io::{BufReader, BufWriter, Write};
use std::path::Path;
use symphonia::core::formats::TrackType;

/// Opus demande 80 ms de son avant le point de départ.
const OPUS_LEAD: i64 = 3840;

struct Sound {
    data: Box<[u8]>,
    /// Trames rendues par ce paquet, d'après le début du fichier.
    start: i64,
    end: i64,
}

fn odd() -> CoreError {
    CoreError::UnsupportedFormat("Ogg inhabituel".into())
}

pub fn cut(path: &Path, span: &Span, out: &Path) -> Result<()> {
    // Paquets d'en-tête, recopiés tels quels.
    let mut reader = PacketReader::new(BufReader::new(File::open(path)?));
    let mut heads = Vec::new();
    let mut packet = |serial: Option<u32>| match reader.read_packet() {
        Ok(Some(p)) if serial.is_none_or(|s| s == p.stream_serial()) => Ok(p),
        _ => Err(odd()),
    };
    let first = packet(None)?;
    let serial = first.stream_serial();
    let opus = first.data.starts_with(b"OpusHead") && first.data.len() >= 19;
    let count = match () {
        () if opus => 2,
        () if first.data.starts_with(b"\x01vorbis") => 3,
        () => return Err(odd()),
    };
    heads.push(first.data);
    while heads.len() < count {
        heads.push(packet(Some(serial))?.data);
    }

    let mut format = decode::demux(Box::new(File::open(path)?), Some("ogg"))?;
    let track = format.default_track(TrackType::Audio).ok_or_else(odd)?;
    if track.id != serial {
        return Err(odd());
    }
    let rate = if opus {
        48_000
    } else {
        track.codec_params.as_ref().and_then(|p| p.audio()).and_then(|a| a.sample_rate).ok_or_else(odd)?
    };
    let (from, to) = span.frames(rate);
    // Un fichier Opus compte aussi le début que les lecteurs jettent.
    let lead = if opus { i64::from(u16::from_le_bytes([heads[0][10], heads[0][11]])) } else { 0 };
    let (from, to) = (from as i64 + lead, to as i64 + lead);

    let mut sounds: VecDeque<Sound> = VecDeque::new();
    while let Ok(Some(p)) = format.next_packet() {
        if p.track_id != serial {
            return Err(odd());
        }
        let start = p.pts.get();
        // `dur` ne compte pas les trames à jeter au début du fichier.
        let whole = (p.dur.get() + p.trim_start.get() + p.trim_end.get()) as i64;
        sounds.push_back(Sound { data: p.data, start, end: start + whole });
        // Avant l'extrait, on ne garde que ce dont le décodeur a besoin.
        let lead = if opus { OPUS_LEAD } else { 0 };
        while sounds.get(1).is_some_and(|next| next.end <= from - lead) {
            sounds.pop_front();
        }
        if start + whole >= to {
            break;
        }
    }
    // Le premier paquet Vorbis ne rend rien : le son commence avec le deuxième.
    let zero = if opus { sounds.front().map(|s| s.start) } else { sounds.get(1).map(|s| s.start) };
    let zero = zero.ok_or_else(|| CoreError::Invalid("l'extrait est vide".into()))?;
    let last = sounds.back().map_or(zero, |s| s.end).min(to);
    if last <= from || zero > from || sounds.len() < 4 {
        return Err(if last <= from { CoreError::Invalid("l'extrait est vide".into()) } else { odd() });
    }
    let skip = from - zero;
    if opus {
        let bytes = u16::try_from(skip).map_err(|_| odd())?.to_le_bytes();
        heads[0][10..12].copy_from_slice(&bytes);
    }

    let mut w = PacketWriter::new(BufWriter::new(File::create(out)?));
    let mut put = |data: Vec<u8>, end, at: i64| w.write_packet(data, serial, end, at.max(0) as u64);
    for (i, h) in heads.into_iter().enumerate() {
        let page = i == 0 || i + 1 == count;
        put(h, if page { PacketWriteEndInfo::EndPage } else { PacketWriteEndInfo::NormalPacket }, 0)?;
    }
    // Opus compte les trames sautées ; Vorbis note une position plus petite que le son présent.
    let shift = if opus { zero } else { from };
    let n = sounds.len();
    let mut open = 0i64;
    for (i, s) in sounds.into_iter().enumerate() {
        open += s.end - s.start;
        let info = match i {
            _ if i + 1 == n => PacketWriteEndInfo::EndStream,
            // La première page porte le seul paquet entamé : les décodeurs y retirent le début.
            // Ensuite, une page par seconde environ.
            _ if i == 1 || open > i64::from(rate) => {
                open = 0;
                PacketWriteEndInfo::EndPage
            }
            _ => PacketWriteEndInfo::NormalPacket,
        };
        put(s.data.into(), info, s.end.min(last) - shift)?;
    }
    w.into_inner().flush()?;
    Ok(())
}
