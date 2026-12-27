//! Settings persistence for NEXUS Sampler.

#![warn(missing_docs)]

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Application settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub sample_rate: u32,
    pub buffer_size: usize,
    pub library_path: PathBuf,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sample_rate: 48000,
            buffer_size: 128,
            library_path: PathBuf::from(""),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_default() {
        let s = Settings::default();
        assert_eq!(s.sample_rate, 48000);
        assert_eq!(s.buffer_size, 128);
    }
}
