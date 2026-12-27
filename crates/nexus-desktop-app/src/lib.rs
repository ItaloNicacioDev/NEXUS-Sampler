//! Desktop application for NEXUS Sampler.
//!
//! egui-based UI with CPAL audio backend.

#![warn(missing_docs)]

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use egui::Context;
use eframe::epi;

use nexus_audio_engine::AudioEngine;
use nexus_core::Sample;

/// Desktop app placeholder.
pub struct DesktopApp {
    audio_engine: AudioEngine,
}

impl DesktopApp {
    pub fn new() -> Self {
        Self {
            audio_engine: AudioEngine::default(),
        }
    }

    pub fn run() {
        // Implementado em fases posteriores com eframe/egui
    }
}

impl epi::App for DesktopApp {
    fn name(&self) -> &str {
        "NEXUS Sampler"
    }

    fn update(&mut self, ctx: &Context, _frame: &mut eframe::epi::Frame<'_>) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("NEXUS Sampler");
            ui.label("Fase 1 - Em desenvolvimento");
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_app_creates() {
        let app = DesktopApp::new();
        assert_eq!(app.audio_engine.config.sample_rate, 48000);
    }
}
