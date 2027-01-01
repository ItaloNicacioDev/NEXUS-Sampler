//! Entry point para o NEXUS Sampler Standalone (Tauri + Svelte frontend).
//!
//! Delega toda a inicialização para `nexus_desktop_app::run()`.

fn main() {
    nexus_desktop_app::run().expect("error while running tauri application");
}
