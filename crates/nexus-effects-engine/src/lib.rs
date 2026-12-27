//! Effects engine for NEXUS Sampler.
//!
//! EQ, compressor, limiter, reverb, delay, chorus, flanger, phaser,
//! distortion, saturation, filter.

#![warn(missing_docs)]

use nexus_core::Sample;

/// Effect chain placeholder.
pub struct EffectsChain;

impl EffectsChain {
    pub fn new() -> Self {
        Self
    }

    pub fn process(&mut self, _input: &mut [Sample]) {
        // Pass-through for now
    }
}

impl Default for EffectsChain {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effects_chain_creates() {
        let _chain = EffectsChain::new();
    }
}
