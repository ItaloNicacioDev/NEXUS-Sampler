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

    pub fn remove_favorite(&mut self, instrument_id: &str) {
        self.favorites.retain(|id| id != instrument_id);
    }

    pub fn add_recent(&mut self, instrument_id: String) {
        self.recents.retain(|id| id != &instrument_id);
        self.recents.insert(0, instrument_id);
        if self.recents.len() > self.max_recents {
            self.recents.truncate(self.max_recents);
        }
    }

    pub fn remove_recent(&mut self, instrument_id: &str) {
        self.recents.retain(|id| id != instrument_id);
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
                ui.horizontal(|ui| {
                    ui.label(id);
                    if ui.button("✕").clicked() {
                        // Removal handled by caller via state
                    }
                });
            }
        }

        ui.add_space(8.0);
        ui.separator();
        ui.add_space(4.0);

        ui.label(
            egui::RichText::new("Recentes")
                .strong()
                .color(theme.text_primary),
        );
        if self.recents.is_empty() {
            ui.label(egui::RichText::new("Nenhum recente").color(theme.text_secondary));
        } else {
            for id in &self.recents {
                ui.horizontal(|ui| {
                    ui.label(id);
                    if ui.button("✕").clicked() {
                        // Removal handled by caller via state
                    }
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn favorites_recents_default() {
        let fr = FavoritesRecents::new();
        assert!(fr.favorites.is_empty());
        assert!(fr.recents.is_empty());
    }

    #[test]
    fn toggle_favorite() {
        let mut fr = FavoritesRecents::new();
        fr.toggle_favorite("inst_1".to_string());
        assert!(fr.is_favorite("inst_1"));
        fr.toggle_favorite("inst_1".to_string());
        assert!(!fr.is_favorite("inst_1"));
    }

    #[test]
    fn remove_favorite() {
        let mut fr = FavoritesRecents::new();
        fr.toggle_favorite("inst_1".to_string());
        fr.toggle_favorite("inst_2".to_string());
        fr.remove_favorite("inst_1");
        assert!(!fr.is_favorite("inst_1"));
        assert!(fr.is_favorite("inst_2"));
    }

    #[test]
    fn add_recent_ordering() {
        let mut fr = FavoritesRecents::new();
        fr.add_recent("inst_1".to_string());
        fr.add_recent("inst_2".to_string());
        fr.add_recent("inst_3".to_string());
        assert_eq!(fr.recents, vec!["inst_3", "inst_2", "inst_1"]);

        // Adding again moves to front
        fr.add_recent("inst_1".to_string());
        assert_eq!(fr.recents, vec!["inst_1", "inst_3", "inst_2"]);
    }

    #[test]
    fn remove_recent() {
        let mut fr = FavoritesRecents::new();
        fr.add_recent("inst_1".to_string());
        fr.add_recent("inst_2".to_string());
        fr.remove_recent("inst_1");
        assert_eq!(fr.recents, vec!["inst_2"]);
    }

    #[test]
    fn max_recents_limit() {
        let mut fr = FavoritesRecents::new();
        for i in 0..15 {
            fr.add_recent(format!("inst_{}", i));
        }
        assert_eq!(fr.recents.len(), 10);
        assert_eq!(fr.recents[0], "inst_14");
    }
}
