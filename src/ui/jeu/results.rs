//! Fin d'une partie : score, détail et classement du titre.

use super::{Board, Next, Round, card, thousands};
use crate::app::App;
use crate::fonts::{bold, icon, icons};
use crate::widgets::{dim, primary};
use egui::{RichText, Ui, vec2};
use m36_jeux::glide::Rules;
use m36_jeux::{Best, Sheet};

pub fn stars(n: u8) -> String {
    (0..5).map(|i| if i < n { icon::STAR } else { icon::STAR_EMPTY }).collect()
}

fn percent(v: f32) -> String {
    format!("{:.1} %", v * 100.0).replace('.', ",")
}

/// Détail d'une partie, selon le jeu.
fn rows(board: &Board, s: &Sheet) -> Vec<(&'static str, String)> {
    let [perfect, good, fair, miss] = s.counts;
    let streak = ("Plus longue série", s.longest.to_string());
    match board {
        Board::Glide(g) => {
            let y = g.run.tally;
            if g.run.rules == Rules::Avoid {
                return vec![
                    ("Rangées passées", y.passed.to_string()),
                    ("Blocs frôlés", y.close.to_string()),
                    streak,
                    ("Chocs", y.shocks.to_string()),
                    ("Sans un choc, +25 %", if y.clean { "oui" } else { "non" }.into()),
                ];
            }
            let mut rows = vec![
                ("Blocs pris", y.taken.to_string()),
                ("Blocs assortis", y.cleared.to_string()),
                ("Plus grand groupe", y.largest.to_string()),
                streak,
                ("Colonnes débordées", y.spills.to_string()),
                ("Fin nette, +25 %", if y.clean { "oui" } else { "non" }.into()),
            ];
            if g.run.rules == Rules::Mono {
                rows.push(("Gris touchés", y.greys.to_string()));
                rows.push(("Blocs manqués", y.missed.to_string()));
            }
            if g.run.rules.power() {
                rows.push(("Pouvoirs employés", y.powers.to_string()));
            }
            rows
        }
        Board::Lanes(r) => vec![
            ("Notes jouées", format!("{} sur {}", perfect + good, r.chart.notes.len())),
            ("Dont un peu à côté", good.to_string()),
            ("Réussite", percent(s.accuracy())),
            streak,
            ("Fausses notes", r.tally.wrong.to_string()),
            ("Notes liées sans gratter", r.tally.links.to_string()),
            ("Suites d'étoiles", r.tally.phrases.to_string()),
            ("Énergies déclenchées", r.tally.powers.to_string()),
        ],
        Board::Catch(_) => vec![
            ("Fruits attrapés", perfect.to_string()),
            ("Fruits manqués", miss.to_string()),
            ("Précision", percent(s.accuracy())),
            streak,
        ],
        Board::Aim(_) | Board::Drum(_) => vec![
            ("Précision", percent(s.accuracy())),
            streak,
            ("Parfait", perfect.to_string()),
            ("Bien", good.to_string()),
            ("Juste", fair.to_string()),
            ("Raté", miss.to_string()),
        ],
    }
}

/// Les cinq meilleurs résultats du titre ; `mine` : la place de cette partie.
fn board(ui: &mut Ui, list: &[Best], mine: Option<usize>) {
    egui::Grid::new("classement").num_columns(4).spacing([18.0, 4.0]).show(ui, |ui| {
        for (i, b) in list.iter().enumerate() {
            let on = mine == Some(i + 1);
            let text = |s: String| {
                let t = RichText::new(s);
                if on { t.strong() } else { t }
            };
            ui.label(text(format!("{}.", i + 1)));
            ui.label(text(thousands(b.score)));
            ui.label(text(percent(b.accuracy)));
            ui.label(RichText::new(stars(b.stars)).font(icons(12.0)));
            ui.end_row();
        }
    });
}

impl App {
    pub(super) fn game_results(&mut self, ui: &mut Ui, r: &Round, place: Option<usize>) -> Option<Next> {
        let t = self.theme.clone();
        let nav = self.nav(ui);
        let s = r.board.sheet();
        let mut next = None;
        card(ui, &t, 460.0, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(&r.title).font(bold(20.0)));
                let name = r.board.game().name();
                dim(ui, &t, format!("{name} — {} — {}", r.label, r.level.name()));
                ui.add_space(6.0);
                if s.lost {
                    let far = (r.last / (self.state.duration * 1000.0).max(1.0)).clamp(0.0, 1.0);
                    ui.label(RichText::new("Partie perdue").color(t.accent).font(bold(24.0)));
                    dim(ui, &t, format!("Arrêt à {:.0} % du morceau.", far * 100.0));
                } else {
                    ui.label(RichText::new(stars(s.stars())).font(icons(30.0)).color(t.secondary));
                }
                ui.label(RichText::new(thousands(s.score)).font(bold(40.0)));
                match place {
                    _ if r.demo => {
                        dim(ui, &t, "Démonstration : ce score n'est pas gardé.");
                    }
                    _ if !r.ranked => {
                        dim(ui, &t, "Partie sans échec : ce score n'est pas classé.");
                    }
                    Some(1) => {
                        ui.label(RichText::new("Nouveau record").color(t.accent).font(bold(16.0)));
                    }
                    _ => {}
                }
                ui.add_space(8.0);
            });
            egui::Grid::new("resultats").num_columns(2).spacing([40.0, 5.0]).show(ui, |ui| {
                for (name, value) in rows(&r.board, s) {
                    ui.label(name);
                    ui.label(RichText::new(value).strong());
                    ui.end_row();
                }
            });
            let list = self.arcade.best.1.get(&r.kind).cloned().unwrap_or_default();
            if !list.is_empty() {
                ui.add_space(8.0);
                dim(ui, &t, "Classement de ce titre");
                board(ui, &list, place.filter(|_| r.ranked));
            }
            // Un écart constant vient du matériel, pas du joueur.
            let drift = s.drift() / r.mods.speed();
            let judged = s.counts[..3].iter().sum::<u32>() >= 20 && !matches!(r.board, Board::Catch(_));
            if !r.demo && judged && drift.abs() > 22.0 {
                ui.add_space(6.0);
                let side = if drift > 0.0 { "en retard" } else { "en avance" };
                let far = drift.abs();
                let text = format!(
                    "Vos gestes arrivent en moyenne {far:.0} ms {side}. Un calage du son peut aider."
                );
                dim(ui, &t, text);
                if ui.button("Corriger cet écart").clicked() {
                    let mut d = self.delays();
                    d[0] = (d[0] + drift).clamp(-60.0, 600.0);
                    self.config.games.delays.insert(self.arcade.device.clone(), d);
                    self.info(format!("Calage du son : {:.0} ms", d[0]));
                }
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
                if primary(ui, &t, "Rejouer").clicked() || nav.ok {
                    let same = self.state.track.as_ref().is_some_and(|x| x.id == r.track);
                    if same {
                        next = self.new_round(r.map.clone(), r.demo);
                    } else {
                        // Le titre suivant a commencé : on joue le nouveau.
                        next = Some(Next::Menu);
                    }
                }
                if ui.button("Menu des jeux").clicked() {
                    next = Some(Next::Menu);
                }
                if ui.button("Quitter").clicked() || nav.back {
                    next = Some(Next::Menu);
                    self.back();
                }
            });
        });
        next
    }
}
