//! Módulo de hospedagem WebView2 para o editor VST3 do NEXUS Sampler.
//!
//! Este módulo é responsável por hospedar o frontend Svelte compartilhado
//! dentro do editor do plugin VST3, usando o WebView2 (Microsoft Edge) em um
//! HWND filha recebido do host DAW via `IPlugView::onPlatformMessage`.
//!
//! É uma camada ADICIONAL ao editor egui existente — o egui é preservado
//! intacto como fallback. A ativação do WebView2 é feita por meio deste
//! módulo, sem modificar a renderização egui atual.
//!
//! Nota de ambiente: a execução renderizada requer o WebView2 Runtime
//! instalado no Windows. A compilação não depende do runtime.

use log::{error, info};
use std::sync::{Arc, Mutex, OnceLock};
use windows_webview::WebViewHost;

/// Estado do host WebView2, compartilhado entre o editor VST3 e o loop de
/// mensagens do WebView2. Usa `OnceLock` para inicialização única e `Mutex`
/// para acesso seguro de múltiplas threads (UI thread do plugin e callbacks
/// assíncronos do WebView2).
#[derive(Default)]
pub struct WebView2HostState {
    host: OnceLock<Arc<Mutex<Option<WebViewHost>>>>,
}

impl WebView2HostState {
    pub fn new() -> Self {
        Self {
            host: OnceLock::new(),
        }
    }

    /// Inicializa o WebView2 associado a um HWND parent (fornecido pelo host DAW).
    /// `parent` é o ponteiro opaco do HWND (tipo `*mut c_void` da API WebView2).
    /// Chamado quando `onPlatformMessage` entrega o HWND da janela do editor.
    pub fn init(&self, parent: *mut std::ffi::c_void) -> Result<(), Box<dyn std::error::Error>> {
        let host_cell = Arc::new(Mutex::new(None::<WebViewHost>));
        let host_cell_clone = host_cell.clone();

        // `create_for_hwnd` é assíncrono: o callback roda quando o ambiente
        // WebView2 e o controller estão prontos. A thread deve ser COM STA e
        // o loop de mensagens da janela parent deve continuar rodando.
        WebViewHost::builder().create_for_hwnd(parent, move |result| {
            match result {
                Ok(host) => {
                    info!("WebView2 host criado com sucesso para HWND pai {:?}", parent);
                    // Navega para o frontend Svelte (arquivos estáticos).
                    // No Standalone/Tauri isso seria um URL local; no VST3 usamos
                    // uma página embutida ou servida ao lado da DLL.
                    let _ = host.webview().navigate_to_string(
                        r#"<!DOCTYPE html><html><body><h1>NEXUS WebView2 (VST3)</h1><p>Frontend Svelte carregando…</p></body></html>"#,
                    );

                    // Registra comunicação JS -> Rust.
                    let webview = host.webview().clone();
                    let webview_for_handler = webview.clone();
                    let registration = webview.on_web_message_received(move |args| {
                        let data = args.web_message_as_json();
                        info!("VST3 WebView2 recebeu do JS: {}", data);
                        let _ = webview_for_handler.post_web_message_as_json(&data);
                    });
                    if let Ok(reg) = registration {
                        host.retain(reg);
                    }

                    *host_cell_clone.lock().unwrap() = Some(host);
                }
                Err(e) => {
                    error!("Falha ao criar WebView2 host para VST3: {:?}", e);
                }
            }
        }).map_err(|e| format!("Falha ao iniciar create_for_hwnd: {e}"))?;

        self.host
            .set(host_cell)
            .map_err(|_| "WebView2HostState já inicializado")?;
        Ok(())
    }

    /// Redimensiona o WebView2 para preencher a área do editor.
    /// Chamado quando o host DAW redimensiona o editor (`onSize`).
    pub fn resize(&self, width: u32, height: u32) -> Result<(), Box<dyn std::error::Error>> {
        let host = self.host.get().ok_or("WebView2 não inicializado")?;
        let host_guard = host.lock().unwrap();
        if let Some(host) = host_guard.as_ref() {
            host.controller()
                .set_bounds(0, 0, width as i32, height as i32)
                .map_err(|e| format!("Falha ao redimensionar WebView2: {e}"))?;
        }
        Ok(())
    }

    /// Envia uma mensagem JSON do Rust para o frontend JS (Rust -> JS).
    pub fn post_message(&self, json: &str) -> Result<(), Box<dyn std::error::Error>> {
        let host = self.host.get().ok_or("WebView2 não inicializado")?;
        let host_guard = host.lock().unwrap();
        if let Some(host) = host_guard.as_ref() {
            host.webview()
                .post_web_message_as_json(json)
                .map_err(|e| format!("Falha ao postar mensagem para JS: {e}"))?;
        }
        Ok(())
    }

    pub fn is_initialized(&self) -> bool {
        self.host.get().is_some()
    }
}

impl Drop for WebView2HostState {
    fn drop(&mut self) {
        if let Some(host) = self.host.get() {
            if let Ok(guard) = host.lock() {
                if let Some(h) = guard.as_ref() {
                    let _ = h.close();
                }
            }
        }
    }
}
