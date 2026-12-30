//! Category view for the BIBLIOTECA tab.

use crate::ui::library::models::Category;
use crate::ui::theme::Theme;
use egui::Ui;

/// View showing a category's instruments.
pub struct CategoryView {
    pub category: Option<Category>,
}

impl Default for CategoryView {
    fn default() -> Self {
        Self::new()
    }
}

impl CategoryView {
    pub fn new() -> Self {
        Self { category: None }
    }

    pub fn set_category(&mut self, category: Category) {
        self.category = Some(category);
    }

    pub fn show(&self, ui: &mut Ui, theme: &Theme) {
        ui.heading(egui::RichText::new("Categoria").color(theme.text_primary));
        ui.separator();

        if let Some(c) = &self.category {
            ui.label(
                egui::RichText::new(&c.name)
                    .strong()
                    .color(theme.text_primary),
            );
            ui.label(format!("Instrumentos: {}", c.instrument_ids.len()));
        } else {
            ui.label(
                egui::RichText::new("Nenhuma categoria selecionada").color(theme.text_secondary),
            );
        }
    }
}
