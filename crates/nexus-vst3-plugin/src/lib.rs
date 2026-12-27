//! VST3/CLAP plugin for NEXUS Sampler.
//!
//! NIH-plug based plugin structure using nih_plug_core.
//! The VST3 export wrapper (nih_plug_vst3) can be added from the NIH-plug
//! repository when ready for VST3 export.

#![warn(missing_docs)]

use nih_plug_core::audio_setup::{AudioIOLayout, AuxiliaryBuffers};
use nih_plug_core::buffer::Buffer;
use nih_plug_core::context::process::ProcessContext;
use nih_plug_core::midi::MidiConfig;
use nih_plug_core::params::internals::ParamPtr;
use nih_plug_core::params::Params;
use nih_plug_core::plugin::{ProcessStatus, Plugin};
use std::num::NonZeroU32;
use std::sync::Arc;

/// Dummy params type for the placeholder plugin.
/// Full parameter support will be added when the VST3 export wrapper is integrated.
#[derive(Default)]
struct EmptyParams;

unsafe impl Params for EmptyParams {
    fn param_map(&self) -> Vec<(String, ParamPtr, String)> {
        Vec::new()
    }
}

/// Main plugin struct.
pub struct NexusPlugin {
    params: Arc<EmptyParams>,
}

impl Default for NexusPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl NexusPlugin {
    pub fn new() -> Self {
        Self {
            params: Arc::new(EmptyParams),
        }
    }
}

impl Plugin for NexusPlugin {
    const NAME: &'static str = "NEXUS Sampler";
    const VENDOR: &'static str = "NEXUS Project";
    const URL: &'static str = "https://nexus-sampler.example";
    const EMAIL: &'static str = "info@nexus-sampler.example";
    const VERSION: &'static str = "0.1.0";

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: NonZeroU32::new(2),
        main_output_channels: NonZeroU32::new(2),
        aux_input_ports: &[],
        aux_output_ports: &[],
        ..AudioIOLayout::const_default()
    }];

    const MIDI_INPUT: MidiConfig = MidiConfig::None;
    const MIDI_OUTPUT: MidiConfig = MidiConfig::None;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        // Pass-through: no DSP processing yet in Phase 1 VST3 placeholder
        ProcessStatus::Normal
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_creates() {
        let _plugin = NexusPlugin::new();
    }

    #[test]
    fn plugin_has_empty_params() {
        let plugin = NexusPlugin::new();
        let params = plugin.params();
        assert!(params.param_map().is_empty());
    }

    #[test]
    fn plugin_has_stereo_layout() {
        assert!(!NexusPlugin::AUDIO_IO_LAYOUTS.is_empty());
        assert_eq!(
            NexusPlugin::AUDIO_IO_LAYOUTS[0].main_output_channels.map(|v| v.get()),
            Some(2)
        );
    }
}
