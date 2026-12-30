//! Parameter panel for the PLAY tab.
//!
//! Displays controllable parameters from instrument `cc_mappings` and
//! `playback_params`, plus ADSR envelope from `envelopes`.
//! Changes are sent as MIDI CC to the instrument engine.

use crate::ui::theme::Theme;
use egui::Ui;
use nexus_core::{CcMapping, EnvelopeDefinition, PlaybackParameters};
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
    Attack,
    Decay,
    Sustain,
    Release,
    Cc(u8),
}

/// Parameter panel showing instrument controls.
pub struct ParameterPanel {
    pub parameters: Vec<ControllableParameter>,
    pub show_numeric_input: bool,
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
            show_numeric_input: false,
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

        // ADSR envelope from first envelope definition (if any)
        if let Some(env) = def.envelopes.first() {
            self.parameters.push(ControllableParameter {
                name: "Attack".to_string(),
                value: env.attack_secs,
                min: 0.0,
                max: 10.0,
                kind: ParameterKind::Attack,
            });
            self.parameters.push(ControllableParameter {
                name: "Decay".to_string(),
                value: env.decay_secs,
                min: 0.0,
                max: 10.0,
                kind: ParameterKind::Decay,
            });
            self.parameters.push(ControllableParameter {
                name: "Sustain".to_string(),
                value: env.sustain_level,
                min: 0.0,
                max: 1.0,
                kind: ParameterKind::Sustain,
            });
            self.parameters.push(ControllableParameter {
                name: "Release".to_string(),
                value: env.release_secs,
                min: 0.0,
                max: 10.0,
                kind: ParameterKind::Release,
            });
        }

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

    /// Toggle numeric input mode.
    pub fn toggle_numeric_input(&mut self) {
        self.show_numeric_input = !self.show_numeric_input;
    }

    /// Render the parameter panel.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        theme: &Theme,
        engine: &InstrumentEngine,
        instrument_id: InstrumentId,
    ) {
        ui.heading(egui::RichText::new("Parameters").strong().color(theme.text_primary));
        ui.separator();

        egui::Grid::new("parameter_grid")
            .num_columns(3)
            .spacing([20.0, 6.0])
            .show(ui, |ui| {
                for i in 0..self.parameters.len() {
                    let param = &self.parameters[i];
                    let kind = param.kind;

                    ui.label(
                        egui::RichText::new(&param.name)
                            .color(theme.text_primary),
                    );

                    // Slider for value
                    let mut value = param.value;
                    let response = ui.add(
                        egui::Slider::new(&mut value, param.min..=param.max)
                            .show_value(false),
                    );
                    if response.changed() {
                        self.parameters[i].value = value;
                        if let ParameterKind::Cc(cc_num) = kind {
                            let _ = engine.process_cc(
                                instrument_id,
                                cc_num,
                                (value * 127.0) as u8,
                            );
                        }
                    }

                    // Value display
                    ui.label(
                        egui::RichText::new(format!("{:.2}", self.parameters[i].value))
                            .color(theme.text_secondary),
                    );
                    ui.end_row();
                }
            });

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button(if self.show_numeric_input {
                "Ocultar entrada numérica"
            } else {
                "Entrada numérica"
            }).clicked() {
                self.show_numeric_input = !self.show_numeric_input;
            }
        });

        if self.show_numeric_input {
            ui.add_space(4.0);
            for param in &self.parameters {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(&param.name)
                            .color(theme.text_secondary)
                            .small(),
                    );
                    let mut value = param.value;
                    let response = ui.add(
                        egui::DragValue::new(&mut value)
                            .speed(0.01)
                            .clamp_range(param.min..=param.max),
                    );
                    if response.changed() {
                        // Note: numeric input changes are local only;
                        // CC sending is handled via slider interaction
                        let _ = value;
                    }
                });
            }
        }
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
        assert!(!panel.show_numeric_input);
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
            envelopes: vec![EnvelopeDefinition {
                attack_secs: 0.1,
                decay_secs: 0.3,
                sustain_level: 0.7,
                release_secs: 0.5,
            }],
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
        // 5 playback params + 4 ADSR + 1 CC mapping = 10
        assert_eq!(panel.parameters.len(), 10);
        let volume = panel
            .parameters
            .iter()
            .find(|p| p.name == "Volume")
            .unwrap();
        assert!((volume.value - 0.8).abs() < 0.001);
        let attack = panel
            .parameters
            .iter()
            .find(|p| p.name == "Attack")
            .unwrap();
        assert!((attack.value - 0.1).abs() < 0.001);
        let release = panel
            .parameters
            .iter()
            .find(|p| p.name == "Release")
            .unwrap();
        assert!((release.value - 0.5).abs() < 0.001);
    }

    #[test]
    fn parameter_panel_toggle_numeric_input() {
        let mut panel = ParameterPanel::new();
        assert!(!panel.show_numeric_input);
        panel.toggle_numeric_input();
        assert!(panel.show_numeric_input);
        panel.toggle_numeric_input();
        assert!(!panel.show_numeric_input);
    }
}
