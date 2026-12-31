//! Thèmes : cinq intégrés, plus ceux de l'utilisateur en JSON.

use crate::{Result, UiError};
use egui::{Color32, CornerRadius, FontFamily, FontId, Shadow, Stroke, TextStyle};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const AUTO: &str = "auto";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Controls {
    Flat,
    Rounded,
    Skeuo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Font {
    Sans,
    Serif,
    Mono,
}

mod hex {
    use egui::Color32;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(c: &Color32, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b()))
    }

    pub fn deserialize<'d, D: Deserializer<'d>>(d: D) -> Result<Color32, D::Error> {
        let s = String::deserialize(d)?;
        Color32::from_hex(&s).map_err(|_| D::Error::custom(format!("couleur invalide : {s}")))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Theme {
    pub name: String,
    pub dark: bool,
    #[serde(with = "hex")]
    pub background: Color32,
    #[serde(with = "hex")]
    pub surface: Color32,
    #[serde(with = "hex")]
    pub sidebar: Color32,
    #[serde(with = "hex")]
    pub text: Color32,
    #[serde(with = "hex")]
    pub text_dim: Color32,
    /// Boutons, sélection, curseurs.
    #[serde(with = "hex")]
    pub primary: Color32,
    #[serde(with = "hex")]
    pub secondary: Color32,
    /// Texte mis en avant : titre en cours, liens.
    #[serde(with = "hex")]
    pub accent: Color32,
    #[serde(with = "hex")]
    pub wheel: Color32,
    #[serde(with = "hex")]
    pub wheel_text: Color32,
    pub radius: f32,
    pub controls: Controls,
    pub font: Font,
    pub font_size: f32,
}

const BUILTIN: [&str; 5] = [
    include_str!("themes/classic_white.json"),
    include_str!("themes/dark_wheel.json"),
    include_str!("themes/wmp_glass.json"),
    include_str!("themes/grove_minimal.json"),
    include_str!("themes/neon_audio.json"),
];

pub fn builtin() -> Vec<Theme> {
    BUILTIN.iter().filter_map(|t| serde_json::from_str(t).ok()).collect()
}

pub fn luminance(c: Color32) -> f32 {
    let f = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.039_28 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
}

/// Rapport de contraste WCAG, de 1 à 21.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

pub use m36_visuals::mix;

impl Theme {
    /// Couleur de texte lisible sur `background`.
    pub fn on(&self, background: Color32) -> Color32 {
        let (w, b) = (Color32::WHITE, Color32::from_rgb(16, 18, 20));
        if contrast(w, background) >= contrast(b, background) { w } else { b }
    }

    pub fn hover(&self) -> Color32 {
        mix(self.background, self.text, 0.07)
    }

    pub fn line(&self) -> Color32 {
        mix(self.background, self.text, 0.13)
    }

    pub fn corner(&self) -> CornerRadius {
        CornerRadius::same(self.radius.clamp(0.0, 24.0) as u8)
    }

    /// Fond des lignes choisies : discret, avec le texte normal par-dessus.
    pub fn selected(&self) -> Color32 {
        mix(self.background, self.primary, if self.dark { 0.24 } else { 0.18 })
    }

    pub fn palette(&self) -> m36_visuals::Palette {
        m36_visuals::Palette {
            background: self.background,
            surface: self.surface,
            text: self.text,
            title: self.text,
            text_dim: self.text_dim,
            accent: self.primary,
            secondary: self.secondary,
        }
    }

    pub fn family(&self) -> FontFamily {
        match self.font {
            Font::Sans => FontFamily::Proportional,
            Font::Serif => FontFamily::Name("serif".into()),
            Font::Mono => FontFamily::Monospace,
        }
    }

    pub fn apply(&self, ctx: &egui::Context) {
        let mut style = egui::Style::default();
        let v = &mut style.visuals;
        *v = if self.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.weak_text_color = Some(self.text_dim);
        v.panel_fill = self.background;
        v.window_fill = self.surface;
        v.window_stroke = Stroke::new(1.0, self.line());
        v.window_corner_radius = self.corner();
        v.menu_corner_radius = self.corner();
        let shadow = Shadow {
            offset: [0, 6],
            blur: 22,
            spread: 0,
            color: Color32::from_black_alpha(if self.dark { 130 } else { 50 }),
        };
        v.window_shadow = shadow;
        v.popup_shadow = shadow;
        v.extreme_bg_color = mix(self.surface, self.background, 0.55);
        v.faint_bg_color = mix(self.background, self.text, 0.025);
        v.hyperlink_color = self.accent;
        v.selection.bg_fill = self.primary;
        v.selection.stroke = Stroke::new(1.0, self.on(self.primary));
        v.slider_trailing_fill = true;
        // Les champs restent visibles sur un fond de même teinte.
        let field = mix(self.surface, self.text, 0.10);
        let w = &mut v.widgets;
        for (state, fill, line) in [
            (&mut w.noninteractive, self.surface, self.line()),
            (&mut w.inactive, field, mix(self.surface, self.text, 0.16)),
            (&mut w.hovered, mix(self.surface, self.text, 0.17), mix(self.surface, self.text, 0.32)),
            (&mut w.active, mix(self.surface, self.primary, 0.5), self.primary),
            (&mut w.open, mix(self.surface, self.text, 0.14), self.line()),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::new(1.0, line);
            state.fg_stroke = Stroke::new(1.2, self.text);
            state.corner_radius = CornerRadius::same(self.radius.min(12.0) as u8);
            state.expansion = 0.0;
        }
        if self.controls == Controls::Flat {
            for s in [&mut w.inactive, &mut w.hovered, &mut w.open] {
                s.bg_stroke = Stroke::NONE;
            }
        }
        let size = self.font_size.clamp(10.0, 22.0);
        let f = self.family();
        style.text_styles = [
            (TextStyle::Small, FontId::new(size * 0.86, f.clone())),
            (TextStyle::Body, FontId::new(size, f.clone())),
            (TextStyle::Button, FontId::new(size, f.clone())),
            (TextStyle::Heading, FontId::new(size * 1.6, f)),
            (TextStyle::Monospace, FontId::new(size * 0.93, FontFamily::Monospace)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.window_margin = egui::Margin::same(16);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        style.spacing.interact_size.y = 26.0;
        style.spacing.slider_width = 160.0;
        style.spacing.menu_margin = egui::Margin::same(6);
        style.interaction.selectable_labels = false;
        ctx.set_theme(if self.dark { egui::Theme::Dark } else { egui::Theme::Light });
        ctx.set_style_of(egui::Theme::Dark, style.clone());
        ctx.set_style_of(egui::Theme::Light, style);
    }

    /// Paires de couleurs qui portent du texte, avec leur contraste.
    pub fn contrasts(&self) -> Vec<(&'static str, f32)> {
        let mut out = Vec::new();
        for (zone, bg) in [("fond", self.background), ("surface", self.surface), ("barre", self.sidebar)] {
            let _ = zone;
            out.push(("Texte", contrast(self.text, bg)));
            out.push(("Texte secondaire", contrast(self.text_dim, bg)));
            out.push(("Accent", contrast(self.accent, bg)));
        }
        out.push(("Texte des boutons", contrast(self.on(self.primary), self.primary)));
        out.push(("Texte de la molette", contrast(self.wheel_text, self.wheel)));
        out.push(("Texte sélectionné", contrast(self.text, self.selected())));
        out
    }
}

/// Tous les thèmes disponibles.
pub struct ThemeStore {
    dir: PathBuf,
    pub all: Vec<Theme>,
}

impl ThemeStore {
    pub fn load(dir: &Path) -> Self {
        let mut all = builtin();
        if let Ok(files) = std::fs::read_dir(dir) {
            for f in files.flatten().filter(|f| f.path().extension().is_some_and(|e| e == "json")) {
                match read(&f.path()) {
                    Ok(t) if !all.iter().any(|x| x.name == t.name) => all.push(t),
                    Ok(_) => {}
                    Err(e) => tracing::warn!("thème {} ignoré : {e}", f.path().display()),
                }
            }
        }
        Self { dir: dir.into(), all }
    }

    pub fn is_builtin(name: &str) -> bool {
        builtin().iter().any(|t| t.name == name)
    }

    /// Thème demandé ; « auto » suit le réglage clair ou sombre de Windows.
    pub fn resolve(&self, name: &str, system_dark: bool) -> Theme {
        let wanted = match name {
            AUTO if system_dark => "36Music Dark Wheel",
            AUTO => "36Music Classic White",
            n => n,
        };
        let found = self.all.iter().find(|t| t.name == wanted).or(self.all.first());
        // Les thèmes intégrés sont vérifiés par les tests : la liste n'est jamais vide.
        found.cloned().unwrap_or_else(fallback)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{}.json", m36_core::library::organize::sanitize(name)))
    }

    /// Enregistre un thème personnel. Un thème intégré ne peut pas être remplacé.
    pub fn save(&mut self, theme: &Theme) -> Result<()> {
        let name = theme.name.trim();
        if name.is_empty() || Self::is_builtin(name) || name == AUTO {
            return Err(UiError::Theme("donnez au thème un nom qui n'est pas déjà pris".into()));
        }
        write(theme, &self.file(name))?;
        self.all.retain(|t| t.name != name);
        self.all.push(Theme { name: name.into(), ..theme.clone() });
        Ok(())
    }

    pub fn delete(&mut self, name: &str) -> Result<()> {
        if Self::is_builtin(name) {
            return Ok(());
        }
        let path = self.file(name);
        if path.exists() {
            std::fs::remove_file(path)?;
        }
        self.all.retain(|t| t.name != name);
        Ok(())
    }

    pub fn import(&mut self, file: &Path) -> Result<String> {
        let mut t = read(file)?;
        if Self::is_builtin(&t.name) {
            t.name.push_str(" (importé)");
        }
        self.save(&t)?;
        Ok(t.name)
    }
}

pub fn read(file: &Path) -> Result<Theme> {
    serde_json::from_str(&std::fs::read_to_string(file)?).map_err(|e| UiError::Theme(e.to_string()))
}

pub fn write(theme: &Theme, to: &Path) -> Result<()> {
    let text = serde_json::to_string_pretty(theme).map_err(|e| UiError::Theme(e.to_string()))?;
    Ok(std::fs::write(to, text)?)
}

fn fallback() -> Theme {
    let g = Color32::from_gray;
    Theme {
        name: "Secours".into(),
        dark: true,
        background: g(24),
        surface: g(36),
        sidebar: g(18),
        text: g(240),
        text_dim: g(170),
        primary: Color32::from_rgb(100, 180, 230),
        secondary: Color32::from_rgb(230, 170, 90),
        accent: Color32::from_rgb(120, 195, 240),
        wheel: g(50),
        wheel_text: g(230),
        radius: 8.0,
        controls: Controls::Rounded,
        font: Font::Sans,
        font_size: 14.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_builtin_themes_are_readable() {
        let all = builtin();
        assert_eq!(all.len(), 5);
        for t in &all {
            for (what, ratio) in t.contrasts() {
                assert!(ratio >= 4.5, "{} : {what} à {ratio:.2}", t.name);
            }
        }
    }

    #[test]
    fn user_themes_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = ThemeStore::load(dir.path());
        let mut t = builtin().remove(1);
        assert!(s.save(&t).is_err());
        t.name = "À moi : test".into();
        t.primary = Color32::from_rgb(1, 2, 3);
        s.save(&t).unwrap();
        let mut again = ThemeStore::load(dir.path());
        assert_eq!(again.resolve("À moi : test", true), t);
        again.delete("À moi : test").unwrap();
        assert_eq!(ThemeStore::load(dir.path()).all.len(), 5);
    }

    #[test]
    fn auto_follows_windows() {
        let s = ThemeStore::load(Path::new("inexistant"));
        assert!(s.resolve(AUTO, true).dark);
        assert!(!s.resolve(AUTO, false).dark);
        assert_eq!(s.resolve("disparu", true).name, "36Music Classic White");
    }
}
