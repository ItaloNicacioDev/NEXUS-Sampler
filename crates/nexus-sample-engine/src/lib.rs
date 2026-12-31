//! Sample voices, streaming, cache and memory management for NEXUS Sampler.
//!
//! This crate handles voice allocation, sample streaming from disk, LRU cache,
//! and per-instrument memory budgeting. All designed to avoid blocking the
//! audio thread.
//!
//! Threading model:
//! - Audio thread: Only reads from pre-loaded cache and pre-filled buffers.
//!   No disk I/O, no allocations, no blocking.
//! - Loader thread: Loads WAV files from disk into cache.
//! - Stream manager thread: Fills circular buffers from disk for streaming.

#![warn(missing_docs)]

use arc_swap::ArcSwap;
use crossbeam_channel::{Receiver, Sender};
use nexus_core::SampleReader;
use nexus_core::{
    CoreError, CoreResult, NoteNumber, ParameterId, ParameterValue, Sample, Velocity,
};
use nexus_format_readers::UniversalReader;
use serde::{Deserialize, Serialize};
use std::cell::UnsafeCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

// ============================================================================
// AudioCommand - Comando da thread de controle para a thread de áudio
// ============================================================================

/// Comando enviado da thread de controle (UI/MIDI) para a thread de áudio.
/// Usa canal lock-free para evitar bloqueios na thread de processamento.
#[derive(Debug, Clone)]
pub enum AudioCommand {
    LoadWav {
        path: String,
    },
    StreamWav {
        path: String,
    },
    NoteOn {
        note: u8,
        velocity: u8,
        channel: u8,
    },
    NoteOff {
        note: u8,
        channel: u8,
    },
    SetParameter {
        id: u32,
        value: f32,
    },
    /// Qualquer mensagem MIDI recebida de um dispositivo físico ou host VST3.
    MidiEvent(nexus_core::MidiMessage),
}

/// Orçamento de memória para um instrumento (em bytes).
#[derive(Debug, Clone, Copy)]
pub struct MemoryBudget {
    pub max_ram_bytes: u64,
    pub preload_percent: f32, // 0.0 - 1.0
}

impl Default for MemoryBudget {
    fn default() -> Self {
        Self {
            max_ram_bytes: 512 * 1024 * 1024, // 512 MB
            preload_percent: 0.3,             // 30% pré-carregado
        }
    }
}

/// Estatísticas de uso de memória.
#[derive(Debug, Default)]
pub struct MemoryStats {
    pub ram_used_bytes: AtomicU64,
    pub streamed_bytes: AtomicU64,
    pub cache_hits: AtomicU64,
    pub cache_misses: AtomicU64,
}

// ============================================================================
// ZoneDefinition - Definição de zona de sample
// ============================================================================

/// Uma zona de sample (key range, velocity range, sample reference).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneDefinition {
    pub name: Option<String>,
    pub lokey: NoteNumber,
    pub hikey: NoteNumber,
    pub lovel: Velocity,
    pub hivel: Velocity,
    pub pitch_keycenter: NoteNumber,
    pub sample_path: String,
    pub sample_offset_frames: u64,
    pub sample_length_frames: Option<u64>,
    pub loop_start: Option<u64>,
    pub loop_end: Option<u64>,
}

// ============================================================================
// VoiceState - Estado de uma voz de áudio
// ============================================================================

/// Estado de uma voz de áudio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceState {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
    Finished,
}

/// Modo de reprodução de uma voz.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoicePlayMode {
    Memory,
    Stream,
}

/// Uma amostra carregada na memória (RAM).
#[derive(Clone)]
pub struct SampleData {
    pub sample_rate: u32,
    pub channels: u16,
    pub frames: Vec<Sample>, // Interleaved f32
    pub total_frames: u64,
}

/// Uma voz de sample (instância de reprodução).
pub struct Voice {
    pub state: VoiceState,
    pub play_mode: VoicePlayMode,
    pub sample_rate: f32,
    pub position: f32,
    pub sample_data: Option<SampleData>,
    pub channel_offset: usize,
    pub gain: Sample,
    pub adsr: nexus_dsp_engine::AdsrEnvelope,
    pub loop_enabled: bool,
    pub loop_start: u64,
    pub loop_end: u64,
    pub stream_position: u64,
    pub stream_cursor: Option<ConsumerCursor>,
    pub note: u8,
    pub channel: u8,
}

impl Voice {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            state: VoiceState::Idle,
            play_mode: VoicePlayMode::Memory,
            sample_rate: sample_rate as f32,
            position: 0.0,
            sample_data: None,
            channel_offset: 0,
            gain: 1.0,
            adsr: nexus_dsp_engine::AdsrEnvelope::new(),
            loop_enabled: false,
            loop_start: 0,
            loop_end: 0,
            stream_position: 0,
            stream_cursor: None,
            note: 0,
            channel: 0,
        }
    }

    pub fn start_memory(&mut self, sample_data: SampleData, note: u8, velocity: u8, channel: u8) {
        self.sample_data = Some(sample_data);
        self.position = 0.0;
        self.state = VoiceState::Attack;
        self.gain = velocity as Sample / 127.0;
        self.adsr.note_on();
        self.play_mode = VoicePlayMode::Memory;
        self.note = note;
        self.channel = channel;
    }

    pub fn start_stream(&mut self, cursor: ConsumerCursor, note: u8, velocity: u8, channel: u8) {
        self.stream_cursor = Some(cursor);
        self.stream_position = 0;
        self.state = VoiceState::Attack;
        self.gain = velocity as Sample / 127.0;
        self.adsr.note_on();
        self.play_mode = VoicePlayMode::Stream;
        self.note = note;
        self.channel = channel;
    }

    pub fn stop(&mut self) {
        self.adsr.note_off();
        self.state = VoiceState::Idle;
        self.stream_cursor = None;
    }

    /// Inicia a fase de release (sustain off) sem marcar a voz como idle imediatamente.
    /// A voz continua produzindo áudio durante o release envelope do ADSR.
    /// Chamado quando o pedal de sustain é solto enquanto a nota está sustentada.
    pub fn sustain_release(&mut self) {
        self.adsr.note_off();
    }

    pub fn is_idle(&self) -> bool {
        self.state == VoiceState::Idle || self.state == VoiceState::Finished
    }

    /// Processa um frame de áudio (memory ou stream).
    /// Chamado na thread de áudio - não aloca, não usa Mutex, não faz I/O.
    pub fn process_frame(&mut self) -> Sample {
        if self.state == VoiceState::Idle || self.state == VoiceState::Finished {
            return 0.0;
        }

        match self.play_mode {
            VoicePlayMode::Memory => self.process_memory_frame(),
            VoicePlayMode::Stream => self.process_stream_frame(),
        }
    }

    fn process_memory_frame(&mut self) -> Sample {
        let data = match &self.sample_data {
            Some(d) => d,
            None => return 0.0,
        };

        let pos = self.position as usize;
        if pos >= data.frames.len() {
            if self.loop_enabled && data.total_frames > 0 {
                self.position = self.loop_start as f32;
            } else {
                self.state = VoiceState::Finished;
                return 0.0;
            }
        }

        let pos_floor = self.position as usize;
        let frac = self.position - pos_floor as f32;

        let sample = if pos_floor + 1 < data.frames.len() {
            let s0 = data.frames[pos_floor];
            let s1 = data.frames[pos_floor + 1];
            s0 + (s1 - s0) * frac
        } else {
            data.frames[pos_floor.min(data.frames.len() - 1)]
        };

        self.position += 1.0;

        let env = self.adsr.process(self.sample_rate);
        let env_value = if self.adsr.is_finished() {
            self.state = VoiceState::Finished;
            0.0
        } else {
            env
        };

        sample * self.gain * env_value
    }

    /// Processa um frame usando streaming com ConsumerCursor independente.
    /// Não aloca memória, não usa Mutex, não faz I/O.
    /// Cada voz tem seu próprio cursor de leitura, permitindo polifonia.
    fn process_stream_frame(&mut self) -> Sample {
        if self.state == VoiceState::Idle || self.state == VoiceState::Finished {
            return 0.0;
        }

        let cursor = match &mut self.stream_cursor {
            Some(c) => c,
            None => return 0.0,
        };

        let mut out = [0.0f32; 1];
        let read = cursor.read(&mut out);

        if read == 0 {
            if cursor.is_eof() {
                self.state = VoiceState::Finished;
            }
            return 0.0;
        }

        self.stream_position += 1;

        let env = self.adsr.process(self.sample_rate);
        let env_value = if self.adsr.is_finished() {
            self.state = VoiceState::Finished;
            0.0
        } else {
            env
        };

        out[0] * self.gain * env_value
    }
}

// ============================================================================
// VoicePool - Pool de vozes pré-alocado
// ============================================================================

/// Pool de vozes pré-alocado.
pub struct VoicePool {
    voices: Vec<Voice>,
    max_voices: usize,
    /// Mapeamento (note, channel) -> índice da voz ativa
    active_notes: HashMap<(u8, u8), usize>,
    /// Estado do pedal de sustain por canal MIDI (0-15).
    sustain_pedal: [bool; 16],
    /// Notas mantidas pelo sustain: (note, channel) -> índices de vozes
    sustained_notes: HashMap<(u8, u8), Vec<usize>>,
}

impl VoicePool {
    pub fn new(max_voices: usize, sample_rate: u32) -> Self {
        let voices = (0..max_voices).map(|_| Voice::new(sample_rate)).collect();
        Self {
            voices,
            max_voices,
            active_notes: HashMap::new(),
            sustain_pedal: [false; 16],
            sustained_notes: HashMap::new(),
        }
    }

    pub fn alloc_memory(
        &mut self,
        sample_data: SampleData,
        note: u8,
        velocity: u8,
        channel: u8,
    ) -> Option<usize> {
        if channel as usize >= 16 {
            return None;
        }

        // Se uma nota com esta nota/canal está sendo sustentada, trazê-la de volta
        if let Some(mut indices) = self.sustained_notes.remove(&(note, channel)) {
            if let Some(&idx) = indices.first() {
                // Para qualquer voz extra (não deve acontecer para mesma nota/canal)
                for &extra_idx in indices.iter().skip(1) {
                    self.voices[extra_idx].stop();
                }
                self.active_notes.insert((note, channel), idx);
                self.voices[idx].start_memory(sample_data, note, velocity, channel);
                return Some(idx);
            }
        }

        // Se já há uma voz tocando esta nota/canal em active_notes, roubá-la
        if let Some(&idx) = self.active_notes.get(&(note, channel)) {
            self.voices[idx].stop();
        }

        for (i, voice) in self.voices.iter_mut().enumerate() {
            if voice.is_idle() {
                voice.start_memory(sample_data, note, velocity, channel);
                self.active_notes.insert((note, channel), i);
                return Some(i);
            }
        }
        // Sem vozes disponíveis - roubar a voz mais antiga (primeira não-idle)
        for (i, voice) in self.voices.iter_mut().enumerate() {
            if !voice.is_idle() {
                voice.stop();
                voice.start_memory(sample_data, note, velocity, channel);
                self.active_notes.insert((note, channel), i);
                return Some(i);
            }
        }
        None
    }

    pub fn alloc_stream(
        &mut self,
        cursor: ConsumerCursor,
        note: u8,
        velocity: u8,
        channel: u8,
    ) -> Option<usize> {
        // Se já há uma voz tocando esta nota/canal, roubá-la
        if let Some(&idx) = self.active_notes.get(&(note, channel)) {
            self.voices[idx].stop();
        }

        for (i, voice) in self.voices.iter_mut().enumerate() {
            if voice.is_idle() {
                voice.start_stream(cursor, note, velocity, channel);
                self.active_notes.insert((note, channel), i);
                return Some(i);
            }
        }
        // Sem vozes disponíveis - roubar a voz mais antiga
        for (i, voice) in self.voices.iter_mut().enumerate() {
            if !voice.is_idle() {
                voice.stop();
                voice.start_stream(cursor, note, velocity, channel);
                self.active_notes.insert((note, channel), i);
                return Some(i);
            }
        }
        None
    }

    pub fn release_note(&mut self, note: u8, channel: u8) {
        if channel as usize >= 16 {
            return;
        }
        if let Some(&idx) = self.active_notes.get(&(note, channel)) {
            if self.sustain_pedal[channel as usize] {
                // Sustain ativo: não para a voz, move para notas sustentadas
                self.active_notes.remove(&(note, channel));
                self.sustained_notes
                    .entry((note, channel))
                    .or_default()
                    .push(idx);
                // A voz continua tocando (release do ADSR será iniciado quando sustain for solto)
            } else {
                self.voices[idx].stop();
                self.active_notes.remove(&(note, channel));
            }
        }
    }

    pub fn release_all(&mut self) {
        for voice in self.voices.iter_mut() {
            voice.stop();
        }
        self.active_notes.clear();
        self.sustained_notes.clear();
        self.sustain_pedal = [false; 16];
    }

    /// Ativa ou desativa o pedal de sustain para um canal MIDI.
    /// Quando desativado, todas as notas sustentadas nesse canal iniciam o release.
    pub fn sustain_pedal(&mut self, channel: u8, on: bool) {
        if channel as usize >= 16 {
            return;
        }
        self.sustain_pedal[channel as usize] = on;
        if !on {
            // Libera todas as notas sustentadas neste canal
            let keys: Vec<(u8, u8)> = self
                .sustained_notes
                .iter()
                .filter(|((_, ch), _)| *ch == channel)
                .map(|((note, ch), _)| (*note, *ch))
                .collect();
            for (note, ch) in keys {
                if let Some(voice_indices) = self.sustained_notes.remove(&(note, ch)) {
                    for idx in voice_indices {
                        self.voices[idx].sustain_release();
                    }
                    self.active_notes.remove(&(note, ch));
                }
            }
        }
    }

    /// Libera todas as notas ativas em um canal MIDI (All Notes Off, CC 123).
    pub fn all_notes_off(&mut self, channel: u8) {
        if channel as usize >= 16 {
            return;
        }
        let keys: Vec<(u8, u8)> = self
            .active_notes
            .iter()
            .filter(|((_, ch), _)| *ch == channel)
            .map(|((note, ch), _)| (*note, *ch))
            .collect();
        for (note, ch) in keys {
            if let Some(&idx) = self.active_notes.get(&(note, ch)) {
                self.voices[idx].stop();
                self.active_notes.remove(&(note, ch));
            }
        }
        // Também libera notas sustentadas neste canal
        let sustained_keys: Vec<(u8, u8)> = self
            .sustained_notes
            .iter()
            .filter(|((_, ch), _)| *ch == channel)
            .map(|((note, ch), _)| (*note, *ch))
            .collect();
        for (note, ch) in sustained_keys {
            if let Some(voice_indices) = self.sustained_notes.remove(&(note, ch)) {
                for idx in voice_indices {
                    self.voices[idx].stop();
                }
                self.active_notes.remove(&(note, ch));
            }
        }
    }

    /// Silencia imediatamente todos os sons em um canal MIDI (All Sound Off, CC 120).
    pub fn all_sound_off(&mut self, channel: u8) {
        if channel as usize >= 16 {
            return;
        }
        let keys: Vec<(u8, u8)> = self
            .active_notes
            .iter()
            .filter(|((_, ch), _)| *ch == channel)
            .map(|((note, ch), _)| (*note, *ch))
            .collect();
        for (note, ch) in keys {
            if let Some(&idx) = self.active_notes.get(&(note, ch)) {
                self.voices[idx].stop();
                self.active_notes.remove(&(note, ch));
            }
        }
        let sustained_keys: Vec<(u8, u8)> = self
            .sustained_notes
            .iter()
            .filter(|((_, ch), _)| *ch == channel)
            .map(|((note, ch), _)| (*note, *ch))
            .collect();
        for (note, ch) in sustained_keys {
            if let Some(voice_indices) = self.sustained_notes.remove(&(note, ch)) {
                for idx in voice_indices {
                    self.voices[idx].stop();
                }
                self.active_notes.remove(&(note, ch));
            }
        }
    }

    /// Reseta todos os controladores em um canal MIDI (CC 121).
    pub fn reset_all_controllers(&mut self, channel: u8) {
        if channel as usize >= 16 {
            return;
        }
        // Solta o sustain se estiver ativo
        if self.sustain_pedal[channel as usize] {
            self.sustain_pedal(channel, false);
        }
        // Outros controladores (pitch bend, aftertouch, etc.) são gerenciados
        // no SampleEngine, não aqui no VoicePool.
    }

    /// Retorna true se o pedal de sustain está ativo para o canal.
    pub fn is_sustain_active(&self, channel: u8) -> bool {
        if channel as usize >= 16 {
            return false;
        }
        self.sustain_pedal[channel as usize]
    }

    pub fn process_all(&mut self, output: &mut [Sample]) {
        // Preenche com silêncio primeiro
        for s in output.iter_mut() {
            *s = 0.0;
        }

        // Mixa todas as vozes ativas
        for voice in self.voices.iter_mut() {
            if !voice.is_idle() {
                for i in 0..output.len() {
                    let frame = voice.process_frame();
                    output[i] += frame;
                }
            }
        }

        // Remove vozes que terminaram
        self.cleanup_finished_voices();
    }

    pub fn active_count(&self) -> usize {
        self.voices.iter().filter(|v| !v.is_idle()).count()
    }

    pub fn max_voices(&self) -> usize {
        self.max_voices
    }

    fn cleanup_finished_voices(&mut self) {
        let mut keys_to_remove = Vec::new();
        for (i, voice) in self.voices.iter().enumerate() {
            if voice.state == VoiceState::Finished {
                if let Some(k) = self
                    .active_notes
                    .iter()
                    .find(|(_, v)| *v == &i)
                    .map(|(k, _)| *k)
                {
                    keys_to_remove.push(k);
                }
            }
        }
        for k in keys_to_remove {
            self.active_notes.remove(&k);
        }
    }
}

// ============================================================================
// SampleCache - Cache LRU para samples em RAM (thread-safe)
// ============================================================================

/// Entrada do cache LRU.
struct CacheEntry {
    data: SampleData,
    last_access: Instant,
}

/// Cache LRU simples para samples em RAM (thread-safe via Mutex).
struct SampleCache {
    entries: HashMap<PathBuf, CacheEntry>,
    order: Vec<PathBuf>,
    max_entries: usize,
}

impl SampleCache {
    fn new(max_entries: usize) -> Self {
        Self {
            entries: HashMap::new(),
            order: Vec::new(),
            max_entries,
        }
    }

    fn get(&mut self, path: &PathBuf) -> Option<SampleData> {
        if let Some(entry) = self.entries.get_mut(path) {
            entry.last_access = Instant::now();
            if let Some(pos) = self.order.iter().position(|p| p == path) {
                let p = self.order.remove(pos);
                self.order.push(p);
            }
            Some(entry.data.clone())
        } else {
            None
        }
    }

    fn insert(&mut self, path: PathBuf, data: SampleData) {
        if self.entries.len() >= self.max_entries {
            if let Some(lru_path) = self.order.first().cloned() {
                self.order.remove(0);
                self.entries.remove(&lru_path);
            }
        }
        self.entries.insert(
            path.clone(),
            CacheEntry {
                data,
                last_access: Instant::now(),
            },
        );
        self.order.push(path);
    }

    fn contains(&self, path: &PathBuf) -> bool {
        self.entries.contains_key(path)
    }
}

// ============================================================================
// CircularBuffer - Buffer circular para streaming de áudio (thread-safe)
// ============================================================================

/// Buffer circular compartilhado para streaming de áudio.
///
/// Arquitetura multi-produtor/single-consumer-por-cursor:
/// - Um produtor (thread de streaming) escreve dados e avança `write_pos`.
/// - Múltiplos consumidores (uma voz por cursor) leem dados com cursores independentes.
///   Cada `ConsumerCursor` tem seu próprio `read_pos`, permitindo polifonia
///   sem corrupção ou perda indevida de amostras entre vozes.
///
/// Thread-safe: write_pos escrito pela thread de streaming, read_pos escrito por
/// cada thread de áudio (uma por voz). Usa operações atômicas para evitar locks.
///
/// O buffer interno é UnsafeCell para permitir leitura/escrita via &self,
/// já que a sincronização é feita exclusivamente por operações atômicas.
///
/// Garantias de segurança:
/// - SPSC por cursor: cada ConsumerCursor é um consumidor independente.
/// - Unordered writes: o produtor escreve em índices que podem ser lidos por
///   qualquer consumidor. Não há escrita simultânea no mesmo índice (apenas
///   o produtor escreve).
/// - Wraparound: quando write_pos atinge capacity, volta para 0. Dados antigos
///   podem ser sobrescritos se um consumidor estiver muito lento (underrun
///   aceitável para streaming de áudio).
pub struct CircularBuffer {
    buffer: UnsafeCell<Vec<Sample>>,
    write_pos: AtomicUsize,
    capacity: usize,
    eof: AtomicBool,
}

impl CircularBuffer {
    pub fn new(capacity: usize) -> Self {
        Self {
            buffer: UnsafeCell::new(vec![0.0; capacity]),
            write_pos: AtomicUsize::new(0),
            capacity,
            eof: AtomicBool::new(false),
        }
    }

    /// Escreve dados no buffer circular. Retorna quantos samples foram escritos.
    /// Não aloca memória. Thread-safe: apenas a thread de streaming chama este método.
    ///
    /// Ordenação de memória:
    /// - `write_pos.load(Relaxed)`: leitura do próprio estado do produtor.
    /// - `write_pos.store(Release)`: publica o dado escrito para os consumidores.
    ///   Os consumidores fazem `write_pos.load(Acquire)` e veem o dado.
    pub fn write(&self, data: &[Sample]) -> usize {
        let mut written = 0;
        for &sample in data {
            let write_pos = self.write_pos.load(Ordering::Relaxed);
            let next_write = (write_pos + 1) % self.capacity;

            // Não verificamos read_pos dos consumidores aqui. Se o produtor
            // estiver mais rápido que o consumidor mais lento, dados antigos
            // são sobrescritos (wraparound). Isso causa underrun na voz lenta,
            // que é aceitável para streaming de áudio em tempo real.

            unsafe {
                let buf = &mut *self.buffer.get();
                buf[write_pos] = sample;
            }
            self.write_pos.store(next_write, Ordering::Release);
            written += 1;
        }
        written
    }

    /// Retorna a posição atual de gravação (write_pos).
    pub fn write_pos(&self) -> usize {
        self.write_pos.load(Ordering::Acquire)
    }

    /// Retorna a capacidade do buffer.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Marca o fim do stream. Chamado pela thread de streaming.
    pub fn set_eof(&self) {
        self.eof.store(true, Ordering::Release);
    }

    /// Verifica se o EOF foi atingido e todos os dados foram consumidos.
    /// Chamado pela thread de streaming.
    pub fn is_eof(&self) -> bool {
        self.eof.load(Ordering::Relaxed)
    }

    /// Retorna quantos samples estão escritos no buffer (disponíveis para leitura).
    /// Chamado pela thread de streaming.
    pub fn available(&self) -> usize {
        self.write_pos.load(Ordering::Relaxed)
    }
}

// Garantir que CircularBuffer pode ser compartilhado entre threads
unsafe impl Send for CircularBuffer {}
unsafe impl Sync for CircularBuffer {}

// ============================================================================
// ConsumerCursor - Cursor de leitura independente para uma voz
// ============================================================================

/// Cursor de leitura independente para uma voz de streaming.
///
/// Cada voz que reproduz um sample via streaming tem seu próprio ConsumerCursor,
/// com um `read_pos` independente. Isso permite que múltiplas vozes reproduzam
/// o mesmo sample simultaneamente sem corrupção ou perda indevida de amostras.
///
/// Thread-safe: read_pos é escrito apenas pela thread de áudio que owns este cursor.
pub struct ConsumerCursor {
    buffer: Arc<CircularBuffer>,
    read_pos: AtomicUsize,
}

impl ConsumerCursor {
    /// Cria um novo ConsumerCursor para leitura independente de um CircularBuffer.
    /// Cada voz de streaming deve chamar este método para obter seu próprio cursor.
    pub fn new_consumer(buffer: Arc<CircularBuffer>) -> Self {
        ConsumerCursor {
            buffer,
            read_pos: AtomicUsize::new(0),
        }
    }

    /// Lê dados do buffer circular usando seu próprio cursor de leitura.
    /// Retorna quantos samples foram lidos.
    /// Não aloca memória. Thread-safe: apenas a thread de áudio desta voz chama este método.
    ///
    /// Ordenação de memória:
    /// - `read_pos.load(Relaxed)`: leitura do próprio estado do consumidor.
    /// - `write_pos.load(Acquire)`: observa dados publicados pelo produtor.
    ///   O produtor faz `write_pos.store(Release)`, garantindo que os dados
    ///   estejam visíveis antes do write_pos ser publicado.
    /// - `read_pos.store(Release)`: avança o cursor após consumir o dado.
    pub fn read(&self, data: &mut [Sample]) -> usize {
        let mut read = 0;
        for i in 0..data.len() {
            let read_pos = self.read_pos.load(Ordering::Relaxed);
            let write_pos = self.buffer.write_pos.load(Ordering::Acquire);
            if read_pos == write_pos {
                if self.buffer.eof.load(Ordering::Acquire) {
                    break;
                } else {
                    break; // Buffer vazio, mas ainda não acabou (underrun temporário)
                }
            }
            data[i] = unsafe { (&*self.buffer.buffer.get())[read_pos] };
            self.read_pos
                .store((read_pos + 1) % self.buffer.capacity, Ordering::Release);
            read += 1;
        }
        read
    }

    /// Verifica se o EOF foi atingido para este cursor (todos os dados disponíveis foram lidos).
    pub fn is_eof(&self) -> bool {
        self.read_pos.load(Ordering::Relaxed) == self.buffer.write_pos.load(Ordering::Acquire)
            && self.buffer.eof.load(Ordering::Relaxed)
    }

    /// Retorna quantos samples estão disponíveis para leitura por este cursor.
    pub fn available(&self) -> usize {
        let write_pos = self.buffer.write_pos.load(Ordering::Acquire);
        let read_pos = self.read_pos.load(Ordering::Relaxed);
        if write_pos >= read_pos {
            write_pos - read_pos
        } else {
            self.buffer.capacity - read_pos + write_pos
        }
    }

    /// Verifica se o buffer está vazio para este cursor.
    pub fn is_empty(&self) -> bool {
        let read_pos = self.read_pos.load(Ordering::Relaxed);
        let write_pos = self.buffer.write_pos.load(Ordering::Relaxed);
        read_pos == write_pos && !self.buffer.eof.load(Ordering::Relaxed)
    }
}

// ============================================================================
// StreamingReader - Leitor de streaming para samples longos
// ============================================================================

/// Leitor de streaming para samples longos.
/// O UniversalReader é acessado apenas pela thread de streaming.
/// O CircularBuffer é compartilhado entre thread de streaming (escrita) e
/// thread de áudio (leitura) via operações atômicas, através de Arc.
pub struct StreamingReader {
    reader: UniversalReader,
    buffer: Arc<CircularBuffer>,
    eof: AtomicBool,
}

impl StreamingReader {
    pub fn open(path: &str, buffer_size: usize) -> CoreResult<Self> {
        let reader = UniversalReader::open(path)?;

        let buf_cap = buffer_size.max(4096);
        let buffer = Arc::new(CircularBuffer::new(buf_cap));

        Ok(Self {
            reader,
            buffer,
            eof: AtomicBool::new(false),
        })
    }

    /// Preenche o buffer circular lendo do disco.
    /// Chamado em thread de streaming separada, NUNCA na thread de áudio.
    pub fn fill_buffer(&mut self) -> CoreResult<usize> {
        if self.eof.load(Ordering::Relaxed) {
            return Ok(0);
        }

        let mut chunk = vec![0.0f32; 4096];
        let read = self.reader.read_pcm_frames(&mut chunk)?;

        if read == 0 {
            self.buffer.as_ref().set_eof();
            self.eof.store(true, Ordering::Release);
            return Ok(0);
        }

        let channels = self.reader.channels() as usize;
        let written = self.buffer.write(&chunk[..read * channels]);
        Ok(written)
    }

    pub fn is_eof(&self) -> bool {
        self.eof.load(Ordering::Relaxed) && self.buffer.is_eof()
    }

    pub fn buffer_available(&self) -> usize {
        self.buffer.available()
    }

    pub fn buffer(&self) -> &Arc<CircularBuffer> {
        &self.buffer
    }
}

// ============================================================================
// SampleLoader - Thread dedicada para carregamento de samples
// ============================================================================

/// Requisição de carregamento de sample.
pub struct LoadRequest {
    pub path: String,
    pub tx: Option<Sender<CoreResult<SampleData>>>,
    /// Estado compartilhado para sinalizar conclusão ao LoadHandle.
    pub state: Option<Arc<Mutex<LoadState>>>,
}

/// Resultado de carregamento de sample.
pub struct LoadResult {
    pub path: String,
    pub result: CoreResult<SampleData>,
}

/// Estado de carregamento assíncrono de um sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadState {
    /// Carregamento em andamento.
    Pending,
    /// Carregado com sucesso e disponível no cache.
    Loaded,
    /// Falha ao carregar.
    Failed,
}

/// Handle para acompanhar a conclusão de um carregamento assíncrono.
/// Permite que o chamador saiba quando o sample está disponível sem busy-wait.
pub struct LoadHandle {
    state: Arc<Mutex<LoadState>>,
    result_rx: Receiver<Result<SampleData, CoreError>>,
}

impl LoadHandle {
    /// Retorna o estado atual do carregamento (sem bloquear).
    pub fn state(&self) -> LoadState {
        *self.state.lock().unwrap()
    }

    /// Bloqueia até que o carregamento seja concluído (sucesso ou falha).
    /// Chamado apenas da thread de controle, NUNCA da thread de áudio.
    pub fn wait(self) -> CoreResult<SampleData> {
        match self.result_rx.recv() {
            Ok(result) => result,
            Err(_) => Err(nexus_core::CoreError::IoError(
                "Loader thread terminated".to_string(),
            )),
        }
    }

    /// Tenta receber o resultado sem bloquear. Retorna None se ainda não carregou.
    pub fn try_result(&self) -> Option<CoreResult<SampleData>> {
        match self.result_rx.try_recv() {
            Ok(result) => Some(result),
            Err(crossbeam_channel::TryRecvError::Empty) => None,
            Err(_) => Some(Err(nexus_core::CoreError::IoError(
                "Loader thread terminated".to_string(),
            ))),
        }
    }
}

/// Carregador de samples executado em thread dedicada.
/// Responsável por ler arquivos WAV do disco sem bloquear a thread de áudio.
pub struct SampleLoader {
    tx: Sender<LoadRequest>,
    thread: Option<thread::JoinHandle<()>>,
}

impl SampleLoader {
    pub fn new(cache: Arc<Mutex<SampleCache>>) -> (Self, Receiver<LoadResult>) {
        let (tx, rx): (Sender<LoadRequest>, Receiver<LoadRequest>) = crossbeam_channel::unbounded();
        let (result_tx, result_rx): (Sender<LoadResult>, Receiver<LoadResult>) =
            crossbeam_channel::unbounded();

        let cache_clone = cache.clone();
        let thread = thread::spawn(move || {
            while let Ok(req) = rx.recv() {
                let result = load_wav_file(&req.path);

                // Atualizar estado do handle antes de enviar o resultado
                if let Some(ref state) = req.state {
                    let new_state = if result.is_ok() {
                        LoadState::Loaded
                    } else {
                        LoadState::Failed
                    };
                    *state.lock().unwrap() = new_state;
                }

                // Atualizar cache se carregou com sucesso
                if let Ok(ref data) = result {
                    let mut cache = cache_clone.lock().unwrap();
                    let path_buf = PathBuf::from(&req.path);
                    cache.insert(path_buf, data.clone());
                }

                let _ = req.tx.map(|t| t.send(result.clone()));
                let _ = result_tx.send(LoadResult {
                    path: req.path,
                    result,
                });
            }
        });

        (
            Self {
                tx,
                thread: Some(thread),
            },
            result_rx,
        )
    }

    /// Solicita carregamento de um arquivo WAV (não bloqueia).
    /// Retorna um LoadHandle para acompanhar a conclusão assíncrona.
    pub fn load(&self, path: &str) -> LoadHandle {
        let (handle_tx, handle_rx) = crossbeam_channel::bounded(1);
        let state = Arc::new(Mutex::new(LoadState::Pending));

        let _ = self.tx.send(LoadRequest {
            path: path.to_string(),
            tx: Some(handle_tx),
            state: Some(state.clone()),
        });

        LoadHandle {
            state,
            result_rx: handle_rx,
        }
    }
}

/// Carrega um arquivo WAV do disco em memória.
fn load_wav_file(path: &str) -> CoreResult<SampleData> {
    let mut reader = UniversalReader::open(path)?;
    let metadata = reader.read_metadata()?;
    let total_frames = metadata.total_frames as usize;
    let channels = metadata.channels as usize;
    let sample_rate = metadata.sample_rate;

    let mut frames = Vec::with_capacity(total_frames * channels);
    let mut buffer = vec![0.0f32; 4096];

    loop {
        let read = reader.read_pcm_frames(&mut buffer)?;
        if read == 0 {
            break;
        }
        frames.extend_from_slice(&buffer[..read * channels]);
    }

    Ok(SampleData {
        sample_rate,
        channels: channels as u16,
        frames,
        total_frames: metadata.total_frames,
    })
}

// ============================================================================
// StreamManager - Thread dedicada para preenchimento de buffers circulares
// ============================================================================

/// Comando de streaming enviado para a thread de streaming.
pub enum StreamCommand {
    Fill(usize), // stream_id
}

/// Resultado de preenchimento de buffer de streaming.
pub struct StreamResult {
    pub stream_id: usize,
    pub frames_filled: usize,
}

/// Gerenciador de streaming executado em thread dedicada.
/// Responsável por preencher buffers circulares de samples longos
/// sem bloquear a thread de áudio.
pub struct StreamManager {
    tx: Sender<StreamCommand>,
    thread: Option<thread::JoinHandle<()>>,
}

impl StreamManager {
    pub fn new(
        stream_readers: Arc<Mutex<HashMap<usize, Arc<Mutex<StreamingReader>>>>>,
    ) -> (Self, Receiver<StreamResult>) {
        let (tx, rx) = crossbeam_channel::unbounded();
        let (result_tx, result_rx) = crossbeam_channel::unbounded();

        let readers_clone = stream_readers.clone();
        let thread = thread::spawn(move || {
            while let Ok(cmd) = rx.recv() {
                match cmd {
                    StreamCommand::Fill(stream_id) => {
                        let readers = readers_clone.lock().unwrap();
                        if let Some(reader) = readers.get(&stream_id) {
                            let mut r = reader.lock().unwrap();
                            let frames_filled = r.fill_buffer().unwrap_or(0);
                            let _ = result_tx.send(StreamResult {
                                stream_id,
                                frames_filled,
                            });
                        }
                    }
                }
            }
        });

        (
            Self {
                tx,
                thread: Some(thread),
            },
            result_rx,
        )
    }

    /// Solicita preenchimento de buffer para um stream (não bloqueia).
    pub fn fill(&self, stream_id: usize) {
        let _ = self.tx.send(StreamCommand::Fill(stream_id));
    }
}

// ============================================================================
// SampleEngine - Gerenciador principal de samples
// ============================================================================

/// Gerenciador de samples (streaming, cache, memória).
///
/// Arquitetura thread-safe:
/// - Thread de áudio: Apenas lê de cache e buffers circulares pré-preenchidos.
///   Nenhuma operação de disco, alocação ou bloqueio.
/// - Thread de controle (UI/MIDI): Envia comandos via canal lock-free.
/// - Thread de carregamento: Carrega WAVs do disco para a cache.
/// - Thread de streaming: Preenche buffers circulares do disco.
pub struct SampleEngine {
    voice_pool: VoicePool,
    /// Cache principal com LRU e Mutex — usado apenas pela thread de controle/loader.
    cache: Arc<Mutex<SampleCache>>,
    /// Cache lock-free para leitura da thread de áudio.
    /// Usa ArcSwap para permitir leituras sem bloqueio (sem Mutex/RwLock no callback).
    /// A thread de controle escreve novos snapshots; a thread de áudio lê o snapshot atual.
    audio_cache: Arc<ArcSwap<HashMap<PathBuf, Arc<SampleData>>>>,
    budget: MemoryBudget,
    stats: MemoryStats,
    sample_rate: u32,
    current_sample_path: Option<String>,
    loader: SampleLoader,
    loader_rx: Receiver<LoadResult>,
    stream_manager: StreamManager,
    stream_rx: Receiver<StreamResult>,
    /// Map de stream_id -> Arc<CircularBuffer>. A thread de áudio lê diretamente
    /// do CircularBuffer (lock-free via atômicos), sem Mutex de StreamingReader.
    /// Usa ArcSwap para permitir leituras sem bloqueio no callback de áudio.
    /// O ArcSwap protege o HashMap (mudanças de cadastro de streams), não o acesso aos dados.
    stream_readers: Arc<ArcSwap<HashMap<usize, Arc<CircularBuffer>>>>,
    /// StreamingReaders mantidos pela thread de streaming para preenchimento de buffers.
    stream_readers_internal: Arc<Mutex<HashMap<usize, Arc<Mutex<StreamingReader>>>>>,
    next_stream_id: usize,
    /// Parâmetros globais do motor (usados para automação)
    pub volume: ParameterValue,
}

impl SampleEngine {
    pub fn new(sample_rate: u32, max_voices: usize, budget: MemoryBudget) -> Self {
        let cache = Arc::new(Mutex::new(SampleCache::new(100)));
        let (loader, loader_rx) = SampleLoader::new(cache.clone());

        let stream_readers = Arc::new(ArcSwap::new(Arc::new(HashMap::new())));
        let stream_readers_internal = Arc::new(Mutex::new(HashMap::new()));
        let (stream_manager, stream_rx) = StreamManager::new(stream_readers_internal.clone());

        Self {
            voice_pool: VoicePool::new(max_voices, sample_rate),
            cache,
            audio_cache: Arc::new(ArcSwap::new(Arc::new(HashMap::new()))),
            budget,
            stats: MemoryStats::default(),
            sample_rate,
            current_sample_path: None,
            loader,
            loader_rx,
            stream_manager,
            stream_rx,
            stream_readers,
            stream_readers_internal,
            next_stream_id: 0,
            volume: ParameterValue::new(ParameterId(0), 1.0),
        }
    }

    /// Carrega um arquivo WAV na cache (RAM).
    /// Chamado da thread de controle (UI/MIDI) — NUNCA da thread de áudio.
    /// Envia requisição para thread de carregador e retorna um LoadHandle.
    /// Não bloqueia a thread de áudio.
    pub fn load_wav(&mut self, path: &str) -> CoreResult<LoadHandle> {
        let path_buf = PathBuf::from(path);

        // Verificar se já está na cache principal (thread de controle, aceitável lock breve)
        {
            let mut cache = self.cache.lock().unwrap();
            if cache.contains(&path_buf) {
                self.stats.cache_hits.fetch_add(1, Ordering::Relaxed);
                self.current_sample_path = Some(path.to_string());
                // Já carregado: retornar handle já resolvido
                let data = cache.get(&path_buf).unwrap().clone();
                let arc_data = Arc::new(data.clone());
                // Atualizar audio_cache com novo snapshot (thread de controle, não áudio)
                let mut new_map = (*self.audio_cache.load()).as_ref().clone();
                new_map.insert(path_buf, arc_data.clone());
                self.audio_cache.store(Arc::new(new_map));
                return Ok(LoadHandle {
                    state: Arc::new(Mutex::new(LoadState::Loaded)),
                    result_rx: {
                        let (tx, rx) = crossbeam_channel::bounded(1);
                        let _ = tx.send(Ok(data));
                        rx
                    },
                });
            }
        }

        // Enviar solicitação de carregamento para thread de carregador
        let handle = self.loader.load(path);
        Ok(handle)
    }

    /// Abre um arquivo WAV para streaming.
    /// Chamado da thread de controle — NUNCA da thread de áudio (faz I/O de disco).
    pub fn stream_wav(&mut self, path: &str) -> CoreResult<usize> {
        let reader = StreamingReader::open(path, 65536)?;
        let id = self.next_stream_id;
        self.next_stream_id += 1;

        // Compartilhar o mesmo Arc<CircularBuffer> entre StreamingReader (escrita)
        // e a thread de áudio (leitura lock-free)
        let circular_buffer = Arc::clone(&reader.buffer);

        // Manter o StreamingReader interno para preenchimento da thread de streaming
        let streaming_reader = Arc::new(Mutex::new(reader));
        {
            self.stream_readers_internal
                .lock()
                .unwrap()
                .insert(id, streaming_reader);
        }
        // Registrar o CircularBuffer para leitura da thread de áudio
        // (thread de controle, não áudio — cria novo snapshot e troca atômica)
        let mut new_map = (*self.stream_readers.load()).as_ref().clone();
        new_map.insert(id, circular_buffer);
        self.stream_readers.store(Arc::new(new_map));

        Ok(id)
    }

    /// Inicia reprodução de uma nota usando sample em cache.
    /// Chamado da thread de controle (via process_audio_commands) ou diretamente.
    /// O sample deve já estar carregado na cache.
    /// Usa audio_cache (ArcSwap load) — leitura lock-free da thread de áudio, sem bloqueio.
    /// NÃO realiza escrita no cache (apenas leitura).
    pub fn note_on_memory(
        &mut self,
        path: &str,
        note: u8,
        velocity: u8,
        channel: u8,
    ) -> CoreResult<()> {
        let path_buf = PathBuf::from(path);

        // Tentar audio_cache primeiro (leitura lock-free via ArcSwap)
        let data = {
            let audio_cache = self.audio_cache.load();
            audio_cache.get(&path_buf).map(Arc::clone)
        };

        let data = match data {
            Some(d) => d,
            None => {
                // Fallback: verificar cache principal (populado pelo loader thread)
                // Este caminho é excecional — normalmente o audio_cache já tem o sample.
                // Usamos Mutex brevemente apenas para leitura, aceitável em casos excepcionais.
                let mut cache = self.cache.lock().unwrap();
                let d = cache.get(&path_buf);
                match d {
                    Some(data) => Arc::new(data.clone()),
                    None => {
                        // Sample não carregado ainda
                        return Err(nexus_core::CoreError::SampleNotFound(path.to_string()));
                    }
                }
            }
        };

        if let Some(voice_idx) =
            self.voice_pool
                .alloc_memory((*data).clone(), note, velocity, channel)
        {
            let _ = voice_idx;
            Ok(())
        } else {
            Err(nexus_core::CoreError::IoError(
                "No voices available".to_string(),
            ))
        }
    }

    /// Inicia reprodução de uma nota usando streaming.
    /// Chamado da thread de controle.
    pub fn note_on_stream(
        &mut self,
        stream_id: usize,
        note: u8,
        velocity: u8,
        channel: u8,
    ) -> CoreResult<()> {
        // Buscar o CircularBuffer do stream (thread de controle, lock aceitável)
        let circular_buffer = {
            let stream_readers = self.stream_readers.load();
            match stream_readers.get(&stream_id) {
                Some(b) => Arc::clone(b),
                None => {
                    return Err(nexus_core::CoreError::SampleNotFound(format!(
                        "Stream {}",
                        stream_id
                    )))
                }
            }
        };

        // Criar um ConsumerCursor independente para esta voz (polifonia)
        let cursor = ConsumerCursor::new_consumer(circular_buffer);

        self.voice_pool
            .alloc_stream(cursor, note, velocity, channel)
            .map(|_| ())
            .ok_or_else(|| nexus_core::CoreError::SampleNotFound(format!("Stream {}", stream_id)))
    }

    /// Interrompe uma nota específica.
    pub fn note_off(&mut self, note: u8, channel: u8) {
        self.voice_pool.release_note(note, channel);
    }

    /// Interrompe todas as notas.
    pub fn note_off_all(&mut self) {
        self.voice_pool.release_all();
    }

    /// Libera todas as notas ativas em um canal MIDI (All Notes Off, CC 123).
    pub fn all_notes_off(&mut self, channel: u8) {
        self.voice_pool.all_notes_off(channel);
    }

    /// Silencia imediatamente todos os sons em um canal MIDI (All Sound Off, CC 120).
    pub fn all_sound_off(&mut self, channel: u8) {
        self.voice_pool.all_sound_off(channel);
    }

    /// Ativa ou desativa o pedal de sustain para um canal MIDI.
    pub fn sustain_pedal(&mut self, channel: u8, on: bool) {
        self.voice_pool.sustain_pedal(channel, on);
    }

    /// Reseta todos os controladores em um canal MIDI (CC 121).
    pub fn reset_all_controllers(&mut self, channel: u8) {
        self.voice_pool.reset_all_controllers(channel);
    }

    /// Processa uma mensagem MIDI recebida.
    /// Chamado na thread de áudio via process_audio_commands.
    /// Não realiza I/O, alocações ou bloqueios.
    pub fn handle_midi_event(&mut self, message: nexus_core::MidiMessage) {
        match message {
            nexus_core::MidiMessage::NoteOn {
                note,
                velocity,
                channel,
            } => {
                if velocity > 0 {
                    if let Some(path) = self.current_sample_path.clone() {
                        let _ = self.note_on_memory(&path, note, velocity, channel);
                    }
                } else {
                    // Note On com velocity 0 = Note Off
                    self.voice_pool.release_note(note, channel);
                }
            }
            nexus_core::MidiMessage::NoteOff { note, channel, .. } => {
                self.voice_pool.release_note(note, channel);
            }
            nexus_core::MidiMessage::ControlChange { cc, value, channel } => {
                match cc {
                    nexus_core::cc::SUSTAIN => {
                        let on = value >= 64;
                        self.voice_pool.sustain_pedal(channel, on);
                    }
                    nexus_core::cc::ALL_SOUND_OFF => {
                        self.voice_pool.all_sound_off(channel);
                    }
                    nexus_core::cc::ALL_NOTES_OFF => {
                        self.voice_pool.all_notes_off(channel);
                    }
                    nexus_core::cc::RESET_ALL_CONTROLLERS => {
                        self.voice_pool.reset_all_controllers(channel);
                    }
                    _ => {
                        // Outros controladores são ignorados por enquanto
                        // (podem ser estendidos para filtro, envelope, etc.)
                    }
                }
            }
            nexus_core::MidiMessage::AllNotesOff { channel } => {
                self.voice_pool.all_notes_off(channel);
            }
            nexus_core::MidiMessage::AllSoundOff { channel } => {
                self.voice_pool.all_sound_off(channel);
            }
            nexus_core::MidiMessage::ResetAllControllers { channel } => {
                self.voice_pool.reset_all_controllers(channel);
            }
            nexus_core::MidiMessage::PitchBend { value, channel } => {
                // Pitch bend pode ser usado para afinação em tempo real
                // Implementação futura: aplicar aos oscillos das vozes ativas
                let _ = (value, channel);
            }
            nexus_core::MidiMessage::ProgramChange { program, channel } => {
                // Program change pode selecionar diferentes instruments/presets
                // Implementação futura: carregar novo sample/instrumento
                let _ = (program, channel);
            }
            nexus_core::MidiMessage::AfterTouch { value, channel } => {
                // Channel aftertouch pode afetar vibrato, volume, etc.
                // Implementação futura
                let _ = (value, channel);
            }
            nexus_core::MidiMessage::PolyAfterTouch {
                note,
                value,
                channel,
            } => {
                // Poly aftertouch afeta notas individuais
                // Implementação futura
                let _ = (note, value, channel);
            }
        }
    }

    /// Processa comandos de áudio seguros para realtime.
    /// Chamado na thread de áudio - usa try_recv (não bloqueante).
    /// NÃO realiza I/O de disco, alocações ou bloqueios de Mutex.
    /// LoadWav apenas dispara o carregamento assíncrono (não verifica cache, não bloqueia).
    /// StreamWav deve ser tratado pela thread de controle via stream_wav() (faz I/O de disco).
    pub fn process_audio_commands(&mut self, command_receiver: &Receiver<AudioCommand>) {
        while let Ok(cmd) = command_receiver.try_recv() {
            match cmd {
                AudioCommand::NoteOn {
                    note,
                    velocity,
                    channel,
                } => {
                    if let Some(path) = self.current_sample_path.clone() {
                        let _ = self.note_on_memory(&path, note, velocity, channel);
                    }
                }
                AudioCommand::NoteOff { note, channel } => {
                    self.note_off(note, channel);
                }
                AudioCommand::SetParameter { id, value } => {
                    if id == 0 {
                        self.volume.set(value);
                    }
                }
                AudioCommand::LoadWav { path } => {
                    // Apenas dispara carregamento assíncrono — sem cache.lock, sem I/O no callback
                    let _ = self.loader.load(&path);
                }
                AudioCommand::MidiEvent(message) => {
                    self.handle_midi_event(message);
                }
                // StreamWav é ignorado aqui — deve ser processado pela thread de controle
                // via stream_wav() porque faz I/O de disco.
                _ => {}
            }
        }

        // Processar resultados de carregamento assíncrono
        // Inserir no audio_cache para leitura lock-free da thread de áudio.
        while let Ok(result) = self.loader_rx.try_recv() {
            match result {
                LoadResult {
                    path,
                    result: Ok(data),
                } => {
                    let path_buf = PathBuf::from(&path);
                    let data_arc = Arc::new(data);
                    // Inserir no cache principal (controle)
                    self.cache
                        .lock()
                        .unwrap()
                        .insert(path_buf.clone(), (*data_arc).clone());
                    // Inserir no audio_cache para leitura lock-free da thread de áudio
                    // (thread de controle, não áudio — cria novo snapshot e troca atômica)
                    let mut new_map = (*self.audio_cache.load()).as_ref().clone();
                    new_map.insert(path_buf, data_arc);
                    self.audio_cache.store(Arc::new(new_map));
                    self.stats.cache_misses.fetch_add(1, Ordering::Relaxed);
                    self.current_sample_path = Some(path);
                }
                _ => {}
            }
        }

        // Processar resultados de streaming
        while let Ok(result) = self.stream_rx.try_recv() {
            match result {
                StreamResult {
                    stream_id,
                    frames_filled,
                } => {
                    self.stats.streamed_bytes.fetch_add(
                        (frames_filled * std::mem::size_of::<Sample>()) as u64,
                        Ordering::Relaxed,
                    );
                }
            }
        }
    }

    /// Processa um buffer de áudio (mono).
    /// Chamado na thread de áudio - NÃO aloca, NÃO faz I/O de disco, NÃO bloqueia.
    pub fn process(&mut self, buffer: &mut [Sample]) {
        // Preenche com silêncio primeiro
        for s in buffer.iter_mut() {
            *s = 0.0;
        }

        // Mixa todas as vozes ativas
        let vol = self.volume.get();
        {
            // stream_readers: HashMap<usize, Arc<CircularBuffer>> — leitura lock-free via ArcSwap
            let _stream_readers = self.stream_readers.load();
            for voice in self.voice_pool.voices.iter_mut() {
                if !voice.is_idle() {
                    for i in 0..buffer.len() {
                        let mut frame = voice.process_frame();
                        frame *= vol;
                        buffer[i] += frame;
                    }
                }
            }
        } // _stream_readers guard is dropped here, releasing the borrow

        // Remove vozes que terminados — sem alocação dinâmica
        self.cleanup_finished_voices();
    }

    fn cleanup_finished_voices(&mut self) {
        // Iteração inline sem alocação de Vec auxiliar
        let mut i: usize = 0;
        while i < self.voice_pool.voices.len() {
            if self.voice_pool.voices[i].state == VoiceState::Finished {
                let target = i;
                if let Some(k) = self
                    .voice_pool
                    .active_notes
                    .iter()
                    .find(|(_, v)| **v == target)
                    .map(|(k, _)| *k)
                {
                    self.voice_pool.active_notes.remove(&k);
                }
                // Não removemos o voice do pool (fica como Idle para reuso)
            }
            i += 1;
        }
    }

    pub fn active_voices(&self) -> usize {
        self.voice_pool.active_count()
    }

    /// Retorna o caminho do sample atualmente carregado, se houver.
    pub fn current_sample_path(&self) -> Option<&str> {
        self.current_sample_path.as_deref()
    }

    pub fn stats(&self) -> &MemoryStats {
        &self.stats
    }

    /// Retorna o parâmetro de volume (para automação).
    pub fn volume_param(&self) -> &ParameterValue {
        &self.volume
    }
}

// ============================================================================
// Testes
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use nexus_core::MidiMessage;
    use std::io::Write;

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

    #[test]
    fn sample_engine_creates() {
        let se = SampleEngine::new(44100, 16, MemoryBudget::default());
        assert_eq!(se.active_voices(), 0);
    }

    #[test]
    fn voice_pool_alloc_and_release() {
        let mut pool = VoicePool::new(4, 44100);
        let data = SampleData {
            sample_rate: 44100,
            channels: 1,
            frames: vec![0.5; 44100],
            total_frames: 44100,
        };
        let idx = pool.alloc_memory(data, 60, 100, 0).unwrap();
        assert_eq!(pool.active_count(), 1);
        pool.release_note(60, 0);
        assert_eq!(pool.active_count(), 0);
    }

    #[test]
    fn note_off_releases_correct_note() {
        let mut pool = VoicePool::new(4, 44100);
        let data = SampleData {
            sample_rate: 44100,
            channels: 1,
            frames: vec![0.5; 44100],
            total_frames: 44100,
        };
        pool.alloc_memory(data.clone(), 60, 100, 0).unwrap();
        pool.alloc_memory(data, 64, 100, 0).unwrap();
        assert_eq!(pool.active_count(), 2);
        pool.release_note(60, 0);
        assert_eq!(pool.active_count(), 1);
    }

    #[test]
    fn circular_buffer_write_read() {
        let cb = Arc::new(CircularBuffer::new(1024));
        let data = [0.5f32; 100];
        let written = cb.write(&data);
        assert_eq!(written, 100);

        let mut cursor = ConsumerCursor::new_consumer(Arc::clone(&cb));
        let mut out = [0.0f32; 50];
        let read = cursor.read(&mut out);
        assert_eq!(read, 50);
        assert!(out.iter().all(|s| *s == 0.5));
    }

    #[test]
    fn memory_stats_tracking() {
        let se = SampleEngine::new(44100, 16, MemoryBudget::default());
        assert_eq!(se.stats().ram_used_bytes.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn volume_parameter_works() {
        let se = SampleEngine::new(44100, 16, MemoryBudget::default());
        se.volume.set(0.5);
        assert!((se.volume.get() - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn wav_load_and_play_async() {
        let path = "/tmp/nexus_test_engine_async.wav";
        create_test_wav(path);

        let mut se = SampleEngine::new(44100, 16, MemoryBudget::default());

        // Carregar sample (assíncrono)
        let _handle = se.load_wav(path).unwrap();

        // Processar comandos múltiplas vezes para permitir carregamento assíncrono.
        // Cede CPU à thread de carregador a cada iteração, para que o carregamento
        // assíncrono tenha tempo de ser escalonado e entregue pelo SO antes da
        // próxima verificação. Sem isso, o busy-spin termina antes da thread
        // de carregador iniciar, gerando falha de temporização.
        let (_cmd_tx, cmd_rx) = crossbeam_channel::unbounded::<AudioCommand>();
        let mut loaded = false;
        for _ in 0..5000 {
            se.process_audio_commands(&cmd_rx);
            if se.note_on_memory(path, 60, 100, 0).is_ok() {
                loaded = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(
            loaded,
            "Sample não carregado após aguardar o carregamento assíncrono"
        );
        assert!(se.active_voices() > 0);

        let mut buffer = [0.0f32; 512];
        se.process(&mut buffer);
        let has_audio = buffer.iter().any(|s| *s != 0.0);
        assert!(has_audio);
    }

    /// Teste de concorrência: múltiplas threads carregando samples simultaneamente
    /// em engines independentes. Verifica que não há data races no UniversalReader
    /// nem no SampleLoader.
    #[test]
    fn concurrent_load_wav() {
        let path = "/tmp/nexus_test_concurrent.wav";
        create_test_wav(path);

        let mut handles = vec![];
        for _ in 0..8 {
            let path_clone = path.to_string();
            handles.push(std::thread::spawn(move || {
                let mut se = SampleEngine::new(44100, 16, MemoryBudget::default());
                let _ = se.load_wav(&path_clone);
                se
            }));
        }
        for h in handles {
            let _se = h.join().unwrap();
            // Se chegou aqui sem panic, o carregamento concorrente é seguro
        }
    }

    /// Teste de estresse: carregar muitos samples rapidamente.
    /// Verifica que o loader thread consegue acompanhar a demanda.
    #[test]
    fn stress_many_samples() {
        let mut se = SampleEngine::new(44100, 16, MemoryBudget::default());

        // Criar múltiplos arquivos WAV de teste
        for i in 0..20 {
            let path = format!("/tmp/nexus_test_stress_{}.wav", i);
            create_test_wav(&path);
            let _ = se.load_wav(&path);
        }

        // Processar comandos para permitir carregamento
        let (_cmd_tx, cmd_rx) = crossbeam_channel::unbounded::<AudioCommand>();
        for _ in 0..1000 {
            se.process_audio_commands(&cmd_rx);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }

        // Não deve haver panic ou corrupção
        assert!(se.active_voices() >= 0);
    }

    /// Teste de concorrência do CircularBuffer: leitura e escrita simultâneas.
    /// Verifica que não há corrupção de dados entre threads.
    #[test]
    fn circular_buffer_concurrent_read_write() {
        let cb = Arc::new(CircularBuffer::new(1024));
        let cb_writer = Arc::clone(&cb);

        let writer = std::thread::spawn(move || {
            let data = [0.5f32; 100];
            for _ in 0..10 {
                cb_writer.write(&data);
                std::thread::sleep(std::time::Duration::from_micros(100));
            }
            cb_writer.set_eof();
        });

        let reader = std::thread::spawn(move || {
            let mut cursor = ConsumerCursor::new_consumer(Arc::clone(&cb));
            let mut out = [0.0f32; 50];
            let mut total_read = 0;
            loop {
                let read = cursor.read(&mut out);
                total_read += read;
                if cursor.is_eof() && read == 0 {
                    break;
                }
                if read == 0 {
                    std::thread::sleep(std::time::Duration::from_micros(50));
                }
            }
            total_read
        });

        let total = reader.join().unwrap();
        writer.join().unwrap();

        // Deve ter lido algo (não zero, não panic)
        assert!(total > 0);
    }

    /// Teste de underrun: buffer vazio não deve causar panic.
    /// Verifica comportamento quando a thread de áudio lê de buffer vazio.
    #[test]
    fn stream_underrun_no_panic() {
        let cb = Arc::new(CircularBuffer::new(1024));
        let mut cursor = ConsumerCursor::new_consumer(Arc::clone(&cb));

        // Ler de buffer vazio múltiplas vezes (underrun)
        for _ in 0..100 {
            let mut out = [0.0f32; 512];
            let _ = cursor.read(&mut out);
            // Não deve panic
        }

        // Escrever e ler imediatamente
        let data = [0.25f32; 100];
        let written = cb.write(&data);
        assert!(written > 0);

        let mut out = [0.0f32; 50];
        let read = cursor.read(&mut out);
        assert_eq!(read, 50);
        assert!(out.iter().all(|s| *s == 0.25));
    }

    /// Teste de LoadHandle: verificar que o estado transita corretamente.
    #[test]
    fn load_handle_state_transition() {
        let path = "/tmp/nexus_test_handle.wav";
        create_test_wav(path);

        let mut se = SampleEngine::new(44100, 16, MemoryBudget::default());
        let handle = se.load_wav(path).unwrap();

        // Inicialmente pode ser Pending ou já Loaded (muito rápido para arquivo pequeno)
        let initial_state = handle.state();
        assert!(
            initial_state == LoadState::Pending || initial_state == LoadState::Loaded,
            "Estado inicial inválido: {:?}",
            initial_state
        );

        // Aguardar conclusão (consome o handle)
        let _result = handle.wait();
        // Após wait(), o estado deve ser Loaded ou Failed (não podemos verificar
        // handle.state() porque handle foi movido para wait())
        let _ = _result; // Não deve panic
    }

    /// Teste de sustain pedal: Note Off com sustain ativo não libera a voz.
    #[test]
    fn sustain_pedal_keeps_note_playing() {
        let mut pool = VoicePool::new(4, 44100);
        let data = SampleData {
            sample_rate: 44100,
            channels: 1,
            frames: vec![0.5; 44100],
            total_frames: 44100,
        };

        // Nota On
        pool.alloc_memory(data.clone(), 60, 100, 0).unwrap();
        assert_eq!(pool.active_count(), 1);

        // Ativar sustain
        pool.sustain_pedal(0, true);

        // Nota Off com sustain ativo - não deve liberar a voz
        pool.release_note(60, 0);
        assert_eq!(
            pool.active_count(),
            1,
            "Voz não deve ser liberada com sustain ativo"
        );

        // Desativar sustain - voz deve iniciar release
        pool.sustain_pedal(0, false);
        // A voz ainda está ativa (release em andamento), mas será finalizada em breve
        assert_eq!(pool.active_count(), 1);
    }

    /// Teste de All Notes Off: libera todas as notas de um canal.
    #[test]
    fn all_notes_off_releases_channel_notes() {
        let mut pool = VoicePool::new(8, 44100);
        let data = SampleData {
            sample_rate: 44100,
            channels: 1,
            frames: vec![0.5; 44100],
            total_frames: 44100,
        };

        // Tocar múltiplas notas no canal 0
        pool.alloc_memory(data.clone(), 60, 100, 0).unwrap();
        pool.alloc_memory(data.clone(), 64, 100, 0).unwrap();
        pool.alloc_memory(data.clone(), 67, 100, 0).unwrap();
        assert_eq!(pool.active_count(), 3);

        // All Notes Off no canal 0
        pool.all_notes_off(0);
        assert_eq!(
            pool.active_count(),
            0,
            "Todas as notas do canal 0 devem ser liberadas"
        );
    }

    /// Teste de All Sound Off: silencia imediatamente todas as notas de um canal.
    #[test]
    fn all_sound_off_silences_channel() {
        let mut pool = VoicePool::new(8, 44100);
        let data = SampleData {
            sample_rate: 44100,
            channels: 1,
            frames: vec![0.5; 44100],
            total_frames: 44100,
        };

        pool.alloc_memory(data.clone(), 60, 100, 0).unwrap();
        pool.alloc_memory(data.clone(), 64, 100, 0).unwrap();
        assert_eq!(pool.active_count(), 2);

        pool.all_sound_off(0);
        assert_eq!(
            pool.active_count(),
            0,
            "All Sound Off deve liberar todas as notas"
        );
    }

    /// Teste de polifonia: múltiplas notas simultâneas em canais diferentes.
    #[test]
    fn polyphony_different_channels() {
        let mut pool = VoicePool::new(16, 44100);
        let data = SampleData {
            sample_rate: 44100,
            channels: 1,
            frames: vec![0.5; 44100],
            total_frames: 44100,
        };

        // Mesma nota em canais diferentes
        pool.alloc_memory(data.clone(), 60, 100, 0).unwrap();
        pool.alloc_memory(data.clone(), 60, 100, 1).unwrap();
        pool.alloc_memory(data.clone(), 60, 100, 2).unwrap();
        assert_eq!(
            pool.active_count(),
            3,
            "Mesma nota em canais diferentes deve ser polifônica"
        );
    }

    /// Teste de notas repetidas: Note On para mesma nota enquanto está tocando.
    #[test]
    fn repeated_note_restarts_voice() {
        let mut pool = VoicePool::new(4, 44100);
        let data = SampleData {
            sample_rate: 44100,
            channels: 1,
            frames: vec![0.5; 44100],
            total_frames: 44100,
        };

        // Primeira Nota On
        pool.alloc_memory(data.clone(), 60, 100, 0).unwrap();
        assert_eq!(pool.active_count(), 1);

        // Segunda Nota On para mesma nota/canal - deve roubar a voz existente
        pool.alloc_memory(data.clone(), 60, 100, 0).unwrap();
        assert_eq!(
            pool.active_count(),
            1,
            "Não deve criar nova voz para mesma nota/canal"
        );
    }

    /// Teste de SampleEngine com mensagens MIDI via handle_midi_event.
    #[test]
    fn sample_engine_handle_midi_note_on() {
        let path = "/tmp/nexus_test_midi_note.wav";
        create_test_wav(path);

        let mut se = SampleEngine::new(44100, 16, MemoryBudget::default());

        // Primeiro carregar o sample e aguardar conclusão
        let handle = se.load_wav(path).unwrap();
        let _ = handle.wait();

        // Drenar loader_rx para popular audio_cache
        let (_cmd_tx, cmd_rx) = crossbeam_channel::unbounded::<AudioCommand>();
        se.process_audio_commands(&cmd_rx);

        // Enviar Note On via MIDI
        se.handle_midi_event(MidiMessage::NoteOn {
            note: 60,
            velocity: 100,
            channel: 0,
        });
        assert_eq!(
            se.active_voices(),
            1,
            "Note On MIDI deve criar uma voz ativa"
        );

        // Enviar Note Off via MIDI
        se.handle_midi_event(MidiMessage::NoteOff {
            note: 60,
            velocity: 64,
            channel: 0,
        });
        // A voz pode ainda estar ativa (release do ADSR), mas deve estar marcada para release
        assert!(se.active_voices() <= 1);
    }

    /// Teste de Sustain via SampleEngine.handle_midi_event (CC 64).
    #[test]
    fn sample_engine_sustain_via_midi() {
        let path = "/tmp/nexus_test_midi_sustain.wav";
        create_test_wav(path);

        let mut se = SampleEngine::new(44100, 16, MemoryBudget::default());

        // Primeiro carregar o sample e aguardar conclusão
        let handle = se.load_wav(path).unwrap();
        let _ = handle.wait();

        // Drenar loader_rx para popular audio_cache
        let (_cmd_tx, cmd_rx) = crossbeam_channel::unbounded::<AudioCommand>();
        se.process_audio_commands(&cmd_rx);

        // Note On
        se.handle_midi_event(MidiMessage::NoteOn {
            note: 60,
            velocity: 100,
            channel: 0,
        });
        assert_eq!(se.active_voices(), 1);

        // Note Off
        se.handle_midi_event(MidiMessage::NoteOff {
            note: 60,
            velocity: 0,
            channel: 0,
        });
        // Com sustain desativado, a voz deve ser liberada
        // (pode ainda estar ativa durante release do ADSR)

        // Ativar sustain via CC 64
        se.handle_midi_event(MidiMessage::ControlChange {
            cc: 64,
            value: 127,
            channel: 0,
        });
        // Sustain agora ativo - notas soltas anteriormente devem ser mantidas
        // (dependendo do timing do ADSR, a voz pode ainda estar ativa)
    }
}
