//! Effets des jeux : éclats, secousse, mots. En nombre limité, donc toujours légers.

use egui::{Color32, Painter, Pos2, Vec2, vec2};
use m36_jeux::{Dice, Grade};

const MOST: usize = 140;

struct Spark {
    at: Pos2,
    speed: Vec2,
    life: f32,
    color: Color32,
}

pub struct Fx {
    sparks: Vec<Spark>,
    dice: Dice,
    shake: f32,
    /// Lueur de chaque piste.
    pub flash: [f32; 5],
    /// Dernier jugement, son âge de 0 à 1 et sa place.
    pub word: Option<(Grade, f32, Pos2)>,
}

impl Default for Fx {
    fn default() -> Self {
        Self { sparks: Vec::new(), dice: Dice(1), shake: 0.0, flash: [0.0; 5], word: None }
    }
}

pub fn grade_color(g: Grade) -> Color32 {
    match g {
        Grade::Perfect => Color32::from_rgb(255, 224, 130),
        Grade::Good => Color32::from_rgb(130, 220, 255),
        Grade::Miss => Color32::from_rgb(255, 120, 120),
    }
}

impl Fx {
    pub fn hit(&mut self, grade: Grade, at: Pos2, color: Color32, lane: Option<usize>, full: bool) {
        self.word = Some((grade, 0.0, at));
        if let Some(f) = lane.and_then(|l| self.flash.get_mut(l)).filter(|_| grade != Grade::Miss) {
            *f = 1.0;
        }
        if !full || grade == Grade::Miss {
            return;
        }
        let n = if grade == Grade::Perfect { 14 } else { 7 };
        for _ in 0..n {
            let a = self.dice.unit() * std::f32::consts::TAU;
            let v = 90.0 + self.dice.unit() * 260.0;
            let speed = vec2(a.cos() * v, a.sin() * v - 120.0);
            self.sparks.push(Spark { at, speed, life: 1.0, color });
        }
        let extra = self.sparks.len().saturating_sub(MOST);
        self.sparks.drain(..extra);
        if grade == Grade::Perfect {
            self.shake = 1.0;
        }
    }

    pub fn step(&mut self, dt: f32) {
        self.sparks.retain_mut(|s| {
            s.speed.y += 620.0 * dt;
            s.at += s.speed * dt;
            s.life -= dt * 2.2;
            s.life > 0.0
        });
        self.shake = (self.shake - dt * 7.0).max(0.0);
        self.flash.iter_mut().for_each(|f| *f = (*f - dt * 4.5).max(0.0));
        if let Some((_, age, _)) = &mut self.word {
            *age += dt * 2.0;
        }
        self.word = self.word.filter(|w| w.1 < 1.0);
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
            p.circle_filled(s.at, 1.0 + 3.0 * s.life, s.color.gamma_multiply(s.life));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn effects_stay_few_and_fade() {
        let mut f = Fx::default();
        (0..100).for_each(|_| f.hit(Grade::Perfect, pos2(5.0, 5.0), Color32::RED, Some(2), true));
        assert!(f.sparks.len() <= MOST && f.flash[2] == 1.0);
        (0..120).for_each(|_| f.step(1.0 / 60.0));
        assert!(f.sparks.is_empty() && f.word.is_none() && f.offset() == Vec2::ZERO && f.flash == [0.0; 5]);
    }
}
