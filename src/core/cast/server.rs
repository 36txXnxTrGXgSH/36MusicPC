//! Petit serveur ouvert le temps d'une diffusion : l'appareil choisi vient y chercher la musique.
//! Une seule adresse du réseau local, un chemin tiré au hasard, et personne d'autre n'est servi.

use super::dlna::{Format, Kind};
use crate::audio::dsp::AtomicF32;
use crate::audio::stream::{Chain, Tempo};
use crate::{CoreError, Result};
use parking_lot::Mutex;
use rtrb::{Consumer, Producer, RingBuffer};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Taille annoncée d'un flux sans fin : six heures de musique en 16 bits.
const ENDLESS: u32 = u32::MAX;

struct Inner {
    ring: Mutex<Consumer<f32>>,
    format: Mutex<Option<Format>>,
    path: String,
    guest: std::net::IpAddr,
    /// Une nouvelle connexion remplace la précédente.
    turn: AtomicU64,
    open: AtomicBool,
    stop: AtomicBool,
    finished: AtomicBool,
    began: Mutex<Option<Instant>>,
    rate: u32,
}

pub struct Feed {
    inner: Arc<Inner>,
    writer: Option<Producer<f32>>,
    pub gain: Arc<AtomicF32>,
    pub rate: u32,
    host: SocketAddr,
}

impl Feed {
    pub fn open(guest: SocketAddr, rate: u32) -> Result<Self> {
        // Aucun paquet ne part : le système dit seulement par quelle adresse passer.
        let probe = UdpSocket::bind((std::net::Ipv4Addr::UNSPECIFIED, 0))?;
        probe.connect(guest)?;
        let listener = TcpListener::bind((probe.local_addr()?.ip(), 0))?;
        listener.set_nonblocking(true)?;
        let host = listener.local_addr()?;
        let (writer, ring) = RingBuffer::new(1 << 17);
        let secret = crate::library::smart::random_seed();
        let inner = Arc::new(Inner {
            ring: Mutex::new(ring),
            format: Mutex::new(None),
            path: format!("/36music-{secret:016x}"),
            guest: guest.ip(),
            turn: AtomicU64::new(0),
            open: AtomicBool::new(false),
            stop: AtomicBool::new(false),
            finished: AtomicBool::new(false),
            began: Mutex::new(None),
            rate,
        });
        let gain = Arc::new(AtomicF32::new(1.0));
        let (shared, level) = (inner.clone(), gain.clone());
        std::thread::Builder::new()
            .name("diffusion-serveur".into())
            .spawn(move || welcome(&listener, &shared, &level))?;
        Ok(Self { inner, writer: Some(writer), gain, rate, host })
    }

    pub fn take_writer(&mut self) -> Option<Producer<f32>> {
        self.writer.take()
    }

    pub fn prepare(&self, format: Format) {
        *self.inner.format.lock() = Some(format);
        *self.inner.began.lock() = None;
    }

    pub fn url(&self) -> String {
        let ext = self.inner.format.lock().as_ref().map_or("wav", |f| f.kind.extension());
        format!("http://{}{}.{ext}", self.host, self.inner.path)
    }

    /// Secondes de musique envoyées depuis que l'appareil écoute.
    pub fn seconds(&self) -> f64 {
        self.inner.began.lock().map_or(0.0, |t| t.elapsed().as_secs_f64())
    }

    pub fn connected(&self) -> bool {
        self.inner.open.load(Ordering::Acquire)
    }

    pub fn finished(&self) -> bool {
        self.inner.finished.load(Ordering::Acquire)
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.inner.stop.store(true, Ordering::Release);
    }
}

fn welcome(listener: &TcpListener, inner: &Arc<Inner>, gain: &Arc<AtomicF32>) {
    while !inner.stop.load(Ordering::Acquire) {
        match listener.accept() {
            // Un autre appareil n'a rien à faire ici : la connexion est refermée sans réponse.
            Ok((_, from)) if from.ip() != inner.guest => {}
            Ok((stream, _)) => {
                let (inner, gain) = (inner.clone(), gain.clone());
                let run = move || {
                    if let Err(e) = answer(stream, &inner, &gain) {
                        tracing::debug!("diffusion : {e}");
                    }
                };
                if let Err(e) = std::thread::Builder::new().name("diffusion-envoi".into()).spawn(run) {
                    tracing::warn!("diffusion : {e}");
                }
            }
            Err(_) => std::thread::sleep(Duration::from_millis(25)),
        }
    }
}

fn answer(stream: TcpStream, inner: &Inner, gain: &AtomicF32) -> Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(12)))?;
    stream.set_nodelay(true)?;
    let mut reader = BufReader::new(stream);
    let mut head = String::new();
    // Une demande est courte : au-delà, ce n'est pas un lecteur.
    let mut limited = reader.by_ref().take(16 * 1024);
    loop {
        let from = head.len();
        if limited.read_line(&mut head)? == 0 || head[from..].trim().is_empty() {
            break;
        }
    }
    let mut stream = reader.into_inner();
    let mut words = head.split_whitespace();
    let (method, path) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
    let format = inner.format.lock().clone();
    let known = path.rsplit_once('.').is_some_and(|(p, _)| p.ends_with(&inner.path));
    let (Some(format), true, true) = (format, known, matches!(method, "GET" | "HEAD")) else {
        stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")?;
        return Ok(());
    };
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {ENDLESS}\r\nAccept-Ranges: none\r\n\
         Cache-Control: no-cache\r\ntransferMode.dlna.org: Streaming\r\ncontentFeatures.dlna.org: {}\r\n\
         Connection: close\r\n\r\n",
        format.mime(),
        format.features()
    );
    stream.write_all(head.as_bytes())?;
    if method == "HEAD" {
        return Ok(());
    }
    let turn = inner.turn.fetch_add(1, Ordering::AcqRel) + 1;
    inner.open.store(true, Ordering::Release);
    let done = pour(&mut stream, inner, gain, &format, turn);
    if inner.turn.load(Ordering::Acquire) == turn {
        inner.open.store(false, Ordering::Release);
    }
    done
}

/// Envoie la musique au rythme où elle est jouée, et du silence pendant les pauses.
fn pour(stream: &mut TcpStream, inner: &Inner, gain: &AtomicF32, f: &Format, turn: u64) -> Result<()> {
    let mut left = u64::from(ENDLESS);
    if f.kind == Kind::Wav {
        let head = wav_header(f.rate);
        stream.write_all(&head)?;
        left -= head.len() as u64;
    }
    let mut chain = Chain::new(inner.rate, f.rate, Tempo::default())?;
    let (mut block, mut out, mut bytes) = (Vec::new(), Vec::new(), Vec::new());
    let mut noise = 0x9E37_79B9_u32;
    // Ce qui attendait avant l'arrivée de l'appareil ne ferait qu'ajouter du retard.
    let mut ring = loop {
        if let Some(r) = inner.ring.try_lock_for(Duration::from_millis(100)) {
            break r;
        }
        if inner.stop.load(Ordering::Acquire) || inner.turn.load(Ordering::Acquire) != turn {
            return Ok(());
        }
    };
    while ring.pop().is_ok() {}
    let began = Instant::now();
    *inner.began.lock() = Some(began);
    let mut sent = 0u64;
    while !inner.stop.load(Ordering::Acquire) && inner.turn.load(Ordering::Acquire) == turn {
        block.clear();
        while block.len() < 1 << 15
            && let Ok(s) = ring.pop()
        {
            block.push(s);
        }
        let due = (began.elapsed().as_secs_f64() * f64::from(inner.rate)) as u64;
        if block.is_empty() && sent + u64::from(inner.rate) / 4 < due {
            // En pause, l'appareil continue de recevoir : il ne ferme pas la connexion.
            block.resize((due - sent - u64::from(inner.rate) / 10) as usize * 2, 0.0);
        }
        if block.is_empty() {
            std::thread::sleep(Duration::from_millis(10));
            continue;
        }
        sent += block.len() as u64 / 2;
        out.clear();
        chain.push(&block, &mut out)?;
        encode(&out, gain.get(), f.kind, &mut noise, &mut bytes);
        if bytes.len() as u64 > left {
            inner.finished.store(true, Ordering::Release);
            return Ok(());
        }
        left -= bytes.len() as u64;
        stream.write_all(&bytes).map_err(CoreError::Io)?;
    }
    Ok(())
}

/// 16 bits avec un souffle d'un demi-pas, qui évite la distorsion des passages très faibles.
fn encode(stereo: &[f32], gain: f32, kind: Kind, seed: &mut u32, out: &mut Vec<u8>) {
    out.clear();
    let mut random = || {
        *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (*seed >> 16) as f32 / 65_536.0
    };
    for s in stereo {
        let dither = if *s == 0.0 { 0.0 } else { random() - random() };
        let v = (s * gain * 32_767.0 + dither).round().clamp(-32_768.0, 32_767.0) as i16;
        out.extend_from_slice(&if kind == Kind::Wav { v.to_le_bytes() } else { v.to_be_bytes() });
    }
}

fn wav_header(rate: u32) -> [u8; 44] {
    let mut h = [0u8; 44];
    let mut put = |at: usize, b: &[u8]| h[at..at + b.len()].copy_from_slice(b);
    put(0, b"RIFF");
    put(4, &(ENDLESS - 8).to_le_bytes());
    put(8, b"WAVEfmt ");
    put(16, &16u32.to_le_bytes());
    put(20, &1u16.to_le_bytes());
    put(22, &2u16.to_le_bytes());
    put(24, &rate.to_le_bytes());
    put(28, &(rate * 4).to_le_bytes());
    put(32, &4u16.to_le_bytes());
    put(34, &16u16.to_le_bytes());
    put(36, b"data");
    put(40, &(ENDLESS - 44).to_le_bytes());
    h
}
