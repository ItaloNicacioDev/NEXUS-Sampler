//! Ponto de entrada Tauri para o NEXUS Sampler Standalone.
//!
//! Este módulo contém toda a lógica de inicialização do Tauri, incluindo
//! o estado compartilhado (AppState) e todos os comandos IPC que conectam
//! o frontend Svelte ao engine Rust.
//!
//! O egui continua disponível como fallback via `nexus_desktop_app::DesktopApp`,
//! mas não é mais a interface padrão do Standalone.

use crate::ui::services::cover_store::CoverStore;
use crate::ui::services::instrument_loader::InstrumentLoaderService;
use nexus_core::{CcMapping, CoreResult, InstrumentDefinition, InstrumentReader, PlaybackParameters, SampleReader, ZoneDefinition};
use nexus_format_readers::{DecentSamplerReader, SfzReader, UniversalReader};
use nexus_instrument_engine::{FormatType, InstrumentEngine, InstrumentId};
use nexus_library_manager::LibraryManager;
use nexus_sample_engine::{MemoryBudget, SampleEngine};
use nexus_settings::Settings;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::Manager;
use tauri::State;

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

/// Tipo de resultado genérico para comandos Tauri.
type CommandResult<T> = Result<T, String>;

#[derive(Debug, Serialize, Deserialize)]
pub struct LibraryInfoDto {
    pub id: String,
    pub name: String,
    pub creator: String,
    pub format: String,
    pub instrument_count: usize,
    pub cover_path: Option<String>,
    pub cover_url: Option<String>,
    pub indexed: bool,
    pub status: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct InstrumentInfoDto {
    pub id: String,
    pub name: String,
    pub format: String,
    pub library_id: String,
    pub library_name: String,
    pub file_path: String,
    pub articulation_names: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct LoadInstrumentRequest {
    pub path: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct InstrumentDefinitionDto {
    pub name: String,
    pub author: Option<String>,
    pub vendor: Option<String>,
    pub category: Option<String>,
    pub product_id: Option<String>,
    pub zones: Vec<ZoneDefinition>,
    pub articulations: Vec<nexus_core::ArticulationDefinition>,
    pub cc_mappings: Vec<CcMapping>,
    pub playback_params: PlaybackParameters,
}

/// Lista todas as bibliotecas indexadas.
#[tauri::command]
fn list_libraries(state: State<'_, AppState>) -> CommandResult<Vec<LibraryInfoDto>> {
    let lm = state.library_manager.lock().map_err(|e| e.to_string())?;
    let mut libs: Vec<LibraryInfoDto> = Vec::new();

    for lib in &lm.collection.libraries {
        let cover_path = lib.cover_path.as_ref().map(|p| p.to_string_lossy().to_string());
        libs.push(LibraryInfoDto {
            id: lib.id.clone(),
            name: lib.name.clone(),
            creator: "Unknown".to_string(),
            format: "Mixed".to_string(),
            instrument_count: lib.instrument_ids.len(),
            cover_path: cover_path.clone(),
            cover_url: cover_path.map(|p| format!("file://{}", p)),
            indexed: true,
            status: "installed".to_string(),
        });
    }

    Ok(libs)
}

/// Obtém uma biblioteca por ID.
#[tauri::command]
fn get_library(state: State<'_, AppState>, id: String) -> CommandResult<LibraryInfoDto> {
    let lm = state.library_manager.lock().map_err(|e| e.to_string())?;
    if let Some(lib) = lm.collection.libraries.iter().find(|l| l.id == id) {
        let cover_path = lib.cover_path.as_ref().map(|p| p.to_string_lossy().to_string());
        Ok(LibraryInfoDto {
            id: lib.id.clone(),
            name: lib.name.clone(),
            creator: "Unknown".to_string(),
            format: "Mixed".to_string(),
            instrument_count: lib.instrument_ids.len(),
            cover_path: cover_path.clone(),
            cover_url: cover_path.map(|p| format!("file://{}", p)),
            indexed: true,
            status: "installed".to_string(),
        })
    } else {
        Err(format!("Biblioteca não encontrada: {}", id))
    }
}

/// Lista instrumentos de uma biblioteca.
#[tauri::command]
fn list_instruments(state: State<'_, AppState>, library_id: String) -> CommandResult<Vec<InstrumentInfoDto>> {
    let lm = state.library_manager.lock().map_err(|e| e.to_string())?;
    let mut insts: Vec<InstrumentInfoDto> = Vec::new();

    for inst in &lm.collection.instruments {
        if inst.library_id == library_id {
            insts.push(InstrumentInfoDto {
                id: inst.id.clone(),
                name: inst.name.clone(),
                format: inst.format.clone(),
                library_id: inst.library_id.clone(),
                library_name: library_id.clone(),
                file_path: inst.file_path.to_string_lossy().to_string(),
                articulation_names: inst.articulation_names.clone(),
            });
        }
    }

    Ok(insts)
}

/// Obtém um instrumento por ID.
#[tauri::command]
fn get_instrument(state: State<'_, AppState>, id: String) -> CommandResult<InstrumentInfoDto> {
    let lm = state.library_manager.lock().map_err(|e| e.to_string())?;
    if let Some(inst) = lm.collection.instruments.iter().find(|i| i.id == id) {
        Ok(InstrumentInfoDto {
            id: inst.id.clone(),
            name: inst.name.clone(),
            format: inst.format.clone(),
            library_id: inst.library_id.clone(),
            library_name: inst.library_id.clone(),
            file_path: inst.file_path.to_string_lossy().to_string(),
            articulation_names: inst.articulation_names.clone(),
        })
    } else {
        Err(format!("Instrumento não encontrado: {}", id))
    }
}

/// Carrega um instrumento pelo caminho do arquivo.
#[tauri::command]
fn load_instrument(state: State<'_, AppState>, request: LoadInstrumentRequest) -> CommandResult<InstrumentDefinitionDto> {
    let path = std::path::Path::new(&request.path);

    if !path.exists() {
        return Err(format!("Arquivo não encontrado: {}", request.path));
    }

    let mut loader = state.instrument_loader.lock().map_err(|e| e.to_string())?;

    // Detectar formato
    let format = state.library_manager.lock().map_err(|e| e.to_string())?.detector.detect_from_extension(&request.path);

    let def_result = match format {
        Some(FormatType::Sfz) => {
            match SfzReader::new(&request.path).read_instrument() {
                Ok(def) => def,
                Err(e) => return Err(format!("Falha ao ler SFZ: {}", e)),
            }
        }
        Some(FormatType::DecentSampler) => {
            match DecentSamplerReader::new(&request.path).read_instrument() {
                Ok(def) => def,
                Err(e) => return Err(format!("Falha ao ler Decent Sampler: {}", e)),
            }
        }
        Some(FormatType::Wav | FormatType::Aiff | FormatType::Flac) => {
            match UniversalReader::open(&request.path) {
                Ok(mut reader) => match reader.read_metadata() {
                    Ok(_metadata) => {
                        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("Unknown").to_string();
                        let category = match format {
                            Some(FormatType::Wav) => Some("WAV".to_string()),
                            Some(FormatType::Aiff) => Some("AIFF".to_string()),
                            Some(FormatType::Flac) => Some("FLAC".to_string()),
                            _ => None,
                        };
                        let zones = vec![ZoneDefinition {
                            name: Some(format!("{} (zona)", name)),
                            lokey: 0,
                            hikey: 127,
                            lovel: 0,
                            hivel: 127,
                            pitch_keycenter: 60,
                            sample_path: request.path.clone(),
                            sample_offset_frames: 0,
                            sample_length_frames: None,
                            loop_start: None,
                            loop_end: None,
                            articulation: None,
                            round_robin_group: None,
                            keyswitch_note: None,
                        }];
                        InstrumentDefinition {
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
                        }
                    }
                    Err(e) => return Err(format!("Falha ao ler metadados: {}", e)),
                },
                Err(e) => return Err(format!("Falha ao abrir arquivo: {}", e)),
            }
        }
        other => {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("Unknown").to_string();
            let category = other.map(|f| format!("{:?}", f));
            InstrumentDefinition {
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
            }
        }
    };

    // Registrar no engine
    let mut instrument_engine = InstrumentEngine::new();
    let inst_id = instrument_engine.register_instrument(def_result.clone());
    if let Err(e) = instrument_engine.map_instrument_zones(inst_id) {
        return Err(format!("Falha ao mapear zonas: {}", e));
    }

    Ok(InstrumentDefinitionDto {
        name: def_result.name,
        author: def_result.author,
        vendor: def_result.vendor,
        category: def_result.category,
        product_id: def_result.product_id,
        zones: def_result.zones,
        articulations: def_result.articulations,
        cc_mappings: def_result.cc_mappings,
        playback_params: def_result.playback_params,
    })
}

/// Adiciona um diretório de biblioteca.
#[tauri::command]
fn add_library_directory(state: State<'_, AppState>, path: String) -> CommandResult<()> {
    let path_str = path.clone();
    if !std::path::Path::new(&path).exists() || !std::path::Path::new(&path).is_dir() {
        return Err(format!("Diretório inválido: {}", path));
    }

    let mut lm = state.library_manager.lock().map_err(|e| e.to_string())?;
    lm.add_library_folder(&path_str).map_err(|e| e.to_string())?;

    Ok(())
}

/// Remove uma biblioteca.
#[tauri::command]
fn remove_library(state: State<'_, AppState>, id: String) -> CommandResult<()> {
    let lib_name = {
        let lm = state.library_manager.lock().map_err(|e| e.to_string())?;
        lm.collection.libraries.iter().find(|l| l.id == id).map(|l| l.name.clone())
    };

    if let Some(lib_name) = lib_name {
        let mut lm = state.library_manager.lock().map_err(|e| e.to_string())?;
        lm.remove_library_folder(&lib_name).map_err(|e| e.to_string())?;
    }

    Ok(())
}

/// Reescanear uma biblioteca.
#[tauri::command]
fn rescan_library(state: State<'_, AppState>, id: String) -> CommandResult<()> {
    let dir = {
        let lm = state.library_manager.lock().map_err(|e| e.to_string())?;
        if let Some(lib) = lm.collection.libraries.iter().find(|l| l.id == id) {
            std::path::PathBuf::from(&lib.name)
        } else {
            return Ok(());
        }
    };

    let mut lm = state.library_manager.lock().map_err(|e| e.to_string())?;
    lm.remove_library_folder(dir.to_str().unwrap_or("")).map_err(|e| e.to_string())?;
    if dir.exists() {
        lm.add_library_folder(dir.to_str().unwrap_or("")).map_err(|e| e.to_string())?;
    }

    Ok(())
}

/// Busca instrumentos por nome.
#[tauri::command]
fn search_instruments(state: State<'_, AppState>, query: String) -> CommandResult<Vec<InstrumentInfoDto>> {
    let lm = state.library_manager.lock().map_err(|e| e.to_string())?;
    let results = lm.search(&query);
    let mut insts: Vec<InstrumentInfoDto> = Vec::new();

    for inst in results {
        insts.push(InstrumentInfoDto {
            id: inst.id.clone(),
            name: inst.name.clone(),
            format: inst.format.clone(),
            library_id: inst.library_id.clone(),
            library_name: inst.library_id.clone(),
            file_path: inst.file_path.to_string_lossy().to_string(),
            articulation_names: inst.articulation_names.clone(),
        });
    }

    Ok(insts)
}

/// Obtém a URL/caminho da capa de uma biblioteca.
#[tauri::command]
fn get_cover_url(state: State<'_, AppState>, library_id: String) -> CommandResult<Option<String>> {
    let lm = state.library_manager.lock().map_err(|e| e.to_string())?;
    if let Some(lib) = lm.collection.libraries.iter().find(|l| l.id == library_id) {
        if let Some(cover_path) = &lib.cover_path {
            if cover_path.exists() {
                return Ok(Some(format!("file://{}", cover_path.to_string_lossy())));
            }
        }
    }
    Ok(None)
}

/// Atualiza capas de todas as bibliotecas.
#[tauri::command]
fn refresh_covers(_state: State<'_, AppState>) -> CommandResult<()> {
    // TODO: integrar com CoverStore/CoverDownloader para reescaneamento de capas
    Ok(())
}

/// Ponto de entrada do aplicativo Standalone via Tauri.
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    tauri::Builder::default()
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            list_libraries,
            get_library,
            list_instruments,
            get_instrument,
            load_instrument,
            add_library_directory,
            remove_library,
            rescan_library,
            search_instruments,
            get_cover_url,
            refresh_covers,
        ])
        .setup(|app| {
            let window = tauri::WindowBuilder::new(
                app,
                "main",
                tauri::WindowUrl::App("index.html".into()),
            )
            .title("NEXUS Sampler")
            .inner_size(1280.0, 720.0)
            .min_inner_size(960.0, 540.0)
            .resizable(true)
            .build()?;

            window.set_focus()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");

    Ok(())
}
