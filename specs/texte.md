# Texte animé

Des mots frappés par les basses : seuls à l'écran (animation « Texte »), par-dessus n'importe quelle autre animation (touche T), ou dans une photo du diaporama : devant elle, derrière son personnage, ou derrière la photo entière.

## Règles

- **Seulement les basses.** Un effet ne lit que `w.low` : numéro du coup, temps écoulé, force, niveau des graves. Un essai (`words_follow_the_bass_alone`) refuse toute autre source dans `shaders/text/`.
- Aucun texte n'est imposé : sans mot, le titre et l'artiste du morceau s'affichent.
- Les lettres viennent des polices de Windows, lues sur place ; aucune n'est livrée avec l'application.
- Un changement de mot tombe sur une basse, ou sur le changement d'image du diaporama.

## Réglages (`TextConfig`)

| Réglage | Choix |
|---|---|
| Mots | séparés par des virgules, des points-virgules ou des retours à la ligne |
| Ordre | l'un après l'autre, ou au hasard sans répétition |
| Quand | à chaque image (diaporama), toujours là (ailleurs), ou au hasard et pas tout le temps |
| Changer | après 1 à 64 basses, hors du diaporama |
| Place | automatique, en haut, au milieu, en bas |
| Profondeur | devant, derrière le personnage (`behind`), derrière l'image (`back`) |
| Aspect | taille, police (18), capitales, effet (28), couleurs, vitesse, intensité |

**Derrière l'image** : la photo se réduit et le mot en dépasse, en haut, en bas ou de chaque côté. Il monte de derrière elle, dépasse un peu, se pose, puis redescend avant de changer. Le fond est la photo elle-même, très floue. Sans mot, elle reprend tout l'écran. `a_word_shows_from_behind_a_smaller_photo` contrôle qu'il reste toujours plus de 30 % du mot visible et que rien ne sort de l'écran.

**Couleurs inversées de l'image** (`VisualColors::Invert`) : chaque point du mot prend la couleur contraire de ce qui est dessous, plus vive, et toujours nettement plus claire ou plus sombre. Dans une photo, il lit la photo ; posé par-dessus l'écran, il lit la scène déjà composée, sans copie ni passe de plus (`Studio::letter`). Seul dans « Texte », il garde les couleurs de l'animation.

## Effets

| Rayon | Effets |
|---|---|
| Néons | Néon grésillant, Néon arc-en-ciel, Flash de néon, Double contour, Enseigne de bar |
| Lumière | Rideaux d'aurore, Anneaux, Hologramme, Projecteurs |
| En relief | Relief 3D, Chrome années 80, Ronde de lettres, Générique de l'espace, Tableau à volets |
| Jeu vidéo | Pixels, Jeu de combat, Blocs à construire, Terminal, Décodage |
| BD et rue | Onomatopée, Graffiti, Affiche en mouvement, Épines |
| Matières | Feu, Liquide, Éclats, Tranches, Glitch |

« Automatique » en change à chaque mot, jamais deux fois de suite le même.

## Fabrication

Chaque police est une ligne de `FONTS` (`text/glyphs.rs`) : fichiers de Windows essayés dans l'ordre, graisse, largeur, épaississement et espacement. Bahnschrift, police variable de Windows, en donne quatre à elle seule. Chaque effet a la sienne, choisie pour sa matière.

Matières communes, dans `shaders/text/base.wgsl` :

| Fonction | Ce qu'elle donne |
|---|---|
| `slope`, `bevel` | le relief de la lettre et sa pente, tirés de la planche de distances |
| `gloss`, `lamp`, `eye` | l'éclat d'une lampe selon la rugosité (GGX) |
| `studio` | les reflets d'un studio inventé : sol, boîtes à lumière, liseré |
| `behind` | ce qu'on voit au travers du verre ou de l'eau, dévié par la pente |
| `room`, `wall` | un décor avec son relief, ses creux ombrés et son sol |
| `motes`, `shoulder` | la poussière éclairée ; les clairs pliés au lieu d'être coupés |
| `inverse`, `inverted` | la couleur contraire de ce qui est dessous |
| `backdrop` | la photo floue, derrière une photo réduite |

1. `text/glyphs.rs` lit le contour de chaque lettre (`skrifa`) et calcule, à part, une planche de distances : combien de cadratins jusqu'au bord. Les lettres restent nettes à toute taille, et un halo ou un contour ne coûte presque rien. Les bords cachés des polices à traits superposés sont retirés.
2. `text/mod.rs` choisit le mot, l'effet et la place. Dans une photo, il essaie plusieurs hauteurs et garde celle où le sujet cache une partie du mot sans l'effacer.
3. `text/press.rs` dessine. Dans une photo, le mot est imprimé dans une copie de l'image, sous le sujet détouré : tous les effets du diaporama le montrent sans rien savoir de lui.
4. `slideshow::OVER` liste les effets où l'image est trop petite ou trop découpée : le mot se pose alors sur l'écran.

Un effet : un `.wgsl` dans `shaders/text/`, une ligne dans `EFFECTS` et `SHELVES` (`text/mod.rs`), un cas dans `lettering()` (`gpu.rs`). La fonction `effect(p, uv)` reçoit la position en cadratins et rend une couleur ; `word(p)` donne la distance au mot.

Pour trouver la lettre la plus proche, une table donne celle de chaque colonne : trois lettres essayées au lieu de trente-deux, et un coût qui ne dépend plus de la longueur du texte.

## Mesures

Millisecondes par image, 31 décembre 2026, RTX 3080, mot « Minuit », en 1920 × 1080 puis 3440 × 1440 : seul avec son décor, puis ce qu'il ajoute sur une animation, dans une photo et derrière une photo. Limite : 1,67 ms, soit 10 % de la carte à 60 images par seconde. Le mot posé sur une animation s'ajoute au coût de celle-ci : sur un décor déjà lourd, le total dépasse 10 % en très grand écran, et la cadence baisse pour tenir la limite choisie.

| Effet | Seul | Sur une animation | Dans une photo | Derrière la photo |
|---|---|---|---|---|
| Néon grésillant | 0,32 / 0,84 | + 0,23 / + 0,62 | + 0,34 / + 0,41 | + 0,18 / + 0,46 |
| Néon arc-en-ciel | 0,26 / 0,63 | + 0,19 / + 0,48 | + 0,29 / + 0,31 | + 0,15 / + 0,36 |
| Rideaux d'aurore | 0,42 / 1,07 | + 0,31 / + 0,76 | + 0,36 / + 0,39 | + 0,20 / + 0,49 |
| Anneaux | 0,18 / 0,40 | + 0,08 / + 0,20 | + 0,22 / + 0,24 | + 0,10 / + 0,19 |
| Flash de néon | 0,19 / 0,45 | + 0,11 / + 0,25 | + 0,24 / + 0,25 | + 0,11 / + 0,23 |
| Double contour | 0,34 / 0,89 | + 0,23 / + 0,65 | + 0,31 / + 0,43 | + 0,19 / + 0,51 |
| Épines | 0,30 / 0,73 | + 0,22 / + 0,58 | + 0,29 / + 0,39 | + 0,19 / + 0,47 |
| Enseigne de bar | 0,39 / 0,92 | + 0,31 / + 0,79 | + 0,45 / + 0,45 | + 0,23 / + 0,53 |
| Relief 3D | 0,32 / 0,79 | + 0,26 / + 0,67 | + 0,40 / + 0,41 | + 0,24 / + 0,54 |
| Chrome années 80 | 0,23 / 0,51 | + 0,11 / + 0,26 | + 0,26 / + 0,28 | + 0,13 / + 0,26 |
| Ronde de lettres | 0,35 / 0,84 | + 0,28 / + 0,71 | + 0,42 / + 0,48 | + 0,24 / + 0,58 |
| Générique de l'espace | 0,38 / 0,91 | + 0,11 / + 0,25 | + 0,29 / + 0,29 | + 0,11 / + 0,24 |
| Tableau à volets | 0,20 / 0,47 | + 0,13 / + 0,41 | + 0,30 / + 0,30 | + 0,15 / + 0,29 |
| Hologramme | 0,44 / 1,12 | + 0,25 / + 0,68 | + 0,42 / + 0,43 | + 0,21 / + 0,49 |
| Pixels | 0,25 / 0,60 | + 0,14 / + 0,45 | + 0,30 / + 0,32 | + 0,16 / + 0,38 |
| Jeu de combat | 0,25 / 0,59 | + 0,19 / + 0,45 | + 0,38 / + 0,36 | + 0,17 / + 0,36 |
| Blocs à construire | 0,37 / 0,88 | + 0,26 / + 0,73 | + 0,37 / + 0,42 | + 0,22 / + 0,50 |
| Terminal | 0,14 / 0,34 | + 0,11 / + 0,30 | + 0,26 / + 0,28 | + 0,13 / + 0,27 |
| Décodage | 0,18 / 0,45 | + 0,16 / + 0,41 | + 0,30 / + 0,32 | + 0,14 / + 0,31 |
| Onomatopée | 0,33 / 0,88 | + 0,30 / + 0,93 | + 0,43 / + 0,46 | + 0,25 / + 0,65 |
| Graffiti | 0,42 / 1,11 | + 0,31 / + 0,91 | + 0,47 / + 0,51 | + 0,28 / + 0,65 |
| Affiche en mouvement | 0,20 / 0,46 | + 0,20 / + 0,49 | + 0,39 / + 0,38 | + 0,17 / + 0,39 |
| Feu | 0,50 / 1,20 | + 0,37 / + 0,93 | + 0,48 / + 0,48 | + 0,25 / + 0,52 |
| Liquide | 0,20 / 0,49 | + 0,08 / + 0,24 | + 0,25 / + 0,27 | + 0,13 / + 0,25 |
| Éclats | 0,45 / 1,23 | + 0,27 / + 0,75 | + 0,43 / + 0,44 | + 0,30 / + 0,73 |
| Tranches | 0,30 / 0,70 | + 0,24 / + 0,55 | + 0,44 / + 0,37 | + 0,19 / + 0,42 |
| Glitch | 0,25 / 0,60 | + 0,24 / + 0,58 | + 0,41 / + 0,41 | + 0,20 / + 0,44 |
| Projecteurs | 0,44 / 0,98 | + 0,36 / + 0,76 | + 0,59 / + 0,46 | + 0,27 / + 0,53 |

« Inversées de l'image » ajoute 0,12 ms en moyenne et 0,53 ms au plus (3440 × 1440) : 1,15 ms en tout pour le plus lourd, posé sur une animation. Le choix entre lettre claire et lettre sombre se fait sur une zone large (`nearby`), pour qu'une lettre garde un seul ton.

Avec un texte de trente et un caractères en 3440 × 1440, le plus lourd (Feu) atteint 1,5 ms. Économies à garder : le décor n'est pas calculé sous une lettre opaque, `within(p, loin)` évite de lire les lettres trop éloignées, une boucle s'arrête dès que ses tours suivants ne peuvent plus rien ajouter.

Dans l'application, fenêtre de 1360 × 820, qualité « Automatique » : Texte 4,4 % de la carte, Spectre 3,5 %, Spectre avec du texte 3,5 à 4,1 %. Mémoire : 140 à 150 Mo. Le mot garde la finesse de l'écran, même quand l'animation derrière s'allège.
