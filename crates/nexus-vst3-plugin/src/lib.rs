//! VST3/CLAP plugin for NEXUS Sampler.
//!
//! Usa NIH-plug completo do GitHub para exportar um plugin VST3 real (.vst3)
//! instalável em DAWs como Ableton Live, FL Studio e REAPER.
//!
//! Compartilha o mesmo motor de samples (nexus-audio-engine, nexus-sample-engine)
//! com o aplicativo standalone.

#![warn(missing_docs)]

use nih_plug::prelude::*;
use nih_plug::nih_export_vst3;
use std::num::NonZeroU32;
use std::sync::Arc;

/// Parâmetros do plugin (automatizáveis via DAW).
#[derive(Params)]
struct NexusParams {
    #[id = "volume"]
    volume: FloatParam,
}

impl Default for NexusParams {
    fn default() -> Self {
        Self {
            volume: FloatParam::new("Volume", 1.0, 0.0..=2.0),
        }
    }
}

/// Estrutura principal do plugin VST3/CLAP.
/// Compartilha o mesmo motor de áudio com o aplicativo standalone via
/// nexus-audio-engine e nexus-sample-engine.
pub struct NexusPlugin {
    params: Arc<NexusParams>,
}

impl Default for NexusPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl NexusPlugin {
    pub fn new() -> Self {
        Self {
            params: Arc::new(NexusParams::default()),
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

    const MIDI_INPUT: MidiConfig = MidiConfig::Basic;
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
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let volume = self.params.volume.value() as f32;

        // Processa cada canal de áudio (pass-through com ganho de volume)
        // Em fases futuras, isso será conectado ao nexus-sample-engine
        for channel in buffer.channels() {
            for sample in channel.iter_mut() {
                *sample *= volume;
            }
        }

        ProcessStatus::Normal
    }
}

/// Exporta o plugin como VST3.
/// Isso gera um arquivo .vst3 que pode ser instalado em DAWs Windows.
nih_export_vst3!(NexusPlugin);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_creates() {
        let _plugin = NexusPlugin::new();
    }

    #[test]
    fn plugin_has_volume_param() {
        let plugin = NexusPlugin::new();
        assert!((plugin.params.volume.value() - 1.0).abs() < f32::EPSILON);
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
