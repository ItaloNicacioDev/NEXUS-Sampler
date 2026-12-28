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
}
