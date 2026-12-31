//! Persistent cover storage and manifest.
//!
//! Manages copying discovered covers into a managed directory
//! (`library_covers/<format>/`), tracking cover metadata in a manifest
//! (`cover_manifest.json`), and persisting manual cover selections.

use crate::ui::library::models::Library;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Metadata for a single library cover.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoverInfo {
    /// Stable library ID.
    pub library_id: String,
    /// Path to the stored cover file (in library_covers/).
    pub cover_path: PathBuf,
    /// Original source path or URL.
    pub source: String,
    /// Image width in pixels (if known).
    pub width: Option<u32>,
    /// Image height in pixels (if known).
    pub height: Option<u32>,
    /// Unix timestamp when the cover was indexed.
    pub indexed_at: u64,
    /// Whether the cover was manually selected by the user.
    pub is_manual: bool,
}

/// Manifest of all library covers.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CoverManifest {
    pub covers: HashMap<String, CoverInfo>,
}

impl CoverManifest {
    pub fn new() -> Self {
        Self {
            covers: HashMap::new(),
        }
    }

    /// Get cover info for a library, if any.
    pub fn get(&self, library_id: &str) -> Option<&CoverInfo> {
        self.covers.get(library_id)
    }

    /// Insert or update cover info for a library.
    pub fn insert(&mut self, library_id: String, info: CoverInfo) {
        self.covers.insert(library_id, info);
    }

    /// Remove cover info for a library.
    pub fn remove(&mut self, library_id: &str) {
        self.covers.remove(library_id);
    }
}

/// Manages persistent cover storage: copying covers to a managed directory
/// and tracking metadata in a manifest.
pub struct CoverStore {
    config_dir: PathBuf,
    manifest_file: PathBuf,
    covers_dir: PathBuf,
    manifest: CoverManifest,
}

impl CoverStore {
    /// Create a new CoverStore pointing at `config_dir`.
    pub fn new(config_dir: PathBuf) -> Self {
        let covers_dir = config_dir.join("library_covers");
        let manifest_file = config_dir.join("library_index").join("cover_manifest.json");
        Self {
            config_dir,
            manifest_file,
            covers_dir,
            manifest: CoverManifest::new(),
        }
    }

    /// Ensure all required directories exist.
    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.covers_dir)?;
        for fmt in ["kontakt", "eastwest", "decent_sampler", "sfz", "audio"] {
            std::fs::create_dir_all(self.covers_dir.join(fmt))?;
        }
        if let Some(parent) = self.manifest_file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        Ok(())
    }

    /// Load the manifest from disk.
    pub fn load(&mut self) -> std::io::Result<()> {
        if !self.manifest_file.exists() {
            self.manifest = CoverManifest::new();
            return Ok(());
        }
        let json = std::fs::read_to_string(&self.manifest_file)?;
        self.manifest = serde_json::from_str(&json)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;
        Ok(())
    }

    /// Save the manifest to disk.
    pub fn save(&self) -> std::io::Result<()> {
        self.ensure_dirs()?;
        let json = serde_json::to_string_pretty(&self.manifest)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;
        std::fs::write(&self.manifest_file, json)
    }

    /// Copy a discovered cover into the managed directory and register it.
    ///
    /// `format_hint` is used to select the subdirectory (e.g. "kontakt", "audio").
    /// Returns the new stored path.
    pub fn register_cover(
        &mut self,
        library_id: &str,
        source_path: &Path,
        format_hint: &str,
        is_manual: bool,
    ) -> std::io::Result<Option<PathBuf>> {
        self.ensure_dirs()?;

        // Determine destination filename.
        let ext = source_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("png");
        let dest_name = format!("{}.{}", library_id, ext);
        let dest_dir = self.covers_dir.join(format_hint);
        std::fs::create_dir_all(&dest_dir)?;
        let dest_path = dest_dir.join(&dest_name);

        // Copy the file (skip if already the same).
        if source_path != &dest_path {
            if let Err(e) = std::fs::copy(source_path, &dest_path) {
                eprintln!("Falha ao copiar capa para {:?}: {}", dest_path, e);
                return Ok(None);
            }
        }

        // Get dimensions if possible.
        let (width, height) = image_dimensions(source_path);

        let indexed_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let info = CoverInfo {
            library_id: library_id.to_string(),
            cover_path: dest_path.clone(),
            source: source_path.to_string_lossy().to_string(),
            width,
            height,
            indexed_at,
            is_manual,
        };

        self.manifest.insert(library_id.to_string(), info);
        Ok(Some(dest_path))
    }

    /// Remove a cover from storage and manifest.
    pub fn remove_cover(&mut self, library_id: &str) -> std::io::Result<()> {
        if let Some(info) = self.manifest.get(library_id) {
            let _ = std::fs::remove_file(&info.cover_path);
        }
        self.manifest.remove(library_id);
        self.save()
    }

    /// Get the stored cover path for a library, if it exists on disk.
    pub fn stored_cover_path(&self, library_id: &str) -> Option<PathBuf> {
        self.manifest
            .get(library_id)
            .filter(|info| info.cover_path.exists())
            .map(|info| info.cover_path.clone())
    }

    /// Clear all covers (for testing or reset).
    #[cfg(test)]
    pub fn clear(&mut self) {
        self.manifest = CoverManifest::new();
    }

    /// Get a reference to the manifest (for inspection).
    pub fn manifest(&self) -> &CoverManifest {
        &self.manifest
    }
}

/// Try to read image dimensions from a file. Returns (width, height) or None.
fn image_dimensions(path: &Path) -> (Option<u32>, Option<u32>) {
    match image::ImageReader::open(path).and_then(|r| r.into_dimensions()) {
        Ok((w, h, _)) => (Some(w), Some(h)),
        Err(_) => (None, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::fs;

    fn write_dummy_image(path: &Path) -> std::io::Result<()> {
        // Write a minimal valid PNG (1x1 red pixel) large enough to pass
        // cover suitability checks.
        let png_data: &[u8] = &[
            0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a,
            0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
            0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
            0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
            0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41,
            0x54, 0x08, 0x1d, 0x00, 0xff, 0x00, 0x00, 0x00,
            0xff, 0x00, 0x00, 0x7f, 0x00, 0x00, 0x7f, 0x7e,
            0x82, 0x14, 0x98, 0x00, 0x00, 0x00, 0x00, 0x49,
            0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
        ];
        // Pad to > 5KB to pass suitability checks.
        let mut data = Vec::with_capacity(6000);
        data.extend_from_slice(png_data);
        data.resize(6000, 0);
        fs::write(path, data)
    }

    #[test]
    fn cover_store_round_trip() {
        let temp_dir = env::temp_dir().join("nexus_cover_store_test");
        let _ = fs::remove_dir_all(&temp_dir);
        fs::create_dir_all(&temp_dir).unwrap();

        let mut store = CoverStore::new(temp_dir.clone());
        store.ensure_dirs().unwrap();

        // Create a dummy source cover.
        let source = temp_dir.join("source_cover.png");
        write_dummy_image(&source).unwrap();

        // Register it.
        let result = store.register_cover("lib_1", &source, "kontakt", false);
        assert!(result.is_ok());
        let dest = result.unwrap().unwrap();
        assert!(dest.exists());

        // Save and reload.
        store.save().unwrap();
        let mut store2 = CoverStore::new(temp_dir.clone());
        store2.load().unwrap();

        let restored = store2.stored_cover_path("lib_1");
        assert!(restored.is_some());
        assert_eq!(restored.unwrap(), dest);

        // Remove cover.
        store2.remove_cover("lib_1").unwrap();
        assert!(store2.stored_cover_path("lib_1").is_none());

        // Cleanup.
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn cover_info_default_fields() {
        let temp_dir = env::temp_dir().join("nexus_cover_info_test");
        let _ = fs::remove_dir_all(&temp_dir);
        fs::create_dir_all(&temp_dir).unwrap();

        let mut store = CoverStore::new(temp_dir.clone());
        store.ensure_dirs().unwrap();

        let source = temp_dir.join("test.png");
        write_dummy_image(&source).unwrap();

        store.register_cover("lib_2", &source, "audio", true).unwrap();
        let info = store.manifest().get("lib_2").unwrap();
        assert!(info.is_manual);
        // Format is encoded in the directory path, not the struct.
        let audio_dir = temp_dir.join("library_covers").join("audio");
        assert!(audio_dir.join("lib_2.png").exists());

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
