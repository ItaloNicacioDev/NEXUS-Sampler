//! Shared label component.

use crate::ui::theme::Theme;
use egui::Ui;

/// A muted secondary label.
pub fn muted_label(ui: &mut Ui, theme: &Theme, text: &str) {
    ui.label(egui::RichText::new(text).color(theme.text_secondary));
}

/// A primary label.
pub fn primary_label(ui: &mut Ui, theme: &Theme, text: &str) {
    ui.label(egui::RichText::new(text).color(theme.text_primary));
}
