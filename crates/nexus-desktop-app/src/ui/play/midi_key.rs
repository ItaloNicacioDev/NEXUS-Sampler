//! Individual MIDI key widget.
//!
//! A single piano key with press/release visual state and color category.

use crate::ui::play::key_color_mapper::{KeyColorCategory, KeyColorMapper};
use crate::ui::theme::Theme;
use egui::Ui;
use nexus_core::NoteNumber;

/// Visual state of a MIDI key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyState {
    Released,
    Pressed,
}

/// A single key on the MIDI keyboard.
pub struct MidiKey {
    pub note: NoteNumber,
    pub state: KeyState,
    pub is_black_key: bool,
    pub category: KeyColorCategory,
}

impl MidiKey {
    pub fn new(note: NoteNumber, is_black_key: bool, category: KeyColorCategory) -> Self {
        Self {
            note,
            state: KeyState::Released,
            is_black_key,
            category,
        }
    }

    /// Check if this is a black key (sharps/flats).
    pub fn is_black_key(note: NoteNumber) -> bool {
        matches!(note % 12, 1 | 3 | 6 | 8 | 10)
    }

    /// Render the key.
    pub fn show(&mut self, ui: &mut Ui, theme: &Theme, key_size: egui::Vec2) -> bool {
        let color = match (self.state, self.category) {
            (KeyState::Pressed, KeyColorCategory::Activity) => theme.key_activity,
            (KeyState::Pressed, _) => theme.key_selected,
            (KeyState::Released, cat) => KeyColorMapper::color_for_category(cat, theme),
        };

        let rect = egui::Rect::from_min_size(ui.cursor().min, key_size);
        let response = ui.allocate_rect(rect, egui::Sense::click());

        ui.painter().rect_filled(rect, 2.0, color);

        // Draw black key overlay if needed
        if self.is_black_key {
            let black_rect = egui::Rect::from_min_size(
                rect.min + egui::Vec2::new(key_size.x * 0.25, 0.0),
                key_size * 0.7,
            );
            ui.painter()
                .rect_filled(black_rect, 2.0, egui::Color32::from_rgb(15, 15, 17));
        }

        // Draw note label for white keys
        if !self.is_black_key {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                self.note.to_string(),
                egui::FontId::default(),
                egui::Color32::from_rgb(100, 100, 110),
            );
        }

        ui.advance_cursor_after_rect(response.rect);
        response.clicked()
    }

    /// Set key pressed state.
    pub fn set_pressed(&mut self, pressed: bool) {
        self.state = if pressed {
            KeyState::Pressed
        } else {
            KeyState::Released
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midi_key_black_key_detection() {
        assert!(MidiKey::is_black_key(1)); // C#
        assert!(MidiKey::is_black_key(3)); // D#
        assert!(MidiKey::is_black_key(6)); // F#
        assert!(MidiKey::is_black_key(8)); // G#
        assert!(MidiKey::is_black_key(10)); // A#
        assert!(!MidiKey::is_black_key(0)); // C
        assert!(!MidiKey::is_black_key(2)); // D
        assert!(!MidiKey::is_black_key(4)); // E
        assert!(!MidiKey::is_black_key(5)); // F
        assert!(!MidiKey::is_black_key(7)); // G
        assert!(!MidiKey::is_black_key(9)); // A
        assert!(!MidiKey::is_black_key(11)); // B
    }

    #[test]
    fn midi_key_create() {
        let key = MidiKey::new(60, false, KeyColorCategory::Playable);
        assert_eq!(key.note, 60);
        assert_eq!(key.state, KeyState::Released);
        assert!(!key.is_black_key);
    }
}
