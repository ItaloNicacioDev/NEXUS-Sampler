//! Keyboard panel for the bottom bar.
//!
//! Displays the MIDI keyboard in the bottom bar of the UI.

use crate::ui::play::midi_keyboard::MidiKeyboard;
use crate::ui::theme::Theme;
use egui::Ui;

/// Keyboard panel widget for the bottom bar.
pub struct MidiKeyboardPanel {
    keyboard: MidiKeyboard,
}

impl Default for MidiKeyboardPanel {
    fn default() -> Self {
        Self::new()
    }
}

impl MidiKeyboardPanel {
    pub fn new() -> Self {
        Self {
            keyboard: MidiKeyboard::new(),
        }
    }

    /// Show the keyboard panel.
    pub fn show(&mut self, ui: &mut Ui, theme: &Theme, instrument_id: Option<nexus_instrument_engine::InstrumentId>) -> Vec<(nexus_core::NoteNumber, bool)> {
        if let Some(id) = instrument_id {
            self.keyboard.show(ui, &theme, &nexus_instrument_engine::InstrumentEngine::new(), id)
        } else {
            ui.vertical_centered(|ui| {
                ui.add_space(20.0);
                ui.label(
                    egui::RichText::new("Carregue um instrumento para tocar")
                        .color(theme.text_secondary),
                );
            });
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midi_keyboard_panel_default() {
        let panel = MidiKeyboardPanel::new();
        // Just test creation
    }
}
