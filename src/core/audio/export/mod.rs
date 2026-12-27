//! Enregistrer un extrait A→B dans le format d'origine, sans réencoder quand le format le permet.
//! Le fichier d'origine n'est jamais modifié.

mod bits;
mod encode;
mod flac;
mod frames;
pub mod mp4;
mod ogg;
pub mod pcm;
#[cfg(test)]
mod tests;

pub use encode::{Codec, aac_type, pcm_type, sample};

use super::decode;
use crate::library::{organize, tags};
use crate::{CoreError, Result};
use std::path::{Path, PathBuf};

/// Durée la plus courte acceptée, en secondes.
pub const SHORTEST: f64 = 0.2;

/// Passage choisi et fondus, en secondes.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Span {
    pub start: f64,
    pub end: f64,
    pub fade_in: f64,
    pub fade_out: f64,
}

impl Span {
    /// Première trame et trame suivant la dernière.
    pub fn frames(&self, rate: u32) -> (u64, u64) {
        let at = |s: f64| (s.max(0.0) * f64::from(rate)).round() as u64;
        (at(self.start), at(self.end).max(at(self.start)))
    }

    pub fn faded(&self) -> bool {
        self.fade_in > 0.0 || self.fade_out > 0.0
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Target {
    #[default]
    Original,
    Flac,
    Wav,
}

/// Ce que deviendra le son.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fidelity {
    /// Mêmes échantillons que dans le fichier.
    Exact,
    /// Même son compressé, recopié sans l'encoder à nouveau.
    Copied,
    /// Échantillons décodés gardés tels quels dans un format sans perte.
    Decoded,
    /// Encodé une seconde fois.
    Encoded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Pcm,
    Flac,
    Wav,
    Mp3,
    Raw,
    Ogg,
    Aac,
    Alac,
    Encode(Codec),
}

/// Méthode retenue pour un fichier : ce qui sera écrit, et ce qu'il faut savoir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    way: Way,
    pub extension: String,
    pub fidelity: Fidelity,
    pub note: Option<&'static str>,
}

/// Choisit la méthode d'après le fichier, son codec (« AAC », « ALAC »…) et les fondus.
pub fn plan(path: &Path, codec: &str, target: Target, faded: bool) -> Plan {
    use Fidelity::*;
    let ext = decode::extension(path).unwrap_or_default();
    let make = |way, ext: &str, fidelity, note| Plan { way, extension: ext.into(), fidelity, note };
    let lossless = matches!(ext.as_str(), "wav" | "wave" | "aif" | "aiff" | "aifc" | "flac" | "ape")
        || codec.eq_ignore_ascii_case("alac")
        || codec == "WMA sans perte";
    let kept = if lossless { Exact } else { Decoded };
    match target {
        Target::Flac => return make(Way::Flac, "flac", kept, None),
        Target::Wav => return make(Way::Wav, "wav", kept, None),
        Target::Original => {}
    }
    const FADE: &str =
        "Le fondu oblige à encoder le son une nouvelle fois. Sans fondu, il serait recopié tel quel.";
    const FADE_FLAC: &str = "Windows n'encode pas ce format. Avec un fondu, l'extrait est enregistré en FLAC, sans perte supplémentaire.";
    const OTHER: &str = "Ce format ne peut pas être écrit : l'extrait est enregistré en FLAC, sans perte.";
    const NEAR: &str = "Ce format se coupe à la trame : début et fin sont justes à 13 ms près.";
    match ext.as_str() {
        "wav" | "wave" | "aif" | "aiff" | "aifc" => make(Way::Pcm, &ext, Exact, None),
        "flac" => make(Way::Flac, "flac", Exact, None),
        "mp3" if faded => make(Way::Encode(Codec::Mp3), "mp3", Encoded, Some(FADE)),
        "mp3" => make(Way::Mp3, "mp3", Copied, None),
        "aac" | "mp2" | "mp1" if faded => make(Way::Flac, "flac", Decoded, Some(FADE_FLAC)),
        "aac" | "mp2" | "mp1" => make(Way::Raw, &ext, Copied, Some(NEAR)),
        "ogg" | "oga" | "opus" if faded => make(Way::Flac, "flac", Decoded, Some(FADE_FLAC)),
        "ogg" | "oga" | "opus" => make(Way::Ogg, &ext, Copied, None),
        "m4a" | "m4b" | "mp4" | "alac" => match codec.eq_ignore_ascii_case("alac") {
            true => make(Way::Alac, "m4a", Exact, None),
            false if faded => make(Way::Encode(Codec::Aac), "m4a", Encoded, Some(FADE)),
            false => make(Way::Aac, "m4a", Copied, None),
        },
        "wma" | "asf" if codec != "WMA sans perte" => make(
            Way::Encode(Codec::Wma),
            "wma",
            Encoded,
            Some(
                "Le WMA ne se coupe pas sans l'encoder une nouvelle fois. Le FLAC évite cette petite perte.",
            ),
        ),
        _ => make(Way::Flac, "flac", kept, Some(OTHER)),
    }
}

/// « titre_loop_00m12s-00m35s ».
pub fn name(title: &str, span: &Span) -> String {
    let at = |s: f64| {
        let s = s.max(0.0).round() as u64;
        format!("{:02}m{:02}s", s / 60, s % 60)
    };
    format!("{}_loop_{}-{}", organize::sanitize(title), at(span.start), at(span.end))
}

/// Premier chemin libre : « nom.ext », puis « nom (2).ext ».
fn free(folder: &Path, name: &str, ext: &str) -> PathBuf {
    let first = folder.join(format!("{name}.{ext}"));
    if !first.exists() {
        return first;
    }
    (2..).map(|i| folder.join(format!("{name} ({i}).{ext}"))).find(|p| !p.exists()).unwrap_or(first)
}

#[derive(Debug, Clone)]
pub struct Request {
    pub source: PathBuf,
    pub codec: String,
    /// Débit du fichier en kb/s, s'il est connu.
    pub bitrate: Option<u32>,
    pub title: String,
    pub span: Span,
    pub target: Target,
    pub folder: PathBuf,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub path: PathBuf,
    pub fidelity: Fidelity,
    pub note: Option<&'static str>,
}

/// Écrit l'extrait à côté sous un nom provisoire, puis le met en place.
pub fn export(r: &Request) -> Result<Report> {
    if r.span.end - r.span.start < SHORTEST {
        return Err(CoreError::Invalid("choisissez un passage plus long".into()));
    }
    if !r.source.is_file() {
        return Err(CoreError::NotFound(r.source.clone()));
    }
    std::fs::create_dir_all(&r.folder)?;
    let first = plan(&r.source, &r.codec, r.target, r.span.faded());
    let done = write(r, &first);
    let (path, plan) = match done {
        // Variante rare que la copie ne sait pas traiter : le FLAC garde tout.
        Err(CoreError::UnsupportedFormat(why)) if first.way != Way::Flac => {
            tracing::info!("extrait en FLAC, faute de mieux : {why}");
            let other = Plan {
                note: Some("Ce fichier ne se coupe pas dans son format : l'extrait est enregistré en FLAC."),
                ..plan(&r.source, &r.codec, Target::Flac, false)
            };
            (write(r, &other)?, other)
        }
        other => (other?, first),
    };
    Ok(Report { path, fidelity: plan.fidelity, note: plan.note })
}

fn write(r: &Request, plan: &Plan) -> Result<PathBuf> {
    let name = name(&r.title, &r.span);
    let tmp = r.folder.join(format!("{name}.36part.{}", plan.extension));
    let (path, span) = (&r.source, &r.span);
    let bitrate = r.bitrate.unwrap_or(192) * 1000;
    let made = match plan.way {
        Way::Pcm => pcm::copy(path, span, &tmp),
        Way::Flac => flac::write(path, span, &tmp),
        Way::Wav => pcm::write_wav(path, span, &tmp),
        Way::Mp3 => frames::mp3(path, span, &tmp),
        Way::Raw => frames::raw(path, span, &tmp).map(drop),
        Way::Ogg => ogg::cut(path, span, &tmp),
        Way::Aac => mp4::aac(path, span, &tmp),
        Way::Alac => mp4::alac(path, span, &tmp),
        Way::Encode(c) => encode::encode(path, span, c, bitrate, &tmp),
    };
    let placed = made.and_then(|()| {
        let title = format!("{} (extrait)", r.title);
        if let Err(e) = tags::carry(path, &tmp, &title) {
            // Un extrait sans tags reste utilisable.
            tracing::info!("tags non recopiés : {e}");
        }
        let out = free(&r.folder, &name, &plan.extension);
        std::fs::rename(&tmp, &out)?;
        Ok(out)
    });
    if placed.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    placed
}
