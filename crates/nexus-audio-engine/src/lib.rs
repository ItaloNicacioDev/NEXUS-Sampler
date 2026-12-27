//! Pure audio engine for NEXUS Sampler (backend-agnostic).
//!
//! This crate contains the core audio processing logic without any dependency
//! on CPAL, NIH-plug, or any other audio backend. It is designed to be driven
//! by a callback that receives `&mut [f32]` buffers and control events via
//! lock-free channels.

#![warn(missing_docs)]

use nexus_core::{
    CoreResult, MidiMessage, NoteEvent, ParameterId, ParameterValue, Sample,
};
use std::sync::atomic::{AtomicBool, Ordering};

/// Configuração do motor de áudio.
#[derive(Debug, Clone)]
pub struct AudioEngineConfig {
    pub sample_rate: u32,
    pub buffer_size: usize,
    pub num_channels: u16,
}

impl Default for AudioEngineConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48000,
            buffer_size: 128,
            num_channels: 2,
        }
    }
}

/// Estado de uma voz de áudio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceState {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
    Finished,
}

/// Processador de áudio principal.
pub struct AudioEngine {
    config: AudioEngineConfig,
    is_running: AtomicBool,
    sample_rate: f32,
}

impl AudioEngine {
    pub fn new(config: AudioEngineConfig) -> Self {
        let sample_rate = config.sample_rate as f32;
        Self {
            config,
            is_running: AtomicBool::new(false),
            sample_rate,
        }
    }

    /// Processa um buffer de áudio. Chamado pela thread de áudio (RT).
    /// Não realiza alocações, I/O de disco ou bloqueios.
    pub fn process(&mut self, buffer: &mut [Sample]) {
        // Por padrão, preenche com silêncio.
        for sample in buffer.iter_mut() {
            *sample = 0.0;
        }
    }

    /// Envia um evento MIDI para o motor. Thread-safe.
    pub fn send_midi(&mut self, _message: MidiMessage) {
        // Implementado em fases posteriores
    }

    /// Define um parâmetro de automação. Thread-safe.
    pub fn set_parameter(&mut self, _id: ParameterId, _value: Sample) {
        // Implementado em fases posteriores
    }

    pub fn start(&mut self) {
        self.is_running.store(true, Ordering::Relaxed);
    }

    pub fn stop(&mut self) {
        self.is_running.store(false, Ordering::Relaxed);
    }

    pub fn is_running(&self) -> bool {
        self.is_running.load(Ordering::Relaxed)
    }
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new(AudioEngineConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_starts_stopped() {
        let engine = AudioEngine::default();
        assert!(!engine.is_running());
    }

    #[test]
    fn process_fills_silence() {
        let mut engine = AudioEngine::default();
        let mut buffer = [0.5f32; 128];
        engine.process(&mut buffer);
        for s in buffer.iter() {
            assert!((*s - 0.0).abs() < 0.0001);
        }
    }
}
