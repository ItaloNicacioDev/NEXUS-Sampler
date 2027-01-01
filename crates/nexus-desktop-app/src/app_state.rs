//! Estado compartilhado do aplicativo Standalone (Tauri).
//!
//! Gerencia LibraryManager, InstrumentLoaderService, CoverStore, etc.
//! Acessado pelos comandos Tauri para comunicação com o frontend Svelte.

use crate::ui::services::cover_store::CoverStore;
use crate::ui::services::instrument_loader::InstrumentLoaderService;
use nexus_library_manager::LibraryManager;
use nexus_settings::Settings;
use std::path::PathBuf;
use std::sync::Mutex;

/// Estado compartilhado do aplicativo Standalone.
/// Todos os campos são protegidos por Mutex para acesso seguro de múltiplas
/// threads de controle (não a thread de áudio).
pub struct AppState {
    pub library_manager: Mutex<LibraryManager>,
    pub instrument_loader: Mutex<InstrumentLoaderService>,
    pub cover_store: Mutex<CoverStore>,
    pub settings: Mutex<Settings>,
    pub config_dir: PathBuf,
}

impl AppState {
    pub fn new() -> Self {
        let config_dir = std::env::temp_dir().join("nexus-sampler");
        let _ = std::fs::create_dir_all(&config_dir);

        Self {
            library_manager: Mutex::new(LibraryManager::new()),
            instrument_loader: Mutex::new(InstrumentLoaderService::new()),
            cover_store: Mutex::new(CoverStore::new(config_dir.clone())),
            settings: Mutex::new(Settings::default()),
            config_dir,
        }
    }
}
