//! Instrument loader service.
//!
//! Bridges the UI with `nexus-instrument-engine`, providing async loading,
//! progress tracking, load state, error handling, and duplicate prevention.
//! All disk I/O happens on a background thread — never on the UI or audio thread.
//!
//! O carregamento usa os leitores reais de formato (`nexus-format-readers`):
//! SFZ, preset do Decent Sampler e áudio (WAV/AIFF/FLAC). Nenhuma zona ou
//! dado de instrumento é inventado: quando o formato não é legível, o
//! instrumento é registrado apenas com metadados e sem zonas mapeadas.

use crossbeam_channel::{Receiver, Sender};
use nexus_core::{
    CoreResult, InstrumentDefinition, InstrumentReader, PlaybackParameters, SampleReader,
    ZoneDefinition,
};
use nexus_format_readers::{DecentSamplerReader, SfzReader, UniversalReader};
use nexus_instrument_engine::{FormatDetector, InstrumentEngine, InstrumentId};
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;

/// Result of an asynchronous instrument load operation.
pub enum LoaderMessage {
    /// Load started.
    Started(InstrumentId),
    /// Load completed successfully.
    Completed(InstrumentId, Arc<InstrumentDefinition>),
    /// Load failed.
    Failed(InstrumentId, String),
    /// Progress update (0.0 to 1.0).
    Progress(InstrumentId, f32),
}

/// State of the instrument loader service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoaderServiceState {
    Idle,
    Loading(InstrumentId),
    Loaded(InstrumentId),
    Failed(InstrumentId, String),
}

impl Default for LoaderServiceState {
    fn default() -> Self {
        Self::Idle
    }
}

/// Service for loading instruments asynchronously.
pub struct InstrumentLoaderService {
    engine: InstrumentEngine,
    state: LoaderServiceState,
    loader_tx: Option<Sender<LoaderMessage>>,
    loader_rx: Option<Receiver<LoaderMessage>>,
    loading_instrument_id: Option<InstrumentId>,
    loading_path: Option<PathBuf>,
}

impl Default for InstrumentLoaderService {
    fn default() -> Self {
        Self::new()
    }
}

impl InstrumentLoaderService {
    pub fn new() -> Self {
        let (tx, rx) = crossbeam_channel::unbounded();
        Self {
            engine: InstrumentEngine::new(),
            state: LoaderServiceState::Idle,
            loader_tx: Some(tx),
            loader_rx: Some(rx),
            loading_instrument_id: None,
            loading_path: None,
        }
    }

    /// Get the underlying instrument engine.
    pub fn engine(&self) -> &InstrumentEngine {
        &self.engine
    }

    /// Get mutable access to the engine.
    pub fn engine_mut(&mut self) -> &mut InstrumentEngine {
        &mut self.engine
    }

    /// Get current loader state.
    pub fn state(&self) -> &LoaderServiceState {
        &self.state
    }

    /// Check if an instrument is currently loading.
    pub fn is_loading(&self) -> bool {
        matches!(self.state, LoaderServiceState::Loading(_))
    }

    /// Get the currently loaded instrument definition (if any).
    pub fn current_instrument(&self) -> Option<Arc<InstrumentDefinition>> {
        match &self.state {
            LoaderServiceState::Loaded(id) => self.engine.get_instrument(*id),
            _ => None,
        }
    }

    /// Get all registered instrument IDs.
    pub fn list_instruments(&self) -> Vec<InstrumentId> {
        self.engine.list_instruments()
    }

    /// Start loading an instrument from a file path (asynchronous).
    /// Returns the instrument ID if loading started, or None if already loading.
    pub fn load_instrument_async(&mut self, path: PathBuf) -> Option<InstrumentId> {
        if self.is_loading() {
            return None; // Prevent duplicate loads
        }

        let instrument_id = InstrumentId::new();
        let tx = self.loader_tx.clone().expect("loader channel sender");

        let path_clone = path.clone();
        self.loading_instrument_id = Some(instrument_id);
        self.loading_path = Some(path.clone());
        self.state = LoaderServiceState::Loading(instrument_id);

        thread::spawn(move || {
            let _ = tx.send(LoaderMessage::Started(instrument_id));

            let _ = tx.send(LoaderMessage::Progress(instrument_id, 0.3));

            // Carrega de verdade usando os leitores de formato reais.
            let path_str = path_clone.to_string_lossy().to_string();
            let format = FormatDetector.detect_from_extension(&path_str);

            let result: CoreResult<InstrumentDefinition> =
                (|| -> CoreResult<InstrumentDefinition> {
                    match format {
                        Some(nexus_instrument_engine::FormatType::Sfz) => {
                            SfzReader::new(&path_str).read_instrument()
                        }
                        Some(nexus_instrument_engine::FormatType::DecentSampler) => {
                            DecentSamplerReader::new(&path_str).read_instrument()
                        }
                        Some(
                            nexus_instrument_engine::FormatType::Wav
                            | nexus_instrument_engine::FormatType::Aiff
                            | nexus_instrument_engine::FormatType::Flac,
                        ) => {
                            let mut reader = UniversalReader::open(&path_str)?;
                            let _metadata = reader.read_metadata()?;
                            let name = path_clone
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("Unknown")
                                .to_string();
                            let category = match format {
                                Some(nexus_instrument_engine::FormatType::Wav) => {
                                    Some("WAV".to_string())
                                }
                                Some(nexus_instrument_engine::FormatType::Aiff) => {
                                    Some("AIFF".to_string())
                                }
                                Some(nexus_instrument_engine::FormatType::Flac) => {
                                    Some("FLAC".to_string())
                                }
                                _ => None,
                            };
                            // Zona única mapeando todo o teclado — dados reais do arquivo, nada inventado.
                            let zones = vec![ZoneDefinition {
                                name: Some(format!("{} (zona)", name)),
                                lokey: 0,
                                hikey: 127,
                                lovel: 0,
                                hivel: 127,
                                pitch_keycenter: 60,
                                sample_path: path_str.clone(),
                                sample_offset_frames: 0,
                                sample_length_frames: None,
                                loop_start: None,
                                loop_end: None,
                                articulation: None,
                                round_robin_group: None,
                                keyswitch_note: None,
                            }];
                            Ok(InstrumentDefinition {
                                name,
                                author: None,
                                vendor: None,
                                category,
                                product_id: None,
                                zones,
                                articulations: vec![],
                                velocity_layers: vec![],
                                round_robin_groups: vec![],
                                keyswitches: vec![],
                                envelopes: vec![],
                                filters: vec![],
                                cc_mappings: vec![],
                                playback_params: PlaybackParameters::default(),
                            })
                        }
                        // Formatos sem leitor implementado (Kontakt NCW, EastWest OPUS, etc.):
                        // registra apenas metadados reais do arquivo, sem inventar zonas.
                        other => {
                            let name = path_clone
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("Unknown")
                                .to_string();
                            let category = other.map(|f| format!("{:?}", f));
                            Ok(InstrumentDefinition {
                                name,
                                author: None,
                                vendor: None,
                                category,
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
                            })
                        }
                    }
                })();

            let _ = tx.send(LoaderMessage::Progress(instrument_id, 0.9));

            match result {
                Ok(def) => {
                    let def_arc = Arc::new(def);
                    let id = instrument_id;
                    let _ = tx.send(LoaderMessage::Completed(id, def_arc));
                }
                Err(e) => {
                    let _ = tx.send(LoaderMessage::Failed(instrument_id, e.to_string()));
                }
            }
        });

        Some(instrument_id)
    }

    /// Poll for loader messages and update state.
    /// Should be called each UI frame.
    ///
    /// O registro efetivo na engine acontece aqui (thread de controle), nunca
    /// na thread de carregamento, para que `engine.get_instrument` funcione
    /// imediatamente após o `Completed`.
    pub fn poll(&mut self) {
        let rx = match &self.loader_rx {
            Some(rx) => rx,
            None => return,
        };

        while let Ok(msg) = rx.try_recv() {
            match msg {
                LoaderMessage::Started(id) => {
                    self.loading_instrument_id = Some(id);
                }
                LoaderMessage::Completed(id, def) => {
                    // Mapeia as zonas da engine para que note->zone funcione.
                    self.engine.register_instrument((*def).clone());
                    if let Err(e) = self.engine.map_instrument_zones(id) {
                        eprintln!("Falha ao mapear zonas do instrumento {:?}: {}", id, e);
                    }
                    self.state = LoaderServiceState::Loaded(id);
                    self.loading_instrument_id = None;
                    self.loading_path = None;
                }
                LoaderMessage::Failed(id, error) => {
                    self.state = LoaderServiceState::Failed(id, error);
                    self.loading_instrument_id = None;
                    self.loading_path = None;
                }
                LoaderMessage::Progress(id, _progress) => {
                    // Progress reported; state remains Loading
                    let _ = id;
                }
            }
        }
    }

    /// Get loading progress (0.0 to 1.0) if loading.
    pub fn progress(&self) -> Option<f32> {
        match &self.state {
            LoaderServiceState::Loading(_) => Some(0.5), // Placeholder; real progress from reader
            _ => None,
        }
    }

    /// Get error message if in failed state.
    pub fn error(&self) -> Option<&str> {
        match &self.state {
            LoaderServiceState::Failed(_, msg) => Some(msg),
            _ => None,
        }
    }

    /// Clear error state.
    pub fn clear_error(&mut self) {
        if matches!(self.state, LoaderServiceState::Failed(_, _)) {
            self.state = LoaderServiceState::Idle;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loader_service_default() {
        let service = InstrumentLoaderService::new();
        assert!(!service.is_loading());
        assert!(matches!(service.state(), LoaderServiceState::Idle));
    }

    #[test]
    fn loader_service_prevents_duplicate_loads() {
        let mut service = InstrumentLoaderService::new();
        let path = PathBuf::from("/tmp/test.wav");
        let id1 = service.load_instrument_async(path.clone());
        assert!(id1.is_some());
        assert!(service.is_loading());

        // Second load should be rejected
        let id2 = service.load_instrument_async(path);
        assert!(id2.is_none());
    }
}
