//! Universal Instrument Engine for NEXUS Sampler.
//!
//! This crate provides a unified instrument loading and management system that
//! integrates all supported format readers (WAV, AIFF, FLAC, SFZ, DS Preset,
//! Kontakt, EastWest OPUS) into a single architecture.
//!
//! Architecture:
//! - Instrument Loader: Detects format, loads instruments asynchronously.
//! - Instrument Registry: Central registry of loaded instruments.
//! - Sample Resolver: Resolves sample paths (relative/absolute).
//! - Format Detection: Auto-detects format from extension and magic bytes.
//! - Sample Mapping Engine: Maps notes/velocities to samples.
//! - Articulation Engine: Manages articulations and keyswitches.
//! - MIDI Mapping Engine: Maps MIDI events to instrument parameters.
//!
//! Threading model:
//! - Audio thread: Only reads from pre-loaded cache and pre-filled buffers.
//!   No disk I/O, no allocations, no blocking.
//! - Control thread: Loads instruments, resolves paths, manages registry.
//! - Loader thread: Loads WAV files from disk into cache asynchronously.

#![warn(missing_docs)]

use arc_swap::ArcSwap;
use crossbeam_channel::{Receiver, Sender};
use nexus_core::{
    cc, ArticulationDefinition, ArticulationType, CcMapping, CoreError, CoreResult,
    EnvelopeDefinition, FilterDefinition, InstrumentDefinition, KeyswitchDefinition, MidiMessage,
    PlaybackParameters, RoundRobinGroup, Sample, SampleMetadata, VelocityLayer, ZoneDefinition,
};
use nexus_eastwest_compat::EastWestCompat;
use nexus_format_readers::{DecentSamplerReader, SfzReader, UniversalReader};
use nexus_kontakt_compat::KontaktCompat;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread;

// ============================================================================
// Instrument Load State
// ============================================================================

/// State of instrument loading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstrumentLoadState {
    /// Loading is in progress.
    Pending,
    /// Instrument loaded successfully.
    Loaded,
    /// Instrument loading failed.
    Failed,
}

/// Handle for tracking asynchronous instrument loading completion.
pub struct InstrumentLoadHandle {
    state: Arc<Mutex<InstrumentLoadState>>,
    result_rx: crossbeam_channel::Receiver<CoreResult<InstrumentHandle>>,
}

impl InstrumentLoadHandle {
    /// Get current load state without blocking.
    pub fn state(&self) -> InstrumentLoadState {
        *self.state.lock().unwrap()
    }

    /// Block until loading completes (control thread only, never audio thread).
    pub fn wait(self) -> CoreResult<InstrumentHandle> {
        match self.result_rx.recv() {
            Ok(result) => result,
            Err(_) => Err(CoreError::IoError("Loader thread terminated".to_string())),
        }
    }

    /// Try to receive result without blocking.
    pub fn try_result(&self) -> Option<CoreResult<InstrumentHandle>> {
        match self.result_rx.try_recv() {
            Ok(result) => Some(result),
            Err(crossbeam_channel::TryRecvError::Empty) => None,
            Err(_) => Some(Err(CoreError::IoError(
                "Loader thread terminated".to_string(),
            ))),
        }
    }
}

// ============================================================================
// Instrument Handle
// ============================================================================

/// Handle to a loaded instrument in the registry.
#[derive(Debug, Clone)]
pub struct InstrumentHandle {
    pub id: InstrumentId,
    pub definition: Arc<InstrumentDefinition>,
    pub state: InstrumentLoadState,
}

/// Unique identifier for an instrument in the registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct InstrumentId(pub u64);

impl InstrumentId {
    pub fn new() -> Self {
        use std::sync::atomic::Ordering;
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        Self(NEXT_ID.fetch_add(1, Ordering::Relaxed))
    }
}

// ============================================================================
// Instrument Registry
// ============================================================================

/// Central registry of loaded instruments.
/// Thread-safe: control thread can register/unregister, audio thread can read.
pub struct InstrumentRegistry {
    instruments: Arc<RwLock<HashMap<InstrumentId, InstrumentHandle>>>,
    next_id: AtomicU64,
}

impl Default for InstrumentRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl InstrumentRegistry {
    pub fn new() -> Self {
        Self {
            instruments: Arc::new(RwLock::new(HashMap::new())),
            next_id: AtomicU64::new(1),
        }
    }

    /// Register an instrument in the registry.
    pub fn register(&mut self, definition: InstrumentDefinition) -> InstrumentId {
        let id = InstrumentId(self.next_id.fetch_add(1, Ordering::Relaxed));
        let handle = InstrumentHandle {
            id,
            definition: Arc::new(definition),
            state: InstrumentLoadState::Loaded,
        };
        self.instruments.write().unwrap().insert(id, handle.clone());
        id
    }

    /// Get instrument by ID.
    pub fn get(&self, id: InstrumentId) -> Option<Arc<InstrumentDefinition>> {
        self.instruments
            .read()
            .unwrap()
            .get(&id)
            .map(|h| h.definition.clone())
    }

    /// Remove instrument from registry.
    pub fn unregister(&mut self, id: InstrumentId) -> bool {
        self.instruments.write().unwrap().remove(&id).is_some()
    }

    /// List all registered instrument IDs.
    pub fn list_instruments(&self) -> Vec<InstrumentId> {
        self.instruments.read().unwrap().keys().cloned().collect()
    }

    /// Get count of registered instruments.
    pub fn count(&self) -> usize {
        self.instruments.read().unwrap().len()
    }
}

// ============================================================================
// Sample Resolver
// ============================================================================

/// Resolves sample file paths (relative/absolute) against library directories.
pub struct SampleResolver {
    library_dirs: Vec<PathBuf>,
    cache: Arc<RwLock<HashMap<String, PathBuf>>>,
}

impl SampleResolver {
    pub fn new() -> Self {
        Self {
            library_dirs: Vec::new(),
            cache: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Add a library search directory.
    pub fn add_library_dir(&mut self, dir: PathBuf) {
        self.library_dirs.push(dir);
    }

    /// Resolve a sample path (relative or absolute) to an absolute path.
    pub fn resolve(&self, path: &str) -> Option<PathBuf> {
        // Check cache first
        {
            let cache = self.cache.read().unwrap();
            if let Some(cached) = cache.get(path) {
                return Some(cached.clone());
            }
        }

        // Try as absolute path
        let abs_path = Path::new(path);
        if abs_path.is_absolute() && abs_path.exists() {
            let resolved = abs_path.to_path_buf();
            self.cache
                .write()
                .unwrap()
                .insert(path.to_string(), resolved.clone());
            return Some(resolved);
        }

        // Try relative to each library directory
        for lib_dir in &self.library_dirs {
            let candidate = lib_dir.join(path);
            if candidate.exists() {
                self.cache
                    .write()
                    .unwrap()
                    .insert(path.to_string(), candidate.clone());
                return Some(candidate);
            }
        }

        None
    }

    /// Resolve multiple sample paths.
    pub fn resolve_many(&self, paths: &[String]) -> Vec<(String, Option<PathBuf>)> {
        paths.iter().map(|p| (p.clone(), self.resolve(p))).collect()
    }
}

// ============================================================================
// Format Detection
// ============================================================================

/// Auto-detects audio format from file extension and magic bytes.
pub struct FormatDetector;

impl FormatDetector {
    /// Detect format from file extension.
    pub fn detect_from_extension(&self, path: &str) -> Option<FormatType> {
        let ext = Path::new(path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();

        match ext.as_str() {
            "wav" => Some(FormatType::Wav),
            "aiff" | "aif" => Some(FormatType::Aiff),
            "flac" => Some(FormatType::Flac),
            "sfz" => Some(FormatType::Sfz),
            "dspreset" => Some(FormatType::DecentSampler),
            "nki" | "nkm" | "nkx" | "nkc" | "ncw" | "nicnt" => Some(FormatType::Kontakt),
            "ewi" | "opus" => Some(FormatType::EastWest),
            _ => None,
        }
    }

    /// Detect format from file magic bytes (first bytes).
    pub fn detect_from_magic(path: &str) -> Option<FormatType> {
        let file = std::fs::File::open(path).ok()?;
        let mut reader = std::io::BufReader::new(file);
        let mut header = [0u8; 4];
        reader.read_exact(&mut header).ok()?;

        if &header == b"RIFF" {
            return Some(FormatType::Wav);
        }
        if &header == b"FORM" {
            return Some(FormatType::Aiff);
        }
        if &header == b"fLaC" {
            return Some(FormatType::Flac);
        }
        None
    }
}

/// Detected audio format type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatType {
    Wav,
    Aiff,
    Flac,
    Sfz,
    DecentSampler,
    Kontakt,
    EastWest,
    Unknown,
}

// ============================================================================
// Sample Mapping Engine
// ============================================================================

/// Maps MIDI notes/velocities to samples based on instrument zones.
pub struct SampleMappingEngine {
    zones: Vec<MappedZone>,
    velocity_layers: Vec<MappedVelocityLayer>,
    round_robin_groups: Vec<MappedRoundRobinGroup>,
    keyswitches: Vec<MappedKeyswitch>,
}

/// A mapped zone ready for sample playback.
#[derive(Debug, Clone)]
pub struct MappedZone {
    pub lokey: u8,
    pub hikey: u8,
    pub lovel: u8,
    pub hivel: u8,
    pub pitch_keycenter: u8,
    pub sample_path: PathBuf,
    pub sample_offset_frames: u64,
    pub sample_length_frames: Option<u64>,
    pub loop_start: Option<u64>,
    pub loop_end: Option<u64>,
    pub articulation: Option<String>,
    pub round_robin_group: Option<String>,
    pub keyswitch_note: Option<u8>,
}

/// A mapped velocity layer.
#[derive(Debug, Clone)]
pub struct MappedVelocityLayer {
    pub low_velocity: u8,
    pub high_velocity: u8,
    pub crossfade: bool,
    pub crossfade_range: Option<u8>,
    pub sample_path: PathBuf,
}

/// A mapped Round Robin group.
#[derive(Debug, Clone)]
pub struct MappedRoundRobinGroup {
    pub name: String,
    pub samples: Vec<PathBuf>,
    pub current_index: usize,
    pub reset_on_note_off: bool,
}

/// A mapped keyswitch.
#[derive(Debug, Clone)]
pub struct MappedKeyswitch {
    pub note: u8,
    pub articulation: String,
    pub channel: Option<u8>,
}

impl SampleMappingEngine {
    pub fn new() -> Self {
        Self {
            zones: Vec::new(),
            velocity_layers: Vec::new(),
            round_robin_groups: Vec::new(),
            keyswitches: Vec::new(),
        }
    }

    /// Map zones from instrument definition.
    pub fn map_zones(&mut self, definition: &InstrumentDefinition, resolver: &SampleResolver) {
        self.zones.clear();
        for zone in &definition.zones {
            if let Some(resolved_path) = resolver.resolve(&zone.sample_path) {
                self.zones.push(MappedZone {
                    lokey: zone.lokey,
                    hikey: zone.hikey,
                    lovel: zone.lovel,
                    hivel: zone.hivel,
                    pitch_keycenter: zone.pitch_keycenter,
                    sample_path: resolved_path,
                    sample_offset_frames: zone.sample_offset_frames,
                    sample_length_frames: zone.sample_length_frames,
                    loop_start: zone.loop_start,
                    loop_end: zone.loop_end,
                    articulation: zone.articulation.clone(),
                    round_robin_group: zone.round_robin_group.clone(),
                    keyswitch_note: zone.keyswitch_note,
                });
            }
        }
    }

    /// Map velocity layers from instrument definition.
    pub fn map_velocity_layers(
        &mut self,
        definition: &InstrumentDefinition,
        resolver: &SampleResolver,
    ) {
        self.velocity_layers.clear();
        for layer in &definition.velocity_layers {
            if let Some(resolved_path) = resolver.resolve(&layer.sample_path) {
                self.velocity_layers.push(MappedVelocityLayer {
                    low_velocity: layer.low_velocity,
                    high_velocity: layer.high_velocity,
                    crossfade: layer.crossfade,
                    crossfade_range: layer.crossfade_range,
                    sample_path: resolved_path,
                });
            }
        }
    }

    /// Map round robin groups from instrument definition.
    pub fn map_round_robin_groups(
        &mut self,
        definition: &InstrumentDefinition,
        resolver: &SampleResolver,
    ) {
        self.round_robin_groups.clear();
        for group in &definition.round_robin_groups {
            let samples: Vec<PathBuf> = group
                .samples
                .iter()
                .filter_map(|s| resolver.resolve(s))
                .collect();
            self.round_robin_groups.push(MappedRoundRobinGroup {
                name: group.name.clone(),
                samples,
                current_index: 0,
                reset_on_note_off: group.reset_on_note_off,
            });
        }
    }

    /// Map keyswitches from instrument definition.
    pub fn map_keyswitches(&mut self, definition: &InstrumentDefinition) {
        self.keyswitches.clear();
        for ks in &definition.keyswitches {
            self.keyswitches.push(MappedKeyswitch {
                note: ks.note,
                articulation: ks.articulation.clone(),
                channel: ks.channel,
            });
        }
    }

    /// Find zone for a given note and velocity.
    pub fn find_zone(&self, note: u8, velocity: u8) -> Option<&MappedZone> {
        self.zones.iter().find(|z| {
            note >= z.lokey && note <= z.hikey && velocity >= z.lovel && velocity <= z.hivel
        })
    }

    /// Find velocity layer for a given velocity.
    pub fn find_velocity_layer(&self, velocity: u8) -> Option<&MappedVelocityLayer> {
        self.velocity_layers
            .iter()
            .find(|l| velocity >= l.low_velocity && velocity <= l.high_velocity)
    }

    /// Find keyswitch for a given note.
    pub fn find_keyswitch(&self, note: u8) -> Option<&MappedKeyswitch> {
        self.keyswitches.iter().find(|k| k.note == note)
    }

    /// Get next sample from a Round Robin group.
    pub fn next_round_robin_sample(&mut self, group_name: &str) -> Option<&PathBuf> {
        let group = self
            .round_robin_groups
            .iter_mut()
            .find(|g| g.name == group_name)?;
        if group.samples.is_empty() {
            return None;
        }
        let sample = &group.samples[group.current_index];
        group.current_index = (group.current_index + 1) % group.samples.len();
        Some(sample)
    }

    /// Reset a Round Robin group's index.
    pub fn reset_round_robin_group(&mut self, group_name: &str) {
        if let Some(group) = self
            .round_robin_groups
            .iter_mut()
            .find(|g| g.name == group_name)
        {
            group.current_index = 0;
        }
    }
}

// ============================================================================
// Articulation Engine
// ============================================================================

/// Manages articulations and keyswitches.
pub struct ArticulationEngine {
    articulations: Vec<ArticulationMapping>,
    current_articulation: Option<String>,
    keyswitch_map: HashMap<u8, String>,
}

/// Mapping between keyswitch notes and articulations.
#[derive(Debug, Clone)]
pub struct ArticulationMapping {
    pub articulation: String,
    pub keyswitch_note: u8,
    pub channel: Option<u8>,
}

impl ArticulationEngine {
    pub fn new() -> Self {
        Self {
            articulations: Vec::new(),
            current_articulation: None,
            keyswitch_map: HashMap::new(),
        }
    }

    /// Register articulations from instrument definition.
    pub fn map_articulations(&mut self, definition: &InstrumentDefinition) {
        self.articulations.clear();
        self.keyswitch_map.clear();

        for articulation in &definition.articulations {
            self.articulations.push(ArticulationMapping {
                articulation: articulation.name.clone(),
                keyswitch_note: articulation.keyswitch_note.unwrap_or(0),
                channel: articulation.cc_number.map(|c| c as u8),
            });
        }

        for ks in &definition.keyswitches {
            self.keyswitch_map.insert(ks.note, ks.articulation.clone());
        }
    }

    /// Switch articulation by keyswitch note.
    pub fn switch_articulation_by_keyswitch(&mut self, note: u8) -> Option<&str> {
        if let Some(articulation) = self.keyswitch_map.get(&note) {
            self.current_articulation = Some(articulation.clone());
            Some(articulation)
        } else {
            None
        }
    }

    /// Switch articulation by name.
    pub fn switch_articulation(&mut self, name: &str) -> bool {
        if self.articulations.iter().any(|a| a.articulation == name) {
            self.current_articulation = Some(name.to_string());
            true
        } else {
            false
        }
    }

    /// Get current articulation.
    pub fn current_articulation(&self) -> Option<&str> {
        self.current_articulation.as_deref()
    }

    /// Check if articulation is active.
    pub fn is_articulation_active(&self, name: &str) -> bool {
        self.current_articulation.as_deref() == Some(name)
    }
}

// ============================================================================
// MIDI Mapping Engine
// ============================================================================

/// Maps MIDI events to instrument parameters.
pub struct MidiMappingEngine {
    cc_mappings: Vec<MappedCc>,
    parameter_values: HashMap<String, f32>,
}

/// A mapped CC message.
#[derive(Debug, Clone)]
pub struct MappedCc {
    /// MIDI CC number (0-127).
    pub cc_number: u8,
    /// Name of the instrument parameter this CC controls.
    pub parameter_name: String,
    /// Minimum mapped value for the parameter.
    pub min_value: f32,
    /// Maximum mapped value for the parameter.
    pub max_value: f32,
}

impl MidiMappingEngine {
    /// Creates a new empty MIDI mapping engine.
    pub fn new() -> Self {
        Self {
            cc_mappings: Vec::new(),
            parameter_values: HashMap::new(),
        }
    }

    /// Map CCs from instrument definition.
    pub fn map_ccs(&mut self, definition: &InstrumentDefinition) {
        self.cc_mappings.clear();
        self.parameter_values.clear();

        for cc in &definition.cc_mappings {
            self.cc_mappings.push(MappedCc {
                cc_number: cc.cc_number,
                parameter_name: cc.parameter_name.clone(),
                min_value: cc.min_value,
                max_value: cc.max_value,
            });
            self.parameter_values.insert(
                cc.parameter_name.clone(),
                (cc.min_value + cc.max_value) / 2.0,
            );
        }
    }

    /// Process a MIDI CC message.
    pub fn process_cc(&mut self, cc_number: u8, value: u8) -> Option<(String, f32)> {
        let mapping = self.cc_mappings.iter().find(|m| m.cc_number == cc_number)?;
        let normalized = value as f32 / 127.0;
        let mapped_value = mapping.min_value + normalized * (mapping.max_value - mapping.min_value);
        self.parameter_values
            .insert(mapping.parameter_name.clone(), mapped_value);
        Some((mapping.parameter_name.clone(), mapped_value))
    }

    /// Get current parameter value.
    pub fn get_parameter(&self, name: &str) -> Option<f32> {
        self.parameter_values.get(name).copied()
    }

    /// Get all parameter values.
    pub fn get_all_parameters(&self) -> &HashMap<String, f32> {
        &self.parameter_values
    }
}

// ============================================================================
// Instrument Engine - Main Orchestrator
// ============================================================================

/// Main instrument engine that orchestrates loading, mapping, and playback.
pub struct InstrumentEngine {
    registry: InstrumentRegistry,
    resolver: SampleResolver,
    detector: FormatDetector,
    mapping_engine: Arc<Mutex<SampleMappingEngine>>,
    articulation_engine: Arc<Mutex<ArticulationEngine>>,
    midi_mapping_engine: Arc<Mutex<MidiMappingEngine>>,
}

impl Default for InstrumentEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl InstrumentEngine {
    /// Creates a new instrument engine with default settings.
    pub fn new() -> Self {
        Self {
            registry: InstrumentRegistry::new(),
            resolver: SampleResolver::new(),
            detector: FormatDetector,
            mapping_engine: Arc::new(Mutex::new(SampleMappingEngine::new())),
            articulation_engine: Arc::new(Mutex::new(ArticulationEngine::new())),
            midi_mapping_engine: Arc::new(Mutex::new(MidiMappingEngine::new())),
        }
    }

    /// Add a library search directory.
    pub fn add_library_dir(&mut self, dir: PathBuf) {
        self.resolver.add_library_dir(dir);
    }

    /// Register an instrument directly.
    pub fn register_instrument(&mut self, definition: InstrumentDefinition) -> InstrumentId {
        self.registry.register(definition)
    }

    /// Get instrument by ID.
    pub fn get_instrument(&self, id: InstrumentId) -> Option<Arc<InstrumentDefinition>> {
        self.registry.get(id)
    }

    /// List all registered instruments.
    pub fn list_instruments(&self) -> Vec<InstrumentId> {
        self.registry.list_instruments()
    }

    /// Map zones from an instrument to the mapping engine.
    pub fn map_instrument_zones(&mut self, instrument_id: InstrumentId) -> CoreResult<()> {
        let instrument = self.registry.get(instrument_id).ok_or_else(|| {
            CoreError::InstrumentNotFound(format!("Instrument {:?} not found", instrument_id))
        })?;
        self.mapping_engine
            .lock()
            .unwrap()
            .map_zones(&*instrument, &self.resolver);
        self.mapping_engine
            .lock()
            .unwrap()
            .map_velocity_layers(&*instrument, &self.resolver);
        self.mapping_engine
            .lock()
            .unwrap()
            .map_round_robin_groups(&*instrument, &self.resolver);
        self.mapping_engine
            .lock()
            .unwrap()
            .map_keyswitches(&*instrument);
        self.articulation_engine
            .lock()
            .unwrap()
            .map_articulations(&*instrument);
        self.midi_mapping_engine
            .lock()
            .unwrap()
            .map_ccs(&*instrument);
        Ok(())
    }

    /// Find zone for a note/velocity.
    pub fn find_zone(
        &self,
        instrument_id: InstrumentId,
        note: u8,
        velocity: u8,
    ) -> Option<MappedZone> {
        let _instrument = self.registry.get(instrument_id)?;
        let mapping_engine = self.mapping_engine.lock().unwrap();
        mapping_engine.find_zone(note, velocity).cloned()
    }

    /// Find velocity layer for a velocity.
    pub fn find_velocity_layer(
        &self,
        instrument_id: InstrumentId,
        velocity: u8,
    ) -> Option<MappedVelocityLayer> {
        let _instrument = self.registry.get(instrument_id)?;
        let mapping_engine = self.mapping_engine.lock().unwrap();
        mapping_engine.find_velocity_layer(velocity).cloned()
    }

    /// Get current articulation.
    pub fn get_current_articulation(&self, instrument_id: InstrumentId) -> Option<String> {
        let _instrument = self.registry.get(instrument_id)?;
        self.articulation_engine
            .lock()
            .unwrap()
            .current_articulation()
            .map(|s| s.to_string())
    }

    /// Switch articulation by keyswitch note.
    pub fn switch_articulation_by_keyswitch(
        &self,
        instrument_id: InstrumentId,
        note: u8,
    ) -> Option<String> {
        let _instrument = self.registry.get(instrument_id)?;
        self.articulation_engine
            .lock()
            .unwrap()
            .switch_articulation_by_keyswitch(note)
            .map(|s| s.to_string())
    }

    /// Switch articulation by name.
    pub fn switch_articulation(&self, instrument_id: InstrumentId, name: &str) -> bool {
        if self.registry.get(instrument_id).is_none() {
            return false;
        }
        self.articulation_engine
            .lock()
            .unwrap()
            .switch_articulation(name)
    }

    /// Process a MIDI CC message.
    pub fn process_cc(
        &self,
        instrument_id: InstrumentId,
        cc_number: u8,
        value: u8,
    ) -> Option<(String, f32)> {
        let _instrument = self.registry.get(instrument_id)?;
        self.midi_mapping_engine
            .lock()
            .unwrap()
            .process_cc(cc_number, value)
    }

    /// Get parameter value.
    pub fn get_parameter(&self, instrument_id: InstrumentId, name: &str) -> Option<f32> {
        let _instrument = self.registry.get(instrument_id)?;
        self.midi_mapping_engine.lock().unwrap().get_parameter(name)
    }

    /// Get all parameter values.
    pub fn get_all_parameters(&self, instrument_id: InstrumentId) -> HashMap<String, f32> {
        if self.registry.get(instrument_id).is_none() {
            return HashMap::new();
        }
        self.midi_mapping_engine
            .lock()
            .unwrap()
            .get_all_parameters()
            .clone()
    }

    /// Reset a Round Robin group.
    pub fn reset_round_robin_group(&self, instrument_id: InstrumentId, group_name: &str) {
        if self.registry.get(instrument_id).is_none() {
            return;
        }
        self.mapping_engine
            .lock()
            .unwrap()
            .reset_round_robin_group(group_name);
    }

    /// Get next sample from a Round Robin group.
    pub fn next_round_robin_sample(
        &self,
        instrument_id: InstrumentId,
        group_name: &str,
    ) -> Option<PathBuf> {
        let _instrument = self.registry.get(instrument_id)?;
        self.mapping_engine
            .lock()
            .unwrap()
            .next_round_robin_sample(group_name)
            .cloned()
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instrument_engine_creates() {
        let engine = InstrumentEngine::new();
        assert_eq!(engine.list_instruments().len(), 0);
    }

    #[test]
    fn instrument_registry_register_and_get() {
        let mut registry = InstrumentRegistry::new();
        let def = InstrumentDefinition {
            name: "Test Instrument".to_string(),
            author: None,
            vendor: None,
            category: None,
            product_id: None,
            zones: vec![],
            articulations: vec![],
            velocity_layers: vec![],
            round_robin_groups: vec![],
            keyswitches: vec![],
            envelopes: vec![],
            filters: vec![],
            cc_mappings: vec![],
            playback_params: PlaybackParameters::default(),
        };
        let id = registry.register(def);
        assert_eq!(registry.count(), 1);
        assert!(registry.get(id).is_some());
    }

    #[test]
    fn sample_resolver_absolute_path() {
        let resolver = SampleResolver::new();
        let temp_dir = std::env::temp_dir();
        let path = temp_dir.join("test_nexus_instrument.wav");
        let path_str = path.to_string_lossy().to_string();
        std::fs::write(&path, b"RIFF\x00\x00\x00\x00WAVE").unwrap();
        assert!(resolver.resolve(&path_str).is_some());
    }

    #[test]
    fn sample_resolver_nonexistent() {
        let resolver = SampleResolver::new();
        assert!(resolver.resolve("/tmp/nonexistent_file.wav").is_none());
    }

    #[test]
    fn format_detector_wav() {
        let detector = FormatDetector;
        assert_eq!(
            detector.detect_from_extension("test.wav"),
            Some(FormatType::Wav)
        );
        assert_eq!(
            detector.detect_from_extension("test.WAV"),
            Some(FormatType::Wav)
        );
    }

    #[test]
    fn format_detector_sfz() {
        let detector = FormatDetector;
        assert_eq!(
            detector.detect_from_extension("test.sfz"),
            Some(FormatType::Sfz)
        );
    }

    #[test]
    fn format_detector_dspreset() {
        let detector = FormatDetector;
        assert_eq!(
            detector.detect_from_extension("test.dspreset"),
            Some(FormatType::DecentSampler)
        );
    }

    #[test]
    fn format_detector_nki() {
        let detector = FormatDetector;
        assert_eq!(
            detector.detect_from_extension("test.nki"),
            Some(FormatType::Kontakt)
        );
    }

    #[test]
    fn format_detector_ewi() {
        let detector = FormatDetector;
        assert_eq!(
            detector.detect_from_extension("test.ewi"),
            Some(FormatType::EastWest)
        );
    }

    #[test]
    fn mapping_engine_zone_lookup() {
        let mut engine = SampleMappingEngine::new();
        let instrument = InstrumentDefinition {
            name: "Test Instrument".to_string(),
            author: None,
            vendor: None,
            category: None,
            product_id: None,
            zones: vec![ZoneDefinition {
                name: Some("Zone 1".to_string()),
                lokey: 60,
                hikey: 72,
                lovel: 0,
                hivel: 63,
                pitch_keycenter: 60,
                sample_path: "/samples/zone1.wav".to_string(),
                sample_offset_frames: 0,
                sample_length_frames: None,
                loop_start: None,
                loop_end: None,
                articulation: None,
                round_robin_group: None,
                keyswitch_note: None,
            }],
            articulations: vec![],
            velocity_layers: vec![],
            round_robin_groups: vec![],
            keyswitches: vec![],
            envelopes: vec![],
            filters: vec![],
            cc_mappings: vec![],
            playback_params: PlaybackParameters::default(),
        };
        let resolver = SampleResolver::new();
        engine.map_zones(&instrument, &resolver);
        // Zone won't be found because file doesn't exist, so zones will be empty
        assert_eq!(engine.zones.len(), 0);
    }

    #[test]
    fn articulation_engine_switch() {
        let mut engine = ArticulationEngine::new();
        let instrument = InstrumentDefinition {
            name: "Test Instrument".to_string(),
            author: None,
            vendor: None,
            category: None,
            product_id: None,
            zones: vec![],
            articulations: vec![ArticulationDefinition {
                name: "Staccato".to_string(),
                articulation_type: ArticulationType::Staccato,
                keyswitch_note: Some(1),
                cc_number: None,
                cc_value: None,
            }],
            velocity_layers: vec![],
            round_robin_groups: vec![],
            keyswitches: vec![KeyswitchDefinition {
                note: 1,
                articulation: "Staccato".to_string(),
                channel: None,
            }],
            envelopes: vec![],
            filters: vec![],
            cc_mappings: vec![],
            playback_params: PlaybackParameters::default(),
        };
        engine.map_articulations(&instrument);
        assert_eq!(engine.current_articulation(), None);
        assert!(engine.switch_articulation_by_keyswitch(1).is_some());
        assert_eq!(engine.current_articulation(), Some("Staccato"));
    }

    #[test]
    fn midi_mapping_engine_cc() {
        let mut engine = MidiMappingEngine::new();
        let instrument = InstrumentDefinition {
            name: "Test Instrument".to_string(),
            author: None,
            vendor: None,
            category: None,
            product_id: None,
            zones: vec![],
            articulations: vec![],
            velocity_layers: vec![],
            round_robin_groups: vec![],
            keyswitches: vec![],
            envelopes: vec![],
            filters: vec![],
            cc_mappings: vec![CcMapping {
                cc_number: 64,
                parameter_name: "sustain".to_string(),
                min_value: 0.0,
                max_value: 1.0,
            }],
            playback_params: PlaybackParameters::default(),
        };
        engine.map_ccs(&instrument);
        let result = engine.process_cc(64, 64);
        assert!(result.is_some());
        let val = result.unwrap().1;
        assert!((val - 0.5).abs() < 0.01, "expected ~0.5, got {}", val);
    }

    #[test]
    fn instrument_engine_create_and_register() {
        let mut engine = InstrumentEngine::new();
        let def = InstrumentDefinition {
            name: "Test Instrument".to_string(),
            author: None,
            vendor: None,
            category: None,
            product_id: None,
            zones: vec![],
            articulations: vec![],
            velocity_layers: vec![],
            round_robin_groups: vec![],
            keyswitches: vec![],
            envelopes: vec![],
            filters: vec![],
            cc_mappings: vec![],
            playback_params: PlaybackParameters::default(),
        };
        let id = engine.register_instrument(def);
        assert_eq!(engine.list_instruments().len(), 1);
        assert!(engine.get_instrument(id).is_some());
    }
}
