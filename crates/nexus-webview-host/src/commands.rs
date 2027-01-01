//! Comandos WebView2 — Interface entre o frontend Svelte e o engine Rust.
//!
//! Cada comando recebe um JSON com parâmetros e retorna um JSON com o resultado.
//! Todos os comandos são discretos (request/response) e nunca bloqueiam a
//! thread de áudio.

use crate::state::AppState;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::MutexGuard;

// ============================================================================
// Tipos de requisição/resposta
// ============================================================================

#[derive(Deserialize, Default)]
pub struct LoadInstrumentRequest {
    pub path: String,
}

#[derive(Deserialize, Default)]
struct GetLibraryRequest {
    id: String,
}

#[derive(Deserialize, Default)]
struct ListInstrumentsRequest {
    library_id: String,
}

#[derive(Deserialize, Default)]
struct GetInstrumentRequest {
    id: String,
}

#[derive(Deserialize, Default)]
struct AddLibraryDirectoryRequest {
    path: String,
}

#[derive(Deserialize, Default)]
struct RemoveLibraryRequest {
    id: String,
}

#[derive(Deserialize, Default)]
struct RescanLibraryRequest {
    id: String,
}

#[derive(Deserialize, Default)]
struct SearchInstrumentsRequest {
    query: String,
}

#[derive(Deserialize, Default)]
struct GetCoverUrlRequest {
    library_id: String,
}

#[derive(Serialize)]
struct CommandResponse {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

impl CommandResponse {
    fn ok<T: Serialize>(data: T) -> Self {
        Self {
            ok: true,
            data: Some(serde_json::to_value(data).unwrap_or(Value::Null)),
            error: None,
        }
    }
    fn err(msg: String) -> Self {
        Self {
            ok: false,
            data: None,
            error: Some(msg),
        }
    }
}

pub fn to_json_response_ok<T: Serialize>(data: T) -> Value {
    serde_json::to_value(CommandResponse::ok(data)).unwrap_or(Value::Null)
}

pub fn to_json_response_err(msg: String) -> Value {
    serde_json::to_value(CommandResponse::err(msg)).unwrap_or(Value::Null)
}

// ============================================================================
// Implementação dos comandos
// ============================================================================

/// Lista todas as bibliotecas indexadas.
pub fn nexus_list_libraries(state: &MutexGuard<'_, AppState>) -> Value {
    let lm = state.library_manager.lock().unwrap();
    let mut libs: Vec<Value> = Vec::new();

    for lib in &lm.collection.libraries {
        let cover_path = lib
            .cover_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string());
        libs.push(json!({
            "id": lib.id,
            "name": lib.name,
            "creator": "Unknown",
            "format": "Mixed",
            "instrumentCount": lib.instrument_ids.len(),
            "coverPath": cover_path,
            "coverUrl": cover_path.map(|p| format!("file://{}", p)),
            "indexed": true,
            "status": "installed",
        }));
    }

    to_json_response_ok(libs)
}

/// Obtém uma biblioteca por ID.
pub fn nexus_get_library(state: &MutexGuard<'_, AppState>, params: Value) -> Value {
    let id: String = serde_json::from_value(params.get("id").cloned().unwrap_or(Value::Null))
        .unwrap_or_default();

    let lm = state.library_manager.lock().unwrap();
    if let Some(lib) = lm.collection.libraries.iter().find(|l| l.id == id) {
        let cover_path = lib
            .cover_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string());
        to_json_response_ok(json!({
            "id": lib.id,
            "name": lib.name,
            "creator": "Unknown",
            "format": "Mixed",
            "instrumentCount": lib.instrument_ids.len(),
            "coverPath": cover_path,
            "coverUrl": cover_path.map(|p| format!("file://{}", p)),
            "indexed": true,
            "status": "installed",
        }))
    } else {
        to_json_response_err(format!("Biblioteca não encontrada: {}", id))
    }
}

/// Lista instrumentos de uma biblioteca.
pub fn nexus_list_instruments(state: &MutexGuard<'_, AppState>, params: Value) -> Value {
    let req: ListInstrumentsRequest = serde_json::from_value(params).unwrap_or_default();

    let lm = state.library_manager.lock().unwrap();
    let mut insts: Vec<Value> = Vec::new();

    for inst in &lm.collection.instruments {
        if inst.library_id == req.library_id {
            insts.push(json!({
                "id": inst.id,
                "name": inst.name,
                "format": inst.format,
                "libraryId": inst.library_id,
                "libraryName": inst.library_id,
                "filePath": inst.file_path.to_string_lossy().to_string(),
                "articulationNames": inst.articulation_names,
            }));
        }
    }

    to_json_response_ok(insts)
}

/// Obtém um instrumento por ID.
pub fn nexus_get_instrument(state: &MutexGuard<'_, AppState>, params: Value) -> Value {
    let req: GetInstrumentRequest = serde_json::from_value(params).unwrap_or_default();

    let lm = state.library_manager.lock().unwrap();
    if let Some(inst) = lm.collection.instruments.iter().find(|i| i.id == req.id) {
        to_json_response_ok(json!({
            "id": inst.id,
            "name": inst.name,
            "format": inst.format,
            "libraryId": inst.library_id,
            "libraryName": inst.library_id,
            "filePath": inst.file_path.to_string_lossy().to_string(),
            "articulationNames": inst.articulation_names,
        }))
    } else {
        to_json_response_err(format!("Instrumento não encontrado: {}", req.id))
    }
}

/// Carrega um instrumento pelo caminho do arquivo.
///
/// Esta função é mantida para compatibilidade, mas a execução real no
/// dispatcher WebView2 (lib.rs) usa thread::spawn para não bloquear a
/// interface. A lógica de parsing está centralizada no dispatcher.
pub fn nexus_load_instrument_by_path(_state: &MutexGuard<'_, AppState>, _params: Value) -> Value {
    to_json_response_err("Use o dispatcher WebView2 para carregar instrumentos".to_string())
}

/// Adiciona um diretório de biblioteca.
pub fn nexus_add_library_directory(state: &MutexGuard<'_, AppState>, params: Value) -> Value {
    let req: AddLibraryDirectoryRequest = serde_json::from_value(params).unwrap_or_default();
    let path_buf = PathBuf::from(&req.path);

    if !path_buf.exists() || !path_buf.is_dir() {
        return to_json_response_err(format!("Diretório inválido: {}", req.path));
    }

    let mut lm = state.library_manager.lock().unwrap();
    if let Err(e) = lm.add_library_folder(path_buf.to_str().unwrap_or("")) {
        return to_json_response_err(format!("Falha ao adicionar biblioteca: {}", e));
    }

    let mut engine = state.instrument_engine.lock().unwrap();
    engine.add_library_dir(path_buf);

    to_json_response_ok(())
}

/// Remove uma biblioteca.
pub fn nexus_remove_library(state: &MutexGuard<'_, AppState>, params: Value) -> Value {
    let req: RemoveLibraryRequest = serde_json::from_value(params).unwrap_or_default();

    let lm = state.library_manager.lock().unwrap();
    if let Some(lib) = lm.collection.libraries.iter().find(|l| l.id == req.id) {
        let dir_name = lib.name.clone();
        drop(lm);
        let mut lm = state.library_manager.lock().unwrap();
        if let Err(e) = lm.remove_library_folder(&dir_name) {
            return to_json_response_err(format!("Falha ao remover biblioteca: {}", e));
        }
    }

    to_json_response_ok(())
}

/// Reescaneia uma biblioteca.
pub fn nexus_rescan_library(state: &MutexGuard<'_, AppState>, params: Value) -> Value {
    let req: RescanLibraryRequest = serde_json::from_value(params).unwrap_or_default();

    let lm = state.library_manager.lock().unwrap();
    if let Some(lib) = lm.collection.libraries.iter().find(|l| l.id == req.id) {
        let lib_name = lib.name.clone();
        drop(lm);
        let mut lm = state.library_manager.lock().unwrap();
        if let Err(e) = lm.remove_library_folder(&lib_name) {
            return to_json_response_err(format!("Falha ao remover biblioteca para rescan: {}", e));
        }
        let dir = PathBuf::from(&lib_name);
        if dir.exists() {
            if let Err(e) = lm.add_library_folder(dir.to_str().unwrap_or("")) {
                return to_json_response_err(format!("Falha ao reindexar biblioteca: {}", e));
            }
        }
    }

    to_json_response_ok(())
}

/// Busca instrumentos por nome.
pub fn nexus_search_instruments(state: &MutexGuard<'_, AppState>, params: Value) -> Value {
    let req: SearchInstrumentsRequest = serde_json::from_value(params).unwrap_or_default();

    let lm = state.library_manager.lock().unwrap();
    let results = lm.search(&req.query);
    let mut insts: Vec<Value> = Vec::new();

    for inst in results {
        insts.push(json!({
            "id": inst.id,
            "name": inst.name,
            "format": inst.format,
            "libraryId": inst.library_id,
            "libraryName": inst.library_id,
            "filePath": inst.file_path.to_string_lossy().to_string(),
            "articulationNames": inst.articulation_names,
        }));
    }

    to_json_response_ok(insts)
}

/// Obtém a URL/caminho da capa de uma biblioteca.
pub fn nexus_get_cover_url(state: &MutexGuard<'_, AppState>, params: Value) -> Value {
    let req: GetCoverUrlRequest = serde_json::from_value(params).unwrap_or_default();

    let lm = state.library_manager.lock().unwrap();
    if let Some(lib) = lm
        .collection
        .libraries
        .iter()
        .find(|l| l.id == req.library_id)
    {
        if let Some(cover_path) = &lib.cover_path {
            if cover_path.exists() {
                return to_json_response_ok(Some(format!(
                    "file://{}",
                    cover_path.to_string_lossy()
                )));
            }
        }
    }

    to_json_response_ok(None::<String>)
}

/// Atualiza capas de todas as bibliotecas.
pub fn nexus_refresh_covers(_state: &MutexGuard<'_, AppState>) -> Value {
    // TODO: integrar com CoverStore/CoverDownloader para reescaneamento de capas
    to_json_response_ok(())
}
