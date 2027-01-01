//! Library management and indexing for NEXUS Sampler.
//!
//! Handles SQLite indexing, folder scanning, favorites, collections,
//! and detection of removed/moved libraries.
//!
//! Esta é a camada de dados compartilhada entre o frontend Svelte (via
//! WebView2/Tauri) e o engine Rust. Os modelos aqui definidos espelham
//! a hierarquia: Creator → Library → Category → Instrument.

#![warn(missing_docs)]

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use nexus_core::CoreResult;
use nexus_instrument_engine::FormatDetector;

/// A registered creator (e.g., "EastWest", "Native Instruments").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Creator {
    pub id: String,
    pub name: String,
    pub cover_path: Option<PathBuf>,
    pub library_ids: Vec<String>,
}

/// A registered library (e.g., "Hollywood Orchestra").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Library {
    pub id: String,
    pub creator_id: String,
    pub name: String,
    pub cover_path: Option<PathBuf>,
    pub description: Option<String>,
    pub category_ids: Vec<String>,
    pub instrument_ids: Vec<String>,
}

/// A category within a library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Category {
    pub id: String,
    pub library_id: String,
    pub name: String,
    pub instrument_ids: Vec<String>,
}

/// An instrument available in the library browser.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowserInstrument {
    pub id: String,
    pub category_id: String,
    pub name: String,
    pub instrument_type: String,
    pub format: String,
    pub library_id: String,
    pub creator_id: String,
    pub file_path: PathBuf,
    pub articulation_names: Vec<String>,
}

/// Collection of library data.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LibraryCollection {
    pub creators: Vec<Creator>,
    pub libraries: Vec<Library>,
    pub categories: Vec<Category>,
    pub instruments: Vec<BrowserInstrument>,
}

impl LibraryCollection {
    pub fn new() -> Self {
        Self::default()
    }

    /// Get creators sorted by name.
    pub fn creators_sorted(&self) -> Vec<&Creator> {
        let mut result: Vec<&Creator> = self.creators.iter().collect();
        result.sort_by(|a, b| a.name.cmp(&b.name));
        result
    }

    /// Get libraries for a creator.
    pub fn libraries_for_creator(&self, creator_id: &str) -> Vec<&Library> {
        self.libraries
            .iter()
            .filter(|l| l.creator_id == creator_id)
            .collect()
    }

    /// Get categories for a library.
    pub fn categories_for_library(&self, library_id: &str) -> Vec<&Category> {
        self.categories
            .iter()
            .filter(|c| c.library_id == library_id)
            .collect()
    }

    /// Get instruments for a category.
    pub fn instruments_for_category(&self, category_id: &str) -> Vec<&BrowserInstrument> {
        self.instruments
            .iter()
            .filter(|i| i.category_id == category_id)
            .collect()
    }

    /// Search instruments by name.
    pub fn search_instruments(&self, query: &str) -> Vec<&BrowserInstrument> {
        let q = query.to_lowercase();
        self.instruments
            .iter()
            .filter(|i| i.name.to_lowercase().contains(&q))
            .collect()
    }
}

/// Supported instrument file extensions.
pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "wav", "aiff", "aif", "flac", "sfz", "dspreset", "nki", "nkm", "nkx", "nkc", "ncw", "nicnt",
    "ewi", "opus",
];

/// Library manager — gerencia diretórios de biblioteca, detecção de instrumentos
/// Library manager — gerencia diretórios de biblioteca, detecção de instrumentos
/// e hierarquia de registro.
pub struct LibraryManager {
    pub collection: LibraryCollection,
    pub library_dirs: Vec<PathBuf>,
    pub detector: FormatDetector,
}

impl Default for LibraryManager {
    fn default() -> Self {
        Self::new()
    }
}

impl LibraryManager {
    pub fn new() -> Self {
        Self {
            collection: LibraryCollection::new(),
            library_dirs: Vec::new(),
            detector: FormatDetector,
        }
    }

    /// Add a library folder and scan for instruments (synchronous).
    pub fn add_library_folder(&mut self, path: &str) -> CoreResult<()> {
        let path_buf = std::path::PathBuf::from(path);
        if self.library_dirs.iter().any(|d| d == &path_buf) {
            return Ok(()); // Already registered
        }
        self.library_dirs.push(path_buf);
        Ok(())
    }

    /// Remove a library folder.
    pub fn remove_library_folder(&mut self, path: &str) -> CoreResult<()> {
        let path_buf = std::path::PathBuf::from(path);
        self.library_dirs.retain(|d| d != &path_buf);
        Ok(())
    }

    /// Scan for instruments (returns paths found).
    pub fn scan_instruments(&mut self) -> CoreResult<Vec<String>> {
        let mut paths = Vec::new();
        for dir in &self.library_dirs {
            Self::collect_supported_files(dir, &mut paths);
        }
        Ok(paths
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect())
    }

    /// Search instruments by name.
    pub fn search(&self, query: &str) -> Vec<&BrowserInstrument> {
        self.collection.search_instruments(query)
    }

    /// Get all creators.
    pub fn creators(&self) -> Vec<&Creator> {
        self.collection.creators_sorted()
    }

    fn collect_supported_files(dir: &std::path::Path, paths: &mut Vec<std::path::PathBuf>) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    Self::collect_supported_files(&path, paths);
                } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                    if SUPPORTED_EXTENSIONS.contains(&ext.to_lowercase().as_str()) {
                        paths.push(path);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_manager_creates() {
        let lm = LibraryManager::new();
        assert_eq!(lm.collection.libraries.len(), 0);
        assert_eq!(lm.collection.instruments.len(), 0);
    }

    #[test]
    fn library_manager_add_and_remove_folder() {
        let mut lm = LibraryManager::new();
        lm.add_library_folder("/tmp/test_lib").unwrap();
        assert_eq!(lm.library_dirs.len(), 1);
        lm.remove_library_folder("/tmp/test_lib").unwrap();
        assert_eq!(lm.library_dirs.len(), 0);
    }
}
