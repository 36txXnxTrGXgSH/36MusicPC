//! Encodeur FLAC. Prédiction linéaire et codage de Rice, bloc par bloc : la mémoire occupée ne
//! dépend pas de la durée.

use super::bits::Bits;
use super::{Span, pcm};
use crate::Result;
use crate::audio::SourceInfo;
use md5::{Digest, Md5};
use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::Path;

const BLOCK: usize = 4096;
/// Blocs encodés ensemble, un par fil.
const TEAM: usize = 4;
/// Longueur de la prédiction linéaire.
const ORDER: usize = 10;
/// Bits de chaque coefficient.
const PRECISION: u32 = 14;

/// Reste d'une prédiction et son codage.
struct Coded {
    residual: Vec<i32>,
    order: usize,
    /// Coefficients et décalage ; vide pour une prédiction fixe.
    lpc: Option<(Vec<i32>, u32)>,
    params: Vec<u32>,
    bits: u64,
}

/// Coût de Rice d'une partie, avec son meilleur paramètre.
fn rice(part: &[u32]) -> (u32, u64) {
    let sum: u64 = part.iter().map(|v| u64::from(*v)).sum();
    let mean = sum / part.len().max(1) as u64;
    let guess = 63 - (mean | 1).leading_zeros();
    let cost =
        |k: u32| part.len() as u64 * u64::from(k + 1) + part.iter().map(|v| u64::from(*v >> k)).sum::<u64>();
    let near = guess.saturating_sub(1)..=(guess + 1).min(30);
    near.map(|k| (k, cost(k))).min_by_key(|x| x.1).unwrap_or((0, u64::MAX))
}

/// Découpe le reste en parties et choisit leur nombre.
fn partition(residual: &[i32], order: usize) -> (Vec<u32>, u64) {
    let folded: Vec<u32> = residual.iter().map(|v| (v << 1 ^ v >> 31) as u32).collect();
    let block = residual.len() + order;
    let mut best = (Vec::new(), u64::MAX);
    for p in 0..=6 {
        let size = block >> p;
        if !block.is_multiple_of(1 << p) || size <= order {
            break;
        }
        let (mut params, mut bits, mut at) = (Vec::with_capacity(1 << p), 0, 0);
        for i in 0..1usize << p {
            let end = (i + 1) * size - order;
            let (k, cost) = rice(&folded[at..end]);
            params.push(k);
            bits += cost;
            at = end;
        }
        bits += params.len() as u64 * if params.iter().any(|k| *k > 14) { 5 } else { 4 };
        if bits < best.1 {
            best = (params, bits);
        }
    }
    best
}

/// Prédiction par différences successives : la meilleure des cinq.
fn fixed(x: &[i32], bits: u32) -> Option<Coded> {
    let mut diff: Vec<i64> = x.iter().map(|v| i64::from(*v)).collect();
    let mut best: Option<(u64, usize, Vec<i64>)> = None;
    for order in 0..=4.min(x.len() - 1) {
        if order > 0 {
            for i in (1..diff.len()).rev() {
                diff[i] -= diff[i - 1];
            }
            diff.remove(0);
        }
        let sum = diff.iter().map(|v| v.unsigned_abs()).sum::<u64>() / diff.len() as u64;
        if best.as_ref().is_none_or(|b| sum < b.0) {
            best = Some((sum, order, diff.clone()));
        }
    }
    let (_, order, diff) = best?;
    let residual: Option<Vec<i32>> = diff.into_iter().map(small).collect();
    let residual = residual?;
    let (params, cost) = partition(&residual, order);
    Some(Coded { residual, order, lpc: None, params, bits: cost + order as u64 * u64::from(bits) })
}

/// Un reste doit tenir sur 31 bits une fois replié.
fn small(v: i64) -> Option<i32> {
    i32::try_from(v).ok().filter(|v| v.unsigned_abs() < 1 << 30)
}

/// Coefficients de prédiction, par autocorrélation puis récurrence de Levinson.
fn linear(x: &[i32], bits: u32) -> Option<Coded> {
    let n = x.len();
    if n < ORDER * 4 {
        return None;
    }
    let edge = (n / 4) as f64;
    let shaped: Vec<f64> = x
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let near = ((i as f64 + 0.5).min((n - i) as f64 - 0.5) / edge).min(1.0);
            f64::from(*v) * (0.5 - 0.5 * (near * std::f64::consts::PI).cos())
        })
        .collect();
    let auto = |lag: usize| shaped[lag..].iter().zip(&shaped).map(|(a, b)| a * b).sum::<f64>();
    let r: Vec<f64> = (0..=ORDER).map(auto).collect();
    if r[0] <= 0.0 {
        return None;
    }
    let (mut a, mut error) = ([0f64; ORDER], r[0] * (1.0 + 1e-9));
    for i in 0..ORDER {
        let k = (r[i + 1] - (0..i).map(|j| a[j] * r[i - j]).sum::<f64>()) / error;
        let old = a;
        a[i] = k;
        (0..i).for_each(|j| a[j] = old[j] - k * old[i - 1 - j]);
        error *= 1.0 - k * k;
        if error <= 0.0 {
            return None;
        }
    }
    let top = a.iter().fold(0f64, |m, v| m.max(v.abs()));
    if !top.is_finite() || top <= 0.0 {
        return None;
    }
    // Plus grand décalage qui garde chaque coefficient dans ses bits.
    let shift = (f64::from(PRECISION - 1) - top.log2().floor() - 1.0).clamp(0.0, 15.0) as u32;
    let limit = f64::from((1i32 << (PRECISION - 1)) - 1);
    let mut left = 0.0;
    let coefs: Vec<i32> = a
        .iter()
        .map(|v| {
            let want = v * f64::from(1u32 << shift) + left;
            let got = want.round().clamp(-limit, limit);
            left = want - got;
            got as i32
        })
        .collect();
    let residual: Option<Vec<i32>> = (ORDER..n)
        .map(|i| {
            let guess: i64 = coefs
                .iter()
                .zip(x[i - ORDER..i].iter().rev())
                .map(|(c, v)| i64::from(*c) * i64::from(*v))
                .sum();
            small(i64::from(x[i]) - (guess >> shift))
        })
        .collect();
    let residual = residual?;
    let (params, cost) = partition(&residual, ORDER);
    let head = ORDER as u64 * u64::from(bits + PRECISION) + 9;
    Some(Coded { residual, order: ORDER, lpc: Some((coefs, shift)), params, bits: cost + head })
}

/// Écrit un canal. Renvoie sa taille en bits.
fn channel(out: &mut Bits, x: &[i32], mut bits: u32) {
    // Bits toujours nuls, par exemple un son 16 bits rangé sur 24.
    let zeros = x.iter().fold(0, |a, v| a | v).trailing_zeros().min(bits - 1);
    let reduced: Vec<i32>;
    let x = if zeros > 0 && zeros < bits - 1 {
        reduced = x.iter().map(|v| v >> zeros).collect();
        bits -= zeros;
        &reduced
    } else {
        x
    };
    let kind = |out: &mut Bits, k: u32| {
        out.put(k, 7);
        if zeros > 0 && zeros < 31 && x.len() > 1 && k != 0 {
            out.put(1, 1);
            out.unary(zeros - 1);
        } else {
            out.put(0, 1);
        }
    };
    if x.iter().all(|v| *v == x[0]) {
        out.put(0, 8);
        // Une valeur unique est écrite entière.
        let whole = if x.is_empty() { 0 } else { x[0] };
        let shift = if bits < 32 && zeros > 0 { zeros } else { 0 };
        let full = bits + shift;
        out.put((whole << shift) as u32, full.min(32));
        return;
    }
    let raw = x.len() as u64 * u64::from(bits);
    let best = [fixed(x, bits), linear(x, bits)].into_iter().flatten().min_by_key(|c| c.bits);
    let Some(c) = best.filter(|c| c.bits + 16 < raw) else {
        kind(out, 1);
        x.iter().for_each(|v| out.put(*v as u32, bits));
        return;
    };
    kind(out, if c.lpc.is_some() { 32 + c.order as u32 - 1 } else { 8 + c.order as u32 });
    x[..c.order].iter().for_each(|v| out.put(*v as u32, bits));
    if let Some((coefs, shift)) = &c.lpc {
        out.put(PRECISION - 1, 4);
        out.put(*shift, 5);
        coefs.iter().for_each(|v| out.put(*v as u32, PRECISION));
    }
    let wide = c.params.iter().any(|k| *k > 14);
    out.put(u32::from(wide), 2);
    out.put(c.params.len().ilog2(), 4);
    let size = x.len() / c.params.len();
    let mut at = 0;
    for (i, k) in c.params.iter().enumerate() {
        out.put(*k, if wide { 5 } else { 4 });
        let end = (i + 1) * size - c.order;
        for v in &c.residual[at..end] {
            let v = (v << 1 ^ v >> 31) as u32;
            out.unary(v >> k);
            out.put(v & ((1 << k) - 1), *k);
        }
        at = end;
    }
}

fn crc(bytes: &[u8], poly: u16, width: u32) -> u16 {
    let top = 1u16 << (width - 1);
    let mask = if width == 16 { u16::MAX } else { (1 << width) - 1 };
    bytes.iter().fold(0, |c, b| {
        (0..8)
            .fold(c ^ u16::from(*b) << (width - 8), |c, _| if c & top == 0 { c << 1 } else { c << 1 ^ poly })
            & mask
    })
}

/// Encode un bloc entrelacé.
fn frame(samples: &[i32], channels: usize, bits: u32, rate: u32, number: u32) -> Vec<u8> {
    let n = samples.len() / channels;
    let mut parts: Vec<Vec<i32>> =
        (0..channels).map(|c| samples.iter().skip(c).step_by(channels).copied().collect()).collect();
    let mut layout = channels as u32 - 1;
    let mut widths = vec![bits; channels];
    if channels == 2 && bits < 32 && n > 2 {
        // Gauche, droite, différence et milieu : on garde les deux plus faciles à prédire.
        let side: Vec<i32> = parts[0].iter().zip(&parts[1]).map(|(l, r)| l - r).collect();
        let mid: Vec<i32> = parts[0].iter().zip(&parts[1]).map(|(l, r)| (l + r) >> 1).collect();
        let hard = |x: &[i32]| -> u64 {
            x.windows(3)
                .map(|w| (i64::from(w[2]) - 2 * i64::from(w[1]) + i64::from(w[0])).unsigned_abs())
                .sum()
        };
        let (l, r, s, m) = (hard(&parts[0]), hard(&parts[1]), hard(&side), hard(&mid));
        let best = [(l + r, 1), (l + s, 8), (s + r, 9), (m + s, 10)].into_iter().min_by_key(|x| x.0);
        match best.map(|b| b.1) {
            Some(8) => (layout, parts[1], widths[1]) = (8, side, bits + 1),
            Some(9) => (layout, parts[0], widths[0]) = (9, side, bits + 1),
            Some(10) => {
                (layout, widths[1]) = (10, bits + 1);
                parts = vec![mid, side];
            }
            _ => {}
        }
    }
    let mut out = Bits::default();
    out.put(0xfff8, 16);
    out.put(if n == BLOCK { 12 } else { 7 }, 4);
    let known = [0, 88_200, 176_400, 192_000, 8000, 16_000, 22_050, 24_000, 32_000, 44_100, 48_000, 96_000];
    // Zéro : la fréquence est lue au début du fichier.
    out.put(known.iter().position(|r| *r == rate).unwrap_or(0) as u32, 4);
    out.put(layout, 4);
    out.put([(8, 1), (12, 2), (16, 4), (20, 5), (24, 6)].iter().find(|b| b.0 == bits).map_or(0, |b| b.1), 3);
    out.put(0, 1);
    // Numéro du bloc, codé comme un caractère UTF-8.
    if number < 0x80 {
        out.put(number, 8);
    } else {
        let more = (2..=6).find(|n| number < 1 << (5 * n + 1)).unwrap_or(6);
        out.put((0xff00u32 >> more) & 0xff | number >> (6 * (more - 1)), 8);
        (0..more - 1).rev().for_each(|i| out.put(0x80 | number >> (6 * i) & 0x3f, 8));
    }
    if n != BLOCK {
        out.put(n as u32 - 1, 16);
    }
    let sum = crc(&out.bytes, 0x07, 8);
    out.put(u32::from(sum), 8);
    parts.iter().zip(widths).for_each(|(x, w)| channel(&mut out, x, w));
    out.align();
    let sum = crc(&out.bytes, 0x8005, 16);
    out.put(u32::from(sum), 16);
    out.bytes
}

pub struct Writer {
    file: BufWriter<File>,
    rate: u32,
    channels: usize,
    bits: u32,
    pending: Vec<i32>,
    sum: Md5,
    number: u32,
    total: u64,
    /// Plus petite et plus grande trame, en octets.
    sizes: (usize, usize),
}

impl Writer {
    pub fn create(out: &Path, info: &SourceInfo) -> Result<Self> {
        let mut w = Self {
            file: BufWriter::new(File::create(out)?),
            rate: info.sample_rate,
            channels: usize::from(info.channels.clamp(1, 8)),
            bits: pcm::depth(info),
            pending: Vec::new(),
            sum: Md5::new(),
            number: 0,
            total: 0,
            sizes: (0, 0),
        };
        w.header()?;
        Ok(w)
    }

    fn header(&mut self) -> Result<()> {
        let mut h = b"fLaC\x00\x00\x00\x22".to_vec();
        h.extend([BLOCK as u16, BLOCK as u16].iter().flat_map(|b| b.to_be_bytes()));
        for size in [self.sizes.0, self.sizes.1] {
            h.extend(&(size as u32).to_be_bytes()[1..]);
        }
        let packed = u64::from(self.rate) << 44
            | (self.channels as u64 - 1) << 41
            | u64::from(self.bits - 1) << 36
            | self.total;
        h.extend(packed.to_be_bytes());
        h.extend(self.sum.clone().finalize());
        // Commentaires vides : les tags sont ajoutés ensuite.
        let vendor = b"36MusicPC";
        h.extend([0x84, 0, 0, vendor.len() as u8 + 8]);
        h.extend((vendor.len() as u32).to_le_bytes());
        h.extend(vendor);
        h.extend([0; 4]);
        self.file.write_all(&h)?;
        Ok(())
    }

    /// Ajoute des entiers sur 32 bits, entrelacés.
    pub fn push(&mut self, samples: &[i32]) -> Result<()> {
        self.pending.extend(samples.iter().map(|s| pcm::narrow(*s, self.bits)));
        let team = BLOCK * self.channels * TEAM;
        while self.pending.len() >= team {
            let rest = self.pending.split_off(team);
            let now = std::mem::replace(&mut self.pending, rest);
            self.encode(&now)?;
        }
        Ok(())
    }

    fn encode(&mut self, samples: &[i32]) -> Result<()> {
        let (channels, bits, rate, first) = (self.channels, self.bits, self.rate, self.number);
        let parts: Vec<_> = samples.chunks(BLOCK * channels).collect();
        let done: Vec<Vec<u8>> = std::thread::scope(|s| {
            let mut work = Vec::new();
            for (i, p) in parts.iter().enumerate() {
                work.push(s.spawn(move || frame(p, channels, bits, rate, first + i as u32)));
            }
            work.into_iter().filter_map(|h| h.join().ok()).collect()
        });
        if done.len() != parts.len() {
            return Err(crate::CoreError::Invalid("encodage FLAC interrompu".into()));
        }
        for bytes in &done {
            let low = if self.sizes.1 == 0 { bytes.len() } else { self.sizes.0.min(bytes.len()) };
            self.sizes = (low, self.sizes.1.max(bytes.len()));
            self.file.write_all(bytes)?;
        }
        let bytes = bits.div_ceil(8) as usize;
        let raw: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes().into_iter().take(bytes)).collect();
        self.sum.update(raw);
        self.number += parts.len() as u32;
        self.total += (samples.len() / channels) as u64;
        Ok(())
    }

    pub fn finish(mut self) -> Result<()> {
        let rest = std::mem::take(&mut self.pending);
        if !rest.is_empty() {
            self.encode(&rest)?;
        }
        self.file.seek(SeekFrom::Start(0))?;
        self.header()?;
        self.file.flush()?;
        Ok(())
    }
}

/// Décode l'extrait et l'écrit en FLAC : mêmes échantillons si la source est sans perte.
pub fn write(path: &Path, span: &Span, out: &Path) -> Result<()> {
    let mut writer = None;
    pcm::read(path, span, &mut |info, _, block| {
        if writer.is_none() {
            writer = Some(Writer::create(out, info)?);
        }
        writer.as_mut().map_or(Ok(()), |w| w.push(block))
    })?;
    writer.map_or(Ok(()), Writer::finish)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::decode::SymphoniaSource;

    /// Encode puis relit avec un autre décodeur que le nôtre.
    fn there_and_back(samples: &[i32], channels: u16, bits: u32, rate: u32) -> usize {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.flac");
        let info = SourceInfo {
            channels,
            bits: Some(bits),
            sample_rate: rate,
            lossless: true,
            ..Default::default()
        };
        let mut w = Writer::create(&path, &info).unwrap();
        let wide: Vec<i32> = samples.iter().map(|s| s << (32 - bits)).collect();
        wide.chunks(1000 * usize::from(channels)).for_each(|c| w.push(c).unwrap());
        w.finish().unwrap();
        let mut s = SymphoniaSource::file(&path).unwrap();
        let mut back = Vec::new();
        while s.read_ints(&mut back).unwrap() {}
        assert!(back == wide, "{channels} canaux, {bits} bits, {rate} Hz : échantillons différents");
        std::fs::metadata(&path).unwrap().len() as usize
    }

    fn noise(n: usize, bits: u32) -> Vec<i32> {
        let mut x = 0x1234_5678_9abc_def1u64;
        (0..n)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x as i64 >> (64 - bits)) as i32
            })
            .collect()
    }

    #[test]
    fn any_sound_comes_back_identical() {
        // Bruit plein : jamais plus gros que l'original, à peu de chose près.
        for (bits, channels) in [(8, 1), (16, 2), (24, 2), (24, 1), (16, 6)] {
            let n = noise(9001 * usize::from(channels), bits);
            let size = there_and_back(&n, channels, bits, 44_100);
            let raw = n.len() * bits as usize / 8;
            assert!(size < raw + raw / 50 + 400, "{size} pour {raw}");
        }
        let extreme: Vec<i32> =
            (0..20_000).map(|i| if i % 3 == 0 { -(1 << 23) } else { (1 << 23) - 1 }).collect();
        there_and_back(&extreme, 2, 24, 192_000);
        there_and_back(&vec![0; 10_000], 2, 16, 48_000);
        there_and_back(&vec![-5; 4097], 1, 16, 48_000);
        there_and_back(&vec![-512; 5000], 1, 24, 48_000);
        there_and_back(&[7, -7, 7], 1, 16, 352_800);
        there_and_back(&[1], 1, 16, 44_100);
        // Son 16 bits rangé sur 24.
        let padded: Vec<i32> = noise(9000, 12).iter().map(|v| v << 8).collect();
        assert!(there_and_back(&padded, 2, 24, 44_100) < 9000 * 2);
    }

    #[test]
    fn music_like_sound_shrinks() {
        let s: Vec<i32> = (0..88_200)
            .flat_map(|i| {
                let t = f64::from(i) / 44_100.0 * std::f64::consts::TAU;
                let v = (t * 220.0).sin() * 9000.0 + (t * 1733.0).sin() * 4000.0;
                [v as i32, (v * 0.8) as i32]
            })
            .collect();
        let size = there_and_back(&s, 2, 16, 44_100);
        assert!(size < s.len() * 2 / 3, "{size} pour {}", s.len() * 2);
    }
}
