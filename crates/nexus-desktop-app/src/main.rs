//! Entry point para o NEXUS Sampler Desktop Application (.exe).
//!
//! Inicializa o aplicativo standalone com interface egui e backend CPAL.

use nexus_desktop_app::DesktopApp;
use eframe::NativeOptions;

fn main() -> eframe::Result {
    let options = NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("NEXUS Sampler")
            .with_inner_size([1200.0, 800.0])
            .with_min_inner_size([800.0, 600.0]),
        ..Default::default()
    };

    eframe::run_native(
        "NEXUS Sampler",
        options,
        Box::new(|_cc| Ok(Box::new(DesktopApp::new()))),
    )
}
