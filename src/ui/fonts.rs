//! Polices de Windows : Segoe UI pour le texte, Segoe Fluent Icons pour les symboles.

use egui::{FontData, FontDefinitions, FontFamily, FontId};
use std::path::PathBuf;
use std::sync::Arc;

/// Symboles communs à Segoe Fluent Icons (Windows 11) et Segoe MDL2 Assets (Windows 10).
pub mod icon {
    pub const PLAY: &str = "\u{F5B0}";
    pub const PAUSE: &str = "\u{F8AE}";
    pub const STOP: &str = "\u{E71A}";
    pub const NEXT: &str = "\u{F8AD}";
    pub const PREVIOUS: &str = "\u{F8AC}";
    pub const SHUFFLE: &str = "\u{E8B1}";
    pub const REPEAT: &str = "\u{E8EE}";
    pub const REPEAT_ONE: &str = "\u{E8ED}";
    pub const VOLUME: &str = "\u{E995}";
    pub const VOLUME_LOW: &str = "\u{E993}";
    pub const MUTE: &str = "\u{E74F}";
    pub const HEART: &str = "\u{EB51}";
    pub const HEART_ON: &str = "\u{EB52}";
    pub const SEARCH: &str = "\u{E721}";
    pub const SETTINGS: &str = "\u{E713}";
    pub const ALBUM: &str = "\u{E93C}";
    pub const ARTIST: &str = "\u{E77B}";
    pub const TITLE: &str = "\u{E8D6}";
    pub const GENRE: &str = "\u{E8EC}";
    pub const YEAR: &str = "\u{E787}";
    pub const HISTORY: &str = "\u{E81C}";
    pub const ADDED: &str = "\u{E823}";
    pub const RARE: &str = "\u{E734}";
    pub const PLAYLIST: &str = "\u{E90B}";
    pub const SMART: &str = "\u{E945}";
    pub const ADD: &str = "\u{E710}";
    pub const CLOSE: &str = "\u{E711}";
    pub const DELETE: &str = "\u{E74D}";
    pub const EDIT: &str = "\u{E70F}";
    pub const MORE: &str = "\u{E712}";
    pub const PIN: &str = "\u{E718}";
    pub const PINNED: &str = "\u{E840}";
    pub const LOCK: &str = "\u{E72E}";
    pub const CAST: &str = "\u{EC15}";
    pub const BLUETOOTH: &str = "\u{E702}";
    pub const SPEAKER: &str = "\u{E7F5}";
    pub const BACK: &str = "\u{E72B}";
    pub const FORWARD: &str = "\u{E72A}";
    pub const FOLDER: &str = "\u{E8B7}";
    pub const REFRESH: &str = "\u{E72C}";
    pub const EQUALIZER: &str = "\u{E9E9}";
    pub const SPEED: &str = "\u{EC4A}";
    pub const VISUAL: &str = "\u{E9D9}";
    pub const FULLSCREEN: &str = "\u{E740}";
    pub const MIC: &str = "\u{E720}";
    pub const TOUCH: &str = "\u{E815}";
    pub const MIXER: &str = "\u{E7F6}";
    pub const GAME: &str = "\u{E7FC}";
    pub const DUPLICATE: &str = "\u{E8C8}";
    pub const RECORD: &str = "\u{E7C8}";
    pub const QUEUE: &str = "\u{E8FD}";
    pub const CHECK: &str = "\u{E73E}";
    pub const STAR: &str = "\u{E735}";
    pub const STAR_EMPTY: &str = "\u{E734}";
    pub const PANEL: &str = "\u{E90D}";
    pub const PALETTE: &str = "\u{E790}";
    pub const EJECT: &str = "\u{F847}";
    pub const DOWN: &str = "\u{E70D}";
    pub const UP: &str = "\u{E70E}";
}

pub fn icons(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("icons".into()))
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

fn folder() -> PathBuf {
    PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into())).join("Fonts")
}

/// Installe les polices. `asian` ajoute les grandes polices chinoises, japonaises et coréennes,
/// chargées seulement si la bibliothèque en a besoin.
pub fn install(ctx: &egui::Context, asian: bool) {
    let dir = folder();
    let mut defs = FontDefinitions::default();
    let mut add = |files: &[&str], families: &[(FontFamily, bool)]| {
        let Some((name, data)) =
            files.iter().find_map(|f| std::fs::read(dir.join(f)).ok().map(|d| ((*f).to_string(), d)))
        else {
            tracing::warn!("police absente : {files:?}");
            return;
        };
        defs.font_data.insert(name.clone(), Arc::new(FontData::from_owned(data)));
        for (family, first) in families {
            let list = defs.families.entry(family.clone()).or_default();
            if *first {
                list.insert(0, name.clone());
            } else {
                list.push(name.clone());
            }
        }
    };
    let named = |n: &str| FontFamily::Name(n.into());
    let text = [FontFamily::Proportional, FontFamily::Monospace, named("serif"), named("bold")];
    add(&["segoeui.ttf"], &[(FontFamily::Proportional, true)]);
    add(&["consola.ttf"], &[(FontFamily::Monospace, true)]);
    add(&["georgia.ttf"], &[(named("serif"), true)]);
    add(&["segoeuib.ttf", "segoeui.ttf"], &[(named("bold"), true)]);
    add(&["SegoeIcons.ttf", "segmdl2.ttf"], &[(named("icons"), true)]);
    // Compléments : le reste des alphabets, puis les symboles.
    let tail = text.clone().map(|f| (f, false));
    add(&["segoeui.ttf"], &tail[1..]);
    add(&["seguisym.ttf"], &tail);
    if asian {
        add(&["msyh.ttc", "simsun.ttc"], &tail);
        add(&["YuGothM.ttc", "msgothic.ttc"], &tail);
        add(&["malgun.ttf"], &tail);
    }
    for f in [named("serif"), named("bold"), named("icons")] {
        let list = defs.families.entry(f).or_default();
        if list.is_empty() {
            list.push("Ubuntu-Light".into());
        }
    }
    ctx.set_fonts(defs);
}

pub fn is_asian(text: &str) -> bool {
    text.chars()
        .any(|c| matches!(c, '\u{2E80}'..='\u{9FFF}' | '\u{AC00}'..='\u{D7AF}' | '\u{F900}'..='\u{FAFF}'))
}

#[cfg(test)]
mod tests {
    #[test]
    fn detects_asian_text() {
        assert!(super::is_asian("坂本龍一"));
        assert!(!super::is_asian("Björk — Jóga"));
    }
}
