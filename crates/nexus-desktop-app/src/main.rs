//! Entry point para o NEXUS Sampler Standalone (Tauri + Svelte frontend).
//!
//! Inicializa o aplicativo standalone com interface Svelte hospedada pelo Tauri
//! (WebView2 no Windows). O egui continua disponível como fallback, mas não é
//! mais a interface padrão do Standalone.
//!
//! Comandos Tauri expõem os serviços Rust existentes (LibraryManager,
//! InstrumentLoaderService, etc.) para o frontend Svelte.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use nexus_desktop_app::AppState;
use tauri::Manager;

fn main() {
    tauri::Builder::default()
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            crate::commands::list_libraries,
            crate::commands::get_library,
            crate::commands::list_instruments,
            crate::commands::get_instrument,
            crate::commands::load_instrument,
            crate::commands::add_library_directory,
            crate::commands::remove_library,
            crate::commands::rescan_library,
            crate::commands::search_instruments,
            crate::commands::get_cover_url,
            crate::commands::refresh_covers,
        ])
        .setup(|app| {
            let window = tauri::WindowBuilder::new(
                app,
                "main",
                tauri::WindowUrl::App("index.html".into()),
            )
            .title("NEXUS Sampler")
            .inner_size(1280.0, 720.0)
            .min_inner_size(960.0, 540.0)
            .resizable(true)
            .build()?;

            window.set_focus()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
