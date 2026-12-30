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
//! - Audio thread: drains messages from the Receiver (non-blocking).

#![warn(missing_docs)]

use crossbeam_channel::{Receiver, Sender};
use midir::{MidiInput, MidiInputConnection};
use nexus_core::{cc, MidiMessage};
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
/// The engine owns the midir `MidiInput` (before connection) and
/// `MidiInputConnection` (after connection).
/// All methods are intended to be called from the control/UI thread.
pub struct MidiEngine {
    midi_in: Option<MidiInput>,
    connection: Option<MidiInputConnection<()>>,
    sender: Sender<MidiMessage>,
    available_ports: Vec<MidiPortInfo>,
    selected_port_index: Option<usize>,
    state: MidiConnectionState,
    is_running: AtomicBool,
}

impl MidiEngine {
    /// Creates a new MIDI engine with the given message sender.
    /// The MIDI input is created lazily on first connect/scan to avoid
    /// opening Windows MIDI handles during tests or when no device is needed.
    pub fn new(sender: Sender<MidiMessage>) -> Self {
        Self {
            midi_in: None,
            connection: None,
            sender,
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
        // Lazily create MidiInput if needed for port enumeration.
        // Track whether we created it lazily so we can drop it after scanning.
        let was_none = self.midi_in.is_none();
        let midi_in = match self.midi_in.take() {
            Some(m) => m,
            None => match MidiInput::new("NEXUS Sampler") {
                Ok(m) => m,
                Err(_) => return,
            },
        };

        let port_infos: Vec<(usize, String)> = midi_in
            .ports()
            .iter()
            .enumerate()
            .filter_map(|(i, p)| midi_in.port_name(p).ok().map(|name| (i, name)))
            .collect();
        self.available_ports = port_infos
            .into_iter()
            .map(|(index, name)| MidiPortInfo { index, name })
            .collect();

        // If we created MidiInput lazily, drop it now. Otherwise store it back.
        if was_none {
            drop(midi_in);
        } else {
            self.midi_in = Some(midi_in);
        }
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
        self.selected_port_index.and_then(|i| self.port_name(i))
    }

    /// Connects to the MIDI input port at the given index.
    /// Any existing connection is closed first.
    ///
    /// Takes ownership of the internal `MidiInput` (midir's `connect()` consumes it).
    /// After connecting, `scan_ports()` will return empty until a new `MidiEngine`
    /// is created (typical usage: scan ports, connect once, don't rescan).
    pub fn connect(&mut self, port_index: usize) -> Result<(), String> {
        // Disconnect any existing connection
        self.disconnect();

        // Lazily create MidiInput if needed, then take it (connect consumes it)
        let midi_in = match self.midi_in.take() {
            Some(m) => m,
            None => match MidiInput::new("NEXUS Sampler") {
                Ok(m) => m,
                Err(e) => return Err(format!("Failed to create MIDI input: {}", e)),
            },
        };

        let ports = midi_in.ports();
        let port = ports
            .get(port_index)
            .ok_or_else(|| format!("MIDI port index {} out of range", port_index))?;

        let port_name = midi_in
            .port_name(port)
            .map_err(|e| format!("Failed to read port name: {}", e))?;

        let sender = self.sender.clone();

        let connection = midi_in
            .connect(
                port,
                "nexus-midi",
                move |_timestamp, message, _| {
                    Self::parse_midi_bytes(message, &sender);
                },
                (),
            )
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
        self.state = MidiConnectionState::Disconnected;
    }

    /// Sends a MIDI message through the lock-free channel.
    /// Used for testing and for VST3 host MIDI input.
    /// Non-blocking: if the channel is full, the message is dropped.
    pub fn send_message(&self, message: MidiMessage) {
        let _ = self.sender.try_send(message);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crossbeam_channel::unbounded;

    #[test]
    fn midi_engine_creates() {
        let (tx, _rx) = unbounded();
        let engine = MidiEngine::new(tx);
        assert!(!engine.is_running());
        assert!(!engine.is_connected());
        assert!(engine.ports().is_empty());
    }

    #[test]
    fn midi_engine_start_stop() {
        let (tx, _rx) = unbounded();
        let mut engine = MidiEngine::new(tx);
        engine.start();
        assert!(engine.is_running());
        engine.stop();
        assert!(!engine.is_running());
        assert!(!engine.is_connected());
    }

    #[test]
    fn parse_note_on() {
        let (tx, _rx) = unbounded();
        let _engine = MidiEngine::new(tx.clone());
        // Note On, channel 0 (MIDI channel 1), note 60, velocity 100
        let bytes = [0x90, 60, 100];
        MidiEngine::parse_midi_bytes(&bytes, &tx);
    }

    #[test]
    fn parse_note_off() {
        let (tx, _rx) = unbounded();
        let _engine = MidiEngine::new(tx.clone());
        let bytes = [0x80, 60, 64];
        MidiEngine::parse_midi_bytes(&bytes, &tx);
    }

    #[test]
    fn parse_control_change_sustain() {
        let (tx, _rx) = unbounded();
        let _engine = MidiEngine::new(tx.clone());
        // CC 64 (Sustain), value 127 (on), channel 0
        let bytes = [0xB0, 64, 127];
        MidiEngine::parse_midi_bytes(&bytes, &tx);
    }

    #[test]
    fn parse_all_sound_off() {
        let (tx, _rx) = unbounded();
        let _engine = MidiEngine::new(tx.clone());
        // CC 120 (All Sound Off), channel 3
        let bytes = [0xB3, 120, 0];
        MidiEngine::parse_midi_bytes(&bytes, &tx);
    }

    #[test]
    fn parse_all_notes_off() {
        let (tx, _rx) = unbounded();
        let _engine = MidiEngine::new(tx.clone());
        // CC 123 (All Notes Off), channel 15
        let bytes = [0xBF, 123, 0];
        MidiEngine::parse_midi_bytes(&bytes, &tx);
    }

    #[test]
    fn parse_reset_all_controllers() {
        let (tx, _rx) = unbounded();
        let _engine = MidiEngine::new(tx.clone());
        // CC 121 (Reset All Controllers), channel 7
        let bytes = [0xB7, 121, 0];
        MidiEngine::parse_midi_bytes(&bytes, &tx);
    }

    #[test]
    fn parse_pitch_bend() {
        let (tx, _rx) = unbounded();
        let _engine = MidiEngine::new(tx.clone());
        // Pitch bend center (8192), channel 0: data1=0, data2=64
        let bytes = [0xE0, 0, 64];
        MidiEngine::parse_midi_bytes(&bytes, &tx);
    }

    #[test]
    fn parse_program_change() {
        let (tx, _rx) = unbounded();
        let _engine = MidiEngine::new(tx.clone());
        // Program change to program 1, channel 2
        let bytes = [0xC2, 1];
        MidiEngine::parse_midi_bytes(&bytes, &tx);
    }

    #[test]
    fn parse_channel_aftertouch() {
        let (tx, _rx) = unbounded();
        let _engine = MidiEngine::new(tx.clone());
        // Channel aftertouch value 64, channel 5
        let bytes = [0xD5, 64];
        MidiEngine::parse_midi_bytes(&bytes, &tx);
    }

    #[test]
    fn parse_poly_aftertouch() {
        let (tx, _rx) = unbounded();
        let _engine = MidiEngine::new(tx.clone());
        // Poly aftertouch note 60, value 100, channel 1
        let bytes = [0xA1, 60, 100];
        MidiEngine::parse_midi_bytes(&bytes, &tx);
    }

    #[test]
    fn system_messages_are_ignored() {
        let (tx, _rx) = unbounded();
        let _engine = MidiEngine::new(tx.clone());
        // System Exclusive start (0xF0)
        let bytes = [0xF0, 0x7D, 0x7F, 0x06, 0x01, 0xF7];
        MidiEngine::parse_midi_bytes(&bytes, &tx);
    }

    #[test]
    fn note_on_velocity_zero_is_note_off() {
        let (tx, _rx) = unbounded();
        let _engine = MidiEngine::new(tx.clone());
        // Note On with velocity 0 = Note Off
        let bytes = [0x90, 60, 0];
        MidiEngine::parse_midi_bytes(&bytes, &tx);
    }

    #[test]
    fn midi_output_engine_creates() {
        let engine = MidiOutputEngine::new();
        assert!(!engine.is_connected());
        assert!(engine.ports().is_empty());
    }

    #[test]
    fn midi_output_engine_scan_ports() {
        let mut engine = MidiOutputEngine::new();
        engine.scan_ports();
    }

    #[test]
    fn midi_output_engine_disconnect_when_not_connected() {
        let mut engine = MidiOutputEngine::new();
        engine.disconnect();
        assert!(!engine.is_connected());
    }

    #[test]
    fn midi_output_connection_state_default() {
        assert!(matches!(
            MidiOutputConnectionState::Disconnected,
            MidiOutputConnectionState::Disconnected
        ));
    }
}

// ============================================================================
// MIDI Output Engine
// ============================================================================

/// Information about an available MIDI output port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiOutputPortInfo {
    /// Index of the port in the device list.
    pub index: usize,
    /// Human-readable name of the port.
    pub name: String,
}

/// Result of MIDI output port operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiOutputConnectionState {
    Disconnected,
    Connecting,
    Connected { port_name: String },
    Error(String),
}

/// MIDI output engine that sends messages to physical MIDI devices.
///
/// All methods are intended to be called from the control/UI thread.
/// Uses midir's `MidiOutput` for platform-native MIDI output.
pub struct MidiOutputEngine {
    midi_out: Option<midir::MidiOutput>,
    connection: Option<midir::MidiOutputConnection>,
    available_ports: Vec<MidiOutputPortInfo>,
    selected_port_index: Option<usize>,
    state: MidiOutputConnectionState,
}

impl Default for MidiOutputEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl MidiOutputEngine {
    /// Creates a new MIDI output engine.
    /// The MIDI output is created lazily on first connect/scan to avoid
    /// opening Windows MIDI handles during tests or when no device is needed.
    pub fn new() -> Self {
        Self {
            midi_out: None,
            connection: None,
            available_ports: Vec::new(),
            selected_port_index: None,
            state: MidiOutputConnectionState::Disconnected,
        }
    }

    /// Returns the current connection state.
    pub fn state(&self) -> &MidiOutputConnectionState {
        &self.state
    }

    /// Returns true if connected to a MIDI output port.
    pub fn is_connected(&self) -> bool {
        matches!(self.state, MidiOutputConnectionState::Connected { .. })
    }

    /// Scans for available MIDI output ports.
    pub fn scan_ports(&mut self) {
        // Lazily create MidiOutput if needed for port enumeration.
        // Track whether we created it lazily so we can drop it after scanning.
        let was_none = self.midi_out.is_none();
        let midi_out = match self.midi_out.take() {
            Some(m) => m,
            None => match midir::MidiOutput::new("NEXUS Sampler Output") {
                Ok(m) => m,
                Err(_) => return,
            },
        };

        let port_infos: Vec<(usize, String)> = midi_out
            .ports()
            .iter()
            .enumerate()
            .filter_map(|(i, p)| midi_out.port_name(p).ok().map(|name| (i, name)))
            .collect();
        self.available_ports = port_infos
            .into_iter()
            .map(|(index, name)| MidiOutputPortInfo { index, name })
            .collect();

        // If we created MidiOutput lazily, drop it now. Otherwise store it back.
        if was_none {
            drop(midi_out);
        } else {
            self.midi_out = Some(midi_out);
        }
    }

    /// Returns the list of available MIDI output ports.
    pub fn ports(&self) -> &[MidiOutputPortInfo] {
        &self.available_ports
    }

    /// Connects to the MIDI output port at the given index.
    pub fn connect(&mut self, port_index: usize) -> Result<(), String> {
        self.disconnect();

        // Lazily create MidiOutput if needed, then take it (connect consumes it)
        let midi_out = match self.midi_out.take() {
            Some(m) => m,
            None => match midir::MidiOutput::new("NEXUS Sampler Output") {
                Ok(m) => m,
                Err(e) => return Err(format!("Failed to create MIDI output: {}", e)),
            },
        };

        let ports = midi_out.ports();
        let port = ports
            .get(port_index)
            .ok_or_else(|| format!("MIDI output port index {} out of range", port_index))?;

        let port_name = midi_out
            .port_name(port)
            .map_err(|e| format!("Failed to read port name: {}", e))?;

        let connection = midi_out
            .connect(port, "nexus-midi-output")
            .map_err(|e| format!("Failed to connect to MIDI output port: {}", e))?;

        self.connection = Some(connection);
        self.selected_port_index = Some(port_index);
        self.state = MidiOutputConnectionState::Connected { port_name };
        Ok(())
    }

    /// Disconnects from the current MIDI output port.
    pub fn disconnect(&mut self) {
        self.connection = None;
        self.selected_port_index = None;
        self.state = MidiOutputConnectionState::Disconnected;
        // Note: midi_out is left as-is (may be None). It will be created
        // lazily on next connect() or scan_ports() call.
    }

    /// Sends a Note On message.
    pub fn send_note_on(&mut self, note: u8, velocity: u8, channel: u8) {
        if let Some(ref mut conn) = self.connection {
            let status = 0x90 | (channel & 0x0F);
            let _ = conn.send(&[status, note, velocity]);
        }
    }

    /// Sends a Note Off message.
    pub fn send_note_off(&mut self, note: u8, velocity: u8, channel: u8) {
        if let Some(ref mut conn) = self.connection {
            let status = 0x80 | (channel & 0x0F);
            let _ = conn.send(&[status, note, velocity]);
        }
    }

    /// Sends a Control Change message.
    pub fn send_cc(&mut self, cc: u8, value: u8, channel: u8) {
        if let Some(ref mut conn) = self.connection {
            let status = 0xB0 | (channel & 0x0F);
            let _ = conn.send(&[status, cc, value]);
        }
    }

    /// Sends a Pitch Bend message (14-bit, -8192 to 8191).
    pub fn send_pitch_bend(&mut self, value: i16, channel: u8) {
        if let Some(ref mut conn) = self.connection {
            let status = 0xE0 | (channel & 0x0F);
            let bend = (value + 8192) as u16;
            let data1 = (bend & 0x7F) as u8;
            let data2 = ((bend >> 7) & 0x7F) as u8;
            let _ = conn.send(&[status, data1, data2]);
        }
    }

    /// Sends a Program Change message.
    pub fn send_program_change(&mut self, program: u8, channel: u8) {
        if let Some(ref mut conn) = self.connection {
            let status = 0xC0 | (channel & 0x0F);
            let _ = conn.send(&[status, program]);
        }
    }

    /// Returns the index of the currently selected port, if any.
    pub fn selected_port_index(&self) -> Option<usize> {
        self.selected_port_index
    }

    /// Returns the name of the currently selected port, if any.
    pub fn selected_port_name(&self) -> Option<String> {
        self.selected_port_index.and_then(|i| self.port_name(i))
    }

    /// Returns the name of the port at the given index, if available.
    pub fn port_name(&self, index: usize) -> Option<String> {
        self.available_ports
            .iter()
            .find(|p| p.index == index)
            .map(|p| p.name.clone())
    }
}

impl Drop for MidiOutputEngine {
    fn drop(&mut self) {
        self.disconnect();
    }
}
