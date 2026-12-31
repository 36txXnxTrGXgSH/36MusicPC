//! Moteur visuel : scènes en couches, fondus, choix automatique, cadence.

#[cfg(test)]
pub(crate) mod bench;
pub(crate) mod compose;
pub mod pace;
pub(crate) mod react;
pub mod rules;
pub mod scene;
pub mod timing;

use crate::gpu::{self, Key};
use crate::text::{Use, Words};
use crate::{Family, Frame, Look, Palette, Path, Visualizer};
use compose::{Caption, Compose, Draw, Stage};
use egui::{Color32, Rect, Ui, vec2};
use m36_analyse::SoundFrame;
use react::Motion;
use scene::{Blend, Heard, Layer, Scene};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

pub(crate) use compose::Target;
pub use compose::{init, release};

/// Durée du fondu entre deux visualiseurs simples, en secondes.
const QUICK: f32 = 0.45;
/// Et entre deux variantes de la même animation : l'une devient l'autre.
const SLOW: f32 = 1.8;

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
    /// Shader de chaque couche à l'image d'avant : ses réactions en dépendent.
    last: Vec<Option<Key>>,
}

impl State {
    /// Le même instant du voyage, pour une autre couche.
    fn another(&self) -> Self {
        let path = Path { id: NEXT.fetch_add(1, Ordering::Relaxed), ..self.path };
        Self { heard: self.heard.clone(), time: self.time, path }
    }
}

impl Playing {
    /// Vrai si l'autre scène est la même animation seule, dans une autre variante.
    fn same(&self, other: &Scene) -> bool {
        match (&self.scene.layers[..], &other.layers[..]) {
            ([a], [b]) => a.animation == b.animation,
            _ => false,
        }
    }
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
    /// Mots posés sur les animations.
    words: Words,
}

impl Engine {
    pub fn new(visuals: Vec<Box<dyn Visualizer>>) -> Self {
        Self { visuals, fade: 1.0, ..Default::default() }
    }

    /// Plus rien à l'écran : les scènes repartiront de zéro, sans fondu depuis une image oubliée.
    pub fn rest(&mut self) {
        (self.now, self.old, self.fade) = (None, None, 1.0);
        self.words = Words::default();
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
                let mut new = Playing { scene: scene.clone(), states: Vec::new(), last: Vec::new() };
                // Une autre variante reprend le voyage où il en est : seul l'aspect change.
                if let Some(p) = self.now.as_ref().filter(|p| p.same(scene)) {
                    new.states = p.states.iter().map(State::another).collect();
                }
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
        let Self { visuals, now, old, fade, animated, fading, seen, words } = self;
        *animated = old.is_some();
        *fading = old.is_some();
        let Some(now) = now else { return };
        let (mut stage, overs, moving) = prepare(visuals, now, base, looks, base.dt);
        *animated |= moving;
        // L'animation « Texte » porte déjà ses mots.
        let own = now.scene.active().any(|(_, l)| l.animation == "texte");
        let (caption, spare) = if base.options.text.text.on && !own {
            *animated = true;
            letter(words, &mut stage, base, rect, ui.ctx())
        } else if let Some(l) = words.unframe(base.real)
            && let Some(d) = photo(&mut stage)
        {
            // La photo réduite reprend sa taille.
            *animated = true;
            d.shader.words = Some(Box::new(l));
            (None, None)
        } else {
            *words = Words::default();
            (None, None)
        };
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
        let same = old.as_ref().is_some_and(|p| p.same(&now.scene));
        let length = match now.scene.layers.len() {
            0 | 1 if same => SLOW,
            0 | 1 => QUICK,
            _ => now.scene.crossfade.max(0.05),
        };
        if ready {
            *fade += base.real / length;
        }
        if *fade >= 1.0 {
            *old = None;
        }
        let t = fade.clamp(0.0, 1.0);
        let before = old.as_mut().map(|p| {
            if same {
                // Les deux aspects avancent ensemble : l'horizon ne se dédouble pas.
                for (a, b) in p.states.iter_mut().zip(&now.states) {
                    (a.time, a.path.travel) = (b.time, b.path.travel);
                }
            }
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
        let mut before = before;
        // Une photo réduite le reste tant qu'elle s'efface.
        if let Some(d) = before.as_mut().and_then(|(s, ..)| photo(s))
            && let Some(l) = words.last_behind()
        {
            d.shader.words = Some(Box::new(l));
        }
        let (old_stage, old_overs) = before.map_or((None, Vec::new()), |(s, o, _)| (Some(s), o));
        let old_stage = old_stage.filter(|s| !s.layers.is_empty());
        let grade = old_stage.as_ref().map_or(stage.motion, |o| o.motion.mix(stage.motion, t));
        let has_shader = !stage.layers.is_empty();
        if !ready && old_stage.is_none() && old_overs.is_empty() {
            waiting(ui, rect);
        }
        if has_shader || old_stage.is_some() {
            let ppp = ui.ctx().pixels_per_point();
            let warm: Vec<Key> = stage.layers.iter().map(|l| l.shader.key).chain(spare).collect();
            Compose {
                ctx: ui.ctx().clone(),
                size: [(rect.width() * ppp).max(1.0), (rect.height() * ppp).max(1.0)],
                scale: base.tier.scale([rect.width() * ppp, rect.height() * ppp]),
                now: (has_shader && ready).then_some(stage),
                old: old_stage,
                fade: t,
                glow: glow * grade.glow,
                grade: [grade.light, grade.color, grade.zoom],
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
        if let Some(c) = caption {
            c.add(ui, rect);
        }
    }
}

/// La photo du diaporama qui occupe le fond de la scène, hors des jeux.
fn photo(stage: &mut Stage) -> Option<&mut Draw> {
    let own = |l: &&mut Draw| {
        l.shader.turn.is_some() && crate::slideshow::play(usize::from(l.shader.key.part)).is_none()
    };
    stage.layers.first_mut().filter(own)
}

/// Avance les mots d'une image. Dans le diaporama, le mot est confié à la photo ; ailleurs, il se pose
/// sur l'écran. Rend aussi le shader à préparer pour la photo.
fn letter(
    words: &mut Words,
    stage: &mut Stage,
    base: &Frame<'_>,
    rect: Rect,
    ctx: &egui::Context,
) -> (Option<Caption>, Option<Key>) {
    let s = &base.options.text;
    let p = &base.palette;
    // Les couleurs de l'animation dessous : celles de l'image, si elle les suit.
    let mut uniforms = gpu::shader(gpu::Kind::Text, base, [p.accent, p.secondary, p.background]).uniforms;
    if let Some(l) = stage.layers.first() {
        (uniforms.accent, uniforms.second) = (l.shader.uniforms.accent, l.shader.uniforms.second);
    }
    let ppp = ctx.pixels_per_point();
    let ratio = (rect.width() / rect.height().max(1.0)).max(0.1);
    let turn = stage.layers.iter().find_map(|l| l.shader.turn);
    if s.text.back
        && let Some(d) = photo(stage)
    {
        let l = words.step(s, base, turn, Use::Back);
        if let Some(photos) = &d.shader.photos {
            let l = words.behind_photo(l, s, &photos.now, ratio, base.real);
            d.shader.words = l.map(Box::new);
        }
        return (None, words.warm(Use::Back));
    }
    if let Some(l) = words.unframe(base.real)
        && let Some(d) = photo(stage)
    {
        // La photo reprend sa taille avant de recevoir le mot.
        d.shader.words = Some(Box::new(l));
        return (None, None);
    }
    let photo = stage.layers.iter_mut().find(|l| l.shader.turn.is_some());
    let carried = photo.filter(|l| crate::slideshow::carries(l.shader.key.part));
    let usage = if carried.is_some() { Use::Photo } else { Use::Over };
    let shown = words.step(s, base, turn, usage);
    let warm = words.warm(usage);
    let caption = |words| {
        Some(Caption {
            ctx: ctx.clone(),
            size: [(rect.width() * ppp).max(1.0), (rect.height() * ppp).max(1.0)],
            words,
            uniforms,
            warm: warm.into_iter().collect(),
        })
    };
    let Some(mut l) = shown else {
        return if usage == Use::Photo { (None, warm) } else { (caption(None), None) };
    };
    match carried {
        Some(d) => {
            if let Some(photos) = &d.shader.photos {
                words.in_photo(&mut l, s, &photos.now, ratio);
            }
            d.shader.words = Some(Box::new(l));
            (None, warm)
        }
        None => {
            words.on_screen(&mut l, s);
            (caption(Some(l)), None)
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
    let motion = if base.options.react { Motion::of(base.sound) } else { Motion::default() };
    let start = || State {
        heard: Heard::default(),
        time: base.time,
        path: Path { id: NEXT.fetch_add(1, Ordering::Relaxed), travel: 0.0 },
    };
    p.states.resize_with(p.scene.layers.len(), start);
    let mut stage = Stage { layers: Vec::new(), base: Color32::BLACK, motion };
    let mut overs = Vec::new();
    let mut moving = false;
    for (i, l) in p.scene.active() {
        let Some(k) = visuals.iter().position(|v| v.info().id == l.animation) else { continue };
        let (look, palette, speed) = looks(l);
        let state = &mut p.states[i];
        // Un drop emporte tout : le mouvement s'accélère un instant.
        let own = motion.on(p.last.get(i).copied().flatten());
        let speed = speed * (1.0 + 1.3 * base.sound.surge) * own.speed;
        let look = Look { intensity: look.intensity * own.force, ..look };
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
        p.last.resize(p.scene.layers.len(), None);
        p.last[i] = shader.as_ref().map(|s| s.key);
        if backdrop {
            (stage.motion, stage.base) = (motion.on(p.last[i]), palette.background);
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
