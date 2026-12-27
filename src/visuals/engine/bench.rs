//! Essais sur la vraie carte graphique, à lancer quand elle est libre :
//! `cargo test -p m36-visuals --release gpu_ -- --ignored --nocapture --test-threads 1`

use super::compose::{Compose, Draw, Stage, Studio};
use super::pace::TIERS;
use super::scene::{self, Blend, Layer};
use crate::gpu::{self, Key, Kind};
use crate::photo::Photo;
use crate::{Frame, Look, Options, Palette, Path, Visualizer};
use egui::{Color32, vec2};
use egui_wgpu::wgpu;
use m36_analyse::{Moment, SoundFrame};
use m36_core::avatar::AvatarState;
use std::sync::Arc;
use std::time::Instant;

pub struct Card {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub studio: Studio,
    view: wgpu::TextureView,
    size: [u32; 2],
}

fn wait<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
        std::thread::yield_now();
    }
}

pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

impl Card {
    pub fn new(size: [u32; 2]) -> Self {
        let adapter = wait(
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env())
                .request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    ..Default::default()
                }),
        )
        .unwrap();
        let info = adapter.get_info();
        println!("{} ({})", info.name, info.backend);
        let (device, queue) = wait(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: adapter.features()
                & (wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::RG11B10UFLOAT_RENDERABLE),
            ..Default::default()
        }))
        .unwrap();
        let studio = Studio::new(&device, &queue, FORMAT);
        let view = gpu::texture(&device, "essai", size, FORMAT);
        Self { device, queue, studio, view, size }
    }

    pub fn build(&mut self, key: Key) {
        while !self.studio.ready(&self.device, key) {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    /// Calcule une image et attend la fin. Rend la durée en millisecondes.
    pub fn show(&mut self, c: &Compose) -> f32 {
        let at = Instant::now();
        let mut e = self.device.create_command_encoder(&Default::default());
        self.studio.render(&self.device, &self.queue, &mut e, c);
        let mut pass = gpu::pass(&mut e, &self.view, None, None).forget_lifetime();
        self.studio.present(&mut pass);
        drop(pass);
        self.queue.submit([e.finish()]);
        self.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        at.elapsed().as_secs_f32() * 1000.0
    }

    /// Dessine n'importe quoi dans l'image d'essai et attend la fin.
    pub fn run(
        &mut self,
        work: impl FnOnce(&wgpu::Device, &wgpu::Queue, &mut wgpu::CommandEncoder, &wgpu::TextureView),
    ) {
        let mut e = self.device.create_command_encoder(&Default::default());
        work(&self.device, &self.queue, &mut e, &self.view);
        self.queue.submit([e.finish()]);
        self.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    }

    pub fn pixels(&self) -> Vec<[u8; 4]> {
        let [w, h] = self.size;
        let row = (w * 4).div_ceil(256) * 256;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row * h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut e = self.device.create_command_encoder(&Default::default());
        e.copy_texture_to_buffer(
            self.view.texture().as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.queue.submit([e.finish()]);
        buffer.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
        self.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let data = buffer.slice(..).get_mapped_range().unwrap();
        let mut out = Vec::new();
        for y in 0..h as usize {
            let line = &data[y * row as usize..][..w as usize * 4];
            out.extend(line.chunks(4).map(|p| [p[0], p[1], p[2], p[3]]));
        }
        out
    }

    pub fn save(&self, path: &std::path::Path) {
        let bytes: Vec<u8> = self.pixels().iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
        image::save_buffer(path, &bytes, self.size[0], self.size[1], image::ExtendedColorType::Rgb8).unwrap();
    }
}

/// Un son fabriqué, pour `t` en secondes : 120 battements par minute.
pub fn sound(t: f64) -> SoundFrame {
    let phase = (t * 2.0).fract() as f32;
    let beat = (-phase * 6.0).exp();
    let mut f = SoundFrame {
        beat,
        beat_count: (t * 2.0) as u32,
        bass: 0.35 + 0.5 * beat,
        energy: 0.55,
        rms: [0.4, 0.38],
        level1: [0.4 + 0.5 * beat, 0.5, 0.4],
        level2: [0.5, 0.7 * beat + 0.2, 0.5, 0.45, 0.4, 0.35, 0.4],
        onsets: [beat, 0.4, 0.3],
        bpm: 120.0,
        steady: 0.8,
        key: 14,
        centroid: 0.45,
        ..Default::default()
    };
    for (i, b) in f.bands.iter_mut().enumerate() {
        let x = i as f32 / 63.0;
        *b = (0.75 - 0.45 * x + 0.25 * (t as f32 * 3.0 + i as f32 * 0.7).sin()).clamp(0.02, 1.0);
    }
    f.peaks = f.bands;
    for (i, w) in f.wave.iter_mut().enumerate() {
        *w = [(i as f32 * 0.05).sin() * 0.4, (i as f32 * 0.05).cos() * 0.35];
    }
    f.chroma = std::array::from_fn(|i| if [2, 5, 9].contains(&i) { 0.9 } else { 0.15 });
    f
}

pub fn frame<'a>(t: f64, s: &'a SoundFrame, options: &'a Options, look: Look, tier: usize) -> Frame<'a> {
    Frame {
        sound: s,
        dt: 1.0 / 60.0,
        time: t,
        playing: true,
        position: t,
        duration: 200.0,
        title: "Essai",
        artist: "Personne",
        album: "Rien",
        year: Some(2026),
        quality: "FLAC",
        cover: None,
        lyrics: None,
        artist_info: None,
        stream: None,
        avatar: AvatarState::Idle,
        palette: Palette {
            background: Color32::from_rgb(12, 14, 22),
            surface: Color32::from_rgb(30, 34, 46),
            text: Color32::WHITE,
            text_dim: Color32::GRAY,
            accent: Color32::from_rgb(80, 200, 255),
            secondary: Color32::from_rgb(255, 120, 60),
        },
        options,
        look,
        map: None,
        moment: Moment {
            since_beat: (t * 2.0).fract() as f32 * 0.5,
            beat_phase: (t * 2.0).fract() as f32,
            bar_phase: (t * 0.5).fract() as f32,
            bar: (t * 0.5) as usize,
            level: 0.6,
            next_in: 8.0,
            ..Default::default()
        },
        tier: &TIERS[tier],
        backdrop: true,
        path: Path { id: 1, travel: t * 5.0 },
    }
}

pub fn options() -> Options {
    Options {
        slideshow_dir: None,
        slideshow_secs: 8.0,
        slideshow_on_beat: false,
        slideshow_first: None,
        slideshow_title: false,
        particles: None,
        transition: None,
    }
}

fn draw(shader: gpu::Shader, l: &Layer) -> Draw {
    Draw {
        name: l.animation.clone(),
        shader,
        blend: l.blend,
        opacity: l.opacity,
        pan: l.pan,
        zoom: l.zoom,
        mirror: l.mirror,
        invert: l.invert,
    }
}

pub fn compose(size: [u32; 2], layers: Vec<Draw>, glow: f32, tier: usize) -> Compose {
    Compose {
        ctx: egui::Context::default(),
        size: size.map(|v| v as f32),
        scale: TIERS[tier].scale(size.map(|v| v as f32)),
        now: Some(Stage { layers, base: Color32::BLACK }),
        old: None,
        fade: 1.0,
        glow,
        warm: Vec::new(),
    }
}

/// Toutes les couches d'une scène, sauf celles que dessine l'interface.
pub fn stage(s: &scene::Scene, visuals: &mut [Box<dyn Visualizer>], t: f64, tier: usize) -> Vec<Draw> {
    let (snd, o) = (sound(t), options());
    s.active()
        .filter_map(|(i, l)| {
            let look = Look { variant: l.variant, intensity: l.intensity, from_image: false };
            let v = visuals.iter_mut().find(|v| v.info().id == l.animation)?;
            let mut f = frame(t, &snd, &o, look, tier);
            // Comme dans l'application, chaque couche affichée a son numéro.
            f.path.id = s.name.bytes().fold(i as u64, |h, b| h.wrapping_mul(31).wrapping_add(u64::from(b)))
                % 1_000_003;
            let initial = m36_core::config::VisualLook::initial(&l.animation);
            let own = (initial.colors == m36_core::config::VisualColors::Custom).then_some(initial.custom);
            if let Some(c) = l.colors.or(own) {
                [f.palette.accent, f.palette.secondary, f.palette.background] =
                    c.map(|c| Color32::from_rgb(c[0], c[1], c[2]));
            }
            v.shader(&f).map(|sh| draw(sh, l))
        })
        .collect()
}

fn median(mut v: Vec<f32>) -> f32 {
    v.sort_by(f32::total_cmp);
    v[v.len() / 2]
}

/// Temps de calcul de chaque variante, puis de chaque scène, en 1080p.
#[test]
#[ignore = "mesure sur la carte graphique"]
fn gpu_bench() {
    let size = [1920, 1080];
    let mut card = Card::new(size);
    let o = options();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("essai.png");
    image::RgbaImage::from_fn(1920, 1080, |x, y| {
        let inside = x.abs_diff(960).pow(2) + y.abs_diff(540).pow(2) < 300 * 300;
        image::Rgba(if inside { [230, 90, 40, 255] } else { [10, 14, 30, 255] })
    })
    .save(&path)
    .unwrap();
    let photo = Arc::new(Photo::load(&path).unwrap());
    let mut worst = 0.0f32;
    let mut slowest = 0;
    for kind in Kind::ALL {
        let parts = if kind == Kind::Photo { 12 } else { 1 };
        let mut built = Vec::new();
        for part in 0..parts {
            let at = Instant::now();
            card.build(Key { kind, part });
            built.push(at.elapsed().as_millis());
        }
        let mut costs = Vec::new();
        for variant in 0..if kind == Kind::Photo { 12 } else { kind.variants().len().max(1) } {
            let times = (0..16)
                .map(|i| {
                    let t = 20.0 + f64::from(i) * 0.7;
                    let s = sound(t);
                    let look = Look { variant, intensity: 1.0, from_image: false };
                    let f = frame(t, &s, &o, look, 0);
                    let colors = [f.palette.accent, f.palette.secondary, f.palette.background];
                    let shader = if kind == Kind::Photo {
                        let photos =
                            gpu::Photos { now: photo.clone(), before: photo.clone(), stills: [None, None] };
                        let scene = gpu::PhotoScene {
                            photos,
                            style: variant,
                            age: 5.0,
                            step: 1.0,
                            drift: vec2(0.3, 0.2),
                            particles: 1,
                            transition: 0,
                            seed: 0.3,
                            center: vec2(0.5, 0.5),
                        };
                        gpu::photo(scene, &f, colors)
                    } else {
                        gpu::shader(kind, &f, colors)
                    };
                    card.show(&compose(size, vec![draw(shader, &Layer::default())], 0.0, 0))
                })
                .collect();
            costs.push(median(times));
        }
        worst = costs.iter().fold(worst, |a, b| a.max(*b));
        slowest = slowest.max(*built.iter().max().unwrap());
        let list: Vec<_> = costs.iter().map(|c| format!("{c:.1}")).collect();
        println!("{kind:?} : prêt en {built:?} ms ; {} ms par image", list.join(" / "));
    }
    let mut visuals = crate::registry();
    for s in scene::builtin() {
        for tier in [0, 2, 4] {
            let times = (0..16)
                .map(|i| {
                    let t = 20.0 + f64::from(i) * 0.7;
                    let glow = if TIERS[tier].effects { s.glow } else { 0.0 };
                    card.show(&compose(size, stage(&s, &mut visuals, t, tier), glow, tier))
                })
                .collect();
            let ms = median(times);
            print!("{}{ms:.1}", if tier == 0 { format!("{} : ", s.name) } else { " / ".into() });
            worst = worst.max(ms);
        }
        println!(" ms");
    }
    println!("image la plus lente : {worst:.1} ms ; construction la plus longue : {slowest} ms");
    assert!(worst < 16.6, "{worst} ms par image");
}

/// Les mélanges, mesurés sur l'image rendue : deux couches unies suffisent à les vérifier.
#[test]
#[ignore = "utilise la carte graphique"]
fn gpu_blends() {
    let mut card = Card::new([16, 16]);
    let (below, above) = ([0.6, 0.3, 0.1], [0.2, 0.5, 0.8]);
    let luma = 0.3 * above[0] + 0.59 * above[1] + 0.11 * above[2];
    let step = |a: f32, b: f32, x: f32| {
        let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    for (blend, name) in Blend::ALL {
        for opacity in [1.0, 0.4] {
            card.studio.try_blend(&card.device, &card.queue, &card.view, [below, above], blend, opacity);
            let p = card.pixels()[8 * 16 + 8];
            let want: [f32; 3] = std::array::from_fn(|i| {
                let (b, c, o) = (below[i], above[i], opacity);
                match blend {
                    Blend::Replace => b + (c - b) * o,
                    Blend::Add => (b + c * o).min(1.0),
                    Blend::Screen => 1.0 - (1.0 - b) * (1.0 - c * o),
                    Blend::Multiply => b * (1.0 + (c - 1.0) * o),
                    Blend::Alpha => b + (c - b) * step(0.03, 0.35, 0.8) * o,
                    Blend::Mask => b * (1.0 + (step(0.04, 0.55, luma) - 1.0) * o),
                    // Une couche unie n'a pas de pente : rien ne bouge.
                    Blend::React => b,
                }
            });
            for i in 0..3 {
                let v = f32::from(p[i]) / 255.0;
                assert!((v - want[i]).abs() < 0.012, "{name} à {opacity} : {p:?}, attendu {want:?}");
            }
        }
        println!("{name} : exact");
    }
}

/// Cinq cents changements de scène, avec leurs fondus : la mémoire de la carte ne grossit pas.
#[test]
#[ignore = "utilise la carte graphique"]
fn gpu_many_changes() {
    let size = [640, 360];
    let mut card = Card::new(size);
    let mut visuals = crate::registry();
    let scenes = scene::builtin();
    for s in &scenes {
        for d in stage(s, &mut visuals, 1.0, 0) {
            card.build(d.shader.key);
        }
    }
    let mut counts = Vec::new();
    for i in 0..500 {
        let t = f64::from(i) * 0.1;
        let (a, b) = (&scenes[i as usize % scenes.len()], &scenes[(i as usize + 1) % scenes.len()]);
        let mut c = compose(size, stage(b, &mut visuals, t, 0), b.glow, 0);
        c.old = Some(Stage { layers: stage(a, &mut visuals, t, 0), base: Color32::BLACK });
        c.fade = (i % 10) as f32 / 10.0;
        card.show(&c);
        if i % 100 == 99 {
            let r = card.device.generate_allocator_report().map(|r| r.total_allocated_bytes);
            counts.push(r.unwrap_or(0));
        }
    }
    println!("mémoire de la carte : {counts:?}");
    assert!(counts[4] <= counts[1] + counts[1] / 20, "{counts:?}");
}

/// Images de chaque scène, pour les regarder : `M36_SORTIE=dossier`. `M36_DUREE` compte les images
/// calculées, `M36_CHAQUE` l'écart entre deux images gardées.
#[test]
#[ignore = "produit des images"]
fn gpu_pictures() {
    let Some(out) = std::env::var_os("M36_SORTIE").map(std::path::PathBuf::from) else { return };
    let size = [960, 540];
    let mut card = Card::new(size);
    let mut visuals = crate::registry();
    let only = std::env::var("M36_ECRANS").unwrap_or_default();
    let number =
        |name: &str, usual: u32| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(usual);
    let count = number("M36_DUREE", 40);
    let each = number("M36_CHAQUE", count);
    let mut singles = Vec::new();
    for v in &visuals {
        for (i, n) in v.variants().iter().enumerate() {
            let l = Layer { variant: i, ..Layer::new(v.info().id) };
            let name = format!("{}-{i}-{n}", v.info().id);
            singles.push(scene::Scene { name, layers: vec![l], ..Default::default() });
        }
    }
    for s in
        scene::builtin().into_iter().chain(singles).filter(|s| only.split(',').any(|o| s.name.contains(o)))
    {
        // Quelques images d'élan, pour les effets qui s'accumulent.
        for i in 0..count {
            let layers = stage(&s, &mut visuals, 21.0 + f64::from(i) / 60.0, 0);
            if layers.is_empty() {
                break;
            }
            layers.iter().for_each(|d| card.build(d.shader.key));
            card.show(&compose(size, layers, s.glow, 0));
            if i % each == each - 1 {
                let name = if each < count { format!("{}-{:05}", s.name, i + 1) } else { s.name.clone() };
                card.save(&out.join(format!("{name}.png")));
            }
        }
    }
}

/// Un morceau redonne toujours le même monde ; un autre morceau en donne un différent.
#[test]
#[ignore = "utilise la carte graphique"]
fn gpu_worlds() {
    let size = [320, 180];
    let mut card = Card::new(size);
    let o = options();
    let mut id = 100;
    let mut world = |card: &mut Card, kind: Kind, variant: usize, title: &str| {
        card.build(Key { kind, part: 0 });
        id += 1;
        for i in 0..90 {
            let t = 5.0 + f64::from(i) / 60.0;
            let s = sound(t);
            let look = Look { variant, intensity: 1.0, from_image: false };
            let mut f = Frame { title, ..frame(t, &s, &o, look, 0) };
            f.path.id = id;
            let colors = [f.palette.accent, f.palette.secondary, f.palette.background];
            let shader = gpu::shader(kind, &f, colors);
            card.show(&compose(size, vec![draw(shader, &Layer::default())], 0.0, 0));
        }
        card.pixels()
    };
    let apart = |a: &[[u8; 4]], b: &[[u8; 4]]| {
        let sum: u64 =
            a.iter().zip(b).map(|(a, b)| (0..3).map(|i| u64::from(a[i].abs_diff(b[i]))).sum::<u64>()).sum();
        sum as f64 / a.len() as f64
    };
    for kind in [Kind::Land, Kind::Swarm, Kind::Solid, Kind::Grid] {
        for (v, name) in kind.variants().iter().enumerate() {
            let a = world(&mut card, kind, v, "Un titre");
            let b = world(&mut card, kind, v, "Un titre");
            let c = world(&mut card, kind, v, "Un autre titre");
            let (same, other) = (apart(&a, &b), apart(&a, &c));
            let light = a.iter().map(|p| u64::from(p[0].max(p[1]).max(p[2]))).sum::<u64>() / a.len() as u64;
            println!(
                "{name} : lumière {light}, écart {same:.2} pour le même morceau, {other:.2} pour un autre"
            );
            assert!(light > 4, "{name} est noir");
            // Seuls les ciels, les reliefs et les formes changent ; la pluie reste de la pluie.
            assert!(same < 1.0, "{name} n'est pas reproductible");
            assert!(kind != Kind::Land || other > 3.0, "{name} ne dépend pas du morceau");
        }
    }
}
