# Spec interface

- **Classique** : barre latérale (bibliothèque, playlists), liste centrale, transport en bas sur une seule ligne (56 points), panneau « À l'écoute » repliable à droite. Pas de molette.
- **Tactile** : écran + molette de 36Music. 24 crans par tour ; centre = valider ; MENU = retour ; appui long = actions. En lecture, tourner règle le volume. Paysage : écran à gauche, molette à droite. Kiosque = plein écran.
- **Listes** : tri par clic sur l'en-tête, Maj+clic pour une clé secondaire ; Ctrl/Maj pour la sélection multiple ; densité compacte, normale ou aérée.
- **Raccourcis** : Espace lecture/pause · Ctrl+←/→ titre · ←/→ ±5 s · Ctrl+↑/↓ volume · M muet · Ctrl+F recherche · Ctrl+K palette · Ctrl+T tactile · F11 plein écran · F visualiseur · Entrée lire · Suppr retirer.
- **Vue de lecture** : clic droit pour le menu ; G scène, V variante, C couleurs, L table visuelle, 1 à 8 couches, I titre, F3 contrôle, J jeux.
- **Barre du bas** : pochette (ouvre le mini lecteur), titre, cœur, ordre, lecture, répétition, ligne de temps, volume, panneau, « … ». Quand la place manque, le titre raccourcit, puis le cœur, l'ordre et la répétition s'effacent ; ces deux derniers passent alors sous « … ». Sous 620 points, le temps écoulé et le bouton du panneau laissent leur place à la ligne de temps.
- **« … »** : Diffuser sur un appareil, Enregistrer ce qui est joué, Égaliseur, Vitesse et tonalité. Il s'allume quand l'un d'eux est en service ; point rouge pendant un enregistrement.
- **Mini lecteur** (`mini.rs`) : fenêtre à part, sans bordure, 318 × 60. Épingle à trois positions : libre, premier plan déplaçable, premier plan bloqué. Elle ne se redessine que si quelque chose change. Tant qu'elle est là, la grande fenêtre et son bouton dans la barre des tâches disparaissent ; ils reviennent, à la même place et à la même taille, quand on la ferme. Une place gardée hors de tout écran est oubliée à l'ouverture (`on_screen`).
- **Couleur de qualité** (`rank.rs`), reprise de 36Music : haute résolution = sans perte et (24 bits ou plus de 48 kHz) ; sans perte ; compressé = AAC, Opus, Vorbis ; ordinaire = le reste, couleur habituelle. Trois teintes (184°, 44°, 222°) amenées à la même clarté, contraste ≥ 4,5 sur chaque thème. Liseré sur un groupe dont tous les titres ont le même rang.
- **Boucle** : A et B posent les repères, Ctrl+B ouvre le réglage.
- **Accessibilité** : contraste du texte ≥ 4,5 sur chaque thème (test automatique), navigation au clavier, échelle de 80 à 200 %.
- **Cases des effets** (`words.rs`) : cochées = tirées au hasard en automatique. Seuls les écarts avec le choix d'origine sont enregistrés (`VisualLook::flipped`) : un nouvel effet arrive déjà coché ou non selon son réglage d'origine.
- **Apparence des visualiseurs** : variante, couleurs, vitesse et intensité gardées par visualiseur ; fenêtre à droite, l'animation reste visible.
- **Options techniques** : suivies d'un « i », expliquées au survol en mots simples (`help.rs`).
