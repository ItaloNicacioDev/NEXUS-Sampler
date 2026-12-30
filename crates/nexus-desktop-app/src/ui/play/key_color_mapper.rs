//! Key color mapper for the MIDI keyboard.
//!
//! Maps MIDI notes to colors based on instrument zones, keyswitches,
//! and round-robin groups. Colors are semantically consistent:
//! - Gray: out of range
//! - Main: playable notes
//! - Red: keyswitches
//! - Blue: special / alternate mappings
//! - Yellow: selection
//! - Green: MIDI activity

use crate::ui::theme::Theme;
use nexus_core::NoteNumber;
use nexus_instrument_engine::MappedZone;

/// Color category for a MIDI key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyColorCategory {
    OutOfRange,
    Playable,
    Keyswitch,
    Special,
    Selected,
    Activity,
}

/// Maps notes to color categories based on instrument data.
pub struct KeyColorMapper {
    /// Notes that are keyswitches.
    keyswitch_notes: Vec<NoteNumber>,
    /// Notes that are playable (within any zone).
    playable_notes: Vec<NoteNumber>,
    /// Notes with special/alternate mapping.
    special_notes: Vec<NoteNumber>,
    /// Valid note range (inclusive).
    note_range: (NoteNumber, NoteNumber),
}

impl Default for KeyColorMapper {
    fn default() -> Self {
        Self::new()
    }
}

impl KeyColorMapper {
    pub fn new() -> Self {
        Self {
            keyswitch_notes: Vec::new(),
            playable_notes: Vec::new(),
            special_notes: Vec::new(),
            note_range: (0, 127),
        }
    }

    /// Build the mapper from instrument zones and keyswitches.
    pub fn from_instrument(
        &mut self,
        zones: &[MappedZone],
        keyswitch_notes: &[NoteNumber],
        note_range: (NoteNumber, NoteNumber),
    ) {
        self.keyswitch_notes = keyswitch_notes.to_vec();
        self.note_range = note_range;

        // Collect all playable notes from zones
        let mut notes = Vec::new();
        for zone in zones {
            for note in zone.lokey..=zone.hikey {
                notes.push(note);
            }
        }
        notes.sort();
        notes.dedup();
        self.playable_notes = notes;

        // Special notes are keyswitches that fall outside playable zones
        self.special_notes = keyswitch_notes
            .iter()
            .filter(|n| !self.playable_notes.contains(n))
            .copied()
            .collect();
    }

    /// Get the color category for a given note.
    pub fn category_for_note(&self, note: NoteNumber) -> KeyColorCategory {
        if note < self.note_range.0 || note > self.note_range.1 {
            return KeyColorCategory::OutOfRange;
        }
        if self.keyswitch_notes.contains(&note) {
            return KeyColorCategory::Keyswitch;
        }
        if self.special_notes.contains(&note) {
            return KeyColorCategory::Special;
        }
        if self.playable_notes.contains(&note) {
            return KeyColorCategory::Playable;
        }
        KeyColorCategory::OutOfRange
    }

    /// Get the egui color for a category and theme.
    pub fn color_for_category(category: KeyColorCategory, theme: &Theme) -> egui::Color32 {
        match category {
            KeyColorCategory::OutOfRange => theme.key_out_of_range,
            KeyColorCategory::Playable => theme.key_playable,
            KeyColorCategory::Keyswitch => theme.key_keyswitch,
            KeyColorCategory::Special => theme.key_special,
            KeyColorCategory::Selected => theme.key_selected,
            KeyColorCategory::Activity => theme.key_activity,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nexus_instrument_engine::MappedZone;

    #[test]
    fn color_mapper_default() {
        let mapper = KeyColorMapper::new();
        assert_eq!(mapper.category_for_note(60), KeyColorCategory::OutOfRange);
    }

    #[test]
    fn color_mapper_from_instrument() {
        let mut mapper = KeyColorMapper::new();
        let zones = vec![MappedZone {
            lokey: 60,
            hikey: 72,
            lovel: 0,
            hivel: 127,
            pitch_keycenter: 60,
            sample_path: std::path::PathBuf::from("/samples/piano_c4.wav"),
            sample_offset_frames: 0,
            sample_length_frames: None,
            loop_start: None,
            loop_end: None,
            articulation: None,
            round_robin_group: None,
            keyswitch_note: None,
        }];
        let keyswitch_notes = vec![0, 1, 2]; // C-2, C#-2, D-2
        mapper.from_instrument(&zones, &keyswitch_notes, (0, 127));

        // Keyswitch notes
        assert_eq!(mapper.category_for_note(0), KeyColorCategory::Keyswitch);
        assert_eq!(mapper.category_for_note(1), KeyColorCategory::Keyswitch);
        assert_eq!(mapper.category_for_note(2), KeyColorCategory::Keyswitch);

        // Playable notes
        assert_eq!(mapper.category_for_note(60), KeyColorCategory::Playable);
        assert_eq!(mapper.category_for_note(72), KeyColorCategory::Playable);

        // Out of range
        assert_eq!(mapper.category_for_note(128), KeyColorCategory::OutOfRange);
        assert_eq!(mapper.category_for_note(255), KeyColorCategory::OutOfRange);
    }

    #[test]
    fn color_for_category() {
        let theme = Theme::default();
        assert_ne!(
            KeyColorMapper::color_for_category(KeyColorCategory::Keyswitch, &theme),
            KeyColorMapper::color_for_category(KeyColorCategory::Playable, &theme)
        );
    }
}
