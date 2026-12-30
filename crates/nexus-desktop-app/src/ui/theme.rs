//! Visual theme and design tokens for NEXUS Sampler.
//!
//! All visual values are centralized here as design tokens. No component
//! should invent colors, spacing, or dimensions arbitrarily.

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
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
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

impl Theme {
    /// Cor da tecla tocável (alias para key_white, mantida por compatibilidade).
    pub fn key_playable(&self) -> Color32 {
        self.key_white
    }

    /// Traço de borda padrão.
    pub fn border_stroke(&self) -> Stroke {
        Stroke::new(1.0, self.border)
    }

    /// Traço de borda para elemento focado.
    pub fn focused_stroke(&self) -> Stroke {
        Stroke::new(1.5, self.border_focused)
    }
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
            bg_main: Color32::from_rgb(18, 18, 20),
            bg_panel: Color32::from_rgb(26, 26, 30),
            bg_active: Color32::from_rgb(40, 40, 46),
            bg_hover: Color32::from_rgb(34, 34, 40),
            bg_surface: Color32::from_rgb(32, 32, 38),
            bg_surface_elevated: Color32::from_rgb(40, 40, 48),
            border: Color32::from_rgb(55, 55, 62),
            border_focused: Color32::from_rgb(120, 160, 210),
            text_primary: Color32::from_rgb(230, 230, 235),
            text_secondary: Color32::from_rgb(150, 150, 160),
            text_disabled: Color32::from_rgb(90, 90, 98),
            accent: Color32::from_rgb(120, 160, 210),
            accent_hover: Color32::from_rgb(150, 185, 230),
            success: Color32::from_rgb(100, 200, 120),
            warning: Color32::from_rgb(220, 180, 80),
            error: Color32::from_rgb(220, 90, 90),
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
            bg_main: Color32::from_rgb(240, 240, 242),
            bg_panel: Color32::from_rgb(225, 225, 228),
            bg_active: Color32::from_rgb(200, 200, 205),
            bg_hover: Color32::from_rgb(215, 215, 218),
            bg_surface: Color32::from_rgb(210, 210, 213),
            bg_surface_elevated: Color32::from_rgb(195, 195, 198),
            border: Color32::from_rgb(160, 160, 165),
            border_focused: Color32::from_rgb(60, 100, 160),
            text_primary: Color32::from_rgb(40, 40, 45),
            text_secondary: Color32::from_rgb(100, 100, 105),
            text_disabled: Color32::from_rgb(150, 150, 155),
            accent: Color32::from_rgb(60, 100, 160),
            accent_hover: Color32::from_rgb(40, 80, 130),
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
        style.visuals.panel_fill = self.bg_panel;
        style.visuals.window_fill = self.bg_main;
        style.visuals.widgets.nonactive.bg_fill = self.bg_panel;
        style.visuals.widgets.active.bg_fill = self.bg_active;
        style.visuals.widgets.hovered.bg_fill = self.bg_hover;
        style.visuals.widgets.inactive.bg_fill = self.bg_panel;
        style.visuals.widgets.inactive.fg_color = self.text_secondary;
        style.visuals.widgets.nonactive.fg_color = self.text_primary;
        style.visuals.widgets.active.fg_color = self.text_primary;
        style.visuals.widgets.hovered.fg_color = self.text_primary;
        style.visuals.selection.bg_fill = self.accent;
        style.visuals.selection.stroke = self.focused_stroke();
        style.visuals.hyperlink_color = self.accent;
        style.visuals.faint_bg_color = self.bg_surface;
        style.visuals.extreme_bg_color = self.bg_main;
        style.visuals.code_bg_color = self.bg_surface;
        style.visuals.warn_bg_color = self.warning;
        style.visuals.error_bg_color = self.error;
        style.visuals.window_stroke = self.border_stroke();
        style.visuals.window_corner_radius = egui::CornerRadius::same(4.0);
        style.visuals.window_shadow = egui::epaint::Shadow {
            extrusion: 8.0,
            color: Color32::from_rgb(0, 0, 0).linear_multiply(0.4),
        };
        style.spacing.button_padding = egui::Vec2::splat(8.0);
        style.spacing.item_spacing = egui::Vec2::new(8.0, 4.0);
        style.spacing.window_margin = egui::Vec2::splat(8.0);
        ctx.set_style(style);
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
            xl: 8.0,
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
            body: FontId::proportional(13.0),
            body_small: FontId::proportional(11.0),
            heading: FontId::proportional(16.0),
            heading_small: FontId::proportional(13.0),
            mono: FontId::monospace(11.0),
        }
    }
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
        Stroke::new(1.0, self.theme.border)
    }

    /// Cor de borda para elemento focado.
    pub fn focused_stroke(&self) -> Stroke {
        Stroke::new(1.5, self.theme.border_focused)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_default_has_all_tokens() {
        let theme = Theme::default();
        // Verify no zero/default colors (all set deliberately)
        assert_ne!(theme.bg_main, Color32::TRANSPARENT);
        assert_ne!(theme.text_primary, Color32::TRANSPARENT);
        assert_ne!(theme.accent, Color32::TRANSPARENT);
        assert_ne!(theme.error, Color32::TRANSPARENT);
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
