//! Captures automatiques des écrans, pour la documentation et les essais (`--capture dossier`).

use crate::app::App;
use crate::dialogs::Dialog;
use crate::model::{GroupKind, View};
use crate::settings::Tab;
use m36_core::config::{Mode, VisualColors, VisualLook};
use m36_core::playback::queue::Repeat;
use m36_core::playback::{Command, PlaybackController};
use m36_jeux::aim::Style;
use m36_jeux::glide::{Craft, Place, Rules};
use m36_jeux::{Game, Level};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

type Setup = Box<dyn Fn(&mut App)>;

pub struct Capture {
    dir: PathBuf,
    steps: Vec<(String, Setup)>,
    at: usize,
    frame: u32,
    started: std::time::Instant,
    pending: Arc<AtomicUsize>,
}

/// Temps laissé à chaque écran pour charger ses images et bouger un peu.
const SETTLE: std::time::Duration = std::time::Duration::from_millis(1100);

impl Capture {
    pub fn new(dir: PathBuf) -> Self {
        // M36_ECRANS=visuel : ne garder que les écrans dont le nom contient un de ces mots.
        let only = std::env::var("M36_ECRANS").unwrap_or_default();
        let mut steps: Vec<(String, Setup)> = Vec::new();
        let mut add = |name: &str, f: Setup| steps.push((format!("{:02}-{name}", steps.len() + 1), f));
        let theme = |a: &mut App, n: &str| a.config.ui.theme = n.into();
        add(
            "albums",
            Box::new(move |a| {
                theme(a, "36Music Dark Wheel");
                let ids: Vec<i64> =
                    a.groups_of(GroupKind::Album).iter().flat_map(|g| g.tracks.clone()).collect();
                let sung =
                    |id: &i64| a.snapshot.get(*id).is_some_and(|t| t.path.with_extension("lrc").exists());
                let start = ids.iter().position(sung).unwrap_or(0);
                a.player.execute(Command::PlayTracks { ids, start });
                a.player.execute(Command::SetRepeat(Repeat::One));
                let pictures = std::env::var_os("M36_IMAGES").map(PathBuf::from);
                a.config.ui.slideshow_first = std::env::var_os("M36_IMAGE").map(PathBuf::from);
                a.config.ui.slideshow_dir = Some(pictures.unwrap_or_else(|| a.library.paths.covers()));
                for name in ["Soirée d'été", "Route de nuit"] {
                    let ids: Vec<i64> = a.snapshot.tracks.iter().map(|t| t.id).step_by(7).collect();
                    if let Ok(id) = a.library.create_playlist(name, None) {
                        let _ = a.library.set_playlist_tracks(id, &ids);
                    }
                }
                a.reload_playlists();
                a.view = View::Groups(GroupKind::Album);
            }),
        );
        add(
            "titres-clair",
            Box::new(move |a| {
                theme(a, "36Music Classic White");
                a.go(View::Tracks);
            }),
        );
        add(
            "selection",
            Box::new(|a| {
                a.list.click(1, false, false);
                a.list.click(4, false, true);
            }),
        );
        add(
            "album-verre",
            Box::new(move |a| {
                theme(a, "WMP Glass");
                let key = a.groups_of(GroupKind::Album)[0].key.clone();
                a.go(View::Group(GroupKind::Album, key));
            }),
        );
        add(
            "artistes-grove",
            Box::new(move |a| {
                theme(a, "Grove Minimal");
                a.go(View::Groups(GroupKind::Artist));
            }),
        );
        add(
            "mixage-neon",
            Box::new(move |a| {
                theme(a, "Néon Audio");
                for (i, t) in a.snapshot.clone().tracks.iter().take(4).enumerate() {
                    a.console.load(i, t.clone());
                }
                a.go(View::Mixer);
            }),
        );
        for (name, tab) in [
            ("affichage", Tab::Display),
            ("son", Tab::Sound),
            ("bibliotheque", Tab::Library),
            ("voix", Tab::Voice),
        ] {
            add(
                &format!("reglages-{name}"),
                Box::new(move |a| {
                    theme(a, if tab == Tab::Sound { "36Music Classic White" } else { "36Music Dark Wheel" });
                    a.settings_tab = tab;
                    a.go(View::Settings);
                }),
            );
        }
        add("premier-lancement", Box::new(|a| a.dialog = Some(Dialog::DefaultApp)));
        add(
            "chargement",
            Box::new(|a| {
                a.dialog = None;
                a.start_scan(true);
            }),
        );
        add(
            "palette",
            Box::new(|a| {
                a.loading.done = None;
                a.dialog = Some(Dialog::palette());
            }),
        );
        add(
            "diffuser",
            Box::new(|a| {
                use m36_core::cast::{Device, Near, Way};
                let d = |name: &str, detail: &str, way, near| Device {
                    id: name.into(),
                    name: name.into(),
                    detail: detail.into(),
                    way,
                    near,
                };
                a.player.cast.show_example(vec![
                    d("Télévision du salon", "Exemple", Way::Wifi, Near::Ready),
                    d("Enceinte de la cuisine", "Exemple", Way::Wifi, Near::Ready),
                    d("Enceinte nomade", "Déjà associé", Way::Bluetooth, Near::Known),
                    d("Casque", "À proximité, pas encore associé", Way::Bluetooth, Near::New),
                    d("Haut-parleurs", "Sortie habituelle de Windows", Way::Windows, Near::Ready),
                ]);
                a.dialog = Some(Dialog::Cast);
            }),
        );
        add("egaliseur", Box::new(|a| a.dialog = Some(Dialog::Equalizer)));
        add("vitesse", Box::new(|a| a.dialog = Some(Dialog::Tempo)));
        add(
            "boucle",
            Box::new(|a| {
                a.player.execute(Command::SetLoop(Some((20.0, 34.0))));
                a.dialog = Some(Dialog::Loop(Default::default()));
            }),
        );
        add("boucle-table", {
            Box::new(|a| {
                a.player.execute(Command::SetLoop(Some((12.0, 60.0))));
                a.dialog = None;
                a.go(View::Tracks);
            })
        });
        add(
            "jeu-menu",
            Box::new(|a| {
                a.dialog = None;
                a.player.execute(Command::SetLoop(None));
                a.config.ui.scene = Some("Route de nuit".into());
                a.toggle_game();
            }),
        );
        for (name, place, craft, rules) in [
            ("jeu-menu-glisse", Place::Neon, Craft::Racer, Rules::Match),
            ("jeu-menu-glisse-ocean", Place::Ocean, Craft::Board, Rules::Match),
            ("jeu-menu-esquive", Place::Neon, Craft::Arrow, Rules::Avoid),
        ] {
            add(
                name,
                Box::new(move |a| {
                    let g = &mut a.config.games;
                    (g.game, g.place, g.craft, g.rules) = (Game::Glide, place, craft, rules);
                }),
            );
        }
        for (name, game) in
            [("jeu-menu-pistes", Game::Lanes), ("jeu-menu-cibles", Game::Aim), ("jeu-menu-fin", Game::Glide)]
        {
            add(name, Box::new(move |a| a.config.games.game = game));
        }
        add("jeu-regles", Box::new(|a| a.help_game()));
        for (name, game, style, level, rules) in [
            ("jeu-pistes", Game::Lanes, Style::Circles, Level::Hard, Rules::Match),
            ("jeu-cibles", Game::Aim, Style::Circles, Level::Normal, Rules::Match),
            ("jeu-tambour", Game::Aim, Style::Drum, Level::Normal, Rules::Match),
            ("jeu-recolte", Game::Aim, Style::Catch, Level::Normal, Rules::Match),
            ("jeu-esquive", Game::Glide, Style::Circles, Level::Hard, Rules::Avoid),
            ("jeu-glisse", Game::Glide, Style::Circles, Level::Hard, Rules::Match),
        ] {
            add(
                name,
                Box::new(move |a| {
                    let g = &mut a.config.games;
                    (g.game, g.style, g.level, g.rules) = (game, style, level, rules);
                    a.demo_game();
                }),
            );
            // Le temps que le décompte passe.
            add(&format!("{name}-2"), Box::new(|_| {}));
            add(&format!("{name}-3"), Box::new(|_| {}));
            add(&format!("{name}-4"), Box::new(|_| {}));
        }
        add("jeu-pause", Box::new(|a| a.pause_game()));
        add("jeu-resultats", Box::new(|a| a.end_game()));
        add("jeu-calage", Box::new(|a| a.try_delay()));
        add("jeu-touches", Box::new(|a| a.edit_game_keys()));
        add("jeu-fin", Box::new(|a| a.go(View::Tracks)));
        add("editeur-theme", Box::new(|a| a.dialog = Some(Dialog::theme(&a.theme))));
        add(
            "etiquettes",
            Box::new(|a| {
                let t = a.snapshot.tracks.iter().take(2).cloned().collect();
                a.dialog = Some(Dialog::tags(t));
            }),
        );
        add(
            "playlist-intelligente",
            Box::new(|a| {
                a.dialog = Some(Dialog::smart(None, "Peu écoutés", crate::dialogs::example_rules()))
            }),
        );
        for v in m36_visuals::registry() {
            let id = v.info().id;
            let names = v.variants();
            for variant in 0..names.len().max(1) {
                if names.get(variant).is_some_and(|n| n.is_empty()) {
                    continue;
                }
                let label = if names.is_empty() { String::new() } else { format!("-{variant}") };
                add(
                    &format!("visuel-{id}{label}"),
                    Box::new(move |a| {
                        a.dialog = None;
                        a.choose_visual(id);
                        let look = m36_core::config::VisualLook { variant, ..a.look(id) };
                        a.config.ui.looks.insert(id.into(), look);
                        a.go(View::Visual);
                    }),
                );
            }
        }
        for s in m36_visuals::engine::scene::builtin() {
            let name = s.name.clone();
            let file = name.to_lowercase().replace(' ', "-");
            add(
                &format!("scene-{file}"),
                Box::new(move |a| {
                    a.choose_scene(Some(name.clone()));
                    a.go(View::Visual);
                }),
            );
        }
        add(
            "table-visuelle",
            Box::new(|a| {
                a.choose_scene(Some("Ville néon".into()));
                (a.config.ui.layer_table, a.config.ui.view_info) = (true, true);
                a.go(View::Visual);
            }),
        );
        add("table-plein-ecran", Box::new(|a| a.fullscreen = true));
        add(
            "apparence",
            Box::new(|a| {
                (a.config.ui.layer_table, a.config.ui.view_info, a.fullscreen) = (false, false, false);
                a.looks_open = true;
            }),
        );
        add("apparence-vinyle", Box::new(|a| a.choose_visual("vinyle")));
        add("apparence-diaporama", Box::new(|a| a.choose_visual("diaporama")));
        for (name, visual, style, on) in [
            ("apparence-texte", "texte", 2, false),
            ("texte-photo", "diaporama", 2, true),
            ("texte-ambiance", "ambiance", 9, true),
        ] {
            add(
                name,
                Box::new(move |a| {
                    a.choose_visual(visual);
                    a.looks_open = visual != "ambiance";
                    let look = VisualLook { variant: style, ..a.look("texte") };
                    a.config.ui.looks.insert("texte".into(), look);
                    (a.config.ui.text.on, a.config.ui.text.words) = (on, "Minuit, Rythme, Lumière".into());
                }),
            );
        }
        for (name, colors) in
            [("texte-derriere-image", VisualColors::Theme), ("texte-inverse", VisualColors::Invert)]
        {
            add(
                name,
                Box::new(move |a| {
                    a.choose_visual("diaporama");
                    (a.looks_open, a.config.ui.text.on) = (false, true);
                    a.config.ui.text.back = colors == VisualColors::Theme;
                    let look = VisualLook { variant: 10, colors, ..a.look("texte") };
                    a.config.ui.looks.insert("texte".into(), look);
                }),
            );
            // Le temps que la photo se range et que le mot sorte.
            add(&format!("{name}-2"), Box::new(|_| {}));
            add(&format!("{name}-3"), Box::new(|a| a.looks_open = true));
        }
        add("sans-texte", Box::new(|a| a.config.ui.text = Default::default()));
        add("controle", Box::new(|a| (a.looks_open, a.vue.control) = (false, true)));
        add("fin-controle", Box::new(|a| a.vue.control = false));
        add("fin-apparence", Box::new(|a| a.looks_open = false));
        add(
            "file",
            Box::new(|a| {
                a.go(View::Tracks);
                a.panel_tab = crate::classic::PanelTab::Queue;
            }),
        );
        for (name, th) in [("sombre", "36Music Dark Wheel"), ("clair", "36Music Classic White")] {
            add(
                &format!("tactile-lecture-{name}"),
                Box::new(move |a| {
                    theme(a, th);
                    a.config.ui.mode = Mode::Touch;
                    a.choose_visual("pochette");
                    a.touch.show_playing();
                }),
            );
            add(&format!("tactile-menu-{name}"), Box::new(|a| a.touch.show_menu()));
        }
        // Images de la page de présentation : aucun chemin de cet ordinateur n'y paraît.
        let form = crate::extract::ExtractForm::into(r"D:\Extraits");
        for (name, scene, boxed) in [
            // Le fondu depuis l'écran précédent se termine avant la vraie image.
            ("attente", "Soirée 80", None),
            ("accueil", "Soirée 80", None),
            ("accueil-boucle", "Soirée 80", Some(Dialog::Loop(Box::new(form)))),
        ] {
            let boxed = std::cell::RefCell::new(boxed);
            add(
                &format!("presentation-{name}"),
                Box::new(move |a| {
                    theme(a, "36Music Dark Wheel");
                    a.config.ui.mode = Mode::Classic;
                    a.panel_tab = crate::classic::PanelTab::Visual;
                    a.choose_scene(Some(scene.into()));
                    a.go(View::Groups(GroupKind::Album));
                    a.dialog = boxed.borrow_mut().take();
                    if a.dialog.is_some() {
                        a.player.execute(Command::SetLoop(Some((8.0, 20.0))));
                    }
                }),
            );
        }
        // Le premier écran prépare la lecture : il reste toujours.
        let mut n = 0;
        steps.retain(|s| {
            n += 1;
            n == 1 || only.split(',').any(|o| s.0.contains(o))
        });
        Self { dir, steps, at: 0, frame: 0, started: std::time::Instant::now(), pending: Arc::default() }
    }

    pub fn step(&mut self, app: &mut App, ctx: &egui::Context) {
        ctx.request_repaint();
        // La capture se fait après le dessin : l'écran suivant attend qu'elle soit rendue.
        if self.pending.load(Ordering::Acquire) > 0 {
            return;
        }
        let Some((name, setup)) = self.steps.get(self.at) else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        };
        if self.frame == 0 {
            setup(app);
            self.started = std::time::Instant::now();
        }
        self.frame += 1;
        if self.started.elapsed() > SETTLE && self.frame > 5 {
            tracing::info!(
                "{name} : {:.0} images/s",
                self.frame as f32 / self.started.elapsed().as_secs_f32()
            );
            store(ctx, self.dir.join(format!("{name}.png")), self.pending.clone());
            self.at += 1;
            self.frame = 0;
        }
    }
}

/// Enregistre la fenêtre entière, sans faire attendre l'interface.
pub fn store(ctx: &egui::Context, path: PathBuf, pending: Arc<AtomicUsize>) {
    pending.fetch_add(1, Ordering::AcqRel);
    ctx.request_screenshot(move |img| {
        std::thread::spawn(move || {
            let bytes: Vec<u8> = img.pixels().iter().flat_map(|p| [p.r(), p.g(), p.b()]).collect();
            let [w, h] = img.resolution().map(|v| v as u32);
            if let Err(e) = image::save_buffer(&path, &bytes, w, h, image::ExtendedColorType::Rgb8) {
                tracing::error!("capture {} : {e}", path.display());
            }
            pending.fetch_sub(1, Ordering::AcqRel);
        });
    });
}
