//! Détection de doublons : même titre, même artiste, durée voisine.

use super::Track;
use super::search::fold;
use std::collections::HashMap;
use std::sync::Arc;

/// Groupes de doublons, la meilleure version en tête de chaque groupe.
pub fn find(tracks: &[Arc<Track>]) -> Vec<Vec<Arc<Track>>> {
    let mut groups: HashMap<(String, String), Vec<Arc<Track>>> = HashMap::new();
    for t in tracks.iter().filter(|t| !t.title.is_empty()) {
        groups.entry((fold(&t.title), fold(&t.artist))).or_default().push(t.clone());
    }
    let mut out = Vec::new();
    for mut group in groups.into_values().filter(|g| g.len() > 1) {
        group.sort_by(|a, b| a.duration.total_cmp(&b.duration));
        // Une version longue ou en concert n'est pas un doublon.
        for run in group.chunk_by(|a, b| b.duration - a.duration < 2.0).filter(|r| r.len() > 1) {
            let mut run = run.to_vec();
            run.sort_by_key(|t| {
                std::cmp::Reverse((t.lossless, t.bits.unwrap_or(0), t.sample_rate, t.bitrate, t.plays))
            });
            out.push(run);
        }
    }
    out.sort_by_key(|g| (fold(&g[0].artist), fold(&g[0].title)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn best_version_comes_first() {
        let t = |id, title: &str, duration, lossless| {
            Arc::new(Track { id, title: title.into(), duration, lossless, ..Default::default() })
        };
        let list = [
            t(1, "Été", 200.0, false),
            t(2, "ete", 201.0, true),
            t(3, "Été", 320.0, true),
            t(4, "Seul", 100.0, true),
        ];
        let g = find(&list);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].iter().map(|t| t.id).collect::<Vec<_>>(), [2, 1]);
    }
}
