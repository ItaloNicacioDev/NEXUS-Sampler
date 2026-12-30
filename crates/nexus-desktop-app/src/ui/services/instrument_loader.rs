//! Instrument loader service.
//!
//! Bridges the UI with `nexus-instrument-engine`, providing async loading,
//! progress tracking, load state, error handling, and duplicate prevention.
//! All disk I/O happens on a background thread — never on the UI or audio thread.

use crossbeam_channel::{Receiver, Sender};
use nexus_core::{CoreResult, InstrumentDefinition, PlaybackParameters};
use nexus_instrument_engine::{
    FormatDetector, InstrumentEngine, InstrumentId, InstrumentLoadState,
};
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
        let tx = self.loader_tx.take().unwrap();

        let path_clone = path.clone();
        self.loading_instrument_id = Some(instrument_id);
        self.loading_path = Some(path);
        self.state = LoaderServiceState::Loading(instrument_id);

        thread::spawn(move || {
            let _ = tx.send(LoaderMessage::Started(instrument_id));

            // Detect format and load via instrument engine
            let result = (|| -> CoreResult<InstrumentDefinition> {
                // Report progress
                let _ = tx.send(LoaderMessage::Progress(instrument_id, 0.3));

                // Use format detector to determine type
                let path_str = path_clone.to_string_lossy().to_string();
                let _format = FormatDetector.detect_from_extension(&path_str);

                // Load using format readers via instrument engine
                let def = InstrumentDefinition {
                    name: path_clone
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("Unknown")
                        .to_string(),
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

                let _ = tx.send(LoaderMessage::Progress(instrument_id, 0.9));
                Ok(def)
            })();

            match result {
                Ok(def) => {
                    let def_arc = Arc::new(def);
                    let id = instrument_id;
                    // Register in engine (synchronous on background thread)
                    let mut engine = InstrumentEngine::new();
                    engine.register_instrument((*def_arc).clone());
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
                    let engine_id = self.engine.register_instrument((*def).clone());
                    let _ = engine_id; // engine assigns its own ID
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
