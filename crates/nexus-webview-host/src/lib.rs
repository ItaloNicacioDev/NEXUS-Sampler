//! nexus-webview-host — Host WebView2 para NEXUS Sampler Standalone.
//!
//! Fornece a função `run()` que inicia o aplicativo Standalone com
//! WebView2 hospedando o frontend Svelte.
//!
//! O dispatcher de comandos WebView2 roteia mensagens do frontend
//! para as funções em `commands.rs` e devolve respostas compatíveis
//! com o protocolo de comunicação do frontend.

mod state;
mod commands;

use log::{error, info};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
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
fn build_webview_response(request_id: &str, command_type: &str, result: Value) -> Value {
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

/// Executa um comando WebView2 contra o estado compartilhado e
/// devolve o Value bruto (CommandResponse serializado) de commands.rs.
///
/// Todo o acesso a filesystem e à engine acontece fora da thread de áudio:
/// este handler roda na thread de mensagens Win32/UI, nunca na thread
/// de processamento DSP/MIDI.
fn execute_command(
    app_state: &Arc<Mutex<state::AppState>>,
    command_type: &str,
    params: Value,
) -> Value {
    let result = match command_type {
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
            let state = app_state.lock().unwrap();
            commands::nexus_load_instrument_by_path(&state, params)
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
    };
    // O MutexGuard é descartado aqui, antes de enviar a resposta.
    result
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

                                        // Executar comando (state é liberado antes do post)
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
