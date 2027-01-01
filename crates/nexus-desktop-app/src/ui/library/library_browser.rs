//! Library browser component.
//!
//! Hierarchical navigation: Creator → Library → Category → Instrument.

use crate::ui::library::models::{LibraryBrowserState, LibraryCollection};
use crate::ui::theme::Theme;
use egui::Ui;

/// Hierarchical library browser.
pub struct LibraryBrowser {
    pub state: LibraryBrowserState,
    pub collection: LibraryCollection,
    /// Instrumento selecionado no nível de instrumentos.
    pub selected_instrument: Option<String>,
}

impl Default for LibraryBrowser {
    fn default() -> Self {
        Self::new()
    }
}

impl LibraryBrowser {
    pub fn new() -> Self {
        Self {
            state: LibraryBrowserState::Creators,
            collection: LibraryCollection::new(),
            selected_instrument: None,
        }
    }

    /// Render the browser.
    pub fn show(&mut self, ui: &mut Ui, theme: &Theme) {
        ui.heading(egui::RichText::new("BIBLIOTECA").color(theme.text_primary));
        ui.separator();

        let state = self.state.clone();
        match state {
            LibraryBrowserState::Creators => self.show_creators(ui, theme),
            LibraryBrowserState::Library(creator_id) => self.show_libraries(ui, theme, &creator_id),
            LibraryBrowserState::Category(creator_id, library_id) => {
                self.show_categories(ui, theme, &creator_id, &library_id)
            }
            LibraryBrowserState::Instrument(creator_id, library_id, category_id) => {
                self.show_instruments(ui, theme, &creator_id, &library_id, &category_id)
            }
        }

        // Breadcrumb navigation
        ui.separator();
        self.show_breadcrumb(ui, theme);
    }

    fn show_creators(&mut self, ui: &mut Ui, theme: &Theme) {
        ui.label(
            egui::RichText::new("Criadores")
                .strong()
                .color(theme.text_primary),
        );
        for creator in self.collection.creators_sorted() {
            if ui.button(&creator.name).clicked() {
                self.state = LibraryBrowserState::Library(creator.id.clone());
            }
        }
        if self.collection.creators.is_empty() {
            ui.label(egui::RichText::new("Nenhum criador cadastrado").color(theme.text_secondary));
        }
    }

    fn show_libraries(&mut self, ui: &mut Ui, theme: &Theme, creator_id: &str) {
        ui.label(
            egui::RichText::new("Bibliotecas")
                .strong()
                .color(theme.text_primary),
        );
        if ui.button("← Criadores").clicked() {
            self.state = LibraryBrowserState::Creators;
        }
        let libraries = self.collection.libraries_for_creator(creator_id);
        let is_empty = libraries.is_empty();
        for lib in libraries {
            if ui.button(&lib.name).clicked() {
                // Abre a visualização de instrumentos da biblioteca.
                self.state = LibraryBrowserState::Category(creator_id.to_string(), lib.id.clone());
            }
        }
        if is_empty {
            ui.label(egui::RichText::new("Nenhuma biblioteca").color(theme.text_secondary));
        }
    }

    fn show_categories(&mut self, ui: &mut Ui, theme: &Theme, creator_id: &str, library_id: &str) {
        ui.label(
            egui::RichText::new("Categorias")
                .strong()
                .color(theme.text_primary),
        );
        let categories = self.collection.categories_for_library(library_id);
        let is_empty = categories.is_empty();
        for cat in categories {
            if ui.button(&cat.name).clicked() {
                self.state = LibraryBrowserState::Instrument(
                    creator_id.to_string(),
                    library_id.to_string(),
                    cat.id.clone(),
                );
            }
        }
        if is_empty {
            ui.label(egui::RichText::new("Nenhuma categoria").color(theme.text_secondary));
        }
    }

    fn show_instruments(
        &mut self,
        ui: &mut Ui,
        theme: &Theme,
        _creator_id: &str,
        _library_id: &str,
        category_id: &str,
    ) {
        ui.label(
            egui::RichText::new("Instrumentos")
                .strong()
                .color(theme.text_primary),
        );
        let instruments = self.collection.instruments_for_category(category_id);
        let is_empty = instruments.is_empty();
        for inst in instruments {
            let is_selected = self.selected_instrument.as_ref() == Some(&inst.id);
            if ui
                .selectable_label(is_selected, format!("{} ({})", inst.name, inst.format))
                .clicked()
            {
                self.selected_instrument = Some(inst.id.clone());
            }
        }
        if is_empty {
            ui.label(egui::RichText::new("Nenhum instrumento").color(theme.text_secondary));
        }
    }

    fn show_breadcrumb(&self, ui: &mut Ui, theme: &Theme) {
        match &self.state {
            LibraryBrowserState::Creators => {
                ui.label(egui::RichText::new("Criadores").color(theme.text_secondary));
            }
            LibraryBrowserState::Library(creator_id) => {
                if let Some(c) = self
                    .collection
                    .creators
                    .iter()
                    .find(|c| c.id == *creator_id)
                {
                    ui.label(format!("{} > {}", c.name, "Bibliotecas"));
                }
            }
            LibraryBrowserState::Category(creator_id, library_id) => {
                let creator = self
                    .collection
                    .creators
                    .iter()
                    .find(|c| c.id == *creator_id);
                let library = self
                    .collection
                    .libraries
                    .iter()
                    .find(|l| l.id == *library_id);
                match (creator, library) {
                    (Some(c), Some(l)) => {
                        ui.label(format!("{} > {} > {}", c.name, l.name, "Categorias"));
                    }
                    _ => {}
                }
            }
            LibraryBrowserState::Instrument(creator_id, library_id, category_id) => {
                let creator = self
                    .collection
                    .creators
                    .iter()
                    .find(|c| c.id == *creator_id);
                let library = self
                    .collection
                    .libraries
                    .iter()
                    .find(|l| l.id == *library_id);
                let category = self
                    .collection
                    .categories
                    .iter()
                    .find(|c| c.id == *category_id);
                match (creator, library, category) {
                    (Some(c), Some(l), Some(cat)) => {
                        ui.label(format!(
                            "{} > {} > {} > {}",
                            c.name, l.name, cat.name, "Instrumentos"
                        ));
                    }
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_browser_default() {
        let browser = LibraryBrowser::new();
        assert!(matches!(browser.state, LibraryBrowserState::Creators));
        assert!(browser.collection.creators.is_empty());
    }
}
