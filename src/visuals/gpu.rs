//! Shaders des visualiseurs : leur source, leur construction et leurs données.
//! L'empilement et l'affichage sont dans `engine::compose`.

use super::film::Still;
use super::photo::{Photo, half};
use super::world::{Pipes, Worlds};
use super::{Family, Frame, Info, Path, Visualizer};
use bytemuck::{Pod, Zeroable};
use egui::Color32;
use egui_wgpu::wgpu;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Délai avant de rendre la mémoire d'une animation qui n'est plus à l'écran.
const UNUSED: Duration = Duration::from_secs(12);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Spectrum,
    Waves,
    Particles,
    Milk,
    Ambience,
    Terrain,
    Tunnel,
    Sculpture,
    City,
    Fractal,
    Elements,
    Retro,
    Galaxy,
    Y2k,
    Eighties,
    Seventies,
    Modern,
    Organic,
    Land,
    Swarm,
    Solid,
    Grid,
    Photo,
}

/// Texte d'un shader. En développement, il est relu sur le disque et s'applique à chaud.
type Text = std::borrow::Cow<'static, str>;

#[cfg(debug_assertions)]
fn text(path: &str, built: &'static str) -> Text {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("shaders").join(path);
    std::fs::read_to_string(file).map_or(Text::Borrowed(built), Text::Owned)
}

#[cfg(not(debug_assertions))]
fn text(_: &str, built: &'static str) -> Text {
    Text::Borrowed(built)
}

macro_rules! wgsl {
    ($path:literal) => {
        text($path, include_str!(concat!("shaders/", $path)))
    };
}

/// Dernière modification des shaders, pour les reconstruire pendant qu'on les écrit.
#[cfg(debug_assertions)]
fn edited() -> Option<std::time::SystemTime> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("shaders");
    let dirs = [root.clone(), root.join("photo"), root.join("world")];
    let files = dirs.iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten();
    files.filter_map(|f| f.metadata().ok()?.modified().ok()).max()
}

/// Faux si la carte graphique ne sait pas faire tourner les mondes 3D.
static WORLDS: AtomicBool = AtomicBool::new(true);

pub(crate) fn compose_text() -> Text {
    wgsl!("compose.wgsl")
}

pub(crate) fn show_text() -> Text {
    wgsl!("show.wgsl")
}

pub(crate) fn allow_worlds(on: bool) {
    WORLDS.store(on, Ordering::Relaxed);
}

impl Kind {
    pub fn is_world(self) -> bool {
        matches!(self, Self::Land | Self::Swarm | Self::Solid | Self::Grid)
    }

    /// Ce qui remplace un monde 3D, et sa variante, sur une carte graphique limitée.
    fn simpler(self, variant: usize) -> (Self, usize) {
        match self {
            Self::Land => [(Self::Terrain, 1), (Self::Terrain, 2), (Self::City, 1)][variant.min(2)],
            Self::Swarm => (Self::Particles, variant),
            Self::Solid => (Self::Sculpture, variant),
            Self::Grid => (Self::City, 0),
            _ => (self, variant),
        }
    }

    pub const ALL: [Self; 23] = [
        Self::Spectrum,
        Self::Waves,
        Self::Particles,
        Self::Milk,
        Self::Ambience,
        Self::Terrain,
        Self::Tunnel,
        Self::Sculpture,
        Self::City,
        Self::Fractal,
        Self::Elements,
        Self::Retro,
        Self::Galaxy,
        Self::Y2k,
        Self::Eighties,
        Self::Seventies,
        Self::Modern,
        Self::Organic,
        Self::Land,
        Self::Swarm,
        Self::Solid,
        Self::Grid,
        Self::Photo,
    ];

    /// Noms des variantes, dans l'ordre des `case` du shader.
    pub fn variants(self) -> &'static [&'static str] {
        match self {
            Self::Spectrum => &["Segments", "Miroir", "Cercle", "Collines", "Points lumineux"],
            Self::Waves => &["Rubans", "Oscilloscope", "Reliefs", "Anneaux"],
            Self::Particles => &["Étoiles", "Hyperespace", "Lucioles", "Tourbillon"],
            Self::Milk => &["Classique", "Spirale", "Kaléidoscope", "Fumée"],
            Self::Ambience => &["Nuages", "Aurore", "Lampe à lave", "Dunes"],
            Self::Terrain => &["Route des années 80", "Montagnes", "Océan"],
            Self::Tunnel => &["Anneaux", "Hexagones", "Trou de ver"],
            Self::Sculpture => &["Sphère vivante", "Cristal", "Ruban torsadé", "Métal liquide"],
            Self::City => &["Tours de spectre", "Ville la nuit"],
            Self::Fractal => &["Mandala", "Cathédrale", "Julia"],
            Self::Elements => &["Feu", "Éclairs", "Encre", "Boule de plasma"],
            Self::Retro => &["Pluie de code", "Téléviseur", "Radar"],
            Self::Galaxy => &["Galaxie", "Nébuleuse", "Trou noir"],
            Self::Y2k => &["Barres miroir", "Afficheur", "Bulles", "Halo tournant"],
            Self::Eighties => &["Soleil et grille", "Triangles de néon", "Arcade", "Lasers"],
            Self::Seventies => &["Cercles", "Rubans", "Spirale", "Papier peint"],
            Self::Modern => &["Dégradé", "Vent", "Trame de points", "Verre cannelé"],
            Self::Organic => &["Liquide", "Orgue", "Tournesol", "Cellules"],
            Self::Land => &["Montagnes", "Archipel", "Ville filaire"],
            Self::Swarm => &["Pluie", "Explosion", "Constellation", "Fluide"],
            Self::Solid => &["Sphère", "Vinyle", "Nœud"],
            Self::Grid => &["Plaine", "Vague", "Colisée"],
            Self::Photo => &[],
        }
    }

    fn source(self) -> Text {
        match self {
            Self::Spectrum => wgsl!("spectrum.wgsl"),
            Self::Waves => wgsl!("waves.wgsl"),
            Self::Particles => wgsl!("particles.wgsl"),
            Self::Milk => wgsl!("milk_show.wgsl"),
            Self::Ambience => wgsl!("ambience.wgsl"),
            Self::Terrain => wgsl!("terrain.wgsl"),
            Self::Tunnel => wgsl!("tunnel.wgsl"),
            Self::Sculpture => wgsl!("sculpture.wgsl"),
            Self::City => wgsl!("city.wgsl"),
            Self::Fractal => wgsl!("fractal.wgsl"),
            Self::Elements => wgsl!("elements.wgsl"),
            Self::Retro => wgsl!("retro.wgsl"),
            Self::Galaxy => wgsl!("galaxy.wgsl"),
            Self::Y2k => wgsl!("y2k.wgsl"),
            Self::Eighties => wgsl!("eighties.wgsl"),
            Self::Seventies => wgsl!("seventies.wgsl"),
            Self::Modern => wgsl!("modern.wgsl"),
            Self::Organic => wgsl!("organic.wgsl"),
            Self::Land => wgsl!("world/land.wgsl"),
            Self::Swarm => wgsl!("world/swarm.wgsl"),
            Self::Solid => wgsl!("world/solid.wgsl"),
            Self::Grid => wgsl!("world/grid.wgsl"),
            Self::Photo => wgsl!("photo/base.wgsl"),
        }
    }
}

/// Images intermédiaires : dix bits par couleur, sans bandes visibles, au poids d'une image simple.
pub(crate) const CANVAS: wgpu::TextureFormat = wgpu::TextureFormat::Rgb10a2Unorm;
const FEEDBACK: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// Un effet du diaporama par shader : chacun se construit vite, à la première utilisation.
const EFFECTS: usize = 12;

fn effect(part: u8) -> Text {
    match usize::from(part) % EFFECTS {
        0 => wgsl!("photo/simple.wgsl"),
        1 => wgsl!("photo/silhouette.wgsl"),
        2 => wgsl!("photo/aura.wgsl"),
        3 => wgsl!("photo/neon.wgsl"),
        4 => wgsl!("photo/cercle.wgsl"),
        5 => wgsl!("photo/barres.wgsl"),
        6 => wgsl!("photo/profondeur.wgsl"),
        7 => wgsl!("photo/glitch.wgsl"),
        8 => wgsl!("photo/blocs.wgsl"),
        9 => wgsl!("photo/kaleidoscope.wgsl"),
        10 => wgsl!("photo/cassette.wgsl"),
        _ => wgsl!("photo/eau.wgsl"),
    }
}

/// Un shader à construire ; `part` distingue les effets du diaporama.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key {
    pub kind: Kind,
    pub part: u8,
}

impl Key {
    fn source(self) -> String {
        let own = self.kind.source();
        if self.kind == Kind::Photo {
            with_common(&format!("{own}\n{}", effect(self.part)))
        } else if self.kind.is_world() {
            with_common(&format!("{}\n{own}", wgsl!("world/base.wgsl")))
        } else {
            with_common(&own)
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct Uniforms {
    pub size: [f32; 2],
    pub time: f32,
    pub beat: f32,
    pub energy: f32,
    pub bass: f32,
    pub left: f32,
    pub right: f32,
    pub accent: [f32; 4],
    pub second: [f32; 4],
    pub back: [f32; 4],
    pub look: [f32; 4],
    pub photo: [f32; 4],
    pub drift: [f32; 4],
    pub subject: [f32; 4],
    pub bands: [f32; 64],
    pub wave: [f32; 256],
    pub layer: [f32; 4],
    pub shape: [f32; 4],
    pub level1: [f32; 4],
    pub level2: [[f32; 4]; 2],
    pub onset: [f32; 4],
    pub notes: [[f32; 4]; 3],
    pub place: [f32; 4],
    pub track: [f32; 4],
    pub walk: [f32; 4],
    pub peaks: [f32; 64],
    pub go: [f32; 4],
    pub ground: [f32; 4],
    pub eye: [f32; 4],
    pub side: [f32; 4],
    pub up: [f32; 4],
    pub ahead: [f32; 4],
    pub view: [[f32; 4]; 4],
    pub before: [[f32; 4]; 4],
}

/// Une image du diaporama et la précédente.
pub struct Photos {
    pub now: Arc<Photo>,
    pub before: Arc<Photo>,
    /// Nouvelle image d'une animation, pour chacune.
    pub stills: [Option<Arc<Still>>; 2],
}

/// Ce qu'un visualiseur demande à la carte graphique.
pub struct Shader {
    pub(crate) key: Key,
    pub(crate) uniforms: Uniforms,
    pub(crate) photos: Option<Photos>,
    pub(crate) path: Path,
}

/// Une image du diaporama et ce qui l'entoure.
pub struct PhotoScene {
    pub photos: Photos,
    pub style: usize,
    pub age: f32,
    /// Avancement de la transition, de 0 à 1.
    pub step: f32,
    pub drift: egui::Vec2,
    pub particles: usize,
    pub transition: usize,
    pub seed: f32,
    pub center: egui::Vec2,
}

pub(crate) fn rgba(c: Color32) -> [f32; 4] {
    [c.r(), c.g(), c.b(), 255].map(|v| f32::from(v) / 255.0)
}

fn uniforms(f: &Frame<'_>, colors: [Color32; 3]) -> Uniforms {
    let s = f.sound;
    let step = s.wave.len() / 256;
    let gain = 0.35 / s.rms[0].max(s.rms[1]).max(0.12);
    let m = &f.moment;
    let four = |i: usize| std::array::from_fn(|k| s.chroma[i * 4 + k]);
    let l = s.level2;
    // Sans carte du morceau, le temps écoulé se lit dans la retombée du temps fort.
    let since = if m.since_beat > 0.0 { m.since_beat } else { -s.beat.max(0.02).ln() / 6.0 };
    Uniforms {
        size: [1.0; 2],
        // Repli toutes les heures : un f32 perdrait sinon sa précision.
        time: (f.time % 3600.0) as f32,
        beat: s.beat,
        energy: s.energy,
        bass: s.bass,
        left: s.rms[0],
        right: s.rms[1],
        accent: rgba(colors[0]),
        second: rgba(colors[1]),
        back: rgba(colors[2]),
        look: [f.look.variant as f32, f.look.intensity, 0.0, 1.0],
        photo: [1.0; 4],
        drift: [0.0; 4],
        subject: [0.0, 0.0, 0.0, (s.beat_count % 1024) as f32],
        bands: s.bands,
        wave: std::array::from_fn(|i| {
            let w = s.wave[i * step];
            ((w[0] + w[1]) * 0.5 * gain).clamp(-1.0, 1.0)
        }),
        layer: [0.0, 1.0, 0.0, 1.0],
        shape: [0.0, 0.0, f.tier.amount, since],
        level1: [s.level1[0], s.level1[1], s.level1[2], m.mood as u8 as f32],
        level2: [[l[0], l[1], l[2], l[3]], [l[4], l[5], l[6], s.flux]],
        onset: [s.onsets[0], s.onsets[1], s.onsets[2], s.centroid],
        notes: [four(0), four(1), four(2)],
        place: [m.beat_phase, m.bar_phase, m.progress, m.next_in.min(600.0)],
        track: [f.seed(), s.key as f32, m.level, s.noise],
        walk: [
            if f.duration > 0.0 { (f.position / f.duration).clamp(0.0, 1.0) as f32 } else { 0.0 },
            (m.bar % 4096) as f32,
            (m.section % 256) as f32,
            f32::from(f.map.is_some()),
        ],
        peaks: s.peaks,
        go: [(f.path.travel % 8192.0) as f32, f.dt, if s.bpm > 30.0 { s.bpm } else { 100.0 }, 0.0],
        side: [0.0, 0.0, 0.0, f32::from(f.tier.effects)],
        // La caméra et le terrain sont placés au moment du dessin.
        ..Uniforms::zeroed()
    }
}

/// Demande un shader avec les couleurs données : vive, seconde, fond.
pub fn shader(kind: Kind, f: &Frame<'_>, colors: [Color32; 3]) -> Shader {
    let mut u = uniforms(f, colors);
    let mut kind = kind;
    if kind.is_world() && !WORLDS.load(Ordering::Relaxed) {
        let (other, variant) = kind.simpler(f.look.variant);
        (kind, u.look[0]) = (other, variant as f32);
    }
    Shader { key: Key { kind, part: 0 }, uniforms: u, photos: None, path: f.path }
}

pub fn photo(s: PhotoScene, f: &Frame<'_>, colors: [Color32; 3]) -> Shader {
    let mut u = uniforms(f, colors);
    let field = &s.photos.now.field;
    u.look = [s.style as f32, f.look.intensity, s.age, s.step];
    u.photo = [s.photos.now.aspect(), s.photos.before.aspect(), field.length, s.seed];
    u.drift = [s.drift.x, s.drift.y, s.particles as f32, s.transition as f32];
    u.subject = [s.center.x, s.center.y, f32::from(field.length > 0.0), u.subject[3]];
    let part = s.style.min(EFFECTS - 1) as u8;
    Shader {
        key: Key { kind: Kind::Photo, part },
        uniforms: u,
        photos: Some(s.photos),
        path: Path::default(),
    }
}

/// Un shader construit.
enum Built {
    Flat(wgpu::RenderPipeline),
    /// L'alchimie et sa déformation.
    Milk(wgpu::RenderPipeline, wgpu::RenderPipeline),
    World(Box<Pipes>),
}

static READY: Mutex<Option<HashSet<Key>>> = Mutex::new(None);

fn ready_set() -> MutexGuard<'static, Option<HashSet<Key>>> {
    READY.lock().unwrap_or_else(|e| e.into_inner())
}

/// Vrai si ce shader est construit : la scène peut apparaître.
pub(crate) fn is_ready(key: Key) -> bool {
    ready_set().as_ref().is_some_and(|s| s.contains(&key))
}

/// Les shaders viennent d'être rendus : ils se reconstruiront à la demande.
pub(crate) fn forget_ready() {
    *ready_set() = None;
}

/// Emplacements de données : un par couche, plus les passes communes.
pub(crate) const SLOTS: usize = 32;

/// Shaders construits, photos et données, partagés par toutes les couches.
pub(crate) struct Bank {
    /// Construits à la première utilisation : le démarrage n'en attend aucun.
    pipelines: HashMap<Key, Built>,
    /// Dernier usage de chacun ; oublié trop longtemps, il rend sa mémoire.
    used: HashMap<Key, Instant>,
    building: Vec<(Key, Mutex<Receiver<Built>>)>,
    pub simple: wgpu::PipelineLayout,
    textured: wgpu::PipelineLayout,
    pictured: wgpu::PipelineLayout,
    photo_layout: wgpu::BindGroupLayout,
    pub uniform_layout: wgpu::BindGroupLayout,
    /// Photos présentes sur la carte graphique, la plus récente en dernier.
    photos: Vec<(u64, [wgpu::TextureView; 2])>,
    photo_group: Option<([u64; 2], wgpu::BindGroup)>,
    pub uniform: wgpu::Buffer,
    pub stride: u32,
    pub group: wgpu::BindGroup,
    texture_layout: wgpu::BindGroupLayout,
    pub sampler: wgpu::Sampler,
    feedback: Option<Feedback>,
    pub worlds: Worlds,
    #[cfg(debug_assertions)]
    seen: (Instant, Option<std::time::SystemTime>),
}

struct Feedback {
    size: [u32; 2],
    views: [wgpu::TextureView; 2],
    groups: [wgpu::BindGroup; 2],
    /// Indice de l'image la plus récente.
    latest: usize,
}

pub(crate) fn picture(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

pub(crate) fn filtering(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

pub(crate) fn view_entry(binding: u32, v: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) }
}

pub(crate) fn layout(device: &wgpu::Device, groups: &[&wgpu::BindGroupLayout]) -> wgpu::PipelineLayout {
    let groups: Vec<_> = groups.iter().map(|g| Some(*g)).collect();
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("visuels"),
        bind_group_layouts: &groups,
        immediate_size: 0,
    })
}

pub(crate) fn build(
    device: &wgpu::Device,
    source: &str,
    entry: &str,
    layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("visuels"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("visuels"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// Source complète d'un shader commun au moteur.
pub(crate) fn with_common(source: &str) -> String {
    format!("{}\n{source}", wgsl!("common.wgsl"))
}

pub(crate) fn texture(
    device: &wgpu::Device,
    label: &'static str,
    size: [u32; 2],
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: size[0].max(1), height: size[1].max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

/// Passe plein cadre vers `view`.
pub(crate) fn pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    clear: Option<wgpu::Color>,
    timing: Option<wgpu::RenderPassTimestampWrites<'_>>,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("visuels"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(clear.unwrap_or(wgpu::Color::BLACK)),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: timing,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

impl Bank {
    pub fn new(device: &wgpu::Device) -> Self {
        let size = size_of::<Uniforms>() as u64;
        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("visuels.uniformes"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT | wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: std::num::NonZeroU64::new(size),
                },
                count: None,
            }],
        });
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("visuels.image"),
            entries: &[picture(0), filtering(1)],
        });
        let photo_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("visuels.photos"),
            entries: &[picture(0), picture(1), picture(2), filtering(3)],
        });
        let align = u64::from(device.limits().min_uniform_buffer_offset_alignment);
        let stride = size.div_ceil(align) * align;
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("visuels.uniformes"),
            size: stride * SLOTS as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("visuels.uniformes"),
            layout: &uniform_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &uniform,
                    offset: 0,
                    size: std::num::NonZeroU64::new(size),
                }),
            }],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        Self {
            worlds: Worlds::new(device, &uniform_layout, &sampler),
            #[cfg(debug_assertions)]
            seen: (Instant::now(), edited()),
            pipelines: HashMap::new(),
            used: HashMap::new(),
            building: Vec::new(),
            simple: layout(device, &[&uniform_layout]),
            textured: layout(device, &[&uniform_layout, &texture_layout]),
            pictured: layout(device, &[&uniform_layout, &photo_layout]),
            photo_layout,
            uniform_layout,
            photos: Vec::new(),
            photo_group: None,
            uniform,
            stride: stride as u32,
            group,
            texture_layout,
            sampler,
            feedback: None,
        }
    }

    /// Reconstruit les shaders modifiés sur le disque. Un shader faux est signalé et laissé de côté.
    #[cfg(debug_assertions)]
    pub fn reload(&mut self) {
        if self.seen.0.elapsed().as_millis() < 700 {
            return;
        }
        let at = edited();
        let changed = at > self.seen.1;
        self.seen = (Instant::now(), at);
        if !changed {
            return;
        }
        let keys: Vec<Key> = self.pipelines.keys().copied().collect();
        for key in keys {
            match validate(&key.source()) {
                Ok(()) => {
                    self.pipelines.remove(&key);
                    ready_set().get_or_insert_default().remove(&key);
                }
                Err(e) => tracing::error!("{key:?}\n{e}"),
            }
        }
    }

    /// Rend ce qui n'a pas servi depuis `UNUSED`. Un shader oublié se reconstruit à part, comme la
    /// première fois.
    pub fn tidy(&mut self) {
        let now = Instant::now();
        let old: Vec<Key> = self.used.iter().filter(|u| now - *u.1 > UNUSED).map(|u| *u.0).collect();
        for key in old {
            self.used.remove(&key);
            if self.pipelines.remove(&key).is_some()
                && let Some(set) = ready_set().as_mut()
            {
                set.remove(&key);
            }
        }
        let shown = |kind| self.used.keys().any(|k| k.kind == kind);
        if !shown(Kind::Photo) {
            (self.photo_group, self.photos) = (None, Vec::new());
        }
        if !shown(Kind::Milk) {
            self.feedback = None;
        }
        self.worlds.tidy();
    }

    /// Vrai si le shader est prêt. Sinon, sa construction se fait à part : l'interface n'attend
    /// jamais. `done` est appelé quand il l'est.
    pub fn ready(&mut self, device: &wgpu::Device, key: Key, done: impl FnOnce() + Send + 'static) -> bool {
        self.used.insert(key, Instant::now());
        self.building.retain_mut(|(k, rx)| {
            match rx.get_mut().unwrap_or_else(|e| e.into_inner()).try_recv() {
                Ok(built) => {
                    self.pipelines.insert(*k, built);
                    ready_set().get_or_insert_default().insert(*k);
                    false
                }
                Err(e) => e == TryRecvError::Empty,
            }
        });
        if self.pipelines.contains_key(&key) {
            return true;
        }
        if self.building.iter().any(|(k, _)| *k == key) {
            return false;
        }
        let worlds = self.worlds.layouts.clone();
        let layout = match key.kind {
            Kind::Milk => &self.textured,
            Kind::Photo => &self.pictured,
            _ => &self.simple,
        };
        let (device, layout) = (device.clone(), layout.clone());
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let at = Instant::now();
            let source = key.source();
            let built = if key.kind.is_world() {
                Built::World(Box::new(worlds.build(&device, key.kind, &source, CANVAS)))
            } else {
                let shown = build(&device, &source, "fs", &layout, CANVAS);
                if key.kind == Kind::Milk {
                    let source = with_common(&wgsl!("milk.wgsl"));
                    Built::Milk(shown, build(&device, &source, "fs", &layout, FEEDBACK))
                } else {
                    Built::Flat(shown)
                }
            };
            tracing::info!("visuel {key:?} prêt en {} ms", at.elapsed().as_millis());
            let _ = tx.send(built);
            done();
        });
        self.building.push((key, Mutex::new(rx)));
        false
    }

    /// Envoie ce dont la couche a besoin, puis la dessine dans `view`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        s: &Shader,
        size: [f32; 2],
        slot: u32,
        view: &wgpu::TextureView,
        timing: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) {
        if let Some(p) = &s.photos {
            self.load_photos(device, queue, p);
        }
        let offset = slot * self.stride;
        if s.key.kind == Kind::Milk {
            self.warp(device, encoder, size, offset);
        }
        let pipeline = match self.pipelines.get(&s.key) {
            Some(Built::Flat(p) | Built::Milk(p, _)) => p,
            Some(Built::World(pipes)) => {
                let (kind, group) = (s.key.kind, (&self.group, offset));
                self.worlds.draw(device, encoder, pipes, (kind, s), size, group, view, timing);
                return;
            }
            None => return,
        };
        let extra = match s.key.kind {
            Kind::Milk => self.feedback.as_ref().map(|f| &f.groups[f.latest]),
            Kind::Photo => self.photo_group.as_ref().map(|g| &g.1),
            _ => None,
        };
        let mut pass = pass(encoder, view, None, timing);
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.group, &[offset]);
        if let Some(g) = extra {
            pass.set_bind_group(1, g, &[]);
        }
        pass.draw(0..3, 0..1);
    }

    fn warp(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, s: [f32; 2], offset: u32) {
        // Résolution réduite : la déformation reste douce et le coût modéré.
        let k = (1280.0 / s[0].max(s[1])).min(1.0);
        let size = [(s[0] * k).max(8.0) as u32, (s[1] * k).max(8.0) as u32];
        self.feedback(device, size);
        let key = Key { kind: Kind::Milk, part: 0 };
        if let (Some(f), Some(Built::Milk(_, warp))) = (&mut self.feedback, self.pipelines.get(&key)) {
            let mut pass = pass(encoder, &f.views[1 - f.latest], None, None);
            pass.set_pipeline(warp);
            pass.set_bind_group(0, &self.group, &[offset]);
            pass.set_bind_group(1, &f.groups[f.latest], &[]);
            pass.draw(0..3, 0..1);
            drop(pass);
            f.latest = 1 - f.latest;
        }
    }

    /// Envoie les photos encore absentes de la carte graphique et prépare leur groupe.
    fn load_photos(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &Photos) {
        let key = [p.now.id, p.before.id];
        if self.photo_group.as_ref().is_none_or(|(k, _)| *k != key) {
            for p in [&p.before, &p.now] {
                if !self.photos.iter().any(|(id, _)| *id == p.id) {
                    let f = &p.field;
                    let field: Vec<u16> = f.data.iter().flatten().map(|v| half(*v)).collect();
                    let levels: Vec<_> =
                        p.levels.iter().map(|l| (l.width(), l.height(), l.as_raw().as_slice())).collect();
                    let image = upload(device, queue, wgpu::TextureFormat::Rgba8Unorm, &levels);
                    let field = upload(
                        device,
                        queue,
                        FEEDBACK,
                        &[(f.size[0], f.size[1], bytemuck::cast_slice(&field))],
                    );
                    self.photos.push((p.id, [image, field]));
                }
            }
            self.photos.retain(|(id, _)| key.contains(id));
            let find = |id| self.photos.iter().find(|(i, _)| *i == id).map(|p| &p.1);
            let (Some(a), Some(b)) = (find(p.now.id), find(p.before.id)) else { return };
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("visuels.photos"),
                layout: &self.photo_layout,
                entries: &[
                    view_entry(0, &a[0]),
                    view_entry(1, &b[0]),
                    view_entry(2, &a[1]),
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
            self.photo_group = Some((key, group));
        }
        for (p, still) in [&p.now, &p.before].into_iter().zip(&p.stills) {
            if let Some(s) = still
                && let Some((_, v)) = self.photos.iter().find(|(id, _)| *id == p.id)
            {
                let levels = s.levels.iter().map(|l| (l.width(), l.height(), l.as_raw().as_slice()));
                fill(queue, v[0].texture(), levels);
            }
        }
    }

    fn feedback(&mut self, device: &wgpu::Device, size: [u32; 2]) {
        if self.feedback.as_ref().is_some_and(|f| f.size == size) {
            return;
        }
        let views = [0, 1].map(|_| texture(device, "visuels.retour", size, FEEDBACK));
        let groups = [0, 1].map(|i: usize| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("visuels.retour"),
                layout: &self.texture_layout,
                entries: &[
                    view_entry(0, &views[i]),
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            })
        });
        self.feedback = Some(Feedback { size, views, groups, latest: 0 });
    }
}

fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    levels: &[(u32, u32, &[u8])],
) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("visuels.photo"),
        size: wgpu::Extent3d { width: levels[0].0, height: levels[0].1, depth_or_array_layers: 1 },
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    fill(queue, &texture, levels.iter().copied());
    texture.create_view(&Default::default())
}

/// Écrit chaque niveau d'une texture, du plus grand au plus petit.
fn fill<'a>(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    levels: impl Iterator<Item = (u32, u32, &'a [u8])>,
) {
    for (i, (w, h, data)) in levels.enumerate() {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: i as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(data.len() as u32 / h),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }
}

#[cfg(any(debug_assertions, test))]
pub(crate) fn validate(text: &str) -> Result<(), String> {
    let module = wgpu::naga::front::wgsl::parse_str(text).map_err(|e| e.emit_to_string(text))?;
    wgpu::naga::valid::Validator::new(Default::default(), Default::default())
        .validate(&module)
        .map(|_| ())
        .map_err(|e| e.emit_to_string(text))
}

pub struct ShaderVisual {
    kind: Kind,
}

impl ShaderVisual {
    pub fn new(kind: Kind) -> Self {
        Self { kind }
    }
}

impl Visualizer for ShaderVisual {
    fn info(&self) -> Info {
        let (id, name, description) = match self.kind {
            Kind::Spectrum => ("spectre", "Spectre", "Barres de fréquences et leur reflet"),
            Kind::Waves => ("ondes", "Ondes", "Lignes lumineuses portées par le signal"),
            Kind::Particles => ("particules", "Particules", "Champ d'étoiles et anneau spectral"),
            Kind::Milk => ("alchimie", "Alchimie", "Images qui se transforment sans fin"),
            Kind::Ambience => ("ambiance", "Ambiance", "Fond coloré"),
            Kind::Terrain => ("paysage", "Paysage 3D", "Survol d'un relief soulevé par le son"),
            Kind::Tunnel => ("tunnel", "Tunnel 3D", "Plongée sans fin au rythme des temps forts"),
            Kind::Sculpture => ("sculpture", "Sculpture 3D", "Un objet vivant que la musique déforme"),
            Kind::City => ("ville", "Ville 3D", "Des immeubles hauts comme les fréquences"),
            Kind::Fractal => ("fractales", "Fractales", "Géométrie infinie"),
            Kind::Elements => ("elements", "Éléments", "Feu, foudre, encre et plasma"),
            Kind::Retro => ("retro", "Rétro", "Écrans d'autrefois"),
            Kind::Galaxy => ("espace", "Espace", "Galaxie, nébuleuse et trou noir"),
            Kind::Y2k => ("annees-2000", "Années 2000", "Barres brillantes, afficheur et bulles d'eau"),
            Kind::Eighties => ("annees-80", "Années 80", "Soleil rayé, néons, arcade et lasers"),
            Kind::Seventies => ("annees-70", "Années 70", "Cercles, rubans et papier peint aux tons chauds"),
            Kind::Modern => ("moderne", "Moderne", "Dégradés vivants, vent et verre"),
            Kind::Organic => ("organique", "Organique", "Liquide, orgue, tournesol et cellules"),
            Kind::Land => ("monde", "Monde 3D", "Un relief qui se construit avec la musique"),
            Kind::Swarm => ("nuee", "Nuée 3D", "Des milliers de grains portés par le son"),
            Kind::Solid => ("objet", "Objet 3D", "Une matière déformée par le spectre"),
            Kind::Grid => ("grille", "Grille 3D", "Des milliers de blocs hauts comme les notes"),
            Kind::Photo => ("photo", "Photo", "Diaporama"),
        };
        let family = match self.kind {
            Kind::Spectrum | Kind::Waves => Family::Classic,
            k if k.is_world() => Family::Deep,
            Kind::Terrain | Kind::City | Kind::Tunnel | Kind::Sculpture => Family::Deep,
            Kind::Seventies | Kind::Eighties | Kind::Y2k | Kind::Retro => Family::Eras,
            Kind::Photo => Family::Words,
            _ => Family::Flat,
        };
        Info { family, id, name, description, animated: true, drawn: false }
    }

    fn variants(&self) -> &'static [&'static str] {
        self.kind.variants()
    }

    fn shader(&mut self, f: &Frame<'_>) -> Option<Shader> {
        let p = &f.palette;
        // Ces scènes ont besoin d'un fond sombre, même avec un thème clair.
        let back = super::mix(p.background, Color32::BLACK, if is_light(p.background) { 0.94 } else { 0.35 });
        Some(shader(self.kind, f, [p.accent, p.secondary, back]))
    }
}

pub fn is_light(c: Color32) -> bool {
    f32::from(c.r()) * 0.299 + f32::from(c.g()) * 0.587 + f32::from(c.b()) * 0.114 > 140.0
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn keys() -> impl Iterator<Item = Key> {
        Kind::ALL.into_iter().flat_map(|kind| {
            let n = if kind == Kind::Photo { EFFECTS as u8 } else { 1 };
            (0..n).map(move |part| Key { kind, part })
        })
    }

    /// La disposition mémoire doit suivre celle du WGSL (vec4 alignés sur 16 octets).
    #[test]
    fn uniform_layout_matches_the_shader() {
        assert_eq!(size_of::<Uniforms>(), 32 + 48 + 64 + 256 + 1024 + 12 * 16 + 256 + 14 * 16);
        assert_eq!(std::mem::offset_of!(Uniforms, accent), 32);
        assert_eq!(std::mem::offset_of!(Uniforms, bands), 144);
        assert_eq!(std::mem::offset_of!(Uniforms, layer), 1424);
        // Et l'ordre des champs est le même des deux côtés.
        let text = wgsl!("common.wgsl");
        let wgsl = text.split("struct Uniforms {").nth(1).unwrap().split("};").next().unwrap();
        let names: Vec<&str> = wgsl
            .lines()
            .filter(|l| !l.trim().starts_with("//"))
            .flat_map(|l| l.split(", "))
            .filter_map(|f| f.split_once(':').map(|x| x.0.trim()))
            .collect();
        assert_eq!(names[..8], ["size", "time", "beat", "energy", "bass", "left", "right", "accent"]);
        let end = "layer shape level1 level2 onset notes place track walk peaks go ground eye side up ahead view before";
        assert_eq!(names[names.len() - 18..], end.split(' ').collect::<Vec<_>>());
    }

    #[test]
    fn shaders_are_valid_wgsl() {
        let mut all: Vec<(String, String)> = keys().map(|k| (format!("{k:?}"), k.source())).collect();
        for (name, text) in
            [("milk", wgsl!("milk.wgsl")), ("compose", wgsl!("compose.wgsl")), ("show", wgsl!("show.wgsl"))]
        {
            all.push((name.into(), with_common(&text)));
        }
        let errors: Vec<String> = all
            .iter()
            .filter_map(|(name, text)| validate(text).err().map(|e| format!("{name}\n{e}")))
            .collect();
        assert!(errors.is_empty(), "{}", errors.join("\n"));
    }
}
