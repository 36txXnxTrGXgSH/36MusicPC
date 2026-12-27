# Spec IA locale

- **Chaîne** : micro 16 kHz → détection de parole → whisper → règles → IA locale si aucune règle ne convient → `Command` → réponse affichée, et dite si la voix est activée.
- **Règles d'abord** : les commandes courantes répondent en moins d'une milliseconde et sans modèle.
- **Modèle de voix** (dans `modeles\`) : `ggml-*.bin` pour whisper, `small` conseillé. Chargé à la première demande, déchargé après 5 min.
- **IA locale** : serveur choisi par l'utilisateur (`voice.server`, `voice.model`), détecté sur les ports habituels, boucle locale seulement. Outils dans `tools.rs`, dialogue dans `local.rs` : 8 allers-retours au plus, 4 échanges gardés. En cas de panne, retour aux règles.
- **Déclenchement** : bouton ou F9 maintenu (défaut) ; mot d'éveil « Musique » en option.
- **Similarité** : genre, tempo, énergie, brillance et empreinte timbrale (13 MFCC moyens + écarts). Calculée en local pendant l'inactivité.
- **Avatar** : `AvatarState` = `Idle, Listening, Thinking, Speaking, Feeling(Mood)`.
