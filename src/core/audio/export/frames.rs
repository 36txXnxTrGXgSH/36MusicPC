//! Copie de trames MPEG : MP3 à l'échantillon près, MP2 et AAC brut à la trame près.

use super::Span;
use crate::audio::decode;
use crate::{CoreError, Result};
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;
use symphonia::core::formats::TrackType;

/// Retard propre à tout décodeur MP3, en échantillons.
const DECODER: u64 = 529;

const RATES_1: [u32; 15] = [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320];
const RATES_2: [u32; 15] = [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];

fn odd(why: &str) -> CoreError {
    CoreError::UnsupportedFormat(why.to_string())
}

/// En-tête d'une trame de couche III.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Head {
    raw: [u8; 4],
    /// Vrai pour MPEG-1 : deux granules par trame au lieu d'un.
    first: bool,
    rate: u32,
    mono: bool,
}

impl Head {
    fn parse(b: &[u8]) -> Option<Self> {
        let raw = [*b.first()?, *b.get(1)?, *b.get(2)?, *b.get(3)?];
        let version = raw[1] >> 3 & 3;
        if raw[0] != 0xff || raw[1] >> 5 != 7 || version == 1 || raw[1] >> 1 & 3 != 1 {
            return None;
        }
        let base = *[44_100, 48_000, 32_000].get(usize::from(raw[2] >> 2 & 3))?;
        let rate = match version {
            3 => base,
            2 => base / 2,
            _ => base / 4,
        };
        Some(Self { raw, first: version == 3, rate, mono: raw[3] >> 6 == 3 })
    }

    fn samples(self) -> u64 {
        if self.first { 1152 } else { 576 }
    }

    fn side(self) -> usize {
        match (self.first, self.mono) {
            (true, false) => 32,
            (true, true) | (false, false) => 17,
            (false, true) => 9,
        }
    }

    /// Début des données sonores dans la trame.
    fn body(self) -> usize {
        4 + if self.raw[1] & 1 == 0 { 2 } else { 0 } + self.side()
    }

    /// Trame muette du même genre, assez grande pour porter `room` octets.
    fn blank(self, room: usize) -> Option<Vec<u8>> {
        let table = if self.first { &RATES_1 } else { &RATES_2 };
        let start = 4 + self.side();
        (1..15).find_map(|i| {
            let size = (if self.first { 144_000 } else { 72_000 } * table[i] / self.rate) as usize;
            (size >= start + room).then(|| {
                let mut f = vec![0; size];
                // Sans somme de contrôle ni bourrage ; mêmes version, couche, fréquence et canaux.
                let head = [0xff, self.raw[1] | 1, (i as u8) << 4 | self.raw[2] & 0x0c, self.raw[3]];
                f[..4].copy_from_slice(&head);
                f
            })
        })
    }
}

fn crc16(mut crc: u16, bytes: &[u8]) -> u16 {
    for b in bytes {
        crc ^= u16::from(*b);
        for _ in 0..8 {
            crc = if crc & 1 == 1 { crc >> 1 ^ 0xa001 } else { crc >> 1 };
        }
    }
    crc
}

/// Première trame : nombre de trames, table de position, début et fin exacts.
fn info_frame(head: Head, sizes: &[usize], skip: u64, pad: u64, crc: u16) -> Result<Vec<u8>> {
    const TAG: usize = 4 + 4 + 4 + 4 + 100 + 4 + 36;
    let mut f = head.blank(TAG).ok_or_else(|| odd("MP3 à débit trop faible"))?;
    let total: usize = f.len() + sizes.iter().sum::<usize>();
    let same = sizes.get(1).is_none_or(|a| sizes[1..].iter().all(|b| a.abs_diff(*b) <= 1));
    let mut t: Vec<u8> = if same { b"Info" } else { b"Xing" }.to_vec();
    t.extend(15u32.to_be_bytes());
    t.extend((sizes.len() as u32).to_be_bytes());
    t.extend((total as u32).to_be_bytes());
    let mut ends = Vec::with_capacity(sizes.len());
    let mut at = f.len();
    for s in sizes {
        ends.push(at);
        at += s;
    }
    t.extend((0..100).map(|p| {
        let place = ends.get(p * sizes.len() / 100).copied().unwrap_or(0);
        (place * 256 / total).min(255) as u8
    }));
    t.extend(0u32.to_be_bytes());
    t.extend(b"LAME3.100");
    t.push(if same { 1 } else { 3 });
    t.extend([0; 11]);
    let trim = (((skip - DECODER) as u32) << 12 | (pad + DECODER) as u32).to_be_bytes();
    t.extend(&trim[1..]);
    t.extend([0; 4]);
    t.extend((total as u32).to_be_bytes());
    t.extend(crc.to_be_bytes());
    let start = 4 + head.side();
    f[start..start + t.len()].copy_from_slice(&t);
    let end = start + t.len();
    let sum = crc16(0, &f[..end]);
    f[end..end + 2].copy_from_slice(&sum.to_be_bytes());
    Ok(f)
}

/// Extrait d'un MP3, sans réencoder. Les trames d'avant et le « réservoir » dont dépend la première
/// sont gardés, et l'en-tête dit aux lecteurs combien d'échantillons sauter au début et à la fin.
pub fn mp3(path: &Path, span: &Span, out: &Path) -> Result<()> {
    let mut format = decode::demux(Box::new(File::open(path)?), Some("mp3"))?;
    let track = format.default_track(TrackType::Audio).ok_or_else(|| odd("MP3 sans piste"))?;
    let (id, delay) = (track.id, u64::from(track.delay.unwrap_or(0)));

    let mut head = None;
    // Fin des données sonores déjà passées : 511 octets au plus peuvent encore servir, 255 en MPEG-2.
    let mut past: Vec<u8> = Vec::new();
    let mut frames: Vec<Box<[u8]>> = Vec::new();
    let (mut n, mut first, mut from, mut to) = (0u64, 0u64, 0u64, 0u64);
    while let Ok(Some(p)) = format.next_packet() {
        if p.track_id != id {
            continue;
        }
        let h = Head::parse(&p.data).ok_or_else(|| odd("MP3 inhabituel"))?;
        let known = *head.get_or_insert_with(|| {
            let (a, b) = span.frames(h.rate);
            (from, to) = (a + delay, b + delay);
            // Une trame d'avance suffit en MPEG-1, qui en contient deux moitiés.
            first = (from / h.samples()).saturating_sub(if h.first { 1 } else { 2 });
            h
        });
        if h.samples() != known.samples() || h.rate != known.rate {
            return Err(odd("MP3 de fréquence variable"));
        }
        if n >= first {
            frames.push(p.data);
        } else if let Some(sound) = p.data.get(h.body()..) {
            past.extend(sound);
            past.drain(..past.len().saturating_sub(if known.first { 511 } else { 255 }));
        }
        n += 1;
        if n * known.samples() >= to {
            break;
        }
    }
    let head = head.ok_or_else(|| odd("MP3 vide"))?;
    let size = head.samples();
    let to = to.min(n * size);
    if to <= from || frames.is_empty() {
        return Err(CoreError::Invalid("l'extrait est vide".into()));
    }
    // Trame muette qui porte le réservoir.
    let mut carrier = head.blank(past.len()).ok_or_else(|| odd("MP3 à débit trop faible"))?;
    let at = carrier.len() - past.len();
    carrier[at..].copy_from_slice(&past);
    frames.insert(0, carrier.into());

    let skip = from - first * size + size;
    let pad = frames.len() as u64 * size - skip - (to - from);
    let sizes: Vec<usize> = frames.iter().map(|f| f.len()).collect();
    let crc = frames.iter().fold(0, |c, f| crc16(c, f));
    let mut w = BufWriter::new(File::create(out)?);
    w.write_all(&info_frame(head, &sizes, skip, pad, crc)?)?;
    for f in &frames {
        w.write_all(f)?;
    }
    w.flush()?;
    Ok(())
}

/// Une trame de MP1, MP2 ou AAC brut : longueur en octets, échantillons, fréquence.
fn plain(b: &[u8; 7]) -> Option<(usize, u64, u32)> {
    if b[0] != 0xff || b[1] & 0xe0 != 0xe0 {
        return None;
    }
    if b[1] & 0xf6 == 0xf0 {
        const RATES: [u32; 13] = [
            96_000, 88_200, 64_000, 48_000, 44_100, 32_000, 24_000, 22_050, 16_000, 12_000, 11_025, 8_000,
            7_350,
        ];
        let rate = *RATES.get(usize::from(b[2] >> 2 & 15))?;
        let len = usize::from(b[3] & 3) << 11 | usize::from(b[4]) << 3 | usize::from(b[5] >> 5);
        return (len > 7).then_some((len, 1024 * (u64::from(b[6] & 3) + 1), rate));
    }
    const LAYER_1: [u32; 15] = [0, 32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448];
    const LAYER_2: [u32; 15] = [0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384];
    const LOW_1: [u32; 15] = [0, 32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256];
    let (version, layer) = (b[1] >> 3 & 3, b[1] >> 1 & 3);
    let base = *[44_100, 48_000, 32_000].get(usize::from(b[2] >> 2 & 3))?;
    let rate = match version {
        3 => base,
        2 => base / 2,
        0 => base / 4,
        _ => return None,
    };
    let table = match (version == 3, layer) {
        (true, 3) => LAYER_1,
        (true, 2) => LAYER_2,
        (false, 3) => LOW_1,
        (false, 2) => RATES_2,
        _ => return None,
    };
    let bits = 1000 * *table.get(usize::from(b[2] >> 4)).filter(|r| **r > 0)?;
    let pad = u32::from(b[2] >> 1 & 1);
    Some(match layer {
        3 => (((12 * bits / rate + pad) * 4) as usize, 384, rate),
        _ => ((144 * bits / rate + pad) as usize, 1152, rate),
    })
}

/// Extrait de trames qui se suffisent, au plus près des bornes. Renvoie les bornes obtenues.
pub fn raw(path: &Path, span: &Span, out: &Path) -> Result<(f64, f64)> {
    let mut f = BufReader::new(File::open(path)?);
    let mut start = [0u8; 10];
    f.read_exact(&mut start)?;
    let mut at = 0u64;
    if &start[..3] == b"ID3" {
        at = 10 + start[6..].iter().fold(0, |n, b| n << 7 | u64::from(b & 0x7f));
    }
    let mut w = BufWriter::new(File::create(out)?);
    let (mut time, mut kept): (f64, Option<(f64, f64)>) = (0.0, None);
    let (mut head, mut data) = ([0u8; 7], Vec::new());
    loop {
        f.seek(SeekFrom::Start(at))?;
        if f.read_exact(&mut head).is_err() {
            break;
        }
        let Some((len, samples, rate)) = plain(&head) else {
            // Tags ou octets perdus entre deux trames.
            at += 1;
            continue;
        };
        let length = samples as f64 / f64::from(rate);
        let middle = time + length / 2.0;
        if middle >= span.end {
            break;
        }
        if middle >= span.start {
            data.resize(len, 0);
            f.seek(SeekFrom::Start(at))?;
            if f.read_exact(&mut data).is_err() {
                break;
            }
            w.write_all(&data)?;
            kept = Some((kept.map_or(time, |k| k.0), time + length));
        }
        time += length;
        at += len as u64;
    }
    w.flush()?;
    kept.ok_or_else(|| CoreError::Invalid("l'extrait est vide".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers_are_understood() {
        // 128 kb/s, 44,1 kHz, stéréo jointe, sans somme de contrôle.
        let h = Head::parse(&[0xff, 0xfb, 0x90, 0x64]).unwrap();
        assert_eq!((h.first, h.rate, h.mono, h.samples(), h.body()), (true, 44_100, false, 1152, 36));
        let f = h.blank(156).unwrap();
        assert_eq!((f.len(), &f[..4]), (208, &[0xff, 0xfb, 0x50, 0x64][..]));
        // MPEG-2 mono à 22,05 kHz.
        let h = Head::parse(&[0xff, 0xf3, 0x40, 0xc4]).unwrap();
        assert_eq!((h.first, h.rate, h.mono, h.samples(), h.body()), (false, 22_050, true, 576, 13));
        assert!(Head::parse(&[0xff, 0xfd, 0x90, 0x64]).is_none());
        assert_eq!(plain(&[0xff, 0xfd, 0xa4, 0, 0, 0, 0]), Some((576, 1152, 48_000)));
        assert_eq!(crc16(0, b"123456789"), 0xbb3d);
    }
}
