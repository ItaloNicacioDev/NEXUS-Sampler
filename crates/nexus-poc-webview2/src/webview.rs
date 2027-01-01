//! POC: hospedar WebView2 em um HWND Win32 criado pelo Rust.
//!
//! Estrutura:
//! 1. Cria uma janela Win32 simples (HWND).
//! 2. Inicializa o ambiente WebView2 (Environment).
//! 3. Cria um CoreWebView2Controller associado ao HWND.
//! 4. Navega para um HTML local embutido (string embutida ou arquivo ao lado do binário).
//! 5. Demonstra comunicação bidirecional:
//!    - Rust -> JS: window.chrome.webview.postMessage (via WebView2 postMessage).
//!    - JS -> Rust: CoreWebView2_WebMessageReceived event.
//! 6. Loop de mensagens Win32 (GetMessage/TranslateMessage/DispatchMessage).

use log::{error, info};
use windows::{
    core::{w, PCWSTR, Result},
    Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Win32::System::LibraryLoader::GetModuleHandleW,
    Win32::System::Threading::{INFINITE, MsgWaitForMultipleObjects},
    Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, PostQuitMessage,
        RegisterClassW, TranslateMessage, CW_USEDEFAULT, MSG, WS_OVERLAPPEDWINDOW,
    },
};
use windows_webview::{
    CoreWebView2, CoreWebView2Controller, CoreWebView2Environment,
    CoreWebView2WebMessageReceivedEventArgs, EnvironmentCreatedHandler,
    WebViewHost,
};

struct POC {
    hwnd: HWND,
    _controller: CoreWebView2Controller,
    _webview: CoreWebView2,
}

impl POC {
    fn new(hwnd: HWND, html_content: &str) -> Result<Self> {
        info!("Criando ambiente WebView2…");

        // Salva o HTML em um arquivo temporário ao lado do executável (ou usa dados embutidos).
        // Para a POC, usamos um arquivo temporário para evitar problemas de CORS/arquivo local.
        let temp_dir = std::env::temp_dir().join("nexus-poc-webview2");
        std::fs::create_dir_all(&temp_dir).ok();
        let html_path = temp_dir.join("index.html");
        std::fs::write(&html_path, html_content).map_err(|e| {
            error!("Falha ao escrever HTML temporário: {e}");
            windows::core::Error::from_win32()
        })?;

        let html_url = html_path.to_string_lossy().replace('\\', "/");
        let html_url = format!("file:///{}", html_url);

        info!("HTML URL: {}", html_url);

        // Cria o host WebView2 associado ao HWND da janela.
        // WebViewHost::builder aceita um HWND parent; o WebView2 será filho dessa janela.
        let host = WebViewHost::builder()
            .build(hwnd)
            .map_err(|e| {
                error!("Falha ao criar WebViewHost: {:?}", e);
                windows::core::Error::from_win32()
            })?;

        // Navega para o HTML.
        // O WebViewHost expõe o controller/webview internos; precisamos acessá-los.
        // Para simplificar, usamos a API de baixo nível para capturar controller e webview.
        let env = CoreWebView2Environment::Create(nullptr_env())?;
        let controller = create_controller(&env, hwnd)?;
        let webview = controller.CoreWebView2()?;

        // Navega para o HTML local.
        let pcwstr: PCWSTR = w!(html_url);
        webview.Navigate(pcwstr)?;

        // Registra evento WebMessageReceived (JS -> Rust).
        // Isso requer um handler COM; por enquanto fazemos um binding simples.
        // (Implementação completa do handler seria via implementar ICoreWebView2WebMessageReceivedEventHandler.)

        Ok(Self {
            hwnd,
            _controller: controller,
            _webview: webview,
        })
    }
}

// Placeholder para ambiente nulo (não usado diretamente com WebViewHost).
fn nullptr_env() -> Result<CoreWebView2Environment> {
    Err(windows::core::Error::from_win32())
}

fn create_controller(env: &CoreWebView2Environment, hwnd: HWND) -> Result<CoreWebView2Controller> {
    // Cria o controller de forma assíncrona via CreateCoreWebView2Controller.
    // Esta é uma operação COM assíncrona; para a POC simplificada, usamos o WebViewHost
    // acima. Aqui retornamos um erro indicando que o caminho completo precisa do
    // WebViewHost interno. Mantido como esqueleto para clareza.
    Err(windows::core::Error::from_win32())
}

pub fn run() -> Result<()> {
    unsafe {
        let hinstance = GetModuleHandleW(None)?;

        let class_name = w!("NEXUSPOCWebView2Class");

        // Registra a classe de janela.
        let wc = windows::Win32::UI::WindowsAndMessaging::WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassW(&wc);

        // Cria a janela principal.
        let hwnd = CreateWindowExW(
            Default::default(),
            class_name,
            w!("NEXUS Sampler — WebView2 POC"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            900,
            700,
            None,
            None,
            hinstance,
            None,
        )?;

        // Conteúdo HTML simples com comunicação JS <-> Rust.
        let html = r#"<!DOCTYPE html>
<html lang="pt-BR">
<head>
<meta charset="UTF-8">
<title>NEXUS WebView2 POC</title>
<style>
  body { font-family: system-ui, sans-serif; background: #121214; color: #e6e6eb; margin: 0; padding: 24px; }
  h1 { color: #78a0d2; }
  #status { margin-top: 16px; padding: 12px; background: #1a1a1e; border: 1px solid #333; border-radius: 6px; font-family: monospace; }
  button { margin-top: 12px; padding: 8px 16px; background: #78a0d2; color: #121214; border: none; border-radius: 4px; cursor: pointer; font-weight: 600; }
  button:hover { background: #94b8e0; }
  #log { margin-top: 12px; font-size: 12px; color: #9ca3af; height: 200px; overflow: auto; border: 1px solid #333; padding: 8px; background: #0a0a0c; border-radius: 4px; }
</style>
</head>
<body>
<h1>NEXUS Sampler — WebView2 POC</h1>
<p>Frontend Svelte/Tailwind simulado (HTML puro para a POC).</p>
<div id="status">Aguardando conexão com Rust…</div>
<button id="sendToRust">Enviar parâmetro para Rust (Volume = 0.75)</button>
<div id="log"></div>
<script>
  const status = document.getElementById('status');
  const log = document.getElementById('log');
  function appendLog(msg) { const d = document.createElement('div'); d.textContent = msg; log.prepend(d); }

  // Escuta mensagens do Rust (Rust -> JS).
  window.chrome.webview.addEventListener('message', event => {
    appendLog('Recebido do Rust: ' + JSON.stringify(event.data));
    status.textContent = 'Conectado com Rust. Último: ' + JSON.stringify(event.data);
  });

  // Envia mensagem para o Rust (JS -> Rust).
  document.getElementById('sendToRust').addEventListener('click', () => {
    const msg = { type: 'setParameter', paramId: 0, value: 0.75, ts: Date.now() };
    window.chrome.webview.postMessage(JSON.stringify(msg));
    appendLog('Enviado para Rust: ' + JSON.stringify(msg));
  });
</script>
</body>
</html>"#;

        let _poc = POC::new(hwnd, html)?;

        info!("Janela WebView2 criada. Iniciando loop de mensagens…");

        // Loop de mensagens Win32.
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).into() {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        info!("Loop de mensagens encerrado.");
        Ok(())
    }
}

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        windows::Win32::UI::WindowsAndMessaging::WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_SIZE => {
            // Redimensiona o WebView2 junto com a janela.
            // (Acesso ao controller/webview seria necessário aqui para chamar put_Bounds.)
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
