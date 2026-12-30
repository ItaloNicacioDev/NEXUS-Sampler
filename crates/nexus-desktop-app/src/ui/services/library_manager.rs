//! Library manager service.
//!
//! Manages library directories, instrument detection, and hierarchy registration.
//! Integrates with `nexus-format-readers` format detection and `nexus-instrument-engine`.

use crate::ui::library::models::{
    BrowserInstrument, Category, Creator, Library, LibraryCollection,
};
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

    /// Add a library directory and scan for instruments.
    pub fn add_library_dir(&mut self, dir: PathBuf) {
        if self.library_dirs.iter().any(|d| d == &dir) {
            return; // Already registered
        }
        self.library_dirs.push(dir.clone());
        self.scan_directory(&dir);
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

    /// Scan a directory recursively for supported instrument files.
    fn scan_directory(&mut self, dir: &PathBuf) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    self.scan_directory(&path);
                } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                    if SUPPORTED_EXTENSIONS.contains(&ext.to_lowercase().as_str()) {
                        self.register_instrument_from_path(&path);
                    }
                }
            }
        }
    }

    /// Register a single instrument file path into the collection.
    fn register_instrument_from_path(&mut self, path: &PathBuf) {
        let path_str = path.to_string_lossy().to_string();
        let format = self
            .detector
            .detect_from_extension(&path_str)
            .map(|f| format!("{:?}", f))
            .unwrap_or_else(|| "Unknown".to_string());

        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Unknown")
            .to_string();

        let instrument_id = format!(
            "inst_{}",
            path_str
                .bytes()
                .fold(0u64, |acc, b| acc.wrapping_add(b as u64) * 31)
        );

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

        let library_id = format!("lib_{}", instrument_id);
        let library = Library {
            id: library_id.clone(),
            creator_id: creator.id.clone(),
            name: "Unknown Library".to_string(),
            cover_path: None,
            description: None,
            category_ids: vec![],
            instrument_ids: vec![instrument_id.clone()],
        };

        let category_id = format!("cat_{}", instrument_id);
        let category = Category {
            id: category_id.clone(),
            library_id: library_id.clone(),
            name: "Uncategorized".to_string(),
            instrument_ids: vec![instrument_id.clone()],
        };

        let browser_instrument = BrowserInstrument {
            id: instrument_id.clone(),
            category_id,
            name,
            instrument_type: "Sample".to_string(),
            format,
            library_id,
            creator_id: creator.id.clone(),
            file_path: path.clone(),
            articulation_names: vec![],
        };

        // Only add if not already present
        if !self
            .collection
            .instruments
            .iter()
            .any(|i| i.file_path == *path)
        {
            self.collection.instruments.push(browser_instrument);
            self.collection.libraries.push(library);
            self.collection.categories.push(category);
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

#[cfg(test)]
mod tests {
    use super::*;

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
