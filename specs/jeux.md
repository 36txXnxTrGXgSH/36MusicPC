# Jeux

Trois jeux nés du morceau. Règles dans `src/jeux/`, sans horloge ni image ; tout se calcule à partir de la carte du morceau. Noms, dessins et sons sont à nous.

## Commun

- Quatre niveaux : Facile, Normal, Difficile, Expert.
- Jauge de vie dans Cibles et Pistes : vide, la partie s'arrête aussitôt. « Sans échec » l'empêche.
- Cinq meilleurs résultats gardés par titre, jeu, règle et niveau, sur ce PC seulement.

## Cibles

Modes : Cercles, Tambour, Récolte. Le mode à colonnes correspond à Pistes en jeu « Direct ».

| Réglage | Facile | Normal | Difficile | Expert |
|---|---|---|---|---|
| Précision demandée (OD) | 2 | 4 | 6,5 | 8,5 |
| Vitesse d'approche (AR) | 3 | 5 | 8 | 9,3 |
| Taille (CS) | 3 | 3,5 | 4 | 4,3 |
| Santé (HP) | 2 | 4 | 5 | 6 |

- Fenêtres, de part et d'autre : 300 = 80 − 6 × OD, 100 = 140 − 8 × OD, 50 = 200 − 10 × OD ms. Au-delà : raté.
- Approche : 1800 ms à AR 0, 1200 à AR 5, 450 à AR 10.
- Glissé : la tête touchée dans la fenêtre du 50 suffit pour un 300. Lâcher ou sortir casse la série. Réglage « Glissés stricts » : la tête compte selon sa précision.
- Roue : tenir et tourner autour du centre, 477 tours par minute au plus ; après le plein, chaque tour donne points et santé.
- Score d'un objet : valeur × (1 + série × difficulté / 25) × modificateurs.
- Santé : baisse en continu ; un 300 en rend, une mesure entière en 300 en rend davantage, un raté en retire beaucoup.
- Modificateurs : Facile (OD, AR, CS, HP ÷ 2 ; × 0,5), Demi-vitesse (0,75 × ; × 0,3), Sans échec (× 0,5), Difficile (× 1,4, 10 au plus ; CS × 1,3 ; × 1,06), Caché (× 1,06), Double vitesse (1,5 × ; × 1,12), Lampe (× 1,12).
- Moment fort (passage le plus intense) : étoiles et éclats au rythme, sans effet sur le jeu ; + 20 % de score en Tambour seulement.
- Fond : couche de réussite ou d'échec selon la santé, jamais les deux.

## Pistes

- Façon de jouer : **Guitare** (tenir la frette puis gratter) ou **Direct** (la touche suffit ; doigts et souris y passent d'eux-mêmes).
- Cinq couleurs : vert, rouge, jaune, bleu, orange. Facile 3, Normal 4, Difficile et Expert 5.
- Notes simples, tenues, accords de 2 ou 3, notes d'étoile, notes liées.
- Une note simple accepte des frettes plus basses tenues ; un accord doit être exact.
- Parfait à ± 120 ms : 50 points par frette. Jusqu'à 230 ms trop tôt ou 170 ms trop tard, la note compte encore : 30 points, et la série continue. L'écran dit « Un peu tôt » ou « Un peu tard ».
- Dans un passage serré, l'avance permise se limite aux trois quarts de l'écart avec la note d'avant : un geste ne vole pas la note suivante.
- En « Direct », une note jouée avant sa voisine ne la fait plus perdre.
- Une touche enfoncée colore sa piste entière, du bas de l'écran au fond du manche.
- Note liée : après une note réussie, la bonne frette suffit, même tenue à l'avance. Jamais un accord.
- Série : × 2 à 10, × 3 à 20, × 4 à 30. Un raté la remet à zéro.
- Énergie d'étoile : une suite d'étoiles sans faute remplit un quart, le vibrato sur une étoile tenue aussi. Activable à la moitié ; pleine, elle dure huit mesures. Score doublé (× 8 au plus), jauge plus rapide, notes bleu clair, flammes, réverbération, public.
- Jauge de rock verte, jaune, rouge ; vide, le morceau s'arrête.
- Défilement : selon le tempo et la densité, puis selon le réglage du joueur.

## Glisse

- Décors : un seul choisi, ou « Selon la musique », qui en traverse un nouveau toutes les 28 à 62 secondes, au début d'une section. Le voyage est fixé au départ : le sol change par plaques sur 170 m, le ciel dans un fondu. Jour et nuit de 210 s dans l'océan, la montagne et le désert ; pluie en ville, en mer, au désert et dans « Néon ».
- Trois voies, grille de 3 × 7. Six couleurs : violet, bleu, vert, jaune, orange, rouge, selon la force de l'attaque.
- Trois blocs voisins ou plus de même couleur disparaissent ; un grand groupe et une couleur chaude rapportent plus.
- Colonne débordée : elle se vide et le véhicule ne prend plus rien pendant trois secondes.
- Un bloc manqué ne coûte rien.
- Règles : Assortir (sans pouvoir), Mono (une couleur et des gris, qui ne s'éliminent pas), Porteur (met des blocs de côté), Gomme (efface une couleur), Mélangeur (rebat la grille), Esquive. Le mode à quatre voies et deux véhicules n'est pas prévu.
- Esquive : rien à ramasser, aucun bloc ne doit toucher le véhicule. Une rangée porte un ou deux blocs, un passage reste toujours libre, et aucune voie n'est sûre longtemps.
  - Rangée passée : 10 points par bloc, multipliés par la série (× 4 au plus). Bloc frôlé, à moins de 0,86 voie : 25 points de plus.
  - Trois boucliers ; un choc en coûte un, remet la série à zéro et protège une seconde. Trente rangées de suite en rendent un. Sans bouclier, le choc suivant termine la partie, sauf « Sans échec » (score non classé).
  - Aucun choc : + 25 % à la fin. Pas de bas-côtés.
- Bas-côtés vides au niveau Facile. « Mode fer » : sans bas-côtés, et le premier débordement, ou le premier choc, termine la partie.
- Fin nette : grille vide à la fin, + 25 %.
- Morceau calme : route lente et blocs froids, comme prévu. « Route raide », ou `[as-steep]` dans les étiquettes, la force.

## Écarts et choix

- Un titre n'a pas de piste de guitare séparée : une note ratée étouffe un instant toute la musique, et une corde de synthèse fait la fausse note.
- Le vibrato fait onduler la hauteur de toute la musique, d'un demi-ton environ, pendant une note longue.
- Classement sur ce PC seulement : aucun réseau.
- Les anciens records restent en base, sans être affichés : leurs points ne se comparent plus.
