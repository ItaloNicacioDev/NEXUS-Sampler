//! Standardized format readers for NEXUS Sampler.
//!
//! This crate implements the `SampleReader` and `InstrumentReader` traits
//! defined in `nexus-core` for WAV, AIFF, FLAC, SFZ, SF2 and other formats.

#![warn(missing_docs)]

use hound;
use nexus_core::{CoreResult, InstrumentDefinition, Sample, SampleMetadata};
use std::io::{Cursor, Read, Seek};
use std::path::Path;

/// WAV sample reader using Symphonia (with hound fallback).
pub struct WavReader {
    path: String,
    sample_rate: u32,
    channels: u16,
    total_frames: u64,
    bit_depth: Option<u16>,
    data_cursor: Cursor<Vec<u8>>,
}

impl WavReader {
    pub fn open(path: &str) -> CoreResult<Self> {
        if !Path::new(path).exists() {
            return Err(nexus_core::CoreError::SampleNotFound(path.to_string()));
        }

        // Try hound first for simple PCM WAV
        if let Ok(mut reader) = hound::WavReader::open(path) {
            let spec = reader.spec();
            let sample_rate = spec.sample_rate;
            let channels = spec.channels as u16;
            let bit_depth = match spec.bits_per_sample {
                16 => Some(16),
                24 => Some(24),
                32 => Some(32),
                _ => None,
            };

            // Read all samples into memory (for now; streaming comes later)
            let mut samples: Vec<f32> = Vec::new();
            match spec.sample_format {
                hound::SampleFormat::Int => {
                    for s in reader.samples::<i16>() {
                        if let Ok(s) = s {
                            samples.push(s as f32 / i16::MAX as f32);
                        }
                    }
                }
                hound::SampleFormat::Float => {
                    for s in reader.samples::<f32>() {
                        if let Ok(s) = s {
                            samples.push(s);
                        }
                    }
                }
            }

            let frames_per_channel = samples.len() / channels as usize;
            let total_frames = frames_per_channel as u64;

            return Ok(Self {
                path: path.to_string(),
                sample_rate,
                channels,
                total_frames,
                bit_depth,
                data_cursor: Cursor::new(
                    samples
                        .iter()
                        .flat_map(|s| s.to_le_bytes())
                        .collect::<Vec<u8>>(),
                ),
            });
        }

        // Fallback: try symphonia
        Err(nexus_core::CoreError::UnsupportedFormat(
            "WAV: hound failed and symphonia not yet integrated".to_string(),
        ))
    }
}

impl nexus_core::SampleReader for WavReader {
    fn read_metadata(&mut self) -> CoreResult<SampleMetadata> {
        Ok(SampleMetadata {
            sample_rate: self.sample_rate,
            channels: self.channels,
            total_frames: self.total_frames,
            duration_seconds: self.total_frames as f32 / self.sample_rate as f32,
            bit_depth: self.bit_depth,
        })
    }

    fn read_pcm_frames(&mut self, buffer: &mut [Sample]) -> CoreResult<usize> {
        let bytes_needed = buffer.len() * 4; // f32 = 4 bytes
        let bytes_available = self.data_cursor.get_ref().len() - self.data_cursor.position() as usize;
        let bytes_to_read = bytes_needed.min(bytes_available);

        if bytes_to_read == 0 {
            return Ok(0);
        }

        let mut frame_buf = vec![0u8; bytes_to_read];
        self.data_cursor.read_exact(&mut frame_buf)?;

        let frames = bytes_to_read / 4;
        for i in 0..frames {
            let offset = i * 4;
            buffer[i] = f32::from_le_bytes([
                frame_buf[offset],
                frame_buf[offset + 1],
                frame_buf[offset + 2],
                frame_buf[offset + 3],
            ]);
        }

        Ok(frames)
    }

    fn seek(&mut self, frame: u64) -> CoreResult<u64> {
        let byte_pos = frame * self.channels as u64 * 4;
        self.data_cursor.set_position(byte_pos);
        Ok(frame)
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn channels(&self) -> u16 {
        self.channels
    }

    fn total_frames(&self) -> u64 {
        self.total_frames
    }
}

/// SFZ instrument reader.
pub struct SfzReader;

impl nexus_core::InstrumentReader for SfzReader {
    fn read_instrument(&mut self) -> CoreResult<InstrumentDefinition> {
        Err(nexus_core::CoreError::UnsupportedFormat("SFZ".to_string()))
    }

    fn supported_extensions() -> &'static [&'static str] {
        &["sfz"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nexus_core::{InstrumentReader, SampleReader};
    use std::io::Write;

    fn create_test_wav(path: &str) {
        // Create a simple WAV file: 1 second of 440 Hz sine wave, stereo, 44100 Hz, 16-bit
        let sample_rate: u32 = 44100;
        let channels: u16 = 2;
        let bits_per_sample: u16 = 16;
        let byte_rate = sample_rate * channels as u32 * (bits_per_sample / 8) as u32;
        let block_align = channels * (bits_per_sample / 8);
        let num_samples = sample_rate; // 1 second
        let data_size = num_samples as u32 * block_align as u32;
        let file_size = 36 + data_size;

        let mut wav = Vec::new();
        // RIFF header
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&file_size.to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        // fmt chunk
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&16u32.to_le_bytes()); // chunk size
        wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
        wav.extend_from_slice(&channels.to_le_bytes());
        wav.extend_from_slice(&sample_rate.to_le_bytes());
        wav.extend_from_slice(&byte_rate.to_le_bytes());
        wav.extend_from_slice(&block_align.to_le_bytes());
        wav.extend_from_slice(&bits_per_sample.to_le_bytes());
        // data chunk
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_size.to_le_bytes());

        // Generate sine wave samples
        for i in 0..num_samples {
            let t = i as f32 / sample_rate as f32;
            let sample = (440.0 * 2.0 * std::f32::consts::PI * t).sin();
            let s16 = (sample * i16::MAX as f32) as i16;
            for _ in 0..channels {
                wav.extend_from_slice(&s16.to_le_bytes());
            }
        }

        std::fs::write(path, &wav).unwrap();
    }

    #[test]
    fn sfz_supported_extensions() {
        assert!(<SfzReader as InstrumentReader>::supported_extensions().contains(&"sfz"));
    }

    #[test]
    fn wav_reader_opens_test_file() {
        let path = "/tmp/nexus_test.wav";
        create_test_wav(path);

        let mut reader = WavReader::open(path).unwrap();
        let metadata = reader.read_metadata().unwrap();
        assert_eq!(metadata.sample_rate, 44100);
        assert_eq!(metadata.channels, 2);
        assert_eq!(metadata.bit_depth, Some(16));
        assert!(metadata.total_frames > 0);

        // Read some frames
        let mut buffer = [0.0f32; 1024];
        let frames_read = reader.read_pcm_frames(&mut buffer).unwrap();
        assert!(frames_read > 0);

        // Seek back and read again
        reader.seek(0).unwrap();
        let frames_read2 = reader.read_pcm_frames(&mut buffer).unwrap();
        assert_eq!(frames_read, frames_read2);
    }
}
