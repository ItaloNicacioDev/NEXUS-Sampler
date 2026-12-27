//! Standardized format readers for NEXUS Sampler.
//!
//! This crate implements the `SampleReader` and `InstrumentReader` traits
//! defined in `nexus-core` for WAV, AIFF, FLAC, SFZ, SF2 and other formats.

#![warn(missing_docs)]

use nexus_core::{CoreResult, InstrumentDefinition, Sample, SampleMetadata};
use std::path::Path;

/// WAV sample reader (via hound or symphonia fallback).
pub struct WavReader {
    path: String,
}

impl WavReader {
    pub fn open(path: &str) -> CoreResult<Self> {
        if !Path::new(path).exists() {
            return Err(nnexus_core::CoreError::SampleNotFound(path.to_string()));
        }
        Ok(Self { path: path.to_string() })
    }
}

impl nexus_core::SampleReader for WavReader {
    fn read_metadata(&mut self) -> CoreResult<SampleMetadata> {
        // Implementado em fases posteriores
        Err(nnexus_core::CoreError::UnsupportedFormat("WAV metadata".to_string()))
    }

    fn read_pcm_frames(&mut self, _buffer: &mut [Sample]) -> CoreResult<usize> {
        Ok(0)
    }

    fn seek(&mut self, _frame: u64) -> CoreResult<u64> {
        Ok(0)
    }

    fn sample_rate(&self) -> u32 {
        44100
    }

    fn channels(&self) -> u16 {
        2
    }

    fn total_frames(&self) -> u64 {
        0
    }
}

/// SFZ instrument reader.
pub struct SfzReader;

impl nexus_core::InstrumentReader for SfzReader {
    fn read_instrument(&mut self) -> CoreResult<InstrumentDefinition> {
        Err(nnexus_core::CoreError::UnsupportedFormat("SFZ".to_string()))
    }

    fn supported_extensions() -> &'static [&'static str] {
        &["sfz"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sfz_supported_extensions() {
        assert!(SfzReader::supported_extensions().contains(&"sfz"));
    }
}
