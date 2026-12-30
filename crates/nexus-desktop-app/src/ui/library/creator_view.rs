//! Creator view for the BIBLIOTECA tab.

use crate::ui::library::models::Creator;
use crate::ui::theme::Theme;
use egui::Ui;

/// View showing a creator's libraries.
pub struct CreatorView {
    pub creator: Option<Creator>,
}

impl Default for CreatorView {
    fn default() -> Self {
        Self::new()
    }
}

impl CreatorView {
    pub fn new() -> Self {
        Self { creator: None }
    }

    pub fn set_creator(&mut self, creator: Creator) {
        self.creator = Some(creator);
    }

    pub fn show(&self, ui: &mut Ui, theme: &Theme) {
        ui.heading(egui::RichText::new("Criador").color(theme.text_primary));
        ui.separator();

        if let Some(c) = &self.creator {
            ui.label(
                egui::RichText::new(&c.name)
                    .strong()
                    .color(theme.text_primary),
            );
            ui.label(format!("Bibliotecas: {}", c.library_ids.len()));
            if let Some(cover) = &c.cover_path {
                ui.label(format!("Capa: {:?}", cover));
            }
        } else {
            ui.label(egui::RichText::new("Nenhum criador selecionado").color(theme.text_secondary));
        }
    }
}
