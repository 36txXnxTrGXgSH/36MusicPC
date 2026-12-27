//! « Plateforme » : un petit héros en gros pixels court, saute et ramasse des notes au rythme du
//! morceau. Tout est calculé par le processeur dans une image minuscule, puis agrandie sans lissage.

mod art;
mod env;
mod level;

use crate::{Family, Frame, Info, Visualizer, mix};
use art::{Canvas, INK, Look, c, ink};
use egui::{Color32, Rect, TextureHandle, TextureOptions, Ui, pos2};
use env::Env;
use level::{Kind, Level};
use m36_analyse::Mood;
use std::f32::consts::TAU;

/// Hauteur visée, en gros pixels.
const TALL: f32 = 216.0;
/// Sol le plus bas, en gros pixels depuis le bas de l'image.
const FLOOR: i32 = 38;
/// Place du héros, en part de la largeur.
const PLACE: f32 = 0.34;

#[derive(Default)]
pub struct Platform {
    image: Option<TextureHandle>,
    canvas: Option<Canvas>,
}

/// Un morceau du parcours vu à un instant.
struct Shot<'a> {
    level: Level<'a>,
    beat: f64,
    /// Pixels par temps.
    wide: i32,
    time: f32,
    bass: f32,
    pulse: f32,
    main: Color32,
    bands: &'a [f32],
    /// Environnement choisi ; sans choix, il change avec les sections.
    env: Option<Env>,
    backdrop: bool,
}

impl Shot<'_> {
    fn env(&self, slot: i64) -> Env {
        self.env.unwrap_or_else(|| {
            let s = self.level.section(slot) as u64 + self.level.seed % 8;
            // Chaque section a le sien, et deux qui se suivent diffèrent toujours.
            Env::ALL[(s * 3 % 8) as usize]
        })
    }

    fn draw(&self, cv: &mut Canvas) {
        let here = self.beat.floor() as i64;
        let now = self.env(here);
        self.scene(cv, now);
        // Au changement de décor, le nouveau s'ouvre en rond autour du héros.
        let before = self.env(here - 1);
        let t = self.beat.fract() as f32;
        if before != now && self.backdrop {
            let mut old = Canvas::new(cv.w as usize, cv.h as usize);
            self.scene(&mut old, before);
            let (hx, hy) = (self.hero_x(cv.w) + 8, cv.h - FLOOR - 24);
            let r = (t * t * f64::from(cv.w).hypot(f64::from(cv.h)) as f32) as i32;
            for y in 0..cv.h {
                for x in 0..cv.w {
                    let d = (x - hx).pow(2) + (y - hy).pow(2);
                    if d > r * r {
                        let i = (y * cv.w + x) as usize;
                        cv.px[i] = if d < (r + 3).pow(2) { INK } else { old.px[i] };
                    }
                }
            }
        }
    }

    fn hero_x(&self, w: i32) -> i32 {
        (w as f32 * PLACE) as i32
    }

    fn scene(&self, cv: &mut Canvas, back: Env) {
        let scroll = self.beat * f64::from(self.wide);
        let view = env::View { scroll: scroll as f32, bands: self.bands, time: self.time };
        if self.backdrop {
            env::backdrop(cv, back, &view, FLOOR);
        } else {
            cv.px.fill(Color32::TRANSPARENT);
        }
        let left = scroll.round() as i64 - i64::from(self.hero_x(cv.w));
        let wide = i64::from(self.wide);
        let slots = left.div_euclid(wide) - 1..=(left + i64::from(cv.w)).div_euclid(wide) + 1;
        let at = |i: i64| (i * wide - left) as i32;
        for i in slots.clone() {
            self.props(cv, i, at(i));
        }
        for i in slots.clone() {
            self.ground(cv, i, at(i), back);
        }
        for i in slots {
            self.things(cv, i, at(i), back);
        }
        self.hero(cv);
        if self.backdrop {
            env::drift(cv, back, &view);
        }
    }

    /// Hauteur du sol sous la colonne `x` d'une case ; rien au-dessus d'un trou.
    fn floor(&self, i: i64, x: i32) -> Option<i32> {
        let s = self.level.slot(i);
        if s.kind == Kind::Gap && (x - self.wide / 2).abs() < self.wide * 7 / 32 {
            return None;
        }
        Some(FLOOR + s.ground[usize::from(x >= self.wide / 2)])
    }

    fn ground(&self, cv: &mut Canvas, i: i64, at: i32, back: Env) {
        let s = env::soil(back);
        for x in 0..self.wide {
            let sx = at + x;
            if !(0..cv.w).contains(&sx) {
                continue;
            }
            let side = |d: i32| {
                let k = x + d;
                self.floor(i + i64::from(k.div_euclid(self.wide)), k.rem_euclid(self.wide)).unwrap_or(-99)
            };
            let Some(tall) = self.floor(i, x) else { continue };
            let y = cv.h - tall;
            let world = i * i64::from(self.wide) + i64::from(x);
            // Terre : dalles en quinconce, un caillou de temps en temps.
            for sy in y..cv.h {
                let (u, v) = (world.rem_euclid(16) as i32, (sy - y).rem_euclid(16));
                let odd = (sy - y) / 16 % 2 * 8;
                let mark = v == 15 || (u + odd) % 16 == 0 || ((u + odd) % 16 == 5 && v == 6);
                cv.dot(sx, sy, s.body[usize::from(mark)]);
            }
            // Bordure festonnée.
            let lip = 6 + [0, 1, 2, 2, 3, 2, 2, 1][world.rem_euclid(8) as usize];
            cv.rect(sx, y, 1, lip, s.top[1]);
            cv.rect(sx, y + 1, 1, 3, s.top[0]);
            cv.rect(sx, y + lip, 1, 1, mix(s.body[1], INK, 0.4));
            cv.dot(sx, y, INK);
            // Bords des marches et des trous.
            for d in [-1, 1] {
                let next = side(d);
                if next < tall {
                    cv.rect(sx, y, 1, tall - next.max(0), INK);
                }
            }
        }
    }

    fn props(&self, cv: &mut Canvas, i: i64, at: i32) {
        let e = self.env(i);
        for part in 0..2i64 {
            let k = i * 2 + part;
            if self.level.chance(k, 41) > 0.42 {
                continue;
            }
            let x = (self.level.chance(k, 42) * 0.24 + 0.08 + part as f32 * 0.52) * self.wide as f32;
            if let Some(tall) = self.floor(i, x as i32) {
                let sway = (self.beat as f32 * TAU / 2.0).sin();
                env::prop(cv, e, k, at + x as i32, cv.h - tall, sway);
            }
        }
    }

    /// Notes, obstacles et créatures d'une case.
    fn things(&self, cv: &mut Canvas, i: i64, at: i32, back: Env) {
        let s = self.level.slot(i);
        let base = cv.h - FLOOR - s.ground[0];
        let mid = at + self.wide / 2;
        // Temps depuis que le héros est passé au milieu de la case.
        let since = (self.beat - i as f64 - 0.5) as f32;
        let step = (self.time * 5.0) as usize % 2;
        let main = self.main;
        let own = |k: u8| ink(k, main);
        let plain = |flip| Look { ink: &own, wide: 1.0, tall: 1.0, flip };
        match s.kind {
            Kind::Run | Kind::Gap => {}
            Kind::Notes => {
                for n in 0..4 {
                    let share = (n as f32 + 0.5) / 4.0;
                    let x = at + (share * self.wide as f32) as i32;
                    self.note(cv, x, base - 21, (self.beat - i as f64) as f32 - share);
                }
            }
            Kind::Foe => {
                // Il vient à la rencontre du héros, qui saute par-dessus.
                let x = mid - (since * 14.0) as i32;
                cv.sprite(&art::FOE[step], x - 8, base - 16, &plain(false));
                self.pendulum(cv, x, base - 6);
                self.note(cv, mid, base - 52, since);
            }
            Kind::Flyer => {
                let x = mid - (since * 22.0) as i32;
                let y = base - 20 + ((self.time * 5.0).sin() * 3.0) as i32;
                cv.sprite(&art::FLYER[(self.time * 8.0) as usize % 2], x - 8, y, &plain(false));
                self.note(cv, mid, base - 58, since);
            }
            Kind::Pipe => {
                let color = env::soil(back).pipe;
                let tall = 22 + (self.pulse * 4.0) as i32;
                pipe(cv, mid - 13, base - tall, tall, color);
                for n in [-1, 0, 1] {
                    self.note(
                        cv,
                        mid + n * 13,
                        base - 68 + n * n * 6,
                        since - n as f32 * 13.0 / self.wide as f32,
                    );
                }
            }
            Kind::Box => {
                // Cognée : elle sursaute, rend une note et s'éteint.
                let hit = since.max(0.0);
                let up =
                    if since > 0.0 && hit < 0.25 { ((hit * 4.0 * TAU / 2.0).sin() * 6.0) as i32 } else { 0 };
                let bump = if since < 0.0 { (self.bass * 2.0) as i32 } else { 0 };
                speaker(cv, mid - 8 - bump, base - 78 - up - bump, 16 + bump * 2, since < 0.0);
                if since > 0.0 && hit < 0.8 {
                    let rise = (30.0 * (1.0 - (1.0 - hit / 0.8).powi(2))) as i32;
                    let look =
                        Look { ink: &own, wide: (hit * 16.0).cos().abs().max(0.2), tall: 1.0, flip: false };
                    cv.sprite(&art::NOTE, mid - 5, base - 90 - rise, &look);
                }
            }
            Kind::Stomp => {
                // Il attend au temps suivant ; le héros lui retombe dessus et rebondit.
                let x = at + self.wide;
                let base = cv.h - FLOOR - s.ground[1];
                let after = since - 0.5;
                if after < 0.0 {
                    cv.sprite(&art::FOE[step], x - 8, base - 16, &plain(true));
                    self.pendulum(cv, x, base - 6);
                } else if after < 1.2 {
                    let look = Look { ink: &own, wide: 1.25, tall: 0.35, flip: false };
                    cv.sprite(&art::FOE[0], x - 8, base - 16, &look);
                    burst(cv, x, base - 8, after, c(0xfff08a));
                }
            }
        }
        // Une arche marque le début de chaque section.
        if self.level.section(i) != self.level.section(i - 1) {
            let color = env::soil(self.env(i)).pipe;
            let top = base - 74;
            for x in [at - 25, at + 21] {
                cv.frame(x, top, 5, 74, c(0xf4f0ff));
                cv.disc(x + 2, top - 3, 4, INK);
                cv.disc(x + 2, top - 3, 3, c(0xffcf3f));
            }
            for x in 0..42 {
                let wave = ((x as f32 * 0.35 + self.time * 6.0).sin() * 1.6) as i32;
                cv.rect(at - 20 + x, top + 6 + wave, 1, 12, if x / 6 % 2 == 0 { color } else { c(0xffffff) });
            }
        }
    }

    fn pendulum(&self, cv: &mut Canvas, x: i32, y: i32) {
        let lean = (self.beat as f32 * TAU / 2.0).cos() * 6.0;
        for j in 0..14 {
            cv.dot(x + (lean * j as f32 / 14.0) as i32, y - j, INK);
        }
        cv.disc(x + (lean * 0.75) as i32, y - 11, 1, c(0xe04858));
    }

    /// Note à ramasser ; `since` : temps depuis que le héros l'a prise.
    fn note(&self, cv: &mut Canvas, x: i32, y: i32, since: f32) {
        if since < 0.0 {
            let own = |k: u8| ink(k, self.main);
            let wide = (self.beat as f32 * TAU / 2.0 + x as f32 * 0.02).cos().abs().max(0.25);
            cv.sprite(&art::NOTE, x - 5, y - 5, &Look { ink: &own, wide, tall: 1.0, flip: false });
        } else if since < 0.5 {
            burst(cv, x, y, since * 1.6, c(0xffe070));
        }
    }

    fn hero(&self, cv: &mut Canvas) {
        let (up, flying) = self.level.hero(self.beat);
        let x = self.hero_x(cv.w);
        let y = cv.h - FLOOR - up.round() as i32 - 21;
        let pose = if flying { 3 } else { [0, 1, 2, 1][(self.beat * 6.0).rem_euclid(4.0) as usize] };
        // Un refrain le rend invincible : couleurs qui défilent et traînée.
        let star = self.level.mood(self.beat.floor() as i64) == Mood::Full;
        let glow = |k: f32| {
            let h = (self.time * 1.8 + k).fract();
            let wave = |p: f32| (((h + p) * TAU).cos() * 90.0 + 165.0) as u8;
            Color32::from_rgb(wave(0.0), wave(0.67), wave(0.33))
        };
        let drawing = art::hero(pose);
        if star {
            for n in (1..4).rev() {
                let b = self.beat - f64::from(n) * 0.14;
                let (up, _) = self.level.hero(b);
                let color = mix(glow(n as f32 * 0.2), Color32::WHITE, 0.25);
                let trail = |k: u8| if k == b'K' && n % 2 == 0 { Color32::TRANSPARENT } else { color };
                let back = (f64::from(n) * 0.14 * f64::from(self.wide)) as i32;
                let look = Look { ink: &trail, wide: 1.0, tall: 1.0, flip: false };
                if (self.time * 30.0) as i32 % 2 == n % 2 {
                    cv.sprite(&drawing, x - back, cv.h - FLOOR - up.round() as i32 - 21, &look);
                }
            }
        }
        let main = if star { glow(0.0) } else { self.main };
        let own = |k: u8| ink(k, main);
        // Écharpe au vent.
        for j in 0..9 {
            let wave = ((self.time * 13.0 - j as f32 * 0.7).sin() * (j as f32 * 0.28)) as i32;
            let lift = if flying { j / 4 } else { 0 };
            cv.rect(
                x + 2 - j,
                y + 10 + wave - lift,
                1,
                3,
                if j % 3 == 2 { c(0xffffff) } else { c(0xff5d5d) },
            );
        }
        cv.sprite(&drawing, x, y, &Look { ink: &own, wide: 1.0, tall: 1.0, flip: false });
        // Poussière à l'atterrissage.
        let t = self.beat.fract() as f32;
        if !flying && t < 0.3 && self.level.slot(self.beat.floor() as i64 - 1).jump {
            for d in [-1, 1] {
                let out = (t * 40.0) as i32;
                cv.disc(x + 7 + d * (6 + out), y + 20 - out / 4, 2 - (t * 6.0) as i32, c(0xf4ecd8));
            }
        }
    }
}

fn pipe(cv: &mut Canvas, x: i32, y: i32, tall: i32, color: Color32) {
    for (x, y, w, h) in [(x + 2, y + 9, 23, tall - 9), (x, y, 27, 10)] {
        cv.rect(x, y, w, h, INK);
        for i in 1..w - 1 {
            let k = i as f32 / w as f32;
            let shade = match k {
                k if k < 0.12 => mix(color, INK, 0.25),
                k if k < 0.30 => mix(color, Color32::WHITE, 0.55),
                k if k < 0.62 => color,
                _ => mix(color, INK, 0.18 + (k - 0.62) * 0.9),
            };
            cv.rect(x + i, y + 1, 1, h - if h > 10 { 1 } else { 2 }, shade);
        }
    }
}

/// Enceinte : jaune avant le choc, grise après.
fn speaker(cv: &mut Canvas, x: i32, y: i32, size: i32, on: bool) {
    let (body, cone) = if on { (c(0xffc83a), c(0xfff4d0)) } else { (c(0xa08a78), c(0xc8b8a8)) };
    cv.frame(x, y, size, size, body);
    cv.rect(x + 1, y + 1, size - 2, 1, mix(body, Color32::WHITE, 0.6));
    for (dx, dy) in [(2, 2), (size - 3, 2), (2, size - 3), (size - 3, size - 3)] {
        cv.dot(x + dx, y + dy, INK);
    }
    let m = size / 2;
    cv.disc(x + m, y + m, m - 3, INK);
    cv.disc(x + m, y + m, m - 4, cone);
    cv.disc(x + m, y + m, (m - 6).max(1), if on { c(0xe04858) } else { c(0x80706a) });
}

fn burst(cv: &mut Canvas, x: i32, y: i32, t: f32, color: Color32) {
    if t >= 0.8 {
        return;
    }
    for i in 0..6 {
        let a = i as f32 * TAU / 6.0 + 0.4;
        let r = 4.0 + t * 20.0;
        cv.rect(
            x + (a.cos() * r) as i32,
            y + (a.sin() * r) as i32,
            2,
            2,
            if i % 2 == 0 { color } else { c(0xffffff) },
        );
    }
}

/// Pixels par temps : la course garde une allure naturelle à tous les tempos.
fn stride(bpm: f32) -> i32 {
    match bpm {
        b if b < 85.0 => 96,
        b if b < 145.0 => 64,
        _ => 48,
    }
}

impl Visualizer for Platform {
    fn info(&self) -> Info {
        Info {
            family: Family::Pixels,
            id: "plateforme",
            name: "Plateforme",
            description: "Un petit héros court et saute au rythme du morceau",
            animated: true,
            drawn: true,
        }
    }

    fn variants(&self) -> &'static [&'static str] {
        &["Voyage", "Prairie", "Souterrain", "Neige", "Forêt la nuit", "Désert", "Château", "Ciel", "Plage"]
    }

    fn rest(&mut self) {
        *self = Self::default();
    }

    fn paint(&mut self, ui: &mut Ui, rect: Rect, f: &Frame<'_>) {
        let ppp = ui.pixels_per_point();
        let size = rect.size() * ppp;
        // Un gros pixel couvre un nombre entier de vrais pixels : l'image reste nette.
        let k = (size.y / TALL).round().max(1.0);
        let (w, h) = ((size.x / k).ceil().max(8.0) as usize, (size.y / k).ceil().max(8.0) as usize);
        let mut cv = match self.canvas.take() {
            Some(c) if (c.w, c.h) == (w as i32, h as i32) => c,
            _ => Canvas::new(w, h),
        };
        let level = Level {
            seed: f.map.map_or_else(|| (f.seed() * 1e6) as u64, |m| m.seed),
            map: f.map.filter(|m| m.on_beat()),
        };
        // Sans titre (radio), le héros court au fil du temps.
        let secs = if f.duration > 0.0 { f.position } else { f.time };
        let level_bpm = level.map.map_or(120.0, |m| m.bpm);
        let shot = Shot {
            level,
            beat: level.beat(secs),
            wide: stride(level_bpm),
            time: f.time as f32,
            bass: f.sound.bass * f.look.intensity,
            pulse: f.sound.beat * f.look.intensity,
            main: f.palette.accent,
            bands: &f.sound.bands,
            env: f.look.variant.checked_sub(1).and_then(|i| Env::ALL.get(i).copied()),
            backdrop: f.backdrop,
        };
        shot.draw(&mut cv);
        let image = egui::ColorImage::new([w, h], cv.px.clone());
        let texture = match &mut self.image {
            Some(t) => {
                t.set(image, TextureOptions::NEAREST);
                t.id()
            }
            none => none.insert(ui.ctx().load_texture("plateforme", image, TextureOptions::NEAREST)).id(),
        };
        self.canvas = Some(cv);
        let shown = Rect::from_min_size(rect.min, egui::vec2(w as f32, h as f32) * k / ppp);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().with_clip_rect(rect).image(texture, shown, uv, Color32::WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use m36_analyse::TrackMap;
    use m36_analyse::map::Section;

    fn song() -> TrackMap {
        let part = |i: u32, mood| Section { start_ms: i * 16_000, mood, group: 0, level: 120 };
        TrackMap {
            duration_ms: 128_000,
            bpm: 120.0,
            steady: 1.0,
            beats_ms: (0..256).map(|i| i * 500).collect(),
            sections: [
                Mood::Calm,
                Mood::Rise,
                Mood::Full,
                Mood::Release,
                Mood::Rise,
                Mood::Full,
                Mood::Calm,
                Mood::Full,
            ]
            .into_iter()
            .zip(0..)
            .map(|(m, i)| part(i, m))
            .collect(),
            seed: 21,
            ..Default::default()
        }
    }

    fn shot<'a>(map: &'a TrackMap, bands: &'a [f32], beat: f64, env: Option<Env>) -> Shot<'a> {
        Shot {
            level: Level { seed: map.seed, map: Some(map) },
            beat,
            wide: 64,
            time: beat as f32 / 2.0,
            bass: 0.6,
            pulse: 0.5,
            main: c(0x2fb8e8),
            bands,
            env,
            backdrop: true,
        }
    }

    #[test]
    fn every_place_is_drawn_and_moves() {
        let map = song();
        let bands: Vec<f32> = (0..64).map(|i| 0.3 + 0.4 * (i as f32 * 0.7).sin().abs()).collect();
        let out = std::env::var("SORTIE").ok().map(std::path::PathBuf::from);
        for (n, e) in Env::ALL.into_iter().enumerate() {
            let draw = |beat: f64| {
                let mut cv = Canvas::new(384, 216);
                shot(&map, &bands, beat, Some(e)).draw(&mut cv);
                cv
            };
            let cv = draw(40.0 + n as f64 * 3.4);
            assert!(cv.px.iter().all(|p| p.a() == 255), "{e:?} : trou dans l'image");
            assert!(cv.px != draw(40.3 + n as f64 * 3.4).px);
            if let Some(d) = &out {
                let bytes: Vec<u8> = cv.px.iter().flat_map(|p| [p.r(), p.g(), p.b()]).collect();
                let file = d.join(format!("p{n}_{e:?}.png"));
                image::save_buffer(file, &bytes, 384, 216, image::ExtendedColorType::Rgb8).unwrap();
            }
        }
    }

    #[test]
    fn the_journey_changes_place_with_the_song() {
        let map = song();
        let s = shot(&map, &[], 0.0, None);
        let places: Vec<_> = (0..8).map(|i| s.env(i * 32 + 4)).collect();
        assert!(places.windows(2).all(|w| w[0] != w[1]), "{places:?}");
        // Au passage, l'ancien décor entoure encore le héros.
        let mut a = Canvas::new(384, 216);
        shot(&map, &[], 32.2, None).draw(&mut a);
        let mut b = Canvas::new(384, 216);
        shot(&map, &[], 32.2, Some(s.env(33))).draw(&mut b);
        assert!(a.px[0] != b.px[0]);
    }

    #[test]
    fn an_image_costs_little() {
        let map = song();
        let bands = [0.5; 64];
        let mut cv = Canvas::new(516, 216);
        let at = std::time::Instant::now();
        for i in 0..200 {
            shot(&map, &bands, 40.0 + f64::from(i) * 0.05, Some(Env::ALL[i as usize % 8])).draw(&mut cv);
        }
        let each = at.elapsed().as_secs_f32() * 5.0;
        println!("{each:.2} ms par image");
        assert!(cfg!(debug_assertions) || each < 6.0, "{each} ms");
    }
}
