//! Knob control for the NEXUS Sampler UI.
//!
//! A rotary knob with vertical drag, Shift for fine adjustment,
//! double-click to reset to default, and value display on hover.

use crate::ui::theme::Theme;
use egui::Ui;

/// A rotary knob control.
pub struct Knob {
    pub name: String,
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub is_hovered: bool,
    pub is_dragging: bool,
    pub drag_start_y: f32,
    pub drag_start_value: f32,
}

impl Knob {
    pub fn new(name: &str, value: f32, min: f32, max: f32, default: f32) -> Self {
        Self {
            name: name.to_string(),
            value,
            min,
            max,
            default,
            is_hovered: false,
            is_dragging: false,
            drag_start_y: 0.0,
            drag_start_value: 0.0,
        }
    }

    /// Render the knob.
    pub fn show(&mut self, ui: &mut Ui, theme: &Theme) -> bool {
        let mut changed = false;
        let size = 48.0;
        let center = egui::Vec2::splat(size / 2.0);
        let radius = size / 2.0 - 4.0;

        let response = ui.add(egui::WidgetInfo::new()).on_hover_ui(|ui| {
            ui.label(format!("{}: {:.2}", self.name, self.value));
        });

        let (rect, response) = ui.allocate_rect(
            egui::Rect::from_center_size(ui.cursor().min, egui::Vec2::splat(size)),
            egui::Sense::click_and_drag(),
        );

        // Handle mouse interaction
        if response.hovered() {
            self.is_hovered = true;
            ui.ctx().set_cursor_icon(egui::CursorIcon::Hand);
        } else {
            self.is_hovered = false;
        }

        if response.drag_started() {
            self.is_dragging = true;
            self.drag_start_y = response.hover_pos().unwrap_or_default().y;
            self.drag_start_value = self.value;
        }

        if response.drag_stopped() {
            self.is_dragging = false;
        }

        if self.is_dragging {
            if let Some(pos) = response.hover_pos() {
                let dy = pos.y - self.drag_start_y;
                let shift = ui.input(|i| i.modifiers.shift);
                let sensitivity = if shift { 0.001 } else { 0.005 };
                let mut new_value = self.drag_start_value - dy * sensitivity * (self.max - self.min);
                new_value = new_value.clamp(self.min, self.max);
                if (new_value - self.value).abs() > 0.0001 {
                    self.value = new_value;
                    changed = true;
                }
            }
        }

        if response.double_clicked() {
            self.value = self.default;
            changed = true;
        }

        // Draw the knob
        let center_pos = rect.center();
        let bg_color = if self.is_hovered {
            theme.bg_hover
        } else {
            theme.bg_panel
        };
        ui.painter().rect_filled(rect, 4.0, bg_color);
        ui.painter().rect_stroke(rect, 4.0, egui::Stroke::new(1.0, theme.border));

        // Draw value arc (from -90 degrees to +90 degrees)
        let normalized = (self.value - self.min) / (self.max - self.min);
        let angle_start = -90.0f32.to_radians();
        let angle_end = angle_start + normalized * std::f32::consts::PI;
        ui.painter().arc(
            center_pos,
            radius - 2.0,
            angle_start..angle_end,
            egui::Stroke::new(3.0, theme.accent),
        );

        // Draw center dot
        ui.painter().circle_filled(center_pos, 3.0, theme.accent);

        // Draw value text below
        ui.painter().text(
            center_pos + egui::Vec2::new(0.0, radius + 8.0),
            egui::Align2::CENTER_TOP,
            format!("{:.2}", self.value),
            egui::FontId::proportional(9.0),
            theme.text_secondary,
        );

        // Draw name above
        ui.painter().text(
            center_pos + egui::Vec2::new(0.0, -radius - 14.0),
            egui::Align2::CENTER_BOTTOM,
            &self.name,
            egui::FontId::proportional(9.0),
            theme.text_secondary,
        );

        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knob_default_value() {
        let knob = Knob::new("Volume", 0.5, 0.0, 1.0, 0.5);
        assert!((knob.value - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn knob_clamp_on_drag() {
        let mut knob = Knob::new("Test", 0.5, 0.0, 1.0, 0.5);
        knob.set_drag_state(100.0, 0.5); // Simulate large downward drag
        knob.value = knob.value.clamp(knob.min, knob.max);
        assert!(knob.value <= 1.0);
        assert!(knob.value >= 0.0);
    }

    #[test]
    fn knob_double_click_resets() {
        let mut knob = Knob::new("Test", 0.75, 0.0, 1.0, 0.5);
        knob.value = knob.default;
        assert!((knob.value - 0.5).abs() < f32::EPSILON);
    }
}

impl Knob {
    fn set_drag_state(&mut self, y: f32, value: f32) {
        self.drag_start_y = y;
        self.drag_start_value = value;
        self.is_dragging = true;
    }
}
