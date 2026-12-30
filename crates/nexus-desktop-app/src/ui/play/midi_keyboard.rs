//! MIDI keyboard for the PLAY tab.
//!
//! A colored piano keyboard integrated with `nexus-instrument-engine`.
//! Keys are colored per category: gray (out of range), main (playable),
//! red (keyswitch), blue (special), yellow (selection), green (activity).

use crate::ui::play::key_color_mapper::{KeyColorCategory, KeyColorMapper};
use crate::ui::play::midi_key::{KeyState, MidiKey};
use crate::ui::theme::Theme;
use egui::Ui;
use nexus_core::NoteNumber;
use nexus_instrument_engine::InstrumentEngine;
use nexus_instrument_engine::InstrumentId;
use nexus_instrument_engine::MappedZone;

/// Full MIDI keyboard widget.
pub struct MidiKeyboard {
    pub keys: Vec<MidiKey>,
    pub note_range: (NoteNumber, NoteNumber),
    pub pressed_notes: Vec<NoteNumber>,
    pub key_color_mapper: KeyColorMapper,
    pub key_width: f32,
    pub key_height: f32,
    pub black_key_width: f32,
    pub black_key_height: f32,
}

impl Default for MidiKeyboard {
    fn default() -> Self {
        Self::new()
    }
}

impl MidiKeyboard {
    pub fn new() -> Self {
        Self {
            keys: Vec::new(),
            note_range: (0, 127),
            pressed_notes: Vec::new(),
            key_color_mapper: KeyColorMapper::new(),
            key_width: 24.0,
            key_height: 120.0,
            black_key_width: 16.0,
            black_key_height: 80.0,
        }
    }

    /// Build the keyboard from instrument zones and keyswitches.
    pub fn from_instrument(
        &mut self,
        zones: &[MappedZone],
        keyswitch_notes: &[NoteNumber],
        note_range: (NoteNumber, NoteNumber),
    ) {
        self.note_range = note_range;
        self.keys.clear();

        self.key_color_mapper
            .from_instrument(zones, keyswitch_notes, note_range);

        for note in note_range.0..=note_range.1 {
            let is_black = MidiKey::is_black_key(note);
            let category = self.key_color_mapper.category_for_note(note);
            self.keys.push(MidiKey::new(note, is_black, category));
        }
    }

    /// Update keyboard colors when instrument changes.
    pub fn update_from_instrument(&mut self, zones: &[MappedZone], keyswitch_notes: &[NoteNumber]) {
        self.key_color_mapper
            .from_instrument(zones, keyswitch_notes, self.note_range);
        for key in &mut self.keys {
            key.category = self.key_color_mapper.category_for_note(key.note);
        }
    }

    /// Press a note (visual + tracking).
    pub fn note_on(&mut self, note: NoteNumber) {
        if let Some(key) = self.keys.iter_mut().find(|k| k.note == note) {
            key.set_pressed(true);
        }
        if !self.pressed_notes.contains(&note) {
            self.pressed_notes.push(note);
        }
    }

    /// Release a note (visual + tracking).
    pub fn note_off(&mut self, note: NoteNumber) {
        if let Some(key) = self.keys.iter_mut().find(|k| k.note == note) {
            key.set_pressed(false);
        }
        self.pressed_notes.retain(|&n| n != note);
    }

    /// Clear all pressed notes.
    pub fn all_notes_off(&mut self) {
        for key in &mut self.keys {
            key.set_pressed(false);
        }
        self.pressed_notes.clear();
    }

    /// Render the keyboard.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        theme: &Theme,
        engine: &InstrumentEngine,
        instrument_id: InstrumentId,
    ) -> Vec<(NoteNumber, bool)> {
        let _ = engine;
        let _ = instrument_id;
        let mut clicked_notes = Vec::new();

        // White keys row
        let mut white_keys: Vec<&mut MidiKey> =
            self.keys.iter_mut().filter(|k| !k.is_black_key).collect();

        let total_width = white_keys.len() as f32 * self.key_width;
        let available_width = ui.available_width().max(total_width);
        let scale = (available_width / total_width).min(1.0);
        let scaled_width = self.key_width * scale;
        let scaled_height = self.key_height * scale;

        egui::Frame::none().fill(theme.bg_panel).show(ui, |ui| {
            // White keys
            for key in white_keys.iter_mut() {
                let rect = egui::Rect::from_min_size(
                    ui.cursor().min,
                    egui::Vec2::new(scaled_width, scaled_height),
                );
                let response = ui.allocate_rect(rect, egui::Sense::click());

                let color = if key.state == KeyState::Pressed {
                    theme.key_selected
                } else {
                    KeyColorMapper::color_for_category(key.category, theme)
                };
                ui.painter().rect_filled(rect, 2.0, color);
                ui.painter()
                    .rect_stroke(rect, 2.0, egui::Stroke::new(1.0, theme.border));

                // Note label
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    key.note.to_string(),
                    egui::FontId::default(),
                    egui::Color32::from_rgb(100, 100, 110),
                );

                if response.clicked() {
                    clicked_notes.push((key.note, true));
                }

                ui.advance_cursor_after_rect(response.rect);
            }
        });

        clicked_notes
    }

    /// Get the note range.
    pub fn note_range(&self) -> (NoteNumber, NoteNumber) {
        self.note_range
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nexus_instrument_engine::MappedZone;

    #[test]
    fn midi_keyboard_default() {
        let kb = MidiKeyboard::new();
        assert_eq!(kb.note_range, (0, 127));
        assert!(kb.keys.is_empty());
    }

    #[test]
    fn midi_keyboard_from_instrument() {
        let mut kb = MidiKeyboard::new();
        let zones = vec![MappedZone {
            lokey: 60,
            hikey: 72,
            lovel: 0,
            hivel: 127,
            pitch_keycenter: 60,
            sample_path: std::path::PathBuf::from("/samples/piano.wav"),
            sample_offset_frames: 0,
            sample_length_frames: None,
            loop_start: None,
            loop_end: None,
            articulation: None,
            round_robin_group: None,
            keyswitch_note: None,
        }];
        let keyswitch_notes = vec![0, 1, 2];
        kb.from_instrument(&zones, &keyswitch_notes, (0, 127));

        assert_eq!(kb.keys.len(), 128);
        // C4 (60) should be playable
        assert_eq!(kb.keys[60].category, KeyColorCategory::Playable);
        // C-2 (0) should be keyswitch
        assert_eq!(kb.keys[0].category, KeyColorCategory::Keyswitch);
    }

    #[test]
    fn midi_keyboard_note_on_off() {
        let mut kb = MidiKeyboard::new();
        kb.from_instrument(&[], &[], (0, 127));
        kb.note_on(60);
        assert!(kb.pressed_notes.contains(&60));
        assert!(kb.keys[60].state == KeyState::Pressed);
        kb.note_off(60);
        assert!(!kb.pressed_notes.contains(&60));
        assert!(kb.keys[60].state == KeyState::Released);
    }

    #[test]
    fn midi_keyboard_all_notes_off() {
        let mut kb = MidiKeyboard::new();
        kb.from_instrument(&[], &[], (0, 127));
        kb.note_on(60);
        kb.note_on(64);
        kb.all_notes_off();
        assert!(kb.pressed_notes.is_empty());
        for key in &kb.keys {
            assert_eq!(key.state, KeyState::Released);
        }
    }
}
