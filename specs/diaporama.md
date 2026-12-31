# Diaporama

Les images du dossier sont la matière des animations : découpées, masquées, déformées, empilées. Chaque effet est un shader de `src/visuals/shaders/photo/`, une ligne dans `STYLES` (`slideshow.rs`) et une dans `effect()` (`gpu.rs`).

Trois sources d'images dans un shader :

- `now`, l'image affichée, et `before`, la précédente, pendant une transition ;
- `after`, l'image suivante, déjà chargée : un effet peut la dévoiler lui-même ;
- `pile`, seize vignettes carrées du dossier, renouvelées peu à peu.

`after` et `pile` ne sont chargées que pour les effets qui s'en servent (`NEEDS`), et rendues avec les autres images.

## Rythme et événements

- Le pulse suit des frappes entendues, pas la grille du tempo. Source au choix (`Pulse`) : automatique, tempo, grosse caisse, caisse claire, batterie, charleston, basse, mélodie, accents, drops. « Automatique » choisit pour chaque passage la source la plus nette et la plus régulière, et suit les drops quand le morceau en est plein.
- Un effet peut attendre un événement (`src/visuals/cue.rs`) : la prochaine frappe marquante est connue d'avance, `u.eye` en donne le numéro, le temps écoulé et le temps restant. `gap()` fixe l'écart permis entre deux événements d'un effet.
- Un drop accélère le mouvement un instant. Le reste des réactions (montées, pauses, style, confiance du tempo) est dans `rythme.md`.
- Un mot peut être imprimé dans la photo, derrière son sujet, ou dépasser de derrière la photo entière : `texte.md`.
- Les effets tirés des jeux montrent les vraies notes du morceau, calculées par `m36-jeux`.

## Effets à mise en scène

| Effet | Ce qui se passe |
|---|---|
| Éventail de cartes | à chaque événement, la vue passe à une autre carte, qui sort de la main ; les cartes ne tremblent ni ne battent, seul le halo autour de la carte choisie suit la musique |
| Table de jeu | une carte s'approche, se pose au milieu du tapis et y reste environ cinq secondes. À la pose, un effet tiré au hasard parmi treize : brûlée, cœurs, poison, électrique, notes de musique, bulles d'alcool, lumière divine, enfer, ténèbres, plante, glace, pixels, galaxie (`poses.wgsl`). Aucune carte ne tremble ni ne bat |
| Cercle d'incantation | un anneau se trace, des orbites basculent autour, la lumière monte et l'image se matérialise au milieu ; ensuite les anneaux tournent derrière son sujet, sur les passages du morceau. Dessin original |
| Choc d'animé | arrêt à l'encre en deux tons, lignes de vitesse derrière le sujet, onde, fissures |
| Grain de BD | aplats, trame de points qui gonfle à la frappe, trait d'encre |
| Page de BD | les cases s'ouvrent une à une, la page tourne, la pleine page arrive en couleur |
| Zoom rythmé | coupe en gros plan, recul rapide, lent retour ; un coup sur quatre plonge vers le sujet |
| Séisme | grondement avec la basse, secousse à la frappe, image fendue en blocs, poussière |
| Glitch classique, Cassette classique | versions de la 1.4, à côté des nouvelles |
| Buée sur le miroir | un miroir de douche embué : l'image se devine, des gouttes coulent, la vapeur monte avec les graves |
| Miroir essuyé | le même miroir, essuyé en entier, d'un grand geste ou d'un rond au milieu ; la buée revient par plaques |
| Page tournée | le coin se soulève sur les temps ; au changement, la page s'enroule depuis ce coin et découvre la suivante |
| Page déchirée | une bande part à chaque événement et laisse voir l'image suivante, bords blancs et fibres visibles |
| Peinture | croquis au crayon, puis quatre couches de touches de plus en plus fines, qui suivent les formes, jusqu'à la photo |
| Vieux téléviseur | l'image passe à l'antenne d'un poste à tube : balayage, neige, changement de chaîne |
| Mur de téléviseurs | la photo occupe tout le mur, puis chaque poste reprend une image du dossier |
| Planètes d'images | la photo enveloppe une planète, les autres images du dossier sont ses lunes |
| Tranches | l'image taillée en lames épaisses ; sur les passages elles s'écartent, chacune nette avec sa tranche et son ombre, puis se remettent en place |
| Cinéma en plein air | la photo sur un grand écran, le soir, devant des voitures et des amis ; le faisceau du projecteur traverse l'air |
| Fenêtre du train | la photo est le paysage, vu de la banquette ; un tunnel amène la suivante |
| Mur d'affiches | les photos sont collées, se décollent et se recouvrent |
| Marée | la photo est posée sur le sable mouillé ; une vague arrive avec son épaisseur, sa mousse et son ombre, la recouvre et laisse la suivante |
| Impact dessiné, Fumée au ralenti, Explosion dessinée, Traînées, Contours à la craie | procédés du dessin animé à la main : `trucages.md` |
| Projecteurs, Trois couleurs, Lumière noire, Lampe torche, Persiennes, Rideau de scène, Nuit d'orage, Grotte, Musée | la lumière révèle l'image cachée dans le noir : `lumieres.md` |
| Jeu : Pistes, Cibles, Glisse | la scène du jeu dans un paysage qui change en avançant ; l'image du moment devant ou au centre, celles du dossier sur les côtés. Dans « Glisse », une moto et son pilote, vus de dos, remplacent le palet |

Retirés en 1.11 : « Profondeur 3D » (le relief était deviné d'après un contour automatique ; au moindre écart, le sujet se déchirait à l'écran), « Apesanteur » et « Jeu : Tambour ». Leur rang reste vide dans `STYLES`, pour que les choix enregistrés gardent leur sens.

## Tirage des effets

- En automatique, l'effet est tiré au hasard parmi les cases cochées qui conviennent à l'image, en préférant ceux qui n'ont pas servi depuis longtemps (`deal.rs`).
- Une image ne revient jamais avec l'effet de ses derniers passages. Les quatre derniers sont gardés entre deux lancements dans `diaporama.bin` : des empreintes seulement, ni nom ni chemin.
- Le diaporama reprend après la dernière image vue.
- Musique en pause : ni l'image, ni l'effet, ni le compte à rebours n'avancent. Le temps des animations est celui de la musique.

Règles :

- moins de 10 % de la carte de référence (RTX 3080) à 60 images par seconde en qualité « Maximale », soit 1,6 ms par image ; `gpu_diaporama` le vérifie effet par effet ;
- une proposition déjà présente s'ajoute à l'effet existant, jamais en double ;
- pas plus d'un éclair par seconde, et jamais d'écran entièrement blanc.

Jeux et paysages : le niveau ne se recharge jamais. L'image change sur place, panneau par panneau ou carte par carte, pendant que la route continue. L'heure, la météo et le lieu viennent de `climate.rs` : un jour de 200 secondes, un nouveau pays annoncé 14 secondes avant d'y entrer.

Changement d'image des autres effets : l'écran affiché est copié une fois, et la transition part de cette copie. L'effet suivant est construit avant d'être montré.

Allègement automatique : la part de la carte est lue pendant la lecture. En « Maximale », la limite est de 10 %, comme les affiche le Gestionnaire des tâches. Seule la cadence baisse (`FULL`, `pace.rs`) ; une image garde tous ses points et tous ses détails.

| Palier | Images par seconde | Points calculés |
|---|---|---|
| Maximale | choix de l'utilisateur | tous |
| Maximale, 45 images/s | 45 environ | tous |
| Maximale, 35 images/s | 35 environ | tous |
| Maximale, 28 images/s | 28 environ | tous |

La cadence exacte dépend de l'écran : une image reste affichée un nombre entier de balayages (`Pace::interval`). À 165 Hz, les paliers donnent 55, 41, 33 et 27,5 images par seconde ; à 60 Hz, 60, 60, 30 et 30. Des délais fixes donnaient auparavant 36 images par seconde au lieu de 30, et des images de durées inégales.

Le palier retenu est gardé pour chaque effet, et l'application remonte quand la place revient. Le choix « Automatique » garde ses propres paliers (`TIERS`), qui réduisent aussi la finesse.

Ce pourcentage dépend de la fréquence de la carte. À 210 MHz, dix pour cent affichés représentent un pour cent de sa puissance ; `Usage::clock` donne cette fréquence. En 3440 × 1440, l'image vide coûte déjà une dizaine de pour cent.

Économies à garder :

- lire la pile et les images floues à un niveau de réduction adapté à la taille affichée ;
- sortir tôt d'une boucle sur les cartes ou les blocs ; ne calculer un bloc qu'une fois par rayon ;
- aucun passage supplémentaire : chaque effet tient en un seul dessin ;
- parcourir une main de cartes du dessus vers le fond et s'arrêter sur une carte opaque ;
- écarter une case dont le point le plus proche est déjà trop loin (`least`, dans `vitrail.wgsl`) ;
- un grain de lumière ne se calcule que près de lui ; `hash2` donne deux tirages pour le prix d'un.

## Mesures

RTX 3080, qualité « Maximale », 28 décembre 2026. « Calcul » : temps de la carte par image, à pleine fréquence, en 1920 × 1080 puis 3440 × 1440, sans allègement, et la part que cela prend à 60 images par seconde en 3440 × 1440. « Fenêtre » : pourcentage du Gestionnaire des tâches dans l'application, fenêtre de 1360 × 820, allègement automatique compris, avec les images par seconde tenues.

| Effet | 1.7 | Calcul, ms | Part | Fenêtre | Images/s |
|---|---|---|---|---|---|
| Mouvement simple |  | 0,13 / 0,30 | 1,8 % | 9,5 % | 56 |
| Silhouette en spectre |  | 0,17 / 0,35 | 2,1 % | 9,7 % | 28 |
| Aura du sujet |  | 0,20 / 0,49 | 2,9 % | 5,9 % | 28 |
| Contours néon |  | 0,17 / 0,42 | 2,5 % | 9,1 % | 28 |
| Cercle |  | 0,19 / 0,45 | 2,7 % | 7,3 % | 42 |
| Barres |  | 0,13 / 0,30 | 1,8 % | 9,0 % | 42 |
| Glitch |  | 0,16 / 0,36 | 2,2 % | 8,6 % | 42 |
| Mur de blocs 3D |  | 0,35 / 0,83 | 5,0 % | 8,2 % | 28 |
| Kaléidoscope |  | 0,14 / 0,33 | 2,0 % | 8,1 % | 42 |
| Cassette vidéo |  | 0,16 / 0,37 | 2,2 % | 9,2 % | 56 |
| Reflet sur l'eau |  | 0,13 / 0,30 | 1,8 % | 8,9 % | 56 |
| Mosaïque |  | 0,17 / 0,41 | 2,5 % | 7,2 % | 34 |
| Éclatement |  | 0,31 / 0,75 | 4,5 % | 9,0 % | 56 |
| Vitrail |  | 0,39 / 0,95 | 5,7 % | 9,3 % | 34 |
| Fenêtres |  | 0,38 / 0,92 | 5,5 % | 9,6 % | 34 |
| Forme vivante |  | 0,23 / 0,55 | 3,3 % | 8,2 % | 42 |
| Carrousel |  | 0,35 / 0,86 | 5,2 % | 9,9 % | 34 |
| Image dans le spectre |  | 0,17 / 0,41 | 2,4 % | 9,9 % | 38 |
| Cadre qui respire |  | 0,28 / 0,67 | 4,0 % | 9,6 % | 34 |
| Tunnel d'images |  | 0,14 / 0,32 | 1,9 % | 9,2 % | 42 |
| Mur de pochettes |  | 0,14 / 0,33 | 2,0 % | 7,4 % | 42 |
| Éventail de cartes |  | 0,26 / 0,65 | 3,9 % | 7,9 % | 34 |
| Liquide |  | 0,20 / 0,47 | 2,8 % | 7,9 % | 42 |
| Double exposition |  | 0,15 / 0,34 | 2,1 % | 9,4 % | 42 |
| Éclairs d'images |  | 0,14 / 0,33 | 2,0 % | 4,6 % | 30 |
| Collage |  | 0,38 / 0,92 | 5,5 % | 8,1 % | 29 |
| Table de jeu |  | 0,27 / 0,67 | 4,0 % | 7,8 % | 33 |
| Glitch classique |  | 0,14 / 0,32 | 1,9 % | 3,7 % | 34 |
| Cassette classique |  | 0,15 / 0,34 | 2,1 % | 7,5 % | 42 |
| Choc d'animé |  | 0,22 / 0,53 | 3,2 % | 6,5 % | 29 |
| Grain de BD |  | 0,19 / 0,45 | 2,7 % | 8,8 % | 34 |
| Page de BD |  | 0,15 / 0,34 | 2,0 % | 7,8 % | 34 |
| Zoom rythmé |  | 0,18 / 0,44 | 2,7 % | 9,6 % | 42 |
| Séisme |  | 0,30 / 0,73 | 4,4 % | 7,9 % | 29 |
| Jeu : Pistes | refait | 0,45 / 1,05 | 6,3 % | 9,1 % | 29 |
| Jeu : Cibles | refait | 0,25 / 0,57 | 3,4 % | 7,7 % | 34 |
| Buée sur le miroir | ajouté | 0,22 / 0,53 | 3,2 % | 9,8 % | 34 |
| Miroir essuyé | ajouté | 0,37 / 0,86 | 5,2 % | 7,9 % | 29 |
| Page tournée | ajouté | 0,10 / 0,23 | 1,4 % | 8,6 % | 42 |
| Page déchirée | ajouté | 0,46 / 1,09 | 6,6 % | 8,9 % | 29 |
| Peinture | ajouté | 0,47 / 1,14 | 6,8 % | 8,0 % | 29 |

Ajoutés dans la 1.8.0, mesurés le 30 décembre 2026 sur la carte seule :

| Effet | Calcul, ms | Part |
|---|---|---|
| Vieux téléviseur | 0,34 / 0,85 | 5,1 % |
| Mur de téléviseurs | 0,23 / 0,56 | 3,4 % |
| Planètes d'images | 0,33 / 0,92 | 5,5 % |
| Fenêtre du train | 0,15 / 0,37 | 2,2 % |
| Mur d'affiches | 0,24 / 0,48 | 2,9 % |

Refaits ou ajoutés dans la 1.11.0, mesurés le 31 décembre 2026 sur la carte seule, version de contrôle :

| Effet | Calcul, ms | Part |
|---|---|---|
| Tranches | 0,25 / 0,57 | 3,4 % |
| Cinéma en plein air | 0,42 / 1,06 | 6,3 % |
| Marée | 0,37 / 0,88 | 5,3 % |
| Cercle d'incantation | 0,29 / 0,64 | 3,8 % |
| Jeu : Glisse | 0,52 / 1,17 | 7,0 % |

Les quatorze autres sont dans `trucages.md` et `lumieres.md` ; le plus lourd est « Fumée au ralenti », 1,52 ms.

- Le pourcentage de la fenêtre varie d'environ deux points d'une mesure à l'autre, selon la fréquence de la carte et les autres programmes ouverts. Huit effets ont été repris pour cette raison. L'allègement met deux à trois secondes à se régler : un effet peut dépasser 10 % pendant ce temps.
- « Images/s » compte une ou deux images de plus par seconde, dues à l'outil de mesure.
- Fenêtre agrandie en 3440 × 1440, au palier le plus lent (28 images par seconde) : 12 à 19 % affichés, à une fréquence de 10 à 18 %. Soit 1,3 à 3,5 % de la puissance de la carte. Passer sous 10 % affichés demanderait de calculer moins de points : ce n'est pas fait, la finesse d'abord.
- Transitions : 0,12 à 0,19 ms en 1920 × 1080.
- Mémoire : 154 à 192 Mo, 287 au plus pendant la lecture d'une très grande image.
