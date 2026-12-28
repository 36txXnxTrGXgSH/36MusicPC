//! Image du jeu « Glisse » : une route née du morceau, un décor et un véhicule.
//!
//! Le processeur pose à chaque image quelques centaines de formes simples ; la carte graphique les
//! dessine en couleurs HDR lissées, ajoute le ciel là où rien ne le cache, puis un halo. Tout est
//! construit à la première partie et rendu dès qu'on quitte le jeu.

pub mod decor;
pub mod forms;
pub mod route;
pub mod trip;

use crate::engine::Target;
use bytemuck::{Pod, Zeroable};
use egui::Rect;
use egui_wgpu::{CallbackResources, CallbackTrait, RenderState, ScreenDescriptor, wgpu};
use forms::{Corner, Form, Kit, Piece, blend, block, bright, matte, put, rgb, times};
use glam::camera::lh::{proj, view};
use glam::{Affine3A, Mat3A, Quat, Vec3, Vec3A};
use m36_jeux::glide::{COLORS, Craft, FROZEN, LANES, Place, ROWS, Rules, Run, Ship};
use route::{Pose, Route};
use std::ops::Range;
use std::sync::Mutex;
use trip::Trip;

const SAMPLES: u32 = 4;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Largeur d'une voie, en mètres.
const LANE: f32 = 2.2;
const ROAD_STEP: f32 = 3.0;
const SOIL_STEP: f32 = 6.0;
/// Longueur d'une rangée de la grille.
const ROW: f32 = 0.64;

/// Un groupe qui vient de disparaître.
#[derive(Debug, Clone, Copy)]
pub struct Burst {
    pub lane: u8,
    pub color: u8,
    pub count: u32,
    /// Secondes depuis la disparition.
    pub age: f32,
}

/// Ce que le jeu montre à un instant.
pub struct Scene<'a> {
    pub route: &'a Route,
    pub run: &'a Run,
    pub ship: &'a Ship,
    /// Instant dessiné, en millisecondes.
    pub ms: f64,
    pub trip: &'a Trip,
    pub craft: Craft,
    /// Couleur du véhicule.
    pub paint: egui::Color32,
    /// Graves, médiums, aigus, battement.
    pub music: [f32; 4],
    pub time: f32,
    pub bursts: &'a [Burst],
    /// Une voie vide de plus de chaque côté.
    pub wide: bool,
    /// Pixels calculés au plus ; l'image est ensuite agrandie.
    pub pixels: f32,
    /// Halo.
    pub rich: bool,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct Globals {
    view: [[f32; 4]; 4],
    eye: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    ahead: [f32; 4],
    size: [f32; 4],
    music: [f32; 4],
    ship: [f32; 4],
    low: [f32; 4],
    high: [f32; 4],
    sun: [f32; 4],
    toward: [f32; 4],
    soil: [f32; 4],
    soil2: [f32; 4],
    trip: [f32; 4],
    next: [f32; 4],
    next2: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct Skin {
    at: [f32; 3],
    side: f32,
    run: f32,
    heat: f32,
    beat: f32,
    up: [f32; 3],
}

/// Une image prête à dessiner.
pub struct Shot {
    globals: Globals,
    size: [u32; 2],
    road: Vec<Skin>,
    soil: Vec<Skin>,
    solid: Vec<(Form, Piece)>,
    light: Vec<(Form, Piece)>,
}

/// Du froid au chaud : violet, bleu, vert, jaune, orange, rouge. La même liste est dans
/// `glisse.wgsl`.
const WARM: [[f32; 3]; COLORS] = [
    [0.36, 0.08, 0.95],
    [0.04, 0.32, 1.0],
    [0.03, 0.80, 0.34],
    [1.0, 0.80, 0.06],
    [1.0, 0.36, 0.02],
    [1.0, 0.05, 0.08],
];

pub fn warm(heat: f32) -> [f32; 3] {
    let k = heat.clamp(0.0, 1.0) * (COLORS - 1) as f32;
    let i = (k as usize).min(COLORS - 2);
    blend(WARM[i], WARM[i + 1], k - i as f32)
}

/// Couleur d'un bloc ; en « Mono », celle de la route.
fn shade(rules: Rules, color: u8, heat: f32) -> [f32; 3] {
    if rules == Rules::Mono { warm(heat) } else { WARM[usize::from(color).min(COLORS - 1)] }
}

fn frame(p: &Pose) -> Affine3A {
    Affine3A {
        matrix3: Mat3A::from_cols(p.right.into(), p.up.into(), p.ahead.into()),
        translation: Vec3A::from(p.at),
    }
}

fn side(lane: f32) -> f32 {
    (lane - (LANES as f32 - 1.0) / 2.0) * LANE
}

impl Shot {
    pub fn new(s: &Scene<'_>, size: [f32; 2]) -> Self {
        let here = s.route.pose(s.ms);
        let trip = s.trip.here(here.run, s.ms);
        let mood = decor::mood(&trip);
        let next = decor::soils(trip.to);
        let first = decor::soils(trip.from);
        let reach = mood.clear * 1.4;
        let along = |run: f32| s.route.pose(s.route.when(run));
        let [bass, _, _, beat] = s.music;

        // La caméra suit la route derrière le véhicule et regarde loin devant.
        let back = along(here.run - 12.0);
        let front = along(here.run + 14.0);
        let sway = side(s.ship.x) * 0.22;
        let eye = back.at + back.up * 6.4 + back.right * sway;
        let aim = front.at + front.right * sway * 0.6;
        let ahead = (aim - eye).normalize_or(Vec3::Z);
        let roll = Vec3::Y.lerp(back.up, 0.6).normalize_or(Vec3::Y);
        let right = roll.cross(ahead).normalize_or(Vec3::X);
        let up = ahead.cross(right);
        let fov = 1.2 + here.heat * 0.15 + beat * 0.012;
        let ratio = size[0] / size[1].max(1.0);
        let half = (fov / 2.0).tan();
        let view = proj::directx::perspective(fov, ratio, 0.4, 1600.0) * view::look_to_mat4(eye, ahead, up);

        let slope = [-40.0, 0.0, 50.0, 110.0].map(|r| along(here.run + r).ahead.y).iter().sum::<f32>() / 4.0;
        let v4 = |v: [f32; 3], w: f32| [v[0], v[1], v[2], w];
        let scale = (s.pixels / (size[0] * size[1]).max(1.0)).sqrt().min(1.0);
        let small = [size[0] * scale, size[1] * scale].map(|v| (v.round() as u32).max(8));
        let globals = Globals {
            view: view.to_cols_array_2d(),
            eye: v4(eye.into(), s.time),
            right: v4((right * half * ratio).into(), 0.0),
            up: v4((up * half).into(), 0.0),
            ahead: v4(ahead.into(), here.heat),
            size: [small[0] as f32, small[1] as f32, trip.from as u8 as f32, f32::from(u8::from(s.rich))],
            music: s.music,
            ship: v4(here.at.into(), here.run),
            low: v4(mood.low, 1.0 / mood.clear),
            high: v4(mood.high, half_road(s.wide)),
            sun: v4(mood.sun, slope),
            toward: v4(mood.toward.into(), mood.ambient),
            soil: v4(first[0], trip.night()),
            soil2: v4(first[1], trip.cloud),
            trip: [trip.to as u8 as f32, trip.border, trip.share, trip::FADE],
            next: v4(next[0], 0.0),
            next2: v4(next[1], 0.0),
        };

        let mut kit = Kit::default();
        let walk = decor::Walk {
            route: s.route,
            here: trip,
            run: here.run,
            time: s.time,
            music: s.music,
            reach,
            half: half_road(s.wide),
        };
        decor::scenery(&mut kit, &walk);
        blocks(&mut kit, s, here.run + reach);
        grid(&mut kit, s, here.run);
        let hover = (s.time * 2.3).sin() * 0.05;
        let lean = s.ship.lean();
        let base = put(
            &frame(&here),
            [side(s.ship.x), 0.78 + hover, 0.0],
            Quat::from_rotation_z(-lean * 0.55) * Quat::from_rotation_y(lean * 0.22),
            [1.0; 3],
        );
        let mut paint = [0, 1, 2].map(|i| (f32::from(s.paint.to_array()[i]) / 255.0).powf(2.2).max(0.02));
        let stuck = (s.run.stuck(s.ms) / FROZEN).min(1.0) as f32;
        let mut push = here.heat * 0.6 + bass * 0.5;
        if stuck > 0.0 {
            // Bloqué : véhicule éteint dans une cage qui rétrécit.
            (paint, push) = (paint.map(|v| v * 0.12), 0.0);
            let cage = put(&base, [0.0, 0.1, 0.0], Quat::from_rotation_y(s.time * 2.0), [1.0 + stuck; 3]);
            for turn in [0.0, 1.05, 2.09] {
                let ring = cage * Affine3A::from_quat(Quat::from_rotation_y(turn));
                kit.add(Form::Ring, ring, bright(rgb(0xff3020), 0.6 + stuck));
            }
        }
        decor::craft(&mut kit, &base, s.craft, paint, push, s.time);
        // Ombre portée : elle dit sur quelle voie on se trouve.
        let shadow = put(&frame(&here), [side(s.ship.x), 0.02, -0.1], Quat::IDENTITY, [0.7, 0.012, 1.15]);
        kit.add(Form::Ball, shadow, matte([0.0; 3]));

        kit.solid.sort_by_key(|p| p.0);
        kit.light.sort_by_key(|p| p.0);
        Self {
            globals,
            size: small,
            road: road(&along, here.run, reach, half_road(s.wide)),
            soil: if trip.from == Place::Space && trip.to == Place::Space {
                Vec::new()
            } else {
                soil(&along, here.run, reach)
            },
            solid: kit.solid,
            light: kit.light,
        }
    }
}

/// Demi-largeur du sol de la route, en mètres.
fn half_road(wide: bool) -> f32 {
    3.45 + if wide { LANE } else { 0.0 }
}

/// Coupe de la route : écart au bord du sol, puis hauteur, en mètres.
const PROFILE: [[f32; 2]; 4] = [[0.55, -0.55], [0.55, 0.26], [0.05, 0.26], [0.0, 0.0]];

/// Relie des rangées de points en triangles.
fn weave(rows: &[Vec<Skin>]) -> Vec<Skin> {
    let mut out = Vec::new();
    for pair in rows.windows(2) {
        for (a, b) in pair[0].windows(2).zip(pair[1].windows(2)) {
            out.extend([a[0], a[1], b[1], a[0], b[1], b[0]]);
        }
    }
    out
}

fn road(along: &dyn Fn(f32) -> Pose, run: f32, reach: f32, half: f32) -> Vec<Skin> {
    let first = ((run - 15.0) / ROAD_STEP).floor();
    let rows: Vec<Vec<Skin>> = (0..=((reach + 15.0) / ROAD_STEP) as usize)
        .map(|i| {
            let run = (first + i as f32) * ROAD_STEP;
            let p = along(run);
            let point = |[x, y]: [f32; 2]| Skin {
                at: (p.at + p.right * x + p.up * y).into(),
                side: x,
                run,
                heat: p.heat,
                beat: p.beat,
                up: p.up.into(),
            };
            let left = PROFILE.into_iter().map(|[x, y]| [-half - x, y]);
            let right = PROFILE.into_iter().rev().map(|[x, y]| [half + x, y]);
            left.chain(right).map(point).collect()
        })
        .collect();
    weave(&rows)
}

fn soil(along: &dyn Fn(f32) -> Pose, run: f32, reach: f32) -> Vec<Skin> {
    let first = ((run - 20.0) / SOIL_STEP).floor();
    let rows: Vec<Vec<Skin>> = (0..=((reach + 24.0) / SOIL_STEP) as usize)
        .map(|i| {
            let run = (first + i as f32) * SOIL_STEP;
            let p = along(run);
            let flat = Vec3::Y.cross(p.ahead).normalize_or(Vec3::X);
            (-15..=15)
                .map(|k: i32| {
                    let x = (k as f32 / 15.0).abs().powf(1.5) * 215.0 * k.signum() as f32;
                    let at = p.at + flat * x;
                    let up = [0.0, 1.0, 0.0];
                    Skin { at: [at.x, p.ground, at.z], side: x, run, heat: p.heat, beat: p.beat, up }
                })
                .collect()
        })
        .collect();
    weave(&rows)
}

/// Blocs qui arrivent.
fn blocks(kit: &mut Kit, s: &Scene<'_>, far: f32) {
    for b in s.run.coming() {
        let p = s.route.pose(f64::from(b.ms));
        if p.run > far {
            break;
        }
        let base = frame(&p);
        let x = side(f32::from(b.lane));
        match b.color {
            Some(c) => {
                let color = shade(s.run.rules, c, p.heat);
                let up = 0.62 + 0.05 * (s.time * 3.0 + p.run).sin();
                let skin = block(color, 0.12 + s.music[3] * 0.45);
                kit.set(Form::Block, &base, [x, up, 0.0], [0.82, 0.4, 0.92], skin);
            }
            None if s.run.rules == Rules::Avoid => {
                // Un mur sombre cerné d'une lueur qui suit la route et bat avec la musique.
                let hot = warm(0.35 + p.heat * 0.65);
                kit.set(Form::Block, &base, [x, 0.80, 0.0], [0.96, 0.80, 0.42], block(times(hot, 0.10), 0.0));
                let glow = bright(hot, 0.7 + s.music[3] * 0.9);
                for up in [0.10, 1.52] {
                    kit.set(Form::Cube, &base, [x, up, -0.43], [0.90, 0.045, 0.04], glow);
                }
                for k in [-0.86, 0.86] {
                    kit.set(Form::Cube, &base, [x + k, 0.81, -0.43], [0.045, 0.72, 0.04], glow);
                }
                // Une croix : on ne prend pas ce bloc.
                for turn in [-0.7, 0.7] {
                    let bar = put(&base, [x, 0.81, -0.43], Quat::from_rotation_z(turn), [0.44, 0.055, 0.04]);
                    kit.add(Form::Cube, bar, glow);
                }
            }
            None => {
                // Un gris est plus haut, sombre, avec deux feux : il se reconnaît sans la couleur.
                kit.set(Form::Block, &base, [x, 0.72, 0.0], [0.92, 0.72, 0.42], block(rgb(0x4a4c56), 0.0));
                for k in [-0.5, 0.5] {
                    let lamp = bright(rgb(0xff4020), 0.8 + s.music[3]);
                    kit.set(Form::Cube, &base, [x + k, 1.08, -0.43], [0.14, 0.07, 0.04], lamp);
                }
            }
        }
    }
}

/// Grille des blocs pris, posée sur la route derrière le véhicule.
fn grid(kit: &mut Kit, s: &Scene<'_>, run: f32) {
    let heat = s.route.pose(s.ms).heat;
    let stuck = s.run.stuck(s.ms) > 0.0;
    let place = |row: f32| {
        let back = 2.0 + (ROWS as f32 - 1.0 - row) * ROW;
        frame(&s.route.pose(s.route.when(run - back)))
    };
    // En « Esquive », rien ne se prend : pas de grille.
    let rows = if s.run.rules == Rules::Avoid { 0 } else { ROWS };
    for row in 0..rows {
        let base = place(row as f32);
        for lane in 0..LANES {
            let x = side(lane as f32);
            match s.run.grid[lane].get(row) {
                None => {
                    // Une colonne presque pleine prévient par son cadre.
                    let full = s.run.grid[lane].len() + 2 >= ROWS;
                    let color = if full || stuck { times(warm(1.0), 0.5) } else { times(warm(heat), 0.10) };
                    kit.set(Form::Block, &base, [x, 0.02, 0.0], [0.98, 0.012, 0.27], block(color, 0.0));
                }
                Some(c) => {
                    let gone = c.until.is_some();
                    let beat = if gone { 0.5 + 0.5 * (s.time * 26.0).sin() } else { 0.0 };
                    let skin = match c.color {
                        Some(k) => block(shade(s.run.rules, k, heat), if gone { 0.8 + beat } else { 0.1 }),
                        None => block(rgb(0x4a4c56), 0.0),
                    };
                    let grow = if gone { 1.06 } else { 1.0 };
                    kit.set(Form::Block, &base, [x, 0.24, 0.0], [0.94 * grow, 0.2 * grow, 0.28 * grow], skin);
                }
            }
        }
    }
    for b in s.bursts.iter().filter(|b| b.age < 0.9) {
        let k = b.age / 0.9;
        let color = shade(s.run.rules, b.color, heat);
        let base = place(2.5);
        let x = side(f32::from(b.lane));
        let ring = put(
            &base,
            [x * 0.5, 0.3, 0.0],
            Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            [0.8 + k * 3.6, 0.8 + k * 3.6, 0.5],
        );
        kit.add(Form::Ring, ring, bright(times(color, 1.0 - k), 1.5 * (1.0 - k)));
        for i in 0..(b.count * 3).min(36) {
            let a = i as f32 * 2.4;
            let r = 0.5 + k * (2.0 + (i as f32 * 1.7).sin().abs() * 4.0);
            let up = 0.4 + k * 5.0 - k * k * 4.6 + (i as f32 * 0.9).cos().abs() * k * 1.5;
            let size = 0.17 * (1.0 - k);
            let turn = Quat::from_rotation_y(a + k * 8.0) * Quat::from_rotation_x(k * 9.0);
            let m = put(&base, [x + a.cos() * r, up, a.sin() * r], turn, [size; 3]);
            kit.add(Form::Cube, m, bright(color, 1.0));
        }
    }
}

// --- Carte graphique -----------------------------------------------------------------------------

struct Targets {
    size: [u32; 2],
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    flat: wgpu::TextureView,
    small: [wgpu::TextureView; 3],
    steps: Vec<wgpu::BindGroup>,
    show: wgpu::BindGroup,
}

/// Mémoire qui s'agrandit au besoin.
struct Store {
    buffer: wgpu::Buffer,
    label: &'static str,
}

impl Store {
    fn new(device: &wgpu::Device, label: &'static str, size: u64) -> Self {
        let usage = wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST;
        let desc = wgpu::BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: false };
        Self { buffer: device.create_buffer(&desc), label }
    }

    fn write<T: Pod>(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, data: &[T]) {
        let bytes: &[u8] = bytemuck::cast_slice(data);
        if bytes.len() as u64 > self.buffer.size() {
            *self = Self::new(device, self.label, (bytes.len() as u64 * 3 / 2).next_multiple_of(4));
        }
        if !bytes.is_empty() {
            queue.write_buffer(&self.buffer, 0, bytes);
        }
    }
}

pub struct Renderer {
    globals: wgpu::Buffer,
    group: wgpu::BindGroup,
    pictures: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    hdr: wgpu::TextureFormat,
    pipes: Pipes,
    forms: wgpu::Buffer,
    ranges: Vec<Range<u32>>,
    skins: Store,
    pieces: Store,
    targets: Option<Targets>,
}

struct Pipes {
    sky: wgpu::RenderPipeline,
    soil: wgpu::RenderPipeline,
    road: wgpu::RenderPipeline,
    piece: wgpu::RenderPipeline,
    glow: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    show: wgpu::RenderPipeline,
}

fn source() -> &'static str {
    include_str!("glisse.wgsl")
}

impl Renderer {
    pub fn new(device: &wgpu::Device, target: wgpu::TextureFormat) -> Self {
        let light = device.features().contains(wgpu::Features::RG11B10UFLOAT_RENDERABLE);
        let hdr = if light { wgpu::TextureFormat::Rg11b10Ufloat } else { wgpu::TextureFormat::Rgba16Float };
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("glisse"),
            source: wgpu::ShaderSource::Wgsl(source().into()),
        });
        let uniform = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("glisse"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let pictures = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("glisse.images"),
            entries: &[
                crate::gpu::filtering(0),
                crate::gpu::picture(1),
                crate::gpu::picture(2),
                crate::gpu::picture(3),
                crate::gpu::picture(4),
            ],
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("glisse"),
            size: size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("glisse"),
            layout: &uniform,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() }],
        });
        let mut corners: Vec<Corner> = Vec::new();
        let ranges = Form::ALL.map(|f| {
            let from = corners.len() as u32;
            corners.extend(f.corners());
            from..corners.len() as u32
        });
        let forms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("glisse.formes"),
            size: size_of_val(&corners[..]) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: true,
        });
        if let Ok(mut m) = forms.slice(..).get_mapped_range_mut() {
            m.copy_from_slice(bytemuck::cast_slice(&corners));
        }
        forms.unmap();
        let one = crate::gpu::layout(device, &[&uniform]);
        let two = crate::gpu::layout(device, &[&uniform, &pictures]);
        let pipes = Pipes::new(device, &module, [&one, &two], hdr, target);
        Self {
            globals,
            group,
            pictures,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("glisse"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            hdr,
            pipes,
            forms,
            ranges: ranges.to_vec(),
            skins: Store::new(device, "glisse.route", 1 << 19),
            pieces: Store::new(device, "glisse.pieces", 1 << 17),
            targets: None,
        }
    }

    fn resize(&mut self, device: &wgpu::Device, size: [u32; 2]) {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        // Les anciennes images partent d'abord : jamais deux jeux en mémoire.
        self.targets = None;
        let many = |label, format| {
            let desc = wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: SAMPLES,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            };
            device.create_texture(&desc).create_view(&Default::default())
        };
        let flat = crate::gpu::texture(device, "glisse.image", size, self.hdr);
        let small = [4, 8, 16]
            .map(|k| crate::gpu::texture(device, "glisse.halo", [size[0] / k, size[1] / k], self.hdr));
        let group = |full: &wgpu::TextureView, others: [&wgpu::TextureView; 3]| {
            let view = |binding, v| wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(v),
            };
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("glisse"),
                layout: &self.pictures,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    view(1, full),
                    view(2, others[0]),
                    view(3, others[1]),
                    view(4, others[2]),
                ],
            })
        };
        // Une réduction ne lit que son image source : la même vue remplit les places vides.
        let steps = [&flat, &small[0], &small[1]].map(|v| group(v, [v; 3])).to_vec();
        let show = group(&flat, [&small[0], &small[1], &small[2]]);
        self.targets = Some(Targets {
            size,
            color: many("glisse.couleur", self.hdr),
            depth: many("glisse.profondeur", DEPTH),
            flat,
            small,
            steps,
            show,
        });
    }

    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        s: &Shot,
    ) {
        self.resize(device, s.size);
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&s.globals));
        let skins: Vec<Skin> = s.road.iter().chain(&s.soil).copied().collect();
        self.skins.write(device, queue, &skins);
        let pieces: Vec<Piece> = s.solid.iter().chain(&s.light).map(|p| p.1).collect();
        self.pieces.write(device, queue, &pieces);
        let Some(t) = &self.targets else { return };

        let mut p = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("glisse"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &t.color,
                depth_slice: None,
                resolve_target: Some(&t.flat),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Discard,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &t.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.set_bind_group(0, &self.group, &[]);
        let (road, all) = (s.road.len() as u32, skins.len() as u32);
        // Du plus proche au plus lointain : ce qui est caché n'est pas calculé.
        p.set_vertex_buffer(0, self.forms.slice(..));
        p.set_vertex_buffer(1, self.pieces.buffer.slice(..));
        p.set_pipeline(&self.pipes.piece);
        self.draw_forms(&mut p, &s.solid, 0);
        p.set_vertex_buffer(0, self.skins.buffer.slice(..));
        p.set_pipeline(&self.pipes.road);
        p.draw(0..road, 0..1);
        p.set_pipeline(&self.pipes.soil);
        p.draw(road..all, 0..1);
        p.set_pipeline(&self.pipes.sky);
        p.draw(0..3, 0..1);
        p.set_vertex_buffer(0, self.forms.slice(..));
        p.set_pipeline(&self.pipes.glow);
        self.draw_forms(&mut p, &s.light, s.solid.len() as u32);
        drop(p);

        if s.globals.size[3] > 0.5 {
            for (small, source) in t.small.iter().zip(&t.steps) {
                let mut p = crate::gpu::pass(encoder, small, None, None);
                p.set_pipeline(&self.pipes.down);
                p.set_bind_group(0, &self.group, &[]);
                p.set_bind_group(1, source, &[]);
                p.draw(0..3, 0..1);
            }
        }
    }

    fn draw_forms(&self, p: &mut wgpu::RenderPass<'_>, pieces: &[(Form, Piece)], first: u32) {
        let mut from = first;
        for same in pieces.chunk_by(|a, b| a.0 == b.0) {
            let to = from + same.len() as u32;
            p.draw(self.ranges[same[0].0 as usize].clone(), from..to);
            from = to;
        }
    }

    pub fn present(&self, p: &mut wgpu::RenderPass<'_>) {
        if let Some(t) = &self.targets {
            p.set_pipeline(&self.pipes.show);
            p.set_bind_group(0, &self.group, &[]);
            p.set_bind_group(1, &t.show, &[]);
            p.draw(0..3, 0..1);
        }
    }
}

impl Pipes {
    fn new(
        device: &wgpu::Device,
        module: &wgpu::ShaderModule,
        [one, two]: [&wgpu::PipelineLayout; 2],
        hdr: wgpu::TextureFormat,
        target: wgpu::TextureFormat,
    ) -> Self {
        use wgpu::VertexFormat::{Float32, Float32x3, Float32x4};
        let field =
            |format, offset, shader_location| wgpu::VertexAttribute { format, offset, shader_location };
        let skin = [
            field(Float32x3, 0, 0),
            field(Float32, 12, 1),
            field(Float32, 16, 2),
            field(Float32, 20, 3),
            field(Float32, 24, 4),
            field(Float32x3, 28, 5),
        ];
        let corner = [field(Float32x3, 0, 0), field(Float32x3, 12, 1)];
        let piece = [0, 1, 2, 3, 4].map(|i| field(Float32x4, i * 16, i as u32 + 2));
        let skins = [Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Skin>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &skin,
        })];
        let forms = [
            Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Corner>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &corner,
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Piece>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &piece,
            }),
        ];
        let one_plus = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let make = |entries: [&str; 2],
                    buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
                    deep: bool,
                    glow: bool,
                    format| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("glisse"),
                layout: Some(if deep { one } else { two }),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some(entries[0]),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: Default::default(),
                depth_stencil: deep.then(|| wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(!glow),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: if deep { SAMPLES } else { 1 },
                    ..Default::default()
                },
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(entries[1]),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: glow.then_some(wgpu::BlendState { color: one_plus, alpha: one_plus }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            sky: make(["vs_sky", "fs_sky"], &[], true, false, hdr),
            soil: make(["vs_ground", "fs_ground"], &skins, true, false, hdr),
            road: make(["vs_road", "fs_road"], &skins, true, false, hdr),
            piece: make(["vs_piece", "fs_piece"], &forms, true, false, hdr),
            glow: make(["vs_piece", "fs_glow"], &forms, true, true, hdr),
            down: make(["vs_flat", "fs_down"], &[], false, false, hdr),
            show: make(["vs_flat", "fs_show"], &[], false, false, target),
        }
    }
}

struct Paint(Shot);

impl CallbackTrait for Paint {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _: &ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if resources.get::<Mutex<Renderer>>().is_none()
            && let Some(format) = resources.get::<Target>().map(|t| t.0)
        {
            resources.insert(Mutex::new(Renderer::new(device, format)));
        }
        if let Some(r) = resources.get_mut::<Mutex<Renderer>>() {
            r.get_mut().unwrap_or_else(|e| e.into_inner()).render(device, queue, encoder, &self.0);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        if let Some(r) = resources.get::<Mutex<Renderer>>() {
            r.lock().unwrap_or_else(|e| e.into_inner()).present(pass);
        }
    }
}

/// Dessine la scène dans `rect`.
pub fn paint(p: &egui::Painter, rect: Rect, s: &Scene<'_>) {
    let k = p.ctx().pixels_per_point();
    let shot = Shot::new(s, [rect.width() * k, rect.height() * k]);
    p.add(egui_wgpu::Callback::new_paint_callback(rect, Paint(shot)));
}

/// Rend toute la mémoire du jeu.
pub fn release(state: &RenderState) {
    state.renderer.write().callback_resources.remove::<Mutex<Renderer>>();
}

#[cfg(test)]
mod tests;
