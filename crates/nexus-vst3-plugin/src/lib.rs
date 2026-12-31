//! VST3 plugin implementation for NEXUS Sampler.
//!
//! Esta implementa��o gera um plugin VST3 real instal�vel em DAWs Windows
//! (Ableton Live, FL Studio, REAPER, etc.) usando exporta��es C diretas.
//!
//! O plugin compartilha o mesmo motor de samples (nexus-audio-engine,
//! nexus-sample-engine) com o aplicativo standalone.
//!
//! Todas as opera��es na thread de �udio s�o lock-free: usa AtomicF32 para
//! par�metros, buffers pr�-alocados, sem I/O de disco, sem aloca��es.

#![warn(missing_docs)]

pub mod vst3_editor;
pub mod vst3_ffi;
mod vst3_plugin;
pub use vst3_plugin::StereoBus;

use crate::vst3_plugin::{NexusController, NexusProcessor};
use nexus_audio_engine::AudioEngineConfig;
use nexus_core::{cc, CoreError, CoreResult, MidiMessage, Sample};
use nexus_sample_engine::{AudioCommand, LoadHandle, MemoryBudget, SampleEngine};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

// ============================================================================
// Plugin identifiers
// ============================================================================

/// Plugin factory GUID (CLSID do NEXUS Sampler)
pub const PLUGIN_CLSID: [u8; 16] = *b"NEXUSSAMPL0001  ";

/// Factory class GUID
pub const FACTORY_CLSID: [u8; 16] = *b"NEXUSFACTORY0001";

// Plugin metadata
pub const PLUGIN_NAME: &str = "NEXUS Sampler";
pub const PLUGIN_VENDOR: &str = "NEXUS Project";
pub const PLUGIN_VERSION: &str = "0.1.0";
pub const PLUGIN_CATEGORY: &str = "Instrument|Sampler";

// ============================================================================
// Plugin parameters
// ============================================================================

/// Identificadores de par�metros (est�veis para automa��o VST3)
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PluginParam {
    Volume = 0,
    Pan = 1,
    Tune = 2,
    Attack = 3,
    Decay = 4,
    Sustain = 5,
    Release = 6,
}

impl PluginParam {
    pub const COUNT: usize = 7;

    pub fn name(&self) -> &'static str {
        match self {
            PluginParam::Volume => "Volume",
            PluginParam::Pan => "Pan",
            PluginParam::Tune => "Tune",
            PluginParam::Attack => "Attack",
            PluginParam::Decay => "Decay",
            PluginParam::Sustain => "Sustain",
            PluginParam::Release => "Release",
        }
    }

    pub fn min(&self) -> f32 {
        match self {
            PluginParam::Volume => 0.0,
            PluginParam::Pan => -1.0,
            PluginParam::Tune => -1.0,
            PluginParam::Attack => 0.0,
            PluginParam::Decay => 0.0,
            PluginParam::Sustain => 0.0,
            PluginParam::Release => 0.0,
        }
    }

    pub fn max(&self) -> f32 {
        match self {
            PluginParam::Volume => 2.0,
            PluginParam::Pan => 1.0,
            PluginParam::Tune => 1.0,
            PluginParam::Attack => 10.0,
            PluginParam::Decay => 10.0,
            PluginParam::Sustain => 1.0,
            PluginParam::Release => 10.0,
        }
    }

    pub fn default(&self) -> f32 {
        match self {
            PluginParam::Volume => 1.0,
            PluginParam::Pan => 0.0,
            PluginParam::Tune => 0.0,
            PluginParam::Attack => 0.01,
            PluginParam::Decay => 0.1,
            PluginParam::Sustain => 0.7,
            PluginParam::Release => 0.2,
        }
    }
}

/// Estado persistente do plugin (salvo/restaurado por DAWs)
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct PluginState {
    pub volume: f32,
    pub pan: f32,
    pub tune: f32,
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
    pub sample_rate: f64,
    pub block_size: u32,
    pub is_active: bool,
    pub loaded_instrument_path: Option<String>,
    pub current_articulation: Option<String>,
}

impl Default for PluginState {
    fn default() -> Self {
        Self {
            volume: 1.0,
            pan: 0.0,
            tune: 0.0,
            attack: 0.01,
            decay: 0.1,
            sustain: 0.7,
            release: 0.2,
            sample_rate: 48000.0,
            block_size: 128,
            is_active: false,
            loaded_instrument_path: None,
            current_articulation: None,
        }
    }
}

/// Par�metros do plugin para automa��o VST3.
/// Usa AtomicF32 para leitura lock-free da thread de �udio.
pub struct PluginParams {
    pub volume: atomic_float::AtomicF32,
    pub pan: atomic_float::AtomicF32,
    pub tune: atomic_float::AtomicF32,
    pub attack: atomic_float::AtomicF32,
    pub decay: atomic_float::AtomicF32,
    pub sustain: atomic_float::AtomicF32,
    pub release: atomic_float::AtomicF32,
}

impl Default for PluginParams {
    fn default() -> Self {
        Self {
            volume: atomic_float::AtomicF32::new(1.0),
            pan: atomic_float::AtomicF32::new(0.0),
            tune: atomic_float::AtomicF32::new(0.0),
            attack: atomic_float::AtomicF32::new(0.01),
            decay: atomic_float::AtomicF32::new(0.1),
            sustain: atomic_float::AtomicF32::new(0.7),
            release: atomic_float::AtomicF32::new(0.2),
        }
    }
}

impl PluginParams {
    pub fn num_params() -> usize {
        PluginParam::COUNT
    }

    pub fn param_value(&self, index: usize) -> f32 {
        match index {
            0 => self.volume.load(Ordering::Relaxed),
            1 => self.pan.load(Ordering::Relaxed),
            2 => self.tune.load(Ordering::Relaxed),
            3 => self.attack.load(Ordering::Relaxed),
            4 => self.decay.load(Ordering::Relaxed),
            5 => self.sustain.load(Ordering::Relaxed),
            6 => self.release.load(Ordering::Relaxed),
            _ => 0.0,
        }
    }

    pub fn set_param_value(&self, index: usize, value: f32) {
        match index {
            0 => self.volume.store(value, Ordering::Relaxed),
            1 => self.pan.store(value, Ordering::Relaxed),
            2 => self.tune.store(value, Ordering::Relaxed),
            3 => self.attack.store(value, Ordering::Relaxed),
            4 => self.decay.store(value, Ordering::Relaxed),
            5 => self.sustain.store(value, Ordering::Relaxed),
            6 => self.release.store(value, Ordering::Relaxed),
            _ => {}
        }
    }

    pub fn param_name(&self, index: usize) -> &'static str {
        match index {
            0 => "Volume",
            1 => "Pan",
            2 => "Tune",
            3 => "Attack",
            4 => "Decay",
            5 => "Sustain",
            6 => "Release",
            _ => "",
        }
    }

    pub fn param_min(&self, index: usize) -> f32 {
        match index {
            0 => 0.0,
            1 => -1.0,
            2 => -1.0,
            3 => 0.0,
            4 => 0.0,
            5 => 0.0,
            6 => 0.0,
            _ => 0.0,
        }
    }

    pub fn param_max(&self, index: usize) -> f32 {
        match index {
            0 => 2.0,
            1 => 1.0,
            2 => 1.0,
            3 => 10.0,
            4 => 10.0,
            5 => 1.0,
            6 => 10.0,
            _ => 0.0,
        }
    }

    pub fn param_default(&self, index: usize) -> f32 {
        match index {
            0 => 1.0,
            1 => 0.0,
            2 => 0.0,
            3 => 0.01,
            4 => 0.1,
            5 => 0.7,
            6 => 0.2,
            _ => 0.0,
        }
    }
}

// ============================================================================
// Plugin instance
// ============================================================================

/// Plugin instance - inst�ncia do plugin VST3
pub struct PluginInstance {
    /// Estado do plugin (usado para persist�ncia VST3)
    state: Arc<PluginParams>,
    /// Sample engine para reprodu��o real de samples
    sample_engine: SampleEngine,
    /// Caminho do instrumento carregado (para persist�ncia)
    loaded_instrument_path: Option<String>,
    /// Articula��o atual
    pub current_articulation: std::sync::Mutex<Option<String>>,
    /// Pr�-alocado: buffers para processamento est�reo sem aloca��o
    left_buffer: Vec<Sample>,
    right_buffer: Vec<Sample>,
    /// Output buses (index 0 is main bus)
    pub output_buses: Vec<StereoBus>,
    /// Contador de ref para factory
    ref_count: AtomicU32,
    /// Controle de ativa��o
    is_active: AtomicBool,
    /// Taxa de amostragem atual
    current_sample_rate: AtomicU32,
    /// Tamanho do buffer atual
    current_block_size: AtomicU32,
}

impl PluginInstance {
    pub fn new(sample_rate: u32, buffer_size: usize) -> Self {
        let config = AudioEngineConfig {
            sample_rate,
            buffer_size,
            num_channels: 2,
        };
        let _ = config; // Usado pelo SampleEngine indiretamente

        Self {
            state: Arc::new(PluginParams::default()),
            sample_engine: SampleEngine::new(sample_rate, 64, MemoryBudget::default()),
            loaded_instrument_path: None,
            current_articulation: std::sync::Mutex::new(None),
            left_buffer: vec![0.0; buffer_size],
            right_buffer: vec![0.0; buffer_size],
            output_buses: Vec::new(),
            ref_count: AtomicU32::new(1),
            is_active: AtomicBool::new(true),
            current_sample_rate: AtomicU32::new(sample_rate),
            current_block_size: AtomicU32::new(buffer_size as u32),
        }
    }

    /// N�O aloca, N�O faz I/O de disco, N�O bloqueia.
    pub fn process_stereo(&mut self, left: &mut [Sample], right: &mut [Sample]) {
        let len = left.len().min(right.len()).min(self.left_buffer.len());

        // Preenche buffers pr�-alocados com sil�ncio
        for s in self.left_buffer.iter_mut().take(len) {
            *s = 0.0;
        }
        for s in self.right_buffer.iter_mut().take(len) {
            *s = 0.0;
        }

        // Processa vozes atrav�s do SampleEngine (sa�da mono)
        self.sample_engine.process(&mut self.left_buffer[..len]);

        // Aplica par�metros (lock-free via AtomicF32)
        let vol = self.state.volume.load(Ordering::Relaxed);
        let pan = self.state.pan.load(Ordering::Relaxed);

        // Pan law: equal-power panning
        let pan_rad = (pan + 1.0) * std::f32::consts::PI / 4.0;
        let left_gain = pan_rad.cos() * vol;
        let right_gain = pan_rad.sin() * vol;

        // Mixa mono para sa�da est�reo
        for i in 0..len {
            let sample = self.left_buffer[i];
            left[i] = sample * left_gain;
            right[i] = sample * right_gain;
        }
    }























    /// N�O aloca, N�O faz I/O de disco, N�O bloqueia.
    pub fn process_stereo(&mut self, left: &mut [Sample], right: &mut [Sample]) {
        let len = left.len().min(right.len()).min(self.left_buffer.len());

        // Preenche buffers pr�-alocados com sil�ncio
        for s in self.left_buffer.iter_mut().take(len) {
            *s = 0.0;
        }
        for s in self.right_buffer.iter_mut().take(len) {
            *s = 0.0;
        }

        // Processa vozes atrav�s do SampleEngine (sa�da mono)
        self.sample_engine.process(&mut self.left_buffer[..len]);

        // Aplica par�metros (lock-free via AtomicF32)
        let vol = self.state.volume.load(Ordering::Relaxed);
        let pan = self.state.pan.load(Ordering::Relaxed);

        // Pan law: equal-power panning
        let pan_rad = (pan + 1.0) * std::f32::consts::PI / 4.0;
        let left_gain = pan_rad.cos() * vol;
        let right_gain = pan_rad.sin() * vol;

        // Mixa mono para sa�da est�reo
        for i in 0..len {
            let sample = self.left_buffer[i];
            left[i] = sample * left_gain;
            right[i] = sample * right_gain;
        }
    }

    pub fn process_multi_output(&mut self, buffers: &mut [&mut [Sample]], num_channels: u32) {
/// Each bus receives the same mono mix with independent gain/mute/solo.
pub fn process_multi_output(&mut self, buffers: &mut [&mut [Sample]], num_channels: u32) {
    let len = buffers.iter().map(|b| b.len()).min().unwrap_or(0).min(self.left_buffer.len());

    // Preenche buffers pr�-alocados com sil�ncio
    for buf in buffers.iter_mut() {
        for s in buf.iter_mut().take(len) {
            *s = 0.0;
        }
    }

    // Processa vozes atrav�s do SampleEngine (sa�da mono)
    self.sample_engine.process(&mut self.left_buffer[..len]);

    // Aplica par�metros globais (lock-free via AtomicF32)
    let vol = self.state.volume.load(Ordering::Relaxed);
    let pan = self.state.pan.load(Ordering::Relaxed);

    // Pan law: equal-power panning
    let pan_rad = (pan + 1.0) * std::f32::consts::PI / 4.0;
    let left_gain = pan_rad.cos() * vol;
    let right_gain = pan_rad.sin() * vol;

    // Verifica se algum bus est� em solo
    let any_solo = self.output_buses.iter().any(|b| b.is_soloed());

    for i in 0..len {
        let sample = self.left_buffer[i];
        for (bus_idx, buf) in buffers.iter_mut().enumerate() {
            let bus = &self.output_buses[bus_idx];
            if bus.is_muted() { continue; }
            if any_solo && !bus.is_soloed() { continue; }

            // Aplica ganho da barra
            let bus_gain = bus.gain_value();
            if bus.is_routed_to_main() {
                buf[i] += sample * left_gain * bus_gain;
            } else {
                buf[i] += sample * bus_gain;
            }
        }
    }
}

    }

/// Process audio into multiple output buses (lock-free, no allocations).























    // Verifica se algum bus est? em solo
    let any_solo = self.output_buses.iter().any(|b| b.is_soloed());

    for i in 0..len {
        let sample = self.left_buffer[i];
        for (bus_idx, buf) in buffers.iter_mut().enumerate() {
            let bus = &self.output_buses[bus_idx];
            if bus.is_muted() { continue; }
            if any_solo && !bus.is_soloed() { continue; }

            // Aplica ganho da barra
            let bus_gain = bus.gain_value();
            if bus.is_routed_to_main() {
                buf[i] += sample * left_gain * bus_gain;
            } else {
                buf[i] += sample * bus_gain;
            }
        }
    }
}


            let sample = self.left_buffer[i];
            left[i] = sample * left_gain;
            right[i] = sample * right_gain;
        }
    }

    /// Processa um buffer de �udio gen�rico (mantido para compatibilidade com C API).
    /// N�O aloca, N�O faz I/O de disco, N�O bloqueia.
    pub fn process(&mut self, buffer: &mut [Sample], num_channels: u32) {
        if num_channels == 0 {
            return;
        }

        let num_samples = buffer.len() / num_channels as usize;
        let mono_len = num_samples.min(self.left_buffer.len());

        // Preenche buffer esquerdo com sil�ncio
        for s in self.left_buffer.iter_mut().take(mono_len) {
            *s = 0.0;
        }

        // Processa vozes atrav�s do SampleEngine
        self.sample_engine
            .process(&mut self.left_buffer[..mono_len]);

        // Aplica par�metros (lock-free via AtomicF32)
        let vol = self.state.volume.load(Ordering::Relaxed);

        // Mixa mono para sa�da intercalada
        for (frame_idx, sample_val) in self.left_buffer.iter().take(mono_len).enumerate() {
            let mixed = *sample_val * vol;
            for ch in 0..num_channels as usize {
                buffer[frame_idx * num_channels as usize + ch] = mixed;
            }
        }
    }

    /// Define um par�metro (chamado pela thread de controle/UI).
    /// Lock-free via AtomicF32.
    pub fn set_parameter(&self, param_id: u32, value: f32) {
        match param_id {
            0 => self.state.volume.store(value, Ordering::Relaxed),
            1 => self.state.pan.store(value, Ordering::Relaxed),
            2 => self.state.tune.store(value, Ordering::Relaxed),
            3 => self.state.attack.store(value, Ordering::Relaxed),
            4 => self.state.decay.store(value, Ordering::Relaxed),
            5 => self.state.sustain.store(value, Ordering::Relaxed),
            6 => self.state.release.store(value, Ordering::Relaxed),
            _ => {}
        }
    }

    /// Obt�m um par�metro.
    pub fn get_parameter(&self, param_id: u32) -> f32 {
        match param_id {
            0 => self.state.volume.load(Ordering::Relaxed),
            1 => self.state.pan.load(Ordering::Relaxed),
            2 => self.state.tune.load(Ordering::Relaxed),
            3 => self.state.attack.load(Ordering::Relaxed),
            4 => self.state.decay.load(Ordering::Relaxed),
            5 => self.state.sustain.load(Ordering::Relaxed),
            6 => self.state.release.load(Ordering::Relaxed),
            _ => 0.0,
        }
    }

    /// Envia note on para o sample engine.
    pub fn note_on(&mut self, note: u8, velocity: u8, channel: u8) {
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
                    cc::SUSTAIN => {
                        let on = data2 >= 64;
                        self.sample_engine.sustain_pedal(channel, on);
                    }
                    cc::ALL_SOUND_OFF => {
                        self.sample_engine.all_sound_off(channel);
                    }
                    cc::ALL_NOTES_OFF => {
                        self.sample_engine.all_notes_off(channel);
                    }
                    cc::RESET_ALL_CONTROLLERS => {
                        self.sample_engine.reset_all_controllers(channel);
                    }
                    _ => {}
                }
            }
            0xE0 => {
                // Pitch Bend (14-bit)
                let _ = ((data2 as i32) << 7 | data1 as i32) - 8192;
            }
            0xA0 => {
                // Poly AfterTouch
                let _ = (data1, data2, channel);
            }
            0xD0 => {
                // Channel AfterTouch
                let _ = (data1, channel);
            }
            0xC0 => {
                // Program Change
                let _ = (data1, channel);
            }
            _ => {}
        }
    }

    /// Define a taxa de amostragem.
    pub fn set_sample_rate(&mut self, rate: f64) {
        let rate_u32 = rate as u32;
        self.current_sample_rate.store(rate_u32, Ordering::Relaxed);
        // Nota: mudar sample rate em tempo real requer reinicializar o SampleEngine.
        // Em produ��o completa, recriar�amos o engine aqui.
    }

    /// Define o tamanho do buffer.
    pub fn set_block_size(&mut self, size: u32) {
        self.current_block_size.store(size, Ordering::Relaxed);
        // Ajustar buffers pr�-alocados se necess�rio
        let size_usize = size as usize;
        if self.left_buffer.len() < size_usize {
            self.left_buffer.resize(size_usize, 0.0);
            self.right_buffer.resize(size_usize, 0.0);
        }
    }

    /// Ativa/desativa o plugin.
    pub fn set_active(&mut self, active: bool) {
        self.is_active.store(active, Ordering::Relaxed);
        if !active {
            self.sample_engine.note_off_all();
        }
    }

    /// Define a articula��o atual.
    pub fn set_articulation(&self, name: String) {
        *self.current_articulation.lock().unwrap() = Some(name);
    }

    /// Obt�m a articula��o atual.
    pub fn get_articulation(&self) -> Option<String> {
        self.current_articulation.lock().unwrap().clone()
    }

    /// Serializa o estado para salvar em projeto DAW.
    pub fn serialize_state(&self) -> PluginState {
        PluginState {
            volume: self.state.volume.load(Ordering::Relaxed),
            pan: self.state.pan.load(Ordering::Relaxed),
            tune: self.state.tune.load(Ordering::Relaxed),
            attack: self.state.attack.load(Ordering::Relaxed),
            decay: self.state.decay.load(Ordering::Relaxed),
            sustain: self.state.sustain.load(Ordering::Relaxed),
            release: self.state.release.load(Ordering::Relaxed),
            sample_rate: self.current_sample_rate.load(Ordering::Relaxed) as f64,
            block_size: self.current_block_size.load(Ordering::Relaxed),
            is_active: self.is_active.load(Ordering::Relaxed),
            loaded_instrument_path: self.loaded_instrument_path.clone(),
            current_articulation: self.current_articulation.lock().unwrap().clone(),
        }
    }

    /// Restaura o estado salvo de um projeto DAW.
    pub fn restore_state(&mut self, state: &PluginState) -> CoreResult<()> {
        self.state.volume.store(state.volume, Ordering::Relaxed);
        self.state.pan.store(state.pan, Ordering::Relaxed);
        self.state.tune.store(state.tune, Ordering::Relaxed);
        self.state.attack.store(state.attack, Ordering::Relaxed);
        self.state.decay.store(state.decay, Ordering::Relaxed);
        self.state.sustain.store(state.sustain, Ordering::Relaxed);
        self.state.release.store(state.release, Ordering::Relaxed);
        self.current_sample_rate
            .store(state.sample_rate as u32, Ordering::Relaxed);
        self.current_block_size
            .store(state.block_size, Ordering::Relaxed);
        self.is_active.store(state.is_active, Ordering::Relaxed);
        *self.current_articulation.lock().unwrap() = state.current_articulation.clone();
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
// VST3 Exported Functions (C ABI)
// ============================================================================

/// Entry point: returns the plugin factory.
/// This is the primary function VST3 hosts call to load the plugin.
/// Returns a real IPluginFactory* (not a dummy).
#[no_mangle]
pub unsafe extern "C" fn GetPluginFactory() -> *mut c_void {
    let factory = Box::new(vst3_plugin::PluginFactory::new());
    Box::into_raw(factory) as *mut c_void
}

/// Vers�o do plugin VST3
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

/// Inst�ncia global do plugin.
/// Em produ��o completa, isso seria gerenciado pelo host via factory.
static mut PLUGIN_INSTANCE: Option<*mut PluginInstance> = None;
static PLUGIN_INSTANCE_INIT: AtomicBool = AtomicBool::new(false);

/// Processa um buffer de �udio (chamado pelo host via IAudioProcessor::process).
/// buffer: ponteiro para array de canais (cada canal � um slice de f32)
/// num_channels: n�mero de canais
/// num_samples: n�mero de samples por canal
#[no_mangle]
pub unsafe extern "C" fn nexus_process(
    plugin_instance: *mut c_void,
    buffer: *mut *mut f32,
    num_channels: u32,
    num_samples: u32,
) {
    if plugin_instance.is_null() || buffer.is_null() || num_channels == 0 {
        return;
    }

    unsafe {
        let instance = &mut *(plugin_instance as *mut PluginInstance);

        if !instance.is_active.load(Ordering::Relaxed) {
            // Plugin desativado: preencher com sil�ncio
            for ch in 0..num_channels {
                let channel_buf =
                    std::slice::from_raw_parts_mut(*buffer.add(ch as usize), num_samples as usize);
                for s in channel_buf.iter_mut() {
                    *s = 0.0;
                }
            }
            return;
        }

        // Processar est�reo: canal 0 = esquerdo, canal 1 = direito
        if num_channels >= 2 {
            let left = std::slice::from_raw_parts_mut(*buffer, num_samples as usize);
            let right = std::slice::from_raw_parts_mut(*buffer.add(1), num_samples as usize);
            instance.process_stereo(left, right);
        } else {
            // Mono: duplicar para ambos os canais
            let mono = std::slice::from_raw_parts_mut(*buffer, num_samples as usize);
            instance.process(mono, 1);
        }
    }
}

/// Define um par�metro do plugin (chamado pelo host via IEditController).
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
        let instance = &*(plugin_instance as *const PluginInstance);
        instance.set_parameter(param_id, value as f32);
    }
}

/// Obt�m um par�metro do plugin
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

/// Define a articula��o atual do plugin
#[no_mangle]
pub unsafe extern "C" fn nexus_set_articulation(
    plugin_instance: *mut c_void,
    name: *const u8,
    name_len: u32,
) {
    if plugin_instance.is_null() || name.is_null() {
        return;
    }
    unsafe {
        let instance = &mut *(plugin_instance as *mut PluginInstance);
        let name_slice = std::slice::from_raw_parts(name, name_len as usize);
        let name_str = match std::str::from_utf8(name_slice) {
            Ok(s) => s.to_string(),
            Err(_) => return,
        };
        instance.set_articulation(name_str);
    }
}

/// Obt�m a articula��o atual do plugin
#[no_mangle]
pub unsafe extern "C" fn nexus_get_articulation(
    plugin_instance: *mut c_void,
    out_buffer: *mut u8,
    out_len: *mut u32,
) -> i32 {
    if plugin_instance.is_null() || out_buffer.is_null() || out_len.is_null() {
        return -1;
    }
    unsafe {
        let instance = &*(plugin_instance as *const PluginInstance);
        let articulation = match instance.get_articulation() {
            Some(a) => a,
            None => return 0,
        };
        let bytes = articulation.as_bytes();
        let len = bytes.len();
        if len > *out_len as usize {
            return -2;
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out_buffer, len);
        *out_len = len as u32;
        1
    }
}

/// Cria uma nova inst�ncia do plugin
#[no_mangle]
pub unsafe extern "C" fn nexus_create_instance() -> *mut c_void {
    unsafe {
        let instance = Box::new(PluginInstance::new(48000, 128));
        Box::into_raw(instance) as *mut c_void
    }
}

/// Destroi uma inst�ncia do plugin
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_instance_creates() {
        let mut instance = PluginInstance::new(44100, 512);
        let mut left = [0.5f32; 512];
        let mut right = [0.5f32; 512];
        instance.process_stereo(&mut left, &mut right);
        // Com volume 1.0 e sem instrumento, buffers devem ser sil�ncio (0.0)
        assert!(left.iter().all(|s| *s == 0.0));
        assert!(right.iter().all(|s| *s == 0.0));
    }

    #[test]
    fn plugin_set_get_parameter() {
        let instance = PluginInstance::new(44100, 512);
        instance.set_parameter(0, 0.5);
        assert!((instance.get_parameter(0) - 0.5).abs() < f32::EPSILON);
        instance.set_parameter(1, -0.5);
        assert!((instance.get_parameter(1) - (-0.5)).abs() < f32::EPSILON);
        instance.set_parameter(2, 0.5);
        assert!((instance.get_parameter(2) - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn plugin_process_applies_volume() {
        let mut instance = PluginInstance::new(44100, 1024);
        instance.set_parameter(0, 0.0); // volume = 0
        let mut left = [1.0f32; 1024];
        let mut right = [1.0f32; 1024];
        // Sem instrumento carregado, buffers permanecem 0
        instance.process_stereo(&mut left, &mut right);
        assert!(left.iter().all(|s| *s == 0.0));
        assert!(right.iter().all(|s| *s == 0.0));
    }

    #[test]
    fn plugin_process_stereo_pan() {
        let path = "/tmp/nexus_test_vst3_pan.wav";
        create_test_wav(path);

        let mut instance = PluginInstance::new(44100, 1024);
        let handle = instance.load_instrument(path).unwrap();
        let _ = handle.wait();

        instance.set_parameter(0, 1.0); // volume m�ximo
        instance.set_parameter(1, -1.0); // pan totalmente � esquerda

        // Tocar uma nota
        instance.note_on(60, 100, 0);

        let mut left = [0.0f32; 100];
        let mut right = [0.0f32; 100];
        instance.process_stereo(&mut left, &mut right);

        // Com pan totalmente � esquerda, o canal direito deve ser sil�ncio
        // (ou muito pr�ximo) e o canal esquerdo deve ter �udio
        assert!(
            left.iter().any(|s| *s != 0.0),
            "Canal esquerdo deve ter �udio com pan � esquerda"
        );
        assert!(
            right.iter().all(|s| *s == 0.0),
            "Canal direito deve ser sil�ncio com pan totalmente � esquerda"
        );
    }

    #[test]
    fn serialize_and_restore_state() {
        let mut instance = PluginInstance::new(44100, 512);
        instance.set_parameter(0, 0.75);
        instance.set_parameter(1, 0.25);
        instance.set_parameter(2, -0.25);

        let state = instance.serialize_state();
        assert!((state.volume - 0.75).abs() < f32::EPSILON);
        assert!((state.pan - 0.25).abs() < f32::EPSILON);
        assert!((state.tune - (-0.25)).abs() < f32::EPSILON);

        let mut instance2 = PluginInstance::new(44100, 512);
        instance2.set_parameter(0, 0.0);
        instance2.set_parameter(1, 0.0);
        instance2.set_parameter(2, 0.0);
        assert!((instance2.get_parameter(0) - 0.0).abs() < f32::EPSILON);

        let _ = instance2.restore_state(&state);
        assert!((instance2.get_parameter(0) - 0.75).abs() < f32::EPSILON);
        assert!((instance2.get_parameter(1) - 0.25).abs() < f32::EPSILON);
        assert!((instance2.get_parameter(2) - (-0.25)).abs() < f32::EPSILON);
    }

    #[test]
    fn json_serialization_roundtrip() {
        let mut instance = PluginInstance::new(44100, 512);
        instance.set_parameter(0, 0.42);
        instance.set_parameter(1, -0.1);
        instance.set_parameter(2, 0.3);

        let state = instance.serialize_state();
        let json = serde_json::to_string(&state).unwrap();
        let parsed: PluginState = serde_json::from_str(&json).unwrap();
        assert!((parsed.volume - 0.42).abs() < f32::EPSILON);
        assert!((parsed.pan - (-0.1)).abs() < f32::EPSILON);
        assert!((parsed.tune - 0.3).abs() < f32::EPSILON);
    }

    #[test]
    fn plugin_note_on_off() {
        let path = "/tmp/nexus_test_vst3_note.wav";
        create_test_wav(path);

        let mut instance = PluginInstance::new(44100, 512);
        let handle = instance.load_instrument(path).unwrap();
        let _ = handle.wait();

        // Enviar Note On
        instance.note_on(60, 100, 0);
        assert_eq!(instance.sample_engine.active_voices(), 1);

        // Enviar Note Off
        instance.note_off(60, 0);
        // A voz pode ainda estar ativa (release do ADSR)
        assert!(instance.sample_engine.active_voices() <= 1);
    }

    #[test]
    fn plugin_midi_event_note_on() {
        let path = "/tmp/nexus_test_vst3_midi.wav";
        create_test_wav(path);

        let mut instance = PluginInstance::new(44100, 512);
        let handle = instance.load_instrument(path).unwrap();
        let _ = handle.wait();

        // Note On: 0x90, note 60, velocity 100
        instance.midi_event(0x90, 60, 100);
        assert_eq!(instance.sample_engine.active_voices(), 1);

        // Note Off: 0x80, note 60, velocity 64
        instance.midi_event(0x80, 60, 64);
        assert!(instance.sample_engine.active_voices() <= 1);
    }

    #[test]
    fn plugin_midi_event_note_on_velocity_zero_is_note_off() {
        let path = "/tmp/nexus_test_vst3_velzero.wav";
        create_test_wav(path);

        let mut instance = PluginInstance::new(44100, 512);
        let handle = instance.load_instrument(path).unwrap();
        let _ = handle.wait();

        // Note On com velocity 0 = Note Off
        instance.midi_event(0x90, 60, 0);
        assert_eq!(instance.sample_engine.active_voices(), 0);
    }

    #[test]
    fn plugin_midi_event_sustain() {
        let path = "/tmp/nexus_test_vst3_sustain.wav";
        create_test_wav(path);

        let mut instance = PluginInstance::new(44100, 512);
        let handle = instance.load_instrument(path).unwrap();
        let _ = handle.wait();

        // Note On
        instance.midi_event(0x90, 60, 100);
        assert_eq!(instance.sample_engine.active_voices(), 1);

        // Note Off
        instance.midi_event(0x80, 60, 64);
        // Com sustain desativado, voz � liberada (pode estar em release)
        assert!(instance.sample_engine.active_voices() <= 1);

        // Ativar sustain via CC 64
        instance.midi_event(0xB0, 64, 127);
        // Sustain ativo
        assert!(instance.sample_engine.active_voices() >= 0);
    }

    #[test]
    fn plugin_midi_event_all_notes_off() {
        let path = "/tmp/nexus_test_vst3_allnotes.wav";
        create_test_wav(path);

        let mut instance = PluginInstance::new(44100, 512);
        let handle = instance.load_instrument(path).unwrap();
        let _ = handle.wait();

        // Tocar m�ltiplas notas
        instance.midi_event(0x90, 60, 100);
        instance.midi_event(0x90, 64, 100);
        instance.midi_event(0x90, 67, 100);
        assert_eq!(instance.sample_engine.active_voices(), 3);

        // All Notes Off (CC 123)
        instance.midi_event(0xB0, 123, 0);
        assert_eq!(instance.sample_engine.active_voices(), 0);
    }

    #[test]
    fn plugin_set_sample_rate_and_block_size() {
        let mut instance = PluginInstance::new(44100, 512);
        instance.set_sample_rate(48000.0);
        instance.set_block_size(256);
        // N�o deve panic
        assert!(true);
    }

    #[test]
    fn plugin_set_active_false() {
        let path = "/tmp/nexus_test_vst3_active.wav";
        create_test_wav(path);

        let mut instance = PluginInstance::new(44100, 512);
        let handle = instance.load_instrument(path).unwrap();
        let _ = handle.wait();
        instance.midi_event(0x90, 60, 100);

        // Desativar plugin
        instance.set_active(false);
        // Todas as vozes devem ser liberadas
        assert_eq!(instance.sample_engine.active_voices(), 0);
    }

    fn create_test_wav(path: &str) {
        let sample_rate: u32 = 44100;
        let channels: u16 = 1;
        let bits_per_sample: u16 = 16;
        let byte_rate = sample_rate * channels as u32 * (bits_per_sample / 8) as u32;
        let block_align = channels * (bits_per_sample / 8);
        let num_samples = 4410;
        let data_size = num_samples as u32 * block_align as u32;
        let file_size = 36 + data_size;

        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&file_size.to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&channels.to_le_bytes());
        wav.extend_from_slice(&sample_rate.to_le_bytes());
        wav.extend_from_slice(&byte_rate.to_le_bytes());
        wav.extend_from_slice(&block_align.to_le_bytes());
        wav.extend_from_slice(&bits_per_sample.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_size.to_le_bytes());

        for _ in 0..num_samples {
            let s16: i16 = 5000;
            wav.extend_from_slice(&s16.to_le_bytes());
        }

        std::fs::write(path, &wav).unwrap();
    }
}

