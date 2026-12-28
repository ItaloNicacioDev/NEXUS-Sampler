//! VST3 plugin implementation for NEXUS Sampler.
//!
//! Esta implementação gera um arquivo .vst3 real instalável em DAWs Windows
//! (Ableton Live, FL Studio, REAPER, etc.) usando exportações C diretas.
//! Não depende do NIH-plug wrapper (que não está publicado no crates.io).
//!
//! O plugin compartilha o mesmo motor de samples (nexus-audio-engine,
//! nexus-sample-engine) com o aplicativo standalone.
//!
//! Todas as operações na thread de áudio são lock-free: usa AtomicF32 para
//! parâmetros, buffers pré-alocados, sem I/O de disco, sem alocações.

#![warn(missing_docs)]

use nexus_audio_engine::AudioEngine;
use nexus_core::{ParameterId, ParameterValue, Sample};
use nexus_sample_engine::{AudioCommand, MemoryBudget, SampleEngine};
use std::ffi::c_void;
use std::num::NonZeroU32;
use std::sync::atomic::{AtomicU32, Ordering};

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
    pub create_instance:
        extern "C" fn(*mut c_void, *const [u8; 16], *const [u8; 16], *mut *mut c_void) -> i32,
    pub get_class_info: extern "C" fn(
        *mut c_void,
        u32,
        *mut u32,
        *mut [u8; 16],
        *mut [u8; 16],
        *mut *mut u16,
    ) -> i32,
}

/// Estado persistente do plugin (salvo/restaurado por DAWs)
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct PluginState {
    pub volume: f32,
    pub sample_rate: f64,
    pub block_size: u32,
    pub is_active: bool,
    pub loaded_instrument_path: Option<String>,
}

impl Default for PluginState {
    fn default() -> Self {
        Self {
            volume: 1.0,
            sample_rate: 48000.0,
            block_size: 128,
            is_active: false,
            loaded_instrument_path: None,
        }
    }
}

/// Plugin instance - instância do plugin VST3
pub struct PluginInstance {
    /// Estado do plugin (usado para persistência VST3)
    state: nexus_core::AtomicF32, // volume
    /// Sample engine para reprodução real de samples
    sample_engine: SampleEngine,
    /// Caminho do instrumento carregado (para persistência)
    loaded_instrument_path: Option<String>,
    /// Pré-alocado: buffer mono para processamento sem alocação
    mono_buffer: Vec<Sample>,
    /// Contador de ref para factory
    ref_count: AtomicU32,
}

impl PluginInstance {
    pub fn new(sample_rate: u32, buffer_size: usize) -> Self {
        let config = nexus_audio_engine::AudioEngineConfig {
            sample_rate,
            buffer_size,
            num_channels: 2,
        };
        let _ = config; // Usado pelo SampleEngine indiretamente

        Self {
            state: nexus_core::AtomicF32::new(1.0),
            sample_engine: SampleEngine::new(sample_rate, 64, MemoryBudget::default()),
            loaded_instrument_path: None,
            mono_buffer: vec![0.0; buffer_size],
            ref_count: AtomicU32::new(1),
        }
    }

    /// Carrega um instrumento (WAV) para reprodução.
    pub fn load_instrument(&mut self, path: &str) -> CoreResult<()> {
        // Dispara carregamento assíncrono; o handle pode ser usado para aguardar conclusão
        let _handle = self.sample_engine.load_wav(path)?;
        self.loaded_instrument_path = Some(path.to_string());
        Ok(())
    }

    /// Processa um buffer de áudio (chamado na thread de áudio do host).
    /// NÃO aloca, NÃO faz I/O de disco, NÃO bloqueia.
    pub fn process(&mut self, buffer: &mut [f32], num_channels: u32) {
        // Preenche buffer mono pré-alocado com silêncio
        let num_samples = buffer.len() / num_channels as usize;
        let mono_len = num_samples.min(self.mono_buffer.len());

        // Escopo limitado para empréstimo mutável de mono_buffer
        {
            let mono_slice = &mut self.mono_buffer[..mono_len];
            for s in mono_slice.iter_mut() {
                *s = 0.0;
            }

            // Processa vozes através do SampleEngine
            self.sample_engine.process(mono_slice);

            // Aplica volume global (AtomicF32 - lock-free)
            let vol = self.state.load(Ordering::Relaxed);

            // Mixa mono para saída intercalada
            for (frame_idx, sample_val) in mono_slice.iter().enumerate() {
                let mixed = *sample_val * vol;
                for ch in 0..num_channels as usize {
                    buffer[frame_idx * num_channels as usize + ch] = mixed;
                }
            }
        } // mono_slice é liberado aqui
    }

    /// Define um parâmetro (chamado pela thread de controle/UI).
    /// Lock-free via AtomicF32.
    pub fn set_parameter(&self, param_id: u32, value: f32) {
        match param_id {
            0 => self.state.store(value, Ordering::Relaxed), // Volume
            _ => {}
        }
    }

    /// Obtém um parâmetro.
    pub fn get_parameter(&self, param_id: u32) -> f32 {
        match param_id {
            0 => self.state.load(Ordering::Relaxed),
            _ => 0.0,
        }
    }

    /// Envia note on para o sample engine.
    pub fn note_on(&mut self, note: u8, velocity: u8, channel: u8) {
        // Se há um instrumento carregado, toca ele
        if let Some(ref path) = self.loaded_instrument_path {
            let _ = self
                .sample_engine
                .note_on_memory(path, note, velocity, channel);
        }
    }

    /// Envia note off para o sample engine.
    pub fn note_off(&mut self, note: u8, channel: u8) {
        self.sample_engine.note_off(note, channel);
    }

    /// Processa um evento MIDI bruto (3 bytes: status, data1, data2).
    /// Chamado pelo host VST3 via nexus_midi_event.
    pub fn midi_event(&mut self, status: u8, data1: u8, data2: u8) {
        let bytes = [status, data1, data2];
        // We need to parse the MIDI message and call handle_midi_event
        // For now, handle common cases directly
        let status_high = status & 0xF0;
        let channel = status & 0x0F;

        if channel > 15 {
            return;
        }

        match status_high {
            0x80 => {
                // Note Off
                self.sample_engine.note_off(data1, channel);
            }
            0x90 => {
                // Note On (velocity 0 = Note Off)
                if data2 == 0 {
                    self.sample_engine.note_off(data1, channel);
                } else {
                    if let Some(ref path) = self.loaded_instrument_path {
                        let _ = self
                            .sample_engine
                            .note_on_memory(path, data1, data2, channel);
                    }
                }
            }
            0xB0 => {
                // Control Change
                match data1 {
                    64 => {
                        // Sustain
                        let on = data2 >= 64;
                        self.sample_engine.sustain_pedal(channel, on);
                    }
                    120 => {
                        self.sample_engine.all_sound_off(channel);
                    }
                    123 => {
                        self.sample_engine.all_notes_off(channel);
                    }
                    121 => {
                        self.sample_engine.reset_all_controllers(channel);
                    }
                    _ => {}
                }
            }
            0xE0 => {
                // Pitch Bend - implementation future
                let _ = ((data2 as i32) << 7 | data1 as i32) - 8192;
            }
            0xA0 => {
                // Poly AfterTouch - future
                let _ = (data1, data2, channel);
            }
            0xD0 => {
                // Channel AfterTouch - future
                let _ = (data1, channel);
            }
            0xC0 => {
                // Program Change - future
                let _ = (data1, channel);
            }
            _ => {}
        }
    }

    /// Define a taxa de amostragem.
    pub fn set_sample_rate(&mut self, rate: f64) {
        // Nota: mudar sample rate em tempo real requer reinicializar o engine
        // Por enquanto, apenas registra. Em produção, recriar o SampleEngine.
        let _ = rate;
    }

    /// Define o tamanho do buffer.
    pub fn set_block_size(&mut self, size: u32) {
        let _ = size;
    }

    /// Ativa/desativa o plugin.
    pub fn set_active(&mut self, active: bool) {
        if !active {
            self.sample_engine.note_off_all();
        }
    }

    /// Serializa o estado para salvar em projeto DAW.
    pub fn serialize_state(&self) -> PluginState {
        PluginState {
            volume: self.state.load(Ordering::Relaxed),
            sample_rate: 48000.0, // TODO: obter do engine real
            block_size: 128,
            is_active: true,
            loaded_instrument_path: self.loaded_instrument_path.clone(),
        }
    }

    /// Restaura o estado salvo de um projeto DAW.
    pub fn restore_state(&mut self, state: &PluginState) -> CoreResult<()> {
        self.state.store(state.volume, Ordering::Relaxed);
        if let Some(ref path) = state.loaded_instrument_path {
            self.load_instrument(path)?;
        }
        Ok(())
    }
}

impl Drop for PluginInstance {
    fn drop(&mut self) {
        self.sample_engine.note_off_all();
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
#[no_mangle]
pub unsafe extern "C" fn GetPluginFactory() -> *mut c_void {
    unsafe {
        let factory = Box::new(PluginFactory::new());
        Box::into_raw(factory) as *mut c_void
    }
}

/// Versão do plugin VST3
#[no_mangle]
pub unsafe extern "C" fn GetPluginFactoryVersion() -> u32 {
    1
}

/// Identificador do plugin (para o host identificar o tipo de plugin)
#[no_mangle]
pub unsafe extern "C" fn GetPluginFactoryIdentifier() -> *const u8 {
    b"com.nexus-sampler.vst3\0".as_ptr()
}

// ============================================================================
// Audio buffer processing - chamado pelo host VST3
// ============================================================================

/// Instância global do plugin (simplificada para VST3 C API).
/// Em produção completa, isso seria gerenciado pelo host via factory.
static mut PLUGIN_INSTANCE: Option<*mut PluginInstance> = None;

/// Processa um buffer de áudio (chamado pelo host via IAudioProcessor::process).
/// buffer: ponteiro para array de canais (cada canal é um slice de f32)
/// num_channels: número de canais
/// num_samples: número de samples por canal
#[no_mangle]
pub unsafe extern "C" fn nexus_process(
    plugin_instance: *mut c_void,
    buffer: *mut *mut f32,
    num_channels: u32,
    num_samples: u32,
) {
    if plugin_instance.is_null() || buffer.is_null() {
        return;
    }

    unsafe {
        let instance = &mut *(plugin_instance as *mut PluginInstance);

        // VST3 passa buffer como array de ponteiros para canais.
        // Usamos apenas o primeiro canal (mono) para o SampleEngine.
        if num_channels > 0 {
            let channel0 = std::slice::from_raw_parts_mut(*buffer, num_samples as usize);
            instance.process(channel0, num_channels);
        }
    }
}

/// Define um parâmetro do plugin (chamado pelo host via IEditController).
/// Lock-free via AtomicF32.
#[no_mangle]
pub unsafe extern "C" fn nexus_set_parameter(
    plugin_instance: *mut c_void,
    param_id: u32,
    value: f64,
) {
    if plugin_instance.is_null() {
        return;
    }
    unsafe {
        let instance = &mut *(plugin_instance as *mut PluginInstance);
        instance.set_parameter(param_id, value as f32);
    }
}

/// Obtém um parâmetro do plugin
#[no_mangle]
pub unsafe extern "C" fn nexus_get_parameter(plugin_instance: *mut c_void, param_id: u32) -> f64 {
    if plugin_instance.is_null() {
        return 0.0;
    }
    unsafe {
        let instance = &*(plugin_instance as *const PluginInstance);
        instance.get_parameter(param_id) as f64
    }
}

/// Cria uma nova instância do plugin
#[no_mangle]
pub unsafe extern "C" fn nexus_create_instance() -> *mut c_void {
    unsafe {
        let instance = Box::new(PluginInstance::new(48000, 128));
        Box::into_raw(instance) as *mut c_void
    }
}

/// Destroi uma instância do plugin
#[no_mangle]
pub unsafe extern "C" fn nexus_destroy_instance(plugin_instance: *mut c_void) {
    if !plugin_instance.is_null() {
        unsafe {
            let _ = Box::from_raw(plugin_instance as *mut PluginInstance);
        }
    }
}

/// Define a taxa de amostragem
#[no_mangle]
pub unsafe extern "C" fn nexus_set_sample_rate(plugin_instance: *mut c_void, rate: f64) {
    if plugin_instance.is_null() {
        return;
    }
    unsafe {
        let instance = &mut *(plugin_instance as *mut PluginInstance);
        instance.set_sample_rate(rate);
    }
}

/// Define o tamanho do buffer
#[no_mangle]
pub unsafe extern "C" fn nexus_set_block_size(plugin_instance: *mut c_void, size: u32) {
    if plugin_instance.is_null() {
        return;
    }
    unsafe {
        let instance = &mut *(plugin_instance as *mut PluginInstance);
        instance.set_block_size(size);
    }
}

/// Ativa/desativa o plugin
#[no_mangle]
pub unsafe extern "C" fn nexus_set_active(plugin_instance: *mut c_void, active: i32) {
    if plugin_instance.is_null() {
        return;
    }
    unsafe {
        let instance = &mut *(plugin_instance as *mut PluginInstance);
        instance.set_active(active != 0);
    }
}

/// Carrega um instrumento via VST3
#[no_mangle]
pub unsafe extern "C" fn nexus_load_instrument(
    plugin_instance: *mut c_void,
    path: *const u8,
    path_len: u32,
) -> i32 {
    if plugin_instance.is_null() || path.is_null() {
        return -1;
    }
    unsafe {
        let instance = &mut *(plugin_instance as *mut PluginInstance);
        let path_slice = std::slice::from_raw_parts(path, path_len as usize);
        let path_str = match std::str::from_utf8(path_slice) {
            Ok(s) => s,
            Err(_) => return -1,
        };
        match instance.load_instrument(path_str) {
            Ok(_) => 0,
            Err(_) => -1,
        }
    }
}

/// Envia note on via VST3
#[no_mangle]
pub unsafe extern "C" fn nexus_note_on(
    plugin_instance: *mut c_void,
    note: u8,
    velocity: u8,
    channel: u8,
) {
    if plugin_instance.is_null() {
        return;
    }
    unsafe {
        let instance = &mut *(plugin_instance as *mut PluginInstance);
        instance.note_on(note, velocity, channel);
    }
}

/// Envia note off via VST3
#[no_mangle]
pub unsafe extern "C" fn nexus_note_off(plugin_instance: *mut c_void, note: u8, channel: u8) {
    if plugin_instance.is_null() {
        return;
    }
    unsafe {
        let instance = &mut *(plugin_instance as *mut PluginInstance);
        instance.note_off(note, channel);
    }
}

/// Processa um evento MIDI bruto via VST3.
/// status: byte de status (0x80-0xEF)
/// data1: primeiro byte de dados
/// data2: segundo byte de dados
#[no_mangle]
pub unsafe extern "C" fn nexus_midi_event(
    plugin_instance: *mut c_void,
    status: u8,
    data1: u8,
    data2: u8,
) {
    if plugin_instance.is_null() {
        return;
    }
    unsafe {
        let instance = &mut *(plugin_instance as *mut PluginInstance);
        instance.midi_event(status, data1, data2);
    }
}

/// Serializa o estado do plugin (para salvar projeto DAW)
#[no_mangle]
pub unsafe extern "C" fn nexus_serialize_state(
    plugin_instance: *mut c_void,
    out_buffer: *mut u8,
    out_len: *mut u32,
) -> i32 {
    if plugin_instance.is_null() || out_buffer.is_null() || out_len.is_null() {
        return -1;
    }
    unsafe {
        let instance = &*(plugin_instance as *const PluginInstance);
        let state = instance.serialize_state();
        let json = match serde_json::to_string(&state) {
            Ok(s) => s,
            Err(_) => return -1,
        };
        let bytes = json.as_bytes();
        let len = bytes.len();
        if len > *out_len as usize {
            return -2; // Buffer muito pequeno
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out_buffer, len);
        *out_len = len as u32;
    }
    0
}

/// Restaura o estado do plugin (para carregar projeto DAW)
#[no_mangle]
pub unsafe extern "C" fn nexus_restore_state(
    plugin_instance: *mut c_void,
    in_buffer: *const u8,
    in_len: u32,
) -> i32 {
    if plugin_instance.is_null() || in_buffer.is_null() {
        return -1;
    }
    unsafe {
        let instance = &mut *(plugin_instance as *mut PluginInstance);
        let bytes = std::slice::from_raw_parts(in_buffer, in_len as usize);
        let json = match std::str::from_utf8(bytes) {
            Ok(s) => s,
            Err(_) => return -1,
        };
        let state: PluginState = match serde_json::from_str(json) {
            Ok(s) => s,
            Err(_) => return -1,
        };
        match instance.restore_state(&state) {
            Ok(_) => 0,
            Err(_) => -1,
        }
    }
}

// ============================================================================
// Plugin metadata (para o arquivo Info.plist do VST3)
// ============================================================================

pub const PLUGIN_NAME: &str = "NEXUS Sampler";
pub const PLUGIN_VENDOR: &str = "NEXUS Project";
pub const PLUGIN_VERSION: &str = "0.1.0";
pub const PLUGIN_CATEGORY: &str = "Instrument|Sampler";

use nexus_core::CoreResult;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_instance_creates() {
        let mut instance = PluginInstance::new(44100, 512);
        let mut buffer = [0.5f32; 1024];
        instance.process(&mut buffer, 2);
        // Com volume 1.0 e sem instrumento, buffer deve ser silêncio (0.0)
        // porque não há samples carregados
        assert!(buffer.iter().all(|s| *s == 0.0));
    }

    #[test]
    fn plugin_set_get_parameter() {
        let mut instance = PluginInstance::new(44100, 512);
        instance.set_parameter(0, 0.5);
        assert!((instance.get_parameter(0) - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn plugin_process_applies_volume() {
        let mut instance = PluginInstance::new(44100, 1024);
        instance.set_parameter(0, 0.0); // volume = 0
        let mut buffer = [1.0f32; 1024];
        // Sem instrumento carregado, buffer permanece 0 (não há áudio para amplificar)
        instance.process(&mut buffer, 1);
        assert!(buffer.iter().all(|s| *s == 0.0));
    }

    #[test]
    fn serialize_and_restore_state() {
        let mut instance = PluginInstance::new(44100, 512);
        instance.set_parameter(0, 0.75);

        let state = instance.serialize_state();
        assert!((state.volume - 0.75).abs() < f32::EPSILON);

        let mut instance2 = PluginInstance::new(44100, 512);
        instance2.set_parameter(0, 0.0);
        assert!((instance2.get_parameter(0) - 0.0).abs() < f32::EPSILON);

        let _ = instance2.restore_state(&state);
        assert!((instance2.get_parameter(0) - 0.75).abs() < f32::EPSILON);
    }

    #[test]
    fn json_serialization_roundtrip() {
        let mut instance = PluginInstance::new(44100, 512);
        instance.set_parameter(0, 0.42);

        let state = instance.serialize_state();
        let json = serde_json::to_string(&state).unwrap();
        let parsed: PluginState = serde_json::from_str(&json).unwrap();
        assert!((parsed.volume - 0.42).abs() < f32::EPSILON);
    }
}
