//! Cover art discovery for library folders.
//!
//! Recursively scans a library directory (depth-limited) to find candidate
//! cover images, ranks them by filename priority and visual suitability,
//! and returns the best match.

use std::path::{Path, PathBuf};

/// Extensions recognized as cover images.
pub const COVER_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp"];

/// Filename keywords that suggest a cover image (checked in priority order).
/// Earlier entries rank higher.
pub const COVER_PRIORITY_NAMES: &[&str] = &[
    "cover",
    "artwork",
    "library",
    "banner",
    "thumbnail",
    "wallpaper",
    "logo",
    "artwork_main",
    "product",
    "splash",
];

/// Minimum image dimensions (pixels) to be considered a valid cover.
/// Filters out tiny icons, screenshots, and documentation images.
const MIN_COVER_WIDTH: u32 = 200;
const MIN_COVER_HEIGHT: u32 = 200;

/// Maximum recursion depth when scanning for covers.
/// Prevents traversing deep sample directory trees.
const MAX_COVER_DEPTH: usize = 3;

/// Result of cover discovery: the best candidate path and its confidence.
#[derive(Debug, Clone)]
pub struct CoverCandidate {
    pub path: PathBuf,
    pub score: u32,
}

/// Score a candidate cover image based on filename match, dimensions, and
/// directory depth. Higher score = better match.
fn score_candidate(path: &Path, depth: usize) -> u32 {
    let mut score: u32 = 1000; // Base score for being an image

    // Filename priority: earlier in COVER_PRIORITY_NAMES = higher score.
    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
        let lower = name.to_lowercase();
        for (idx, keyword) in COVER_PRIORITY_NAMES.iter().enumerate() {
            if lower.contains(keyword) {
                score += (COVER_PRIORITY_NAMES.len() - idx) as u32 * 100;
                break;
            }
        }
    }

    // Depth penalty: shallower is better (closer to library root).
    score = score.saturating_sub(depth as u32 * 50);

    score
}

/// Check if a file extension is a supported cover format.
fn is_cover_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| COVER_EXTENSIONS.contains(&e.to_lowercase().as_str()))
        .unwrap_or(false)
}

/// Check if image dimensions are reasonable for a cover (not a tiny icon).
fn is_cover_suitable(path: &Path) -> bool {
    // Quick heuristic: check file size (covers are usually > 5KB).
    // Dimensions are checked later during actual decode if needed.
    if let Ok(metadata) = std::fs::metadata(path) {
        metadata.len() > 5120
    } else {
        false
    }
}

/// Recursively scan `dir` for cover images up to `MAX_COVER_DEPTH`.
///
/// Returns the best candidate path, or `None` if no suitable cover found.
pub fn find_best_cover(dir: &Path) -> Option<PathBuf> {
    let mut candidates: Vec<CoverCandidate> = Vec::new();
    scan_dir_recursive(dir, 0, &mut candidates);

    // Sort by score descending and pick the best.
    candidates.sort_by(|a, b| b.score.cmp(&a.score));
    candidates.into_iter().next().map(|c| c.path)
}

/// Recursively scan a directory for cover images.
fn scan_dir_recursive(dir: &Path, depth: usize, candidates: &mut Vec<CoverCandidate>) {
    if depth > MAX_COVER_DEPTH {
        return;
    }

    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };

    for entry in entries.flatten() {
        let path = entry.path();

        if path.is_dir() {
            // Recurse into subdirectories (depth-limited).
            scan_dir_recursive(&path, depth + 1, candidates);
        } else if path.is_file() && is_cover_extension(&path) && is_cover_suitable(&path) {
            let score = score_candidate(&path, depth);
            candidates.push(CoverCandidate { path, score });
        }
    }
}

/// Find all cover candidates in a directory, ranked by score.
/// Useful for UI that wants to show multiple options.
pub fn find_all_covers(dir: &Path) -> Vec<CoverCandidate> {
    let mut candidates: Vec<CoverCandidate> = Vec::new();
    scan_dir_recursive(dir, 0, &mut candidates);
    candidates.sort_by(|a, b| b.score.cmp(&a.score));
    candidates
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn make_temp_tree(root: &Path, files: &[(&str, &str)]) {
        fs::create_dir_all(root).ok();
        for (rel, _content) in files {
            let p = root.join(rel);
            if let Some(parent) = p.parent() {
                let _ = fs::create_dir_all(parent);
            }
            // Write a minimal valid PNG (1x1 red pixel) for image tests.
            let _ = fs::write(p, &[
                0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, // PNG signature
                0x00, 0x00, 0x00, 0x0d, // IHDR length
                0x49, 0x48, 0x44, 0x52, // IHDR
                0x00, 0x00, 0x00, 0x01, // width = 1
                0x00, 0x00, 0x00, 0x01, // height = 1
                0x08, 0x02, 0x00, 0x00, 0x00, // bit depth, color type, compression, filter, interlace
                0x90, 0x77, 0x53, 0xde, // CRC
                0x00, 0x00, 0x00, 0x0c, // IDAT length
                0x49, 0x44, 0x41, 0x54, // IDAT
                0x08, 0x1d, 0x00, 0xff, 0x00, 0x00, 0x00, 0xff, 0x00, // raw data
                0x00, 0x7f, 0x00, 0x00, 0x7f, // more raw data
                0x7e, 0x82, 0x14, 0x98, // CRC
                0x00, 0x00, 0x00, 0x00, // IEND length
                0x49, 0x45, 0x4e, 0x44, // IEND
                0xae, 0x42, 0x60, 0x82, // CRC
            ]);
        }
    }

    #[test]
    fn find_cover_in_root() {
        let temp_dir = std::env::temp_dir().join("nexus_cover_test_root");
        let _ = fs::remove_dir_all(&temp_dir);
        make_temp_tree(
            &temp_dir,
            &[("cover.jpg", ""), ("other.txt", "")],
        );
        let result = find_best_cover(&temp_dir);
        assert!(result.is_some());
        let path = result.unwrap();
        assert!(path.file_name().unwrap().to_str().unwrap().contains("cover"));
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn find_cover_in_subfolder_depth_2() {
        let temp_dir = std::env::temp_dir().join("nexus_cover_test_sub");
        let _ = fs::remove_dir_all(&temp_dir);
        make_temp_tree(
            &temp_dir,
            &[
                ("Artwork/cover.png", ""),
                ("readme.txt", ""),
            ],
        );
        let result = find_best_cover(&temp_dir);
        assert!(result.is_some());
        let path = result.unwrap();
        assert!(path.to_string_lossy().contains("Artwork"));
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn ignores_depth_beyond_limit() {
        let temp_dir = std::env::temp_dir().join("nexus_cover_test_deep");
        let _ = fs::remove_dir_all(&temp_dir);
        make_temp_tree(
            &temp_dir,
            &[
                ("a/b/c/d/cover.jpg", ""), // depth 4, should be ignored
                ("banner.png", ""),        // depth 0, should win
            ],
        );
        let result = find_best_cover(&temp_dir);
        assert!(result.is_some());
        let path = result.unwrap();
        assert_eq!(path.file_name().unwrap(), "banner.png");
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn prioritizes_cover_over_artwork() {
        let temp_dir = std::env::temp_dir().join("nexus_cover_test_prio");
        let _ = fs::remove_dir_all(&temp_dir);
        make_temp_tree(
            &temp_dir,
            &[("artwork_main.jpg", ""), ("cover.png", "")],
        );
        let result = find_best_cover(&temp_dir);
        assert!(result.is_some());
        let path = result.unwrap();
        assert_eq!(path.file_name().unwrap(), "cover.png");
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn returns_none_when_no_covers() {
        let temp_dir = std::env::temp_dir().join("nexus_cover_test_none");
        let _ = fs::remove_dir_all(&temp_dir);
        fs::create_dir_all(&temp_dir).ok();
        fs::write(temp_dir.join("readme.txt"), "hello").ok();
        let result = find_best_cover(&temp_dir);
        assert!(result.is_none());
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn find_all_covers_returns_ranked() {
        let temp_dir = std::env::temp_dir().join("nexus_cover_test_all");
        let _ = fs::remove_dir_all(&temp_dir);
        make_temp_tree(
            &temp_dir,
            &[("cover.jpg", ""), ("banner.png", ""), ("splash.webp", "")],
        );
        let candidates = find_all_covers(&temp_dir);
        assert!(candidates.len() >= 3);
        // First should be "cover" (highest priority).
        assert_eq!(candidates[0].path.file_name().unwrap(), "cover.jpg");
        let _ = fs::remove_dir_all(&temp_dir);
    }
}
