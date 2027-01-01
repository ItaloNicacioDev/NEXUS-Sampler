//! Library manager service.
//!
//! Manages library directories, instrument detection, and hierarchy registration.
//! Integrates with `nexus-format-readers` format detection and `nexus-instrument-engine`.

use crate::ui::library::models::{
    BrowserInstrument, Category, Creator, Library, LibraryCollection,
};
use crate::ui::services::cover_find::find_best_cover;
use nexus_instrument_engine::FormatDetector;
use std::path::PathBuf;

/// Supported instrument file extensions.
pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "wav", "aiff", "aif", "flac", "sfz", "dspreset", "nki", "nkm", "nkx", "nkc", "ncw", "nicnt",
    "ewi", "opus",
];

/// Manager for library directories and instrument discovery.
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

    /// Add a library directory and scan for instruments (synchronous).
    ///
    /// Duplicates are skipped: registering the same directory twice is a
    /// no-op.
    pub fn add_library_dir(&mut self, dir: PathBuf) {
        if self.has_library_dir(&dir) {
            return; // Already registered
        }
        let mut paths = Vec::new();
        Self::collect_supported_files(&dir, &mut paths);
        let cover = find_best_cover(&dir);
        self.register_library(&dir, cover, paths);
    }

    /// Whether a directory is already registered as a library.
    pub fn has_library_dir(&self, dir: &std::path::Path) -> bool {
        self.library_dirs.iter().any(|d| d == dir)
    }

    /// Register a scanned folder as a library.
    ///
    /// One [`Library`] per folder (named after the folder, with the cover
    /// art when present); one [`BrowserInstrument`] per compatible file.
    /// Returns the number of instruments actually added — duplicates (same
    /// directory or same file path) are skipped.
    pub fn register_library(
        &mut self,
        dir: &PathBuf,
        cover: Option<PathBuf>,
        instrument_paths: Vec<PathBuf>,
    ) -> usize {
        if self.has_library_dir(dir) {
            return 0;
        }

        let dir_str = dir.to_string_lossy().to_string();
        let lib_name = dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Biblioteca")
            .to_string();
        let lib_id = format!("lib_{}", hash_str(&dir_str));
        let category_id = format!("cat_{}", lib_id);

        let creator = self
            .collection
            .creators
            .iter()
            .find(|c| c.name == "Unknown")
            .cloned()
            .unwrap_or_else(|| Creator {
                id: "creator_unknown".to_string(),
                name: "Unknown".to_string(),
                cover_path: None,
                library_ids: vec![],
            });

        let mut library = Library {
            id: lib_id.clone(),
            creator_id: creator.id.clone(),
            name: lib_name,
            cover_path: cover,
            description: None,
            category_ids: vec![category_id.clone()],
            instrument_ids: Vec::new(),
        };
        let mut category = Category {
            id: category_id.clone(),
            library_id: lib_id.clone(),
            name: "Todos".to_string(),
            instrument_ids: Vec::new(),
        };

        let mut added = 0usize;
        for path in instrument_paths {
            // Skip duplicate files (same path already registered)
            if self
                .collection
                .instruments
                .iter()
                .any(|i| i.file_path == path)
            {
                continue;
            }
            let path_str = path.to_string_lossy().to_string();
            let format = self
                .detector
                .detect_from_extension(&path_str)
                .map(|f| format!("{:?}", f))
                .unwrap_or_else(|| "Unknown".to_string());
            let name = path
                .file_stem()
                .and_then(|n| n.to_str())
                .unwrap_or("Unknown")
                .to_string();
            let instrument_id = format!("inst_{}", hash_str(&path_str));

            self.collection.instruments.push(BrowserInstrument {
                id: instrument_id.clone(),
                category_id: category_id.clone(),
                name,
                instrument_type: "Sample".to_string(),
                format,
                library_id: lib_id.clone(),
                creator_id: creator.id.clone(),
                file_path: path,
                articulation_names: vec![],
            });
            library.instrument_ids.push(instrument_id.clone());
            category.instrument_ids.push(instrument_id);
            added += 1;
        }

        self.collection.libraries.push(library);
        self.collection.categories.push(category);
        self.library_dirs.push(dir.clone());
        added
    }

    /// Remove a library directory.
    pub fn remove_library_dir(&mut self, dir: &PathBuf) {
        self.library_dirs.retain(|d| d != dir);
        // Instruments from this dir would need to be removed too;
        // for now we mark them by path prefix.
        self.collection
            .instruments
            .retain(|i| !i.file_path.starts_with(dir));
    }

    /// Recursively collect supported instrument files under `dir`.
    fn collect_supported_files(dir: &PathBuf, paths: &mut Vec<PathBuf>) {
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

    /// Search instruments by query.
    pub fn search(&self, query: &str) -> Vec<&BrowserInstrument> {
        self.collection.search_instruments(query)
    }

    /// Get all creators.
    pub fn creators(&self) -> Vec<&Creator> {
        self.collection.creators_sorted()
    }
}

/// Stable hash for id generation (deterministic across runs).
pub fn hash_str(s: &str) -> u64 {
    s.bytes()
        .fold(0u64, |acc, b| acc.wrapping_add(b as u64).wrapping_mul(31))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_library_creates_one_library_per_folder() {
        let mut manager = LibraryManager::new();
        let dir = PathBuf::from("/samples/Piano Grandes");
        let paths = vec![PathBuf::from("/samples/Piano Grandes/piano.wav")];
        let added = manager.register_library(&dir, None, paths);
        assert_eq!(added, 1);
        assert_eq!(manager.collection.libraries.len(), 1);
        assert_eq!(manager.collection.libraries[0].name, "Piano Grandes");
        assert_eq!(manager.collection.instruments.len(), 1);

        // Re-registering the same folder must not duplicate
        let added = manager.register_library(
            &dir,
            None,
            vec![PathBuf::from("/samples/Piano Grandes/piano.wav")],
        );
        assert_eq!(added, 0);
        assert_eq!(manager.collection.libraries.len(), 1);
        assert!(manager.has_library_dir(&dir));
    }

    #[test]
    fn register_library_skips_duplicate_files() {
        let mut manager = LibraryManager::new();
        let dir = PathBuf::from("/samples/Lib");
        let path = PathBuf::from("/samples/Lib/a.wav");
        manager.register_library(&dir, None, vec![path.clone()]);
        // Different folder, same file path: instrument must not duplicate
        let other = PathBuf::from("/samples/Outra");
        let added = manager.register_library(&other, None, vec![path]);
        assert_eq!(added, 0);
    }

    #[test]
    fn library_manager_default() {
        let manager = LibraryManager::new();
        assert!(manager.collection.creators.is_empty());
        assert!(manager.collection.instruments.is_empty());
    }

    #[test]
    fn supported_extensions_include_all_formats() {
        assert!(SUPPORTED_EXTENSIONS.contains(&"wav"));
        assert!(SUPPORTED_EXTENSIONS.contains(&"sfz"));
        assert!(SUPPORTED_EXTENSIONS.contains(&"dspreset"));
        assert!(SUPPORTED_EXTENSIONS.contains(&"nki"));
        assert!(SUPPORTED_EXTENSIONS.contains(&"ewi"));
    }

    #[test]
    fn search_instruments() {
        let mut manager = LibraryManager::new();
        // Add a mock instrument directly to collection
        manager.collection.instruments.push(BrowserInstrument {
            id: "inst_1".to_string(),
            category_id: "cat_1".to_string(),
            name: "Test Piano".to_string(),
            instrument_type: "Sample".to_string(),
            format: "Wav".to_string(),
            library_id: "lib_1".to_string(),
            creator_id: "creator_1".to_string(),
            file_path: PathBuf::from("/samples/piano.wav"),
            articulation_names: vec![],
        });

        let results = manager.search("piano");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "Test Piano");

        let results = manager.search("guitar");
        assert_eq!(results.len(), 0);
    }
}
