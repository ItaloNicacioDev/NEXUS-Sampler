//! Library management dialog.
//!
//! Add directories, detect instruments, register creators/covers,
//! edit metadata, reindex, remove libraries.

use crate::ui::library::models::LibraryCollection;
use crate::ui::theme::Theme;
use egui::Context;

/// Dialog for managing libraries.
pub struct ManageDialog {
    pub open: bool,
    pub new_dir_path: String,
    pub collection: LibraryCollection,
}

impl Default for ManageDialog {
    fn default() -> Self {
        Self::new()
    }
}

impl ManageDialog {
    pub fn new() -> Self {
        Self {
            open: false,
            new_dir_path: String::new(),
            collection: LibraryCollection::new(),
        }
    }

    pub fn show(&mut self, ctx: &Context, theme: &Theme) {
        if !self.open {
            return;
        }

        egui::Window::new("Gerenciar Bibliotecas").show(ctx, |ui| {
            ui.label(
                egui::RichText::new("Adicionar Diretório")
                    .strong()
                    .color(theme.text_primary),
            );
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut self.new_dir_path);
                if ui.button("Procurar...").clicked() {
                    // File dialog would be opened here
                }
                if ui.button("Adicionar").clicked() {
                    if !self.new_dir_path.is_empty() {
                        let path = std::path::PathBuf::from(&self.new_dir_path);
                        let mut lm = crate::ui::services::library_manager::LibraryManager::new();
                        lm.add_library_dir(path.clone());
                        self.collection = lm.collection;
                        self.new_dir_path.clear();
                    }
                }
            });

            ui.separator();
            ui.label(
                egui::RichText::new("Bibliotecas Cadastradas")
                    .strong()
                    .color(theme.text_primary),
            );
            for lib in &self.collection.libraries {
                ui.label(format!("{} ({})", lib.name, lib.instrument_ids.len()));
            }

            if ui.button("Reindexar").clicked() {
                // Re-scan all directories
            }
            if ui.button("Fechar").clicked() {
                self.open = false;
            }
        });
    }
}
