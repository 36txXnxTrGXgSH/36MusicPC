//! Lecture et écriture des tags. L'écriture passe par une copie, jamais sur l'original.

use super::asf;
use crate::audio::decode::{self, OpenOptions};
use crate::{CoreError, Result};
use lofty::config::WriteOptions;
use lofty::file::{AudioFile, FileType, TaggedFileExt};
use lofty::picture::{Picture, PictureType};
use lofty::tag::{Accessor, ItemKey, Tag, TagExt};
use std::path::Path;

/// Tout ce que l'analyse retient d'un fichier.
#[derive(Debug, Clone, Default)]
pub struct FileTags {
    pub title: String,
    pub artist: String,
    pub album_artist: String,
    pub album: String,
    pub genre: String,
    pub year: Option<i32>,
    pub track_no: Option<u32>,
    pub disc_no: Option<u32>,
    pub duration: f64,
    pub codec: String,
    pub sample_rate: u32,
    pub bits: Option<u32>,
    pub bitrate: Option<u32>,
    pub lossless: bool,
    pub cover: Option<Vec<u8>>,
    pub gain_track: Option<f32>,
    pub gain_album: Option<f32>,
    pub peak: Option<f32>,
}

fn tag_err(e: impl std::fmt::Display) -> CoreError {
    CoreError::Tags(e.to_string())
}

/// « -6.48 dB » → −6.48.
fn parse_gain(s: &str) -> Option<f32> {
    s.trim().trim_end_matches(|c: char| c.is_alphabetic() || c == ' ').trim().parse().ok()
}

pub fn read(path: &Path) -> Result<FileTags> {
    let mut out = match lofty::read_from_path(path) {
        Ok(file) => {
            let mut t = from_lofty(&file);
            let p = file.properties();
            t.duration = p.duration().as_secs_f64();
            t.sample_rate = p.sample_rate().unwrap_or(0);
            t.bits = p.bit_depth().map(u32::from);
            t.bitrate = p.audio_bitrate();
            (t.codec, t.lossless) = codec_of(file.file_type(), path, t.bits);
            t
        }
        // WMA, DFF, MIDI… : tags ASF si possible, propriétés données par le décodeur.
        Err(_) => asf::read(path).unwrap_or_default(),
    };
    if out.sample_rate == 0 || out.duration <= 0.0 {
        let source = decode::open(path, OpenOptions::default())?;
        let i = source.info();
        out.duration = i.duration.unwrap_or(0.0);
        out.sample_rate = i.sample_rate;
        out.bits = i.bits;
        out.codec = i.codec.clone();
        out.lossless = i.lossless;
    }
    if out.title.is_empty() {
        guess_from_name(path, &mut out);
    }
    Ok(out)
}

/// Vrai si un des textes rangés dans le fichier contient `word`.
pub fn mentions(path: &Path, word: &str) -> bool {
    lofty::read_from_path(path).is_ok_and(|f| {
        let mut texts = f.tags().iter().flat_map(|t| t.items()).filter_map(|i| i.value().text());
        texts.any(|s| s.to_lowercase().contains(word))
    })
}

fn codec_of(ty: FileType, path: &Path, bits: Option<u32>) -> (String, bool) {
    let name = match ty {
        FileType::Flac => ("FLAC", true),
        FileType::Mpeg => ("MP3", false),
        FileType::Aac => ("AAC", false),
        FileType::Aiff => ("AIFF", true),
        FileType::Wav => ("WAV", true),
        FileType::Ape => ("APE", true),
        FileType::Opus => ("Opus", false),
        FileType::Vorbis => ("Ogg Vorbis", false),
        // Seul l'ALAC annonce une profondeur dans un MP4.
        FileType::Mp4 if bits.is_some_and(|b| b > 0) => ("ALAC", true),
        FileType::Mp4 => ("AAC", false),
        _ => {
            let ext = decode::extension(path).unwrap_or_default();
            return (ext.to_uppercase(), matches!(ext.as_str(), "dsf" | "dff"));
        }
    };
    (name.0.into(), name.1)
}

fn from_lofty(file: &impl TaggedFileExt) -> FileTags {
    let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) else {
        return FileTags::default();
    };
    let text = |k: ItemKey| tag.get_string(k).map(|s| s.trim().to_string()).unwrap_or_default();
    let clean = |s: Option<std::borrow::Cow<'_, str>>| {
        s.map(|s| s.trim().trim_end_matches('\0').to_string()).unwrap_or_default()
    };
    let gain = |k: ItemKey| tag.get_string(k).and_then(parse_gain);
    let year = tag
        .date()
        .map(|d| i32::from(d.year))
        .or_else(|| text(ItemKey::Year).get(..4).and_then(|y| y.parse().ok()))
        .filter(|y| *y > 0);
    let cover = file
        .tags()
        .iter()
        .find_map(|t| t.get_picture_type(PictureType::CoverFront))
        .or_else(|| file.tags().iter().find_map(|t| t.pictures().first()));
    FileTags {
        title: clean(tag.title()),
        artist: clean(tag.artist()),
        album_artist: text(ItemKey::AlbumArtist),
        album: clean(tag.album()),
        genre: clean(tag.genre()),
        year,
        track_no: tag.track().filter(|n| *n > 0),
        disc_no: tag.disk().filter(|n| *n > 0),
        cover: cover.map(|p| p.data().to_vec()),
        gain_track: gain(ItemKey::ReplayGainTrackGain),
        gain_album: gain(ItemKey::ReplayGainAlbumGain),
        peak: gain(ItemKey::ReplayGainTrackPeak),
        ..Default::default()
    }
}

/// Sans tag : « 03 - Artiste - Titre », « Artiste - Titre » ou « 03. Titre ».
fn guess_from_name(path: &Path, out: &mut FileTags) {
    let stem = path.file_stem().map(|s| s.to_string_lossy().replace('_', " ")).unwrap_or_default();
    let digits = stem.bytes().take_while(u8::is_ascii_digit).count();
    let mut rest = stem.as_str();
    if (1..=3).contains(&digits) {
        let after = rest[digits..].trim_start_matches([' ', '.', '-', ')']);
        if !after.is_empty() && after.len() < rest.len() - digits {
            out.track_no = out.track_no.or(rest[..digits].parse().ok());
            rest = after;
        }
    }
    match rest.split_once(" - ") {
        Some((artist, title)) if out.artist.is_empty() => {
            out.artist = artist.trim().into();
            out.title = title.trim().into();
        }
        _ => out.title = rest.trim().into(),
    }
}

/// Recopie les tags d'un fichier vers un autre, peut-être d'un autre format, avec un nouveau titre.
pub fn carry(from: &Path, to: &Path, title: &str) -> Result<()> {
    let source = lofty::read_from_path(from).ok();
    let mut file = lofty::read_from_path(to).map_err(tag_err)?;
    let kind = file.primary_tag_type();
    let mut tag = source
        .and_then(|s| s.primary_tag().or_else(|| s.first_tag()).cloned())
        .unwrap_or_else(|| Tag::new(kind));
    tag.re_map(kind);
    if tag.is_empty() {
        // Tags que lofty ne lit pas (WMA) : l'essentiel.
        let known = read(from).unwrap_or_default();
        for (key, v) in [
            (ItemKey::TrackArtist, known.artist),
            (ItemKey::AlbumTitle, known.album),
            (ItemKey::Genre, known.genre),
        ] {
            if !v.is_empty() {
                tag.insert_text(key, v);
            }
        }
    }
    // La durée notée est celle du morceau entier.
    tag.remove_key(ItemKey::Length);
    tag.set_title(title.to_string());
    file.clear();
    file.insert_tag(tag);
    file.save_to_path(to, WriteOptions::default()).map_err(tag_err)
}

/// Champs à modifier ; `None` laisse le tag tel quel, `Some(None)` l'efface.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TagEdit {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album_artist: Option<String>,
    pub album: Option<String>,
    pub genre: Option<String>,
    pub year: Option<Option<i32>>,
    pub track_no: Option<Option<u32>>,
    pub disc_no: Option<Option<u32>>,
    /// Image encodée (JPEG ou PNG), telle quelle.
    pub cover: Option<Vec<u8>>,
}

pub fn write(path: &Path, edit: &TagEdit) -> Result<()> {
    let mut file = lofty::read_from_path(path).map_err(tag_err)?;
    if file.primary_tag().is_none() {
        let kind = file.primary_tag_type();
        file.insert_tag(Tag::new(kind));
    }
    let tag = file.primary_tag_mut().ok_or_else(|| tag_err("format sans tags modifiables"))?;
    let set = |tag: &mut Tag, key: ItemKey, value: &Option<String>| {
        if let Some(v) = value {
            tag.remove_key(key);
            if !v.trim().is_empty() {
                tag.insert_text(key, v.trim().to_string());
            }
        }
    };
    set(tag, ItemKey::TrackTitle, &edit.title);
    set(tag, ItemKey::TrackArtist, &edit.artist);
    set(tag, ItemKey::AlbumArtist, &edit.album_artist);
    set(tag, ItemKey::AlbumTitle, &edit.album);
    set(tag, ItemKey::Genre, &edit.genre);
    if let Some(y) = edit.year {
        tag.remove_key(ItemKey::Year);
        tag.remove_date();
        if let Some(date) = y.and_then(|y| format!("{y:04}").parse().ok()) {
            tag.set_date(date);
        }
    }
    match edit.track_no {
        Some(Some(n)) => tag.set_track(n),
        Some(None) => tag.remove_track(),
        None => {}
    }
    match edit.disc_no {
        Some(Some(n)) => tag.set_disk(n),
        Some(None) => tag.remove_disk(),
        None => {}
    }
    if let Some(data) = &edit.cover {
        let mut pic = Picture::from_reader(&mut data.as_slice()).map_err(tag_err)?;
        pic.set_pic_type(PictureType::CoverFront);
        tag.remove_picture_type(PictureType::CoverFront);
        tag.push_picture(pic);
    }

    // On écrit dans une copie voisine, puis on remplace : une coupure ne peut rien abîmer.
    let ext = path.extension().unwrap_or_default().to_string_lossy();
    let tmp = path.with_extension(format!("36tmp.{ext}"));
    std::fs::copy(path, &tmp)?;
    let saved = file.save_to_path(&tmp, WriteOptions::default()).map_err(tag_err);
    let replaced = saved.and_then(|()| Ok(std::fs::rename(&tmp, path)?));
    if replaced.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    replaced
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::decode::tests::sine_wav;

    #[test]
    fn names_are_understood() {
        let guess = |n: &str| {
            let mut t = FileTags::default();
            guess_from_name(Path::new(n), &mut t);
            (t.track_no, t.artist, t.title)
        };
        assert_eq!(guess("03 - Nora - Aube.flac"), (Some(3), "Nora".into(), "Aube".into()));
        assert_eq!(guess("07. Brume.mp3"), (Some(7), String::new(), "Brume".into()));
        assert_eq!(guess("1999.mp3"), (None, String::new(), "1999".into()));
        assert_eq!(parse_gain("-6.48 dB"), Some(-6.48));
    }

    #[test]
    fn write_then_read_and_audio_is_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let p = sine_wav(dir.path(), "x.wav", 44_100, 0.5, 440.0);
        let samples = |p: &Path| {
            let mut s = decode::open(p, OpenOptions::default()).unwrap();
            let mut v = Vec::new();
            while s.read(&mut v).unwrap() {}
            v
        };
        let before = samples(&p);
        let mut img = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(4, 4).write_to(&mut img, image::ImageFormat::Png).unwrap();
        let edit = TagEdit {
            title: Some("Été".into()),
            year: Some(Some(1984)),
            track_no: Some(Some(4)),
            cover: Some(img.into_inner()),
            ..Default::default()
        };
        write(&p, &edit).unwrap();
        let t = read(&p).unwrap();
        assert_eq!((t.title.as_str(), t.year, t.track_no), ("Été", Some(1984), Some(4)));
        assert!(mentions(&p, "été") && !mentions(&p, "[as-steep]"));
        assert!(t.cover.is_some());
        assert_eq!(samples(&p), before);
        write(&p, &TagEdit { track_no: Some(None), ..Default::default() }).unwrap();
        let t = read(&p).unwrap();
        assert_eq!((t.title.as_str(), t.track_no), ("Été", None));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
