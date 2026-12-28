//! Empilement des couches sur la carte graphique, fondu entre deux scènes et halo.
//!
//! Quatre images de travail suffisent, quel que soit le nombre de couches : chacune se dessine
//! dans une image libre, puis se mélange à ce qui est déjà posé.

use super::scene::{Blend, Mirror};
use super::timing::Timer;
use crate::gpu::{
    self, Bank, CANVAS, Key, SLOTS, Shader, Uniforms, build, filtering, layout, pass, picture, texture,
    view_entry, with_common,
};
use bytemuck::Zeroable;
use egui::{PaintCallbackInfo, Rect, Ui};
use egui_wgpu::wgpu;
use egui_wgpu::{Callback, CallbackResources, CallbackTrait, RenderState, ScreenDescriptor};
use std::sync::Mutex;

/// Images de travail d'une scène en couches ou d'un fondu.
const FULL: usize = 4;
/// Images avant de rendre la place en trop.
const SPARE: u32 = 240;

/// Une couche prête à dessiner.
pub(crate) struct Draw {
    pub name: String,
    pub shader: Shader,
    pub blend: Blend,
    pub opacity: f32,
    pub pan: f32,
    pub zoom: f32,
    pub mirror: Mirror,
    pub invert: bool,
}

impl Draw {
    /// Vrai si la couche se pose telle quelle : le mélange est alors inutile.
    fn plain(&self) -> bool {
        self.blend == Blend::Replace
            && self.opacity >= 1.0
            && self.pan == 0.0
            && self.zoom == 1.0
            && self.mirror == Mirror::None
            && !self.invert
    }
}

/// Une scène entière : ses couches et la couleur sous la première.
pub(crate) struct Stage {
    pub layers: Vec<Draw>,
    pub base: egui::Color32,
}

/// Ce que l'écran doit montrer à cette image.
pub(crate) struct Compose {
    pub ctx: egui::Context,
    /// Taille à l'écran, en pixels, et finesse de calcul.
    pub size: [f32; 2],
    pub scale: f32,
    pub now: Option<Stage>,
    pub old: Option<Stage>,
    /// Avancement du fondu vers `now`, de 0 à 1.
    pub fade: f32,
    pub glow: f32,
    /// Shaders à construire sans les attendre.
    pub warm: Vec<Key>,
}

/// Images de travail, à la taille de la vue : une seule pour une animation simple, quatre sinon.
struct Pool {
    size: [u32; 2],
    views: Vec<wgpu::TextureView>,
    /// Groupe « dessous, dessus » pour chaque paire d'images.
    pairs: Vec<wgpu::BindGroup>,
    glow: [wgpu::TextureView; 4],
    softened: Vec<wgpu::BindGroup>,
    lit: wgpu::BindGroup,
    /// Images passées avec plus de place que nécessaire.
    spare: u32,
}

pub(crate) struct Studio {
    bank: Bank,
    pair: wgpu::BindGroupLayout,
    four: wgpu::BindGroupLayout,
    blend: wgpu::RenderPipeline,
    bright: wgpu::RenderPipeline,
    soften: wgpu::RenderPipeline,
    show: wgpu::RenderPipeline,
    mirror: wgpu::Sampler,
    pool: Option<Pool>,
    timer: Option<Timer>,
    /// Images à montrer : ancienne, nouvelle.
    result: Option<[usize; 2]>,
    data: Vec<u8>,
}

/// Format de la fenêtre, pour construire le studio à la première animation.
pub(crate) struct Target(pub wgpu::TextureFormat);

/// À appeler une fois au lancement de la fenêtre. Rien n'est encore réservé sur la carte graphique.
pub fn init(state: &RenderState) {
    gpu::allow_worlds(crate::world::supported(&state.adapter));
    state.renderer.write().callback_resources.insert(Target(state.target_format));
}

/// Rend toute la mémoire des animations. Vrai s'il y avait quelque chose à rendre.
pub fn release(state: &RenderState) -> bool {
    let gone = state.renderer.write().callback_resources.remove::<Mutex<Studio>>().is_some();
    if gone {
        gpu::forget_ready();
    }
    gone
}

impl Studio {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, target: wgpu::TextureFormat) -> Self {
        let bank = Bank::new(device);
        let entries = |n| -> Vec<_> { (0..n).map(picture).collect() };
        let pair = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("visuels.paire"),
            entries: &[picture(0), picture(1), filtering(2)],
        });
        let four = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("visuels.halo"),
            entries: &entries(4),
        });
        let two = layout(device, &[&bank.uniform_layout, &pair]);
        let three = layout(device, &[&bank.uniform_layout, &pair, &four]);
        let compose = with_common(&gpu::compose_text());
        let show = with_common(&gpu::show_text());
        Self {
            blend: build(device, &compose, "blend", &two, CANVAS),
            bright: build(device, &compose, "bright", &two, CANVAS),
            soften: build(device, &compose, "soften", &two, CANVAS),
            show: build(device, &show, "fs", &three, target),
            // Une couche décalée ou réduite se prolonge en miroir : aucun bord ne se voit.
            mirror: device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: wgpu::AddressMode::MirrorRepeat,
                address_mode_v: wgpu::AddressMode::MirrorRepeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            timer: Timer::new(device, queue),
            bank,
            pair,
            four,
            pool: None,
            result: None,
            data: Vec::new(),
        }
    }

    fn pool(&mut self, device: &wgpu::Device, size: [u32; 2], count: usize) {
        if let Some(p) = self.pool.as_mut().filter(|p| p.size == size && p.views.len() >= count) {
            // Après un fondu, la place en trop est rendue au bout de quelques secondes.
            p.spare = if p.views.len() > count { p.spare + 1 } else { 0 };
            if p.spare < SPARE {
                return;
            }
        }
        self.bank.moved();
        let views: Vec<_> = (0..count).map(|_| texture(device, "visuels.couche", size, CANVAS)).collect();
        let glow = [4, 8, 16, 32]
            .map(|k| texture(device, "visuels.halo", [(size[0] / k).max(4), (size[1] / k).max(4)], CANVAS));
        let pair = |a: &wgpu::TextureView, b: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("visuels.paire"),
                layout: &self.pair,
                entries: &[
                    view_entry(0, a),
                    view_entry(1, b),
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.mirror),
                    },
                ],
            })
        };
        let pairs = (0..count * count).map(|i| pair(&views[i / count], &views[i % count])).collect();
        let softened = (0..3).map(|i| pair(&glow[i], &glow[i])).collect();
        let entries: Vec<_> = glow.iter().enumerate().map(|(i, v)| view_entry(i as u32, v)).collect();
        let lit = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("visuels.halo"),
            layout: &self.four,
            entries: &entries,
        });
        self.pool = Some(Pool { size, views, pairs, glow, softened, lit, spare: 0 });
    }

    /// Dessine toutes les couches dans les images de travail.
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        c: &Compose,
    ) {
        self.result = None;
        #[cfg(debug_assertions)]
        self.bank.reload();
        for key in c.keys() {
            let ctx = c.ctx.clone();
            self.bank.ready(device, key, move || ctx.request_repaint());
        }
        self.bank.tidy();
        let all_ready = |s: &Stage| s.layers.iter().all(|l| gpu::is_ready(l.shader.key));
        let now = c.now.as_ref().filter(|s| all_ready(s));
        let old = c.old.as_ref().filter(|s| all_ready(s));
        if now.is_none() && old.is_none() {
            return;
        }
        let k = c.scale;
        let size = [(c.size[0] * k).round().max(8.0) as u32, (c.size[1] * k).round().max(8.0) as u32];
        let simple = |s: &&Stage| s.layers.len() == 1 && s.layers[0].plain();
        let one = old.is_none() && now.is_some_and(|s| simple(&s));
        let count = if one { 1 } else { FULL };
        self.pool(device, size, count);
        let count = self.pool.as_ref().map_or(count, |p| p.views.len());
        // Une animation seule garde son image d'une fois sur l'autre dans la première case.
        let kept = self.pool.as_ref().filter(|_| one).map(|p| &p.views[0]);
        if !one || now.is_none_or(|s| s.layers[0].shader.photos.is_none()) {
            self.bank.moved();
        }

        // Toutes les données partent en un seul envoi. Le dernier emplacement sert au fondu.
        let stride = self.bank.stride as usize;
        self.data.clear();
        self.data.resize(stride * SLOTS, 0);
        for (slot, l) in old.iter().chain(&now).flat_map(|s| &s.layers).take(SLOTS - 1).enumerate() {
            let mut u = l.shader.uniforms;
            u.size = size.map(|v| v as f32);
            u.layer = [l.blend as u8 as f32, l.opacity, l.pan, l.zoom];
            (u.shape[0], u.shape[1]) = (l.mirror as u8 as f32, f32::from(l.invert));
            if l.shader.key.kind == gpu::Kind::Photo {
                u.ground[3] = f32::from(self.bank.hold(device, encoder, &l.shader, kept));
            }
            if l.shader.key.kind.is_world() {
                self.bank.worlds.aim(device, l.shader.key.kind, &mut u, l.shader.path);
            }
            let at = slot * stride;
            self.data[at..at + size_of::<Uniforms>()].copy_from_slice(bytemuck::bytes_of(&u));
        }
        let fade = match (&old, &now) {
            (Some(_), Some(_)) => c.fade.clamp(0.0, 1.0),
            (Some(_), None) => 0.0,
            _ => 1.0,
        };
        let mut last = Uniforms::zeroed();
        last.size = c.size;
        last.layer[1] = fade;
        last.shape[0] = c.glow;
        self.put(SLOTS - 1, &last);
        queue.write_buffer(&self.bank.uniform, 0, &self.data);

        if let Some(t) = &mut self.timer {
            t.begin();
        }
        let mut free: Vec<usize> = (0..count).rev().collect();
        let mut slot = 0;
        let a = old.map(|s| self.stage(device, queue, encoder, s, &mut slot, &mut free));
        let b = now.map(|s| self.stage(device, queue, encoder, s, &mut slot, &mut free));
        let (Some(first), Some(second)) = (a.or(b), b.or(a)) else { return };
        if c.glow > 0.0 {
            self.halo(encoder, first, second);
        }
        if let Some(t) = &mut self.timer {
            t.end(device, encoder);
        }
        self.result = Some([first, second]);
    }

    fn put(&mut self, slot: usize, u: &Uniforms) {
        let at = slot * self.bank.stride as usize;
        self.data[at..at + size_of::<Uniforms>()].copy_from_slice(bytemuck::bytes_of(u));
    }

    /// Empile une scène ; rend l'image qui la contient.
    fn stage(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        s: &Stage,
        slot: &mut u32,
        free: &mut Vec<usize>,
    ) -> usize {
        let Self { bank, pool, timer, blend, .. } = self;
        let Some(pool) = pool else { return 0 };
        let size = pool.size.map(|v| v as f32);
        let mut under: Option<usize> = None;
        let take = |free: &mut Vec<usize>| free.pop().unwrap_or(0);
        for (i, l) in s.layers.iter().enumerate() {
            if *slot as usize >= SLOTS - 1 {
                break;
            }
            let own = take(free);
            let timing = timer.as_mut().and_then(|t| t.next(&l.name));
            bank.draw(device, queue, encoder, &l.shader, size, *slot, &pool.views[own], timing);
            if i == 0 && l.plain() {
                under = Some(own);
            } else {
                let below = under.unwrap_or_else(|| {
                    // Une première couche transparente se pose sur la couleur de fond.
                    let v = take(free);
                    let [r, g, b, _] = gpu::rgba(s.base).map(f64::from);
                    drop(pass(encoder, &pool.views[v], Some(wgpu::Color { r, g, b, a: 1.0 }), None));
                    v
                });
                let out = take(free);
                let timing = timer.as_mut().and_then(|t| t.next("mélange"));
                let mut p = pass(encoder, &pool.views[out], None, timing);
                p.set_pipeline(blend);
                p.set_bind_group(0, &bank.group, &[*slot * bank.stride]);
                p.set_bind_group(1, &pool.pairs[below * pool.views.len() + own], &[]);
                p.draw(0..3, 0..1);
                drop(p);
                free.extend([below, own]);
                under = Some(out);
            }
            *slot += 1;
        }
        under.unwrap_or(0)
    }

    fn halo(&mut self, encoder: &mut wgpu::CommandEncoder, first: usize, second: usize) {
        let Self { bank, pool, timer, bright, soften, .. } = self;
        let Some(pool) = pool else { return };
        let offset = (SLOTS as u32 - 1) * bank.stride;
        for i in 0..4 {
            let timing = timer.as_mut().and_then(|t| t.next("halo"));
            let mut p = pass(encoder, &pool.glow[i], None, timing);
            p.set_pipeline(if i == 0 { bright } else { soften });
            p.set_bind_group(0, &bank.group, &[offset]);
            let source =
                if i == 0 { &pool.pairs[first * pool.views.len() + second] } else { &pool.softened[i - 1] };
            p.set_bind_group(1, source, &[]);
            p.draw(0..3, 0..1);
        }
    }

    #[cfg(test)]
    pub fn ready(&mut self, device: &wgpu::Device, key: Key) -> bool {
        self.bank.ready(device, key, || ())
    }

    /// Mélange de deux couleurs unies vers `target`, pour vérifier les formules.
    #[cfg(test)]
    pub fn try_blend(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &wgpu::TextureView,
        colors: [[f32; 3]; 2],
        kind: Blend,
        opacity: f32,
    ) {
        self.pool(device, [16, 16], FULL);
        self.data.clear();
        self.data.resize(self.bank.stride as usize * SLOTS, 0);
        let mut u = Uniforms::zeroed();
        u.size = [16.0; 2];
        u.layer = [kind as u8 as f32, opacity, 0.0, 1.0];
        self.put(0, &u);
        u.layer = [0.0, 1.0, 0.0, 1.0];
        self.put(SLOTS - 1, &u);
        queue.write_buffer(&self.bank.uniform, 0, &self.data);
        let mut e = device.create_command_encoder(&Default::default());
        if let Some(p) = &self.pool {
            for (i, c) in colors.iter().enumerate() {
                let [r, g, b] = c.map(f64::from);
                drop(pass(&mut e, &p.views[i], Some(wgpu::Color { r, g, b, a: 1.0 }), None));
            }
            let mut m = pass(&mut e, &p.views[2], None, None);
            m.set_pipeline(&self.blend);
            m.set_bind_group(0, &self.bank.group, &[0]);
            m.set_bind_group(1, &p.pairs[1], &[]);
            m.draw(0..3, 0..1);
        }
        self.result = Some([2, 2]);
        let mut last = pass(&mut e, target, None, None);
        self.present(&mut last);
        drop(last);
        queue.submit([e.finish()]);
    }

    /// Pose le résultat à l'écran.
    pub fn present(&self, pass: &mut wgpu::RenderPass<'_>) {
        let (Some([a, b]), Some(pool)) = (self.result, &self.pool) else { return };
        pass.set_pipeline(&self.show);
        pass.set_bind_group(0, &self.bank.group, &[(SLOTS as u32 - 1) * self.bank.stride]);
        pass.set_bind_group(1, &pool.pairs[a * pool.views.len() + b], &[]);
        pass.set_bind_group(2, &pool.lit, &[]);
        pass.draw(0..3, 0..1);
    }
}

impl Compose {
    fn keys(&self) -> impl Iterator<Item = Key> {
        let all = || self.now.iter().chain(&self.old).flat_map(|s| &s.layers);
        let layers = all().map(|l| l.shader.key).chain(all().filter_map(|l| l.shader.next));
        layers.chain(self.warm.iter().copied())
    }

    pub fn add(self, ui: &Ui, rect: Rect) {
        ui.painter().add(Callback::new_paint_callback(rect, self));
    }
}

impl CallbackTrait for Compose {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _: &ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if resources.get::<Mutex<Studio>>().is_none()
            && let Some(format) = resources.get::<Target>().map(|t| t.0)
        {
            resources.insert(Mutex::new(Studio::new(device, queue, format)));
        }
        if let Some(s) = resources.get_mut::<Mutex<Studio>>() {
            let s = s.get_mut().unwrap_or_else(|e| e.into_inner());
            s.render(device, queue, encoder, self);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _: PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        if let Some(s) = resources.get::<Mutex<Studio>>() {
            s.lock().unwrap_or_else(|e| e.into_inner()).present(pass);
        }
    }
}
