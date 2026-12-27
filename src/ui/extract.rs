//! Ligne de temps avec forme d'onde, boucle A→B et enregistrement de l'extrait.

use crate::app::App;
use crate::help;
use crate::theme::{Controls, Theme, mix};
use crate::widgets::{dim, primary, section};
use egui::{Align2, Color32, Key, Rect, Response, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};
use m36_analyse::TrackMap;
use m36_core::audio::export::{self, Fidelity, Request, SHORTEST, Span, Target};
use m36_core::playback::{Command, PlaybackController};
use m36_visuals::clock;
use std::path::PathBuf;

/// Ce que montre une ligne de temps.
pub struct Timeline<'a> {
    pub map: Option<&'a TrackMap>,
    pub position: f64,
    pub duration: f64,
    pub range: Option<(f64, f64)>,
    /// Partie visible, en secondes.
    pub window: (f64, f64),
    pub snap: bool,
    /// Distance, en points, à laquelle un repère s'attrape.
    pub grip: f32,
    /// Graduations des temps, si la place suffit.
    pub beats: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Picked {
    Seek(f64),
    Range(f64, f64),
}

/// Temps le plus proche si `snap` et si le rythme est sûr, dans la limite de `reach` secondes.
pub fn snapped(map: Option<&TrackMap>, snap: bool, secs: f64, reach: f64) -> f64 {
    map.filter(|m| snap && m.on_beat())
        .and_then(|m| m.nearest_beat(secs))
        .filter(|b| (b - secs).abs() <= reach)
        .unwrap_or(secs)
}

/// Dessine la ligne de temps dans `rect` et traite les gestes : déplacement, repères, clavier.
pub fn timeline(
    ui: &Ui,
    t: &Theme,
    rect: Rect,
    id: egui::Id,
    l: &Timeline<'_>,
) -> (Response, Option<Picked>) {
    let mut r = ui.interact(rect, id, Sense::click_and_drag());
    let (from, to) = l.window;
    let span = (to - from).max(0.001);
    let area = rect.shrink2(vec2(6.0, 0.0));
    let x_of = |s: f64| area.left() + ((s - from) / span) as f32 * area.width();
    let secs_of = |x: f32| (from + f64::from((x - area.left()) / area.width()) * span).clamp(0.0, l.duration);
    let known = l.duration > 0.0;
    let mut picked = None;

    // Repère saisi au début du geste ; gardé jusqu'à la fin.
    let grab = id.with("repere");
    let near = |p: egui::Pos2| {
        let (a, b) = l.range?;
        let (da, db) = ((p.x - x_of(a)).abs(), (p.x - x_of(b)).abs());
        (da.min(db) <= l.grip).then_some(db < da || (da == db && p.x > x_of(b)))
    };
    if r.drag_started() {
        let from = ui.input(|i| i.pointer.press_origin()).or(r.interact_pointer_pos());
        ui.data_mut(|d| d.insert_temp(grab, from.and_then(near)));
    }
    let held = if r.dragged() { ui.data(|d| d.get_temp::<Option<bool>>(grab)).flatten() } else { None };
    if known && let Some(p) = r.interact_pointer_pos() {
        match (held, l.range) {
            (Some(second), Some((a, b))) => {
                let free = ui.input(|i| i.modifiers.alt);
                let reach = f64::from(l.grip / area.width()) * span;
                let s = snapped(l.map, l.snap && !free, secs_of(p.x), reach);
                picked = Some(if second {
                    Picked::Range(a, s.max(a + SHORTEST).min(l.duration))
                } else {
                    Picked::Range(s.min(b - SHORTEST).max(0.0), b)
                });
            }
            _ if r.dragged() || r.clicked() => picked = Some(Picked::Seek(secs_of(p.x))),
            _ => {}
        }
    }
    if r.has_focus() && known {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                r.id,
                egui::EventFilter { horizontal_arrows: true, ..Default::default() },
            );
        });
        let step = ui.input(|i| i.num_presses(Key::ArrowRight) as f64 - i.num_presses(Key::ArrowLeft) as f64);
        if step != 0.0 {
            picked = Some(Picked::Seek((l.position + step * l.duration * 0.02).clamp(0.0, l.duration)));
        }
    }

    let range = match picked {
        Some(Picked::Range(a, b)) => Some((a, b)),
        _ => l.range,
    };
    let now = match picked {
        Some(Picked::Seek(s)) => s,
        _ => l.position,
    };
    let p = ui.painter().with_clip_rect(rect.expand(1.0));
    let mid = rect.center().y;
    let rest = mix(t.surface, t.text, 0.30);
    if let Some((a, b)) = range {
        let (a, b) = (x_of(a).max(area.left()), x_of(b).min(area.right()));
        if b > a {
            p.rect_filled(
                Rect::from_min_max(pos2(a, rect.top()), pos2(b, rect.bottom())),
                0.0,
                mix(t.surface, t.secondary, 0.22),
            );
        }
    }
    let wave = l.map.map(|m| m.wave.as_slice()).filter(|w| w.len() > 8);
    if let Some(w) = wave {
        let rate = f64::from(m36_analyse::map::WAVE_RATE);
        let power = |s: &[u8; 3]| f32::from(s[0]) * 0.5 + f32::from(s[1]) * 0.35 + f32::from(s[2]) * 0.15;
        let top = w.iter().map(power).fold(1.0, f32::max);
        let step = if t.controls == Controls::Flat { 4.0 } else { 3.0 };
        let n = (area.width() / step) as usize;
        for i in 0..n {
            let x = area.left() + (i as f32 + 0.5) * step;
            let (a, b) = (secs_of(x - step / 2.0), secs_of(x + step / 2.0));
            let (i, j) = ((a * rate) as usize, (b * rate).ceil() as usize);
            if i >= w.len() {
                break;
            }
            let h = w[i..j.clamp(i + 1, w.len())].iter().map(power).fold(0.0, f32::max) / top;
            let h = (h * rect.height() * 0.46).max(1.0);
            let color = if (a + b) / 2.0 <= now { t.primary } else { rest };
            p.rect_filled(Rect::from_center_size(pos2(x, mid), vec2(step - 1.0, h * 2.0)), 0.0, color);
        }
    } else {
        let track = Rect::from_center_size(area.center(), vec2(area.width(), 4.0));
        let radius = if t.controls == Controls::Flat { 0.0 } else { 2.0 };
        p.rect_filled(track, radius, mix(t.surface, t.text, 0.22));
        if known {
            let x = x_of(now).clamp(area.left(), area.right());
            p.rect_filled(Rect::from_min_max(track.min, pos2(x, track.bottom())), radius, t.primary);
        }
    }
    if let Some(m) = l.map.filter(|m| l.beats && m.on_beat())
        && span < f64::from(area.width()) / 5.0
    {
        for (i, b) in m.beats_ms.iter().enumerate() {
            let s = f64::from(*b) / 1000.0;
            if (from..=to).contains(&s) {
                let first = i % 4 == usize::from(m.downbeat % 4);
                let h = if first { 10.0 } else { 5.0 };
                p.vline(x_of(s), rect.bottom() - h..=rect.bottom(), Stroke::new(1.0, t.text_dim));
            }
        }
    }
    if let Some((a, b)) = range {
        for (s, name, side) in [(a, "A", Align2::LEFT_TOP), (b, "B", Align2::RIGHT_TOP)] {
            let x = x_of(s);
            p.vline(x, rect.y_range(), Stroke::new(2.0, t.secondary));
            let size = (rect.height() * 0.42).clamp(9.0, 14.0);
            let flag = side.anchor_size(pos2(x, rect.top()), vec2(size, size));
            p.rect_filled(flag, 0.0, t.secondary);
            p.text(
                flag.center(),
                Align2::CENTER_CENTER,
                name,
                egui::FontId::proportional(size * 0.85),
                t.on(t.secondary),
            );
        }
    }
    let active = r.hovered() || r.dragged() || r.has_focus();
    if known && (from..=to).contains(&now) {
        let x = x_of(now);
        if wave.is_some() {
            p.vline(x, rect.y_range(), Stroke::new(if active { 2.0 } else { 1.0 }, t.text));
        } else if active {
            p.circle_filled(
                pos2(x, mid),
                7.0,
                mix(t.primary, Color32::WHITE, if t.dark { 0.55 } else { 0.0 }),
            );
        }
    }
    if r.has_focus() {
        p.rect_stroke(rect, 2.0, Stroke::new(1.0, t.text), egui::StrokeKind::Inside);
    }
    if known && let Some(at) = r.hover_pos() {
        if near(at).is_some() || held.is_some() {
            ui.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        let s = match (held, range) {
            (Some(true), Some((_, b))) => b,
            (Some(false), Some((a, _))) => a,
            _ => secs_of(at.x),
        };
        r = r.on_hover_text_at_pointer(if held.is_some() { precise(s) } else { clock(s) });
    }
    if picked.is_some() {
        r.mark_changed();
    }
    r.widget_info(|| WidgetInfo::slider(true, l.position, "Position dans le titre"));
    (r, picked)
}

/// « 1:23,456 ».
fn precise(s: f64) -> String {
    let ms = (s.max(0.0) * 1000.0).round() as u64;
    format!("{}:{:02},{:03}", ms / 60_000, ms / 1000 % 60, ms % 1000)
}

/// Lit « 83,4 », « 1:23 » ou « 1:23,456 ».
fn parse(text: &str) -> Option<f64> {
    let text = text.trim().replace(',', ".");
    let mut total = 0.0;
    for part in text.split(':') {
        total = total * 60.0 + part.trim().parse::<f64>().ok().filter(|v| *v >= 0.0)?;
    }
    Some(total)
}

fn field(v: &mut f64, low: f64, high: f64) -> egui::DragValue<'_> {
    egui::DragValue::new(v)
        .range(low..=high)
        .speed(0.01)
        .custom_formatter(|v, _| precise(v))
        .custom_parser(parse)
}

/// Réglages de l'extrait à enregistrer.
#[derive(Default)]
pub struct ExtractForm {
    fade_in: f64,
    fade_out: f64,
    target: Target,
    folder: Option<PathBuf>,
}

impl ExtractForm {
    pub fn into(folder: &str) -> Self {
        Self { folder: Some(folder.into()), ..Default::default() }
    }
}

/// Avancement du dernier enregistrement.
#[derive(Default)]
pub struct Saving {
    busy: bool,
    done: Option<PathBuf>,
}

impl App {
    /// Agit sur ce que l'utilisateur a choisi dans une ligne de temps.
    pub fn apply(&mut self, picked: Option<Picked>) {
        match picked {
            Some(Picked::Seek(s)) => self.player.execute(Command::Seek(s)),
            Some(Picked::Range(a, b)) => self.set_loop(Some((a, b))),
            None => {}
        }
    }

    fn set_loop(&mut self, range: Option<(f64, f64)>) {
        self.player.execute(Command::SetLoop(range));
        self.extract.done = None;
    }

    /// Touches A et B : le repère se pose où en est la lecture, sur le temps le plus proche.
    pub fn mark_loop(&mut self, second: bool) {
        let s = self.state.clone();
        if s.duration <= 0.0 {
            return;
        }
        let map = self.vue.map.clone();
        let at = snapped(map.as_deref(), self.config.ui.loop_snap, self.place, 0.35).min(s.duration);
        let (a, b) = s.loop_range.unwrap_or((0.0, s.duration));
        let range = if second {
            (if at - a < SHORTEST { 0.0 } else { a }, at)
        } else {
            (at, if b - at < SHORTEST { s.duration } else { b })
        };
        if range.1 - range.0 < SHORTEST {
            self.hint("Ce passage est trop court pour une boucle");
            return;
        }
        self.set_loop(Some(range));
        self.hint(format!("Boucle de {} à {}", clock(range.0), clock(range.1)));
    }

    pub fn clear_loop(&mut self) {
        if self.state.loop_range.is_some() {
            self.set_loop(None);
            self.hint("Boucle retirée");
        }
    }

    /// Boucle de `bars` mesures à partir de la mesure en cours.
    fn loop_bars(&mut self, map: &TrackMap, bars: usize) {
        let first = usize::from(map.downbeat % 4);
        let now = map.beats_ms.partition_point(|b| f64::from(*b) / 1000.0 <= self.place + 0.05);
        let bar = now.saturating_sub(1 + first) / 4 * 4 + first;
        let at = |i: usize| map.beats_ms.get(i).map(|b| f64::from(*b) / 1000.0);
        let Some(a) = at(bar) else { return };
        let b = at(bar + bars * 4).unwrap_or(self.state.duration);
        if b - a >= SHORTEST {
            self.set_loop(Some((a, b)));
        }
    }

    pub fn loop_body(&mut self, ui: &mut Ui, t: &Theme, form: &mut ExtractForm) {
        let width = (ui.ctx().content_rect().width() - 60.0).min(520.0);
        ui.set_width(width);
        let s = self.state.clone();
        let Some(track) = s.track.clone().filter(|_| s.duration > 0.0) else {
            dim(ui, t, "Lancez un titre de votre bibliothèque pour y choisir un passage.");
            return;
        };
        let map = self.vue.map.clone();
        let (a, b) = s.loop_range.unwrap_or((0.0, s.duration));
        // Un peu de marge autour du passage, figée pendant qu'un repère est tenu.
        let id = ui.scope_id().with("loupe");
        let margin = ((b - a) * 0.2).max(1.0);
        let window = ((a - margin).max(0.0), (b + margin).min(s.duration));
        let window = if ui.ctx().is_being_dragged(id) {
            ui.data(|d| d.get_temp(id)).unwrap_or(window)
        } else {
            ui.data_mut(|d| d.insert_temp(id, window));
            window
        };
        let (rect, _) = ui.allocate_exact_size(vec2(width, 84.0), Sense::hover());
        ui.painter().rect_filled(rect, 2.0, mix(t.background, t.surface, 0.5));
        let line = Timeline {
            map: map.as_deref(),
            position: self.place,
            duration: s.duration,
            range: s.loop_range,
            window,
            snap: self.config.ui.loop_snap,
            grip: 9.0,
            beats: true,
        };
        let (_, picked) = timeline(ui, t, rect, id, &line);
        self.apply(picked);
        ui.horizontal(|ui| {
            dim(ui, t, clock(window.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                dim(ui, t, clock(window.1))
            });
        });

        let (mut x, mut y) = (a, b);
        ui.horizontal(|ui| {
            let l = ui.label("Début");
            ui.add(field(&mut x, 0.0, b - SHORTEST)).labelled_by(l.id);
            if ui.button("Ici").on_hover_text("Au point de lecture (A)").clicked() {
                self.mark_loop(false);
            }
            ui.add_space(12.0);
            let l = ui.label("Fin");
            ui.add(field(&mut y, a + SHORTEST, s.duration)).labelled_by(l.id);
            if ui.button("Ici").on_hover_text("Au point de lecture (B)").clicked() {
                self.mark_loop(true);
            }
            ui.add_space(12.0);
            if ui.add_enabled(s.loop_range.is_some(), egui::Button::new("Retirer")).clicked() {
                self.clear_loop();
            }
        });
        if (x, y) != (a, b) {
            self.set_loop(Some((x, y)));
        }
        let steady = map.as_ref().is_some_and(|m| m.on_beat());
        ui.horizontal(|ui| {
            ui.add_enabled_ui(steady, |ui| {
                let r = ui.checkbox(&mut self.config.ui.loop_snap, "Caler sur les temps");
                r.on_hover_text("Les repères se posent sur le temps le plus proche. Alt : placement libre.")
                    .on_disabled_hover_text(
                        "Le rythme de ce titre n'est pas assez régulier, ou pas encore analysé",
                    );
                ui.add_space(12.0);
                ui.label("Boucle de");
                for n in [1, 2, 4, 8] {
                    if ui.button(n.to_string()).clicked()
                        && let Some(m) = &map
                    {
                        self.loop_bars(m, n);
                    }
                }
                ui.label("mesures");
            });
        });
        dim(
            ui,
            t,
            match s.loop_range {
                Some((a, b)) => format!("{} répétées en boucle", length(b - a)),
                None => "Pas de boucle : posez les repères avec les touches A et B.".into(),
            },
        );

        section(ui, t, "Enregistrer l'extrait");
        let codec = &track.codec;
        egui::Grid::new("extrait").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
            help::label(ui, t, "Format", help::EXTRACT);
            egui::ComboBox::from_id_salt("format").selected_text(target_name(form.target, codec)).show_ui(
                ui,
                |ui| {
                    for x in [Target::Original, Target::Flac, Target::Wav] {
                        ui.selectable_value(&mut form.target, x, target_name(x, codec));
                    }
                },
            );
            ui.end_row();
            let most = ((b - a) / 2.0).min(10.0);
            for (name, v) in [("Fondu au début", &mut form.fade_in), ("Fondu à la fin", &mut form.fade_out)]
            {
                ui.label(name);
                *v = v.min(most);
                ui.add(egui::Slider::new(v, 0.0..=most).step_by(0.1).fixed_decimals(1).suffix(" s"));
                ui.end_row();
            }
        });
        let span = Span { start: a, end: b, fade_in: form.fade_in, fade_out: form.fade_out };
        let plan = export::plan(&track.path, codec, form.target, span.faded());
        let promise = match plan.fidelity {
            Fidelity::Exact => "Mêmes échantillons que l'original.",
            Fidelity::Copied => "Le son compressé est recopié tel quel, sans nouvel encodage.",
            Fidelity::Decoded => "Le son décodé est gardé sans autre perte.",
            Fidelity::Encoded => "Le son est encodé une seconde fois.",
        };
        dim(ui, t, promise);
        if let Some(n) = plan.note {
            dim(ui, t, n);
        }
        let folder = form.folder.clone().unwrap_or_else(|| self.library.paths.extracts());
        ui.add_space(4.0);
        dim(ui, t, format!("{}.{}", export::name(&track.title, &span), plan.extension));
        ui.horizontal(|ui| {
            if ui.button("Choisir le dossier…").clicked() {
                self.background(
                    || rfd::FileDialog::new().set_title("Où enregistrer l'extrait").pick_folder(),
                    |app, dir| {
                        if let (Some(d), Some(crate::dialogs::Dialog::Loop(f))) = (dir, &mut app.dialog) {
                            f.folder = Some(d);
                        }
                    },
                );
            }
            ui.add(
                egui::Label::new(egui::RichText::new(folder.display().to_string()).color(t.text_dim))
                    .truncate(),
            )
            .on_hover_text(folder.display().to_string());
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let busy = self.extract.busy;
            let go = ui.add_enabled_ui(!busy, |ui| primary(ui, t, "Enregistrer l'extrait")).inner;
            if go.clicked() {
                self.save_extract(Request {
                    source: track.path.clone(),
                    codec: codec.clone(),
                    bitrate: track.bitrate,
                    title: track.title.clone(),
                    span,
                    target: form.target,
                    folder: folder.clone(),
                });
            }
            if busy {
                ui.spinner();
            }
            if let Some(p) = &self.extract.done
                && ui.button("Montrer le fichier").clicked()
            {
                crate::classic::show_in_explorer(p);
            }
        });
    }

    fn save_extract(&mut self, r: Request) {
        self.extract = Saving { busy: true, done: None };
        self.background(
            move || export::export(&r),
            |app, r| {
                app.extract.busy = false;
                if let Some(r) = app.check(r) {
                    let name = r.path.file_name().unwrap_or_default().to_string_lossy();
                    app.info(format!("Extrait enregistré : {name}"));
                    app.extract.done = Some(r.path);
                }
            },
        );
    }
}

fn length(s: f64) -> String {
    if s < 60.0 { format!("{} secondes", format!("{s:.1}").replace('.', ",")) } else { clock(s) }
}

fn target_name(t: Target, codec: &str) -> String {
    match t {
        Target::Original if codec.is_empty() => "Celui du fichier".into(),
        Target::Original => format!("Celui du fichier ({codec})"),
        Target::Flac => "FLAC, sans perte".into(),
        Target::Wav => "WAV, sans compression".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_written_and_read_back() {
        for s in [0.0, 5.25, 83.456, 600.0, 3671.001] {
            assert!((parse(&precise(s)).unwrap() - s).abs() < 1e-6, "{}", precise(s));
        }
        assert_eq!(precise(83.4), "1:23,400");
        assert_eq!(
            (parse("83,5"), parse("1:02:03"), parse("a"), parse("-3")),
            (Some(83.5), Some(3723.0), None, None)
        );
    }

    #[test]
    fn markers_stick_to_close_beats_only() {
        let mut m =
            TrackMap { steady: 1.0, beats_ms: (0..40).map(|i| i * 500).collect(), ..Default::default() };
        assert_eq!(snapped(Some(&m), true, 2.1, 0.2), 2.0);
        assert_eq!(snapped(Some(&m), true, 2.24, 0.2), 2.24);
        assert_eq!(snapped(Some(&m), false, 2.1, 0.2), 2.1);
        m.steady = 0.0;
        assert_eq!(snapped(Some(&m), true, 2.1, 0.2), 2.1);
        assert_eq!(snapped(None, true, 2.1, 0.2), 2.1);
    }
}
