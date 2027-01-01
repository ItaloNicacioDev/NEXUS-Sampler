//! AppState — Estado compartilhado do host WebView2 (Standalone).
//!
//! Gerencia LibraryManager, InstrumentEngine, SampleEngine, Settings e
///  o instrumento ativo. Acessado pelos comandos WebView2.

use nexus_instrument_engine::InstrumentEngine;
use nexus_instrument_engine::InstrumentId;
use nexus_library_manager::LibraryManager;
use nexus_sample_engine::{MemoryBudget, SampleEngine};
use nexus_settings::Settings;
use std::path::PathBuf;
use std::sync::Mutex;

pub struct AppState {
    pub library_manager: Mutex<LibraryManager>,
    pub instrument_engine: Mutex<InstrumentEngine>,
    pub sample_engine: Mutex<SampleEngine>,
    pub settings: Mutex<Settings>,
    pub config_dir: PathBuf,
    pub active_instrument_id: Mutex<Option<InstrumentId>>,
}

impl AppState {
    pub fn new(config_dir: PathBuf) -> Self {
        Self {
            library_manager: Mutex::new(LibraryManager::new()),
            instrument_engine: Mutex::new(InstrumentEngine::new()),
            sample_engine: Mutex::new(SampleEngine::new(
                48000,
                64,
                MemoryBudget::default(),
            )),
            settings: Mutex::new(Settings::default()),
            config_dir,
            active_instrument_id: Mutex::new(None),
        }
    }
}
