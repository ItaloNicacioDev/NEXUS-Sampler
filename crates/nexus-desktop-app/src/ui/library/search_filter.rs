//! Search and filter controls for the BIBLIOTECA tab.
//!
//! Instant search by instrument name, creator, library, category, and format.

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
        // Search bar
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("🔍 Buscar:").color(theme.text_secondary));
            let response = ui.text_edit_singleline(&mut self.query);
            if response.changed() {
                // Search triggered on text change
            }
            if !self.query.is_empty() {
                if ui.button("×").clicked() {
                    self.query.clear();
                }
            }
        });

        ui.add_space(8.0);
        ui.separator();
        ui.add_space(4.0);

        // Filters
        ui.label(
            egui::RichText::new("Filtros:")
                .strong()
                .color(theme.text_primary),
        );

        egui::Grid::new("filter_grid")
            .num_columns(2)
            .spacing([16.0, 6.0])
            .show(ui, |ui| {
                ui.label("Criador:");
                ui.text_edit_singleline(&mut self.filter_creator);
                if !self.filter_creator.is_empty() {
                    if ui.button("×").clicked() {
                        self.filter_creator.clear();
                    }
                }
                ui.end_row();

                ui.label("Biblioteca:");
                ui.text_edit_singleline(&mut self.filter_library);
                if !self.filter_library.is_empty() {
                    if ui.button("×").clicked() {
                        self.filter_library.clear();
                    }
                }
                ui.end_row();

                ui.label("Categoria:");
                ui.text_edit_singleline(&mut self.filter_category);
                if !self.filter_category.is_empty() {
                    if ui.button("×").clicked() {
                        self.filter_category.clear();
                    }
                }
                ui.end_row();

                ui.label("Formato:");
                ui.text_edit_singleline(&mut self.filter_format);
                if !self.filter_format.is_empty() {
                    if ui.button("×").clicked() {
                        self.filter_format.clear();
                    }
                }
                ui.end_row();
            });

        // Clear all filters
        let any_filter = !self.query.is_empty()
            || !self.filter_creator.is_empty()
            || !self.filter_library.is_empty()
            || !self.filter_format.is_empty()
            || !self.filter_category.is_empty();

        if any_filter {
            ui.add_space(4.0);
            if ui.button("Limpar todos os filtros").clicked() {
                self.query.clear();
                self.filter_creator.clear();
                self.filter_library.clear();
                self.filter_format.clear();
                self.filter_category.clear();
            }
        }
    }

    /// Check if an instrument matches the current filters.
    pub fn matches(
        &self,
        name: &str,
        creator: &str,
        library: &str,
        category: &str,
        format: &str,
    ) -> bool {
        let name_match =
            self.query.is_empty() || name.to_lowercase().contains(&self.query.to_lowercase());
        let creator_match = self.filter_creator.is_empty()
            || creator
                .to_lowercase()
                .contains(&self.filter_creator.to_lowercase());
        let library_match = self.filter_library.is_empty()
            || library
                .to_lowercase()
                .contains(&self.filter_library.to_lowercase());
        let category_match = self.filter_category.is_empty()
            || category
                .to_lowercase()
                .contains(&self.filter_category.to_lowercase());
        let format_match = self.filter_format.is_empty()
            || format
                .to_lowercase()
                .contains(&self.filter_format.to_lowercase());

        name_match && creator_match && library_match && category_match && format_match
    }

    /// Check if any filter is active.
    pub fn has_filters(&self) -> bool {
        !self.query.is_empty()
            || !self.filter_creator.is_empty()
            || !self.filter_library.is_empty()
            || !self.filter_format.is_empty()
            || !self.filter_category.is_empty()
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
        assert!(!sf.has_filters());
    }

    #[test]
    fn search_filter_matches() {
        let mut sf = SearchFilter::new();
        assert!(sf.matches("Piano", "NEXUS", "NEXUS Lib", "Piano", "Wav"));

        sf.query = "piano".to_string();
        assert!(sf.matches("Test Piano", "NEXUS", "NEXUS Lib", "Piano", "Wav"));
        assert!(!sf.matches("Guitar", "NEXUS", "NEXUS Lib", "Strings", "Wav"));

        sf.filter_creator = "nexus".to_string();
        assert!(sf.matches("Piano", "NEXUS Library", "NEXUS Lib", "Piano", "Wav"));
        assert!(!sf.matches("Piano", "EastWest", "Hollywood", "Piano", "Wav"));
    }

    #[test]
    fn search_filter_has_filters() {
        let mut sf = SearchFilter::new();
        assert!(!sf.has_filters());
        sf.query = "test".to_string();
        assert!(sf.has_filters());
        sf.query.clear();
        sf.filter_format = "SFZ".to_string();
        assert!(sf.has_filters());
    }
}
