//! Visual theme for NEXUS Sampler.
//!
//! Professional dark aesthetic inspired by graphite and charcoal,
//! with balanced contrast and a consistent token system.

use egui::{Color32, Stroke};

/// Core color palette for the NEXUS UI.
///
/// All colors are deliberate choices for a professional music production
/// application. No arbitrary gradients or decorative washes.
pub struct Theme {
    /// Background for the main window.
    pub bg_main: Color32,
    /// Background for panels and groups.
    pub bg_panel: Color32,
    /// Background for active/selected items.
    pub bg_active: Color32,
    /// Background for hovered items.
    pub bg_hover: Color32,
    /// Primary text color.
    pub text_primary: Color32,
    /// Secondary text (muted, labels).
    pub text_secondary: Color32,
    /// Accent color for primary actions.
    pub accent: Color32,
    /// Accent hover state.
    pub accent_hover: Color32,
    /// Border color for panels and inputs.
    pub border: Color32,
    /// Border color for focused elements.
    pub border_focused: Color32,
    /// Success / positive state.
    pub success: Color32,
    /// Warning state.
    pub warning: Color32,
    /// Error / negative state.
    pub error: Color32,
    /// Key color: playable notes (main).
    pub key_playable: Color32,
    /// Key color: white keys.
    pub key_white: Color32,
    /// Key color: black keys.
    pub key_black: Color32,
    /// Key color: keyswitch (red).
    pub key_keyswitch: Color32,
    /// Key color: special / alternate mapping (blue).
    pub key_special: Color32,
    /// Key color: selection / highlight (yellow).
    pub key_selected: Color32,
    /// Key color: MIDI activity (green).
    pub key_activity: Color32,
    /// Key color: out of range (gray).
    pub key_out_of_range: Color32,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            bg_main: Color32::from_rgb(18, 18, 20), // almost black, graphite
            bg_panel: Color32::from_rgb(26, 26, 30), // charcoal panel
            bg_active: Color32::from_rgb(40, 40, 46), // active selection
            bg_hover: Color32::from_rgb(34, 34, 40), // hover state
            text_primary: Color32::from_rgb(230, 230, 235),
            text_secondary: Color32::from_rgb(150, 150, 160),
            accent: Color32::from_rgb(120, 160, 210), // professional blue-gray
            accent_hover: Color32::from_rgb(150, 185, 230),
            border: Color32::from_rgb(60, 60, 70),
            border_focused: Color32::from_rgb(120, 160, 210),
            success: Color32::from_rgb(100, 200, 120),
            warning: Color32::from_rgb(220, 180, 80),
            error: Color32::from_rgb(220, 90, 90),
            key_playable: Color32::from_rgb(240, 240, 245),
            key_white: Color32::from_rgb(245, 245, 248),
            key_black: Color32::from_rgb(20, 20, 22),
            key_keyswitch: Color32::from_rgb(220, 80, 80),
            key_special: Color32::from_rgb(100, 150, 220),
            key_selected: Color32::from_rgb(230, 200, 80),
            key_activity: Color32::from_rgb(100, 220, 120),
            key_out_of_range: Color32::from_rgb(50, 50, 55),
        }
    }
}

/// Default stroke for borders.
pub fn border_stroke(theme: &Theme) -> Stroke {
    Stroke::new(1.0, theme.border)
}

/// Focused stroke for active elements.
pub fn focused_stroke(theme: &Theme) -> Stroke {
    Stroke::new(1.5, theme.border_focused)
}
