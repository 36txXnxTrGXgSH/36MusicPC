# Qualité de rendu : état des techniques

Audit du 31 décembre 2026, fait en lisant les shaders. Trois familles d'images : les **textes** (`shaders/text/`), les **scènes 2D** et effets du diaporama (`shaders/`, `shaders/photo/`), et les **mondes en 3D** (`shaders/world/`, `glisse/`).

| N° | Technique | Textes (avant → 1.11) | Scènes 2D | Mondes 3D |
|---|---|---|---|---|
| 1 | Instances et variantes | sans objet | présente | présente : blocs triés sur la carte, `keep()` |
| 2 | Bruit fbm à hachage entier | présente | présente ; aucun `sin` haché | présente |
| 3 | Relief et normales | faible → présente (`slope`, `bevel`) | présente là où la lumière est proche | présente |
| 4 | Rugosité, éclat GGX | absente → présente (`gloss`, `studio`) | faible | présente (`shine`) ; plus simple dans Glisse |
| 5 | Creux et ombres de contact | absente → présente au sol et au mur | faible | **absente** |
| 6 | Ciel | sans objet | présente, un seul climat | présente |
| 7 | Ombres douces | faible → présente | présente, dessinée cas par cas | **absente** : rien ne porte d'ombre |
| 8 | Reflets | présente, ternis et ondulés | présente | faible : le ciel seulement |
| 9 | Translucidité, liseré | faible → présente (verre, eau, néon) | présente (contre-jours) | faible |
| 10 | Particules | faible → présente (`motes`) | présente | présente |
| 11 | Lumière dans l'air | faible → présente (Projecteurs) | présente depuis 1.11 (`beam`) | faible : brume sans rayons |
| 12 | Débordement de lumière | par la distance à la lettre, net et sans coût | par calcul, aux bords éclairés | présente, sur les seules fortes lumières |
| 13 | Flou de mouvement | volontairement absent : un mot reste lisible | image étirée au lieu du flou | présente ; absente de Glisse |
| 14 | Étalonnage | clairs pliés, vignette, tramage | `film()`, vignette, tramage | ACES, vignette, tramage |

Le panneau, les textes de l'interface et les listes ne passent par aucun de ces effets.

## Les trois plus rentables

Aucun n'est commencé : ils changent l'allure de scènes déjà validées.

1. **Ombres dans les mondes 3D et Glisse** (5 et 7). Le manque le plus visible : les blocs, les véhicules et les obstacles semblent flotter. Une carte d'ombres de 2048 points au bord adouci, et un assombrissement près du sol. Estimation : 0,25 à 0,40 ms, 16 Mo.
2. **Rayons dans la brume des mondes 3D** (11). La brume existe déjà ; il lui manque des trouées de lumière. Calcul au quart de la taille, puis adouci. Estimation : 0,20 à 0,30 ms, 5 Mo. À faire après les ombres, dont il se sert.
3. **Un étalonnage commun aux scènes 2D** (14). Aujourd'hui chaque scène plie ses clairs à sa façon. Une seule courbe rendrait les fondus entre animations plus homogènes. Estimation : moins de 0,05 ms, aucune mémoire, mais toutes les scènes sont à revoir une par une.

Les estimations viennent du coût de passes semblables déjà présentes ; elles ne sont pas mesurées.
