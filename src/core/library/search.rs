//! Recherche instantanée : approximative, ou à jokers comme dans 36Music (`emi*`, `*emi`).

use super::Track;
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};
use std::sync::Arc;

/// Minuscules sans accents, pour comparer et trier.
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.trim().chars().flat_map(char::to_lowercase) {
        match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => out.push('a'),
            'é' | 'è' | 'ê' | 'ë' => out.push('e'),
            'î' | 'ï' | 'í' | 'ì' => out.push('i'),
            'ô' | 'ö' | 'ó' | 'ò' | 'õ' => out.push('o'),
            'ù' | 'û' | 'ü' | 'ú' => out.push('u'),
            'ç' => out.push('c'),
            'ñ' => out.push('n'),
            'ÿ' => out.push('y'),
            'œ' => out.push_str("oe"),
            'æ' => out.push_str("ae"),
            '’' => out.push('\''),
            c => out.push(c),
        }
    }
    out
}

/// Clé de tri à la française : sans accents ni article initial.
pub fn sort_key(s: &str) -> String {
    let f = fold(s);
    for article in ["les ", "le ", "la ", "l'", "the "] {
        if let Some(rest) = f.strip_prefix(article).filter(|r| !r.is_empty()) {
            return rest.to_string();
        }
    }
    f
}

/// `*` remplace n'importe quelle suite de lettres.
pub fn wildcard(pattern: &str, text: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    let Some((first, rest)) = parts.split_first() else { return true };
    let Some(mut left) = text.strip_prefix(first) else { return false };
    let Some((last, middle)) = rest.split_last() else { return left.is_empty() };
    for m in middle {
        match left.find(m) {
            Some(i) => left = &left[i + m.len()..],
            None => return false,
        }
    }
    left.ends_with(last)
}

/// Titres correspondants, les plus pertinents d'abord. Une recherche vide renvoie tout.
pub fn search(tracks: &[Arc<Track>], query: &str) -> Vec<Arc<Track>> {
    let query = query.trim();
    if query.is_empty() {
        return tracks.to_vec();
    }
    if query.contains('*') {
        let words: Vec<String> = query.split_whitespace().map(fold).collect();
        return tracks
            .iter()
            .filter(|t| {
                let text = fold(&format!("{} {} {} {}", t.title, t.artist, t.album, t.genre));
                words.iter().all(|w| text.split([' ', '-', '\'']).any(|x| wildcard(w, x)))
            })
            .cloned()
            .collect();
    }
    // Chaque mot doit se retrouver dans un des champs ; le titre compte plus que l'artiste.
    let words: Vec<(Pattern, u32)> = query
        .split_whitespace()
        .map(|w| {
            let w = fold(w);
            // Sous ce score, les lettres sont trop éparpillées pour ressembler à la demande.
            let min = w.chars().count() as u32 * 19;
            (Pattern::parse(&w, CaseMatching::Ignore, Normalization::Smart), min)
        })
        .collect();
    let mut matcher = Matcher::new(Config::DEFAULT);
    let mut buf = Vec::new();
    let mut hits: Vec<(u32, &Arc<Track>)> = tracks
        .iter()
        .filter_map(|t| {
            let fields = [(&t.title, 30), (&t.artist, 20), (&t.album, 10), (&t.genre, 0)]
                .map(|(s, bonus)| (fold(s), bonus));
            let mut total = 0;
            for (pattern, min) in &words {
                total += fields
                    .iter()
                    .filter_map(|(text, bonus)| {
                        let s = pattern.score(Utf32Str::new(text, &mut buf), &mut matcher)?;
                        (s >= *min).then_some(s + bonus)
                    })
                    .max()?;
            }
            Some((total, t))
        })
        .collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.plays.cmp(&a.1.plays)));
    hits.into_iter().map(|(_, t)| t.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::super::tests::sample;
    use super::*;

    #[test]
    fn fuzzy_accents_and_wildcards() {
        let (_d, lib, _) = sample();
        let s = lib.snapshot();
        let titles = |q: &str| search(&s.tracks, q).iter().map(|t| t.title.clone()).collect::<Vec<_>>();
        assert_eq!(titles("deluge")[0], "Déluge");
        assert_eq!(titles("eclairs cendres"), ["Cendres"]);
        assert_eq!(titles("nora").len(), 2);
        assert_eq!(titles("bru*"), ["Brume"]);
        assert_eq!(titles("*ume"), ["Brume"]);
        assert_eq!(titles("brme"), ["Brume"]);
        assert!(titles("zzzz").is_empty());
        assert_eq!(titles("").len(), 4);
    }

    #[test]
    fn sorting_ignores_articles_and_accents() {
        assert_eq!(sort_key("Les Éclairs"), "eclairs");
        assert_eq!(sort_key("L’Été"), "ete");
        assert_eq!(sort_key("The"), "the");
        assert!(wildcard("a*c", "abc") && !wildcard("a*c", "abd") && wildcard("*", ""));
    }
}
