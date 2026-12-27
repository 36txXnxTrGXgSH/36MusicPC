//! Temps passé par la carte graphique dans chaque couche, pour l'affichage de contrôle (F3).

use egui_wgpu::wgpu;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const MOST: u32 = 64;

static WANTED: AtomicBool = AtomicBool::new(false);
static COSTS: Mutex<Vec<(String, f32)>> = Mutex::new(Vec::new());

/// Active la mesure ; elle ne coûte rien le reste du temps.
pub fn measure(on: bool) {
    WANTED.store(on, Ordering::Relaxed);
}

/// Dernières durées, en millisecondes, par couche.
pub fn costs() -> Vec<(String, f32)> {
    COSTS.lock().map(|c| c.clone()).unwrap_or_default()
}

const IDLE: u8 = 0;
/// Copiée dans une image en cours : lisible seulement à l'image suivante.
const COPIED: u8 = 1;
const MAPPING: u8 = 2;
const MAPPED: u8 = 3;
const FAILED: u8 = 4;

pub(crate) struct Timer {
    set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
    period: f32,
    state: Arc<AtomicU8>,
    names: Vec<String>,
    pending: Vec<String>,
    on: bool,
}

impl Timer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("visuels.mesure"),
                size: u64::from(MOST) * 8,
                usage,
                mapped_at_creation: false,
            })
        };
        Some(Self {
            set: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("visuels.mesure"),
                ty: wgpu::QueryType::Timestamp,
                count: MOST,
            }),
            resolve: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            read: buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ),
            period: queue.get_timestamp_period(),
            state: Arc::new(AtomicU8::new(IDLE)),
            names: Vec::new(),
            pending: Vec::new(),
            on: false,
        })
    }

    pub fn begin(&mut self) {
        match self.state.load(Ordering::Acquire) {
            COPIED => {
                self.state.store(MAPPING, Ordering::Release);
                let state = self.state.clone();
                self.read.slice(..).map_async(wgpu::MapMode::Read, move |r| {
                    state.store(if r.is_ok() { MAPPED } else { FAILED }, Ordering::Release);
                });
            }
            MAPPED => {
                self.collect();
                self.read.unmap();
                self.state.store(IDLE, Ordering::Release);
            }
            FAILED => self.state.store(IDLE, Ordering::Release),
            _ => {}
        }
        self.names.clear();
        self.on = WANTED.load(Ordering::Relaxed) && self.state.load(Ordering::Acquire) == IDLE;
    }

    fn collect(&mut self) {
        let Ok(data) = self.read.slice(..).get_mapped_range() else { return };
        let ticks: &[u64] = bytemuck::cast_slice(&data);
        let mut sums: Vec<(String, f32)> = Vec::new();
        for (i, name) in self.pending.iter().enumerate() {
            let ms = ticks[i * 2 + 1].saturating_sub(ticks[i * 2]) as f32 * self.period / 1e6;
            match sums.iter_mut().find(|s| s.0 == *name) {
                Some(s) => s.1 += ms,
                None => sums.push((name.clone(), ms)),
            }
        }
        if let Ok(mut c) = COSTS.lock() {
            for s in &mut sums {
                if let Some(old) = c.iter().find(|o| o.0 == s.0) {
                    s.1 = old.1 + (s.1 - old.1) * 0.15;
                }
            }
            *c = sums;
        }
    }

    /// Repères de début et de fin de la prochaine passe.
    pub fn next(&mut self, name: &str) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        let i = self.names.len() as u32 * 2;
        if !self.on || i + 1 >= MOST {
            return None;
        }
        self.names.push(name.into());
        Some(wgpu::RenderPassTimestampWrites {
            query_set: &self.set,
            beginning_of_pass_write_index: Some(i),
            end_of_pass_write_index: Some(i + 1),
        })
    }

    pub fn end(&mut self, _: &wgpu::Device, encoder: &mut wgpu::CommandEncoder) {
        let n = self.names.len() as u32 * 2;
        if !self.on || n == 0 {
            return;
        }
        encoder.resolve_query_set(&self.set, 0..n, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.read, 0, u64::from(n) * 8);
        self.pending = std::mem::take(&mut self.names);
        self.state.store(COPIED, Ordering::Release);
    }
}
