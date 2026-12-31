# 36MusicPC

Lecteur et gestionnaire de musique pour Windows 10/11 : une bibliothèque rapide, plus de cent
**animations qui suivent la musique**, des **jeux** créés à partir de vos morceaux, et rien qui
sorte de votre ordinateur.

Rust · egui · wgpu. En français, réalisé avec Claude.

👉 **Page de présentation : https://36txxnxtrgxgsh.github.io/36MusicPC/**

> 🔒 **Aucune connexion internet** : pas de compte, pas de statistiques, pas de mise à jour cachée.
> Un test refuse toute bibliothèque réseau ajoutée au projet. Les seules connexions possibles,
> à votre demande, restent locales : une enceinte ou une télévision de votre réseau, une radio de
> votre réseau, et une IA déjà installée sur l'ordinateur.

![36MusicPC : les albums, avec une animation dans le panneau de droite](docs/images/01-accueil.png)

## Télécharger

Dans la page **[Releases](https://github.com/36txXnxTrGXgSH/36MusicPC/releases/latest)** :

| Fichier | Pour qui |
|---|---|
| `36MusicPC-<version>.msi` | **Installation classique**, sans droits administrateur. Se désinstalle par *Paramètres → Applications*. Données dans `%LOCALAPPDATA%\36MusicPC`, gardées aux mises à jour. |
| `36MusicPC-<version>-portable.zip` | **Version portable** : décompressez où vous voulez, clé USB comprise, puis lancez `36musicpc.exe`. Toutes les données restent dans le dossier `donnees`. |

Il faut Windows 10 ou 11 en 64 bits, et une carte graphique compatible Vulkan pour les animations.

L'exécutable n'est pas signé : au premier lancement, Windows peut afficher « Windows a protégé votre
ordinateur » → *Informations complémentaires* → *Exécuter quand même*.

Au premier lancement, choisissez votre dossier de musique ou déposez-le sur la fenêtre. Le
[mode d'emploi](LISEZ-MOI.md) détaille le reste.

## Fonctionnalités

### Écouter
- **Formats** : MP3, FLAC, ALAC, WAV, AIFF, Ogg Vorbis, Opus, AAC, WMA, APE, DSD (DSF, DFF), MIDI, CAF, MKA.
- **Enchaînement sans blanc**, ou fondu de 0 à 12 secondes ; les albums live restent continus.
- **Égaliseur** à 10 bandes, **volume égalisé** entre les titres (ReplayGain ou mesure EBU R128).
- **Vitesse** et **tonalité** réglables séparément, boucle A/B.
- **Mode exclusif** WASAPI et **DSD** par DoP. Sans réglage actif, les échantillons sortent inchangés.
- **Diffuser sur un appareil** : enceinte ou casque Bluetooth, télévision ou enceinte Wi-Fi compatible DLNA, autre sortie de Windows. Le volume règle l'appareil, et l'image attend le son. Chromecast et AirPlay ne sont pas pris en charge.
- **Mini lecteur** : une petite fenêtre avec lecture, volume et épingle, au premier plan, déplaçable ou bloquée.
- Changement de casque ou d'enceintes sans relancer la lecture, touches multimédias, radio du réseau local.

![Diffuser sur un appareil](docs/images/12-diffuser.jpg)

### Ranger
- **Recherche instantanée**, même approximative : 4 recherches sur 3 900 titres en 13 ms.
- Albums, artistes, genres, années, favoris, écoutés récemment, ajoutés récemment, peu écoutés.
- **Couleur de qualité** : turquoise en haute résolution, or sans perte, argent pour l'AAC, l'Opus et le Vorbis. Un liseré de cette couleur entoure un album, un artiste, un genre ou une année dont tous les titres se valent.
- **Playlists** et **playlists intelligentes** (« Rock, plus de 4 étoiles, pas écouté depuis un mois »).
- **Étiquettes** modifiables, une par une ou par lot, notes, doublons, titres proches à l'oreille.
- **Rangement du dossier** selon un modèle, avec annulation. Un fichier n'est jamais touché sans votre demande.
- Pochettes, paroles synchronisées (`.lrc`), glisser-déposer depuis l'Explorateur, ouverture par double-clic.

### Regarder
Des animations rangées par familles : classiques, 2D, 3D, époques, jeu vidéo, images et textes.

![Douze animations parmi plus de cent](docs/images/02-animations.jpg)

![Neuf vues des lieux ajoutés en 1.8](docs/images/09-lieux.jpg)

![Seize des vingt-huit effets de texte](docs/images/11-texte.jpg)

- **44 animations**, 233 variantes, couleurs au choix, et **29 scènes** qui en mélangent plusieurs.
- **« Texte »** : vos mots, frappés par les basses, avec 28 effets et 18 écritures : néons, enseigne de bar, chrome, jeu de combat, onomatopée, feu, glitch… Seuls à l'écran, sur n'importe quelle animation, derrière le personnage de vos photos, ou derrière la photo entière.
- **« Selon la musique »** choisit la scène d'après le tempo, la tonalité et l'énergie, et change sur un temps fort.
- **Réactions au morceau** : l'image se tend pendant une montée, éclate au drop et se calme pendant une pause, avec un dosage propre à chaque style. Quand le tempo est flou, les attaques des instruments prennent le relais ; la voix est écartée.
- **Mondes en 3D** construits par le son : un même titre redonne toujours le même monde.
- **« Plateforme »** : un petit héros en pixels court et saute au rythme du morceau, dans un monde sans fin. Dix décors, le jour, la nuit et la pluie s'enchaînent sans jamais recharger le niveau.
- **« Maison 3D »** : une rue du matin à la nuit, sous le soleil, la pluie ou l'orage. La nuit, les fenêtres jouent la musique.
- **« Vinyle » à scratcher** : posez la souris ou le doigt sur le disque, et la musique suit votre main, en avant comme en arrière. Pendant le scratch, la pièce devient une salle de concert.
- **« Sous le ciel »**, **« Train »**, **« Plage »** : des lieux qui vivent du matin à la nuit, au soleil ou sous l'orage, sans jamais se recharger.
- **« Hublot »** et **« Système solaire »** : la Terre vue d'une station spatiale, et toutes les planètes.
- **« Dessin animé »** : duel, fumées, explosions et course sur les toits, dessinés comme à la main, avec arrêts sur impact et traits de vitesse au pinceau.
- **« Lumières de scène »** : une fresque fluo, un concert, une grotte peinte, un vitrail et un aquarium, plongés dans le noir et révélés par le morceau.
- **« Vieux téléviseur »** et **« Affiches »** : un poste cathodique qui grésille, et un mur où les affiches se décollent et se recouvrent.
- **« Buée »** et **« Peinture »** : un miroir de douche embué, à deviner ou à essuyer, et des toiles abstraites peintes par le morceau.
- **Diaporama** de vos images, avec soixante-cinq effets au rythme du morceau : page de BD, page tournée ou déchirée, impact et fumée de dessin animé, projecteurs, lumière noire, nuit d'orage, peinture, buée, table de jeu, vieux téléviseur, cinéma en plein air, mosaïque, vitrail… Le contour d'un personnage peut devenir un spectre.
  JPEG, PNG, WebP, GIF, SVG et bien d'autres, animations comprises.
- **Effets au choix** : une case devant chaque effet dit lesquels reviennent en automatique. Une image ne revient jamais avec l'effet de son dernier passage, même après un redémarrage.
- **Table visuelle** : opacité, mélange et bande de son écoutée, couche par couche.
- **Capture** d'une image, ou **film** de l'animation avec le son.

![Le vinyle sous la main : la musique suit le geste](docs/images/10-scratch.jpg)

![« Plateforme » : le petit héros dans la prairie](docs/images/03-plateforme.jpg)

### Jouer
Trois jeux dont le parcours est calculé à partir du morceau en cours : même titre, même partie.

![Le jeu Glisse, route née du morceau](docs/images/04-glisse.jpg)

- **Glisse** : une route en 3D qui monte quand la musique se calme et plonge quand elle s'emballe. Six couleurs de blocs à assembler, huit décors traversés en route, six véhicules, six règles, dont une où l'on esquive tout.
- **Pistes** : des notes avancent, à jouer comme une guitare (tenir puis gratter) ou touche par touche. Accords, notes tenues et énergie d'étoile.
- **Cibles** : des cercles à toucher, des tracés à suivre et des roues à tourner, à la souris ou au doigt ; ou un tambour, ou une récolte.
- Quatre niveaux, meilleurs scores, démonstration, **touches au choix**, manette, et réglage du retard d'un casque Bluetooth.

![Le choix du jeu, du décor et du véhicule](docs/images/05-jeux.jpg)

### Extraire et mixer
- **Boucle et extrait** : repères A et B sur la forme d'onde, calés sur les temps. L'extrait MP3, AAC,
  Vorbis ou Opus est **recopié sans perte** ; WAV et FLAC gardent les mêmes échantillons.
- **Table de mixage** à quatre platines : tempo, tonalité, égaliseur, filtre, boucle, fondu entre A et B, enregistrement.

![Boucle et extrait](docs/images/06-extrait.jpg)

### À votre façon
- **Mode tactile** : une molette, comme sur un baladeur, pour une tablette ou un écran de salon.
- **Cinq thèmes**, un éditeur pour créer le vôtre, une échelle de 80 à 200 %.
- **Assistant** : « mets l'album … », « baisse le volume » avec Ctrl+K. Relié à une IA déjà
  installée sur l'ordinateur (Ollama, LM Studio, llama.cpp), il comprend les demandes libres, comme
  « fais une playlist Route avec mes titres rock ». Elle ne peut modifier aucun fichier de musique.
- **Voix**, facultative : whisper.cpp transcrit sur place, avec un modèle que vous ajoutez.

![Mode tactile à molette](docs/images/07-tactile.jpg)

## Léger

| Mesuré dans une fenêtre de 1360 × 820 | Mémoire | Carte graphique |
|---|---|---|
| Au repos | 146 Mo | 0,1 % |
| Animation 2D | 140 à 164 Mo | 4 % en moyenne |
| Animation 3D | 155 à 164 Mo | 10 % en moyenne |

Les animations se figent quand la musique s'arrête ou que la fenêtre est cachée, et la part de carte
graphique se plafonne dans les réglages. Mesures complètes : [specs/moteur-visuel.md](specs/moteur-visuel.md), section 14.

## Confidentialité et sécurité

- Bibliothèque, scores, réglages et journal restent dans le dossier des données. La désinstallation ne les supprime pas.
- L'assistant n'accepte que les adresses de l'ordinateur ; la radio et la diffusion, seulement celles du réseau local.
- Les appareils ne sont cherchés que pendant que la fenêtre « Diffuser » est ouverte. Une télévision ou une enceinte vient chercher la musique à une adresse tirée au hasard, et elle seule est servie.
- Les 593 dépendances sont vérifiées par `cargo audit` (failles connues) et `cargo deny` (licences, provenance).
- Les essais comprennent des fichiers volontairement abîmés de 117 façons.

Une faille ? Ouvrez une [alerte privée](https://github.com/36txXnxTrGXgSH/36MusicPC/security/advisories/new) plutôt qu'un ticket public.

## Compiler depuis les sources

Pour mémoire : lire le code est permis, le réutiliser demande un accord écrit (voir [Licences](#licences)).

Il faut Rust (rustup, MSVC), les Build Tools C++ de Visual Studio 2022 avec CMake, et LLVM pour
`libclang`. S'ils ne sont pas aux emplacements notés dans [.cargo/config.toml](.cargo/config.toml),
indiquez-les par les variables `CMAKE` et `LIBCLANG_PATH`.

```powershell
cargo run --release              # compile et lance
cargo test --workspace           # essais
cargo clippy --workspace --all-targets -- -D warnings
powershell -File empaqueter.ps1  # MSI et zip dans dist\ (WiX 3 dans bin\wix)
```

[ARCHITECTURE.md](ARCHITECTURE.md) présente les modules et les choix, [CONTEXT.md](CONTEXT.md) dit où toucher.

## Limites

- Les fichiers protégés (DRM) ne se lisent pas ; WMA passe par Windows et manque aux éditions « N ».
- La voix, la manette, l'écran tactile et le mode exclusif n'ont pas encore été essayés sur du vrai matériel : vos retours sont bienvenus.
- L'application est en français seulement.

## Licences

**Logiciel propriétaire, tous droits réservés** : voir [LICENSE](LICENSE). Les versions publiées se téléchargent et
s'utilisent gratuitement, sans modification, à des fins personnelles. Modifier, redistribuer ou vendre l'application
ou son code demande l'accord écrit de l'auteur. Les versions jusqu'à la 1.4.1 restent sous licence MIT.

- Composants tiers, sous leurs propres licences : [NOTICE.md](NOTICE.md) et [LICENCES-TIERCES.txt](LICENCES-TIERCES.txt).
- Conformité : [docs/LICENSING.md](docs/LICENSING.md).
- Les images de cette page montrent une bibliothèque fictive, fabriquée par `tests/demo.py`.
