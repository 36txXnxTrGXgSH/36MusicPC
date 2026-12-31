//! Lecture d'un flux HTTP du réseau local. Refuse toute adresse publique : l'application ne
//! sort jamais sur Internet. N'est appelé que pour une adresse saisie par l'utilisateur.

use super::decode::{self, SymphoniaSource};
use super::{Source, SourceInfo};
use crate::{CoreError, Result};
use crossbeam_channel::{Receiver, TryRecvError, bounded};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{IpAddr, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};
use symphonia::core::io::MediaSource;

const TIMEOUT: Duration = Duration::from_secs(4);

pub(crate) fn is_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => v.is_loopback() || v.is_private() || v.is_link_local(),
        IpAddr::V6(v) => v.is_loopback() || v.is_unique_local() || v.is_unicast_link_local(),
    }
}

struct Url<'a> {
    host: &'a str,
    port: u16,
    path: &'a str,
}

fn parse(url: &str) -> Result<Url<'_>> {
    let bad = || CoreError::Invalid("adresse attendue : http://hôte:port/chemin".into());
    let rest = url.trim().strip_prefix("http://").ok_or_else(bad)?;
    let (authority, path) = rest.find('/').map_or((rest, "/"), |i| rest.split_at(i));
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (h, p.parse().map_err(|_| bad())?),
        None => (authority, 80),
    };
    if host.is_empty() || path.contains(['\r', '\n', ' ']) {
        return Err(bad());
    }
    Ok(Url { host, port, path })
}

/// Corps de la réponse HTTP, avec ou sans découpage en morceaux.
struct Body {
    inner: BufReader<TcpStream>,
    chunk: Option<usize>,
}

impl Read for Body {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let Some(left) = &mut self.chunk else { return self.inner.read(buf) };
        if *left == 0 {
            let mut text = String::new();
            while text.trim().is_empty() {
                if line(&mut self.inner, &mut text)? == 0 {
                    return Ok(0);
                }
            }
            let size = text.trim().split(';').next().unwrap_or("0");
            *left = usize::from_str_radix(size, 16).unwrap_or(0);
            if *left == 0 {
                return Ok(0);
            }
        }
        let n = buf.len().min(*left);
        let got = self.inner.read(&mut buf[..n])?;
        *left -= got;
        Ok(got)
    }
}

impl Seek for Body {
    fn seek(&mut self, _: SeekFrom) -> std::io::Result<u64> {
        Err(std::io::ErrorKind::Unsupported.into())
    }
}

impl MediaSource for Body {
    fn is_seekable(&self) -> bool {
        false
    }
    fn byte_len(&self) -> Option<u64> {
        None
    }
}

/// Un nom public n'est même pas cherché : la question partirait déjà sur Internet.
fn is_local_name(host: &str) -> bool {
    const LOCAL: [&str; 8] =
        [".local", ".lan", ".home", ".home.arpa", ".internal", ".localdomain", ".localhost", ".box"];
    let h = host.to_lowercase();
    host.parse::<IpAddr>().is_ok() || !h.contains('.') || LOCAL.iter().any(|l| h.ends_with(l))
}

/// Ligne de texte d'un serveur, bornée : il pourrait ne jamais aller à la ligne.
fn line(r: &mut impl BufRead, to: &mut String) -> std::io::Result<usize> {
    const LONGEST: u64 = 8192;
    to.clear();
    let n = r.take(LONGEST).read_line(to)?;
    if n as u64 == LONGEST { Err(std::io::ErrorKind::InvalidData.into()) } else { Ok(n) }
}

fn connect(url: &str) -> Result<(Body, Option<&'static str>)> {
    let u = parse(url)?;
    let far = || CoreError::Invalid("seules les adresses du réseau local sont lues".into());
    if !is_local_name(u.host) {
        return Err(far());
    }
    let addr = (u.host, u.port).to_socket_addrs()?.find(|a| is_local(a.ip())).ok_or_else(far)?;
    let mut stream = TcpStream::connect_timeout(&addr, TIMEOUT)?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    // Une seule écriture : certains serveurs ne lisent qu'une fois.
    let request = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: lecteur\r\nConnection: close\r\n\r\n",
        u.path, u.host
    );
    stream.write_all(request.as_bytes())?;
    let (status, body, ext) = head(stream)?;
    if status != 200 {
        return Err(CoreError::Decode(format!("réponse du flux : {status}")));
    }
    Ok((body, ext))
}

/// Réponse d'un appareil du réseau local : son code, puis son contenu.
pub(crate) fn reply(stream: TcpStream) -> Result<(u16, impl Read)> {
    head(stream).map(|(status, body, _)| (status, body))
}

fn head(stream: TcpStream) -> Result<(u16, Body, Option<&'static str>)> {
    let mut reader = BufReader::new(stream);
    let (mut text, started) = (String::new(), Instant::now());
    line(&mut reader, &mut text)?;
    let status = text.split_whitespace().nth(1).and_then(|s| s.parse().ok());
    let status = status.ok_or_else(|| CoreError::Decode(format!("réponse : {}", text.trim())))?;
    let (mut chunked, mut ext) = (false, None);
    loop {
        if line(&mut reader, &mut text)? == 0 || text.trim().is_empty() {
            break;
        }
        if started.elapsed() > TIMEOUT {
            return Err(CoreError::Decode("le serveur du flux ne répond pas comme prévu".into()));
        }
        let lower = text.to_lowercase();
        if let Some(v) = lower.strip_prefix("content-type:") {
            ext = [("mpeg", "mp3"), ("aac", "aac"), ("ogg", "ogg"), ("flac", "flac"), ("wav", "wav")]
                .iter()
                .find(|(k, _)| v.contains(k))
                .map(|(_, e)| *e);
        }
        chunked |= lower.starts_with("transfer-encoding:") && lower.contains("chunked");
    }
    Ok((status, Body { inner: reader, chunk: chunked.then_some(0) }, ext))
}

/// Un fil lit et décode ; le moteur ne prend que ce qui est prêt, sans jamais attendre.
pub struct FluxSource {
    info: SourceInfo,
    rx: Receiver<Vec<f32>>,
}

impl FluxSource {
    pub fn open(url: &str) -> Result<Self> {
        let (body, ext) = connect(url)?;
        let mut source =
            decode::guarded(|| decode::checked(Box::new(SymphoniaSource::open(Box::new(body), ext)?)))?;
        // Le premier bloc fixe la vraie fréquence.
        let mut first = Vec::new();
        source.read(&mut first)?;
        let info = SourceInfo { duration: None, ..source.info().clone() };
        let (tx, rx) = bounded(64);
        std::thread::Builder::new().name("flux".into()).spawn(move || {
            let mut block = first;
            while tx.send(std::mem::take(&mut block)).is_ok() {
                if !matches!(source.read(&mut block), Ok(true)) {
                    break;
                }
            }
        })?;
        Ok(Self { info, rx })
    }
}

impl Source for FluxSource {
    fn info(&self) -> &SourceInfo {
        &self.info
    }
    fn read(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        match self.rx.try_recv() {
            Ok(b) => {
                out.extend(b);
                Ok(true)
            }
            Err(TryRecvError::Empty) => Ok(true),
            Err(TryRecvError::Disconnected) => Ok(false),
        }
    }
    /// Un flux est en direct : on reste où il en est.
    fn seek(&mut self, _: f64) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_addresses_are_refused() {
        for bad in ["http://8.8.8.8/x.mp3", "https://exemple.fr/", "ftp://a", "http:///x"] {
            assert!(connect(bad).is_err(), "{bad}");
        }
        assert!(is_local("192.168.1.4".parse().unwrap()));
        assert!(!is_local("1.1.1.1".parse().unwrap()));
        for (host, ok) in [
            ("192.168.1.4", true),
            ("salon", true),
            ("nas.local", true),
            ("localhost", true),
            ("exemple.fr", false),
            ("local.exemple.fr", false),
        ] {
            assert_eq!(is_local_name(host), ok, "{host}");
        }
    }

    #[test]
    fn endless_answers_are_cut() {
        for head in ["HTTP/1.1 200 OK\r\nX: ", "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n"] {
            let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let port = server.local_addr().unwrap().port();
            std::thread::spawn(move || {
                let (mut s, _) = server.accept().unwrap();
                let _ = s.read(&mut [0u8; 512]).unwrap();
                s.write_all(head.as_bytes()).unwrap();
                // Une ligne qui ne finit jamais.
                while s.write_all(&[b'a'; 4096]).is_ok() {}
            });
            assert!(FluxSource::open(&format!("http://127.0.0.1:{port}/")).is_err());
        }
    }

    #[test]
    fn local_stream_is_decoded() {
        let dir = tempfile::tempdir().unwrap();
        let wav = super::super::decode::tests::sine_wav(dir.path(), "f.wav", 44_100, 0.5, 440.0);
        let bytes = std::fs::read(wav).unwrap();
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (mut s, _) = server.accept().unwrap();
            let mut req = [0u8; 512];
            let _ = s.read(&mut req).unwrap();
            s.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: audio/wav\r\n\r\n").unwrap();
            s.write_all(&bytes).unwrap();
        });
        let mut f = FluxSource::open(&format!("http://127.0.0.1:{port}/direct")).unwrap();
        let mut out = Vec::new();
        while f.read(&mut out).unwrap() {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(out.len(), 44_100);
    }
}
