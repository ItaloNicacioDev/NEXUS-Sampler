//! Favorites and recents for the BIBLIOTECA tab.

use crate::ui::theme::Theme;
use egui::Ui;

/// Favorites and recent instruments manager.
pub struct FavoritesRecents {
    pub favorites: Vec<String>,
    pub recents: Vec<String>,
    pub max_recents: usize,
}

impl Default for FavoritesRecents {
    fn default() -> Self {
        Self::new()
    }
}

impl FavoritesRecents {
    pub fn new() -> Self {
        Self {
            favorites: Vec::new(),
            recents: Vec::new(),
            max_recents: 10,
        }
    }

    pub fn toggle_favorite(&mut self, instrument_id: String) {
        if self.favorites.contains(&instrument_id) {
            self.favorites.retain(|id| id != &instrument_id);
        } else {
            self.favorites.push(instrument_id);
        }
    }

    pub fn add_recent(&mut self, instrument_id: String) {
        self.recents.retain(|id| id != &instrument_id);
        self.recents.insert(0, instrument_id);
        if self.recents.len() > self.max_recents {
            self.recents.truncate(self.max_recents);
        }
    }

    pub fn is_favorite(&self, instrument_id: &str) -> bool {
        self.favorites.contains(&instrument_id.to_string())
    }

    pub fn show(&self, ui: &mut Ui, theme: &Theme) {
        ui.label(
            egui::RichText::new("Favoritos")
                .strong()
                .color(theme.text_primary),
        );
        if self.favorites.is_empty() {
            ui.label(egui::RichText::new("Nenhum favorito").color(theme.text_secondary));
        } else {
            for id in &self.favorites {
                ui.label(id);
            }
        }

        ui.separator();

        ui.label(
            egui::RichText::new("Recentes")
                .strong()
                .color(theme.text_primary),
        );
        if self.recents.is_empty() {
            ui.label(egui::RichText::new("Nenhum recente").color(theme.text_secondary));
        } else {
            for id in &self.recents {
                ui.label(id);
            }
        }
    }
}
