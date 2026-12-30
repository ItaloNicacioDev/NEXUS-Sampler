//! Articulation view for the PLAY tab.
//!
//! Lists articulations from the instrument definition, shows current
//! articulation, and identifies keyswitch notes with consistent styling.

use crate::ui::theme::Theme;
use egui::Ui;
use nexus_core::{ArticulationDefinition, InstrumentDefinition};
use nexus_instrument_engine::InstrumentEngine;
use nexus_instrument_engine::InstrumentId;

/// View for instrument articulations and keyswitches.
pub struct ArticulationView {
    pub current_articulation: Option<String>,
}

impl Default for ArticulationView {
    fn default() -> Self {
        Self::new()
    }
}

impl ArticulationView {
    pub fn new() -> Self {
        Self {
            current_articulation: None,
        }
    }

    /// Set the active articulation name.
    pub fn set_current_articulation(&mut self, name: Option<String>) {
        self.current_articulation = name;
    }

    /// Render the articulation view.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        theme: &Theme,
        engine: &InstrumentEngine,
        instrument_id: InstrumentId,
    ) {
        ui.heading(
            egui::RichText::new("Articulations")
                .strong()
                .color(theme.text_primary),
        );
        ui.separator();

        let definition = match engine.get_instrument(instrument_id) {
            Some(d) => d.as_ref().clone(),
            None => {
                ui.label(
                    egui::RichText::new("Nenhum instrumento carregado").color(theme.text_secondary),
                );
                return;
            }
        };

        if definition.articulations.is_empty() {
            ui.label(
                egui::RichText::new("Nenhuma articulação definida").color(theme.text_secondary),
            );
        } else {
            egui::Grid::new("articulation_grid")
                .num_columns(3)
                .spacing([20.0, 6.0])
                .show(ui, |ui| {
                    for articulation in &definition.articulations {
                        let is_active =
                            self.current_articulation.as_ref() == Some(&articulation.name);

                        // Articulation name
                        ui.label(egui::RichText::new(&articulation.name).strong().color(
                            if is_active {
                                theme.accent
                            } else {
                                theme.text_primary
                            },
                        ));

                        // Type
                        ui.label(
                            egui::RichText::new(format!("{:?}", articulation.articulation_type))
                                .color(theme.text_secondary),
                        );

                        // Keyswitch
                        if let Some(ks_note) = articulation.keyswitch_note {
                            let ks_def = definition.keyswitches.iter().find(|k| k.note == ks_note);
                            let ks_label = if let Some(kd) = ks_def {
                                format!("KS {} (ch {})", ks_note, kd.channel.unwrap_or(0))
                            } else {
                                format!("KS {}", ks_note)
                            };
                            ui.colored_label(theme.key_keyswitch, ks_label);
                        } else {
                            ui.label(egui::RichText::new("—").color(theme.text_secondary));
                        }

                        ui.end_row();

                        if is_active {
                            ui.colored_label(
                                theme.success,
                                format!("Ativo: {}", articulation.name),
                            );
                        }
                    }
                });
        }

        // Keyswitch summary
        if !definition.keyswitches.is_empty() {
            ui.add_space(4.0);
            ui.separator();
            ui.label(
                egui::RichText::new("Keyswitches")
                    .strong()
                    .color(theme.text_primary),
            );
            for ks in &definition.keyswitches {
                ui.label(format!("Nota {} → {}", ks.note, ks.articulation));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nexus_core::{ArticulationType, KeyswitchDefinition, PlaybackParameters, ZoneDefinition};

    #[test]
    fn articulation_view_default() {
        let view = ArticulationView::new();
        assert_eq!(view.current_articulation, None);
    }

    #[test]
    fn articulation_view_set_current() {
        let mut view = ArticulationView::new();
        view.set_current_articulation(Some("Staccato".to_string()));
        assert_eq!(view.current_articulation, Some("Staccato".to_string()));
    }

    #[test]
    fn articulation_view_has_articulations() {
        let def = nexus_core::InstrumentDefinition {
            name: "Test".to_string(),
            author: None,
            vendor: None,
            category: None,
            product_id: None,
            zones: vec![],
            articulations: vec![ArticulationDefinition {
                name: "Staccato".to_string(),
                articulation_type: ArticulationType::Staccato,
                keyswitch_note: Some(1),
                cc_number: None,
                cc_value: None,
            }],
            velocity_layers: vec![],
            round_robin_groups: vec![],
            keyswitches: vec![KeyswitchDefinition {
                note: 1,
                articulation: "Staccato".to_string(),
                channel: None,
            }],
            envelopes: vec![],
            filters: vec![],
            cc_mappings: vec![],
            playback_params: PlaybackParameters::default(),
        };
        assert_eq!(def.articulations.len(), 1);
        assert_eq!(def.articulations[0].name, "Staccato");
        assert_eq!(def.keyswitches[0].note, 1);
    }
}
