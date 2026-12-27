//! Kontakt format compatibility layer for NEXUS Sampler.
//!
//! This crate is prepared for future implementation of NKI, NKM, NCW and NICNT
//! parsing. The engine is designed to not be limited to WAV or SFZ.

#![warn(missing_docs)]

use nexus_core::CoreResult;

/// Placeholder for future Kontakt instrument parsing.
pub struct KontaktCompat;

impl KontaktCompat {
    pub fn new() -> Self {
        Self
    }

    pub fn is_format_supported(&self, _extension: &str) -> bool {
        // NKI, NKM, NCW will be supported in future phases
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kontakt_compat_creates() {
        let _kc = KontaktCompat::new();
    }

    #[test]
    fn nki_not_yet_supported() {
        let kc = KontaktCompat::new();
        assert!(!kc.is_format_supported("nki"));
    }
}
