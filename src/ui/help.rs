//! Explications des options techniques, montrées au survol.

use crate::fonts::icons;
use crate::theme::Theme;
use egui::{Response, RichText, Sense, Ui, vec2};
use m36_core::audio::scratch::Style;

pub const DEVICE: &str = "Le casque, les enceintes ou le convertisseur qui joue le son. « Celui de Windows » suit le choix fait dans Windows, même s'il change pendant l'écoute.";
pub const EXCLUSIVE: &str = "Normalement, Windows mélange le son de tous les programmes et le convertit à une fréquence commune.\n\nEn mode exclusif, 36MusicPC parle seul à la carte son, à la fréquence du fichier : rien n'est converti en route.\n\nÀ savoir : les autres programmes deviennent muets, et la différence s'entend surtout avec un bon convertisseur. Dans le doute, laissez cette case vide.";
pub const DSD: &str = "Le DSD est le format des Super Audio CD (fichiers .dsf et .dff) : un seul bit, mais des millions de fois par seconde.\n\nPar défaut, 36MusicPC le convertit en PCM, le format habituel, lisible partout.\n\n« DoP » l'envoie tel quel, emballé dans du PCM. Il faut le mode exclusif et un convertisseur compatible DSD. Sinon, vous entendrez un souffle : décochez la case.";
pub const CURRENT: &str = "Ce que reçoit vraiment la carte son : appareil, fréquence et mode. En mode partagé, la fréquence est celle réglée dans Windows.";
pub const CROSSFADE: &str = "La fin d'un titre se mélange au début du suivant pendant cette durée, comme à la radio. À 0, les titres s'enchaînent sans silence ajouté, idéal pour un concert.";
pub const NORMALIZE: &str = "Certains disques sont enregistrés plus fort que d'autres. Ce réglage, appelé ReplayGain, les ramène au même niveau sans modifier vos fichiers.\n\nPar titre : tous au même volume, idéal en lecture aléatoire.\nPar album : les écarts voulus à l'intérieur d'un album sont gardés.";
pub const EQUALIZER: &str = "Dix curseurs, du grave (31 Hz) à l'aigu (16 kHz), en décibels. +6 dB double environ l'amplitude.\n\nBaisser ce qui gêne donne souvent un meilleur résultat que monter le reste. Double-clic : retour à zéro.";
pub const TEMPO: &str =
    "Accélère ou ralentit la lecture, de la moitié au double. Pratique pour apprendre un morceau.";
pub const PITCH: &str = "Monte ou descend toute la musique. Douze demi-tons font une octave. Demande l'option « Garder la hauteur du son ».";
pub const KEEP_PITCH: &str = "Coché : la vitesse change, la hauteur reste. Décoché : la voix devient plus aiguë en accélérant, comme un disque trop rapide.";
pub const LOOP: &str = "Répète sans fin un passage. Posez le début avec la touche A et la fin avec la touche B, puis déplacez les repères sur la forme d'onde.";
pub const EXTRACT: &str = "Par défaut, l'extrait garde le format et la qualité du fichier : le son n'est pas encodé une nouvelle fois quand ce format le permet.\n\nFLAC convient à tous les logiciels de montage récents ; WAV à tous sans exception. Le fichier d'origine n'est jamais modifié.";
pub const ANALYSIS: &str = "Mesure le tempo, l'énergie, le timbre et le volume perçu de chaque titre, quand le PC est disponible. Tout reste sur cet ordinateur.\n\nSert aux titres proches, à l'avis de l'assistant et à l'égalisation du volume.";
pub const WATCH: &str = "Un fichier ajouté, déplacé ou effacé dans vos dossiers apparaît seul dans la bibliothèque, sans relancer l'analyse.";
pub const SERVER: &str = "Un programme comme Ollama ou LM Studio fait tourner une IA sur votre PC et l'ouvre aux autres programmes par une adresse locale (127.0.0.1). Rien ne part sur Internet.";
pub const WHISPER: &str = "Whisper transforme votre voix en texte, sur ce PC. « small » est un bon compromis ; « medium » comprend mieux mais répond moins vite.";
pub const WAKE: &str = "Le micro reste ouvert et attend ce mot pour vous écouter. Le son est traité sur ce PC et n'est pas conservé.";
pub const SCALE: &str = "Agrandit ou réduit toute l'interface. Aussi avec Ctrl et la molette.";
pub const QUALITY: &str = "« Automatique » garde les animations sous la part de carte graphique choisie en dessous, et les allège aussi quand la carte peine, par exemple pendant un jeu. La musique n'est jamais touchée.\n\n« Maximale » calcule tout. Si un effet du diaporama dépasse 10 % de la carte, il affiche moins d'images par seconde, jusqu'à 28 environ. L'image garde toute sa finesse.";
pub const SHARE: &str = "Part de la carte graphique que les animations essaient de ne pas dépasser, comme l'affiche le Gestionnaire des tâches. Les animations 3D et les grands paysages ont droit au double.\n\nQuand l'ordinateur est calme, la carte tourne au ralenti : 5 % de presque rien. La touche F3 montre la consommation en direct.";
pub const REST: &str = "Coché : les animations ralentissent puis se figent quand la musique s'arrête, et ne consomment plus rien. Elles s'arrêtent aussi quand une autre fenêtre cache 36MusicPC.";
/// Parts proposées pour la carte graphique, en pour cent.
pub const SHARES: [(f32, &str); 4] = [(5.0, "5 %"), (10.0, "10 %"), (20.0, "20 %"), (100.0, "Sans limite")];
pub const FPS: &str = "Au-delà de 60, le mouvement est un peu plus fluide sur un écran rapide, mais la carte graphique travaille davantage. 30 convient à un ordinateur portable sur batterie.";
pub const BEATS: &str = "« Au rythme » change d'image toutes les seize frappes suivies, ou à chaque drop si c'est lui qui est suivi.";
pub const SCRATCH: &str = "Attrapez le disque avec la souris ou le doigt : la musique suit votre main, en avant, en arrière ou à l'arrêt. Lâchez-le : le moteur le relance.\n\nClic droit, touche Maj ou second doigt coupent le son, comme le fader d'une table de mixage. Dix secondes de musique restent en mémoire pour revenir en arrière.";

pub const HOLD: &str =
    "Tenez le disque et faites-le tourner. Clic droit, Maj ou second doigt : couper le son";
pub const FADER: &str = "Le témoin du fader : à droite le son passe, à gauche il est coupé.";

/// Ce que fait le fader pendant un scratch.
pub fn fader(style: Style) -> &'static str {
    match style {
        Style::Free => "Le son passe toujours : c'est vous qui le coupez. Le scratch de base, dit « baby ».",
        Style::Chirp => "Le son se coupe à chaque changement de sens : le geste gazouille.",
        Style::Transform => "Le son est haché quatre fois par temps, au rythme du morceau.",
        Style::Flare => "Un clic de fader coupe chaque geste en deux quand la main ralentit.",
    }
}

pub const PULSE: &str = "Chaque voyant bat avec sa source dans le titre en cours. Si l'image semble à contretemps, choisissez celle que vous entendez le mieux. Ce choix vaut pour toutes les animations.";
pub const STYLE: &str = "Une musique électronique vit de ses basses et de ses drops, un orchestre de ses crescendos : les réactions sont dosées en conséquence.\n\nLe genre inscrit dans le fichier compte d'abord. Sans lui, le style se devine au son, juste environ deux fois sur trois ; choisissez-le ici s'il se trompe.";
pub const REACT: &str = "Pendant une montée, tout accélère et se colore. Au drop, l'énergie éclate. Pendant une pause, l'image se calme.\n\nL'éventail de cartes du diaporama garde son calme.";
pub const VOICE: &str = "Coché : le chant et la parole n'agissent pas sur les animations, seuls les instruments comptent. La séparation est approchée : elle s'appuie sur la justesse et la place de la voix au centre du son.\n\nDécoché : la voix compte comme un instrument.";
pub const TEXT: &str = "Vos mots s'affichent par-dessus n'importe quelle animation et ne bougent que sur les basses. Dans une photo du diaporama, ils peuvent passer derrière le personnage ou derrière l'image.\n\nRaccourci : la touche T.";
pub const RANKS: &str = "Le titre prend la couleur de sa qualité, dans la bibliothèque, la file et le lecteur.\n\nUn album, un artiste, un genre ou une année dont tous les titres ont la même qualité porte aussi un liseré de cette couleur. Sans liseré, les qualités sont mélangées.";
pub const TICKS: &str = "En automatique, seuls les effets cochés passent à l'écran. Un effet ne revient pas tant que beaucoup d'autres attendent leur tour, et une image du diaporama ne revient jamais avec celui de son dernier passage.\n\nCliquer sur le nom d'un effet le garde seul à l'écran.";
pub const TEXT_WHEN: &str = "À chaque image : un mot arrive avec chaque photo du diaporama ; un mot seul revient à toutes.\n\nToujours là : le mot reste, et change au rythme des basses s'il y en a plusieurs.\n\nAu hasard : un mot surgit sur une basse, reste quelques mesures, puis s'en va.";
pub const TEXT_BEHIND: &str = "Devant : le mot est posé sur la photo.\n\nDerrière le personnage : il est détouré et cache une partie du mot, comme s'il se tenait devant. Le mot cherche seul la place où il reste lisible.\n\nDerrière l'image : la photo rétrécit, et le mot dépasse de derrière elle, en haut, en bas ou de chaque côté selon la place choisie.";
pub const TEXT_INVERT: &str = "Chaque point du mot prend la couleur contraire de l'image à cet endroit, photo ou animation : il ressort sur le clair comme sur le sombre. Seul dans « Texte », le mot garde les couleurs de l'animation.";
pub const MIX_TEMPO: &str = "Vitesse de la platine, en pourcentage. « Caler le tempo » la règle pour que deux titres battent ensemble.";
pub const MIX_EQ: &str = "Coupe ou renforce cette partie du son. Pour un mélange propre, baissez les graves d'une platine avant de monter l'autre.";
pub const MIX_FILTER: &str = "À gauche, passe-bas : seuls les graves restent, le son s'étouffe. À droite, passe-haut : les graves disparaissent.";
pub const MIX_PAN: &str = "Place la platine à gauche ou à droite dans vos enceintes.";

/// Décrit la ligne « FLAC · 16 bits · 44,1 kHz ».
pub fn quality(codec: &str, lossless: bool) -> String {
    let kind = if lossless {
        "sans perte : le son est identique à l'original"
    } else {
        "compressé avec perte : plus léger, une partie du son est retirée"
    };
    format!(
        "{codec}, format {kind}.\n\nBits : finesse du volume de chaque mesure. 16 bits est la qualité CD.\n\nkHz : milliers de mesures par seconde. 44,1 kHz suffit pour tout ce que l'oreille entend."
    )
}

pub fn bubble(r: Response, title: &str, text: &str) -> Response {
    r.on_hover_ui(|ui| {
        ui.set_max_width(360.0);
        ui.label(RichText::new(title).strong());
        ui.add_space(3.0);
        ui.label(text);
    })
}

/// Libellé suivi d'un « i » ; l'explication apparaît sur l'un comme sur l'autre.
pub fn label(ui: &mut Ui, t: &Theme, title: &str, text: &str) -> Response {
    let r = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.label(title);
        mark(ui, t);
    });
    bubble(ui.interact(r.response.rect, ui.scope_id().with(("aide", title)), Sense::hover()), title, text)
}

fn mark(ui: &mut Ui, t: &Theme) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(13.0, 13.0), Sense::hover());
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "\u{E946}", icons(12.0), t.text_dim);
    r
}

/// Petit « i » seul, à côté d'une case à cocher.
pub fn info(ui: &mut Ui, t: &Theme, title: &str, text: &str) -> Response {
    let r = mark(ui, t);
    bubble(r, title, text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, RawInput, Shape, pos2};

    fn texts(shape: &Shape, out: &mut String) {
        match shape {
            Shape::Text(t) => out.push_str(t.galley.text()),
            Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
            _ => {}
        }
    }

    /// Texte visible après avoir posé le pointeur à cet endroit.
    fn seen(at: egui::Pos2) -> String {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, false);
        let t = crate::theme::builtin().remove(0);
        let mut out = String::new();
        for i in 0..90 {
            let mut raw = RawInput { time: Some(i as f64 / 30.0), ..Default::default() };
            if i == 2 {
                raw.events.push(Event::PointerMoved(at));
            }
            let mut full = ctx.run_ui(raw, |ui| {
                label(ui, &t, "Mode exclusif", EXCLUSIVE);
            });
            full.textures_delta.clear();
            out.clear();
            full.shapes.iter().for_each(|s| texts(&s.shape, &mut out));
        }
        out
    }

    #[test]
    fn explanation_appears_only_under_the_pointer() {
        assert!(seen(pos2(30.0, 10.0)).contains("36MusicPC parle seul"));
        assert!(!seen(pos2(700.0, 500.0)).contains("36MusicPC parle seul"));
    }
}
