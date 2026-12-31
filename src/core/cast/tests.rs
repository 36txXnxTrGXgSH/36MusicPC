//! Diffusion vers un appareil simulé sur la boucle locale : il répond comme une télévision.

use super::*;
use crate::audio::mixer::MasterShared;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};

/// Ce que l'appareil simulé a reçu.
#[derive(Default)]
struct Heard {
    actions: Vec<String>,
    music: Vec<u8>,
    volume: u32,
    began: Option<Instant>,
    stopped: bool,
}

struct Tv {
    call: SocketAddr,
    heard: Arc<Mutex<Heard>>,
}

const SERVICES: [&str; 3] = ["AVTransport", "RenderingControl", "ConnectionManager"];

/// `wav` : l'appareil annonce le WAV. Sinon il ne lit que les échantillons bruts, et refuse le reste.
fn television(wav: bool) -> Tv {
    let heard = Arc::new(Mutex::new(Heard { volume: 23, ..Default::default() }));
    let web = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let at = web.local_addr().unwrap();
    let udp = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let call = udp.local_addr().unwrap();
    std::thread::spawn(move || {
        let mut data = [0; 1500];
        while let Ok((n, from)) = udp.recv_from(&mut data) {
            assert!(String::from_utf8_lossy(&data[..n]).contains("MediaRenderer"));
            let reply = format!("HTTP/1.1 200 OK\r\nEXT:\r\nLocation: http://{at}/desc.xml\r\nST: x\r\n\r\n");
            // Deux réponses : l'appareil ne doit apparaître qu'une fois.
            for _ in 0..2 {
                udp.send_to(reply.as_bytes(), from).unwrap();
            }
        }
    });
    let shared = heard.clone();
    std::thread::spawn(move || {
        for s in web.incoming().flatten() {
            let heard = shared.clone();
            std::thread::spawn(move || serve(s, &heard, wav));
        }
    });
    Tv { call, heard }
}

fn serve(stream: TcpStream, heard: &Arc<Mutex<Heard>>, wav: bool) {
    let mut reader = BufReader::new(stream);
    let (mut head, mut size) = (String::new(), 0);
    loop {
        let from = head.len();
        if reader.read_line(&mut head).unwrap_or(0) == 0 || head[from..].trim().is_empty() {
            break;
        }
        if let Some(v) = head[from..].to_lowercase().strip_prefix("content-length:") {
            size = v.trim().parse().unwrap();
        }
    }
    let mut body = vec![0; size];
    reader.read_exact(&mut body).unwrap();
    let body = String::from_utf8(body).unwrap();
    let mut stream = reader.into_inner();
    let mut say = |status: &str, text: &str| {
        let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n{text}", text.len());
        stream.write_all(head.as_bytes()).unwrap();
    };
    if head.starts_with("GET /desc.xml") {
        let list: String = SERVICES
            .iter()
            .map(|s| {
                format!(
                    "<service><serviceType>urn:schemas-upnp-org:service:{s}:1</serviceType>\
                     <controlURL>/ctl/{s}</controlURL></service>"
                )
            })
            .collect();
        return say(
            "200 OK",
            &format!(
                "<?xml version=\"1.0\"?><root><device><friendlyName>Télé &amp; salon</friendlyName>\
                 <manufacturer>Essai</manufacturer><modelName>Modèle 1</modelName><UDN>uuid:essai</UDN>\
                 <serviceList>{list}</serviceList></device></root>"
            ),
        );
    }
    let action =
        head.lines().find_map(|l| l.split_once('#')).map(|(_, a)| a.trim_matches(['"', ' ']).to_string());
    let action = action.unwrap_or_default();
    heard.lock().actions.push(action.clone());
    let mut inside = String::new();
    match action.as_str() {
        "GetProtocolInfo" => {
            let sink = if wav { "http-get:*:audio/x-wav:*,http-get:*:audio/mpeg:*" } else { "" };
            inside = format!("<Source></Source><Sink>{sink}</Sink>");
        }
        "SetAVTransportURI" => {
            let url = body.split_once("<CurrentURI>").unwrap().1.split_once("</CurrentURI>").unwrap().0;
            if !wav && url.ends_with(".wav") {
                return say("500 Error", "<e><errorDescription>Illegal MIME-Type</errorDescription></e>");
            }
            let (url, heard) = (url.to_string(), heard.clone());
            std::thread::spawn(move || listen(&url, &heard));
        }
        "Stop" => heard.lock().stopped = true,
        "GetTransportInfo" => {
            let s = if heard.lock().stopped { "STOPPED" } else { "PLAYING" };
            inside = format!("<CurrentTransportState>{s}</CurrentTransportState>");
        }
        "GetPositionInfo" => {
            // Une seconde de réserve avant de jouer, et des secondes entières.
            let t = heard.lock().began.map_or(0, |b| b.elapsed().as_secs().saturating_sub(1));
            inside = format!("<RelTime>0:00:{t:02}</RelTime>");
        }
        "GetVolume" => inside = format!("<CurrentVolume>{}</CurrentVolume>", heard.lock().volume),
        "SetVolume" => {
            let v = body.split_once("<DesiredVolume>").unwrap().1.split_once('<').unwrap().0;
            heard.lock().volume = v.parse().unwrap();
        }
        _ => {}
    }
    say(
        "200 OK",
        &format!(
            "<s:Envelope><s:Body><u:{action}Response>{inside}</u:{action}Response></s:Body></s:Envelope>"
        ),
    );
}

fn listen(url: &str, heard: &Mutex<Heard>) {
    let (host, path) = url.strip_prefix("http://").unwrap().split_once('/').unwrap();
    let mut s = TcpStream::connect(host).unwrap();
    s.write_all(format!("GET /{path} HTTP/1.1\r\nHost: {host}\r\n\r\n").as_bytes()).unwrap();
    let mut reader = BufReader::new(s);
    let mut line = String::new();
    while line != "\r\n" {
        line.clear();
        reader.read_line(&mut line).unwrap();
    }
    {
        let mut h = heard.lock();
        (h.began, h.stopped) = (Some(Instant::now()), false);
        h.music.clear();
    }
    let mut part = [0; 4096];
    while let Ok(n) = reader.read(&mut part) {
        if n == 0 || heard.lock().stopped {
            break;
        }
        heard.lock().music.extend_from_slice(&part[..n]);
    }
}

fn until(what: &str, secs: u64, f: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        if f() {
            return;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    panic!("attendu : {what}");
}

/// Un moteur qui joue un la, à la cadence réelle.
fn playing(master: &Arc<MasterShared>, stop: &Arc<AtomicBool>) -> std::thread::JoinHandle<()> {
    let (master, stop) = (master.clone(), stop.clone());
    std::thread::spawn(move || {
        let (started, mut at) = (Instant::now(), 0u64);
        while !stop.load(Ordering::Relaxed) {
            let due = started.elapsed().as_millis() as u64 * 48;
            let block: Vec<f32> = (at..due)
                .flat_map(|i| [(i as f32 / 48_000.0 * 440.0 * std::f32::consts::TAU).sin() * 0.5; 2])
                .collect();
            at = due;
            if let Some(c) = master.cast.lock().as_mut() {
                let _ = c.push_entire_slice(&block);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    })
}

/// Crête et fréquence, d'après les passages par zéro de la voie de gauche.
fn measure(pcm: &[u8], read: fn([u8; 2]) -> i16) -> (f32, f32) {
    let left: Vec<f32> =
        pcm.as_chunks::<4>().0.iter().map(|f| f32::from(read([f[0], f[1]])) / 32_768.0).collect();
    let ups = left.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
    (left.iter().fold(0.0, |a: f32, b| a.max(b.abs())), ups as f32 * 48_000.0 / left.len() as f32)
}

fn cast(wav: bool, check: impl Fn(&Caster, &Tv, &Arc<MasterShared>, &Arc<Tap>)) {
    let tv = television(wav);
    let (master, tap) = (Arc::new(MasterShared::default()), Arc::new(Tap::default()));
    let (tx, orders) = crossbeam_channel::unbounded();
    let home = OutputConfig { device: Some("casque".into()), exclusive: true, dop: true };
    let caster = Caster::new(master.clone(), tap.clone(), tx, home.clone());
    let stop = Arc::new(AtomicBool::new(false));
    let music = playing(&master, &stop);
    let core = caster.0.clone();
    let done = AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| {
            dlna::search_from(&[Ipv4Addr::LOCALHOST], tv.call, &|| !done.load(Ordering::Relaxed), |r| {
                core.found(Device {
                    id: r.id.clone(),
                    name: r.name.clone(),
                    detail: r.model.clone(),
                    way: Way::Wifi,
                    near: Near::Ready,
                });
                core.state.lock().renderers.push(r);
            });
        });
        until("appareil trouvé", 5, || !caster.view().devices.is_empty());
        done.store(true, Ordering::Relaxed);
    });
    let view = caster.view();
    assert_eq!(view.devices.len(), 1);
    assert_eq!(
        (view.devices[0].name.as_str(), view.devices[0].detail.as_str()),
        ("Télé & salon", "Essai Modèle 1")
    );
    caster.send("uuid:essai");
    until("diffusion en cours", 20, || caster.is_on());
    // Le mode exclusif attend la fin, et l'ordinateur se tait.
    let engine::Command::SetOutput(c) = orders.recv().unwrap() else { panic!() };
    assert_eq!((c.device.as_deref(), c.exclusive, c.dop), (Some("casque"), false, false));
    assert!(master.casting.load(Ordering::Relaxed));
    check(&caster, &tv, &master, &tap);
    caster.stop();
    until("appareil arrêté", 5, || tv.heard.lock().stopped && !master.casting.load(Ordering::Relaxed));
    let engine::Command::SetOutput(c) = orders.recv().unwrap() else { panic!() };
    assert_eq!(c, home);
    assert!(master.cast.lock().is_none() && caster.volume().is_none() && caster.late() == 0.0);
    assert_eq!(caster.view().status, Status::Off);
    stop.store(true, Ordering::Relaxed);
    music.join().unwrap();
}

#[test]
fn music_reaches_a_television() {
    cast(true, |caster, tv, _, tap| {
        // Le volume de l'appareil reste le sien, puis suit le curseur.
        assert_eq!(caster.volume(), Some((0.23, false)));
        caster.set_volume(Some(0.4), None);
        until("volume réglé", 3, || tv.heard.lock().volume == 40);
        caster.set_volume(None, Some(true));
        until("son coupé", 3, || tv.heard.lock().volume == 0);
        until("musique reçue", 5, || tv.heard.lock().music.len() > 48_000 * 4 * 2);
        let music = tv.heard.lock().music.clone();
        assert_eq!((&music[..4], &music[8..16]), (&b"RIFF"[..], &b"WAVEfmt "[..]));
        let (peak, pitch) = measure(&music[44 + 48_000..44 + 48_000 * 5], i16::from_le_bytes);
        assert!((peak - 0.5).abs() < 0.02 && (pitch - 440.0).abs() < 8.0, "crête {peak}, {pitch} Hz");
        // Une seconde de réserve dans l'appareil : l'image l'attend.
        until("retard mesuré", 12, || (0.7..1.7).contains(&caster.late()));
        assert!(tap.late.get() > 0.7);
    });
}

#[test]
fn a_device_that_refuses_wav_gets_raw_sound() {
    cast(false, |_, tv, _, _| {
        until("musique reçue", 5, || tv.heard.lock().music.len() > 48_000 * 4);
        let music = tv.heard.lock().music.clone();
        let (peak, pitch) = measure(&music[48_000..48_000 * 3], i16::from_be_bytes);
        assert!((peak - 0.5).abs() < 0.02 && (pitch - 440.0).abs() < 12.0, "crête {peak}, {pitch} Hz");
        let h = tv.heard.lock();
        assert_eq!(h.actions.iter().filter(|a| *a == "SetAVTransportURI").count(), 2);
    });
}

#[test]
fn a_device_stopped_by_its_remote_gives_the_sound_back() {
    let seen = Mutex::new(None);
    cast(true, |caster, tv, master, _| {
        tv.heard.lock().stopped = true;
        until("le son revient", 12, || matches!(caster.view().status, Status::Off));
        assert!(!master.casting.load(Ordering::Relaxed));
        *seen.lock() = caster.view().error;
    });
    assert!(seen.lock().as_ref().is_some_and(|e| e.contains("a arrêté la lecture")));
}

#[test]
fn a_lost_speaker_brings_the_sound_home() {
    let (tx, orders) = crossbeam_channel::unbounded();
    let caster = Caster::new(Arc::default(), Arc::default(), tx, OutputConfig::default());
    caster.0.found(Device {
        id: "wasapi:enceinte".into(),
        name: "Enceinte".into(),
        detail: String::new(),
        way: Way::Windows,
        near: Near::Ready,
    });
    assert_eq!(caster.lost(), None);
    caster.send("wasapi:enceinte");
    until("sortie choisie", 3, || caster.is_on());
    let engine::Command::SetOutput(c) = orders.recv().unwrap() else { panic!() };
    assert_eq!(c.device.as_deref(), Some("wasapi:enceinte"));
    assert_eq!(caster.lost().as_deref(), Some("Enceinte"));
    let engine::Command::SetOutput(c) = orders.recv().unwrap() else { panic!() };
    assert_eq!(c, OutputConfig::default());
}
