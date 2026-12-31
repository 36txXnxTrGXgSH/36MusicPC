//! Choix automatique des effets : seulement ceux que l'auditeur a cochés, les moins vus d'abord. Ce que
//! chaque image a porté est retenu d'un lancement à l'autre, pour qu'elle revienne autrement.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// Effets cochés : un bit par effet, à son rang dans le menu.
pub type Among = u128;

pub fn has(among: Among, i: usize) -> bool {
    i < 128 && among >> i & 1 == 1
}

/// Tirage : un effet ne revient pas tant que beaucoup d'autres attendent.
pub struct Deal {
    dice: u64,
    turn: u32,
    /// Dernier tour où chaque effet est sorti.
    seen: [u32; 128],
}

impl Default for Deal {
    /// Une suite différente à chaque lancement.
    fn default() -> Self {
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u64);
        Self::with(now)
    }
}

impl Deal {
    pub fn with(dice: u64) -> Self {
        Self { dice, turn: 0, seen: [0; 128] }
    }

    pub fn roll(&mut self, count: usize) -> usize {
        self.dice = self.dice.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut h = self.dice;
        h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((h ^ (h >> 31)) % count.max(1) as u64) as usize
    }

    /// Un effet de `list`, sauf ceux de `avoid` tant qu'il en reste d'autres : le premier de `avoid` est
    /// le dernier qu'on accepte de revoir.
    pub fn draw(&mut self, list: &[usize], avoid: &[usize]) -> Option<usize> {
        let mut left: Vec<usize> = Vec::new();
        for n in (0..=avoid.len()).rev() {
            left = list.iter().copied().filter(|i| !avoid[..n].contains(i)).collect();
            if !left.is_empty() {
                break;
            }
        }
        left.sort_by_key(|i| self.seen.get(*i).copied().unwrap_or(0));
        // Parmi le tiers le plus attendu : la suite reste imprévisible sans se répéter.
        let few = left.len().div_ceil(3).max(2).min(left.len());
        let i = *left.get(self.roll(few))?;
        self.turn += 1;
        if let Some(s) = self.seen.get_mut(i) {
            *s = self.turn;
        }
        Some(i)
    }
}

/// Derniers effets gardés pour chaque image, le plus récent d'abord.
const KEPT: usize = 4;
/// Images au plus : le fichier reste sous le mégaoctet.
const MOST: usize = 60_000;
const NONE: u8 = 255;
const HEAD: &[u8; 4] = b"36D1";
/// Le fichier s'écrit au plus à ce rythme.
const EVERY: Duration = Duration::from_secs(30);

/// Ce que chaque image a déjà porté. Le fichier ne contient ni nom ni dossier, seulement des empreintes.
#[derive(Default)]
pub struct Memory {
    file: Option<PathBuf>,
    images: HashMap<u64, [u8; KEPT]>,
    /// Image par où commencer telle qu'elle était réglée, et dernière image montrée.
    pub first: u64,
    pub last: u64,
    changed: Option<Instant>,
}

/// Empreinte d'un chemin, la même d'une version à l'autre.
pub fn mark(path: &Path) -> u64 {
    let text = path.to_string_lossy().to_lowercase();
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

impl Memory {
    /// Un fichier absent ou abîmé donne une mémoire vide.
    pub fn open(file: Option<PathBuf>) -> Self {
        let raw = file.as_ref().and_then(|f| std::fs::read(f).ok()).unwrap_or_default();
        let mut m = Self::default();
        m.file = file;
        let Some(body) = raw.strip_prefix(HEAD).filter(|b| b.len() >= 16 && (b.len() - 16) % 12 == 0) else {
            return m;
        };
        let long = |b: &[u8]| b.iter().rev().fold(0u64, |v, x| v << 8 | u64::from(*x));
        (m.first, m.last) = (long(&body[..8]), long(&body[8..16]));
        m.images = body[16..]
            .as_chunks::<12>()
            .0
            .iter()
            .take(MOST)
            .map(|r| (long(&r[..8]), std::array::from_fn(|i| r[8 + i])))
            .collect();
        m
    }

    pub fn is_from(&self, file: Option<&PathBuf>) -> bool {
        self.file.as_ref() == file
    }

    /// Effets que cette image a portés, le plus récent d'abord.
    pub fn of(&self, image: u64) -> Vec<usize> {
        let all = self.images.get(&image);
        all.map(|k| k.iter().filter(|s| **s != NONE).map(|s| usize::from(*s)).collect()).unwrap_or_default()
    }

    pub fn note(&mut self, image: u64, style: usize) {
        if self.images.len() >= MOST && !self.images.contains_key(&image) {
            self.images.clear();
        }
        let kept = self.images.entry(image).or_insert([NONE; KEPT]);
        kept.rotate_right(1);
        kept[0] = style.min(254) as u8;
        self.last = image;
        let since = *self.changed.get_or_insert_with(Instant::now);
        if since.elapsed() > EVERY
            && let Some((file, raw)) = self.packed()
        {
            std::thread::spawn(move || write(&file, &raw));
        }
    }

    fn packed(&mut self) -> Option<(PathBuf, Vec<u8>)> {
        self.changed.take()?;
        let file = self.file.clone()?;
        let mut raw = HEAD.to_vec();
        raw.extend(self.first.to_le_bytes());
        raw.extend(self.last.to_le_bytes());
        for (image, kept) in &self.images {
            raw.extend(image.to_le_bytes());
            raw.extend(kept);
        }
        Some((file, raw))
    }

    pub fn save(&mut self) {
        if let Some((file, raw)) = self.packed() {
            write(&file, &raw);
        }
    }
}

impl Drop for Memory {
    fn drop(&mut self) {
        self.save();
    }
}

fn write(file: &Path, raw: &[u8]) {
    let tmp = file.with_extension("tmp");
    if let Err(e) = std::fs::write(&tmp, raw).and_then(|_| std::fs::rename(&tmp, file)) {
        tracing::warn!("mémoire du diaporama : {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effects_take_turns_and_never_repeat() {
        let mut d = Deal::with(5);
        let list: Vec<usize> = (3..23).collect();
        let mut last = 99;
        let mut count = [0; 128];
        for _ in 0..400 {
            let i = d.draw(&list, &[last]).unwrap();
            assert!(i != last && list.contains(&i));
            count[i] += 1;
            last = i;
        }
        assert!(list.iter().all(|i| (12..=28).contains(&count[*i])), "{count:?}");
        // Deux lancements ne donnent pas la même suite.
        let run = |seed| {
            let mut d = Deal::with(seed);
            (0..12).filter_map(|_| d.draw(&list, &[])).collect::<Vec<_>>()
        };
        assert_ne!(run(1), run(2));
        // Un seul effet coché : il revient forcément. Aucun : rien.
        assert_eq!(d.draw(&[7], &[7]), Some(7));
        // Tous déjà portés : le plus ancien d'entre eux, jamais le dernier.
        assert_eq!(d.draw(&[7, 8], &[7, 8]), Some(8));
        assert_eq!(d.draw(&[], &[1]), None);
    }

    #[test]
    fn what_images_wore_survives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("diaporama.bin");
        let image = mark(Path::new(r"E:\Images\Une.png"));
        assert_eq!(image, mark(Path::new(r"e:\images\une.PNG")));
        let mut m = Memory::open(Some(file.clone()));
        assert!(m.of(image).is_empty());
        for s in [4, 9, 12, 30, 51] {
            m.note(image, s);
        }
        m.first = 77;
        drop(m);
        let m = Memory::open(Some(file.clone()));
        assert_eq!((m.of(image), m.last, m.first), (vec![51, 30, 12, 9], image, 77));
        // Aucun chemin n'est écrit en clair.
        let raw = std::fs::read(&file).unwrap();
        assert!(!raw.windows(3).any(|w| w.eq_ignore_ascii_case(b"une")));
        std::fs::write(&file, b"36D1abime").unwrap();
        assert!(Memory::open(Some(file)).images.is_empty());
        assert!(Memory::open(None).of(3).is_empty());
    }
}
