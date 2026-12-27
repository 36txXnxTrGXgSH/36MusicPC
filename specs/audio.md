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
