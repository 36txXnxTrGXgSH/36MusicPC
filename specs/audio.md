# Spec audio

- **Chaîne** : fichier → `Source` → ReplayGain → vitesse/hauteur → rééchantillonnage → tampon → EQ de platine → filtre → gain/pan → somme → EQ général → volume → limiteur → sortie.
- **Transparence** : EQ éteint, vitesse 1, volume 100 %, ReplayGain éteint = échantillons inchangés. Le limiteur n'agit qu'au-delà de 0 dBFS.
- **Enchaînement** : le moteur ouvre le titre suivant avant la fin du courant et écrit à la suite. Fondu de 0 à 12 s, courbe à puissance constante. Pas de fondu entre deux titres consécutifs d'un même album.
- **Formats** : symphonia (MP3, FLAC, ALAC, WAV, AIFF, Vorbis, AAC, CAF, MKA), libopus (Opus), ape-decoder (APE), Media Foundation (WMA), décodeur maison (DSF, DFF non compressé), synthé maison (MIDI).
- **DSD** : décimation FIR vers 176,4 kHz ou plus ; DoP = 24 bits avec marqueurs 0x05/0xFA, seulement en exclusif.
- **EQ** : 10 bandes (31 Hz à 16 kHz), ±12 dB, préampli automatique qui évite la saturation.
- **Normalisation** : ReplayGain des tags, sinon mesure EBU R128, référence −18 LUFS. Jamais de gain qui dépasserait la crête connue.
- **Périphériques** : nouvelle tentative chaque seconde après une perte ; suit la sortie par défaut de Windows si aucun périphérique n'est choisi.
- **Mixage** : 4 platines indépendantes en plus de la lecture principale : volume, pan, EQ 3 bandes, filtre, vitesse, hauteur, boucle, crossfader A/B, enregistrement WAV 24 bits.

## Scratch du vinyle

- **Principe** (`scratch.rs`) : comme sur une platine à vinyle codé, la main donne une position et une vitesse au disque, et le son suit le disque. Un tour vaut 1,8 seconde de musique (33 tours ⅓).
- **Bande** (`Tape`) : les dix dernières secondes entendues, en mémoire. Le moteur la prête par `Scratch::slot` quand le vinyle s'affiche et la reprend quand il disparaît : le rappel audio n'alloue et ne libère rien.
- **Disque** (`Platter`) : il rejoint la main avec un léger retard de feutrine, s'arrête net sous le doigt, garde son élan quand on le lâche et revient à la vitesse 1 en 0,2 s. La lecture reprend là où la main l'a laissée. Sans la main, les échantillons passent inchangés.
- **Son** : courbe d'Hermite sur quatre points, moyenne du chemin parcouru au-delà de la vitesse 1.
- **Coupures** (`Style`) : Libre (Maj, clic droit ou second doigt), Chirp (à chaque changement de sens), Transform (hachures au rythme du morceau), Flare (un clic au milieu du geste).
- **Limites** : on ne recule pas de plus de dix secondes ; la platine principale seulement ; rien pendant un jeu.
