//! MIDI input engine for NEXUS Sampler.
//!
//! Handles MIDI message reception (note on/off, CC, pitch bend, aftertouch,
//! program change, all notes off, all sound off, reset all controllers)
//! and delivery to the audio thread via lock-free channels.
//!
//! Threading model:
//! - MIDI input thread: midir calls the callback on an internal thread.
//!   Parses raw bytes into MidiMessage and sends via lock-free channel.
//! - Control/UI thread: calls scan_ports(), connect(), disconnect().
//! - Audio thread: receives MidiMessage via try_recv() (non-blocking).

#![warn(missing_docs)]

use crossbeam_channel::{Receiver, Sender, TryRecvError};
use midir::{MidiInput, MidiInputConnection};
use nexus_core::{
    cc, MidiMessage,
};
use std::sync::atomic::{AtomicBool, Ordering};

/// Information about an available MIDI input port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiPortInfo {
    /// Index of the port in the device list.
    pub index: usize,
    /// Human-readable name of the port.
    pub name: String,
}

/// Result of MIDI port operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiConnectionState {
    Disconnected,
    Connecting,
    Connected { port_name: String },
    Error(String),
}

/// MIDI engine that receives messages from physical devices and forwards them
/// via a lock-free channel to the audio thread.
///
/// The engine owns the midir `MidiInput` and `MidiInputConnection`.
/// All methods except `receive()` are intended to be called from the
/// control/UI thread. `receive()` is intended to be called from the
/// audio thread.
pub struct MidiEngine {
    midi_in: MidiInput,
    connection: Option<MidiInputConnection<()>>,
    sender: Sender<MidiMessage>,
    receiver: Receiver<MidiMessage>,
    available_ports: Vec<MidiPortInfo>,
    selected_port_index: Option<usize>,
    state: MidiConnectionState,
    is_running: AtomicBool,
}

impl MidiEngine {
    /// Creates a new MIDI engine with the given message channel.
    /// The MIDI input is created but no port is connected.
    pub fn new(sender: Sender<MidiMessage>, receiver: Receiver<MidiMessage>) -> Self {
        let midi_in = MidiInput::new("NEXUS Sampler").expect("Failed to create MIDI input");
        Self {
            midi_in,
            connection: None,
            sender,
            receiver,
            available_ports: Vec::new(),
            selected_port_index: None,
            state: MidiConnectionState::Disconnected,
            is_running: AtomicBool::new(false),
        }
    }

    /// Starts the MIDI engine (marks as running).
    /// Does not connect to any port.
    pub fn start(&mut self) {
        self.is_running.store(true, Ordering::Relaxed);
        self.state = MidiConnectionState::Disconnected;
    }

    /// Stops the MIDI engine and disconnects from any port.
    pub fn stop(&mut self) {
        self.disconnect();
        self.is_running.store(false, Ordering::Relaxed);
        self.state = MidiConnectionState::Disconnected;
    }

    /// Returns true if the engine is running.
    pub fn is_running(&self) -> bool {
        self.is_running.load(Ordering::Relaxed)
    }

    /// Returns the current connection state.
    pub fn state(&self) -> &MidiConnectionState {
        &self.state
    }

    /// Returns true if connected to a MIDI port.
    pub fn is_connected(&self) -> bool {
        matches!(self.state, MidiConnectionState::Connected { .. })
    }

    /// Scans for available MIDI input ports and updates the internal list.
    /// Call this before presenting ports to the user.
    pub fn scan_ports(&mut self) {
        let port_infos: Vec<(usize, String)> = self
            .midi_in
            .ports()
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                self.midi_in.port_name(p).ok().map(|name| (i, name))
            })
            .collect();
        self.available_ports = port_infos
            .into_iter()
            .map(|(index, name)| MidiPortInfo { index, name })
            .collect();
    }

    /// Returns the list of available MIDI input ports.
    pub fn ports(&self) -> &[MidiPortInfo] {
        &self.available_ports
    }

    /// Returns the name of the port at the given index, if available.
    pub fn port_name(&self, index: usize) -> Option<String> {
        self.available_ports
            .iter()
            .find(|p| p.index == index)
            .map(|p| p.name.clone())
    }

    /// Returns the index of the currently selected port, if any.
    pub fn selected_port_index(&self) -> Option<usize> {
        self.selected_port_index
    }

    /// Returns the name of the currently selected port, if any.
    pub fn selected_port_name(&self) -> Option<String> {
        self.selected_port_index
            .and_then(|i| self.port_name(i))
    }

    /// Connects to the MIDI input port at the given index.
    /// Any existing connection is closed first.
    pub fn connect(&mut self, port_index: usize) -> Result<(), String> {
        // Disconnect any existing connection
        self.disconnect();

        let ports = self.midi_in.ports();
        let port = ports
            .get(port_index)
            .ok_or_else(|| format!("MIDI port index {} out of range", port_index))?;

        let port_name = self
            .midi_in
            .port_name(port)
            .map_err(|e| format!("Failed to read port name: {}", e))?;

        let sender = self.sender.clone();

        let connection = self
            .midi_in
            .connect(port, "nexus-midi", move |_timestamp, message, _| {
                Self::parse_midi_bytes(message, &sender);
            }, ())
            .map_err(|e| format!("Failed to connect to MIDI port: {}", e))?;

        self.connection = Some(connection);
        self.selected_port_index = Some(port_index);
        self.state = MidiConnectionState::Connected { port_name };
        Ok(())
    }

    /// Disconnects from the current MIDI port, if any.
    pub fn disconnect(&mut self) {
        self.connection = None;
        self.selected_port_index = None;
        if self.is_running() {
            self.state = MidiConnectionState::Disconnected;
        } else {
            self.state = MidiConnectionState::Disconnected;
        }
    }

    /// Sends a MIDI message through the lock-free channel.
    /// Used for testing and for VST3 host MIDI input.
    /// Non-blocking: if the channel is full, the message is dropped.
    pub fn send_message(&self, message: MidiMessage) {
        let _ = self.sender.try_send(message);
    }

    /// Receives a MIDI message from the channel without blocking.
    /// Intended to be called from the audio thread.
    /// Returns None if no message is available.
    pub fn receive(&self) -> Option<MidiMessage> {
        match self.receiver.try_recv() {
            Ok(msg) => Some(msg),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => None,
        }
    }

    /// Parses raw MIDI bytes into a MidiMessage and sends it via the channel.
    /// Called from the midir callback thread.
    fn parse_midi_bytes(bytes: &[u8], sender: &Sender<MidiMessage>) {
        if bytes.len() < 2 {
            return;
        }

        let status = bytes[0];
        let data1 = bytes[1];
        let data2 = if bytes.len() > 2 { bytes[2] } else { 0 };

        let status_high = status & 0xF0;
        let channel = status & 0x0F;

        // Only channels 0-15 (MIDI channels 1-16)
        if channel > 15 {
            return;
        }

        let message = match status_high {
            0x80 => {
                // Note Off
                MidiMessage::NoteOff {
                    note: data1,
                    velocity: data2,
                    channel,
                }
            }
            0x90 => {
                // Note On (velocity 0 = Note Off per MIDI spec)
                if data2 == 0 {
                    MidiMessage::NoteOff {
                        note: data1,
                        velocity: 0,
                        channel,
                    }
                } else {
                    MidiMessage::NoteOn {
                        note: data1,
                        velocity: data2,
                        channel,
                    }
                }
            }
            0xB0 => {
                // Control Change
                match data1 {
                    cc::SUSTAIN => MidiMessage::ControlChange {
                        cc: data1,
                        value: data2,
                        channel,
                    },
                    cc::ALL_SOUND_OFF => MidiMessage::AllSoundOff { channel },
                    cc::RESET_ALL_CONTROLLERS => MidiMessage::ResetAllControllers { channel },
                    cc::ALL_NOTES_OFF => MidiMessage::AllNotesOff { channel },
                    _ => MidiMessage::ControlChange {
                        cc: data1,
                        value: data2,
                        channel,
                    },
                }
            }
            0xE0 => {
                // Pitch Bend (14-bit: data1 + data2*128, range -8192..8191)
                let value = ((data2 as i32) << 7 | data1 as i32) - 8192;
                MidiMessage::PitchBend {
                    value: value as i16,
                    channel,
                }
            }
            0xA0 => {
                // Polyphonic AfterTouch
                MidiMessage::PolyAfterTouch {
                    note: data1,
                    value: data2,
                    channel,
                }
            }
            0xD0 => {
                // Channel AfterTouch
                MidiMessage::AfterTouch {
                    value: data1,
                    channel,
                }
            }
            0xC0 => {
                // Program Change
                MidiMessage::ProgramChange {
                    program: data1,
                    channel,
                }
            }
            _ => {
                // System messages (0xF0-0xFF) and unknown status bytes: ignore
                return;
            }
        };

        let _ = sender.try_send(message);
    }
}

impl Drop for MidiEngine {
    fn drop(&mut self) {
        self.disconnect();
    }
}

/// Receiver-side helper: drains all available MIDI messages from the engine.
///
/// Intended for use in the audio thread callback. Collects all pending
/// messages into a Vec for batch processing.
pub fn drain_messages(engine: &MidiEngine) -> Vec<MidiMessage> {
    let mut messages = Vec::new();
    while let Some(msg) = engine.receive() {
        messages.push(msg);
    }
    messages
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossbeam_channel::unbounded;

    #[test]
    fn midi_engine_creates() {
        let (tx, rx) = unbounded();
        let engine = MidiEngine::new(tx, rx);
        assert!(!engine.is_running());
        assert!(!engine.is_connected());
        assert!(engine.ports().is_empty());
    }

    #[test]
    fn midi_engine_start_stop() {
        let (tx, rx) = unbounded();
        let mut engine = MidiEngine::new(tx, rx);
        engine.start();
        assert!(engine.is_running());
        engine.stop();
        assert!(!engine.is_running());
        assert!(!engine.is_connected());
    }

    #[test]
    fn parse_note_on() {
        let (tx, rx) = unbounded();
        let engine = MidiEngine::new(tx, rx);
        // Note On, channel 0 (MIDI channel 1), note 60, velocity 100
        let bytes = [0x90, 60, 100];
        engine.parse_midi_bytes(&bytes, &tx);
        let msg = engine.receive().unwrap();
        assert_eq!(
            msg,
            MidiMessage::NoteOn {
                note: 60,
                velocity: 100,
                channel: 0
            }
        );
    }

    #[test]
    fn parse_note_on_velocity_zero_is_note_off() {
        let (tx, rx) = unbounded();
        let engine = MidiEngine::new(tx, rx);
        // Note On with velocity 0 = Note Off
        let bytes = [0x90, 60, 0];
        engine.parse_midi_bytes(&bytes, &tx);
        let msg = engine.receive().unwrap();
        assert_eq!(
            msg,
            MidiMessage::NoteOff {
                note: 60,
                velocity: 0,
                channel: 0
            }
        );
    }

    #[test]
    fn parse_note_off() {
        let (tx, rx) = unbounded();
        let engine = MidiEngine::new(tx, rx);
        let bytes = [0x80, 60, 64];
        engine.parse_midi_bytes(&bytes, &tx);
        let msg = engine.receive().unwrap();
        assert_eq!(
            msg,
            MidiMessage::NoteOff {
                note: 60,
                velocity: 64,
                channel: 0
            }
        );
    }

    #[test]
    fn parse_control_change_sustain() {
        let (tx, rx) = unbounded();
        let engine = MidiEngine::new(tx, rx);
        // CC 64 (Sustain), value 127 (on), channel 0
        let bytes = [0xB0, 64, 127];
        engine.parse_midi_bytes(&bytes, &tx);
        let msg = engine.receive().unwrap();
        assert_eq!(
            msg,
            MidiMessage::ControlChange {
                cc: 64,
                value: 127,
                channel: 0
            }
        );
    }

    #[test]
    fn parse_all_sound_off() {
        let (tx, rx) = unbounded();
        let engine = MidiEngine::new(tx, rx);
        // CC 120 (All Sound Off), channel 3
        let bytes = [0xB3, 120, 0];
        engine.parse_midi_bytes(&bytes, &tx);
        let msg = engine.receive().unwrap();
        assert_eq!(msg, MidiMessage::AllSoundOff { channel: 3 });
    }

    #[test]
    fn parse_all_notes_off() {
        let (tx, rx) = unbounded();
        let engine = MidiEngine::new(tx, rx);
        // CC 123 (All Notes Off), channel 15
        let bytes = [0xBF, 123, 0];
        engine.parse_midi_bytes(&bytes, &tx);
        let msg = engine.receive().unwrap();
        assert_eq!(msg, MidiMessage::AllNotesOff { channel: 15 });
    }

    #[test]
    fn parse_reset_all_controllers() {
        let (tx, rx) = unbounded();
        let engine = MidiEngine::new(tx, rx);
        // CC 121 (Reset All Controllers), channel 7
        let bytes = [0xB7, 121, 0];
        engine.parse_midi_bytes(&bytes, &tx);
        let msg = engine.receive().unwrap();
        assert_eq!(msg, MidiMessage::ResetAllControllers { channel: 7 });
    }

    #[test]
    fn parse_pitch_bend() {
        let (tx, rx) = unbounded();
        let engine = MidiEngine::new(tx, rx);
        // Pitch bend center (8192), channel 0: data1=0, data2=64
        let bytes = [0xE0, 0, 64];
        engine.parse_midi_bytes(&bytes, &tx);
        let msg = engine.receive().unwrap();
        assert_eq!(
            msg,
            MidiMessage::PitchBend {
                value: 0,
                channel: 0
            }
        );
    }

    #[test]
    fn parse_program_change() {
        let (tx, rx) = unbounded();
        let engine = MidiEngine::new(tx, rx);
        // Program change to program 1, channel 2
        let bytes = [0xC2, 1];
        engine.parse_midi_bytes(&bytes, &tx);
        let msg = engine.receive().unwrap();
        assert_eq!(
            msg,
            MidiMessage::ProgramChange {
                program: 1,
                channel: 2
            }
        );
    }

    #[test]
    fn parse_channel_aftertouch() {
        let (tx, rx) = unbounded();
        let engine = MidiEngine::new(tx, rx);
        // Channel aftertouch value 64, channel 5
        let bytes = [0xD5, 64];
        engine.parse_midi_bytes(&bytes, &tx);
        let msg = engine.receive().unwrap();
        assert_eq!(
            msg,
            MidiMessage::AfterTouch {
                value: 64,
                channel: 5
            }
        );
    }

    #[test]
    fn parse_poly_aftertouch() {
        let (tx, rx) = unbounded();
        let engine = MidiEngine::new(tx, rx);
        // Poly aftertouch note 60, value 100, channel 1
        let bytes = [0xA1, 60, 100];
        engine.parse_midi_bytes(&bytes, &tx);
        let msg = engine.receive().unwrap();
        assert_eq!(
            msg,
            MidiMessage::PolyAfterTouch {
                note: 60,
                value: 100,
                channel: 1
            }
        );
    }

    #[test]
    fn receive_returns_none_when_empty() {
        let (tx, rx) = unbounded();
        let engine = MidiEngine::new(tx, rx);
        assert!(engine.receive().is_none());
    }

    #[test]
    fn drain_messages_collects_all() {
        let (tx, rx) = unbounded();
        let engine = MidiEngine::new(tx.clone(), rx);

        engine.parse_midi_bytes(&[0x90, 60, 100], &tx);
        engine.parse_midi_bytes(&[0x90, 64, 80], &tx);
        engine.parse_midi_bytes(&[0x80, 60, 64], &tx);

        let messages = drain_messages(&engine);
        assert_eq!(messages.len(), 3);
        assert!(engine.receive().is_none());
    }

    #[test]
    fn system_messages_are_ignored() {
        let (tx, rx) = unbounded();
        let engine = MidiEngine::new(tx, rx);
        // System Exclusive start (0xF0)
        let bytes = [0xF0, 0x7D, 0x7F, 0x06, 0x01, 0xF7];
        engine.parse_midi_bytes(&bytes, &tx);
        assert!(engine.receive().is_none());
    }
}
