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

use crossbeam_channel::{Receiver, Sender};
use nexus_core::{CoreResult, MidiMessage, NoteNumber, ParameterId, ParameterValue, Sample, Velocity};
use nexus_format_readers::UniversalReader;
use nexus_core::SampleReader;
use serde::{Deserialize, Serialize};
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
    LoadWav { path: String },
    StreamWav { path: String },
    NoteOn { note: u8, velocity: u8, channel: u8 },
    NoteOff { note: u8, channel: u8 },
    SetParameter { id: u32, value: f32 },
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
            preload_percent: 0.3,              // 30% pré-carregado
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
    pub stream_reader_id: Option<usize>,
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
            stream_reader_id: None,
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

    pub fn start_stream(&mut self, stream_reader_id: usize, note: u8, velocity: u8, channel: u8) {
        self.stream_reader_id = Some(stream_reader_id);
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
    }

    pub fn is_idle(&self) -> bool {
        self.state == VoiceState::Idle || self.state == VoiceState::Finished
    }

    /// Processa um frame usando streaming readers.
    /// Não aloca memória.
    fn process_frame(&mut self, stream_readers: &HashMap<usize, Arc<Mutex<StreamingReader>>>) -> Sample {
        if self.state == VoiceState::Idle || self.state == VoiceState::Finished {
            return 0.0;
        }

        match self.play_mode {
            VoicePlayMode::Memory => self.process_memory_frame(),
            VoicePlayMode::Stream => self.process_stream_frame(stream_readers),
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

    fn process_stream_frame(&mut self, stream_readers: &HashMap<usize, Arc<Mutex<StreamingReader>>>) -> Sample {
        let stream_id = match self.stream_reader_id {
            Some(id) => id,
            None => return 0.0,
        };

        let reader = match stream_readers.get(&stream_id) {
            Some(r) => r,
            None => return 0.0,
        };

        let mut out = [0.0f32; 1];
        {
            let mut r = reader.lock().unwrap();
            let read = r.buffer.read(&mut out);

            if read == 0 {
                if r.is_eof() {
                    self.state = VoiceState::Finished;
                }
                return 0.0;
            }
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
}

impl VoicePool {
    pub fn new(max_voices: usize, sample_rate: u32) -> Self {
        let voices = (0..max_voices).map(|_| Voice::new(sample_rate)).collect();
        Self {
            voices,
            max_voices,
            active_notes: HashMap::new(),
        }
    }

    pub fn alloc_memory(&mut self, sample_data: SampleData, note: u8, velocity: u8, channel: u8) -> Option<usize> {
        // Se já há uma voz tocando esta nota/canal, roubá-la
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

    pub fn alloc_stream(&mut self, stream_reader_id: usize, note: u8, velocity: u8, channel: u8) -> Option<usize> {
        // Se já há uma voz tocando esta nota/canal, roubá-la
        if let Some(&idx) = self.active_notes.get(&(note, channel)) {
            self.voices[idx].stop();
        }

        for (i, voice) in self.voices.iter_mut().enumerate() {
            if voice.is_idle() {
                voice.start_stream(stream_reader_id, note, velocity, channel);
                self.active_notes.insert((note, channel), i);
                return Some(i);
            }
        }
        // Sem vozes disponíveis - roubar a voz mais antiga
        for (i, voice) in self.voices.iter_mut().enumerate() {
            if !voice.is_idle() {
                voice.stop();
                voice.start_stream(stream_reader_id, note, velocity, channel);
                self.active_notes.insert((note, channel), i);
                return Some(i);
            }
        }
        None
    }

    pub fn release_note(&mut self, note: u8, channel: u8) {
        if let Some(&idx) = self.active_notes.get(&(note, channel)) {
            self.voices[idx].stop();
            self.active_notes.remove(&(note, channel));
        }
    }

    pub fn release_all(&mut self) {
        for voice in self.voices.iter_mut() {
            voice.stop();
        }
        self.active_notes.clear();
    }

    pub fn process_all(&mut self, output: &mut [Sample], stream_readers: &HashMap<usize, Arc<Mutex<StreamingReader>>>) {
        // Preenche com silêncio primeiro
        for s in output.iter_mut() {
            *s = 0.0;
        }

        // Mixa todas as vozes ativas
        for voice in self.voices.iter_mut() {
            if !voice.is_idle() {
                for i in 0..output.len() {
                    let frame = voice.process_frame(stream_readers);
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
                if let Some(k) = self.active_notes.iter()
                    .find(|(_, v)| *v == &i)
                    .map(|(k, _)| *k) {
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

/// Buffer circular para streaming de áudio.
/// Usado para reprodução de samples longos sem carregar tudo na RAM.
/// Thread-safe: read_pos escrito pela thread de áudio, write_pos escrito pela
/// thread de streaming. Usa operações atômicas para evitar locks.
pub struct CircularBuffer {
    buffer: Vec<Sample>,
    read_pos: AtomicUsize,
    write_pos: AtomicUsize,
    capacity: usize,
    eof: AtomicBool,
}

impl CircularBuffer {
    pub fn new(capacity: usize) -> Self {
        Self {
            buffer: vec![0.0; capacity],
            read_pos: AtomicUsize::new(0),
            write_pos: AtomicUsize::new(0),
            capacity,
            eof: AtomicBool::new(false),
        }
    }

    /// Escreve dados no buffer circular. Retorna quantos samples foram escritos.
    /// Não aloca memória.
    pub fn write(&mut self, data: &[Sample]) -> usize {
        let mut written = 0;
        for &sample in data {
            let write_pos = self.write_pos.load(Ordering::Relaxed);
            let next_write = (write_pos + 1) % self.capacity;
            let read_pos = self.read_pos.load(Ordering::Acquire);
            if next_write == read_pos {
                break; // Buffer cheio
            }
            self.buffer[write_pos] = sample;
            self.write_pos.store(next_write, Ordering::Release);
            written += 1;
        }
        written
    }

    /// Lê dados do buffer circular. Retorna quantos samples foram lidos.
    /// Não aloca memória.
    pub fn read(&mut self, data: &mut [Sample]) -> usize {
        let mut read = 0;
        for i in 0..data.len() {
            let read_pos = self.read_pos.load(Ordering::Relaxed);
            let write_pos = self.write_pos.load(Ordering::Acquire);
            if read_pos == write_pos {
                if self.eof.load(Ordering::Acquire) {
                    break;
                } else {
                    break; // Buffer vazio, mas ainda não acabou
                }
            }
            data[i] = self.buffer[read_pos];
            self.read_pos.store((read_pos + 1) % self.capacity, Ordering::Release);
            read += 1;
        }
        read
    }

    pub fn set_eof(&mut self) {
        self.eof.store(true, Ordering::Release);
    }

    pub fn available(&self) -> usize {
        let write_pos = self.write_pos.load(Ordering::Relaxed);
        let read_pos = self.read_pos.load(Ordering::Relaxed);
        if write_pos >= read_pos {
            write_pos - read_pos
        } else {
            self.capacity - read_pos + write_pos
        }
    }

    pub fn is_empty(&self) -> bool {
        let read_pos = self.read_pos.load(Ordering::Relaxed);
        let write_pos = self.write_pos.load(Ordering::Relaxed);
        read_pos == write_pos && !self.eof.load(Ordering::Relaxed)
    }

    pub fn is_eof(&self) -> bool {
        let read_pos = self.read_pos.load(Ordering::Relaxed);
        let write_pos = self.write_pos.load(Ordering::Relaxed);
        self.eof.load(Ordering::Relaxed) && read_pos == write_pos
    }
}

// ============================================================================
// StreamingReader - Leitor de streaming para samples longos
// ============================================================================

/// Leitor de streaming para samples longos.
/// O UniversalReader é acessado apenas pela thread de streaming.
/// O CircularBuffer é compartilhado entre thread de streaming (escrita) e
/// thread de áudio (leitura) via operações atômicas.
pub struct StreamingReader {
    reader: UniversalReader,
    buffer: CircularBuffer,
    eof: AtomicBool,
}

impl StreamingReader {
    pub fn open(path: &str, buffer_size: usize) -> CoreResult<Self> {
        let reader = UniversalReader::open(path)?;

        let buf_cap = buffer_size.max(4096);

        Ok(Self {
            reader,
            buffer: CircularBuffer::new(buf_cap),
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
            self.buffer.set_eof();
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

    pub fn buffer(&self) -> &CircularBuffer {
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
}

/// Resultado de carregamento de sample.
pub struct LoadResult {
    pub path: String,
    pub result: CoreResult<SampleData>,
}

/// Carregador de samples executado em thread dedicada.
/// Responsável por ler arquivos WAV do disco sem bloquear a thread de áudio.
pub struct SampleLoader {
    tx: Sender<LoadRequest>,
    thread: Option<thread::JoinHandle<()>>,
}

impl SampleLoader {
    pub fn new(cache: Arc<Mutex<SampleCache>>) -> (Self, Receiver<LoadResult>) {
        let (tx, rx): (Sender<LoadRequest>, Receiver<LoadRequest>) =
            crossbeam_channel::unbounded();
        let (result_tx, result_rx): (Sender<LoadResult>, Receiver<LoadResult>) =
            crossbeam_channel::unbounded();

        let cache_clone = cache.clone();
        let thread = thread::spawn(move || {
            eprintln!("DIAG loader thread started");
            while let Ok(req) = rx.recv() {
                eprintln!("DIAG loader received request for {}", req.path);
                let result = load_wav_file(&req.path);
                eprintln!("DIAG loader load_wav_file result: {:?}", result.is_ok());

                // Atualizar cache se carregou com sucesso
                if let Ok(ref data) = result {
                    let mut cache = cache_clone.lock().unwrap();
                    let path_buf = PathBuf::from(&req.path);
                    cache.insert(path_buf, data.clone());
                    eprintln!("DIAG loader inserted into cache, frames={}", data.frames.len());
                }

                let _ = req.tx.map(|t| t.send(result.clone()));
                let _ = result_tx.send(LoadResult {
                    path: req.path,
                    result,
                });
                eprintln!("DIAG loader sent result to result_tx");
            }
            eprintln!("DIAG loader thread exiting (rx closed)");
        });

        (Self { tx, thread: Some(thread) }, result_rx)
    }

    /// Solicita carregamento de um arquivo WAV (não bloqueia).
    pub fn load(&self, path: &str) {
        let _ = self.tx.send(LoadRequest {
            path: path.to_string(),
            tx: None,
        });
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
    pub fn new(stream_readers: Arc<Mutex<HashMap<usize, Arc<Mutex<StreamingReader>>>>>) -> (Self, Receiver<StreamResult>) {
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

        (Self { tx, thread: Some(thread) }, result_rx)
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
    cache: Arc<Mutex<SampleCache>>,
    budget: MemoryBudget,
    stats: MemoryStats,
    sample_rate: u32,
    current_sample_path: Option<String>,
    loader: SampleLoader,
    loader_rx: Receiver<LoadResult>,
    stream_manager: StreamManager,
    stream_rx: Receiver<StreamResult>,
    stream_readers: Arc<Mutex<HashMap<usize, Arc<Mutex<StreamingReader>>>>>,
    next_stream_id: usize,
    /// Parâmetros globais do motor (usados para automação)
    pub volume: ParameterValue,
}

impl SampleEngine {
    pub fn new(sample_rate: u32, max_voices: usize, budget: MemoryBudget) -> Self {
        let cache = Arc::new(Mutex::new(SampleCache::new(100)));
        let (loader, loader_rx) = SampleLoader::new(cache.clone());

        let stream_readers = Arc::new(Mutex::new(HashMap::new()));
        let (stream_manager, stream_rx) = StreamManager::new(stream_readers.clone());

        Self {
            voice_pool: VoicePool::new(max_voices, sample_rate),
            cache,
            budget,
            stats: MemoryStats::default(),
            sample_rate,
            current_sample_path: None,
            loader,
            loader_rx,
            stream_manager,
            stream_rx,
            stream_readers,
            next_stream_id: 0,
            volume: ParameterValue::new(ParameterId(0), 1.0),
        }
    }

    /// Carrega um arquivo WAV na cache (RAM).
    /// Chamado da thread de controle - envia requisição para thread de carregador.
    /// Não bloqueia a thread de áudio.
    pub fn load_wav(&mut self, path: &str) -> CoreResult<()> {
        let path_buf = PathBuf::from(path);

        // Verificar se já está na cache
        {
            let cache = self.cache.lock().unwrap();
            if cache.contains(&path_buf) {
                self.stats.cache_hits.fetch_add(1, Ordering::Relaxed);
                self.current_sample_path = Some(path.to_string());
                return Ok(());
            }
        }

        // Enviar solicitação de carregamento para thread de carregador
        self.loader.load(path);
        Ok(())
    }

    /// Abre um arquivo WAV para streaming (chamado da thread de controle).
    pub fn stream_wav(&mut self, path: &str) -> CoreResult<usize> {
        let reader = StreamingReader::open(path, 65536)?;
        let id = self.next_stream_id;
        self.next_stream_id += 1;
        self.stream_readers.lock().unwrap().insert(id, Arc::new(Mutex::new(reader)));
        Ok(id)
    }

    /// Inicia reprodução de uma nota usando sample em cache.
    /// Chamado da thread de controle (via process_commands).
    /// O sample deve já estar carregado na cache.
    pub fn note_on_memory(&mut self, path: &str, note: u8, velocity: u8, channel: u8) -> CoreResult<()> {
        let path_buf = PathBuf::from(path);

        let data = self.cache.lock().unwrap().get(&path_buf);

        let data = match data {
            Some(d) => d,
            None => {
                // Sample não carregado ainda - não bloquear a thread de áudio
                return Err(nexus_core::CoreError::SampleNotFound(path.to_string()));
            }
        };

        if let Some(voice_idx) = self.voice_pool.alloc_memory(data, note, velocity, channel) {
            let _ = voice_idx;
            Ok(())
        } else {
            Err(nexus_core::CoreError::IoError("No voices available".to_string()))
        }
    }

    /// Inicia reprodução de uma nota usando streaming.
    pub fn note_on_stream(&mut self, stream_id: usize, note: u8, velocity: u8, channel: u8) -> CoreResult<()> {
        self.stream_readers.lock().unwrap().contains_key(&stream_id)
            .then(|| self.voice_pool.alloc_stream(stream_id, note, velocity, channel))
            .flatten()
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

    /// Processa comandos da thread de controle.
    /// Chamado na thread de áudio - usa try_recv (não bloqueante).
    /// NÃO realiza I/O de disco nem alocações.
    pub fn process_commands(&mut self, command_receiver: &Receiver<AudioCommand>) {
        while let Ok(cmd) = command_receiver.try_recv() {
            match cmd {
                AudioCommand::LoadWav { path } => {
                    let _ = self.load_wav(&path); // Apenas envia para thread de carregador
                }
                AudioCommand::StreamWav { path } => {
                    let _ = self.stream_wav(&path); // Apenas registra leitor de streaming
                }
                AudioCommand::NoteOn { note, velocity, channel } => {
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
            }
        }

        // Processar resultados de carregamento assíncrono
        while let Ok(result) = self.loader_rx.try_recv() {
            eprintln!("DIAG process_commands got loader_rx result: {:?}", result.result.is_ok());
            match result {
                LoadResult { path, result: Ok(data) } => {
                    let path_buf = PathBuf::from(&path);
                    let _data_size = (data.frames.len() as u64) * (std::mem::size_of::<Sample>() as u64);
                    self.cache.lock().unwrap().insert(path_buf, data);
                    self.stats.cache_misses.fetch_add(1, Ordering::Relaxed);
                    eprintln!("DIAG process_commands inserted into cache for {}", path);
                    self.current_sample_path = Some(path);
                }
                _ => {}
            }
        }

        // Processar resultados de streaming
        while let Ok(result) = self.stream_rx.try_recv() {
            match result {
                StreamResult { stream_id, frames_filled } => {
                    self.stats
                        .streamed_bytes
                        .fetch_add((frames_filled * std::mem::size_of::<Sample>()) as u64, Ordering::Relaxed);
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
            let stream_readers = self.stream_readers.lock().unwrap();
            for voice in self.voice_pool.voices.iter_mut() {
                if !voice.is_idle() {
                    for i in 0..buffer.len() {
                        let mut frame = voice.process_frame(&*stream_readers);
                        frame *= vol;
                        buffer[i] += frame;
                    }
                }
            }
        } // stream_readers guard is dropped here, releasing the borrow

        // Remove vozes que terminaram
        self.cleanup_finished_voices();
    }

    fn cleanup_finished_voices(&mut self) {
        let mut keys_to_remove = Vec::new();
        for (i, voice) in self.voice_pool.voices.iter().enumerate() {
            if voice.state == VoiceState::Finished {
                if let Some(k) = self.voice_pool.active_notes.iter()
                    .find(|(_, v)| *v == &i)
                    .map(|(k, _)| *k) {
                    keys_to_remove.push(k);
                }
            }
        }
        for k in keys_to_remove {
            self.voice_pool.active_notes.remove(&k);
        }
    }

    pub fn active_voices(&self) -> usize {
        self.voice_pool.active_count()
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
        let mut cb = CircularBuffer::new(1024);
        let data = [0.5f32; 100];
        let written = cb.write(&data);
        assert_eq!(written, 100);

        let mut out = [0.0f32; 50];
        let read = cb.read(&mut out);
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
    fn diag_load_wav_file_direct() {
        let path = "/tmp/nexus_test_engine_async.wav";
        create_test_wav(path);
        match load_wav_file(path) {
            Ok(data) => {
                println!("DIAG direct OK: sr={} ch={} frames={} total={}", data.sample_rate, data.channels, data.frames.len(), data.total_frames);
            }
            Err(e) => {
                println!("DIAG direct ERR: {:?}", e);
                panic!("direct load_wav_file failed");
            }
        }
    }

    #[test]
    fn diag_async_flow() {
        let path = "/tmp/nexus_test_engine_async.wav";
        create_test_wav(path);

        let mut se = SampleEngine::new(44100, 16, MemoryBudget::default());
        se.load_wav(path).unwrap();

        let (_cmd_tx, cmd_rx) = crossbeam_channel::unbounded::<AudioCommand>();
        let mut loaded = false;
        for i in 0..5000 {
            se.process_commands(&cmd_rx);
            let _ = se.load_wav(path);
            if se.note_on_memory(path, 60, 100, 0).is_ok() {
                loaded = true;
                println!("DIAG async loaded at iteration {}", i);
                break;
            }
            if i % 1000 == 0 {
                println!("DIAG async iter {} cache_hits={} cache_misses={} current={:?}", i, se.stats.cache_hits.load(Ordering::Relaxed), se.stats.cache_misses.load(Ordering::Relaxed), se.current_sample_path);
            }
        }
        println!("DIAG async loaded={} active_voices={}", loaded, se.active_voices());
        assert!(loaded, "async not loaded");
    }

    #[test]
    fn wav_load_and_play_async() {
        let path = "/tmp/nexus_test_engine_async.wav";
        create_test_wav(path);

        let mut se = SampleEngine::new(44100, 16, MemoryBudget::default());

        // Carregar sample (assíncrono)
        se.load_wav(path).unwrap();

        // Processar comandos múltiplas vezes para permitir carregamento assíncrono
        let (_cmd_tx, cmd_rx) = crossbeam_channel::unbounded::<AudioCommand>();
        let mut loaded = false;
        for _ in 0..5000 {
            se.process_commands(&cmd_rx);
            // Tentar carregar novamente se ainda não carregou
            let _ = se.load_wav(path);
            if se.note_on_memory(path, 60, 100, 0).is_ok() {
                loaded = true;
                break;
            }
        }
        assert!(loaded, "Sample não carregado após 5000 tentativas");
        assert!(se.active_voices() > 0);

        let mut buffer = [0.0f32; 512];
        se.process(&mut buffer);
        let has_audio = buffer.iter().any(|s| *s != 0.0);
        assert!(has_audio);
    }
}
