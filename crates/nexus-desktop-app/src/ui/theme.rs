//! Visual theme and design tokens for NEXUS Sampler.
//!
//! All visual values are centralized here as design tokens. No component
//! should invent colors, spacing, or dimensions arbitrarily.

use std::collections::BTreeMap;

use egui::{Color32, FontId, Stroke};

/// Visual theme variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ThemeVariant {
    Dark,
    Light,
}

impl Default for ThemeVariant {
    fn default() -> Self {
        Self::Dark
    }
}

impl ThemeVariant {
    pub fn label(self) -> &'static str {
        match self {
            ThemeVariant::Dark => "Escuro",
            ThemeVariant::Light => "Claro",
        }
    }
}

/// Core color palette for the NEXUS UI.
///
/// Inspired by graphite, charcoal, and black-blue. Moderate contrast,
/// professional aesthetic for music production software.
#[derive(Debug, Clone)]
pub struct Theme {
    /// Variant (dark/light).
    pub variant: ThemeVariant,
    /// Background principal da janela.
    pub bg_main: Color32,
    /// Background secundário para painéis e grupos.
    pub bg_panel: Color32,
    /// Background para item ativo/selecionado.
    pub bg_active: Color32,
    /// Background para item com hover.
    pub bg_hover: Color32,
    /// Surface elevada (modal, dropdown, tooltip).
    pub bg_surface: Color32,
    /// Surface ainda mais elevada (notificação, popover).
    pub bg_surface_elevated: Color32,
    /// Cor de borda padrão.
    pub border: Color32,
    /// Cor de borda para elemento focado.
    pub border_focused: Color32,
    /// Texto primário.
    pub text_primary: Color32,
    /// Texto secundário (rótulos, legendas).
    pub text_secondary: Color32,
    /// Texto desativado.
    pub text_disabled: Color32,
    /// Cor de destaque para ações primárias.
    pub accent: Color32,
    /// Cor de destaque no estado hover.
    pub accent_hover: Color32,
    /// Estado de sucesso.
    pub success: Color32,
    /// Estado de aviso.
    pub warning: Color32,
    /// Estado de erro.
    pub error: Color32,
    /// Cor da tecla: notas tocáveis (branca).
    pub key_white: Color32,
    /// Cor da tecla preta.
    pub key_black: Color32,
    /// Cor da tecla: keyswitch (vermelho).
    pub key_keyswitch: Color32,
    /// Cor da tecla: mapeamento especial (azul).
    pub key_special: Color32,
    /// Cor da tecla: seleção/destaque (amarelo).
    pub key_selected: Color32,
    /// Cor da tecla: atividade MIDI (verde).
    pub key_activity: Color32,
    /// Cor da tecla: fora do alcance (cinza).
    pub key_out_of_range: Color32,
    /// Cor da tecla pressionada (sobreposta).
    pub key_pressed: Color32,
}

/// Escala de espaçamento (em pixels).
#[derive(Debug, Clone, Copy)]
pub struct Spacing {
    pub xs: f32,  // 4
    pub sm: f32,  // 8
    pub md: f32,  // 12
    pub lg: f32,  // 16
    pub xl: f32,  // 24
    pub xxl: f32, // 32
}

/// Raio de borda.
#[derive(Debug, Clone, Copy)]
pub struct BorderRadius {
    pub sm: f32, // 2
    pub md: f32, // 4
    pub lg: f32, // 6
    pub xl: f32, // 8
}

/// Dimensões de controle.
#[derive(Debug, Clone, Copy)]
pub struct ControlDims {
    pub button_height: f32,             // 28
    pub input_height: f32,              // 24
    pub slider_height: f32,             // 16
    pub icon_size: f32,                 // 16
    pub keyboard_key_width: f32,        // 24
    pub keyboard_key_height: f32,       // 110
    pub keyboard_black_key_width: f32,  // 15
    pub keyboard_black_key_height: f32, // 70
}

/// Tipografia.
#[derive(Debug, Clone)]
pub struct Typography {
    pub body: FontId,
    pub body_small: FontId,
    pub heading: FontId,
    pub heading_small: FontId,
    pub mono: FontId,
}

/// Acessório de tokens de design para uso em componentes.
#[derive(Debug, Clone, Default)]
pub struct DesignTokens {
    pub theme: Theme,
    pub spacing: Spacing,
    pub border_radius: BorderRadius,
    pub control_dims: ControlDims,
    pub typography: Typography,
}

impl DesignTokens {
    pub fn new() -> Self {
        Self::default()
    }

    /// Cor de borda padrão.
    pub fn border_stroke(&self) -> Stroke {
        Stroke::new(1.0_f32, self.theme.border)
    }

    /// Cor de borda para elemento focado.
    pub fn focused_stroke(&self) -> Stroke {
        Stroke::new(1.5_f32, self.theme.border_focused)
    }

    /// Cor da tecla dada a categoria.
    pub fn key_color(&self, category: KeyColorCategory) -> Color32 {
        match category {
            KeyColorCategory::OutOfRange => self.theme.key_out_of_range,
            KeyColorCategory::Playable => self.theme.key_white,
            KeyColorCategory::Keyswitch => self.theme.key_keyswitch,
            KeyColorCategory::Special => self.theme.key_special,
            KeyColorCategory::Selected => self.theme.key_selected,
            KeyColorCategory::Activity => self.theme.key_activity,
            KeyColorCategory::Pressed => self.theme.key_pressed,
        }
    }
}

/// Categoria de cor de tecla MIDI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyColorCategory {
    OutOfRange,
    Playable,
    Keyswitch,
    Special,
    Selected,
    Activity,
    Pressed,
}

impl Default for Theme {
    fn default() -> Self {
        Self::dark()
    }
}

impl Theme {
    /// Dark theme (padrão do NEXUS).
    pub fn dark() -> Self {
        Self {
            variant: ThemeVariant::Dark,
            bg_main: Color32::from_rgb(0x12, 0x12, 0x14),   // #121214
            bg_panel: Color32::from_rgb(0x1A, 0x1A, 0x1E),  // #1A1A1E
            bg_active: Color32::from_rgb(0x22, 0x22, 0x28), // #222228
            bg_hover: Color32::from_rgb(0x2A, 0x2A, 0x31),
            bg_surface: Color32::from_rgb(0x1A, 0x1A, 0x1E),
            bg_surface_elevated: Color32::from_rgb(0x22, 0x22, 0x28),
            border: Color32::from_rgb(0x2A, 0x2A, 0x31),
            border_focused: Color32::from_rgb(0x4F, 0xA3, 0xFF),
            text_primary: Color32::from_rgb(0xED, 0xED, 0xF0), // #EDEDF0
            text_secondary: Color32::from_rgb(0x9A, 0x9A, 0xA5), // #9A9AA5
            text_disabled: Color32::from_rgb(0x6A, 0x6A, 0x72),
            accent: Color32::from_rgb(0x4F, 0xA3, 0xFF),    // #4FA3FF
            accent_hover: Color32::from_rgb(0x74, 0xB5, 0xFF),
            success: Color32::from_rgb(0x5F, 0xC9, 0x7C),
            warning: Color32::from_rgb(0xE0, 0xB4, 0x5C),
            error: Color32::from_rgb(0xE5, 0x6C, 0x6C),
            key_white: Color32::from_rgb(245, 245, 248),
            key_black: Color32::from_rgb(20, 20, 22),
            key_keyswitch: Color32::from_rgb(220, 80, 80),
            key_special: Color32::from_rgb(100, 150, 220),
            key_selected: Color32::from_rgb(230, 200, 80),
            key_activity: Color32::from_rgb(100, 220, 120),
            key_out_of_range: Color32::from_rgb(50, 50, 55),
            key_pressed: Color32::from_rgb(255, 255, 255),
        }
    }

    /// Light theme (alternativa clara).
    pub fn light() -> Self {
        Self {
            variant: ThemeVariant::Light,
            bg_main: Color32::from_rgb(250, 250, 252),
            bg_panel: Color32::from_rgb(235, 235, 240),
            bg_active: Color32::from_rgb(220, 220, 225),
            bg_hover: Color32::from_rgb(210, 210, 215),
            bg_surface: Color32::from_rgb(235, 235, 240),
            bg_surface_elevated: Color32::from_rgb(220, 220, 225),
            border: Color32::from_rgb(200, 200, 205),
            border_focused: Color32::from_rgb(0x4F, 0xA3, 0xFF),
            text_primary: Color32::from_rgb(30, 30, 35),
            text_secondary: Color32::from_rgb(100, 100, 105),
            text_disabled: Color32::from_rgb(160, 160, 165),
            accent: Color32::from_rgb(0x4F, 0xA3, 0xFF),
            accent_hover: Color32::from_rgb(0x3C, 0x8A, 0xD9),
            success: Color32::from_rgb(60, 140, 80),
            warning: Color32::from_rgb(180, 130, 40),
            error: Color32::from_rgb(180, 60, 60),
            key_white: Color32::from_rgb(250, 250, 250),
            key_black: Color32::from_rgb(30, 30, 32),
            key_keyswitch: Color32::from_rgb(180, 50, 50),
            key_special: Color32::from_rgb(50, 100, 180),
            key_selected: Color32::from_rgb(190, 160, 40),
            key_activity: Color32::from_rgb(60, 160, 80),
            key_out_of_range: Color32::from_rgb(100, 100, 105),
            key_pressed: Color32::from_rgb(255, 255, 255),
        }
    }

    /// Applies this theme to the egui context (visual styles).
    pub fn apply_to_ctx(&self, ctx: &egui::Context) {
        let mut style = (*ctx.style()).clone();

        // Surfaces
        style.visuals.panel_fill = self.bg_main;
        style.visuals.window_fill = self.bg_surface;
        style.visuals.extreme_bg_color = self.bg_main;
        style.visuals.faint_bg_color = self.bg_hover;
        style.visuals.selection.bg_fill = self.accent;
        style.visuals.selection.stroke = Stroke::new(1.0_f32, self.accent);
        style.visuals.hyperlink_color = self.accent;

        // Cantos de 8 px em janelas e menus
        style.visuals.window_rounding = 8.0.into();
        style.visuals.menu_rounding = 8.0.into();

        // Widgets: cantos 8 px, bordas discretas
        for widget in [
            &mut style.visuals.widgets.noninteractive,
            &mut style.visuals.widgets.inactive,
            &mut style.visuals.widgets.hovered,
            &mut style.visuals.widgets.active,
            &mut style.visuals.widgets.open,
        ] {
            widget.rounding = 8.0.into();
            widget.bg_stroke = Stroke::new(1.0_f32, self.border);
            widget.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        }
        style.visuals.widgets.noninteractive.bg_fill = self.bg_panel;
        style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.text_secondary);
        style.visuals.widgets.inactive.bg_fill = self.bg_surface;
        style.visuals.widgets.hovered.bg_fill = self.bg_hover;
        style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.border_focused);
        style.visuals.widgets.active.bg_fill = self.bg_active;
        style.visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, self.accent);

        // Tipografia: mínimo 13 px
        style.text_styles = BTreeMap::from([
            (egui::TextStyle::Heading, FontId::proportional(20.0)),
            (egui::TextStyle::Body, FontId::proportional(14.0)),
            (egui::TextStyle::Button, FontId::proportional(14.0)),
            (egui::TextStyle::Small, FontId::proportional(13.0)),
            (egui::TextStyle::Monospace, FontId::monospace(13.0)),
        ]);

        // Espaçamento em múltiplos de 8
        style.spacing.item_spacing = egui::Vec2::splat(8.0);
        style.spacing.button_padding = egui::Vec2::new(12.0, 8.0);
        style.spacing.menu_margin = egui::Margin::same(8.0);
        style.spacing.window_margin = egui::Margin::same(8.0);
        style.spacing.interact_size = egui::Vec2::new(64.0, 28.0);
        style.spacing.menu_width = 240.0;

        ctx.set_style(style);
    }

    /// Traço de borda padrão.
    pub fn border_stroke(&self) -> Stroke {
        Stroke::new(1.0_f32, self.border)
    }

    /// Traço de borda para elemento focado.
    pub fn focused_stroke(&self) -> Stroke {
        Stroke::new(1.5, self.border_focused)
    }
}

impl Default for Spacing {
    fn default() -> Self {
        Self {
            xs: 4.0,
            sm: 8.0,
            md: 12.0,
            lg: 16.0,
            xl: 24.0,
            xxl: 32.0,
        }
    }
}

impl Default for BorderRadius {
    fn default() -> Self {
        Self {
            sm: 2.0,
            md: 4.0,
            lg: 6.0,
            xl: 10.0,
        }
    }
}

impl Default for ControlDims {
    fn default() -> Self {
        Self {
            button_height: 28.0,
            input_height: 24.0,
            slider_height: 16.0,
            icon_size: 16.0,
            keyboard_key_width: 24.0,
            keyboard_key_height: 110.0,
            keyboard_black_key_width: 15.0,
            keyboard_black_key_height: 70.0,
        }
    }
}

impl Default for Typography {
    fn default() -> Self {
        Self {
            body: FontId::proportional(14.0),
            body_small: FontId::proportional(13.0),
            heading: FontId::proportional(20.0),
            heading_small: FontId::proportional(14.0),
            mono: FontId::monospace(13.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_default_has_all_tokens() {
        let theme = Theme::default();
        assert_ne!(theme.bg_main, Color32::TRANSPARENT);
        assert_ne!(theme.text_primary, Color32::TRANSPARENT);
        assert_ne!(theme.accent, Color32::TRANSPARENT);
        assert_ne!(theme.error, Color32::TRANSPARENT);
    }

    #[test]
    fn theme_dark_and_light_have_different_colors() {
        let dark = Theme::dark();
        let light = Theme::light();
        assert_ne!(dark.bg_main, light.bg_main);
        assert_ne!(dark.text_primary, light.text_primary);
    }

    #[test]
    fn theme_variant_labels() {
        assert_eq!(ThemeVariant::Dark.label(), "Escuro");
        assert_eq!(ThemeVariant::Light.label(), "Claro");
    }

    #[test]
    fn design_tokens_key_color_mapping() {
        let tokens = DesignTokens::new();
        assert_ne!(
            tokens.key_color(KeyColorCategory::Keyswitch),
            tokens.key_color(KeyColorCategory::Playable)
        );
        assert_ne!(
            tokens.key_color(KeyColorCategory::Activity),
            tokens.key_color(KeyColorCategory::OutOfRange)
        );
    }

    #[test]
    fn spacing_scale_is_monotonic() {
        let s = Spacing::default();
        assert!(s.xs < s.sm);
        assert!(s.sm < s.md);
        assert!(s.md < s.lg);
        assert!(s.lg < s.xl);
        assert!(s.xl < s.xxl);
    }

    #[test]
    fn border_radius_defaults() {
        let r = BorderRadius::default();
        assert!(r.sm < r.md);
        assert!(r.md < r.lg);
        assert!(r.lg < r.xl);
    }
}
