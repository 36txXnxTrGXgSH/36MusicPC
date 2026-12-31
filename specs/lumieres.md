# Lumières de scène

Des idées d'animations où la lumière révèle ou transforme une scène plongée dans le noir. Pas de barres
d'égaliseur : ce qui bouge, c'est ce que l'on voit.

**Fait** renvoie à ce qui existe dans l'application : le diaporama (rayon « Lumières ») et l'animation
« Lumières de scène ». Les autres sont des idées prêtes à écrire, classées ; dites lesquelles vous plaisent.

## Ce que le son commande

| Mot employé plus bas | Mesure dans l'application |
|---|---|
| basses, médiums, aigus | `level1.xyz`, énergie de chaque bande, de 0 à 1 |
| sept bandes fines | `level2`, des infrabasses au souffle |
| coup | `hits` : grosse caisse, caisse claire, charleston, basse, mélodie, drop |
| volume | `track.z`, enveloppe lissée |
| temps, mesure | `place.xy`, avancement de 0 à 1, calé sur la carte rythmique |
| montée | `surge`, élan avant et pendant un drop |
| silence | volume sous un seuil, attaque courte, retour long |
| note dominante | `notes`, douze demi-tons |

## 🔦 Projecteurs et faisceaux

| Nom | La scène | Ce qui s'anime, et avec quoi |
|---|---|---|
| **Poursuite** — *fait : « Projecteurs »* | Une image cachée, un rond de lumière qui la fouille. | Vitesse du balayage ↔ tempo. Ouverture ↔ montées. Tremblement du bord ↔ basses. |
| **Sauts de rond** — *fait : « Projecteurs »* | Le rond va d'un point à l'autre sans jamais traîner. | Saut ↔ chaque temps, avec un léger dépassement. Taille ↔ force du coup. Dérive lente entre deux. |
| **Trois faisceaux croisés** — *fait : « Projecteurs », « Trois couleurs »* | Trois ronds ; où ils se couvrent, la lumière s'additionne. | Un rond par bande : clarté ↔ basses, médiums, aigus. Rapprochement ↔ volume. |
| **Loupe de lumière** | Le noir se referme jusqu'à un point, puis s'ouvre sur toute la scène. | Rayon ↔ volume (montée 80 ms, descente 600 ms). Centre plus vif ↔ basses. |
| **Ampoule fatiguée** | Une pièce vide, une ampoule nue qui hésite. | Clarté = bruit lent, amplitude ↔ volume. Coupures brèves ↔ aigus. |
| **La servante** — *fait : « Concert »* | Plus un bruit : la scène s'éteint, une seule lampe reste allumée au milieu. | Extinction ↔ silence (attaque 150 ms, retour 1,5 s). |
| **Faisceau qui dessine** | Un point lumineux trace un dessin au trait dans l'air. | Avance sur la courbe ↔ volume cumulé. Traînée plus longue ↔ note tenue. Épaisseur ↔ basses. |

## 🟣 Ultraviolet

| Nom | La scène | Ce qui s'anime, et avec quoi |
|---|---|---|
| **Mur à l'encre invisible** — *fait : « Lumière noire »* | Un mur de briques ; une lampe UV passe, l'image y est peinte. | Balayage ↔ tempo. Largeur de la lampe ↔ volume. |
| **Fresque de rue** — *fait : « Fresque fluo »* | Méduses, fleurs, lune : chaque motif dort sur le mur. | Un motif ↔ un coup. Durée ↔ force. Persistance d'environ huit temps. |
| **Seuil d'encre** | L'encre ne répond qu'à partir d'un certain niveau : les détails arrivent un à un. | Seuil de révélation ↔ inverse du volume. Détails fins ↔ aigus. |
| **Fantômes** | Des silhouettes apparaissent et s'effacent, l'une appelant l'autre. | Apparition ↔ attaque d'une note (40 ms). Effacement 2 s. Cascade ↔ notes rapprochées. |
| **Battement violet** | Tout le mur répond d'un coup, puis plus rien. | Éclat ↔ grosse caisse, extinction 100 à 200 ms. Couleur ↔ note dominante. |
| **Traçage** | Une lampe-stylo écrit ; l'encre garde le trait et s'accumule. | Longueur du trait ↔ durée de la note. Usure ↔ silences. |
| **Trois encres** — *fait : « Fresque fluo »* | Trois encres sur le même mur, chacune sous sa lampe. | Violet ↔ basses, bleu ↔ médiums, vert ↔ aigus. |

## 💡 Lumières qui transforment

| Nom | La scène | Ce qui s'anime, et avec quoi |
|---|---|---|
| **Lampe torche** — *fait* | L'image devient un relief ; les ombres tournent autour de la lampe, tenue à la souris. | Portée ↔ volume. Tremblement ↔ basses. |
| **Le jour qui monte** | La même scène de la nuit au plein jour, au fil du morceau. | Hauteur de la lumière ↔ avancement et volume. Chaleur ↔ montées. |
| **Onde de lumière** | Un cercle part d'un point et allume ce qu'il touche. | Un cercle ↔ une grosse caisse. Vitesse ↔ tempo. Épaisseur ↔ basses. |
| **Stroboscope sage** | Des poses arrêtées, comme sur une piste de danse. | Pose ↔ coup, 20 à 50 ms de lumière. Une fois par seconde au plus, jamais tout l'écran : règle de l'application. |
| **Concert** — *fait* | Sept projecteurs à la poutre, un groupe en contre-jour, la foule. | Un projecteur ↔ une bande. Éventail ↔ mesures. Contre-jour ↔ basses. |
| **Vitrail** — *fait* | Une nef ; la rosace se projette au sol et glisse. | Rotation ↔ tempo. Couleurs plus vives ↔ volume. Rayons ↔ médiums. |
| **Persiennes** — *fait* | Une pièce, le soleil entre les lames. | Ouverture ↔ basses. Poussière ↔ aigus. |
| **Phare** | Une côte de nuit ; le faisceau révèle rochers, bateau, falaise. | Tour ↔ mesures. Portée ↔ volume. Écume ↔ coups. |
| **Bougie** — *en partie : cierges du « Vitrail »* | Une table, une flamme, le reste se devine. | Vacillement = bruit. Jaune vers blanc ↔ volume. Fumée ↔ silence. |
| **Vieil écran** — *fait : « Vieux téléviseur », « Mur de téléviseurs »* | La pièce n'est éclairée que par l'écran. | Clarté de la pièce ↔ clarté de l'image. Neige ↔ aigus. |

## 🎭 Récits

| Nom | La scène | Ce qui s'anime, et avec quoi |
|---|---|---|
| **Lever de rideau** — *fait : « Rideau de scène »* | Noir, la rampe, puis le rideau s'ouvre. | Ouverture en deux élans ↔ changement d'image. Plis ↔ basses. |
| **Lever de soleil** | Une ligne d'horizon, des ombres qui raccourcissent. | Hauteur du soleil ↔ avancement du morceau. Rougeoiement ↔ basses. |
| **Éclair dans la nuit** — *fait : « Nuit d'orage »* | Une image vue un instant, puis son souvenir sur la rétine. | Éclair ↔ coup fort. Rémanence : les clairs restent plus que les sombres. |
| **Fin de concert** | Les lampes s'éteignent une à une, la salle se vide. | Une lampe ↔ une phrase. Dernière lueur ↔ dernière note. |
| **Musée la nuit** — *fait : « Musée »* | Une galerie fermée ; un spot va d'un cadre à l'autre. | Changement de cadre ↔ passages du morceau. Clarté ↔ volume. |
| **Coulisses** | On regarde la scène depuis le côté : la lumière passe entre les pans. | Fente de lumière ↔ médiums. Ombres des danseurs ↔ temps. |
| **La fenêtre** — *fait : « Persiennes »* | Un rai de soleil, de la poussière. | Poussières ↔ aigus. Nuage qui passe ↔ volume. |
| **Aquarium** — *fait* | Une grande vitre, des visiteurs en ombre. | Rayons ↔ basses. Bulles ↔ aigus. Banc de poissons ↔ médiums. |
| **Grotte peinte** — *fait : « Grotte », « Grotte peinte »* | Une torche réveille un troupeau peint. | Flamme ↔ basses. Chaque bête court ↔ sa bande. |
| **Salle de cinéma** — *fait en plein air* | Le faisceau du projecteur dans la fumée, le grain de la pellicule. | Faisceau ↔ clarté de l'image. Grain ↔ aigus. |

## 🌈 Couleurs

| Nom | La scène | Ce qui s'anime, et avec quoi |
|---|---|---|
| **Trois couleurs** — *fait* | Un projecteur rouge, un vert, un bleu : les vraies couleurs n'existent qu'à leur croisement. | Une couleur ↔ une bande. Rapprochement ↔ volume. |
| **Gélatines** | Des filtres glissent devant la lampe. | Changement ↔ mesures. Glissement ↔ tempo. |
| **Noir et fluo** — *fait : « Fresque fluo »* | Lumière noire et encres. | Voir plus haut. |
| **Arc-en-ciel qui balaie** | Un prisme tourne et promène son spectre sur l'image. | Angle ↔ temps. Largeur des bandes ↔ sept bandes du son. |
| **Du froid au chaud** | La même image, d'un néon froid à une lampe d'atelier. | Température ↔ équilibre entre aigus et basses. |
| **Lumière polarisée** | Un verre sous contrainte : des franges de couleur dans la matière. | Franges ↔ basses. Rotation du filtre ↔ tempo. |

## Les cinq que je ferais ensuite

1. **Phare** : la plus forte pour une image de paysage, et la moins vue.
2. **Onde de lumière** : une seule fonction, marche avec toutes les photos.
3. **Fantômes** : le contour du sujet est déjà calculé.
4. **Lever de soleil** : suit tout le morceau, donne une raison de rester.
5. **Faisceau qui dessine** : le plus surprenant, le plus long à régler.

## L'astuce : la lumière est un masque

On n'éclaire pas la scène : on calcule d'abord **où il y a de la lumière**, un nombre de 0 à 1 par pixel, et
on montre la scène au travers. Trois ingrédients suffisent.

1. **Le masque.** Pour un rond : `d = distance au centre − rayon`. Négatif dedans, positif dehors.
2. **La chute douce.** Pas de bord net : une rampe de part et d'autre, plus large quand la lampe est loin.
   ```
   plein = adouci(+flou, −flou, d)
   ```
3. **Le halo, sur le bord seulement.** Un second terme, plus large et faible, qui s'ajoute **sans passer par
   la scène** : c'est l'air éclairé. Le poser partout laverait les noirs.
   ```
   halo   = 0,16 × e^(−7 × max(d, 0))
   lumière = plein × (0,82 + 0,18 × cœur)
   résultat = scène × (ambiance + couleur × lumière) + couleur × halo
   ```

Trois précautions font la différence :

- **Additionner les lampes avant de multiplier par la scène.** Deux faisceaux qui se croisent donnent alors
  plus de lumière, pas un collage.
- **Garder un noir habité.** `ambiance` vaut 2 à 4 %, un peu bleue et désaturée : on devine les formes.
- **Plier les clairs au lieu de les couper.** `o / (1 + 0,75 × max(clarté − 0,8 ; 0))` évite la tache
  blanche au milieu du rond.

Côté son : une attaque courte (20 à 40 ms) et une chute longue (300 à 800 ms). C'est cette dissymétrie, plus
que l'intensité, qui donne l'impression que la lumière entend la musique.

Dans l'application, c'est `shaders/lumieres.wgsl` : `spot()` rend le masque et le halo, `beam()` le faisceau
vu de côté, `dim()` le noir habité, `lit()` le pli des clairs, `motes()` la poussière.

## Coût

RTX 3080, effet complet. Limite de l'application : 1,67 ms.

| | 1920×1080 | 3440×1440 |
|---|---|---|
| Projecteurs | 0,37 ms | 0,88 ms |
| Trois couleurs | 0,08 ms | 0,17 ms |
| Lumière noire | 0,16 ms | 0,38 ms |
| Lampe torche | 0,18 ms | 0,41 ms |
| Persiennes | 0,11 ms | 0,26 ms |
| Rideau de scène | 0,12 ms | 0,28 ms |
| Nuit d'orage | 0,22 ms | 0,52 ms |
| Grotte | 0,48 ms | 1,19 ms |
| Musée | 0,14 ms | 0,31 ms |
| Fresque fluo | 0,34 ms | 0,81 ms |
| Concert | 0,47 ms | 1,15 ms |
| Grotte peinte | 0,60 ms | 1,41 ms |
| Vitrail | 0,38 ms | 0,82 ms |
| Aquarium | 0,35 ms | 0,83 ms |
