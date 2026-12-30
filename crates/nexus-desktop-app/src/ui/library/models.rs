//! Library browser data models.
//!
//! Hierarchy: Creator → Library → Category → Instrument.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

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

/// State of the library browser navigation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryBrowserState {
    Creators,
    Library(String),                    // creator_id
    Category(String, String),           // (creator_id, library_id)
    Instrument(String, String, String), // (creator_id, library_id, category_id)
}
impl Default for LibraryBrowserState {
    fn default() -> Self {
        Self::Creators
    }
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
