//! Moteur visuel : scènes en couches, fondus, choix automatique, cadence.

#[cfg(test)]
pub(crate) mod bench;
pub(crate) mod compose;
pub mod pace;
pub mod rules;
pub mod scene;
pub mod timing;

use crate::gpu::{self, Key};
use crate::{Family, Frame, Look, Palette, Path, Visualizer};
use compose::{Compose, Draw, Stage};
use egui::{Color32, Rect, Ui, vec2};
use m36_analyse::SoundFrame;
use scene::{Blend, Heard, Layer, Scene};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

pub(crate) use compose::Target;
pub use compose::{init, release};

/// Durée du fondu entre deux visualiseurs simples, en secondes.
const QUICK: f32 = 0.45;

/// Une animation quittée depuis ce délai rend ce qu'elle garde en mémoire.
const UNSEEN: Duration = Duration::from_secs(12);
/// Paysages dessinés à plat, mais aussi fournis qu'un monde en relief.
const LANDSCAPES: [&str; 3] = ["contemplation", "train", "plage"];

/// Apparence d'une couche : variante et couleurs, palette, vitesse.
pub type Looks<'a> = dyn Fn(&Layer) -> (Look, Palette, f32) + 'a;

/// Numéro de la prochaine couche affichée.
static NEXT: AtomicU64 = AtomicU64::new(1);

struct State {
    heard: Heard,
    time: f64,
    path: Path,
}

struct Playing {
    scene: Arc<Scene>,
    states: Vec<State>,
}

/// Dessin fait par egui, posé après la carte graphique.
struct Over {
    visual: usize,
    sound: Box<SoundFrame>,
    time: f64,
    look: Look,
    palette: Palette,
    opacity: f32,
    pan: f32,
    zoom: f32,
    backdrop: bool,
}

#[derive(Default)]
pub struct Engine {
    pub visuals: Vec<Box<dyn Visualizer>>,
    now: Option<Playing>,
    old: Option<Playing>,
    /// Avancement du fondu de `old` vers `now`.
    fade: f32,
    /// Vrai si quelque chose bouge à l'écran.
    pub animated: bool,
    /// Vrai pendant un fondu, qui doit finir même si la musique est arrêtée.
    pub fading: bool,
    /// Animations vues récemment, et quand : les autres ont rendu leur mémoire.
    seen: Vec<(usize, Instant)>,
}

impl Engine {
    pub fn new(visuals: Vec<Box<dyn Visualizer>>) -> Self {
        Self { visuals, now: None, old: None, fade: 1.0, animated: false, fading: false, seen: Vec::new() }
    }

    /// Plus rien à l'écran : les scènes repartiront de zéro, sans fondu depuis une image oubliée.
    pub fn rest(&mut self) {
        (self.now, self.old, self.fade) = (None, None, 1.0);
        for (i, _) in self.seen.drain(..) {
            self.visuals[i].rest();
        }
    }

    /// Vrai si l'image montre un monde, un objet en relief ou un grand paysage : il lui faut plus de calcul.
    pub fn deep(&self) -> bool {
        let is = |id: &str| {
            self.visuals.iter().any(|v| v.info().id == id && v.info().family == Family::Deep)
                || LANDSCAPES.contains(&id)
        };
        self.now.as_ref().is_some_and(|p| p.scene.active().any(|(_, l)| is(&l.animation)))
    }

    pub fn find(&self, id: &str) -> Option<usize> {
        self.visuals.iter().position(|v| v.info().id == id)
    }

    /// Dessine `scene` dans `rect`. Un autre nom lance un fondu ; une modification sous le même
    /// nom s'applique aussitôt.
    pub fn paint(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        scene: &Arc<Scene>,
        base: &Frame<'_>,
        looks: &Looks<'_>,
    ) {
        match &mut self.now {
            Some(p) if p.scene.name == scene.name => p.scene = scene.clone(),
            _ => {
                let new = Playing { scene: scene.clone(), states: Vec::new() };
                // Un second changement pendant un fondu repart de ce qui domine à l'écran.
                let last = self.now.replace(new);
                if self.fade > 0.5 || self.old.is_none() {
                    self.old = last;
                }
                self.fade = 0.0;
            }
        }
        if self.old.is_none() {
            self.fade = 1.0;
        }
        let Self { visuals, now, old, fade, animated, fading, seen } = self;
        *animated = old.is_some();
        *fading = old.is_some();
        let Some(now) = now else { return };
        let (stage, overs, moving) = prepare(visuals, now, base, looks, base.dt);
        *animated |= moving;
        let ready = stage.layers.iter().all(|l| gpu::is_ready(l.shader.key));
        let at = Instant::now();
        for (_, l) in now.scene.active() {
            if let Some(i) = visuals.iter().position(|v| v.info().id == l.animation) {
                seen.retain(|s| s.0 != i);
                seen.push((i, at));
            }
        }
        seen.retain(|(i, t)| {
            let keep = at - *t < UNSEEN;
            if !keep {
                visuals[*i].rest();
            }
            keep
        });
        // Le fondu attend que la nouvelle scène soit construite : l'ancienne reste en place.
        let length = if now.scene.layers.len() > 1 { now.scene.crossfade.max(0.05) } else { QUICK };
        if ready {
            *fade += base.dt / length;
        }
        if *fade >= 1.0 {
            *old = None;
        }
        let t = fade.clamp(0.0, 1.0);
        let before = old.as_mut().map(|p| {
            // Un visualiseur présent des deux côtés n'avance qu'une fois.
            let shared =
                p.scene.layers.iter().any(|a| now.scene.layers.iter().any(|b| a.animation == b.animation));
            prepare(visuals, p, base, looks, if shared { 0.0 } else { base.dt })
        });
        let glow = if base.tier.effects {
            let was = old.as_ref().map_or(now.scene.glow, |p| p.scene.glow);
            was + (now.scene.glow - was) * t
        } else {
            0.0
        };
        let (old_stage, old_overs) = before.map_or((None, Vec::new()), |(s, o, _)| (Some(s), o));
        let old_stage = old_stage.filter(|s| !s.layers.is_empty());
        let has_shader = !stage.layers.is_empty();
        if !ready && old_stage.is_none() && old_overs.is_empty() {
            waiting(ui, rect);
        }
        if has_shader || old_stage.is_some() {
            let ppp = ui.ctx().pixels_per_point();
            let warm: Vec<Key> = stage.layers.iter().map(|l| l.shader.key).collect();
            Compose {
                ctx: ui.ctx().clone(),
                size: [(rect.width() * ppp).max(1.0), (rect.height() * ppp).max(1.0)],
                scale: base.tier.scale([rect.width() * ppp, rect.height() * ppp]),
                now: (has_shader && ready).then_some(stage),
                old: old_stage,
                fade: t,
                glow,
                warm,
            }
            .add(ui, rect);
        }
        // Les anciens dessins s'effacent seulement si rien ne vient les recouvrir.
        let leaving = if has_shader { 1.0 - t } else { 1.0 };
        for (overs, k) in [(old_overs, leaving), (overs, if ready { t } else { 0.0 })] {
            for o in overs {
                draw_over(ui, rect, visuals, base, &o, k);
            }
        }
    }
}

fn prepare(
    visuals: &mut [Box<dyn Visualizer>],
    p: &mut Playing,
    base: &Frame<'_>,
    looks: &Looks<'_>,
    dt: f32,
) -> (Stage, Vec<Over>, bool) {
    let start = || State {
        heard: Heard::default(),
        time: base.time,
        path: Path { id: NEXT.fetch_add(1, Ordering::Relaxed), travel: 0.0 },
    };
    p.states.resize_with(p.scene.layers.len(), start);
    let mut stage = Stage { layers: Vec::new(), base: Color32::BLACK };
    let mut overs = Vec::new();
    let mut moving = false;
    for (i, l) in p.scene.active() {
        let Some(k) = visuals.iter().position(|v| v.info().id == l.animation) else { continue };
        let (look, palette, speed) = looks(l);
        let state = &mut p.states[i];
        // Un drop emporte tout : le mouvement s'accélère un instant.
        let speed = speed * (1.0 + 1.3 * base.sound.surge);
        state.time += f64::from(dt * speed);
        let sound = state.heard.listen(base.sound, l, dt);
        let pace =
            (sound.bpm / 120.0).clamp(0.5, 1.6) * (0.45 + 0.45 * base.moment.level + 0.55 * sound.energy);
        state.path.travel += f64::from(dt * speed * pace * 6.5);
        let backdrop = stage.layers.is_empty() && overs.is_empty();
        let frame =
            Frame { sound: &sound, time: state.time, path: state.path, dt, look, palette, backdrop, ..*base };
        let v = &mut visuals[k];
        let info = v.info();
        moving |= info.animated;
        let shader = v.shader(&frame);
        if backdrop {
            stage.base = palette.background;
        }
        let drawn = info.drawn || shader.is_none();
        let alone = shader.is_none();
        if let Some(shader) = shader {
            stage.layers.push(Draw {
                name: info.name.into(),
                shader,
                blend: if stage.layers.is_empty() && l.blend != Blend::Replace {
                    Blend::Alpha
                } else {
                    l.blend
                },
                opacity: l.opacity,
                pan: l.pan,
                zoom: l.zoom,
                mirror: l.mirror,
                invert: l.invert,
            });
        }
        if drawn {
            overs.push(Over {
                visual: k,
                sound: Box::new(sound),
                time: state.time,
                look,
                palette,
                opacity: l.opacity,
                pan: l.pan,
                zoom: l.zoom,
                backdrop: backdrop && alone,
            });
        }
    }
    (stage, overs, moving)
}

fn draw_over(
    ui: &mut Ui,
    rect: Rect,
    visuals: &mut [Box<dyn Visualizer>],
    base: &Frame<'_>,
    o: &Over,
    fade: f32,
) {
    let opacity = o.opacity * fade;
    if opacity <= 0.003 {
        return;
    }
    let frame = Frame {
        sound: &o.sound,
        time: o.time,
        look: o.look,
        palette: o.palette,
        backdrop: o.backdrop,
        ..*base
    };
    let zone = Rect::from_center_size(
        rect.center() + vec2(o.pan * rect.width() * 0.5, 0.0),
        if o.backdrop { rect.size() } else { rect.size() * o.zoom },
    );
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(zone));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    child.set_opacity(opacity);
    visuals[o.visual].paint(&mut child, zone, &frame);
}

/// Texte visible le temps de construire la première scène.
fn waiting(ui: &Ui, rect: Rect) {
    ui.painter().rect_filled(rect, 0.0, Color32::from_rgb(10, 11, 14));
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "Préparation…",
        egui::FontId::proportional(15.0),
        Color32::from_gray(150),
    );
}
