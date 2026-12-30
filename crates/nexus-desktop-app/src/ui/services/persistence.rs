//! Persistence service for library state.
//!
//! Saves creators, libraries, categories, instruments, favorites, recents,
//! and preferences to disk so state survives app restarts.

use crate::ui::library::models::LibraryCollection;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Persisted application state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppState {
    pub library_collection: LibraryCollection,
    pub favorite_instrument_ids: Vec<String>,
    pub recent_instrument_ids: Vec<String>,
    pub library_dirs: Vec<PathBuf>,
    pub window_size: Option<[f32; 2]>,
    pub theme_variant: String,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            library_collection: LibraryCollection::new(),
            favorite_instrument_ids: Vec::new(),
            recent_instrument_ids: Vec::new(),
            library_dirs: Vec::new(),
            window_size: None,
            theme_variant: "dark".to_string(),
        }
    }
}

/// Persistence manager for reading/writing app state to disk.
pub struct PersistenceManager {
    config_dir: PathBuf,
    state_file: PathBuf,
}

impl PersistenceManager {
    pub fn new(config_dir: PathBuf) -> Self {
        let state_file = config_dir.join("app_state.json");
        Self {
            config_dir,
            state_file,
        }
    }

    /// Ensure the config directory exists.
    pub fn ensure_dir(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.config_dir)
    }

    /// Save app state to disk.
    pub fn save(&self, state: &AppState) -> std::io::Result<()> {
        self.ensure_dir()?;
        let json = serde_json::to_string_pretty(state)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;
        std::fs::write(&self.state_file, json)
    }

    /// Load app state from disk.
    pub fn load(&self) -> std::io::Result<AppState> {
        if !self.state_file.exists() {
            return Ok(AppState::default());
        }
        let json = std::fs::read_to_string(&self.state_file)?;
        let state: AppState = serde_json::from_str(&json)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;
        Ok(state)
    }

    /// Check if state file exists.
    pub fn has_saved_state(&self) -> bool {
        self.state_file.exists()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn persistence_manager_round_trip() {
        let temp_dir = env::temp_dir().join("nexus_persistence_test");
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).unwrap();

        let pm = PersistenceManager::new(temp_dir.clone());

        let mut state = AppState::default();
        state.library_dirs.push(PathBuf::from("/samples/library"));
        state.favorite_instrument_ids.push("inst_1".to_string());
        state.window_size = Some([1400.0, 900.0]);

        pm.save(&state).unwrap();
        assert!(pm.has_saved_state());

        let loaded = pm.load().unwrap();
        assert_eq!(loaded.library_dirs, state.library_dirs);
        assert_eq!(
            loaded.favorite_instrument_ids,
            state.favorite_instrument_ids
        );
        assert_eq!(loaded.window_size, state.window_size);

        // Cleanup
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn persistence_manager_no_file_returns_default() {
        let temp_dir = env::temp_dir().join("nexus_persistence_test_none");
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).unwrap();

        let pm = PersistenceManager::new(temp_dir.clone());
        assert!(!pm.has_saved_state());
        let state = pm.load().unwrap();
        assert!(state.library_dirs.is_empty());
        assert_eq!(state.theme_variant, "dark");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
