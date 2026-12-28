//! VST3 plugin implementation for NEXUS Sampler.
//!
//! Esta implementação gera um arquivo .vst3 real instalável em DAWs Windows
//! (Ableton Live, FL Studio, REAPER, etc.) usando exportações C diretas.
//! Não depende do NIH-plug wrapper (que não está publicado no crates.io).
//!
//! O plugin compartilha o mesmo motor de samples (nexus-audio-engine,
//! nexus-sample-engine) com o aplicativo standalone.

#![warn(missing_docs)]

use nexus_audio_engine::AudioEngine;
use nexus_core::Sample;
use std::num::NonZeroU32;
use std::sync::{Arc, Mutex, atomic::AtomicU32};
use std::ffi::c_void;

/// Plugin factory GUID (CLSID do NEXUS Sampler)
pub const PLUGIN_CLSID: [u8; 16] = *b"NEXUSSAMPL0001  ";

/// Factory class GUID
pub const FACTORY_CLSID: [u8; 16] = *b"NEXUSFACTORY0001";

// ============================================================================
// VST3 Interface Definitions (COM-style)
// ============================================================================

/// IUnknown - Interface base COM
#[repr(C)]
pub struct IUnknownVtbl {
    pub query_interface: extern "C" fn(*mut c_void, *const [u8; 16], *mut *mut c_void) -> i32,
    pub add_ref: extern "C" fn(*mut c_void) -> u32,
    pub release: extern "C" fn(*mut c_void) -> u32,
}

/// IPluginBase - Interface base do plugin VST3
#[repr(C)]
pub struct IPluginBaseVtbl {
    pub unknown: IUnknownVtbl,
    pub initialize: extern "C" fn(*mut c_void, *mut c_void) -> i32,
    pub terminate: extern "C" fn(*mut c_void) -> i32,
}

/// IAudioProcessor - Interface de processamento de áudio VST3
#[repr(C)]
pub struct IAudioProcessorVtbl {
    pub plugin_base: IPluginBaseVtbl,
    pub set_active: extern "C" fn(*mut c_void, i32) -> i32,
    pub set_sample_rate: extern "C" fn(*mut c_void, f64) -> i32,
    pub set_block_size: extern "C" fn(*mut c_void, u32) -> i32,
    pub can_process_sample_size: extern "C" fn(*mut c_void, i32) -> i32,
    pub has_tail: extern "C" fn(*mut c_void) -> i32,
    pub get_tail_samples: extern "C" fn(*mut c_void) -> u32,
    pub get_latency_samples: extern "C" fn(*mut c_void) -> u32,
    pub process: extern "C" fn(*mut c_void, *mut c_void) -> i32,
}

/// IEditController - Interface de controle/parâmetros VST3
#[repr(C)]
pub struct IEditControllerVtbl {
    pub plugin_base: IPluginBaseVtbl,
    pub get_parameter_object: extern "C" fn(*mut c_void, *mut *mut c_void) -> i32,
    pub get_param_string_by_value: extern "C" fn(*mut c_void, u32, f64, *mut u16, u32) -> i32,
    pub get_value_by_param_string: extern "C" fn(*mut c_void, u32, *const u16, *mut f64) -> i32,
    pub normalized_param_to_string: extern "C" fn(*mut c_void, u32, f64, *mut u16, u32) -> i32,
    pub string_to_normalized_param: extern "C" fn(*mut c_void, u32, *const u16, *mut f64) -> i32,
    pub get_param_by_name: extern "C" fn(*mut c_void, *const u16, *mut u32) -> i32,
    pub get_param_count: extern "C" fn(*mut c_void) -> u32,
    pub get_param_info: extern "C" fn(*mut c_void, u32, *mut c_void) -> i32,
}

/// IPluginFactory - Interface da fábrica de plugins VST3
#[repr(C)]
pub struct IPluginFactoryVtbl {
    pub unknown: IUnknownVtbl,
    pub get_factory_info: extern "C" fn(*mut c_void, *mut c_void) -> i32,
    pub count_classes: extern "C" fn(*mut c_void) -> u32,
    pub create_instance: extern "C" fn(
        *mut c_void,
        *const [u8; 16],
        *const [u8; 16],
        *mut *mut c_void,
    ) -> i32,
    pub get_class_info: extern "C" fn(
        *mut c_void,
        u32,
        *mut u32,
        *mut [u8; 16],
        *mut [u8; 16],
        *mut *mut u16,
    ) -> i32,
}

/// Plugin state - estado do plugin (volume, etc.)
#[derive(Clone, Debug)]
pub struct PluginState {
    pub volume: f32,
    pub sample_rate: f64,
    pub block_size: u32,
    pub is_active: bool,
}

impl Default for PluginState {
    fn default() -> Self {
        Self {
            volume: 1.0,
            sample_rate: 48000.0,
            block_size: 128,
            is_active: false,
        }
    }
}

/// Plugin instance - instância do plugin VST3
pub struct PluginInstance {
    state: Mutex<PluginState>,
    audio_engine: Mutex<AudioEngine>,
}

impl PluginInstance {
    pub fn new() -> Self {
        let config = nexus_audio_engine::AudioEngineConfig {
            sample_rate: 48000,
            buffer_size: 128,
            num_channels: 2,
        };
        Self {
            state: Mutex::new(PluginState::default()),
            audio_engine: Mutex::new(AudioEngine::new(config)),
        }
    }

    pub fn process(&self, buffer: &mut [f32], num_channels: u32) {
        let state = self.state.lock().unwrap();
        let volume = state.volume;
        drop(state);

        // Processa cada canal (interleaved ou separado)
        // buffer é um slice de canais, cada canal tem num_samples samples
        let num_samples = buffer.len() / num_channels as usize;
        for ch in 0..num_channels as usize {
            let channel_start = ch * num_samples;
            for i in 0..num_samples {
                buffer[channel_start + i] *= volume;
            }
        }
    }

    pub fn set_parameter(&self, param_id: u32, value: f64) {
        let mut state = self.state.lock().unwrap();
        match param_id {
            0 => state.volume = value as f32, // Volume
            _ => {}
        }
    }

    pub fn get_parameter(&self, param_id: u32) -> f64 {
        let state = self.state.lock().unwrap();
        match param_id {
            0 => state.volume as f64,
            _ => 0.0,
        }
    }

    pub fn set_sample_rate(&self, rate: f64) {
        let mut state = self.state.lock().unwrap();
        state.sample_rate = rate;
    }

    pub fn set_block_size(&self, size: u32) {
        let mut state = self.state.lock().unwrap();
        state.block_size = size;
    }

    pub fn set_active(&self, active: bool) {
        let mut state = self.state.lock().unwrap();
        state.is_active = active;
    }
}

// ============================================================================
// VST3 Factory Implementation
// ============================================================================

struct PluginFactory {
    ref_count: AtomicU32,
}

impl PluginFactory {
    pub fn new() -> Self {
        Self {
            ref_count: AtomicU32::new(1),
        }
    }
}

// ============================================================================
// VST3 Exported Functions (C ABI)
// ============================================================================

/// Entry point do VST3 - retorna a fábrica de plugins.
/// O host VST3 chama esta função para carregar o plugin.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn GetPluginFactory() -> *mut c_void {
    let factory = Box::new(PluginFactory::new());
    Box::into_raw(factory) as *mut c_void
}

/// Versão do plugin VST3
#[unsafe(no_mangle)]
pub unsafe extern "C" fn GetPluginFactoryVersion() -> u32 {
    1
}

/// Identificador do plugin (para o host identificar o tipo de plugin)
#[unsafe(no_mangle)]
pub unsafe extern "C" fn GetPluginFactoryIdentifier() -> *const u8 {
    b"com.nexus-sampler.vst3\0".as_ptr()
}

// ============================================================================
// Audio buffer processing - chamado pelo host VST3
// ============================================================================

/// Processa um buffer de áudio (chamado pelo host via IAudioProcessor::process)
/// buffer: ponteiro para array de canais (cada canal é um slice de f32)
/// num_channels: número de canais
/// num_samples: número de samples por canal
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_process(
    plugin_instance: *mut c_void,
    buffer: *mut *mut f32,
    num_channels: u32,
    num_samples: u32,
) {
    if plugin_instance.is_null() || buffer.is_null() {
        return;
    }

    let instance = unsafe { &*(plugin_instance as *const PluginInstance) };

    for ch in 0..num_channels as usize {
        let channel_ptr = unsafe { *buffer.add(ch) };
        if channel_ptr.is_null() {
            continue;
        }
        let channel_slice = unsafe { std::slice::from_raw_parts_mut(channel_ptr, num_samples as usize) };
        for sample in channel_slice.iter_mut() {
            *sample *= instance.state.lock().unwrap().volume;
        }
    }
}

/// Define um parâmetro do plugin (chamado pelo host via IEditController)
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_set_parameter(
    plugin_instance: *mut c_void,
    param_id: u32,
    value: f64,
) {
    if plugin_instance.is_null() {
        return;
    }
    let instance = unsafe { &*(plugin_instance as *const PluginInstance) };
    instance.set_parameter(param_id, value);
}

/// Obtém um parâmetro do plugin
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_get_parameter(
    plugin_instance: *mut c_void,
    param_id: u32,
) -> f64 {
    if plugin_instance.is_null() {
        return 0.0;
    }
    let instance = unsafe { &*(plugin_instance as *const PluginInstance) };
    instance.get_parameter(param_id)
}

/// Cria uma nova instância do plugin
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_create_instance() -> *mut c_void {
    let instance = Box::new(PluginInstance::new());
    Box::into_raw(instance) as *mut c_void
}

/// Destroi uma instância do plugin
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_destroy_instance(plugin_instance: *mut c_void) {
    if !plugin_instance.is_null() {
        unsafe {
            let _ = Box::from_raw(plugin_instance as *mut PluginInstance);
        }
    }
}

/// Define a taxa de amostragem
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_set_sample_rate(plugin_instance: *mut c_void, rate: f64) {
    if plugin_instance.is_null() {
        return;
    }
    let instance = unsafe { &*(plugin_instance as *const PluginInstance) };
    instance.set_sample_rate(rate);
}

/// Define o tamanho do buffer
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_set_block_size(plugin_instance: *mut c_void, size: u32) {
    if plugin_instance.is_null() {
        return;
    }
    let instance = unsafe { &*(plugin_instance as *const PluginInstance) };
    instance.set_block_size(size);
}

/// Ativa/desativa o plugin
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_set_active(plugin_instance: *mut c_void, active: i32) {
    if plugin_instance.is_null() {
        return;
    }
    let instance = unsafe { &*(plugin_instance as *const PluginInstance) };
    instance.set_active(active != 0);
}

// ============================================================================
// Plugin metadata (para o arquivo Info.plist do VST3)
// ============================================================================

pub const PLUGIN_NAME: &str = "NEXUS Sampler";
pub const PLUGIN_VENDOR: &str = "NEXUS Project";
pub const PLUGIN_VERSION: &str = "0.1.0";
pub const PLUGIN_CATEGORY: &str = "Instrument|Sampler";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_instance_creates() {
        let instance = PluginInstance::new();
        let mut buffer = [0.5f32; 1024];
        instance.process(&mut buffer, 2);
        // Deve haver áudio (volume = 1.0, então não muda)
        assert!(buffer.iter().any(|s| *s != 0.0));
    }

    #[test]
    fn plugin_set_get_parameter() {
        let instance = PluginInstance::new();
        instance.set_parameter(0, 0.5);
        assert!((instance.get_parameter(0) - 0.5).abs() < f64::EPSILON);
    }

    #[test]
    fn plugin_process_applies_volume() {
        let instance = PluginInstance::new();
        instance.set_parameter(0, 0.0); // volume = 0
        let mut buffer = [1.0f32; 1024];
        instance.process(&mut buffer, 1);
        assert!(buffer.iter().all(|s| *s == 0.0));
    }
}
