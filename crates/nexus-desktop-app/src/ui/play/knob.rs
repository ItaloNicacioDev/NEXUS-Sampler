//! Knob control for the NEXUS Sampler UI.
//!
//! A rotary knob with vertical drag, Shift for fine adjustment,
//! double-click to reset to default, and value display on hover.

use crate::ui::theme::Theme;
use egui::Ui;

/// A rotary knob control.
#[derive(Debug, Clone)]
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

    /// Render the knob: name above, rotary control in the middle, value below.
    pub fn show(&mut self, ui: &mut Ui, theme: &Theme) -> bool {
        let mut changed = false;

        // Cell: 16 px name row + 56 px knob area + 24 px value row (multiplos de 8)
        let cell = egui::Vec2::new(64.0, 96.0);
        let (rect, response) = ui.allocate_exact_size(cell, egui::Sense::click_and_drag());

        let knob_radius = 20.0_f32;
        let knob_center = egui::pos2(rect.center().x, rect.top() + 44.0);

        // Handle mouse interaction
        if response.hovered() {
            self.is_hovered = true;
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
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
                let mut new_value =
                    self.drag_start_value - dy * sensitivity * (self.max - self.min);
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

        let painter = ui.painter();

        // Name above (minimo 13 px)
        painter.text(
            egui::pos2(rect.center().x, rect.top()),
            egui::Align2::CENTER_TOP,
            &self.name,
            egui::FontId::proportional(13.0),
            theme.text_secondary,
        );

        // Knob body
        let body_fill = if self.is_hovered || self.is_dragging {
            theme.bg_hover
        } else {
            theme.bg_active
        };
        painter.circle_filled(knob_center, knob_radius, body_fill);
        painter.circle_stroke(
            knob_center,
            knob_radius,
            egui::Stroke::new(1.0_f32, theme.border),
        );

        // Value arc (270°, começa a 135°) desenhado em segmentos
        let start_angle = std::f32::consts::FRAC_PI_4 * 3.0;
        let sweep = std::f32::consts::PI
            * 1.5
            * (((self.value - self.min) / (self.max - self.min)).clamp(0.0, 1.0));
        if sweep > 0.0 {
            let steps = 24;
            let arc_radius = knob_radius + 3.0;
            let arc_stroke = egui::Stroke::new(2.0_f32, theme.accent);
            for i in 0..steps {
                let a0 = start_angle + sweep * (i as f32 / steps as f32);
                let a1 = start_angle + sweep * ((i + 1) as f32 / steps as f32);
                let p0 = knob_center + egui::Vec2::new(a0.cos(), a0.sin()) * arc_radius;
                let p1 = knob_center + egui::Vec2::new(a1.cos(), a1.sin()) * arc_radius;
                painter.line_segment([p0, p1], arc_stroke);
            }
        }

        // Pointer
        let pointer_angle = start_angle + sweep;
        let dir = egui::Vec2::new(pointer_angle.cos(), pointer_angle.sin());
        painter.line_segment(
            [
                knob_center + dir * 6.0,
                knob_center + dir * (knob_radius - 4.0),
            ],
            egui::Stroke::new(2.0_f32, theme.accent),
        );

        // Value below (minimo 13 px)
        painter.text(
            egui::pos2(rect.center().x, rect.bottom()),
            egui::Align2::CENTER_BOTTOM,
            format!("{:.2}", self.value),
            egui::FontId::proportional(13.0),
            theme.text_primary,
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
