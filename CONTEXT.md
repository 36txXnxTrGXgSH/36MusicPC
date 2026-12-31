# 36MusicPC — contexte de travail

À lire avant toute tâche, avec la spec du domaine touché (`specs/<domaine>.md`). Rien d'autre n'est nécessaire.

## État

Version 1.11.0, en ligne depuis le 1er janvier 2027. Licence propriétaire depuis la 1.7.0 (`docs/LICENSING.md`). Sprints 0 à 9 faits, moteur visuel avancé compris (`specs/moteur-visuel.md`) : analyse, scènes, mondes 3D, boucle et extraits, jeux. Le serveur (sprint 10) n'est pas commencé : seuls ses traits existent, dans `src/core/remote_traits.rs`.

## Où toucher

| Besoin | Fichier |
|---|---|
| Nouveau format audio | `src/core/audio/decode.rs` |
| Nouvelle commande de lecture | `playback::Command`, puis `Player::execute` |
| Nouvelle animation | une struct `Visualizer` dans `src/visuals/`, une ligne dans `registry()` ; un monde 3D dans `world/` |
| Nouvelle scène | un `.ron` dans `src/visuals/engine/scenes/`, une ligne dans `engine/scene.rs` |
| Menu du clic droit, table visuelle, vidéo | `src/ui/vue/` |
| Mesure sur le son en direct | `SoundFrame` dans `src/analyse/live.rs` ; sur tout le morceau : `map.rs` (augmenter `VERSION`) |
| Ce que suivent les animations | `Pulse` et la recherche des frappes dans `src/analyse/hits.rs`, lecture dans `TrackMap::strike` et `accent`, choix dans `src/ui/pulse.rs` |
| Montées, drops, pauses, accents, contretemps | `src/analyse/events.rs` ; style dans `style.rs`, voix écartée dans `voice.rs`, confiance du tempo dans `rhythm::trust` |
| Effet d'un événement sur toutes les animations | une ligne dans `LINKS`, `src/visuals/engine/react.rs` ; tableau dans `specs/rythme.md` |
| Texte animé | `src/visuals/text/` et `shaders/text/` ; panneau dans `src/ui/words.rs` ; règles dans `specs/texte.md` |
| Événements et notes de jeu dans le diaporama | `src/visuals/cue.rs` |
| Format d'extrait | `plan()` dans `src/core/audio/export/mod.rs` |
| Règles d'un jeu | `src/jeux/` (chiffres dans `specs/jeux.md`) ; dessin dans `src/ui/jeu/`, touches dans `jeu/keys.rs` ; rendu 3D de Glisse dans `src/visuals/glisse/` |
| Décor ou véhicule de Glisse | `Place` ou `Craft` dans `src/jeux/glide.rs`, dessin dans `glisse/decor.rs` et `glisse.wgsl` |
| Environnement de Plateforme | `Env` dans `src/visuals/platform/env.rs`, un nom dans `variants()`, un pays dans `Env::of` ; personnages dans `art.rs` ; monde déjà posé dans `world.rs` |
| Heure, météo et lieux des paysages | `src/visuals/climate.rs` ; ciel des shaders dans `sky.wgsl`, paysages dans `photo/decor.wgsl` ; dans Glisse, `glisse/trip.rs` |
| Scratch du vinyle | son dans `src/core/audio/scratch.rs` (`Tape`, `Platter`) et `mixer.rs` ; main, bandeau et coupures dans `src/ui/platine.rs` ; dessin dans `vinyl.rs` et `deck.wgsl` ; règles dans `specs/audio.md` |
| Ciel, train, plage, espace, téléviseur, affiches | `gazers`, `train` + `rail`, `shore` + `coast`, `orbit` + `earth`, `planets`, `tube` + `set`, `posters` + `wall` (`.wgsl`) ; personnages dans `people.wgsl` |
| Lettres dessinées dans un shader | `src/visuals/letters.rs` et `letters.wgsl` ; `python outils/lettres.py "MOT"` prépare un mot |
| Maison, buée, peinture | `house.wgsl`, `mist.wgsl`, `paint.wgsl` ; buée et miroir communs dans `steam.wgsl` et `photo/miroir.wgsl` |
| Dessin animé (impacts, fumées, explosions) | fonctions dans `trucages.wgsl`, scènes dans `cel.wgsl`, effets dans `photo/` ; fiche des onze procédés dans `specs/trucages.md` |
| Lumières de scène | `lumieres.wgsl` (masque, faisceaux), lieux dans `scenes_lumiere.wgsl`, effets dans `photo/` ; catalogue et idées dans `specs/lumieres.md` |
| Qualité du rendu (ombres, lumière, étalonnage) | bilan des quatorze techniques et trois améliorations proposées, à ne pas commencer sans accord, dans `specs/rendu.md` |
| Police d'un mot | une ligne dans `FONTS`, `src/visuals/text/glyphs.rs` ; matières communes dans `shaders/text/base.wgsl` |
| Famille d'une animation | `Family` dans `src/visuals/lib.rs` ; `family:` dans une scène `.ron` |
| Consommation, cadence, mise au repos | `engine/pace.rs` (paliers, images par seconde calées sur l'écran), `App::schedule`, `src/ui/usage.rs` (relevés), `src/ui/measure.rs` (`--mesure`), `App::breathe` et `watch_cover` dans `src/ui/vue/mod.rs` |
| Nouvelle variante | un nom dans `Kind::variants()` et un `case` dans le shader ; réglages dans `src/ui/looks.rs` |
| Effet du diaporama | un `.wgsl` dans `shaders/photo/`, une ligne dans `effect()` (`gpu.rs`), `STYLES`, `SHELVES` et `NEEDS` (`slideshow.rs`) ; règles dans `specs/diaporama.md` ; silhouette dans `subject.rs` |
| Effet à la pose de la carte (table de jeu) | une fonction dans `shaders/photo/poses.wgsl`, un nom dans `POSES` (`slideshow.rs`) ; `M36_POSE` le force dans `gpu_diaporama` |
| Tirage des effets, cases cochées | `src/visuals/deal.rs`, `src/ui/words.rs`, `VisualLook` dans `config.rs` |
| Diffusion Bluetooth et réseau local | `src/core/cast/`, fenêtre dans `src/ui/cast.rs`, règles dans `specs/audio.md` |
| Mini lecteur | `src/ui/mini.rs` |
| Couleur de qualité | `src/ui/rank.rs` |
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
cargo run -- --donnees <dossier> --mesure <rapport> <musique>    consommation de chaque vue en 5 min, puis un rapport
cargo run -- --donnees <dossier> --gestes <musique>              clics et touches simulés, sans son
```

`M36_ECRANS=diaporama,reglages` limite les captures ; `M36_IMAGES` et `M36_IMAGE` choisissent le dossier et la première image, `M36_TAILLE=520x420` la fenêtre.
`M36_VUES=plage,train+texte` avec `--mesure` : ces animations seules, avec ou sans texte, relevées deux fois chacune.
`M36_EFFETS=1` avec `--mesure` : chaque effet du diaporama, l'un après l'autre. `gpu_diaporama` : la même chose sans la fenêtre, avec une image de chaque effet (`M36_SORTIE=<dossier>`).
`gpu_texte` : chaque effet de texte, seul, sur une animation et dans une photo (`M36_MOTS`, `M36_USAGE`, `M36_EFFET`).
`M36_GESTE=vinyle` avec `--gestes` : ces gestes seuls. `M36_MAIN="1.5,0.8"` dans les essais de la carte : vitesse et chaleur du scratch ; `M36_CIEL` : heure, nuages, pluie.
Carte graphique (libre) : `cargo test -p m36-visuals --release gpu_ -- --ignored --nocapture --test-threads 1`.
Vitesse des calculs : `cargo bench`. Épreuves d'ensemble avec seuils : `cargo test --test epreuves -- --nocapture` (`M36_LONG=1` pour 30 min de lecture).
Sans carte graphique : `M36_CARTE=basic` prend le rendu logiciel de Windows.
Fils : `RUSTFLAGS="--cfg loom" cargo test -p m36-analyse --release loom`.
Les longs essais sont `#[ignore]` : `M36_MUSIQUE=<dossier> cargo test --test real_library -- --ignored`.
IA locale : `M36_IA=http://127.0.0.1:<port> M36_MUSIQUE=<démo> cargo test --test local_ai -- --ignored --nocapture`.
Le programme publié est `target\dist\release\36musicpc.exe` ; `target\release` n'est qu'une construction de travail, à ne pas essayer à sa place.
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
- Sans carte graphique, une image coûte près de 170 ms et Windows occupe tous les cœurs pour rien : `usage::few_cores` en laisse deux, et `App::logic` redessine moins souvent.
- whisper.cpp se compile par défaut pour le processeur de la machine de fabrication (AVX2) : `empaqueter.ps1` l'interdit et le vérifie, sinon l'exe s'arrête net sur un processeur ancien.
- Le monde de Plateforme et la route de Glisse ne se refont jamais : une case posée est figée, et seul ce qui est encore hors de vue suit un autre morceau.
- Une vue qui ne bouge plus ne demande plus d'image ; sinon la carte travaille pour rien.
- La vue des jeux couvre toute la fenêtre : un raccourci simple n'y passe pas (`actions.rs`).
- `vue.rect` est vide pendant le traitement des raccourcis : tester l'affichage plus tard dans l'image.
- Une position dans un fichier se calcule d'après l'horodatage des paquets, jamais d'après la durée annoncée.
- Une cadence se compte en balayages de l'écran (`usage::refresh`, `Pace::interval`), jamais en millisecondes fixes : sinon les images durent tantôt 4, tantôt 5 balayages.
- Le tempo ne dit pas où ça frappe : une animation suit `SoundFrame::beat` et `since`, déjà réglés sur la source choisie, jamais la grille des temps.
- `Rules::Avoid` se lit « avoid » : « dodge » est l'ancien nom de Mono dans les réglages.
- Aucune crate réseau : `tests/offline.rs` échoue sinon.

## Fin de tâche

Critères dans `TASKS.md`. Mettre à jour `STATE.json`, et ce fichier seulement si un piège ou un point d'entrée change.
