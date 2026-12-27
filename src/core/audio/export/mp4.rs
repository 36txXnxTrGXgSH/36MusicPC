//! MP4 : AAC copié paquet par paquet, ALAC exact, et bornes du son dans le conteneur.

use super::Span;
use super::bits::Bits;
use super::pcm::{self, Fade};
use crate::audio::decode;
use crate::{CoreError, Result};
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;
use symphonia::core::formats::TrackType;

/// Où le son commence et combien il dure, en secondes, dans les paquets d'un MP4.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edit {
    pub start: f64,
    pub length: f64,
}

fn odd() -> CoreError {
    CoreError::UnsupportedFormat("MP4 inhabituel".into())
}

fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    b.get(i..i + 4).and_then(|s| s.try_into().ok()).map(u32::from_be_bytes)
}

fn u64_at(b: &[u8], i: usize) -> Option<u64> {
    b.get(i..i + 8).and_then(|s| s.try_into().ok()).map(u64::from_be_bytes)
}

/// Boîtes d'un bloc : type et contenu.
fn boxes(mut b: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
    std::iter::from_fn(move || {
        let size = match u32_at(b, 0)? {
            0 => b.len(),
            n => n as usize,
        };
        let kind = b.get(4..8)?;
        let body = b.get(8..size)?;
        b = &b[size..];
        Some((kind, body))
    })
}

fn find<'a>(b: &'a [u8], path: &[&[u8; 4]]) -> Option<&'a [u8]> {
    path.iter().try_fold(b, |b, k| boxes(b).find(|(x, _)| *x == k.as_slice()).map(|x| x.1))
}

/// Contenu de `moov`, d'où qu'il soit dans le fichier.
fn moov(f: &mut (impl Read + Seek)) -> Option<Vec<u8>> {
    let end = f.seek(SeekFrom::End(0)).ok()?;
    let mut at = 0u64;
    while at.checked_add(8).is_some_and(|a| a <= end) {
        f.seek(SeekFrom::Start(at)).ok()?;
        let mut h = [0u8; 16];
        let n = f.read(&mut h).ok()?;
        let (size, head) = match u32_at(&h, 0)? {
            0 => (end - at, 8),
            1 if n == 16 => (u64_at(&h, 8)?, 16),
            n => (u64::from(n), 8),
        };
        // Une taille fausse ferait tourner en rond, ou réserver plus que le fichier.
        if size < head || size > end - at {
            return None;
        }
        if &h[4..8] == b"moov" {
            if size > 1 << 28 {
                return None;
            }
            f.seek(SeekFrom::Start(at + head)).ok()?;
            let mut v = vec![0; (size - head) as usize];
            f.read_exact(&mut v).ok()?;
            return Some(v);
        }
        at += size;
    }
    None
}

/// Première piste sonore.
fn sound(moov: &[u8]) -> Option<&[u8]> {
    boxes(moov)
        .filter(|b| b.0 == b"trak")
        .map(|b| b.1)
        .find(|t| find(t, &[b"mdia", b"hdlr"]).and_then(|h| h.get(8..12)) == Some(b"soun"))
}

/// Unités par seconde d'un en-tête `mvhd` ou `mdhd`.
fn scale(head: &[u8]) -> Option<u32> {
    u32_at(head, if head.first() == Some(&1) { 20 } else { 12 }).filter(|s| *s > 0)
}

/// Lit la liste de montage, si elle ne contient qu'un passage. Les lecteurs sans blanc s'en servent
/// pour retirer le silence ajouté par les encodeurs.
pub fn edit(path: &Path) -> Option<Edit> {
    let moov = moov(&mut BufReader::new(File::open(path).ok()?))?;
    let trak = sound(&moov)?;
    let list = find(trak, &[b"edts", b"elst"])?;
    let wide = list.first() == Some(&1);
    let step = if wide { 20 } else { 12 };
    let mut one = None;
    for i in 0..u32_at(list, 4)?.min(16) as usize {
        let at = 8 + i * step;
        let (length, start) = if wide {
            (u64_at(list, at)?, u64_at(list, at + 8)? as i64)
        } else {
            (u64::from(u32_at(list, at)?), i64::from(u32_at(list, at + 4)? as i32))
        };
        match (start, one) {
            // Attente avant le début : sans objet pour un morceau seul.
            (-1, _) => {}
            (0.., None) => one = Some((length, start)),
            _ => return None,
        }
    }
    let (length, start) = one?;
    let movie = f64::from(scale(find(&moov, &[b"mvhd"])?)?);
    let media = f64::from(scale(find(trak, &[b"mdia", b"mdhd"])?)?);
    let edit = Edit { start: start as f64 / media, length: length as f64 / movie };
    // Une seconde au plus : au-delà, c'est un vrai montage, que l'on préfère ignorer.
    (edit.length > 0.0 && edit.start < 1.0).then_some(edit)
}

/// Un paquet à écrire et sa durée.
struct Sample {
    data: Vec<u8>,
    length: u32,
}

/// Écrit un fichier avec une seule piste. `skip` et `length` sont en unités de la piste.
fn mux(out: &Path, stsd: &[u8], rate: u32, samples: &[Sample], skip: u64, length: u64) -> Result<()> {
    /// Paquets rangés d'un seul tenant.
    const CHUNK: usize = 32;
    fn atom(kind: &[u8; 4], body: &[&[u8]]) -> Vec<u8> {
        let size = 8 + body.iter().map(|b| b.len()).sum::<usize>();
        let mut v = (size as u32).to_be_bytes().to_vec();
        v.extend(kind);
        body.iter().for_each(|b| v.extend(*b));
        v
    }
    fn words(w: &[u32]) -> Vec<u8> {
        w.iter().flat_map(|w| w.to_be_bytes()).collect()
    }
    let bytes: u64 = samples.iter().map(|s| s.data.len() as u64).sum();
    let bytes = u32::try_from(bytes + (1 << 20)).map_err(|_| odd())? - (1 << 20);
    let ftyp = atom(b"ftyp", &[b"M4A \0\0\0\0M4A mp42isom"]);
    let mut w = BufWriter::new(File::create(out)?);
    w.write_all(&ftyp)?;
    w.write_all(&(bytes + 8).to_be_bytes())?;
    w.write_all(b"mdat")?;
    let mut at = ftyp.len() as u32 + 8;
    let (mut chunks, mut sizes, mut times): (_, _, Vec<(u32, u32)>) = (Vec::new(), Vec::new(), Vec::new());
    let mut total = 0u32;
    for (i, s) in samples.iter().enumerate() {
        if i % CHUNK == 0 {
            chunks.push(at);
        }
        w.write_all(&s.data)?;
        at += s.data.len() as u32;
        total += s.length;
        sizes.push(s.data.len() as u32);
        match times.last_mut() {
            Some((n, l)) if *l == s.length => *n += 1,
            _ => times.push((1, s.length)),
        }
    }
    let n = samples.len() as u32;
    let mut places = vec![0, 0, 1, CHUNK as u32, 1];
    if let Some(rest) = Some(n % CHUNK as u32).filter(|r| *r > 0) {
        if chunks.len() > 1 {
            places[1] = 2;
            places.extend([chunks.len() as u32, rest, 1]);
        } else {
            (places[1], places[3]) = (1, rest);
        }
    } else {
        places[1] = 1;
    }
    let table = |kind: &[u8; 4], extra: &[u32], list: &[u32], count: usize| {
        let mut v = vec![0];
        v.extend(extra);
        v.push(count as u32);
        v.extend(list);
        atom(kind, &[&words(&v)])
    };
    let times: Vec<u32> = times.iter().flat_map(|(n, l)| [*n, *l]).collect();
    let stbl = atom(
        b"stbl",
        &[
            &atom(b"stsd", &[stsd]),
            &table(b"stts", &[], &times, times.len() / 2),
            &atom(b"stsc", &[&words(&places)]),
            &table(b"stsz", &[0], &sizes, sizes.len()),
            &table(b"stco", &[], &chunks, chunks.len()),
        ],
    );
    let url = atom(b"url ", &[&words(&[1])]);
    let minf = atom(
        b"minf",
        &[
            &atom(b"smhd", &[&words(&[0, 0])]),
            &atom(b"dinf", &[&atom(b"dref", &[&words(&[0, 1]), &url])]),
            &stbl,
        ],
    );
    let length = length as u32;
    // Langue « und » ; matrice d'affichage neutre, exigée même sans image.
    let mdhd = atom(b"mdhd", &[&words(&[0, 0, 0, rate, total, 0x55c4_0000])]);
    let hdlr = atom(b"hdlr", &[&words(&[0, 0]), b"soun", &[0; 12], b"36MusicPC\0"]);
    let matrix = words(&[0x1_0000, 0, 0, 0, 0x1_0000, 0, 0, 0, 0x4000_0000]);
    let tkhd =
        atom(b"tkhd", &[&words(&[7, 0, 0, 1, 0, length, 0, 0, 0, 0x0100_0000]), &matrix, &words(&[0, 0])]);
    let elst = atom(b"elst", &[&words(&[0, 1, length, skip as u32, 0x1_0000])]);
    let mvhd = atom(
        b"mvhd",
        &[
            &words(&[0, 0, 0, rate, length, 0x1_0000, 0x0100_0000, 0, 0]),
            &matrix,
            &words(&[0, 0, 0, 0, 0, 0, 2]),
        ],
    );
    let trak = atom(b"trak", &[&tkhd, &atom(b"edts", &[&elst]), &atom(b"mdia", &[&mdhd, &hdlr, &minf])]);
    w.write_all(&atom(b"moov", &[&mvhd, &trak]))?;
    w.flush()?;
    Ok(())
}

/// Description du son, unités par seconde et montage de la piste sonore.
fn describe(path: &Path) -> Result<(Vec<u8>, u32, f64)> {
    let moov = moov(&mut BufReader::new(File::open(path)?)).ok_or_else(odd)?;
    let trak = sound(&moov).ok_or_else(odd)?;
    let stsd = find(trak, &[b"mdia", b"minf", b"stbl", b"stsd"]).ok_or_else(odd)?;
    let media = find(trak, &[b"mdia", b"mdhd"]).and_then(scale).ok_or_else(odd)?;
    Ok((stsd.to_vec(), media, edit(path).map_or(0.0, |e| e.start)))
}

/// Paquets qui couvrent `from..to`, avec `lead` paquets d'avance. Renvoie aussi le temps du premier.
fn packets(path: &Path, from: u64, to: u64, lead: usize) -> Result<(Vec<Sample>, u64)> {
    let mut format = decode::demux(Box::new(File::open(path)?), Some("m4a"))?;
    let id = format.default_track(TrackType::Audio).ok_or_else(odd)?.id;
    let (mut list, mut first) = (Vec::new(), 0);
    let mut ahead: std::collections::VecDeque<(u64, Sample)> = Default::default();
    while let Ok(Some(p)) = format.next_packet() {
        if p.track_id != id {
            continue;
        }
        let start = p.pts.get().max(0) as u64;
        let length = u32::try_from(p.dur.get()).map_err(|_| odd())?;
        if start >= to {
            break;
        }
        ahead.push_back((start, Sample { data: p.data.into(), length }));
        if start + u64::from(length) > from {
            if list.is_empty() {
                first = ahead[0].0;
            }
            list.extend(ahead.drain(..).map(|a| a.1));
        } else if ahead.len() > lead {
            ahead.pop_front();
        }
    }
    if list.is_empty() { Err(CoreError::Invalid("l'extrait est vide".into())) } else { Ok((list, first)) }
}

/// Copie les paquets AAC. Les bornes exactes vont dans la liste de montage.
pub fn aac(path: &Path, span: &Span, out: &Path) -> Result<()> {
    let (stsd, rate, shift) = describe(path)?;
    let at = |secs: f64| ((secs + shift) * f64::from(rate)).round() as u64;
    let (from, to) = (at(span.start), at(span.end));
    let (list, first) = packets(path, from, to, 2)?;
    let end = first + list.iter().map(|s| u64::from(s.length)).sum::<u64>();
    mux(out, &stsd, rate, &list, from - first, to.min(end) - from)
}

/// Paquet ALAC sans compression, de n'importe quelle longueur.
fn plain_alac(samples: &[i32], channels: usize, bits: u32) -> Vec<u8> {
    let mut b = Bits::default();
    b.put(if channels == 2 { 1 } else { 0 }, 3);
    b.put(0, 4 + 12);
    // Longueur écrite dans le paquet, son non compressé.
    b.put(0b1001, 4);
    b.put((samples.len() / channels) as u32, 32);
    for s in samples {
        b.put(pcm::narrow(*s, bits) as u32, bits);
    }
    b.put(7, 3);
    b.align();
    b.bytes
}

/// ALAC : les paquets entiers sont copiés ; ceux que les bornes ou un fondu entament sont réécrits
/// sans compression. Les échantillons restent ceux d'origine.
pub fn alac(path: &Path, span: &Span, out: &Path) -> Result<()> {
    let (mut stsd, rate, shift) = describe(path)?;
    // Réglages du codec, après l'étiquette « alac » de la description.
    let cookie = stsd.windows(4).rposition(|w| w == b"alac").ok_or_else(odd)? + 8;
    let (bits, channels) = match (stsd.get(cookie + 5), stsd.get(cookie + 9)) {
        (Some(b @ (16 | 20 | 24 | 32)), Some(c @ (1 | 2))) => (u32::from(*b), usize::from(*c)),
        _ => return Err(odd()),
    };
    let (from, to) = span.frames(rate);
    let offset = (shift * f64::from(rate)).round() as u64;
    let (from, to) = (from + offset, to + offset);
    let (mut list, first) = packets(path, from, to, 0)?;
    let fade = Fade::new(span, rate);
    let mut at = first;
    let mut largest = 0;
    for s in &mut list {
        let (a, b) = (at, at + u64::from(s.length));
        at = b;
        let (x, y) = (a.max(from), b.min(to));
        if (x, y) != (a, b) || fade.touches(x - from, y - x) {
            let secs = |f: u64| (f - offset) as f64 / f64::from(rate);
            let part = Span { start: secs(x), end: secs(y), ..Default::default() };
            let mut samples = Vec::new();
            pcm::read(path, &part, &mut |_, _, block| {
                samples.extend_from_slice(block);
                Ok(())
            })?;
            fade.apply(&mut samples, channels, x - from);
            s.length = (samples.len() / channels) as u32;
            s.data = plain_alac(&samples, channels, bits);
        }
        largest = largest.max(s.data.len() as u32);
    }
    // Plus gros paquet annoncé au décodeur.
    if let Some(m) = stsd.get_mut(cookie + 12..cookie + 16) {
        m.copy_from_slice(&largest.to_be_bytes());
    }
    let length = list.iter().map(|s| u64::from(s.length)).sum();
    mux(out, &stsd, rate, &list, 0, length)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broken_boxes_are_ignored() {
        assert_eq!(boxes(&[0, 0, 0, 200, b'a', b'b', b'c', b'd', 1]).count(), 0);
        assert_eq!(boxes(&[0, 0, 0, 4, b'a', b'b', b'c', b'd', 1]).count(), 0);
        let mut f = std::io::Cursor::new(vec![0, 0, 0, 1, b'm', b'o', b'o', b'v', 0]);
        assert!(moov(&mut f).is_none());
        // Une taille sur 64 bits qui ramènerait au début du fichier : la lecture tournerait sans fin.
        let mut b = vec![0, 0, 0, 32, b'f', b't', b'y', b'p'];
        b.resize(32, 0);
        b.extend([0, 0, 0, 1, b'f', b'r', b'e', b'e']);
        b.extend((u64::MAX - 31).to_be_bytes());
        b.resize(200, 0);
        assert!(moov(&mut std::io::Cursor::new(b)).is_none());
    }
}
