//! Sample voices, streaming, cache and memory management for NEXUS Sampler.
//!
//! This crate handles voice allocation, sample streaming from disk, LRU cache,
//! and per-instrument memory budgeting. All designed to avoid blocking the
//! audio thread.

#![warn(missing_docs)]

use nexus_core::{
    CoreResult, MidiMessage, NoteEvent, ParameterId, Sample,
};
use nexus_audio_engine::AudioEngine;
use std::sync::atomic::{AtomicU64, Ordering};

/// Orçamento de memória para um instrumento (em bytes).
#[derive(Debug, Clone, Copy)]
pub struct MemoryBudget {
    pub max_ram_bytes: u64,
    pub preload_percent: f32, // 0.0 - 1.0
}

impl Default for MemoryBudget {
    fn default() -> Self {
        Self {
            max_ram_bytes: 512 * 1024 * 1024, // 512 MB
            preload_percent: 0.3,              // 30% pré-carregado
        }
    }
}

/// Estatísticas de uso de memória.
#[derive(Debug, Clone, Default)]
pub struct MemoryStats {
    pub ram_used_bytes: AtomicU64,
    pub streamed_bytes: AtomicU64,
    pub cache_hits: AtomicU64,
    pub cache_misses: AtomicU64,
}

/// Gerenciador de samples (streaming, cache, memória).
pub struct SampleEngine {
    audio_engine: AudioEngine,
    budget: MemoryBudget,
    stats: MemoryStats,
}

impl SampleEngine {
    pub fn new(audio_engine: AudioEngine, budget: MemoryBudget) -> Self {
        Self {
            audio_engine,
            budget,
            stats: MemoryStats::default(),
        }
    }

    /// Carrega um sample para o cache (pré-carregamento).
    pub fn preload_sample(&mut self, _path: &str) -> CoreResult<()> {
        // Implementado em fases posteriores
        Ok(())
    }

    /// Faz streaming de um sample do disco (não bloqueia a thread de áudio).
    pub fn stream_sample(&mut self, _path: &str, _frame: u64) -> CoreResult<Vec<Sample>> {
        // Implementado em fases posteriores - retorna buffer do disco
        Ok(vec![])
    }

    pub fn send_midi(&mut self, message: MidiMessage) {
        self.audio_engine.send_midi(message);
    }

    pub fn stats(&self) -> &MemoryStats {
        &self.stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_engine_creates() {
        let engine = AudioEngine::default();
        let se = SampleEngine::new(engine, MemoryBudget::default());
        assert_eq!(se.stats().ram_used_bytes.load(Ordering::Relaxed), 0);
    }
}
