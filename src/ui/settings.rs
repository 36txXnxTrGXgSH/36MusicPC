//! Réglages, en cinq onglets.

use crate::app::App;
use crate::assoc;
use crate::dialogs::Dialog;
use crate::help;
use crate::theme::{AUTO, ThemeStore};
use crate::widgets::{dim, section};
use crate::{actions, model::View};
use egui::{ComboBox, RichText, ScrollArea, Slider, Ui};
use m36_core::audio::output::{self, DeviceInfo};
use m36_core::config::{Density, Fps, Mode, Normalize, Quality};
use m36_core::library::organize;
use std::sync::atomic::Ordering;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Display,
    Sound,
    Library,
    Voice,
    Keys,
    About,
}

/// Listes lentes à obtenir, relues à l'ouverture d'un onglet.
#[derive(Default)]
pub struct Cache {
    devices: Vec<DeviceInfo>,
    microphones: Vec<String>,
    models: m36_ia::Models,
    read: Option<(Tab, Instant)>,
    /// Déclaration auprès de Windows, et nombre de formats confiés.
    default_app: (bool, usize),
    /// Serveurs d'IA trouvés sur ce PC ; `None` avant la première recherche.
    servers: Option<Vec<m36_ia::local::Found>>,
    searching: bool,
    address: String,
    pub voice_serial: u64,
}

impl App {
    pub fn settings(&mut self, ui: &mut Ui) {
        let t = self.theme.clone();
        self.top_bar(ui, "Réglages", "");
        ui.horizontal_wrapped(|ui| {
            for (tab, label) in [
                (Tab::Display, "Affichage"),
                (Tab::Sound, "Son"),
                (Tab::Library, "Bibliothèque"),
                (Tab::Voice, "Voix"),
                (Tab::Keys, "Raccourcis"),
                (Tab::About, "À propos"),
            ] {
                ui.selectable_value(&mut self.settings_tab, tab, label);
            }
        });
        ui.separator();
        let tab = self.settings_tab;
        if self.settings_cache.read.is_none_or(|(x, at)| x != tab || at.elapsed().as_secs() > 5) {
            match tab {
                Tab::Sound => self.settings_cache.devices = output::devices(),
                Tab::Library => {
                    self.settings_cache.default_app = (assoc::is_registered(), assoc::chosen());
                }
                Tab::Voice => {
                    if self.settings_cache.servers.is_none() {
                        self.find_servers();
                    }
                    self.settings_cache.microphones = m36_ia::mic::microphones();
                    self.settings_cache.models = self.assistant.models();
                }
                _ => {}
            }
            self.settings_cache.read = Some((tab, Instant::now()));
        }
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.set_max_width(720.0);
            match tab {
                Tab::Display => self.display(ui, &t),
                Tab::Sound => self.sound_settings(ui, &t),
                Tab::Library => self.library_settings(ui, &t),
                Tab::Voice => self.voice(ui, &t),
                Tab::Keys => {
                    egui::Grid::new("raccourcis").num_columns(2).spacing([30.0, 7.0]).show(ui, |ui| {
                        for (_, label, keys) in actions::catalog().iter().filter(|a| !a.2.is_empty()) {
                            ui.label(RichText::new(*keys).monospace().color(t.accent));
                            ui.label(*label);
                            ui.end_row();
                        }
                        for (k, l) in [
                            ("Entrée", "Lire le titre choisi"),
                            ("Suppr", "Retirer de la playlist"),
                            ("Ctrl+A", "Tout sélectionner"),
                            ("Ctrl+molette", "Changer l'échelle de l'interface"),
                        ] {
                            ui.label(RichText::new(k).monospace().color(t.accent));
                            ui.label(l);
                            ui.end_row();
                        }
                    });
                }
                Tab::About => {
                    ui.add_space(8.0);
                    ui.label(RichText::new(format!("36MusicPC {}", env!("CARGO_PKG_VERSION"))).size(22.0));
                    ui.label("Lecteur et gestionnaire de musique, écrit en Rust.");
                    ui.add_space(8.0);
                    ui.label("Tout reste sur cet ordinateur : aucun compte, aucune télémétrie, aucune connexion à Internet. Seuls un flux ou un appareil de votre réseau local peuvent être joints, à votre demande.");
                    ui.add_space(8.0);
                    let root = self.library.paths.root().to_path_buf();
                    dim(ui, &t, format!("Données : {}", root.display()));
                    if ui.button("Ouvrir le dossier des données").clicked() {
                        open_folder(&root);
                    }
                }
            }
        });
    }

    fn display(&mut self, ui: &mut Ui, t: &crate::theme::Theme) {
        section(ui, t, "Thème");
        ui.horizontal(|ui| {
            let current = self.config.ui.theme.clone();
            let shown =
                if current == AUTO { "Automatique (suit Windows)".to_string() } else { current.clone() };
            ComboBox::from_id_salt("theme").selected_text(shown).width(260.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.config.ui.theme, AUTO.into(), "Automatique (suit Windows)");
                for x in &self.themes.all {
                    ui.selectable_value(&mut self.config.ui.theme, x.name.clone(), &x.name);
                }
            });
            if ui.button("Personnaliser…").clicked() {
                self.dialog = Some(Dialog::theme(&self.theme));
            }
            if ui.button("Importer…").clicked() {
                self.background(
                    || rfd::FileDialog::new().add_filter("Thème", &["json"]).pick_file(),
                    |app, f| {
                        if let Some(f) = f {
                            let r = app.themes.import(&f);
                            if let Some(name) = app.check(r) {
                                app.config.ui.theme = name;
                                app.refresh_theme();
                            }
                        }
                    },
                );
            }
            if !ThemeStore::is_builtin(&current) && current != AUTO && ui.button("Supprimer").clicked() {
                let r = self.themes.delete(&current);
                self.check(r);
                self.config.ui.theme = AUTO.into();
            }
        });
        section(ui, t, "Présentation");
        let mut recolor = false;
        let u = &mut self.config.ui;
        egui::Grid::new("affichage").num_columns(2).spacing([20.0, 10.0]).show(ui, |ui| {
            ui.label("Mode");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut u.mode, Mode::Classic, "Classique");
                ui.selectable_value(&mut u.mode, Mode::Touch, "Tactile à molette");
            });
            ui.end_row();
            ui.label("Densité des listes");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut u.density, Density::Compact, "Compacte");
                ui.selectable_value(&mut u.density, Density::Normal, "Normale");
                ui.selectable_value(&mut u.density, Density::Airy, "Aérée");
            });
            ui.end_row();
            help::label(ui, t, "Couleur des titres", help::RANKS);
            ui.vertical(|ui| {
                if ui.checkbox(&mut u.quality_colors, "Selon la qualité du fichier").changed() {
                    recolor = true;
                }
                let ranks = crate::rank::Ranks::new(t, true);
                for rank in crate::rank::Rank::ALL {
                    let text = format!("{} : {}", rank.name(), rank.text());
                    ui.label(egui::RichText::new(text).size(t.font_size * 0.9).color(ranks.color(rank)));
                }
            });
            ui.end_row();
            help::label(ui, t, "Échelle", help::SCALE);
            // Pas de changement pendant le geste : le curseur se déplacerait sous la souris.
            let mut percent =
                ui.data_mut(|d| *d.get_temp_mut_or(egui::Id::unique("echelle"), u.scale * 100.0));
            let r =
                ui.add(Slider::new(&mut percent, 80.0..=200.0).step_by(5.0).suffix(" %").fixed_decimals(0));
            if r.dragged() {
                ui.data_mut(|d| d.insert_temp(egui::Id::unique("echelle"), percent));
            } else {
                if r.changed() || r.drag_stopped() {
                    u.scale = percent / 100.0;
                }
                ui.data_mut(|d| d.remove::<f32>(egui::Id::unique("echelle")));
            }
            ui.end_row();
            help::label(ui, t, "Qualité des animations", help::QUALITY);
            ui.horizontal(|ui| {
                for (q, name) in [
                    (Quality::Auto, "Automatique"),
                    (Quality::High, "Maximale"),
                    (Quality::Medium, "Moyenne"),
                    (Quality::Low, "Minimale"),
                ] {
                    ui.selectable_value(&mut u.quality, q, name);
                }
            });
            ui.end_row();
            help::label(ui, t, "Carte graphique au plus", help::SHARE);
            ui.add_enabled_ui(u.quality == Quality::Auto, |ui| {
                ui.horizontal(|ui| {
                    for (v, name) in help::SHARES {
                        ui.selectable_value(&mut u.gpu_limit, v, name);
                    }
                });
            });
            ui.end_row();
            help::label(ui, t, "Musique arrêtée", help::REST);
            ui.checkbox(&mut u.rest, "Arrêter aussi les animations");
            ui.end_row();
            help::label(ui, t, "Images par seconde", help::FPS);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut u.fps, Fps::Thirty, "30");
                ui.selectable_value(&mut u.fps, Fps::Sixty, "60");
                ui.selectable_value(&mut u.fps, Fps::Screen, "Celles de l'écran");
            });
            ui.end_row();
            ui.label("Mode tactile");
            ui.checkbox(&mut u.kiosk, "Toujours en plein écran");
            ui.end_row();
            ui.label("Sensibilité de la molette");
            ui.add(Slider::new(&mut u.wheel_sensitivity, 0.5..=2.0).step_by(0.1).fixed_decimals(1));
            ui.end_row();
        });
        if recolor {
            self.sync_ranks();
        }
        self.slideshow_settings(ui, t);
    }

    fn sound_settings(&mut self, ui: &mut Ui, t: &crate::theme::Theme) {
        section(ui, t, "Sortie");
        let mut out = self.config.audio.output.clone();
        egui::Grid::new("sortie").num_columns(2).spacing([20.0, 10.0]).show(ui, |ui| {
            help::label(ui, t, "Périphérique", help::DEVICE);
            let devices = &self.settings_cache.devices;
            let shown = match &out.device {
                None => "Celui de Windows".to_string(),
                Some(id) => devices
                    .iter()
                    .find(|d| d.id == *id)
                    .map_or("Périphérique absent".into(), |d| d.name.clone()),
            };
            ComboBox::from_id_salt("peripherique").selected_text(shown).width(340.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut out.device, None, "Celui de Windows");
                for d in devices {
                    ui.selectable_value(&mut out.device, Some(d.id.clone()), &d.name);
                }
            });
            ui.end_row();
            ui.label("Accès");
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    let r = ui.checkbox(&mut out.exclusive, "Mode exclusif (WASAPI)");
                    help::bubble(r, "Mode exclusif", help::EXCLUSIVE);
                    help::info(ui, t, "Mode exclusif", help::EXCLUSIVE);
                });
                ui.horizontal(|ui| {
                    let r = ui.add_enabled(
                        out.exclusive,
                        egui::Checkbox::new(&mut out.dop, "Envoyer le DSD tel quel (DoP)"),
                    );
                    help::bubble(r, "DSD et DoP", help::DSD);
                    help::info(ui, t, "DSD et DoP", help::DSD);
                });
            });
            ui.end_row();
            help::label(ui, t, "En cours", help::CURRENT);
            dim(
                ui,
                t,
                if self.state.output.is_empty() { "Fermée".into() } else { self.state.output.clone() },
            );
            ui.end_row();
        });
        if out != self.config.audio.output {
            self.config.audio.output = out.clone();
            self.player.set_output(out);
        }
        section(ui, t, "Enchaînement et volume");
        let a = &mut self.config.audio;
        egui::Grid::new("enchainement").num_columns(2).spacing([20.0, 10.0]).show(ui, |ui| {
            help::label(ui, t, "Fondu entre les titres", help::CROSSFADE);
            if ui
                .add(Slider::new(&mut a.crossfade, 0.0..=12.0).step_by(0.5).suffix(" s").fixed_decimals(1))
                .changed()
            {
                self.player.set_crossfade(a.crossfade);
            }
            ui.end_row();
            ui.label("");
            dim(ui, t, "À 0, les titres s'enchaînent sans blanc. Un album suivi n'est jamais fondu.");
            ui.end_row();
            help::label(ui, t, "Égaliser le volume", help::NORMALIZE);
            ui.horizontal(|ui| {
                let before = a.normalize;
                ui.selectable_value(&mut a.normalize, Normalize::Off, "Non");
                ui.selectable_value(&mut a.normalize, Normalize::Track, "Par titre");
                ui.selectable_value(&mut a.normalize, Normalize::Album, "Par album");
                if a.normalize != before {
                    self.player.set_normalize(a.normalize);
                }
            });
            ui.end_row();
        });
        ui.add_space(10.0);
        help::label(ui, t, "Égaliseur", help::EQUALIZER);
        self.equalizer(ui, t);
    }

    fn library_settings(&mut self, ui: &mut Ui, t: &crate::theme::Theme) {
        section(ui, t, "Dossiers de musique");
        for d in self.library.folders().unwrap_or_default() {
            ui.horizontal(|ui| {
                ui.label(d.display().to_string());
                if !d.is_dir() {
                    dim(ui, t, "(absent)");
                }
                if ui.small_button("Retirer").on_hover_text("Les fichiers restent sur le disque.").clicked() {
                    let r = self.library.remove_folder(&d);
                    self.check(r);
                }
            });
        }
        ui.horizontal(|ui| {
            if ui.button("Ajouter un dossier…").clicked() {
                self.pick_folder();
            }
            let running = self.loading.since.is_some();
            if ui.add_enabled(!running, egui::Button::new("Analyser maintenant")).clicked() {
                self.start_scan(true);
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.config.library.watch, "Suivre les changements dans ces dossiers");
            help::info(ui, t, "Suivi des dossiers", help::WATCH);
        });
        ui.horizontal(|ui| {
            if ui.checkbox(&mut self.config.library.analyze, "Étudier le son en arrière-plan").changed() {
                self.analysis.enabled.store(self.config.library.analyze, Ordering::Relaxed);
            }
            help::info(ui, t, "Étude du son", help::ANALYSIS);
        });
        section(ui, t, "Fichiers audio de Windows");
        let (registered, chosen) = self.settings_cache.default_app;
        let total = assoc::EXTENSIONS.len();
        ui.label(match chosen {
            0 => "Vos fichiers audio s'ouvrent avec un autre programme.".to_string(),
            n if n == total => "Tous vos fichiers audio s'ouvrent avec 36MusicPC.".into(),
            n => format!("36MusicPC ouvre {n} formats audio sur {total}."),
        });
        ui.horizontal(|ui| {
            if ui.button("Ouvrir tous les fichiers audio avec 36MusicPC…").clicked() {
                self.become_default();
            }
            if registered && ui.button("Ne plus proposer 36MusicPC").clicked() {
                assoc::unregister();
                self.settings_cache.read = None;
            }
        });
        dim(
            ui,
            t,
            "Windows ouvre sa page de réglages : cliquez-y sur « Définir par défaut » pour confirmer.",
        );
        section(ui, t, "Rangement");
        ui.horizontal(|ui| {
            if ui
                .button("Ranger toute la bibliothèque…")
                .on_hover_text("Un aperçu est montré avant tout changement.")
                .clicked()
            {
                self.dialog = Some(Dialog::organize(self, self.snapshot.tracks.clone()));
            }
            if ui.button("Chercher les doublons").clicked() {
                self.go(View::Duplicates);
            }
            let can_undo = self.library.paths.undo().exists();
            if ui.add_enabled(can_undo, egui::Button::new("Annuler le dernier rangement")).clicked() {
                let lib = self.library.clone();
                self.background(
                    move || organize::undo(&lib),
                    |app, r| {
                        if let Some(n) = app.check(r) {
                            app.info(format!("{n} fichiers remis à leur place"));
                        }
                    },
                );
            }
        });
    }

    /// Déclare 36MusicPC, puis laisse l'utilisateur confirmer dans Windows.
    pub fn become_default(&mut self) {
        let r = assoc::register().and_then(|()| assoc::open_settings());
        self.check(r);
        self.settings_cache.read = None;
    }

    fn find_servers(&mut self) {
        if std::mem::replace(&mut self.settings_cache.searching, true) {
            return;
        }
        let extra = self.config.voice.server.clone();
        self.background(
            move || m36_ia::local::detect(extra.as_deref()),
            |app, found| {
                app.settings_cache.searching = false;
                app.settings_cache.servers = Some(found);
            },
        );
    }

    fn local_ai(&mut self, ui: &mut Ui, t: &crate::theme::Theme) {
        ui.add_space(10.0);
        help::label(ui, t, "IA de cet ordinateur", help::SERVER);
        let found = self.settings_cache.servers.clone().unwrap_or_default();
        let v = &mut self.config.voice;
        let label = |f: &str, m: &str| format!("{f} · {}", m.rsplit(['/', '\\']).next().unwrap_or(m));
        let shown = match (&v.server, &v.model) {
            (None, _) => "Aucune : commandes simples seulement".into(),
            (Some(a), m) => {
                let name = found.iter().find(|f| f.address == *a).map_or(a.as_str(), |f| f.name.as_str());
                label(name, m.as_deref().unwrap_or("premier modèle"))
            }
        };
        ui.horizontal(|ui| {
            ComboBox::from_id_salt("ia").width(400.0).selected_text(shown).show_ui(ui, |ui| {
                if ui.selectable_label(v.server.is_none(), "Aucune : commandes simples seulement").clicked() {
                    (v.server, v.model) = (None, None);
                }
                for f in &found {
                    for m in &f.models {
                        let on = v.server.as_ref() == Some(&f.address) && v.model.as_ref() == Some(m);
                        if ui.selectable_label(on, label(&f.name, m)).clicked() {
                            (v.server, v.model) = (Some(f.address.clone()), Some(m.clone()));
                        }
                    }
                }
            });
        });
        ui.horizontal(|ui| {
            let busy = self.settings_cache.searching;
            if ui.add_enabled(!busy, egui::Button::new("Chercher")).clicked() {
                self.find_servers();
            }
            let e = egui::TextEdit::singleline(&mut self.settings_cache.address)
                .hint_text("autre adresse : http://127.0.0.1:8080")
                .desired_width(250.0);
            ui.add(e);
            let address = self.settings_cache.address.trim().to_string();
            if ui.add_enabled(!address.is_empty(), egui::Button::new("Relier")).clicked() {
                (self.config.voice.server, self.config.voice.model) = (Some(address), None);
                self.find_servers();
            }
            if busy {
                ui.spinner();
            } else if found.is_empty() {
                dim(ui, t, "Aucun serveur ouvert.");
            }
        });
        dim(
            ui,
            t,
            "Ouvrez Ollama, LM Studio ou llama.cpp, puis choisissez son modèle. L'IA ne reçoit que votre demande et des informations sur vos titres. Elle peut chercher, lire, créer des playlists et changer l'affichage, jamais modifier un fichier.",
        );
    }

    fn voice(&mut self, ui: &mut Ui, t: &crate::theme::Theme) {
        let before = self.config.voice.clone();
        self.local_ai(ui, t);
        section(ui, t, "Reconnaissance vocale");
        let m = self.settings_cache.models.clone();
        let name = |p: &Option<std::path::PathBuf>| {
            p.as_ref().map(|p| p.file_name().unwrap_or_default().to_string_lossy().into_owned())
        };
        egui::Grid::new("modeles").num_columns(2).spacing([20.0, 8.0]).show(ui, |ui| {
            help::label(ui, t, "Modèle whisper", help::WHISPER);
            dim(ui, t, name(&m.whisper).unwrap_or_else(|| "absente : ajoutez ggml-small.bin".into()));
            ui.end_row();
        });
        dim(ui, t, "Rien n'est téléchargé. Par écrit (Ctrl+K), l'assistant fonctionne sans ce modèle.");
        let dir = self.library.paths.models();
        if ui.button("Ouvrir le dossier des modèles").clicked() {
            open_folder(&dir);
        }
        section(ui, t, "Écoute");
        let v = &mut self.config.voice;
        egui::Grid::new("ecoute").num_columns(2).spacing([20.0, 10.0]).show(ui, |ui| {
            ui.label("Micro");
            ComboBox::from_id_salt("micro")
                .width(340.0)
                .selected_text(v.microphone.clone().unwrap_or_else(|| "Celui de Windows".into()))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut v.microphone, None, "Celui de Windows");
                    for x in &self.settings_cache.microphones {
                        ui.selectable_value(&mut v.microphone, Some(x.clone()), x);
                    }
                });
            ui.end_row();
            help::label(ui, t, "Mot d'éveil", help::WAKE);
            ui.horizontal(|ui| {
                ui.add_enabled(
                    m.whisper.is_some(),
                    egui::Checkbox::new(&mut v.wake, "Écouter en permanence"),
                )
                .on_disabled_hover_text("Demande le modèle de reconnaissance vocale.");
                ui.add(egui::TextEdit::singleline(&mut v.wake_word).desired_width(130.0));
            });
            ui.end_row();
            ui.label("Sans mot d'éveil");
            dim(ui, t, "Tenez F9 pour parler, ou cliquez sur le micro.");
            ui.end_row();
            ui.label("Réponses");
            ui.checkbox(&mut v.speak, "Lues à voix haute");
            ui.end_row();
        });
        if before != self.config.voice {
            self.assistant.configure(self.config.voice.clone());
        }
        section(ui, t, "Exemples");
        dim(
            ui,
            t,
            "« Pause » · « Baisse le volume de 20 % » · « Lance la playlist Soirée » · « Joue » suivi d'un artiste · « Fais-moi découvrir des titres peu écoutés » · « Ton avis sur cette musique ? » · « Qu'est-ce qui ressemble à ça ? »",
        );
    }
}

pub fn open_folder(dir: &std::path::Path) {
    let _ = std::fs::create_dir_all(dir);
    if let Err(e) = std::process::Command::new(m36_core::paths::explorer()).arg(dir).spawn() {
        tracing::warn!("Explorateur : {e}");
    }
}
