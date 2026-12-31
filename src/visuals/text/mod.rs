//! Mots animés par les basses : l'animation « Texte », et les mots posés sur les autres animations.
//!
//! Seules les basses agissent ici (`SoundFrame::low…`), jamais la mélodie ni la voix.

pub mod glyphs;
mod press;

use crate::deal::{Among, Deal, has};
use crate::gpu::{self, Key, Kind, Shader};
use crate::photo::Photo;
use crate::{Frame, Info, Visualizer};
use bytemuck::{Pod, Zeroable};
use egui::Color32;
pub use glyphs::FONTS;
use glyphs::{EXTRAS, MOST, Rows, Sheet};
use m36_core::config::{TextConfig, TextPlace};
pub(crate) use press::{ON_PHOTO, ON_SCREEN, Press, SCREENS, Under, Use, pixels};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// Un effet : son nom, la police qui lui va, ce qu'il déborde autour du mot en cadratins, la part de la
/// place qu'il laisse au mot, s'il le veut sur une ligne, et s'il a besoin de lettres en réserve.
pub(crate) struct Effect {
    pub name: &'static str,
    font: usize,
    reach: f32,
    fill: f32,
    line: bool,
    scramble: bool,
}

const fn effect(name: &'static str, font: usize, reach: f32) -> Effect {
    Effect { name, font, reach, fill: 1.0, line: false, scramble: false }
}

/// Tout l'écran.
const ALL: f32 = 1000.0;

/// Polices de `glyphs::FONTS` choisies pour les effets.
const NARROW: usize = 10;
const TUBE: usize = 11;
const ROUND: usize = 12;
const SLANTED: usize = 14;
const NEWS: usize = 15;
const CARVED: usize = 16;

/// Dans l'ordre des shaders (`gpu::lettering`).
pub(crate) const EFFECTS: [Effect; 28] = [
    effect("Néon grésillant", TUBE, 1.1),
    effect("Néon arc-en-ciel", ROUND, 1.1),
    effect("Rideaux d'aurore", CARVED, 2.4),
    Effect { line: true, ..effect("Anneaux", NEWS, ALL) },
    effect("Flash de néon", NARROW, 1.3),
    Effect { fill: 0.92, ..effect("Double contour", 5, 1.5) },
    effect("Épines", CARVED, 0.9),
    Effect { fill: 0.80, ..effect("Enseigne de bar", glyphs::MIXED, 1.2) },
    effect("Relief 3D", 0, 0.9),
    effect("Chrome années 80", SLANTED, 0.9),
    Effect { line: true, ..effect("Ronde de lettres", ROUND, 1.0) },
    effect("Générique de l'espace", NEWS, ALL),
    Effect { scramble: true, ..effect("Tableau à volets", 2, 0.5) },
    effect("Hologramme", 2, 1.2),
    effect("Pixels", 0, 0.5),
    Effect { fill: 0.84, ..effect("Jeu de combat", 1, ALL) },
    effect("Blocs à construire", 0, 0.7),
    Effect { fill: 0.82, ..effect("Terminal", 8, 0.8) },
    Effect { scramble: true, ..effect("Décodage", 8, 0.7) },
    Effect { fill: 0.76, ..effect("Onomatopée", SLANTED, 1.3) },
    effect("Graffiti", 6, 1.0),
    effect("Affiche en mouvement", NARROW, ALL),
    effect("Feu", 1, 1.5),
    effect("Liquide", ROUND, 0.5),
    effect("Éclats", 0, 1.2),
    effect("Tranches", NARROW, 0.8),
    effect("Glitch", NEWS, 0.9),
    effect("Projecteurs", 1, ALL),
];

/// La première entrée change d'effet à chaque mot ; les suivantes sont dans l'ordre des shaders.
pub const STYLES: [&str; EFFECTS.len() + 1] = {
    let mut names = ["Automatique"; EFFECTS.len() + 1];
    let mut i = 0;
    while i < EFFECTS.len() {
        names[i + 1] = EFFECTS[i].name;
        i += 1;
    }
    names
};

/// Les effets, rangés pour le menu : titre du rayon, puis indices dans `STYLES`.
pub const SHELVES: [(&str, &[usize]); 6] = [
    ("Néons", &[1, 2, 5, 6, 8]),
    ("Lumière", &[3, 4, 14, 28]),
    ("En relief", &[9, 10, 11, 12, 13]),
    ("Jeu vidéo", &[15, 16, 17, 18, 19]),
    ("BD et rue", &[20, 21, 22, 7]),
    ("Matières", &[23, 24, 25, 26, 27]),
];

/// Réglages des mots, tels que l'application les donne à chaque image.
#[derive(Debug, Clone, Default)]
pub struct Settings {
    pub text: TextConfig,
    /// Effet dans `STYLES`, intensité, vitesse.
    pub style: usize,
    pub force: f32,
    pub speed: f32,
    /// Effets que le choix automatique peut prendre.
    pub among: Among,
    /// Couleurs choisies pour le texte ; sinon, celles de l'animation dessous.
    pub colors: Option<[Color32; 2]>,
    /// Dans une photo, le contraire de ses couleurs.
    pub invert: bool,
}

/// Données d'un mot, dans l'ordre de `Words` dans `shaders/text/base.wgsl`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct Table {
    /// Lettres du mot, lettres en réserve, largeur et hauteur en cadratins.
    pub size: [f32; 4],
    /// Centre (0 à 1), hauteur d'un cadratin en hauteurs d'image, part visible.
    pub place: [f32; 4],
    /// Secondes depuis l'arrivée, tirage au sort, numéro du mot, lignes.
    pub life: [f32; 4],
    /// Basses : nombre, secondes depuis la dernière, sa force, niveau.
    pub low: [f32; 4],
    /// Usage (`Use`), masque du sujet plus deux si les couleurs s'inversent, force, basses reçues.
    pub mode: [f32; 4],
    /// Photo posée devant le mot : coin et taille, en parts de l'écran.
    pub card: [f32; 4],
    pub rows: Rows,
    pub glyphs: [[[f32; 4]; 2]; MOST + EXTRAS],
}

/// Un mot à dessiner à cette image.
#[derive(Clone)]
pub(crate) struct Lettering {
    pub effect: usize,
    pub sheet: Arc<Sheet>,
    pub table: Table,
    /// Temps de l'effet, qui suit le réglage de vitesse.
    pub time: f32,
    pub colors: Option<[Color32; 2]>,
    /// Centre du mot et place maximale, en parts de l'image ; taille demandée.
    pub at: [f32; 2],
    pub room: [f32; 2],
    pub scale: f32,
    /// Photo posée devant le mot, s'il passe derrière l'image.
    pub card: Option<[f32; 4]>,
}

/// Un mot affiché.
struct Shown {
    word: String,
    effect: usize,
    font: usize,
    sheet: Arc<Sheet>,
    age: f32,
    /// Temps de sa disparition, s'il s'en va.
    leaving: Option<f32>,
    /// Basses reçues.
    beats: u32,
    seed: f32,
    number: usize,
    /// Basses à recevoir avant de partir, en apparition occasionnelle.
    stay: u32,
}

/// Le mot suivant, préparé à part.
struct Next {
    word: String,
    index: usize,
    effect: usize,
    font: usize,
    sheet: Option<Arc<Sheet>>,
    coming: Option<Receiver<Option<Sheet>>>,
    /// Ce mot ne contient rien de dessinable.
    empty: bool,
}

/// Choix des mots et de leur moment.
#[derive(Default)]
pub(crate) struct Words {
    /// Texte et réglages dont la liste est tirée.
    source: (String, bool, String),
    list: Vec<String>,
    index: Option<usize>,
    now: Option<Shown>,
    next: Option<Next>,
    /// Attente avant le prochain mot, en apparition occasionnelle.
    rest: f32,
    lows: Option<u32>,
    turn: usize,
    number: usize,
    dice: u32,
    deal: Deal,
    time: f64,
    spot: Option<(u64, u64, [f32; 2], bool, bool)>,
    /// Photo réduite devant le mot : milieu et taille, puis leur vitesse.
    card: Option<[[f32; 4]; 2]>,
    /// Dernier mot passé derrière elle : son décor reste en place entre deux mots.
    behind: Option<Lettering>,
}

/// Mots séparés par des virgules, des points-virgules ou des retours à la ligne.
pub fn parse(raw: &str) -> Vec<String> {
    raw.split([',', ';', '\n']).map(str::trim).filter(|w| !w.is_empty()).take(200).map(Into::into).collect()
}

/// Titre sans ce qui l'encombre : « Titre (feat. X) [Remix] » devient « Titre ».
fn short(title: &str) -> &str {
    let cut = title.find(['(', '[']).filter(|i| *i > 1).unwrap_or(title.len());
    title[..cut].trim()
}

/// Largeur et hauteur que peut prendre un mot, en parts de l'écran.
const ROOM: [f32; 2] = [0.84, 0.44];

/// La même, derrière une photo : le mot est plus grand, sa lueur garde de la place au bord.
const BEHIND: [f32; 2] = [0.90, 0.40];
/// Hauteur d'une photo posée devant un mot, en parts de l'écran.
const CARD: f32 = 0.66;
/// Photo plein écran : milieu et taille.
const FULL: [f32; 4] = [0.5, 0.5, 1.0, 1.0];

/// Secondes que met un mot à s'effacer.
const LEAVE: f32 = 0.45;

impl Words {
    fn roll(&mut self) -> f32 {
        // Tirage de Weyl puis mélange : simple, et jamais deux fois la même suite proche.
        self.dice = self.dice.wrapping_add(0x9e37_79b9);
        let mut h = self.dice;
        h = (h ^ (h >> 16)).wrapping_mul(0x85eb_ca6b);
        h = (h ^ (h >> 13)).wrapping_mul(0xc2b2_ae35);
        ((h ^ (h >> 16)) >> 8) as f32 / (1u32 << 24) as f32
    }

    fn pick(&mut self, count: usize) -> usize {
        ((self.roll() * count as f32) as usize).min(count.saturating_sub(1))
    }

    /// Relit la liste si le texte a changé. Sans texte : le titre et l'artiste du morceau.
    fn list(&mut self, s: &Settings, f: &Frame<'_>) {
        let own = s.text.words.trim();
        let song = if own.is_empty() { format!("{}\n{}", short(f.title), f.artist) } else { String::new() };
        if self.source.0 == own && self.source.1 == s.text.caps && self.source.2 == song {
            return;
        }
        let mut list =
            if own.is_empty() { song.lines().map(|l| l.trim().into()).collect() } else { parse(own) };
        list.retain(|w: &String| !w.is_empty());
        if s.text.caps {
            for w in &mut list {
                *w = w.to_uppercase();
            }
        }
        self.source = (own.into(), s.text.caps, song);
        self.list = list;
        (self.index, self.next) = (None, None);
        // Le mot à l'écran n'est plus dans la liste : il laisse la place dès que le suivant est prêt.
        if let Some(n) = &mut self.now
            && !self.list.contains(&n.word)
        {
            n.stay = 0;
        }
    }

    /// Choisit le mot, l'effet et la police suivants, et prépare les lettres à part.
    fn plan(&mut self, s: &Settings) {
        let effect = match s.style {
            0 => {
                let mut ticked: Vec<usize> = (0..EFFECTS.len()).filter(|e| has(s.among, e + 1)).collect();
                if ticked.is_empty() {
                    ticked = (0..EFFECTS.len()).collect();
                }
                match self.next.as_ref().filter(|n| ticked.contains(&n.effect)) {
                    // Déjà choisi, il attend son tour.
                    Some(n) => n.effect,
                    // Jamais deux fois de suite le même.
                    None => {
                        let old = self.now.as_ref().map(|n| n.effect);
                        self.deal.draw(&ticked, old.as_slice()).unwrap_or(0)
                    }
                }
            }
            v => (v - 1).min(EFFECTS.len() - 1),
        };
        let font = s.text.font.unwrap_or(EFFECTS[effect].font).min(FONTS.len() - 1);
        if let Some(n) = &self.next
            && n.effect == effect
            && n.font == s.text.font.map_or(EFFECTS[n.effect].font, |f| f.min(FONTS.len() - 1))
        {
            return;
        }
        if self.list.is_empty() {
            self.next = None;
            return;
        }
        let count = self.list.len();
        let index = match self.index {
            _ if s.text.shuffle && count > 1 => {
                let k = self.pick(count - usize::from(self.index.is_some()));
                k + usize::from(self.index.is_some_and(|o| k >= o))
            }
            Some(i) => (i + 1) % count,
            None => 0,
        };
        let word = self.list[index.min(count - 1)].clone();
        let Effect { scramble, line, .. } = EFFECTS[effect];
        let same = self.now.as_ref().filter(|n| {
            n.word == word
                && n.font == font
                && (n.sheet.extras > 0) == scramble
                && (EFFECTS[n.effect].line == line || n.sheet.lines == 1)
        });
        let mut next = Next {
            word,
            index,
            effect,
            font,
            sheet: same.map(|n| n.sheet.clone()),
            coming: None,
            empty: false,
        };
        if next.sheet.is_none() {
            let (tx, rx) = channel();
            let text = next.word.clone();
            std::thread::spawn(move || {
                let _ = tx.send(glyphs::build(&text, font, if line { 1 } else { 3 }, scramble));
            });
            next.coming = Some(rx);
        }
        self.next = Some(next);
    }

    /// Shaders dont le mot suivant aura besoin.
    pub fn warm(&self, usage: Use) -> Option<Key> {
        self.next.as_ref().map(|n| usage.key(n.effect))
    }

    /// Avance d'une image. `turn` : rang de l'image du diaporama, s'il est à l'écran.
    pub fn step(
        &mut self,
        s: &Settings,
        f: &Frame<'_>,
        turn: Option<usize>,
        usage: Use,
    ) -> Option<Lettering> {
        self.list(s, f);
        self.plan(s);
        self.time += f64::from(f.dt * s.speed);
        let lows = f.sound.low_count;
        let struck = lows != self.lows.unwrap_or(lows);
        self.lows = Some(lows);
        let turned = turn.is_some_and(|t| t != self.turn);
        self.turn = turn.unwrap_or(0);
        let mut ready = false;
        if let Some(n) = &mut self.next {
            match n.coming.as_ref().map(Receiver::try_recv) {
                Some(Ok(sheet)) => {
                    (n.empty, n.sheet, n.coming) = (sheet.is_none(), sheet.map(Arc::new), None);
                }
                Some(Err(TryRecvError::Disconnected)) => (n.empty, n.coming) = (true, None),
                _ => {}
            }
            ready = n.sheet.is_some() && gpu::is_ready(usage.key(n.effect));
        }
        // Un mot sans rien à dessiner laisse sa place au suivant.
        if self.next.as_ref().is_some_and(|n| n.empty) {
            self.index = self.next.take().map(|n| n.index);
        }
        let always = s.text.always;
        self.rest = (self.rest - f.dt).max(0.0);
        let every = s.text.every.max(1);
        let changes = self.list.len() > 1 || s.style == 0;
        let enter;
        match &mut self.now {
            Some(n) => {
                n.age += f.dt;
                n.beats += u32::from(struck);
                // Les réglages viennent de changer : le nouvel aspect s'applique tout de suite.
                let stale = (s.style != 0 && n.effect != (s.style - 1).min(EFFECTS.len() - 1))
                    || s.text.font.is_some_and(|w| w != n.font)
                    || n.stay == 0;
                enter = stale
                    || if always {
                        match turn {
                            Some(_) => turned || n.leaving.is_some(),
                            None => changes && struck && n.beats >= every && n.age > 0.35,
                        }
                    } else {
                        false
                    };
                if !always && n.leaving.is_none() && (turned || n.beats >= n.stay || n.age > 12.0) {
                    n.leaving = Some(0.0);
                }
                if enter && !ready && turned {
                    // Le suivant n'est pas prêt : celui-ci s'en va, l'autre entrera dès qu'il le sera.
                    n.leaving = Some(0.0);
                }
                if let Some(t) = &mut n.leaving {
                    *t += f.dt;
                    if *t > LEAVE {
                        self.now = None;
                        self.rest = if always { 0.0 } else { 2.0 + self.roll() * 9.0 };
                    }
                }
            }
            // En apparition occasionnelle, un mot n'entre que sur une basse.
            None if self.number == 0 || always => enter = true,
            None => enter = !f.held && self.rest <= 0.0 && (struck || !f.playing),
        }
        if enter
            && ready
            && let Some(n) = self.next.take()
            && let Some(sheet) = n.sheet
        {
            self.index = Some(n.index);
            self.number += 1;
            let seed = self.roll();
            let stay = 6 + (self.roll() * 9.0) as u32;
            self.now = Some(Shown {
                word: n.word,
                effect: n.effect,
                font: n.font,
                sheet,
                age: 0.0,
                leaving: None,
                beats: 0,
                seed,
                number: self.number,
                stay,
            });
            self.spot = None;
            // Le suivant se prépare aussitôt.
            self.plan(s);
        }
        let n = self.now.as_ref()?;
        let k = f.sound;
        let mut glyphs = [[[0.0; 4]; 2]; MOST + EXTRAS];
        for (to, g) in glyphs.iter_mut().zip(&n.sheet.glyphs) {
            *to = [g.at, g.source];
        }
        let shown = (1.0 - n.leaving.unwrap_or(0.0) / LEAVE).clamp(0.0, 1.0);
        // Les deux rayons les plus graves : la voix n'y descend pas.
        let level = k.level2[0].max(k.level2[1]).clamp(0.0, 1.0);
        Some(Lettering {
            effect: n.effect,
            sheet: n.sheet.clone(),
            table: Table {
                size: [
                    (n.sheet.glyphs.len() - n.sheet.extras) as f32,
                    n.sheet.extras as f32,
                    n.sheet.width,
                    n.sheet.height,
                ],
                place: [0.5, 0.5, 0.1, shown],
                life: [n.age.min(600.0), n.seed, (n.number % 1024) as f32, n.sheet.lines as f32],
                low: [(k.low_count % 1024) as f32, k.low_since.min(60.0), k.low_force, level],
                mode: [usage as u8 as f32, 0.0, s.force, (n.beats % 1024) as f32],
                card: [0.0; 4],
                rows: n.sheet.rows,
                glyphs,
            },
            time: (self.time % 3600.0) as f32,
            colors: s.colors,
            at: [0.5, 0.5],
            room: ROOM,
            scale: s.text.size,
            card: None,
        })
    }

    /// Place le mot à l'écran.
    pub fn on_screen(&self, l: &mut Lettering, s: &Settings) {
        l.table.mode[1] = if s.invert { 2.0 } else { 0.0 };
        let wander = if s.text.always { 0.0 } else { l.table.life[1] };
        l.at[1] = match s.text.place {
            TextPlace::Top => 0.24,
            TextPlace::Middle => 0.5,
            TextPlace::Bottom => 0.76,
            TextPlace::Auto if wander > 0.0 => [0.5, 0.30, 0.70][(wander * 2.99) as usize],
            TextPlace::Auto => 0.5,
        };
    }

    /// Pose le mot dans une photo affichée sur un écran de proportions `ratio`, à un endroit où le sujet
    /// le cache en partie sans l'effacer.
    pub fn in_photo(&mut self, l: &mut Lettering, s: &Settings, photo: &Photo, ratio: f32) {
        let a = photo.aspect();
        // Une photo en hauteur est montrée en entier ; les autres remplissent l'écran.
        let tall = a < ratio * 0.62;
        let seen = if tall { [0.94, 0.94] } else { [(ratio / a).min(1.0) * 0.9, (a / ratio).min(1.0) * 0.9] };
        l.room = [seen[0] * 0.92, seen[1] * 0.46];
        let key = (photo.id, l.sheet.id);
        let known = self.spot.filter(|k| (k.0, k.1) == key && k.4 == s.text.behind);
        let (at, behind) = known.map_or_else(|| spot(l, s, photo, seen), |k| (k.2, k.3));
        self.spot = Some((key.0, key.1, at, behind, s.text.behind));
        l.at = at;
        l.table.mode[1] = f32::from(behind) + if s.invert { 2.0 } else { 0.0 };
    }

    /// Glisse le mot derrière la photo, qui rétrécit pour le laisser dépasser. Entre deux mots, `l` est
    /// vide et la photo garde sa place. Rend ce qu'il faut dessiner sous elle.
    pub fn behind_photo(
        &mut self,
        l: Option<Lettering>,
        s: &Settings,
        photo: &Photo,
        ratio: f32,
        dt: f32,
    ) -> Option<Lettering> {
        let mut l = l.or_else(|| self.last_behind())?;
        l.room = BEHIND;
        let em = l.em(ratio);
        let (wide, tall) = (l.table.size[2] * em / ratio, l.table.size[3] * em);
        let aspect = photo.aspect().clamp(0.62, ratio * 0.98) / ratio;
        // La photo entière, aussi haute que possible sans toucher les bords.
        let mut high = CARD.min(0.86 / aspect);
        // Le mot dépasse d'un peu plus des deux tiers ; l'ensemble est centré.
        let out = 0.70 * tall;
        let sides = (0.55 * wide / aspect).min(high);
        let above = match s.text.place {
            TextPlace::Top => 1.0,
            TextPlace::Bottom => -1.0,
            // De chaque côté : la photo laisse voir le début et la fin du mot, s'il est assez long.
            TextPlace::Middle if sides > 0.36 => 0.0,
            TextPlace::Auto if sides > 0.44 && l.table.life[1] > 0.66 => 0.0,
            TextPlace::Auto if l.table.life[1] < 0.30 => -1.0,
            _ => 1.0,
        };
        if above == 0.0 {
            high = sides;
        }
        let margin = ((1.0 - high - out) * 0.5).max(0.03);
        let middle = 0.5 + above * (0.5 - margin - high * 0.5);
        let card = self.frame([0.5, middle, high * aspect, high], dt);
        // Le mot monte de derrière la photo, dépasse un peu, puis se pose ; il y redescend en partant.
        let x = ((l.table.life[0] - 0.08) / 0.62).clamp(0.0, 1.0) - 1.0;
        let hide = -(2.3 * x.powi(3) + 1.3 * x * x) + (1.0 - l.table.place[3]).powi(2);
        let rest = 0.5 - above * (0.5 - margin - tall * 0.5);
        let moved = card[1] + card[3] * 0.5 - middle;
        l.at = [0.5, rest + above * hide * (out + 0.02) + moved];
        Some(self.hide(l, card))
    }

    /// La photo reprend tout l'écran, sans à-coup. Rend de quoi la dessiner tant qu'elle grandit.
    pub fn unframe(&mut self, dt: f32) -> Option<Lettering> {
        let l = self.last_behind()?;
        let card = self.frame(FULL, dt);
        if card[2] > 0.997 && card[3] > 0.997 {
            (self.card, self.behind) = (None, None);
            return None;
        }
        Some(self.hide(l, card))
    }

    /// Le dernier mot passé derrière la photo, effacé.
    pub fn last_behind(&self) -> Option<Lettering> {
        let mut l = self.behind.clone()?;
        l.table.place[3] = 0.0;
        Some(l)
    }

    fn hide(&mut self, mut l: Lettering, card: [f32; 4]) -> Lettering {
        l.table.mode[0] = Use::Back as u8 as f32;
        l.card = Some(card);
        self.behind = Some(l.clone());
        l
    }

    /// Rapproche la photo de sa place `aim`, milieu et taille, comme au bout d'un ressort amorti. Rend
    /// son coin et sa taille.
    fn frame(&mut self, aim: [f32; 4], dt: f32) -> [f32; 4] {
        const PULL: f32 = 5.5;
        let [mut at, mut speed] = self.card.unwrap_or([FULL, [0.0; 4]]);
        let dt = dt.clamp(0.0, 0.05);
        for i in 0..4 {
            speed[i] += (PULL * PULL * (aim[i] - at[i]) - 2.0 * PULL * speed[i]) * dt;
            at[i] += speed[i] * dt;
        }
        self.card = Some([at, speed]);
        [at[0] - at[2] * 0.5, at[1] - at[3] * 0.5, at[2], at[3]]
    }
}

/// Part du mot cachée par le sujet, posé à `at`.
fn hidden(l: &Lettering, photo: &Photo, at: [f32; 2]) -> f32 {
    let (f, t, em) = (&photo.field, &l.table, l.em(photo.aspect()));
    let half = [t.size[2] * 0.5, t.size[3] * 0.5];
    let (mut count, mut inside) = (0, 0);
    for i in 0..40 {
        for j in 0..7 {
            let p = [(i as f32 / 39.0 * 2.0 - 1.0) * half[0], (j as f32 / 6.0 * 2.0 - 1.0) * half[1]];
            let uv = [at[0] + p[0] * em / photo.aspect(), at[1] + p[1] * em];
            if uv.iter().any(|v| !(0.0..1.0).contains(v)) {
                continue;
            }
            let [x, y] = [0, 1].map(|k| ((uv[k] * f.size[k] as f32) as usize).min(f.size[k] as usize - 1));
            count += 1;
            inside += usize::from(f.data[y * f.size[0] as usize + x][0] < 0.0);
        }
    }
    inside as f32 / count.max(1) as f32
}

/// Meilleur endroit d'une photo pour un mot, et s'il passe derrière le sujet.
fn spot(l: &Lettering, s: &Settings, photo: &Photo, seen: [f32; 2]) -> ([f32; 2], bool) {
    let room = (seen[1] * 0.5 - l.table.size[3] * l.em(photo.aspect()) * 0.6).max(0.0);
    let height = |k: f32| [0.5, 0.5 + room * k];
    let subject = photo.field.length > 0.0;
    let wanted = match s.text.place {
        TextPlace::Top => vec![-0.75],
        TextPlace::Middle => vec![0.0],
        TextPlace::Bottom => vec![0.75],
        TextPlace::Auto if !subject => {
            return (height([-0.1, -0.55, 0.5][(l.table.life[1] * 2.99) as usize]), false);
        }
        TextPlace::Auto => vec![-0.95, -0.7, -0.45, -0.2, 0.1, 0.4, 0.7],
    };
    // Derrière : à demi caché, comme une enseigne dans le dos du personnage. Devant : là où il gêne le
    // moins. Le haut de l'image est préféré, à qualité égale.
    let cost = |behind: bool, k: f32| {
        let h = hidden(l, photo, height(k));
        (if behind { (h - 0.32).abs() } else { h } + 0.04 * (k + 1.0), h)
    };
    let best = |behind: bool| {
        let all = wanted.iter().map(|k| (cost(behind, *k), *k));
        all.min_by(|a, b| a.0.0.total_cmp(&b.0.0)).unwrap_or(((0.0, 0.0), 0.0))
    };
    let ((_, h), k) = best(s.text.behind && subject);
    // Un visage en gros plan cacherait tout : le mot passe alors devant.
    if s.text.behind && subject && h < 0.62 { (height(k), true) } else { (height(best(false).1), false) }
}

impl Lettering {
    /// Hauteur d'un cadratin, en hauteurs d'image, pour une image de proportions `ratio`.
    fn em(&self, ratio: f32) -> f32 {
        let [_, _, width, height] = self.table.size;
        let most = (self.room[0] * ratio / width.max(0.5)).min(self.room[1] / height.max(0.4));
        most * self.scale.clamp(0.3, 1.6) * EFFECTS[self.effect].fill
    }

    /// Donne aux réglages communs le temps et les couleurs du mot.
    pub fn dress(&self, u: &mut gpu::Uniforms) {
        u.time = self.time;
        if let Some([a, b]) = self.colors {
            (u.accent, u.second) = (gpu::rgba(a), gpu::rgba(b));
        }
    }

    /// Données à envoyer, et partie de l'image touchée (coins haut gauche et bas droit, de 0 à 1).
    pub fn placed(&self, ratio: f32) -> (Table, [f32; 4]) {
        let (mut t, at, em) = (self.table, self.at, self.em(ratio));
        let [_, _, width, height] = t.size;
        (t.place[0], t.place[1], t.place[2]) = (at[0], at[1], em);
        t.card = self.card.unwrap_or_default();
        let reach = EFFECTS[self.effect].reach;
        let half = [(width * 0.5 * 1.15 + reach) * em / ratio, (height * 0.5 * 1.15 + reach) * em];
        let area = std::array::from_fn(|i| {
            let (k, sign) = (i % 2, if i < 2 { -1.0 } else { 1.0 });
            (at[k] + sign * half[k]).clamp(0.0, 1.0)
        });
        (t, area)
    }
}

/// L'animation « Texte » : les mots sur leur propre décor.
#[derive(Default)]
pub struct TextVisual {
    words: Words,
}

impl Visualizer for TextVisual {
    fn info(&self) -> Info {
        Info {
            family: crate::Family::Words,
            id: "texte",
            name: "Texte",
            description: "Vos mots, frappés par les basses",
            animated: true,
            drawn: false,
        }
    }

    fn variants(&self) -> &'static [&'static str] {
        &STYLES
    }

    fn varies(&self) -> bool {
        true
    }

    fn shader(&mut self, f: &Frame<'_>) -> Option<Shader> {
        let mut s = f.options.text.clone();
        (s.style, s.force, s.speed) = (f.look.variant, f.look.intensity, 1.0);
        s.among = f.look.among;
        // Seule à l'écran, l'animation n'attend pas : ses mots sont toujours là.
        (s.colors, s.text.always, s.invert) = (None, true, false);
        let words = self.words.step(&s, f, None, Use::Scene);
        let effect =
            words.as_ref().map_or_else(|| self.words.next.as_ref().map_or(0, |n| n.effect), |l| l.effect);
        let p = &f.palette;
        let back = crate::mix(p.background, Color32::BLACK, 0.55);
        let mut shader = gpu::shader(Kind::Text, f, [p.accent, p.secondary, back]);
        shader.key = Use::Scene.key(effect);
        shader.next = self.words.warm(Use::Scene);
        shader.words = words.map(|mut l| {
            self.words.on_screen(&mut l, &s);
            Box::new(l)
        });
        Some(shader)
    }

    fn rest(&mut self) {
        self.words = Words::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::bench;
    use crate::{Look, Options};
    use m36_analyse::SoundFrame;

    /// Fait vivre les mots : 60 images par seconde, une basse toutes les demi-secondes, une image de
    /// diaporama toutes les `turns` secondes. Rend le mot et son numéro à chaque image.
    fn live(s: &Settings, secs: f32, turns: Option<f32>, usage: Use) -> Vec<Option<(String, usize)>> {
        let (mut words, options) = (Words::default(), Options::default());
        let look = Look { variant: 0, intensity: 1.0, from_image: false, ..Default::default() };
        let mut seen = Vec::new();
        let mut i = 0;
        while (i as f32) < secs * 60.0 {
            let t = i as f32 / 60.0;
            let mut sound = SoundFrame::default();
            (sound.low_count, sound.low_since, sound.low_force) = ((t * 2.0) as u32, t % 0.5, 0.8);
            let f = bench::frame(f64::from(t), &sound, &options, look, 0);
            (0..EFFECTS.len()).for_each(|k| gpu::tests::mark_ready(usage.key(k)));
            let turn = turns.map(|every| (t / every) as usize + 1);
            words.step(s, &f, turn, usage);
            // Les lettres se préparent à part : le temps de l'essai les attend.
            if words.next.as_ref().is_some_and(|n| n.coming.is_some()) {
                let n = words.next.as_mut().unwrap();
                let sheet = n.coming.take().unwrap().recv().unwrap();
                (n.empty, n.sheet) = (sheet.is_none(), sheet.map(Arc::new));
            }
            seen.push(words.now.as_ref().filter(|n| n.leaving.is_none()).map(|n| (n.word.clone(), n.number)));
            i += 1;
        }
        seen
    }

    fn settings(words: &str) -> Settings {
        let mut s = Settings { style: 1, force: 1.0, speed: 1.0, ..Default::default() };
        (s.text.words, s.text.every) = (words.into(), 4);
        s
    }

    /// Les mots montrés l'un après l'autre.
    fn order(seen: &[Option<(String, usize)>]) -> Vec<&str> {
        let mut all: Vec<&(String, usize)> = seen.iter().flatten().collect();
        all.dedup_by_key(|w| w.1);
        all.iter().map(|w| w.0.as_str()).collect()
    }

    #[test]
    fn lists_are_read_and_titles_shortened() {
        assert_eq!(parse(" un, deux ;trois\n\n, quatre mots "), ["un", "deux", "trois", "quatre mots"]);
        assert_eq!(short("Nuit claire (feat. Lune) [Remix]"), "Nuit claire");
        assert_eq!(short("(Intro)"), "(Intro)");
    }

    #[test]
    fn words_follow_each_other_on_the_bass() {
        let seen = live(&settings("un,deux,trois"), 11.0, None, Use::Over);
        assert_eq!(order(&seen), ["UN", "DEUX", "TROIS", "UN", "DEUX", "TROIS"]);
        // Toujours un mot à l'écran, et il change tout juste sur une basse.
        assert!(seen[30..].iter().all(Option::is_some));
        for i in 30..seen.len() {
            assert!(seen[i] == seen[i - 1] || i % 30 <= 1, "image {i}");
        }
        // Un seul mot reste en place.
        assert_eq!(order(&live(&settings("seul"), 11.0, None, Use::Over)), ["SEUL"]);
    }

    #[test]
    fn a_slideshow_gives_one_word_to_each_picture() {
        let seen = live(&settings("un,deux"), 10.0, Some(2.5), Use::Photo);
        assert_eq!(order(&seen), ["UN", "DEUX", "UN", "DEUX"]);
        // Un seul mot : il revient à chaque image.
        assert_eq!(order(&live(&settings("seul"), 10.0, Some(2.5), Use::Photo)).len(), 4);
    }

    #[test]
    fn at_random_words_come_and_go_and_never_repeat() {
        let mut s = settings("a1,b2,c3,d4");
        s.text.shuffle = true;
        let seen = live(&s, 120.0, None, Use::Over);
        let all = order(&seen);
        assert!(all.len() > 40 && all.windows(2).all(|w| w[0] != w[1]), "{all:?}");
        assert!(all.chunks(4).any(|c| c != ["A1", "B2", "C3", "D4"]));
        for turns in [None, Some(6.0)] {
            s.text.always = false;
            let seen = live(&s, 120.0, turns, Use::Over);
            let shown = seen.iter().flatten().count() as f32 / seen.len() as f32;
            assert!((0.2..0.8).contains(&shown), "à l'écran {shown:.2} du temps");
        }
    }

    #[test]
    fn styles_and_shelves_agree() {
        let mut all: Vec<usize> = SHELVES.iter().flat_map(|s| s.1).copied().collect();
        all.sort_unstable();
        assert_eq!(all, (1..STYLES.len()).collect::<Vec<_>>());
        assert!(EFFECTS.iter().all(|e| e.font < FONTS.len() && e.reach > 0.0));
        // « Automatique » ne reprend jamais deux fois de suite le même effet.
        let mut s = settings("un,deux");
        s.style = 0;
        assert!(live(&s, 20.0, None, Use::Over).iter().flatten().count() > 0);
    }

    #[test]
    fn a_word_shows_from_behind_a_smaller_photo() {
        let photo = crate::photo::tests::standing();
        for (text, ratio) in [("OK", 1.6), ("MINUIT", 1.78), ("LES HEURES CLAIRES", 2.39)] {
            for place in [TextPlace::Auto, TextPlace::Top, TextPlace::Middle, TextPlace::Bottom] {
                for luck in [0.1, 0.5, 0.9] {
                    let mut s = settings(text);
                    s.text.place = place;
                    let sheet = Arc::new(glyphs::build(text, 0, 3, false).unwrap());
                    let mut l = Lettering {
                        effect: 8,
                        table: Table {
                            size: [text.len() as f32, 0.0, sheet.width, sheet.height],
                            ..Zeroable::zeroed()
                        },
                        sheet,
                        time: 0.0,
                        colors: None,
                        at: [0.5; 2],
                        room: ROOM,
                        scale: 1.0,
                        card: None,
                    };
                    (l.table.life, l.table.place[3]) = ([5.0, luck, 1.0, 1.0], 1.0);
                    let mut words = Words::default();
                    let first = words.behind_photo(Some(l.clone()), &s, &photo, ratio, 0.016).unwrap();
                    let start = first.card.unwrap();
                    assert!(start[2] > 0.9, "la photo part du plein écran : {start:?}");
                    let end = (0..200)
                        .fold(None, |_, _| words.behind_photo(Some(l.clone()), &s, &photo, ratio, 0.016));
                    let end = end.unwrap();
                    let [x, y, w, h] = end.card.unwrap();
                    assert!(x > 0.0 && y > 0.0 && x + w < 1.0 && y + h < 1.0, "photo hors de l'écran");
                    assert!((0.34..0.70).contains(&h), "{h}");
                    // Part du mot que la photo ne cache pas.
                    let em = end.em(ratio);
                    let (wide, tall) = (end.table.size[2] * em / ratio, end.table.size[3] * em);
                    let across = (w / wide).min(1.0);
                    let (top, bottom) = (end.at[1] - tall * 0.5, end.at[1] + tall * 0.5);
                    assert!(top > 0.0 && bottom < 1.0, "mot hors de l'écran : {top:.2} à {bottom:.2}");
                    let down = bottom.min(y + h) - top.max(y);
                    let seen = 1.0 - across * (down / tall).clamp(0.0, 1.0);
                    assert!(seen > 0.30, "{text} {place:?} {luck} : {seen:.2} visible");
                    // Sans mot, elle reprend tout l'écran puis se rend.
                    let steps = (0..400).take_while(|_| words.unframe(0.016).is_some()).count();
                    assert!((10..300).contains(&steps), "{steps}");
                }
            }
        }
    }

    #[test]
    fn a_word_stays_readable_beside_the_subject() {
        // Personnage debout au milieu, sur toute la hauteur.
        let photo = crate::photo::tests::standing();
        let s = settings("minuit");
        let sheet = Arc::new(glyphs::build("MINUIT", 0, 3, false).unwrap());
        let mut words = Words::default();
        let mut l = Lettering {
            effect: 0,
            card: None,
            table: Table { size: [6.0, 0.0, sheet.width, sheet.height], ..Zeroable::zeroed() },
            sheet,
            time: 0.0,
            colors: None,
            at: [0.5; 2],
            room: ROOM,
            scale: 1.0,
        };
        words.in_photo(&mut l, &s, &photo, 16.0 / 9.0);
        let part = hidden(&l, &photo, l.at);
        assert!(l.table.mode[1] > 0.5 && part > 0.02 && part < 0.55, "caché à {part:.2}");
        assert!((0.1..0.9).contains(&l.at[0]) && (0.1..0.9).contains(&l.at[1]));
    }
}
