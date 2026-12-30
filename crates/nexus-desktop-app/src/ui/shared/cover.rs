//! Cover art loading and texture caching.
//!
//! Cover images ("capas") are looked up inside library folders and decoded
//! once, then cached as egui textures for the rest of the session.

use egui::{Color32, Context, FontId, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Common cover art file names searched inside a library folder root.
pub const COVER_FILE_NAMES: &[&str] = &[
    "cover.jpg",
    "cover.jpeg",
    "cover.png",
    "folder.jpg",
    "folder.jpeg",
    "folder.png",
    "front.jpg",
    "front.jpeg",
    "front.png",
    "artwork.jpg",
    "artwork.jpeg",
    "artwork.png",
    "capa.jpg",
    "capa.jpeg",
    "capa.png",
];

/// Finds a cover image inside a library folder root (case-insensitive).
pub fn find_cover_in_dir(dir: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            let lower = name.to_lowercase();
            if COVER_FILE_NAMES.contains(&lower.as_str()) {
                return Some(path);
            }
        }
    }
    None
}

/// Decodes a cover image file into an RGBA [`egui::ColorImage`].
pub fn decode_cover(path: &Path) -> Option<egui::ColorImage> {
    let img = image::open(path).ok()?;
    let rgba = img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(
        size,
        rgba.as_raw(),
    ))
}

/// Cache of decoded cover textures keyed by file path.
#[derive(Default)]
pub struct CoverCache {
    textures: HashMap<PathBuf, TextureHandle>,
}

impl CoverCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Get (or decode and upload) the texture for a cover path.
    ///
    /// Decoding happens once per path; afterwards the cached texture is
    /// returned every frame.
    pub fn get(&mut self, ctx: &Context, path: &Path) -> Option<TextureHandle> {
        if let Some(tex) = self.textures.get(path) {
            return Some(tex.clone());
        }
        let image = decode_cover(path)?;
        let name = format!("capa_{}", path.to_string_lossy());
        let tex = ctx.load_texture(name, image, TextureOptions::default());
        self.textures.insert(path.to_path_buf(), tex.clone());
        Some(tex)
    }
}

/// Truncates `text` so its rendered width fits `max_w`, appending "…".
///
/// Uses the painter's font metrics so wrapping is not needed for single-line
/// card labels.
pub fn truncate_to_width(painter: &egui::Painter, text: &str, font: FontId, max_w: f32) -> String {
    let fits = |s: &str| {
        painter
            .layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE)
            .size()
            .x
            <= max_w
    };
    if fits(text) {
        return text.to_string();
    }
    let mut s: String = text.to_string();
    while s.len() > 1 {
        s.pop();
        let candidate = format!("{}…", s);
        if fits(&candidate) {
            return candidate;
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_file_names_include_common_names() {
        assert!(COVER_FILE_NAMES.contains(&"cover.jpg"));
        assert!(COVER_FILE_NAMES.contains(&"folder.png"));
        assert!(COVER_FILE_NAMES.contains(&"capa.jpeg"));
    }

    #[test]
    fn cover_cache_starts_empty() {
        let cache = CoverCache::new();
        assert!(cache.textures.is_empty());
    }
}
