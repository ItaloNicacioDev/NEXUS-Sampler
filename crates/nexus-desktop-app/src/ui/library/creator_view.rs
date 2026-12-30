//! Creator view for the BIBLIOTECA tab.
//!
//! Shows creator details with cover art fallback and library count.

use crate::ui::library::models::Creator;
use crate::ui::theme::Theme;
use egui::Ui;

/// View showing a creator's libraries.
pub struct CreatorView {
    pub creator: Option<Creator>,
}

impl Default for CreatorView {
    fn default() -> Self {
        Self::new()
    }
}

impl CreatorView {
    pub fn new() -> Self {
        Self { creator: None }
    }

    pub fn set_creator(&mut self, creator: Creator) {
        self.creator = Some(creator);
    }

    pub fn show(&self, ui: &mut Ui, theme: &Theme) {
        ui.heading(
            egui::RichText::new("Criador")
                .strong()
                .color(theme.text_primary),
        );
        ui.separator();

        if let Some(c) = &self.creator {
            // Cover art area with fallback
            egui::Frame::none()
                .fill(theme.bg_surface)
                .stroke(theme.border_stroke())
                .inner_margin(16.0)
                .show(ui, |ui| {
                    if let Some(cover) = &c.cover_path {
                        ui.label(
                            egui::RichText::new(format!("Capa: {:?}", cover))
                                .color(theme.text_secondary)
                                .small(),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new("Sem capa disponível")
                                .color(theme.text_disabled)
                                .small(),
                        );
                    }
                });

            ui.add_space(8.0);

            ui.label(
                egui::RichText::new(&c.name)
                    .strong()
                    .size(20.0)
                    .color(theme.text_primary),
            );

            ui.label(format!("Bibliotecas: {}", c.library_ids.len()));
        } else {
            ui.label(egui::RichText::new("Nenhum criador selecionado").color(theme.text_secondary));
        }
    }
}
