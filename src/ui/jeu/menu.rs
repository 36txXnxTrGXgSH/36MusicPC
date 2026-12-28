//! Menu des jeux : choix du jeu, du niveau et des options, puis règles.

use super::{MENU, Next, WIDE_MENU, card, card_at, glide, keys, kind, thousands};
use crate::app::App;
use crate::fonts::bold;
use crate::theme::{Theme, mix};
use crate::widgets::{dim, primary};
use egui::{Align2, FontId, RichText, Sense, Stroke, Ui, vec2};
use m36_core::config::GamesConfig;
use m36_jeux::aim::Style;
use m36_jeux::tune::Mod;
use m36_jeux::{Best, Game, Level};

impl App {
    pub(super) fn game_menu(&mut self, ui: &mut Ui) -> Option<Next> {
        let t = self.theme.clone();
        let nav = self.nav(ui);
        if nav.back {
            let ctx = ui.ctx().clone();
            if self.fullscreen {
                self.set_fullscreen(&ctx, false)
            } else {
                self.back()
            }
            return None;
        }
        let g = &mut self.config.games;
        if nav.x != 0 {
            g.game = Game::ALL[(g.game as i32 + nav.x).clamp(0, 2) as usize];
        }
        g.level = Level::ALL[(g.level as i32 + nav.y).clamp(0, 3) as usize];
        let track = self.state.track.clone();
        let map = self.vue.map.clone();
        if let Some(m) = &map {
            self.load_best(m.seed);
        }
        let mut next = None;
        let side =
            self.config.games.game == Game::Glide && map.is_some() && ui.max_rect().width() > WIDE_MENU;
        card_at(ui, &t, MENU, side, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Jeux").font(bold(24.0)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Fermer").on_hover_text("J ou Échap").clicked() {
                        self.back();
                    }
                });
            });
            match &track {
                Some(tr) => dim(ui, &t, format!("{} — {}", tr.title, tr.artist)),
                None => dim(ui, &t, "Lancez d'abord un titre de votre bibliothèque."),
            };
            ui.add_space(10.0);
            // Une petite fenêtre resserre les cases plutôt que de les couper.
            let gap = ui.spacing().item_spacing.x;
            let part = |ui: &Ui, n: f32| (ui.available_width() - gap * (n - 1.0)) / n;
            let third = part(ui, 3.0);
            ui.horizontal(|ui| {
                for (g, text) in [
                    (Game::Lanes, "Un manche de guitare, un public à garder. Jouez les notes."),
                    (Game::Aim, "Cercles, tambour ou récolte : le bon geste au bon moment."),
                    (Game::Glide, "Une route née du morceau. Assortissez les blocs, ou esquivez-les."),
                ] {
                    if choice(ui, &t, third, [g.name(), text], self.config.games.game == g).clicked() {
                        self.config.games.game = g;
                    }
                }
            });
            ui.add_space(8.0);
            let game = self.config.games.game;
            let quarter = part(ui, 4.0);
            ui.horizontal(|ui| {
                for l in Level::ALL {
                    let list = self.arcade.best.1.get(&kind(&self.config.games, l));
                    let best = list.and_then(|b| b.first()).copied();
                    let best = best.filter(|_| map.is_some());
                    if level_button(ui, &t, quarter, l, best, self.config.games.level == l).clicked() {
                        self.config.games.level = l;
                    }
                }
            });
            ui.add_space(10.0);
            match game {
                Game::Lanes => self.lanes_options(ui),
                Game::Aim => self.aim_options(ui),
                Game::Glide => self.glide_options(ui),
            }
            ui.add_space(8.0);
            dim(ui, &t, commands(&self.config.games));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                match &map {
                    Some(m) => {
                        let go = primary(ui, &t, "Jouer").clicked() || nav.ok;
                        let demo = ui.button("Démonstration").clicked();
                        if go || demo {
                            next = self.new_round(m.clone(), demo);
                        }
                    }
                    None if track.as_ref().is_some_and(|x| self.vue.maps.settled(x.id)) => {
                        dim(ui, &t, "Ce titre ne peut pas être analysé : choisissez-en un autre.");
                    }
                    None if track.is_some() => {
                        ui.spinner();
                        dim(ui, &t, "Analyse du morceau…");
                    }
                    None => {}
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let set = self.config.games.delays.get(&self.arcade.device);
                    let text = set.map_or("Caler le son…".into(), |d| format!("Calage : {:.0} ms", d[0]));
                    let help = "À faire une fois par casque ou enceinte, surtout en Bluetooth : \
                                le jeu saura quand vous entendez vraiment chaque note.";
                    if ui.button(text).on_hover_text(help).clicked() {
                        next = Some(Next::Delay);
                    }
                    if ui.button("Touches…").on_hover_text("Choisir les touches de chaque jeu").clicked() {
                        next = Some(Next::Keys(keys::Set::of(&self.config.games)));
                    }
                    if ui.button("Règles").on_hover_text("Comment jouer, et ce qui rapporte").clicked() {
                        next = Some(Next::Help);
                    }
                });
            });
            ui.add_space(8.0);
            let narrow = ui.available_width() < 500.0;
            let rolls = game != Game::Aim || self.config.games.style == Style::Drum;
            let speed = |ui: &mut Ui, v: &mut f32| {
                ui.label("Défilement");
                ui.spacing_mut().slider_width = 90.0;
                let most = if game == Game::Glide { 1.8 } else { 3.0 };
                ui.add(egui::Slider::new(v, 0.6..=most).step_by(0.1).fixed_decimals(1)).on_hover_text(
                    "La vitesse suit déjà le tempo et le nombre de notes. Plus vite : les notes sont \
                     plus espacées, donc plus faciles à distinguer dans un passage chargé.",
                );
            };
            ui.horizontal(|ui| {
                let g = &mut self.config.games;
                ui.checkbox(&mut g.sounds, "Sons du jeu");
                ui.checkbox(&mut g.effects, "Éclats et secousses");
                if rolls && !narrow {
                    speed(ui, &mut g.speed);
                }
            });
            if rolls && narrow {
                ui.horizontal(|ui| speed(ui, &mut self.config.games.speed));
            }
        });
        next
    }

    /// Façon de jouer à « Pistes ».
    fn lanes_options(&mut self, ui: &mut Ui) {
        let g = &mut self.config.games;
        egui::Grid::new("pistes").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
            ui.label("Façon de jouer");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut g.direct, false, "Guitare").on_hover_text(
                    "Tenez les frettes, puis grattez. Les notes liées se jouent sans gratter.",
                );
                ui.selectable_value(&mut g.direct, true, "Direct").on_hover_text(
                    "Une touche par piste, sans gratter. Doigts et souris jouent toujours ainsi.",
                );
            });
            ui.end_row();
            ui.label("Défi");
            ui.checkbox(&mut g.safe, "Sans échec")
                .on_hover_text("Le public peut partir : le morceau continue. Le score n'est pas classé.");
            ui.end_row();
        });
    }

    /// Façon de jouer à « Cibles » et modificateurs.
    fn aim_options(&mut self, ui: &mut Ui) {
        let t = self.theme.clone();
        let g = &mut self.config.games;
        egui::Grid::new("cibles").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
            ui.label("Façon de jouer");
            ui.horizontal(|ui| {
                for s in Style::ALL {
                    ui.selectable_value(&mut g.style, s, s.name()).on_hover_text(s.text());
                }
            });
            ui.end_row();
            ui.label("Modificateurs");
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                for row in Mod::ALL.chunks(4) {
                    ui.horizontal(|ui| {
                        for m in row {
                            let factor = m.factor().to_string().replace('.', ",");
                            let text = format!("{} Score × {factor}.", m.text());
                            if ui.selectable_label(g.mods.has(*m), m.name()).on_hover_text(text).clicked() {
                                g.mods.toggle(*m);
                            }
                        }
                        let factor = g.mods.factor();
                        if row.len() < 4 && (factor - 1.0).abs() > 0.001 {
                            dim(ui, &t, format!("Score × {factor:.2}").replace('.', ","));
                        }
                    });
                }
            });
            ui.end_row();
            if g.style == Style::Circles {
                ui.label("Glissés");
                ui.checkbox(&mut g.strict, "Tête jugée comme un cercle").on_hover_text(
                    "Sinon, toucher la tête à peu près à temps suffit pour garder toute la valeur du glissé.",
                );
                ui.end_row();
            }
        });
    }

    /// Règles du jeu choisi.
    pub(super) fn game_help(&mut self, ui: &mut Ui) -> Option<Next> {
        let t = self.theme.clone();
        let nav = self.nav(ui);
        let game = self.config.games.game;
        let mut next = (nav.ok || nav.back).then_some(Next::Menu);
        card(ui, &t, 620.0, |ui| {
            ui.label(RichText::new(format!("{} : les règles", game.name())).font(bold(22.0)));
            ui.add_space(6.0);
            let tall = ui.ctx().content_rect().height() - 220.0;
            egui::ScrollArea::vertical().max_height(tall).show(ui, |ui| {
                for (title, text) in rules(game) {
                    ui.label(RichText::new(*title).font(bold(15.0)));
                    ui.label(*text);
                    ui.add_space(8.0);
                }
                ui.label(RichText::new("Commandes").font(bold(15.0)));
                ui.label(commands(&self.config.games));
            });
            ui.add_space(10.0);
            if primary(ui, &t, "Compris").clicked() {
                next = Some(Next::Menu);
            }
        });
        next
    }
}

fn commands(g: &GamesConfig) -> String {
    let keys = keys::bound(&g.keys, keys::Set::of(g));
    let n = |i: usize| keys.get(i).map_or("", |k| k.1.as_str());
    let list = |r: std::ops::Range<usize>| r.map(n).collect::<Vec<_>>().join(", ");
    match (g.game, g.style) {
        (Game::Lanes, _) => {
            let lanes = m36_jeux::lanes::lanes(g.level);
            if g.direct {
                let (star, bar) = (n(lanes), n(lanes + 1));
                format!("Pistes : {}. Énergie d'étoile : {star}. Vibrato : {bar}.", list(0..lanes))
            } else {
                let (star, bar) = (n(8), n(9));
                let strum = list(keys::STRUM);
                format!("Frettes : {}. Gratter : {strum}. Énergie : {star}. Vibrato : {bar}.", list(0..lanes))
            }
        }
        (Game::Aim, Style::Circles) => {
            format!("Souris, doigt ou manette pour viser. Clic, ou touches {} pour toucher.", list(0..5))
        }
        (Game::Aim, Style::Drum) => {
            format!("Centre : {} ou {}. Bord : {} ou {}. Doigts et souris aussi.", n(1), n(2), n(0), n(3))
        }
        (Game::Aim, Style::Catch) => {
            format!("{} et {} pour bouger, {} pour l'élan. Souris et doigt aussi.", n(0), n(1), n(2))
        }
        (Game::Glide, _) => glide::commands(g),
    }
}

/// Règles, en paragraphes courts.
fn rules(game: Game) -> &'static [(&'static str, &'static str)] {
    match game {
        Game::Lanes => &[
            (
                "Jouer une note",
                "À la guitare, tenez la frette de la bonne couleur et grattez quand la note passe sur la ligne. \
                 Un accord se joue frettes tenues ensemble. Une note longue se tient jusqu'au bout. \
                 À un dixième de seconde près, la note est parfaite ; un peu plus tôt ou plus tard, \
                 elle compte encore, pour 30 points au lieu de 50.",
            ),
            (
                "Notes liées",
                "Entièrement lumineuses, sans cœur noir : après une note réussie, la bonne frette suffit, \
                 même un peu en avance. Une fausse note ou une note ratée oblige à gratter de nouveau.",
            ),
            (
                "Série",
                "Toutes les dix notes, le multiplicateur monte, jusqu'à × 4. Une note ratée ou grattée dans \
                 le vide le ramène à × 1.",
            ),
            (
                "Énergie d'étoile",
                "Réussir une suite entière de notes en étoile remplit un quart de la jauge ; le vibrato sur \
                 une note longue en étoile en ajoute. À partir de la moitié, déclenchez-la : le \
                 multiplicateur double, jusqu'à × 8, et le public revient deux fois plus vite.",
            ),
            (
                "Le public",
                "L'aiguille à droite monte avec les notes réussies et baisse avec les ratées. Dans le rouge \
                 jusqu'au bout, le morceau s'arrête et la partie est perdue.",
            ),
        ],
        Game::Aim => &[
            (
                "Cercles",
                "Touchez chaque cercle quand l'anneau se referme. Parfait vaut 300, Bien 100, Juste 50. \
                 Un glissé se touche à la tête puis se suit sans lâcher ; une flèche renvoie la bille. \
                 Une roue se tourne en tenant un bouton : au-delà du plein, chaque tour rapporte 1 000.",
            ),
            (
                "Tambour et Récolte",
                "Tambour : rouge au centre, bleu sur le bord ; une grosse note frappée deux fois vaut double. \
                 Récolte : chaque fruit attrapé vaut 300 ; les bananes sont en prime.",
            ),
            (
                "Santé",
                "La barre du haut baisse sans arrêt. Les Parfaits la remontent, les ratés la font chuter. \
                 Vide, la partie est perdue. Une suite de cercles entière en Parfait soigne davantage.",
            ),
            (
                "Score",
                "Chaque objet rapporte d'autant plus que la série est longue. Un raté ou un glissé lâché la \
                 ramène à zéro. Les modificateurs faciles réduisent le score, les difficiles l'augmentent.",
            ),
            (
                "Moments forts",
                "Au refrain, l'image s'anime. Rien ne change dans les règles, sauf au Tambour où les notes \
                 rapportent un cinquième de plus.",
            ),
        ],
        Game::Glide => &[
            (
                "La route",
                "Elle monte et ralentit quand la musique est calme, plonge et accélère quand elle est \
                 intense. Le tempo donne l'allure de départ. Un son fort donne un bloc de couleur chaude.",
            ),
            (
                "Assortir",
                "Les blocs pris tombent dans une grille de trois colonnes sur sept. Trois blocs voisins de \
                 même couleur disparaissent. Les grands groupes et les couleurs chaudes rapportent \
                 beaucoup plus. Un bloc manqué ne coûte rien.",
            ),
            (
                "Débordement",
                "Une colonne trop pleine se vide sans rien rapporter, et le véhicule reste bloqué trois \
                 secondes. En mode fer, la partie s'arrête là.",
            ),
            (
                "Esquive",
                "Rien à ramasser : évitez tous les blocs. Chaque rangée passée rapporte, davantage quand la \
                 série est longue ; un bloc frôlé au dernier moment ajoute une prime. Un choc coûte un des \
                 trois boucliers, et trente rangées de suite en rendent un. Sans bouclier, le choc suivant \
                 termine la partie ; en mode fer, le premier suffit.",
            ),
            (
                "Véhicules à pouvoir",
                "Mono : une seule couleur, et des gris à éviter. Porteur : met des blocs de côté. \
                 Gomme : efface une couleur. Mélangeur : rebat la grille. Gomme et Mélangeur regagnent \
                 un pouvoir tous les quatorze blocs.",
            ),
            (
                "Fin nette",
                "Une grille vide à la fin du morceau, ou une Esquive sans un choc, ajoute 25 % au score.",
            ),
        ],
    }
}

fn choice(ui: &mut Ui, t: &Theme, width: f32, [name, text]: [&str; 2], on: bool) -> egui::Response {
    let (rect, r) =
        ui.allocate_exact_size(vec2(width, if width < 240.0 { 96.0 } else { 78.0 }), Sense::click());
    let fill = if on { t.selected() } else { mix(t.surface, t.text, if r.hovered() { 0.10 } else { 0.05 }) };
    ui.painter().rect_filled(rect, t.corner(), fill);
    if on || r.has_focus() {
        let edge = Stroke::new(2.0, if on { t.primary } else { t.text });
        ui.painter().rect_stroke(rect, t.corner(), edge, egui::StrokeKind::Inside);
    }
    let inner = egui::UiBuilder::new().max_rect(rect.shrink2(vec2(14.0, 10.0)));
    let mut child = ui.new_child(inner.layout(egui::Layout::top_down(egui::Align::Min)));
    child.add(egui::Label::new(RichText::new(name).font(bold(17.0)).color(t.text)).selectable(false));
    child.add(egui::Label::new(RichText::new(text).size(12.5).color(t.text_dim)).selectable(false).wrap());
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, name));
    r
}

fn level_button(
    ui: &mut Ui,
    t: &Theme,
    width: f32,
    l: Level,
    best: Option<Best>,
    on: bool,
) -> egui::Response {
    let sub = best
        .map_or("pas de score".into(), |b| format!("{} · {:.0} %", thousands(b.score), b.accuracy * 100.0));
    let (rect, r) = ui.allocate_exact_size(vec2(width, 46.0), Sense::click());
    let fill = if on { t.primary } else { mix(t.surface, t.text, if r.hovered() { 0.12 } else { 0.06 }) };
    let color = if on { t.on(t.primary) } else { t.text };
    let p = ui.painter();
    p.rect_filled(rect, t.corner(), fill);
    if r.has_focus() {
        p.rect_stroke(rect, t.corner(), Stroke::new(2.0, t.text), egui::StrokeKind::Inside);
    }
    let c = rect.center();
    p.text(c - vec2(0.0, 8.0), Align2::CENTER_CENTER, l.name(), bold(14.0), color);
    let small = FontId::proportional(11.5);
    p.text(c + vec2(0.0, 11.0), Align2::CENTER_CENTER, &sub, small, color.gamma_multiply(0.8));
    r.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, format!("{} {sub}", l.name()))
    });
    match best {
        Some(b) => r.on_hover_text(format!("Record : {} étoiles, {} notes à la suite", b.stars, b.longest)),
        None => r,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_names_its_keys() {
        let mut g = GamesConfig::default();
        for (game, style, direct) in [
            (Game::Lanes, Style::Circles, false),
            (Game::Lanes, Style::Circles, true),
            (Game::Aim, Style::Circles, false),
            (Game::Aim, Style::Drum, false),
            (Game::Aim, Style::Catch, false),
            (Game::Glide, Style::Circles, false),
        ] {
            (g.game, g.style, g.direct) = (game, style, direct);
            let text = commands(&g);
            assert!(text.contains(['F', 'S']) || text.contains("Gauche"), "{text}");
            assert!(!text.contains(" ,") && !text.contains(": ."), "{text}");
            assert!(rules(game).len() >= 4);
        }
    }
}
