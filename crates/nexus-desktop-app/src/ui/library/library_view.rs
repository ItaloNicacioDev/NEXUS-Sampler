//! Library view for the BIBLIOTECA tab.

use crate::ui::library::models::Library;
use crate::ui::theme::Theme;
use egui::Ui;

/// View showing a library's details and categories.
pub struct LibraryView {
    pub library: Option<Library>,
}

impl Default for LibraryView {
    fn default() -> Self {
        Self::new()
    }
}

impl LibraryView {
    pub fn new() -> Self {
        Self { library: None }
    }

    pub fn set_library(&mut self, library: Library) {
        self.library = Some(library);
    }

    pub fn show(&self, ui: &mut Ui, theme: &Theme) {
        ui.heading(egui::RichText::new("Biblioteca").color(theme.text_primary));
        ui.separator();

        if let Some(l) = &self.library {
            ui.label(
                egui::RichText::new(&l.name)
                    .strong()
                    .color(theme.text_primary),
            );
            if let Some(desc) = &l.description {
                ui.label(desc);
            }
            ui.label(format!("Instrumentos: {}", l.instrument_ids.len()));
            ui.label(format!("Categorias: {}", l.category_ids.len()));
            if let Some(cover) = &l.cover_path {
                ui.label(format!("Capa: {:?}", cover));
            }
        } else {
            ui.label(
                egui::RichText::new("Nenhuma biblioteca selecionada").color(theme.text_secondary),
            );
        }
    }
}
