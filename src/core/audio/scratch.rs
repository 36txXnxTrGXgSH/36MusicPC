//! Scratch : le disque de la platine 0 suit la main, la musique suit le disque.
//!
//! Le moteur prête une bande où s'écrivent les dernières secondes entendues. Le diamant y avance,
//! recule ou s'arrête à la vitesse du disque, comme sur une vraie platine. Rien n'est alloué ni
//! libéré dans le rappel audio : la bande arrive et repart par `Scratch::slot`.

use super::dsp::AtomicF32;
use parking_lot::Mutex;
use rtrb::Consumer;
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Durée gardée derrière le diamant.
const KEPT: usize = 10;
/// Un tour de disque à 33 tours ⅓, en secondes.
pub const TURN: f32 = 1.8;
/// Vivacité avec laquelle le disque rejoint la main.
const GRIP: f32 = TAU * 18.0;
/// Trames calculées entre deux lectures des commandes.
const STEP: usize = 64;

/// Jeu du fader pendant que la main tient le disque.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Style {
    /// Fader ouvert : seul l'utilisateur coupe le son.
    #[default]
    Free,
    /// Le fader se ferme à chaque changement de sens.
    Chirp,
    /// Le fader hache le son au rythme du morceau.
    Transform,
    /// Un clic de fader coupe chaque geste en deux.
    Flare,
}

impl Style {
    pub const ALL: [Self; 4] = [Self::Free, Self::Chirp, Self::Transform, Self::Flare];

    pub fn label(self) -> &'static str {
        match self {
            Self::Free => "Libre",
            Self::Chirp => "Chirp",
            Self::Transform => "Transform",
            Self::Flare => "Flare",
        }
    }
}

/// Les dernières secondes entendues.
#[derive(Debug)]
pub struct Tape {
    frames: Vec<[f32; 2]>,
    /// Trames gardées avant `taken`.
    len: usize,
}

impl Tape {
    pub fn new(rate: u32) -> Box<Self> {
        Box::new(Self { frames: vec![[0.0; 2]; rate as usize * KEPT], len: 0 })
    }

    fn push(&mut self, at: u64, f: [f32; 2]) {
        let n = self.frames.len();
        self.frames[(at % n as u64) as usize] = f;
        self.len = (self.len + 1).min(n);
    }

    fn get(&self, at: i64, taken: u64) -> [f32; 2] {
        let back = taken as i64 - at;
        if back < 1 || back > self.len as i64 {
            return [0.0; 2];
        }
        self.frames[(at as u64 % self.frames.len() as u64) as usize]
    }

    /// Valeur entre deux trames : courbe d'Hermite sur quatre points.
    fn read(&self, pos: f64, taken: u64) -> [f32; 2] {
        let whole = pos.floor();
        let (i, t) = (whole as i64, (pos - whole) as f32);
        if t == 0.0 {
            return self.get(i, taken);
        }
        let [a, b, c, d] = [-1, 0, 1, 2].map(|k| self.get(i + k, taken));
        std::array::from_fn(|k| {
            let slope = (c[k] - a[k]) * 0.5;
            let bend = a[k] - 2.5 * b[k] + 2.0 * c[k] - 0.5 * d[k];
            let end = (d[k] - a[k]) * 0.5 + (b[k] - c[k]) * 1.5;
            ((end * t + bend) * t + slope) * t + b[k]
        })
    }

    /// Lecture à la vitesse `v` : au-delà de 1, moyenne du chemin parcouru, contre le repliement.
    fn sweep(&self, pos: f64, v: f64, taken: u64) -> [f32; 2] {
        let n = (v.abs().ceil() as usize).clamp(1, 8);
        let mut sum = [0f32; 2];
        for k in 0..n {
            let f = self.read(pos + v * k as f64 / n as f64, taken);
            sum = [sum[0] + f[0], sum[1] + f[1]];
        }
        sum.map(|s| s / n as f32)
    }
}

/// Commandes de l'interface et état du disque.
#[derive(Debug, Default)]
pub struct Scratch {
    /// Demandé par le moteur : la bande doit être en place.
    pub on: AtomicBool,
    /// La main tient le disque.
    pub held: AtomicBool,
    /// Compte les prises en main.
    grab: AtomicU32,
    /// Déplacement du disque depuis la prise en main, en secondes de musique.
    hand: AtomicF32,
    /// Fader fermé par l'utilisateur.
    pub cut: AtomicBool,
    style: AtomicU32,
    /// Coupures par seconde du style Transform.
    pub pulse: AtomicF32,
    /// Vitesse réelle du disque : 1 = lecture normale, négatif = marche arrière.
    pub speed: AtomicF32,
    /// Ouverture du fader, de 0 à 1.
    pub fader: AtomicF32,
    /// Trames que le disque doit encore rejouer avant de rattraper le tampon.
    pub lag: AtomicU32,
    /// Vrai si la main peut jouer.
    pub ready: AtomicBool,
    /// Bande prêtée par le moteur, ou rendue par le mélangeur.
    pub slot: Mutex<Option<Box<Tape>>>,
}

impl Scratch {
    pub fn hold(&self) {
        self.hand.set(0.0);
        self.grab.fetch_add(1, Ordering::Release);
        self.held.store(true, Ordering::Release);
    }

    /// Place le disque : `secs` depuis la prise en main.
    pub fn turn(&self, secs: f32) {
        self.hand.set(secs);
    }

    pub fn release(&self) {
        self.held.store(false, Ordering::Release);
    }

    pub fn set_style(&self, style: Style) {
        self.style.store(style as u32, Ordering::Relaxed);
    }

    fn style(&self) -> Style {
        let i = self.style.load(Ordering::Relaxed) as usize;
        Style::ALL.get(i).copied().unwrap_or_default()
    }

    /// Le disque bouge sous la main : la sortie doit rester ouverte.
    pub fn active(&self) -> bool {
        self.held.load(Ordering::Relaxed) || self.on.load(Ordering::Relaxed) && self.speed.get().abs() > 0.001
    }
}

/// Trames à lire et position : ce que le disque partage avec la platine.
pub struct Feed<'a> {
    pub ring: &'a mut Consumer<f32>,
    /// Trames sorties du tampon depuis le début du flux.
    pub taken: &'a mut u64,
    pub playing: bool,
    pub until: u64,
    pub rate: u32,
}

/// Le disque, son diamant et le fader.
pub struct Platter {
    tape: Box<Tape>,
    /// Place du diamant, en trames depuis le début du flux.
    pos: f64,
    speed: f64,
    until: u64,
    grab: u32,
    anchor: f64,
    /// Main lissée : place actuelle, place voulue, pas par trame.
    hand: [f64; 3],
    since: usize,
    fader: f32,
    /// Élan du geste en cours, sens, et clic déjà donné.
    peak: f32,
    way: f32,
    click: usize,
    clicked: bool,
    beat: f32,
    /// Raccord après un saut : ce qui manque, et la dernière trame jouée.
    gap: [f32; 2],
    last: [f32; 2],
    jumped: bool,
}

impl Platter {
    pub fn new(tape: Box<Tape>, taken: u64, until: u64, speed: f32, grab: u32) -> Self {
        Self {
            tape,
            pos: taken as f64,
            speed: f64::from(speed),
            until,
            grab,
            anchor: taken as f64,
            hand: [0.0; 3],
            since: 0,
            fader: 1.0,
            peak: 0.0,
            way: 1.0,
            click: 0,
            clicked: false,
            beat: 0.0,
            gap: [0.0; 2],
            last: [0.0; 2],
            jumped: false,
        }
    }

    pub fn into_tape(self) -> Box<Tape> {
        let mut tape = self.tape;
        tape.len = 0;
        tape
    }

    pub fn grabs(s: &Scratch) -> u32 {
        s.grab.load(Ordering::Acquire)
    }

    pub fn speed(&self) -> f32 {
        self.speed as f32
    }

    /// Trames entendues depuis le début du flux.
    pub fn heard(&self) -> u64 {
        self.pos.max(0.0) as u64
    }

    /// Un déplacement ou un nouveau titre : la bande repart de zéro.
    pub fn follow(&mut self, f: &mut Feed<'_>) {
        if f.until == self.until {
            return;
        }
        if f.until > *f.taken {
            let n = ((f.until - *f.taken) as usize).min(f.ring.slots() / 2);
            if let Ok(chunk) = f.ring.read_chunk(n * 2) {
                chunk.commit_all();
                *f.taken += n as u64;
            }
            if *f.taken < f.until {
                return;
            }
        }
        self.until = f.until;
        self.tape.len = 0;
        self.anchor += *f.taken as f64 - self.pos;
        self.pos = *f.taken as f64;
        self.jumped = true;
    }

    /// Remplit `buf` et renvoie le nombre de trames utiles.
    pub fn spin(&mut self, buf: &mut [f32], s: &Scratch, f: &mut Feed<'_>) -> usize {
        self.follow(f);
        let frames = buf.len() / 2;
        let mut done = 0;
        while done < frames {
            let held = s.held.load(Ordering::Acquire);
            let smooth = self.gap == [0.0; 2] && !self.jumped && self.fader == 1.0;
            if !held && f.playing && self.speed == 1.0 && smooth && self.pos == *f.taken as f64 {
                // Lecture normale : les échantillons passent intacts, la bande en garde copie.
                let n = (frames - done).min(f.ring.slots() / 2);
                let slice = &mut buf[done * 2..(done + n) * 2];
                if n == 0 || f.ring.pop_entire_slice(slice).is_err() {
                    break;
                }
                for x in slice.as_chunks::<2>().0 {
                    self.tape.push(*f.taken, *x);
                    *f.taken += 1;
                    self.last = *x;
                }
                self.pos = *f.taken as f64;
                self.beat = 0.0;
                done += n;
                continue;
            }
            if !held && !f.playing && self.speed == 0.0 {
                // À l'arrêt.
                (self.last, self.gap) = ([0.0; 2], [0.0; 2]);
                break;
            }
            let n = (frames - done).min(STEP);
            self.steer(s, held, f, n);
            for out in buf[done * 2..(done + n) * 2].as_chunks_mut::<2>().0 {
                *out = self.play(s, held, f);
            }
            done += n;
        }
        s.speed.set(self.speed as f32);
        s.fader.set(self.fader);
        done
    }

    /// Lit la main et avance la bande d'autant que le diamant peut courir.
    fn steer(&mut self, s: &Scratch, held: bool, f: &mut Feed<'_>, n: usize) {
        if held {
            let grab = Self::grabs(s);
            if grab != self.grab {
                self.grab = grab;
                self.anchor = self.pos;
                self.hand = [0.0; 3];
                self.since = 0;
                (self.peak, self.clicked, self.beat) = (0.0, false, 0.0);
            }
            // La main n'est lue qu'à chaque image : elle glisse d'une place à l'autre sans marches.
            let wanted = f64::from(s.hand.get()) * f64::from(f.rate);
            if wanted != self.hand[1] {
                let span = self.since.clamp(f.rate as usize / 500, f.rate as usize / 40) as f64;
                self.hand = [self.hand[0], wanted, (wanted - self.hand[0]) / span];
                self.since = 0;
            }
        }
        self.since += n;
        // À vitesse normale, rien d'avance : le retard pris sur le tampon se résorbe tout seul.
        let steady = !held && f.playing && self.speed == 1.0;
        let ahead = if steady { n as f64 } else { (self.speed.max(0.0) + 1.0) * n as f64 * 1.5 + 4.0 };
        // La main peut viser plus loin que ce que l'élan demande.
        let aim = if held { self.anchor + self.hand[1] + 4.0 } else { 0.0 };
        let reach = (self.pos + ahead).max(aim);
        while (*f.taken as f64) < reach {
            let (Ok(l), Ok(r)) = (f.ring.pop(), f.ring.pop()) else { break };
            self.tape.push(*f.taken, [l, r]);
            *f.taken += 1;
        }
    }

    fn play(&mut self, s: &Scratch, held: bool, f: &Feed<'_>) -> [f32; 2] {
        let rate = f64::from(f.rate);
        let (first, end) = (f.taken.saturating_sub(self.tape.len as u64) as f64, *f.taken as f64);
        if held {
            let left = self.hand[1] - self.hand[0];
            self.hand[0] += if left.abs() <= self.hand[2].abs() { left } else { self.hand[2] };
            // Au bout de la bande, le disque glisse sous la main.
            let target = self.anchor + self.hand[0];
            self.anchor += (first - target).max(0.0) + (end - target).min(0.0);
            let w = f64::from(GRIP) / rate;
            self.speed += w * w * (self.anchor + self.hand[0] - self.pos) - 2.0 * w * self.speed;
        } else {
            // Moteur et feutrine : le disque reprend sa vitesse en un cinquième de seconde.
            let goal = if f.playing { 1.0 } else { 0.0 };
            let gap = goal - self.speed;
            let force = (if f.playing { 5.0 } else { 2.6 } + 5.0 * (gap.abs() - 1.0).max(0.0)) / rate;
            if gap.abs() <= force {
                if self.speed != goal {
                    self.pos = self.pos.round();
                }
                self.speed = goal;
            } else {
                self.speed += force * gap.signum();
            }
        }
        let v = self.speed;
        let to = (self.pos + v).clamp(first, end);
        let mut out = if to == self.pos { [0.0; 2] } else { self.tape.sweep(self.pos, v, *f.taken) };
        self.pos = to;
        // Un disque arrêté ne sonne pas.
        let loud = if v == 1.0 { 1.0 } else { (v.abs() as f32 / 0.18).min(1.0) };
        let open = if self.open(s, held, v as f32, f.rate) { 1.0 } else { 0.0 };
        let slide = 700.0 / f.rate as f32;
        self.fader += (open - self.fader).clamp(-slide, slide);
        out = out.map(|x| x * loud * self.fader);
        if self.jumped {
            self.jumped = false;
            self.gap = [self.last[0] - out[0], self.last[1] - out[1]];
        }
        for (x, g) in out.iter_mut().zip(&mut self.gap) {
            *x += *g;
            *g = if g.abs() < 1e-5 { 0.0 } else { *g * 0.985 };
        }
        self.last = out;
        out
    }

    /// Le fader laisse-t-il passer le son ?
    fn open(&mut self, s: &Scratch, held: bool, v: f32, rate: u32) -> bool {
        if !held {
            return !s.cut.load(Ordering::Relaxed);
        }
        let rate = rate as f32;
        let fast = v.abs();
        if v * self.way < 0.0 && fast > 0.05 {
            (self.way, self.peak, self.clicked) = (v.signum(), 0.0, false);
        }
        self.peak = fast.max(self.peak * (1.0 - 1.5 / rate));
        let auto = match s.style() {
            Style::Free => true,
            Style::Chirp => fast > 0.30 * self.peak.max(0.6),
            Style::Transform => {
                self.beat = (self.beat + s.pulse.get().clamp(2.0, 24.0) / rate) % 1.0;
                self.beat < 0.55
            }
            Style::Flare => {
                // Le clic tombe quand la main commence à ralentir.
                if !self.clicked && self.peak > 0.4 && fast < 0.9 * self.peak {
                    self.clicked = true;
                    self.click = (rate * 0.030) as usize;
                }
                self.click = self.click.saturating_sub(1);
                self.click == 0
            }
        };
        auto && !s.cut.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::super::mixer::{DeckShared, MasterShared, Mixer};
    use super::*;
    use rtrb::{Producer, RingBuffer};
    use std::sync::Arc;

    const RATE: u32 = 48_000;

    struct Table {
        mixer: Mixer,
        ring: Producer<f32>,
        deck: Arc<DeckShared>,
        master: Arc<MasterShared>,
    }

    /// Une platine en marche, bande en place, et une rampe pour musique : la valeur dit la place.
    fn table(frames: usize) -> Table {
        let (p, c) = RingBuffer::new(1 << 20);
        let (deck, master) = (Arc::new(DeckShared::default()), Arc::new(MasterShared::default()));
        let mut mixer =
            Mixer::new(vec![(deck.clone(), c)], master.clone(), Arc::default(), RingBuffer::new(16).0);
        mixer.set_rate(RATE);
        *deck.scratch.slot.lock() = Some(Tape::new(RATE));
        deck.scratch.on.store(true, Ordering::Relaxed);
        deck.playing.store(true, Ordering::Relaxed);
        let mut t = Table { mixer, ring: p, deck, master };
        for i in 0..frames {
            let v = place(i);
            t.ring.push_entire_slice(&[v, v]).unwrap();
        }
        t
    }

    fn place(i: usize) -> f32 {
        0.1 + i as f32 * 1e-6
    }

    impl Table {
        fn run(&mut self, secs: f32) -> Vec<f32> {
            let mut out = Vec::new();
            // Par petits blocs, comme une carte son.
            for _ in 0..(secs * 100.0).round() as usize {
                let mut b = vec![0.0; 960];
                self.mixer.render(&mut b);
                out.extend(b.as_chunks::<2>().0.iter().map(|f| f[0]));
            }
            out
        }

        fn heard(&self) -> f64 {
            self.deck.played.load(Ordering::Relaxed) as f64 / f64::from(RATE)
        }

        /// La main tourne le disque de `turn` secondes en `secs`.
        fn push(&mut self, from: f32, turn: f32, secs: f32) -> Vec<f32> {
            let n = (secs * 100.0).round() as usize;
            let mut out = Vec::new();
            for i in 1..=n {
                self.deck.scratch.turn(from + turn * i as f32 / n as f32);
                out.extend(self.run(0.01));
            }
            out
        }
    }

    #[test]
    fn untouched_record_is_transparent() {
        let mut t = table(100_000);
        let out = t.run(1.0);
        let late = 24_000;
        assert_eq!(out[late], place(t.deck.played.load(Ordering::Relaxed) as usize + late - 48_000));
        assert!(t.deck.scratch.ready.load(Ordering::Relaxed));
        assert_eq!(t.deck.scratch.speed.get(), 1.0);
        assert_eq!(t.master.underruns.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn a_held_record_stops_and_falls_silent() {
        let mut t = table(200_000);
        t.run(1.0);
        t.deck.scratch.hold();
        t.run(0.2);
        let at = t.heard();
        let out = t.run(0.3);
        assert!((t.heard() - at).abs() < 0.001, "le disque glisse");
        assert!(out.iter().all(|s| s.abs() < 1e-3));
        // Relâché, il reprend au même endroit et retrouve sa vitesse exacte.
        t.deck.scratch.release();
        t.run(0.5);
        assert_eq!(t.deck.scratch.speed.get(), 1.0);
        assert!((t.heard() - at - 0.4).abs() < 0.05, "{} {at}", t.heard());
        let (from, out) = (t.deck.played.load(Ordering::Relaxed) as usize, t.run(0.1));
        assert!(out.iter().enumerate().all(|(i, s)| (s - place(from + i)).abs() < 1e-6));
    }

    #[test]
    fn the_hand_plays_backwards_and_forwards() {
        let mut t = table(400_000);
        t.run(3.0);
        t.deck.scratch.hold();
        t.run(0.2);
        let at = t.heard();
        let back = t.push(0.0, -0.5, 0.25);
        assert!((t.deck.scratch.speed.get() + 2.0).abs() < 0.2, "{}", t.deck.scratch.speed.get());
        // La musique passe à l'envers : la rampe descend.
        let mid = &back[4000..11_000];
        assert!(mid.windows(2).all(|w| w[1] < w[0]), "pas en marche arrière");
        t.run(0.2);
        assert!((t.heard() - at + 0.5).abs() < 0.01, "{} {at}", t.heard());
        // En avant, au-delà de ce qui a été entendu.
        t.push(-0.5, 1.5, 0.5);
        t.run(0.2);
        assert!((t.heard() - at - 1.0).abs() < 0.01, "{} {at}", t.heard());
    }

    #[test]
    fn the_tape_has_two_ends() {
        let mut t = table(60_000);
        t.run(0.5);
        t.deck.scratch.hold();
        t.push(0.0, -5.0, 0.3);
        t.run(0.3);
        assert!(t.heard() < 0.001);
        // Le disque a glissé sous la main : repartir en avant répond aussitôt.
        t.push(-5.0, 0.2, 0.2);
        t.run(0.2);
        assert!((t.heard() - 0.2).abs() < 0.02, "{}", t.heard());
        t.push(-4.8, 9.0, 0.5);
        t.deck.scratch.release();
        t.run(0.3);
        assert_eq!(t.deck.played.load(Ordering::Relaxed), 60_000, "la fin du titre doit être atteinte");
    }

    #[test]
    fn a_seek_wins_over_the_hand() {
        let mut t = table(200_000);
        t.run(1.0);
        t.deck.scratch.hold();
        t.push(0.0, -0.4, 0.2);
        t.deck.discard_until.store(150_000, Ordering::Release);
        let out = t.run(0.1);
        assert!((t.heard() - 150_000.0 / 48_000.0).abs() < 0.05);
        let jump = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0f32, f32::max);
        assert!(jump < 0.02, "clic de {jump}");
        t.deck.scratch.release();
        t.run(0.5);
        assert!(t.heard() > 3.3);
    }

    #[test]
    fn pause_slows_the_record_down() {
        let mut t = table(200_000);
        t.run(1.0);
        t.deck.playing.store(false, Ordering::Relaxed);
        t.run(0.15);
        let v = t.deck.scratch.speed.get();
        assert!(v > 0.3 && v < 0.9, "{v}");
        t.run(0.6);
        assert_eq!(t.deck.scratch.speed.get(), 0.0);
        assert!(!t.deck.scratch.active());
        // Même en pause, la main fait chanter le disque.
        t.deck.scratch.hold();
        let out = t.push(0.0, -0.4, 0.3);
        assert!(out.iter().any(|s| s.abs() > 0.05));
    }

    #[test]
    fn the_fader_cuts_and_the_styles_play() {
        let mut t = table(400_000);
        t.run(3.0);
        t.deck.scratch.hold();
        t.deck.scratch.cut.store(true, Ordering::Relaxed);
        t.push(0.0, -0.1, 0.1);
        assert!(t.push(-0.1, -0.3, 0.2).iter().all(|s| s.abs() < 1e-4));
        t.deck.scratch.cut.store(false, Ordering::Relaxed);
        // Silences comptés pendant un même geste d'une seconde.
        let cuts = |t: &mut Table, style, to: f32| {
            t.deck.scratch.set_style(style);
            t.deck.scratch.pulse.set(8.0);
            t.deck.scratch.hold();
            let out = t.push(0.0, to, 1.0);
            let loud: Vec<bool> = out[4800..].chunks(240).map(|c| c.iter().any(|s| s.abs() > 0.02)).collect();
            loud.windows(2).filter(|w| w[0] && !w[1]).count()
        };
        assert_eq!(cuts(&mut t, Style::Free, 1.0), 0);
        let n = cuts(&mut t, Style::Transform, -1.0);
        assert!((6..=8).contains(&n), "{n} coupures");
        // Chirp : silence au changement de sens, son au milieu du geste.
        t.deck.scratch.set_style(Style::Chirp);
        t.deck.scratch.hold();
        t.push(0.0, 0.3, 0.2);
        assert!(t.deck.scratch.fader.get() > 0.99);
        t.run(0.1);
        assert_eq!(t.deck.scratch.fader.get(), 0.0);
        // Flare : un clic par geste, quand la main ralentit.
        t.deck.scratch.set_style(Style::Flare);
        t.deck.scratch.hold();
        t.push(0.0, -0.3, 0.2);
        assert_eq!(t.deck.scratch.fader.get(), 1.0);
        t.run(0.03);
        assert!(t.deck.scratch.fader.get() < 0.5);
    }

    #[test]
    fn the_tape_goes_back_without_a_jump() {
        let mut t = table(200_000);
        t.run(1.0);
        t.deck.scratch.on.store(false, Ordering::Relaxed);
        let at = t.deck.played.load(Ordering::Relaxed) as usize;
        let out = t.run(0.1);
        assert!(t.deck.scratch.slot.lock().is_some(), "la bande doit être rendue");
        assert!(!t.deck.scratch.ready.load(Ordering::Relaxed));
        assert!(out.iter().enumerate().all(|(i, s)| (s - place(at + i)).abs() < 1e-6));
    }
}
