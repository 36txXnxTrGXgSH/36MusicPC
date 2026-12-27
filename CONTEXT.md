# 36MusicPC — contexte de travail

À lire avant toute tâche, avec la spec du domaine touché (`specs/<domaine>.md`). Rien d'autre n'est nécessaire.

## État

Version 1.4.1. Sprints 0 à 9 faits, moteur visuel avancé compris (`specs/moteur-visuel.md`) : analyse, scènes, mondes 3D, boucle et extraits, jeux. Le serveur (sprint 10) n'est pas commencé : seuls ses traits existent, dans `src/core/remote_traits.rs`.

## Où toucher

| Besoin | Fichier |
|---|---|
| Nouveau format audio | `src/core/audio/decode.rs` |
| Nouvelle commande de lecture | `playback::Command`, puis `Player::execute` |
| Nouvelle animation | une struct `Visualizer` dans `src/visuals/`, une ligne dans `registry()` ; un monde 3D dans `world/` |
| Nouvelle scène | un `.ron` dans `src/visuals/engine/scenes/`, une ligne dans `engine/scene.rs` |
| Menu du clic droit, table visuelle, vidéo | `src/ui/vue/` |
| Mesure sur le son en direct | `SoundFrame` dans `src/analyse/live.rs` ; sur tout le morceau : `map.rs` (augmenter `VERSION`) |
| Format d'extrait | `plan()` dans `src/core/audio/export/mod.rs` |
| Règles d'un jeu | `src/jeux/` ; dessin dans `src/ui/jeu/`, touches dans `jeu/keys.rs` ; rendu 3D de Glisse dans `src/visuals/glisse/` |
| Décor ou véhicule de Glisse | `Place` ou `Craft` dans `src/jeux/glide.rs`, dessin dans `glisse/decor.rs` et `glisse.wgsl` |
| Environnement de Plateforme | `Env` dans `src/visuals/platform/env.rs`, un nom dans `variants()` ; personnages dans `art.rs` |
| Famille d'une animation | `Family` dans `src/visuals/lib.rs` ; `family:` dans une scène `.ron` |
| Consommation, cadence, mise au repos | `engine/pace.rs` (paliers), `src/ui/usage.rs` (mesure), `App::breathe` et `watch_cover` dans `src/ui/vue/mod.rs` |
| Nouvelle variante | un nom dans `Kind::variants()` et un `case` dans le shader ; réglages dans `src/ui/looks.rs` |
| Effet du diaporama | `STYLES` dans `slideshow.rs`, `case` dans `photo.wgsl` ; silhouette dans `subject.rs` |
| Explication d'une option | `src/ui/help.rs` |
| Nouveau thème | un JSON dans `src/ui/themes/`, une ligne dans `theme.rs` |
| Nouvelle phrase comprise | `src/ia/rules.rs`, réponse dans `brain.rs` |
| Nouvel outil pour l'IA locale | `src/ia/tools.rs` : `specs` et `run` ; jamais d'outil qui touche aux fichiers |
| Fichiers ouverts depuis Windows | `App::open_paths`, `src/core/inbox.rs`, `src/ui/assoc.rs` (et les mêmes clés dans `packaging/36MusicPC.wxs`) |
| Nouvelle action (menu, raccourci, palette) | `src/ui/actions.rs`, une seule fois |
| Nouveau réglage | `Config` dans `src/core/config.rs`, affichage dans `src/ui/settings.rs` |

## Commandes

```
cargo test -p m36-core            un domaine à la fois
cargo test --workspace            tout
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
cargo run -- --donnees <dossier> <dossier de musique>
cargo run -- --donnees <dossier> --capture <images> <musique>    tous les écrans en PNG, sans son
cargo run -- --donnees <dossier> --gestes <musique>              clics et touches simulés, sans son
```

`M36_ECRANS=diaporama,reglages` limite les captures ; `M36_IMAGES` et `M36_IMAGE` choisissent le dossier et la première image, `M36_TAILLE=520x420` la fenêtre.
Carte graphique (libre) : `cargo test -p m36-visuals --release gpu_ -- --ignored --nocapture --test-threads 1`.
Vitesse des calculs : `cargo bench`. Épreuves d'ensemble avec seuils : `cargo test --test epreuves -- --nocapture` (`M36_LONG=1` pour 30 min de lecture).
Sans carte graphique : `M36_CARTE=basic` prend le rendu logiciel de Windows.
Fils : `RUSTFLAGS="--cfg loom" cargo test -p m36-analyse --release loom`.
Les longs essais sont `#[ignore]` : `M36_MUSIQUE=<dossier> cargo test --test real_library -- --ignored`.
IA locale : `M36_IA=http://127.0.0.1:<port> M36_MUSIQUE=<démo> cargo test --test local_ai -- --ignored --nocapture`.
`--gestes` attend la bibliothèque de démonstration : `python tests/demo.py <ffmpeg.exe> <dossier>`.

## Pièges connus

- Tout travail long passe par `App::background` : l'interface ne lit jamais un gros fichier elle-même.
- Le rappel audio n'alloue pas et ne prend pas de verrou bloquant.
- Une analyse lancée par l'interface passe par `App::start_scan` ; `scan::scan` pose lui-même `running`.
- Un `Track` d'identifiant négatif est un fichier hors bibliothèque : rien à écrire en base.
- `DragAndDrop::take_payload` vide le glissement même si le type diffère : tester `has_payload_of_type` avant.
- IA locale : le premier tour impose un outil (`tool_choice: required`), sinon le modèle annonce des actions qu'il n'a pas faites.
- Dans les shaders, pas de hachage à base de `sin` : le résultat change d'un pixel à l'autre.
- Ne pas poser `override_text_color` dans egui : le texte des boutons choisis deviendrait illisible.
- Les glyphes viennent des polices Windows : vérifier un nouveau code dans `fonts.rs` sur une capture.
- Les shaders se construisent à la première utilisation, dans un fil à part (près de 2 s pour le diaporama).
- `--gestes` a une horloge simulée, mais reste lent si la carte graphique est occupée par un autre programme.
- Avant un essai sur la carte graphique, vérifier qu'elle est libre (`nvidia-smi`) et fermer l'application normalement : un pilote saturé peut bloquer l'écran.
- Le pourcentage du Gestionnaire des tâches dépend de la fréquence de la carte, 210 MHz au repos et 1 900 en charge : comparer aussi les watts (`nvidia-smi`).
- Vulkan seul (`backends()`) : DirectX 12 ouvert en plus coûte 40 Mo et ralentit la construction des shaders.
- Une vue qui ne bouge plus ne demande plus d'image ; sinon la carte travaille pour rien.
- La vue des jeux couvre toute la fenêtre : un raccourci simple n'y passe pas (`actions.rs`).
- `vue.rect` est vide pendant le traitement des raccourcis : tester l'affichage plus tard dans l'image.
- Une position dans un fichier se calcule d'après l'horodatage des paquets, jamais d'après la durée annoncée.
- Aucune crate réseau : `tests/offline.rs` échoue sinon.

## Fin de tâche

Critères dans `TASKS.md`. Mettre à jour `STATE.json`, et ce fichier seulement si un piège ou un point d'entrée change.
