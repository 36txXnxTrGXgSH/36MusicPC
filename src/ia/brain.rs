//! Exécute une intention et rédige la réponse. Fonctionne sans modèle de langage.

use crate::rules::Intent;
use m36_core::audio::analysis::Features;
use m36_core::library::search::{self, fold};
use m36_core::library::smart::{random_seed, shuffle};
use m36_core::library::{Snapshot, Track};
use m36_core::playback::player::Player;
use m36_core::playback::{Command, PlaybackController};
use std::sync::Arc;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reply {
    pub text: String,
    /// De −1 à 1, pour le visage.
    pub mood: Option<f32>,
}

fn say(text: impl Into<String>) -> Reply {
    Reply { text: text.into(), mood: None }
}

const NOTHING: &str = "Aucun titre n'est en cours.";

/// Meilleurs titres pour une demande : l'artiste entier, l'album entier, sinon les titres trouvés.
pub fn resolve(s: &Snapshot, query: &str) -> Vec<Arc<Track>> {
    let q = fold(query);
    let same = |v: &str| {
        fold(v)
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { ' ' })
            .collect::<String>()
            .split_whitespace()
            .eq(q.split_whitespace())
    };
    for pick in [
        (|t: &Track| t.album_owner().to_string()) as fn(&Track) -> String,
        |t| t.artist.clone(),
        |t| t.album.clone(),
    ] {
        let mut found: Vec<_> = s.tracks.iter().filter(|t| same(&pick(t))).cloned().collect();
        if !found.is_empty() {
            found.sort_by(|a, b| m36_core::library::smart::album_order(a, b));
            return found;
        }
    }
    let mut found = search::search(&s.tracks, query);
    found.truncate(100);
    found
}

fn tempo_word(bpm: f32) -> &'static str {
    match bpm {
        b if b < 80.0 => "lent",
        b if b < 110.0 => "posé",
        b if b < 135.0 => "entraînant",
        _ => "rapide",
    }
}

/// Faits mesurés sur un titre, en français. Sert de réponse et de matière au modèle.
pub fn facts(t: &Track, f: Option<&Features>) -> String {
    let mut out = Vec::new();
    if !t.genre.is_empty() {
        out.push(format!("genre {}", t.genre));
    }
    if let Some(y) = t.year {
        out.push(format!("sorti en {y}"));
    }
    if let Some(f) = f {
        if f.bpm > 0.0 {
            out.push(format!("tempo {} ({:.0} battements par minute)", tempo_word(f.bpm), f.bpm));
        }
        out.push(match f.energy {
            e if e < 0.33 => "peu d'énergie".into(),
            e if e < 0.66 => "énergie moyenne".into(),
            _ => "beaucoup d'énergie".to_string(),
        });
        out.push(if f.brightness > 0.5 { "timbre brillant".into() } else { "timbre chaud".to_string() });
        if f.dynamics > 12.0 {
            out.push("belle dynamique".into());
        }
    }
    out.push(match t.plays {
        0 => "jamais écouté jusqu'au bout".into(),
        1 => "écouté une fois".into(),
        n => format!("écouté {n} fois"),
    });
    if t.skips > t.plays && t.skips > 2 {
        out.push(format!("passé {} fois", t.skips));
    }
    out.join(", ")
}

/// Humeur estimée : tempo et énergie tirent vers le joyeux, un son sombre et lent vers le mélancolique.
pub fn mood(f: Option<&Features>) -> f32 {
    f.map_or(0.0, |f| {
        ((f.energy - 0.5) * 1.2 + (f.bpm - 105.0) / 120.0 + (f.brightness - 0.5) * 0.4).clamp(-1.0, 1.0)
    })
}

fn opinion(t: &Track, f: Option<&Features>) -> Reply {
    let m = mood(f);
    let feeling = match m {
        m if f.is_none() => {
            let _ = m;
            "Je ne l'ai pas encore analysé, je parle donc surtout de vos habitudes"
        }
        m if m > 0.35 => "Ça donne envie de bouger",
        m if m < -0.35 => "C'est un titre calme, à écouter au casque",
        _ => "Un bon équilibre, ni trop vif ni trop calme",
    };
    let habit = if t.favorite {
        " Il est déjà dans vos favoris."
    } else if t.plays >= 5 {
        " Vu vos écoutes, il mérite une place dans vos favoris."
    } else {
        ""
    };
    Reply { text: format!("« {} » : {}. {feeling}.{habit}", t.title, facts(t, f)), mood: Some(m) }
}

fn ids(t: &[Arc<Track>]) -> Vec<i64> {
    t.iter().map(|t| t.id).collect()
}

/// Titre en cours et ses mesures.
pub fn current(player: &Player) -> Option<(Arc<Track>, Option<Arc<Features>>)> {
    let t = player.state().track?;
    let f = player.library().snapshot().features.get(&t.id).cloned();
    Some((t, f))
}

pub fn run(intent: &Intent, player: &Player) -> Reply {
    let lib = player.library();
    let s = lib.snapshot();
    match intent {
        Intent::Player(c) => {
            player.execute(c.clone());
            let percent = |v: f32| format!("Volume à {:.0} %.", v.clamp(0.0, 1.0) * 100.0);
            say(match c {
                Command::Pause => "Pause.".into(),
                Command::Play => "C'est reparti.".into(),
                Command::Next => "Titre suivant.".into(),
                Command::Previous => "Titre précédent.".into(),
                Command::SetMute(true) => "Son coupé.".into(),
                Command::SetMute(false) => "Son rétabli.".into(),
                Command::SetVolume(v) => percent(*v),
                Command::ChangeVolume(d) if *d < 0.0 => "Je baisse le son.".into(),
                Command::ChangeVolume(_) => "Je monte le son.".into(),
                _ => "C'est fait.".to_string(),
            })
        }
        Intent::PlayPlaylist(name) => {
            let lists = lib.playlists().unwrap_or_default();
            let wanted = crate::rules::normalize(name);
            let found = lists
                .iter()
                .find(|p| crate::rules::normalize(&p.name) == wanted)
                .or_else(|| lists.iter().find(|p| crate::rules::normalize(&p.name).contains(&wanted)));
            let Some(p) = found else {
                return say(format!("Je ne trouve pas de playlist « {name} »."));
            };
            let tracks = match &p.rules {
                Some(r) => ids(&r.evaluate(&s)),
                None => lib.playlist_tracks(p.id).unwrap_or_default(),
            };
            if tracks.is_empty() {
                return say(format!("La playlist « {} » est vide.", p.name));
            }
            player.execute(Command::PlayTracks { ids: tracks, start: 0 });
            say(format!("Playlist « {} ».", p.name))
        }
        Intent::PlaySearch(q) | Intent::EnqueueSearch(q) => {
            let found = resolve(&s, q);
            let Some(first) = found.first() else {
                return say(format!("Je ne trouve rien pour « {q} »."));
            };
            let label = if found.len() == 1 || found.iter().any(|t| t.artist != first.artist) {
                format!("{} — {}", first.title, first.artist)
            } else {
                format!("{}, {} titres", first.artist, found.len())
            };
            if matches!(intent, Intent::EnqueueSearch(_)) {
                player.execute(Command::Enqueue(ids(&found)));
                return say(format!("Ajouté à la file : {label}."));
            }
            player.execute(Command::PlayTracks { ids: ids(&found), start: 0 });
            say(format!("{label}."))
        }
        Intent::ShuffleAll => {
            if s.tracks.is_empty() {
                return say("La bibliothèque est vide.");
            }
            player.execute(Command::ShuffleTracks(ids(&s.tracks)));
            say("Lecture aléatoire de toute la bibliothèque.")
        }
        Intent::DiscoverRare => {
            let mut rare = lib.rarely_played(200).unwrap_or_default();
            if rare.is_empty() {
                return say("Rien à redécouvrir pour l'instant.");
            }
            shuffle(&mut rare, random_seed());
            rare.truncate(50);
            player.execute(Command::PlayTracks { ids: rare, start: 0 });
            say("Voici des titres que vous écoutez rarement.")
        }
        Intent::Opinion => match current(player) {
            Some((t, f)) => opinion(&t, f.as_deref()),
            None => say(NOTHING),
        },
        Intent::Similar => {
            let Some((t, _)) = current(player) else { return say(NOTHING) };
            let near = lib.similar(t.id, 20);
            let names: Vec<_> = near
                .iter()
                .filter_map(|(i, _)| s.get(*i))
                .take(3)
                .map(|t| format!("{} — {}", t.title, t.artist))
                .collect();
            if names.is_empty() {
                return say("Ce titre n'est pas encore analysé, réessayez un peu plus tard.");
            }
            player.execute(Command::PlayNext(near.iter().map(|(i, _)| *i).collect()));
            say(format!("Dans le même esprit : {}. Je les ajoute à la suite.", names.join(" ; ")))
        }
        Intent::WhatIsPlaying => match current(player) {
            Some((t, _)) => say(format!("{} — {}, album {}.", t.title, t.artist, t.album)),
            None => say(NOTHING),
        },
        Intent::Favorite(on) => match current(player) {
            Some((t, _)) => match lib.set_favorite(t.id, *on) {
                Ok(()) if *on => Reply { text: "Ajouté aux favoris.".into(), mood: Some(0.8) },
                Ok(()) => say("Retiré des favoris."),
                Err(e) => say(e.to_string()),
            },
            None => say(NOTHING),
        },
        Intent::Help => {
            say("Essayez : pause, titre suivant, baisse le volume, joue suivi d'un artiste, lance la \
             playlist suivie de son nom, fais-moi découvrir des titres peu écoutés, ton avis sur \
             cette musique, qu'est-ce qui ressemble à ça.")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: i64, title: &str, artist: &str, album: &str) -> Arc<Track> {
        Arc::new(Track {
            id,
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            ..Default::default()
        })
    }

    #[test]
    fn a_name_plays_the_whole_artist_or_album() {
        let s = Snapshot {
            tracks: vec![
                track(1, "Un", "Les Exemples", "Bleu"),
                track(2, "Deux", "Les Exemples", "Vert"),
                track(3, "Bleu", "Autre", "Rouge"),
            ],
            ..Default::default()
        };
        assert_eq!(resolve(&s, "les exemples").len(), 2);
        assert_eq!(resolve(&s, "vert")[0].id, 2);
        assert_eq!(resolve(&s, "deux")[0].id, 2);
        assert!(resolve(&s, "zzzz").is_empty());
    }

    #[test]
    fn opinion_only_uses_known_facts() {
        let t = Track { title: "Essai".into(), plays: 7, ..Default::default() };
        let r = opinion(&t, None);
        assert!(r.text.contains("écouté 7 fois") && !r.text.contains("tempo"), "{}", r.text);
        let f = Features { bpm: 170.0, energy: 0.9, brightness: 0.8, ..Default::default() };
        assert!(mood(Some(&f)) > 0.5);
        assert!(opinion(&t, Some(&f)).text.contains("rapide"));
    }
}
