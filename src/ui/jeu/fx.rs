//! Effets des jeux : éclats, étoiles, secousse, mots. En nombre limité, donc toujours légers.

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2, vec2};
use m36_jeux::{Dice, Grade};
use std::f32::consts::TAU;

const MOST: usize = 170;
pub const GOLD: Color32 = Color32::from_rgb(255, 214, 96);

struct Spark {
    at: Pos2,
    speed: Vec2,
    life: f32,
    color: Color32,
    /// Taille d'une étoile ; zéro : un point.
    star: f32,
}

/// Un mot qui monte et s'efface.
pub struct Word {
    pub text: &'static str,
    pub color: Color32,
    /// De 0 à 1.
    pub age: f32,
    pub at: Pos2,
    /// Un anneau s'ouvre autour.
    pub ring: bool,
}

pub struct Fx {
    sparks: Vec<Spark>,
    dice: Dice,
    shake: f32,
    /// Lueur de chaque piste.
    pub flash: [f32; 5],
    pub word: Option<Word>,
    /// Dernière réussite et dernière erreur : elles retombent de 1 à 0.
    pub joy: f32,
    pub shame: f32,
    /// Secondes de fontaine restantes, et vrai pendant un moment fort.
    fountain: f32,
    hot: bool,
    /// Étoiles à semer, avec leur fraction.
    seeds: f32,
}

impl Default for Fx {
    fn default() -> Self {
        Self {
            sparks: Vec::new(),
            dice: Dice(1),
            shake: 0.0,
            flash: [0.0; 5],
            word: None,
            joy: 0.0,
            shame: 0.0,
            fountain: 0.0,
            hot: false,
            seeds: 0.0,
        }
    }
}

pub fn grade_color(g: Grade) -> Color32 {
    match g {
        Grade::Perfect => Color32::from_rgb(255, 224, 130),
        Grade::Good => Color32::from_rgb(130, 220, 255),
        Grade::Fair => Color32::from_rgb(196, 176, 255),
        Grade::Miss => Color32::from_rgb(255, 120, 120),
    }
}

/// Étoile à cinq branches, écrasée de `flat` en hauteur.
pub fn star(at: Pos2, size: f32, turn: f32, flat: f32, color: Color32) -> [Shape; 2] {
    let tip = |i: usize, r: f32| {
        let a = turn - TAU / 4.0 + i as f32 * TAU / 10.0;
        at + vec2(a.cos(), a.sin() * flat) * r
    };
    // Cinq pointes puis un cœur : egui remplit mal les formes creuses.
    let mut mesh = egui::Mesh::default();
    for i in 0..5 {
        let n = mesh.vertices.len() as u32;
        for p in [tip(i * 2, size), tip(i * 2 + 1, size * 0.45), tip(i * 2 + 9, size * 0.45)] {
            mesh.colored_vertex(p, color);
        }
        mesh.add_triangle(n, n + 1, n + 2);
    }
    let heart = (0..5).map(|i| tip(i * 2 + 1, size * 0.46)).collect();
    [Shape::mesh(mesh), Shape::convex_polygon(heart, color, Stroke::NONE)]
}

impl Fx {
    pub fn say(&mut self, text: &'static str, color: Color32, at: Pos2) {
        self.word = Some(Word { text, color, age: 0.0, at, ring: false });
    }

    pub fn hit(&mut self, grade: Grade, at: Pos2, color: Color32, lane: Option<usize>, full: bool) {
        let ring = grade != Grade::Miss;
        self.word = Some(Word { text: grade.name(), color: grade_color(grade), age: 0.0, at, ring });
        if grade == Grade::Miss {
            self.shame = 1.0;
            return;
        }
        self.joy = 1.0;
        if let Some(f) = lane.and_then(|l| self.flash.get_mut(l)) {
            *f = 1.0;
        }
        if full {
            self.burst(at, color, if grade == Grade::Perfect { 12 } else { 6 });
            if grade == Grade::Perfect {
                self.shake = 1.0;
            }
        }
    }

    pub fn burst(&mut self, at: Pos2, color: Color32, count: usize) {
        for _ in 0..count {
            let a = self.dice.unit() * TAU;
            let v = 90.0 + self.dice.unit() * 260.0;
            let speed = vec2(a.cos() * v, a.sin() * v - 120.0);
            self.sparks.push(Spark { at, speed, life: 1.0, color, star: 0.0 });
        }
        let extra = self.sparks.len().saturating_sub(MOST);
        self.sparks.drain(..extra);
    }

    /// Moments forts : deux fontaines d'étoiles au départ, puis des étoiles semées par la main.
    pub fn party(&mut self, hot: bool, view: Rect, hand: Option<Pos2>, dt: f32) {
        if hot && !self.hot {
            self.fountain = 1.4;
        }
        self.hot = hot;
        if !hot {
            return;
        }
        self.fountain -= dt;
        self.seeds += dt * if self.fountain > 0.0 { 60.0 } else { 14.0 };
        while self.seeds >= 1.0 {
            self.seeds -= 1.0;
            let [u, v, w] = [self.dice.unit(), self.dice.unit(), self.dice.unit()];
            let (at, speed) = if self.fountain > 0.0 {
                let left = u < 0.5;
                let x =
                    if left { view.left() + view.width() * 0.08 } else { view.right() - view.width() * 0.08 };
                let lean = (v - 0.5) * 260.0 + if left { 90.0 } else { -90.0 };
                (Pos2::new(x, view.bottom()), vec2(lean, -view.height() * (0.75 + w * 0.5)))
            } else if let Some(h) = hand {
                (h, vec2((v - 0.5) * 120.0, -60.0 - w * 60.0))
            } else {
                return;
            };
            self.sparks.push(Spark { at, speed, life: 1.0, color: GOLD, star: 6.0 + u * 5.0 });
        }
    }

    pub fn step(&mut self, dt: f32) {
        self.sparks.retain_mut(|s| {
            s.speed.y += 620.0 * dt;
            s.at += s.speed * dt;
            s.life -= dt * if s.star > 0.0 { 0.9 } else { 2.2 };
            s.life > 0.0
        });
        self.shake = (self.shake - dt * 7.0).max(0.0);
        self.joy = (self.joy - dt * 2.0).max(0.0);
        self.shame = (self.shame - dt * 1.6).max(0.0);
        self.flash.iter_mut().for_each(|f| *f = (*f - dt * 4.5).max(0.0));
        if let Some(w) = &mut self.word {
            w.age += dt * if w.ring { 2.0 } else { 0.9 };
        }
        self.word = self.word.take().filter(|w| w.age < 1.0);
    }

    /// Décalage de l'image pendant une secousse.
    pub fn offset(&mut self) -> Vec2 {
        if self.shake <= 0.0 {
            return Vec2::ZERO;
        }
        vec2(self.dice.unit() - 0.5, self.dice.unit() - 0.5) * 7.0 * self.shake * self.shake
    }

    pub fn draw(&self, p: &Painter) {
        for s in &self.sparks {
            if s.star > 0.0 {
                let color = s.color.gamma_multiply((s.life * 2.0).min(1.0));
                p.extend(star(s.at, s.star, s.life * 7.0, 1.0, color));
            } else {
                p.circle_filled(s.at, 1.0 + 3.0 * s.life, s.color.gamma_multiply(s.life));
            }
        }
    }

    /// Dernier mot, à la taille donnée ; `at` remplace sa place.
    pub fn draw_word(&self, p: &Painter, size: f32, at: Option<Pos2>) {
        let Some(w) = &self.word else { return };
        let at = at.unwrap_or(w.at) - vec2(0.0, w.age * 24.0);
        let font = FontId::proportional(size);
        let fade = 1.0 - w.age;
        let dark = Color32::from_black_alpha((170.0 * fade) as u8);
        p.text(at + vec2(1.5, 1.5), Align2::CENTER_CENTER, w.text, font.clone(), dark);
        p.text(at, Align2::CENTER_CENTER, w.text, font, w.color.gamma_multiply(fade));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn effects_stay_few_and_fade() {
        let mut f = Fx::default();
        let view = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        (0..100).for_each(|_| f.hit(Grade::Perfect, pos2(5.0, 5.0), Color32::RED, Some(2), true));
        assert!(f.sparks.len() <= MOST && f.flash[2] == 1.0);
        f.hit(Grade::Miss, pos2(5.0, 5.0), Color32::RED, None, true);
        assert_eq!((f.shame, f.word.as_ref().unwrap().text), (1.0, "Raté"));
        (0..200).for_each(|_| {
            f.party(true, view, Some(pos2(9.0, 9.0)), 1.0 / 60.0);
            f.step(1.0 / 60.0);
        });
        assert!(f.sparks.iter().any(|s| s.star > 0.0) && f.sparks.len() < 90);
        (0..120).for_each(|_| f.step(1.0 / 60.0));
        assert!(f.sparks.is_empty() && f.word.is_none() && f.offset() == Vec2::ZERO && f.flash == [0.0; 5]);
        assert_eq!((f.joy, f.shame), (0.0, 0.0));
    }
}
