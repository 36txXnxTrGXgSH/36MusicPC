//! Playlists intelligentes : des critères combinables, réévalués à chaque affichage.

use super::search::fold;
use super::{Snapshot, Track, now};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Field {
    Title,
    Artist,
    Album,
    Genre,
    Codec,
    Path,
    Year,
    Minutes,
    Plays,
    Skips,
    Rating,
    /// Jours depuis l'ajout.
    AddedDays,
    /// Jours depuis la dernière écoute ; un titre jamais écouté compte comme très ancien.
    PlayedDays,
    SampleRate,
    Bpm,
    /// 0 à 100.
    Energy,
    Favorite,
    Lossless,
}

impl Field {
    pub const ALL: [(Self, &'static str); 18] = [
        (Self::Title, "Titre"),
        (Self::Artist, "Artiste"),
        (Self::Album, "Album"),
        (Self::Genre, "Genre"),
        (Self::Codec, "Format"),
        (Self::Path, "Chemin"),
        (Self::Year, "Année"),
        (Self::Minutes, "Durée (min)"),
        (Self::Plays, "Écoutes"),
        (Self::Skips, "Passages"),
        (Self::Rating, "Note"),
        (Self::AddedDays, "Ajouté il y a (jours)"),
        (Self::PlayedDays, "Écouté il y a (jours)"),
        (Self::SampleRate, "Fréquence (Hz)"),
        (Self::Bpm, "Tempo (BPM)"),
        (Self::Energy, "Énergie (0-100)"),
        (Self::Favorite, "Favori (oui/non)"),
        (Self::Lossless, "Sans perte (oui/non)"),
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    Contains,
    NotContains,
    Is,
    IsNot,
    Greater,
    Less,
}

impl Op {
    pub const ALL: [(Self, &'static str); 6] = [
        (Self::Contains, "contient"),
        (Self::NotContains, "ne contient pas"),
        (Self::Is, "est"),
        (Self::IsNot, "n'est pas"),
        (Self::Greater, "supérieur à"),
        (Self::Less, "inférieur à"),
    ];
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub field: Field,
    pub op: Op,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Order {
    #[default]
    Artist,
    RecentlyAdded,
    MostPlayed,
    LeastPlayed,
    BestRated,
    Random,
}

impl Order {
    pub const ALL: [(Self, &'static str); 6] = [
        (Self::Artist, "Artiste et album"),
        (Self::RecentlyAdded, "Ajoutés récemment"),
        (Self::MostPlayed, "Les plus écoutés"),
        (Self::LeastPlayed, "Les moins écoutés"),
        (Self::BestRated, "Les mieux notés"),
        (Self::Random, "Au hasard"),
    ];
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SmartRules {
    /// Vrai : toutes les règles ; faux : au moins une.
    pub match_all: bool,
    pub rules: Vec<Rule>,
    pub limit: Option<usize>,
    pub order: Order,
}

enum Value {
    Text(String),
    Number(f64),
    Flag(bool),
}

fn value(s: &Snapshot, t: &Track, field: Field, at: i64) -> Option<Value> {
    let text = |v: &str| Some(Value::Text(fold(v)));
    let num = |v: f64| Some(Value::Number(v));
    let days = |v: i64| (at - v).max(0) as f64 / 86_400.0;
    match field {
        Field::Title => text(&t.title),
        Field::Artist => text(&format!("{} {}", t.artist, t.album_artist)),
        Field::Album => text(&t.album),
        Field::Genre => text(&t.genre),
        Field::Codec => text(&t.codec),
        Field::Path => text(&t.path.to_string_lossy()),
        Field::Year => num(f64::from(t.year?)),
        Field::Minutes => num(t.duration / 60.0),
        Field::Plays => num(f64::from(t.plays)),
        Field::Skips => num(f64::from(t.skips)),
        Field::Rating => num(f64::from(t.rating)),
        Field::AddedDays => num(days(t.added_at)),
        Field::PlayedDays => num(t.last_played.map_or(1e6, days)),
        Field::SampleRate => num(f64::from(t.sample_rate)),
        Field::Bpm => num(f64::from(s.features.get(&t.id)?.bpm)),
        Field::Energy => num(f64::from(s.features.get(&t.id)?.energy) * 100.0),
        Field::Favorite => Some(Value::Flag(t.favorite)),
        Field::Lossless => Some(Value::Flag(t.lossless)),
    }
}

impl Rule {
    fn matches(&self, s: &Snapshot, t: &Track, at: i64) -> bool {
        let wanted = fold(&self.value);
        match value(s, t, self.field, at) {
            // Une information inconnue ne satisfait que les négations.
            None => matches!(self.op, Op::IsNot | Op::NotContains),
            Some(Value::Text(v)) => match self.op {
                Op::Contains => v.contains(&wanted),
                Op::NotContains => !v.contains(&wanted),
                Op::Is if self.field == Field::Artist => {
                    fold(&t.artist) == wanted || fold(&t.album_artist) == wanted
                }
                Op::IsNot if self.field == Field::Artist => {
                    fold(&t.artist) != wanted && fold(&t.album_artist) != wanted
                }
                Op::Is => v == wanted,
                Op::IsNot => v != wanted,
                Op::Greater => v > wanted,
                Op::Less => v < wanted,
            },
            Some(Value::Number(v)) => {
                let Ok(w) = wanted.replace(',', ".").parse::<f64>() else { return false };
                match self.op {
                    Op::Contains | Op::Is => (v - w).abs() < 0.5,
                    Op::NotContains | Op::IsNot => (v - w).abs() >= 0.5,
                    Op::Greater => v > w,
                    Op::Less => v < w,
                }
            }
            Some(Value::Flag(v)) => {
                let w = !matches!(wanted.as_str(), "non" | "faux" | "0" | "no");
                if matches!(self.op, Op::IsNot | Op::NotContains) { v != w } else { v == w }
            }
        }
    }
}

/// Ordre d'écoute naturel : artiste, année, album, disque, piste.
pub fn album_order(a: &Track, b: &Track) -> std::cmp::Ordering {
    let key = |t: &Track| {
        (
            super::search::sort_key(t.album_owner()),
            t.year.unwrap_or(9999),
            fold(&t.album),
            t.disc_no.unwrap_or(1),
            t.track_no.unwrap_or(0),
            fold(&t.title),
        )
    };
    key(a).cmp(&key(b))
}

/// Mélange de Fisher-Yates sur un générateur minimal : aucun besoin cryptographique ici.
pub fn shuffle<T>(items: &mut [T], seed: u64) {
    let mut x = seed | 1;
    for i in (1..items.len()).rev() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        items.swap(i, (x % (i as u64 + 1)) as usize);
    }
}

pub fn random_seed() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new().build_hasher().finish()
}

impl SmartRules {
    pub fn evaluate(&self, s: &Snapshot) -> Vec<Arc<Track>> {
        let at = now();
        let mut out: Vec<Arc<Track>> = s
            .tracks
            .iter()
            .filter(|t| {
                let mut hits = self.rules.iter().map(|r| r.matches(s, t, at));
                self.rules.is_empty() || if self.match_all { hits.all(|h| h) } else { hits.any(|h| h) }
            })
            .cloned()
            .collect();
        match self.order {
            Order::Artist => out.sort_by_cached_key(|t| {
                (super::search::sort_key(t.album_owner()), t.year, fold(&t.album), t.disc_no, t.track_no)
            }),
            Order::RecentlyAdded => out.sort_by_key(|t| std::cmp::Reverse((t.added_at, t.id))),
            Order::MostPlayed => out.sort_by_key(|t| std::cmp::Reverse(t.plays)),
            Order::LeastPlayed => out.sort_by_key(|t| (t.plays, t.last_played)),
            Order::BestRated => out.sort_by_key(|t| std::cmp::Reverse((t.rating, t.plays))),
            Order::Random => shuffle(&mut out, random_seed()),
        }
        if let Some(n) = self.limit {
            out.truncate(n);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{id_of, sample};
    use super::*;

    fn rule(field: Field, op: Op, value: &str) -> Rule {
        Rule { field, op, value: value.into() }
    }

    #[test]
    fn rules_combine() {
        let (_d, lib, _) = sample();
        lib.set_favorite(id_of(&lib, "Déluge"), true).unwrap();
        let s = lib.snapshot();
        let run = |match_all, rules| {
            let r = SmartRules { match_all, rules, ..Default::default() };
            r.evaluate(&s).iter().map(|t| t.title.clone()).collect::<Vec<_>>()
        };
        assert_eq!(
            run(true, vec![rule(Field::Genre, Op::Is, "rock"), rule(Field::Favorite, Op::Is, "oui")]),
            ["Déluge"]
        );
        assert_eq!(
            run(false, vec![rule(Field::Year, Op::Greater, "2010"), rule(Field::Favorite, Op::Is, "oui")])
                .len(),
            3
        );
        assert_eq!(run(true, vec![rule(Field::Artist, Op::Is, "les eclairs")]).len(), 2);
        // Tempo inconnu tant que l'analyse n'a pas eu lieu.
        assert!(run(true, vec![rule(Field::Bpm, Op::Greater, "1")]).is_empty());
        let r = SmartRules { limit: Some(2), order: Order::Random, ..Default::default() };
        assert_eq!(r.evaluate(&s).len(), 2);
    }

    #[test]
    fn rules_survive_storage() {
        let r = SmartRules {
            match_all: true,
            rules: vec![rule(Field::PlayedDays, Op::Greater, "30")],
            limit: Some(50),
            order: Order::Random,
        };
        let text = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<SmartRules>(&text).unwrap(), r);
    }
}
