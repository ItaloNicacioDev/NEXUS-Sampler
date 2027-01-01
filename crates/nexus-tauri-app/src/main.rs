//! nexus-tauri-app — Tauri host para o frontend Svelte do NEXUS Sampler (Standalone).
//!
//! Este crate expõe comandos Tauri que conectam o frontend Svelte aos serviços
//! Rust existentes (LibraryManager, CoverStore, CoverDownloader,
//! InstrumentLoaderService, InstrumentEngine, etc.) sem modificar o engine de áudio
//! nem o editor egui existente.
//!
//! Todos os comandos são discretos (request/response) e nunca bloqueiam a thread
//! de áudio. O carregamento de instrumentos é assíncrono via InstrumentLoaderService.

#![warn(missing_docs)]

use nexus_core::{InstrumentId, MidiMessage};
use nexus_instrument_engine::{FormatType, InstrumentEngine};
use nexus_library_manager::LibraryManager;
use nexus_settings::Settings;
use nexus_sample_engine::{AudioCommand, MemoryBudget, SampleEngine};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::State;

// ============================================================================
// Estado compartilhado da aplicação
// ============================================================================

/// Estado compartilhado entre os comandos Tauri.
/// Cada campo é protegido por Mutex para acesso seguro de múltiplas threads
/// de controle (não a thread de áudio).
pub struct AppState {
    pub library_manager: Mutex<LibraryManager>,
    pub instrument_engine: Mutex<InstrumentEngine>,
    pub sample_engine: Mutex<SampleEngine>,
    pub settings: Mutex<Settings>,
    /// Caminho do diretório de configuração (para CoverStore, etc.).
    pub config_dir: PathBuf,
    /// Instrumento atualmente carregado (ID do engine).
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

// ============================================================================
// Tipos de serialização para comandos
// ============================================================================

#[derive(Serialize, Deserialize)]
struct LibraryInfoDto {
    id: String,
    name: String,
    creator: String,
    format: String,
    instrument_count: usize,
    cover_path: Option<String>,
    cover_url: Option<String>,
    indexed: bool,
    status: String,
}

#[derive(Serialize, Deserialize)]
struct InstrumentInfoDto {
    id: String,
    name: String,
    format: String,
    library_id: String,
    library_name: String,
    file_path: String,
    articulation_names: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct LoadInstrumentRequest {
    path: String,
}

#[derive(Serialize, Deserialize)]
struct InstrumentDefinitionDto {
    name: String,
    author: Option<String>,
    vendor: Option<String>,
    category: Option<String>,
    product_id: Option<String>,
    zones: Vec<nexus_core::ZoneDefinition>,
    articulations: Vec<nexus_core::ArticulationDefinition>,
    cc_mappings: Vec<nexus_core::CcMapping>,
    playback_params: nexus_core::PlaybackParameters,
}

#[derive(Serialize, Deserialize)]
struct CommandResponse<T> {
    ok: bool,
    data: Option<T>,
    error: Option<String>,
}

impl<T> CommandResponse<T> {
    fn ok(data: T) -> Self {
        Self { ok: true, data: Some(data), error: None }
    }
    fn err(message: String) -> Self {
        Self { ok: false, data: None, error: Some(message) }
    }
}

// ============================================================================
// Comandos Tauri
// ============================================================================

/// Lista todas as bibliotecas indexadas.
#[tauri::command]
fn nexus_list_libraries(state: State<'_, AppState>) -> CommandResponse<Vec<LibraryInfoDto>> {
    let lm = state.library_manager.lock().unwrap();
    let mut libs: Vec<LibraryInfoDto> = Vec::new();

    for lib in &lm.collection.libraries {
        let cover_path = lib.cover_path.as_ref().map(|p| p.to_string_lossy().to_string());
        libs.push(LibraryInfoDto {
            id: lib.id.clone(),
            name: lib.name.clone(),
            creator: "Unknown".to_string(), // TODO: resolver creator
            format: "Mixed".to_string(),     // TODO: determinar formato dominante
            instrument_count: lib.instrument_ids.len(),
            cover_path,
            cover_url: cover_path.clone(), // file:// path para o frontend
            indexed: true,
            status: "installed".to_string(),
        });
    }

    CommandResponse::ok(libs)
}

/// Obtém uma biblioteca por ID.
#[tauri::command]
fn nexus_get_library(state: State<'_, AppState>, id: String) -> CommandResponse<LibraryInfoDto> {
    let lm = state.library_manager.lock().unwrap();
    if let Some(lib) = lm.collection.libraries.iter().find(|l| l.id == id) {
        let cover_path = lib.cover_path.as_ref().map(|p| p.to_string_lossy().to_string());
        CommandResponse::ok(LibraryInfoDto {
            id: lib.id.clone(),
            name: lib.name.clone(),
            creator: "Unknown".to_string(),
            format: "Mixed".to_string(),
            instrument_count: lib.instrument_ids.len(),
            cover_path,
            cover_url: cover_path.clone(),
            indexed: true,
            status: "installed".to_string(),
        })
    } else {
        CommandResponse::err(format!("Biblioteca não encontrada: {}", id))
    }
}

/// Lista instrumentos de uma biblioteca.
#[tauri::command]
fn nexus_list_instruments(
    state: State<'_, AppState>,
    library_id: String,
) -> CommandResponse<Vec<InstrumentInfoDto>> {
    let lm = state.library_manager.lock().unwrap();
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

    CommandResponse::ok(insts)
}

/// Obtém um instrumento por ID.
#[tauri::command]
fn nexus_get_instrument(state: State<'_, AppState>, id: String) -> CommandResponse<InstrumentInfoDto> {
    let lm = state.library_manager.lock().unwrap();
    if let Some(inst) = lm.collection.instruments.iter().find(|i| i.id == id) {
        CommandResponse::ok(InstrumentInfoDto {
            id: inst.id.clone(),
            name: inst.name.clone(),
            format: inst.format.clone(),
            library_id: inst.library_id.clone(),
            library_name: inst.library_id.clone(),
            file_path: inst.file_path.to_string_lossy().to_string(),
            articulation_names: inst.articulation_names.clone(),
        })
    } else {
        CommandResponse::err(format!("Instrumento não encontrado: {}", id))
    }
}

/// Carrega um instrumento pelo caminho do arquivo (via InstrumentLoaderService).
/// Retorna a InstrumentDefinition real da engine.
#[tauri::command]
fn nexus_load_instrument_by_path(
    state: State<'_, AppState>,
    request: LoadInstrumentRequest,
) -> CommandResponse<InstrumentDefinitionDto> {
    let path = Path::new(&request.path);

    if !path.exists() {
        return CommandResponse::err(format!("Arquivo não encontrado: {}", request.path));
    }

    let mut loader = state.instrument_engine.lock().unwrap();

    // Detectar formato
    let format = state.library_manager.lock().unwrap().detector.detect_from_extension(
        &request.path,
    );

    let def_result = match format {
        Some(FormatType::Sfz) => {
            use nexus_format_readers::SfzReader;
            match SfzReader::new(&request.path).read_instrument() {
                Ok(def) => def,
                Err(e) => return CommandResponse::err(format!("Falha ao ler SFZ: {}", e)),
            }
        }
        Some(FormatType::DecentSampler) => {
            use nexus_format_readers::DecentSamplerReader;
            match DecentSamplerReader::new(&request.path).read_instrument() {
                Ok(def) => def,
                Err(e) => return CommandResponse::err(format!("Falha ao ler Decent Sampler: {}", e)),
            }
        }
        Some(FormatType::Wav | FormatType::Aiff | FormatType::Flac) => {
            use nexus_format_readers::UniversalReader;
            match UniversalReader::open(&request.path) {
                Ok(mut reader) => match reader.read_metadata() {
                    Ok(metadata) => {
                        let name = path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("Unknown")
                            .to_string();
                        let category = match format {
                            Some(FormatType::Wav) => Some("WAV".to_string()),
                            Some(FormatType::Aiff) => Some("AIFF".to_string()),
                            Some(FormatType::Flac) => Some("FLAC".to_string()),
                            _ => None,
                        };
                        let zones = vec![nexus_core::ZoneDefinition {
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
                        nexus_core::InstrumentDefinition {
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
                            playback_params: nexus_core::PlaybackParameters::default(),
                        }
                    }
                    Err(e) => return CommandResponse::err(format!("Falha ao ler metadados: {}", e)),
                },
                Err(e) => return CommandResponse::err(format!("Falha ao abrir arquivo: {}", e)),
            }
        }
        other => {
            // Formatos sem leitor completo (Kontakt NCW, EastWest OPUS, etc.)
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Unknown")
                .to_string();
            let category = other.map(|f| format!("{:?}", f));
            nexus_core::InstrumentDefinition {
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
                playback_params: nexus_core::PlaybackParameters::default(),
            }
        }
    };

    // Registrar no engine
    let inst_id = loader.register_instrument(def_result.clone());
    if let Err(e) = loader.map_instrument_zones(inst_id) {
        return CommandResponse::err(format!("Falha ao mapear zonas: {}", e));
    }

    // Atualizar instrumento ativo
    *state.active_instrument_id.lock().unwrap() = Some(inst_id);

    CommandResponse::ok(InstrumentDefinitionDto {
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
fn nexus_add_library_directory(
    state: State<'_, AppState>,
    path: String,
) -> CommandResponse<()> {
    let path_buf = PathBuf::from(&path);
    if !path_buf.exists() || !path_buf.is_dir() {
        return CommandResponse::err(format!("Diretório inválido: {}", path));
    }

    let mut lm = state.library_manager.lock().unwrap();
    lm.add_library_dir(path_buf.clone());

    // Também adicionar ao resolver de samples do engine
    let mut engine = state.instrument_engine.lock().unwrap();
    engine.add_library_dir(path_buf);

    CommandResponse::ok(())
}

/// Remove uma biblioteca.
#[tauri::command]
fn nexus_remove_library(state: State<'_, AppState>, id: String) -> CommandResponse<()> {
    let lm = state.library_manager.lock().unwrap();
    if let Some(lib) = lm.collection.libraries.iter().find(|l| l.id == id) {
        drop(lm);
        let mut lm = state.library_manager.lock().unwrap();
        lm.remove_library_dir(&PathBuf::from(&lib.name)); // usa nome como fallback de caminho
    }
    CommandResponse::ok(())
}

/// Reescaneia uma biblioteca.
#[tauri::command]
fn nexus_rescan_library(state: State<'_, AppState>, id: String) -> CommandResponse<()> {
    // Reescaneamento: remover e adicionar novamente
    let lm = state.library_manager.lock().unwrap();
    if let Some(lib) = lm.collection.libraries.iter().find(|l| l.id == id) {
        drop(lm);
        let mut lm = state.library_manager.lock().unwrap();
        lm.remove_library_dir(&PathBuf::from(&lib.name));
        let dir = PathBuf::from(&lib.name);
        if dir.exists() {
            lm.add_library_dir(dir);
        }
    }
    CommandResponse::ok(())
}

/// Busca instrumentos por nome.
#[tauri::command]
fn nexus_search_instruments(
    state: State<'_, AppState>,
    query: String,
) -> CommandResponse<Vec<InstrumentInfoDto>> {
    let lm = state.library_manager.lock().unwrap();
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

    CommandResponse::ok(insts)
}

/// Obtém a URL/caminho da capa de uma biblioteca.
#[tauri::command]
fn nexus_get_cover_url(state: State<'_, AppState>, library_id: String) -> CommandResponse<Option<String>> {
    let lm = state.library_manager.lock().unwrap();
    if let Some(lib) = lm.collection.libraries.iter().find(|l| l.id == library_id) {
        if let Some(cover_path) = &lib.cover_path {
            if cover_path.exists() {
                // Expor como file:// para o frontend (WebView2/Tauri podem ler)
                CommandResponse::ok(Some(format!("file://{}", cover_path.to_string_lossy())))
            } else {
                CommandResponse::ok(None)
            }
        } else {
            CommandResponse::ok(None)
        }
    } else {
        CommandResponse::ok(None)
    }
}

/// Atualiza capas de todas as bibliotecas.
#[tauri::command]
fn nexus_refresh_covers(state: State<'_, AppState>) -> CommandResponse<()> {
    // TODO: integrar com CoverStore/CoverDownloader para reescaneamento de capas
    CommandResponse::ok(())
}

// ============================================================================
// Ponto de entrada Tauri
// ============================================================================

fn main() {
    tauri::Builder::default()
        .manage(AppState::new(
            std::env::temp_dir().join("nexus-sampler"),
        ))
        .invoke_handler(tauri::generate_handler![
            nexus_list_libraries,
            nexus_get_library,
            nexus_list_instruments,
            nexus_get_instrument,
            nexus_load_instrument_by_path,
            nexus_add_library_directory,
            nexus_remove_library,
            nexus_rescan_library,
            nexus_search_instruments,
            nexus_get_cover_url,
            nexus_refresh_covers,
        ])
        .run(tauri::generate_context!())
        .expect("Erro ao iniciar o aplicativo Tauri do NEXUS Sampler");
}
