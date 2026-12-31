# Tâches

Critères communs à chaque tâche : `cargo test -p <module>`, `cargo clippy --all-targets -- -D warnings` et `cargo fmt --check` verts ; contrat public inchangé ou mis à jour dans `ARCHITECTURE.md`. Le statut est dans `STATE.json`.

| Id | Tâche | Module | Dépend de | Critère propre |
|---|---|---|---|---|
| S0-1 | Squelette, documents, traits serveur | tous | – | l'arbre compile |
| S1-1 | Décodage de tous les formats | m36-core | S0-1 | un fichier par format décodé |
| S1-2 | Moteur, enchaînement sans blanc, fondu | m36-core | S1-1 | aucun échantillon perdu entre deux titres |
| S1-3 | EQ, ReplayGain, vitesse, tonalité, boucle | m36-core | S1-2 | gains mesurés |
| S1-4 | WASAPI partagé et exclusif, changement à chaud | m36-core | S1-2 | la lecture reprend |
| S2-1 | Base, analyse incrémentale, pochettes | m36-core | S0-1 | second passage sans relecture |
| S2-2 | Playlists, recherche, étiquettes, rangement, doublons | m36-core | S2-1 | rangement annulable |
| S3-1 | Fenêtre classique, listes, file, palette | m36-ui | S1-2, S2-1 | `--gestes` sans échec |
| S4-1 | Cinq thèmes, éditeur, import et export | m36-ui | S3-1 | contraste ≥ 4,5 |
| S5-1 | Visualiseurs | m36-visuals | S1-2 | shaders validés |
| S5-2 | Variantes, couleurs, scènes 3D, effets du diaporama | m36-visuals, m36-ui | S5-1 | moins de 8 ms par image en 1080p |
| S5-3 | Éditeur d'animation par image | m36-visuals, m36-ui | S5-2 | **attendre l'accord** |
| S5-4 | Analyse en direct et carte des morceaux | m36-analyse, m36-core | S1-2 | son vers analyse sous 33 ms, aucune réservation |
| S5-5 | Couches, scènes RON, règles, menu, table visuelle | m36-visuals, m36-ui | S5-4 | `gpu_blends` exact |
| S5-6 | Styles par époque, mondes 3D, GIF et WebP animés | m36-visuals | S5-5 | moins de 8 ms par image en 1080p |
| S5-7 | Boucle, extraits, vidéo | m36-core, m36-ui | S1-3 | chaque format relu et comparé |
| S5-8 | Jeux Pistes et Cibles, calage | m36-jeux, m36-ui | S5-4 | démonstration parfaite sur de vrais titres |
| S5-10 | Consommation : repos, plafond, mémoire rendue | m36-visuals, m36-ui | S5-6 | moins de 5 % en 2D dans une fenêtre, 0 au repos |
| S5-11 | Jeu Glisse, décors, véhicules, touches au choix | m36-jeux, m36-visuals, m36-ui | S5-8 | trajet toujours possible, `--gestes` sans échec |
| S5-12 | Familles d'animations, animation Plateforme | m36-visuals, m36-ui | S5-5 | huit environnements vus |
| S5-13 | Règles complètes des trois jeux, modes et modificateurs | m36-jeux, m36-core, m36-ui | S5-11 | `specs/jeux.md` suivi, `--gestes` sans échec |
| S5-14 | Seize effets d'images, transition Spectre | m36-visuals, m36-ui | S5-10 | moins de 10 % en « Maximale », effet par effet |
| S5-15 | Rythme suivi au choix, douze effets d'images, Pistes plus tolérant, Esquive | m36-analyse, m36-jeux, m36-visuals, m36-ui | S5-14 | frappes reconnues sur sons fabriqués, moins de 10 % à pleine finesse |
| S5-16 | Buée, peinture, maison 3D, pages, climat, mondes sans rechargement | m36-visuals, m36-ui | S5-15 | moins de 1,6 ms par image, sol visible jamais refait |
| S5-17 | Sept animations, huit effets d'images, vinyle à scratcher | m36-core, m36-visuals, m36-ui | S5-16 | moins de 1,67 ms par image en 3440 × 1440, un tour = 1,8 s de musique, gestes du disque réussis |
| S5-18 | Texte animé, montées et drops, confiance du tempo, style, voix écartée, halo de l'éventail | m36-analyse, m36-core, m36-visuals, m36-ui | S5-17 | moins de 1,67 ms par image en 3440 × 1440, mots sur les seules basses, gestes réussis |
| S5-19 | Barre sur une ligne, mini lecteur, diffusion, couleur de qualité, cases des effets, poses de la table, cercle d'incantation, pause franche | m36-core, m36-visuals, m36-ui | S5-18 | télévision simulée, contrastes ≥ 4,5, rien ne bouge en pause, moins de 1,67 ms par image en 3440 × 1440, gestes réussis |
| S5-20 | Dessin animé, lumières de scène, quatre effets refaits et trois retirés, texte refait, mot derrière l'image, couleurs inversées, mini lecteur seul à l'écran | m36-core, m36-visuals, m36-ui | S5-19 | moins de 1,67 ms par image en 3440 × 1440, aucun mot caché à plus de 70 %, gestes réussis |
| S5-9 | Fond d'écran animé | projet 36Wallpapers | S5-6 | **plus tard, dans l'autre projet** |
| S6-1 | Mode tactile et molette | m36-ui | S3-1 | 24 crans par tour |
| S7-1 | Quatre platines, enregistrement | m36-core, m36-ui | S1-3 | mix relu |
| S8-1 | Règles, whisper, IA locale, voix, avatar | m36-ia | S1-2 | phrases de la spec comprises |
| S9-1 | Icône, MSI, zip portable | packaging | tous | installeur construit |
| S9-2 | Essai de whisper avec un vrai modèle et un micro | m36-ia | S8-1 | une phrase dite, une action faite |
| S9-3 | IA locale avec un vrai modèle | m36-ia | S8-1 | `tests/local_ai.rs` sans échec |
| S9-4 | Chargement visible, dépôt dans la file, ouverture depuis Windows | m36-core, m36-ui | S3-1 | `--gestes` sans échec |
| S10-1 | Serveur local | src/server | S9-1 | **ne pas commencer sans demande** |
