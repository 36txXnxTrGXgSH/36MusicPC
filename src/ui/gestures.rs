//! Essai des gestes (`--gestes`) : vrais événements de souris et de clavier, effet vérifié.
//! Les positions valent pour la fenêtre d'essai de 1360 × 820 points et la bibliothèque de démonstration.

use crate::app::App;
use crate::model::{GroupKind, View};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, pos2, vec2};
use m36_core::audio::scratch::Style;
use m36_core::config::{Mode, Pin};
use m36_core::playback::queue::Repeat;
use m36_core::playback::{Command, PlaybackController};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

type Check = fn(&App) -> bool;

/// Fichier déposé depuis l'Explorateur.
#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

struct Step {
    /// Préparation, avant les gestes ; rend les fichiers à déposer.
    before: fn(&mut App) -> Vec<PathBuf>,
    name: &'static str,
    frames: Vec<Vec<Event>>,
    check: Check,
}

pub struct Gestures {
    steps: VecDeque<Step>,
    frames: VecDeque<Vec<Event>>,
    current: Option<(&'static str, Check, Instant)>,
    failed: usize,
    passed: usize,
    modifiers: Modifiers,
    idle: u32,
    clock: f64,
}

const HUB: Pos2 = pos2(1036.0, 409.0);
/// Centre du disque quand le vinyle occupe la vue.
const RECORD: Pos2 = pos2(719.0, 359.0);

fn button(p: Pos2, pressed: bool, modifiers: Modifiers) -> Event {
    Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers }
}

fn click(x: f32, y: f32) -> Vec<Vec<Event>> {
    let p = pos2(x, y);
    let m = Modifiers::NONE;
    vec![vec![Event::PointerMoved(p)], vec![button(p, true, m)], vec![button(p, false, m)], vec![]]
}

fn right_click(x: f32, y: f32) -> Vec<Vec<Event>> {
    let p = pos2(x, y);
    let e = |pressed| Event::PointerButton {
        pos: p,
        button: PointerButton::Secondary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    vec![vec![Event::PointerMoved(p)], vec![e(true)], vec![e(false)], vec![], vec![]]
}

/// La souris passe sur un point et s'y arrête : un sous-menu s'ouvre.
fn hover(x: f32, y: f32) -> Vec<Vec<Event>> {
    let mut v: Vec<Vec<Event>> =
        (0..4).map(|i| vec![Event::PointerMoved(pos2(x - 6.0 + 2.0 * i as f32, y))]).collect();
    v.extend((0..24).map(|_| vec![]));
    v
}

/// Une touche d'un clavier français : son caractère, et la place qu'elle occupe.
fn physical(key: Key, place: Key) -> Vec<Vec<Event>> {
    let e = |pressed| Event::Key {
        key,
        physical_key: Some(place),
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    vec![vec![e(true)], vec![e(false)], vec![]]
}

fn drag(points: impl IntoIterator<Item = Pos2>) -> Vec<Vec<Event>> {
    let points: Vec<Pos2> = points.into_iter().collect();
    let (Some(first), Some(last)) = (points.first(), points.last()) else { return Vec::new() };
    let mut out = vec![vec![Event::PointerMoved(*first)], vec![button(*first, true, Modifiers::NONE)]];
    out.extend(points.iter().map(|p| vec![Event::PointerMoved(*p)]));
    out.push(vec![button(*last, false, Modifiers::NONE)]);
    out.push(vec![]);
    out
}

fn key(key: Key, modifiers: Modifiers) -> Vec<Vec<Event>> {
    let e = |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
    vec![vec![e(true)], vec![e(false)], vec![]]
}

fn held(key: Key, frames: usize) -> Vec<Vec<Event>> {
    let e =
        |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
    let mut v = vec![vec![e(true)]];
    v.extend((0..frames).map(|_| vec![]));
    v.push(vec![e(false)]);
    v
}

/// Images sans geste.
fn rest(frames: usize) -> Vec<Vec<Event>> {
    vec![vec![]; frames]
}

fn text(s: &str) -> Vec<Vec<Event>> {
    vec![vec![Event::Text(s.into())], vec![], vec![]]
}

fn turn(from: f32, to: f32) -> Vec<Vec<Event>> {
    drag((0..=30).map(|i| {
        let a = (from + (to - from) * i as f32 / 30.0).to_radians();
        HUB + vec2(a.cos(), a.sin()) * 170.0
    }))
}

fn title(a: &App) -> &str {
    a.state.track.as_ref().map_or("", |t| t.title.as_str())
}

impl Gestures {
    pub fn new() -> Self {
        let none = Modifiers::NONE;
        let ctrl = Modifiers::COMMAND | Modifiers::CTRL;
        let mut steps = VecDeque::new();
        let mut push = |name, before: fn(&mut App) -> Vec<PathBuf>, frames: Vec<Vec<Event>>, check: Check| {
            steps.push_back(Step { name, before, frames, check });
        };
        let nothing: fn(&mut App) -> Vec<PathBuf> = |_| Vec::new();
        push(
            "chargement des dossiers",
            |a| {
                a.start_scan(true);
                Vec::new()
            },
            vec![vec![]],
            |a| a.snapshot.tracks.len() == 60 && a.loading.since.is_none(),
        );
        push(
            "titre glissé sur la file vide",
            |a| {
                a.go(View::Tracks);
                a.panel_tab = crate::classic::PanelTab::Queue;
                a.player.execute(Command::ClearQueue);
                Vec::new()
            },
            drag((0..=20).map(|i| pos2(320.0 + i as f32 * 44.0, 179.0 - i as f32 * 3.0))),
            |a| a.player.queue().0.len() == 1 && a.state.playing && title(a) == "Tournesol",
        );
        push(
            "fichiers de l'Explorateur sur la file",
            |a| {
                let s = a.snapshot.clone();
                let mut files: Vec<PathBuf> = s.tracks.iter().take(2).map(|t| t.path.clone()).collect();
                // Une copie hors de la bibliothèque.
                let outside = a.library.paths.root().join("invité.flac");
                let _ = std::fs::copy(&files[0], &outside);
                files.push(outside);
                files
            },
            vec![vec![]],
            |a| {
                let q = a.player.queue().0;
                q.len() == 4 && q[3].track < 0 && a.snapshot.tracks.len() == 60
            },
        );
        push(
            "fichier de l'Explorateur : lecture",
            |a| {
                a.panel_tab = crate::classic::PanelTab::Visual;
                vec![a.library.paths.root().join("invité.flac")]
            },
            vec![vec![]],
            |a| {
                a.player.queue().0.len() == 1
                    && a.state.playing
                    && a.state.track.as_ref().is_some_and(|t| t.id < 0)
            },
        );
        push(
            "retour",
            |a| {
                a.go(View::Groups(GroupKind::Album));
                a.config.ui.visual = "diaporama".into();
                Vec::new()
            },
            vec![vec![]],
            |_| true,
        );
        let mut add = |name, frames: Vec<Vec<Event>>, check: Check| push(name, nothing, frames, check);
        add("barre latérale : Titres", click(60.0, 128.0), |a| a.view == View::Tracks);
        add("clic : sélection d'une ligne", click(320.0, 179.0), |a| a.list.selected.len() == 1);
        add("Entrée : lecture du titre choisi", key(Key::Enter, none), |a| {
            a.state.playing && title(a) == "Tournesol"
        });
        add("Ctrl+A : tout sélectionner", key(Key::A, ctrl), |a| a.list.selected.len() == 60);
        add("double-clic : lecture", [click(320.0, 315.0), click(320.0, 315.0)].concat(), |a| {
            title(a) == "Ligne claire"
        });
        add("Espace : pause", key(Key::Space, none), |a| !a.state.playing);
        add("bouton lecture", click(407.0, 792.0), |a| a.state.playing);
        add("bouton suivant", click(444.0, 792.0), |a| title(a) == "Horizon");
        add("bouton aléatoire", click(338.0, 792.0), |a| a.state.shuffle);
        add("bouton aléatoire, retour", click(338.0, 792.0), |a| !a.state.shuffle);
        add("bouton répétition", click(476.0, 792.0), |a| a.state.repeat != Repeat::Off);
        add("barre de position", click(800.0, 792.0), |a| a.state.position > 10.0);
        add("favori", click(309.0, 792.0), |a| a.state.track.as_ref().is_some_and(|t| t.favorite));
        add("bouton « … » : le menu s'ouvre", click(1328.0, 792.0), |a| a.ctx.any_popup_open());
        add(
            "« … » : Diffuser",
            [click(1328.0, 792.0), click(1328.0, 792.0), click(1220.0, 655.0)].concat(),
            |a| matches!(a.dialog, Some(crate::dialogs::Dialog::Cast)) && a.player.cast.searching(),
        );
        add("diffuser : fermer arrête la recherche", key(Key::Escape, none), |a| {
            a.dialog.is_none() && !a.player.cast.searching()
        });
        add("pochette : mini lecteur", click(28.0, 792.0), |a| a.mini.open);
        add("mini : pause", click(119.0, 30.0), |a| !a.state.playing);
        add("mini : lecture", click(119.0, 30.0), |a| a.state.playing);
        add("mini : épingler, premier plan", click(263.0, 30.0), |a| a.mini.pin() == Pin::Top);
        add("mini : épingler encore, place bloquée", click(263.0, 30.0), |a| a.mini.pin() == Pin::Locked);
        add("mini : libérer", click(263.0, 30.0), |a| a.mini.pin() == Pin::Free);
        add("mini : volume", click(241.0, 30.0), |a| a.state.volume > 0.7);
        add("mini : volume, retour", click(226.0, 30.0), |a| (a.state.volume - 0.5).abs() < 0.04);
        add("mini : fermer", click(296.0, 30.0), |a| !a.mini.open);
        add("barre latérale : Favoris", click(60.0, 262.0), |a| {
            a.view == View::Favorites && a.list.rows.len() == 1
        });
        add(
            "Ctrl+F : sans résultat dans les favoris",
            [key(Key::F, ctrl), text("quai nord")].concat(),
            |a| a.view == View::Favorites && a.list.rows.is_empty() && !a.search.is_empty(),
        );
        add(
            "élargir la recherche",
            (0..8).flat_map(|i| click(640.0, 130.0 + i as f32 * 12.0)).collect(),
            |a| a.list.rows.len() == 5 && a.list.rows.iter().all(|t| t.album == "Quai Nord"),
        );
        add("retour au champ", key(Key::F, ctrl), |a| !a.search.is_empty());
        add("Échap : fin de recherche", key(Key::Escape, none), |a| a.search.is_empty());
        add("Ctrl+K : palette", key(Key::K, ctrl), |a| a.dialog.is_some());
        add("palette : commande", [text("table de mixage"), key(Key::Enter, none)].concat(), |a| {
            a.dialog.is_none() && a.view == View::Mixer
        });
        add(
            "palette : phrase à l'assistant",
            [key(Key::K, ctrl), text("joue du jazz"), key(Key::Enter, none)].concat(),
            |a| a.state.track.as_ref().is_some_and(|t| t.genre == "Jazz"),
        );
        add("barre latérale : Albums", click(60.0, 65.0), |a| a.view == View::Groups(GroupKind::Album));
        add("onglet File", click(1149.0, 24.0), |a| a.panel_tab == crate::classic::PanelTab::Queue);
        add("ouvrir un album", click(330.0, 153.0), |a| matches!(a.view, View::Group(GroupKind::Album, _)));
        add("bouton Lire", click(403.0, 173.0), |a| title(a) == "Poussière" && a.player.queue().0.len() == 5);
        add(
            "file : glisser le 2e titre plus bas",
            drag((0..=12).map(|i| pos2(1200.0, 143.0 + i as f32 * 8.0))),
            |a| {
                let q: Vec<i64> = a.player.queue().0.iter().map(|x| x.track).collect();
                a.snapshot.get(q[1]).is_some_and(|t| t.title == "Vertige") && q.len() == 5
            },
        );
        add("F : visualiseur en grand", key(Key::F, none), |a| a.view == View::Visual);
        add("F3 : contrôle, carte du morceau prête", key(Key::F3, none), |a| {
            a.vue.control && a.vue.map.as_ref().is_some_and(|m| m.duration_ms > 1000)
        });
        add("F3 : fin du contrôle", key(Key::F3, none), |a| !a.vue.control);
        add("bouton Variantes et couleurs", click(359.0, 741.0), |a| a.looks_open);
        add("choisir un effet dans un rayon", [click(1296.0, 184.0), click(822.0, 245.0)].concat(), |a| {
            a.look("diaporama").variant == 13
        });
        add("décocher un effet : il quitte l'automatique, l'effet choisi reste", click(881.0, 244.0), |a| {
            let l = a.look("diaporama");
            l.flipped.len() == 1 && l.variant == 13
        });
        add("le cocher de nouveau", click(881.0, 244.0), |a| a.look("diaporama").flipped.is_empty());
        add("choisir des couleurs", click(873.0, 454.0), |a| a.look("diaporama").custom[0] == [255, 190, 40]);
        add("ajouter du texte", click(775.0, 640.0), |a| a.config.ui.text.on);
        add("écrire deux mots", [click(834.0, 682.0), text("Minuit, taT")].concat(), |a| {
            m36_visuals::text::parse(&a.config.ui.text.words) == ["Minuit", "taT"]
        });
        // Une lettre tapée dans un champ n'est pas un raccourci.
        add("T dans le champ : rien ne change", key(Key::T, none), |a| a.config.ui.text.on && a.looks_open);
        add("fermer l'apparence", click(1328.0, 45.0), |a| !a.looks_open);
        add("T : texte retiré", key(Key::T, none), |a| !a.config.ui.text.on);
        add("clic droit sur l'image", right_click(560.0, 200.0), |a| a.ctx.any_popup_open());
        add("menu : Scène", hover(620.0, 243.0), |a| a.ctx.any_popup_open());
        add("menu : fermer", key(Key::Escape, none), |a| !a.ctx.any_popup_open());
        add("G : première scène", key(Key::G, none), |a| a.scene_name() == Some("Route de nuit"));
        add("V : variante suivante", key(Key::V, none), |a| {
            a.scene().is_some_and(|s| s.layers[0].variant == 1)
        });
        add("Maj+V : variante précédente", key(Key::V, Modifiers::SHIFT), |a| {
            a.scene().is_some_and(|s| s.layers[0].variant == 0)
        });
        add("C : couleurs suivantes", key(Key::C, none), |a| {
            a.look("scene").colors == m36_core::config::VisualColors::Key
        });
        add("L : table visuelle", key(Key::L, none), |a| a.config.ui.layer_table);
        add("2 sur un clavier français : couche cachée", physical(Key::Slash, Key::Num2), |a| {
            a.scene().is_some_and(|s| s.layers[1].mute)
        });
        add("table : solo de la couche 1", click(544.0, 449.0), |a| {
            a.scene().is_some_and(|s| s.layers[0].solo)
        });
        add("table : opacité", drag((0..=10).map(|i| pos2(630.0 - i as f32 * 6.0, 588.0))), |a| {
            a.scene().is_some_and(|s| (0.2..0.8).contains(&s.layers[0].opacity))
        });
        add("I : titre sur l'image", key(Key::I, none), |a| a.config.ui.view_info);
        add("Ctrl+Maj+S : capture", key(Key::S, ctrl | Modifiers::SHIFT), |a| {
            std::fs::read_dir(a.library.paths.captures()).is_ok_and(|d| d.count() > 0)
        });
        add("Ctrl+Maj+R : filmer", [key(Key::R, ctrl | Modifiers::SHIFT), rest(900)].concat(), |a| {
            a.vue.film.as_ref().is_some_and(|f| f.rolling())
        });
        add(
            "Ctrl+Maj+R : fin de la vidéo",
            [rest(300), key(Key::R, ctrl | Modifiers::SHIFT)].concat(),
            |a| {
                let films = std::fs::read_dir(a.library.paths.captures());
                a.vue.film.is_none()
                    && films
                        .into_iter()
                        .flatten()
                        .flatten()
                        .any(|f| f.path().extension().is_some_and(|e| e == "mp4"))
            },
        );
        add("A : début de la boucle", key(Key::A, none), |a| {
            a.state.loop_range.is_some_and(|(x, y)| (x - a.place).abs() < 1.5 && y > a.state.duration - 0.1)
        });
        push(
            "glisser le repère A",
            |a| {
                let d = a.state.duration;
                a.player.execute(Command::SetLoop(Some((d * 0.5, d * 0.9))));
                Vec::new()
            },
            drag((0..=10).map(|i| pos2(827.0 - i as f32 * 16.0, 797.0))),
            |a| {
                a.state
                    .loop_range
                    .is_some_and(|(x, y)| x < a.state.duration * 0.3 && y > a.state.duration * 0.89)
            },
        );
        let mut add = |name, frames, check: Check| push(name, nothing, frames, check);
        add("Maj+A : boucle retirée", key(Key::A, Modifiers::SHIFT), |a| a.state.loop_range.is_none());
        add("Ctrl+L : verrouiller", key(Key::L, ctrl), |a| a.vue.locked.is_some() && a.fullscreen);
        add("verrouillé : les touches ne font rien", key(Key::G, none), |a| {
            a.scene_name() == Some("Route de nuit")
        });
        add("Échap tenue : déverrouiller", held(Key::Escape, 75), |a| a.vue.locked.is_none());
        add("F11 : fin du plein écran", key(Key::F11, none), |a| !a.fullscreen);
        add("Maj+F : retour à une animation simple", key(Key::F, Modifiers::SHIFT), |a| {
            a.scene_name().is_none()
        });
        add("J : jeux", key(Key::J, none), |a| a.view == View::Game);
        add("jeu : autre jeu", key(Key::ArrowRight, none), |a| a.config.games.game == m36_jeux::Game::Aim);
        add("jeu : retour à Pistes", key(Key::ArrowLeft, none), |a| {
            a.config.games.game == m36_jeux::Game::Lanes
        });
        add("jeu : niveau expert", [key(Key::ArrowDown, none), key(Key::ArrowDown, none)].concat(), |a| {
            a.config.games.level == m36_jeux::Level::Expert
        });
        // Le décompte passe, puis les touches frappent au hasard pendant quelques secondes.
        let keys = [Key::D, Key::F, Key::Space, Key::J, Key::K];
        let play = (0..240).flat_map(|i| key(keys[i % 5], Modifiers::NONE)).collect();
        let direct: fn(&mut App) -> Vec<PathBuf> = |a| {
            (a.config.games.direct, a.config.games.safe) = (true, true);
            Vec::new()
        };
        let frames = [key(Key::Enter, none), rest(400), play].concat();
        push("jeu : partie au clavier", direct, frames, |a| {
            a.arcade.score().is_some_and(|s| s.total() > 4 && s.score > 0) && a.state.playing
        });
        let mut add = |name, frames, check: Check| push(name, nothing, frames, check);
        add("jeu : Échap, pause", key(Key::Escape, none), |a| a.arcade.paused() && !a.state.playing);
        // Assez d'images pour couvrir le décompte, même sur un écran rapide.
        add("jeu : Espace, reprise", [key(Key::Space, none), rest(400)].concat(), |a| {
            !a.arcade.paused() && a.state.playing
        });
        add("jeu : abandon", [key(Key::Escape, none), rest(4), click(680.0, 455.0)].concat(), |a| {
            !a.arcade.busy() && a.view == View::Game
        });
        // À la guitare : une frette tenue, puis un coup de médiator, au hasard.
        let guitar: fn(&mut App) -> Vec<PathBuf> = |a| {
            a.config.games.direct = false;
            Vec::new()
        };
        let frets = [Key::S, Key::D, Key::F, Key::G, Key::H];
        let play = (0..200).flat_map(|i| {
            let hold = |down| {
                let key = frets[i % 5];
                let modifiers = Modifiers::NONE;
                vec![Event::Key { key, physical_key: Some(key), pressed: down, repeat: false, modifiers }]
            };
            [vec![hold(true)], key(Key::ArrowDown, Modifiers::NONE), vec![hold(false)]].concat()
        });
        let frames = [key(Key::Enter, none), rest(400), play.collect()].concat();
        push("jeu : partie à la guitare", guitar, frames, |a| {
            a.arcade.score().is_some_and(|s| s.total() > 4 && s.score > 0) && a.state.playing
        });
        let mut add = |name, frames, check: Check| push(name, nothing, frames, check);
        add("jeu : retour au menu", [key(Key::Escape, none), rest(4), click(680.0, 455.0)].concat(), |a| {
            !a.arcade.busy() && a.view == View::Game
        });
        // Sans jouer, la barre de santé se vide : la partie s'arrête et la musique aussi.
        let idle: fn(&mut App) -> Vec<PathBuf> = |a| {
            use m36_jeux::tune::{Mod, Mods};
            let g = &mut a.config.games;
            (g.game, g.level, g.mods) = (m36_jeux::Game::Aim, m36_jeux::Level::Expert, Mods::default());
            g.mods.toggle(Mod::Double);
            Vec::new()
        };
        push("jeu : double vitesse", idle, [key(Key::Enter, none), rest(60)].concat(), |a| {
            a.arcade.playing() && (a.state.tempo.speed - 1.5).abs() < 1e-6
        });
        push("jeu : santé vide, partie perdue", nothing, rest(60), |a| {
            a.arcade.score().is_some_and(|s| s.lost) && !a.arcade.playing() && !a.state.playing
        });
        push("jeu : la vitesse d'avant revient", nothing, key(Key::Escape, none), |a| {
            a.view != View::Game && a.state.tempo.speed == 1.0
        });
        push("jeu : retour aux jeux", nothing, key(Key::J, none), |a| a.view == View::Game);
        let demo: fn(&mut App) -> Vec<PathBuf> = |a| {
            let g = &mut a.config.games;
            (g.game, g.safe, g.mods) = (m36_jeux::Game::Lanes, false, Default::default());
            a.demo_game();
            Vec::new()
        };
        push("jeu : démonstration parfaite", demo, rest(60), |a| {
            a.arcade.score().is_some_and(|s| s.total() > 4 && s.counts[3] == 0 && s.accuracy() == 1.0)
        });
        let aim: fn(&mut App) -> Vec<PathBuf> = |a| {
            a.config.games.game = m36_jeux::Game::Aim;
            a.demo_game();
            Vec::new()
        };
        push("jeu : démonstration des cibles", aim, rest(60), |a| {
            a.arcade.score().is_some_and(|s| s.total() > 2 && s.counts[3] == 0 && s.accuracy() == 1.0)
        });
        let drum: fn(&mut App) -> Vec<PathBuf> = |a| {
            a.config.games.style = m36_jeux::aim::Style::Drum;
            a.demo_game();
            Vec::new()
        };
        push("jeu : démonstration du tambour", drum, rest(60), |a| {
            a.arcade.score().is_some_and(|s| s.total() > 2 && s.counts[3] == 0 && s.accuracy() == 1.0)
        });
        let catch: fn(&mut App) -> Vec<PathBuf> = |a| {
            a.config.games.style = m36_jeux::aim::Style::Catch;
            a.demo_game();
            Vec::new()
        };
        push("jeu : démonstration de la récolte", catch, rest(60), |a| {
            a.arcade.score().is_some_and(|s| s.total() > 2 && s.counts[3] == 0)
        });
        let glide: fn(&mut App) -> Vec<PathBuf> = |a| {
            a.config.games.game = m36_jeux::Game::Glide;
            a.config.games.level = m36_jeux::Level::Normal;
            a.demo_game();
            Vec::new()
        };
        push("jeu : démonstration de Glisse", glide, rest(1300), |a| {
            a.arcade.score().is_some_and(|s| s.score > 0) && a.arcade.deep()
        });
        let keys: fn(&mut App) -> Vec<PathBuf> = |a| {
            a.edit_game_keys();
            Vec::new()
        };
        push("jeu : une touche attend", keys, rest(4), |a| a.arcade.waits());
        push("jeu : G va à droite", nothing, key(Key::G, none), |a| {
            let own = a.config.games.keys.get("glisse");
            !a.arcade.waits() && own.is_some_and(|k| k[1].key == "G" && k[0].key == Key::ArrowLeft.name())
        });
        push("jeu : Échap, retour au menu", nothing, key(Key::Escape, none), |a| !a.arcade.busy());
        push(
            "jeu : Glisse, voie de droite",
            nothing,
            [key(Key::Enter, none), rest(30), key(Key::G, none)].concat(),
            |a| a.arcade.aim() == Some(2.0),
        );
        let left = [key(Key::ArrowLeft, none), key(Key::S, none), key(Key::ArrowLeft, none)].concat();
        push("jeu : Glisse, voie de gauche", nothing, left, |a| a.arcade.aim() == Some(0.0));
        push("jeu : Glisse, voie directe", nothing, key(Key::K, none), |a| a.arcade.aim() == Some(1.0));
        let mouse =
            [vec![Event::PointerMoved(pos2(1000.0, 500.0))], vec![Event::PointerMoved(pos2(1200.0, 500.0))]];
        push("jeu : Glisse, à la souris", nothing, mouse.to_vec(), |a| a.arcade.aim() == Some(2.0));
        let delay: fn(&mut App) -> Vec<PathBuf> = |a| {
            a.try_delay();
            Vec::new()
        };
        let taps = (0..3).flat_map(|_| [key(Key::Space, Modifiers::NONE), rest(60)].concat()).collect();
        push("calage : appuis comptés", delay, [rest(120), taps].concat(), |a| a.arcade.tested() == 3);
        push("calage : Échap", nothing, key(Key::Escape, none), |a| !a.arcade.busy());
        push("J : la musique reprend", nothing, [key(Key::J, none), rest(20)].concat(), |a| {
            a.view != View::Game && a.state.playing
        });
        let mut add = |name, frames, check: Check| push(name, nothing, frames, check);
        add("mode tactile", key(Key::T, ctrl), |a| a.config.ui.mode == Mode::Touch);
        add("molette : MENU", click(HUB.x, HUB.y - 165.0), |a| a.touch.at_root());
        add("molette : un quart de tour", turn(-90.0, 0.0), |a| (5..=6).contains(&a.touch.index()));
        add("molette : retour en arrière", turn(0.0, -60.0), |a| (1..=2).contains(&a.touch.index()));
        add("molette : retour au début", turn(0.0, -120.0), |a| a.touch.index() == 0);
        add("centre : à l'écoute", click(HUB.x, HUB.y), |a| !a.touch.at_root());
        add("molette : volume", turn(-90.0, 0.0), |a| a.state.volume > 0.55 && a.state.volume < 0.7);
        add("molette : pause", click(HUB.x, HUB.y + 165.0), |a| !a.state.playing);
        add("molette : suivant", click(HUB.x + 165.0, HUB.y), |a| title(a) == "Vertige");
        add(
            "glisser l'écran à gauche : suivant",
            drag((0..=10).map(|i| pos2(450.0 - i as f32 * 20.0, 400.0))),
            |a| title(a) == "Échos",
        );
        add(
            "glisser l'écran vers le bas : retour",
            drag((0..=10).map(|i| pos2(350.0, 250.0 + i as f32 * 15.0))),
            |a| a.touch.at_root(),
        );
        add("toucher une ligne du menu", click(200.0, 176.0), |a| !a.touch.at_root());
        add(
            "glisser vers la droite : retour",
            drag((0..=10).map(|i| pos2(200.0 + i as f32 * 20.0, 600.0))),
            |a| a.touch.at_root(),
        );
        add("mode classique", key(Key::T, ctrl), |a| a.config.ui.mode == Mode::Classic);
        // Le vinyle sous la main, en grand dans la fenêtre d'essai.
        let vinyl: fn(&mut App) -> Vec<PathBuf> = |a| {
            a.choose_visual("vinyle");
            a.go(View::Visual);
            a.config.ui.scratch_style = Style::Free;
            a.config.ui.layer_table = false;
            a.loading.done = None;
            a.player.execute(Command::Play);
            Vec::new()
        };
        let on = |degrees: f32| {
            let a = degrees.to_radians();
            RECORD + vec2(a.cos(), a.sin()) * 200.0
        };
        let press = |p: Pos2, pressed| vec![button(p, pressed, none)];
        let grab = [vec![vec![Event::PointerMoved(on(0.0))], press(on(0.0), true)], rest(40)].concat();
        let back = (1..=60).map(|i| vec![Event::PointerMoved(on(-6.0 * i as f32))]).collect();
        push("vinyle : le disque attend la main", vinyl, rest(90), |a| {
            a.turntable.hand.ready && a.turntable.over(Some(RECORD)) && a.state.playing
        });
        push("vinyle : le disque s'arrête sous la main", nothing, grab, |a| {
            a.turntable.hand.held && a.turntable.hand.speed.abs() < 0.02 && a.turntable.hand.heat > 0.3
        });
        push("vinyle : un tour en arrière", nothing, back, |a| {
            // Un tour vaut 1,8 seconde de musique.
            (a.turntable.lag() - 1.8).abs() < 0.15 && a.turntable.hand.held
        });
        let mut cut = key(Key::A, Modifiers::SHIFT);
        cut.truncate(1);
        push("vinyle : Maj coupe le son", nothing, cut, |a| a.turntable.hand.fader < 0.01);
        push("vinyle : lâché, il reprend sa vitesse", nothing, [press(on(0.0), false)].to_vec(), |a| {
            !a.turntable.hand.held && a.turntable.hand.speed == 1.0 && a.state.playing
        });
        push(
            "vinyle : deux appuis sur le disque ne changent pas la vue",
            nothing,
            [click(RECORD.x, RECORD.y + 90.0), click(RECORD.x, RECORD.y + 90.0), rest(30)].concat(),
            |a| !a.fullscreen && a.view == View::Visual,
        );
        push("vinyle : au survol, un bouton dit ce qu'il fait", nothing, hover(779.0, 26.0), |a| {
            a.config.ui.scratch_style == Style::Free
        });
        push("vinyle : style Transform", nothing, click(779.0, 26.0), |a| {
            a.config.ui.scratch_style == Style::Transform
        });
        // En tactile, le même glissement changerait de titre s'il ne partait pas du disque.
        let start_over: fn(&mut App) -> Vec<PathBuf> = |a| {
            a.choose_visual("vinyle");
            a.config.ui.scratch_style = Style::Free;
            a.touch = Default::default();
            Vec::new()
        };
        let show = [key(Key::T, ctrl), rest(20), click(HUB.x, HUB.y), rest(90)].concat();
        push("vinyle : en tactile, il attend le doigt", start_over, show, |a| {
            a.config.ui.mode == Mode::Touch && a.turntable.over(Some(pos2(420.0, 470.0)))
        });
        let start = pos2(420.0, 470.0);
        let mut slide = vec![vec![Event::PointerMoved(start)], press(start, true)];
        slide.extend((1..=20).map(|i| vec![Event::PointerMoved(start - vec2(i as f32 * 10.0, 0.0))]));
        static HEARD: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
        let note: fn(&mut App) -> Vec<PathBuf> = |a| {
            *HEARD.lock().unwrap_or_else(|e| e.into_inner()) = title(a).to_string();
            Vec::new()
        };
        push("vinyle : en tactile, le glissement tourne le disque", note, slide, |a| {
            a.turntable.hand.held && a.turntable.lag().abs() > 0.2
        });
        push(
            "vinyle : en tactile, le titre n'a pas changé",
            nothing,
            [vec![press(start - vec2(200.0, 0.0), false)], rest(60)].concat(),
            |a| {
                !a.turntable.hand.held
                    && a.state.playing
                    && !a.touch.at_root()
                    && title(a) == *HEARD.lock().unwrap_or_else(|e| e.into_inner())
            },
        );
        push(
            "vinyle : la bande est rendue en partant",
            |a| {
                a.choose_visual("pochette");
                Vec::new()
            },
            rest(80),
            |a| !a.turntable.on() && a.state.playing,
        );
        // M36_GESTE=vinyle : ces gestes seuls, après le chargement et un premier titre.
        if let Ok(only) = std::env::var("M36_GESTE") {
            let mut rank = 0;
            steps.retain(|s| {
                rank += 1;
                rank <= 2 || s.name.contains(&only)
            });
        }
        Self {
            steps,
            frames: VecDeque::new(),
            current: None,
            failed: 0,
            passed: 0,
            modifiers: none,
            idle: 60,
            clock: 0.0,
        }
    }

    pub fn step(&mut self, app: &mut App, ctx: &egui::Context, raw: &mut RawInput) {
        // Les gestes « mini : » vont à la petite fenêtre, les autres à la grande.
        let small = self.current.is_some_and(|c| c.0.starts_with("mini :")) && !self.frames.is_empty();
        let wanted = if small { crate::mini::id() } else { egui::ViewportId::ROOT };
        ctx.request_repaint_of(wanted);
        if raw.viewport_id != wanted {
            // Une seule horloge pour les deux fenêtres : egui refuse un temps qui recule.
            raw.time = Some(self.clock);
            raw.events.clear();
            return;
        }
        // Horloge simulée : un double-clic ne dépend pas de la charge de la carte graphique.
        self.clock += if self.idle > 0 { 0.1 } else { 1.0 / 60.0 };
        raw.time = Some(self.clock);
        // Seuls les gestes de l'essai comptent : la vraie souris est ignorée.
        raw.events.clear();
        raw.focused = true;
        if self.idle > 0 {
            if self.idle == 60 {
                app.player.execute(Command::SetVolume(0.5));
            }
            self.idle -= 1;
            return;
        }
        if let Some(events) = self.frames.pop_front() {
            for e in &events {
                if let Event::Key { modifiers, pressed, .. } = e {
                    self.modifiers = if *pressed { *modifiers } else { Modifiers::NONE };
                }
            }
            raw.events.push(Event::ModifiersChanged(self.modifiers));
            raw.events.extend(events);
            return;
        }
        if let Some((name, check, since)) = self.current {
            let ok = check(app);
            // Le chargement des dossiers est plus long que les gestes, et une partie suit le morceau.
            let patience = match name {
                _ if self.passed + self.failed == 0 => 20_000,
                n if n.starts_with("jeu :") => 12_000,
                _ => 1500,
            };
            if !ok && since.elapsed().as_millis() < patience {
                return;
            }
            if ok {
                self.passed += 1;
                tracing::info!("geste réussi : {name}");
            } else {
                self.failed += 1;
                tracing::error!(
                    "geste sans effet : {name} (vue {:?}, titre « {} », {} lignes, repère {})",
                    app.view,
                    title(app),
                    app.list.rows.len(),
                    app.touch.index()
                );
            }
            // M36_GESTES=dossier : une image de la fenêtre après chaque geste.
            if let Some(dir) = std::env::var_os("M36_GESTES") {
                let file = format!("{:02}-{}.png", self.passed + self.failed, name.replace([':', '/'], ""));
                let file = PathBuf::from(dir).join(file);
                if app.mini.open {
                    app.mini.shoot(ctx, file);
                } else {
                    crate::capture::store(ctx, file, Arc::default());
                }
            }
            self.current = None;
            // Écarte les gestes, pour qu'ils ne forment pas un double-clic.
            self.idle = 6;
            return;
        }
        match self.steps.pop_front() {
            Some(s) => {
                let files = (s.before)(app);
                raw.dropped_files = files.into_iter().map(|p| Arc::new(Dropped(p)) as _).collect();
                self.frames = s.frames.into();
                self.current = Some((s.name, s.check, Instant::now()));
            }
            None => {
                tracing::info!("gestes : {} réussis, {} sans effet", self.passed, self.failed);
                self.idle = u32::MAX;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}
