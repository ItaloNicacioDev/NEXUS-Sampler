//! Keyswitch visualizer for the PLAY tab.
//!
//! Shows which keyswitch notes are currently active and which articulation
//! they trigger.

use crate::ui::theme::Theme;
use egui::Ui;

/// Visualizer for keyswitch activations.
pub struct KeySwitchVisualizer {
    pub active_keyswitch: Option<(u8, String)>,
}

impl Default for KeySwitchVisualizer {
    fn default() -> Self {
        Self::new()
    }
}

impl KeySwitchVisualizer {
    pub fn new() -> Self {
        Self {
            active_keyswitch: None,
        }
    }

    /// Set the active keyswitch.
    pub fn set_active(&mut self, note: u8, articulation: String) {
        self.active_keyswitch = Some((note, articulation));
    }

    /// Clear the active keyswitch.
    pub fn clear(&mut self) {
        self.active_keyswitch = None;
    }

    /// Render the visualizer.
    pub fn show(&self, ui: &mut Ui, theme: &Theme) {
        ui.label(
            egui::RichText::new("Keyswitches")
                .strong()
                .color(theme.text_primary),
        );

        if let Some((note, articulation)) = &self.active_keyswitch {
            ui.colored_label(
                theme.key_keyswitch,
                format!("KS {} → {}", note, articulation),
            );
        } else {
            ui.label(egui::RichText::new("—").color(theme.text_secondary));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_switch_visualizer_default() {
        let viz = KeySwitchVisualizer::new();
        assert!(viz.active_keyswitch.is_none());
    }

    #[test]
    fn key_switch_visualizer_set_active() {
        let mut viz = KeySwitchVisualizer::new();
        viz.set_active(1, "Staccato".to_string());
        assert_eq!(viz.active_keyswitch, Some((1, "Staccato".to_string())));
        viz.clear();
        assert!(viz.active_keyswitch.is_none());
    }
}
