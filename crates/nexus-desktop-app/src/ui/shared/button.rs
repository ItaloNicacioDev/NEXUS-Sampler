//! Shared button component.

use crate::ui::theme::Theme;
use egui::Ui;

/// A styled button with theme colors.
pub fn themed_button(ui: &mut Ui, theme: &Theme, text: &str) -> egui::Response {
    let button = egui::Button::new(text)
        .fill(theme.accent)
        .stroke(theme.focused_stroke());
    ui.add(button)
}

/// A muted secondary label.
pub fn muted_label(ui: &mut Ui, theme: &Theme, text: &str) {
    ui.label(egui::RichText::new(text).color(theme.text_secondary));
}

/// A section group with header and border.
pub fn section_group(ui: &mut Ui, theme: &Theme, title: &str, add_contents: impl FnOnce(&mut Ui)) {
    egui::Frame::none()
        .inner_margin(8.0)
        .stroke(theme.border_stroke())
        .fill(theme.bg_panel)
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(title)
                    .strong()
                    .color(theme.text_primary),
            );
            ui.separator();
            add_contents(ui);
        });
}
