//! Image du jeu « Pistes » : un manche en perspective où les notes avancent.

use super::fx::{self, Fx};
use crate::fonts::bold;
use crate::theme::mix;
use egui::{Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};
use m36_analyse::TrackMap;
use m36_jeux::lanes::{Run, State};
use m36_jeux::{Grade, Level};

/// Vert, rouge, jaune, bleu, orange.
pub const COLORS: [Color32; 5] = [
    Color32::from_rgb(56, 206, 110),
    Color32::from_rgb(240, 68, 82),
    Color32::from_rgb(255, 209, 72),
    Color32::from_rgb(66, 146, 250),
    Color32::from_rgb(255, 146, 48),
];
/// Énergie d'étoile.
pub const POWER: Color32 = Color32::from_rgb(120, 214, 255);

/// Rapport entre la largeur du manche au fond et devant.
const FAR: f32 = 0.17;
/// Profondeurs du manche : sous le bas de l'écran, et le fond.
const ROAD: [f32; 2] = [-0.045, 1.0];

/// Durée visible du manche, en millisecondes : plus courte si le morceau est rapide ou chargé, puis
/// selon le défilement choisi.
pub fn look_ahead(level: Level, bpm: f32, notes: f32, speed: f32) -> f64 {
    let base = [2300.0, 2000.0, 1700.0, 1450.0][level as usize];
    let usual = [1.6, 2.4, 3.8, 5.5][level as usize];
    let quick = if bpm > 30.0 { (120.0 / bpm).powf(0.35).clamp(0.8, 1.2) } else { 1.0 };
    let dense = (usual / notes.max(0.2)).powf(0.2).clamp(0.82, 1.15);
    f64::from(base * quick * dense / speed.clamp(0.5, 3.0))
}

/// Le manche, projeté dans `rect`.
#[derive(Clone, Copy)]
pub struct Road {
    center: f32,
    /// Ligne de frappe et point de fuite.
    strike: f32,
    vanish: f32,
    half: f32,
    lanes: usize,
    bottom: f32,
}

impl Road {
    pub fn new(rect: Rect, lanes: usize) -> Self {
        let strike = rect.top() + rect.height() * 0.82;
        let top = rect.top() + rect.height() * 0.06;
        Self {
            center: rect.center().x,
            strike,
            vanish: (top - strike * FAR) / (1.0 - FAR),
            half: (rect.width() * 0.36).min(rect.height() * 0.1 * lanes as f32),
            lanes,
            bottom: rect.bottom(),
        }
    }

    /// Échelle à la profondeur `t` : 0 sur la ligne de frappe, 1 au fond.
    fn scale(t: f32) -> f32 {
        1.0 / (1.0 + (1.0 / FAR - 1.0) * t.max(-0.05))
    }

    /// Point du manche : `x` en pistes, `t` en profondeur.
    fn at(&self, x: f32, t: f32) -> Pos2 {
        let k = Self::scale(t);
        let side = (x / self.lanes as f32 * 2.0 - 1.0) * self.half;
        pos2(self.center + side * k, self.vanish + (self.strike - self.vanish) * k)
    }

    fn quad(&self, x: [f32; 2], t: [f32; 2]) -> Vec<Pos2> {
        vec![self.at(x[0], t[0]), self.at(x[1], t[0]), self.at(x[1], t[1]), self.at(x[0], t[1])]
    }

    pub fn target(&self, lane: usize) -> Pos2 {
        self.at(lane as f32 + 0.5, 0.0)
    }

    /// Bords gauche et droit à hauteur de la ligne de frappe.
    pub fn sides(&self) -> [Pos2; 2] {
        [self.at(0.0, 0.0), self.at(self.lanes as f32, 0.0)]
    }

    /// Piste sous un doigt ou la souris, dans la moitié basse.
    pub fn lane_at(&self, p: Pos2) -> Option<usize> {
        let x = ((p.x - self.center) / self.half + 1.0) / 2.0 * self.lanes as f32;
        let low = p.y > self.strike - (self.bottom - self.vanish) * 0.35;
        (low && x > -0.5 && x < self.lanes as f32 + 0.5).then(|| (x.max(0.0) as usize).min(self.lanes - 1))
    }
}

pub struct Scene<'a> {
    pub run: &'a Run,
    pub map: &'a TrackMap,
    /// Instant dessiné, en millisecondes.
    pub ms: f64,
    pub look: f64,
    pub text: Color32,
    /// Touche de chaque piste.
    pub keys: &'a [(egui::Key, String)],
    /// Secondes, pour les petits mouvements.
    pub time: f32,
}

pub fn draw(p: &Painter, road: &Road, s: &Scene<'_>, fx: &Fx) {
    let n = road.lanes;
    let run = s.run;
    let depth = |ms: f64| ((ms - s.ms) / s.look) as f32;
    let fade = |t: f32| (1.0 - ((t - 0.75) / 0.25).clamp(0.0, 1.0)).powi(2);
    let down = |lane: usize| run.held & (1 << lane) != 0;
    let wood = if run.power { Color32::from_rgb(6, 26, 44) } else { Color32::from_rgb(12, 12, 18) };
    // Une erreur assombrit le manche un instant.
    let board = mix(wood, Color32::BLACK, fx.shame * 0.7).gamma_multiply(0.88);
    p.add(Shape::convex_polygon(road.quad([0.0, n as f32], ROAD), board, Stroke::NONE));
    for (lane, color) in COLORS.iter().enumerate().take(n) {
        // La piste entière prend sa couleur, du bas de l'écran jusqu'au fond.
        let glow = fx.flash[lane].max(if down(lane) { 0.7 } else { 0.0 });
        if glow > 0.02 {
            p.add(Shape::convex_polygon(
                road.quad([lane as f32, lane as f32 + 1.0], ROAD),
                if run.power { POWER } else { *color }.gamma_multiply(0.22 * glow),
                Stroke::NONE,
            ));
        }
    }
    // Temps et mesures.
    let first = s.map.beats_ms.partition_point(|b| f64::from(*b) < s.ms);
    for (i, b) in s.map.beats_ms.iter().enumerate().skip(first) {
        let t = depth(f64::from(*b));
        if t > 1.0 {
            break;
        }
        let bar = i % 4 == usize::from(s.map.downbeat % 4);
        let a = fade(t) * if bar { 0.38 } else { 0.14 };
        let line = [road.at(0.0, t), road.at(n as f32, t)];
        p.line_segment(line, Stroke::new(if bar { 2.0 } else { 1.0 }, s.text.gamma_multiply(a)));
    }
    // Une corde au milieu de chaque piste.
    for x in 0..n {
        let line = [road.at(x as f32 + 0.5, ROAD[0]), road.at(x as f32 + 0.5, ROAD[1])];
        p.line_segment(line, Stroke::new(1.2, s.text.gamma_multiply(0.22)));
    }
    let rail = if run.power { POWER } else { Color32::from_gray(150) };
    for x in [0.0, n as f32] {
        p.line_segment(
            [road.at(x, ROAD[0]), road.at(x, ROAD[1])],
            Stroke::new(3.0, rail.gamma_multiply(0.75)),
        );
    }
    if run.power {
        flames(p, road, s.time);
    }
    let size = road.half / n as f32;
    for (lane, (_, name)) in s.keys.iter().enumerate().take(n) {
        let c = road.target(lane);
        let color = COLORS[lane];
        let press = if down(lane) { 0.86 } else { 1.0 };
        let half = vec2(size * 0.84, size * 0.36) * press;
        p.add(Shape::ellipse_filled(c, half, Color32::from_black_alpha(210)));
        let fill = if down(lane) { 0.75 } else { 0.12 + 0.6 * fx.flash[lane] };
        p.add(Shape::ellipse_filled(c, half * 0.72, color.gamma_multiply(fill)));
        p.add(Shape::ellipse_stroke(c, half, Stroke::new(3.0, color)));
        let font = FontId::proportional((size * 0.3).clamp(11.0, 20.0));
        p.text(c + vec2(0.0, half.y + font.size * 1.1), Align2::CENTER_CENTER, name, font, s.text);
    }
    // Du fond vers le joueur : les notes proches passent devant.
    let end = run.chart.notes.partition_point(|x| f64::from(x.ms) <= s.ms + s.look);
    for i in (0..end).rev() {
        let (note, state) = (run.chart.notes[i], run.states[i]);
        let gone = f64::from(note.ms + note.length) < s.ms - 260.0;
        if gone && f64::from(note.ms) + 4000.0 < s.ms {
            break;
        }
        let missed = state == State::Done(Grade::Miss);
        if gone || (matches!(state, State::Done(_)) && !missed) {
            continue;
        }
        let t = depth(f64::from(note.ms));
        let held = matches!(state, State::Held { .. });
        let starry = run.starry(&note);
        for lane in note.lanes() {
            let base = match () {
                () if missed => Color32::from_gray(84),
                () if run.power => POWER,
                () => COLORS[lane],
            };
            if note.length > 0 {
                let from = if held { 0.0 } else { t.max(ROAD[0]) };
                let to = depth(f64::from(note.ms + note.length)).min(1.0);
                let sway = if held && run.vibrato { 0.16 } else { 0.0 };
                tail(
                    p,
                    road,
                    lane,
                    [from, to],
                    base.gamma_multiply(if held { 1.0 } else { 0.6 }),
                    sway,
                    s.time,
                );
            }
            if !held && t >= ROAD[0] {
                let look = Gem { base, starry: starry && !missed, linked: note.linked && !missed };
                gem(p, road.at(lane as f32 + 0.5, t), size * Road::scale(t), &look, fade(t), s.time);
            }
        }
    }
    let at = pos2(road.center, road.strike - size.max(road.half * 0.18) * 1.7);
    fx.draw_word(p, (road.half * 0.11).clamp(20.0, 44.0), Some(at));
}

/// Partie tenue d'une note ; elle ondule pendant un vibrato.
fn tail(p: &Painter, road: &Road, lane: usize, [from, to]: [f32; 2], color: Color32, sway: f32, time: f32) {
    if to <= from {
        return;
    }
    let steps = if sway > 0.0 { 14 } else { 1 };
    let mut mesh = Mesh::default();
    for i in 0..=steps {
        let k = i as f32 / steps as f32;
        let x = lane as f32 + 0.5 + sway * (k * 16.0 - time * 26.0).sin() * (1.0 - k);
        let t = from + (to - from) * k;
        mesh.colored_vertex(road.at(x - 0.11, t), color);
        mesh.colored_vertex(road.at(x + 0.11, t), color);
        if i > 0 {
            let n = i * 2;
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n - 1, n, n + 1);
        }
    }
    p.add(Shape::mesh(mesh));
}

struct Gem {
    base: Color32,
    starry: bool,
    linked: bool,
}

/// Une note : socle sombre et cœur clair ; étoile si elle remplit la jauge ; toute lumineuse et sans
/// socle si elle se joue sans gratter.
fn gem(p: &Painter, c: Pos2, size: f32, g: &Gem, alpha: f32, time: f32) {
    let half = vec2(size * 0.78, size * 0.32);
    let up = c - vec2(0.0, size * 0.11);
    let color = |c: Color32| c.gamma_multiply(alpha);
    if g.starry {
        let turn = time * 2.2;
        p.extend(fx::star(c, size * 0.98, turn, 0.5, color(mix(g.base, Color32::BLACK, 0.55))));
        p.extend(fx::star(up, size * 0.92, turn, 0.5, color(g.base)));
    } else {
        p.add(Shape::ellipse_filled(c, half, color(mix(g.base, Color32::BLACK, 0.55))));
        p.add(Shape::ellipse_filled(up, half, color(g.base)));
        if !g.linked {
            p.add(Shape::ellipse_filled(up, half * 0.56, color(Color32::from_gray(26))));
        }
    }
    let core = if g.linked { 0.62 } else { 0.4 };
    p.add(Shape::ellipse_filled(up, half * core, color(Color32::WHITE)));
}

/// Flammes bleues le long du manche.
fn flames(p: &Painter, road: &Road, time: f32) {
    let mut mesh = Mesh::default();
    let hot = Color32::from_rgba_unmultiplied(150, 225, 255, 190);
    let cold = Color32::from_rgba_unmultiplied(20, 90, 255, 0);
    for i in 0..18 {
        let t = i as f32 / 18.0;
        let k = Road::scale(t);
        for (x, side) in [(0.0, -1.0), (road.lanes as f32, 1.0)] {
            let seed = i as f32 * 2.7 + side;
            let tall = (0.6 + 0.4 * (time * 13.0 + seed * 3.0).sin()) * road.half * 0.34 * k;
            let lean = (time * 7.0 + seed).sin() * 0.25 + side * 0.35;
            let foot = road.at(x, t);
            let wide = road.half * 0.09 * k;
            let n = mesh.vertices.len() as u32;
            mesh.colored_vertex(foot - vec2(wide, 0.0), hot);
            mesh.colored_vertex(foot + vec2(wide, 0.0), hot);
            mesh.colored_vertex(foot + vec2(lean * tall, -tall), cold);
            mesh.add_triangle(n, n + 1, n + 2);
        }
    }
    p.add(Shape::mesh(mesh));
}

/// Arc de cercle en morceaux de couleurs.
fn arc(p: &Painter, c: Pos2, r: f32, wide: f32, [from, to]: [f32; 2], color: Color32) {
    let n = (((to - from).abs() * r / 6.0) as usize).clamp(2, 40);
    let at = |i: usize| {
        let a = from + (to - from) * i as f32 / n as f32;
        c + vec2(a.cos(), a.sin()) * r
    };
    p.add(Shape::line((0..=n).map(at).collect(), Stroke::new(wide, color)));
}

/// À gauche : multiplicateur, série et énergie ; à droite : l'aiguille du public. Rend la place de
/// la jauge d'énergie, qu'un doigt peut toucher.
pub fn gauges(p: &Painter, rect: Rect, road: &Road, run: &Run, time: f32) -> Rect {
    let [left, right] = road.sides();
    let r = (rect.height() * 0.085).min((left.x - rect.left()) * 0.38).max(26.0);
    let c = pos2(left.x - r * 1.45, rect.bottom() - r * 2.1);
    let dark = Color32::from_black_alpha(190);
    p.circle_filled(c, r * 1.22, dark);
    // Dix pas de série par niveau de multiplicateur.
    let done = if run.sheet.combo >= 40 { 10 } else { run.sheet.combo % 10 };
    let color = if run.power { POWER } else { fx::GOLD };
    for i in 0..10 {
        let a = std::f32::consts::TAU * (i as f32 / 10.0 - 0.25);
        let on = i < done;
        let dot = c + vec2(a.cos(), a.sin()) * r;
        p.circle_filled(dot, r * 0.09, if on { color } else { Color32::from_gray(60) });
    }
    let k = run.multiplier();
    let shade = if k > 1 { color } else { Color32::from_gray(200) };
    p.text(c, Align2::CENTER_CENTER, format!("× {k}"), bold(r * 0.75), shade);
    // Énergie : à partir de la moitié, elle brille et peut partir.
    let bar = Rect::from_center_size(c + vec2(0.0, r * 1.62), vec2(r * 2.3, r * 0.3));
    p.rect_filled(bar, r * 0.15, dark);
    let ready = run.energy >= 0.499 || run.power;
    let glow = if ready { 0.8 + 0.2 * (time * 5.0).sin() } else { 0.55 };
    let full = Rect::from_min_size(bar.min, vec2(bar.width() * run.energy, bar.height()));
    p.rect_filled(full, r * 0.15, POWER.gamma_multiply(glow));
    let half = bar.center();
    p.line_segment(
        [half - vec2(0.0, bar.height() / 2.0), half + vec2(0.0, bar.height() / 2.0)],
        Stroke::new(1.5, Color32::from_white_alpha(110)),
    );
    let star = bar.left_center() - vec2(r * 0.02, 0.0);
    p.extend(fx::star(star, r * 0.3, 0.0, 1.0, if ready { POWER } else { Color32::from_gray(120) }));

    let c = pos2(right.x + r * 1.6, rect.bottom() - r * 1.35);
    p.circle_filled(c, r * 1.35, dark);
    let (from, to) = (std::f32::consts::PI * 1.12, std::f32::consts::PI * 1.88);
    let zones =
        [Color32::from_rgb(235, 64, 64), Color32::from_rgb(245, 200, 60), Color32::from_rgb(70, 205, 110)];
    let now = run.life.zone();
    for (i, z) in zones.into_iter().enumerate() {
        let part = |k: usize| from + (to - from) * k as f32 / 3.0;
        let color = if i == now { z } else { z.gamma_multiply(0.32) };
        arc(p, c, r, r * 0.26, [part(i) + 0.02, part(i + 1) - 0.02], color);
    }
    let shiver = if now == 0 { (time * 40.0).sin() * 0.02 } else { 0.0 };
    let a = from + (to - from) * run.life.value + shiver;
    p.line_segment([c, c + vec2(a.cos(), a.sin()) * r * 0.95], Stroke::new(r * 0.07, Color32::WHITE));
    p.circle_filled(c, r * 0.12, Color32::WHITE);
    let small = FontId::proportional((r * 0.27).max(11.0));
    p.text(c + vec2(0.0, r * 0.55), Align2::CENTER_CENTER, "Public", small, Color32::from_gray(200));
    bar.expand(r * 0.35)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lit_lane_reaches_both_ends_of_the_screen() {
        let view = Rect::from_min_size(pos2(0.0, 0.0), vec2(1360.0, 820.0));
        for n in 3..=5 {
            let road = Road::new(view, n);
            let whole = road.quad([0.0, n as f32], ROAD);
            let lane = road.quad([1.0, 2.0], ROAD);
            assert_eq!((lane[0].y, lane[2].y), (whole[0].y, whole[2].y));
            assert!(lane[0].y >= view.bottom() && lane[2].y < view.height() * 0.07);
        }
    }

    #[test]
    fn fast_and_busy_songs_scroll_faster() {
        let look = |bpm, notes, speed| look_ahead(Level::Hard, bpm, notes, speed);
        assert!((look(120.0, 3.8, 1.0) - 1700.0).abs() < 1.0);
        assert!(look(180.0, 3.8, 1.0) < 1520.0 && look(80.0, 3.8, 1.0) > 1850.0);
        assert!(look(120.0, 8.0, 1.0) < look(120.0, 3.8, 1.0));
        assert!((look(120.0, 3.8, 3.0) - 1700.0 / 3.0).abs() < 1.0);
        assert!(look(0.0, 0.0, 1.0) > 1700.0, "morceau sans tempo");
    }
}
