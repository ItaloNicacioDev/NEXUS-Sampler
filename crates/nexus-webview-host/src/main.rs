//! nexus_webview_host — main.rs
//!
//! Host WebView2 nativo para o NEXUS Sampler Standalone.
//!
//! Cria uma janela Win32, hospeda o WebView2 nela, carrega o frontend Svelte
//! (arquivos estáticos de ../frontend/build) e expõe comandos via postMessage
//! para comunicação com o engine Rust.

#![windows_subsystem = "windows"]

use log::{error, info};
use nexus_instrument_engine::InstrumentId;
use serde_json::{json, Value};
use std::path::PathBuf;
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

mod commands;
mod state;

use crate::commands::{
    nexus_add_library_directory, nexus_get_cover_url, nexus_get_instrument, nexus_get_library,
    nexus_list_instruments, nexus_list_libraries, nexus_remove_library, nexus_rescan_library,
    nexus_search_instruments, nexus_load_instrument_by_path, nexus_refresh_covers,
};
use crate::state::AppState;

struct Host {
    hwnd: HWND,
    app_state: Arc<Mutex<AppState>>,
}

impl Host {
    fn new(hwnd: HWND, config_dir: PathBuf) -> Self {
        Self {
            hwnd,
            app_state: Arc::new(Mutex::new(AppState::new(config_dir))),
        }
    }
}

fn main() {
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

                let host = Host::new(hwnd, config_dir.clone());
                let app_state = host.app_state.clone();

                // Inicializar WebView2
                info!("Criando WebView2 host…");
                let result = WebViewHost::builder().create_for_hwnd(
                    hwnd.0 as *mut std::ffi::c_void,
                    move |result| {
                        match result {
                            Ok(webview_host) => {
                                info!("WebView2 host criado com sucesso");

                                // Configurar mapeamento de host virtual para arquivos estáticos
                                let build_dir = std::env::current_dir()
                                    .unwrap_or_default()
                                    .join("../frontend/build");

                                if build_dir.exists() {
                                    let _ = webview_host.webview().set_virtual_host_name_to_folder_mapping(
                                        "nexus.local",
                                        build_dir.to_string_lossy().as_ref(),
                                        windows_webview::HostResourceAccessKind::Allow,
                                    );

                                    let _ = webview_host.webview().navigate("http://nexus.local/index.html");
                                } else {
                                    // Fallback: navegar para HTML embutido se build não existir
                                    error!("Pasta de build não encontrada: {:?}", build_dir);
                                    let _ = webview_host.webview().navigate_to_string(
                                        "<html><body><h1>NEXUS Sampler</h1><p>Frontend não compilado. Execute npm run build no frontend/.</p></body></html>"
                                    );
                                }

                                // Registrar handler de mensagens do frontend (JS -> Rust)
                                let webview = webview_host.webview().clone();
                                let webview_for_handler = webview.clone();
                                let app_state_clone = app_state.clone();
                                let registration = webview_for_handler.on_web_message_received(
                                    move |args| {
                                        let data = args.web_message_as_json();
                                        info!("WS mensagem recebida: {}", data);

                                        // Tentar parsear como comando
                                        if let Ok(msg) = serde_json::from_str::<IncomingMessage>(&data) {
                                            handle_command(&msg, &webview, &app_state_clone);
                                        }

                                        // Echo de volta (opcional, para debug)
                                        let _ = webview.post_web_message_as_json(&data);
                                    },
                                );
                                let _ = webview_host.retain(registration.expect("REASON"));

                                // Redimensionar WebView2 para preencher a janela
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

fn hwnd_client_size(_hwnd: HWND) -> (i32, i32) {
    (1280, 720)
}

#[derive(serde::Deserialize, serde::Serialize, Debug)]
struct IncomingMessage {
    r#type: String,
    #[serde(default)]
    request_id: Option<String>,
    #[serde(flatten)]
    extra: serde_json::Value,
}

fn handle_command(
    msg: &IncomingMessage,
    webview: &windows_webview::WebView,
    app_state: &Arc<Mutex<AppState>>,
) {
    let state = app_state.lock().unwrap();

    let response = match msg.r#type.as_str() {
        "nexus_list_libraries" => {
            let result = nexus_list_libraries(&state);
            serde_json::to_value(&result).unwrap_or(Value::Null)
        }
        "nexus_get_library" => {
            let params = msg.extra.get("params").cloned().unwrap_or(Value::Null);
            let result = nexus_get_library(&state, params);
            serde_json::to_value(&result).unwrap_or(Value::Null)
        }
        "nexus_list_instruments" => {
            let params = msg.extra.get("params").cloned().unwrap_or(Value::Null);
            let result = nexus_list_instruments(&state, params);
            serde_json::to_value(&result).unwrap_or(Value::Null)
        }
        "nexus_get_instrument" => {
            let params = msg.extra.get("params").cloned().unwrap_or(Value::Null);
            let result = nexus_get_instrument(&state, params);
            serde_json::to_value(&result).unwrap_or(Value::Null)
        }
        "nexus_load_instrument_by_path" => {
            let params = msg.extra.get("params").cloned().unwrap_or(Value::Null);
            let result = nexus_load_instrument_by_path(&state, params);
            serde_json::to_value(&result).unwrap_or(Value::Null)
        }
        "nexus_add_library_directory" => {
            let params = msg.extra.get("params").cloned().unwrap_or(Value::Null);
            let result = nexus_add_library_directory(&state, params);
            serde_json::to_value(&result).unwrap_or(Value::Null)
        }
        "nexus_remove_library" => {
            let params = msg.extra.get("params").cloned().unwrap_or(Value::Null);
            let result = nexus_remove_library(&state, params);
            serde_json::to_value(&result).unwrap_or(Value::Null)
        }
        "nexus_rescan_library" => {
            let params = msg.extra.get("params").cloned().unwrap_or(Value::Null);
            let result = nexus_rescan_library(&state, params);
            serde_json::to_value(&result).unwrap_or(Value::Null)
        }
        "nexus_search_instruments" => {
            let params = msg.extra.get("params").cloned().unwrap_or(Value::Null);
            let result = nexus_search_instruments(&state, params);
            serde_json::to_value(&result).unwrap_or(Value::Null)
        }
        "nexus_get_cover_url" => {
            let params = msg.extra.get("params").cloned().unwrap_or(Value::Null);
            let result = nexus_get_cover_url(&state, params);
            serde_json::to_value(&result).unwrap_or(Value::Null)
        }
        "nexus_refresh_covers" => {
            let result = nexus_refresh_covers(&state);
            serde_json::to_value(&result).unwrap_or(Value::Null)
        }
        _ => {
            json!({"ok": false, "error": format!("Comando desconhecido: {}", msg.r#type)})
        }
    };

    drop(state);

    // Enviar resposta de volta para o JS
    let _ = webview.post_web_message_as_json(&response.to_string());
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
