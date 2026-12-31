//! Vues de la bibliothèque : regroupements, colonnes, tris et sélection. Aucun dessin ici.

use crate::rank::Rank;
use m36_core::library::search::{fold, sort_key};
use m36_core::library::smart::album_order;
use m36_core::library::{Snapshot, Track};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GroupKind {
    Album,
    Artist,
    Genre,
    Year,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum View {
    Tracks,
    Groups(GroupKind),
    Group(GroupKind, String),
    Favorites,
    Played,
    Added,
    Rare,
    Playlist(i64),
    Similar(i64),
    Duplicates,
    Mixer,
    Visual,
    Game,
    Settings,
}

impl View {
    /// Vrai pour les vues qui montrent une liste de titres.
    pub fn is_list(&self) -> bool {
        !matches!(self, Self::Groups(_) | Self::Mixer | Self::Visual | Self::Game | Self::Settings)
    }
}

#[derive(Debug, Clone)]
pub struct Group {
    pub key: String,
    pub title: String,
    pub subtitle: String,
    pub cover: Option<String>,
    pub tracks: Vec<i64>,
    /// Qualité commune à tous ses titres.
    pub rank: Option<Rank>,
}

fn key_of(kind: GroupKind, t: &Track) -> String {
    match kind {
        GroupKind::Album => format!("{}\u{1}{}", fold(t.album_owner()), fold(&t.album)),
        GroupKind::Artist => fold(t.album_owner()),
        GroupKind::Genre => fold(&t.genre),
        GroupKind::Year => t.year.map(|y| y.to_string()).unwrap_or_default(),
    }
}

fn plural(n: usize, one: &str) -> String {
    if n > 1 { format!("{n} {one}s") } else { format!("{n} {one}") }
}

pub fn count_tracks(n: usize) -> String {
    plural(n, "titre")
}

pub fn groups(tracks: &[Arc<Track>], kind: GroupKind) -> Vec<Group> {
    let mut map: HashMap<String, Vec<&Arc<Track>>> = HashMap::new();
    for t in tracks {
        map.entry(key_of(kind, t)).or_default().push(t);
    }
    let mut out: Vec<(String, Group)> = map
        .into_iter()
        .filter_map(|(key, mut list)| {
            list.sort_by(|a, b| album_order(a, b));
            let first = *list.first()?;
            let or = |s: &str, d: &str| if s.is_empty() { d.to_string() } else { s.to_string() };
            let albums = || list.iter().map(|t| &t.album).collect::<HashSet<_>>().len();
            let (title, subtitle) = match kind {
                GroupKind::Album => {
                    (or(&first.album, "Sans album"), or(first.album_owner(), "Artiste inconnu"))
                }
                GroupKind::Artist => (
                    or(first.album_owner(), "Artiste inconnu"),
                    format!("{} · {}", plural(albums(), "album"), count_tracks(list.len())),
                ),
                GroupKind::Genre => (or(&first.genre, "Sans genre"), count_tracks(list.len())),
                GroupKind::Year => (or(&key, "Sans année"), count_tracks(list.len())),
            };
            let sort = match kind {
                GroupKind::Album => format!(
                    "{}\u{1}{:04}\u{1}{}",
                    sort_key(first.album_owner()),
                    first.year.unwrap_or(0),
                    fold(&title)
                ),
                // Années les plus récentes d'abord.
                GroupKind::Year => format!("{:05}", 9999 - first.year.unwrap_or(0)),
                _ => sort_key(&title),
            };
            let cover = list.iter().find_map(|t| t.cover.clone());
            let tracks = list.iter().map(|t| t.id).collect();
            let rank = Rank::shared(list.iter().map(|t| t.as_ref()));
            Some((sort, Group { key, title, subtitle, cover, tracks, rank }))
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out.into_iter().map(|(_, g)| g).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Column {
    Number,
    Title,
    Artist,
    Album,
    Duration,
    Genre,
    Year,
    Rating,
    Plays,
    Quality,
}

impl Column {
    pub const ALL: [Self; 10] = [
        Self::Number,
        Self::Title,
        Self::Artist,
        Self::Album,
        Self::Duration,
        Self::Rating,
        Self::Year,
        Self::Genre,
        Self::Plays,
        Self::Quality,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Number => "N°",
            Self::Title => "Titre",
            Self::Artist => "Artiste",
            Self::Album => "Album",
            Self::Duration => "Durée",
            Self::Genre => "Genre",
            Self::Year => "Année",
            Self::Rating => "Note",
            Self::Plays => "Écoutes",
            Self::Quality => "Qualité",
        }
    }

    /// Largeur de liste à partir de laquelle la colonne est montrée.
    pub fn min_list_width(self) -> f32 {
        match self {
            Self::Number | Self::Title | Self::Duration => 0.0,
            Self::Artist => 420.0,
            Self::Album => 620.0,
            Self::Rating => 780.0,
            Self::Year => 880.0,
            Self::Genre => 980.0,
            Self::Plays => 1100.0,
            Self::Quality => 1240.0,
        }
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Text(String),
    Number(i64),
}

fn sort_value(c: Column, t: &Track) -> Key {
    let n = Key::Number;
    match c {
        Column::Number => n(i64::from(t.disc_no.unwrap_or(1)) * 10_000 + i64::from(t.track_no.unwrap_or(0))),
        Column::Title => Key::Text(sort_key(&t.title)),
        Column::Artist => Key::Text(sort_key(&t.artist)),
        Column::Album => Key::Text(sort_key(&t.album)),
        Column::Genre => Key::Text(fold(&t.genre)),
        Column::Duration => n((t.duration * 1000.0) as i64),
        Column::Year => n(i64::from(t.year.unwrap_or(0))),
        Column::Rating => n(i64::from(t.rating)),
        Column::Plays => n(i64::from(t.plays)),
        Column::Quality => n(i64::from(t.lossless) * 1_000_000_000
            + i64::from(t.sample_rate) * 40
            + i64::from(t.bits.unwrap_or(0))
            + i64::from(t.bitrate.unwrap_or(0))),
    }
}

/// Trie par la première clé, puis la suivante, et ainsi de suite. `true` = décroissant.
pub fn sort(tracks: &mut [Arc<Track>], keys: &[(Column, bool)]) {
    for (c, descending) in keys.iter().rev() {
        if *descending {
            tracks.sort_by_cached_key(|t| std::cmp::Reverse(sort_value(*c, t)));
        } else {
            tracks.sort_by_cached_key(|t| sort_value(*c, t));
        }
    }
}

/// État de la liste centrale.
#[derive(Default)]
pub struct List {
    pub rows: Vec<Arc<Track>>,
    pub sort: Vec<(Column, bool)>,
    pub selected: HashSet<i64>,
    /// Point de départ d'une sélection étendue avec Maj.
    pub anchor: Option<usize>,
    pub cursor: Option<usize>,
    pub total_secs: f64,
    /// Titres trouvés avant d'arriver à l'écran : évite de refaire le calcul à chaque image.
    pub key: Option<(View, String, u64, u64)>,
    pub scroll_to: Option<usize>,
}

impl List {
    pub fn set(&mut self, mut rows: Vec<Arc<Track>>) {
        sort(&mut rows, &self.sort);
        self.total_secs = rows.iter().map(|t| t.duration).sum();
        let present: HashSet<i64> = rows.iter().map(|t| t.id).collect();
        self.selected.retain(|id| present.contains(id));
        self.rows = rows;
        self.cursor = self.cursor.filter(|c| *c < self.rows.len());
        self.anchor = self.anchor.filter(|c| *c < self.rows.len());
    }

    /// Clic sur un en-tête : croissant, décroissant, puis ordre d'origine.
    pub fn click_header(&mut self, c: Column, add: bool) {
        let old = self.sort.iter().position(|(x, _)| *x == c);
        match (old, add) {
            (Some(i), _) if !self.sort[i].1 => self.sort[i].1 = true,
            (Some(i), _) => {
                self.sort.remove(i);
            }
            (None, true) => self.sort.push((c, false)),
            (None, false) => self.sort = vec![(c, false)],
        }
        if !add {
            self.sort.retain(|(x, _)| *x == c);
        }
        self.key = None;
    }

    pub fn click(&mut self, i: usize, ctrl: bool, shift: bool) {
        let Some(t) = self.rows.get(i) else { return };
        let id = t.id;
        self.cursor = Some(i);
        if shift {
            let a = self.anchor.unwrap_or(i);
            let (from, to) = (a.min(i), a.max(i));
            if !ctrl {
                self.selected.clear();
            }
            self.selected.extend(self.rows[from..=to].iter().map(|t| t.id));
            return;
        }
        self.anchor = Some(i);
        if ctrl {
            if !self.selected.remove(&id) {
                self.selected.insert(id);
            }
        } else {
            self.selected = HashSet::from([id]);
        }
    }

    pub fn step(&mut self, delta: i64, shift: bool) {
        if self.rows.is_empty() {
            return;
        }
        let last = self.rows.len() as i64 - 1;
        let to = self.cursor.map_or(0, |c| (c as i64 + delta).clamp(0, last)) as usize;
        self.click(to, false, shift);
        self.scroll_to = Some(to);
    }

    pub fn ids(&self) -> Vec<i64> {
        self.rows.iter().map(|t| t.id).collect()
    }
}

/// Titres d'un groupe, dans l'ordre des albums.
pub fn group_tracks(s: &Snapshot, kind: GroupKind, key: &str) -> Vec<Arc<Track>> {
    let mut v: Vec<_> = s.tracks.iter().filter(|t| key_of(kind, t) == key).cloned().collect();
    v.sort_by(|a, b| album_order(a, b));
    v
}

pub fn group_key(kind: GroupKind, t: &Track) -> String {
    key_of(kind, t)
}

/// Durée totale lisible : « 3 h 12 min ».
pub fn long_duration(secs: f64) -> String {
    let m = (secs / 60.0).round() as u64;
    match m {
        0..60 => format!("{m} min"),
        60..2880 => format!("{} h {:02} min", m / 60, m % 60),
        _ => format!("{} jours", m / 1440),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: i64, title: &str, artist: &str, album: &str, no: u32) -> Arc<Track> {
        Arc::new(Track {
            id,
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            track_no: Some(no),
            duration: id as f64 * 60.0,
            ..Default::default()
        })
    }

    fn sample() -> Vec<Arc<Track>> {
        vec![
            track(1, "Zèbre", "Les Bêtes", "A", 2),
            track(2, "abeille", "Les Bêtes", "A", 1),
            track(3, "Mouche", "Autre", "A", 1),
        ]
    }

    #[test]
    fn same_album_name_from_two_artists_stays_separate() {
        let g = groups(&sample(), GroupKind::Album);
        assert_eq!(g.len(), 2);
        assert_eq!(g[1].tracks, [2, 1]);
        assert_eq!(groups(&sample(), GroupKind::Artist)[1].subtitle, "1 album · 2 titres");
    }

    #[test]
    fn multi_key_sort_and_header_cycle() {
        let mut l = List::default();
        l.click_header(Column::Artist, false);
        l.click_header(Column::Title, true);
        l.set(sample());
        assert_eq!(l.ids(), [3, 2, 1]);
        l.click_header(Column::Title, true);
        l.set(sample());
        assert_eq!(l.ids(), [3, 1, 2]);
        l.click_header(Column::Duration, false);
        assert_eq!(l.sort, [(Column::Duration, false)]);
        l.click_header(Column::Duration, false);
        l.click_header(Column::Duration, false);
        assert!(l.sort.is_empty());
    }

    #[test]
    fn selection_with_modifiers() {
        let mut l = List::default();
        l.set(sample());
        l.click(0, false, false);
        l.click(2, false, true);
        assert_eq!(l.selected.len(), 3);
        l.click(1, true, false);
        assert_eq!(l.selected, HashSet::from([1, 3]));
        l.set(sample().into_iter().skip(1).collect());
        assert_eq!(l.selected.len(), 1);
    }

    #[test]
    fn durations() {
        assert_eq!(long_duration(3_720.0), "1 h 02 min");
        assert_eq!(long_duration(86_400.0 * 9.0), "9 jours");
    }
}
