//! Instrument list for the BIBLIOTECA tab.
//!
//! Shows instruments with visual states: normal, hover, selected, loading,
//! loaded, failure.

use crate::ui::library::models::BrowserInstrument;
use crate::ui::theme::Theme;
use egui::Ui;

/// Visual state of an instrument in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstrumentItemState {
    Normal,
    Hover,
    Selected,
    Loading,
    Loaded,
    Failure,
}

/// List of instruments in a category.
pub struct InstrumentList {
    pub instruments: Vec<BrowserInstrument>,
    pub selected: Option<String>,
    pub states: Vec<(String, InstrumentItemState)>,
}

impl Default for InstrumentList {
    fn default() -> Self {
        Self::new()
    }
}

impl InstrumentList {
    pub fn new() -> Self {
        Self {
            instruments: Vec::new(),
            selected: None,
            states: Vec::new(),
        }
    }

    pub fn set_instruments(&mut self, instruments: Vec<BrowserInstrument>) {
        self.instruments = instruments;
        self.states = self
            .instruments
            .iter()
            .map(|i| (i.id.clone(), InstrumentItemState::Normal))
            .collect();
    }

    /// Set the state of a specific instrument.
    pub fn set_instrument_state(&mut self, id: &str, state: InstrumentItemState) {
        if let Some(entry) = self.states.iter_mut().find(|(i, _)| i == id) {
            entry.1 = state;
        }
    }

    /// Get the state of a specific instrument.
    pub fn instrument_state(&self, id: &str) -> InstrumentItemState {
        self.states
            .iter()
            .find(|(i, _)| i == id)
            .map(|(_, s)| *s)
            .unwrap_or(InstrumentItemState::Normal)
    }

    pub fn show(&mut self, ui: &mut Ui, theme: &Theme) -> Option<String> {
        ui.heading(
            egui::RichText::new("Instrumentos")
                .strong()
                .color(theme.text_primary),
        );
        ui.separator();

        let mut load_instrument: Option<String> = None;

        // Clone instrument data first to avoid borrow conflicts
        let instrument_data: Vec<(String, String, String)> = self
            .instruments
            .iter()
            .map(|i| (i.id.clone(), i.name.clone(), i.format.clone()))
            .collect();

        for (id, name, format) in &instrument_data {
            let is_selected = self.selected.as_ref() == Some(id);
            let state = self.instrument_state(id);

            let text_color = match state {
                InstrumentItemState::Selected => theme.accent,
                InstrumentItemState::Loading => theme.warning,
                InstrumentItemState::Loaded => theme.success,
                InstrumentItemState::Failure => theme.error,
                InstrumentItemState::Hover => theme.text_primary,
                InstrumentItemState::Normal => theme.text_primary,
            };

            let response = ui
                .selectable_label(is_selected, name)
                .on_hover_text(format!("{} - {}", name, format));

            if response.hovered() && !is_selected {
                self.set_instrument_state(id, InstrumentItemState::Hover);
            } else if !is_selected && state == InstrumentItemState::Hover {
                self.set_instrument_state(id, InstrumentItemState::Normal);
            }

            if response.clicked() {
                self.selected = Some(id.clone());
                load_instrument = Some(id.clone());
            }

            // State indicator
            let state_label = match state {
                InstrumentItemState::Loading => "Carregando…",
                InstrumentItemState::Loaded => "Carregado",
                InstrumentItemState::Failure => "Falha",
                _ => "",
            };
            if !state_label.is_empty() {
                ui.colored_label(
                    match state {
                        InstrumentItemState::Loading => theme.warning,
                        InstrumentItemState::Loaded => theme.success,
                        InstrumentItemState::Failure => theme.error,
                        _ => theme.text_secondary,
                    },
                    state_label,
                );
            }

            ui.label(egui::RichText::new(format!("{} ({})", name, format)).color(text_color));
        }

        if self.instruments.is_empty() {
            ui.label(
                egui::RichText::new("Nenhum instrumento disponível").color(theme.text_secondary),
            );
        }

        load_instrument
    }
}
