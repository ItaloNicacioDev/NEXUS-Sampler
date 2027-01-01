//! Entry point para o NEXUS Sampler Standalone (WebView2 + Svelte frontend).
//!
//! Inicializa o aplicativo standalone com interface Svelte hospedada pelo
//! WebView2 (via nexus-webview-host). O egui continua disponível como
//! fallback, mas não é mais a interface padrão do Standalone.

fn main() {
    nexus_webview_host::run();
}
