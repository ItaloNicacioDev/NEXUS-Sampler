//! Instrument view for the PLAY tab.
//!
//! Displays loaded instrument metadata: name, author, vendor, category,
//! load state, and basic voice indicators.

use crate::ui::theme::Theme;
use egui::Ui;
use nexus_core::InstrumentDefinition;
use nexus_instrument_engine::InstrumentLoadState;

/// View for a loaded instrument in the PLAY tab.
pub struct InstrumentView {
    pub definition: Option<InstrumentDefinition>,
    pub load_state: InstrumentLoadState,
}

impl Default for InstrumentView {
    fn default() -> Self {
        Self::new()
    }
}

impl InstrumentView {
    pub fn new() -> Self {
        Self {
            definition: None,
            load_state: InstrumentLoadState::Pending,
        }
    }

    /// Set the loaded instrument definition.
    pub fn set_instrument(&mut self, definition: InstrumentDefinition) {
        self.definition = Some(definition);
        self.load_state = InstrumentLoadState::Loaded;
    }

    /// Set loading state.
    pub fn set_load_state(&mut self, state: InstrumentLoadState) {
        self.load_state = state;
        if state == InstrumentLoadState::Failed {
            self.definition = None;
        }
    }

    /// Clear the instrument.
    pub fn clear(&mut self) {
        self.definition = None;
        self.load_state = InstrumentLoadState::Pending;
    }

    /// Render the instrument view.
    pub fn show(&mut self, ui: &mut Ui, theme: &Theme) {
        ui.heading(egui::RichText::new("Instrument").color(theme.text_primary));
        ui.separator();

        match self.load_state {
            InstrumentLoadState::Pending => {
                ui.label(egui::RichText::new("Loading...").color(theme.text_secondary));
            }
            InstrumentLoadState::Loaded => {
                if let Some(ref def) = self.definition {
                    ui.label(
                        egui::RichText::new(&def.name)
                            .strong()
                            .color(theme.text_primary),
                    );
                    if let Some(author) = &def.author {
                        ui.label(
                            egui::RichText::new(format!("By: {}", author))
                                .color(theme.text_secondary),
                        );
                    }
                    if let Some(vendor) = &def.vendor {
                        ui.label(
                            egui::RichText::new(format!("Library: {}", vendor))
                                .color(theme.text_secondary),
                        );
                    }
                    if let Some(category) = &def.category {
                        ui.label(
                            egui::RichText::new(format!("Category: {}", category))
                                .color(theme.text_secondary),
                        );
                    }
                    ui.label(
                        egui::RichText::new(format!("Zones: {}", def.zones.len()))
                            .color(theme.text_secondary),
                    );
                    ui.label(
                        egui::RichText::new(format!("Articulations: {}", def.articulations.len()))
                            .color(theme.text_secondary),
                    );
                    ui.label(
                        egui::RichText::new(format!("Keyswitches: {}", def.keyswitches.len()))
                            .color(theme.text_secondary),
                    );
                    ui.colored_label(theme.success, "● Loaded");
                }
            }
            InstrumentLoadState::Failed => {
                ui.colored_label(theme.error, "● Load failed");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nexus_core::{PlaybackParameters, ZoneDefinition};

    #[test]
    fn instrument_view_default() {
        let view = InstrumentView::new();
        assert!(view.definition.is_none());
        assert_eq!(view.load_state, InstrumentLoadState::Pending);
    }

    #[test]
    fn instrument_view_set_instrument() {
        let mut view = InstrumentView::new();
        let def = InstrumentDefinition {
            name: "Test Piano".to_string(),
            author: Some("NEXUS".to_string()),
            vendor: Some("NEXUS Library".to_string()),
            category: Some("Piano".to_string()),
            product_id: None,
            zones: vec![ZoneDefinition {
                name: Some("Zone 1".to_string()),
                lokey: 60,
                hikey: 72,
                lovel: 0,
                hivel: 127,
                pitch_keycenter: 60,
                sample_path: "/samples/piano.wav".to_string(),
                sample_offset_frames: 0,
                sample_length_frames: None,
                loop_start: None,
                loop_end: None,
                articulation: None,
                round_robin_group: None,
                keyswitch_note: None,
            }],
            articulations: vec![],
            velocity_layers: vec![],
            round_robin_groups: vec![],
            keyswitches: vec![],
            envelopes: vec![],
            filters: vec![],
            cc_mappings: vec![],
            playback_params: PlaybackParameters::default(),
        };
        view.set_instrument(def.clone());
        assert!(view.definition.is_some());
        assert_eq!(view.load_state, InstrumentLoadState::Loaded);
        assert_eq!(view.definition.as_ref().unwrap().name, "Test Piano");
    }

    #[test]
    fn instrument_view_set_failed_clears() {
        let mut view = InstrumentView::new();
        view.set_instrument(InstrumentDefinition {
            name: "Test".to_string(),
            author: None,
            vendor: None,
            category: None,
            product_id: None,
            zones: vec![],
            articulations: vec![],
            velocity_layers: vec![],
            round_robin_groups: vec![],
            keyswitches: vec![],
            envelopes: vec![],
            filters: vec![],
            cc_mappings: vec![],
            playback_params: PlaybackParameters::default(),
        });
        view.set_load_state(InstrumentLoadState::Failed);
        assert!(view.definition.is_none());
        assert_eq!(view.load_state, InstrumentLoadState::Failed);
    }
}
