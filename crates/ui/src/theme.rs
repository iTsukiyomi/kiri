//! Kiri Theme Pack: 4 studio editor themes (Titanium, Basalt, Spruce, Midnight Ink),
//! Dark/Light polarities, floating island panels, compact dropdown menus,
//! desktop type scale, and slim movable dialog chrome.

use egui::{
    Color32, CornerRadius, FontFamily, FontId, Frame, Margin, RichText, Shadow, Stroke, StrokeKind,
    Style, TextStyle, ThemePreference, Vec2, Visuals,
};
use kiri_engine::{EditorTheme, ThemeMode};

use crate::icons::{Icon, icon_widget, paint_icon};

/// Base spacing unit (8 px grid).
pub const SPACE_UNIT: f32 = 8.0;
/// Half unit (4 px).
pub const SPACE_0_5: f32 = 4.0;
/// 1x grid step (8 px).
pub const SPACE_1: f32 = 8.0;
/// 1.5x step (12 px) for compact dialog padding.
pub const SPACE_1_5: f32 = 12.0;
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

/// Panel, menu, gutter, and chrome sizing constants calibrated for 1366x768 and larger screens.
pub const MENU_BAR_HEIGHT: f32 = 36.0;
pub const MENU_ROW_HEIGHT: f32 = 28.0;
pub const MENU_WIDTH: f32 = 236.0;
pub const DIALOG_HEADER_HEIGHT: f32 = 36.0;
pub const DIALOG_FOOTER_HEIGHT: f32 = 48.0;
pub const TAB_BAR_HEIGHT: f32 = 30.0;
pub const WORKSPACE_GUTTER: f32 = 6.0;
pub const MEDIA_DEFAULT_WIDTH: f32 = 264.0;
pub const MEDIA_MIN_WIDTH: f32 = 192.0;
pub const INSPECTOR_DEFAULT_WIDTH: f32 = 264.0;
pub const INSPECTOR_MIN_WIDTH: f32 = 192.0;
pub const TIMELINE_DEFAULT_HEIGHT: f32 = 232.0;
pub const TIMELINE_MIN_HEIGHT: f32 = 144.0;

/// Shared corner radii (4 px small controls, 6 px inputs, 8 px islands/dialogs/menus).
pub const RADIUS_SMALL: u8 = 4;
pub const RADIUS_MEDIUM: u8 = 6;
pub const RADIUS_DIALOG: u8 = 8;

/// Desktop typography scale replacing `egui`'s tiny 9 px `TextStyle::Small` default.
pub const FONT_SIZE_SMALL: f32 = 11.5;
pub const FONT_SIZE_KEYCAP: f32 = 11.0;
pub const FONT_SIZE_MONOSPACE: f32 = 12.5;
pub const FONT_SIZE_BUTTON: f32 = 13.0;
pub const FONT_SIZE_BODY: f32 = 13.5;
pub const FONT_SIZE_HEADING: f32 = 15.5;

/// Default Teal accent RGB.
pub const DEFAULT_ACCENT_RGB: (u8, u8, u8) = (53, 181, 176);

/// Curated accent colour swatch shown in Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccentPreset {
    pub name: &'static str,
    pub hex: &'static str,
    pub rgb: (u8, u8, u8),
}

/// Curated studio accent palette tuned for all 4 editor themes.
pub const ACCENT_PRESETS: [AccentPreset; 6] = [
    AccentPreset {
        name: "Teal",
        hex: "#35b5b0",
        rgb: (53, 181, 176),
    },
    AccentPreset {
        name: "Cobalt",
        hex: "#5c9cff",
        rgb: (92, 156, 255),
    },
    AccentPreset {
        name: "Iris",
        hex: "#8b8dff",
        rgb: (139, 141, 255),
    },
    AccentPreset {
        name: "Amber",
        hex: "#e2a03f",
        rgb: (226, 160, 63),
    },
    AccentPreset {
        name: "Rose",
        hex: "#f06f88",
        rgb: (240, 111, 136),
    },
    AccentPreset {
        name: "Sage",
        hex: "#4cc38a",
        rgb: (76, 195, 138),
    },
];

/// Complete colour and surface token set for one `(EditorTheme, dark/light)` pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeTokens {
    pub is_dark: bool,
    pub editor_theme: EditorTheme,
    pub canvas_bg: Color32,
    pub panel_bg: Color32,
    pub panel_header_bg: Color32,
    pub viewer_bg: Color32,
    pub elevated_bg: Color32,
    pub menu_bg: Color32,
    pub menu_hover_bg: Color32,
    pub keycap_bg: Color32,
    pub control_bg: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub error: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft: Color32,
}

impl ThemeTokens {
    /// Default dark palette (Anodized Titanium).
    #[must_use]
    pub const fn dark() -> Self {
        Self::palette(EditorTheme::Titanium, true)
    }

    /// Default light palette (Anodized Titanium Light).
    #[must_use]
    pub const fn light() -> Self {
        Self::palette(EditorTheme::Titanium, false)
    }

    /// Returns the base palette for `(editor_theme, is_dark)` before custom accent derivation.
    #[must_use]
    pub const fn palette(editor_theme: EditorTheme, is_dark: bool) -> Self {
        match (editor_theme, is_dark) {
            (EditorTheme::Titanium, true) => Self {
                is_dark: true,
                editor_theme,
                canvas_bg: Color32::from_rgb(16, 16, 18),
                viewer_bg: Color32::from_rgb(10, 10, 12),
                panel_bg: Color32::from_rgb(25, 25, 28),
                panel_header_bg: Color32::from_rgb(32, 32, 36),
                elevated_bg: Color32::from_rgb(35, 35, 40),
                menu_bg: Color32::from_rgb(34, 34, 38),
                menu_hover_bg: Color32::from_rgb(46, 46, 53),
                keycap_bg: Color32::from_rgb(26, 26, 30),
                control_bg: Color32::from_rgb(44, 44, 50),
                border: Color32::from_rgb(50, 50, 58),
                border_strong: Color32::from_rgb(71, 71, 82),
                text_primary: Color32::from_rgb(240, 240, 243),
                text_secondary: Color32::from_rgb(173, 173, 184),
                text_muted: Color32::from_rgb(143, 143, 155),
                error: Color32::from_rgb(242, 116, 116),
                accent: Color32::from_rgb(53, 181, 176),
                accent_hover: Color32::from_rgb(78, 199, 194),
                accent_soft: Color32::from_rgb(25, 54, 53),
            },
            (EditorTheme::Titanium, false) => Self {
                is_dark: false,
                editor_theme,
                canvas_bg: Color32::from_rgb(226, 226, 230),
                viewer_bg: Color32::from_rgb(212, 212, 218),
                panel_bg: Color32::from_rgb(245, 245, 247),
                panel_header_bg: Color32::from_rgb(236, 236, 239),
                elevated_bg: Color32::from_rgb(253, 253, 254),
                menu_bg: Color32::from_rgb(251, 251, 252),
                menu_hover_bg: Color32::from_rgb(233, 233, 239),
                keycap_bg: Color32::from_rgb(239, 239, 243),
                control_bg: Color32::from_rgb(231, 231, 236),
                border: Color32::from_rgb(207, 208, 216),
                border_strong: Color32::from_rgb(177, 178, 190),
                text_primary: Color32::from_rgb(24, 24, 27),
                text_secondary: Color32::from_rgb(77, 77, 87),
                text_muted: Color32::from_rgb(83, 83, 94),
                error: Color32::from_rgb(200, 55, 55),
                accent: Color32::from_rgb(26, 125, 121),
                accent_hover: Color32::from_rgb(20, 102, 98),
                accent_soft: Color32::from_rgb(214, 236, 235),
            },
            (EditorTheme::Basalt, true) => Self {
                is_dark: true,
                editor_theme,
                canvas_bg: Color32::from_rgb(17, 16, 15),
                viewer_bg: Color32::from_rgb(11, 10, 9),
                panel_bg: Color32::from_rgb(27, 25, 23),
                panel_header_bg: Color32::from_rgb(34, 32, 29),
                elevated_bg: Color32::from_rgb(38, 35, 32),
                menu_bg: Color32::from_rgb(36, 33, 30),
                menu_hover_bg: Color32::from_rgb(51, 47, 42),
                keycap_bg: Color32::from_rgb(27, 25, 23),
                control_bg: Color32::from_rgb(47, 44, 39),
                border: Color32::from_rgb(58, 53, 47),
                border_strong: Color32::from_rgb(81, 74, 66),
                text_primary: Color32::from_rgb(242, 237, 231),
                text_secondary: Color32::from_rgb(180, 171, 161),
                text_muted: Color32::from_rgb(151, 142, 131),
                error: Color32::from_rgb(242, 120, 110),
                accent: Color32::from_rgb(53, 181, 176),
                accent_hover: Color32::from_rgb(78, 199, 194),
                accent_soft: Color32::from_rgb(28, 50, 48),
            },
            (EditorTheme::Basalt, false) => Self {
                is_dark: false,
                editor_theme,
                canvas_bg: Color32::from_rgb(229, 225, 218),
                viewer_bg: Color32::from_rgb(214, 209, 200),
                panel_bg: Color32::from_rgb(246, 244, 240),
                panel_header_bg: Color32::from_rgb(236, 232, 226),
                elevated_bg: Color32::from_rgb(253, 252, 250),
                menu_bg: Color32::from_rgb(252, 251, 248),
                menu_hover_bg: Color32::from_rgb(235, 230, 222),
                keycap_bg: Color32::from_rgb(241, 237, 231),
                control_bg: Color32::from_rgb(232, 227, 219),
                border: Color32::from_rgb(211, 204, 194),
                border_strong: Color32::from_rgb(184, 175, 162),
                text_primary: Color32::from_rgb(28, 25, 21),
                text_secondary: Color32::from_rgb(84, 76, 66),
                text_muted: Color32::from_rgb(86, 78, 68),
                error: Color32::from_rgb(196, 56, 48),
                accent: Color32::from_rgb(26, 125, 121),
                accent_hover: Color32::from_rgb(20, 102, 98),
                accent_soft: Color32::from_rgb(214, 232, 230),
            },
            (EditorTheme::Spruce, true) => Self {
                is_dark: true,
                editor_theme,
                canvas_bg: Color32::from_rgb(13, 17, 16),
                viewer_bg: Color32::from_rgb(8, 11, 10),
                panel_bg: Color32::from_rgb(21, 27, 25),
                panel_header_bg: Color32::from_rgb(27, 35, 32),
                elevated_bg: Color32::from_rgb(31, 40, 37),
                menu_bg: Color32::from_rgb(29, 38, 35),
                menu_hover_bg: Color32::from_rgb(40, 53, 48),
                keycap_bg: Color32::from_rgb(21, 27, 25),
                control_bg: Color32::from_rgb(38, 49, 45),
                border: Color32::from_rgb(47, 61, 56),
                border_strong: Color32::from_rgb(68, 87, 80),
                text_primary: Color32::from_rgb(233, 240, 237),
                text_secondary: Color32::from_rgb(164, 179, 173),
                text_muted: Color32::from_rgb(135, 153, 146),
                error: Color32::from_rgb(242, 120, 120),
                accent: Color32::from_rgb(53, 181, 176),
                accent_hover: Color32::from_rgb(78, 199, 194),
                accent_soft: Color32::from_rgb(23, 52, 48),
            },
            (EditorTheme::Spruce, false) => Self {
                is_dark: false,
                editor_theme,
                canvas_bg: Color32::from_rgb(223, 229, 227),
                viewer_bg: Color32::from_rgb(208, 217, 214),
                panel_bg: Color32::from_rgb(243, 246, 245),
                panel_header_bg: Color32::from_rgb(231, 236, 234),
                elevated_bg: Color32::from_rgb(251, 253, 252),
                menu_bg: Color32::from_rgb(249, 251, 250),
                menu_hover_bg: Color32::from_rgb(228, 235, 232),
                keycap_bg: Color32::from_rgb(235, 240, 238),
                control_bg: Color32::from_rgb(226, 232, 230),
                border: Color32::from_rgb(200, 211, 207),
                border_strong: Color32::from_rgb(170, 184, 179),
                text_primary: Color32::from_rgb(22, 32, 28),
                text_secondary: Color32::from_rgb(72, 89, 83),
                text_muted: Color32::from_rgb(75, 92, 86),
                error: Color32::from_rgb(196, 56, 56),
                accent: Color32::from_rgb(26, 125, 121),
                accent_hover: Color32::from_rgb(20, 102, 98),
                accent_soft: Color32::from_rgb(210, 232, 228),
            },
            (EditorTheme::Ink, true) => Self {
                is_dark: true,
                editor_theme,
                canvas_bg: Color32::from_rgb(15, 17, 23),
                viewer_bg: Color32::from_rgb(9, 11, 16),
                panel_bg: Color32::from_rgb(23, 27, 36),
                panel_header_bg: Color32::from_rgb(30, 35, 48),
                elevated_bg: Color32::from_rgb(33, 39, 53),
                menu_bg: Color32::from_rgb(32, 37, 51),
                menu_hover_bg: Color32::from_rgb(43, 50, 69),
                keycap_bg: Color32::from_rgb(23, 27, 36),
                control_bg: Color32::from_rgb(41, 48, 66),
                border: Color32::from_rgb(50, 58, 79),
                border_strong: Color32::from_rgb(70, 81, 109),
                text_primary: Color32::from_rgb(237, 240, 247),
                text_secondary: Color32::from_rgb(163, 173, 194),
                text_muted: Color32::from_rgb(138, 149, 172),
                error: Color32::from_rgb(244, 120, 130),
                accent: Color32::from_rgb(53, 181, 176),
                accent_hover: Color32::from_rgb(78, 199, 194),
                accent_soft: Color32::from_rgb(26, 48, 56),
            },
            (EditorTheme::Ink, false) => Self {
                is_dark: false,
                editor_theme,
                canvas_bg: Color32::from_rgb(225, 229, 237),
                viewer_bg: Color32::from_rgb(210, 216, 227),
                panel_bg: Color32::from_rgb(244, 246, 250),
                panel_header_bg: Color32::from_rgb(232, 236, 243),
                elevated_bg: Color32::from_rgb(251, 252, 254),
                menu_bg: Color32::from_rgb(250, 251, 254),
                menu_hover_bg: Color32::from_rgb(229, 234, 244),
                keycap_bg: Color32::from_rgb(236, 240, 246),
                control_bg: Color32::from_rgb(228, 232, 240),
                border: Color32::from_rgb(202, 209, 223),
                border_strong: Color32::from_rgb(173, 183, 203),
                text_primary: Color32::from_rgb(23, 29, 41),
                text_secondary: Color32::from_rgb(74, 84, 104),
                text_muted: Color32::from_rgb(76, 86, 106),
                error: Color32::from_rgb(196, 52, 68),
                accent: Color32::from_rgb(26, 125, 121),
                accent_hover: Color32::from_rgb(20, 102, 98),
                accent_soft: Color32::from_rgb(212, 232, 235),
            },
        }
    }

    /// Builds theme tokens for `(editor_theme, is_dark)` and a custom `(r, g, b)` accent colour.
    #[must_use]
    pub fn for_editor(editor_theme: EditorTheme, is_dark: bool, accent_rgb: (u8, u8, u8)) -> Self {
        let mut tokens = Self::palette(editor_theme, is_dark);
        if accent_rgb == DEFAULT_ACCENT_RGB {
            return tokens;
        }
        let accent = Color32::from_rgb(accent_rgb.0, accent_rgb.1, accent_rgb.2);
        tokens.accent = if is_dark {
            accent
        } else {
            blend_rgb(accent, Color32::BLACK, 0.22)
        };
        tokens.accent_hover = if is_dark {
            blend_rgb(tokens.accent, Color32::WHITE, 0.18)
        } else {
            blend_rgb(tokens.accent, Color32::BLACK, 0.16)
        };
        tokens.accent_soft = blend_rgb(
            tokens.accent,
            tokens.panel_bg,
            if is_dark { 0.74 } else { 0.82 },
        );
        tokens
    }

    /// Convenience wrapper using the default Titanium editor theme.
    #[must_use]
    pub fn for_settings(is_dark: bool, accent_rgb: (u8, u8, u8)) -> Self {
        Self::for_editor(EditorTheme::Titanium, is_dark, accent_rgb)
    }

    /// Small representative swatch colour for the Editor theme picker in Settings.
    #[must_use]
    pub const fn preview_swatch(editor_theme: EditorTheme, is_dark: bool) -> Color32 {
        Self::palette(editor_theme, is_dark).panel_header_bg
    }

    /// Recessed matte rail surface for modal sidebars (one calm tonal step below `elevated_bg`).
    #[must_use]
    pub fn sidebar_bg(&self) -> Color32 {
        blend_rgb(
            self.panel_bg,
            self.canvas_bg,
            if self.is_dark { 0.42 } else { 0.30 },
        )
    }

    /// Subtle borderless tonal wash for the active row inside a modal sidebar.
    #[must_use]
    pub fn sidebar_active_bg(&self) -> Color32 {
        blend_rgb(
            self.sidebar_bg(),
            self.elevated_bg,
            if self.is_dark { 0.85 } else { 0.92 },
        )
    }
}

fn blend_rgb(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    let lerp = |ca: u8, cb: u8| -> u8 { (f32::from(ca) * inv + f32::from(cb) * t).round() as u8 };
    Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}

/// Computes relative luminance of an sRGB colour (WCAG formula).
#[must_use]
pub fn relative_luminance(c: Color32) -> f64 {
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

/// Picks whichever of `#111114` or white achieves higher WCAG contrast against `bg`.
#[must_use]
pub fn contrast_text_on(bg: Color32) -> Color32 {
    let dark = Color32::from_rgb(17, 17, 20);
    let bg_l = relative_luminance(bg);
    let dark_l = relative_luminance(dark);
    let dark_ratio = (bg_l.max(dark_l) + 0.05) / (bg_l.min(dark_l) + 0.05);
    let white_ratio = 1.05 / (bg_l + 0.05);
    if dark_ratio >= white_ratio {
        dark
    } else {
        Color32::WHITE
    }
}

/// Resolves whether dark polarity should be rendered for `mode` given the OS theme report.
#[must_use]
pub fn resolve_is_dark(mode: ThemeMode, system_theme: Option<egui::Theme>) -> bool {
    match mode {
        ThemeMode::Dark => true,
        ThemeMode::Light => false,
        ThemeMode::System => !matches!(system_theme, Some(egui::Theme::Light)),
    }
}

/// Returns the shared Kiri desktop `text_styles` table with readable scaling across every style.
#[must_use]
pub fn desktop_text_styles() -> std::collections::BTreeMap<TextStyle, FontId> {
    use FontFamily::{Monospace, Proportional};
    [
        (TextStyle::Small, FontId::new(FONT_SIZE_SMALL, Proportional)),
        (TextStyle::Body, FontId::new(FONT_SIZE_BODY, Proportional)),
        (
            TextStyle::Button,
            FontId::new(FONT_SIZE_BUTTON, Proportional),
        ),
        (
            TextStyle::Heading,
            FontId::new(FONT_SIZE_HEADING, Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(FONT_SIZE_MONOSPACE, Monospace),
        ),
    ]
    .into()
}

/// Shared frameless floating dialog frame (outer border, elevated fill, 8 px radius, soft shadow).
pub fn dialog_frame(tokens: &ThemeTokens) -> Frame {
    Frame::new()
        .fill(tokens.elevated_bg)
        .stroke(Stroke::new(1.0, tokens.border_strong))
        .corner_radius(CornerRadius::same(RADIUS_DIALOG))
        .inner_margin(Margin::ZERO)
        .shadow(Shadow {
            offset: [0, 14],
            blur: 36,
            spread: 0,
            color: Color32::from_black_alpha(if tokens.is_dark { 130 } else { 42 }),
        })
}

/// Renders a padded top menu bar pill button (`File`, `View`, `Help`) with consistent spacing.
pub fn menu_bar_pill(
    ui: &mut egui::Ui,
    label: &str,
    active: bool,
    tokens: &ThemeTokens,
) -> egui::Response {
    let font = FontId::proportional(FONT_SIZE_BUTTON);
    let color = if active {
        tokens.text_primary
    } else {
        tokens.text_secondary
    };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, color);
    let pad = Vec2::new(11.0, 5.0);
    let size = Vec2::new(galley.size().x + pad.x * 2.0, galley.size().y + pad.y * 2.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let highlighted = active || resp.hovered();
    if highlighted {
        let fill = if active {
            tokens.control_bg
        } else {
            tokens.menu_hover_bg.gamma_multiply(0.8)
        };
        ui.painter().rect_filled(rect, CornerRadius::same(5), fill);
    }
    let fg = if highlighted {
        tokens.text_primary
    } else {
        tokens.text_secondary
    };
    let text_pos = egui::pos2(
        rect.center().x - galley.size().x * 0.5,
        rect.center().y - galley.size().y * 0.5,
    );
    ui.painter()
        .galley_with_override_text_color(text_pos, galley, fg);
    resp
}

/// Shared compact dropdown menu frame matching the active editor theme.
pub fn menu_popup_frame(tokens: &ThemeTokens) -> Frame {
    Frame::new()
        .fill(tokens.menu_bg)
        .stroke(Stroke::new(1.0, tokens.border_strong))
        .corner_radius(CornerRadius::same(RADIUS_DIALOG))
        .inner_margin(Margin::same(4))
        .shadow(Shadow {
            offset: [0, 10],
            blur: 28,
            spread: 0,
            color: Color32::from_black_alpha(if tokens.is_dark { 120 } else { 36 }),
        })
}

/// Shared compact dropdown menu popup configuration matching the active editor theme.
#[must_use]
pub fn menu_config(tokens: &ThemeTokens) -> egui::containers::menu::MenuConfig {
    let menu_bg = tokens.menu_bg;
    let border = tokens.border_strong;
    let shadow = Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(if tokens.is_dark { 120 } else { 36 }),
    };
    egui::containers::menu::MenuConfig::new().style(move |style: &mut Style| {
        style.spacing.item_spacing = Vec2::new(6.0, 2.0);
        style.spacing.menu_margin = Margin::same(4);
        style.spacing.button_padding = Vec2::new(8.0, 4.0);
        style.visuals.menu_corner_radius = CornerRadius::same(RADIUS_DIALOG);
        style.visuals.window_corner_radius = CornerRadius::same(RADIUS_DIALOG);
        style.visuals.window_fill = menu_bg;
        style.visuals.window_stroke = Stroke::new(1.0, border);
        style.visuals.popup_shadow = shadow;
    })
}

/// Compact `28 px` dropdown menu item with optional vector icon and monospace keycap shortcut chip.
pub fn menu_row_button(
    ui: &mut egui::Ui,
    icon: Option<Icon>,
    label: &str,
    shortcut: Option<&str>,
    tokens: &ThemeTokens,
) -> egui::Response {
    menu_row_button_enabled(ui, icon, label, shortcut, true, tokens)
}

/// Compact `28 px` dropdown menu item with explicit enabled/disabled styling.
pub fn menu_row_button_enabled(
    ui: &mut egui::Ui,
    icon: Option<Icon>,
    label: &str,
    shortcut: Option<&str>,
    enabled: bool,
    tokens: &ThemeTokens,
) -> egui::Response {
    // Use a fixed compact width instead of `ui.available_width()`, which stretches to the viewport
    // inside egui popups.
    let width = MENU_WIDTH;
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, MENU_ROW_HEIGHT), sense);
    let hovered = enabled && resp.hovered();
    if hovered {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(5), tokens.menu_hover_bg);
    }

    let mut x = rect.left() + 8.0;
    if let Some(icon) = icon {
        let icon_color = if !enabled {
            tokens.text_muted.gamma_multiply(0.45)
        } else if hovered {
            tokens.accent
        } else {
            tokens.text_muted
        };
        let icon_rect =
            egui::Rect::from_center_size(egui::pos2(x + 6.5, rect.center().y), Vec2::splat(13.0));
        paint_icon(ui.painter(), icon_rect, icon, icon_color);
        x += 21.0;
    }

    let fg = if enabled {
        tokens.text_primary
    } else {
        tokens.text_muted.gamma_multiply(0.55)
    };
    let font = FontId::proportional(FONT_SIZE_MONOSPACE);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, fg);
    let text_pos = egui::pos2(x, rect.center().y - galley.size().y * 0.5);
    ui.painter()
        .galley_with_override_text_color(text_pos, galley, fg);

    if let Some(sc) = shortcut {
        let sc_font = FontId::monospace(FONT_SIZE_KEYCAP);
        let sc_color = if !enabled {
            tokens.text_muted.gamma_multiply(0.4)
        } else if hovered {
            tokens.text_secondary
        } else {
            tokens.text_muted
        };
        let sc_galley = ui
            .painter()
            .layout_no_wrap(sc.to_owned(), sc_font, sc_color);
        let chip_w = sc_galley.size().x + 10.0;
        let chip_h = 18.0;
        let chip_rect = egui::Rect::from_min_size(
            egui::pos2(rect.right() - 8.0 - chip_w, rect.center().y - chip_h * 0.5),
            Vec2::new(chip_w, chip_h),
        );
        ui.painter().rect(
            chip_rect,
            CornerRadius::same(RADIUS_SMALL),
            tokens.keycap_bg,
            Stroke::new(1.0, tokens.border),
            StrokeKind::Inside,
        );
        let sc_pos = egui::pos2(
            chip_rect.center().x - sc_galley.size().x * 0.5,
            chip_rect.center().y - sc_galley.size().y * 0.5,
        );
        ui.painter()
            .galley_with_override_text_color(sc_pos, sc_galley, sc_color);
    }

    resp
}

/// Compact `9 px` horizontal divider inside dropdown menus (replaces `egui`'s tall default separator).
pub fn menu_divider(ui: &mut egui::Ui, tokens: &ThemeTokens) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(MENU_WIDTH, 9.0), egui::Sense::hover());
    ui.painter().hline(
        (rect.left() + 6.0)..=(rect.right() - 6.0),
        rect.center().y,
        Stroke::new(1.0, tokens.border),
    );
}

/// Formats shortcuts cleanly for compact menu keycaps (`Ctrl+Comma` -> `Ctrl+,`).
#[must_use]
pub fn format_compact_shortcut(ctx: &egui::Context, shortcut: &egui::KeyboardShortcut) -> String {
    ctx.format_shortcut(shortcut).replace("Comma", ",")
}

/// Output from [`draw_dialog_header`], supporting both close and drag-to-move.
#[derive(Debug, Clone, Copy, Default)]
pub struct DialogHeaderResponse {
    pub close_clicked: bool,
    pub drag_delta: Vec2,
}

/// Renders the unified slim `36 px` draggable dialog header bar with icon, title, and close button.
pub fn draw_dialog_header(
    ui: &mut egui::Ui,
    id: egui::Id,
    icon: Icon,
    title: &str,
    tokens: &ThemeTokens,
) -> DialogHeaderResponse {
    let mut out = DialogHeaderResponse::default();
    let width = ui.available_width();
    let (header_rect, _) =
        ui.allocate_exact_size(Vec2::new(width, DIALOG_HEADER_HEIGHT), egui::Sense::hover());

    let rounding = CornerRadius {
        nw: RADIUS_DIALOG,
        ne: RADIUS_DIALOG,
        sw: 0,
        se: 0,
    };
    ui.painter()
        .rect_filled(header_rect, rounding, tokens.panel_header_bg);
    ui.painter().hline(
        header_rect.x_range(),
        header_rect.bottom(),
        Stroke::new(1.0, tokens.border),
    );

    let close_area_w = 36.0;
    let drag_rect = egui::Rect::from_min_max(
        header_rect.min,
        egui::pos2(
            (header_rect.right() - close_area_w).max(header_rect.left()),
            header_rect.bottom(),
        ),
    );
    let drag_resp = ui.interact(drag_rect, id.with("drag"), egui::Sense::drag());
    if drag_resp.dragged() {
        out.drag_delta = drag_resp.drag_delta();
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    } else if drag_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }

    let inner = header_rect.shrink2(Vec2::new(SPACE_1_5, 0.0));
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            let _ = icon_widget(ui, icon, 14.0, tokens.text_secondary);
            ui.add_space(SPACE_0_5);
            ui.label(
                RichText::new(title)
                    .size(FONT_SIZE_BODY)
                    .strong()
                    .color(tokens.text_primary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (btn_rect, resp) =
                    ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(
                        btn_rect,
                        CornerRadius::same(RADIUS_SMALL),
                        tokens.control_bg,
                    );
                }
                let icon_color = if resp.hovered() {
                    tokens.text_primary
                } else {
                    tokens.text_secondary
                };
                paint_icon(ui.painter(), btn_rect.shrink(6.0), Icon::Close, icon_color);
                if resp.on_hover_text("Close (Esc)").clicked() {
                    out.close_clicked = true;
                }
            });
        },
    );

    out
}

/// Computes a centered dialog position clamped to remain inside `screen_rect`.
#[must_use]
pub fn center_dialog_pos(screen_rect: egui::Rect, size: Vec2) -> egui::Pos2 {
    let raw = screen_rect.center() - size * 0.5;
    clamp_dialog_pos(raw, screen_rect, size)
}

/// Clamps a dialog's top-left corner so its draggable header stays reachable inside `screen_rect`.
#[must_use]
pub fn clamp_dialog_pos(pos: egui::Pos2, screen_rect: egui::Rect, size: Vec2) -> egui::Pos2 {
    let min_x = screen_rect.left() - (size.x - 80.0).max(0.0);
    let max_x = (screen_rect.right() - 80.0).max(screen_rect.left());
    let min_y = screen_rect.top();
    let max_y = (screen_rect.bottom() - DIALOG_HEADER_HEIGHT).max(screen_rect.top());
    egui::pos2(pos.x.clamp(min_x, max_x), pos.y.clamp(min_y, max_y))
}

/// Applies `tokens`, `mode`, desktop `text_styles`, and `ui_scale` to the active `egui::Context`.
pub fn apply_theme(ctx: &egui::Context, tokens: &ThemeTokens, mode: ThemeMode, ui_scale: f32) {
    let mut style = Style {
        text_styles: desktop_text_styles(),
        ..Style::default()
    };
    let mut visuals = if tokens.is_dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    visuals.panel_fill = tokens.panel_bg;
    visuals.window_fill = tokens.elevated_bg;
    visuals.extreme_bg_color = tokens.control_bg;
    visuals.window_stroke = Stroke::new(1.0, tokens.border_strong);
    visuals.window_corner_radius = CornerRadius::same(RADIUS_DIALOG);
    visuals.menu_corner_radius = CornerRadius::same(RADIUS_DIALOG);
    visuals.window_shadow = Shadow {
        offset: [0, 14],
        blur: 36,
        spread: 0,
        color: Color32::from_black_alpha(if tokens.is_dark { 130 } else { 42 }),
    };
    visuals.popup_shadow = Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(if tokens.is_dark { 120 } else { 36 }),
    };

    visuals.hyperlink_color = tokens.accent;
    visuals.error_fg_color = tokens.error;
    visuals.selection.bg_fill = tokens.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0, tokens.accent);

    visuals.widgets.noninteractive.bg_fill = tokens.panel_bg;
    visuals.widgets.noninteractive.weak_bg_fill = tokens.panel_bg;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, tokens.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, tokens.text_primary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(RADIUS_SMALL);

    visuals.widgets.inactive.bg_fill = tokens.control_bg;
    visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, tokens.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, tokens.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(RADIUS_SMALL);

    visuals.widgets.hovered.bg_fill = tokens.accent_soft;
    visuals.widgets.hovered.weak_bg_fill = tokens.menu_hover_bg;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, tokens.border_strong);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, tokens.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(RADIUS_SMALL);

    // Keep fg_stroke set to `text_primary`: egui 0.38 `Visuals::strong_text_color()`
    // reads `widgets.active.text_color()`. Primary filled buttons pass `contrast_text_on` explicitly.
    visuals.widgets.active.bg_fill = tokens.accent;
    visuals.widgets.active.weak_bg_fill = tokens.accent;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, tokens.accent_hover);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, tokens.text_primary);
    visuals.widgets.active.corner_radius = CornerRadius::same(RADIUS_SMALL);

    visuals.widgets.open.bg_fill = tokens.control_bg;
    visuals.widgets.open.weak_bg_fill = tokens.control_bg;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, tokens.border_strong);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, tokens.text_primary);
    visuals.widgets.open.corner_radius = CornerRadius::same(RADIUS_SMALL);

    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(SPACE_1, SPACE_1);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.window_margin = Margin::same(SPACE_2 as i8);
    style.spacing.menu_margin = Margin::same(4);
    style.spacing.interact_size.y = 26.0;

    let theme = if tokens.is_dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    ctx.set_style_of(theme, style);
    let preference = match mode {
        ThemeMode::Dark => ThemePreference::Dark,
        ThemeMode::Light => ThemePreference::Light,
        ThemeMode::System => ThemePreference::System,
    };
    ctx.set_theme(preference);
    ctx.options_mut(|opts| {
        opts.zoom_with_keyboard = false;
    });
    if (ctx.zoom_factor() - ui_scale).abs() > 0.001 {
        ctx.set_zoom_factor(ui_scale);
    }
}

/// Paints a rounded selection ring around an accent swatch.
pub fn paint_swatch_ring(painter: &egui::Painter, rect: egui::Rect, tokens: &ThemeTokens) {
    painter.rect_stroke(
        rect,
        CornerRadius::same(RADIUS_SMALL),
        Stroke::new(2.0, tokens.text_primary),
        StrokeKind::Inside,
    );
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn contrast_ratio(a: Color32, b: Color32) -> f64 {
        let la = relative_luminance(a);
        let lb = relative_luminance(b);
        let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn all_editor_themes_meet_wcag_aa_in_dark_and_light() {
        for editor_theme in EditorTheme::ALL {
            for is_dark in [true, false] {
                let t = ThemeTokens::palette(editor_theme, is_dark);
                assert!(
                    contrast_ratio(t.text_primary, t.panel_bg) >= 7.0,
                    "{editor_theme:?} dark={is_dark} primary/panel"
                );
                assert!(
                    contrast_ratio(t.text_secondary, t.panel_bg) >= 4.5,
                    "{editor_theme:?} dark={is_dark} secondary/panel"
                );
                assert!(
                    contrast_ratio(t.text_muted, t.panel_bg) >= 4.5,
                    "{editor_theme:?} dark={is_dark} muted/panel"
                );
                assert!(
                    contrast_ratio(t.text_muted, t.elevated_bg) >= 4.5,
                    "{editor_theme:?} dark={is_dark} muted/elevated"
                );
                assert!(
                    contrast_ratio(t.text_muted, t.viewer_bg) >= 4.5,
                    "{editor_theme:?} dark={is_dark} muted/viewer"
                );
                assert!(
                    contrast_ratio(t.text_primary, t.menu_bg) >= 7.0,
                    "{editor_theme:?} dark={is_dark} primary/menu"
                );
                assert!(
                    contrast_ratio(t.text_primary, t.menu_hover_bg) >= 7.0,
                    "{editor_theme:?} dark={is_dark} primary/menu_hover"
                );
                assert!(
                    contrast_ratio(t.text_primary, t.sidebar_active_bg()) >= 7.0,
                    "{editor_theme:?} dark={is_dark} primary/sidebar_active"
                );
                assert!(
                    contrast_ratio(t.text_secondary, t.sidebar_bg()) >= 4.5,
                    "{editor_theme:?} dark={is_dark} secondary/sidebar"
                );
            }
        }
    }

    #[test]
    fn strong_text_color_stays_readable_across_all_themes_and_accents() {
        let ctx = egui::Context::default();
        for editor_theme in EditorTheme::ALL {
            for is_dark in [true, false] {
                for preset in ACCENT_PRESETS {
                    let tokens = ThemeTokens::for_editor(editor_theme, is_dark, preset.rgb);
                    let mode = if is_dark {
                        ThemeMode::Dark
                    } else {
                        ThemeMode::Light
                    };
                    apply_theme(&ctx, &tokens, mode, 1.0);
                    let theme = if is_dark {
                        egui::Theme::Dark
                    } else {
                        egui::Theme::Light
                    };
                    let style = ctx.style_of(theme);
                    let strong = style.visuals.strong_text_color();
                    let normal = style.visuals.text_color();
                    assert!(
                        contrast_ratio(strong, tokens.panel_bg) >= 7.0,
                        "strong unreadable for {editor_theme:?}/{} (dark={is_dark})",
                        preset.name
                    );
                    assert!(
                        contrast_ratio(normal, tokens.panel_bg) >= 7.0,
                        "normal unreadable for {editor_theme:?}/{} (dark={is_dark})",
                        preset.name
                    );
                }
            }
        }
    }

    #[test]
    fn desktop_text_scale_eliminates_tiny_default_small_text() {
        let styles = desktop_text_styles();
        assert!(styles[&TextStyle::Small].size >= 11.5);
        assert!(styles[&TextStyle::Body].size >= 13.0);
        assert!(styles[&TextStyle::Button].size >= 13.0);
        assert!(styles[&TextStyle::Heading].size > styles[&TextStyle::Body].size);
    }

    #[test]
    fn accent_button_text_keeps_readable_contrast_across_all_presets() {
        for preset in ACCENT_PRESETS {
            let bg = Color32::from_rgb(preset.rgb.0, preset.rgb.1, preset.rgb.2);
            let fg = contrast_text_on(bg);
            assert!(
                contrast_ratio(fg, bg) >= 4.5,
                "poor contrast for {} ({})",
                preset.name,
                preset.hex
            );
        }
    }

    #[test]
    fn dialog_clamp_keeps_header_reachable() {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1366.0, 768.0));
        let size = egui::vec2(520.0, 360.0);
        let centered = center_dialog_pos(screen, size);
        assert!((centered.x - 423.0).abs() < 0.1);
        assert!((centered.y - 204.0).abs() < 0.1);

        let clamped = clamp_dialog_pos(egui::pos2(5000.0, -200.0), screen, size);
        assert!(clamped.x <= screen.right() - 80.0);
        assert!(clamped.y >= screen.top());
    }

    #[test]
    fn layout_minimums_fit_1366x768() {
        let min_horizontal = MEDIA_DEFAULT_WIDTH + INSPECTOR_DEFAULT_WIDTH + 320.0;
        let min_vertical = MENU_BAR_HEIGHT + TIMELINE_DEFAULT_HEIGHT + 240.0;
        assert!(min_horizontal <= 1366.0);
        assert!(min_vertical <= 768.0);
    }

    #[test]
    fn compact_shortcut_replaces_comma_name() {
        let ctx = egui::Context::default();
        let sc = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Comma);
        let formatted = format_compact_shortcut(&ctx, &sc);
        assert!(!formatted.contains("Comma"));
        assert!(formatted.contains(','));
    }
}
