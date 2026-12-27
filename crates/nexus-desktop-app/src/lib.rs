//! Desktop application for NEXUS Sampler.
//!
//! egui-based UI with CPAL audio backend and MIDI input.
//! Uses lock-free command channel between UI and audio thread.

#![warn(missing_docs)]

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crossbeam_channel::{Receiver, Sender};
use egui::Context;

use nexus_audio_engine::AudioEngine;
use nexus_core::Sample;
use nexus_sample_engine::{AudioCommand, MemoryBudget, SampleEngine};
use nexus_settings::Settings;

/// Desktop application with real-time audio and MIDI.
pub struct DesktopApp {
    audio_engine: AudioEngine,
    settings: Settings,
    is_audio_running: bool,
    command_tx: Option<Sender<AudioCommand>>,
    stream: Option<cpal::Stream>,
}

impl DesktopApp {
    pub fn new() -> Self {
        Self {
            audio_engine: AudioEngine::default(),
            settings: Settings::default(),
            is_audio_running: false,
            command_tx: None,
            stream: None,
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

        // Create command channel for lock-free UI -> audio communication
        let (command_tx, command_rx) = crossbeam_channel::unbounded::<AudioCommand>();

        // Initialize sample engine (moved into the audio callback closure)
        let mut se = SampleEngine::new(
            sample_rate,
            64, // 64 voices
            MemoryBudget::default(),
        );

        // Load a test WAV if available
        let _ = se.load_wav("/tmp/nexus_test.wav");

        let channels_for_closure = channels;
        let command_tx_clone = command_tx.clone();

        let stream = device.build_output_stream(
            &config.into(),
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                // Process commands first (lock-free try_recv)
                se.process_commands(&command_rx);

                // Process audio
                let frames = data.len() / channels_for_closure;
                let mut mono_buffer = vec![0.0f32; frames];
                se.process(&mut mono_buffer);

                // Mix mono to interleaved output
                for (frame_idx, sample_val) in mono_buffer.iter().enumerate() {
                    for ch in 0..channels_for_closure {
                        data[frame_idx * channels_for_closure + ch] = *sample_val;
                    }
                }
            },
            |err| eprintln!("Audio stream error: {}", err),
            None,
        )?;

        stream.play()?;
        self.stream = Some(stream);
        self.command_tx = Some(command_tx);
        self.is_audio_running = true;

        self.audio_engine = AudioEngine::new(nexus_audio_engine::AudioEngineConfig {
            sample_rate,
            buffer_size: 512,
            num_channels: channels as u16,
        });

        Ok(())
    }

    /// Send a command to the audio thread.
    fn send_command(&self, cmd: AudioCommand) {
        if let Some(ref tx) = self.command_tx {
            let _ = tx.try_send(cmd);
        }
    }

    /// Load a WAV file as an instrument.
    pub fn load_instrument(&mut self, path: &str) -> Result<(), Box<dyn std::error::Error>> {
        self.send_command(AudioCommand::LoadWav {
            path: path.to_string(),
        });
        Ok(())
    }

    /// Send a MIDI note on message to the audio thread.
    pub fn midi_note_on(&mut self, note: u8, velocity: u8) {
        self.send_command(AudioCommand::NoteOn { note, velocity });
    }

    /// Send a MIDI note off message to the audio thread.
    pub fn midi_note_off(&mut self, note: u8) {
        self.send_command(AudioCommand::NoteOff { note });
    }

    pub fn is_audio_running(&self) -> bool {
        self.is_audio_running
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
                if ui.button("Load Test WAV").clicked() {
                    if let Err(e) = self.load_instrument("/tmp/nexus_test.wav") {
                        ui.colored_label(egui::Color32::RED, format!("Error: {}", e));
                    } else {
                        ui.colored_label(egui::Color32::GREEN, "Load command sent");
                    }
                }
            });

            ui.group(|ui| {
                ui.heading("MIDI Test");
                ui.label("Send note commands to audio thread:");
                if ui.button("Note C4 (60)").clicked() {
                    self.midi_note_on(60, 100);
                }
                if ui.button("Note E4 (64)").clicked() {
                    self.midi_note_on(64, 100);
                }
                if ui.button("Note G4 (67)").clicked() {
                    self.midi_note_on(67, 100);
                }
                if ui.button("All Notes Off").clicked() {
                    self.midi_note_off(0);
                }
            });

            ui.group(|ui| {
                ui.heading("Status");
                ui.label("Phase 1: Core engine operational");
                ui.label("WAV reader: Symphonia/hound");
                ui.label("Sample engine: Voices + cache + memory");
                ui.label("Audio thread: Lock-free command channel");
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
