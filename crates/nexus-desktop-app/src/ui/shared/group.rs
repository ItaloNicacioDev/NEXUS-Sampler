//! Shared group component.

use crate::ui::theme::Theme;
use egui::Ui;

/// A bordered group panel with a title.
pub fn panel_group(ui: &mut Ui, theme: &Theme, title: &str, add_contents: impl FnOnce(&mut Ui)) {
    egui::Frame::none()
        .inner_margin(10.0)
        .stroke(crate::ui::theme::border_stroke(theme))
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
