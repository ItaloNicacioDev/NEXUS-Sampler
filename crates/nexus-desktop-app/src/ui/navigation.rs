//! Navigation shell: two-tab system (PLAY / BIBLIOTECA) with state preservation.

use crate::ui::theme::{border_stroke, focused_stroke, Theme};
use egui::{Frame, Response, Ui};

/// The two main application tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppTab {
    #[default]
    Play,
    Biblioteca,
}

impl AppTab {
    /// Label displayed in the tab bar.
    pub fn label(self) -> &'static str {
        match self {
            AppTab::Play => "PLAY",
            AppTab::Biblioteca => "BIBLIOTECA",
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

    /// Render the tab bar and return whether the active tab changed.
    pub fn show_tab_bar(&mut self, ui: &mut Ui, theme: &Theme) -> bool {
        let mut changed = false;
        let available_width = ui.available_width() / 2.0;

        for tab in [AppTab::Play, AppTab::Biblioteca] {
            let is_active = self.active_tab == tab;
            let response = ui
                .add_sized(
                    [available_width, 32.0],
                    egui::SelectableLabel::new(is_active, tab.label()),
                )
                .on_hover_text(format!("Switch to {} tab", tab.label()));

            if response.clicked() {
                if self.active_tab != tab {
                    self.active_tab = tab;
                    changed = true;
                }
            }
        }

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
            .stroke(border_stroke(theme))
            .fill(theme.bg_panel)
            .show(ui, |ui| {
                add_contents(ui);
            });
    }
}
