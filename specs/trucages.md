# Trucages du dessin animé

Onze procédés de l'animation 2D dessinée à la main, réécrits en fonctions pures. Tout est en Rust et en
WGSL : aucun logiciel externe, aucun export à retoucher ailleurs, aucune dépendance ajoutée.

Où les voir :

- **diaporama**, rayon « Dessin animé » : Impact dessiné, Fumée au ralenti, Explosion dessinée, Traînées,
  Contours à la craie ;
- **animation « Dessin animé »** : Duel, Fumée au ralenti, Explosions, Traînées.

## Ce qui est commun aux onze

**Rien ne change dans le moteur.** Les procédés sont des fonctions de `shaders/trucages.wgsl`, incluses
avant l'effet par `Key::source` (`gpu.rs`). Ni le modèle de données, ni les scènes, ni les couches, ni la
boucle de rendu ne sont touchés. Chacun reçoit des secondes et rend une couleur, un masque ou un temps.

**L'horloge.** `since()` donne les secondes depuis l'événement musical retenu, `until()` celles qui restent
avant le prochain (connu d'avance grâce à la carte rythmique du morceau). Les durées s'écrivent en images
de dessin animé : `CEL = 24` par seconde. L'écran, lui, tourne à 60 ou plus : une image de dessin y dure
2,5 rafraîchissements, sans jamais dépendre d'eux.

```rust
// cue.rs → uniforme « eye » : numéro de l'événement, secondes depuis, avant, rang pour cette image.
u.eye = scene.cue;             // [n, since, until, own]
u.ahead = [tune, drop, surge, share];   // force du coup et élan d'un drop
```

**Déterminisme.** Aucun état n'est gardé d'une image à l'autre. Le hasard vient de `hash2(vec2f(i, n))`,
un hachage entier : `n` est le numéro de l'événement. À la même seconde du même morceau, sur la même carte,
l'image est la même ; revenir en arrière redonne le même dessin. Deux cartes graphiques différentes peuvent
s'écarter d'un arrondi, invisible.

**Mémoire.** Aucun tampon ni texture de plus : 0 octet par procédé. Le coût est du calcul par pixel. Les
mesures sont prises sur une RTX 3080, effet complet, décor compris :

| Effet complet | 1920×1080 | 3440×1440 |
|---|---|---|
| Impact dessiné | 0,10 ms | 0,23 ms |
| Fumée au ralenti | 0,64 ms | 1,52 ms |
| Explosion dessinée | 0,06 ms | 0,13 ms |
| Traînées | 0,12 ms | 0,29 ms |
| Contours à la craie | 0,28 ms | 0,68 ms |
| Dessin animé : Duel | 0,61 ms | 1,41 ms |
| Dessin animé : Fumée au ralenti | 0,64 ms | 1,37 ms |
| Dessin animé : Explosions | 0,69 ms | 1,38 ms |
| Dessin animé : Traînées | 0,53 ms | 1,12 ms |

**Garde-fous.** Jamais plus d'un éclair par seconde, jamais d'écran entièrement blanc
(voir [diaporama.md](diaporama.md)). Le réglage « Intensité » réduit tremblements, contrastes et images
d'impact ; en dessous de 25 %, l'image d'impact disparaît.

## 1. Image d'impact

1. **Définition.** Une ou deux images à deux tons francs, sans gris, posées à l'instant du choc : l'œil
   n'a pas le temps de les lire, il les ressent.
2. **Temps.** Images 1 et 2 après l'éclair, opacité 1, aucun fondu. Image 1 : fond noir, contours clairs.
   Image 2 : l'inverse, papier teinté et sujet à l'encre. Seuil : `L > s` avec `s = 1,25 × moyenne + 0,03`,
   borné à [0,06 ; 0,80], pour que la moitié de l'image passe de chaque côté quelle que soit la photo.
3. **Calcul.** `two_tone(l, cut)` : un `smoothstep` large de ±7 % autour du seuil, soit un bord lissé d'un
   pixel et aucun dégradé. `needles(p, n, r0, seed)` ajoute les aiguilles d'encre : l'angle est coupé en
   `n` secteurs, chacun tire au sort sa largeur et son départ.
   ```wgsl
   fn two_tone(l: f32, cut: f32) -> f32 { return smoothstep(cut * 0.93, cut * 1.07, l); }
   fn needles(p: vec2f, n: f32, r0: f32, seed: f32) -> f32
   ```
4. **Où il s'insère.** Dernière étape de `effect()`, quand `t < 3.0 / CEL`. `photo/impact.wgsl`, `cel.wgsl`
   (`duel`).
5. **Coût.** Une lecture d'image, quatre pour les contours, un hachage : moins de 0,05 ms en 3440×1440.
6. **Prérequis.** Aucun. Avec une photo sans sujet détouré, l'image est coupée par sa seule clarté.

## 2. Image étirée

1. **Définition.** Une pose unique où le sujet s'étire entre son départ et son arrivée, en couleurs vives et
   pleines. Elle remplace le flou.
2. **Temps.** 63 ms sur une photo, deux images (83 ms) dans les scènes, opacité 1. Étirement vers l'arrière
   seulement : `x' = x × 0,36` derrière le sujet, `x' = x` devant.
3. **Calcul.** On déforme le point de lecture, pas l'image : `q = vec2f((p.x - at.x) * select(1.0, 0.36,
   p.x < at.x) + at.x, p.y)`, puis le personnage est dessiné en `q`. Sur une photo, 18
   lectures le long de la trajectoire, ramenées à une couleur pleine et ravivée de 35 %. Pour une arme, la forme devient un
   croissant plein : épaisseur `0,090 × sin(π k)` le long de l'arc.
4. **Où il s'insère.** À la place du sujet, avant les effets de surface. `photo/trainees.wgsl`,
   `cel.wgsl` (`dash`, `duel`).
5. **Coût.** Un seul dessin du sujet dans une scène ; 18 lectures d'image sur une photo, pendant 63 ms.
6. **Prérequis.** Sur une photo, le contour du sujet (déjà calculé au chargement). Sans sujet, c'est toute
   l'image qui s'étire.

## 3. Fumée au ralenti

1. **Définition.** Une fumée dessinée volute par volute, qui s'ouvre vite puis presque plus : le temps
   semble suspendu et le regard reste sur le sujet.
2. **Temps.** Ouverture `1 − e^(−2,4 t)`, puis dérive de 4,5 % de la hauteur par seconde. Poses tenues sur deux (12 par seconde). 26 volutes. La
   fumée est mangée de l'intérieur entre 2 et 5 secondes ; deux volutes sur trois passent derrière le sujet.
3. **Calcul.** `lobe()` peint une volute : un disque au bord bourgeonnant (`0,13 |sin 2,5a| + 0,06 |sin
   5,5a|`) en quatre aplats (ombre, corps, clair, liseré). On peint **de l'avant vers l'arrière** et on
   s'arrête dès que le pixel est plein : c'est ce qui la rend abordable.
   ```wgsl
   struct Tones { dark: vec3f, mid: vec3f, lit: vec3f, rim: vec3f };
   fn lobe(c: vec4f, p: vec2f, at: vec2f, r: f32, seed: f32, light: vec2f, gone: f32, k: Tones) -> vec4f
   ```
4. **Où il s'insère.** Entre l'image et le sujet, puis devant le sujet. `photo/fumee.wgsl`, `cel.wgsl`
   (`plume`, `smokes`).
5. **Coût.** Le plus lourd des onze : 1,52 ms en 3440×1440 pour l'effet entier. Sans l'arrêt sur pixel plein,
   il en coûtait 3,5.
6. **Prérequis.** Une vraie simulation de fluide demanderait deux textures d'état et une passe de calcul par
   image. Écarté : une simulation ne ressemble pas à un dessin, et revenir en arrière dans le morceau ne
   redonnerait pas la même fumée.

## 4. Éclair blanc

1. **Définition.** Une image où le sujet n'est plus qu'un aplat clair ; elle prépare l'image d'impact.
2. **Temps.** Image 0 seule (42 ms). Fond à 16 % de sa clarté, sujet à 90 % d'un blanc teinté.
3. **Calcul.** `c = mix(c * 0.16, pale, masque_du_sujet)`.
4. **Où il s'insère.** Juste avant l'image d'impact, dans le même `if`. Toutes les animations ont
   aussi une réaction de lumière commune, plus douce (`engine/react.rs`, de 80 à 115 %).
5. **Coût.** Négligeable.
6. **Prérequis.** Aucun. Limite volontaire : seul le sujet s'éclaire, jamais tout l'écran, et une fois par
   seconde au plus, pour les personnes sensibles aux flashs.

## 5. Arrêt sur impact

1. **Définition.** Le mouvement se fige quelques images au contact : plus le coup est fort, plus l'arrêt
   dure.
2. **Temps.** 3 à 9 images à 60 par seconde : `h = (3 + 6 × force) / 60`. Ensuite le retard est rattrapé
   sans à-coup : `t' = t − h e^(−5 (t − h))`.
3. **Calcul.** Une fonction du temps, rien d'autre. Tout ce qui bouge lit `t'` ; le tremblement et l'image
   d'impact lisent `t`, sinon ils se figeraient aussi.
   ```wgsl
   fn hitstop(t: f32, frames: f32) -> f32 { let h = frames / 60.0;
     if (t < h) { return 0.0; } return t - h * exp(-(t - h) * 5.0); }
   ```
4. **Où il s'insère.** Première ligne de l'effet. La musique, elle, ne s'arrête jamais.
5. **Coût.** Nul.
6. **Prérequis.** Aucun. À éviter sur le temps du monde (défilement, météo) : lui doit continuer.

## 6. Traits de vitesse au pinceau sec

1. **Définition.** Des traits dans l'axe du mouvement, au bord effiloché comme un pinceau presque sec.
2. **Temps.** Redessinés 12 fois par seconde ; opacité `0,85 − 0,45 x` le long du trait ; disparition entre
   0,15 et 0,75 s.
3. **Calcul.** Deux rangées de lignes ; chacune tire au sort sa présence (58 %), son départ, sa longueur et
   son épaisseur `(0,14 à 0,44) × (1 − x)^0,6`. Le manque d'encre est un bruit très étiré, comparé à un seuil
   qui monte avec `x`.
   ```wgsl
   fn streaks(p: vec2f, rows: f32, seed: f32, wet: f32) -> f32   // p.x : de 0 (sujet) à 1 (queue)
   ```
4. **Où il s'insère.** Derrière le sujet, par-dessus le décor.
5. **Coût.** Deux hachages et un bruit par rangée : environ 0,05 ms.
6. **Prérequis.** Aucun.

## 7. Éclat

1. **Définition.** Une tache d'encre qui jaillit du point de contact puis se vide par le centre.
2. **Temps.** 5 images (208 ms). La tête part vite, `1 − (1 − 1,5 k)³`, et la queue la suit à partir de
   10 % : la goutte se détache.
3. **Calcul.** `splat(p, r, k, seed)` : 19 secteurs, chacun une goutte de longueur et de largeur tirées au
   sort. Dessiné deux fois, sombre puis clair et plus petit, pour un liseré.
4. **Où il s'insère.** Après le sujet. Aussi sur chaque temps fort, au ras de l'eau, dans « Explosions ».
5. **Coût.** Un hachage, une racine : négligeable hors de la tache (sortie immédiate).
6. **Prérequis.** Aucun.

## 8. Explosion

1. **Définition.** Une suite réglée : élan, éclair, vacillement, puis de longues secondes de fumée.
2. **Temps.** Élan 5 images (tout se resserre de 4,5 %) → éclair 3 images → flammes qui vacillent 6 images
   (une sur deux à 72 %) → fumée 2,6 à 4,8 secondes → petits éclats de 5 images en suivant les temps.
   Rayon de la flamme : `0,24 + 0,95 (1 − e^(−16 s))`. Refroidissement : `e^(−1,5 s)`.
3. **Calcul.** `blast()` : une étoile de 13 pointes en trois aplats, des volutes placées en spirale d'or
   (`2,399 rad`), des éclats qui filent. L'élan lit `until()` : il commence avant le coup.
   ```wgsl
   fn blast(c0: vec3f, p: vec2f, from_: vec2f, size: f32, s: f32, n: f32,
            body: vec3f, core: vec3f, hot: vec3f, count: i32) -> vec3f
   ```
4. **Où il s'insère.** Sur le décor, sous le premier plan. Dans le diaporama, elle sert de transition : le
   milieu s'ouvre le premier sur la nouvelle image.
5. **Coût.** 1,38 ms en 3440×1440 pour la scène entière, reflet dans l'eau compris (12 volutes au lieu de
   22 dans le reflet).
6. **Prérequis.** L'élan suppose de connaître le coup à l'avance : il manque pendant les premières secondes
   d'un morceau jamais écouté, le temps que sa carte rythmique soit prête.

## 9. Bouffée de fumée

1. **Définition.** La petite bouffée classique d'un pied qui frappe le sol.
2. **Temps.** 7 poses à 11 par seconde, soit 640 ms : petite et sombre, pleine à la 4ᵉ, puis étirée et
   mangée. En boucle, les panaches (`plume`) enchaînent des volutes qui naissent, montent et disparaissent
   sans raccord visible, avec une dérive de 1 à 2 pixels par image.
3. **Calcul.** `puff()` : sept `lobe()` en spirale, tous réglés par le numéro de pose et non par le temps.
   ```wgsl
   fn puff(c0: vec4f, p: vec2f, at: vec2f, size: f32, t: f32, seed: f32, light: vec2f, k: Tones) -> vec4f
   ```
4. **Où il s'insère.** Au point de contact, sous les pieds, après les personnages.
5. **Coût.** Nul hors de son rayon ; environ 0,1 ms dedans.
6. **Prérequis.** Aucun.

## 10. Traînée d'échos

1. **Définition.** Après l'image étirée, des copies du sujet de plus en plus pâles le rattrapent.
2. **Temps.** 5 copies dans « Duel » (facteur 0,72), 9 dans la scène « Traînées » (0,80), 10 sur une photo
   (0,80).
   Opacité de la copie `j` : `a × f^j`. Les copies rejoignent le sujet en `e^(−2,2 t)` à `e^(−5 t)`.
3. **Calcul.** Le sujet est redessiné `j` fois à des places décalées, de la plus lointaine à la plus proche,
   d'une seule couleur. Une copie à moins de 3 % n'est pas calculée.
4. **Où il s'insère.** Entre le décor et le sujet net.
5. **Coût.** Une lecture de contour par copie sur une photo ; un dessin de silhouette par copie dans les
   scènes, limité à sa boîte.
6. **Prérequis.** Des copies de **toute** l'image finie demanderaient de garder les images passées en
   mémoire (dix fois 20 Mo en 3440×1440). Écarté : redessiner coûte moins et reste net.

## 11. Animé sur deux, sur trois

1. **Définition.** Le personnage ne change de pose que 12 ou 8 fois par seconde, pendant que le décor glisse
   à chaque image. C'est ce décalage qui donne l'air dessiné à la main.
2. **Temps.** `posed(n, t) = ⌊24 t / n⌋ × n / 24` : `n = 2` donne 12 poses par seconde, `n = 3` en donne 8.
3. **Calcul.**
   ```wgsl
   fn posed(n: f32, t: f32) -> f32 { return floor(t * CEL / n + 0.001) * n / CEL; }
   ```
   Le `0,001` évite qu'un arrondi fasse hésiter entre deux poses. `boil()` redessine le contour à chaque pose
   pour qu'il « bouille ».
4. **Où il s'insère.** Sur le temps passé au personnage, à la fumée, à l'écharpe, aux pétales (sur trois), au
   grain du papier (sur trois). Jamais sur le décor, la caméra ni les mots.
5. **Coût.** Nul.
6. **Prérequis.** Aucun.

## L'enchaînement complet d'un coup

```
images de 1/24 s   −5 ……… 0 │ 0 │ 1 │ 2 │ 3 ……… 7 │ ……………………… secondes
élan               ▓▓▓▓▓▓▓▓▓ │
éclair                       │ ▓ │
image d'impact               │   │ ▓ │ ▓ │
arrêt (3 à 9/60 s)           │ ▓ │ ▓ │ ▓ │ ▓
image étirée                 │ ▓ │ ▓ │
éclat                        │   │   │ ▓ │ ▓▓▓▓▓▓
traits, échos                │   │   │ ▓ │ ▓▓▓▓▓▓▓▓▓▓▓
bouffée                      │   │   │   │  ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓
fumée                        │   │   │   │   ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓
```

## Pour en ajouter un

1. Écrire la fonction pure dans `shaders/trucages.wgsl`, réglée en images de `CEL`.
2. L'appeler depuis un effet ; rien à déclarer ailleurs.
3. Vérifier : `cargo test -p m36-visuals shaders_are_valid`, puis `gpu_diaporama` ou `gpu_animations`
   (limite : 1,67 ms en 3440×1440).
