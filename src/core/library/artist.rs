//! Fiche d'un artiste : texte local modifiable, complété par ce que contient la bibliothèque.

use super::search::fold;
use super::{Library, Snapshot};
use crate::Result;
use std::path::PathBuf;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ArtistInfo {
    pub name: String,
    /// Notes ou biographie écrites par l'utilisateur.
    pub biography: Option<String>,
    /// (année, album, pochette).
    pub albums: Vec<(Option<i32>, String, Option<String>)>,
    pub tracks: usize,
    pub plays: u32,
    pub genres: Vec<String>,
    pub top: Vec<i64>,
}

fn file_of(lib: &Library, name: &str) -> PathBuf {
    lib.paths.artists().join(format!("{}.txt", super::organize::sanitize(name)))
}

pub fn load(lib: &Library, snapshot: &Snapshot, name: &str) -> ArtistInfo {
    let key = fold(name);
    let mine: Vec<_> =
        snapshot.tracks.iter().filter(|t| fold(&t.artist) == key || fold(&t.album_artist) == key).collect();
    let mut albums: Vec<(Option<i32>, String, Option<String>)> = Vec::new();
    let mut genres: Vec<String> = Vec::new();
    for t in &mine {
        if !t.album.is_empty() && !albums.iter().any(|a| a.1 == t.album) {
            albums.push((t.year, t.album.clone(), t.cover.clone()));
        }
        if !t.genre.is_empty() && !genres.contains(&t.genre) {
            genres.push(t.genre.clone());
        }
    }
    albums.sort();
    let mut top = mine.clone();
    top.sort_by_key(|t| std::cmp::Reverse((t.plays, t.favorite)));
    ArtistInfo {
        name: name.into(),
        biography: std::fs::read_to_string(file_of(lib, name)).ok().filter(|t| !t.trim().is_empty()),
        albums,
        tracks: mine.len(),
        plays: mine.iter().map(|t| t.plays).sum(),
        genres,
        top: top.iter().take(5).map(|t| t.id).collect(),
    }
}

pub fn save_biography(lib: &Library, name: &str, text: &str) -> Result<()> {
    std::fs::write(file_of(lib, name), text)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::tests::sample;
    use super::*;

    #[test]
    fn sheet_mixes_notes_and_library() {
        let (_d, lib, _) = sample();
        save_biography(&lib, "Les Éclairs", "Groupe fictif.").unwrap();
        let i = load(&lib, &lib.snapshot(), "les éclairs");
        assert_eq!((i.tracks, i.albums.len()), (2, 1));
        assert_eq!(load(&lib, &lib.snapshot(), "Les Éclairs").biography.unwrap(), "Groupe fictif.");
    }
}
