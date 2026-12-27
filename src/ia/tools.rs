//! Outils offerts à une IA locale. Elle ne peut rien faire d'autre : aucun outil ne supprime,
//! ne renomme ni ne modifie un fichier, et aucun ne sort de l'application.

use crate::brain;
use m36_core::audio::dsp::EQ_PRESETS;
use m36_core::library::search::{self, fold};
use m36_core::library::smart::{random_seed, shuffle};
use m36_core::library::{Snapshot, Track};
use m36_core::playback::player::Player;
use m36_core::playback::queue::Repeat;
use m36_core::playback::{Command, PlaybackController};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

/// Ce que l'interface sait montrer ; fourni au démarrage.
#[derive(Debug, Clone, Default)]
pub struct Screen {
    /// Identifiant et nom affiché.
    pub visuals: Vec<(String, String)>,
    pub themes: Vec<String>,
}

/// Demande que seule l'interface peut appliquer.
#[derive(Debug, Clone, PartialEq)]
pub enum ScreenRequest {
    Theme(String),
    Visual(String),
    Touch(bool),
    Equalizer([f32; 10]),
}

pub struct Tools<'a> {
    pub player: &'a Player,
    pub screen: &'a Screen,
    pub send: &'a dyn Fn(ScreenRequest),
}

/// Titres décrits au modèle en une fois : au-delà, il se perd et répond lentement.
const SHOWN: usize = 15;

/// Réponse sans action. Un premier appel étant obligatoire, l'IA ne peut pas prétendre avoir agi.
pub const ANSWER: &str = "repondre";

fn tool(name: &str, description: &str, properties: Value, required: &[&str]) -> Value {
    json!({ "type": "function", "function": {
        "name": name,
        "description": description,
        "parameters": { "type": "object", "properties": properties, "required": required },
    }})
}

/// Critères communs à la recherche, à la lecture et aux playlists.
fn selection(extra: Value) -> Value {
    let mut p = json!({
        "ids": { "type": "array", "items": { "type": "integer" }, "description": "Identifiants rendus par un autre outil. Inutile si des critères suffisent." },
        "texte": { "type": "string", "description": "Mots d'un titre, d'un artiste ou d'un album" },
        "artiste": { "type": "string" },
        "album": { "type": "string" },
        "genre": { "type": "string", "description": "Genre présent dans la bibliothèque" },
        "annee_min": { "type": "integer" },
        "annee_max": { "type": "integer" },
        "energie": { "type": "string", "enum": ["calme", "moyenne", "forte"] },
        "favoris": { "type": "boolean", "description": "Seulement les favoris" },
        "peu_ecoutes": { "type": "boolean", "description": "Seulement les titres rarement écoutés" },
        "limite": { "type": "integer", "description": "Nombre de titres au plus" },
    });
    if let (Value::Object(p), Value::Object(e)) = (&mut p, extra) {
        p.extend(e);
    }
    p
}

/// Description des outils, au format « function calling » compris par les serveurs locaux.
pub fn specs(screen: &Screen) -> Value {
    let visuals: Vec<&str> = screen.visuals.iter().map(|v| v.1.as_str()).collect();
    let presets: Vec<&str> = EQ_PRESETS.iter().map(|p| p.0).collect();
    json!([
        tool(
            ANSWER,
            "Répond sans rien faire. À choisir pour un remerciement, une politesse, une question générale, ou une demande qu'aucun outil ne permet : supprimer, modifier ou renommer des fichiers, agir plus tard ou à une heure donnée, régler Windows, aller sur Internet. Ne jamais y annoncer une action.",
            json!({ "texte": { "type": "string" } }),
            &["texte"]
        ),
        tool(
            "etat_lecture",
            "Titre en cours, ses mesures (tempo, énergie, écoutes), volume et titres suivants.",
            json!({}),
            &[]
        ),
        tool(
            "commande_lecture",
            "Commande simple du lecteur.",
            json!({
                "action": { "type": "string", "enum": ["lecture", "pause", "suivant", "precedent", "couper_son", "retablir_son",
                    "aleatoire_oui", "aleatoire_non", "repeter_titre", "repeter_tout", "repeter_non"] }
            }),
            &["action"]
        ),
        tool(
            "regler_volume",
            "Fixe le volume.",
            json!({ "pourcent": { "type": "integer", "minimum": 0, "maximum": 100 } }),
            &["pourcent"]
        ),
        tool(
            "lister_bibliotheque",
            "Noms présents dans la bibliothèque, avec le nombre de titres. À utiliser avant de choisir un genre.",
            json!({
                "quoi": { "type": "string", "enum": ["genres", "artistes", "albums", "playlists"] }
            }),
            &["quoi"]
        ),
        tool("chercher_titres", "Cherche des titres sans les lire.", selection(json!({})), &[]),
        tool(
            "jouer",
            "Remplace la lecture par les titres choisis et démarre. Donner des critères ou des ids.",
            selection(json!({ "melanger": { "type": "boolean" } })),
            &[]
        ),
        tool(
            "ajouter_file",
            "Ajoute des titres à la file sans arrêter la lecture.",
            selection(
                json!({ "juste_apres": { "type": "boolean", "description": "Juste après le titre en cours, sinon à la fin" } })
            ),
            &[]
        ),
        tool("titres_proches", "Titres qui ressemblent au titre en cours. Ne les lit pas.", json!({}), &[]),
        tool(
            "jouer_playlist",
            "Lit une playlist existante.",
            json!({ "nom": { "type": "string" } }),
            &["nom"]
        ),
        tool(
            "creer_playlist",
            "Crée une playlist avec les titres choisis.",
            selection(json!({ "nom": { "type": "string" } })),
            &["nom"]
        ),
        tool(
            "ajouter_a_playlist",
            "Ajoute des titres à une playlist existante. Sans critère : le titre en cours.",
            selection(json!({ "nom": { "type": "string" } })),
            &["nom"]
        ),
        tool(
            "favori",
            "Ajoute le titre en cours aux favoris, ou l'en retire.",
            json!({ "actif": { "type": "boolean" } }),
            &["actif"]
        ),
        tool(
            "egaliseur",
            "Choisit un préréglage de l'égaliseur.",
            json!({ "prereglage": { "type": "string", "enum": presets } }),
            &["prereglage"]
        ),
        tool(
            "affichage",
            "Change ce que montre l'application.",
            json!({
                "visualiseur": { "type": "string", "enum": visuals },
                "theme": { "type": "string", "enum": screen.themes },
                "mode": { "type": "string", "enum": ["classique", "tactile"] },
            }),
            &[]
        ),
    ])
}

type Outcome = Result<Value, String>;

fn text<'v>(a: &'v Value, k: &str) -> Option<&'v str> {
    a[k].as_str().map(str::trim).filter(|s| !s.is_empty())
}

/// Les petits modèles écrivent parfois un nombre entre guillemets.
fn number(a: &Value, k: &str) -> Option<i64> {
    let v = &a[k];
    v.as_i64()
        .or_else(|| v.as_f64().map(|f| f.round() as i64))
        .or_else(|| v.as_str()?.trim().trim_end_matches('%').trim().parse().ok())
}

fn flag(a: &Value, k: &str) -> bool {
    a[k].as_bool().unwrap_or_else(|| a[k].as_str() == Some("true"))
}

fn has_criteria(a: &Value) -> bool {
    ["texte", "artiste", "album", "genre", "energie"].iter().any(|k| text(a, k).is_some())
        || ["annee_min", "annee_max"].iter().any(|k| number(a, k).is_some())
        || flag(a, "favoris")
        || flag(a, "peu_ecoutes")
}

fn ids(t: &[Arc<Track>]) -> Vec<i64> {
    t.iter().map(|t| t.id).collect()
}

fn describe(t: &Track) -> Value {
    json!({ "id": t.id, "titre": t.title, "artiste": t.artist, "album": t.album, "genre": t.genre, "annee": t.year })
}

fn summary(found: &[Arc<Track>]) -> Value {
    listing(found, 3)
}

fn listing(found: &[Arc<Track>], shown: usize) -> Value {
    json!({ "nombre": found.len(), "premiers_titres": found.iter().take(shown).map(|t| describe(t)).collect::<Vec<_>>() })
}

/// Titres répondant aux critères. `rare` : identifiants des titres peu écoutés, si demandés.
pub fn select(s: &Snapshot, a: &Value, rare: &HashSet<i64>) -> Outcome2 {
    if let Some(list) = a["ids"].as_array().filter(|l| !l.is_empty()) {
        let found: Vec<_> = list
            .iter()
            .filter_map(|v| v.as_i64().or_else(|| v.as_str()?.parse().ok()))
            .filter_map(|i| s.get(i).cloned())
            .collect();
        return if found.is_empty() {
            Err("ces identifiants n'existent pas ; utiliser chercher_titres".into())
        } else {
            Ok(found)
        };
    }
    let mut found = match text(a, "texte") {
        Some(q) => brain::resolve(s, q),
        None => s.tracks.clone(),
    };
    let within = |value: &str, wanted: &str| fold(value).contains(&fold(wanted));
    if let Some(x) = text(a, "artiste") {
        found.retain(|t| within(&t.artist, x) || within(&t.album_artist, x));
        if found.is_empty() && text(a, "texte").is_none() {
            // Nom mal orthographié ou mal transcrit : la recherche tolère une erreur.
            found = search::search(&s.tracks, x);
        }
    }
    if let Some(x) = text(a, "album") {
        found.retain(|t| within(&t.album, x));
    }
    if let Some(x) = text(a, "genre") {
        found.retain(|t| within(&t.genre, x));
    }
    if let Some(y) = number(a, "annee_min") {
        found.retain(|t| t.year.is_some_and(|v| i64::from(v) >= y));
    }
    if let Some(y) = number(a, "annee_max") {
        found.retain(|t| t.year.is_some_and(|v| i64::from(v) <= y));
    }
    if flag(a, "favoris") {
        found.retain(|t| t.favorite);
    }
    if flag(a, "peu_ecoutes") {
        found.retain(|t| rare.contains(&t.id));
    }
    if let Some(level) = text(a, "energie") {
        let range = match level {
            "calme" => 0.0..0.4,
            "moyenne" => 0.4..0.66,
            "forte" => 0.66..1.01,
            _ => return Err("energie : calme, moyenne ou forte".into()),
        };
        if !found.iter().any(|t| s.features.contains_key(&t.id)) && !found.is_empty() {
            return Err(format!(
                "énergie pas encore mesurée : recommencer avec un de ces genres : {}",
                genres(s)
            ));
        }
        found.retain(|t| s.features.get(&t.id).is_some_and(|f| range.contains(&f.energy)));
    }
    if let Some(n) = number(a, "limite").filter(|n| *n > 0) {
        found.truncate(n as usize);
    }
    if found.is_empty() {
        // Un nom introuvable ne se remplace pas ; un critère trop étroit se corrige.
        return Err(if ["texte", "artiste", "album"].iter().any(|k| text(a, k).is_some()) {
            "introuvable dans la bibliothèque : le dire à l'utilisateur et ne rien lancer à la place".into()
        } else {
            format!("aucun titre ne correspond ; genres présents : {}", genres(s))
        });
    }
    Ok(found)
}

/// Genres présents, pour qu'un modèle qui se trompe puisse choisir aussitôt.
fn genres(s: &Snapshot) -> String {
    let all: std::collections::BTreeSet<&str> =
        s.tracks.iter().map(|t| t.genre.as_str()).filter(|g| !g.is_empty()).collect();
    all.into_iter().take(40).collect::<Vec<_>>().join(", ")
}

/// Outils qui renseignent sans rien changer.
pub const READING: [&str; 4] = ["etat_lecture", "lister_bibliotheque", "chercher_titres", "titres_proches"];

type Outcome2 = Result<Vec<Arc<Track>>, String>;

impl Tools<'_> {
    /// Exécute un outil. L'erreur est un texte destiné au modèle, qui peut alors se corriger.
    pub fn call(&self, name: &str, a: &Value) -> Value {
        match self.run(name, a) {
            Ok(v) => v,
            Err(e) => json!({ "erreur": e }),
        }
    }

    fn select(&self, a: &Value) -> Outcome2 {
        let lib = self.player.library();
        let rare = if flag(a, "peu_ecoutes") {
            lib.rarely_played(100_000).map_err(|e| e.to_string())?.into_iter().collect()
        } else {
            HashSet::new()
        };
        select(&lib.snapshot(), a, &rare)
    }

    fn playlist(&self, a: &Value) -> Result<m36_core::library::playlists::Playlist, String> {
        let name = text(a, "nom").ok_or("il manque le nom")?;
        let all = self.player.library().playlists().map_err(|e| e.to_string())?;
        let wanted = fold(name);
        all.iter()
            .find(|p| fold(&p.name) == wanted)
            .or_else(|| all.iter().find(|p| fold(&p.name).contains(&wanted)))
            .cloned()
            .ok_or_else(|| {
                let names: Vec<_> = all.iter().map(|p| p.name.as_str()).collect();
                format!("playlist inconnue ; existantes : {}", names.join(", "))
            })
    }

    fn run(&self, name: &str, a: &Value) -> Outcome {
        let player = self.player;
        let lib = player.library();
        let s = lib.snapshot();
        let ok = || Ok(json!({ "ok": true }));
        match name {
            "etat_lecture" => {
                let st = player.state();
                let (queue, at) = player.queue();
                let next: Vec<_> = queue
                    .iter()
                    .skip(at.map_or(0, |i| i + 1))
                    .take(5)
                    .filter_map(|q| s.get(q.track))
                    .map(|t| describe(t))
                    .collect();
                let current = st.track.as_ref().map(|t| {
                    let mut v = describe(t);
                    v["mesures"] = json!(brain::facts(t, s.features.get(&t.id).map(|f| &**f)));
                    v["favori"] = json!(t.favorite);
                    v
                });
                Ok(json!({
                    "en_lecture": st.playing, "titre_en_cours": current,
                    "position_s": st.position.round(), "duree_s": st.duration.round(),
                    "volume_pourcent": (st.volume * 100.0).round(), "son_coupe": st.mute,
                    "aleatoire": st.shuffle, "titres_suivants": next,
                }))
            }
            "commande_lecture" => {
                player.execute(match text(a, "action").unwrap_or_default() {
                    "lecture" => Command::Play,
                    "pause" => Command::Pause,
                    "suivant" => Command::Next,
                    "precedent" => Command::Previous,
                    "couper_son" => Command::SetMute(true),
                    "retablir_son" => Command::SetMute(false),
                    "aleatoire_oui" => Command::SetShuffle(true),
                    "aleatoire_non" => Command::SetShuffle(false),
                    "repeter_titre" => Command::SetRepeat(Repeat::One),
                    "repeter_tout" => Command::SetRepeat(Repeat::All),
                    "repeter_non" => Command::SetRepeat(Repeat::Off),
                    other => return Err(format!("action inconnue : {other}")),
                });
                ok()
            }
            "regler_volume" => {
                let v = number(a, "pourcent").ok_or("il manque pourcent")?.clamp(0, 100);
                player.execute(Command::SetVolume(v as f32 / 100.0));
                Ok(json!({ "volume_pourcent": v }))
            }
            "lister_bibliotheque" => {
                let mut count: BTreeMap<String, usize> = BTreeMap::new();
                let what = text(a, "quoi").unwrap_or_default();
                if what == "playlists" {
                    let all = lib.playlists().map_err(|e| e.to_string())?;
                    return Ok(json!(all.iter().map(|p| p.name.as_str()).collect::<Vec<_>>()));
                }
                for t in &s.tracks {
                    let key = match what {
                        "genres" => t.genre.clone(),
                        "artistes" => t.album_owner().to_string(),
                        "albums" => format!("{} — {}", t.album, t.album_owner()),
                        _ => return Err("quoi : genres, artistes, albums ou playlists".into()),
                    };
                    if !key.is_empty() {
                        *count.entry(key).or_default() += 1;
                    }
                }
                let total = count.len();
                let mut all: Vec<_> = count.into_iter().collect();
                all.sort_by_key(|x| std::cmp::Reverse(x.1));
                all.truncate(80);
                let names: Vec<_> = all.iter().map(|(k, n)| format!("{k} ({n})")).collect();
                Ok(json!({ "total": total, "noms": names }))
            }
            "chercher_titres" => Ok(listing(&self.select(a)?, SHOWN)),
            "jouer" => {
                let mut found = self.select(a)?;
                if flag(a, "melanger") {
                    shuffle(&mut found, random_seed());
                }
                player.execute(Command::PlayTracks { ids: ids(&found), start: 0 });
                Ok(json!({ "lecture": summary(&found) }))
            }
            "ajouter_file" => {
                if !has_criteria(a) && a["ids"].is_null() {
                    return Err("préciser des critères ou des ids".into());
                }
                let found = self.select(a)?;
                let list = ids(&found);
                player.execute(if flag(a, "juste_apres") {
                    Command::PlayNext(list)
                } else {
                    Command::Enqueue(list)
                });
                Ok(json!({ "ajoutes": summary(&found) }))
            }
            "titres_proches" => {
                let (t, _) = brain::current(player).ok_or("aucun titre en cours")?;
                let near: Vec<_> =
                    lib.similar(t.id, SHOWN).iter().filter_map(|x| s.get(x.0).cloned()).collect();
                if near.is_empty() {
                    return Err("titre pas encore étudié ; chercher par genre".into());
                }
                Ok(listing(&near, SHOWN))
            }
            "jouer_playlist" => {
                let p = self.playlist(a)?;
                let list = match &p.rules {
                    Some(r) => ids(&r.evaluate(&s)),
                    None => lib.playlist_tracks(p.id).map_err(|e| e.to_string())?,
                };
                if list.is_empty() {
                    return Err(format!("la playlist {} est vide", p.name));
                }
                let n = list.len();
                player.execute(Command::PlayTracks { ids: list, start: 0 });
                Ok(json!({ "playlist": p.name, "nombre": n }))
            }
            "creer_playlist" => {
                let name = text(a, "nom").ok_or("il manque le nom")?;
                if !has_criteria(a) && a["ids"].is_null() {
                    return Err("préciser des critères ou des ids".into());
                }
                let all = lib.playlists().map_err(|e| e.to_string())?;
                if all.iter().any(|p| fold(&p.name) == fold(name)) {
                    return Err("ce nom existe déjà ; utiliser ajouter_a_playlist ou un autre nom".into());
                }
                let found = self.select(a)?;
                let id = lib.create_playlist(name, None).map_err(|e| e.to_string())?;
                lib.set_playlist_tracks(id, &ids(&found)).map_err(|e| e.to_string())?;
                Ok(json!({ "playlist": name, "contenu": summary(&found) }))
            }
            "ajouter_a_playlist" => {
                let p = self.playlist(a)?;
                if p.rules.is_some() {
                    return Err("playlist intelligente : son contenu suit ses règles".into());
                }
                let found = if has_criteria(a) || !a["ids"].is_null() {
                    self.select(a)?
                } else {
                    vec![brain::current(player).ok_or("aucun titre en cours")?.0]
                };
                lib.add_to_playlist(p.id, &ids(&found)).map_err(|e| e.to_string())?;
                Ok(json!({ "playlist": p.name, "ajoutes": summary(&found) }))
            }
            "favori" => {
                let (t, _) = brain::current(player).ok_or("aucun titre en cours")?;
                let on = a["actif"].is_null() || flag(a, "actif");
                lib.set_favorite(t.id, on).map_err(|e| e.to_string())?;
                Ok(json!({ "titre": t.title, "favori": on }))
            }
            "egaliseur" => {
                let wanted = fold(text(a, "prereglage").unwrap_or_default());
                let p = EQ_PRESETS.iter().find(|p| fold(p.0) == wanted).ok_or("préréglage inconnu")?;
                (self.send)(ScreenRequest::Equalizer(p.1));
                Ok(json!({ "prereglage": p.0 }))
            }
            "affichage" => {
                let mut requests = Vec::new();
                if let Some(x) = text(a, "visualiseur") {
                    let v =
                        self.screen.visuals.iter().find(|v| fold(&v.0) == fold(x) || fold(&v.1) == fold(x));
                    requests.push(ScreenRequest::Visual(v.ok_or("visualiseur inconnu")?.0.clone()));
                }
                if let Some(x) = text(a, "theme") {
                    let t = self.screen.themes.iter().find(|t| fold(t) == fold(x));
                    requests.push(ScreenRequest::Theme(t.ok_or("thème inconnu")?.clone()));
                }
                match text(a, "mode") {
                    Some("tactile") => requests.push(ScreenRequest::Touch(true)),
                    Some("classique") => requests.push(ScreenRequest::Touch(false)),
                    Some(_) => return Err("mode : classique ou tactile".into()),
                    None => {}
                }
                if requests.is_empty() {
                    return Err("rien à changer".into());
                }
                requests.into_iter().for_each(|r| (self.send)(r));
                ok()
            }
            other => Err(format!("outil inconnu : {other}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn library() -> Snapshot {
        let t = |id, title: &str, artist: &str, genre: &str, year| {
            Arc::new(Track {
                id,
                title: title.into(),
                artist: artist.into(),
                genre: genre.into(),
                year: Some(year),
                favorite: id == 2,
                ..Default::default()
            })
        };
        Snapshot {
            tracks: vec![
                t(1, "Un", "Trio", "Jazz", 1990),
                t(2, "Deux", "Trio", "Jazz", 2020),
                t(3, "Trois", "Métro", "Rock", 2021),
            ],
            by_id: HashMap::from([(1, 0), (2, 1), (3, 2)]),
            ..Default::default()
        }
    }

    #[test]
    fn criteria_combine_and_accept_loose_numbers() {
        let s = library();
        let pick = |a: Value| select(&s, &a, &HashSet::from([1])).map(|t| ids(&t));
        assert_eq!(pick(json!({ "genre": "jazz", "annee_min": "2000" })), Ok(vec![2]));
        assert_eq!(pick(json!({ "artiste": "metro" })), Ok(vec![3]));
        assert_eq!(pick(json!({ "favoris": true })), Ok(vec![2]));
        assert_eq!(pick(json!({ "peu_ecoutes": true })), Ok(vec![1]));
        assert_eq!(pick(json!({ "ids": [3, 99] })), Ok(vec![3]));
        assert!(pick(json!({ "ids": [99] })).is_err(), "identifiant inventé");
        assert!(pick(json!({ "genre": "polka" })).is_err());
        assert!(pick(json!({ "genre": "jazz", "energie": "calme" })).is_err(), "titres non étudiés");
    }

    #[test]
    fn no_tool_touches_files() {
        let v = specs(&Screen::default());
        let names: Vec<_> =
            v.as_array().unwrap().iter().map(|t| t["function"]["name"].as_str().unwrap()).collect();
        assert_eq!(names.len(), 15);
        for bad in ["supprimer", "renommer", "ranger", "fichier", "etiquette", "commande_systeme"] {
            assert!(!names.iter().any(|n| n.contains(bad)), "{bad}");
        }
    }
}
