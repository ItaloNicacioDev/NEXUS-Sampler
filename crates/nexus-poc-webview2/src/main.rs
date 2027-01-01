//! POC: hospedar WebView2 em Rust (janela Win32 própria via WebViewWindow).
//!
//! Valida que WebView2 roda, carrega HTML local e comunica bidirecionalmente
//! Rust <-> JS. Este crate é ISOLADO — não modifica o VST3 nem o desktop app.

use log::{error, info};
use windows_webview::WebViewWindow;

fn main() {
    env_logger::init();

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

  // Rust -> JS: window.chrome.webview.postMessage dispara este evento.
  window.chrome.webview.addEventListener('message', event => {
    appendLog('Recebido do Rust: ' + JSON.stringify(event.data));
    status.textContent = 'Conectado com Rust. Último: ' + JSON.stringify(event.data);
  });

  // JS -> Rust: window.chrome.webview.postMessage(JSON) enviado para o host.
  document.getElementById('sendToRust').addEventListener('click', () => {
    const msg = { type: 'setParameter', paramId: 0, value: 0.75, ts: Date.now() };
    window.chrome.webview.postMessage(JSON.stringify(msg));
    appendLog('Enviado para Rust: ' + JSON.stringify(msg));
  });
</script>
</body>
</html>"#;

    let result = WebViewWindow::new("NEXUS Sampler — WebView2 POC")
        .size(900, 700)
        .run(move |host| -> Result<(), windows_webview::Error> {
            info!("WebView2 host criado. Navegando para HTML embutido…");

            // Navega para HTML embutido (sem arquivo temporário).
            if let Err(e) = host.webview().navigate_to_string(html) {
                error!("Falha ao navegar para HTML: {:?}", e);
                return Err(e);
            }

            // Comunicação JS -> Rust: quando a página chama postMessage.
            let registration = host.webview().on_web_message_received(move |args| {
                // args: WebMessageReceivedArgs — obter dados como string.
                let data = match args.try_get_data_as_string() {
                    Ok(Some(s)) => s,
                    Ok(None) => "<vazio>".to_string(),
                    Err(e) => {
                        error!("Falha ao ler mensagem do JS: {:?}", e);
                        return;
                    }
                };
                info!("Mensagem recebida do JS: {}", data);

                // Echo de volta para o JS (Rust -> JS).
                if let Err(e) = host.webview().post_web_message_as_json(&data) {
                    error!("Falha ao enviar resposta para JS: {:?}", e);
                }
            });
            host.retain(registration);

            Ok(())
        })?;

    if let Err(e) = result {
        error!("POC WebView2 falhou: {:?}", e);
        std::process::exit(1);
    }
    info!("POC WebView2 encerrado com sucesso.");
}
