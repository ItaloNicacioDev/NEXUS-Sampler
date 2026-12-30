//! MIDI visualizer for the PLAY tab.
//!
//! Shows incoming MIDI activity (notes with velocity, CC) as visual indicators.

use crate::ui::theme::Theme;
use egui::Ui;
use nexus_core::MidiMessage;

/// An active MIDI note with its velocity.
#[derive(Debug, Clone)]
pub struct ActiveNote {
    pub note: u8,
    pub velocity: u8,
}

/// Visualizer for incoming MIDI activity.
pub struct MidiVisualizer {
    pub active_notes: Vec<ActiveNote>,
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
                if let Some(existing) = self.active_notes.iter_mut().find(|n| n.note == *note) {
                    existing.velocity = *velocity;
                } else {
                    self.active_notes.push(ActiveNote {
                        note: *note,
                        velocity: *velocity,
                    });
                    if self.active_notes.len() > self.max_active_notes {
                        self.active_notes.remove(0);
                    }
                }
            }
            MidiMessage::NoteOn {
                note, velocity: 0, ..
            }
            | MidiMessage::NoteOff { note, .. } => {
                self.active_notes.retain(|n| n.note != *note);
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
            .num_columns(3)
            .spacing([10.0, 2.0])
            .show(ui, |ui| {
                for note in &self.active_notes {
                    let velocity_pct = (note.velocity as f32 / 127.0 * 100.0) as u32;
                    ui.label(format!("Nota {}", note.note));
                    ui.label(format!("Vel: {}%", velocity_pct));
                    ui.colored_label(theme.key_activity, "● ON");
                    ui.end_row();
                }
                if let Some((cc, value)) = self.last_cc {
                    ui.label(format!("CC {}", cc));
                    ui.label(format!("{}", value));
                    ui.colored_label(theme.accent, "●");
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
        assert_eq!(viz.active_notes.len(), 1);
        assert_eq!(viz.active_notes[0].note, 60);
        assert_eq!(viz.active_notes[0].velocity, 100);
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
        assert!(viz.active_notes.is_empty());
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

    #[test]
    fn midi_visualizer_velocity_update() {
        let mut viz = MidiVisualizer::new();
        viz.process_message(&MidiMessage::NoteOn {
            note: 60,
            velocity: 50,
            channel: 0,
        });
        viz.process_message(&MidiMessage::NoteOn {
            note: 60,
            velocity: 100,
            channel: 0,
        });
        assert_eq!(viz.active_notes.len(), 1);
        assert_eq!(viz.active_notes[0].velocity, 100);
    }
}
