# Ce que les animations entendent

Le morceau entier est étudié avant d'être joué (`TrackMap`, gardée en base : 0,9 s de calcul pour trois minutes de musique, contre 0,2 s en 1.8.0, à cause du repérage de la voix). Rien n'est deviné en cours de route : une montée se reconnaît au drop qui la suit. En attendant la carte, l'écoute en direct (`src/analyse/live.rs`) prend le relais.

Pas de Web Audio ici : 36MusicPC est écrit en Rust. L'équivalent d'un `AnalyserNode` est `Extractor` (FFT de ce qui sort des enceintes) ; celui de `requestAnimationFrame`, `Visualizer::shader(&Frame)`.

## 1. Événements

| Demandé | Nom dans le code | D'où il vient |
|---|---|---|
| Pulsation, battement, tempo, cadence | `Moment::since_beat`, `beat_phase`, `TrackMap::bpm` | `rhythm.rs` : grille du tempo, suivie temps par temps |
| Confiance du tempo | `Moment::trust`, de 0 à 1, par passage | `rhythm::trust` : les attaques tombent-elles sur la grille plus souvent qu'au hasard ? |
| Drop | `Feel::impact` : 1 au drop, 0 trois secondes après | `events::arcs` : retour de l'énergie et des graves |
| Montée | `Feel::tension` : grandit jusqu'au drop | `events::arcs` |
| Pause, breakdown | `Feel::hush` | `events::arcs` |
| Impulsion, transitoire, onset | `SoundFrame::hits`, un par source (grosse caisse, caisse claire, charleston, basse, mélodie) | `hits.rs` |
| Accent | `Pulse::Accent`, `hits[ACCENT]` | `events::marks` : la plus forte attaque d'un voisinage |
| Syncope, contretemps | `Feel::offbeat` | `events::syncopes` : frappe entre deux temps, suivie d'un temps vide |
| Enveloppe (attaque, décroissance) | `Style::envelope` | sèche pour l'électronique, longue pour l'orchestre |
| Énergie spectrale | `SoundFrame::bands`, `level1`, `level2` | FFT, bandes de largeur musicale |
| Oscillation, fréquence angulaire | `Moment::beat_phase` et `bar_phase` × 2π | un tour par temps ou par mesure |
| Variations d'intensité, crescendo | `Feel::swell`, `Feel::slope` | volume du passage, comparé au reste du morceau |
| Coup de basse | `low`, `low_count`, `low_since`, `low_force` | attaques de l'extrême grave, à 10 ms près |

## 2. Confiance du tempo

Seuil : `SURE = 0.55` (`map.rs`). Il s'applique passage par passage, pas au morceau entier.

- **Au-dessus** : le réglage habituel. « Automatique » suit la source qui porte le mieux le rythme : grosse caisse, drops, batterie, ou le tempo.
- **En dessous** : le tempo n'est plus utilisé. Les animations suivent les accents, ou la mélodie si elle est plus nette, puis les montées, drops et variations de volume.

« Variantes et couleurs » → « Réactions à la musique » affiche ce que l'application a compris ; F3 donne le détail.

## 3. Style

Dans l'ordre : le choix de l'utilisateur, le genre écrit dans le fichier, puis le son (`Style::guess`). Deviné au son, il est juste environ deux fois sur trois ; les erreurs restent entre voisins, et l'orchestre est reconnu neuf fois sur dix.

Part de chaque événement (`share`, dans `react.rs`) :

| Style | Montée | Drop | Pause | Contretemps | Accent | Basse | Souffle |
|---|---|---|---|---|---|---|---|
| Électronique | 1 | 1 | 1 | 0,8 | 0,6 | 1 | 0,15 |
| Hip-hop | 0,7 | 0,7 | 0,8 | 1 | 0,7 | 1 | 0,2 |
| Rock | 0,8 | 0,8 | 0,8 | 0,7 | 1 | 0,8 | 0,2 |
| Pop | 0,8 | 0,8 | 0,8 | 0,7 | 0,7 | 0,8 | 0,3 |
| Acoustique | 0,4 | 0,4 | 0,5 | 0,4 | 0,8 | 0,4 | 0,6 |
| Orchestre | 0,7 | 0,7 | 0,6 | 0,2 | 0,8 | 0,3 | 1 |
| Ambiance | 0,3 | 0,2 | 0,4 | 0 | 0,3 | 0,2 | 1 |

## 4. Voix

Écartée d'office (« Écarter la voix »). Aucun séparateur de sources n'est embarqué : ce serait un modèle de plusieurs centaines de mégaoctets. À la place, un filtre (`voice.rs`) repère ce qui est au centre du son et dont la hauteur glisse, puis retire cette part des médiums. 88 % des instants sont bien classés, sur des titres comparés à leur version instrumentale. Les graves ne sont jamais touchés.

**Des effets propres à la voix ? Non.** La voix ne porte ni le tempo ni les drops, sa détection reste approchée sans séparateur, et un effet qui se trompe se voit tout de suite. La case décochée la rend aux animations, comme un instrument parmi d'autres.

## 5. De l'événement à l'image

Une seule table, `LINKS` dans `src/visuals/engine/react.rs`. Chaque ligne : une cause, un réglage, une force. Le réglage vaut `1 + force × événement × part du style`.

| Événement | Vitesse | Amplitude | Halo | Lumière | Couleur | Échelle |
|---|---|---|---|---|---|---|
| Montée | +45 % | +15 % | +30 % | | +18 % | +3 % |
| Drop | +25 % | +35 % | +80 % | +10 % | +25 % | +3 % |
| Pause | −35 % | −30 % | | −14 % | −25 % | |
| Contretemps | | +12 % | | | | |
| Accent | | | +12 % | | | |
| Basse | | | +15 % | | | |
| Volume du passage | | ±35 % | | ±10 % | | |
| Crescendo, diminuendo | ±30 % | | | | | |

Garde-fous : la lumière reste entre 80 et 115 % ; une photo ne s'agrandit jamais, et ne prend que la moitié de la lumière et 40 % de la couleur ; l'éventail de cartes n'est pas concerné. Ces réactions s'ajoutent à ce que chaque animation fait déjà du spectre et des frappes.

## 6. Brancher une animation

```rust
// Dans une animation : `f` est l'image à dessiner, `f.sound` ce que l'on entend, `f.moment` où l'on en est.
fn shader(&mut self, f: &Frame<'_>) -> Option<gpu::Shader> {
    let s = f.sound;
    let coup = (-s.low_since * 5.0).exp() * s.low_force;       // enveloppe d'un coup de basse
    let angle = f.moment.beat_phase * std::f32::consts::TAU;   // pulsation : un tour par temps
    let sur = f.moment.trust > m36_analyse::map::SURE;         // le tempo est-il fiable ici ?
    // …
}
```

Une nouvelle réaction commune à toutes les animations : une ligne dans `LINKS`. Un nouvel événement : une valeur dans `Feel` (`events.rs`), un cas dans `Cause`, une colonne dans `share`, et `VERSION` augmentée dans `map.rs` si la carte change.
