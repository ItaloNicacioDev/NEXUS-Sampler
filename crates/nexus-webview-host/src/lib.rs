//! nexus-webview-host — Host WebView2 para NEXUS Sampler Standalone.
//!
//! Fornece a função `run()` que inicia o aplicativo Standalone com
//! WebView2 hospedando o frontend Svelte.

use log::{error, info};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, PostQuitMessage,
    RegisterClassW, TranslateMessage, WM_DESTROY, WM_SIZE, WNDCLASSW,
    CW_USEDEFAULT, MSG, WS_OVERLAPPEDWINDOW,
};
use windows_core::PCWSTR;
use windows_webview::WebViewHost;

// ============================================================================
// Estado compartilhado
// ============================================================================

pub struct AppState {
    pub library_manager: Mutex<LibraryManager>,
    pub instrument_loader: Mutex<InstrumentLoaderService>,
    pub cover_store: Mutex<CoverStore>,
    pub settings: Mutex<Settings>,
    pub config_dir: PathBuf,
}

impl AppState {
    pub fn new(config_dir: PathBuf) -> Self {
        Self {
            library_manager: Mutex::new(LibraryManager::new()),
            instrument_loader: Mutex::new(InstrumentLoaderService::new()),
            cover_store: Mutex::new(CoverStore::new(config_dir.clone())),
            settings: Mutex::new(Settings::default()),
            config_dir,
        }
    }
}

// Tipos simulados (serão substituídos pelos tipos reais dos crates)
#[derive(Debug, Clone)]
pub struct LibraryManager {
    pub collection: LibraryCollection,
}

impl LibraryManager {
    pub fn new() -> Self {
        Self {
            collection: LibraryCollection::new(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct LibraryCollection {
    pub libraries: Vec<Library>,
    pub instruments: Vec<BrowserInstrument>,
}

#[derive(Debug, Clone)]
pub struct Library {
    pub id: String,
    pub name: String,
    pub cover_path: Option<std::path::PathBuf>,
    pub instrument_ids: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct BrowserInstrument {
    pub id: String,
    pub name: String,
    pub format: String,
    pub library_id: String,
    pub file_path: std::path::PathBuf,
    pub articulation_names: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct InstrumentLoaderService;

impl InstrumentLoaderService {
    pub fn new() -> Self {
        Self
    }
}

#[derive(Debug, Clone)]
pub struct CoverStore {
    pub config_dir: PathBuf,
}

impl CoverStore {
    pub fn new(config_dir: PathBuf) -> Self {
        Self { config_dir }
    }
}

#[derive(Debug, Clone)]
pub struct Settings;

impl Default for Settings {
    fn default() -> Self {
        Self
    }
}

// ============================================================================
// Comandos WebView2
// ============================================================================

#[derive(Debug, Deserialize, Serialize)]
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
    pub zones: Vec<nexus_core::ZoneDefinition>,
    pub articulations: Vec<nexus_core::ArticulationDefinition>,
    pub cc_mappings: Vec<nexus_core::CcMapping>,
    pub playback_params: nexus_core::PlaybackParameters,
}

#[derive(Deserialize)]
pub struct IncomingMessage {
    pub r#type: String,
    #[serde(default)]
    pub request_id: Option<String>,
    #[serde(flatten)]
    pub extra: serde_json::Value,
}

#[derive(Serialize)]
struct CommandResponse<T> {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

impl<T> CommandResponse<T> {
    fn ok(data: T) -> Self {
        Self {
            ok: true,
            data: Some(data),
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

#[tauri::command]
fn list_libraries(state: State<'_, AppState>) -> CommandResult<Vec<LibraryInfoDto>> {
    let lm = state.library_manager.lock().unwrap();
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

#[tauri::command]
fn get_library(state: State<'_, AppState>, id: String) -> CommandResult<LibraryInfoDto> {
    let lm = state.library_manager.lock().unwrap();
    if let Some(lib) = lm.collection.libraries.iter().find(|l| l.id == id) {
        let cover_path = lib.cover_path.as_ref().map(|p| p.to_string_lossy().to_string());
        Ok(LibraryInfoDto {
            id: lib.id.clone(),
            name: lib.name.clone(),
            creator: "Unknown".to_string(),
            format: "Mixed".to_string(),
            instrument_count: lib.instrument_ids.len(),
            cover_path,
            cover_url: cover_path.map(|p| format!("file://{}", p)),
            indexed: true,
            status: "installed".to_string(),
        })
    } else {
        Err(format!("Biblioteca não encontrada: {}", id))
    }
}

#[tauri::command]
fn list_instruments(state: State<'_, AppState>, library_id: String) -> CommandResult<Vec<InstrumentInfoDto>> {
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

    Ok(insts)
}

#[tauri::command]
fn get_instrument(state: State<'_, AppState>, id: String) -> CommandResult<InstrumentInfoDto> {
    let lm = state.library_manager.lock().unwrap();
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

#[tauri::command]
fn load_instrument(state: State<'_, AppState>, request: LoadInstrumentRequest) -> CommandResult<InstrumentDefinitionDto> {
    let path = std::path::Path::new(&request.path);

    if !path.exists() {
        return Err(format!("Arquivo não encontrado: {}", request.path));
    }

    let mut loader = state.instrument_loader.lock().unwrap();

    let format = state.library_manager.lock().unwrap().detector.detect_from_extension(&request.path);

    let def_result = match format {
        Some(nexus_instrument_engine::FormatType::Sfz) => {
            use nexus_format_readers::SfzReader;
            match SfzReader::new(&request.path).read_instrument() {
                Ok(def) => def,
                Err(e) => return Err(format!("Falha ao ler SFZ: {}", e)),
            }
        }
        Some(nexus_instrument_engine::FormatType::DecentSampler) => {
            use nexus_format_readers::DecentSamplerReader;
            match DecentSamplerReader::new(&request.path).read_instrument() {
                Ok(def) => def,
                Err(e) => return Err(format!("Falha ao ler Decent Sampler: {}", e)),
            }
        }
        Some(nexus_instrument_engine::FormatType::Wav | nexus_instrument_engine::FormatType::Aiff | nexus_instrument_engine::FormatType::Flac) => {
            use nexus_format_readers::UniversalReader;
            match UniversalReader::open(&request.path) {
                Ok(mut reader) => match reader.read_metadata() {
                    Ok(_metadata) => {
                        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("Unknown").to_string();
                        let category = match format {
                            Some(nexus_instrument_engine::FormatType::Wav) => Some("WAV".to_string()),
                            Some(nexus_instrument_engine::FormatType::Aiff) => Some("AIFF".to_string()),
                            Some(nexus_instrument_engine::FormatType::Flac) => Some("FLAC".to_string()),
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
                    Err(e) => return Err(format!("Falha ao ler metadados: {}", e)),
                },
                Err(e) => return Err(format!("Falha ao abrir arquivo: {}", e)),
            }
        }
        other => {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("Unknown").to_string();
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

#[tauri::command]
fn add_library_directory(state: State<'_, AppState>, path: String) -> CommandResult<()> {
    let path_buf = std::path::PathBuf::from(&path);
    if !path_buf.exists() || !path_buf.is_dir() {
        return Err(format!("Diretório inválido: {}", path));
    }

    let mut lm = state.library_manager.lock().unwrap();
    lm.add_library_folder(path_buf.to_str().unwrap_or(""));

    Ok(())
}

#[tauri::command]
fn remove_library(state: State<'_, AppState>, id: String) -> CommandResult<()> {
    let lib_name = {
        let lm = state.library_manager.lock().unwrap();
        lm.collection.libraries.iter().find(|l| l.id == id).map(|l| l.name.clone())
    };

    if let Some(lib_name) = lib_name {
        let mut lm = state.library_manager.lock().unwrap();
        lm.remove_library_folder(&lib_name);
    }

    Ok(())
}

#[tauri::command]
fn rescan_library(state: State<'_, AppState>, id: String) -> CommandResult<()> {
    let dir = {
        let lm = state.library_manager.lock().unwrap();
        if let Some(lib) = lm.collection.libraries.iter().find(|l| l.id == id) {
            std::path::PathBuf::from(&lib.name)
        } else {
            return Ok(());
        }
    };

    let mut lm = state.library_manager.lock().unwrap();
    lm.remove_library_folder(dir.to_str().unwrap_or(""));
    if dir.exists() {
        lm.add_library_folder(dir.to_str().unwrap_or(""));
    }

    Ok(())
}

#[tauri::command]
fn search_instruments(state: State<'_, AppState>, query: String) -> CommandResult<Vec<InstrumentInfoDto>> {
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

    Ok(insts)
}

#[tauri::command]
fn get_cover_url(state: State<'_, AppState>, library_id: String) -> CommandResult<Option<String>> {
    let lm = state.library_manager.lock().unwrap();
    if let Some(lib) = lm.collection.libraries.iter().find(|l| l.id == library_id) {
        if let Some(cover_path) = &lib.cover_path {
            if cover_path.exists() {
                return Ok(Some(format!("file://{}", cover_path.to_string_lossy())));
            }
        }
    }
    Ok(None)
}

#[tauri::command]
fn refresh_covers(_state: State<'_, AppState>) -> CommandResult<()> {
    Ok(())
}

// ============================================================================
// Ponto de entrada
// ============================================================================

pub fn run() {
    env_logger::init();
    info!("Iniciando NEXUS Sampler Standalone (WebView2 host)…");

    unsafe {
        match GetModuleHandleW(None) {
            Ok(hinstance) => {
                let class_name = PCWSTR::from_raw("NEXUSSamplerStandaloneClass".as_ptr() as *const u16);

                let wc = WNDCLASSW {
                    lpfnWndProc: Some(wndproc),
                    hInstance: hinstance.into(),
                    lpszClassName: class_name,
                    ..Default::default()
                };
                RegisterClassW(&wc);

                let hwnd = CreateWindowExW(
                    Default::default(),
                    class_name,
                    PCWSTR::from_raw("NEXUS Sampler Standalone".as_ptr() as *const u16),
                    WS_OVERLAPPEDWINDOW,
                    CW_USEDEFAULT,
                    CW_USEDEFAULT,
                    1280,
                    720,
                    None,
                    None,
                    hinstance,
                    None,
                ).expect("Falha ao criar janela Win32");

                let config_dir = std::env::temp_dir().join("nexus-sampler");
                let _ = std::fs::create_dir_all(&config_dir);

                let app_state = Arc::new(Mutex::new(AppState::new(config_dir)));

                info!("Criando WebView2 host…");
                let result = WebViewHost::builder().create_for_hwnd(
                    hwnd as *mut std::ffi::c_void,
                    move |result| {
                        match result {
                            Ok(webview_host) => {
                                info!("WebView2 host criado com sucesso");

                                let build_dir = std::env::current_dir()
                                    .unwrap_or_default()
                                    .join("../../frontend/build");

                                if build_dir.exists() {
                                    let _ = webview_host.webview().set_virtual_host_name_to_folder_mapping(
                                        "nexus.local",
                                        build_dir.to_string_lossy().as_ref(),
                                        windows_webview::HostResourceAccessKind::Allow,
                                    );

                                    let _ = webview_host.webview().navigate("http://nexus.local/index.html");
                                } else {
                                    error!("Pasta de build não encontrada: {:?}", build_dir);
                                    let _ = webview_host.webview().navigate_to_string(
                                        "<html><body><h1>NEXUS Sampler</h1><p>Frontend não compilado. Execute npm run build no frontend/.</p></body></html>"
                                    );
                                }

                                let webview = webview_host.webview().clone();
                                let webview_for_handler = webview.clone();
                                let app_state_clone = app_state.clone();
                                let registration = webview_for_handler.on_web_message_received(
                                    move |args| {
                                        let data = args.web_message_as_json();
                                        info!("WS mensagem recebida: {}", data);

                                        if let Ok(msg) = serde_json::from_str::<IncomingMessage>(&data) {
                                            handle_command(&msg, &webview, &app_state_clone);
                                        }

                                        let _ = webview.post_web_message_as_json(&data);
                                    },
                                );
                                let _ = webview_host.retain(registration.expect("WebView2 handler registration failed"));

                                let (width, height) = hwnd_client_size(hwnd);
                                let _ = webview_host.controller().set_bounds(0, 0, width, height);
                            }
                            Err(e) => {
                                error!("Falha ao criar WebView2 host: {:?}", e);
                            }
                        }
                    },
                );

                if let Err(e) = result {
                    error!("Falha ao iniciar WebView2: {:?}", e);
                    return;
                }

                info!("Loop de mensagens Win32 iniciado");
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).into() {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                info!("Loop de mensagens encerrado");
            }
            Err(e) => {
                error!("Falha ao obter handle do módulo: {:?}", e);
            }
        }
    }
}

fn hwnd_client_size(hwnd: HWND) -> (i32, i32) {
    unsafe {
        let mut rect = windows::Win32::Foundation::RECT::default();
        if windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut rect).is_ok() {
            (rect.right - rect.left, rect.bottom - rect.top)
        } else {
            (1280, 720)
        }
    }
}

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        WM_SIZE => {
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn handle_command(
    msg: &IncomingMessage,
    webview: &windows_webview::WebView,
    app_state: &Arc<Mutex<AppState>>,
) {
    let state = app_state.lock().unwrap();

    let response = match msg.r#type.as_str() {
        "nexus_list_libraries" => {
            let result = list_libraries(&state);
            serde_json::to_value(&result).unwrap_or(Value::Null)
        }
        "nexus_get_library" => {
            let params = msg.extra.get("params").cloned().unwrap_or(Value::Null);
            let result = get_library(&state, params);
            serde_json::to_value(&result).unwrap_or(Value::Null)
        }
        "nexus_list_instruments" => {
            let params = msg.extra.get("params").cloned().unwrap_or(Value::Null);
            let result = list_instruments(&state, params);
            serde_json::to_value(&result).unwrap_or(Value::Null)
        }
        "nexus_get_instrument" => {
            let params = msg.extra.get("params").cloned().unwrap_or(Value::Null);
            let result = get_instrument(&state, params);
            serde_json::to_value(&result).unwrap_or(Value::Null)
        }
        "nexus_load_instrument_by_path" => {
            let params = msg.extra.get("params").cloned().unwrap_or(Value::Null);
            let result = load_instrument(&state, params);
            serde_json::to_value(&result).unwrap_or(Value::Null)
        }
        "nexus_add_library_directory" => {
            let params = msg.extra.get("params").cloned().unwrap_or(Value::Null);
            let result = add_library_directory(&state, params);
            serde_json::to_value(&result).unwrap_or(Value::Null)
        }
        "nexus_remove_library" => {
            let params = msg.extra.get("params").cloned().unwrap_or(Value::Null);
            let result = remove_library(&state, params);
            serde_json::to_value(&result).unwrap_or(Value::Null)
        }
        "nexus_rescan_library" => {
            let params = msg.extra.get("params").cloned().unwrap_or(Value::Null);
            let result = rescan_library(&state, params);
            serde_json::to_value(&result).unwrap_or(Value::Null)
        }
        "nexus_search_instruments" => {
            let params = msg.extra.get("params").cloned().unwrap_or(Value::Null);
            let result = search_instruments(&state, params);
            serde_json::to_value(&result).unwrap_or(Value::Null)
        }
        "nexus_get_cover_url" => {
            let params = msg.extra.get("params").cloned().unwrap_or(Value::Null);
            let result = get_cover_url(&state, params);
            serde_json::to_value(&result).unwrap_or(Value::Null)
        }
        "nexus_refresh_covers" => {
            let result = refresh_covers(&state);
            serde_json::to_value(&result).unwrap_or(Value::Null)
        }
        _ => {
            json!({"ok": false, "error": format!("Comando desconhecido: {}", msg.r#type)})
        }
    };

    drop(state);

    let _ = webview.post_web_message_as_json(&response.to_string());
}
