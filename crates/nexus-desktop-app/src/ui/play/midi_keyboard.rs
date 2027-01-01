//! MIDI keyboard for the PLAY tab.
//!
//! A colored piano keyboard integrated with `nexus-instrument-engine`.
//! Keys are colored per category: gray (out of range), main (playable),
//! red (keyswitch), blue (special), yellow (selection), green (activity).
//!
//! Features octave labels, black key overlay, and a color legend.

use crate::ui::play::key_color_mapper::{KeyColorCategory, KeyColorMapper};
use crate::ui::play::midi_key::{KeyState, MidiKey};
use crate::ui::theme::{ControlDims, Theme};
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
    pub dims: ControlDims,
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
            dims: ControlDims::default(),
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

    /// Get the octave label for a note (e.g., "C4").
    fn octave_label(note: NoteNumber) -> String {
        let names = [
            "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
        ];
        let octave = (note as i32 / 12) - 1;
        format!("{}{}", names[note as usize % 12], octave)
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

        let key_w = self.dims.keyboard_key_width;
        let key_h = self.dims.keyboard_key_height;
        let black_w = self.dims.keyboard_black_key_width;
        let black_h = self.dims.keyboard_black_key_height;

        // Calculate layout
        let white_keys: Vec<&MidiKey> = self.keys.iter().filter(|k| !k.is_black_key).collect();

        let total_width = white_keys.len() as f32 * key_w;
        let available_width = ui.available_width().max(total_width);
        let scale = (available_width / total_width).min(1.0);
        let scaled_w = key_w * scale;
        let scaled_h = key_h * scale;
        let scaled_black_w = black_w * scale;
        let scaled_black_h = black_h * scale;

        // White keys row
        egui::Frame::none().fill(theme.bg_panel).show(ui, |ui| {
            let mut x_offset = 0.0;
            for key in white_keys.iter() {
                let rect = egui::Rect::from_min_size(
                    ui.cursor().min + egui::Vec2::new(x_offset, 0.0),
                    egui::Vec2::new(scaled_w, scaled_h),
                );
                let response = ui.allocate_rect(rect, egui::Sense::click());

                let color = if key.state == KeyState::Pressed {
                    theme.key_pressed
                } else {
                    Self::category_color(key.category, theme)
                };
                ui.painter().rect_filled(rect, 2.0, color);
                ui.painter()
                    .rect_stroke(rect, 2.0, egui::Stroke::new(1.0_f32, theme.border));

                // Note number label (small, at bottom)
                ui.painter().text(
                    rect.left_bottom() + egui::Vec2::new(4.0, -4.0),
                    egui::Align2::LEFT_BOTTOM,
                    key.note.to_string(),
                    egui::FontId::proportional(13.0),
                    egui::Color32::from_rgb(100, 100, 110),
                );

                // Octave label on C notes
                if key.note % 12 == 0 {
                    ui.painter().text(
                        rect.center_top() + egui::Vec2::new(0.0, 2.0),
                        egui::Align2::CENTER_TOP,
                        Self::octave_label(key.note),
                        egui::FontId::proportional(13.0),
                        egui::Color32::from_rgb(120, 120, 130),
                    );
                }

                if response.clicked() {
                    clicked_notes.push((key.note, true));
                }

                x_offset += scaled_w;
                ui.advance_cursor_after_rect(response.rect);
            }
        });

        // Black keys overlay
        egui::Frame::none()
            .fill(egui::Color32::TRANSPARENT)
            .show(ui, |ui| {
                ui.add_space(-scaled_h); // Move up to overlay white keys
                let mut x_offset = 0.0;
                let mut _white_index = 0;
                for key in &self.keys {
                    if key.is_black_key {
                        // Position black key between white keys
                        let black_x = x_offset + scaled_w - scaled_black_w / 2.0;
                        let rect = egui::Rect::from_min_size(
                            ui.cursor().min + egui::Vec2::new(black_x, 0.0),
                            egui::Vec2::new(scaled_black_w, scaled_black_h),
                        );
                        let response = ui.allocate_rect(rect, egui::Sense::click());

                        let color = if key.state == KeyState::Pressed {
                            theme.key_pressed
                        } else {
                            Self::category_color(key.category, theme)
                        };
                        ui.painter().rect_filled(rect, 2.0, color);
                        ui.painter().rect_stroke(
                            rect,
                            2.0,
                            egui::Stroke::new(1.0_f32, theme.border),
                        );

                        if response.clicked() {
                            clicked_notes.push((key.note, true));
                        }

                        ui.advance_cursor_after_rect(response.rect);
                    } else {
                        x_offset += scaled_w;
                        _white_index += 1;
                        ui.add_space(scaled_w);
                    }
                }
            });

        // Color legend
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Legenda:")
                    .color(theme.text_secondary)
                    .small(),
            );
            for (label, category) in [
                ("Toque", KeyColorCategory::Playable),
                ("Keyswitch", KeyColorCategory::Keyswitch),
                ("Especial", KeyColorCategory::Special),
                ("Seleção", KeyColorCategory::Selected),
                ("Atividade", KeyColorCategory::Activity),
                ("Fora de alcance", KeyColorCategory::OutOfRange),
            ] {
                ui.add_space(8.0);
                let color = Self::category_color(category, theme);
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(ui.cursor().min, egui::Vec2::splat(10.0)),
                    2.0,
                    color,
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(label)
                        .color(theme.text_secondary)
                        .small(),
                );
            }
        });

        clicked_notes
    }

    /// Get color for a key category.
    fn category_color(category: KeyColorCategory, theme: &Theme) -> egui::Color32 {
        match category {
            KeyColorCategory::OutOfRange => theme.key_out_of_range,
            KeyColorCategory::Playable => theme.key_white,
            KeyColorCategory::Keyswitch => theme.key_keyswitch,
            KeyColorCategory::Special => theme.key_special,
            KeyColorCategory::Selected => theme.key_selected,
            KeyColorCategory::Activity => theme.key_activity,
        }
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
        assert_eq!(kb.keys[60].category, KeyColorCategory::Playable);
        assert_eq!(kb.keys[0].category, KeyColorCategory::Keyswitch);
    }

    #[test]
    fn midi_keyboard_note_on_off() {
        let mut kb = MidiKeyboard::new();
        kb.from_instrument(&[], &[], (0, 127));
        kb.note_on(60);
        assert!(kb.pressed_notes.contains(&60));
        assert_eq!(kb.keys[60].state, KeyState::Pressed);
        kb.note_off(60);
        assert!(!kb.pressed_notes.contains(&60));
        assert_eq!(kb.keys[60].state, KeyState::Released);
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

    #[test]
    fn octave_label_test() {
        assert_eq!(MidiKeyboard::octave_label(60), "C4");
        assert_eq!(MidiKeyboard::octave_label(0), "C-1");
        assert_eq!(MidiKeyboard::octave_label(12), "C0");
    }
}
