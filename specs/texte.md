# Texte animé

Des mots frappés par les basses : seuls à l'écran (animation « Texte »), par-dessus n'importe quelle autre animation (touche T), ou dans une photo du diaporama, derrière le personnage.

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
| Place | automatique, en haut, au milieu, en bas ; derrière le personnage |
| Aspect | taille, police (10), capitales, effet (28), couleurs, vitesse, intensité |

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

1. `text/glyphs.rs` lit le contour de chaque lettre (`skrifa`) et calcule, à part, une planche de distances : combien de cadratins jusqu'au bord. Les lettres restent nettes à toute taille, et un halo ou un contour ne coûte presque rien. Les bords cachés des polices à traits superposés sont retirés.
2. `text/mod.rs` choisit le mot, l'effet et la place. Dans une photo, il essaie plusieurs hauteurs et garde celle où le sujet cache une partie du mot sans l'effacer.
3. `text/press.rs` dessine. Dans une photo, le mot est imprimé dans une copie de l'image, sous le sujet détouré : tous les effets du diaporama le montrent sans rien savoir de lui.
4. `slideshow::OVER` liste les effets où l'image est trop petite ou trop découpée : le mot se pose alors sur l'écran.

Un effet : un `.wgsl` dans `shaders/text/`, une ligne dans `EFFECTS` et `SHELVES` (`text/mod.rs`), un cas dans `lettering()` (`gpu.rs`). La fonction `effect(p, uv)` reçoit la position en cadratins et rend une couleur ; `word(p)` donne la distance au mot.

Pour trouver la lettre la plus proche, une table donne celle de chaque colonne : trois lettres essayées au lieu de trente-deux, et un coût qui ne dépend plus de la longueur du texte.

## Mesures

Millisecondes par image en 3440 × 1440, sur une RTX 3080, avec le mot « Minuit » : seul avec son décor, puis ce qu'il ajoute sur une animation, puis dans une photo. Limite : 1,67 ms, soit 10 % de la carte à 60 images par seconde. Le mot posé sur une animation s'ajoute au coût de celle-ci : sur un décor déjà lourd, le total dépasse 10 % en très grand écran, et la cadence baisse pour tenir la limite choisie.

| Effet | Seul | Sur une animation | Dans une photo |
|---|---|---|---|
| Néon grésillant | 0,63 | + 0,54 | + 0,27 |
| Néon arc-en-ciel | 0,40 | + 0,25 | + 0,20 |
| Rideaux d'aurore | 1,25 | + 1,19 | + 0,46 |
| Anneaux | 0,30 | + 0,13 | + 0,16 |
| Flash de néon | 0,33 | + 0,19 | + 0,19 |
| Double contour | 0,77 | + 0,66 | + 0,37 |
| Épines | 0,67 | + 0,58 | + 0,34 |
| Enseigne de bar | 0,68 | + 0,57 | + 0,33 |
| Relief 3D | 0,70 | + 0,56 | + 0,36 |
| Chrome années 80 | 0,45 | + 0,26 | + 0,25 |
| Ronde de lettres | 0,77 | + 0,65 | + 0,37 |
| Générique de l'espace | 0,39 | + 0,13 | + 0,21 |
| Tableau à volets | 0,38 | + 0,24 | + 0,24 |
| Hologramme | 0,69 | + 0,30 | + 0,27 |
| Pixels | 0,60 | + 0,34 | + 0,29 |
| Jeu de combat | 0,49 | + 0,34 | + 0,28 |
| Blocs à construire | 0,76 | + 0,66 | + 0,38 |
| Terminal | 0,22 | + 0,18 | + 0,26 |
| Décodage | 0,57 | + 0,35 | + 0,28 |
| Onomatopée | 0,47 | + 0,45 | + 0,31 |
| Graffiti | 0,68 | + 0,51 | + 0,34 |
| Affiche en mouvement | 0,19 | + 0,18 | + 0,21 |
| Feu | 1,36 | + 1,16 | + 0,52 |
| Liquide | 0,36 | + 0,23 | + 0,25 |
| Éclats | 1,02 | + 0,72 | + 0,36 |
| Tranches | 0,41 | + 0,28 | + 0,28 |
| Glitch | 0,42 | + 0,46 | + 0,31 |
| Projecteurs | 0,84 | + 0,54 | + 0,36 |

Avec un texte de trente-deux lettres, le plus lourd (Feu) atteint 1,63 ms.

Dans l'application, fenêtre de 1360 × 820, qualité « Automatique » : Texte 4,4 % de la carte, Spectre 3,5 %, Spectre avec du texte 3,5 à 4,1 %. Mémoire : 140 à 150 Mo. Le mot garde la finesse de l'écran, même quand l'animation derrière s'allège.
