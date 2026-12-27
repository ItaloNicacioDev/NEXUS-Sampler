//! Sample voices, streaming, cache and memory management for NEXUS Sampler.
//!
//! This crate handles voice allocation, sample streaming from disk, LRU cache,
//! and per-instrument memory budgeting. All designed to avoid blocking the
//! audio thread.

#![warn(missing_docs)]

use crossbeam_channel::{Receiver, Sender};
use nexus_core::{CoreResult, MidiMessage, Sample};
use nexus_format_readers::UniversalReader;
use nexus_core::SampleReader;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

/// Comando enviado da thread de controle (UI/MIDI) para a thread de áudio.
/// Usa canal lock-free para evitar bloqueios na thread de processamento.
#[derive(Debug, Clone)]
pub enum AudioCommand {
    LoadWav { path: String },
    StreamWav { path: String },
    NoteOn { note: u8, velocity: u8 },
    NoteOff { note: u8 },
}

/// Buffer circular para streaming de áudio.
/// Usado para reprodução de samples longos sem carregar tudo na RAM.
pub struct CircularBuffer {
    buffer: Vec<Sample>,
    read_pos: usize,
    write_pos: usize,
    capacity: usize,
    eof: bool,
}

impl CircularBuffer {
    pub fn new(capacity: usize) -> Self {
        Self {
            buffer: vec![0.0; capacity],
            read_pos: 0,
            write_pos: 0,
            capacity,
            eof: false,
        }
    }

    pub fn write(&mut self, data: &[Sample]) -> usize {
        let mut written = 0;
        for &sample in data {
            let next_write = (self.write_pos + 1) % self.capacity;
            if next_write == self.read_pos {
                break;
            }
            self.buffer[self.write_pos] = sample;
            self.write_pos = next_write;
            written += 1;
        }
        written
    }

    pub fn read(&mut self, data: &mut [Sample]) -> usize {
        let mut read = 0;
        for i in 0..data.len() {
            if self.read_pos == self.write_pos {
                if self.eof {
                    break;
                } else {
                    break;
                }
            }
            data[i] = self.buffer[self.read_pos];
            self.read_pos = (self.read_pos + 1) % self.capacity;
            read += 1;
        }
        read
    }

    pub fn set_eof(&mut self) {
        self.eof = true;
    }

    pub fn available(&self) -> usize {
        if self.write_pos >= self.read_pos {
            self.write_pos - self.read_pos
        } else {
            self.capacity - self.read_pos + self.write_pos
        }
    }

    pub fn is_empty(&self) -> bool {
        self.read_pos == self.write_pos && !self.eof
    }

    pub fn is_eof(&self) -> bool {
        self.eof && self.read_pos == self.write_pos
    }
}

/// Leitor de streaming para samples longos.
pub struct StreamingReader {
    reader: UniversalReader,
    buffer: CircularBuffer,
    eof: bool,
}

impl StreamingReader {
    pub fn open(path: &str, buffer_size: usize) -> CoreResult<Self> {
        let reader = UniversalReader::open(path)?;

        let buf_cap = buffer_size.max(4096);

        Ok(Self {
            reader,
            buffer: CircularBuffer::new(buf_cap),
            eof: false,
        })
    }

    pub fn fill_buffer(&mut self) -> CoreResult<usize> {
        if self.eof {
            return Ok(0);
        }

        let mut chunk = vec![0.0f32; 4096];
        let read = self.reader.read_pcm_frames(&mut chunk)?;

        if read == 0 {
            self.buffer.set_eof();
            self.eof = true;
            return Ok(0);
        }

        let channels = self.reader.channels() as usize;
        let written = self.buffer.write(&chunk[..read * channels]);
        Ok(written)
    }

    pub fn is_eof(&self) -> bool {
        self.eof && self.buffer.is_eof()
    }

    pub fn buffer_available(&self) -> usize {
        self.buffer.available()
    }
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
        }
    }

    pub fn start_memory(&mut self, sample_data: SampleData, note: u8, velocity: u8) {
        self.sample_data = Some(sample_data);
        self.position = 0.0;
        self.state = VoiceState::Attack;
        self.gain = velocity as Sample / 127.0;
        self.adsr.note_on();
        self.play_mode = VoicePlayMode::Memory;
    }

    pub fn start_stream(&mut self, stream_reader_id: usize, note: u8, velocity: u8) {
        self.stream_reader_id = Some(stream_reader_id);
        self.stream_position = 0;
        self.state = VoiceState::Attack;
        self.gain = velocity as Sample / 127.0;
        self.adsr.note_on();
        self.play_mode = VoicePlayMode::Stream;
    }

    pub fn stop(&mut self) {
        self.adsr.note_off();
    }

    pub fn is_idle(&self) -> bool {
        self.state == VoiceState::Idle || self.state == VoiceState::Finished
    }

    /// Process one frame using streaming readers.
    fn process_frame(&mut self, stream_readers: &mut HashMap<usize, StreamingReader>) -> Sample {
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

    fn process_stream_frame(&mut self, stream_readers: &mut HashMap<usize, StreamingReader>) -> Sample {
        let stream_id = match self.stream_reader_id {
            Some(id) => id,
            None => return 0.0,
        };

        let reader = match stream_readers.get_mut(&stream_id) {
            Some(r) => r,
            None => return 0.0,
        };

        let mut out = [0.0f32; 1];
        let read = reader.buffer.read(&mut out);

        if read == 0 {
            if reader.is_eof() {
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

/// Pool de vozes pré-alocado.
pub struct VoicePool {
    voices: Vec<Voice>,
    max_voices: usize,
}

impl VoicePool {
    pub fn new(max_voices: usize, sample_rate: u32) -> Self {
        let voices = (0..max_voices).map(|_| Voice::new(sample_rate)).collect();
        Self {
            voices,
            max_voices,
        }
    }

    pub fn alloc_memory(&mut self, sample_data: SampleData, note: u8, velocity: u8) -> Option<usize> {
        for (i, voice) in self.voices.iter_mut().enumerate() {
            if voice.is_idle() {
                voice.start_memory(sample_data, note, velocity);
                return Some(i);
            }
        }
        None
    }

    pub fn alloc_stream(&mut self, stream_reader_id: usize, note: u8, velocity: u8) -> Option<usize> {
        for (i, voice) in self.voices.iter_mut().enumerate() {
            if voice.is_idle() {
                voice.start_stream(stream_reader_id, note, velocity);
                return Some(i);
            }
        }
        None
    }

    pub fn release(&mut self, index: usize) {
        if index < self.voices.len() {
            self.voices[index].stop();
        }
    }

    pub fn process_all(&mut self, output: &mut [Sample], stream_readers: &mut HashMap<usize, StreamingReader>) {
        // Fill with silence first
        for s in output.iter_mut() {
            *s = 0.0;
        }

        // Mix all active voices
        for voice in self.voices.iter_mut() {
            if !voice.is_idle() {
                for i in 0..output.len() {
                    let frame = voice.process_frame(stream_readers);
                    output[i] += frame;
                }
            }
        }
    }

    pub fn active_count(&self) -> usize {
        self.voices.iter().filter(|v| !v.is_idle()).count()
    }

    pub fn max_voices(&self) -> usize {
        self.max_voices
    }
}

/// Entrada do cache LRU.
struct CacheEntry {
    data: SampleData,
    last_access: Instant,
}

/// Cache LRU simples para samples em RAM.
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

/// Gerenciador de samples (streaming, cache, memória).
pub struct SampleEngine {
    voice_pool: VoicePool,
    cache: SampleCache,
    budget: MemoryBudget,
    stats: MemoryStats,
    sample_rate: u32,
    current_sample_path: Option<String>,
    stream_readers: HashMap<usize, StreamingReader>,
    next_stream_id: usize,
}

impl SampleEngine {
    pub fn new(sample_rate: u32, max_voices: usize, budget: MemoryBudget) -> Self {
        Self {
            voice_pool: VoicePool::new(max_voices, sample_rate),
            cache: SampleCache::new(100),
            budget,
            stats: MemoryStats::default(),
            sample_rate,
            current_sample_path: None,
            stream_readers: HashMap::new(),
            next_stream_id: 0,
        }
    }

    /// Load a WAV file into the cache (full load into RAM).
    pub fn load_wav(&mut self, path: &str) -> CoreResult<()> {
        let path_buf = PathBuf::from(path);

        if self.cache.contains(&path_buf) {
            self.stats.cache_hits.fetch_add(1, Ordering::Relaxed);
            self.current_sample_path = Some(path.to_string());
            return Ok(());
        }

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

        let data = SampleData {
            sample_rate,
            channels: channels as u16,
            frames,
            total_frames: metadata.total_frames,
        };

        let data_size = (data.frames.len() * 4) as u64;

        let current_ram = self.stats.ram_used_bytes.load(Ordering::Relaxed);
        if current_ram + data_size > self.budget.max_ram_bytes {
            return Err(nexus_core::CoreError::IoError(
                "Memory budget exceeded".to_string(),
            ));
        }

        self.cache.insert(path_buf, data.clone());
        self.stats
            .ram_used_bytes
            .fetch_add(data_size, Ordering::Relaxed);
        self.stats.cache_misses.fetch_add(1, Ordering::Relaxed);

        self.current_sample_path = Some(path.to_string());

        Ok(())
    }

    /// Open a WAV file for streaming (does not load into RAM).
    pub fn stream_wav(&mut self, path: &str) -> CoreResult<usize> {
        let reader = StreamingReader::open(path, 65536)?;
        let id = self.next_stream_id;
        self.next_stream_id += 1;
        self.stream_readers.insert(id, reader);
        Ok(id)
    }

    /// Start playing a note on a voice using a cached sample.
    pub fn note_on_memory(&mut self, path: &str, note: u8, velocity: u8) -> CoreResult<()> {
        let path_buf = PathBuf::from(path);

        let data = self.cache.get(&path_buf);

        let data = match data {
            Some(d) => d,
            None => {
                let path_clone = path.to_string();
                self.load_wav(&path_clone)?;
                self.cache.get(&path_buf).ok_or_else(|| {
                    nexus_core::CoreError::SampleNotFound(path.to_string())
                })?
            }
        };

        if let Some(voice_idx) = self.voice_pool.alloc_memory(data, note, velocity) {
            let _ = voice_idx;
            Ok(())
        } else {
            Err(nexus_core::CoreError::IoError("No voices available".to_string()))
        }
    }

    /// Start playing a note on a voice using streaming.
    pub fn note_on_stream(&mut self, stream_id: usize, note: u8, velocity: u8) -> CoreResult<()> {
        if self.stream_readers.contains_key(&stream_id) {
            if let Some(voice_idx) = self.voice_pool.alloc_stream(stream_id, note, velocity) {
                let _ = voice_idx;
                Ok(())
            } else {
                Err(nexus_core::CoreError::IoError("No voices available".to_string()))
            }
        } else {
            Err(nexus_core::CoreError::SampleNotFound(format!("Stream {}", stream_id)))
        }
    }

    /// Stop a note (trigger release).
    pub fn note_off(&mut self, _note: u8) {
        for i in 0..self.voice_pool.max_voices() {
            self.voice_pool.release(i);
        }
    }

    /// Process commands from the control thread.
    pub fn process_commands(&mut self, command_receiver: &crossbeam_channel::Receiver<AudioCommand>) {
        while let Ok(cmd) = command_receiver.try_recv() {
            match cmd {
                AudioCommand::LoadWav { path } => {
                    let _ = self.load_wav(&path);
                }
                AudioCommand::StreamWav { path } => {
                    let _ = self.stream_wav(&path);
                }
                AudioCommand::NoteOn { note, velocity } => {
                    if let Some(path) = self.current_sample_path.clone() {
                        let _ = self.note_on_memory(&path, note, velocity);
                    }
                }
                AudioCommand::NoteOff { note } => {
                    self.note_off(note);
                }
            }
        }
    }

    /// Process one buffer of audio (mono).
    pub fn process(&mut self, buffer: &mut [Sample]) {
        // Fill streaming buffers before processing
        for reader in self.stream_readers.values_mut() {
            let _ = reader.fill_buffer();
        }

        self.voice_pool.process_all(buffer, &mut self.stream_readers);
    }

    pub fn active_voices(&self) -> usize {
        self.voice_pool.active_count()
    }

    pub fn stats(&self) -> &MemoryStats {
        &self.stats
    }
}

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
        let idx = pool.alloc_memory(data, 60, 100).unwrap();
        assert_eq!(pool.active_count(), 1);
        pool.release(idx);
    }

    #[test]
    fn wav_load_and_play() {
        let path = "/tmp/nexus_test_engine.wav";
        create_test_wav(path);

        let mut se = SampleEngine::new(44100, 16, MemoryBudget::default());
        se.load_wav(path).unwrap();
        se.note_on_memory(path, 60, 100).unwrap();
        assert!(se.active_voices() > 0);

        let mut buffer = [0.0f32; 512];
        se.process(&mut buffer);
        let has_audio = buffer.iter().any(|s| *s != 0.0);
        assert!(has_audio);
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
}
