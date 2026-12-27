//! DSD : fichiers DSF et DFF, convertis en PCM ou transportés en DoP.

use super::{Source, SourceInfo};
use crate::{CoreError, Result};
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

/// Trames PCM produites à chaque lecture.
const CHUNK: usize = 2048;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Layout {
    /// DSF : blocs de N octets par canal, bit de poids faible en premier.
    Planar(usize),
    /// DFF : octets entrelacés, bit de poids fort en premier.
    Interleaved,
}

pub struct DsdSource {
    file: BufReader<File>,
    info: SourceInfo,
    layout: Layout,
    data_start: u64,
    /// Octets utiles par canal.
    bytes_per_channel: u64,
    /// Position de lecture, en octets par canal.
    pos: u64,
    pending: Vec<Vec<u8>>,
    channels: usize,
    dsd_rate: u32,
    decimator: Option<Decimator>,
    marker: bool,
}

fn u32le(b: &[u8]) -> u32 {
    b.first_chunk::<4>().map_or(0, |a| u32::from_le_bytes(*a))
}
fn u64le(b: &[u8]) -> u64 {
    b.first_chunk::<8>().map_or(0, |a| u64::from_le_bytes(*a))
}
fn u64be(b: &[u8]) -> u64 {
    b.first_chunk::<8>().map_or(0, |a| u64::from_be_bytes(*a))
}

struct Header {
    channels: usize,
    rate: u32,
    layout: Layout,
    data_start: u64,
    bytes_per_channel: u64,
}

fn read_dsf(f: &mut BufReader<File>) -> Result<Header> {
    let mut h = [0u8; 28 + 52 + 12];
    f.read_exact(&mut h)?;
    if &h[28..32] != b"fmt " || &h[80..84] != b"data" {
        return Err(CoreError::Decode("en-tête DSF incomplet".into()));
    }
    let fmt = &h[28..80];
    let samples = u64le(&fmt[36..]);
    Ok(Header {
        channels: u32le(&fmt[24..]) as usize,
        rate: u32le(&fmt[28..]),
        layout: Layout::Planar(u32le(&fmt[44..]).max(1) as usize),
        data_start: 92,
        bytes_per_channel: samples / 8,
    })
}

fn read_dff(f: &mut BufReader<File>) -> Result<Header> {
    let (mut channels, mut rate) = (2usize, 2_822_400u32);
    f.seek(SeekFrom::Start(16))?;
    let mut head = [0u8; 12];
    while f.read_exact(&mut head).is_ok() {
        let size = u64be(&head[4..]);
        let start = f.stream_position()?;
        match &head[..4] {
            b"PROP" => {
                let mut body = vec![0u8; size.min(1 << 20) as usize];
                f.read_exact(&mut body)?;
                let mut i = 4;
                while i + 12 <= body.len() {
                    let len = u64be(&body[i + 4..]) as usize;
                    let data = body.get(i + 12..).unwrap_or_default();
                    match &body[i..i + 4] {
                        b"FS  " if data.len() >= 4 => {
                            rate = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
                        }
                        b"CHNL" if data.len() >= 2 => {
                            channels = usize::from(u16::from_be_bytes([data[0], data[1]]));
                        }
                        b"CMPR" if !data.starts_with(b"DSD ") => {
                            return Err(CoreError::UnsupportedFormat("DFF compressé (DST)".into()));
                        }
                        _ => {}
                    }
                    i = i.saturating_add(12).saturating_add(len).saturating_add(len & 1);
                }
            }
            b"DSD " => {
                return Ok(Header {
                    channels,
                    rate,
                    layout: Layout::Interleaved,
                    data_start: start,
                    bytes_per_channel: size / channels.max(1) as u64,
                });
            }
            _ => {}
        }
        f.seek(SeekFrom::Start(start.saturating_add(size).saturating_add(size & 1)))?;
    }
    Err(CoreError::Decode("aucune donnée DSD".into()))
}

impl DsdSource {
    pub fn open(path: &Path, dop: bool) -> Result<Self> {
        let mut file = BufReader::with_capacity(1 << 17, File::open(path)?);
        let mut magic = [0u8; 4];
        file.read_exact(&mut magic)?;
        file.seek(SeekFrom::Start(0))?;
        let h = match &magic {
            b"DSD " => read_dsf(&mut file)?,
            b"FRM8" => read_dff(&mut file)?,
            _ => return Err(CoreError::UnsupportedFormat("DSD".into())),
        };
        let odd_block = matches!(h.layout, Layout::Planar(b) if b > 1 << 20);
        if h.channels == 0 || h.channels > 8 || h.rate < 1_000_000 || odd_block {
            return Err(CoreError::Decode("en-tête DSD incohérent".into()));
        }
        // DoP : 16 bits DSD par échantillon. PCM : on vise 176,4 ou 192 kHz.
        let ratio = if dop {
            16
        } else {
            h.rate / (h.rate / 2_822_400).max(1) / 176_400 * (h.rate / 2_822_400).max(1)
        };
        let ratio = ratio.max(8) / 8 * 8;
        let info = SourceInfo {
            codec: format!("DSD{}", h.rate / 44_100),
            sample_rate: h.rate / ratio,
            channels: h.channels as u16,
            bits: Some(1),
            duration: Some(h.bytes_per_channel as f64 * 8.0 / f64::from(h.rate)),
            lossless: true,
            dop,
        };
        let mut s = Self {
            file,
            info,
            layout: h.layout,
            data_start: h.data_start,
            bytes_per_channel: h.bytes_per_channel,
            pos: 0,
            pending: vec![Vec::new(); h.channels],
            channels: h.channels,
            dsd_rate: h.rate,
            decimator: (!dop).then(|| Decimator::new(h.rate, ratio as usize, h.channels)),
            marker: false,
        };
        s.file.seek(SeekFrom::Start(s.data_start))?;
        Ok(s)
    }

    /// Charge un bloc de plus par canal, bit de poids fort en premier.
    fn fill(&mut self) -> Result<bool> {
        let left = self.bytes_per_channel.saturating_sub(self.pos) as usize;
        if left == 0 {
            return Ok(false);
        }
        match self.layout {
            Layout::Planar(block) => {
                let offset = (self.pos % block as u64) as usize;
                let base = self.pos / block as u64 * (block * self.channels) as u64;
                let take = (block - offset).min(left);
                self.file.seek(SeekFrom::Start(self.data_start + base))?;
                // Tous les canaux ou aucun : un fichier coupé au milieu les laisserait inégaux.
                let mut buf = vec![0u8; block * self.channels];
                if self.file.read_exact(&mut buf).is_err() {
                    return Ok(false);
                }
                for (ch, part) in self.pending.iter_mut().zip(buf.chunks(block)) {
                    ch.extend(part[offset..offset + take].iter().map(|b| b.reverse_bits()));
                }
                self.pos += take as u64;
            }
            Layout::Interleaved => {
                let take = left.min(4096);
                let mut buf = vec![0u8; take * self.channels];
                if self.file.read_exact(&mut buf).is_err() {
                    return Ok(false);
                }
                for (c, ch) in self.pending.iter_mut().enumerate() {
                    ch.extend(buf.iter().skip(c).step_by(self.channels));
                }
                self.pos += take as u64;
            }
        }
        Ok(true)
    }
}

impl Source for DsdSource {
    fn info(&self) -> &SourceInfo {
        &self.info
    }

    fn read(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        let step = self.decimator.as_ref().map_or(2, |d| d.step);
        let need = CHUNK * step;
        while self.pending[0].len() < need {
            if !self.fill()? {
                break;
            }
        }
        let frames = (self.pending[0].len() / step).min(CHUNK);
        if frames == 0 {
            return Ok(false);
        }
        let mut frame_buf = vec![0f32; frames * self.channels];
        if let Some(d) = &mut self.decimator {
            for (c, bytes) in self.pending.iter_mut().enumerate() {
                d.process(c, &bytes[..frames * step], &mut frame_buf, self.channels);
                bytes.drain(..frames * step);
            }
            super::decode::push_stereo(&frame_buf, self.channels, out);
        } else {
            for i in 0..frames {
                let marker: u8 = if self.marker { 0xFA } else { 0x05 };
                self.marker = !self.marker;
                let word = |b: &[u8]| {
                    let v = i32::from_be_bytes([marker, b[i * 2], b[i * 2 + 1], 0]) >> 8;
                    v as f32 / 8_388_608.0
                };
                let l = word(&self.pending[0]);
                let r = self.pending.get(1).map_or(l, |b| word(b));
                out.extend([l, r]);
            }
            for ch in &mut self.pending {
                ch.drain(..frames * 2);
            }
        }
        Ok(true)
    }

    fn seek(&mut self, secs: f64) -> Result<()> {
        let byte = (secs.max(0.0) * f64::from(self.dsd_rate) / 8.0) as u64;
        self.pos = byte.min(self.bytes_per_channel);
        self.pending.iter_mut().for_each(Vec::clear);
        if let Some(d) = &mut self.decimator {
            d.reset();
        }
        if self.layout == Layout::Interleaved {
            let at = self.data_start + self.pos * self.channels as u64;
            self.file.seek(SeekFrom::Start(at))?;
        }
        Ok(())
    }
}

/// Filtre passe-bas et décimation par tables : un octet DSD = une lecture de table.
struct Decimator {
    /// Octets DSD consommés par échantillon produit.
    step: usize,
    tables: Vec<[f32; 256]>,
    history: Vec<Vec<u8>>,
}

/// Octet « silence » du DSD.
const SILENCE: u8 = 0x69;

impl Decimator {
    fn new(rate: u32, ratio: usize, channels: usize) -> Self {
        let bytes = ratio * 3;
        let taps = bytes * 8;
        let cutoff = 38_000.0 / f64::from(rate);
        let mid = (taps - 1) as f64 / 2.0;
        let mut h: Vec<f64> = (0..taps)
            .map(|i| {
                let x = i as f64 - mid;
                let sinc = (std::f64::consts::TAU * cutoff * x).sin() / (std::f64::consts::PI * x);
                let w = std::f64::consts::TAU * i as f64 / (taps - 1) as f64;
                sinc * (0.42 - 0.5 * w.cos() + 0.08 * (2.0 * w).cos())
            })
            .collect();
        // Le 0 dB du SACD correspond à 50 % de modulation : gain de 2.
        let norm = 2.0 / h.iter().sum::<f64>();
        h.iter_mut().for_each(|v| *v *= norm);
        let tables = h
            .as_chunks::<8>()
            .0
            .iter()
            .map(|c| {
                std::array::from_fn(|byte| {
                    c.iter()
                        .enumerate()
                        .map(|(bit, v)| if byte >> (7 - bit) & 1 == 1 { *v } else { -*v })
                        .sum::<f64>() as f32
                })
            })
            .collect();
        Self { step: ratio / 8, tables, history: vec![vec![SILENCE; bytes]; channels] }
    }

    fn reset(&mut self) {
        self.history.iter_mut().for_each(|h| h.fill(SILENCE));
    }

    fn process(&mut self, channel: usize, input: &[u8], out: &mut [f32], stride: usize) {
        let n = self.tables.len();
        let hist = &mut self.history[channel];
        hist.extend_from_slice(input);
        for (i, o) in out.iter_mut().skip(channel).step_by(stride).enumerate() {
            let window = &hist[(i + 1) * self.step..(i + 1) * self.step + n];
            *o = window.iter().zip(&self.tables).map(|(&b, t)| t[usize::from(b)]).sum();
        }
        let keep = hist.len() - n;
        hist.drain(..keep);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Modulateur sigma-delta du 2e ordre, pour fabriquer un vrai DSF.
    fn write_dsf(path: &Path, rate: u32, secs: f64, freq: f64, amp: f64) {
        let samples = (f64::from(rate) * secs) as usize / 32_768 * 32_768;
        let (mut i1, mut i2, mut bytes) = (0f64, 0f64, vec![0u8; samples / 8]);
        for n in 0..samples {
            let x = (n as f64 / f64::from(rate) * freq * std::f64::consts::TAU).sin() * amp;
            let y = if i2 >= 0.0 { 1.0 } else { -1.0 };
            i1 += x - y;
            i2 += i1 - 2.0 * y;
            if y > 0.0 {
                bytes[n / 8] |= 1 << (n % 8);
            }
        }
        let mut f = Vec::new();
        f.extend(b"DSD ");
        f.extend(28u64.to_le_bytes());
        f.extend([0u8; 16]);
        f.extend(b"fmt ");
        f.extend(52u64.to_le_bytes());
        for v in [1u32, 0, 2, 2, rate, 1] {
            f.extend(v.to_le_bytes());
        }
        f.extend((samples as u64).to_le_bytes());
        f.extend(4096u32.to_le_bytes());
        f.extend(0u32.to_le_bytes());
        f.extend(b"data");
        f.extend((12 + bytes.len() as u64 * 2).to_le_bytes());
        for block in bytes.chunks(4096) {
            f.extend(block);
            f.extend(block);
        }
        std::fs::write(path, f).unwrap();
    }

    #[test]
    fn dsf_decodes_to_the_original_sine() {
        let dir = tempfile::tempdir().unwrap();
        for rate in [2_822_400u32, 5_644_800] {
            let path = dir.path().join("t.dsf");
            write_dsf(&path, rate, 0.2, 1000.0, 0.25);
            let mut s = DsdSource::open(&path, false).unwrap();
            assert_eq!(s.info().sample_rate, 176_400);
            let mut out = Vec::new();
            while s.read(&mut out).unwrap() {}
            let body = &out[4000..out.len() - 4000];
            let peak = body.iter().fold(0f32, |m, v| m.max(v.abs()));
            assert!((peak - 0.5).abs() < 0.03, "crête {peak}");
        }
    }

    #[test]
    fn a_cut_file_ends_cleanly() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.dsf");
        write_dsf(&path, 2_822_400, 0.1, 1000.0, 0.25);
        let whole = std::fs::read(&path).unwrap();
        // Coupé juste après le bloc du premier canal, puis au milieu d'un bloc.
        for cut in [92 + 4096, 92 + 4096 * 3, 92 + 4096 * 5 + 100] {
            std::fs::write(&path, &whole[..cut]).unwrap();
            for dop in [false, true] {
                let mut s = DsdSource::open(&path, dop).unwrap();
                let mut out = Vec::new();
                while s.read(&mut out).unwrap() {}
                assert!(out.len() < 40_000);
            }
        }
    }

    #[test]
    fn dop_markers_alternate() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.dsf");
        write_dsf(&path, 2_822_400, 0.1, 1000.0, 0.25);
        let mut s = DsdSource::open(&path, true).unwrap();
        assert!(s.info().dop && s.info().sample_rate == 176_400);
        let mut out = Vec::new();
        s.read(&mut out).unwrap();
        let marker = |v: f32| ((v * 8_388_608.0) as i32 >> 16) as u8;
        assert_eq!(marker(out[0]), 0x05);
        assert_eq!(marker(out[2]), 0xFA);
        assert_eq!(marker(out[4]), 0x05);
    }
}
