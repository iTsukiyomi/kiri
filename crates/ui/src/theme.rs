//! Design tokens and theme setup for Kiri (8 px spacing grid, dark and light).

use egui::{Color32, CornerRadius, Margin, Shadow, Stroke, Style, Visuals};

/// Base spacing unit (8 px grid).
pub const SPACE_UNIT: f32 = 8.0;
/// Half unit (4 px).
pub const SPACE_0_5: f32 = 4.0;
/// 1x grid step (8 px).
pub const SPACE_1: f32 = 8.0;
/// 2x grid step (16 px).
pub const SPACE_2: f32 = 16.0;
/// 3x grid step (24 px).
pub const SPACE_3: f32 = 24.0;
/// 4x grid step (32 px).
pub const SPACE_4: f32 = 32.0;

/// Default window inner size.
pub const DEFAULT_WINDOW_SIZE: [f32; 2] = [1366.0, 768.0];
/// Minimum supported window inner size.
pub const MIN_WINDOW_SIZE: [f32; 2] = [960.0, 540.0];

/// Panel sizing defaults calibrated for 1366x768 and larger screens.
pub const MENU_BAR_HEIGHT: f32 = SPACE_4;
pub const MEDIA_DEFAULT_WIDTH: f32 = 264.0;
pub const MEDIA_MIN_WIDTH: f32 = 192.0;
pub const INSPECTOR_DEFAULT_WIDTH: f32 = 264.0;
pub const INSPECTOR_MIN_WIDTH: f32 = 192.0;
pub const TIMELINE_DEFAULT_HEIGHT: f32 = 232.0;
pub const TIMELINE_MIN_HEIGHT: f32 = 144.0;

/// Shared corner radii.
pub const RADIUS_SMALL: u8 = 4;
pub const RADIUS_MEDIUM: u8 = 6;

/// Complete colour and surface token set for one polarity (dark or light).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeTokens {
    pub is_dark: bool,
    pub canvas_bg: Color32,
    pub panel_bg: Color32,
    pub panel_header_bg: Color32,
    pub viewer_bg: Color32,
    pub elevated_bg: Color32,
    pub border: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft: Color32,
}

impl ThemeTokens {
    /// Calm dark editing palette with a single muted editorial teal accent.
    #[must_use]
    pub const fn dark() -> Self {
        Self {
            is_dark: true,
            canvas_bg: Color32::from_rgb(17, 19, 22),
            panel_bg: Color32::from_rgb(24, 27, 32),
            panel_header_bg: Color32::from_rgb(30, 34, 40),
            viewer_bg: Color32::from_rgb(13, 15, 18),
            elevated_bg: Color32::from_rgb(36, 41, 48),
            border: Color32::from_rgb(44, 50, 58),
            text_primary: Color32::from_rgb(232, 236, 239),
            text_secondary: Color32::from_rgb(164, 173, 184),
            text_muted: Color32::from_rgb(134, 143, 154),
            accent: Color32::from_rgb(46, 160, 157),
            accent_hover: Color32::from_rgb(64, 182, 178),
            accent_soft: Color32::from_rgb(28, 56, 56),
        }
    }

    /// Clean light editing palette sharing the same spacing and teal accent family.
    #[must_use]
    pub const fn light() -> Self {
        Self {
            is_dark: false,
            canvas_bg: Color32::from_rgb(236, 239, 242),
            panel_bg: Color32::from_rgb(248, 249, 250),
            panel_header_bg: Color32::from_rgb(240, 242, 245),
            viewer_bg: Color32::from_rgb(225, 229, 234),
            elevated_bg: Color32::from_rgb(255, 255, 255),
            border: Color32::from_rgb(208, 214, 221),
            text_primary: Color32::from_rgb(28, 32, 38),
            text_secondary: Color32::from_rgb(76, 84, 94),
            text_muted: Color32::from_rgb(84, 92, 102),
            accent: Color32::from_rgb(29, 120, 116),
            accent_hover: Color32::from_rgb(22, 98, 95),
            accent_soft: Color32::from_rgb(214, 236, 235),
        }
    }
}

/// Applies `tokens` to the active `egui::Context` style.
pub fn apply_theme(ctx: &egui::Context, tokens: &ThemeTokens) {
    let mut style = Style::default();
    let mut visuals = if tokens.is_dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    visuals.panel_fill = tokens.panel_bg;
    visuals.window_fill = tokens.elevated_bg;
    visuals.window_stroke = Stroke::new(1.0, tokens.border);
    visuals.window_corner_radius = CornerRadius::same(RADIUS_MEDIUM);
    visuals.window_shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(if tokens.is_dark { 110 } else { 36 }),
    };

    visuals.hyperlink_color = tokens.accent;
    visuals.selection.bg_fill = tokens.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0, tokens.accent);

    visuals.widgets.noninteractive.bg_fill = tokens.panel_bg;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, tokens.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, tokens.text_secondary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(RADIUS_SMALL);

    visuals.widgets.inactive.bg_fill = tokens.elevated_bg;
    visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, tokens.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, tokens.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(RADIUS_SMALL);

    visuals.widgets.hovered.bg_fill = tokens.accent_soft;
    visuals.widgets.hovered.weak_bg_fill = tokens.accent_soft;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, tokens.accent);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, tokens.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(RADIUS_SMALL);

    visuals.widgets.active.bg_fill = tokens.accent;
    visuals.widgets.active.weak_bg_fill = tokens.accent;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, tokens.accent_hover);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(RADIUS_SMALL);

    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(SPACE_1, SPACE_1);
    style.spacing.button_padding = egui::vec2(SPACE_1, SPACE_0_5);
    style.spacing.window_margin = Margin::same(SPACE_2 as i8);
    style.spacing.menu_margin = Margin::same(SPACE_0_5 as i8);

    let theme = if tokens.is_dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    ctx.set_style_of(theme, style);
    ctx.set_theme(theme);
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn relative_luminance(c: Color32) -> f64 {
        fn channel(v: u8) -> f64 {
            let s = f64::from(v) / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
    }

    fn contrast_ratio(a: Color32, b: Color32) -> f64 {
        let la = relative_luminance(a);
        let lb = relative_luminance(b);
        let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn dark_and_light_primary_text_meet_wcag_aa() {
        let dark = ThemeTokens::dark();
        assert!(contrast_ratio(dark.text_primary, dark.panel_bg) >= 7.0);
        assert!(contrast_ratio(dark.text_secondary, dark.panel_bg) >= 4.5);
        assert!(contrast_ratio(dark.text_muted, dark.panel_bg) >= 4.5);
        assert!(contrast_ratio(dark.text_primary, dark.viewer_bg) >= 7.0);

        let light = ThemeTokens::light();
        assert!(contrast_ratio(light.text_primary, light.panel_bg) >= 7.0);
        assert!(contrast_ratio(light.text_secondary, light.panel_bg) >= 4.5);
        assert!(contrast_ratio(light.text_muted, light.viewer_bg) >= 4.5);
        assert!(contrast_ratio(light.text_primary, light.viewer_bg) >= 7.0);
    }

    #[test]
    fn layout_minimums_fit_1366x768() {
        let min_horizontal = MEDIA_DEFAULT_WIDTH + INSPECTOR_DEFAULT_WIDTH + 320.0;
        let min_vertical = MENU_BAR_HEIGHT + TIMELINE_DEFAULT_HEIGHT + 240.0;
        assert!(min_horizontal <= 1366.0);
        assert!(min_vertical <= 768.0);
    }
}
