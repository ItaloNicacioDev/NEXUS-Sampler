//! Parameter panel for the PLAY tab.
//!
//! Displays controllable parameters from instrument `cc_mappings` and
//! `playback_params`. Changes are sent as MIDI CC to the instrument engine.

use crate::ui::theme::{border_stroke, focused_stroke, Theme};
use egui::Ui;
use nexus_core::{CcMapping, PlaybackParameters};
use nexus_instrument_engine::InstrumentEngine;
use nexus_instrument_engine::InstrumentId;

/// A single controllable parameter.
#[derive(Debug, Clone)]
pub struct ControllableParameter {
    pub name: String,
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub kind: ParameterKind,
}

/// Kind of parameter for display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterKind {
    Volume,
    Pan,
    Transpose,
    Tune,
    Polyphony,
    Cc(u8),
}

/// Parameter panel showing instrument controls.
pub struct ParameterPanel {
    pub parameters: Vec<ControllableParameter>,
}

impl Default for ParameterPanel {
    fn default() -> Self {
        Self::new()
    }
}

impl ParameterPanel {
    pub fn new() -> Self {
        Self {
            parameters: Vec::new(),
        }
    }

    /// Build parameters from instrument definition.
    pub fn from_instrument(&mut self, def: &nexus_core::InstrumentDefinition) {
        self.parameters.clear();

        // Global playback parameters
        self.parameters.push(ControllableParameter {
            name: "Volume".to_string(),
            value: def.playback_params.volume,
            min: 0.0,
            max: 2.0,
            kind: ParameterKind::Volume,
        });
        self.parameters.push(ControllableParameter {
            name: "Pan".to_string(),
            value: def.playback_params.pan,
            min: -1.0,
            max: 1.0,
            kind: ParameterKind::Pan,
        });
        self.parameters.push(ControllableParameter {
            name: "Transpose".to_string(),
            value: def.playback_params.transpose as f32,
            min: -48.0,
            max: 48.0,
            kind: ParameterKind::Transpose,
        });
        self.parameters.push(ControllableParameter {
            name: "Tune".to_string(),
            value: def.playback_params.tune,
            min: -100.0,
            max: 100.0,
            kind: ParameterKind::Tune,
        });
        self.parameters.push(ControllableParameter {
            name: "Polyphony".to_string(),
            value: def.playback_params.polyphony as f32,
            min: 1.0,
            max: 256.0,
            kind: ParameterKind::Polyphony,
        });

        // CC-mapped parameters
        for cc in &def.cc_mappings {
            self.parameters.push(ControllableParameter {
                name: cc.parameter_name.clone(),
                value: (cc.min_value + cc.max_value) / 2.0,
                min: cc.min_value,
                max: cc.max_value,
                kind: ParameterKind::Cc(cc.cc_number),
            });
        }
    }

    /// Render the parameter panel.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        theme: &Theme,
        engine: &InstrumentEngine,
        instrument_id: InstrumentId,
    ) {
        ui.heading(egui::RichText::new("Parameters").color(theme.text_primary));
        ui.separator();

        egui::Grid::new("parameter_grid")
            .num_columns(3)
            .spacing([20.0, 4.0])
            .show(ui, |ui| {
                for i in 0..self.parameters.len() {
                    let param = &self.parameters[i];
                    let kind = param.kind;
                    ui.label(egui::RichText::new(&param.name).color(theme.text_primary));

                    // Slider for value
                    let mut value = param.value;
                    let response = ui.add(egui::Slider::new(&mut value, param.min..=param.max));
                    if response.changed() {
                        self.parameters[i].value = value;
                        if let ParameterKind::Cc(cc_num) = kind {
                            let _ = engine.process_cc(instrument_id, cc_num, (value * 127.0) as u8);
                        }
                    }

                    ui.label(
                        egui::RichText::new(format!("{:.2}", self.parameters[i].value))
                            .color(theme.text_secondary),
                    );
                    ui.end_row();
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nexus_core::ZoneDefinition;

    #[test]
    fn parameter_panel_default() {
        let panel = ParameterPanel::new();
        assert!(panel.parameters.is_empty());
    }

    #[test]
    fn parameter_panel_from_instrument() {
        let mut panel = ParameterPanel::new();
        let def = nexus_core::InstrumentDefinition {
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
            cc_mappings: vec![CcMapping {
                cc_number: 64,
                parameter_name: "sustain".to_string(),
                min_value: 0.0,
                max_value: 1.0,
            }],
            playback_params: PlaybackParameters {
                volume: 0.8,
                pan: 0.1,
                transpose: 2,
                tune: 5.0,
                polyphony: 32,
                ..PlaybackParameters::default()
            },
        };
        panel.from_instrument(&def);
        assert!(!panel.parameters.is_empty());
        // Should have 5 playback params + 1 CC mapping = 6
        assert_eq!(panel.parameters.len(), 6);
        let volume = panel
            .parameters
            .iter()
            .find(|p| p.name == "Volume")
            .unwrap();
        assert!((volume.value - 0.8).abs() < 0.001);
    }
}
