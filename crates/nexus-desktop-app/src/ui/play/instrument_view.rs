//! Instrument view for the PLAY tab.
//!
//! Displays loaded instrument metadata with clear visual hierarchy:
//! name, creator, library, format, load state, articulation, and
//! instrument statistics.

use crate::ui::theme::Theme;
use egui::Ui;
use nexus_core::InstrumentDefinition;
use nexus_instrument_engine::InstrumentLoadState;

/// View for a loaded instrument in the PLAY tab.
pub struct InstrumentView {
    pub definition: Option<InstrumentDefinition>,
    pub load_state: InstrumentLoadState,
    pub current_articulation: Option<String>,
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
            current_articulation: None,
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

    /// Set the currently active articulation.
    pub fn set_current_articulation(&mut self, name: Option<String>) {
        self.current_articulation = name;
    }

    /// Clear the instrument.
    pub fn clear(&mut self) {
        self.definition = None;
        self.load_state = InstrumentLoadState::Pending;
        self.current_articulation = None;
    }

    /// Render the instrument view.
    pub fn show(&mut self, ui: &mut Ui, theme: &Theme) {
        ui.heading(
            egui::RichText::new("Instrument")
                .strong()
                .color(theme.text_primary),
        );
        ui.separator();

        match self.load_state {
            InstrumentLoadState::Pending => {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Carregando instrumento…").color(theme.text_secondary),
                );
                ui.add_space(8.0);
            }
            InstrumentLoadState::Loaded => {
                if let Some(ref def) = self.definition {
                    // Instrument name — primary element
                    ui.label(
                        egui::RichText::new(&def.name)
                            .strong()
                            .size(18.0)
                            .color(theme.text_primary),
                    );

                    // Creator and library on the same line
                    let mut creator_line = String::new();
                    if let Some(author) = &def.author {
                        creator_line.push_str(&format!("Criador: {}", author));
                    }
                    if let Some(vendor) = &def.vendor {
                        if !creator_line.is_empty() {
                            creator_line.push_str("  •  ");
                        }
                        creator_line.push_str(&format!("Biblioteca: {}", vendor));
                    }
                    if !creator_line.is_empty() {
                        ui.label(
                            egui::RichText::new(creator_line)
                                .color(theme.text_secondary)
                                .small(),
                        );
                    }

                    // Format and category
                    let mut info_line = String::new();
                    if let Some(category) = &def.category {
                        info_line.push_str(&format!("Categoria: {}", category));
                    }
                    if !info_line.is_empty() {
                        ui.label(
                            egui::RichText::new(info_line)
                                .color(theme.text_secondary)
                                .small(),
                        );
                    }

                    // Stats
                    ui.add_space(4.0);
                    egui::Grid::new("instrument_stats_grid")
                        .num_columns(3)
                        .spacing([16.0, 4.0])
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(format!("Zonas: {}", def.zones.len()))
                                    .color(theme.text_secondary),
                            );
                            ui.label(
                                egui::RichText::new(format!(
                                    "Articulações: {}",
                                    def.articulations.len()
                                ))
                                .color(theme.text_secondary),
                            );
                            ui.label(
                                egui::RichText::new(format!(
                                    "Keyswitches: {}",
                                    def.keyswitches.len()
                                ))
                                .color(theme.text_secondary),
                            );
                            ui.end_row();
                        });

                    // Load state + articulation
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.colored_label(theme.success, "● Carregado");
                        if let Some(ref articulation) = self.current_articulation {
                            ui.separator();
                            ui.label(
                                egui::RichText::new(format!("Articulação: {}", articulation))
                                    .color(theme.accent),
                            );
                        }
                    });
                }
            }
            InstrumentLoadState::Failed => {
                ui.add_space(8.0);
                ui.colored_label(theme.error, "● Falha ao carregar instrumento");
                ui.add_space(8.0);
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
        assert_eq!(view.current_articulation, None);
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

    #[test]
    fn instrument_view_current_articulation() {
        let mut view = InstrumentView::new();
        view.set_current_articulation(Some("Staccato".to_string()));
        assert_eq!(view.current_articulation, Some("Staccato".to_string()));
        view.set_current_articulation(None);
        assert_eq!(view.current_articulation, None);
    }
}
