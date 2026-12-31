//! La main sur le vinyle : la souris ou le doigt tient le disque, le son suit.

use crate::app::App;
use crate::help;
use crate::theme::mix;
use egui::{Align2, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, Stroke, Ui, pos2, vec2};
use m36_core::audio::engine::Command as Engine;
use m36_core::audio::scratch::{Style, TURN};
use m36_visuals::{Hand, vinyl};
use std::f32::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

/// Hauteur de vue sous laquelle le choix du fader ne tient plus.
const TALL: f32 = 420.0;
/// Le disque est rendu quand le vinyle a quitté l'écran depuis ce nombre de secondes.
const LEAVE: f32 = 1.0;

#[derive(Default)]
pub struct Turntable {
    /// La bande du scratch est demandée au moteur.
    on: bool,
    shown: Option<Instant>,
    pub hand: Hand,
    /// Radians parcourus depuis la prise en main.
    pushed: f32,
    last: Option<Pos2>,
    way: f32,
    /// Disque à l'écran : centre et rayon.
    disc: Option<(Pos2, f32)>,
    released: Option<Instant>,
    /// Le dernier appui a choisi un style : il ne compte pas comme un clic sur l'image.
    pub picked: bool,
    /// Le disque a déjà été tenu : l'aide n'est plus utile.
    known: bool,
}

impl Turntable {
    /// Le disque est tenu, ou vient d'être lâché : les autres gestes attendent.
    pub fn holding(&self) -> bool {
        self.hand.held || self.released.is_some_and(|t| t.elapsed().as_millis() < 300)
    }

    /// L'image doit suivre la main sans attendre.
    pub fn busy(&self) -> bool {
        self.hand.held || self.hand.heat > 0.05
    }

    pub fn on(&self) -> bool {
        self.on
    }

    /// Secondes de musique que le disque a remontées.
    pub fn lag(&self) -> f32 {
        -self.pushed / TAU * TURN
    }

    pub fn over(&self, p: Option<Pos2>) -> bool {
        matches!((self.disc, p), (Some((c, r)), Some(p)) if self.hand.ready && p.distance(c) < r)
    }
}

/// Angle parcouru par le disque quand le doigt va de `a` à `b`, en radians depuis le centre `c`.
fn turned(c: Pos2, radius: f32, a: Pos2, b: Pos2) -> f32 {
    let (from, to) = (a - c, b - c);
    let mid = (from + to) * 0.5;
    // Tout près de l'axe, un doigt ne fait pas tourner le disque plus vite qu'à mi-chemin.
    (from.x * to.y - from.y * to.x) / mid.length_sq().max((radius * 0.35).powi(2))
}

impl App {
    /// Suit la main sur le disque. À appeler avant de dessiner le vinyle.
    pub fn scratch(&mut self, ui: &Ui, rect: Rect) -> Hand {
        let Some(deck) = self.player.engine().decks.first().cloned() else { return Hand::default() };
        let s = &deck.scratch;
        let t = &mut self.turntable;
        if !t.on {
            t.on = true;
            self.player.engine().send(Engine::Scratch(true));
        }
        t.shown = Some(Instant::now());
        t.picked = false;
        let dt = self.dt;
        let ready = s.ready.load(Ordering::Acquire);
        let (_, center, radius) = vinyl::disc(rect);
        t.disc = Some((center, radius));
        let (pos, pressed, down, cut) = ui.input(|i| {
            let p = &i.pointer;
            let fingers = i.multi_touch().is_some_and(|m| m.num_touches > 1);
            (
                p.interact_pos(),
                p.primary_pressed(),
                p.primary_down(),
                p.secondary_down() || i.modifiers.shift || fingers,
            )
        });
        let free = |p: Pos2| ui.ctx().layer_id_at(p) == Some(ui.layer_id()) && ui.clip_rect().contains(p);
        let inside = pos.is_some_and(|p| p.distance(center) < radius && free(p));
        let h = &mut t.hand;
        h.ready = ready;
        if ready && pressed && inside && !h.held {
            h.held = true;
            (t.pushed, t.last, t.known) = (0.0, pos, true);
            s.hold();
        }
        if h.held && !(down && ready) {
            h.held = false;
            t.released = Some(Instant::now());
            s.release();
        }
        let v = s.speed.get();
        if h.held {
            if let (Some(a), Some(b)) = (t.last, pos) {
                let d = turned(center, radius, a, b);
                t.pushed += d;
                h.turn += d / TAU;
                s.turn(t.pushed / TAU * TURN);
            }
            t.last = pos;
        } else {
            h.turn += v * dt / TURN;
        }
        s.cut.store(h.held && cut, Ordering::Relaxed);
        s.set_style(self.config.ui.scratch_style);
        // Quatre coupures par temps, au rythme du morceau.
        let bpm = self.vue.sound.frame.bpm;
        s.pulse.set(if bpm > 40.0 { bpm / 60.0 * 4.0 } else { 8.0 });
        h.turn = h.turn.rem_euclid(1.0);
        h.slip = (h.slip + (v - 1.0) * dt / TURN).rem_euclid(1.0);
        h.speed = v;
        h.fader = s.fader.get();
        h.at = pos.filter(|_| h.held).map(|p| (p - center) / radius);
        // La salle s'allume dès que la main se pose et s'enflamme avec le geste.
        let goal = if h.held { 0.40 + 0.60 * (v.abs() / 1.4).min(1.0) } else { 0.0 };
        let quick = if goal > h.heat { 7.0 } else { 1.1 };
        h.heat += (goal - h.heat) * (dt * quick).min(1.0);
        if h.heat < 0.004 && !h.held {
            h.heat = 0.0;
        }
        h.flip += dt;
        if h.held && v.abs() > 0.25 && v * t.way <= 0.0 {
            // Se poser sur un disque lancé n'est pas encore un changement de sens.
            if t.way != 0.0 {
                h.flip = 0.0;
            }
            t.way = v.signum();
        }
        if !h.held {
            t.way = 0.0;
        }
        if h.held {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        } else if inside && ready {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
        *h
    }

    /// Rend la bande quand le vinyle n'est plus à l'écran.
    pub fn leave_turntable(&mut self) {
        let t = &mut self.turntable;
        let gone = t.shown.is_none_or(|at| at.elapsed().as_secs_f32() > LEAVE);
        if t.on && (gone || !self.config.ui.scratch) {
            *t = Turntable { known: t.known, ..Default::default() };
            self.player.engine().send(Engine::Scratch(false));
        }
    }

    /// Choix du jeu de fader, en haut de l'image, et ce qu'il fait en ce moment.
    pub fn fader_bar(&mut self, ui: &Ui, rect: Rect, h: Hand) {
        if !h.ready {
            return;
        }
        let near = ui.input(|i| {
            i.pointer.latest_pos().is_some_and(|p| rect.contains(p))
                && i.pointer.time_since_last_movement() < 2.5
        });
        let show = rect.height() > TALL && rect.width() > 460.0 && (near || h.heat > 0.08);
        let k = ui.ctx().animate_bool_with_time(ui.scope_id().with("fader"), show, 0.18);
        if k <= 0.01 {
            return;
        }
        let t = self.theme.clone();
        let p = ui.painter().with_clip_rect(rect);
        let p = &p;
        let fade = |c: Color32| c.gamma_multiply(k);
        let (tall, cell) = (30.0, 78.0);
        let slot = 86.0;
        let size = vec2(cell * Style::ALL.len() as f32 + slot + 14.0, tall);
        let bar = Rect::from_center_size(pos2(rect.center().x, rect.top() + 10.0 + tall / 2.0), size);
        p.rect_filled(bar, 15.0, fade(Color32::from_black_alpha(176)));
        p.rect_stroke(
            bar,
            15.0,
            Stroke::new(1.0, fade(Color32::from_white_alpha(30))),
            egui::StrokeKind::Inside,
        );
        let (at, click) = ui.input(|i| (i.pointer.interact_pos(), i.pointer.primary_clicked()));
        let free =
            |r: Rect| at.is_some_and(|x| r.contains(x) && ui.ctx().layer_id_at(x) == Some(ui.layer_id()));
        // Sous la barre : ce que fait le bouton survolé, sinon le geste à faire la première fois.
        let mut note = (!self.turntable.known).then_some(help::HOLD);
        for (i, style) in Style::ALL.into_iter().enumerate() {
            let r = Rect::from_min_size(bar.min + vec2(cell * i as f32, 0.0), vec2(cell, tall));
            let on = self.config.ui.scratch_style == style;
            let hover = free(r) && !h.held;
            if on || hover {
                let c = if on { t.accent } else { Color32::from_white_alpha(28) };
                p.rect_filled(r.shrink(3.0), CornerRadius::same(12), fade(c));
            }
            let dark = on && m36_visuals::gpu::is_light(t.accent);
            let ink = if dark { Color32::from_gray(20) } else { Color32::from_gray(238) };
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                style.label(),
                FontId::new(12.5, t.family()),
                fade(ink),
            );
            if hover {
                note = Some(help::fader(style));
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                if click {
                    self.config.ui.scratch_style = style;
                    self.turntable.picked = true;
                }
            }
        }
        // Le curseur du fader : à droite le son passe, à gauche il est coupé.
        let rail = Rect::from_center_size(
            pos2(bar.right() - 14.0 - slot / 2.0 + 4.0, bar.center().y),
            vec2(slot - 24.0, 3.0),
        );
        if !h.held && free(rail.expand2(vec2(10.0, 14.0))) {
            note = Some(help::FADER);
        }
        p.rect_filled(rail, 1.5, fade(Color32::from_white_alpha(60)));
        let x = rail.left() + rail.width() * h.fader.clamp(0.0, 1.0);
        let color = mix(Color32::from_gray(120), t.accent, h.fader.clamp(0.0, 1.0));
        p.rect_filled(Rect::from_center_size(pos2(x, bar.center().y), vec2(9.0, 18.0)), 3.0, fade(color));
        if let Some(text) = note {
            let font = FontId::new(12.5, t.family());
            let line = ui.painter().layout_no_wrap(text.into(), font, fade(Color32::from_gray(235)));
            let at = pos2(rect.center().x - line.size().x / 2.0, bar.bottom() + 9.0);
            let back = Rect::from_min_size(at, line.size()).expand2(vec2(10.0, 4.0));
            if back.width() < rect.width() {
                p.rect_filled(back, 9.0, fade(Color32::from_black_alpha(150)));
                p.galley(at, line, Color32::WHITE);
            }
        }
    }

    /// Vrai si la scène montre le vinyle seul, que la main peut alors tenir.
    pub fn plays_vinyl(&self, scene: &Arc<m36_visuals::engine::scene::Scene>) -> bool {
        let mut layers = scene.active();
        let first = layers.next().is_some_and(|(_, l)| l.animation == "vinyle");
        first && layers.next().is_none() && self.config.ui.scratch
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Vec2;

    #[test]
    fn a_full_circle_is_one_turn() {
        let c = pos2(100.0, 80.0);
        let on = |i: usize, r: f32| c + Vec2::angled(i as f32 / 90.0 * TAU) * r;
        for r in [30.0, 60.0, 99.0] {
            let sum: f32 = (0..90).map(|i| turned(c, 80.0, on(i, r), on(i + 1, r))).sum();
            assert!((sum / TAU - 1.0).abs() < 0.01, "{sum}");
        }
        // Dans l'autre sens, le disque recule ; vers le centre, il ne bouge pas.
        assert!(turned(c, 80.0, on(3, 60.0), on(2, 60.0)) < 0.0);
        assert!(turned(c, 80.0, on(3, 60.0), on(3, 30.0)).abs() < 1e-4);
        // Près de l'axe, le disque ne s'emballe pas.
        let near: f32 = (0..90).map(|i| turned(c, 80.0, on(i, 4.0), on(i + 1, 4.0))).sum();
        assert!(near < TAU * 0.05, "{near}");
    }
}
