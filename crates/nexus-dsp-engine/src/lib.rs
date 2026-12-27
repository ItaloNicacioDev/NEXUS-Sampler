//! DSP engine for NEXUS Sampler.
//!
//! Filters, ADSR envelopes, LFOs, and sample interpolation.

#![warn(missing_docs)]

use nexus_core::Sample;

/// ADSR envelope generator.
pub struct AdsrEnvelope {
    pub attack_secs: f32,
    pub decay_secs: f32,
    pub sustain_level: f32,
    pub release_secs: f32,
    stage: EnvelopeStage,
    position: f32,
    value: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EnvelopeStage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
    Finished,
}

impl AdsrEnvelope {
    pub fn new() -> Self {
        Self {
            attack_secs: 0.1,
            decay_secs: 0.1,
            sustain_level: 0.7,
            release_secs: 0.3,
            stage: EnvelopeStage::Idle,
            position: 0.0,
            value: 0.0,
        }
    }

    pub fn note_on(&mut self) {
        self.stage = EnvelopeStage::Attack;
        self.position = 0.0;
    }

    pub fn note_off(&mut self) {
        self.stage = EnvelopeStage::Release;
        self.position = 0.0;
    }

    /// Process one sample, returns the envelope value (0.0 - 1.0).
    pub fn process(&mut self, sample_rate: f32) -> f32 {
        match self.stage {
            EnvelopeStage::Idle => 0.0,
            EnvelopeStage::Attack => {
                self.position += 1.0 / (sample_rate * self.attack_secs);
                if self.position >= 1.0 {
                    self.stage = EnvelopeStage::Decay;
                    self.position = 0.0;
                    1.0
                } else {
                    self.position
                }
            }
            EnvelopeStage::Decay => {
                self.position += 1.0 / (sample_rate * self.decay_secs);
                if self.position >= 1.0 {
                    self.stage = EnvelopeStage::Sustain;
                    self.sustain_level
                } else {
                    1.0 - self.position * (1.0 - self.sustain_level)
                }
            }
            EnvelopeStage::Sustain => self.sustain_level,
            EnvelopeStage::Release => {
                self.position += 1.0 / (sample_rate * self.release_secs);
                if self.position >= 1.0 {
                    self.stage = EnvelopeStage::Finished;
                    0.0
                } else {
                    self.sustain_level * (1.0 - self.position)
                }
            }
            EnvelopeStage::Finished => 0.0,
        }
    }

    pub fn is_finished(&self) -> bool {
        self.stage == EnvelopeStage::Finished
    }
}

impl Default for AdsrEnvelope {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adsr_starts_at_zero() {
        let mut env = AdsrEnvelope::new();
        assert_eq!(env.process(44100.0), 0.0);
    }

    #[test]
    fn adsr_note_on_attack() {
        let mut env = AdsrEnvelope::new();
        env.note_on();
        let v = env.process(44100.0);
        assert!(v > 0.0);
        assert!(v <= 1.0);
    }

    #[test]
    fn adsr_finishes_after_release() {
        let mut env = AdsrEnvelope::new();
        env.note_on();
        // Process attack + decay (0.2s), then note_off, then release (0.3s)
        for _ in 0..44100 {
            env.process(44100.0);
        }
        env.note_off();
        for _ in 0..44100 * 2 {
            env.process(44100.0);
            if env.is_finished() {
                break;
            }
        }
        assert!(env.is_finished());
    }
}
