//! Comandos Tauri - Interface entre o frontend Svelte e o engine Rust.
//!
//! Cada comando é uma operação discreta (request/response) e nunca bloqueia
//! a thread de áudio.

use crate::app_state::AppState;
use nexus_core::{CcMapping, CoreResult, InstrumentDefinition, InstrumentReader, PlaybackParameters, SampleReader, ZoneDefinition};
use nexus_instrument_engine::FormatType;
use nexus_format_readers::{DecentSamplerReader, SfzReader, UniversalReader};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::State;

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
pub fn list_libraries(state: State<'_, crate::app_state::AppState>) -> CommandResult<Vec<LibraryInfoDto>> {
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
pub fn get_library(state: State<'_, crate::app_state::AppState>, id: String) -> CommandResult<LibraryInfoDto> {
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
pub fn list_instruments(state: State<'_, crate::app_state::AppState>, library_id: String) -> CommandResult<Vec<InstrumentInfoDto>> {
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
pub fn get_instrument(state: State<'_, crate::app_state::AppState>, id: String) -> CommandResult<InstrumentInfoDto> {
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
pub fn load_instrument(state: State<'_, crate::app_state::AppState>, request: LoadInstrumentRequest) -> CommandResult<InstrumentDefinitionDto> {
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
    let mut instrument_engine = nexus_instrument_engine::InstrumentEngine::new();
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
pub fn add_library_directory(state: State<'_, crate::app_state::AppState>, path: String) -> CommandResult<()> {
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
pub fn remove_library(state: State<'_, crate::app_state::AppState>, id: String) -> CommandResult<()> {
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
pub fn rescan_library(state: State<'_, crate::app_state::AppState>, id: String) -> CommandResult<()> {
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
pub fn search_instruments(state: State<'_, crate::app_state::AppState>, query: String) -> CommandResult<Vec<InstrumentInfoDto>> {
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
pub fn get_cover_url(state: State<'_, crate::app_state::AppState>, library_id: String) -> CommandResult<Option<String>> {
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
pub fn refresh_covers(_state: State<'_, crate::app_state::AppState>) -> CommandResult<()> {
    // TODO: integrar com CoverStore/CoverDownloader para reescaneamento de capas
    Ok(())
}
