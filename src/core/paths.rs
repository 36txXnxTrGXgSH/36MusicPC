//! Emplacements des données : portable si `donnees\` est à côté de l'exe.

use crate::Result;
use std::path::{Path, PathBuf};
use windows::Win32::System::LibraryLoader::SetDllDirectoryW;
use windows::core::w;

/// À appeler avant tout : Windows cherche aussi les DLL dans le dossier courant, qui est celui du
/// morceau quand on ouvre l'application par un double-clic. Une DLL déposée là serait exécutée.
pub fn ignore_nearby_dlls() {
    // SAFETY : chaîne constante terminée par un zéro.
    if let Err(e) = unsafe { SetDllDirectoryW(w!("")) } {
        tracing::warn!("recherche des DLL : {e}");
    }
}

/// Explorateur de Windows par son chemin complet : jamais un homonyme placé près de l'application.
pub fn explorer() -> PathBuf {
    std::env::var_os("SystemRoot").map_or_else(|| r"C:\Windows".into(), PathBuf::from).join("explorer.exe")
}

#[derive(Debug, Clone)]
pub struct AppPaths {
    root: PathBuf,
}

impl AppPaths {
    /// Choisit le dossier de données et crée son arborescence.
    pub fn locate() -> Result<Self> {
        let portable = std::env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(|p| p.join("donnees")))
            .filter(|p| p.is_dir());
        let root = portable.unwrap_or_else(|| {
            std::env::var_os("LOCALAPPDATA")
                .map_or_else(|| PathBuf::from("."), PathBuf::from)
                .join("36MusicPC")
        });
        Self::at(root)
    }

    pub fn at(root: impl Into<PathBuf>) -> Result<Self> {
        let paths = Self { root: root.into() };
        for dir in [paths.covers(), paths.themes(), paths.artists(), paths.models(), paths.mixes()] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(paths)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn database(&self) -> PathBuf {
        self.root.join("bibliotheque.db")
    }
    pub fn config(&self) -> PathBuf {
        self.root.join("config.toml")
    }
    pub fn covers(&self) -> PathBuf {
        self.root.join("pochettes")
    }
    pub fn themes(&self) -> PathBuf {
        self.root.join("themes")
    }
    pub fn artists(&self) -> PathBuf {
        self.root.join("artistes")
    }
    pub fn models(&self) -> PathBuf {
        self.root.join("modeles")
    }
    pub fn scenes(&self) -> PathBuf {
        self.root.join("scenes")
    }
    pub fn captures(&self) -> PathBuf {
        self.root.join("captures")
    }
    pub fn extracts(&self) -> PathBuf {
        self.root.join("extraits")
    }
    pub fn mixes(&self) -> PathBuf {
        self.root.join("mix")
    }
    /// Fichiers confiés par un second lancement.
    pub fn inbox(&self) -> PathBuf {
        self.root.join("ouvrir")
    }
    /// Effets déjà vus avec chaque image du diaporama.
    pub fn slideshow(&self) -> PathBuf {
        self.root.join("diaporama.bin")
    }
    pub fn log(&self) -> PathBuf {
        self.root.join("journal.log")
    }
    pub fn undo(&self) -> PathBuf {
        self.root.join("dernier-renommage.json")
    }
}
