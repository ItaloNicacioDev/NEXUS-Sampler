//! Library management and indexing for NEXUS Sampler.
//!
//! Handles SQLite indexing, folder scanning, favorites, collections,
//! and detection of removed/moved libraries.

#![warn(missing_docs)]

use nexus_core::CoreResult;

/// Library manager placeholder.
pub struct LibraryManager;

impl LibraryManager {
    pub fn new() -> CoreResult<Self> {
        Ok(Self)
    }

    pub fn add_library_folder(&mut self, _path: &str) -> CoreResult<()> {
        Ok(())
    }

    pub fn scan_instruments(&mut self) -> CoreResult<Vec<String>> {
        Ok(vec![])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_manager_creates() {
        let mut lm = LibraryManager::new().unwrap();
        let instruments = lm.scan_instruments().unwrap();
        assert_eq!(instruments.len(), 0);
    }
}
