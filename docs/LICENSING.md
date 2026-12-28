# Licence et conformité

> Mis à jour le 28/12/2026. Le texte qui fait foi est [LICENSE](../LICENSE). Ce document aide à rester en
> règle ; ce n'est pas un avis juridique.

## 1. Licence de 36MusicPC

Propriétaire, tous droits réservés, depuis le 28/12/2026.

| | Permis sans demander | Demande un accord écrit |
|---|---|---|
| Versions publiées | les télécharger, les utiliser gratuitement pour soi | les modifier, les redistribuer, les vendre |
| Code source | le lire sur GitHub | le réutiliser, l'adapter, en tirer un autre logiciel |

## 2. Historique

| Versions | Licence |
|---|---|
| jusqu'à 1.4.1 | MIT : elle reste valable pour ces versions |
| 1.7.0 et suivantes | propriétaire ([LICENSE](../LICENSE)) |

## 3. Composants tiers

Liste complète : [NOTICE.md](../NOTICE.md).

| Licence | Composants | Compatible avec une licence propriétaire ? | À respecter |
|---|---|---|---|
| MIT, Apache 2.0, BSD, ISC, Zlib, Unicode, BSL 1.0 | presque toutes les bibliothèques Rust, whisper.cpp, Opus | oui | joindre les textes : `LICENCES-TIERCES.txt` |
| MPL 2.0 | symphonia et ses modules, nucleo-matcher | oui | dire où trouver leur code ; publier leurs fichiers s'ils sont modifiés (ils ne le sont pas) |
| OFL 1.1, Ubuntu Font 1.0 | polices livrées avec egui | oui | joindre les textes ; ne pas vendre les polices seules |
| CC0, Unlicense, domaine public | SQLite et quelques bibliothèques | oui | rien d'obligatoire |
| Apache 2.0 ou GPL 2.0, au choix | une bibliothèque | oui | Apache 2.0 est retenue |

## 4. Avant chaque version

1. `cargo deny check` : refuse toute licence absente de la liste de `deny.toml`, donc GPL, AGPL et LGPL.
2. `python outils/licences.py` si les bibliothèques ont changé, puis relire `NOTICE.md`.
3. `empaqueter.ps1` joint `LICENSE`, `NOTICE.md` et `LICENCES-TIERCES.txt` à l'installateur et à l'archive.
