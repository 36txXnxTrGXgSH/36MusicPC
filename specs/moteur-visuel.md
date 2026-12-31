# Moteur visuel audio-réactif

Statut : **construit, livré avec la 1.3.0.** Les sections 1 à 12 sont la proposition d'origine, écrite sur la 1.2.0 ; la section 13 dit ce qui a changé en route et ce qui a été mesuré. La section 14 décrit la 1.4.0. Les chiffres viennent d'un ordinateur à huit cœurs, avec une GeForce RTX de la série 30 et un écran 3440 × 1440.

## 1. Choix techniques

| Question | Choix | Raison |
|---|---|---|
| Interface | rester sur `egui` 0.38 + `wgpu` 30 | Déjà en place : 21 visualiseurs, thèmes, mode tactile. Passer à `bevy` remplacerait la fenêtre et tout le reste. |
| Système | Windows d'abord | L'application s'appuie sur WASAPI, Media Foundation et la voix de Windows. Les nouveaux modules d'analyse et de jeu n'utiliseront rien de Windows. |
| Cadence | celle de l'écran, 60 images/s garanties, 30 en repli | |
| Animations | un trait `Animation` et une liste de couches, sans ECS | Huit couches au plus : un ECS n'apporterait que du code. |
| Scènes | fichiers RON | Se lit bien avec des couches imbriquées. |
| Réglages | rester en TOML | `config.toml` existe déjà. Un second format obligerait à le convertir, sans gain. |

## 2. L'idée centrale : deux analyses qui se complètent

Un morceau de 2 min 34 s est décodé et étudié en **0,24 s** (mesuré), soit environ 600 fois plus vite que l'écoute. On peut donc connaître tout le morceau presque dès le clic.

- **La carte du morceau** : temps, mesures, attaques, tonalité, sections. Calculée au lancement du titre, puis gardée dans la base (environ 10 Ko par titre). Elle **anticipe** : une animation prépare le refrain avant qu'il arrive, et les jeux connaissent les notes à venir.
- **L'analyse en direct** : bandes, timbre, volume, à chaque instant. Elle suffit seule pour la radio, ou pendant le premier tiers de seconde.

```
fichier ─► décodage ─► moteur audio ─► carte son
   │                        └─► prise de son ─► fil « analyse » ─► trame partagée ─┐
   └─► fil « carte » ─► temps, sections, tonalité, attaques ─► base ───────────────┤
                                                                                   ▼
                      règles ─► scène ─► couches ─► mélange ─► bloom, tons ─► écran
```

Aujourd'hui l'analyse tourne sur le fil de l'interface et réserve 32 Ko à chaque image (mesuré). Elle passera sur son propre fil, sans aucune réservation : quatre FFT de 8192, 4096, 2048 et 1024 points coûtent **14 µs** (mesuré), pour un budget de 5 ms.

| Donnée | Méthode | Où |
|---|---|---|
| Bandes, niveaux 1 et 2 | FFT 4096 pour les graves, 2048 au milieu, 1024 pour les aigus | direct |
| Attaques | flux spectral par bande, seuil adaptatif | direct et carte |
| Tempo et temps | autocorrélation, puis programmation dynamique | carte ; suivi de phase en direct pour la radio |
| Tonalité, notes | chroma sur FFT 8192, profils de Krumhansl | direct et carte |
| Timbre | centroïde, étalement, rolloff, flux, passages par zéro | direct |
| Mélodie et percussions | filtrage médian harmonique/percussif | carte |
| Sections | auto-similarité, nouveauté et énergie | carte |

**Limite honnête** : on repère bien les changements de section et ceux qui se répètent. Dire « couplet » ou « refrain » reste une supposition. Les règles utiliseront donc *calme, montée, plein, relâche*.

## 3. Les bandes : ce qui ne va pas, et la solution

| Problème | Conséquence |
|---|---|
| 500 – 1 000 Hz est « grave » au niveau 1, mais « Midrange » au niveau 2 | `graves = sub + bass + low mids` est faux : 18 % de l'énergie d'un bruit rose manque |
| Midrange (500 – 2 000) traverse la limite de 1 000 Hz | il appartient à deux catégories |
| Upper midrange (2 – 4 kHz) traverse la limite de 3 000 Hz | idem |
| 1 000 Hz est exactement une limite | un son pur de 1 kHz tombe à **53 % dans les graves et 47 % dans les médiums** (mesuré) : aucun test à 95 % ne passerait |

**Solution retenue** : aligner le niveau 1 sur le niveau 2, sans toucher au niveau 2.

| Niveau 1 | Niveau 2 |
|---|---|
| Graves `[20, 500)` | Sub-bass `[20, 60)`, Bass `[60, 250)`, Low mids `[250, 500)` |
| Médiums `[500, 4 000)` | Midrange `[500, 2 000)`, Upper midrange `[2 000, 4 000)` |
| Aigus `[4 000, 20 000)` | Presence `[4 000, 6 000)`, Brilliance `[6 000, 20 000)` |

Le code calcule neuf bandes élémentaires, coupées à toutes les limites. Les limites à 1 000 et 3 000 Hz restent donc disponibles, exactes, par un simple réglage. Une case de FFT à cheval se partage au prorata : rien n'est compté deux fois.

L'égalité vaut pour les **énergies**. Les niveaux affichés, de 0 à 1, sont en décibels lissés : ils ne s'additionnent pas. Le code gardera les deux, sous des noms différents.

```rust
pub const EDGES: [f32; 10] = [20., 60., 250., 500., 1000., 2000., 3000., 4000., 6000., 20_000.];
pub struct Bands(pub [f32; 9]);

impl Bands {
    pub fn level2(&self) -> [f32; 7] {
        let b = &self.0;
        [b[0], b[1], b[2], b[3] + b[4], b[5] + b[6], b[7], b[8]]
    }
    pub fn level1(&self) -> [f32; 3] {
        let l = self.level2();
        [l[0] + l[1] + l[2], l[3] + l[4], l[5] + l[6]]
    }
}
```

Ce calcul a été essayé à part : sept sons de test (40 Hz à 10 kHz) tombent à plus de 95 % dans la bonne bande, aux deux niveaux.

## 4. Animations, couches et scènes

```rust
pub trait Animation: Send {
    fn info(&self) -> &'static AnimationInfo;   // nom, style, bandes, timbre visé, variantes
    fn update(&mut self, sound: &AudioFeatures, map: Option<&TrackMap>, dt: f32);
    fn render(&self, ctx: &mut RenderContext<'_>);
}
```

- Chaque couche dessine dans sa propre image, prise dans une réserve. Rien n'est créé pendant l'affichage.
- **Mélanges** : remplacer, ajouter, multiplier, éclaircir, transparence, masque, et **réaction** (une couche déforme celle du dessous).
- **Règles** : tempo, bande dominante, timbre, tonalité, section. Une scène reste au moins 8 secondes et change sur un temps fort, pour ne jamais clignoter.
- Les animations actuelles deviennent des couches sans être réécrites.

```ron
(
    name: "Route de nuit",
    crossfade: 1.5,
    when: Some(Every([Bpm(80.0, 125.0), Minor])),
    layers: [
        (animation: "paysage", variant: 0, blend: Replace, listens: Low),
        (animation: "particules", variant: 1, blend: Add, opacity: 0.6, listens: High),
        (animation: "spectre", variant: 2, blend: React(by: 0, force: 0.3), listens: Band(1)),
    ],
)
```

### Styles

| Style | Image | Ce qui la fait bouger |
|---|---|---|
| Années 2000 | barres miroir, pics qui retombent, halo | 7 sous-bandes ; les attaques lancent les pics |
| Années 80 | grille, soleil dégradé, néons, lignes d'écran | graves : relief ; temps forts : éclat du soleil |
| Années 70 | cercles, spirales chaudes, lignes souples | tonalité : couleur ; médiums : ondulation |
| Moderne | particules, champs de vent, dégradés lents | flux spectral : densité ; brillance : finesse |
| Organique | liquides, vinyle, orgue | timbre : matière ; notes : tuyaux qui s'allument |

## 5. 3D, mouvement et génération

| Scène | Variantes | Technique |
|---|---|---|
| Terrain | montagnes, océan, ville filaire | relief procédural |
| Particules | pluie, explosion, constellation, fluide | calcul sur la carte graphique |
| Objet | sphère, vinyle, tore | maillage déformé par le spectre |
| Grille | plaine, vague, colisée | milliers d'objets en un seul dessin |

- **Rendu** : couleurs HDR, bloom, tons ACES. Pas de vraies réflexions d'écran (SSR) : trop chères pour le résultat, un faux reflet suffit.
- **Mouvement** : caméra jamais immobile (orbite, travelling), calée sur les mesures ; parallaxe, traînées, flou léger, élan sur les attaques.
- **Génération** : la graine vient du **son** du morceau, pas du nom de fichier. Le même titre redonne toujours le même monde, même renommé. Chaque section fait évoluer ce monde ; les bandes sculptent le relief, la tonalité choisit les couleurs.

## 6. Légèreté

| Action | Budget | Aujourd'hui |
|---|---|---|
| Image complète, 1080p | 8 ms, 16,6 au pire | 3,2 ms au plus par scène (mesuré, une seule couche) |
| Analyse par trame | 5 ms | 0,02 ms (mesuré) |
| Clic, menu, curseur | 100 ms | à mesurer |
| Changer de scène | immédiat, fondu pendant la préparation | 0,03 à 0,3 s ; **1,7 s** pour le diaporama (mesuré) |
| Première image au démarrage | 1 s | à mesurer |

- **Qualité automatique**, cinq paliers : effets, résolution, particules. Elle baisse vite, remonte lentement.
- **Diaporama** : son gros shader sera découpé, un par effet, pour supprimer les 1,7 s.
- **Cache disque des shaders** : `wgpu` ne le propose que sous Vulkan, pas sous DirectX 12. Les deux sont à mesurer avant de choisir.
- **Affichage de contrôle** (F3) : images/s, temps par couche, analyse, mémoire.

### Protéger la carte graphique

Une carte graphique saturée par plusieurs programmes peut faire échouer le pilote. Règles :

- si un autre programme occupe la carte, passer à 30 images/s et réduire les effets plutôt que d'insister ;
- jamais de calcul long en un seul envoi ;
- si la carte est perdue (egui ne sait pas la reprendre seul), enregistrer l'écoute et relancer l'affichage ;
- les essais ne démarrent que si la carte est libre, et se ferment proprement.

## 7. Vue de lecture

Clic droit sur l'affichage :

| Menu | Contenu | Touche |
|---|---|---|
| Affichage | pochette, diaporama, animation, écran partagé, vinyle, paroles | F, Maj+F |
| Scène | mes scènes, scènes fournies, choix automatique, enregistrer | G |
| Variante | formes, symétrie, densité, inversion | V, Maj+V |
| Couleurs | thème, pochette, tonalité, palettes, au choix | C |
| Couches | activer, ordre, mélange, opacité, ouvrir la table | 1 à 8, L |
| Informations | titre, paroles, temps | I |
| Plein écran et verrouillage | plein écran, sans distraction, verrouiller les commandes | F11 |
| Capture | image, vidéo de la vue | Ctrl+Maj+S |
| Jeux | Pistes, Cibles | J |
| Qualité | automatique, 30/60/écran, résolution, effets, contrôle | F3 |
| Réinitialiser | cette vue, toutes les vues | |

- F, Maj+F et F11 gardent leur rôle ; les autres touches sont libres. En egui, c'est `Response::context_menu`, déjà utilisé dans les listes.
- **Fond d'écran animé** : plutôt une passerelle vers 36Wallpapers, qui sait déjà le faire.
- **Table de mixage visuelle**, repliable sous l'image : par couche, curseur, muet, solo, position, bande écoutée, montée et descente. Les volumes audio restent dans la table à quatre platines existante.

## 8. Boucle et export

Déjà faits : vitesse, tonalité, boucle A/B. À ajouter : forme d'onde avec repères à déplacer, accroche sur les temps, touches A et B, export.

| Format | Méthode | Perte |
|---|---|---|
| WAV, AIFF | copie des échantillons | aucune |
| FLAC, ALAC | décodage puis encodage | aucune : échantillons identiques |
| MP3 | copie des trames, début et fin exacts notés dans l'en-tête | aucune |
| Ogg Vorbis, Opus | copie des paquets, position exacte notée | aucune |
| AAC / M4A | copie des paquets, à 21 ms près ; ou exact avec réencodage | aucune, ou légère |
| WMA | réencodage par Windows | légère |
| APE, DSD, MIDI | FLAC, avec un avertissement | aucune |

- Pour le MP3, un lecteur qui ignore l'en-tête « sans blanc » ajoutera quelques millisecondes.
- Un fondu oblige à réencoder les formats avec perte. Les encodeurs MP3, AAC, ALAC, FLAC et WMA de Windows sont fournis avec le système.
- Nom proposé : `titre_loop_00m12s-00m35s.mp3`. Le fichier d'origine n'est jamais modifié.

## 9. Jeux

Noms dans l'application : **Pistes** (notes qui défilent) et **Cibles** (cercles à cliquer). « Guitar Hero » et « osu! » sont des marques.

- **Partition** tirée de la carte du morceau : attaques calées sur les temps, une piste par groupe de bandes, quatre difficultés. Même titre, même graine, même partition.
- **Temps** : le jeu suit l'horloge du son réellement entendu, pas celle des images.
- **Calage** : un métronome à suivre mesure le décalage, gardé par appareil audio (un casque Bluetooth a le sien).
- **Commandes** : clavier, manette, souris, tactile, démonstration.
- **Séparation** : règles et score dans un module sans affichage, donc testables. Le dessin est une couche simple au-dessus d'une animation assombrie.

## 10. Modules et dépendances

```
src/analyse/   m36-analyse   nouveau : bandes, chroma, timbre, attaques, temps, sections, graine
src/jeux/      m36-jeux      nouveau : partition, jugement, score, calage
src/visuals/   moteur/       couches, mélange, règles, qualité, réserve d'images
               scenes/       scènes fournies (RON)
               shaders/      un dossier par style
src/core/      audio/export.rs, library/carte.rs
src/ui/        vue/          menu, table visuelle, forme d'onde, contrôle
```

| Ajouté | Pour | Licence |
|---|---|---|
| `realfft` | FFT réelle, sans réservation | MIT |
| `ron` | scènes | MIT / Apache |
| `flacenc` | export FLAC, tout en Rust | Apache |
| `ogg` | copie des paquets Vorbis et Opus | BSD |
| `gilrs` | manette | MIT / Apache |
| essais : `criterion`, `proptest`, `loom`, `insta`, `egui_kittest` | mesures, cas au hasard, fils, comparaison, interface sans fenêtre | MIT / Apache |

Écartés : `aubio` (licence GPL, incompatible avec la licence du projet), `mp3lame-encoder` (LGPL, inutile ici), `ffmpeg` (lourd), `triple_buffer` (40 lignes sans `unsafe` suffisent, déjà essayées). Aucune crate réseau.

## 11. Essais

| Domaine | Vérification | Seuil |
|---|---|---|
| Bandes | sept sons purs, limites exactes, somme des niveaux | 95 %, écart < 0,01 % |
| Tempo, attaques, notes | clics, accords majeurs et mineurs fabriqués | ± 1 BPM, ± 10 ms |
| Fils | `loom` sur la trame partagée, arrêt propre | aucune trame mélangée |
| Scènes | aller-retour RON, règles, mélanges | identique |
| Export | longueur, contenu et format par type de fichier | à l'échantillon près |
| Jeux | même graine, fenêtres de jugement, calage | identique |
| Interface | menu, table, boucle, sans fenêtre | < 100 ms |
| Vitesse | `criterion` : analyse, image, changement de scène | budgets du § 6 |
| Durée | 30 min accélérées, 500 changements de scène | mémoire stable |
| Robustesse | fichiers abîmés, silence, fréquences rares, sans carte graphique | aucun arrêt |

Latence visée : 50 ms. Les aigus et les attaques y sont en direct. Les graves demandent une fenêtre de 85 ms, donc environ 43 ms de retard avant même l'affichage : c'est la carte du morceau, qui anticipe, qui tient l'objectif.

Reste manuel : latence réelle avec un micro, confort de jeu, beauté des scènes.

## 12. Étapes

Chaque étape donne une version installable, avec ses essais.

1. **1.3 — Écouter** : `m36-analyse`, carte du morceau, fil dédié, affichage de contrôle, protection de la carte graphique.
2. **1.4 — Composer** : couches, mélanges, scènes RON, règles, clic droit, table visuelle.
3. **1.5 — Styles** : les cinq époques en 2D, diaporama découpé.
4. **1.6 — Mondes** : 3D, particules, caméra, génération par morceau, qualité automatique.
5. **1.7 — Boucle** : forme d'onde, repères, export.
6. **1.8 — Jeux** : Pistes, puis Cibles.

Le menu et la table sont avancés à l'étape 2 : sans eux, on ne peut pas juger les couches. L'éditeur d'animations par image, proposé avec la 1.2.0, se branchera sur les couches après l'étape 3.

## 13. Ce qui a été construit

Les six étapes sont dans une seule version, la 1.3.0.

| Prévu | Fait |
|---|---|
| Carte d'environ 10 Ko par titre | 23 Ko en moyenne : forme d'onde et attaques détaillées comprises |
| Mélanges sur une image HDR 16 bits | image 10 bits par couleur, HDR gardé à l'intérieur des mondes 3D ; même rendu, moitié moins de mémoire |
| Encodeur `flacenc` | encodeur maison, `export/flac.rs` |
| AAC à 21 ms près | à l'échantillon près dans un M4A, grâce à la liste de montage du fichier ; 13 ms pour l'AAC brut |
| Fondu en Ogg et Opus | enregistré en FLAC : Windows n'encode pas ces formats |
| Trait `Animation` séparé | le trait `Visualizer` existant, étendu : aucune animation réécrite |
| Passerelle vers 36Wallpapers | remise à plus tard, dans l'autre projet |
| Scores dans la configuration | scores en base, réglages dans `config.toml` |
| `insta`, `egui_kittest` | inutiles : `--gestes` joue 88 gestes dans la vraie application, `--capture` montre 176 écrans |

### Mesures

| Épreuve | Résultat | Seuil |
|---|---|---|
| Du son à l'analyse publiée | 5 ms en général, 10 ms au pire ; environ 17 ms de plus pour une image à 60 par seconde | 50 ms avec l'image |
| Analyse d'une image | 0,046 ms | 5 ms |
| Carte d'un morceau de 3 min | 0,17 s | – |
| Image la plus lente, 1080p, toutes scènes | 2,9 ms | 8 ms |
| Construction de shader la plus longue | 74 ms, sans bloquer l'écran | – |
| Première image au démarrage | 0,54 à 0,67 s | 1 s |
| Partition de jeu, niveau expert | moins de 0,1 ms | – |
| Extrait de 0,7 s, même format | 5 à 13 ms | – |
| Image vidéo 1080p | 2,8 ms, aucune perdue | 33 ms |
| 30 min d'analyse à 60 images/s | durée stable, aucune réservation de mémoire | – |
| 30 min de lecture, 180 enchaînements | mémoire + 0,24 Mo | 6 Mo |
| 13 fichiers abîmés de 9 façons | 117 cas, aucun arrêt, 94 ms au plus | 10 s |
| Bibliothèque réelle, 3 908 titres | 53 s au premier passage, 0,23 s ensuite, aucun refus | – |
| Sans carte graphique | fonctionne, environ 6 images/s ; la pochette remplace les animations | aucun arrêt |

### Ce qui reste à l'oreille et à la main

Confort des jeux et calage avec un vrai casque, manette, écran tactile, latence jusqu'à l'écran avec un micro, beauté des scènes.

## 14. Version 1.4.0 : consommation, Glisse, Plateforme

### Consommation

Mesurée avec les compteurs de Windows, comme le Gestionnaire des tâches. Fenêtre de 1360 × 820 / fenêtre agrandie en 3440 × 1440. Processeur : part d'un seul cœur sur seize.

| Mesure | 1.0.0 | 1.1.0 | 1.2.0 | 1.3.0 | 1.4.0 |
|---|---|---|---|---|---|
| Mémoire au repos, Mo | 168 | 170 | 168 | 234 | **146** |
| Mémoire vidéo au repos, Mo | 259 | – | – | 260 | **73** |
| Spectre affiché, musique arrêtée, % carte | – | – | – | 7,6 | **0,1** |
| Spectre, % carte | 5,1 / 18,4 | 5,2 / 19,5 | 7,1 / 18,1 | 8,5 / 26,5 | **3,5 / 13,6** |
| Alchimie, % carte | 8,8 / 19,7 | 11,8 / 16,1 | 13,3 / 21,8 | 50,4 / 23,3 | **4,4 / 14,2** |
| Paysage (3D), % carte | – | – | 23,6 / 39,8 | 18,9 / 46,1 | **14,0 / 22,7** |
| Monde 3D, % carte | – | – | – | 17,5 / 39,9 | **12,7 / 17,7** |
| Jeu Pistes, en jeu / en pause, % carte | – | – | – | 14,7 / 10,8 | **6,6 / 0,1** |
| Jeu Cibles, % carte | – | – | – | 13,4 | **6,7** |
| Jeu Glisse, % carte | – | – | – | – | **12,2 / 26,9** |

Toutes les animations de la 1.4.0 :

| | Fenêtre | 3440 × 1440 |
|---|---|---|
| 2D | 2,8 à 5,4 %, 4,0 en moyenne | 12,5 à 15,1 % |
| 3D | 5,2 à 14,3 %, 10,5 en moyenne | 13,9 à 22,7 % |
| Mémoire | 140 à 164 Mo, 207 avec le diaporama | 144 à 167 Mo, 211 avec le diaporama |
| Processeur | 3 à 16 % d'un cœur, soit 1 % du total au plus | 3 à 14 % |
| Puissance, carte à 25 W au repos | 27 à 31 W | 28 à 32 W |

- Le pourcentage se rapporte à la fréquence du moment : 210 MHz au repos, 1 900 en charge. Dix pour cent à 210 MHz représentent environ un pour cent de la carte.
- En 3440 × 1440, afficher une image vide à 30 images par seconde coûte déjà une dizaine de pour cent. Le palier s'arrête là : réduire encore se verrait sans rien économiser.
- La première analyse sonore de la bibliothèque occupe environ un cœur et demi, en priorité basse, jusqu'à ce qu'elle soit finie. Elle se coupe dans les réglages.

Ce qui a changé : moteur graphique créé à la première animation et rendu 8 s après la dernière ; Vulkan seul ; animations figées quand la musique s'arrête ou que la fenêtre est cachée ; plafond choisi par l'utilisateur ; shaders allégés ; départ prudent en grand format.

### Glisse

- **Route** : la pente et la vitesse suivent l'énergie lissée du morceau, les bosses son volume ; les virages viennent de sa graine. Tout est calculé au lancement.
- **Partition** : chaque bloc est posé sur une attaque, et un trajet sans collision existe toujours.
- **Rendu** : formes répétées, brouillard et halo ; 0,3 à 0,5 ms par image à pleine fréquence, un million de points calculés.
- **Touches** : cinq jeux de touches dans `config.toml` ; une touche ne sert qu'une fois par jeu.

### Plateforme

- **Parcours** : une case par temps, tirée de la graine du morceau. Chaque saut retombe sur un temps.
- **Refrain** : le héros devient invincible, avec une traînée de couleurs.
- **Dessin** : pixels calculés par le processeur, 0,3 ms. Personnages d'origine ; `art.rs` peut en recevoir d'autres.

### Essais

223 essais réussis, 13 à part lancés séparément ; 96 gestes joués dans la vraie application et 193 écrans regardés. L'IA locale n'a pas été relancée : son code n'a pas changé depuis la 1.3.0.

## 15. Version 1.7.0 : climat, maison, buée, peinture

- **Climat** (`climate.rs`) : heure, nuages, pluie, foudre et lieu, partagés par la maison, Plateforme et les jeux du diaporama. Un jour dure 200 s et commence l'après-midi. La météo change aux sections ; le genre écrit dans le fichier oriente les lieux (campagne, paradis, ville, sombre, gothique), sinon l'énergie du son.
- **Foudre** : un éclair par seconde au plus, jamais d'écran blanc.
- **Maison 3D** (`house.wgsl`) : sept maisons calculées par rayons, pièces visibles derrière les vitres. Huit façons d'éclairer, façades en rythme, feu d'artifice sur les moments forts ; le jour, stores, fleurs, passants et montgolfière.
- **Buée** (`mist.wgsl`) et **Peinture** (`paint.wgsl`) : sans image ; les mêmes effets existent dans le diaporama.
- **Plateforme** (`platform/world.rs`) : cases figées, raccordées hors de vue. Essai : 150 s avec cinq morceaux, des avances rapides et des tempos de 70 à 174 ; le sol visible ne change jamais et le héros ne recule pas.
- **Glisse** (`glisse/trip.rs`) : décors traversés, jour et nuit, pluie.

RTX 3080, une image à pleine fréquence, en 1920 × 1080 puis 3440 × 1440 :

| Variante | Calcul, ms | Part à 60 images/s |
|---|---|---|
| Buée : Buée | 0,45 / 1,40 | 8,4 % |
| Buée : Miroir essuyé | 0,48 / 1,48 | 8,9 % |
| Buée : Dessins au doigt | 0,50 / 1,14 | 6,8 % |
| Peinture : Gestes | 0,53 / 1,25 | 7,5 % |
| Peinture : Éclaboussures | 0,67 / 1,51 | 9,1 % |
| Peinture : Aquarelle | 0,66 / 1,56 | 9,3 % |
| Peinture : Formes | 0,55 / 1,31 | 7,9 % |
| Maison 3D : Jour et nuit | 0,51 / 1,41 | 8,4 % |
| Maison 3D : Nuit de fête | 0,52 / 1,42 | 8,5 % |
| Maison 3D : Belle journée | 0,50 / 1,49 | 8,9 % |
| Maison 3D : Orage | 0,58 / 1,56 | 9,3 % |

Dans l'application, fenêtre de 1360 × 820, qualité « Automatique » : Plateforme 4,7 % de la carte, Peinture 7,1 %, Buée 7,7 %, Maison 3D 8,3 %. Mémoire : 139 à 202 Mo.

Essais : 285 réussis, 6 épreuves longues, 8 essais sur la carte graphique, jeux vérifiés sur de vrais morceaux, 104 gestes joués dans l'application.

## 16. Version 1.8.0 : lieux vivants, espace, objets, vinyle

- **Sous le ciel** (`gazers.wgsl`) : caméra fixe, des amis changent de place et de posture. Soleil, lune, étoiles filantes, oiseaux, avions, montgolfières, orage : tout vient de `climate.rs` et des frappes du morceau.
- **Train** (`train.wgsl`, `rail.wgsl`) : huit pays à la suite, de la campagne au désert ; chacun entre par la droite, sans coupure. Les chocs des rails suivent la grosse caisse, la fumée les coups.
- **Plage** (`shore.wgsl`, `coast.wgsl`) : vue du dessus, caméra fixe. Une vague toutes les six secondes environ, plus haute avec les graves ; les crabes détalent sur les coups, le plancton s'allume la nuit.
- **Hublot** (`orbit.wgsl`, `earth.wgsl`) et **Système solaire** (`planets.wgsl`) : la Terre avec ses nuages, ses villes la nuit et ses aurores ; les huit planètes, Pluton, la Lune, les grandes lunes de Jupiter et la ceinture d'astéroïdes. Chaque planète a sa bande du spectre.
- **Vieux téléviseur** (`tube.wgsl`, `set.wgsl`) et **Affiches** (`posters.wgsl`, `wall.wgsl`) : marques, chaînes et réclames inventées ; le titre du morceau y est écrit avec `letters.wgsl`.
- **Vinyle** (`vinyl.rs`, `deck.wgsl`) : table en bois sous une lampe au repos, salle de concert pendant le scratch. `Hand` porte l'état de la main jusqu'au shader ; le son est décrit dans `specs/audio.md`.

RTX 3080, une image à pleine fréquence, en 1920 × 1080 puis 3440 × 1440 :

| Variante | Calcul, ms | Part à 60 images/s |
|---|---|---|
| Vieux téléviseur : Salon | 0,39 / 0,77 | 4,6 % |
| Vieux téléviseur : Mur de postes | 0,26 / 0,63 | 3,8 % |
| Vieux téléviseur : Plein écran | 0,17 / 0,32 | 1,9 % |
| Affiches : Mur de rue | 0,62 / 1,41 | 8,5 % |
| Affiches : Grand panneau | 0,37 / 0,83 | 5,0 % |
| Affiches : Colonne | 0,34 / 0,89 | 5,3 % |
| Hublot : Hublot | 0,32 / 0,65 | 3,9 % |
| Hublot : Coupole | 0,36 / 0,77 | 4,6 % |
| Hublot : Grande baie | 0,48 / 1,27 | 7,6 % |
| Système solaire : Vue d'ensemble | 0,74 / 1,31 | 7,9 % |
| Système solaire : Voyage | 0,38 / 0,80 | 4,8 % |
| Système solaire : Alignement | 0,39 / 0,98 | 5,9 % |
| Sous le ciel : Colline | 0,57 / 1,26 | 7,6 % |
| Sous le ciel : Toit en ville | 0,39 / 0,91 | 5,5 % |
| Sous le ciel : Ponton | 0,48 / 1,14 | 6,8 % |
| Train : À vapeur | 0,99 / 1,04 | 6,2 % |
| Train : Rapide | 0,32 / 0,74 | 4,4 % |
| Train : À la fenêtre | 0,30 / 0,80 | 4,8 % |
| Plage : Grande plage | 0,67 / 1,39 | 8,3 % |
| Plage : Île | 0,62 / 1,52 | 9,1 % |
| Plage : Nuit lumineuse | 0,57 / 1,52 | 9,1 % |
| Vinyle, au repos | 0,13 / 0,26 | 1,6 % |

Vinyle pendant un scratch complet, en 3440 × 1440 : 0,82 à 1,05 ms, soit 6,3 % au plus. Plage sous la pluie : relevé isolé à 1,8 ms avant son allègement.

Dans l'application, fenêtre de 1360 × 820, qualité « Automatique », carte presque au ralenti (10 à 35 % de sa fréquence) : Sous le ciel 3 à 8 %, Train 7 à 9 %, Plage 8 à 11 %, Vinyle 4 à 5 %. Ces trois paysages ont le même budget que les mondes 3D (`LANDSCAPES`, `engine/mod.rs`). Mémoire : 115 à 165 Mo, avec une pointe de 250 à 290 Mo pendant qu'une animation se construit.

Essais : 299 réussis, 6 épreuves longues, 115 gestes joués dans l'application, dont 13 sur le vinyle (souris et tactile simulé).

## 17. Version 1.9.0 : texte, événements du morceau

- **Texte animé** : `specs/texte.md`. **Montées, drops, style, confiance du tempo, voix écartée** : `specs/rythme.md`.
- **Éventail de cartes** : les cartes ne tremblent plus et ne battent plus. Seul le halo autour de la carte choisie suit la musique (0,65 ms).
- **Mesure plus sévère** : `gpu_animations` suit quarante secondes de musique et retient les moments lourds, au lieu du dernier relevé. Trois pics de la 1.8.0 étaient passés inaperçus :

| Animation, 3440 × 1440 | 1.8.0, au plus fort | 1.9.0 | Ce qui a changé |
|---|---|---|---|
| Affiches : Mur de rue | 1,94 ms | 1,39 ms | seules les cases qui changent sont calculées |
| Buée : Miroir essuyé | 1,87 ms | 1,41 ms | rien n'est calculé loin de la main |
| Sous le ciel : Colline | 1,73 ms | 1,18 ms | le relief caché n'est plus calculé |

Images comparées point par point avant et après : un niveau de couleur d'écart au plus. Sur le mur, d'anciennes affiches surgissaient entre deux autres pendant un collage ; les briques y restent maintenant visibles.

## 18. Version 1.10.0 : invocation, poses et vraie pause

- **Cercle d'incantation** et **treize poses de la table de jeu** : `specs/diaporama.md`. Au plus fort en 3440 × 1440 : 0,59 ms pour le cercle, 0,98 ms pour la table ; 1,11 ms pour l'effet le plus lourd des 54.
- **Pause** : la fenêtre se redessine encore une fois par seconde, et chaque passage faisait avancer les animations d'un dixième de seconde. Le temps des animations s'arrête maintenant avec la musique. `everything_stands_still_when_the_music_is_held` contrôle qu'aucune animation n'envoie deux images différentes.
- **Tirage** : au lancement, le diaporama repartait de la première image avec la même suite d'effets, donc chaque image retrouvait toujours le sien. `deal.rs` tire au hasard et garde les derniers effets de chaque image.
- **Diffusion** : les animations suivent le son avec le retard mesuré de l'appareil (`specs/audio.md`).

Essais : 349 réussis, 133 gestes joués dans l'application, dont 8 dans le mini lecteur.

## 19. Version 1.11.0 : dessin animé, lumières, texte refait

- **Dessin animé** : onze procédés de l'animation 2D en fonctions pures (`trucages.wgsl`, `specs/trucages.md`), une animation à quatre scènes (`cel.wgsl`) et cinq effets du diaporama.
- **Lumières de scène** : la lumière est un masque (`lumieres.wgsl`, `specs/lumieres.md`), une animation à cinq lieux (`scenes_lumiere.wgsl`) et neuf effets du diaporama.
- **Diaporama** : « Tranches », « Marée », « Cinéma en plein air » et « Cercle d'incantation » refaits, moto et pilote dans « Glisse », trois effets retirés (`specs/diaporama.md`).
- **Texte** : les vingt-huit effets repris avec relief, reflets, ombres et décor, dix-huit polices, couleurs inversées, mot derrière l'image (`specs/texte.md`). Cette dernière option ajoute une passe : le fond et le mot d'abord, la photo ensuite, dans un rectangle de l'écran (`split()` dans `gpu.rs` réunit les deux temps mesurés).
- **Pinceau sur deux images** : seuls les personnages et la fumée sautent des images ; le décor et la caméra avancent à chacune.

Aucune dépendance ajoutée. Tout est en Rust et en WGSL.

Mémoire vidéo dans l'application (fenêtre de 1360 × 820, la liste des albums en occupe déjà 265 Mo) : 287 Mo avec une animation, 294 Mo avec un mot dessus, 282 Mo pour « Lumières de scène », 385 Mo après trois animations de suite, dont « Dessin animé ». Au calme, « Lumières de scène » : 28 images par seconde, 6 % de la carte, en qualité « Automatique ».

Essais : 353 réussis, 134 gestes joués dans l'application.
