//! Library view for the BIBLIOTECA tab.
//!
//! Shows library details with cover art fallback, description, instrument count,
//! and categories.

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
        ui.heading(
            egui::RichText::new("Biblioteca")
                .strong()
                .color(theme.text_primary),
        );
        ui.separator();

        if let Some(l) = &self.library {
            // Cover art area with fallback
            egui::Frame::none()
                .fill(theme.bg_surface)
                .stroke(theme.border_stroke())
                .inner_margin(16.0)
                .show(ui, |ui| {
                    if let Some(cover) = &l.cover_path {
                        ui.label(
                            egui::RichText::new(format!("Capa: {:?}", cover))
                                .color(theme.text_secondary)
                                .small(),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new("Sem capa disponível")
                                .color(theme.text_disabled)
                                .small(),
                        );
                    }
                });

            ui.add_space(8.0);

            ui.label(
                egui::RichText::new(&l.name)
                    .strong()
                    .size(20.0)
                    .color(theme.text_primary),
            );

            if let Some(desc) = &l.description {
                ui.label(egui::RichText::new(desc).color(theme.text_secondary));
                ui.add_space(4.0);
            }

            ui.label(format!("Criador ID: {}", l.creator_id));
            ui.label(format!("Instrumentos: {}", l.instrument_ids.len()));
            ui.label(format!("Categorias: {}", l.category_ids.len()));
        } else {
            ui.label(
                egui::RichText::new("Nenhuma biblioteca selecionada").color(theme.text_secondary),
            );
        }
    }
}
