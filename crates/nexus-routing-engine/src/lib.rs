//! Audio routing engine for NEXUS Sampler.
//!
//! Routes audio by instrument, group, and output.

#![warn(missing_docs)]

use nexus_core::Sample;
use nexus_audio_engine::AudioEngine;

/// Routing placeholder.
pub struct RoutingEngine {
    audio_engine: AudioEngine,
}

impl RoutingEngine {
    pub fn new(audio_engine: AudioEngine) -> Self {
        Self { audio_engine }
    }

    pub fn process(&mut self, buffer: &mut [Sample]) {
        self.audio_engine.process(buffer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routing_engine_creates() {
        let re = RoutingEngine::new(AudioEngine::default());
        let _ = re;
    }
}
