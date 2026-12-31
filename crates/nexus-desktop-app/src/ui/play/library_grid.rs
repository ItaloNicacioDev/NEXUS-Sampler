//! Library grid component for the sidebar.
//!
//! Displays instruments as cards (cover when the parent library has one,
//! name below). Double-click loads an instrument.

use crate::ui::library::models::BrowserInstrument;
use crate::ui::shared::cover::truncate_to_width;
use crate::ui::shared::cover::CoverCache;
use crate::ui::theme::Theme;
use egui::{Color32, Ui};
use std::collections::HashMap;
use std::path::PathBuf;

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
    pub fn show(
        &mut self,
        ui: &mut Ui,
        theme: &Theme,
        cover: Option<&egui::TextureHandle>,
    ) -> Option<String> {
        let mut load_instrument: Option<String> = None;
        let card_size = egui::Vec2::new(72.0, 104.0);

        let (rect, response) = ui.allocate_exact_size(card_size, egui::Sense::click());

        if response.hovered() {
            self.is_hovered = true;
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        } else {
            self.is_hovered = false;
        }

        if response.double_clicked() {
            load_instrument = Some(self.instrument.id.clone());
        }

        // Card background (rounded 8)
        let painter = ui.painter();
        let bg_color = if self.is_hovered {
            theme.bg_hover
        } else {
            theme.bg_panel
        };
        painter.rect_filled(rect, 10.0, bg_color);
        painter.rect_stroke(
            rect,
            10.0,
            egui::Stroke::new(
                1.0_f32,
                if self.is_selected {
                    theme.accent
                } else {
                    theme.border
                },
            ),
        );

        // Cover art (texture when available, placeholder otherwise)
        let cover_rect = egui::Rect::from_min_size(
            egui::pos2(rect.min.x + 8.0, rect.min.y + 8.0),
            egui::Vec2::splat(56.0),
        );
        painter.rect_filled(cover_rect, 8.0, theme.bg_surface);
        if let Some(tex) = cover {
            painter.image(
                tex.id(),
                cover_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        } else {
            painter.rect_stroke(
                cover_rect,
                8.0,
                egui::Stroke::new(1.0_f32, theme.border),
            );
            let icon = match self.instrument.format.as_str() {
                "SFZ" => "SFZ",
                "NKI" | "NKM" | "NKC" | "NKX" | "NCW" | "NICNT" => "K",
                "EWI" | "OPUS" => "EW",
                "DSPRESET" => "DS",
                _ => "S",
            };
            painter.text(
                cover_rect.center(),
                egui::Align2::CENTER_CENTER,
                icon,
                egui::FontId::proportional(13.0),
                theme.text_secondary,
            );
        }

        // Instrument name (13 px, truncated to card width)
        let name = truncate_to_width(
            painter,
            &self.instrument.name,
            egui::FontId::proportional(13.0),
            card_size.x - 8.0,
        );
        painter.text(
            egui::pos2(rect.center().x, rect.max.y - 6.0),
            egui::Align2::CENTER_BOTTOM,
            name,
            egui::FontId::proportional(13.0),
            theme.text_primary,
        );

        load_instrument
    }
}

/// Library grid showing instruments in 3 columns.
pub struct LibraryGrid {
    pub instruments: Vec<BrowserInstrument>,
    pub items: Vec<LibraryItem>,
    pub selected_id: Option<String>,
    /// instrument_id -> optional cover path (da biblioteca, se houver)
    pub covers: HashMap<String, Option<PathBuf>>,
    /// Cache of decoded cover textures.
    pub cover_cache: CoverCache,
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
            covers: HashMap::new(),
            cover_cache: CoverCache::new(),
        }
    }

    pub fn set_instruments(&mut self, instruments: Vec<BrowserInstrument>) {
        self.instruments = instruments.clone();
        self.items = instruments.into_iter().map(LibraryItem::new).collect();
    }

    /// Set cover paths (instrument_id -> optional cover path).
    pub fn set_covers(&mut self, covers: HashMap<String, Option<PathBuf>>) {
        self.covers = covers;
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

                    let cover = self
                        .covers
                        .get(&item.instrument.id)
                        .and_then(|p| match p {
                            Some(path) => Some(path.as_path()),
                            None => None,
                        })
                        .and_then(|path| self.cover_cache.get(ui.ctx(), path));
                    if item.show(ui, theme, cover.as_ref()).is_some() {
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
        assert!(grid.covers.is_empty());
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

    #[test]
    fn library_grid_set_covers() {
        let mut grid = LibraryGrid::new();
        let mut covers = HashMap::new();
        covers.insert("inst_1".to_string(), Some(PathBuf::from("/lib/cover.png")));
        grid.set_covers(covers);
        assert!(grid.covers.contains_key("inst_1"));
    }
}
