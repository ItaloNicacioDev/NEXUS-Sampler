//! Sound panel component for the main area.
//!
//! Displays sound processing blocks: Source, Filter, Envelope, Effects,
//! plus Mod/velocity and quick knobs for Volume.

use crate::ui::play::knob::Knob;
use crate::ui::theme::Theme;
use egui::Ui;

/// A sound processing block (Source, Filter, Envelope, Effects).
pub struct SoundBlock {
    pub name: String,
    pub enabled: bool,
    pub params: Vec<Knob>,
}

impl SoundBlock {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            enabled: true,
            params: Vec::new(),
        }
    }

    pub fn with_knob(mut self, knob: Knob) -> Self {
        self.params.push(knob);
        self
    }

    /// Render the block.
    pub fn show(&mut self, ui: &mut Ui, theme: &Theme) {
        egui::Frame::none()
            .fill(theme.bg_panel)
            .stroke(egui::Stroke::new(1.0_f32, theme.border))
            .inner_margin(10.0)
            .show(ui, |ui| {
                // Header with name and enable toggle
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(&self.name)
                            .strong()
                            .color(theme.text_primary),
                    );
                    ui.separator();
                    if ui
                        .checkbox(&mut self.enabled, "")
                        .clicked()
                    {
                        self.enabled = !self.enabled;
                    }
                });
                ui.separator();

                if !self.enabled {
                    ui.label(
                        egui::RichText::new("Disabled")
                            .color(theme.text_disabled)
                            .small(),
                    );
                    return;
                }

                // Knobs row
                if self.params.is_empty() {
                    ui.label(egui::RichText::new("No parameters").color(theme.text_secondary));
                } else {
                    ui.horizontal(|ui| {
                        for knob in &mut self.params {
                            knob.show(ui, theme);
                            ui.add_space(8.0);
                        }
                    });
                }
            });
        ui.add_space(4.0);
    }
}

/// Sound panel with source, filter, envelope, effects blocks.
pub struct SoundPanel {
    pub source_block: SoundBlock,
    pub filter_block: SoundBlock,
    pub envelope_block: SoundBlock,
    pub effects_block: SoundBlock,
    pub quick_knobs: Vec<Knob>,
}

impl Default for SoundPanel {
    fn default() -> Self {
        Self::new()
    }
}

impl SoundPanel {
    pub fn new() -> Self {
        Self {
            source_block: SoundBlock::new("Source"),
            filter_block: SoundBlock::new("Filter"),
            envelope_block: SoundBlock::new("Envelope"),
            effects_block: SoundBlock::new("Effects"),
            quick_knobs: Vec::new(),
        }
    }

    /// Build quick knobs from parameters.
    pub fn build_quick_knobs(&mut self, params: Vec<Knob>) {
        self.quick_knobs = params;
    }

    /// Render the sound panel.
    pub fn show(&mut self, ui: &mut Ui, theme: &Theme) {
        ui.heading(
            egui::RichText::new("Sound Panel")
                .strong()
                .color(theme.text_primary),
        );
        ui.separator();

        // Top row: Source, Filter
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                self.source_block.show(ui, theme);
            });
            ui.add_space(8.0);
            ui.vertical(|ui| {
                self.filter_block.show(ui, theme);
            });
        });

        ui.add_space(8.0);

        // Bottom row: Envelope, Effects
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                self.envelope_block.show(ui, theme);
            });
            ui.add_space(8.0);
            ui.vertical(|ui| {
                self.effects_block.show(ui, theme);
            });
        });

        ui.add_space(8.0);

        // Quick knobs row
        if !self.quick_knobs.is_empty() {
            ui.label(
                egui::RichText::new("Quick Controls")
                    .strong()
                    .color(theme.text_primary),
            );
            ui.separator();
            ui.horizontal(|ui| {
                for knob in &mut self.quick_knobs {
                    knob.show(ui, theme);
                    ui.add_space(12.0);
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_panel_default() {
        let panel = SoundPanel::new();
        assert!(panel.source_block.enabled);
        assert!(panel.filter_block.enabled);
        assert!(panel.envelope_block.enabled);
        assert!(panel.effects_block.enabled);
    }

    #[test]
    fn sound_block_create() {
        let block = SoundBlock::new("Test");
        assert_eq!(block.name, "Test");
        assert!(block.enabled);
        assert!(block.params.is_empty());
    }
}
