//! File de lecture : ordre visible, aléatoire, répétition.

use crate::library::smart::{random_seed, shuffle};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueueItem {
    /// Unique dans la file : le même titre peut y figurer deux fois.
    pub token: u64,
    pub track: i64,
    /// Rang d'origine, pour défaire l'aléatoire.
    original: usize,
}

#[derive(Debug, Default)]
pub struct Queue {
    items: Vec<QueueItem>,
    current: Option<usize>,
    pub repeat: Repeat,
    shuffled: bool,
    next_token: u64,
    /// Jeton réservé quand le suivant est un titre déjà joué (répétition).
    alias: Option<(u64, usize)>,
    /// Titres illisibles, sautés.
    bad: Vec<u64>,
    pub version: u64,
}

impl Queue {
    pub fn items(&self) -> &[QueueItem] {
        &self.items
    }
    pub fn current_index(&self) -> Option<usize> {
        self.current
    }
    pub fn current(&self) -> Option<QueueItem> {
        self.items.get(self.current?).copied()
    }
    pub fn is_shuffled(&self) -> bool {
        self.shuffled
    }

    fn make(&mut self, track: i64, original: usize) -> QueueItem {
        self.next_token += 1;
        QueueItem { token: self.next_token, track, original }
    }

    fn touch(&mut self) {
        self.version += 1;
        self.alias = None;
    }

    pub fn set(&mut self, tracks: &[i64], start: usize) {
        self.items = Vec::with_capacity(tracks.len());
        for (i, t) in tracks.iter().enumerate() {
            let item = self.make(*t, i);
            self.items.push(item);
        }
        self.bad.clear();
        self.current = (!tracks.is_empty()).then(|| start.min(tracks.len() - 1));
        if self.shuffled {
            self.mix();
        }
        self.touch();
    }

    /// Mélange la suite ; le titre en cours passe en tête.
    fn mix(&mut self) {
        if let Some(c) = self.current {
            let item = self.items.remove(c);
            self.items.insert(0, item);
            self.current = Some(0);
        }
        let from = usize::from(self.current.is_some());
        shuffle(&mut self.items[from..], random_seed());
    }

    pub fn set_shuffle(&mut self, on: bool) {
        if on == self.shuffled {
            return;
        }
        self.shuffled = on;
        if on {
            self.mix();
        } else {
            let token = self.current().map(|c| c.token);
            self.items.sort_by_key(|i| i.original);
            self.current = token.and_then(|t| self.index_of(t));
        }
        self.touch();
    }

    pub fn index_of(&self, token: u64) -> Option<usize> {
        self.items.iter().position(|i| i.token == token)
    }

    fn insert(&mut self, at: usize, tracks: &[i64]) {
        let base = self.items.iter().map(|i| i.original + 1).max().unwrap_or(0);
        for (k, t) in tracks.iter().enumerate() {
            let item = self.make(*t, base + k);
            self.items.insert(at + k, item);
        }
        self.touch();
    }

    pub fn play_next(&mut self, tracks: &[i64]) {
        self.insert(self.current.map_or(0, |c| c + 1), tracks);
    }

    pub fn append(&mut self, tracks: &[i64]) {
        self.insert(self.items.len(), tracks);
    }

    /// Retire un titre. Renvoie vrai si c'était celui en cours.
    pub fn remove(&mut self, token: u64) -> bool {
        let Some(i) = self.index_of(token) else { return false };
        self.items.remove(i);
        self.touch();
        match self.current {
            Some(c) if i < c => self.current = Some(c - 1),
            Some(c) if i == c => {
                self.current = (c < self.items.len()).then_some(c);
                return true;
            }
            _ => {}
        }
        false
    }

    pub fn move_item(&mut self, from: usize, to: usize) {
        if from >= self.items.len() || to >= self.items.len() || from == to {
            return;
        }
        let token = self.current().map(|c| c.token);
        let item = self.items.remove(from);
        self.items.insert(to, item);
        self.current = token.and_then(|t| self.index_of(t));
        self.touch();
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.current = None;
        self.touch();
    }

    pub fn jump(&mut self, token: u64) -> bool {
        let found = self.index_of(token);
        if found.is_some() {
            self.current = found;
            self.touch();
        }
        found.is_some()
    }

    pub fn mark_bad(&mut self, token: u64) {
        self.bad.push(token);
        self.alias = None;
    }

    fn playable(&self, i: usize) -> bool {
        self.items.get(i).is_some_and(|x| !self.bad.contains(&x.token))
    }

    /// Rang suivant. `natural` : fin normale du titre, où « répéter le titre » s'applique.
    fn next_index(&self, natural: bool) -> Option<usize> {
        let c = self.current?;
        if natural && self.repeat == Repeat::One && self.playable(c) {
            return Some(c);
        }
        let n = self.items.len();
        if let Some(i) = (c + 1..n).find(|i| self.playable(*i)) {
            return Some(i);
        }
        if self.repeat == Repeat::Off {
            return None;
        }
        (0..=c.min(n.saturating_sub(1))).find(|i| self.playable(*i))
    }

    /// Titre à préparer après celui en cours ; stable tant que la file ne change pas.
    pub fn peek_next(&mut self) -> Option<QueueItem> {
        let i = self.next_index(true)?;
        let item = self.items[i];
        if self.current.is_some_and(|c| i <= c) {
            let token = match self.alias {
                Some((t, at)) if at == i => t,
                _ => {
                    self.next_token += 1;
                    self.alias = Some((self.next_token, i));
                    self.next_token
                }
            };
            return Some(QueueItem { token, ..item });
        }
        Some(item)
    }

    /// Le moteur annonce que ce jeton est maintenant entendu.
    pub fn started(&mut self, token: u64) {
        if let Some((t, i)) = self.alias.filter(|(t, _)| *t == token) {
            self.items[i].token = t;
            self.current = Some(i);
            self.touch();
        } else if let Some(i) = self.index_of(token)
            && self.current != Some(i)
        {
            self.current = Some(i);
            self.touch();
        }
    }

    /// Passage manuel au suivant.
    pub fn skip(&mut self) -> Option<QueueItem> {
        let i = self.next_index(false)?;
        self.current = Some(i);
        // Nouveau jeton : même s'il s'agit du même titre, c'est une nouvelle lecture.
        self.next_token += 1;
        self.items[i].token = self.next_token;
        self.touch();
        self.current()
    }

    pub fn back(&mut self) -> Option<QueueItem> {
        let c = self.current?;
        let i = (0..c).rev().find(|i| self.playable(*i)).or_else(|| {
            (self.repeat != Repeat::Off)
                .then(|| (0..self.items.len()).rev().find(|i| self.playable(*i)))
                .flatten()
        })?;
        self.current = Some(i);
        self.touch();
        self.current()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn queue(n: i64) -> Queue {
        let mut q = Queue::default();
        q.set(&(1..=n).collect::<Vec<_>>(), 0);
        q
    }
    fn order(q: &Queue) -> Vec<i64> {
        q.items().iter().map(|i| i.track).collect()
    }

    #[test]
    fn next_later_remove_and_move() {
        let mut q = queue(3);
        q.play_next(&[10, 11]);
        q.append(&[20]);
        assert_eq!(order(&q), [1, 10, 11, 2, 3, 20]);
        q.move_item(5, 1);
        assert_eq!(order(&q), [1, 20, 10, 11, 2, 3]);
        let t = q.items()[1].token;
        assert!(!q.remove(t));
        q.move_item(0, 2);
        assert_eq!(q.current().unwrap().track, 1);
        let c = q.current().unwrap().token;
        assert!(q.remove(c));
        assert_eq!(q.current().unwrap().track, 2);
    }

    #[test]
    fn shuffle_keeps_the_current_track_and_can_be_undone() {
        let mut q = queue(50);
        q.jump(q.items()[20].token);
        q.set_shuffle(true);
        assert_eq!((q.current().unwrap().track, q.current_index()), (21, Some(0)));
        assert_ne!(order(&q)[1..5], [1, 2, 3, 4]);
        q.set_shuffle(false);
        assert_eq!(order(&q), (1..=50).collect::<Vec<_>>());
        assert_eq!(q.current().unwrap().track, 21);
    }

    #[test]
    fn repeat_modes() {
        let mut q = queue(2);
        assert_eq!(q.peek_next().unwrap().track, 2);
        q.started(q.items()[1].token);
        assert!(q.peek_next().is_none());
        q.repeat = Repeat::All;
        let next = q.peek_next().unwrap();
        assert_eq!((next.track, q.peek_next().unwrap().token), (1, next.token));
        q.started(next.token);
        assert_eq!(q.current().unwrap(), QueueItem { original: 0, ..next });
        q.repeat = Repeat::One;
        let again = q.peek_next().unwrap();
        assert!(again.track == 1 && again.token != next.token);
        // Un passage manuel ignore « répéter le titre ».
        assert_eq!(q.skip().unwrap().track, 2);
    }

    #[test]
    fn unreadable_tracks_are_skipped() {
        let mut q = queue(3);
        q.mark_bad(q.items()[1].token);
        assert_eq!(q.peek_next().unwrap().track, 3);
        let mut q = queue(1);
        q.repeat = Repeat::All;
        q.mark_bad(q.items()[0].token);
        assert!(q.peek_next().is_none() && q.skip().is_none());
        assert!(Queue::default().peek_next().is_none());
    }
}
