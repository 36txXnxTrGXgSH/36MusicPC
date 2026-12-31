//! Impression des mots sur la carte graphique : sur une couche, par-dessus l'écran, ou dans une photo.
//!
//! Dans une photo, le mot est vraiment posé sur l'image, derrière le sujet : tous les effets du
//! diaporama le montrent alors avec elle, déformé et découpé comme le reste.

use super::{EFFECTS, Lettering, Table};
use crate::gpu::{self, Key, Kind, build, filtering, layout, picture, view_entry};
use egui_wgpu::wgpu;
use std::time::{Duration, Instant};

/// Où se dessine un mot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Use {
    /// Une couche entière, avec son décor.
    Scene = 0,
    /// Par-dessus l'écran.
    Over = 1,
    Photo = 2,
    /// Sous une photo réduite, qui sert aussi de fond.
    Back = 3,
}

/// Ce qu'un mot trouve sous lui : un numéro, le contour d'un sujet, une image.
pub(crate) type Under<'a> = (u64, Option<&'a wgpu::TextureView>, &'a wgpu::TextureView);
/// À partir de ce numéro, l'image est une image de travail et non une photo.
pub(crate) const SCREENS: u64 = 1 << 63;

/// Format des photos sur la carte graphique.
const PHOTO: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Emplacements de données : les couches, la photo, l'écran.
const SLOTS: usize = 8;
pub(crate) const ON_PHOTO: usize = SLOTS - 2;
pub(crate) const ON_SCREEN: usize = SLOTS - 1;
const UNUSED: Duration = Duration::from_secs(8);

impl Use {
    pub fn key(self, effect: usize) -> Key {
        Key { kind: Kind::Text, part: effect.min(EFFECTS.len() - 1) as u8 | (self as u8) << 6 }
    }

    /// Usage et effet d'un shader de texte.
    pub fn of(part: u8) -> (Self, usize) {
        let usage = [Self::Scene, Self::Over, Self::Photo, Self::Back][usize::from(part >> 6)];
        (usage, usize::from(part & 63).min(EFFECTS.len() - 1))
    }

    /// Entrée du shader, format et mélange. Un mot posé garde ce qu'il y a dessous ; sa lumière s'ajoute.
    pub fn target(self, screen: wgpu::TextureFormat) -> (&'static str, wgpu::TextureFormat, bool) {
        match self {
            Self::Scene => ("fs", gpu::CANVAS, false),
            Self::Over => ("over", screen, true),
            Self::Photo => ("over", PHOTO, true),
            Self::Back => ("back", gpu::CANVAS, false),
        }
    }
}

/// Une photo et le mot posé dessus.
struct Inked {
    id: u64,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    /// Chaque réduction, et la précédente prête à lire.
    levels: Vec<(wgpu::TextureView, Option<wgpu::BindGroup>)>,
    /// Partie à remettre à neuf, en pixels ; `None` : toute l'image.
    dirty: Option<[u32; 4]>,
}

pub(crate) struct Press {
    pub layout: wgpu::BindGroupLayout,
    buffer: wgpu::Buffer,
    stride: u64,
    sampler: wgpu::Sampler,
    sheets: Vec<(u64, wgpu::TextureView, Instant)>,
    groups: Vec<([u64; 2], wgpu::BindGroup, Instant)>,
    blank: wgpu::TextureView,
    inked: Vec<Inked>,
    shrink: Option<(wgpu::BindGroupLayout, wgpu::RenderPipeline)>,
}

/// Réunion de deux zones en pixels.
fn union(a: [u32; 4], b: [u32; 4]) -> [u32; 4] {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

/// Zone de 0 à 1 en pixels, élargie au multiple de `step` pour des réductions exactes.
pub(crate) fn pixels(area: [f32; 4], size: [u32; 2], step: u32) -> [u32; 4] {
    std::array::from_fn(|i| {
        let (v, most) = (area[i] * size[i % 2] as f32, size[i % 2]);
        let v = if i < 2 { v.floor() as u32 / step * step } else { (v.ceil() as u32).div_ceil(step) * step };
        v.min(most)
    })
}

impl Press {
    pub fn new(device: &wgpu::Device, sampler: &wgpu::Sampler) -> Self {
        let size = size_of::<Table>() as u64;
        let stride = size.next_multiple_of(u64::from(device.limits().min_uniform_buffer_offset_alignment));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("visuels.mots"),
            entries: &[
                picture(0),
                filtering(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: std::num::NonZeroU64::new(size),
                    },
                    count: None,
                },
                picture(3),
                picture(4),
            ],
        });
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("visuels.mots"),
            size: stride * SLOTS as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let blank = gpu::texture(device, "visuels.vide", [1, 1], wgpu::TextureFormat::Rgba16Float);
        Self {
            layout,
            buffer,
            stride,
            sampler: sampler.clone(),
            sheets: Vec::new(),
            groups: Vec::new(),
            blank,
            inked: Vec::new(),
            shrink: None,
        }
    }

    pub fn tidy(&mut self) {
        self.sheets.retain(|s| s.2.elapsed() < UNUSED);
        self.groups.retain(|g| g.2.elapsed() < UNUSED);
    }

    /// Envoie les lettres et les données d'un mot. `under` : ce qu'il y a dessous, avec son numéro, le
    /// contour du sujet pour passer derrière, et l'image.
    pub fn load(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        l: &Lettering,
        table: &Table,
        under: Option<Under<'_>>,
        slot: usize,
    ) {
        let now = Instant::now();
        queue.write_buffer(&self.buffer, slot as u64 * self.stride, bytemuck::bytes_of(table));
        let id = l.sheet.id;
        match self.sheets.iter_mut().find(|s| s.0 == id) {
            Some(s) => s.2 = now,
            None => {
                let [width, height] = l.sheet.size;
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("visuels.lettres"),
                    size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::R16Float,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                queue.write_texture(
                    texture.as_image_copy(),
                    bytemuck::cast_slice(&l.sheet.data),
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(width * 2),
                        rows_per_image: Some(height),
                    },
                    texture.size(),
                );
                self.sheets.push((id, texture.create_view(&Default::default()), now));
            }
        }
        let key = [id, under.map_or(0, |m| m.0)];
        if let Some(g) = self.groups.iter_mut().find(|g| g.0 == key) {
            g.2 = now;
            return;
        }
        let Some(sheet) = self.sheets.iter().find(|s| s.0 == id) else { return };
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("visuels.mots"),
            layout: &self.layout,
            entries: &[
                view_entry(0, &sheet.1),
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &self.buffer,
                        offset: 0,
                        size: std::num::NonZeroU64::new(size_of::<Table>() as u64),
                    }),
                },
                view_entry(3, under.and_then(|m| m.1).unwrap_or(&self.blank)),
                view_entry(4, under.map_or(&self.blank, |m| m.2)),
            ],
        });
        self.groups.push((key, group, now));
    }

    /// Les images de travail ont changé : plus rien ne doit les retenir.
    pub fn moved(&mut self) {
        self.groups.retain(|g| g.0[1] < SCREENS);
    }

    /// Dessine un mot envoyé par `load` dans la passe en cours.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, sheet: u64, mask: u64, slot: usize) {
        if let Some(g) = self.groups.iter().find(|g| g.0 == [sheet, mask]) {
            pass.set_bind_group(1, &g.1, &[(slot as u64 * self.stride) as u32]);
            pass.draw(0..3, 0..1);
        }
    }

    /// La photo `id` avec son mot, si elle en porte un.
    pub fn inked(&self, id: u64) -> Option<&wgpu::TextureView> {
        self.inked.iter().find(|i| i.id == id).map(|i| &i.view)
    }

    /// Oublie les photos qui ne sont plus à l'écran, et celle de l'instant si son mot est parti.
    pub fn keep(&mut self, wanted: impl Fn(u64) -> bool) {
        self.inked.retain(|i| wanted(i.id));
    }

    /// Remet la photo à neuf là où était le mot, puis l'y pose à nouveau.
    #[allow(clippy::too_many_arguments)]
    pub fn ink(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        pipeline: &wgpu::RenderPipeline,
        common: (&wgpu::BindGroup, u32),
        (id, photo): (u64, &wgpu::Texture),
        moved: bool,
        area: [f32; 4],
        sheet: u64,
    ) {
        let (size, count) = ([photo.width(), photo.height()], photo.mip_level_count());
        if self.shrink.is_none() {
            let entries = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("visuels.reduction"),
                entries: &[picture(0)],
            });
            let source = gpu::shrink_text();
            let pipe = build(device, &source, "fs", &layout(device, &[&entries]), PHOTO, false);
            self.shrink = Some((entries, pipe));
        }
        let Some((entries, shrink)) = &self.shrink else { return };
        if !self.inked.iter().any(|i| i.id == id) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("visuels.photo et mot"),
                size: photo.size(),
                mip_level_count: count,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: PHOTO,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let level = |i| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    base_mip_level: i,
                    mip_level_count: Some(1),
                    ..Default::default()
                })
            };
            let views: Vec<_> = (0..count).map(level).collect();
            let read = |i: u32| {
                let i = i.checked_sub(1)?;
                Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("visuels.reduction"),
                    layout: entries,
                    entries: &[view_entry(0, &views[i as usize])],
                }))
            };
            let groups: Vec<_> = (0..count).map(read).collect();
            let view = texture.create_view(&Default::default());
            self.inked.push(Inked {
                id,
                texture,
                view,
                levels: views.into_iter().zip(groups).collect(),
                dirty: None,
            });
        }
        let Some(inked) = self.inked.iter_mut().find(|i| i.id == id) else { return };
        let new = pixels(area, size, 1 << (count - 1).min(6));
        let old = inked.dirty.filter(|_| !moved);
        let work = old.map_or([0, 0, size[0], size[1]], |o| union(o, new));
        inked.dirty = Some(new);
        // Une photo neuve se copie avec ses réductions ; ensuite, seulement ce qui a bougé.
        for i in 0..if old.is_some() { 1 } else { count } {
            let from = [work[0] >> i, work[1] >> i];
            let to = [(work[2] >> i).max(1), (work[3] >> i).max(1)];
            let origin = wgpu::Origin3d { x: from[0], y: from[1], z: 0 };
            let side = |t| wgpu::TexelCopyTextureInfo {
                texture: t,
                mip_level: i,
                origin,
                aspect: wgpu::TextureAspect::All,
            };
            let extent =
                wgpu::Extent3d { width: to[0] - from[0], height: to[1] - from[1], depth_or_array_layers: 1 };
            encoder.copy_texture_to_texture(side(photo), side(&inked.texture), extent);
        }
        for (i, (view, read)) in inked.levels.iter().enumerate() {
            let part = if i == 0 { new } else { old.map_or(new, |_| work) };
            let [x, y] = [part[0] >> i, part[1] >> i];
            // Un pixel de plus au bord : une réduction de taille impaire y mêle deux colonnes.
            let end = |k: usize| ((part[k + 2] >> i) + 1).min((size[k] >> i).max(1));
            let (w, h) = (end(0).saturating_sub(x), end(1).saturating_sub(y));
            if w == 0 || h == 0 {
                continue;
            }
            let mut pass = gpu::pass_over(encoder, view, None);
            pass.set_scissor_rect(x, y, w, h);
            match read {
                None => {
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(0, common.0, &[common.1]);
                    if let Some(g) = self.groups.iter().find(|g| g.0 == [sheet, id]) {
                        pass.set_bind_group(1, &g.1, &[(ON_PHOTO as u64 * self.stride) as u32]);
                        pass.draw(0..3, 0..1);
                    }
                }
                Some(g) => {
                    pass.set_pipeline(shrink);
                    pass.set_bind_group(0, g, &[]);
                    pass.draw(0..3, 0..1);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_hold_the_use_and_the_effect() {
        for usage in [Use::Scene, Use::Over, Use::Photo, Use::Back] {
            for effect in 0..EFFECTS.len() {
                assert_eq!(Use::of(usage.key(effect).part), (usage, effect));
            }
        }
        assert!(EFFECTS.len() < 64);
    }

    #[test]
    fn areas_stay_inside_the_picture() {
        assert_eq!(pixels([0.1, 0.1, 0.5, 0.5], [1000, 500], 64), [64, 0, 512, 256]);
        assert_eq!(pixels([0.9, 0.9, 1.0, 1.0], [1000, 500], 64), [896, 448, 1000, 500]);
        assert_eq!(union([10, 10, 20, 20], [0, 15, 15, 40]), [0, 10, 20, 40]);
    }
}
