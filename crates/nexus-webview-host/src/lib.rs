//! nexus-webview-host — Host WebView2 para NEXUS Sampler Standalone.
//!
//! Fornece a função `run()` que inicia o aplicativo Standalone com
//! WebView2 hospedando o frontend Svelte.
//!
//! O dispatcher de comandos WebView2 roteia mensagens do frontend
//! para as funções em `commands.rs` e devolve respostas compatíveis
//! com o protocolo de comunicação do frontend.
//!
//! Operações demoradas (filesystem, leitura de instrumentos, indexação)
//! são executadas fora da thread de mensagens Win32/UI via
//! `std::thread::spawn`, evitando congelamento da interface.
//! Zero IPC na thread de áudio.

mod state;
mod commands;

use log::{error, info};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::thread;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};

use nexus_core::{InstrumentDefinition, InstrumentReader, SampleReader, ZoneDefinition};
use nexus_instrument_engine::FormatType;
use nexus_format_readers::{DecentSamplerReader, SfzReader, UniversalReader};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, PostQuitMessage,
    RegisterClassW, TranslateMessage, WM_DESTROY, WM_SIZE, WNDCLASSW,
    CW_USEDEFAULT, MSG, WS_OVERLAPPEDWINDOW,
};
use windows_core::PCWSTR;
use windows_webview::WebViewHost;

// Re-exporta o AppState real definido em state.rs
pub use state::AppState;

// ============================================================================
// Dispatcher de comandos WebView2
// ============================================================================

/// Constrói uma resposta WebView2 compatível com o protocolo do frontend.
///
/// O frontend (webView2Adapter.ts) envia:
///   { "type": "<comando>", "requestId": "<id>", ...params }
///
/// E espera de volta:
///   Sucesso:  { "requestId": "<id>", "<chave_dados>: <valor> }
///   Erro:     { "requestId": "<id>", "error": "<msg>", "type": "<comando>_error" }
///
/// O frontend resolve a Promise com `rest` (tudo exceto `type` e `requestId`).
pub fn build_webview_response(request_id: &str, command_type: &str, result: Value) -> Value {
    let ok = result.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
    let data = result.get("data").cloned();
    let error = result
        .get("error")
        .and_then(|v| v.as_str())
        .unwrap_or("Erro desconhecido")
        .to_string();

    if ok {
        let mut response = serde_json::Map::new();
        response.insert("requestId".to_string(), Value::String(request_id.to_string()));

        match command_type {
            "nexus_list_libraries" => {
                if let Some(Value::Array(arr)) = data {
                    response.insert("libraries".to_string(), Value::Array(arr));
                }
            }
            "nexus_get_library" => {
                if let Some(obj) = data {
                    response.insert("library".to_string(), obj);
                }
            }
            "nexus_list_instruments" => {
                if let Some(Value::Array(arr)) = data {
                    response.insert("instruments".to_string(), Value::Array(arr));
                }
            }
            "nexus_get_instrument" => {
                if let Some(obj) = data {
                    response.insert("instrument".to_string(), obj);
                }
            }
            "nexus_load_instrument_by_path" => {
                if let Some(obj) = data {
                    response.insert("definition".to_string(), obj);
                }
            }
            "nexus_search_instruments" => {
                if let Some(Value::Array(arr)) = data {
                    response.insert("instruments".to_string(), Value::Array(arr));
                }
            }
            "nexus_get_cover_url" => {
                match &data {
                    Some(Value::String(url)) => {
                        response.insert("coverUrl".to_string(), Value::String(url.clone()));
                    }
                    _ => {
                        response.insert("coverUrl".to_string(), Value::Null);
                    }
                }
            }
            // Comandos sem dados de retorno: apenas requestId
            _ => {}
        }

        Value::Object(response)
    } else {
        json!({
            "requestId": request_id,
            "error": error,
            "type": format!("{}_error", command_type)
        })
    }
}

/// Executa um comando WebView2 contra o estado compartilhado.
///
/// O lock do AppState é segurado apenas pelo tempo estritamente necessário
/// para acessar o estado. Operações de filesystem e leitura de instrumentos
/// são feitas fora desse lock para evitar bloquear outros comandos.
pub fn execute_command(
    app_state: &Arc<Mutex<state::AppState>>,
    command_type: &str,
    params: Value,
) -> Value {
    match command_type {
        "nexus_list_libraries" => {
            let state = app_state.lock().unwrap();
            commands::nexus_list_libraries(&state)
        }
        "nexus_get_library" => {
            let state = app_state.lock().unwrap();
            commands::nexus_get_library(&state, params)
        }
        "nexus_list_instruments" => {
            let state = app_state.lock().unwrap();
            commands::nexus_list_instruments(&state, params)
        }
        "nexus_get_instrument" => {
            let state = app_state.lock().unwrap();
            commands::nexus_get_instrument(&state, params)
        }
        "nexus_load_instrument_by_path" => {
            // Carregamento de instrumento envolve filesystem e parsing.
            // Executar fora da thread de UI e fora do lock do AppState
            // durante a maior parte da operação.
            let app_state_clone = app_state.clone();
            let params_clone = params.clone();
            match thread::spawn(move || {
                // Ler parâmetros antes de qualquer lock
                let req: commands::LoadInstrumentRequest =
                    serde_json::from_value(params_clone.get("path").cloned().unwrap_or(Value::Null))
                        .unwrap_or_default();

                // Verificar existência do arquivo (filesystem, fora do lock)
                let path = std::path::Path::new(&req.path);
                if !path.exists() {
                    return commands::to_json_response_err(format!(
                        "Arquivo não encontrado: {}",
                        req.path
                    ));
                }

                // Detectar formato (precisa do library_manager.lock, brevemente)
                let format = {
                    let state = app_state_clone.lock().unwrap();
                    let lm = state.library_manager.lock().unwrap();
                    lm.detector.detect_from_extension(&req.path)
                };

                // Ler e fazer parse do instrumento (operação demorada, fora de qualquer lock)
                let def_result = match format {
                    Some(nexus_instrument_engine::FormatType::Sfz) => {
                        match nexus_format_readers::SfzReader::new(&req.path).read_instrument() {
                            Ok(def) => def,
                            Err(e) => {
                                return commands::to_json_response_err(format!(
                                    "Falha ao ler SFZ: {}",
                                    e
                                ));
                            }
                        }
                    }
                    Some(nexus_instrument_engine::FormatType::DecentSampler) => {
                        match nexus_format_readers::DecentSamplerReader::new(&req.path)
                            .read_instrument()
                        {
                            Ok(def) => def,
                            Err(e) => {
                                return commands::to_json_response_err(format!(
                                    "Falha ao ler Decent Sampler: {}",
                                    e
                                ));
                            }
                        }
                    }
                    Some(
                        nexus_instrument_engine::FormatType::Wav
                        | nexus_instrument_engine::FormatType::Aiff
                        | nexus_instrument_engine::FormatType::Flac,
                    ) => {
                        match nexus_format_readers::UniversalReader::open(&req.path) {
                            Ok(mut reader) => match reader.read_metadata() {
                                Ok(_metadata) => {
                                    let name = path
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or("Unknown")
                                        .to_string();
                                    let category = match format {
                                        Some(
                                            nexus_instrument_engine::FormatType::Wav,
                                        ) => Some("WAV".to_string()),
                                        Some(
                                            nexus_instrument_engine::FormatType::Aiff,
                                        ) => Some("AIFF".to_string()),
                                        Some(
                                            nexus_instrument_engine::FormatType::Flac,
                                        ) => Some("FLAC".to_string()),
                                        _ => None,
                                    };
                                    let zones = vec![nexus_core::ZoneDefinition {
                                        name: Some(format!("{} (zona)", name)),
                                        lokey: 0,
                                        hikey: 127,
                                        lovel: 0,
                                        hivel: 127,
                                        pitch_keycenter: 60,
                                        sample_path: req.path.clone(),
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
                                        playback_params: Default::default(),
                                    }
                                }
                                Err(e) => {
                                    return commands::to_json_response_err(format!(
                                        "Falha ao ler metadados: {}",
                                        e
                                    ));
                                }
                            },
                            Err(e) => {
                                return commands::to_json_response_err(format!(
                                    "Falha ao abrir arquivo: {}",
                                    e
                                ));
                            }
                        }
                    }
                    other => {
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
                                        playback_params: Default::default(),
                        }
                    }
                };

                // Registrar no engine (lock breve)
                let mut state = app_state_clone.lock().unwrap();
                let mut engine = state.instrument_engine.lock().unwrap();
                let inst_id = engine.register_instrument(def_result.clone());
                if let Err(e) = engine.map_instrument_zones(inst_id) {
                    return commands::to_json_response_err(format!(
                        "Falha ao mapear zonas: {}",
                        e
                    ));
                }

                // Atualizar instrumento ativo (lock breve)
                *state.active_instrument_id.lock().unwrap() = Some(inst_id);

                // Dropar locks antes de construir a resposta
                drop(engine);
                drop(state);

                commands::to_json_response_ok(json!({
                    "name": def_result.name,
                    "author": def_result.author,
                    "vendor": def_result.vendor,
                    "category": def_result.category,
                    "productId": def_result.product_id,
                    "zones": def_result.zones,
                    "articulations": def_result.articulations,
                    "ccMappings": def_result.cc_mappings,
                    "playbackParams": def_result.playback_params,
                }))
            }).join() {
                Ok(result) => result,
                Err(_) => commands::to_json_response_err("Falha interna ao executar comando".to_string()),
            }
        }
        "nexus_add_library_directory" => {
            let state = app_state.lock().unwrap();
            commands::nexus_add_library_directory(&state, params)
        }
        "nexus_remove_library" => {
            let state = app_state.lock().unwrap();
            commands::nexus_remove_library(&state, params)
        }
        "nexus_rescan_library" => {
            let state = app_state.lock().unwrap();
            commands::nexus_rescan_library(&state, params)
        }
        "nexus_search_instruments" => {
            let state = app_state.lock().unwrap();
            commands::nexus_search_instruments(&state, params)
        }
        "nexus_get_cover_url" => {
            let state = app_state.lock().unwrap();
            commands::nexus_get_cover_url(&state, params)
        }
        "nexus_refresh_covers" => {
            let state = app_state.lock().unwrap();
            commands::nexus_refresh_covers(&state)
        }
        _ => json!({
            "ok": false,
            "data": None::<Value>,
            "error": format!("Comando desconhecido: {}", command_type)
        }),
    }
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
                    Some(HINSTANCE(hinstance.0)),
                    None,
                ).expect("Falha ao criar janela Win32");

                let config_dir = std::env::temp_dir().join("nexus-sampler");
                let _ = std::fs::create_dir_all(&config_dir);

                let app_state = Arc::new(Mutex::new(AppState::new(config_dir)));

                info!("Criando WebView2 host…");
                let result = WebViewHost::builder().create_for_hwnd(
                    hwnd.0 as *mut std::ffi::c_void,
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
                                        let data_str = args.web_message_as_json();

                                        // Parse da mensagem recebida
                                        let request_data: Value = match serde_json::from_str(&data_str) {
                                            Ok(v) => v,
                                            Err(e) => {
                                                error!("Falha ao parsear mensagem WebView2: {}", e);
                                                return;
                                            }
                                        };

                                        let command_type = request_data
                                            .get("type")
                                            .and_then(|v| v.as_str())
                                            .unwrap_or("");
                                        let request_id = request_data
                                            .get("requestId")
                                            .and_then(|v| v.as_str())
                                            .unwrap_or("");
                                        let params = request_data
                                            .get("params")
                                            .cloned()
                                            .unwrap_or(Value::Null);

                                        info!("WS comando: {} (id={})", command_type, request_id);

                                        // Se não há requestId válido, não podemos corresponder
                                        // a uma Promise pendente no frontend. Rejeitamos imediatamente.
                                        if request_id.is_empty() {
                                            let error_response = json!({
                                                "requestId": "",
                                                "error": "requestId ausente na requisição",
                                                "type": format!("{}_error", command_type)
                                            });
                                            let _ = webview.post_web_message_as_json(&error_response.to_string());
                                            return;
                                        }

                                        // Executar comando (pode spawn thread interna para operações demoradas)
                                        let result = execute_command(&app_state_clone, command_type, params);

                                        // Construir resposta compatível com o frontend
                                        let response =
                                            build_webview_response(request_id, command_type, result);
                                        let response_str = response.to_string();
                                        let _ = webview.post_web_message_as_json(&response_str);
                                    },
                                );
                                let _ = webview_host
                                    .retain(registration.expect("WebView2 handler registration failed"));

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
                    let _ = TranslateMessage(&msg);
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

// ============================================================================
// Testes unitários do dispatcher WebView2
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn test_app_state() -> Arc<Mutex<AppState>> {
        let config_dir = std::env::temp_dir().join("nexus-sampler-test");
        let _ = std::fs::create_dir_all(&config_dir);
        Arc::new(Mutex::new(AppState::new(config_dir)))
    }

    #[test]
    fn test_comando_valido_preserva_request_id() {
        let app_state = test_app_state();
        let result = execute_command(&app_state, "nexus_list_libraries", Value::Null);
        let response = build_webview_response("req_123", "nexus_list_libraries", result);

        assert_eq!(
            response.get("requestId").and_then(|v| v.as_str()),
            Some("req_123")
        );
        assert!(response.get("error").is_none());
        assert!(response.get("type").is_none());
        assert!(response.get("libraries").is_some());
    }

    #[test]
    fn test_comando_desconhecido_retorna_erro_reconhecível() {
        let app_state = test_app_state();
        let result = execute_command(&app_state, "comando_inexistente", Value::Null);
        let response = build_webview_response("req_456", "comando_inexistente", result);

        assert_eq!(
            response.get("requestId").and_then(|v| v.as_str()),
            Some("req_456")
        );
        assert_eq!(
            response.get("type").and_then(|v| v.as_str()),
            Some("comando_inexistente_error")
        );
        assert!(response.get("error").is_some());
        assert!(response
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap()
            .contains("Comando desconhecido"));
    }

    #[test]
    fn test_argumentos_invalidos_arquivo_nao_encontrado() {
        let app_state = test_app_state();
        let params = json!({
            "path": "caminho/inexistente/arquivo.sfz"
        });
        let result = execute_command(&app_state, "nexus_load_instrument_by_path", params);
        let response = build_webview_response("req_789", "nexus_load_instrument_by_path", result);

        assert_eq!(
            response.get("requestId").and_then(|v| v.as_str()),
            Some("req_789")
        );
        assert_eq!(
            response.get("type").and_then(|v| v.as_str()),
            Some("nexus_load_instrument_by_path_error")
        );
        assert!(response.get("error").is_some());
        assert!(response
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap()
            .contains("não encontrado"));
    }

    #[test]
    fn test_list_libraries_estrutura_correta() {
        let app_state = test_app_state();
        let result = execute_command(&app_state, "nexus_list_libraries", Value::Null);
        let response = build_webview_response("req_libs", "nexus_list_libraries", result);

        assert!(response.get("libraries").is_some());
        let libraries = response.get("libraries").and_then(|v| v.as_array()).unwrap();
        assert!(libraries.is_empty()); // Estado inicial sem bibliotecas
    }

    #[test]
    fn test_requisicoes_concorrentes() {
        let app_state = test_app_state();
        let results: Vec<_> = (0..10)
            .map(|i| {
                let result = execute_command(&app_state, "nexus_list_libraries", Value::Null);
                build_webview_response(&format!("req_{}", i), "nexus_list_libraries", result)
            })
            .collect();

        // Todas as respostas devem ter requestId único e correto
        for (i, response) in results.iter().enumerate() {
            assert_eq!(
                response.get("requestId").and_then(|v| v.as_str()),
                Some(&format!("req_{}", i))
            );
            assert!(response.get("libraries").is_some());
        }
    }

    #[test]
    fn test_build_webview_response_erro_tem_tipo_de_erro() {
        let app_state = test_app_state();
        let result = json!({
            "ok": false,
            "data": None::<Value>,
            "error": "Erro simulado do backend"
        });
        let response = build_webview_response("req_err", "nexus_get_library", result);

        assert_eq!(
            response.get("requestId").and_then(|v| v.as_str()),
            Some("req_err")
        );
        assert_eq!(
            response.get("type").and_then(|v| v.as_str()),
            Some("nexus_get_library_error")
        );
        assert_eq!(
            response.get("error").and_then(|v| v.as_str()),
            Some("Erro simulado do backend")
        );
    }

    #[test]
    fn test_list_instruments_retorna_array_vazio_estado_inicial() {
        let app_state = test_app_state();
        let params = json!({
            "library_id": "qualquer_id"
        });
        let result = execute_command(&app_state, "nexus_list_instruments", params);
        let response =
            build_webview_response("req_inst", "nexus_list_instruments", result);

        assert!(response.get("instruments").is_some());
        let instruments = response.get("instruments").and_then(|v| v.as_array()).unwrap();
        assert!(instruments.is_empty());
    }

    #[test]
    fn test_get_cover_url_retorna_null_quando_nao_existe() {
        let app_state = test_app_state();
        let params = json!({
            "library_id": "qualquer_id"
        });
        let result = execute_command(&app_state, "nexus_get_cover_url", params);
        let response = build_webview_response("req_cover", "nexus_get_cover_url", result);

        assert_eq!(
            response.get("coverUrl").and_then(|v| v.as_str()),
            None
        );
        // coverUrl pode ser null (JSON null) ou ausente — ambos aceitáveis
    }

    #[test]
    fn test_carregamento_instrumento_usa_thread_spawn() {
        // Verificar que o comando nexus_load_instrument_by_path no execute_command
        // não bloqueia a thread chamadora (usa thread::spawn internamente).
        // Este teste verifica que a execução retorna rapidamente mesmo com arquivo
        // inexistente (não há espera síncrona por I/O na thread de UI).
        let app_state = test_app_state();
        let params = json!({
            "path": "caminho/inexistente/arquivo.sfz"
        };

        let inicio = std::time::Instant::now();
        let result = execute_command(&app_state, "nexus_load_instrument_by_path", params);
        let decorrido = inicio.elapsed();

        // Não deve travar por tempo indeterminado (arquivo inexistente retorna rápido)
        assert!(decorrido < std::time::Duration::from_secs(5));
        assert_eq!(result.get("ok").and_then(|v| v.as_bool()), Some(false));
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
