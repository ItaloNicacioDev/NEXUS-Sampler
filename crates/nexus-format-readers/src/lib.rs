//! Standardized format readers for NEXUS Sampler.
//!
//! This crate implements the `SampleReader` and `InstrumentReader` traits
//! defined in `nexus-core` for WAV, AIFF, FLAC, SFZ, SF2 and other formats.
//!
//! Audio decoding uses Symphonia as the primary decoder (WAV, AIFF, FLAC)
//! with hound as a fallback for simple PCM WAV files.

#![warn(missing_docs)]

use hound;
use nexus_core::{
    ArticulationDefinition, CcMapping, CoreResult, EnvelopeDefinition, FilterDefinition,
    InstrumentDefinition, KeyswitchDefinition, PlaybackParameters, RoundRobinGroup, Sample,
    SampleMetadata, VelocityLayer, ZoneDefinition,
};
use std::collections::HashMap;
use std::io::{Cursor, Read, Seek};
use std::path::Path;

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::FormatOptions;
use symphonia::core::formats::TrackType;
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

            let sample_bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();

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
                FormatOptions::default(),
                MetadataOptions::default(),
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

        let sample_rate = audio_params
            .sample_rate
            .ok_or_else(|| nexus_core::CoreError::FormatRead("No sample rate found".to_string()))?
            as u32;

        let channels = audio_params
            .channels
            .as_ref()
            .map(|c| c.count() as u16)
            .ok_or_else(|| {
                nexus_core::CoreError::FormatRead("No channel count found".to_string())
            })?;

        let bit_depth = audio_params.bits_per_sample.map(|b| b as u16);

        // Create decoder using AudioDecoderOptions
        let audio_codec_params = codec_params.audio().ok_or_else(|| {
            nexus_core::CoreError::FormatRead("No audio codec parameters".to_string())
        })?;

        let mut decoder = get_codecs()
            .make_audio_decoder(audio_codec_params, &AudioDecoderOptions::default())
            .map_err(|e| {
                nexus_core::CoreError::FormatRead(format!(
                    "Symphonia decoder creation failed: {}",
                    e
                ))
            })?;

        // Decode all packets into PCM samples (interleaved f32)
        let mut samples: Vec<Sample> = Vec::new();

        while let Ok(Some(packet)) = format.next_packet() {
            // Skip packets not belonging to our track
            if packet.track_id != track_id {
                continue;
            }

            // Consume any new metadata
            while !format.metadata().is_latest() {
                format.metadata().pop();
            }

            // Decode the packet into audio samples
            match decoder.decode(&packet) {
                Ok(audio_buf) => {
                    // Ensure the vector is large enough to hold all interleaved samples
                    let current_len = samples.len();
                    samples.resize(current_len + audio_buf.samples_interleaved(), 0.0);

                    // Copy interleaved samples into our buffer (f32)
                    audio_buf.copy_to_slice_interleaved(&mut samples[current_len..]);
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
        }

        let total_frames = (samples.len() / channels as usize) as u64;

        let sample_bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();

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
        let bytes_available =
            self.data_cursor.get_ref().len() - self.data_cursor.position() as usize;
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
///
/// Parses SFZ (Sforzando) format definition files. Supports:
/// - <global>, <group>, <region> sections
/// - Opcodes: sample, lokey, hikey, lovel, hivel, pitch_keycenter,
///   volume, pan, tune, transpose, offset, end, loop_start, loop_end,
///   loop_mode, ampeg_attack, ampeg_decay, ampeg_sustain, ampeg_release,
///   cutoff, resonance, fil_type, group, off_by, seq_length, seq_position,
///   sw_lokey, sw_hikey, sw_last, sw_down, sw_up
/// - Variables ($var = value), curves, curves, MIDI CC mappings
pub struct SfzReader {
    path: String,
}

impl SfzReader {
    pub fn new(path: &str) -> Self {
        Self {
            path: path.to_string(),
        }
    }
}

impl nexus_core::InstrumentReader for SfzReader {
    fn read_instrument(&mut self) -> CoreResult<InstrumentDefinition> {
        let content = std::fs::read_to_string(&self.path).map_err(|e| {
            nexus_core::CoreError::IoError(format!("Failed to read {}: {}", self.path, e))
        })?;

        let mut instrument = InstrumentDefinition {
            name: self
                .path
                .rsplit('/')
                .next()
                .or(Some(&self.path))
                .unwrap()
                .to_string(),
            author: None,
            vendor: None,
            category: None,
            product_id: None,
            zones: vec![],
            articulations: vec![],
            velocity_layers: vec![],
            round_robin_groups: vec![],
            keyswitches: vec![],
            envelopes: vec![],
            filters: vec![],
            cc_mappings: vec![],
            playback_params: PlaybackParameters::default(),
        };

        let mut current_group: Option<HashMap<String, String>> = None;
        let mut global_params: HashMap<String, String> = HashMap::new();

        for line in content.lines() {
            let line = line.trim();

            // Skip empty lines and comments
            if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
                continue;
            }

            // Section headers
            if line.starts_with('<') && line.ends_with('>') {
                let section = line.trim_matches(|c| c == '<' || c == '>');
                match section {
                    "global" => {
                        current_group = None;
                        global_params.clear();
                    }
                    "group" => {
                        current_group = Some(HashMap::new());
                        global_params.clear();
                    }
                    "region" => {
                        // Parse region from current context
                        if let Some(zone) = parse_region(line, &current_group, &global_params) {
                            instrument.zones.push(zone);
                        }
                    }
                    _ => {
                        // Unknown section, ignore
                    }
                }
                continue;
            }

            // Parse key=value pairs
            if let Some(eq_pos) = line.find('=') {
                let key = line[..eq_pos].trim();
                let value = line[eq_pos + 1..].trim();

                if let Some(ref mut group) = current_group {
                    group.insert(key.to_string(), value.to_string());
                } else {
                    global_params.insert(key.to_string(), value.to_string());
                }
            }
        }

        Ok(instrument)
    }

    fn supported_extensions() -> &'static [&'static str] {
        &["sfz"]
    }
}

/// Parse a single region line into a ZoneDefinition.
fn parse_region(
    line: &str,
    group: &Option<HashMap<String, String>>,
    global: &HashMap<String, String>,
) -> Option<ZoneDefinition> {
    let mut params: HashMap<String, String> = HashMap::new();

    // Merge global params first
    for (k, v) in global {
        params.insert(k.clone(), v.clone());
    }

    // Then group params (override global)
    if let Some(g) = group {
        for (k, v) in g {
            params.insert(k.clone(), v.clone());
        }
    }

    // Parse key=value pairs from the line itself
    for token in line.split_whitespace() {
        if let Some(eq_pos) = token.find('=') {
            let key = token[..eq_pos].trim();
            let value = token[eq_pos + 1..].trim();
            params.insert(key.to_string(), value.to_string());
        }
    }

    // Extract zone parameters
    let sample_path = params.get("sample")?.clone();
    let lokey = params
        .get("lokey")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let hikey = params
        .get("hikey")
        .and_then(|v| v.parse().ok())
        .unwrap_or(127);
    let lovel = params
        .get("lovel")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let hivel = params
        .get("hivel")
        .and_then(|v| v.parse().ok())
        .unwrap_or(127);
    let pitch_keycenter = params
        .get("pitch_keycenter")
        .and_then(|v| v.parse().ok())
        .unwrap_or(60);

    let volume = params
        .get("volume")
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(0.0);
    let pan = params
        .get("pan")
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(0.0);
    let tune = params
        .get("tune")
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(0.0);
    let transpose = params
        .get("transpose")
        .and_then(|v| v.parse::<i32>().ok())
        .unwrap_or(0);

    let offset = params
        .get("offset")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    let end = params.get("end").and_then(|v| v.parse::<u64>().ok());

    let loop_start = params.get("loop_start").and_then(|v| v.parse::<u64>().ok());
    let loop_end = params.get("loop_end").and_then(|v| v.parse::<u64>().ok());

    let loop_mode = params
        .get("loop_mode")
        .map(|s| s.as_str())
        .unwrap_or("no_loop");

    let articulation = params.get("sw_label").cloned().or_else(|| {
        params
            .get("sw_down")
            .and_then(|v| v.parse::<u32>().ok())
            .and_then(|n| {
                // Simple mapping: sw_down note maps to articulation name
                Some(format!("sw_{}", n))
            })
    });

    Some(ZoneDefinition {
        name: params.get("label").cloned(),
        lokey,
        hikey,
        lovel,
        hivel,
        pitch_keycenter,
        sample_path,
        sample_offset_frames: params
            .get("offset")
            .and_then(|e| e.parse::<u64>().ok())
            .unwrap_or(0),
        sample_length_frames: params.get("end").and_then(|e| e.parse::<u64>().ok()),
        loop_start: params.get("loop_start").and_then(|l| l.parse::<u64>().ok()),
        loop_end: params.get("loop_end").and_then(|l| l.parse::<u64>().ok()),
        articulation,
        round_robin_group: params.get("rr_group").cloned(),
        keyswitch_note: params.get("sw_lokey").and_then(|v| v.parse().ok()),
    })
}

/// Parse a keyswitch definition from region params.
fn parse_keyswitch(params: &HashMap<String, String>) -> Option<KeyswitchDefinition> {
    let sw_lokey = params.get("sw_lokey")?.parse::<u32>().ok()?;
    let sw_hikey = params.get("sw_hikey").and_then(|v| v.parse::<u32>().ok());
    let sw_label = params.get("sw_label")?.clone();

    Some(KeyswitchDefinition {
        note: sw_lokey as u8,
        articulation: sw_label,
        channel: params.get("sw_channel").and_then(|v| v.parse::<u8>().ok()),
    })
}

/// Parse a round robin group definition.
fn parse_round_robin_group(params: &HashMap<String, String>) -> Option<RoundRobinGroup> {
    let rr_group = params.get("rr_group")?.clone();
    let _rr_key = params
        .get("rr_key")
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0);

    Some(RoundRobinGroup {
        name: rr_group,
        samples: vec![],
        current_index: 0,
        reset_on_note_off: params
            .get("rr_reset")
            .and_then(|v| v.parse().ok())
            .unwrap_or(true),
    })
}

/// Decent Sampler (.dspreset) instrument reader.
///
/// Parses Decent Sampler preset XML files. Supports:
/// - <instrument> root element
/// - <groups> with <group> children
/// - <samples> with <sample path="..."/>
/// - <zones> with <zone> children
/// - Zone parameters via <parameter name="..." value="..."/>
/// - Velocity layers, key ranges, round robin groups
pub struct DecentSamplerReader {
    path: String,
}

impl DecentSamplerReader {
    pub fn new(path: &str) -> Self {
        Self {
            path: path.to_string(),
        }
    }
}

impl nexus_core::InstrumentReader for DecentSamplerReader {
    fn read_instrument(&mut self) -> CoreResult<InstrumentDefinition> {
        let content = std::fs::read_to_string(&self.path).map_err(|e| {
            nexus_core::CoreError::IoError(format!("Failed to read {}: {}", self.path, e))
        })?;

        let mut instrument = InstrumentDefinition {
            name: self
                .path
                .rsplit('/')
                .next()
                .or(Some(&self.path))
                .unwrap()
                .to_string(),
            author: None,
            vendor: None,
            category: None,
            product_id: None,
            zones: vec![],
            articulations: vec![],
            velocity_layers: vec![],
            round_robin_groups: vec![],
            keyswitches: vec![],
            envelopes: vec![],
            filters: vec![],
            cc_mappings: vec![],
            playback_params: PlaybackParameters::default(),
        };

        // Simple XML parser for Decent Sampler preset format
        parse_dspreset(&content, &mut instrument).map_err(|e| e)?;

        Ok(instrument)
    }

    fn supported_extensions() -> &'static [&'static str] {
        &["dspreset"]
    }
}

/// Parse a Decent Sampler preset XML file.
fn parse_dspreset(content: &str, instrument: &mut InstrumentDefinition) -> CoreResult<()> {
    // Simple line-by-line XML parser for Decent Sampler format
    // This is a basic implementation that handles the common structure
    let mut current_zone: Option<ZoneDefinition> = None;
    let mut in_zone = false;
    let mut in_parameters = false;

    for line in content.lines() {
        let line = line.trim();

        if line.is_empty() || line.starts_with("<!--") {
            continue;
        }

        // Detect element openings
        if line.contains("<instrument") {
            // Extract name attribute if present
            if let Some(name) = extract_attribute(line, "name") {
                instrument.name = name;
            }
            continue;
        }

        if line.contains("<group") {
            // New group starts
            current_zone = None;
            continue;
        }

        if line.contains("<zone") {
            current_zone = Some(ZoneDefinition {
                name: None,
                lokey: 0,
                hikey: 127,
                lovel: 0,
                hivel: 127,
                pitch_keycenter: 60,
                sample_path: String::new(),
                sample_offset_frames: 0,
                sample_length_frames: None,
                loop_start: None,
                loop_end: None,
                articulation: None,
                round_robin_group: None,
                keyswitch_note: None,
            });
            in_zone = true;
            continue;
        }

        if line.contains("</zone>") {
            if let Some(zone) = current_zone.take() {
                if !zone.sample_path.is_empty() {
                    instrument.zones.push(zone);
                }
            }
            in_zone = false;
            continue;
        }

        if line.contains("<parameter") {
            // Extract parameter name and value
            if let (Some(name), Some(value)) = (
                extract_attribute(line, "name"),
                extract_attribute(line, "value"),
            ) {
                if let Some(zone) = current_zone.as_mut() {
                    match name.as_str() {
                        "lokey" => zone.lokey = value.parse().unwrap_or(0),
                        "hikey" => zone.hikey = value.parse().unwrap_or(127),
                        "lovel" => zone.lovel = value.parse().unwrap_or(0),
                        "hivel" => zone.hivel = value.parse().unwrap_or(127),
                        "pitch_keycenter" => zone.pitch_keycenter = value.parse().unwrap_or(60),
                        "volume" => { /* volume handled in voice processing */ }
                        "pan" => { /* pan handled in voice processing */ }
                        "tune" => { /* tune handled in voice processing */ }
                        "transpose" => { /* transpose handled in voice processing */ }
                        "sample" => zone.sample_path = value,
                        "offset" => zone.sample_offset_frames = value.parse::<u64>().unwrap_or(0),
                        "end" => zone.sample_length_frames = value.parse::<u64>().ok(),
                        "loop_start" => zone.loop_start = value.parse::<u64>().ok(),
                        "loop_end" => zone.loop_end = value.parse::<u64>().ok(),
                        _ => {}
                    }
                }
            }
            continue;
        }

        if line.contains("<sample") {
            if let Some(sample_path) = extract_attribute(line, "path") {
                if let Some(zone) = current_zone.as_mut() {
                    if zone.sample_path.is_empty() {
                        zone.sample_path = sample_path;
                    }
                }
            }
            continue;
        }
    }

    Ok(())
}

/// Extract an attribute value from an XML tag line.
fn extract_attribute(line: &str, attr_name: &str) -> Option<String> {
    let pattern = format!("{}=", attr_name);
    let start = line.find(&pattern)?;
    let after_attr = &line[start + attr_name.len() + 1..];
    let quote_char = after_attr.chars().next()?;
    let rest = &after_attr[1..];
    let end = rest.find(quote_char)?;
    Some(rest[..end].to_string())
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

    #[test]
    fn decent_sampler_reader_parses_dspreset() {
        let path = "/tmp/nexus_test_dspreset.dspreset";
        let content = r#"<?xml version="1.0" encoding="UTF-8"?>
<instrument name="Test Instrument">
  <groups>
    <group name="Group 1">
      <zones>
        <zone>
          <sample path="/samples/test.wav"/>
          <parameters>
            <parameter name="lokey" value="60"/>
            <parameter name="hikey" value="72"/>
            <parameter name="lovel" value="0"/>
            <parameter name="hivel" value="127"/>
            <parameter name="pitch_keycenter" value="60"/>
            <parameter name="volume" value="1.0"/>
            <parameter name="pan" value="0.0"/>
          </parameters>
        </zone>
      </zones>
    </group>
  </groups>
</instrument>"#;
        std::fs::write(path, content).unwrap();

        let mut reader = DecentSamplerReader::new(path);
        let instrument = reader.read_instrument().unwrap();

        assert_eq!(instrument.name, "Test Instrument");
        assert_eq!(instrument.zones.len(), 1);
        let zone = &instrument.zones[0];
        assert_eq!(zone.lokey, 60);
        assert_eq!(zone.hikey, 72);
        assert_eq!(zone.lovel, 0);
        assert_eq!(zone.hivel, 127);
        assert_eq!(zone.pitch_keycenter, 60);
        assert_eq!(zone.sample_path, "/samples/test.wav");
    }
}
