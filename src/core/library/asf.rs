//! Tags des fichiers WMA (conteneur ASF), en lecture seule.

use super::tags::FileTags;
use std::fs::File;
use std::io::Read;
use std::path::Path;

const HEADER: [u8; 4] = [0x30, 0x26, 0xB2, 0x75];
const CONTENT: [u8; 4] = [0x33, 0x26, 0xB2, 0x75];
const EXTENDED: [u8; 4] = [0x40, 0xA4, 0xD0, 0xD2];

fn u16_at(b: &[u8], i: usize) -> usize {
    b.get(i..i + 2).map_or(0, |s| usize::from(s[0]) | usize::from(s[1]) << 8)
}

fn text(b: &[u8]) -> String {
    let units: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    String::from_utf16_lossy(&units).trim_matches(['\0', ' ']).to_string()
}

pub fn read(path: &Path) -> Option<FileTags> {
    let mut file = File::open(path).ok()?;
    let mut head = [0u8; 30];
    file.read_exact(&mut head).ok()?;
    if head[..4] != HEADER {
        return None;
    }
    let size = u64::from_le_bytes(*head[16..].first_chunk::<8>()?).min(32 << 20) as usize;
    let mut body = vec![0u8; size.saturating_sub(30)];
    file.read_exact(&mut body).ok()?;
    Some(parse(&body))
}

fn parse(body: &[u8]) -> FileTags {
    let mut t = FileTags::default();
    let mut i = 0;
    while let Some(h) = body.get(i..i + 24) {
        let size = h[16..].first_chunk::<8>().map_or(0, |a| u64::from_le_bytes(*a)) as usize;
        if size < 24 {
            break;
        }
        let end = i.saturating_add(size).min(body.len());
        let data = &body[i + 24..end];
        if h[..4] == CONTENT {
            let (a, b) = (u16_at(data, 0), u16_at(data, 2));
            t.title = data.get(10..10 + a).map(text).unwrap_or_default();
            t.artist = data.get(10 + a..10 + a + b).map(text).unwrap_or_default();
        } else if h[..4] == EXTENDED {
            extended(data, &mut t);
        }
        i = end;
    }
    t
}

fn extended(data: &[u8], t: &mut FileTags) {
    let mut p = 2;
    for _ in 0..u16_at(data, 0) {
        let n = u16_at(data, p);
        let name = data.get(p + 2..p + 2 + n).map(text).unwrap_or_default();
        p += 2 + n;
        let (kind, len) = (u16_at(data, p), u16_at(data, p + 2));
        let Some(value) = data.get(p + 4..p + 4 + len) else { return };
        p += 4 + len;
        let string = || match kind {
            0 => text(value),
            _ => value.first_chunk::<4>().map_or(0, |b| u32::from_le_bytes(*b)).to_string(),
        };
        let number = || string().split('/').next().and_then(|s| s.trim().parse::<u32>().ok());
        match name.as_str() {
            "WM/AlbumTitle" => t.album = string(),
            "WM/AlbumArtist" => t.album_artist = string(),
            "WM/Genre" => t.genre = string(),
            "WM/Year" => t.year = string().get(..4).and_then(|y| y.parse().ok()),
            "WM/TrackNumber" => t.track_no = number(),
            "WM/PartOfSet" => t.disc_no = number(),
            "WM/Picture" if value.len() > 5 => {
                // Type, taille, puis deux chaînes terminées par un zéro, puis l'image.
                let size = value[1..].first_chunk::<4>().map_or(0, |b| u32::from_le_bytes(*b));
                t.cover = value.len().checked_sub(size as usize).map(|s| value[s..].to_vec());
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> Vec<u8> {
        s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
    }

    #[test]
    fn reads_wma_descriptions_and_survives_garbage() {
        let (title, artist) = (w("Aube"), w("Nora"));
        let mut c = Vec::new();
        for n in [title.len(), artist.len(), 0, 0, 0] {
            c.extend((n as u16).to_le_bytes());
        }
        c.extend([title, artist].concat());
        let mut e = 1u16.to_le_bytes().to_vec();
        let (n, v) = (w("WM/TrackNumber"), w("7/12"));
        e.extend((n.len() as u16).to_le_bytes());
        e.extend(n);
        e.extend([0, 0]);
        e.extend((v.len() as u16).to_le_bytes());
        e.extend(v);
        let mut body = Vec::new();
        for (id, d) in [(CONTENT, c), (EXTENDED, e)] {
            body.extend(id);
            body.extend([0; 12]);
            body.extend((d.len() as u64 + 24).to_le_bytes());
            body.extend(d);
        }
        let t = parse(&body);
        assert_eq!((t.title.as_str(), t.artist.as_str(), t.track_no), ("Aube", "Nora", Some(7)));
        for cut in 0..body.len() {
            let _ = parse(&body[..cut]);
        }
    }
}
