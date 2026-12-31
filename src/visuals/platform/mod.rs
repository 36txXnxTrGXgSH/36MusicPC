//! « Plateforme » : un petit héros en gros pixels court, saute et ramasse des notes au rythme du
//! morceau, dans un monde sans fin où l'heure, le temps et les lieux changent en avançant. Tout est
//! calculé par le processeur dans une image minuscule, puis agrandie sans lissage.

mod art;
mod env;
mod level;
mod world;

use crate::climate::{Climate, Place, Sky};
use crate::deal::{Among, has};
use crate::{Family, Frame, Info, Visualizer, mix};
use art::{Canvas, INK, Look, c, ink};
use egui::{Color32, Rect, TextureHandle, TextureOptions, Ui, pos2};
use env::Env;
use level::{Kind, Level};
use m36_analyse::Mood;
use std::f32::consts::TAU;
use world::{Cell, Now, World};

/// Hauteur visée, en gros pixels.
const TALL: f32 = 216.0;
/// Sol le plus bas, en gros pixels depuis le bas de l'image.
const FLOOR: i32 = 38;
/// Place du héros, en part de la largeur.
const PLACE: f32 = 0.34;

/// Largeur du fondu entre deux paysages, en pixels.
const FRONT: i32 = 150;

/// Part d'un paysage à une colonne, s'il commence en `front`.
fn share(x: i32, front: i32) -> f32 {
    ((x - front) as f32 / FRONT as f32 + 0.5).clamp(0.0, 1.0)
}

#[derive(Default)]
pub struct Platform {
    image: Option<TextureHandle>,
    canvas: Option<Canvas>,
    /// Second paysage, le temps de passer de l'un à l'autre.
    other: Option<Canvas>,
    world: World,
    climate: Climate,
    /// Pays où l'on est et pays où l'on va, avec leur décor.
    lands: Option<[(Place, Env); 2]>,
    turn: usize,
}

/// Le monde vu à un instant.
struct Shot<'a> {
    world: &'a World,
    sky: Sky,
    time: f32,
    bass: f32,
    pulse: f32,
    main: Color32,
    bands: &'a [f32],
    backdrop: bool,
}

impl Shot<'_> {
    /// Les décors visibles, de gauche à droite, avec la place où chacun commence.
    fn places(&self, left: i64, w: i32) -> Vec<(Env, i32)> {
        let mut all: Vec<(Env, i32)> = Vec::new();
        for (_, c) in self.world.cells() {
            if all.last().is_none_or(|l| l.0 != c.env) {
                all.push((c.env, (c.left - left) as i32));
            }
        }
        // Le premier retenu couvre déjà tout le bord gauche.
        let first = all.iter().rposition(|p| share(0, p.1) >= 1.0).unwrap_or(0);
        all.drain(..first);
        all.retain(|p| p.1 < w + FRONT / 2);
        all
    }

    fn draw(&self, cv: &mut Canvas, other: &mut Option<Canvas>) {
        let left = self.world.scroll().round() as i64 - i64::from(self.hero_x(cv.w));
        let places = self.places(left, cv.w);
        let view =
            env::View { scroll: self.world.scroll(), bands: self.bands, time: self.time, sky: self.sky };
        if self.backdrop {
            env::backdrop(cv, places.first().map_or(self.world.here().env, |p| p.0), &view, FLOOR);
            // Un nouveau paysage arrive par la droite, au pas du sol, dans un fondu tramé.
            for (e, front) in places.iter().skip(1) {
                let mut new = match other.take() {
                    Some(c) if (c.w, c.h) == (cv.w, cv.h) => c,
                    _ => Canvas::new(cv.w as usize, cv.h as usize),
                };
                env::backdrop(&mut new, *e, &view, FLOOR);
                const GRID: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
                for x in (front - FRONT / 2).clamp(0, cv.w)..cv.w {
                    let k = share(x, *front) * 17.0;
                    for y in 0..cv.h {
                        if f32::from(GRID[(y & 3) as usize][(x & 3) as usize]) + 1.0 <= k {
                            let i = (y * cv.w + x) as usize;
                            cv.px[i] = new.px[i];
                        }
                    }
                }
                *other = Some(new);
            }
        } else {
            cv.px.fill(Color32::TRANSPARENT);
        }
        let shown = |c: &Cell| c.left + i64::from(c.wide) + 60 > left && c.left - 60 < left + i64::from(cv.w);
        let cells: Vec<(i64, Cell)> =
            self.world.cells().filter(|(_, c)| shown(c)).map(|(i, c)| (i, *c)).collect();
        for (i, c) in &cells {
            cv.tint = c.env.tint(&self.sky);
            self.props(cv, *i, c, (c.left - left) as i32);
        }
        for (_, c) in &cells {
            cv.tint = c.env.tint(&self.sky);
            self.ground(cv, c, left);
        }
        cv.tint = art::PLAIN;
        for (i, c) in &cells {
            self.things(cv, *i, c, (c.left - left) as i32);
        }
        self.hero(cv);
        if self.backdrop {
            let at = |x: i32| places.iter().rev().find(|p| share(x, p.1) > 0.5).or(places.first());
            env::drift(cv, &view, |x| at(x).map_or(Env::Cave, |p| p.0));
        }
    }

    fn hero_x(&self, w: i32) -> i32 {
        (w as f32 * PLACE) as i32
    }

    fn ground(&self, cv: &mut Canvas, cell: &Cell, left: i64) {
        let s = env::soil(cell.env);
        let floor = |x: i64| self.world.floor(x).map(|g| g + FLOOR);
        for x in 0..cell.wide {
            let world = cell.left + i64::from(x);
            let sx = (world - left) as i32;
            if !(0..cv.w).contains(&sx) {
                continue;
            }
            let side = |d: i64| floor(world + d).unwrap_or(-99);
            let Some(tall) = floor(world) else { continue };
            let y = cv.h - tall;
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

    fn props(&self, cv: &mut Canvas, i: i64, cell: &Cell, at: i32) {
        for part in 0..2i64 {
            if cell.chance(part, 41) > 0.42 {
                continue;
            }
            let x = (cell.chance(part, 42) * 0.24 + 0.08 + part as f32 * 0.52) * cell.wide as f32;
            if let Some(tall) = cell.floor(x as i32) {
                let sway = (self.world.beat * std::f64::consts::PI).sin() as f32;
                let y = cv.h - FLOOR - tall;
                env::prop(cv, cell.env, i * 2 + part, at + x as i32, y, sway, 1.0 - self.sky.day());
            }
        }
    }

    /// Notes, obstacles et créatures d'une case.
    fn things(&self, cv: &mut Canvas, i: i64, cell: &Cell, at: i32) {
        let (s, beat) = (&cell.slot, self.world.beat);
        let base = cv.h - FLOOR - s.ground[0];
        let mid = at + cell.wide / 2;
        // Temps depuis que le héros est passé au milieu de la case.
        let since = (beat - i as f64 - 0.5) as f32;
        let step = (self.time * 5.0) as usize % 2;
        let main = self.main;
        let own = |k: u8| ink(k, main);
        let plain = |flip| Look { ink: &own, wide: 1.0, tall: 1.0, flip };
        match s.kind {
            Kind::Run | Kind::Gap => {}
            Kind::Notes => {
                for n in 0..4 {
                    let share = (n as f32 + 0.5) / 4.0;
                    let x = at + (share * cell.wide as f32) as i32;
                    self.note(cv, x, base - 21, (beat - i as f64) as f32 - share);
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
                let color = env::soil(cell.env).pipe;
                let tall = 22 + (self.pulse * 4.0) as i32;
                pipe(cv, mid - 13, base - tall, tall, color);
                for n in [-1, 0, 1] {
                    self.note(
                        cv,
                        mid + n * 13,
                        base - 68 + n * n * 6,
                        since - n as f32 * 13.0 / cell.wide as f32,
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
                let x = at + cell.wide;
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
        if cell.arch {
            let color = env::soil(cell.env).pipe;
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

    /// Un aller-retour en deux temps.
    fn swing(&self, late: f32) -> f32 {
        ((self.world.beat % 2.0) as f32 * TAU / 2.0 + late).cos()
    }

    fn pendulum(&self, cv: &mut Canvas, x: i32, y: i32) {
        let lean = self.swing(0.0) * 6.0;
        for j in 0..14 {
            cv.dot(x + (lean * j as f32 / 14.0) as i32, y - j, INK);
        }
        cv.disc(x + (lean * 0.75) as i32, y - 11, 1, c(0xe04858));
    }

    /// Note à ramasser ; `since` : temps depuis que le héros l'a prise.
    fn note(&self, cv: &mut Canvas, x: i32, y: i32, since: f32) {
        if since < 0.0 {
            let own = |k: u8| ink(k, self.main);
            let wide = self.swing(x as f32 * 0.02).abs().max(0.25);
            cv.sprite(&art::NOTE, x - 5, y - 5, &Look { ink: &own, wide, tall: 1.0, flip: false });
        } else if since < 0.5 {
            burst(cv, x, y, since * 1.6, c(0xffe070));
        }
    }

    fn hero(&self, cv: &mut Canvas) {
        let beat = self.world.beat;
        let (up, flying) = self.world.hero(0.0);
        let x = self.hero_x(cv.w);
        let y = cv.h - FLOOR - up.round() as i32 - 21;
        let pose = if flying { 3 } else { [0, 1, 2, 1][(beat * 6.0).rem_euclid(4.0) as usize] };
        // Un refrain le rend invincible : couleurs qui défilent et traînée.
        let star = self.world.here().mood == Mood::Full;
        let glow = |k: f32| {
            let h = (self.time * 1.8 + k).fract();
            let wave = |p: f32| (((h + p) * TAU).cos() * 90.0 + 165.0) as u8;
            Color32::from_rgb(wave(0.0), wave(0.67), wave(0.33))
        };
        let drawing = art::hero(pose);
        if star {
            for n in (1..4).rev() {
                let (up, _) = self.world.hero(f64::from(n) * 0.14);
                let color = mix(glow(n as f32 * 0.2), Color32::WHITE, 0.25);
                let trail = |k: u8| if k == b'K' && n % 2 == 0 { Color32::TRANSPARENT } else { color };
                let back = (f64::from(n) * 0.14 * f64::from(self.world.here().wide)) as i32;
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
        let t = beat.rem_euclid(1.0) as f32;
        if !flying && t < 0.3 && self.world.before().slot.jump {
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

impl Platform {
    /// Décors du pays où l'on est et du suivant. Un pays garde le sien jusqu'à ce qu'on l'ait quitté.
    fn travel(&mut self, sky: &Sky, among: Among) -> [(Place, Env); 2] {
        let lands = match self.lands {
            None => [(sky.to, ticked(Env::of(sky.to, self.turn), among, self.turn, None)); 2],
            Some([_, to]) if to.0 != sky.to => {
                self.turn += 1;
                [to, (sky.to, ticked(Env::of(sky.to, self.turn / 2), among, self.turn, Some(to.1)))]
            }
            Some(l) => l,
        };
        self.lands = Some(lands);
        lands
    }
}

/// Le décor voulu s'il est coché, sinon un autre qui l'est, différent de celui qu'on quitte.
fn ticked(want: Env, among: Among, turn: usize, old: Option<Env>) -> Env {
    let on: Vec<Env> =
        Env::ALL.iter().enumerate().filter(|(i, _)| has(among, i + 1)).map(|(_, e)| *e).collect();
    if on.is_empty() || on.contains(&want) {
        return want;
    }
    let others: Vec<Env> = on.iter().copied().filter(|e| Some(*e) != old).collect();
    others.get(turn % others.len().max(1)).copied().unwrap_or(on[0])
}

impl Visualizer for Platform {
    fn info(&self) -> Info {
        Info {
            family: Family::Pixels,
            id: "plateforme",
            name: "Plateforme",
            description: "Un petit héros court en rythme dans un monde sans fin",
            animated: true,
            drawn: true,
        }
    }

    fn variants(&self) -> &'static [&'static str] {
        &[
            "Voyage",
            "Prairie",
            "Souterrain",
            "Neige",
            "Forêt la nuit",
            "Désert",
            "Château",
            "Ciel",
            "Plage",
            "Ville",
            "Gothique",
        ]
    }

    fn varies(&self) -> bool {
        true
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
        let fixed = f.look.variant.checked_sub(1).and_then(|i| Env::ALL.get(i).copied());
        let mut sky = self.climate.step(f);
        if fixed == Some(Env::Woods) {
            // « Forêt la nuit » : la lune y passe, sans que le jour se lève.
            sky.hour = (1.0 - 0.10 * (sky.hour * TAU).cos()).fract();
        }
        let lands = self.travel(&sky, f.look.among);
        let hero = (w as f32 * PLACE) as i32;
        let now = Now { level, secs, clock: f.time, wide: stride(level_bpm), reach: [hero, w as i32 - hero] };
        // Une case à venir est du pays où l'on sera en y arrivant.
        self.world.step(&now, |s| fixed.unwrap_or(lands[usize::from(s > sky.border)].1));
        let shot = Shot {
            world: &self.world,
            sky,
            time: (f.time % 3600.0) as f32,
            bass: f.sound.bass * f.look.intensity,
            pulse: f.sound.beat * f.look.intensity,
            main: f.palette.accent,
            bands: &f.sound.bands,
            backdrop: f.backdrop,
        };
        shot.draw(&mut cv, &mut self.other);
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
        let part = |i: u32, mood| Section { start_ms: i * 16_000, mood, group: 0, level: 120, trust: 230 };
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

    /// Une minute de jeu à partir d'un instant du morceau ; `env` : décor d'une case selon son attente.
    fn play(map: &TrackMap, from: f64, secs: f64, w: i32, env: impl Fn(f64, f32) -> Env) -> World {
        let mut world = World::default();
        let hero = (w as f32 * PLACE) as i32;
        for k in 0..=(secs * 60.0) as u32 {
            let t = f64::from(k) / 60.0;
            let level = Level { seed: map.seed, map: Some(map) };
            let now = Now { level, secs: from + t, clock: t, wide: 64, reach: [hero, w - hero] };
            world.step(&now, |s| env(t, s));
        }
        world
    }

    fn shot<'a>(world: &'a World, bands: &'a [f32], sky: Sky) -> Shot<'a> {
        Shot {
            world,
            sky,
            time: world.beat as f32 / 2.0,
            bass: 0.6,
            pulse: 0.5,
            main: c(0x2fb8e8),
            bands,
            backdrop: true,
        }
    }

    fn save(cv: &Canvas, name: &str) {
        if let Some(d) = std::env::var_os("SORTIE") {
            let bytes: Vec<u8> = cv.px.iter().flat_map(|p| [p.r(), p.g(), p.b()]).collect();
            let file = std::path::Path::new(&d).join(format!("{name}.png"));
            let (w, h) = (cv.w as u32, cv.h as u32);
            image::save_buffer(file, &bytes, w, h, image::ExtendedColorType::Rgb8).unwrap();
        }
    }

    fn levels() -> Vec<f32> {
        (0..64).map(|i| 0.3 + 0.4 * (i as f32 * 0.7).sin().abs()).collect()
    }

    #[test]
    fn every_place_is_drawn_and_moves() {
        let (map, bands) = (song(), levels());
        let storm = Sky { hour: 0.86, cloud: 1.0, rain: 1.0, bolt: (3, 0.05), wet: 1.0, ..Sky::default() };
        let skies = [
            Sky { hour: 0.45, ..Sky::default() },
            Sky { hour: 0.745, cloud: 0.3, ..Sky::default() },
            Sky { hour: 0.95, ..Sky::default() },
            storm,
        ];
        for (n, e) in Env::ALL.into_iter().enumerate() {
            for (k, sky) in skies.into_iter().enumerate() {
                let draw = |secs: f64| {
                    let world = play(&map, 16.0 + n as f64 * 1.7, secs, 384, |_, _| e);
                    let mut cv = Canvas::new(384, 216);
                    shot(&world, &bands, sky).draw(&mut cv, &mut None);
                    cv
                };
                let cv = draw(1.0);
                assert!(cv.px.iter().all(|p| p.a() == 255), "{e:?} : trou dans l'image");
                assert!(cv.px != draw(1.15).px);
                save(&cv, &format!("p{n}_{k}_{e:?}"));
            }
        }
    }

    /// D'un décor à l'autre : le sol, le paysage et le ciel changent en avançant, jamais d'un coup.
    #[test]
    fn a_new_place_comes_from_the_right() {
        let (map, bands) = (song(), levels());
        let mut last: Option<Canvas> = None;
        let mut most = 0.0f32;
        for k in 0..60 {
            let secs = 2.0 + f64::from(k) / 10.0;
            let to = |t: f64, s: f32| if t + f64::from(s) > 6.0 { Env::City } else { Env::Meadow };
            let world = play(&map, 10.0, secs, 384, to);
            let mut cv = Canvas::new(384, 216);
            shot(&world, &bands, Sky::default()).draw(&mut cv, &mut None);
            if let Some(l) = &last {
                // Le ciel, en haut : peu de points changent d'une image à la suivante.
                let top = 384 * 14;
                let far = |a: &Color32, b: &Color32| (0..3).any(|i| a[i].abs_diff(b[i]) > 40);
                let moved = cv.px[..top].iter().zip(&l.px[..top]).filter(|(a, b)| far(a, b)).count();
                most = most.max(moved as f32 / top as f32);
            }
            if k % 12 == 0 {
                save(&cv, &format!("t{k:02}"));
            }
            last = Some(cv);
        }
        assert!(most < 0.2, "{most} du ciel change en un dixième de seconde");
        let end =
            play(&map, 10.0, 11.0, 384, |t, s| if t + f64::from(s) > 6.0 { Env::City } else { Env::Meadow });
        assert!(end.cells().all(|(_, c)| c.env == Env::City));
    }

    /// Décor changé sans arrêt : chaque paysage reste au-dessus de son sol.
    #[test]
    fn many_places_at_once_keep_their_own_backdrop() {
        let (map, bands) = (song(), levels());
        let turns = [Env::Snow, Env::Desert, Env::City, Env::Beach];
        let world = play(&map, 10.0, 9.0, 384, |t, _| turns[t as usize % 4]);
        let s = shot(&world, &bands, Sky::default());
        let left = world.scroll().round() as i64 - i64::from(s.hero_x(384));
        let places = s.places(left, 384);
        assert!(places.len() >= 3, "{places:?}");
        assert!(places.windows(2).all(|p| p[0].1 < p[1].1 && p[0].0 != p[1].0));
        let mut cv = Canvas::new(384, 216);
        s.draw(&mut cv, &mut None);
        save(&cv, "m");
    }

    #[test]
    fn a_country_keeps_its_look_until_it_is_left() {
        let mut p = Platform::default();
        let sky = |from, to, border| Sky { from, to, border, ..Sky::default() };
        let a = p.travel(&sky(Place::Country, Place::Country, -1.0), Among::MAX);
        assert_eq!(a[0], a[1]);
        let b = p.travel(&sky(Place::Country, Place::City, 14.0), Among::MAX);
        assert_eq!((b[0], b[1].1), (a[1], Env::City));
        assert_eq!(b, p.travel(&sky(Place::Country, Place::City, -9.0), Among::MAX));
        let d = p.travel(&sky(Place::City, Place::Paradise, 14.0), Among::MAX);
        assert_eq!(d[0], b[1]);
        // Chaque décor finit par servir.
        let all: Vec<Env> = Place::ALL.into_iter().flat_map(|p| (0..3).map(move |i| Env::of(p, i))).collect();
        assert!(Env::ALL.iter().all(|e| all.contains(e)));
    }

    #[test]
    fn an_image_costs_little() {
        let (map, bands) = (song(), [0.5; 64]);
        let mut cv = Canvas::new(516, 216);
        let rain = Sky { hour: 0.8, cloud: 1.0, rain: 1.0, ..Sky::default() };
        // Seul, puis pendant le passage d'un décor à l'autre.
        for (name, two) in [("un décor", false), ("deux décors", true)] {
            let mut other = None;
            let mut worst = 0.0f32;
            for (i, e) in Env::ALL.into_iter().enumerate() {
                let next = if two { Env::ALL[(i + 1) % 10] } else { e };
                let world = play(&map, 20.0, 3.0, 516, |t, s| if t + f64::from(s) > 3.5 { next } else { e });
                let at = std::time::Instant::now();
                for _ in 0..20 {
                    shot(&world, &bands, rain).draw(&mut cv, &mut other);
                }
                let each = at.elapsed().as_secs_f32() * 50.0;
                worst = worst.max(each);
            }
            println!("{name} : {worst:.2} ms par image au plus");
            assert!(cfg!(debug_assertions) || worst < 6.0, "{worst} ms");
        }
    }
}
