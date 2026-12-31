//! Télévisions, enceintes et amplis du réseau local, par la norme UPnP (dite DLNA) : on les appelle, ils
//! répondent avec leur description, puis on leur dit où venir chercher la musique.

use crate::audio::flux::{self, is_local};
use crate::{CoreError, Result};
use std::collections::HashSet;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::time::{Duration, Instant};

const GROUP: (Ipv4Addr, u16) = (Ipv4Addr::new(239, 255, 255, 250), 1900);
const TIMEOUT: Duration = Duration::from_secs(4);
/// Une description dépasse rarement 20 Ko.
const LONGEST: u64 = 512 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Wav,
    /// Échantillons bruts, que toutes les télévisions DLNA savent lire.
    Raw,
}

impl Kind {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Raw => "pcm",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Format {
    pub kind: Kind,
    pub rate: u32,
    mime: String,
}

impl Format {
    pub fn mime(&self) -> String {
        match self.kind {
            Kind::Wav => self.mime.clone(),
            Kind::Raw => format!("audio/L16;rate={};channels=2", self.rate),
        }
    }

    pub fn features(&self) -> String {
        let name = if self.kind == Kind::Raw { "DLNA.ORG_PN=LPCM;" } else { "" };
        format!("{name}DLNA.ORG_OP=00;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000")
    }
}

/// Un appareil qui sait jouer de la musique envoyée par le réseau.
#[derive(Debug, Clone, PartialEq)]
pub struct Renderer {
    pub id: String,
    pub name: String,
    pub model: String,
    pub addr: SocketAddr,
    transport: Service,
    rendering: Option<Service>,
    manager: Option<Service>,
}

#[derive(Debug, Clone, PartialEq)]
struct Service {
    kind: String,
    control: String,
}

/// Contenu de la première balise de ce nom, avec ou sans préfixe.
fn tag<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let mut from = 0;
    while let Some(i) = xml[from..].find('<').map(|i| i + from) {
        let inside = &xml[i + 1..];
        let end = inside.find('>')?;
        let head = &inside[..end];
        let own = head.split([' ', '\t', '\r', '\n', '/']).next().unwrap_or("");
        if !head.starts_with('/') && own.rsplit(':').next() == Some(name) {
            if head.ends_with('/') {
                return Some("");
            }
            let body = &inside[end + 1..];
            return body.find(&format!("</{own}>")).map(|n| body[..n].trim());
        }
        from = i + 1 + end;
    }
    None
}

fn plain(s: &str) -> String {
    let s = s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'");
    s.replace("&amp;", "&").chars().filter(|c| !c.is_control()).take(80).collect()
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Chemin d'une adresse de la description. Une adresse vers un autre appareil est refusée.
fn path_on(url: &str, addr: SocketAddr) -> Option<String> {
    let path = match url.strip_prefix("http://") {
        Some(rest) => {
            let (host, path) = rest.find('/').map_or((rest, "/"), |i| rest.split_at(i));
            (host == addr.to_string()).then_some(path)?.to_string()
        }
        None if url.contains("://") => return None,
        None if url.starts_with('/') => url.to_string(),
        None => format!("/{url}"),
    };
    (!path.contains(['\r', '\n', ' '])).then_some(path)
}

/// Une question, une réponse. Rend le corps, même si l'appareil refuse.
fn exchange(addr: SocketAddr, method: &str, path: &str, extra: &str, body: &str) -> Result<(u16, String)> {
    if !is_local(addr.ip()) {
        return Err(CoreError::Invalid("adresse hors du réseau local".into()));
    }
    let mut stream = TcpStream::connect_timeout(&addr, TIMEOUT)?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nUser-Agent: 36MusicPC UPnP/1.0\r\nConnection: close\r\n\
         {extra}Content-Length: {}\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes())?;
    let (status, reply) = flux::reply(stream)?;
    let mut text = Vec::new();
    // Certains appareils gardent la connexion ouverte : ce qui est arrivé suffit.
    let mut limited = reply.take(LONGEST);
    let mut part = [0u8; 4096];
    loop {
        match limited.read(&mut part) {
            Ok(0) => break,
            Ok(n) => text.extend_from_slice(&part[..n]),
            Err(e) if text.is_empty() => return Err(e.into()),
            Err(_) => break,
        }
    }
    Ok((status, String::from_utf8_lossy(&text).into_owned()))
}

impl Renderer {
    /// Lit la description d'un appareil.
    pub fn read(addr: SocketAddr, path: &str) -> Result<Self> {
        let (status, xml) = exchange(addr, "GET", path, "", "")?;
        let odd = |what: &str| CoreError::Decode(format!("description sans {what}"));
        if status != 200 {
            return Err(CoreError::Decode(format!("réponse {status}")));
        }
        let service = |name: &str| {
            xml.split("<service>").skip(1).find_map(|s| {
                let kind = tag(s, "serviceType")?;
                kind.contains(&format!(":service:{name}:")).then_some(())?;
                Some(Service { kind: kind.into(), control: path_on(tag(s, "controlURL")?, addr)? })
            })
        };
        let maker = tag(&xml, "manufacturer").map(plain).unwrap_or_default();
        let model = tag(&xml, "modelName").map(plain).unwrap_or_default();
        let model = if model.to_lowercase().contains(&maker.to_lowercase()) {
            model
        } else {
            format!("{maker} {model}").trim().to_string()
        };
        Ok(Self {
            id: tag(&xml, "UDN").map(plain).ok_or_else(|| odd("identifiant"))?,
            name: tag(&xml, "friendlyName").map(plain).filter(|n| !n.is_empty()).ok_or_else(|| odd("nom"))?,
            model,
            addr,
            transport: service("AVTransport").ok_or_else(|| odd("lecture"))?,
            rendering: service("RenderingControl"),
            manager: service("ConnectionManager"),
        })
    }

    fn call(&self, s: &Service, action: &str, args: &[(&str, &str)]) -> Result<String> {
        let args: String = args.iter().map(|(k, v)| format!("<{k}>{}</{k}>", escape(v))).collect();
        let body = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?><s:Envelope \
             xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" \
             s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body>\
             <u:{action} xmlns:u=\"{}\">{args}</u:{action}></s:Body></s:Envelope>",
            s.kind
        );
        let head =
            format!("Content-Type: text/xml; charset=\"utf-8\"\r\nSOAPAction: \"{}#{action}\"\r\n", s.kind);
        let (status, text) = exchange(self.addr, "POST", &s.control, &head, &body)?;
        if status == 200 {
            return Ok(text);
        }
        let why = tag(&text, "errorDescription").map(plain).filter(|w| !w.is_empty());
        Err(CoreError::Decode(why.unwrap_or_else(|| format!("réponse {status}"))))
    }

    /// Formats à essayer, dans l'ordre. L'appareil annonce ce qu'il sait lire.
    pub fn formats(&self, rate: u32) -> Vec<Format> {
        let said = self.manager.as_ref().and_then(|m| self.call(m, "GetProtocolInfo", &[]).ok());
        let sink = said.as_deref().and_then(|t| tag(t, "Sink")).unwrap_or("").to_lowercase();
        // Le CD et la vidéo : les deux cadences que tout le monde accepte.
        let rate = if rate == 44_100 { 44_100 } else { 48_000 };
        let wavs = ["audio/wav", "audio/x-wav", "audio/wave"].into_iter().filter(|m| sink.contains(m));
        let named: Vec<&str> = wavs.collect();
        let raw = Format { kind: Kind::Raw, rate, mime: String::new() };
        let wav = |m: &str| Format { kind: Kind::Wav, rate, mime: m.into() };
        let first = wav(named.first().copied().unwrap_or("audio/wav"));
        // Sans WAV annoncé, les échantillons bruts passent d'abord.
        if named.is_empty() && sink.contains("audio/l16") { vec![raw, first] } else { vec![first, raw] }
    }

    pub fn play(&self, url: &str, f: &Format) -> Result<()> {
        let info = format!("http-get:*:{}:{}", f.mime(), f.features());
        let about = format!(
            "<DIDL-Lite xmlns=\"urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/\" \
             xmlns:dc=\"http://purl.org/dc/elements/1.1/\" \
             xmlns:upnp=\"urn:schemas-upnp-org:metadata-1-0/upnp/\"><item id=\"0\" parentID=\"-1\" \
             restricted=\"1\"><dc:title>36MusicPC</dc:title>\
             <upnp:class>object.item.audioItem.musicTrack</upnp:class>\
             <res protocolInfo=\"{}\">{}</res></item></DIDL-Lite>",
            escape(&info),
            escape(url)
        );
        let t = &self.transport;
        self.call(
            t,
            "SetAVTransportURI",
            &[("InstanceID", "0"), ("CurrentURI", url), ("CurrentURIMetaData", &about)],
        )?;
        self.call(t, "Play", &[("InstanceID", "0"), ("Speed", "1")]).map(|_| ())
    }

    pub fn stop(&self) {
        if let Err(e) = self.call(&self.transport, "Stop", &[("InstanceID", "0")]) {
            tracing::debug!("arrêt de l'appareil : {e}");
        }
    }

    /// Vrai seulement si l'appareil dit lui-même qu'il ne joue plus.
    pub fn stopped(&self) -> bool {
        let said = self.call(&self.transport, "GetTransportInfo", &[("InstanceID", "0")]);
        said.ok()
            .as_deref()
            .and_then(|t| tag(t, "CurrentTransportState"))
            .is_some_and(|s| matches!(s, "STOPPED" | "NO_MEDIA_PRESENT"))
    }

    /// Secondes jouées, si l'appareil les compte.
    pub fn position(&self) -> Option<f64> {
        let said = self.call(&self.transport, "GetPositionInfo", &[("InstanceID", "0")]).ok()?;
        seconds(tag(&said, "RelTime")?)
    }

    pub fn volume(&self) -> Option<f32> {
        let s = self.rendering.as_ref()?;
        let said = self.call(s, "GetVolume", &[("InstanceID", "0"), ("Channel", "Master")]).ok()?;
        let v: f32 = tag(&said, "CurrentVolume")?.parse().ok()?;
        Some((v / 100.0).clamp(0.0, 1.0))
    }

    pub fn set_volume(&self, level: f32) {
        let Some(s) = &self.rendering else { return };
        let wanted = format!("{:.0}", level.clamp(0.0, 1.0) * 100.0);
        let args = [("InstanceID", "0"), ("Channel", "Master"), ("DesiredVolume", wanted.as_str())];
        if let Err(e) = self.call(s, "SetVolume", &args) {
            tracing::debug!("volume de l'appareil : {e}");
        }
    }
}

/// « 0:01:23 » ou « 0:01:23.456 ».
fn seconds(text: &str) -> Option<f64> {
    let mut total = 0.0;
    let mut parts = 0;
    for p in text.split(':') {
        total = total * 60.0 + p.parse::<f64>().ok().filter(|v| (0.0..1e6).contains(v))?;
        parts += 1;
    }
    (parts == 3).then_some(total)
}

/// Adresses de ce PC sur les réseaux locaux.
fn own_addresses() -> Vec<Ipv4Addr> {
    let Ok(name) = std::env::var("COMPUTERNAME") else { return Vec::new() };
    let Ok(list) = (name.as_str(), 0u16).to_socket_addrs() else { return Vec::new() };
    let mut out: Vec<Ipv4Addr> = list
        .filter_map(|a| match a {
            SocketAddr::V4(v) => Some(*v.ip()),
            SocketAddr::V6(_) => None,
        })
        .filter(|ip| is_local((*ip).into()) && !ip.is_loopback())
        .collect();
    out.dedup();
    out
}

/// Appelle les appareils du réseau local et rend ceux qui savent jouer de la musique.
pub fn search(go: &dyn Fn() -> bool, found: impl FnMut(Renderer)) {
    let mut own = own_addresses();
    if own.is_empty() {
        own.push(Ipv4Addr::UNSPECIFIED);
    }
    search_from(&own, GROUP.into(), go, found);
}

pub(super) fn search_from(
    own: &[Ipv4Addr],
    group: SocketAddr,
    go: &dyn Fn() -> bool,
    mut found: impl FnMut(Renderer),
) {
    let sockets: Vec<UdpSocket> = own
        .iter()
        .filter_map(|ip| {
            let s = UdpSocket::bind((*ip, 0)).ok()?;
            s.set_read_timeout(Some(Duration::from_millis(120))).ok()?;
            // Le réseau local s'arrête au premier routeur.
            s.set_multicast_ttl_v4(2).ok()?;
            Some(s)
        })
        .collect();
    let mut seen = HashSet::new();
    let started = Instant::now();
    let mut calls = 0;
    let mut data = [0u8; 2048];
    // Trois appels, au cas où un paquet se perde ; les appareils ont deux secondes pour répondre.
    while go() && started.elapsed() < Duration::from_secs(9) && !sockets.is_empty() {
        if calls < 3 && started.elapsed() >= Duration::from_millis(calls * 2500) {
            calls += 1;
            for s in &sockets {
                let ask = format!(
                    "M-SEARCH * HTTP/1.1\r\nHOST: {group}\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\n\
                     ST: urn:schemas-upnp-org:device:MediaRenderer:1\r\n\r\n"
                );
                if let Err(e) = s.send_to(ask.as_bytes(), group) {
                    tracing::debug!("recherche sur le réseau : {e}");
                }
            }
        }
        for s in &sockets {
            let Ok((n, from)) = s.recv_from(&mut data) else { continue };
            let text = String::from_utf8_lossy(&data[..n]);
            let Some((addr, path)) = location(&text, from) else { continue };
            if !seen.insert((addr, path.clone())) {
                continue;
            }
            match Renderer::read(addr, &path) {
                Ok(r) => found(r),
                Err(e) => tracing::debug!("appareil {addr} ignoré : {e}"),
            }
        }
    }
}

/// Adresse de la description. Elle doit être sur l'appareil qui répond, et sur le réseau local.
fn location(reply: &str, from: SocketAddr) -> Option<(SocketAddr, String)> {
    let url = reply.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.trim().eq_ignore_ascii_case("location").then(|| v.trim())
    })?;
    let rest = url.strip_prefix("http://")?;
    let (host, path) = rest.find('/').map_or((rest, "/"), |i| rest.split_at(i));
    let addr: SocketAddr = host.parse().ok().or_else(|| Some(SocketAddr::new(host.parse().ok()?, 80)))?;
    let safe = addr.ip() == from.ip() && is_local(addr.ip()) && !path.contains(['\r', '\n', ' ']);
    safe.then(|| (addr, path.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_read_with_or_without_prefix() {
        let x =
            "<?xml version=\"1.0\"?><root xmlns=\"a\"><u:Name a=\"1\">Salon &amp; TV</u:Name><Empty/></root>";
        assert_eq!(tag(x, "Name").map(plain).as_deref(), Some("Salon & TV"));
        assert_eq!(tag(x, "Empty"), Some(""));
        assert_eq!(tag(x, "Autre"), None);
        assert_eq!(tag("<a", "a"), None);
        assert_eq!(seconds("0:01:05.500"), Some(65.5));
        assert_eq!(seconds("NOT_IMPLEMENTED"), None);
    }

    #[test]
    fn a_reply_cannot_send_us_elsewhere() {
        let from: SocketAddr = "192.168.1.20:1900".parse().unwrap();
        let ok = |url: &str| location(&format!("HTTP/1.1 200 OK\r\nLOCATION: {url}\r\n\r\n"), from);
        assert_eq!(
            ok("http://192.168.1.20:9197/dmr"),
            Some(("192.168.1.20:9197".parse().unwrap(), "/dmr".into()))
        );
        assert_eq!(ok("http://192.168.1.21:9197/dmr"), None);
        assert_eq!(ok("http://93.184.216.34/dmr"), None);
        assert_eq!(ok("https://192.168.1.20/dmr"), None);
        let addr = "192.168.1.20:9197".parse().unwrap();
        assert_eq!(path_on("http://192.168.1.20:9197/a", addr).as_deref(), Some("/a"));
        assert_eq!(path_on("http://10.0.0.1/a", addr), None);
        assert_eq!(path_on("upnp/control", addr).as_deref(), Some("/upnp/control"));
        assert!(exchange("93.184.216.34:80".parse().unwrap(), "GET", "/", "", "").is_err());
    }
}
