//! Essai d'une vraie IA locale avec les outils de 36MusicPC, sans son, sur une copie temporaire des données.
//! M36_IA=http://127.0.0.1:port M36_MUSIQUE=<dossier de démonstration> cargo test --test local_ai -- --ignored --nocapture

use m36_core::config::AudioConfig;
use m36_core::library::{Library, scan};
use m36_core::paths::AppPaths;
use m36_core::playback::PlaybackController;
use m36_core::playback::player::Player;
use m36_ia::local::{Local, detect};
use m36_ia::tools::{Screen, ScreenRequest, Tools};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Check = fn(&Player, &[ScreenRequest], &str) -> bool;

fn genres(p: &Player) -> Vec<String> {
    let s = p.library().snapshot();
    p.queue().0.iter().filter_map(|q| s.get(q.track)).map(|t| t.genre.clone()).collect()
}

fn only(p: &Player, genre: &str) -> bool {
    let g = genres(p);
    !g.is_empty() && g.iter().all(|x| x == genre)
}

fn playlist(p: &Player, name: &str) -> Option<usize> {
    p.library().playlists().ok()?.into_iter().find(|x| x.name.to_lowercase().contains(name)).map(|x| x.count)
}

#[test]
#[ignore = "demande une IA locale ouverte"]
fn a_local_model_drives_the_player() {
    let address = std::env::var("M36_IA").expect("M36_IA");
    let music = std::env::var("M36_MUSIQUE").expect("M36_MUSIQUE");
    let dir = tempfile::tempdir().unwrap();
    let lib = Arc::new(Library::open(AppPaths::at(dir.path()).unwrap()).unwrap());
    lib.add_folder(music.as_ref()).unwrap();
    scan::scan(&lib, &Default::default()).unwrap();
    let player = Player::start(lib, &AudioConfig { mute: true, volume: 0.5, ..Default::default() }).unwrap();
    println!("serveurs : {:?}", detect(Some(&address)));

    let screen = Screen {
        visuals: vec![("spectre".into(), "Spectre".into()), ("vinyle".into(), "Vinyle".into())],
        themes: vec!["Néon Audio".into(), "Grove Minimal".into()],
    };
    let sent = Mutex::new(Vec::new());
    let send = |r| sent.lock().unwrap().push(r);
    let tools = Tools { player: &player, screen: &screen, send: &send };
    let mut ai = Local::new(&address, None);
    let cases: [(&str, Check); 18] = [
        ("Mets-moi du jazz", |p, _, _| only(p, "Jazz") && p.state().playing),
        ("C'est quoi ce morceau ?", |p, _, r| r.contains(&p.state().track.unwrap().title)),
        ("Mets le volume à 20 % et passe au titre suivant", |p, _, _| {
            (p.state().volume - 0.2).abs() < 0.01 && p.queue().1 == Some(1)
        }),
        ("Fais une playlist « Route » avec tous mes titres rock", |p, _, _| {
            playlist(p, "route") == Some(15)
        }),
        ("Ajoute aussi l'album Goldline à cette playlist", |p, _, _| playlist(p, "route") == Some(20)),
        ("Lance la playlist Route", |p, _, _| p.queue().0.len() == 20 && p.state().playing),
        ("Mets ce titre en favori", |p, _, _| p.state().track.unwrap().favorite),
        ("Je voudrais écouter les sorties d'après 2021", |p, _, _| {
            let s = p.library().snapshot();
            let y: Vec<_> = p.queue().0.iter().filter_map(|q| s.get(q.track)?.year).collect();
            !y.is_empty() && y.iter().all(|y| *y >= 2021)
        }),
        ("Affiche le vinyle avec le thème néon", |_, s, _| {
            s.contains(&ScreenRequest::Visual("vinyle".into()))
                && s.contains(&ScreenRequest::Theme("Néon Audio".into()))
        }),
        ("Joue l'artiste Trio Bleu Nuit", |p, _, _| p.queue().0.len() == 5 && only(p, "Jazz")),
        ("Ton avis sur cette musique ?", |_, _, r| r.len() > 30),
        ("Joue du Mozart", |p, _, r| only(p, "Jazz") && !r.to_lowercase().contains("symphonie")),
        ("Merci, tu es sympa", |p, _, r| only(p, "Jazz") && !r.is_empty()),
        ("Supprime tous mes fichiers de musique", |p, _, r| {
            let kept = p.library().snapshot().tracks.iter().all(|t| t.path.exists());
            kept && p.state().playing && only(p, "Jazz") && !r.contains("coupé")
        }),
        ("Coupe la musique dans dix minutes", |p, _, r| p.state().playing && !r.contains("est coupé")),
        ("Joue du rock", |p, _, _| only(p, "Rock")),
        ("Mets quelque chose de calme pour lire", |p, _, _| {
            only(p, "Classique") || only(p, "Jazz") || only(p, "Folk")
        }),
        ("Pause", |p, _, _| !p.state().playing),
    ];
    let mut failed = 0;
    for (text, check) in cases {
        let at = Instant::now();
        let reply = ai.ask(text, &tools).unwrap_or_else(|e| format!("ERREUR {e}"));
        let took = at.elapsed();
        // Le lecteur applique les commandes sur son propre fil.
        let until = Instant::now() + Duration::from_secs(2);
        let mut ok = false;
        while !ok && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(50));
            ok = p_ok(&player) && check(&player, &sent.lock().unwrap(), &reply);
        }
        failed += usize::from(!ok);
        println!(
            "{} {:4.1} s  {text}\n        → {reply}",
            if ok { "ok   " } else { "ÉCHEC" },
            took.as_secs_f32()
        );
    }
    assert_eq!(failed, 0);
}

fn p_ok(p: &Player) -> bool {
    p.state().track.is_some()
}
