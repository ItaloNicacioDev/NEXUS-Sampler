//! Library grid component for the sidebar.
//!
//! Displays instruments in a 3-column grid with cover art and name.
//! Double-click or drag to load an instrument.

use crate::ui::library::models::BrowserInstrument;
use crate::ui::theme::Theme;
use egui::Ui;

/// A single instrument card in the library grid.
pub struct LibraryItem {
    pub instrument: BrowserInstrument,
    pub is_hovered: bool,
    pub is_selected: bool,
}

impl LibraryItem {
    pub fn new(instrument: BrowserInstrument) -> Self {
        Self {
            instrument,
            is_hovered: false,
            is_selected: false,
        }
    }

    /// Render the instrument card.
    pub fn show(&mut self, ui: &mut Ui, theme: &Theme) -> Option<String> {
        let mut load_instrument: Option<String> = None;
        let card_size = egui::Vec2::new(72.0, 96.0);

        let response = ui.add(egui::Label::new("")).on_hover_ui(|ui| {
            ui.label(&self.instrument.name);
            ui.label(format!("{}", self.instrument.format));
        });

        let response = ui.allocate_rect(
            egui::Rect::from_center_size(ui.cursor().min, card_size),
            egui::Sense::click(),
        );
        let rect = response.rect;

        if response.hovered() {
            self.is_hovered = true;
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        } else {
            self.is_hovered = false;
        }

        if response.double_clicked() {
            load_instrument = Some(self.instrument.id.clone());
        }

        // Draw card background
        let bg_color = if self.is_hovered {
            theme.bg_hover
        } else if self.is_selected {
            theme.bg_active
        } else {
            theme.bg_panel
        };
        ui.painter().rect_filled(rect, 4.0, bg_color);
        ui.painter().rect_stroke(rect, 4.0, egui::Stroke::new(1.0, theme.border));

        // Draw cover art placeholder (instrument icon)
        let cover_rect = egui::Rect::from_center_size(
            rect.center_top() + egui::Vec2::new(0.0, -16.0),
            egui::Vec2::splat(44.0),
        );
        ui.painter().rect_filled(cover_rect, 3.0, theme.bg_surface);
        ui.painter().rect_stroke(cover_rect, 3.0, egui::Stroke::new(1.0, theme.border));

        // Draw instrument type icon
        let icon = match self.instrument.format.as_str() {
            "SFZ" => "SFZ",
            "NKI" | "NKM" | "NKC" | "NKX" | "NCW" | "NICNT" => "K",
            "EWI" | "OPUS" => "EW",
            "DSPRESET" => "DS",
            _ => "S",
        };
        ui.painter().text(
            cover_rect.center(),
            egui::Align2::CENTER_CENTER,
            icon,
            egui::FontId::proportional(14.0),
            theme.text_secondary,
        );

        // Draw instrument name
        ui.painter().text(
            rect.center_bottom() + egui::Vec2::new(0.0, 4.0),
            egui::Align2::CENTER_TOP,
            &self.instrument.name,
            egui::FontId::proportional(10.0),
            theme.text_primary,
        );

        // Draw format
        ui.painter().text(
            rect.center_bottom() + egui::Vec2::new(0.0, 16.0),
            egui::Align2::CENTER_TOP,
            &self.instrument.format,
            egui::FontId::proportional(8.0),
            theme.text_disabled,
        );

        load_instrument
    }
}

/// Library grid showing instruments in 3 columns.
pub struct LibraryGrid {
    pub instruments: Vec<BrowserInstrument>,
    pub items: Vec<LibraryItem>,
    pub selected_id: Option<String>,
}

impl Default for LibraryGrid {
    fn default() -> Self {
        Self::new()
    }
}

impl LibraryGrid {
    pub fn new() -> Self {
        Self {
            instruments: Vec::new(),
            items: Vec::new(),
            selected_id: None,
        }
    }

    pub fn set_instruments(&mut self, instruments: Vec<BrowserInstrument>) {
        self.instruments = instruments.clone();
        self.items = instruments
            .into_iter()
            .map(LibraryItem::new)
            .collect();
    }

    /// Render the grid.
    pub fn show(&mut self, ui: &mut Ui, theme: &Theme) -> Option<String> {
        let mut load_instrument: Option<String> = None;

        // 3-column grid
        egui::Grid::new("library_grid")
            .num_columns(3)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                for i in 0..self.items.len() {
                    let item = &mut self.items[i];
                    let is_selected = self.selected_id.as_ref() == Some(&item.instrument.id);
                    item.is_selected = is_selected;

                    if item.show(ui, theme).is_some() {
                        load_instrument = Some(item.instrument.id.clone());
                        self.selected_id = Some(item.instrument.id.clone());
                    }

                    ui.end_row();
                }
            });

        load_instrument
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::library::models::BrowserInstrument;
    use std::path::PathBuf;

    #[test]
    fn library_grid_default() {
        let grid = LibraryGrid::new();
        assert!(grid.items.is_empty());
    }

    #[test]
    fn library_grid_set_instruments() {
        let mut grid = LibraryGrid::new();
        let instruments = vec![BrowserInstrument {
            id: "inst_1".to_string(),
            category_id: "cat_1".to_string(),
            name: "Test Piano".to_string(),
            instrument_type: "Sample".to_string(),
            format: "Wav".to_string(),
            library_id: "lib_1".to_string(),
            creator_id: "creator_1".to_string(),
            file_path: PathBuf::from("/samples/piano.wav"),
            articulation_names: vec![],
        }];
        grid.set_instruments(instruments);
        assert_eq!(grid.items.len(), 1);
        assert_eq!(grid.items[0].instrument.name, "Test Piano");
    }
}
