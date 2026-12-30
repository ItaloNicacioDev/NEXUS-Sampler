//! Search and filter controls for the BIBLIOTECA tab.

use crate::ui::theme::Theme;
use egui::Ui;

/// Search and filter state.
pub struct SearchFilter {
    pub query: String,
    pub filter_creator: String,
    pub filter_library: String,
    pub filter_format: String,
    pub filter_category: String,
}

impl Default for SearchFilter {
    fn default() -> Self {
        Self::new()
    }
}

impl SearchFilter {
    pub fn new() -> Self {
        Self {
            query: String::new(),
            filter_creator: String::new(),
            filter_library: String::new(),
            filter_format: String::new(),
            filter_category: String::new(),
        }
    }

    pub fn show(&mut self, ui: &mut Ui, theme: &Theme) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Buscar:").color(theme.text_secondary));
            ui.text_edit_singleline(&mut self.query);
        });

        ui.separator();

        egui::Grid::new("filter_grid").show(ui, |ui| {
            ui.label(
                egui::RichText::new("Filtros:")
                    .strong()
                    .color(theme.text_primary),
            );
            ui.end_row();

            ui.label("Criador:");
            ui.text_edit_singleline(&mut self.filter_creator);
            ui.end_row();

            ui.label("Formato:");
            ui.text_edit_singleline(&mut self.filter_format);
            ui.end_row();
        });
    }

    /// Check if an instrument matches the current filters.
    pub fn matches(&self, name: &str, format: &str) -> bool {
        let name_match =
            self.query.is_empty() || name.to_lowercase().contains(&self.query.to_lowercase());
        let format_match = self.filter_format.is_empty() || format == self.filter_format;
        name_match && format_match
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_filter_default() {
        let sf = SearchFilter::new();
        assert!(sf.query.is_empty());
        assert!(sf.filter_creator.is_empty());
    }

    #[test]
    fn search_filter_matches() {
        let mut sf = SearchFilter::new();
        assert!(sf.matches("Piano", "Wav"));
        sf.query = "piano".to_string();
        assert!(sf.matches("Test Piano", "Wav"));
        assert!(!sf.matches("Guitar", "Wav"));
    }
}
