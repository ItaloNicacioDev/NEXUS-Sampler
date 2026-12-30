//! MIDI visualizer for the PLAY tab.
//!
//! Shows incoming MIDI activity (notes, CC) as visual indicators.

use crate::ui::theme::Theme;
use egui::Ui;
use nexus_core::MidiMessage;

/// Visualizer for incoming MIDI activity.
pub struct MidiVisualizer {
    pub active_notes: Vec<u8>,
    pub last_cc: Option<(u8, u8)>,
    pub max_active_notes: usize,
}

impl Default for MidiVisualizer {
    fn default() -> Self {
        Self::new()
    }
}

impl MidiVisualizer {
    pub fn new() -> Self {
        Self {
            active_notes: Vec::new(),
            last_cc: None,
            max_active_notes: 10,
        }
    }

    /// Process a MIDI message and update visual state.
    pub fn process_message(&mut self, msg: &MidiMessage) {
        match msg {
            MidiMessage::NoteOn { note, velocity, .. } if *velocity > 0 => {
                if !self.active_notes.contains(note) {
                    self.active_notes.push(*note);
                    if self.active_notes.len() > self.max_active_notes {
                        self.active_notes.remove(0);
                    }
                }
            }
            MidiMessage::NoteOn {
                note, velocity: 0, ..
            }
            | MidiMessage::NoteOff { note, .. } => {
                self.active_notes.retain(|&n| n != *note);
            }
            MidiMessage::ControlChange { cc, value, .. } => {
                self.last_cc = Some((*cc, *value));
            }
            _ => {}
        }
    }

    /// Render the visualizer.
    pub fn show(&self, ui: &mut Ui, theme: &Theme) {
        ui.label(
            egui::RichText::new("MIDI Activity")
                .strong()
                .color(theme.text_primary),
        );

        if self.active_notes.is_empty() && self.last_cc.is_none() {
            ui.label(egui::RichText::new("—").color(theme.text_secondary));
            return;
        }

        egui::Grid::new("midi_activity_grid")
            .num_columns(2)
            .spacing([10.0, 2.0])
            .show(ui, |ui| {
                for &note in &self.active_notes {
                    ui.label(format!("Note {}", note));
                    ui.colored_label(theme.key_activity, "● ON");
                    ui.end_row();
                }
                if let Some((cc, value)) = self.last_cc {
                    ui.label(format!("CC {}", cc));
                    ui.label(format!("{}", value));
                    ui.end_row();
                }
            });
    }

    /// Clear all activity.
    pub fn clear(&mut self) {
        self.active_notes.clear();
        self.last_cc = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nexus_core::MidiMessage;

    #[test]
    fn midi_visualizer_default() {
        let viz = MidiVisualizer::new();
        assert!(viz.active_notes.is_empty());
        assert!(viz.last_cc.is_none());
    }

    #[test]
    fn midi_visualizer_note_on() {
        let mut viz = MidiVisualizer::new();
        viz.process_message(&MidiMessage::NoteOn {
            note: 60,
            velocity: 100,
            channel: 0,
        });
        assert!(viz.active_notes.contains(&60));
    }

    #[test]
    fn midi_visualizer_note_off() {
        let mut viz = MidiVisualizer::new();
        viz.process_message(&MidiMessage::NoteOn {
            note: 60,
            velocity: 100,
            channel: 0,
        });
        viz.process_message(&MidiMessage::NoteOff {
            note: 60,
            velocity: 0,
            channel: 0,
        });
        assert!(!viz.active_notes.contains(&60));
    }

    #[test]
    fn midi_visualizer_cc() {
        let mut viz = MidiVisualizer::new();
        viz.process_message(&MidiMessage::ControlChange {
            cc: 64,
            value: 80,
            channel: 0,
        });
        assert_eq!(viz.last_cc, Some((64, 80)));
    }
}
