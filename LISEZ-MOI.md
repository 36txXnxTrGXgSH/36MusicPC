# 36MusicPC

Lecteur et gestionnaire de musique pour Windows. Tout reste chez vous : pas de compte, pas de télémétrie, pas de connexion à Internet.

## Démarrer

- **Installateur** : `36MusicPC-1.11.0.msi`, sans droits administrateur. Données dans `%LOCALAPPDATA%\36MusicPC`.
- **Version portable** : décompresser le zip et lancer `36musicpc.exe`. Données dans le dossier `donnees` voisin.
- **Depuis les sources** : `demarrer.bat`.

Au premier lancement, choisissez votre dossier de musique, ou déposez-le sur la fenêtre. Une carte en bas à droite montre l'avancement, puis annonce « Bibliothèque chargée ». Les fichiers ne sont jamais modifiés sans votre demande.

**Ouvrir vos fichiers audio avec 36MusicPC** : acceptez la proposition du premier lancement, ou passez par Réglages → Bibliothèque. Windows ouvre alors sa page de réglages ; cliquez-y sur « Définir par défaut ». Un double-clic sur un morceau le lit dans la fenêtre déjà ouverte. Un fichier hors de vos dossiers se lit sans être ajouté à la bibliothèque.

## Utiliser

| Pour | Faire |
|---|---|
| Lire un titre | double-clic, ou Entrée |
| Remplir la file | y glisser des titres, ou des fichiers de l'Explorateur |
| Trouver un titre | Ctrl+F |
| Lancer une commande ou écrire à l'assistant | Ctrl+K |
| Passer au mode tactile à molette, et en revenir | Ctrl+T |
| Voir l'animation en grand | F |
| Garder une petite fenêtre sous la main | cliquer sur la pochette en bas à gauche, ou Ctrl+M |
| Écouter sur une enceinte ou une télévision | « … » en bas à droite, puis « Diffuser sur un appareil » |
| Répéter un passage | A, puis B |
| Jouer sur la musique | J |
| Ranger, étiqueter, noter, ajouter à une playlist | clic droit sur un titre |
| Parler à l'assistant | tenir F9 |

La liste complète est dans Réglages → Raccourcis.

**Mode tactile** : tourner autour de la molette fait défiler le menu, ou règle le volume pendant la lecture. Le centre valide, un appui long ouvre les actions du titre, MENU revient en arrière. Glisser l'écran à gauche ou à droite change de titre.

**Mini lecteur** : précédent, lecture, suivant et volume, dans une petite fenêtre qui reste même si la grande est réduite. L'épingle a trois positions : libre, puis au premier plan et déplaçable, puis au premier plan et bloquée. Un clic sur sa pochette ramène la grande fenêtre.

**Diffuser sur un appareil** : la recherche montre trois listes.

| Liste | Ce qu'on y trouve |
|---|---|
| Wi-Fi et réseau local | télévisions, enceintes et amplis compatibles DLNA (UPnP), allumés et sur le même réseau |
| Bluetooth | enceintes et casques déjà associés, et ceux à proximité en mode association |
| Sorties de cet ordinateur | haut-parleurs, écran HDMI, carte son |

Pour un appareil Wi-Fi, Windows peut demander d'autoriser 36MusicPC : acceptez pour les réseaux privés. Il garde quelques secondes de musique d'avance : un changement de titre s'entend avec ce retard, et l'image attend le son. Google Cast (Chromecast) et AirPlay ne sont pas pris en charge.

**Couleur des titres** : turquoise pour la haute résolution (24 bits ou plus de 48 kHz), or pour le sans perte, argent pour l'AAC, l'Opus et le Vorbis, couleur habituelle pour le MP3. Un liseré de la même couleur entoure un album, un artiste, un genre ou une année dont tous les titres ont la même qualité. Réglages → Affichage pour s'en passer.

## Animations

Ouvrez « À l'écoute » en grand (F), puis faites un **clic droit sur l'image** : tout est dans ce menu.

| Touche | Effet |
|---|---|
| F, Maj+F | agrandir, animation suivante |
| G | scène suivante |
| V, C | variante suivante, couleurs suivantes |
| 1 à 8, L | cacher une couche, ouvrir la table visuelle |
| I | titre et temps sur l'image |
| F11, Ctrl+L | plein écran, verrouiller les commandes |
| Ctrl+Maj+S, Ctrl+Maj+R | enregistrer une image, filmer la vue avec le son |
| F3 | cadence, temps de calcul et mémoire |

**Familles** : Classiques, Animations 2D, Animations 3D, Époques, Jeu vidéo, Images et textes, Mes scènes. Tous les menus suivent ce rangement.

**Plateforme** (famille Jeu vidéo) : un petit héros en gros pixels court tout seul, saute en rythme et ramasse des notes. Dix environnements : prairie, souterrain, neige, forêt, désert, château, ciel, plage, ville et gothique. « Voyage » les enchaîne : le nouveau décor arrive par la droite, sans coupure, même quand le morceau change. Le jour passe, le temps aussi ; le genre du morceau, ou à défaut son énergie, oriente les lieux et la météo.

**Maison 3D** : une rue vivante. Le jour, les stores, les fleurs et les passants suivent la musique ; la nuit, chaque appartement s'allume à sa façon : lampe, néon, télévision, boule à facettes… Variantes : « Jour et nuit », « Nuit de fête », « Belle journée », « Orage ».

**Buée** : un miroir de douche. « Buée » laisse deviner ce qu'il y a derrière, « Miroir essuyé » l'efface en partie ou en entier, « Dessins au doigt » trace des formes. **Peinture** : toiles abstraites, différentes à chaque fois : gestes, éclaboussures, aquarelle, formes. Buée et peinture existent aussi pour vos images, dans le diaporama.

**Vinyle à scratcher** : appuyez sur le disque et bougez, à la souris ou au doigt. La musique suit la main comme sur une platine.

| Geste | Effet |
|---|---|
| Appuyer sans bouger | le disque s'arrête, le son aussi |
| Pousser, tirer | le son avance ou recule, à la vitesse de la main |
| Lancer puis lâcher | le disque file, puis reprend sa vitesse normale |
| Maj, clic droit ou second doigt | coupe le son, comme le curseur de la table de mixage |

En haut de l'image, quatre boutons choisissent comment le son est coupé **pendant que vous tenez le disque**, comme le fait un DJ avec l'autre main. Sans la main sur le disque, ils ne changent rien.

| Bouton | Ce qu'il fait |
|---|---|
| Libre | rien : c'est vous qui coupez le son |
| Chirp | coupe à chaque changement de sens de la main ; le geste gazouille |
| Transform | hache le son quatre fois par temps, au rythme du morceau |
| Flare | coupe chaque geste en deux, d'un coup bref |

Le petit curseur à leur droite est un témoin : à droite le son passe, à gauche il est coupé. Pour ne plus scratcher par mégarde : « Variantes et couleurs » → « Scratch ».

**Lieux vivants** : « Sous le ciel » (caméra fixe, des amis regardent passer le jour, la nuit, les oiseaux, les avions et l'orage), « Train » (ville, campagne, montagne, océan), « Plage » (vue du dessus, avec crabes, tortues et dauphins). **Espace** : « Hublot » et « Système solaire ». **Objets** : « Vieux téléviseur » et « Affiches ». Chacun a trois variantes.

**Dessin animé** : « Duel », « Fumée au ralenti », « Explosions », « Traînées ». **Lumières de scène** : « Fresque fluo », « Concert », « Grotte peinte », « Vitrail », « Aquarium » ; la musique allume le lieu, le silence l'éteint.

**Effets en automatique** : dans « Variantes et couleurs », chaque effet a une case. Cochée, il fait partie de ceux qui se succèdent ; décochée, il ne vient que si vous cliquez sur son nom. Le tirage est au hasard, et une image ne revient jamais avec l'effet de son dernier passage.

**Scènes** : 29 scènes mélangent plusieurs animations. « Selon la musique » choisit d'après le tempo, la tonalité et l'énergie, et change sur un temps fort. La table visuelle règle chaque couche : opacité, mélange, bande du son écoutée. Une scène modifiée est enregistrée à part ; l'originale reste disponible.

**Styles** : années 70, 80 et 2000, moderne, organique, et des mondes en 3D. Le monde vient du son du morceau : le même titre redonne toujours le même.

**Rythme suivi** : dans « Variantes et couleurs » ou au clic droit, choisissez ce qui fait battre les animations : tempo, grosse caisse, caisse claire, batterie, charleston, basse, mélodie, accents ou drops. « Automatique » prend dans chaque passage ce qui porte le mieux le rythme, et l'affiche. Un voyant bat à côté de chaque choix : prenez celui qui tombe juste à l'oreille. Un drop accélère aussi l'animation un instant.

**Réactions à la musique** (même panneau) : pendant une montée, l'image accélère et se colore ; au drop, elle éclate ; pendant une pause, elle se calme.

- **Tempo net ou flou** : l'application mesure sa confiance dans le tempo, passage par passage. Au-dessus de 55 %, le battement mène. En dessous, ce sont les attaques des instruments, les montées et le volume.
- **Style** : lu dans le genre du fichier, sinon deviné au son, juste environ deux fois sur trois. Choisissez-le s'il se trompe.
- **Écarter la voix** : coché d'office. Le chant n'agit pas sur les animations. C'est un filtre, pas une séparation parfaite.

**Texte** : touche T, clic droit → « Texte », ou « Ajouter du texte » dans « Variantes et couleurs ».

| Réglage | Effet |
|---|---|
| Mots | séparés par des virgules : Mot1, Mot2, Mot3. Vide : le titre et l'artiste |
| Ordre | l'un après l'autre, ou au hasard |
| À chaque image | un mot par photo du diaporama ; un mot seul revient à toutes |
| Au hasard, pas tout le temps | un mot surgit sur une basse, reste un moment, puis s'en va |
| Profondeur | devant la photo, derrière son personnage, ou derrière l'image : la photo se réduit et le mot en dépasse |
| Couleurs | celles de l'effet, du thème, les vôtres, ou « Inversées de l'image » : le contraire de ce qui est dessous |
| Police | dix-huit au choix, ou celle de l'effet |

Les mots ne bougent que sur les basses. Vingt-huit effets, en six rayons : néons, lumière, en relief, jeu vidéo, BD et rue, matières. « Texte » existe aussi comme animation à part, avec un décor.

**Consommation** : Réglages → Affichage → « Carte graphique au plus », 5 % par défaut, le double pour la 3D et les grands paysages. La qualité et la cadence s'ajustent pour s'en approcher. En plein écran sur un très grand écran, afficher l'image dépasse déjà ce chiffre. Quand la musique s'arrête ou que la fenêtre est cachée, les animations se figent et ne consomment plus rien. F3 montre la consommation en direct.

**Diaporama** : Réglages → Affichage → « Choisir les images… ». Prenez une image, tout son dossier sera utilisé. Soixante-cinq effets, rangés en dix rayons dans « Variantes et couleurs » : image entière, manga et BD, dessin animé, lumières, contours, matières (buée, papier, peinture), découpée, décors, plusieurs images, jeux. « Automatique » en change à chaque image. Avec « Silhouette en spectre », le contour du sujet devient une barre de spectre. Le sujet est repéré sans IA ; s'il n'est pas net, un autre effet prend le relais.

Formats lus : JPEG, PNG, WebP, GIF, BMP, TIFF, TGA, ICO, QOI, PNM, DDS, HDR, EXR, Farbfeld et SVG. Les GIF, WebP et PNG animés bougent. HEIC, AVIF, JPEG XL et photos RAW si Windows sait les ouvrir.

Un petit « i » suit chaque option technique : passez le curseur dessus pour l'explication.

## Boucle et extrait

Touche A au début du passage, B à la fin, puis Ctrl+B pour régler et enregistrer. Les repères se déplacent sur la forme d'onde et s'accrochent aux temps ; tenez Alt pour les poser librement.

| Fichier | Extrait |
|---|---|
| WAV, AIFF, FLAC, ALAC | mêmes échantillons |
| MP3, AAC (M4A), Ogg Vorbis, Opus | même son compressé, recopié sans perte |
| AAC et MP2 bruts | recopiés, coupés à 13 ms près |
| WMA | encodé une nouvelle fois par Windows |
| APE, DSD, MIDI | enregistrés en FLAC |

Avec un fondu, les formats compressés doivent être encodés à nouveau ; l'application le signale. Un extrait Vorbis peut commencer jusqu'à 23 ms trop tôt dans certains autres lecteurs. Le fichier d'origine n'est jamais modifié.

## Jeux

Touche J, avec un titre de la bibliothèque en cours.

- **Pistes** : cinq couleurs au plus. Façon « Guitare » : tenez la frette, puis grattez ; façon « Direct » : la touche suffit. Un geste un peu tôt ou un peu tard compte encore, pour un peu moins de points. Accords, notes tenues, notes liées, série jusqu'à × 4. Les suites d'étoiles chargent une énergie qui double le score. La jauge de rock vide arrête le morceau.
- **Cibles** : des cercles à toucher quand l'anneau se referme, des tracés à suivre, des roues à tourner, à la souris ou au doigt. Deux autres modes : « Tambour » et « Récolte ». Sept modificateurs, du plus doux au plus dur.
- **Glisse** : une route en 3D sculptée par le morceau ; elle monte quand il se calme, plonge et accélère quand il s'emballe. Rassemblez trois blocs de la même couleur ; une grille vide à la fin rapporte 25 % de plus. Six règles : « Assortir », « Esquive » (éviter tous les blocs), « Mono », « Porteur », « Gomme », « Mélangeur ». Huit décors, au choix ; « Selon la musique » les traverse l'un après l'autre, sans coupure, avec le jour, la nuit et la pluie. Six véhicules, dans la couleur de votre choix.

**Touches** : « Touches… », dans le menu des jeux, change celles de chaque jeu. Glisse se joue aussi à la souris, au doigt ou à la manette.

Quatre niveaux, une démonstration, et les cinq meilleurs scores gardés par titre, règle et niveau. Le bouton « Règles » explique chaque jeu. Les notes viennent du son du morceau : même titre, même partie. Une manette convient aussi.

Si vos coups semblent décalés, surtout avec un casque Bluetooth, choisissez « Caler le son » : huit battements suffisent, et le réglage est gardé pour cet appareil.

## Assistant

Les commandes simples écrites avec Ctrl+K marchent sans rien ajouter. L'application ne télécharge jamais rien.

**Relier une IA déjà installée** (facultatif) : ouvrez Ollama, LM Studio, llama.cpp ou un autre serveur local compatible, puis choisissez son modèle dans Réglages → Voix → « IA de cet ordinateur ». Elle comprend alors les demandes libres : « fais une playlist Route avec tous mes titres rock ». Le modèle doit savoir appeler des outils. Seules les adresses de cet ordinateur sont acceptées. L'IA peut chercher, lire, créer des playlists et changer l'affichage, jamais modifier un fichier de musique. Une petite IA peut se tromper dans ses phrases : l'écran fait foi.

**Parler** (facultatif) : placez `ggml-small.bin` de whisper.cpp (environ 470 Mo) dans le dossier des modèles, indiqué dans Réglages → Voix.

## Limites

- Les fichiers protégés (DRM) ne se lisent pas.
- WMA passe par le composant de Windows, absent des éditions « N ».
- ASIO n'est pas inclus : il faut compiler avec `--features m36-core/asio` et le kit de Steinberg. Le mode exclusif WASAPI couvre le besoin courant.
- Le visage de l'IA est une ébauche.
- Sans carte graphique, l'affichage est lent et la pochette remplace les animations.
- Une vidéo filmée garde la taille de la vue, 1920 × 1080 au plus, à 30 images par seconde.
- Une carte de morceau (temps, sections, jeux) n'est pas calculée au-delà de 20 minutes.

## Développer

Lire `CONTEXT.md`, puis la spec du domaine dans `specs/`. `empaqueter.ps1` fabrique l'installateur et le zip dans `dist/`.

## Licence

Logiciel propriétaire, tous droits réservés. Utilisation personnelle gratuite, sans modification. Texte complet dans `LICENSE` ; composants tiers dans `NOTICE.md` et `LICENCES-TIERCES.txt`.
