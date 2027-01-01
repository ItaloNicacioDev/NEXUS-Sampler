//! nexus-webview-host — Host WebView2 para NEXUS Sampler Standalone.
//!
//! Fornece a função `run()` que inicia o aplicativo Standalone com
//! WebView2 hospedando o frontend Svelte.

use log::{error, info};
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

/// Estado compartilhado do aplicativo Standalone.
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

#[derive(Debug, Clone, Default)]
pub struct LibraryManager {
    pub libraries: Vec<Library>,
}

#[derive(Debug, Clone)]
pub struct Library {
    pub id: String,
    pub name: String,
    pub cover_path: Option<std::path::PathBuf>,
    pub instrument_ids: Vec<String>,
}

impl LibraryManager {
    pub fn new() -> Self {
        Self { libraries: Vec::new() }
    }

    pub fn add_library_folder(&mut self, path: &str) {
        self.libraries.push(Library {
            id: path.to_string(),
            name: path.to_string(),
            cover_path: None,
            instrument_ids: Vec::new(),
        });
    }

    pub fn remove_library_folder(&mut self, path: &str) {
        self.libraries.retain(|l| l.id != path);
    }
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
                                        let data = args.web_message_as_json();
                                        info!("WS mensagem recebida: {}", data);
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
