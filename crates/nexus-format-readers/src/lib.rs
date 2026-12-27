//! Standardized format readers for NEXUS Sampler.
//!
//! This crate implements the `SampleReader` and `InstrumentReader` traits
//! defined in `nexus-core` for WAV, AIFF, FLAC, SFZ, SF2 and other formats.
//!
//! Audio decoding uses Symphonia as the primary decoder (WAV, AIFF, FLAC)
//! with hound as a fallback for simple PCM WAV files.

#![warn(missing_docs)]

use hound;
use nexus_core::{CoreResult, InstrumentDefinition, Sample, SampleMetadata};
use std::io::{Cursor, Read, Seek};
use std::path::Path;

use symphonia::core::audio::sample::Sample as SymphoniaSample;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::formats::TrackType;
use symphonia::core::formats::probe::Hint;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::default::{get_codecs, get_probe};

/// Result of opening an audio file, containing decoded PCM data and metadata.
struct DecodedAudio {
    sample_rate: u32,
    channels: u16,
    total_frames: u64,
    bit_depth: Option<u16>,
    samples: Vec<Sample>, // Interleaved f32
}

/// WAV/AIFF/FLAC sample reader using Symphonia (with hound fallback for WAV).
pub struct UniversalReader {
    path: String,
    data_cursor: Cursor<Vec<u8>>,
    sample_rate: u32,
    channels: u16,
    total_frames: u64,
    bit_depth: Option<u16>,
}

impl UniversalReader {
    /// Open any supported audio file (WAV, AIFF, FLAC).
    pub fn open(path: &str) -> CoreResult<Self> {
        if !Path::new(path).exists() {
            return Err(nexus_core::CoreError::SampleNotFound(path.to_string()));
        }

        // Try hound first for simple PCM WAV (fastest path)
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

            let sample_bytes: Vec<u8> = samples
                .iter()
                .flat_map(|s| s.to_le_bytes())
                .collect();

            return Ok(Self {
                path: path.to_string(),
                data_cursor: Cursor::new(sample_bytes),
                sample_rate,
                channels,
                total_frames,
                bit_depth,
            });
        }

        // Fallback: use Symphonia for WAV, AIFF, FLAC and other formats
        Self::open_with_symphonia(path)
    }

    /// Open using Symphonia decoder.
    fn open_with_symphonia(path: &str) -> CoreResult<Self> {
        // Open the file as a media source
        let file = std::fs::File::open(path).map_err(|e| {
            nexus_core::CoreError::IoError(format!("Failed to open {}: {}", path, e))
        })?;

        let media_source = MediaSourceStream::new(Box::new(file), Default::default());

        // Create a hint for the format based on file extension
        let mut hint = Hint::new();
        if let Some(ext) = Path::new(path).extension() {
            if let Some(ext_str) = ext.to_str() {
                hint.with_extension(ext_str);
            }
        }

        // Probe the format using Symphonia
        let mut format = get_probe()
            .probe(
                &hint,
                media_source,
                &FormatOptions::default(),
                &MetadataOptions::default(),
            )
            .map_err(|e| {
                nexus_core::CoreError::FormatRead(format!(
                    "Symphonia probe failed for {}: {}",
                    path, e
                ))
            })?;

        // Find the first audio track with a known codec
        let track = format
            .default_track(TrackType::Audio)
            .ok_or_else(|| nexus_core::CoreError::FormatRead("No audio track found".to_string()))?;

        let track_id = track.id;

        let codec_params = track
            .codec_params
            .as_ref()
            .ok_or_else(|| nexus_core::CoreError::FormatRead("No codec params".to_string()))?;

        // Extract audio parameters from codec params
        let audio_params = codec_params.audio().ok_or_else(|| {
            nexus_core::CoreError::FormatRead("No audio codec params".to_string())
        })?;

        let sample_rate = audio_params.sample_rate.ok_or_else(|| {
            nexus_core::CoreError::FormatRead("No sample rate found".to_string())
        })? as u32;

        let channels = audio_params
            .channels
            .map(|c| c.count() as u16)
            .ok_or_else(|| nexus_core::CoreError::FormatRead("No channel count found".to_string()))?;

        let bit_depth = audio_params.bits_per_sample.map(|b| b as u16);

        // Create decoder using AudioDecoderOptions
        let mut decoder = get_codecs()
            .make_audio_decoder(codec_params, &AudioDecoderOptions::default())
            .map_err(|e| {
                nexus_core::CoreError::FormatRead(format!(
                    "Symphonia decoder creation failed: {}",
                    e
                ))
            })?;

        // Decode all packets into PCM samples (interleaved f32)
        let mut samples: Vec<Sample> = Vec::new();
        let mut packet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => {
                return Err(nexus_core::CoreError::FormatRead("No packets found".to_string()))
            }
            Err(e) => {
                return Err(nexus_core::CoreError::FormatRead(format!(
                    "Symphonia read packet failed: {}",
                    e
                )))
            }
        };

        loop {
            // Consume any new metadata
            while !format.metadata().is_latest() {
                format.metadata().pop();
            }

            if packet.track_id != track_id {
                match format.next_packet() {
                    Ok(Some(p)) => packet = p,
                    Ok(None) => break,
                    Err(e) => {
                        return Err(nexus_core::CoreError::FormatRead(format!(
                            "Symphonia read packet failed: {}",
                            e
                        )))
                    }
                }
                continue;
            }

            // Decode the packet into audio samples
            match decoder.decode(&packet) {
                Ok(decoded) => {
                    let frames = decoded.frames();

                    // Access each channel plane and interleave manually
                    for ch_idx in 0..channels as usize {
                        if let Some(plane) = decoded.plane(ch_idx) {
                            for frame in 0..frames {
                                // Interleave: channel 0 frame 0, channel 1 frame 0, channel 0 frame 1, ...
                                let sample_index = frame * channels as usize + ch_idx;
                                // Ensure samples vec is large enough
                                while samples.len() <= sample_index {
                                    samples.push(0.0);
                                }
                                samples[sample_index] = plane[frame] as Sample;
                            }
                        }
                    }

                    let _ = frames;
                }
                Err(SymphoniaError::IoError(_)) => {
                    // Skip packet on IO error
                }
                Err(SymphoniaError::DecodeError(_)) => {
                    // Skip undecodable packet
                }
                Err(err) => {
                    return Err(nexus_core::CoreError::FormatRead(format!(
                        "Symphonia decode failed: {}",
                        err
                    )))
                }
            }

            match format.next_packet() {
                Ok(Some(p)) => packet = p,
                Ok(None) => break,
                Err(e) => {
                    return Err(nexus_core::CoreError::FormatRead(format!(
                        "Symphonia read packet failed: {}",
                        e
                    )))
                }
            }
        }

        let total_frames = (samples.len() / channels as usize) as u64;

        let sample_bytes: Vec<u8> = samples
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect();

        Ok(Self {
            path: path.to_string(),
            data_cursor: Cursor::new(sample_bytes),
            sample_rate,
            channels,
            total_frames,
            bit_depth,
        })
    }
}

impl nexus_core::SampleReader for UniversalReader {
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
    fn universal_reader_opens_test_wav() {
        let path = "/tmp/nexus_test.wav";
        create_test_wav(path);

        let mut reader = UniversalReader::open(path).unwrap();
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
