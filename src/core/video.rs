//! Vidéo de la vue : images de la fenêtre et son joué, en H.264 et AAC dans un fichier MP4.
//! Contient du code `unsafe`, limité aux appels COM.

use crate::audio::export::{aac_type, sample};
use crate::audio::mf::startup;
use crate::audio::stream::{Chain, Tempo};
use crate::audio::tap::Tap;
use crate::{CoreError, Result};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::Win32::Media::MediaFoundation::*;
use windows::core::{GUID, HSTRING};

/// Images par seconde du fichier.
pub const FPS: u32 = 30;
/// Sans nouvelle image depuis ce délai, la dernière est répétée.
const PATIENCE: Duration = Duration::from_millis(400);
const SECOND: i64 = 10_000_000;

/// Une image prête à encoder : luminance, puis couleurs à demi-définition.
struct Picture {
    data: Vec<u8>,
    at: Duration,
}

/// Où envoyer les images, depuis n'importe quel fil.
#[derive(Clone)]
pub struct Reel {
    tx: SyncSender<Picture>,
    pub size: [usize; 2],
    pub started: Instant,
    /// Images perdues parce que l'encodeur ne suit pas.
    pub lost: Arc<AtomicU32>,
}

impl Reel {
    /// Ajoute la partie `crop` (gauche, haut, droite, bas) d'une image de `width` pixels de large.
    pub fn push(&self, pixels: &[[u8; 4]], width: usize, crop: [usize; 4], at: Instant) {
        let Some(data) = nv12(pixels, width, crop, self.size) else { return };
        let at = at.saturating_duration_since(self.started);
        if let Err(TrySendError::Full(_)) = self.tx.try_send(Picture { data, at }) {
            self.lost.fetch_add(1, Ordering::Relaxed);
        }
    }
}

pub struct Recorder {
    pub reel: Reel,
    stop: Arc<AtomicBool>,
    thread: JoinHandle<Result<()>>,
    path: PathBuf,
}

impl Recorder {
    /// Commence `path`, à la définition la plus proche de `size`, avec le son de `tap`.
    pub fn start(path: &Path, size: [usize; 2], tap: Arc<Tap>) -> Result<Self> {
        let size = frame_size(size);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let (tx, rx) = sync_channel(8);
        let stop = Arc::new(AtomicBool::new(false));
        let started = Instant::now();
        let (out, flag) = (path.to_path_buf(), stop.clone());
        let thread = std::thread::Builder::new()
            .name("video".into())
            .spawn(move || record(&out, size, &tap, &rx, &flag, started))?;
        let reel = Reel { tx, size, started, lost: Arc::default() };
        Ok(Self { reel, stop, thread, path: path.to_path_buf() })
    }

    /// Vrai si l'écriture s'est arrêtée d'elle-même, sur une erreur.
    pub fn failed(&self) -> bool {
        self.thread.is_finished()
    }

    /// Termine le fichier. Attend la fin de l'écriture.
    pub fn finish(self) -> Result<PathBuf> {
        self.stop.store(true, Ordering::Release);
        let broken = || CoreError::Output("écriture de la vidéo interrompue".into());
        let r = self.thread.join().map_err(|_| broken())?;
        if r.is_err() {
            // Un fichier sans son index final ne s'ouvre nulle part.
            let _ = std::fs::remove_file(&self.path);
        }
        r.map(|()| self.path)
    }
}

/// Dimensions paires, au plus celles d'une image de 1920 × 1080 dans un sens ou dans l'autre.
pub fn frame_size([w, h]: [usize; 2]) -> [usize; 2] {
    let (w, h) = (w.max(1) as f64, h.max(1) as f64);
    let k = (1920.0 / w.max(h)).min(1080.0 / w.min(h)).min(1.0);
    [w, h].map(|v| ((v * k / 2.0).round() as usize * 2).max(64))
}

/// Convertit une partie d'image vers `size`, sans la déformer : le reste est noir.
fn nv12(pixels: &[[u8; 4]], width: usize, crop: [usize; 4], [w, h]: [usize; 2]) -> Option<Vec<u8>> {
    let height = pixels.len().checked_div(width)?;
    let [x0, y0, x1, y1] = crop;
    let (x1, y1) = (x1.min(width), y1.min(height));
    let (cw, ch) = (x1.checked_sub(x0).filter(|v| *v > 1)?, y1.checked_sub(y0).filter(|v| *v > 1)?);
    let k = (w as f64 / cw as f64).min(h as f64 / ch as f64);
    // Un écart d'un pixel vient de l'arrondi : l'image remplit alors tout.
    let fill = |v: usize, all: usize| {
        let n = (v as f64 * k).round() as usize;
        if n + 2 >= all { all } else { (n / 2 * 2).max(2) }
    };
    let (fw, fh) = (fill(cw, w), fill(ch, h));
    let (left, top) = ((w - fw) / 4 * 2, (h - fh) / 4 * 2);
    let mut out = vec![16; w * h];
    out.resize(w * h * 3 / 2, 128);
    let (luma, chroma) = out.split_at_mut(w * h);
    let spots = |n: usize, from: usize, size: usize| -> Vec<Spot> {
        (0..n)
            .map(|i| {
                let p = ((i as f64 + 0.5) * size as f64 / n as f64 - 0.5).clamp(0.0, (size - 1) as f64);
                let a = p as usize;
                (from + a, from + (a + 1).min(size - 1), ((p - a as f64) * 256.0) as i32)
            })
            .collect()
    };
    let (xs, ys) = (spots(fw, x0, cw), spots(fh, y0, ch));
    let exact = (fw, fh) == (cw, ch);
    let shape = Shape { width, crop: [x0, x1], w, fw, left, exact, xs: &xs };
    // Quelques bandes horizontales, une par fil.
    let step = (fh / 2).div_ceil(4).max(1);
    let lumas = luma[top * w..][..fh * w].chunks_mut(step * 2 * w);
    let chromas = chroma[top / 2 * w..][..fh / 2 * w].chunks_mut(step * w);
    std::thread::scope(|s| {
        for ((luma, chroma), ys) in lumas.zip(chromas).zip(ys.chunks(step * 2)) {
            let shape = &shape;
            s.spawn(move || shape.band(pixels, ys, luma, chroma));
        }
    });
    Some(out)
}

/// Voisins à mélanger pour un pixel d'arrivée, et part du second sur 256.
type Spot = (usize, usize, i32);

/// Ce que partagent toutes les bandes d'une image à convertir.
struct Shape<'a> {
    width: usize,
    /// Bords gauche et droit de la partie lue.
    crop: [usize; 2],
    /// Largeur d'arrivée, largeur occupée par l'image et marge à gauche.
    w: usize,
    fw: usize,
    left: usize,
    exact: bool,
    xs: &'a [Spot],
}

impl Shape<'_> {
    fn band(&self, pixels: &[[u8; 4]], ys: &[Spot], luma: &mut [u8], chroma: &mut [u8]) {
        let Self { width, crop: [x0, x1], w, fw, left, exact, xs } = *self;
        let mut rows = vec![[0i32; 3]; fw * 2];
        for pair in 0..ys.len() / 2 {
            for half in 0..2 {
                let (a, b, fy) = ys[pair * 2 + half];
                let (up, down) = (&pixels[a * width..(a + 1) * width], &pixels[b * width..(b + 1) * width]);
                let row = &mut rows[half * fw..(half + 1) * fw];
                if exact {
                    for (o, p) in row.iter_mut().zip(&up[x0..x1]) {
                        *o = [i32::from(p[0]), i32::from(p[1]), i32::from(p[2])];
                    }
                } else {
                    for (o, (l, r, fx)) in row.iter_mut().zip(xs) {
                        let (p, q, s, t) = (up[*l], up[*r], down[*l], down[*r]);
                        *o = std::array::from_fn(|c| {
                            let [p, q, s, t] = [p, q, s, t].map(|v| i32::from(v[c]));
                            let (u, d) = (p * (256 - fx) + q * fx, s * (256 - fx) + t * fx);
                            (u * (256 - fy) + d * fy + 32_768) >> 16
                        });
                    }
                }
                let at = (pair * 2 + half) * w + left;
                for (y, [r, g, b]) in luma[at..at + fw].iter_mut().zip(row.iter()) {
                    *y = ((11_966 * r + 40_254 * g + 4_064 * b + 32_768) >> 16) as u8 + 16;
                }
            }
            let at = pair * w + left;
            let (up, down) = rows.split_at(fw);
            let quads = up.as_chunks::<2>().0.iter().zip(down.as_chunks::<2>().0);
            for (uv, (a, b)) in chroma[at..at + fw].as_chunks_mut::<2>().0.iter_mut().zip(quads) {
                let [r, g, b] = std::array::from_fn(|c| a[0][c] + a[1][c] + b[0][c] + b[1][c]);
                let shift = (128 << 18) + (1 << 17);
                uv[0] = ((-6_596 * r - 22_189 * g + 28_784 * b + shift) >> 18) as u8;
                uv[1] = ((28_784 * r - 26_145 * g - 2_639 * b + shift) >> 18) as u8;
            }
        }
    }
}

fn failure(e: windows::core::Error) -> CoreError {
    CoreError::Output(format!("vidéo : {}", e.message()))
}

/// Description de la vidéo ; `rate` : débit voulu, sinon image brute.
fn picture_type(
    [w, h]: [usize; 2],
    subtype: &GUID,
    rate: Option<u32>,
) -> windows::core::Result<IMFMediaType> {
    let both = |a: u32, b: u32| (u64::from(a) << 32) | u64::from(b);
    // SAFETY : création et réglage d'un objet COM local.
    unsafe {
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        t.SetGUID(&MF_MT_SUBTYPE, subtype)?;
        t.SetUINT64(&MF_MT_FRAME_SIZE, both(w as u32, h as u32))?;
        t.SetUINT64(&MF_MT_FRAME_RATE, both(FPS, 1))?;
        t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, both(1, 1))?;
        t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
        t.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
        t.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
        t.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
        t.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
        if let Some(r) = rate {
            t.SetUINT32(&MF_MT_AVG_BITRATE, r)?;
            t.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
        } else {
            t.SetUINT32(&MF_MT_DEFAULT_STRIDE, w as u32)?;
        }
        Ok(t)
    }
}

/// Fichier en cours d'écriture : images à cadence fixe et son sans trou.
struct Film {
    writer: IMFSinkWriter,
    streams: [u32; 2],
    last: Option<Vec<u8>>,
    images: u64,
    rate: u32,
    /// Fréquence reçue, et adaptation vers `rate` si elle diffère.
    chain: Option<(u32, Chain)>,
    /// Trames de son écrites.
    frames: u64,
    /// Dernier instant où du son est arrivé.
    busy: Duration,
}

impl Film {
    fn create(path: &Path, size: [usize; 2], rate: u32) -> windows::core::Result<Self> {
        let bits = ((size[0] * size[1]) as f64 * f64::from(FPS) * 0.2).clamp(1e6, 16e6) as u32;
        // SAFETY : objets COM locaux ; les pointeurs passés vivent pendant les appels.
        unsafe {
            let writer = MFCreateSinkWriterFromURL(&HSTRING::from(path.as_os_str()), None, None)?;
            let video = writer.AddStream(&picture_type(size, &MFVideoFormat_H264, Some(bits))?)?;
            writer.SetInputMediaType(video, &picture_type(size, &MFVideoFormat_NV12, None)?, None)?;
            let sound = writer.AddStream(&aac_type(rate, 2, 192_000)?)?;
            writer.SetInputMediaType(sound, &crate::audio::export::pcm_type(rate, 2)?, None)?;
            writer.BeginWriting()?;
            Ok(Self {
                writer,
                streams: [video, sound],
                last: None,
                images: 0,
                rate,
                chain: None,
                frames: 0,
                busy: Duration::ZERO,
            })
        }
    }

    fn image(&mut self) -> windows::core::Result<()> {
        let Some(data) = &self.last else { return Ok(()) };
        let at = |n: u64| n as i64 * SECOND / i64::from(FPS);
        let s = sample(data, at(self.images), at(self.images + 1) - at(self.images))?;
        self.images += 1;
        // SAFETY : échantillon valide, compté par `windows`.
        unsafe { self.writer.WriteSample(self.streams[0], &s) }
    }

    /// Répète la dernière image jusqu'à l'instant `at`.
    fn fill(&mut self, at: Duration) -> windows::core::Result<()> {
        while (self.images as f64) < (at.as_secs_f64() * f64::from(FPS)).round() && self.last.is_some() {
            self.image()?;
        }
        Ok(())
    }

    fn picture(&mut self, p: Picture) -> windows::core::Result<()> {
        if self.last.is_none() {
            self.last = Some(p.data);
            self.fill(p.at)?;
            return self.image();
        }
        self.fill(p.at)?;
        self.last = Some(p.data);
        if self.images as f64 <= (p.at.as_secs_f64() * f64::from(FPS)).round() {
            self.image()
        } else {
            Ok(())
        }
    }

    fn sound(&mut self, stereo: &[f32]) -> windows::core::Result<()> {
        for part in stereo.chunks(self.rate as usize / 5 * 2) {
            let bytes: Vec<u8> = part
                .iter()
                .flat_map(|s| ((s * 32_767.0).clamp(-32_768.0, 32_767.0) as i16).to_le_bytes())
                .collect();
            let at = |n: u64| n as i64 * SECOND / i64::from(self.rate);
            let end = self.frames + part.len() as u64 / 2;
            let s = sample(&bytes, at(self.frames), at(end) - at(self.frames))?;
            self.frames = end;
            // SAFETY : échantillon valide, compté par `windows`.
            unsafe { self.writer.WriteSample(self.streams[1], &s)? };
        }
        Ok(())
    }

    /// Complète par du silence jusqu'à l'instant `at`.
    fn hush(&mut self, at: Duration) -> Result<()> {
        let due = (at.as_secs_f64() * f64::from(self.rate)) as u64;
        let gap = due.saturating_sub(self.frames) as usize;
        self.sound(&vec![0.0; gap * 2]).map_err(failure)
    }

    /// Ajoute le son joué ; une pause devient du silence de même durée.
    fn heard(&mut self, block: &[[f32; 2]], rate: u32, now: Duration) -> Result<()> {
        // Au-delà, ce n'est plus l'attente du bloc suivant mais une pause.
        let paused = now.saturating_sub(self.busy) > Duration::from_millis(100);
        if block.is_empty() {
            return if paused { self.hush(now) } else { Ok(()) };
        }
        self.busy = now;
        if paused {
            self.hush(now.saturating_sub(Duration::from_secs_f64(block.len() as f64 / f64::from(rate))))?;
        }
        if rate == self.rate {
            return self.sound(block.as_flattened()).map_err(failure);
        }
        if self.chain.as_ref().is_none_or(|c| c.0 != rate) {
            self.chain = Some((rate, Chain::new(rate, self.rate, Tempo::default())?));
        }
        let mut out = Vec::new();
        if let Some((_, c)) = &mut self.chain {
            c.push(block.as_flattened(), &mut out)?;
        }
        self.sound(&out).map_err(failure)
    }
}

fn record(
    path: &Path,
    size: [usize; 2],
    tap: &Tap,
    rx: &Receiver<Picture>,
    stop: &AtomicBool,
    started: Instant,
) -> Result<()> {
    startup()?;
    let mut block = Vec::new();
    let mut cursor = 0;
    // Ce qui a été joué avant ne compte pas.
    tap.pull(&mut cursor, &mut block);
    let rate = if tap.rate.load(Ordering::Relaxed) == 44_100 { 44_100 } else { 48_000 };
    let mut film = Film::create(path, size, rate).map_err(failure)?;
    let mut seen = started;
    loop {
        // Lu avant la file : les images déjà envoyées sont toutes écrites.
        let last = stop.load(Ordering::Acquire);
        match rx.recv_timeout(Duration::from_millis(15)) {
            Ok(p) => {
                seen = Instant::now();
                film.picture(p).map_err(failure)?;
            }
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) if last => break,
            Err(_) => {}
        }
        if seen.elapsed() > PATIENCE {
            film.fill(started.elapsed().saturating_sub(PATIENCE)).map_err(failure)?;
        }
        tap.pull(&mut cursor, &mut block);
        let rate = tap.rate.load(Ordering::Relaxed).max(8000);
        film.heard(&block, rate, started.elapsed())?;
    }
    let end = started.elapsed();
    film.fill(end).map_err(failure)?;
    film.hush(end)?;
    // SAFETY : dernier appel sur cet écrivain.
    unsafe { film.writer.Finalize() }.map_err(failure)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::decode::{self, OpenOptions};
    use std::f32::consts::TAU;

    #[test]
    fn sizes_stay_even_and_reasonable() {
        assert_eq!(frame_size([1360, 820]), [1360, 820]);
        assert_eq!(frame_size([3840, 2160]), [1920, 1080]);
        assert_eq!(frame_size([1081, 1920]), [1080, 1918]);
        assert_eq!(frame_size([341, 501]), [342, 502]);
        assert_eq!(frame_size([3, 0]), [64, 64]);
    }

    /// Couleur retrouvée au pixel `x`, `y` d'une image convertie.
    fn color(data: &[u8], [w, h]: [usize; 2], x: usize, y: usize) -> [u8; 3] {
        let l = (f32::from(data[y * w + x]) - 16.0) * 1.1644;
        let c = w * h + y / 2 * w + x / 2 * 2;
        let (u, v) = (f32::from(data[c]) - 128.0, f32::from(data[c + 1]) - 128.0);
        [l + 1.7927 * v, l - 0.2132 * u - 0.5329 * v, l + 2.1124 * u]
            .map(|v| v.round().clamp(0.0, 255.0) as u8)
    }

    #[test]
    fn colors_survive_and_shapes_keep_their_ratio() {
        let palette = [
            [255, 0, 0, 255],
            [0, 255, 0, 255],
            [0, 0, 255, 255],
            [255; 4],
            [0, 0, 0, 255],
            [200, 120, 40, 255],
        ];
        let close = |a: [u8; 3], b: [u8; 4]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 3);
        for c in palette {
            let image = vec![c; 100 * 80];
            let same = nv12(&image, 100, [10, 10, 74, 74], [64, 64]).unwrap();
            let bigger = nv12(&image, 100, [0, 0, 100, 80], [64, 64]).unwrap();
            assert!(close(color(&same, [64, 64], 5, 5), c), "{c:?} {:?}", color(&same, [64, 64], 5, 5));
            assert!(close(color(&bigger, [64, 64], 32, 32), c), "{c:?}");
            // Plus large que haut : bandes noires en haut et en bas.
            assert!(close(color(&bigger, [64, 64], 32, 2), [0, 0, 0, 0]));
        }
        // Un repère se retrouve à sa place.
        let mut image = vec![[0, 0, 0, 255]; 200 * 100];
        (40..60).for_each(|y| image[y * 200 + 150..y * 200 + 170].fill([255; 4]));
        let out = nv12(&image, 200, [0, 0, 200, 100], [100, 100]).unwrap();
        assert_eq!((out[50 * 100 + 80], out[50 * 100 + 70], out[20 * 100 + 80]), (235, 16, 16));
        assert!(nv12(&image, 200, [150, 0, 150, 100], [64, 64]).is_none());
        assert!(nv12(&image, 200, [500, 0, 600, 100], [64, 64]).is_none());
    }

    #[test]
    fn a_film_has_every_image_and_its_sound() {
        // Le son de l'essai est fourni en temps réel. Si un ordinateur très occupé retarde l'essai, il
        // manque un vrai morceau de son : ce film ne juge pas l'enregistreur, un autre est tourné.
        for rate in [48_000u32, 96_000] {
            let late: Vec<Duration> = (0..5).map_while(|_| film(rate).err()).collect();
            assert!(late.len() < 5, "essai toujours retardé : {late:?}");
        }
    }

    /// Filme deux secondes et contrôle le résultat, ou rend le retard pris par l'essai lui-même.
    fn film(rate: u32) -> std::result::Result<(), Duration> {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join(format!("vues/{rate}.mp4"));
        let tap = Arc::new(Tap::default());
        tap.rate.store(rate, Ordering::Relaxed);
        let r = Recorder::start(&path, [321, 181], tap.clone()).unwrap();
        let (mut n, started) = (0usize, r.reel.started);
        let (mut seen, mut late) = (Instant::now(), Duration::ZERO);
        // Deux secondes, avec un son arrêté au milieu.
        while started.elapsed() < Duration::from_secs(2) {
            late = late.max(seen.elapsed());
            seen = Instant::now();
            let due = (started.elapsed().as_secs_f64() * f64::from(rate)) as usize;
            let on = !(0.8..1.2).contains(&started.elapsed().as_secs_f64());
            let tone: Vec<f32> =
                (n..due).flat_map(|i| [(i as f32 / rate as f32 * 440.0 * TAU).sin() * 0.5; 2]).collect();
            n = due;
            if on {
                tap.write(&tone);
            }
            let shade = (started.elapsed().as_millis() / 8) as u8;
            r.reel.push(&vec![[shade, 90, 200, 255]; 321 * 181], 321, [0, 0, 321, 181], Instant::now());
            std::thread::sleep(Duration::from_millis(12));
        }
        assert!(!r.failed());
        let made = r.finish().unwrap();
        let mut s = decode::open(&made, OpenOptions::default()).unwrap();
        let mut x = Vec::new();
        while s.read(&mut x).unwrap() {}
        let kept = s.info().sample_rate as f32;
        let secs = x.len() as f32 / 2.0 / kept;
        assert!((1.9..2.4).contains(&secs), "{rate} : {secs} s");
        let level = |a: f32, b: f32| {
            let p = &x[(a * kept) as usize * 2..(b * kept) as usize * 2];
            (p.iter().map(|v| v * v).sum::<f32>() / p.len() as f32).sqrt()
        };
        if late > Duration::from_millis(50) {
            return Err(late);
        }
        assert!((level(0.3, 0.7) - 0.3535).abs() < 0.04, "{}", level(0.3, 0.7));
        assert!(level(0.95, 1.1) < 0.01, "{}", level(0.95, 1.1));
        assert!((level(1.5, 1.8) - 0.3535).abs() < 0.04, "{}", level(1.5, 1.8));
        if let Some(out) = std::env::var_os("M36_SORTIE") {
            std::fs::copy(&made, Path::new(&out).join(format!("film-{rate}.mp4"))).unwrap();
        }
        Ok(())
    }

    #[test]
    #[ignore = "mesure"]
    fn full_hd_keeps_up() {
        let d = tempfile::tempdir().unwrap();
        for size in [[1920, 1080], [2560, 1440], [3840, 2160]] {
            let r = Recorder::start(&d.path().join("a.mp4"), size, Arc::default()).unwrap();
            let [w, h] = size;
            let mut image: Vec<[u8; 4]> =
                (0..w * h).map(|i| [(i % 251) as u8, (i / w % 241) as u8, (i % 7 * 30) as u8, 255]).collect();
            let (mut spent, mut n) = (Duration::ZERO, 0u32);
            while n < 5 * FPS {
                image.rotate_left(w * 3 + 5);
                let t = Instant::now();
                r.reel.push(&image, w, [0, 0, w, h], Instant::now());
                spent += t.elapsed();
                n += 1;
                let due = Duration::from_secs(1) * n / FPS;
                std::thread::sleep(due.saturating_sub(r.reel.started.elapsed()));
            }
            let lost = r.reel.lost.load(Ordering::Relaxed);
            let (t, path) = (Instant::now(), r.finish().unwrap());
            let mega = std::fs::metadata(path).unwrap().len() / 1_000_000;
            println!(
                "{size:?} : {:.1} ms par image, {lost} perdues, {mega} Mo, fin en {:?}",
                spent.as_secs_f64() * 1000.0 / f64::from(n),
                t.elapsed()
            );
        }
    }
}
