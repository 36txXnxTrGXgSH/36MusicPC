//! Pochettes : décodées hors de l'interface, gardées en mémoire dans une limite fixe.

use crossbeam_channel::{Receiver, Sender, unbounded};
use egui::{Color32, ColorImage, TextureHandle, TextureOptions};
use m36_core::library::Track;
use m36_visuals::pictures;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

type Key = (String, bool);

struct Loaded {
    texture: TextureHandle,
    dominant: Color32,
    used: u64,
}

struct Done {
    key: Key,
    image: Option<(ColorImage, Color32)>,
}

pub struct Covers {
    ctx: egui::Context,
    dir: PathBuf,
    ready: HashMap<Key, Loaded>,
    pending: HashSet<Key>,
    missing: HashSet<String>,
    tx: Sender<(Key, PathBuf)>,
    rx: Receiver<Done>,
    tick: u64,
}

/// Vignettes et grandes images gardées en même temps : environ 80 Mo au plus.
const SMALL: usize = 700;
const LARGE: usize = 8;

impl Covers {
    pub fn new(ctx: egui::Context, dir: PathBuf) -> Self {
        let (tx, jobs) = unbounded::<(Key, PathBuf)>();
        let (out, rx) = unbounded();
        for i in 0..2 {
            let (jobs, out, ctx) = (jobs.clone(), out.clone(), ctx.clone());
            let work = move || {
                while let Ok((key, path)) = jobs.recv() {
                    let image = decode(&path, if key.1 { 900 } else { 176 });
                    if out.send(Done { key, image }).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            };
            if let Err(e) = std::thread::Builder::new().name(format!("pochettes-{i}")).spawn(work) {
                tracing::error!("{e}");
            }
        }
        Self {
            ctx,
            dir,
            ready: HashMap::new(),
            pending: HashSet::new(),
            missing: HashSet::new(),
            tx,
            rx,
            tick: 0,
        }
    }

    /// À appeler une fois par image : range les pochettes arrivées et oublie les plus anciennes.
    pub fn poll(&mut self) {
        self.tick += 1;
        for d in self.rx.try_iter().take(24).collect::<Vec<_>>() {
            self.pending.remove(&d.key);
            match d.image {
                Some((img, dominant)) => {
                    let texture = self.ctx.load_texture(&d.key.0, img, TextureOptions::LINEAR);
                    self.ready.insert(d.key, Loaded { texture, dominant, used: self.tick });
                }
                None => {
                    self.missing.insert(d.key.0);
                }
            }
        }
        for (large, max) in [(false, SMALL), (true, LARGE)] {
            let mut ages: Vec<u64> =
                self.ready.iter().filter(|(k, _)| k.1 == large).map(|(_, l)| l.used).collect();
            if ages.len() > max {
                ages.sort_unstable();
                let limit = ages[ages.len() - max];
                self.ready.retain(|k, l| k.1 != large || l.used >= limit);
            }
        }
    }

    pub fn get(&mut self, name: Option<&str>, large: bool) -> Option<m36_visuals::Cover> {
        let name = name?;
        let key = (name.to_string(), large);
        if let Some(l) = self.ready.get_mut(&key) {
            l.used = self.tick;
            return Some(m36_visuals::Cover {
                texture: l.texture.id(),
                size: l.texture.resolution_vec2(),
                dominant: l.dominant,
            });
        }
        if !self.missing.contains(name) && self.pending.insert(key.clone()) {
            let _ = self.tx.send((key, self.dir.join(name)));
        }
        // En attendant la grande image, la vignette évite un trou.
        if large { self.get(Some(name), false) } else { None }
    }

    pub fn track(&mut self, t: &Track, large: bool) -> Option<m36_visuals::Cover> {
        self.get(t.cover.as_deref(), large)
    }

    pub fn is_loading(&self) -> bool {
        !self.pending.is_empty()
    }
}

fn decode(path: &std::path::Path, size: u32) -> Option<(ColorImage, Color32)> {
    let rgba = pictures::load(path, size)?;
    let color = pictures::dominant(rgba.pixels().map(|p| [p[0], p[1], p[2]]));
    let dims = [rgba.width() as usize, rgba.height() as usize];
    Some((ColorImage::from_rgba_unmultiplied(dims, &rgba), color))
}
