//! Paroles : fichier `.lrc` voisin, sinon tags. Synchronisées à la ligne ou au mot.

use lofty::file::TaggedFileExt;
use lofty::tag::ItemKey;
use std::io::Read;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Line {
    pub at: f64,
    pub text: String,
    /// Mots datés (karaoké) : (instant, texte).
    pub words: Vec<(f64, String)>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Lyrics {
    pub synced: bool,
    pub lines: Vec<Line>,
}

impl Lyrics {
    /// Ligne chantée à cet instant.
    pub fn current(&self, position: f64) -> Option<usize> {
        if !self.synced {
            return None;
        }
        self.lines.partition_point(|l| l.at <= position).checked_sub(1)
    }

    /// Avancement dans la ligne `i`, de 0 à 1.
    pub fn progress(&self, i: usize, position: f64) -> f32 {
        let Some(line) = self.lines.get(i) else { return 0.0 };
        if !line.words.is_empty() {
            let total: usize = line.words.iter().map(|w| w.1.chars().count()).sum();
            let sung: usize =
                line.words.iter().filter(|w| w.0 <= position).map(|w| w.1.chars().count()).sum();
            return sung as f32 / total.max(1) as f32;
        }
        let end = self.lines.get(i + 1).map_or(line.at + 5.0, |n| n.at.min(line.at + 8.0));
        ((position - line.at) / (end - line.at).max(0.1)).clamp(0.0, 1.0) as f32
    }
}

/// « 01:23.45 » → 83.45.
fn stamp(s: &str) -> Option<f64> {
    let (m, s) = s.split_once(':')?;
    let secs: f64 = s.replace(':', ".").parse().ok()?;
    Some(m.trim().parse::<f64>().ok()? * 60.0 + secs)
}

/// Taille d'un fichier de paroles, et place prise une fois lu, au plus.
const LARGEST: usize = 8 << 20;

pub fn parse(text: &str) -> Lyrics {
    let (mut lines, mut plain, mut offset) = (Vec::new(), Vec::new(), 0.0);
    let mut size = 0;
    for raw in text.lines() {
        let mut rest = raw.trim();
        let mut stamps = Vec::new();
        let mut meta = false;
        while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            match stamp(tag) {
                Some(t) => stamps.push(t),
                None => {
                    if let Some(v) = tag.strip_prefix("offset:") {
                        offset = v.trim().parse::<f64>().unwrap_or(0.0) / 1000.0;
                    }
                    meta = stamps.is_empty() && tag.contains(':');
                    if !meta {
                        break;
                    }
                }
            }
            rest = after.trim_start();
        }
        if meta && rest.is_empty() {
            continue;
        }
        let mut words = Vec::new();
        let mut clean = String::new();
        let mut parts = rest.split('<');
        clean.push_str(parts.next().unwrap_or_default());
        for p in parts {
            match p.split_once('>').and_then(|(t, w)| Some((stamp(t)?, w))) {
                Some((t, w)) => {
                    clean.push_str(w);
                    if !w.is_empty() {
                        words.push((t, w.to_string()));
                    }
                }
                None => {
                    clean.push('<');
                    clean.push_str(p);
                }
            }
        }
        let text = clean.trim().to_string();
        if stamps.is_empty() {
            plain.push(Line { text: text.clone(), ..Default::default() });
        }
        for at in stamps {
            // Un fichier piégé peut répéter un long texte des milliers de fois.
            size += 64 + text.len() + words.iter().map(|w| 40 + w.1.len()).sum::<usize>();
            if size > LARGEST {
                break;
            }
            lines.push(Line { at, text: text.clone(), words: words.clone() });
        }
    }
    if lines.is_empty() {
        return Lyrics { synced: false, lines: plain };
    }
    for l in &mut lines {
        l.at = (l.at - offset).max(0.0);
        l.words.iter_mut().for_each(|w| w.0 -= offset);
    }
    lines.sort_by(|a, b| a.at.total_cmp(&b.at));
    Lyrics { synced: true, lines }
}

pub fn load(track: &Path) -> Option<Lyrics> {
    let side = track.with_extension("lrc");
    let read = |p: &Path| {
        let mut b = Vec::new();
        std::fs::File::open(p)?.take(LARGEST as u64).read_to_end(&mut b).map(|_| b)
    };
    let text = read(&side)
        .ok()
        .map(|b| {
            String::from_utf8(b).unwrap_or_else(|e| e.into_bytes().iter().map(|b| char::from(*b)).collect())
        })
        .or_else(|| {
            let file = lofty::read_from_path(track).ok()?;
            let text = |k| file.tags().iter().find_map(|t| t.get_string(k).map(str::to_string));
            text(ItemKey::Lyrics).or_else(|| text(ItemKey::UnsyncLyrics))
        })?;
    Some(parse(text.trim_start_matches('\u{feff}'))).filter(|l| !l.lines.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synced_plain_and_karaoke() {
        let l = parse("[ar:Nora]\n[offset:500]\n[00:10.50][00:30.00]Refrain\n[00:20.00]Couplet");
        assert!(l.synced);
        let at: Vec<f64> = l.lines.iter().map(|l| l.at).collect();
        assert_eq!(at, [10.0, 19.5, 29.5]);
        assert_eq!(l.current(5.0), None);
        assert_eq!(l.lines[l.current(20.0).unwrap()].text, "Couplet");

        let k = parse("[00:01.00]<00:01.00>La <00:02.00>nuit");
        assert_eq!(k.lines[0].text, "La nuit");
        assert!((k.progress(0, 1.5) - 3.0 / 7.0).abs() < 1e-6);
        assert_eq!(k.progress(0, 2.5), 1.0);

        // 20 000 repères devant une longue ligne : tout copier prendrait 2 Go.
        let trap = parse(&("[00:01.00]".repeat(20_000) + &"a".repeat(100_000)));
        assert!(trap.lines.len() < 100);

        let p = parse("Première ligne\n[bis] deuxième");
        assert!(!p.synced && p.current(1.0).is_none());
        assert_eq!(p.lines[1].text, "[bis] deuxième");
    }
}
