//! Navigation shell: two-tab system (PLAY / BIBLIOTECA) with state preservation.

use crate::ui::theme::Theme;
use egui::{Frame, Response, Ui};

/// The two main application tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppTab {
    #[default]
    Play,
    Biblioteca,
}

impl AppTab {
    /// Icon + label displayed in the tab bar.
    pub fn label(self) -> &'static str {
        match self {
            AppTab::Play => "\u{25B6} Play",
            AppTab::Biblioteca => "\u{1F4DA} Biblioteca",
        }
    }
}

/// Navigation state and rendering for the two-tab shell.
pub struct Navigation {
    pub active_tab: AppTab,
}

impl Default for Navigation {
    fn default() -> Self {
        Self {
            active_tab: AppTab::default(),
        }
    }
}

impl Navigation {
    pub fn new() -> Self {
        Self::default()
    }

    /// Render the tab bar (centered in the top header) and return whether the
    /// active tab changed. Active tab gets an accent underline.
    pub fn show_tab_bar(&mut self, ui: &mut Ui, theme: &Theme) -> bool {
        let mut changed = false;

        ui.horizontal(|ui| {
            ui.add_space(8.0);

            for tab in [AppTab::Play, AppTab::Biblioteca] {
                let is_active = self.active_tab == tab;
                let text_color = if is_active {
                    theme.accent
                } else {
                    theme.text_secondary
                };
                let response = ui
                    .add(
                        egui::Label::new(
                            egui::RichText::new(tab.label())
                                .strong()
                                .size(15.0)
                                .color(text_color),
                        )
                        .sense(egui::Sense::click()),
                    )
                    .on_hover_text(format!("Switch to {} tab", tab.label()));

                if response.clicked() && self.active_tab != tab {
                    self.active_tab = tab;
                    changed = true;
                }

                // Active underline
                if is_active {
                    let tab_rect = response.rect;
                    ui.painter().line_segment(
                        [
                            egui::pos2(tab_rect.left(), tab_rect.bottom() - 2.0),
                            egui::pos2(tab_rect.right(), tab_rect.bottom() - 2.0),
                        ],
                        egui::Stroke::new(2.0_f32, theme.accent),
                    );
                }

                ui.add_space(16.0);
            }
        });

        changed
    }

    /// Render a frame with the panel styling for content areas.
    pub fn show_content_frame(
        &self,
        ui: &mut Ui,
        theme: &Theme,
        add_contents: impl FnOnce(&mut Ui),
    ) {
        Frame::none()
            .inner_margin(12.0)
            .stroke(theme.border_stroke())
            .fill(theme.bg_panel)
            .show(ui, |ui| {
                add_contents(ui);
            });
    }
}
