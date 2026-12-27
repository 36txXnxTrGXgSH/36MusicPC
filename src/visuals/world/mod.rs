//! Mondes 3D : relief, nuée, objet et grille.
//!
//! Tous partagent le même socle. À chaque image, un calcul met à jour la mémoire du monde sur la
//! carte graphique, puis le ciel et les objets se dessinent en couleurs HDR lissées, et une dernière
//! passe ajoute halo, netteté et traînées. Un monde de plus demande un fichier WGSL (`sky`, `behind`,
//! `advance`, `vs3`, `fs3`) et une ligne dans `plan`.

pub mod camera;

use crate::Path;
use crate::gpu::{Kind, Shader, Uniforms, layout};
use camera::{Camera, Cue, Shot};
use egui_wgpu::wgpu;
use std::collections::HashMap;
use std::num::NonZeroU64;

/// Points lissés par pixel.
const SAMPLES: u32 = 4;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Au-delà, l'image 3D est calculée plus petite puis agrandie.
const LARGEST: f32 = 1920.0 * 1080.0;
/// Images sans usage avant de rendre la mémoire d'un monde.
const FORGET: u64 = 600;

const LAND_CELL: f64 = 0.55;
const LAND_ROWS: f64 = 256.0;
/// Rangées de relief derrière la caméra.
const LAND_BEHIND: f64 = 8.0;
const GRAINS: u32 = 160_000;

/// Ce qu'un monde demande à chaque image.
struct Plan {
    /// Mémoire, en octets.
    memory: u64,
    work: [u32; 3],
    vertices: u32,
    instances: u32,
}

fn plan(kind: Kind, variant: usize, amount: f32) -> Plan {
    let history = 128 * 16 * 16;
    let some = |n: u32| (n as f32 * amount.clamp(0.1, 1.0)) as u32;
    match (kind, variant) {
        (Kind::Land, 2) => {
            Plan { memory: 192 * 256 * 16, work: [24, 32, 1], vertices: 42, instances: 38 * 51 }
        }
        (Kind::Land, _) => {
            Plan { memory: 192 * 256 * 16, work: [24, 32, 1], vertices: 191 * 255 * 6, instances: 1 }
        }
        (Kind::Swarm, v) => {
            let n = some([45_000, GRAINS, 30_000, GRAINS][v.min(3)]).max(1000);
            Plan { memory: u64::from(GRAINS) * 32, work: [n.div_ceil(64), 1, 1], vertices: 6, instances: n }
        }
        (Kind::Solid, _) => {
            // Les mêmes nombres que `mesh()` dans le shader.
            let mesh = if amount < 0.7 { 160 * 80 } else { 288 * 144 };
            Plan { memory: history, work: [1, 16, 1], vertices: mesh * 6, instances: 2 }
        }
        _ => Plan { memory: history, work: [1, 16, 1], vertices: 18, instances: 96 * 100 },
    }
}

/// Étapes de dessin d'un monde, construites en arrière-plan.
pub(crate) struct Pipes {
    advance: wgpu::ComputePipeline,
    sky: wgpu::RenderPipeline,
    mesh: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    post: wgpu::RenderPipeline,
}

/// Formes des données partagées par tous les mondes.
#[derive(Clone)]
pub(crate) struct Layouts {
    write: wgpu::BindGroupLayout,
    read: wgpu::BindGroupLayout,
    small: wgpu::BindGroupLayout,
    finish: wgpu::BindGroupLayout,
    uniform: wgpu::BindGroupLayout,
    hdr: wgpu::TextureFormat,
}

struct State {
    kind: Kind,
    memory: wgpu::Buffer,
    write: wgpu::BindGroup,
    read: wgpu::BindGroup,
    camera: Camera,
    last: Option<Shot>,
    /// Chemin et dernière rangée écrite.
    travel: f64,
    row: f64,
    /// Variante et graine pour lesquelles la mémoire est valable.
    made_for: Option<(usize, u32)>,
    used: u64,
}

struct Targets {
    size: [u32; 2],
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    flat: wgpu::TextureView,
    small: [wgpu::TextureView; 4],
    /// Source de chaque réduction.
    steps: Vec<wgpu::BindGroup>,
    finish: wgpu::BindGroup,
    used: u64,
}

pub(crate) struct Worlds {
    pub layouts: Layouts,
    sampler: wgpu::Sampler,
    states: HashMap<u64, State>,
    targets: Option<Targets>,
    tick: u64,
}

fn entry(binding: u32, visibility: wgpu::ShaderStages, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None }
}

fn image(binding: u32) -> wgpu::BindGroupLayoutEntry {
    crate::gpu::picture(binding)
}

impl Layouts {
    fn new(device: &wgpu::Device, uniform: &wgpu::BindGroupLayout) -> Self {
        let make = |entries: &[_]| {
            device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("mondes"), entries })
        };
        let memory = |binding, visibility, read_only| {
            let ty = wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only },
                has_dynamic_offset: false,
                min_binding_size: NonZeroU64::new(16),
            };
            entry(binding, visibility, ty)
        };
        let smp = crate::gpu::filtering(2);
        let deep = entry(
            4,
            wgpu::ShaderStages::FRAGMENT,
            wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: true,
            },
        );
        // Trente-deux bits par pixel quand la carte le permet, soixante-quatre sinon.
        let light = device.features().contains(wgpu::Features::RG11B10UFLOAT_RENDERABLE);
        Self {
            write: make(&[memory(0, wgpu::ShaderStages::COMPUTE, false)]),
            read: make(&[memory(1, wgpu::ShaderStages::VERTEX_FRAGMENT, true)]),
            small: make(&[smp, image(3)]),
            finish: make(&[smp, image(3), deep, image(5), image(6), image(7), image(8)]),
            uniform: uniform.clone(),
            hdr: if light { wgpu::TextureFormat::Rg11b10Ufloat } else { wgpu::TextureFormat::Rgba16Float },
        }
    }

    /// Construit les étapes d'un monde ; prend quelques dizaines de millisecondes.
    pub fn build(
        &self,
        device: &wgpu::Device,
        kind: Kind,
        source: &str,
        canvas: wgpu::TextureFormat,
    ) -> Pipes {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("monde"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let flat = |entry: &str, group: &wgpu::BindGroupLayout, format| {
            render(
                device,
                &module,
                &layout(device, &[&self.uniform, group]),
                Step { entries: ["vs", entry], format, depth: None, add: false },
            )
        };
        let solid = |entries, write, compare, add| {
            render(
                device,
                &module,
                &layout(device, &[&self.uniform, &self.read]),
                Step { entries, format: self.hdr, depth: Some((write, compare)), add },
            )
        };
        // Les grains s'ajoutent les uns aux autres : leur ordre ne compte pas.
        let light = kind == Kind::Swarm;
        Pipes {
            advance: device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("monde"),
                layout: Some(&layout(device, &[&self.uniform, &self.write])),
                module: &module,
                entry_point: Some("advance"),
                compilation_options: Default::default(),
                cache: None,
            }),
            sky: solid(["vs", "heaven"], false, wgpu::CompareFunction::Always, false),
            mesh: solid(["vs3", "fs3"], !light, wgpu::CompareFunction::LessEqual, light),
            down: flat("down", &self.small, self.hdr),
            post: flat("post", &self.finish, canvas),
        }
    }
}

struct Step<'a> {
    entries: [&'a str; 2],
    format: wgpu::TextureFormat,
    /// Écriture et comparaison de la profondeur ; sans elle, l'image n'est pas lissée.
    depth: Option<(bool, wgpu::CompareFunction)>,
    add: bool,
}

fn render(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    s: Step<'_>,
) -> wgpu::RenderPipeline {
    let one = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("monde"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(s.entries[0]),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: s.depth.map(|(write, compare)| wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(write),
            depth_compare: Some(compare),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: if s.depth.is_some() { SAMPLES } else { 1 },
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(s.entries[1]),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: s.format,
                blend: s.add.then_some(wgpu::BlendState { color: one, alpha: one }),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// Vrai si la carte sait faire tourner les mondes : calculs et mémoire lisible par les sommets.
pub(crate) fn supported(adapter: &wgpu::Adapter) -> bool {
    let d = adapter.get_downlevel_capabilities();
    d.flags.contains(wgpu::DownlevelFlags::COMPUTE_SHADERS | wgpu::DownlevelFlags::VERTEX_STORAGE)
        && adapter.limits().max_storage_buffer_binding_size >= u64::from(GRAINS) * 32
}

impl Worlds {
    pub fn new(device: &wgpu::Device, uniform: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler) -> Self {
        Self {
            layouts: Layouts::new(device, uniform),
            sampler: sampler.clone(),
            states: HashMap::new(),
            targets: None,
            tick: 0,
        }
    }

    /// Une image commence : ce qui ne sert plus rend sa mémoire.
    pub fn tidy(&mut self) {
        self.tick += 1;
        let old = self.tick.saturating_sub(FORGET);
        self.states.retain(|_, s| s.used >= old);
        if self.targets.as_ref().is_some_and(|t| t.used < old) {
            self.targets = None;
        }
    }

    fn state(&mut self, device: &wgpu::Device, kind: Kind, id: u64) -> &mut State {
        let Self { states, layouts, .. } = self;
        // Une couche qui change de monde repart d'une mémoire vide.
        if states.get(&id).is_some_and(|s| s.kind != kind) {
            states.remove(&id);
        }
        states.entry(id).or_insert_with(|| {
            let memory = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("monde.memoire"),
                size: plan(kind, 0, 1.0).memory,
                usage: wgpu::BufferUsages::STORAGE,
                mapped_at_creation: false,
            });
            let group = |layout, binding| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("monde.memoire"),
                    layout,
                    entries: &[wgpu::BindGroupEntry { binding, resource: memory.as_entire_binding() }],
                })
            };
            State {
                kind,
                write: group(&layouts.write, 0),
                read: group(&layouts.read, 1),
                memory,
                camera: Camera::default(),
                last: None,
                travel: 0.0,
                row: 0.0,
                made_for: None,
                used: 0,
            }
        })
    }

    /// Place la caméra et dit à la carte ce qu'il reste à construire du monde.
    pub fn aim(&mut self, device: &wgpu::Device, kind: Kind, u: &mut Uniforms, path: Path) {
        let travel = path.travel;
        let tick = self.tick;
        let ratio = u.size[0] / u.size[1].max(1.0);
        let s = self.state(device, kind, path.id);
        s.used = tick;
        let variant = u.look[0].max(0.0) as usize;
        let shot = s.camera.follow(
            kind,
            variant,
            &Cue {
                time: u.time,
                dt: u.go[1],
                bar: u.walk[1],
                section: u.walk[2],
                mapped: u.walk[3] > 0.5,
                kick: u.onset[0],
                beat: u.beat,
            },
        );
        let made_for = Some((variant, u.track[0].to_bits()));
        let anew = s.made_for != made_for || travel < s.travel;
        let (base, offset, newest) = if kind == Kind::Land {
            let base = (travel / LAND_CELL).floor() - LAND_BEHIND;
            (base, travel - base * LAND_CELL, base + LAND_ROWS)
        } else {
            let ticks = f64::from(u.time) * 60.0;
            (ticks.floor(), ticks.fract(), ticks.floor() + 1.0)
        };
        // Le relief défile sous une caméra fixe : son image d'avant se voit de plus loin.
        let mut was = s.last.filter(|_| !anew).unwrap_or(shot);
        if kind == Kind::Land && !anew {
            let step = (travel - s.travel) as f32;
            was.eye.z += step;
            was.aim.z += step;
        }
        let fresh = if anew { base } else { s.row };
        u.ground = [base as f32, offset as f32, fresh as f32, f32::from(anew)];
        u.go[3] = s.camera.push();
        let (right, up) = shot.sides(ratio);
        let focus = shot.eye.distance(shot.aim);
        u.eye = shot.eye.extend(focus).to_array();
        u.side = right.extend(u.side[3]).to_array();
        u.up = up.extend(0.0).to_array();
        u.ahead = shot.ahead().extend(0.0).to_array();
        u.view = shot.matrix(ratio).to_cols_array_2d();
        u.before = was.matrix(ratio).to_cols_array_2d();
        (s.last, s.travel, s.row, s.made_for) = (Some(shot), travel, newest, made_for);
    }

    fn targets(&mut self, device: &wgpu::Device, size: [f32; 2]) {
        let k = (LARGEST / (size[0] * size[1]).max(1.0)).sqrt().min(1.0);
        let size = size.map(|v| (v * k).round().max(16.0) as u32);
        if let Some(t) = &mut self.targets
            && t.size == size
        {
            t.used = self.tick;
            return;
        }
        let hdr = self.layouts.hdr;
        let make = |size: [u32; 2], format, samples, extra: wgpu::TextureUsages| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("monde.image"),
                    size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: samples,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | extra,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let bound = wgpu::TextureUsages::TEXTURE_BINDING;
        let color = make(size, hdr, SAMPLES, wgpu::TextureUsages::empty());
        let depth = make(size, DEPTH, SAMPLES, bound);
        let flat = make(size, hdr, 1, bound);
        let small = [4, 8, 16, 32].map(|k| make(size.map(|v| (v / k).max(2)), hdr, 1, bound));
        let smp =
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) };
        let view = crate::gpu::view_entry;
        let group = |layout, entries: &[_]| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("monde.image"),
                layout,
                entries,
            })
        };
        let steps = [&flat, &small[0], &small[1], &small[2]]
            .map(|v| group(&self.layouts.small, &[smp.clone(), view(3, v)]))
            .to_vec();
        let finish = group(
            &self.layouts.finish,
            &[
                smp.clone(),
                view(3, &flat),
                view(4, &depth),
                view(5, &small[0]),
                view(6, &small[1]),
                view(7, &small[2]),
                view(8, &small[3]),
            ],
        );
        self.targets = Some(Targets { size, color, depth, flat, small, steps, finish, used: self.tick });
    }

    /// Calcule puis dessine un monde dans `out`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        pipes: &Pipes,
        (kind, shader): (Kind, &Shader),
        size: [f32; 2],
        uniforms: (&wgpu::BindGroup, u32),
        out: &wgpu::TextureView,
        timing: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) {
        let u = &shader.uniforms;
        self.targets(device, size);
        let (Some(t), Some(s)) = (&self.targets, self.states.get(&shader.path.id).filter(|s| s.kind == kind))
        else {
            return;
        };
        let plan = plan(kind, u.look[0].max(0.0) as usize, u.shape[2]);
        debug_assert!(s.memory.size() >= plan.memory);
        let (first, last) = timing.map_or((None, None), |t| {
            (
                Some(wgpu::ComputePassTimestampWrites {
                    query_set: t.query_set,
                    beginning_of_pass_write_index: t.beginning_of_pass_write_index,
                    end_of_pass_write_index: None,
                }),
                Some(wgpu::RenderPassTimestampWrites { beginning_of_pass_write_index: None, ..t }),
            )
        });
        let (group, offset) = uniforms;
        let mut work = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("monde"),
            timestamp_writes: first,
        });
        work.set_pipeline(&pipes.advance);
        work.set_bind_group(0, group, &[offset]);
        work.set_bind_group(1, &s.write, &[]);
        work.dispatch_workgroups(plan.work[0], plan.work[1], plan.work[2]);
        drop(work);

        let mut p = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("monde"),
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
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.set_bind_group(0, group, &[offset]);
        p.set_bind_group(1, &s.read, &[]);
        p.set_pipeline(&pipes.sky);
        p.draw(0..3, 0..1);
        p.set_pipeline(&pipes.mesh);
        p.draw(0..plan.vertices, 0..plan.instances);
        drop(p);

        if u.side[3] > 0.5 {
            for (small, source) in t.small.iter().zip(&t.steps) {
                let mut p = crate::gpu::pass(encoder, small, None, None);
                p.set_pipeline(&pipes.down);
                p.set_bind_group(0, group, &[offset]);
                p.set_bind_group(1, source, &[]);
                p.draw(0..3, 0..1);
            }
        }
        let mut p = crate::gpu::pass(encoder, out, None, last);
        p.set_pipeline(&pipes.post);
        p.set_bind_group(0, group, &[offset]);
        p.set_bind_group(1, &t.finish, &[]);
        p.draw(0..3, 0..1);
    }
}
