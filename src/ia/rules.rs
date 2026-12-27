//! Compréhension des commandes courantes, sans modèle et en moins d'une milliseconde.

use m36_core::library::search::fold;
use m36_core::playback::Command;
use m36_core::playback::queue::Repeat;

/// Ce que l'utilisateur veut, une fois sa phrase comprise.
#[derive(Debug, Clone, PartialEq)]
pub enum Intent {
    Player(Command),
    PlayPlaylist(String),
    /// Artiste, album ou titre à chercher puis à lire.
    PlaySearch(String),
    EnqueueSearch(String),
    ShuffleAll,
    DiscoverRare,
    /// « Ton avis sur cette musique ? »
    Opinion,
    /// « Qu'est-ce qui ressemble à ça ? »
    Similar,
    WhatIsPlaying,
    Favorite(bool),
    Help,
}

/// Minuscules, sans accents ni ponctuation, espaces simples.
pub fn normalize(text: &str) -> String {
    let f: String =
        fold(text).chars().map(|c| if c.is_alphanumeric() || c == '%' { c } else { ' ' }).collect();
    f.replace('%', " % ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Ce qui suit le mot d'éveil, ou `None` s'il n'ouvre pas la phrase.
pub fn after_wake_word(text: &str, wake: &str) -> Option<String> {
    let (t, w) = (normalize(text), normalize(wake));
    if w.is_empty() {
        return None;
    }
    let t = ["ok ", "dis ", "he ", "hey "].iter().find_map(|p| t.strip_prefix(p)).unwrap_or(&t);
    let rest = t.strip_prefix(w.as_str())?;
    (rest.is_empty() || rest.starts_with(' ')).then(|| rest.trim().to_string())
}

fn number(t: &str) -> Option<f32> {
    const WORDS: [(&str, f32); 16] = [
        ("cinq", 5.0),
        ("dix", 10.0),
        ("quinze", 15.0),
        ("vingt", 20.0),
        ("trente", 30.0),
        ("quarante", 40.0),
        ("cinquante", 50.0),
        ("soixante", 60.0),
        ("soixante dix", 70.0),
        ("quatre vingt", 80.0),
        ("quatre vingts", 80.0),
        ("quatre vingt dix", 90.0),
        ("cent", 100.0),
        ("moitie", 50.0),
        ("fond", 100.0),
        ("maximum", 100.0),
    ];
    if let Some(n) = t.split(' ').find_map(|w| w.parse::<f32>().ok()) {
        return Some(n);
    }
    let padded = format!(" {t} ");
    WORDS
        .iter()
        .filter(|(w, _)| padded.contains(&format!(" {w} ")))
        .max_by_key(|(w, _)| w.len())
        .map(|(_, v)| *v)
}

fn volume(t: &str, has: &dyn Fn(&[&str]) -> bool) -> Option<Intent> {
    let sound = has(&["volume", "son", "fort", "sonore"]);
    if !sound {
        return None;
    }
    let set = |c| Some(Intent::Player(c));
    if has(&["coupe", "couper", "muet", "silence"]) {
        return set(Command::SetMute(true));
    }
    if has(&["remets", "retablis", "reactive", "remet"]) && !t.contains("volume a") {
        return set(Command::SetMute(false));
    }
    let n = number(t);
    if has(&["baisse", "diminue", "moins", "reduis", "descends"]) {
        // « Baisse le volume à 30 % » fixe la valeur, « de 30 % » l'enlève.
        return match n {
            Some(n) if t.contains(" a ") && !t.contains(" de ") => set(Command::SetVolume(n / 100.0)),
            n => set(Command::ChangeVolume(-n.unwrap_or(10.0) / 100.0)),
        };
    }
    if has(&["monte", "augmente", "plus", "hausse"]) {
        return match n {
            Some(n) if t.contains(" a ") && !t.contains(" de ") => set(Command::SetVolume(n / 100.0)),
            n => set(Command::ChangeVolume(n.unwrap_or(10.0) / 100.0)),
        };
    }
    n.map(|n| Intent::Player(Command::SetVolume((n / 100.0).clamp(0.0, 1.0))))
}

/// Comprend une phrase, ou rend `None` si elle demande le modèle de langage.
pub fn parse(text: &str) -> Option<Intent> {
    let t = normalize(text);
    let t = ["s il te plait", "s il vous plait", "stp", "merci"]
        .iter()
        .fold(t, |t, p| t.strip_suffix(p).map_or(t.clone(), |x| x.trim().to_string()));
    if t.is_empty() {
        return None;
    }
    let words: Vec<&str> = t.split(' ').collect();
    let has = |list: &[&str]| list.iter().any(|w| words.contains(w));
    let any = |list: &[&str]| list.iter().any(|p| t.contains(p));
    let player = |c| Some(Intent::Player(c));

    // Recherches : le texte libre ne doit pas être pris pour une commande.
    const PLAY: [&str; 12] = [
        "lance ",
        "joue ",
        "mets ",
        "met ",
        "ecoute ",
        "je veux ecouter ",
        "fais moi ecouter ",
        "mets moi ",
        "joue moi ",
        "lis ",
        "lire ",
        "passe ",
    ];
    let request = PLAY.iter().filter_map(|p| t.strip_prefix(p)).min_by_key(|r| r.len());
    if let Some(r) = request {
        let r = ["la ", "ma ", "une ", "le ", "du ", "de la ", "de l ", "des ", "les ", "l "]
            .iter()
            .find_map(|a| r.strip_prefix(a).filter(|x| x.starts_with("playlist") || x.starts_with("liste")))
            .unwrap_or(r);
        for p in ["playlist de ", "playlist ", "liste de lecture ", "liste "] {
            if let Some(name) = r.strip_prefix(p) {
                return Some(Intent::PlayPlaylist(name.trim().into()));
            }
        }
    }
    if any(&["ton avis", "tu en penses", "penses tu", "tu penses quoi", "tu aimes"]) {
        return Some(Intent::Opinion);
    }
    if any(&["ressemble", "similaire", "meme style", "meme genre", "dans le meme"]) {
        return Some(Intent::Similar);
    }
    if any(&["peu ecoute", "decouvrir", "decouverte", "rarement ecoute", "jamais ecoute"]) {
        return Some(Intent::DiscoverRare);
    }
    if any(&[
        "c est quoi",
        "quel est ce",
        "quelle est cette",
        "comment s appelle",
        "qui chante",
        "qu est ce que j ecoute",
        "quel titre",
    ]) {
        return Some(Intent::WhatIsPlaying);
    }
    if has(&["favori", "favoris", "coeur"]) && has(&["ajoute", "mets", "met", "aime", "enleve", "retire"]) {
        return Some(Intent::Favorite(!has(&["enleve", "retire"])));
    }
    if let Some(i) = volume(&t, &has) {
        return Some(i);
    }
    if has(&["repete", "repetition", "boucle"]) {
        let r = if has(&["arrete", "stop", "enleve", "desactive"]) {
            Repeat::Off
        } else if has(&["titre", "morceau", "chanson", "un"]) {
            Repeat::One
        } else {
            Repeat::All
        };
        return player(Command::SetRepeat(r));
    }
    if has(&["aleatoire", "aleatoirement", "hasard", "melange", "shuffle"]) {
        if has(&["arrete", "desactive", "enleve", "stop"]) {
            return player(Command::SetShuffle(false));
        }
        return Some(Intent::ShuffleAll);
    }
    if any(&["morceau precedent", "titre precedent", "chanson precedente", "piste precedente"])
        || matches!(t.as_str(), "precedent" | "precedente" | "reviens en arriere" | "retour")
    {
        return player(Command::Previous);
    }
    if any(&[
        "morceau suivant",
        "titre suivant",
        "chanson suivante",
        "piste suivante",
        "passe au suivant",
        "change de musique",
        "change de morceau",
    ]) || matches!(t.as_str(), "suivant" | "suivante" | "passe" | "next" | "zappe")
    {
        return player(Command::Next);
    }
    if any(&["depuis le debut", "recommence", "reprends au debut"]) {
        return player(Command::Seek(0.0));
    }
    if has(&["avance", "recule"]) {
        let minutes = has(&["minute", "minutes"]);
        let n = f64::from(number(&t).unwrap_or(if minutes { 1.0 } else { 10.0 }));
        let secs = if minutes { n * 60.0 } else { n };
        return player(Command::SeekBy(if has(&["recule"]) { -secs } else { secs }));
    }
    if words.len() <= 4 {
        if has(&["pause", "stop", "arrete", "tais"]) {
            return player(Command::Pause);
        }
        if has(&["reprends", "reprend", "continue", "play", "lecture"]) || t == "joue" {
            return player(Command::Play);
        }
        if matches!(t.as_str(), "aide" | "que sais tu faire" | "aide moi") {
            return Some(Intent::Help);
        }
        if matches!(t.as_str(), "mets de la musique" | "lance la musique" | "joue de la musique" | "musique")
        {
            return player(Command::Play);
        }
    }
    if let Some(q) = t.strip_prefix("ajoute ") {
        let q = q.strip_suffix(" a la file").or_else(|| q.strip_suffix(" a la suite")).unwrap_or(q);
        return Some(Intent::EnqueueSearch(clean(q)));
    }
    // Au-delà de quelques mots, la demande est sans doute libre (« quelque chose de calme »).
    request
        .filter(|r| r.split(' ').count() <= 8 && !r.contains("quelque chose") && !r.contains("un truc"))
        .map(|r| Intent::PlaySearch(clean(r)))
}

/// Retire les mots de liaison autour d'un nom.
fn clean(q: &str) -> String {
    let mut q = q.trim();
    loop {
        let before = q;
        for p in [
            "du ",
            "de la ",
            "de l ",
            "des ",
            "l album ",
            "album ",
            "le titre ",
            "le morceau ",
            "la chanson ",
            "la musique de ",
            "moi ",
        ] {
            q = q.strip_prefix(p).unwrap_or(q).trim();
        }
        if q == before {
            return q.into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(t: &str) -> Command {
        match parse(t) {
            Some(Intent::Player(c)) => c,
            other => panic!("{t} → {other:?}"),
        }
    }

    #[test]
    fn transport_commands() {
        for t in ["Pause.", "mets en pause", "Arrête la musique", "stop"] {
            assert_eq!(cmd(t), Command::Pause, "{t}");
        }
        for t in ["Reprends la musique", "reprends", "Lecture !"] {
            assert_eq!(cmd(t), Command::Play, "{t}");
        }
        assert_eq!(cmd("Titre suivant, s'il te plaît"), Command::Next);
        assert_eq!(cmd("suivant"), Command::Next);
        assert_eq!(cmd("Morceau précédent"), Command::Previous);
        assert_eq!(cmd("avance de 30 secondes"), Command::SeekBy(30.0));
        assert_eq!(cmd("recule d'une minute"), Command::SeekBy(-60.0));
    }

    #[test]
    fn volume_commands() {
        assert_eq!(cmd("Baisse le volume de 20 %"), Command::ChangeVolume(-0.2));
        assert_eq!(cmd("monte le son de vingt pour cent"), Command::ChangeVolume(0.2));
        assert_eq!(cmd("mets le volume à 35%"), Command::SetVolume(0.35));
        assert_eq!(cmd("baisse le volume à 30 %"), Command::SetVolume(0.3));
        assert_eq!(cmd("Moins fort"), Command::ChangeVolume(-0.1));
        assert_eq!(cmd("Coupe le son"), Command::SetMute(true));
        assert_eq!(cmd("remets le son"), Command::SetMute(false));
    }

    #[test]
    fn library_requests() {
        assert_eq!(parse("Lance une musique aléatoire"), Some(Intent::ShuffleAll));
        assert_eq!(
            parse("lance la playlist Soirée d'été"),
            Some(Intent::PlayPlaylist("soiree d ete".into()))
        );
        assert_eq!(parse("Joue Daft Punk"), Some(Intent::PlaySearch("daft punk".into())));
        assert_eq!(parse("mets-moi l'album Discovery"), Some(Intent::PlaySearch("discovery".into())));
        assert_eq!(parse("fais-moi découvrir les titres peu écoutés"), Some(Intent::DiscoverRare));
        assert_eq!(parse("Ton avis sur cette musique ?"), Some(Intent::Opinion));
        assert_eq!(parse("Qu'est-ce qui ressemble à ça ?"), Some(Intent::Similar));
        assert_eq!(parse("ajoute aux favoris"), Some(Intent::Favorite(true)));
        assert_eq!(parse("ajoute Björk à la file"), Some(Intent::EnqueueSearch("bjork".into())));
    }

    #[test]
    fn free_requests_go_to_the_model() {
        assert_eq!(parse("je voudrais une ambiance calme pour travailler ce soir"), None);
        assert_eq!(parse("mets quelque chose de doux"), None);
        assert_eq!(parse(""), None);
    }

    #[test]
    fn wake_word() {
        assert_eq!(after_wake_word("Musique, titre suivant.", "musique"), Some("titre suivant".into()));
        assert_eq!(after_wake_word("Dis musique", "Musique"), Some(String::new()));
        assert_eq!(after_wake_word("musiques du monde", "musique"), None);
        assert_eq!(after_wake_word("titre suivant", "musique"), None);
    }
}
