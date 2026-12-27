//! Ouverture de n'importe quel fichier audio : symphonia d'abord, puis les décodeurs dédiés.

use super::export::mp4;
use super::{Source, SourceInfo, dsd, mf, midi};
use crate::{CoreError, Result};
use std::fs::File;
use std::io::BufReader;
use std::ops::Range;
use std::path::Path;
use std::sync::OnceLock;
use symphonia::core::audio::GenericAudioBufferRef;
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::{Time, TimeBase};

/// Extensions proposées à l'analyse des dossiers et aux boîtes de dialogue.
pub const EXTENSIONS: &[&str] = &[
    "mp3", "flac", "m4a", "m4b", "mp4", "aac", "alac", "wav", "wave", "aif", "aiff", "aifc", "ogg", "oga",
    "opus", "wma", "asf", "ape", "dsf", "dff", "mid", "midi", "caf", "mka", "mp2", "mp1",
];

pub fn is_audio(path: &Path) -> bool {
    extension(path).is_some_and(|e| EXTENSIONS.contains(&e.as_str()))
}

pub fn extension(path: &Path) -> Option<String> {
    path.extension().map(|e| e.to_string_lossy().to_lowercase())
}

#[derive(Debug, Clone, Copy, Default)]
pub struct OpenOptions {
    /// Transporter le DSD tel quel (DoP) au lieu de le convertir en PCM.
    pub dop: bool,
}

/// Exécute un décodage. Un fichier abîmé qui met un décodeur en défaut donne une erreur, au lieu
/// d'arrêter le fil qui joue ou qui range la musique.
pub fn guarded<T>(f: impl FnOnce() -> Result<T>) -> Result<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f))
        .unwrap_or_else(|_| Err(CoreError::Decode("fichier abîmé".into())))
}

/// Source dont chaque appel est protégé, et dont la cadence est plausible.
struct Checked(Box<dyn Source>);

impl Source for Checked {
    fn info(&self) -> &SourceInfo {
        self.0.info()
    }
    fn read(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        guarded(|| self.0.read(out))
    }
    fn seek(&mut self, secs: f64) -> Result<()> {
        guarded(|| self.0.seek(secs))
    }
}

/// Du téléphone à la DSD transportée telle quelle. Une cadence absurde ferait réserver des gigaoctets.
const RATES: std::ops::RangeInclusive<u32> = 1_000..=1_600_000;

pub fn checked(source: Box<dyn Source>) -> Result<Box<dyn Source>> {
    if !RATES.contains(&source.info().sample_rate) {
        return Err(CoreError::Decode("fréquence impossible".into()));
    }
    Ok(Box::new(Checked(source)))
}

/// Ouvre un fichier avec le décodeur qui convient.
pub fn open(path: &Path, options: OpenOptions) -> Result<Box<dyn Source>> {
    guarded(|| checked(find(path, options)?))
}

fn find(path: &Path, options: OpenOptions) -> Result<Box<dyn Source>> {
    if !path.is_file() {
        return Err(CoreError::NotFound(path.to_path_buf()));
    }
    match extension(path).as_deref() {
        Some("dsf" | "dff") => Ok(Box::new(dsd::DsdSource::open(path, options.dop)?)),
        Some("mid" | "midi") => Ok(Box::new(midi::MidiSource::open(path)?)),
        Some("ape") => Ok(Box::new(ApeSource::open(path)?)),
        Some("wma" | "asf") => Ok(Box::new(mf::MfSource::open(path)?)),
        _ => {
            match SymphoniaSource::file(path) {
                Ok(s) => Ok(Box::new(s)),
                // Dernier recours : les codecs fournis par Windows (HE-AAC, AC-3…).
                Err(first) => match mf::MfSource::open(path) {
                    Ok(s) => Ok(Box::new(s)),
                    Err(_) => Err(first),
                },
            }
        }
    }
}

fn codecs() -> &'static CodecRegistry {
    static REGISTRY: OnceLock<CodecRegistry> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let mut registry = CodecRegistry::new();
        symphonia::default::register_enabled_codecs(&mut registry);
        registry.register_audio_decoder::<symphonia_adapter_libopus::OpusDecoder>();
        registry
    })
}

/// Ramène un bloc entrelacé de `channels` canaux à la stéréo.
pub fn push_stereo(input: &[f32], channels: usize, out: &mut Vec<f32>) {
    match channels {
        0 => {}
        1 => out.extend(input.iter().flat_map(|&s| [s, s])),
        2 => out.extend_from_slice(input),
        n => {
            // Ordre habituel : G, D, centre, basses, puis arrières par paires.
            const C: f32 = std::f32::consts::FRAC_1_SQRT_2;
            for f in input.chunks_exact(n) {
                let (mut l, mut r) = (f[0], f[1]);
                if n == 4 {
                    l += C * f[2];
                    r += C * f[3];
                } else {
                    l += C * f[2];
                    r += C * f[2];
                    for pair in f.get(4..).unwrap_or_default().chunks(2) {
                        l += C * pair[0];
                        r += C * pair.get(1).copied().unwrap_or(pair[0]);
                    }
                }
                out.extend([l * 0.5, r * 0.5]);
            }
        }
    }
}

/// Ouvre un conteneur sans décoder ce qu'il porte.
pub fn demux(media: Box<dyn MediaSource>, ext: Option<&str>) -> Result<Box<dyn FormatReader>> {
    let mut hint = Hint::new();
    if let Some(e) = ext {
        hint.with_extension(e);
    }
    let stream = MediaSourceStream::new(media, Default::default());
    symphonia::default::get_probe()
        .probe(&hint, stream, FormatOptions::default(), MetadataOptions::default())
        .map_err(|_| CoreError::UnsupportedFormat(ext.unwrap_or("inconnu").to_string()))
}

/// Son décodé pour rien avant une reprise, en secondes : Opus demande 80 ms.
const LEAD: f64 = 0.1;

/// Tous les formats pris en charge par symphonia, plus Opus.
pub struct SymphoniaSource {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    time_base: Option<TimeBase>,
    info: SourceInfo,
    scratch: Vec<f32>,
    /// Première trame voulue, d'après les temps du fichier : ce qui précède est jeté.
    wanted: i64,
    /// Trames à jeter au tout début.
    lead: u16,
    /// Un MP4 peut dire où le son commence et finit vraiment dans ses paquets, en secondes.
    edit: Option<mp4::Edit>,
    /// Trames encore à rendre avant la fin annoncée.
    left: Option<u64>,
}

impl SymphoniaSource {
    pub fn file(path: &Path) -> Result<Self> {
        let ext = extension(path);
        let mut s = Self::open(Box::new(File::open(path)?), ext.as_deref())?;
        if matches!(ext.as_deref(), Some("m4a" | "m4b" | "mp4" | "alac")) {
            s.edit = mp4::edit(path);
        }
        if let Some(e) = s.edit {
            s.info.duration = Some(e.length);
            s.seek(0.0)?;
        }
        Ok(s)
    }

    pub fn open(media: Box<dyn MediaSource>, ext: Option<&str>) -> Result<Self> {
        let decode_err = |e: SymError| CoreError::Decode(e.to_string());
        let format = demux(media, ext)?;
        let track = format
            .default_track(TrackType::Audio)
            .ok_or_else(|| CoreError::Decode("aucune piste audio".into()))?;
        let params = track
            .codec_params
            .as_ref()
            .and_then(|p| p.audio())
            .ok_or_else(|| CoreError::Decode("piste audio non décrite".into()))?
            .clone();
        let mut params = params;
        // Opus : ses temps comptent un début à jeter, que l'on retire ici plutôt que dans le décodeur,
        // qui n'en retire qu'un paquet.
        let mut lead = 0;
        if let Some(head) = params.extra_data.as_mut().filter(|d| d.starts_with(b"OpusHead"))
            && let Some(skip) = head.get_mut(10..12)
        {
            lead = u16::from_le_bytes([skip[0], skip[1]]);
            skip.fill(0);
        }
        let decoder =
            codecs().make_audio_decoder(&params, &AudioDecoderOptions::default()).map_err(decode_err)?;

        let codec = decoder.codec_info().short_name.to_string();
        let lossless = codec.starts_with("pcm") || matches!(codec.as_str(), "flac" | "alac");
        let sample_rate = params.sample_rate.unwrap_or(44_100);
        let duration = match (track.num_frames, track.time_base, track.duration) {
            (_, Some(tb), Some(d)) => tb.calc_duration(d).map(|t| t.as_secs_f64()),
            (Some(n), _, _) => Some(n as f64 / f64::from(sample_rate)),
            _ => None,
        };
        let info = SourceInfo {
            codec: display_codec(&codec, ext),
            sample_rate,
            channels: params.channels.as_ref().map_or(2, |c| c.count() as u16),
            bits: params.bits_per_sample.or(params.bits_per_coded_sample),
            duration,
            lossless,
            dop: false,
        };
        Ok(Self {
            track_id: track.id,
            time_base: track.time_base,
            format,
            decoder,
            info,
            scratch: Vec::new(),
            wanted: i64::from(lead),
            lead,
            edit: None,
            left: None,
        })
    }

    /// Décode le bloc suivant et le confie à `take`, avec les trames à garder.
    fn block(&mut self, take: &mut dyn FnMut(&GenericAudioBufferRef<'_>, Range<usize>)) -> Result<bool> {
        loop {
            if self.left == Some(0) {
                return Ok(false);
            }
            let packet = match self.format.next_packet() {
                Ok(Some(p)) => p,
                Ok(None) => return Ok(false),
                Err(SymError::ResetRequired) => {
                    self.decoder.reset();
                    return Ok(false);
                }
                Err(SymError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                    return Ok(false);
                }
                // Fin de fichier abîmée : on garde ce qui a déjà été lu.
                Err(e) => {
                    tracing::warn!("lecture interrompue : {e}");
                    return Ok(false);
                }
            };
            if packet.track_id != self.track_id {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(buf) => {
                    let rate = buf.spec().rate();
                    if rate != 0 && rate != self.info.sample_rate {
                        // HE-AAC : la vraie fréquence n'est connue qu'au premier bloc.
                        self.info.sample_rate = rate;
                    }
                    self.info.channels = buf.spec().channels().count() as u16;
                    // Le temps du paquet compte aussi le début que le décodeur a déjà retiré.
                    let first = packet.pts.get() + packet.trim_start.get() as i64;
                    let first = self.time_base.map_or(first, |tb| {
                        let secs = first as f64 * f64::from(tb.numer.get()) / f64::from(tb.denom.get());
                        (secs * f64::from(self.info.sample_rate)).round() as i64
                    });
                    let frames = buf.frames();
                    let start = usize::try_from(self.wanted.saturating_sub(first)).unwrap_or(0);
                    if start >= frames {
                        continue;
                    }
                    self.wanted = i64::MIN;
                    let keep = self.left.map_or(frames - start, |l| (frames - start).min(l as usize));
                    if let Some(l) = &mut self.left {
                        *l -= keep as u64;
                    }
                    take(&buf, start..start + keep);
                    return Ok(true);
                }
                Err(SymError::DecodeError(e)) => tracing::debug!("bloc illisible ignoré : {e}"),
                Err(e) => return Err(CoreError::Decode(e.to_string())),
            }
        }
    }

    /// Bloc suivant dans les canaux d'origine, en entiers sur 32 bits. Sans perte jusqu'à 32 bits.
    pub fn read_ints(&mut self, out: &mut Vec<i32>) -> Result<bool> {
        let mut all = Vec::new();
        self.block(&mut |buf, keep| {
            let channels = buf.spec().channels().count();
            buf.copy_to_vec_interleaved(&mut all);
            out.extend_from_slice(&all[keep.start * channels..keep.end * channels]);
        })
    }
}

fn display_codec(name: &str, ext: Option<&str>) -> String {
    if name.starts_with("pcm") {
        return match ext {
            Some("aif" | "aiff" | "aifc") => "AIFF".into(),
            _ => "WAV".into(),
        };
    }
    match name {
        "vorbis" => "Ogg Vorbis".into(),
        "opus" => "Opus".into(),
        other => other.to_uppercase(),
    }
}

impl Source for SymphoniaSource {
    fn info(&self) -> &SourceInfo {
        &self.info
    }

    fn read(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        let mut all = std::mem::take(&mut self.scratch);
        let more = self.block(&mut |buf, keep| {
            let channels = buf.spec().channels().count();
            all.resize(buf.samples_interleaved(), 0.0);
            buf.copy_to_slice_interleaved(&mut all);
            push_stereo(&all[keep.start * channels..keep.end * channels], channels, out);
        });
        self.scratch = all;
        more
    }

    fn seek(&mut self, secs: f64) -> Result<()> {
        let secs = secs.max(0.0);
        let rate = f64::from(self.info.sample_rate);
        self.left = self.edit.map(|e| ((e.length - secs).max(0.0) * rate).round() as u64);
        let secs = secs + self.edit.map_or(0.0, |e| e.start);
        // Un codec avec perte s'appuie sur les blocs d'avant : on part un peu plus tôt.
        let from = (secs - if self.info.lossless { 0.0 } else { LEAD }).max(0.0);
        let time = Time::try_from_secs_f64(from)
            .ok_or_else(|| CoreError::Invalid("position hors limites".into()))?;
        let to = SeekTo::Time { time, track_id: Some(self.track_id) };
        self.format.seek(SeekMode::Accurate, to).map_err(|e| CoreError::Decode(e.to_string()))?;
        self.decoder.reset();
        self.wanted = (secs * rate).round() as i64 + i64::from(self.lead);
        Ok(())
    }
}

/// Monkey's Audio.
pub struct ApeSource {
    decoder: ape_decoder::ApeDecoder<BufReader<File>>,
    info: SourceInfo,
    frame: u32,
    skip: usize,
}

impl ApeSource {
    pub fn open(path: &Path) -> Result<Self> {
        let err = |e: ape_decoder::ApeError| CoreError::Decode(e.to_string());
        let decoder = ape_decoder::ApeDecoder::new(BufReader::new(File::open(path)?)).map_err(err)?;
        let i = decoder.info();
        let info = SourceInfo {
            codec: "APE".into(),
            sample_rate: i.sample_rate,
            channels: i.channels,
            bits: Some(u32::from(i.bits_per_sample)),
            duration: Some(i.total_samples as f64 / f64::from(i.sample_rate.max(1))),
            lossless: true,
            dop: false,
        };
        Ok(Self { decoder, info, frame: 0, skip: 0 })
    }
}

/// Convertit des octets PCM petit-boutistes en f32.
pub fn pcm_to_f32(bytes: &[u8], bits: u32) -> Vec<f32> {
    match bits {
        8 => bytes.iter().map(|&b| (f32::from(b) - 128.0) / 128.0).collect(),
        16 => bytes.as_chunks::<2>().0.iter().map(|b| f32::from(i16::from_le_bytes(*b)) / 32_768.0).collect(),
        24 => bytes
            .as_chunks::<3>()
            .0
            .iter()
            .map(|b| (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8_388_608.0)
            .collect(),
        _ => {
            bytes.as_chunks::<4>().0.iter().map(|b| i32::from_le_bytes(*b) as f32 / 2_147_483_648.0).collect()
        }
    }
}

impl Source for ApeSource {
    fn info(&self) -> &SourceInfo {
        &self.info
    }

    fn read(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        if self.frame >= self.decoder.total_frames() {
            return Ok(false);
        }
        let bytes = self.decoder.decode_frame(self.frame).map_err(|e| CoreError::Decode(e.to_string()))?;
        self.frame += 1;
        let samples = pcm_to_f32(&bytes, self.info.bits.unwrap_or(16));
        let channels = usize::from(self.info.channels.max(1));
        let start = (self.skip * channels).min(samples.len());
        self.skip = 0;
        push_stereo(&samples[start..], channels, out);
        Ok(true)
    }

    fn seek(&mut self, secs: f64) -> Result<()> {
        let sample = (secs.max(0.0) * f64::from(self.info.sample_rate)) as u64;
        let total = (self.info.duration.unwrap_or(0.0) * f64::from(self.info.sample_rate)) as u64;
        if sample >= total {
            self.frame = self.decoder.total_frames();
            return Ok(());
        }
        let pos = self.decoder.seek(sample).map_err(|e| CoreError::Decode(e.to_string()))?;
        self.frame = pos.frame_index;
        self.skip = pos.skip_samples as usize;
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn an_absurd_rate_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let p = sine_wav(d.path(), "a.wav", 44_100, 0.2, 440.0);
        let mut b = std::fs::read(&p).unwrap();
        for (rate, ok) in [(4_294_967_291u32, false), (12, false), (768_000, true)] {
            b[24..28].copy_from_slice(&rate.to_le_bytes());
            std::fs::write(&p, &b).unwrap();
            assert_eq!(open(&p, OpenOptions::default()).is_ok(), ok, "{rate}");
        }
    }

    #[test]
    fn a_failing_decoder_gives_an_error() {
        struct Bad(SourceInfo);
        impl Source for Bad {
            fn info(&self) -> &SourceInfo {
                &self.0
            }
            fn read(&mut self, _: &mut Vec<f32>) -> Result<bool> {
                panic!("décodeur en défaut")
            }
            fn seek(&mut self, _: f64) -> Result<()> {
                Ok(())
            }
        }
        let info = SourceInfo { sample_rate: 44_100, ..Default::default() };
        let mut s = checked(Box::new(Bad(info))).unwrap();
        assert!(s.read(&mut Vec::new()).is_err() && s.seek(1.0).is_ok());
    }

    #[test]
    fn a_disguised_playlist_reaches_nothing() {
        let d = tempfile::tempdir().unwrap();
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        server.set_nonblocking(true).unwrap();
        let at = server.local_addr().unwrap();
        for ext in ["mp3", "wma", "asf", "m4a", "aac"] {
            for text in [
                format!("#EXTM3U\n#EXT-X-TARGETDURATION:5\n#EXTINF:5,\nhttp://{at}/a.ts\n"),
                format!("<asx version=\"3\"><entry><ref href=\"http://{at}/a.wma\"/></entry></asx>"),
            ] {
                let p = d.path().join(format!("a.{ext}"));
                std::fs::write(&p, text).unwrap();
                assert!(open(&p, OpenOptions::default()).is_err());
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(server.accept().is_err(), "une adresse a été appelée");
    }

    /// Écrit une sinusoïde WAV 16 bits et renvoie son chemin.
    pub fn sine_wav(dir: &Path, name: &str, rate: u32, secs: f64, freq: f64) -> std::path::PathBuf {
        let path = dir.join(name);
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(&path, spec).unwrap();
        for i in 0..(f64::from(rate) * secs) as usize {
            let v = (i as f64 / f64::from(rate) * freq * std::f64::consts::TAU).sin() * 0.5;
            let s = (v * 32_767.0) as i16;
            w.write_sample(s).unwrap();
            w.write_sample(s).unwrap();
        }
        w.finalize().unwrap();
        path
    }

    #[test]
    fn wav_length_and_exact_seek() {
        let dir = tempfile::tempdir().unwrap();
        let path = sine_wav(dir.path(), "a.wav", 44_100, 1.0, 440.0);
        let mut all = Vec::new();
        let mut s = open(&path, OpenOptions::default()).unwrap();
        assert_eq!(s.info().codec, "WAV");
        assert!((s.info().duration.unwrap() - 1.0).abs() < 1e-6);
        while s.read(&mut all).unwrap() {}
        assert_eq!(all.len(), 44_100 * 2);

        s.seek(0.5).unwrap();
        let mut tail = Vec::new();
        while s.read(&mut tail).unwrap() {}
        assert_eq!(tail.len(), 22_050 * 2);
        assert_eq!(tail[..100], all[22_050 * 2..22_050 * 2 + 100]);
    }

    #[test]
    fn missing_and_garbage_files_are_errors() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(
            open(&dir.path().join("absent.mp3"), OpenOptions::default()),
            Err(CoreError::NotFound(_))
        ));
        let bad = dir.path().join("faux.flac");
        std::fs::write(&bad, b"pas du son").unwrap();
        assert!(open(&bad, OpenOptions::default()).is_err());
    }

    #[test]
    fn downmix_keeps_stereo_and_folds_surround() {
        let mut out = Vec::new();
        push_stereo(&[0.1, 0.2], 2, &mut out);
        push_stereo(&[0.5], 1, &mut out);
        assert_eq!(out, [0.1, 0.2, 0.5, 0.5]);
        out.clear();
        push_stereo(&[0.0, 0.0, 1.0, 0.0, 0.0, 0.0], 6, &mut out);
        assert!((out[0] - out[1]).abs() < 1e-6 && out[0] > 0.3);
    }

    #[test]
    fn pcm_conversions() {
        assert_eq!(pcm_to_f32(&[0, 0x80], 16), [-1.0]);
        assert_eq!(pcm_to_f32(&[0, 0, 0x40], 24), [0.5]);
        assert_eq!(pcm_to_f32(&[128], 8), [0.0]);
    }
}
