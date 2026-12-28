//! Desktop application for NEXUS Sampler.
//!
//! egui-based UI with CPAL audio backend, native file dialog (rfd),
//! and real MIDI input (midir). All audio thread communication uses
//! lock-free channels to avoid blocking the real-time thread.

#![warn(missing_docs)]

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crossbeam_channel::Sender;
use egui::Context;
use nexus_audio_engine::AudioEngine;
use nexus_core::{MidiMessage, Sample};
use nexus_midi_engine::MidiEngine;
use nexus_sample_engine::{AudioCommand, MemoryBudget, SampleEngine};
use nexus_settings::Settings;
use rfd::FileDialog;

/// Desktop application with real-time audio and MIDI.
pub struct DesktopApp {
    audio_engine: AudioEngine,
    settings: Settings,
    is_audio_running: bool,
    command_tx: Option<Sender<AudioCommand>>,
    stream: Option<cpal::Stream>,
    midi_engine: Option<MidiEngine>,
    available_midi_ports: Vec<String>,
    selected_midi_port: Option<String>,
    loaded_instrument: Option<String>,
}

impl DesktopApp {
    pub fn new() -> Self {
        Self {
            audio_engine: AudioEngine::default(),
            settings: Settings::default(),
            is_audio_running: false,
            command_tx: None,
            stream: None,
            midi_engine: None,
            available_midi_ports: Vec::new(),
            selected_midi_port: None,
            loaded_instrument: None,
        }
    }

    /// Initialize audio output with CPAL.
    /// Creates a SampleEngine and command channel, moves them into the audio callback.
    pub fn init_audio(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or("No output device available")?;
        let config = device.default_output_config()?;

        let sample_rate = config.sample_rate().0 as u32;
        let channels = config.channels() as usize;
        let buffer_size = match config.buffer_size() {
            cpal::SupportedBufferSize::Range { max, .. } => *max as usize,
            cpal::SupportedBufferSize::Unknown => 512,
        };

        // Pré-aloca buffer mono para evitar alocação na thread de áudio.
        let mut mono_buffer = vec![0.0f32; buffer_size as usize];

        // Create command channel for lock-free UI -> audio communication
        let (command_tx, command_rx) = crossbeam_channel::unbounded::<AudioCommand>();

        // Create MIDI channel for MIDI input -> audio thread
        let (midi_tx, midi_rx) = crossbeam_channel::unbounded::<MidiMessage>();

        // Initialize MIDI engine
        let mut midi_engine = MidiEngine::new(midi_tx);
        midi_engine.start();

        // Initialize sample engine (moved into the audio callback closure)
        let mut se = SampleEngine::new(
            sample_rate,
            64, // 64 voices
            MemoryBudget::default(),
        );

        // Store midi_engine and command_tx in self before moving into closure
        self.midi_engine = Some(midi_engine);
        self.command_tx = Some(command_tx);

        let channels_for_closure = channels;

        let stream = device.build_output_stream(
            &config.into(),
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                let mono_slice = &mut mono_buffer;
                let frames = data.len() / channels_for_closure;
                let mono_len = frames.min(mono_slice.len());

                // Drain all pending MIDI messages (non-blocking)
                if let Some(ref midi_rx) = midi_rx {
                    loop {
                        match midi_rx.try_recv() {
                            Ok(msg) => {
                                se.handle_midi_event(msg);
                            }
                            Err(_) => break,
                        }
                    }
                }

                // Process commands first (lock-free try_recv - NÃO bloqueia)
                se.process_audio_commands(&command_rx);

                // Process audio into pre-allocated mono buffer (sem alocação)
                let mono_slice = &mut mono_slice[..mono_len];
                for s in mono_slice.iter_mut() {
                    *s = 0.0;
                }
                se.process(mono_slice);

                // Mix mono to interleaved output
                let vol = 1.0f32;
                for i in 0..mono_len {
                    let mixed = mono_slice[i] * vol;
                    for ch in 0..channels_for_closure {
                        data[i * channels_for_closure + ch] = mixed;
                    }
                }
            },
            |err| eprintln!("Audio stream error: {}", err),
            None,
        )?;

        stream.play()?;
        self.stream = Some(stream);
        self.is_audio_running = true;

        self.audio_engine = AudioEngine::new(nexus_audio_engine::AudioEngineConfig {
            sample_rate,
            buffer_size: buffer_size as usize,
            num_channels: channels as u16,
        });

        Ok(())
    }

    /// Send a command to the audio thread (non-blocking).
    fn send_command(&self, cmd: AudioCommand) {
        if let Some(ref tx) = self.command_tx {
            let _ = tx.try_send(cmd);
        }
    }

    /// Load a WAV file as an instrument via native file dialog.
    pub fn load_instrument_dialog(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let file = FileDialog::new()
            .add_filter("WAV Audio", &["wav"])
            .add_filter("AIFF Audio", &["aiff", "aif"])
            .add_filter("FLAC Audio", &["flac"])
            .pick_file();

        if let Some(path) = file {
            let path_str = path.to_string_lossy().to_string();
            self.send_command(AudioCommand::LoadWav {
                path: path_str.clone(),
            });
            self.loaded_instrument = Some(path_str);
        }
        Ok(())
    }

    /// Load a specific WAV file path as an instrument.
    pub fn load_instrument(&mut self, path: &str) -> Result<(), Box<dyn std::error::Error>> {
        self.send_command(AudioCommand::LoadWav {
            path: path.to_string(),
        });
        self.loaded_instrument = Some(path.to_string());
        Ok(())
    }

    /// Send a MIDI note on message to the audio thread.
    pub fn midi_note_on(&mut self, note: u8, velocity: u8, channel: u8) {
        self.send_command(AudioCommand::NoteOn {
            note,
            velocity,
            channel,
        });
    }

    /// Send a MIDI note off message to the audio thread.
    pub fn midi_note_off(&mut self, note: u8, channel: u8) {
        self.send_command(AudioCommand::NoteOff { note, channel });
    }

    /// Initialize MIDI input and list available ports.
    pub fn init_midi(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let midi_engine = self
            .midi_engine
            .as_mut()
            .ok_or("Audio not initialized")?;
        midi_engine.scan_ports();
        self.available_midi_ports = midi_engine
            .ports()
            .iter()
            .map(|p| p.name.clone())
            .collect();
        Ok(())
    }

    /// Connect to a MIDI input port by index.
    pub fn connect_midi_port(
        &mut self,
        port_index: usize,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let midi_engine = self
            .midi_engine
            .as_mut()
            .ok_or("MIDI engine not initialized")?;
        midi_engine.connect(port_index)?;
        self.selected_midi_port = midi_engine.selected_port_name();
        Ok(())
    }

    /// Disconnect from the current MIDI port.
    pub fn disconnect_midi(&mut self) {
        if let Some(ref mut engine) = self.midi_engine {
            engine.disconnect();
        }
        self.selected_midi_port = None;
    }

    pub fn is_audio_running(&self) -> bool {
        self.is_audio_running
    }

    pub fn loaded_instrument(&self) -> Option<&str> {
        self.loaded_instrument.as_deref()
    }

    pub fn midi_ports(&self) -> &[String] {
        &self.available_midi_ports
    }

    pub fn selected_midi_port(&self) -> Option<&str> {
        self.selected_midi_port.as_deref()
    }
}

impl Default for DesktopApp {
    fn default() -> Self {
        Self::new()
    }
}

impl eframe::App for DesktopApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("NEXUS Sampler");
            ui.separator();

            ui.group(|ui| {
                ui.heading("Audio");
                ui.label(format!("Sample rate: {}", self.settings.sample_rate));
                ui.label(format!("Buffer size: {}", self.settings.buffer_size));
                ui.label(format!("Audio running: {}", self.is_audio_running));

                if ui.button("Init Audio").clicked() {
                    if let Err(e) = self.init_audio() {
                        ui.colored_label(egui::Color32::RED, format!("Error: {}", e));
                    }
                }
            });

            ui.group(|ui| {
                ui.heading("Instrument");
                let loaded = self.loaded_instrument().map(|s| s.to_string());

                if ui.button("Load WAV File").clicked() {
                    if let Err(e) = self.load_instrument_dialog() {
                        ui.colored_label(egui::Color32::RED, format!("Error: {}", e));
                    }
                }

                if let Some(inst) = loaded {
                    ui.label(format!("Loaded: {}", inst));
                }

                if ui.button("Play Test Note (C4)").clicked() {
                    self.midi_note_on(60, 100, 0);
                }
                if ui.button("Stop Note (C4)").clicked() {
                    self.midi_note_off(60, 0);
                }
            });

            ui.group(|ui| {
                ui.heading("MIDI Input");
                if ui.button("Scan MIDI Ports").clicked() {
                    if let Err(e) = self.init_midi() {
                        ui.colored_label(egui::Color32::RED, format!("MIDI Error: {}", e));
                    } else {
                        ui.colored_label(egui::Color32::GREEN, "MIDI ports scanned");
                    }
                }

                let selected_port = self.selected_midi_port().map(|s| s.to_string());
                let midi_ports: Vec<String> = self.midi_ports().to_vec();

                let selected_display = selected_port.as_deref().unwrap_or("None").to_string();

                egui::ComboBox::from_label("Select Port")
                    .selected_text(selected_display)
                    .show_ui(ui, |ui| {
                        for (i, port) in midi_ports.iter().enumerate() {
                            let is_selected = selected_port.as_deref() == Some(port);
                            if ui.selectable_label(is_selected, port).clicked() {
                                let port_clone = port.clone();
                                if let Err(e) = self.connect_midi_port(i) {
                                    ui.colored_label(
                                        egui::Color32::RED,
                                        format!("Error connecting to {}: {}", port_clone, e),
                                    );
                                }
                            }
                        }
                    });

                if let Some(port) = self.selected_midi_port() {
                    ui.label(format!("Connected: {}", port));
                }
            });

            ui.group(|ui| {
                ui.heading("Status");
                ui.label("Phase 1.5: Core engine stabilized");
                ui.label("WAV reader: Symphonia/hound");
                ui.label("Sample engine: Voices + cache + memory");
                ui.label("Audio thread: Lock-free command channel, no allocations");
                ui.label("MIDI: midir (Note On/Off, CC, Pitch Bend)");
            });
        });

        // Request repaint for audio metering
        ctx.request_repaint_after(std::time::Duration::from_millis(30));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_app_creates() {
        let app = DesktopApp::new();
        assert!(!app.is_audio_running);
        assert!(app.command_tx.is_none());
    }
}
