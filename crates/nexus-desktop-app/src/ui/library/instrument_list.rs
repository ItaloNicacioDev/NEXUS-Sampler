//! Instrument list for the BIBLIOTECA tab.

use crate::ui::library::models::BrowserInstrument;
use crate::ui::theme::Theme;
use egui::Ui;

/// List of instruments in a category.
pub struct InstrumentList {
    pub instruments: Vec<BrowserInstrument>,
    pub selected: Option<String>,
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
        }
    }

    pub fn set_instruments(&mut self, instruments: Vec<BrowserInstrument>) {
        self.instruments = instruments;
    }

    pub fn show(&mut self, ui: &mut Ui, theme: &Theme) -> Option<String> {
        ui.heading(egui::RichText::new("Instrumentos").color(theme.text_primary));
        ui.separator();

        let mut load_instrument: Option<String> = None;

        for inst in &self.instruments {
            let is_selected = self.selected.as_ref() == Some(&inst.id);
            let response = if is_selected {
                ui.selectable_label(true, &inst.name)
            } else {
                ui.selectable_label(false, &inst.name)
            };
            if response.clicked() {
                self.selected = Some(inst.id.clone());
                load_instrument = Some(inst.id.clone());
            }
            ui.label(format!("{} ({})", inst.name, inst.format));
        }

        if self.instruments.is_empty() {
            ui.label(
                egui::RichText::new("Nenhum instrumento disponível").color(theme.text_secondary),
            );
        }

        load_instrument
    }
}
