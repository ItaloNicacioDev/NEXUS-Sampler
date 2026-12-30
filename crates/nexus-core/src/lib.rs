//! Core types, standardized traits, and error definitions for NEXUS Sampler.
//!
//! This crate defines the shared data model used across all modules:
//! audio samples, MIDI messages, parameter IDs, note events, error types,
//! and the standardized traits that format readers must implement.

#![warn(missing_docs)]

pub use atomic_float::AtomicF32;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A single audio sample as 32-bit float.
pub type Sample = f32;

/// A MIDI note number (0-127).
pub type NoteNumber = u8;

/// A MIDI velocity value (0-127).
pub type Velocity = u8;

/// A MIDI controller number (0-127).
pub type CcNumber = u8;

/// A MIDI controller value (0-127).
pub type CcValue = u8;

/// MIDI Controller Change numbers (standard MIDI CCs).
pub mod cc {
    /// Sustain Pedal
    pub const SUSTAIN: u8 = 64;
    /// All Sound Off
    pub const ALL_SOUND_OFF: u8 = 120;
    /// Reset All Controllers
    pub const RESET_ALL_CONTROLLERS: u8 = 121;
    /// All Notes Off
    pub const ALL_NOTES_OFF: u8 = 123;
}

/// A unique identifier for an automatable parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ParameterId(pub u32);

/// A MIDI note event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteEvent {
    pub note: NoteNumber,
    pub velocity: Velocity,
    pub channel: u8,
}

impl NoteEvent {
    pub fn from_midi(message: &MidiMessage) -> Option<Self> {
        match message {
            MidiMessage::NoteOn {
                note,
                velocity,
                channel,
            } if *velocity > 0 => Some(NoteEvent {
                note: *note,
                velocity: *velocity,
                channel: *channel,
            }),
            // Note On com velocity zero é interpretado como Note Off
            MidiMessage::NoteOn {
                note,
                velocity: 0,
                channel,
            } => Some(NoteEvent {
                note: *note,
                velocity: 0,
                channel: *channel,
            }),
            MidiMessage::NoteOff {
                note,
                velocity,
                channel,
            } => Some(NoteEvent {
                note: *note,
                velocity: *velocity,
                channel: *channel,
            }),
            _ => None,
        }
    }
}

/// A generic MIDI message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum MidiMessage {
    NoteOn {
        note: NoteNumber,
        velocity: Velocity,
        channel: u8,
    },
    NoteOff {
        note: NoteNumber,
        velocity: Velocity,
        channel: u8,
    },
    ControlChange {
        cc: CcNumber,
        value: CcValue,
        channel: u8,
    },
    PitchBend {
        value: i16,
        channel: u8,
    },
    AfterTouch {
        value: u8,
        channel: u8,
    },
    PolyAfterTouch {
        note: NoteNumber,
        value: u8,
        channel: u8,
    },
    ProgramChange {
        program: u8,
        channel: u8,
    },
    /// All Notes Off (CC 123) - para todas as notas em um canal
    AllNotesOff {
        channel: u8,
    },
    /// All Sound Off (CC 120) - silencia imediatamente todos os sons em um canal
    AllSoundOff {
        channel: u8,
    },
    /// Reset All Controllers (CC 121) - reseta todos os controladores em um canal
    ResetAllControllers {
        channel: u8,
    },
}

/// Metadata describing a single audio sample.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SampleMetadata {
    pub sample_rate: u32,
    pub channels: u16,
    pub total_frames: u64,
    pub duration_seconds: f32,
    pub bit_depth: Option<u16>,
}

/// Metadata describing an instrument (zones, groups, articulations, etc.).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstrumentDefinition {
    pub name: String,
    pub author: Option<String>,
    pub vendor: Option<String>,
    pub category: Option<String>,
    pub product_id: Option<String>, // Kontakt product ID / NI UPID when available
    pub zones: Vec<ZoneDefinition>,
    /// Articulations defined for this instrument.
    pub articulations: Vec<ArticulationDefinition>,
    /// Velocity layers for sample layering.
    pub velocity_layers: Vec<VelocityLayer>,
    /// Round Robin groups for sample variation.
    pub round_robin_groups: Vec<RoundRobinGroup>,
    /// Keyswitches for articulation switching.
    pub keyswitches: Vec<KeyswitchDefinition>,
    /// Envelope definitions.
    pub envelopes: Vec<EnvelopeDefinition>,
    /// Filter definitions.
    pub filters: Vec<FilterDefinition>,
    /// MIDI CC mappings for parameters.
    pub cc_mappings: Vec<CcMapping>,
    /// Global playback parameters.
    pub playback_params: PlaybackParameters,
}

/// A MIDI CC mapping to a parameter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CcMapping {
    pub cc_number: CcNumber,
    pub parameter_name: String,
    pub min_value: f32,
    pub max_value: f32,
}

/// Global playback parameters for an instrument.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaybackParameters {
    pub polyphony: u32,
    pub glide_secs: f32,
    pub glide_enabled: bool,
    pub unison_voices: u32,
    pub unison_detune: f32,
    pub pan: f32,
    pub volume: f32,
    pub transpose: i32,
    pub tune: f32,
}

impl Default for PlaybackParameters {
    fn default() -> Self {
        Self {
            polyphony: 16,
            glide_secs: 0.0,
            glide_enabled: false,
            unison_voices: 1,
            unison_detune: 0.0,
            pan: 0.0,
            volume: 1.0,
            transpose: 0,
            tune: 0.0,
        }
    }
}

/// A single zone in an instrument (key range, velocity range, sample reference).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneDefinition {
    pub name: Option<String>,
    pub lokey: NoteNumber,
    pub hikey: NoteNumber,
    pub lovel: Velocity,
    pub hivel: Velocity,
    pub pitch_keycenter: NoteNumber,
    pub sample_path: String,
    pub sample_offset_frames: u64,
    pub sample_length_frames: Option<u64>,
    pub loop_start: Option<u64>,
    pub loop_end: Option<u64>,
    /// Articulation name assigned to this zone (optional).
    pub articulation: Option<String>,
    /// Round Robin group name for sample variation (optional).
    pub round_robin_group: Option<String>,
    /// Keyswitch note number that triggers this zone (optional).
    pub keyswitch_note: Option<NoteNumber>,
}

/// Definition of an articulation (e.g., sustain, staccato, legato, pizzicato).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArticulationDefinition {
    pub name: String,
    pub articulation_type: ArticulationType,
    pub keyswitch_note: Option<NoteNumber>,
    pub cc_number: Option<CcNumber>,
    pub cc_value: Option<CcValue>,
}

/// Types of articulations supported by the sampler.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArticulationType {
    Sustain,
    Staccato,
    Legato,
    Pizzicato,
    Tremolo,
    Marcato,
    Spiccato,
    Sforzando,
    Harmonics,
    Custom(String),
}

/// A velocity layer definition for sample layering.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VelocityLayer {
    pub name: Option<String>,
    pub low_velocity: Velocity,
    pub high_velocity: Velocity,
    pub crossfade: bool,
    pub crossfade_range: Option<Velocity>,
    pub sample_path: String,
}

/// A Round Robin group for sample variation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoundRobinGroup {
    pub name: String,
    pub samples: Vec<String>, // Sample file paths in the group
    pub current_index: usize,
    pub reset_on_note_off: bool,
}

/// A keyswitch definition for articulation switching.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyswitchDefinition {
    pub note: NoteNumber,
    pub articulation: String,
    pub channel: Option<u8>,
}

/// An ADSR envelope definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnvelopeDefinition {
    pub attack_secs: f32,
    pub decay_secs: f32,
    pub sustain_level: f32,
    pub release_secs: f32,
}

/// A filter definition for sample processing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FilterDefinition {
    pub filter_type: FilterType,
    pub cutoff_hz: f32,
    pub resonance: f32,
    pub enabled: bool,
}

/// Types of filters supported by the sampler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilterType {
    LowPass,
    HighPass,
    BandPass,
    Notch,
    None,
}

impl InstrumentDefinition {
    /// Get the velocity layer for a given velocity value.
    pub fn get_velocity_layer(&self, velocity: Velocity) -> Option<&VelocityLayer> {
        self.velocity_layers
            .iter()
            .find(|layer| velocity >= layer.low_velocity && velocity <= layer.high_velocity)
    }

    /// Get an articulation by name.
    pub fn get_articulation(&self, name: &str) -> Option<&ArticulationDefinition> {
        self.articulations.iter().find(|a| a.name == name)
    }

    /// Get the next sample from a Round Robin group.
    pub fn get_next_round_robin_sample(&mut self, group_name: &str) -> Option<String> {
        let group = self
            .round_robin_groups
            .iter_mut()
            .find(|g| g.name == group_name)?;

        if group.samples.is_empty() {
            return None;
        }

        let sample = group.samples[group.current_index].clone();
        group.current_index = (group.current_index + 1) % group.samples.len();
        Some(sample)
    }

    /// Reset a Round Robin group's index.
    pub fn reset_round_robin_group(&mut self, group_name: &str) {
        if let Some(group) = self
            .round_robin_groups
            .iter_mut()
            .find(|g| g.name == group_name)
        {
            group.current_index = 0;
        }
    }

    /// Get an articulation by keyswitch note.
    pub fn get_articulation_by_keyswitch(
        &self,
        note: NoteNumber,
    ) -> Option<&ArticulationDefinition> {
        let keyswitch = self.keyswitches.iter().find(|k| k.note == note)?;
        self.get_articulation(&keyswitch.articulation)
    }

    /// Get zones matching a given note and velocity.
    pub fn get_zones_for_note_velocity(
        &self,
        note: NoteNumber,
        velocity: Velocity,
    ) -> Vec<&ZoneDefinition> {
        self.zones
            .iter()
            .filter(|z| {
                note >= z.lokey && note <= z.hikey && velocity >= z.lovel && velocity <= z.hivel
            })
            .collect()
    }
}

/// Errors that can occur in the NEXUS core layer.
#[derive(Debug, Clone, Error)]
pub enum CoreError {
    #[error("Invalid parameter ID: {0}")]
    InvalidParameterId(u32),
    #[error("Invalid note number: {0} (must be 0-127)")]
    InvalidNoteNumber(u8),
    #[error("Invalid velocity: {0} (must be 0-127)")]
    InvalidVelocity(u8),
    #[error("Sample not found: {0}")]
    SampleNotFound(String),
    #[error("Instrument not found: {0}")]
    InstrumentNotFound(String),
    #[error("Unsupported format: {0}")]
    UnsupportedFormat(String),
    #[error("Format read error: {0}")]
    FormatRead(String),
    #[error("I/O error: {0}")]
    IoError(String),
}

impl From<std::io::Error> for CoreError {
    fn from(err: std::io::Error) -> Self {
        CoreError::IoError(err.to_string())
    }
}

/// Result type alias using CoreError.
pub type CoreResult<T> = Result<T, CoreError>;

/// Standardized trait for reading audio sample data.
///
/// Every format reader (WAV, AIFF, FLAC, NCW, etc.) must implement this trait.
/// This allows the sample engine to remain agnostic of the underlying format.
pub trait SampleReader: Send + Sync {
    /// Read metadata about the sample (sample rate, channels, total frames, etc.).
    fn read_metadata(&mut self) -> CoreResult<SampleMetadata>;

    /// Read PCM frames into the provided buffer as f32 interleaved samples.
    /// Returns the number of frames actually read.
    fn read_pcm_frames(&mut self, buffer: &mut [Sample]) -> CoreResult<usize>;

    /// Seek to a specific frame position. Returns the actual frame seeked to.
    fn seek(&mut self, frame: u64) -> CoreResult<u64>;

    /// The sample rate of the audio in Hz.
    fn sample_rate(&self) -> u32;

    /// The number of channels (1 = mono, 2 = stereo, etc.).
    fn channels(&self) -> u16;

    /// The total number of frames in the sample.
    fn total_frames(&self) -> u64;
}

/// Standardized trait for reading instrument definitions from format files.
///
/// Every instrument format reader (SFZ, SF2, NKI, etc.) must implement this trait.
/// This allows the instrument engine to remain agnostic of the underlying format.
pub trait InstrumentReader: Send + Sync {
    /// Read the complete instrument definition from the source.
    fn read_instrument(&mut self) -> CoreResult<InstrumentDefinition>;

    /// Return the file extensions supported by this reader (without leading dot).
    fn supported_extensions() -> &'static [&'static str];
}

/// A thread-safe parameter value for automation and control.
///
/// Used to communicate parameter changes from the UI/control thread to the
/// audio thread without locks.
#[derive(Debug)]
pub struct ParameterValue {
    pub id: ParameterId,
    /// Atomic float for lock-free reads from the audio thread.
    pub value: AtomicF32,
}

impl Clone for ParameterValue {
    fn clone(&self) -> Self {
        Self {
            id: self.id,
            value: AtomicF32::new(self.value.load(std::sync::atomic::Ordering::Relaxed)),
        }
    }
}

impl ParameterValue {
    pub fn new(id: ParameterId, initial: Sample) -> Self {
        Self {
            id,
            value: AtomicF32::new(initial),
        }
    }

    /// Set the value from the control/UI thread.
    pub fn set(&self, val: Sample) {
        self.value.store(val, std::sync::atomic::Ordering::Relaxed);
    }

    /// Read the value from the audio thread.
    pub fn get(&self) -> Sample {
        self.value.load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// Extension trait for NoteNumber to provide frequency conversion.
pub trait NoteNumberExt {
    /// Convert a MIDI note number to frequency in Hz (A4 = 440 Hz, equal temperament).
    fn to_frequency(self) -> f32;
}

impl NoteNumberExt for NoteNumber {
    fn to_frequency(self) -> f32 {
        440.0 * 2.0f32.powf((self as f32 - 69.0) / 12.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_to_frequency_a4() {
        assert!((69u8.to_frequency() - 440.0).abs() < 0.001);
    }

    #[test]
    fn note_to_frequency_c4() {
        // C4 is 9 semitones below A4
        let f = 60u8.to_frequency();
        assert!((f - 261.63).abs() < 0.1);
    }

    #[test]
    fn parameter_value_set_and_get() {
        let p = ParameterValue::new(ParameterId(1), 0.5);
        assert!((p.get() - 0.5).abs() < 0.0001);
        p.set(0.75);
        assert!((p.get() - 0.75).abs() < 0.0001);
    }

    #[test]
    fn velocity_layer_lookup() {
        let instrument = InstrumentDefinition {
            name: "Test Instrument".to_string(),
            author: None,
            vendor: None,
            category: None,
            product_id: None,
            zones: vec![],
            articulations: vec![],
            velocity_layers: vec![
                VelocityLayer {
                    name: Some("pp".to_string()),
                    low_velocity: 1,
                    high_velocity: 63,
                    crossfade: false,
                    crossfade_range: None,
                    sample_path: "/samples/pp.wav".to_string(),
                },
                VelocityLayer {
                    name: Some("ff".to_string()),
                    low_velocity: 64,
                    high_velocity: 127,
                    crossfade: false,
                    crossfade_range: None,
                    sample_path: "/samples/ff.wav".to_string(),
                },
            ],
            round_robin_groups: vec![],
            keyswitches: vec![],
            envelopes: vec![],
            filters: vec![],
            cc_mappings: vec![],
            playback_params: PlaybackParameters::default(),
        };

        assert!(instrument.get_velocity_layer(30).is_some());
        assert_eq!(
            instrument.get_velocity_layer(30).unwrap().name.as_deref(),
            Some("pp")
        );
        assert!(instrument.get_velocity_layer(100).is_some());
        assert_eq!(
            instrument.get_velocity_layer(100).unwrap().name.as_deref(),
            Some("ff")
        );
        assert!(instrument.get_velocity_layer(128).is_none());
    }

    #[test]
    fn articulation_lookup() {
        let instrument = InstrumentDefinition {
            name: "Test Instrument".to_string(),
            author: None,
            vendor: None,
            category: None,
            product_id: None,
            zones: vec![],
            articulations: vec![ArticulationDefinition {
                name: "Staccato".to_string(),
                articulation_type: ArticulationType::Staccato,
                keyswitch_note: Some(1),
                cc_number: None,
                cc_value: None,
            }],
            velocity_layers: vec![],
            round_robin_groups: vec![],
            keyswitches: vec![],
            envelopes: vec![],
            filters: vec![],
            cc_mappings: vec![],
            playback_params: PlaybackParameters::default(),
        };

        assert!(instrument.get_articulation("Staccato").is_some());
        assert_eq!(
            instrument
                .get_articulation("Staccato")
                .unwrap()
                .articulation_type,
            ArticulationType::Staccato
        );
        assert!(instrument.get_articulation("Legato").is_none());
    }

    #[test]
    fn round_robin_cycling() {
        let mut instrument = InstrumentDefinition {
            name: "Test Instrument".to_string(),
            author: None,
            vendor: None,
            category: None,
            product_id: None,
            zones: vec![],
            articulations: vec![],
            velocity_layers: vec![],
            round_robin_groups: vec![RoundRobinGroup {
                name: "rr_group".to_string(),
                samples: vec![
                    "/samples/rr1.wav".to_string(),
                    "/samples/rr2.wav".to_string(),
                    "/samples/rr3.wav".to_string(),
                ],
                current_index: 0,
                reset_on_note_off: true,
            }],
            keyswitches: vec![],
            envelopes: vec![],
            filters: vec![],
            cc_mappings: vec![],
            playback_params: PlaybackParameters::default(),
        };

        assert_eq!(
            instrument
                .get_next_round_robin_sample("rr_group")
                .as_deref(),
            Some("/samples/rr1.wav")
        );
        assert_eq!(
            instrument
                .get_next_round_robin_sample("rr_group")
                .as_deref(),
            Some("/samples/rr2.wav")
        );
        assert_eq!(
            instrument
                .get_next_round_robin_sample("rr_group")
                .as_deref(),
            Some("/samples/rr3.wav")
        );
        // Wraps around
        assert_eq!(
            instrument
                .get_next_round_robin_sample("rr_group")
                .as_deref(),
            Some("/samples/rr1.wav")
        );
    }

    #[test]
    fn keyswitch_to_articulation() {
        let instrument = InstrumentDefinition {
            name: "Test Instrument".to_string(),
            author: None,
            vendor: None,
            category: None,
            product_id: None,
            zones: vec![],
            articulations: vec![ArticulationDefinition {
                name: "Pizzicato".to_string(),
                articulation_type: ArticulationType::Pizzicato,
                keyswitch_note: Some(0),
                cc_number: None,
                cc_value: None,
            }],
            velocity_layers: vec![],
            round_robin_groups: vec![],
            keyswitches: vec![KeyswitchDefinition {
                note: 0,
                articulation: "Pizzicato".to_string(),
                channel: Some(0),
            }],
            envelopes: vec![],
            filters: vec![],
            cc_mappings: vec![],
            playback_params: PlaybackParameters::default(),
        };

        assert!(instrument.get_articulation_by_keyswitch(0).is_some());
        assert_eq!(
            instrument.get_articulation_by_keyswitch(0).unwrap().name,
            "Pizzicato"
        );
        assert!(instrument.get_articulation_by_keyswitch(1).is_none());
    }

    #[test]
    fn zones_for_note_velocity() {
        let instrument = InstrumentDefinition {
            name: "Test Instrument".to_string(),
            author: None,
            vendor: None,
            category: None,
            product_id: None,
            zones: vec![
                ZoneDefinition {
                    name: Some("Zone 1".to_string()),
                    lokey: 60,
                    hikey: 72,
                    lovel: 1,
                    hivel: 63,
                    pitch_keycenter: 60,
                    sample_path: "/samples/z1.wav".to_string(),
                    sample_offset_frames: 0,
                    sample_length_frames: None,
                    loop_start: None,
                    loop_end: None,
                    articulation: None,
                    round_robin_group: None,
                    keyswitch_note: None,
                },
                ZoneDefinition {
                    name: Some("Zone 2".to_string()),
                    lokey: 60,
                    hikey: 72,
                    lovel: 64,
                    hivel: 127,
                    pitch_keycenter: 60,
                    sample_path: "/samples/z2.wav".to_string(),
                    sample_offset_frames: 0,
                    sample_length_frames: None,
                    loop_start: None,
                    loop_end: None,
                    articulation: None,
                    round_robin_group: None,
                    keyswitch_note: None,
                },
            ],
            articulations: vec![],
            velocity_layers: vec![],
            round_robin_groups: vec![],
            keyswitches: vec![],
            envelopes: vec![],
            filters: vec![],
            cc_mappings: vec![],
            playback_params: PlaybackParameters::default(),
        };

        let zones = instrument.get_zones_for_note_velocity(60, 30);
        assert_eq!(zones.len(), 1);
        assert_eq!(zones[0].name.as_deref(), Some("Zone 1"));

        let zones = instrument.get_zones_for_note_velocity(60, 100);
        assert_eq!(zones.len(), 1);
        assert_eq!(zones[0].name.as_deref(), Some("Zone 2"));

        // Note outside range
        let zones = instrument.get_zones_for_note_velocity(50, 30);
        assert_eq!(zones.len(), 0);
    }

    #[test]
    fn playback_parameters_default() {
        let params = PlaybackParameters::default();
        assert_eq!(params.polyphony, 16);
        assert_eq!(params.volume, 1.0);
        assert_eq!(params.pan, 0.0);
        assert_eq!(params.transpose, 0);
        assert_eq!(params.tune, 0.0);
        assert!(!params.glide_enabled);
    }
}
