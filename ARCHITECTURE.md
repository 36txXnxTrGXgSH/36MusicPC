# 36MusicPC — architecture

Lecteur et gestionnaire de musique Windows, local, 100 % Rust. À lire une fois ; ensuite `CONTEXT.md` suffit.

## Arborescence

| Dossier | Crate | Rôle |
|---|---|---|
| `src/analyse/` | `m36-analyse` | Bandes, timbre, tonalité, attaques et tempo : en direct (`live`) et pour tout le morceau (`map`). Rien de Windows |
| `src/jeux/` | `m36-jeux` | Partitions, jugement, score, calage. Aucun affichage, aucune horloge |
| `src/core/audio/` | `m36-core` | Décodage (`decode.rs` + `dsd`, `midi`, `mf`), DSP (`dsp`, `stretch`), sorties (`output`, `wasapi_exclusive`), moteur (`engine`), scratch (`scratch`), fil d'analyse (`listen`), extraits (`export/`) |
| `src/core/video.rs` | `m36-core` | Vidéo H.264 + AAC par Media Foundation |
| `src/core/playback/` | `m36-core` | File (`queue`), contrat `PlaybackController`, `Player` qui relie file + moteur + bibliothèque |
| `src/core/library/` | `m36-core` | SQLite (`db`), analyse des dossiers (`scan`), playlists, tags, analyse sonore, paroles, surveillance |
| `src/core/remote_traits.rs` | `m36-core` | Traits du futur serveur, non implémentés |
| `src/visuals/` | `m36-visuals` | Trait `Visualizer`, registre, shaders WGSL, images et GIF, silhouette ; couches, règles et qualité (`engine/`), mondes 3D (`world/`), route de Glisse (`glisse/`), petit héros (`platform/`), heure, météo et lieux (`climate.rs`) |
| `src/ia/` | `m36-ia` | Micro, transcription, compréhension (règles puis IA locale), voix, avatar |
| `src/ui/` | `m36-ui` | Fenêtre egui, thèmes, modes classique et tactile, réglages ; vue de lecture (`vue/`), jeux (`jeu/`) |
| `src/main.rs` | `musicpc36` | Journal, dossiers de données, lancement (`36musicpc.exe`) |

Dépendances à sens unique : `ui → visuals, ia → core → jeux → analyse` ; `visuals` lit aussi `jeux`, pour dessiner Glisse et les effets tirés des jeux. Le cœur ne connaît ni egui ni la fenêtre.

## Contrats publics

- `playback::PlaybackController` : seul point d'entrée pour piloter la lecture. L'interface, la voix, les touches média et le futur serveur passent par `Command`.
- `audio::Source` : `info()`, `read(&mut Vec<f32>) -> bool`, `seek(secs)`. Toujours stéréo f32 entrelacée, à la fréquence du fichier.
- `library::Library` : base ouverte derrière un verrou ; identifiants `i64` stables, exposables plus tard par une API.
- `visuals::Visualizer` : `info()`, `paint(&mut self, ui, rect, &Frame)`. Un mode = une struct enregistrée dans `registry()`.
- `analyse::{SoundFrame, TrackMap}` : ce que les animations et les jeux savent du son. `TrackMap` est gardée en base, avec un numéro de version.
- `export::{plan, export}` : méthode retenue pour un extrait, puis écriture à côté du fichier d'origine.
- `ia::AvatarRenderer` : reçoit les `AvatarState` ; aucune implémentation graphique imposée.
- `core::avatar::AvatarState` : états du visage, partagés entre `ia` et `visuals`.
- `remote_traits::{RemoteControlBackend, StreamingBackend}` : non implémentés.

## Fils d'exécution

1. Interface (egui). Ne fait jamais d'entrée-sortie disque longue.
2. Moteur : décode, enchaîne, rééchantillonne et remplit un tampon circulaire par platine.
3. Rappel audio (cpal ou WASAPI) : mélange, EQ, volume. Sans allocation ni verrou bloquant.
4. Analyse en direct : toutes les 5 ms, sans réservation de mémoire ; dort si aucune animation n'est visible.
5. Travailleurs : cartes des morceaux, construction des shaders, vidéo, analyse des dossiers, analyse sonore, pochettes, IA.

La position affichée vient du nombre d'échantillons **réellement joués**, comparé à des repères posés par le moteur : elle reste juste pendant un enchaînement ou un fondu.

## Décisions structurantes

- **UI : egui/eframe + wgpu.** Mode immédiat adapté au theming à chaud et aux listes longues ; accès direct à wgpu pour les visualiseurs ; tactile et accesskit intégrés. slint impose un DSL et une licence plus contraignante, iced et gpui ont des API moins stables.
- **Un crate par dossier de `src/`.** Garde l'arborescence demandée et permet `cargo test -p m36-core` sans compiler l'interface.
- **Paquet nommé `musicpc36`.** Cargo refuse un nom de paquet commençant par un chiffre ; l'exécutable s'appelle bien `36musicpc.exe`.
- **Moteur maison plutôt que rodio.** L'enchaînement à l'échantillon près, le fondu, les platines et la position exacte demandent la main sur le tampon.
- **rusqlite (SQLite embarqué).** Synchrone, sans runtime async ; sqlx aurait amené tokio, interdit ici.
- **Recherche en mémoire.** Une bibliothèque de 50 000 titres tient en RAM : fuzzy instantané, sans index FTS à synchroniser.
- **Sorties.** Partagé via cpal ; exclusif via WASAPI direct, car cpal ne le propose pas. ASIO demande le SDK Steinberg, non redistribuable : fonctionnalité cargo `asio`, éteinte par défaut.
- **WMA par Media Foundation.** Aucun décodeur Rust n'existe ; le composant est fourni par Windows.
- **DSD.** Converti en PCM par défaut, DoP possible en mode exclusif.
- **Voix (TTS) : synthèse intégrée à Windows (WinRT).** Écart assumé avec `piper`/`sherpa` : hors ligne, voix française déjà présente, 0 Mo de modèle et pas de DLL ONNX.
- **IA locale : un serveur déjà présent sur le PC.** Dialogue « chat completions » en HTTP simple vers la boucle locale seulement, avec des outils internes. Aucun modèle embarqué ni téléchargé, aucune crate réseau.
- **Diffusion sans crate réseau** (`src/core/cast/`) : UPnP AV tient en texte sur `std::net`. On envoie ce qui est joué plutôt que le fichier : égaliseur, fondu, file et platines fonctionnent sans rien réécrire. Google Cast et AirPlay demanderaient chiffrement et protocoles propres.
- **Mini lecteur en fenêtre différée d'egui** : il se redessine sans la grande fenêtre, par un état partagé court.
- **Une seule instance.** Un second lancement dépose les fichiers à ouvrir dans `ouvrir\` puis se ferme ; la fenêtre ouverte les lit.
- **Modèles IA jamais téléchargés par l'application.** Elle lit `modeles\` ; sans modèle, les commandes tapées et les règles fonctionnent.
- **Config en TOML, thèmes en JSON.** TOML lisible à la main ; JSON pour l'échange de thèmes.
- **Images : crate `image`, `resvg` pour le SVG, puis WIC.** WIC, fourni par Windows, ouvre HEIC, AVIF, JPEG XL et RAW quand leurs extensions sont installées.
- **Silhouette sans modèle.** Couleur, contraste et netteté désignent le sujet ; un score trop faible l'écarte plutôt que d'afficher un mauvais contour.
- **Couches composées par nos soins.** Chaque animation dessine dans une image prise dans une réserve, puis un seul shader mélange. Pas d'ECS : huit couches au plus.
- **Pistes et Cibles dessinés par egui**, au-dessus de l'animation assombrie : quelques centaines de formes par image. **Glisse a son rendu 3D** (`visuals/glisse/`), et egui y pose les textes. Les règles restent sans affichage dans `m36-jeux`.
- **Plateforme calculée par le processeur** : une image de 216 pixels de haut, agrandie sans lissage. 0,5 ms par image, 0,8 pendant le passage d'un décor à l'autre, et de vrais gros pixels.
- **Un monde qui ne se recharge pas.** Plateforme pose ses cases à droite de l'écran et ne les refait jamais : autre morceau, avance rapide ou autre tempo se raccordent hors de vue. Glisse fixe son voyage au départ.
- **Un seul climat** (`climate.rs`) : l'heure, les nuages, la pluie et le lieu avancent par petits pas, d'après les sections et le genre du morceau. La maison, Plateforme et les jeux du diaporama le partagent.
- **Effets du diaporama : un shader par effet**, tous sur la même base (`shaders/photo/base.wgsl`). Seul l'effet affiché est construit, le suivant l'est d'avance. L'image suivante et les vignettes du dossier ne sont chargées que si l'effet s'en sert.
- **Les animations suivent les frappes, pas la grille.** Sur de vrais morceaux, une attaque des graves ne tombe qu'une fois sur trois sur un temps. La carte du morceau range donc grosse caisse, caisse claire, charleston, basse, mélodie, accents et drops, et l'utilisateur choisit.
- **Un tempo douteux n'est pas suivi.** Chaque passage porte une confiance ; sous 55 %, les accents et l'énergie remplacent la grille.
- **Voix filtrée, pas séparée.** Un séparateur de sources est un modèle d'IA lourd, exclu de l'application ; deux indices (centre du son, hauteur qui glisse) suffisent à l'écarter des animations.
- **Réactions communes en une table** (`engine/react.rs`), au lieu d'un réglage dans chaque animation.
- **Lettres en champs de distances** (`text/glyphs.rs`), tirées des polices de Windows par `skrifa`, seule crate ajoutée, déjà présente dans l'arbre d'egui.
- **Dessin animé et lumières en fonctions pures.** Ni image gardée d'un passage à l'autre, ni simulation : la même seconde du même morceau redonne le même dessin, et revenir en arrière marche. Une fumée simulée coûterait deux textures d'état et ne ressemblerait pas à un dessin.
- **Mot derrière la photo : deux passes, pas deux moteurs.** Le fond et le mot d'abord, puis l'effet du diaporama, inchangé, dans un rectangle de l'écran.
- **Événements prévus d'avance.** La carte est connue : une carte posée, un choc ou une case de BD se prépare et tombe pile sur la frappe (`visuals/cue.rs`).
- **Qualité maximale : seule la cadence baisse.** Une image du diaporama garde tous ses points et tous ses détails (`FULL`, `engine/pace.rs`).
- **Transition depuis le dernier écran.** Au changement d'image, l'écran affiché est copié une fois : l'ancien effet n'est plus calculé pendant le passage au suivant.
- **Consommation plafonnée.** L'application lit sa propre part de la carte graphique (compteurs de Windows) et baisse finesse et cadence pour tenir la limite choisie. Le moteur graphique des animations n'est créé qu'à la première image animée, puis rendu 8 s après la dernière.
- **Vulkan seul.** Ouvrir aussi DirectX 12 coûtait 40 Mo de mémoire.
- **Encodeur FLAC maison** (`export/flac.rs`). `flacenc` refuse plus de 96 kHz et rend illisibles certains fichiers 24 bits chargés. Chaque écriture est relue dans les essais.
- **Vidéo par capture de la vue** : ce qui est à l'écran est filmé, titres et paroles compris.
- **Scores en base, réglages des jeux dans `config.toml`** : les scores suivent la graine du morceau, pas son nom.
- **`unsafe` limité** aux appels Windows : `pictures.rs`, `wasapi_exclusive.rs`, `mf.rs`, `cast/bluetooth.rs`, `mini.rs`, `video.rs`, `usage.rs`, `assoc.rs` et la priorité de fil dans `analyzer.rs`.

## Conventions

- Identifiants en anglais, commentaires et textes affichés en français.
- Erreurs typées (`CoreError`, `IaError`, `UiError`) ; pas de `unwrap()` ni `expect()` hors tests (clippy le vérifie).
- Aucune crate réseau. `tests/offline.rs` contrôle l'arbre des dépendances. Réseau local seulement, sur demande : `flux.rs` (radio) et `cast/` (diffusion).
- Les fichiers audio ne sont modifiés que par une action explicite : édition de tags, renommage, réorganisation.

## Données

Mode portable si un dossier `donnees\` est à côté de l'exe, sinon `%LOCALAPPDATA%\36MusicPC` :
`bibliotheque.db`, `config.toml`, `themes\*.json`, `pochettes\`, `artistes\*.txt`, `modeles\`, `mix\`, `scenes\*.ron`, `captures\`, `extraits\`, `journal.log`.

## Sécurité : règles à garder

Un fichier de musique, une image ou une étiquette peut avoir été fabriqué pour nuire. Chaque règle a son essai.

| Règle | Où |
|---|---|
| Aucune DLL chargée depuis le dossier du morceau | `paths::ignore_nearby_dlls`, premier appel de `main` ; `tests/dll.rs` |
| Un décodeur en défaut donne une erreur, jamais l'arrêt d'un fil ; cadence de 1 kHz à 1,6 MHz | `decode::guarded`, `decode::checked` |
| Une durée, une taille ou un nombre lu dans un fichier est borné avant de réserver de la mémoire | `analysis.rs`, `midi.rs`, `dsd.rs`, `mp4.rs`, `lyrics.rs`, `pictures.rs`, `film.rs` |
| Un dessin SVG n'ouvre aucun autre fichier ; un texte déguisé en musique n'arrive pas à Windows | `pictures::vector`, `mf::is_text` |
| La radio ne cherche que des noms locaux et ne se connecte qu'à une adresse privée | `flux.rs` |
| Diffusion : adresses locales seulement, description lue chez l'appareil qui répond et bornée, un seul invité servi à un chemin tiré au hasard | `cast/dlna.rs`, `cast/server.rs` ; `cast/tests.rs` |
| L'IA locale est jointe sur l'ordinateur seulement, et ses outils ne modifient aucun fichier de musique | `src/ia/local.rs`, `src/ia/tools.rs` |
| Renommer ne remplace jamais : Windows refuse à l'instant même | `organize::rename_only` |
| Aucun chemin de la machine de fabrication dans l'exe | contrôle dans `empaqueter.ps1` |

Avant une version : `cargo audit`, `cargo deny check`, puis `python outils/licences.py` si les dépendances ont changé.
