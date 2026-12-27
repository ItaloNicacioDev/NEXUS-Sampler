//! MIDI input engine for NEXUS Sampler.
//!
//! Handles MIDI message reception (note on/off, CC, pitch bend, aftertouch)
//! and delivery to the audio thread via lock-free channels.

#![warn(missing_docs)]

use crossbeam_channel::Sender;
use nexus_core::{MidiMessage, NoteEvent};
use std::sync::atomic::{AtomicBool, Ordering};

/// MIDI engine that receives messages and forwards them via a channel.
pub struct MidiEngine {
    sender: Sender<MidiMessage>,
    is_running: AtomicBool,
}

impl MidiEngine {
    pub fn new(sender: Sender<MidiMessage>) -> Self {
        Self {
            sender,
            is_running: AtomicBool::new(false),
        }
    }

    pub fn start(&mut self) {
        self.is_running.store(true, Ordering::Relaxed);
    }

    pub fn stop(&mut self) {
        self.is_running.store(false, Ordering::Relaxed);
    }

    pub fn send_message(&self, message: MidiMessage) {
        let _ = self.sender.try_send(message);
    }

    pub fn is_running(&self) -> bool {
        self.is_running.load(Ordering::Relaxed)
    }
}



#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midi_engine_creates() {
        let (tx, _rx) = crossbeam_channel::unbounded();
        let engine = MidiEngine::new(tx);
        assert!(!engine.is_running());
    }

    }
