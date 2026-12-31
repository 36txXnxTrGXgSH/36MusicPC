//! Couleur d'un titre selon sa qualité, comme dans 36Music sur le téléphone.

use crate::theme::{Theme, contrast, luminance};
use egui::Color32;
use m36_core::library::{Snapshot, Track};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rank {
    /// Sans perte, à plus de 48 kHz ou sur 24 bits.
    High,
    Lossless,
    /// AAC, Opus, Vorbis : compressés, mais mieux que le MP3 au même débit.
    Modern,
    Plain,
}

impl Rank {
    pub const ALL: [Self; 4] = [Self::High, Self::Lossless, Self::Modern, Self::Plain];

    pub fn of(t: &Track) -> Self {
        let codec = t.codec.to_lowercase();
        if t.lossless {
            return if t.bits.unwrap_or(0) >= 24 || t.sample_rate > 48_000 {
                Self::High
            } else {
                Self::Lossless
            };
        }
        let modern = ["aac", "m4a", "mp4", "opus", "vorbis", "ogg"];
        if modern.iter().any(|m| codec.contains(m)) { Self::Modern } else { Self::Plain }
    }

    /// Rang commun à tous ces titres ; aucun s'ils diffèrent.
    pub fn shared<'a>(mut tracks: impl Iterator<Item = &'a Track>) -> Option<Self> {
        let first = Self::of(tracks.next()?);
        tracks.all(|t| Self::of(t) == first).then_some(first)
    }

    pub fn of_ids(ids: &[i64], s: &Snapshot) -> Option<Self> {
        Self::shared(ids.iter().filter_map(|i| s.get(*i).map(AsRef::as_ref)))
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::High => "Haute résolution",
            Self::Lossless => "Sans perte",
            Self::Modern => "Compressé",
            Self::Plain => "Ordinaire",
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            Self::High => "sans perte, 24 bits ou plus de 48 kHz",
            Self::Lossless => "FLAC, ALAC, WAV… en qualité CD",
            Self::Modern => "AAC, Opus, Vorbis",
            Self::Plain => "MP3, WMA : couleur habituelle",
        }
    }
}

/// Couleurs des rangs, lisibles sur les fonds du thème.
#[derive(Debug, Clone, Copy)]
pub struct Ranks {
    /// Faux : tous les titres gardent la couleur habituelle.
    on: bool,
    colors: [Color32; 3],
    plain: Color32,
    edge: Color32,
}

/// Teinte et saturation de chaque rang : turquoise, or, argent.
const HUES: [(f32, f32); 3] = [(184.0, 0.62), (44.0, 0.80), (222.0, 0.16)];

fn hsl(h: f32, s: f32, l: f32) -> Color32 {
    let a = s * l.min(1.0 - l);
    let f = |n: f32| {
        let k = (n + h / 30.0) % 12.0;
        ((l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)) * 255.0).round() as u8
    };
    Color32::from_rgb(f(0.0), f(8.0), f(4.0))
}

/// La teinte, à la clarté voulue.
fn shade((h, s): (f32, f32), wanted: f32) -> Color32 {
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..24 {
        let mid = (low + high) / 2.0;
        if luminance(hsl(h, s, mid)) < wanted { low = mid } else { high = mid }
    }
    hsl(h, s, (low + high) / 2.0)
}

impl Ranks {
    pub fn new(t: &Theme, on: bool) -> Self {
        let grounds = [t.background, t.surface, t.sidebar];
        let mut wanted = if t.dark { 0.52 } else { 0.13 };
        // Un thème personnel peut avoir un fond moyen : la couleur s'en écarte jusqu'à rester lisible.
        for _ in 0..12 {
            let c = shade(HUES[0], wanted);
            if grounds.iter().all(|g| contrast(c, *g) >= 4.6) {
                break;
            }
            wanted = if t.dark { (wanted * 1.10_f32).min(0.95) } else { wanted * 0.85 };
        }
        Self { on, colors: HUES.map(|h| shade(h, wanted)), plain: t.text, edge: t.text_dim }
    }

    pub fn color(&self, rank: Rank) -> Color32 {
        if self.on { self.colors.get(rank as usize).copied().unwrap_or(self.plain) } else { self.plain }
    }

    pub fn of(&self, t: &Track) -> Color32 {
        self.color(Rank::of(t))
    }

    /// Couleur du titre, ou `usual` si son rang n'en a pas.
    pub fn or(&self, rank: Option<Rank>, usual: Color32) -> Color32 {
        match rank {
            Some(r) if self.on && r != Rank::Plain => self.color(r),
            _ => usual,
        }
    }

    /// Liseré d'un album, d'un artiste, d'un genre ou d'une année dont tous les titres se valent.
    pub fn edge(&self, rank: Option<Rank>) -> Option<Color32> {
        let rank = rank.filter(|_| self.on)?;
        Some(if rank == Rank::Plain { self.edge.gamma_multiply(0.75) } else { self.color(rank) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(codec: &str, lossless: bool, bits: u32, rate: u32) -> Track {
        Track { codec: codec.into(), lossless, bits: Some(bits), sample_rate: rate, ..Default::default() }
    }

    #[test]
    fn ranks_follow_the_phone() {
        for (t, want) in [
            (track("FLAC", true, 24, 44_100), Rank::High),
            (track("FLAC", true, 16, 96_000), Rank::High),
            (track("DSD", true, 1, 2_822_400), Rank::High),
            (track("ALAC", true, 16, 48_000), Rank::Lossless),
            (track("AAC", false, 32, 96_000), Rank::Modern),
            (track("Opus", false, 32, 48_000), Rank::Modern),
            (track("Vorbis", false, 32, 44_100), Rank::Modern),
            (track("MP3", false, 32, 44_100), Rank::Plain),
            (track("WMA", false, 16, 44_100), Rank::Plain),
        ] {
            assert_eq!(Rank::of(&t), want, "{}", t.codec);
        }
        let (a, b) = (track("FLAC", true, 16, 44_100), track("MP3", false, 16, 44_100));
        assert_eq!(Rank::shared([&a, &a].into_iter()), Some(Rank::Lossless));
        assert_eq!(Rank::shared([&a, &b].into_iter()), None);
        assert_eq!(Rank::shared(std::iter::empty()), None);
    }

    #[test]
    fn colors_stay_readable_and_distinct_in_every_theme() {
        for t in crate::theme::builtin() {
            let r = Ranks::new(&t, true);
            for rank in &Rank::ALL[..3] {
                for ground in [t.background, t.surface, t.sidebar] {
                    let c = contrast(r.color(*rank), ground);
                    assert!(c >= 4.5, "{} : {} à {c:.1}", t.name, rank.name());
                }
            }
            let apart = |a: Color32, b: Color32| {
                a.to_array().iter().zip(b.to_array()).map(|(x, y)| x.abs_diff(y) as u32).sum::<u32>()
            };
            assert!(apart(r.color(Rank::High), r.color(Rank::Lossless)) > 90, "{}", t.name);
            assert!(apart(r.color(Rank::Lossless), r.color(Rank::Modern)) > 60, "{}", t.name);
            let off = Ranks::new(&t, false);
            assert_eq!(off.color(Rank::High), t.text);
            assert_eq!(off.edge(Some(Rank::High)), None);
            assert_eq!(r.edge(None), None);
        }
    }
}
