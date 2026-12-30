//! Movable, always-centered Settings window with live preview, minimalist header search,
//! and a modern `Reset | Apply | Done` footer bar.

use std::collections::BTreeMap;

use egui::{Color32, CornerRadius, Frame, Key, Margin, Pos2, RichText, Stroke, StrokeKind, Vec2};
use kiri_engine::{
    AccentColor, CommandDescriptor, DEFAULT_ACCENT_HEX, DEFAULT_AUTOSAVE_INTERVAL_SECS,
    DEFAULT_AUTOSAVE_VERSIONS, DEFAULT_THUMBNAIL_CACHE_MB, EditorTheme, MAX_AUTOSAVE_VERSIONS,
    MAX_THUMBNAIL_CACHE_MB, MAX_UI_SCALE, MIN_AUTOSAVE_VERSIONS, MIN_THUMBNAIL_CACHE_MB,
    MIN_UI_SCALE, PlaybackResolution, Settings, ThemeMode, default_keymap, find_conflicts,
    resolve_keymap,
};

use crate::icons::{Icon, icon_widget, paint_icon};
use crate::shortcuts::{CaptureResult, capture_shortcut_event, format_binding};
use crate::theme::{
    ACCENT_PRESETS, DIALOG_FOOTER_HEIGHT, DIALOG_HEADER_HEIGHT, FONT_SIZE_BODY, FONT_SIZE_KEYCAP,
    FONT_SIZE_MONOSPACE, FONT_SIZE_SMALL, RADIUS_DIALOG, RADIUS_MEDIUM, RADIUS_SMALL, SPACE_0_5,
    SPACE_1, SPACE_1_5, SPACE_2, ThemeTokens, center_dialog_pos, clamp_dialog_pos,
    contrast_text_on, dialog_frame, paint_swatch_ring,
};

const SETTINGS_DEFAULT_SIZE: Vec2 = Vec2::new(688.0, 504.0);
const SETTINGS_MIN_SIZE: Vec2 = Vec2::new(500.0, 320.0);
const SETTINGS_SIDEBAR_WIDTH: f32 = 144.0;
const SETTINGS_SIDEBAR_ROW_HEIGHT: f32 = 32.0;

/// Incremental Settings categories — add a new variant only when a step implements settings for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsCategory {
    #[default]
    Application,
    Project,
    Media,
    Playback,
    Shortcuts,
}

impl SettingsCategory {
    /// All currently implemented categories in sidebar order.
    pub const ALL: [Self; 5] = [
        Self::Application,
        Self::Project,
        Self::Media,
        Self::Playback,
        Self::Shortcuts,
    ];

    /// Display label in the sidebar.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Application => "Application",
            Self::Project => "Project",
            Self::Media => "Media",
            Self::Playback => "Playback",
            Self::Shortcuts => "Shortcuts",
        }
    }

    /// Icon shown beside the category label.
    #[must_use]
    pub const fn icon(self) -> Icon {
        match self {
            Self::Application => Icon::Settings,
            Self::Project => Icon::Save,
            Self::Media => Icon::Media,
            Self::Playback => Icon::Viewer,
            Self::Shortcuts => Icon::Keyboard,
        }
    }
}

/// Pending actions emitted by the Settings window.
#[derive(Debug, Default)]
pub struct SettingsActions {
    /// Set when the user clicks Apply or Done with unsaved changes (persists to disk).
    pub apply_params: Option<serde_json::Value>,
    /// Set whenever a draft control changes so the app can preview live without saving.
    pub preview_changed: bool,
    /// Set when the dialog is closed via `×` or `Escape` (revert live preview to saved).
    pub cancelled: bool,
    pub dismiss_warning: bool,
    pub clear_thumbnail_cache: bool,
}

/// UI state owned by the Settings window, keeping draft edits separate until Apply / Done.
#[derive(Debug)]
pub struct SettingsWindowState {
    pub open: bool,
    pub window_pos: Option<Pos2>,
    pub active_category: SettingsCategory,
    pub search_open: bool,
    pub search: String,
    pub draft: Settings,
    pub hex_input: String,
    pub hex_error: Option<String>,
    pub focus_search_next_frame: bool,
    /// Command ID currently waiting for a key combination press.
    pub recording_shortcut: Option<String>,
}

impl Default for SettingsWindowState {
    fn default() -> Self {
        let draft = Settings::default();
        let hex_input = draft.accent_color.as_str().to_owned();
        Self {
            open: false,
            window_pos: None,
            active_category: SettingsCategory::default(),
            search_open: false,
            search: String::new(),
            draft,
            hex_input,
            hex_error: None,
            focus_search_next_frame: false,
            recording_shortcut: None,
        }
    }
}

impl SettingsWindowState {
    /// Opens Settings freshly centered in the viewport with search collapsed and draft synced.
    pub fn open_with(&mut self, settings: &Settings) {
        self.open = true;
        self.window_pos = None;
        self.active_category = SettingsCategory::default();
        self.search_open = false;
        self.search.clear();
        self.draft = settings.clone();
        self.hex_input = settings.accent_color.as_str().to_owned();
        self.hex_error = None;
        self.focus_search_next_frame = false;
        self.recording_shortcut = None;
    }

    /// Returns whether the shortcut recorder is actively waiting for key input.
    #[must_use]
    pub const fn is_recording_shortcut(&self) -> bool {
        self.recording_shortcut.is_some()
    }

    /// Synchronizes draft fields from saved `settings` after Apply or external change.
    pub fn sync_from(&mut self, settings: &Settings) {
        self.draft = settings.clone();
        self.hex_input = settings.accent_color.as_str().to_owned();
        self.hex_error = None;
        self.recording_shortcut = None;
    }

    /// Returns whether the draft differs from the currently saved `saved` settings.
    #[must_use]
    pub fn is_dirty(&self, saved: &Settings) -> bool {
        self.draft.theme != saved.theme
            || self.draft.editor_theme != saved.editor_theme
            || self.draft.accent_color != saved.accent_color
            || (self.draft.ui_scale - saved.ui_scale).abs() > 0.001
            || self.draft.shortcuts != saved.shortcuts
            || self.draft.autosave_interval_secs != saved.autosave_interval_secs
            || self.draft.autosave_versions_to_keep != saved.autosave_versions_to_keep
            || self.draft.thumbnail_cache_mb != saved.thumbnail_cache_mb
            || self.draft.playback_resolution != saved.playback_resolution
    }

    /// Returns whether the draft matches factory appearance defaults.
    #[must_use]
    pub fn is_default_appearance(&self) -> bool {
        let defaults = Settings::default();
        self.draft.theme == defaults.theme
            && self.draft.editor_theme == defaults.editor_theme
            && self.draft.accent_color == defaults.accent_color
            && (self.draft.ui_scale - defaults.ui_scale).abs() <= 0.001
    }

    fn build_apply_params(&self, saved: &Settings) -> Option<serde_json::Value> {
        let mut map = serde_json::Map::new();
        if self.draft.theme != saved.theme
            && let Ok(val) = serde_json::to_value(self.draft.theme)
        {
            map.insert("theme".into(), val);
        }
        if self.draft.editor_theme != saved.editor_theme
            && let Ok(val) = serde_json::to_value(self.draft.editor_theme)
        {
            map.insert("editor_theme".into(), val);
        }
        if self.draft.accent_color != saved.accent_color {
            map.insert(
                "accent_color".into(),
                serde_json::Value::String(self.draft.accent_color.as_str().to_owned()),
            );
        }
        if (self.draft.ui_scale - saved.ui_scale).abs() > 0.001 {
            map.insert(
                "ui_scale".into(),
                serde_json::json!((self.draft.ui_scale * 20.0).round() / 20.0),
            );
        }
        if self.draft.shortcuts != saved.shortcuts
            && let Ok(val) = serde_json::to_value(&self.draft.shortcuts)
        {
            map.insert("shortcuts".into(), val);
        }
        if self.draft.autosave_interval_secs != saved.autosave_interval_secs {
            map.insert(
                "autosave_interval_secs".into(),
                serde_json::json!(self.draft.autosave_interval_secs),
            );
        }
        if self.draft.autosave_versions_to_keep != saved.autosave_versions_to_keep {
            map.insert(
                "autosave_versions_to_keep".into(),
                serde_json::json!(self.draft.autosave_versions_to_keep),
            );
        }
        if self.draft.thumbnail_cache_mb != saved.thumbnail_cache_mb {
            map.insert(
                "thumbnail_cache_mb".into(),
                serde_json::json!(self.draft.thumbnail_cache_mb),
            );
        }
        if self.draft.playback_resolution != saved.playback_resolution
            && let Ok(val) = serde_json::to_value(self.draft.playback_resolution)
        {
            map.insert("playback_resolution".into(), val);
        }
        if map.is_empty() {
            None
        } else {
            Some(serde_json::Value::Object(map))
        }
    }
}

/// Checks whether a setting row matches the user's search query.
#[must_use]
pub fn setting_matches_query(query: &str, title: &str, description: &str, keywords: &str) -> bool {
    let trimmed = query.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return true;
    }
    trimmed.split_whitespace().all(|term| {
        title.to_ascii_lowercase().contains(term)
            || description.to_ascii_lowercase().contains(term)
            || keywords.to_ascii_lowercase().contains(term)
    })
}

const SCALE_PRESETS: [f32; 5] = [0.75, 1.0, 1.25, 1.5, 2.0];

/// Draws the movable, frameless Settings dialog with inline header search and `Reset | Apply | Done`.
pub fn draw_settings_window(
    ui: &mut egui::Ui,
    state: &mut SettingsWindowState,
    saved: &Settings,
    commands: &[CommandDescriptor],
    warning: Option<&str>,
    tokens: &ThemeTokens,
) -> SettingsActions {
    let mut actions = SettingsActions::default();
    if !state.open {
        return actions;
    }

    // Active shortcut capture intercepts key events before global Ctrl+F / Escape handling.
    if let Some(target_cmd) = state.recording_shortcut.clone() {
        let result = ui.input(|i| capture_shortcut_event(&i.events));
        match result {
            CaptureResult::None => {}
            CaptureResult::Cancel => {
                state.recording_shortcut = None;
                let _ = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
            }
            CaptureResult::Captured(binding) => {
                let defaults = default_keymap();
                let normalized = binding.canonical_string();
                let matches_default = defaults
                    .get(&target_cmd)
                    .is_some_and(|d| d.canonical_string() == normalized);
                if matches_default {
                    state.draft.shortcuts.remove(&target_cmd);
                } else {
                    state.draft.shortcuts.insert(target_cmd, Some(normalized));
                }
                state.recording_shortcut = None;
                ui.input_mut(|i| i.events.clear());
            }
        }
    } else {
        // Ctrl+F expands inline search inside the Settings header.
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::F)) {
            state.search_open = true;
            state.focus_search_next_frame = true;
        }

        // Escape collapses active search first; pressing Escape again cancels & closes Settings.
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)) {
            if state.search_open {
                state.search_open = false;
                state.search.clear();
            } else {
                state.open = false;
                actions.cancelled = true;
                return actions;
            }
        }
    }

    let screen_rect = ui.ctx().content_rect();
    let window_pos = state
        .window_pos
        .unwrap_or_else(|| center_dialog_pos(screen_rect, SETTINGS_DEFAULT_SIZE));
    let clamped_pos = clamp_dialog_pos(window_pos, screen_rect, SETTINGS_DEFAULT_SIZE);
    state.window_pos = Some(clamped_pos);

    let window_id = egui::Id::unique("kiri_settings_window");
    let mut should_close = false;
    let mut was_cancelled = false;
    let mut drag_delta = Vec2::ZERO;

    egui::Window::new("Settings")
        .id(window_id)
        .title_bar(false)
        .movable(false)
        .frame(dialog_frame(tokens))
        .current_pos(clamped_pos)
        .collapsible(false)
        .resizable(true)
        .default_size(SETTINGS_DEFAULT_SIZE)
        .min_size(SETTINGS_MIN_SIZE)
        .show(ui, |ui| {
            let (close_clicked, delta) = draw_settings_header(ui, window_id, state, tokens);
            drag_delta = delta;
            if close_clicked {
                should_close = true;
                was_cancelled = true;
                return;
            }

            // Middle split: recessed studio sidebar | open hairline-separated content pane.
            let body_h = (ui.available_height() - DIALOG_FOOTER_HEIGHT).max(120.0);
            let body_w = ui.available_width();
            let (body_rect, _) =
                ui.allocate_exact_size(Vec2::new(body_w, body_h), egui::Sense::hover());

            let sidebar_rect = egui::Rect::from_min_size(
                body_rect.min,
                Vec2::new(SETTINGS_SIDEBAR_WIDTH.min(body_w * 0.32), body_h),
            );
            let content_rect = egui::Rect::from_min_max(
                egui::pos2(sidebar_rect.right(), body_rect.top()),
                body_rect.max,
            );

            draw_sidebar(ui, sidebar_rect, state, tokens);

            let content_inner = egui::Rect::from_min_max(
                egui::pos2(content_rect.left() + 20.0, content_rect.top() + 10.0),
                egui::pos2(content_rect.right() - 14.0, content_rect.bottom() - 8.0),
            );
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(content_inner)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
                |ui| {
                    // Quiet category header strip anchored to the top of the open pane.
                    let heading_h = 26.0;
                    let (hdr_rect, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), heading_h),
                        egui::Sense::hover(),
                    );
                    let hdr_galley = ui.painter().layout_no_wrap(
                        state.active_category.display_name().to_owned(),
                        egui::FontId::proportional(FONT_SIZE_BODY),
                        tokens.text_primary,
                    );
                    let hdr_pos = egui::pos2(
                        hdr_rect.left(),
                        hdr_rect.top() + (heading_h - hdr_galley.size().y) * 0.5 - 2.0,
                    );
                    ui.painter().galley_with_override_text_color(
                        hdr_pos,
                        hdr_galley,
                        tokens.text_primary,
                    );
                    ui.painter().hline(
                        hdr_rect.left()..=(hdr_rect.right() - 6.0),
                        hdr_rect.bottom(),
                        Stroke::new(1.0, tokens.border),
                    );

                    if let Some(msg) = warning {
                        ui.add_space(SPACE_1);
                        draw_warning_banner(ui, msg, tokens, &mut actions);
                    }

                    match state.active_category {
                        SettingsCategory::Application => {
                            draw_application_pane(ui, state, tokens, &mut actions);
                        }
                        SettingsCategory::Project => {
                            draw_project_pane(ui, state, tokens);
                        }
                        SettingsCategory::Media => {
                            draw_media_settings_pane(ui, state, tokens, &mut actions);
                        }
                        SettingsCategory::Playback => {
                            draw_playback_settings_pane(ui, state, tokens);
                        }
                        SettingsCategory::Shortcuts => {
                            draw_shortcuts_pane(ui, state, commands, tokens);
                        }
                    }
                },
            );

            draw_footer_bar(ui, state, saved, tokens, &mut actions, &mut should_close);
        });

    if drag_delta != Vec2::ZERO {
        state.window_pos = Some(clamp_dialog_pos(
            clamped_pos + drag_delta,
            screen_rect,
            SETTINGS_DEFAULT_SIZE,
        ));
    }
    if should_close {
        state.open = false;
        if was_cancelled {
            actions.cancelled = true;
        }
    }

    actions
}

/// Slim `36 px` Settings header with draggable title region, expandable inline search, and close button.
fn draw_settings_header(
    ui: &mut egui::Ui,
    id: egui::Id,
    state: &mut SettingsWindowState,
    tokens: &ThemeTokens,
) -> (bool, Vec2) {
    let mut close_clicked = false;
    let mut drag_delta = Vec2::ZERO;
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

    // Reserve right side for search toggle/input + close button; remaining left area drags the dialog.
    let right_reserved = if state.search_open { 232.0 } else { 66.0 };
    let drag_rect = egui::Rect::from_min_max(
        header_rect.min,
        egui::pos2(
            (header_rect.right() - right_reserved).max(header_rect.left() + 80.0),
            header_rect.bottom(),
        ),
    );
    let drag_resp = ui.interact(drag_rect, id.with("drag"), egui::Sense::drag());
    if drag_resp.dragged() {
        drag_delta = drag_resp.drag_delta();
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
            let _ = icon_widget(ui, Icon::Settings, 14.0, tokens.text_secondary);
            ui.add_space(SPACE_0_5);
            ui.label(
                RichText::new("Settings")
                    .size(FONT_SIZE_BODY)
                    .strong()
                    .color(tokens.text_primary),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Close button (rightmost)
                let (close_rect, close_resp) =
                    ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::click());
                if close_resp.hovered() {
                    ui.painter().rect_filled(
                        close_rect,
                        CornerRadius::same(RADIUS_SMALL),
                        tokens.control_bg,
                    );
                }
                let close_color = if close_resp.hovered() {
                    tokens.text_primary
                } else {
                    tokens.text_secondary
                };
                paint_icon(
                    ui.painter(),
                    close_rect.shrink(6.0),
                    Icon::Close,
                    close_color,
                );
                if close_resp.on_hover_text("Close (Esc)").clicked() {
                    close_clicked = true;
                }

                ui.add_space(2.0);

                // Minimalist search toggle icon button (expands inline pill input next to it)
                let (search_rect, search_resp) =
                    ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::click());
                if state.search_open || search_resp.hovered() {
                    ui.painter().rect_filled(
                        search_rect,
                        CornerRadius::same(RADIUS_SMALL),
                        if state.search_open {
                            tokens.accent_soft
                        } else {
                            tokens.control_bg
                        },
                    );
                }
                let search_icon_color = if state.search_open {
                    tokens.accent
                } else if search_resp.hovered() {
                    tokens.text_primary
                } else {
                    tokens.text_secondary
                };
                paint_icon(
                    ui.painter(),
                    search_rect.shrink(5.5),
                    Icon::Search,
                    search_icon_color,
                );
                if search_resp
                    .on_hover_text("Search settings (Ctrl+F)")
                    .clicked()
                {
                    state.search_open = !state.search_open;
                    if state.search_open {
                        state.focus_search_next_frame = true;
                    } else {
                        state.search.clear();
                    }
                }

                if state.search_open {
                    ui.add_space(4.0);
                    let pill_h = 24.0;
                    let pill_w = 162.0;
                    let (pill_rect, _) =
                        ui.allocate_exact_size(Vec2::new(pill_w, pill_h), egui::Sense::hover());
                    ui.painter().rect(
                        pill_rect,
                        CornerRadius::same(RADIUS_MEDIUM),
                        tokens.keycap_bg,
                        Stroke::new(1.0, tokens.border_strong),
                        StrokeKind::Inside,
                    );
                    let text_rect = pill_rect.shrink2(Vec2::new(8.0, 2.0));
                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(text_rect)
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                        |ui| {
                            let clear_space = if state.search.is_empty() { 0.0 } else { 18.0 };
                            let edit = ui.add(
                                egui::TextEdit::singleline(&mut state.search)
                                    .hint_text("Search…")
                                    .frame(Frame::NONE)
                                    .desired_width(text_rect.width() - clear_space),
                            );
                            if state.focus_search_next_frame {
                                edit.request_focus();
                                state.focus_search_next_frame = false;
                            }
                            if !state.search.is_empty() {
                                let (clr_rect, clr_resp) =
                                    ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::click());
                                paint_icon(
                                    ui.painter(),
                                    clr_rect.shrink(3.5),
                                    Icon::Close,
                                    if clr_resp.hovered() {
                                        tokens.text_primary
                                    } else {
                                        tokens.text_muted
                                    },
                                );
                                if clr_resp.on_hover_text("Clear search").clicked() {
                                    state.search.clear();
                                    edit.request_focus();
                                }
                            }
                        },
                    );
                }
            });
        },
    );

    (close_clicked, drag_delta)
}

/// Recessed matte studio sidebar inspired by pro NLE preferences: full-bleed rows,
/// borderless tonal active wash, and a crisp `3 px` left accent indicator bar.
fn draw_sidebar(
    ui: &mut egui::Ui,
    sidebar_rect: egui::Rect,
    state: &mut SettingsWindowState,
    tokens: &ThemeTokens,
) {
    let rail_bg = tokens.sidebar_bg();
    let active_bg = tokens.sidebar_active_bg();

    ui.painter()
        .rect_filled(sidebar_rect, CornerRadius::ZERO, rail_bg);
    ui.painter().vline(
        sidebar_rect.right(),
        sidebar_rect.y_range(),
        Stroke::new(1.0, tokens.border),
    );

    let sidebar_inner = egui::Rect::from_min_max(
        egui::pos2(sidebar_rect.left(), sidebar_rect.top() + 8.0),
        egui::pos2(sidebar_rect.right() - 1.0, sidebar_rect.bottom() - 8.0),
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(sidebar_inner)
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for category in SettingsCategory::ALL {
                let selected = state.active_category == category;
                let item_w = ui.available_width();
                let (item_rect, resp) = ui.allocate_exact_size(
                    Vec2::new(item_w, SETTINGS_SIDEBAR_ROW_HEIGHT),
                    egui::Sense::click(),
                );
                if selected {
                    ui.painter()
                        .rect_filled(item_rect, CornerRadius::ZERO, active_bg);
                    let bar_rect = egui::Rect::from_center_size(
                        egui::pos2(item_rect.left() + 1.5, item_rect.center().y),
                        Vec2::new(3.0, 16.0),
                    );
                    ui.painter()
                        .rect_filled(bar_rect, CornerRadius::same(2), tokens.accent);
                } else if resp.hovered() {
                    ui.painter().rect_filled(
                        item_rect,
                        CornerRadius::ZERO,
                        tokens.control_bg.gamma_multiply(0.45),
                    );
                }
                let icon_color = if selected {
                    tokens.accent
                } else if resp.hovered() {
                    tokens.text_primary
                } else {
                    tokens.text_muted
                };
                let text_color = if selected || resp.hovered() {
                    tokens.text_primary
                } else {
                    tokens.text_secondary
                };
                let icon_rect = egui::Rect::from_center_size(
                    egui::pos2(item_rect.left() + 20.0, item_rect.center().y),
                    Vec2::splat(13.5),
                );
                paint_icon(ui.painter(), icon_rect, category.icon(), icon_color);
                let galley = ui.painter().layout_no_wrap(
                    category.display_name().to_owned(),
                    egui::FontId::proportional(FONT_SIZE_BODY - 1.0),
                    text_color,
                );
                let text_pos = egui::pos2(
                    item_rect.left() + 34.0,
                    item_rect.center().y - galley.size().y * 0.5,
                );
                ui.painter()
                    .galley_with_override_text_color(text_pos, galley, text_color);
                if resp.clicked() {
                    state.active_category = category;
                }
            }
        },
    );
}

fn draw_application_pane(
    ui: &mut egui::Ui,
    state: &mut SettingsWindowState,
    tokens: &ThemeTokens,
    actions: &mut SettingsActions,
) {
    let show_theme = setting_matches_query(
        &state.search,
        "Theme",
        "Dark, light, or follow system appearance.",
        "appearance mode color colour dark light system application",
    );
    let show_editor_theme = setting_matches_query(
        &state.search,
        "Editor theme",
        "Surface palette across panels, menus, and dialogs.",
        "editor theme palette titanium basalt spruce midnight ink charcoal stone application",
    );
    let show_accent = setting_matches_query(
        &state.search,
        "Accent colour",
        "Active highlights and focus rings.",
        "accent color colour hex swatch highlight appearance application",
    );
    let show_scale = setting_matches_query(
        &state.search,
        "UI scale",
        "Text and interface size across Kiri.",
        "scale zoom size dpi font text interface ui application",
    );

    egui::ScrollArea::vertical()
        .id_salt("kiri_settings_app_scroll")
        .max_height(ui.available_height())
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            Frame::new()
                .inner_margin(Margin {
                    left: 0,
                    right: 6,
                    top: 0,
                    bottom: 0,
                })
                .show(ui, |ui| {
                    if !show_theme && !show_editor_theme && !show_accent && !show_scale {
                        draw_empty_search(ui, &mut state.search, tokens);
                        return;
                    }

                    if show_theme {
                        draw_theme_row(ui, state, tokens, actions);
                        if show_editor_theme || show_accent || show_scale {
                            draw_row_divider(ui, tokens);
                        }
                    }
                    if show_editor_theme {
                        draw_editor_theme_row(ui, state, tokens, actions);
                        if show_accent || show_scale {
                            draw_row_divider(ui, tokens);
                        }
                    }
                    if show_accent {
                        draw_accent_row(ui, state, tokens, actions);
                        if show_scale {
                            draw_row_divider(ui, tokens);
                        }
                    }
                    if show_scale {
                        draw_scale_row(ui, state, tokens, actions);
                    }
                });
        });
}

fn draw_shortcuts_pane(
    ui: &mut egui::Ui,
    state: &mut SettingsWindowState,
    commands: &[CommandDescriptor],
    tokens: &ThemeTokens,
) {
    let defaults = default_keymap();
    let effective = resolve_keymap(&state.draft.shortcuts);
    let conflicts = find_conflicts(&effective);

    let mut conflict_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for conflict in &conflicts {
        for cmd_id in &conflict.command_ids {
            let others: Vec<String> = conflict
                .command_ids
                .iter()
                .filter(|other| *other != cmd_id)
                .map(|other| {
                    commands
                        .iter()
                        .find(|c| &c.id == other)
                        .map_or_else(|| other.clone(), |c| c.title.clone())
                })
                .collect();
            conflict_map.insert(cmd_id.clone(), others);
        }
    }

    let mut visible: Vec<&CommandDescriptor> = commands
        .iter()
        .filter(|desc| {
            let bindable = defaults.contains_key(&desc.id)
                || state.draft.shortcuts.contains_key(&desc.id)
                || desc.id == "ui.history"
                || desc.id == "project.rename";
            if !bindable {
                return false;
            }
            let binding_kw = effective
                .get(&desc.id)
                .map(|b| b.canonical_string())
                .unwrap_or_default();
            setting_matches_query(
                &state.search,
                &desc.title,
                &desc.description,
                &format!(
                    "{} {} {} shortcut keybind hotkey",
                    desc.id, desc.category, binding_kw
                ),
            )
        })
        .collect();
    visible.sort_by(|a, b| a.category.cmp(&b.category).then(a.title.cmp(&b.title)));

    if !conflicts.is_empty() {
        ui.add_space(SPACE_1);
        Frame::new()
            .fill(
                tokens
                    .error
                    .gamma_multiply(if tokens.is_dark { 0.14 } else { 0.10 }),
            )
            .stroke(Stroke::new(1.0, tokens.error.gamma_multiply(0.55)))
            .corner_radius(CornerRadius::same(RADIUS_MEDIUM))
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let (icon_rect, _) =
                        ui.allocate_exact_size(Vec2::splat(13.0), egui::Sense::hover());
                    paint_icon(ui.painter(), icon_rect, Icon::Warning, tokens.error);
                    let msg = if conflicts.len() == 1 {
                        format!(
                            "1 shortcut conflict: {} is assigned to multiple commands.",
                            conflicts[0].binding
                        )
                    } else {
                        format!(
                            "{} shortcut conflicts detected. Click a keycap to rebind.",
                            conflicts.len()
                        )
                    };
                    ui.label(
                        RichText::new(msg)
                            .size(FONT_SIZE_SMALL)
                            .color(tokens.text_primary),
                    );
                });
            });
    }

    egui::ScrollArea::vertical()
        .id_salt("kiri_settings_shortcuts_scroll")
        .max_height(ui.available_height())
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            Frame::new()
                .inner_margin(Margin {
                    left: 0,
                    right: 6,
                    top: 4,
                    bottom: 4,
                })
                .show(ui, |ui| {
                    if visible.is_empty() {
                        draw_empty_search(ui, &mut state.search, tokens);
                        return;
                    }

                    for (idx, desc) in visible.iter().enumerate() {
                        let is_recording =
                            state.recording_shortcut.as_deref() == Some(desc.id.as_str());
                        let is_overridden = state.draft.shortcuts.contains_key(&desc.id);
                        let effective_binding = effective.get(&desc.id);
                        let conflict_names = conflict_map.get(&desc.id);
                        let has_conflict = conflict_names.is_some();

                        let row_w = ui.available_width();
                        let (row_rect, _) =
                            ui.allocate_exact_size(Vec2::new(row_w, 37.0), egui::Sense::hover());

                        // Left: command title + subtle category / id hint.
                        let text_rect = egui::Rect::from_min_max(
                            row_rect.min,
                            egui::pos2(
                                (row_rect.right() - 188.0).max(row_rect.left() + 80.0),
                                row_rect.bottom(),
                            ),
                        );
                        ui.scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(text_rect)
                                .layout(egui::Layout::left_to_right(egui::Align::Center)),
                            |ui| {
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    ui.label(
                                        RichText::new(&desc.title)
                                            .size(FONT_SIZE_BODY - 0.5)
                                            .color(tokens.text_primary),
                                    );
                                    ui.label(
                                        RichText::new(format!("{} · {}", desc.category, desc.id))
                                            .size(FONT_SIZE_KEYCAP)
                                            .color(tokens.text_muted),
                                    );
                                });
                            },
                        );

                        // Right spine: warning badge + clickable keycap recorder + unbind/reset.
                        let right_rect = egui::Rect::from_min_max(
                            egui::pos2(text_rect.right(), row_rect.top()),
                            row_rect.max,
                        );
                        ui.scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(right_rect)
                                .layout(egui::Layout::right_to_left(egui::Align::Center)),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;

                                // Clear / Unbind button.
                                if effective_binding.is_some() {
                                    let (clr_rect, clr_resp) = ui.allocate_exact_size(
                                        Vec2::splat(20.0),
                                        egui::Sense::click(),
                                    );
                                    if clr_resp.hovered() {
                                        ui.painter().rect_filled(
                                            clr_rect,
                                            CornerRadius::same(RADIUS_SMALL),
                                            tokens.control_bg,
                                        );
                                    }
                                    paint_icon(
                                        ui.painter(),
                                        clr_rect.shrink(4.5),
                                        Icon::Close,
                                        if clr_resp.hovered() {
                                            tokens.text_primary
                                        } else {
                                            tokens.text_muted
                                        },
                                    );
                                    if clr_resp.on_hover_text("Unbind shortcut").clicked() {
                                        if defaults.contains_key(&desc.id) {
                                            state.draft.shortcuts.insert(desc.id.clone(), None);
                                        } else {
                                            state.draft.shortcuts.remove(&desc.id);
                                        }
                                        if is_recording {
                                            state.recording_shortcut = None;
                                        }
                                    }
                                } else {
                                    // Reserve the trailing unbind slot so all keycap pills align on one spine.
                                    ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::hover());
                                }

                                // Recessed clickable keycap pill (locked to a single vertical spine).
                                let key_label = if is_recording {
                                    "Press keys…".to_owned()
                                } else if let Some(b) = effective_binding {
                                    format_binding(ui.ctx(), b)
                                } else {
                                    "Unbound".to_owned()
                                };
                                let pill_w = 104.0;
                                let pill_h = 24.0;
                                let (pill_rect, pill_resp) = ui.allocate_exact_size(
                                    Vec2::new(pill_w, pill_h),
                                    egui::Sense::click(),
                                );
                                let fill = if is_recording {
                                    tokens.accent_soft
                                } else {
                                    tokens.keycap_bg
                                };
                                let stroke_color = if is_recording {
                                    tokens.accent
                                } else if has_conflict {
                                    tokens.error
                                } else if pill_resp.hovered() {
                                    tokens.border_strong
                                } else {
                                    tokens.border
                                };
                                ui.painter().rect(
                                    pill_rect,
                                    CornerRadius::same(RADIUS_SMALL),
                                    fill,
                                    Stroke::new(1.0, stroke_color),
                                    StrokeKind::Inside,
                                );
                                let fg = if is_recording {
                                    tokens.accent
                                } else if effective_binding.is_some() {
                                    tokens.text_primary
                                } else {
                                    tokens.text_muted
                                };
                                let font = if is_recording {
                                    egui::FontId::proportional(FONT_SIZE_KEYCAP)
                                } else {
                                    egui::FontId::monospace(FONT_SIZE_KEYCAP)
                                };
                                let galley = ui.painter().layout_no_wrap(key_label, font, fg);
                                let pos = egui::pos2(
                                    pill_rect.center().x - galley.size().x * 0.5,
                                    pill_rect.center().y - galley.size().y * 0.5,
                                );
                                ui.painter()
                                    .galley_with_override_text_color(pos, galley, fg);

                                let tip = if is_recording {
                                    "Press a key combination (Esc to cancel)".to_owned()
                                } else if let Some(others) = conflict_names {
                                    format!(
                                        "Conflicts with: {} — click to rebind",
                                        others.join(", ")
                                    )
                                } else {
                                    "Click to record a new shortcut".to_owned()
                                };
                                if pill_resp.on_hover_text(tip).clicked() {
                                    state.recording_shortcut = if is_recording {
                                        None
                                    } else {
                                        Some(desc.id.clone())
                                    };
                                }

                                // Reset-to-default icon sits left of the pill so every keycap stays aligned.
                                if is_overridden {
                                    let (rst_rect, rst_resp) = ui.allocate_exact_size(
                                        Vec2::splat(20.0),
                                        egui::Sense::click(),
                                    );
                                    if rst_resp.hovered() {
                                        ui.painter().rect_filled(
                                            rst_rect,
                                            CornerRadius::same(RADIUS_SMALL),
                                            tokens.control_bg,
                                        );
                                    }
                                    paint_icon(
                                        ui.painter(),
                                        rst_rect.shrink(4.0),
                                        Icon::Undo,
                                        if rst_resp.hovered() {
                                            tokens.accent
                                        } else {
                                            tokens.text_secondary
                                        },
                                    );
                                    if rst_resp
                                        .on_hover_text("Reset shortcut to default")
                                        .clicked()
                                    {
                                        state.draft.shortcuts.remove(&desc.id);
                                        if is_recording {
                                            state.recording_shortcut = None;
                                        }
                                    }
                                }

                                if let Some(others) = conflict_names {
                                    let (warn_rect, warn_resp) = ui.allocate_exact_size(
                                        Vec2::splat(16.0),
                                        egui::Sense::hover(),
                                    );
                                    paint_icon(
                                        ui.painter(),
                                        warn_rect.shrink(1.0),
                                        Icon::Warning,
                                        tokens.error,
                                    );
                                    warn_resp.on_hover_text(format!(
                                        "Shortcut conflict with {}",
                                        others.join(", ")
                                    ));
                                }
                            },
                        );

                        if idx + 1 < visible.len() {
                            draw_row_divider(ui, tokens);
                        }
                    }
                });
        });
}

fn draw_empty_search(ui: &mut egui::Ui, search: &mut String, tokens: &ThemeTokens) {
    ui.add_space(SPACE_2);
    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new(format!("No settings match \"{}\"", search.trim()))
                .color(tokens.text_secondary),
        );
        ui.add_space(SPACE_1);
        if ui.button("Clear search").clicked() {
            search.clear();
        }
    });
}

fn draw_row_divider(ui: &mut egui::Ui, tokens: &ThemeTokens) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), egui::Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(1.0, tokens.border),
    );
}

fn draw_warning_banner(
    ui: &mut egui::Ui,
    message: &str,
    tokens: &ThemeTokens,
    actions: &mut SettingsActions,
) {
    Frame::new()
        .fill(tokens.accent_soft)
        .stroke(Stroke::new(1.0, tokens.accent))
        .corner_radius(CornerRadius::same(RADIUS_MEDIUM))
        .inner_margin(Margin::symmetric(SPACE_1_5 as i8, SPACE_1 as i8))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(message)
                        .size(FONT_SIZE_SMALL)
                        .color(tokens.text_primary),
                );
                if ui.small_button("Dismiss").clicked() {
                    actions.dismiss_warning = true;
                }
            });
        });
}

fn draw_row_label(ui: &mut egui::Ui, title: &str, hint: &str, tokens: &ThemeTokens) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(
            RichText::new(title)
                .size(FONT_SIZE_BODY)
                .strong()
                .color(tokens.text_primary),
        );
        ui.label(
            RichText::new(hint)
                .size(FONT_SIZE_SMALL)
                .color(tokens.text_muted),
        );
    });
}

fn draw_theme_row(
    ui: &mut egui::Ui,
    state: &mut SettingsWindowState,
    tokens: &ThemeTokens,
    actions: &mut SettingsActions,
) {
    ui.add_space(SPACE_2);
    ui.horizontal(|ui| {
        draw_row_label(
            ui,
            "Theme",
            "Dark, light, or follow system appearance.",
            tokens,
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            Frame::new()
                .fill(tokens.keycap_bg)
                .stroke(Stroke::new(1.0, tokens.border))
                .corner_radius(CornerRadius::same(RADIUS_MEDIUM))
                .inner_margin(Margin::same(2))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    // Draw in explicit LTR order because outer layout is right_to_left.
                    for mode in ThemeMode::ALL.into_iter().rev() {
                        let selected = state.draft.theme == mode;
                        let fill = if selected {
                            tokens.control_bg
                        } else {
                            Color32::TRANSPARENT
                        };
                        let stroke = if selected {
                            Stroke::new(1.0, tokens.border_strong)
                        } else {
                            Stroke::NONE
                        };
                        let text_color = if selected {
                            tokens.text_primary
                        } else {
                            tokens.text_secondary
                        };
                        let btn =
                            egui::Button::new(RichText::new(mode.display_name()).color(text_color))
                                .fill(fill)
                                .stroke(stroke)
                                .corner_radius(CornerRadius::same(RADIUS_SMALL));
                        if ui
                            .add(btn)
                            .on_hover_text(format!(
                                "Preview {} theme",
                                mode.display_name().to_lowercase()
                            ))
                            .clicked()
                            && !selected
                        {
                            state.draft.theme = mode;
                            actions.preview_changed = true;
                        }
                    }
                });
        });
    });
    ui.add_space(SPACE_2);
}

fn draw_editor_theme_row(
    ui: &mut egui::Ui,
    state: &mut SettingsWindowState,
    tokens: &ThemeTokens,
    actions: &mut SettingsActions,
) {
    ui.add_space(SPACE_2);
    draw_row_label(
        ui,
        "Editor theme",
        "Surface palette across panels, menus, and dialogs.",
        tokens,
    );
    ui.add_space(SPACE_1_5);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
        let avail_w = ui.available_width();
        let count = EditorTheme::ALL.len() as f32;
        let btn_w = ((avail_w - 8.0 * (count - 1.0)) / count).max(108.0);
        for theme in EditorTheme::ALL {
            let selected = state.draft.editor_theme == theme;
            let fill = if selected {
                tokens.accent_soft
            } else {
                tokens.keycap_bg
            };
            let stroke = Stroke::new(
                1.0,
                if selected {
                    tokens.accent
                } else {
                    tokens.border
                },
            );
            let preview = ThemeTokens::palette(theme, tokens.is_dark);
            let btn_size = Vec2::new(btn_w, 38.0);
            let (rect, resp) = ui.allocate_exact_size(btn_size, egui::Sense::click());
            let tile_stroke = if !selected && resp.hovered() {
                Stroke::new(1.0, tokens.border_strong)
            } else {
                stroke
            };
            ui.painter().rect(
                rect,
                CornerRadius::same(RADIUS_MEDIUM),
                fill,
                tile_stroke,
                StrokeKind::Inside,
            );

            // Miniature 3-tone studio UI chip (canvas rail + header strip + panel body)
            // so all four themes read distinctly in both Dark and Light modes.
            let chip_rect = egui::Rect::from_center_size(
                egui::pos2(rect.left() + 19.0, rect.center().y),
                Vec2::new(22.0, 16.0),
            );
            ui.painter()
                .rect_filled(chip_rect, CornerRadius::same(3), preview.panel_bg);
            let header_strip = egui::Rect::from_min_max(
                chip_rect.min,
                egui::pos2(chip_rect.right(), chip_rect.top() + 5.0),
            );
            ui.painter().rect_filled(
                header_strip,
                CornerRadius {
                    nw: 3,
                    ne: 3,
                    sw: 0,
                    se: 0,
                },
                preview.panel_header_bg,
            );
            let rail_strip = egui::Rect::from_min_max(
                egui::pos2(chip_rect.left(), chip_rect.top() + 5.0),
                egui::pos2(chip_rect.left() + 7.0, chip_rect.bottom()),
            );
            ui.painter().rect_filled(
                rail_strip,
                CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: 3,
                    se: 0,
                },
                preview.canvas_bg,
            );
            ui.painter().rect_stroke(
                chip_rect,
                CornerRadius::same(3),
                Stroke::new(1.0, preview.border_strong),
                StrokeKind::Inside,
            );

            let text_color = if selected || resp.hovered() {
                tokens.text_primary
            } else {
                tokens.text_secondary
            };
            let galley = ui.painter().layout_no_wrap(
                theme.display_name().to_owned(),
                egui::FontId::proportional(FONT_SIZE_SMALL),
                text_color,
            );
            let text_pos = egui::pos2(rect.left() + 36.0, rect.center().y - galley.size().y * 0.5);
            ui.painter()
                .galley_with_override_text_color(text_pos, galley, text_color);
            if resp.on_hover_text(theme.description()).clicked() && !selected {
                state.draft.editor_theme = theme;
                actions.preview_changed = true;
            }
        }
    });
    ui.add_space(SPACE_2);
}

fn draw_accent_row(
    ui: &mut egui::Ui,
    state: &mut SettingsWindowState,
    tokens: &ThemeTokens,
    actions: &mut SettingsActions,
) {
    ui.add_space(SPACE_2);
    ui.horizontal(|ui| {
        draw_row_label(
            ui,
            "Accent colour",
            "Active highlights and focus rings.",
            tokens,
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // Fixed-height recessed hex input well flush against the right spine.
            let pill_size = Vec2::new(80.0, 26.0);
            let (pill_rect, _) = ui.allocate_exact_size(pill_size, egui::Sense::hover());
            let well_border = if state.hex_error.is_some() {
                tokens.error
            } else {
                tokens.border
            };
            ui.painter().rect(
                pill_rect,
                CornerRadius::same(RADIUS_MEDIUM),
                tokens.keycap_bg,
                Stroke::new(1.0, well_border),
                StrokeKind::Inside,
            );
            let text_rect = pill_rect.shrink2(Vec2::new(8.0, 2.0));
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(text_rect)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut state.hex_input)
                            .font(egui::FontId::monospace(FONT_SIZE_MONOSPACE))
                            .frame(Frame::NONE)
                            .desired_width(text_rect.width())
                            .hint_text(DEFAULT_ACCENT_HEX),
                    );
                    if resp.changed() {
                        match AccentColor::parse(&state.hex_input) {
                            Ok(parsed) => {
                                if state.draft.accent_color != parsed {
                                    state.draft.accent_color = parsed;
                                    actions.preview_changed = true;
                                }
                                state.hex_error = None;
                            }
                            Err(err) => {
                                state.hex_error = Some(err.to_string());
                            }
                        }
                    }
                },
            );

            ui.add_space(8.0);

            ui.spacing_mut().item_spacing.x = 4.0;
            for preset in ACCENT_PRESETS.into_iter().rev() {
                let color = Color32::from_rgb(preset.rgb.0, preset.rgb.1, preset.rgb.2);
                let selected = state.draft.accent_color.rgb() == preset.rgb;
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::click());
                ui.painter()
                    .rect_filled(rect.shrink(2.0), CornerRadius::same(RADIUS_SMALL), color);
                if selected {
                    paint_swatch_ring(ui.painter(), rect, tokens);
                } else if resp.hovered() {
                    ui.painter().rect_stroke(
                        rect,
                        CornerRadius::same(RADIUS_SMALL),
                        Stroke::new(1.0, tokens.border_strong),
                        StrokeKind::Inside,
                    );
                }
                if resp
                    .on_hover_text(format!("{} ({})", preset.name, preset.hex))
                    .clicked()
                    && !selected
                {
                    state.draft.accent_color =
                        AccentColor::from_rgb(preset.rgb.0, preset.rgb.1, preset.rgb.2);
                    state.hex_input = preset.hex.to_owned();
                    state.hex_error = None;
                    actions.preview_changed = true;
                }
            }
        });
    });
    if let Some(err) = &state.hex_error {
        ui.add_space(SPACE_0_5);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(err).size(FONT_SIZE_SMALL).color(tokens.error));
        });
    }
    ui.add_space(SPACE_2);
}

fn draw_scale_row(
    ui: &mut egui::Ui,
    state: &mut SettingsWindowState,
    tokens: &ThemeTokens,
    actions: &mut SettingsActions,
) {
    ui.add_space(SPACE_2);
    ui.horizontal(|ui| {
        draw_row_label(
            ui,
            "UI scale",
            "Text and interface size across Kiri.",
            tokens,
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let pct_text = format!("{}%", (state.draft.ui_scale * 100.0).round() as i32);
            let (pct_rect, _) = ui.allocate_exact_size(Vec2::new(42.0, 20.0), egui::Sense::hover());
            let pct_galley = ui.painter().layout_no_wrap(
                pct_text,
                egui::FontId::monospace(FONT_SIZE_MONOSPACE),
                tokens.text_primary,
            );
            let pct_pos = egui::pos2(
                pct_rect.right() - pct_galley.size().x,
                pct_rect.center().y - pct_galley.size().y * 0.5,
            );
            ui.painter()
                .galley_with_override_text_color(pct_pos, pct_galley, tokens.text_primary);
            ui.spacing_mut().slider_width = 148.0;
            let slider = ui.add(
                egui::Slider::new(&mut state.draft.ui_scale, MIN_UI_SCALE..=MAX_UI_SCALE)
                    .step_by(0.05)
                    .show_value(false),
            );
            if slider.changed() {
                state.draft.ui_scale = (state.draft.ui_scale * 20.0).round() / 20.0;
                actions.preview_changed = true;
            }
        });
    });
    ui.add_space(SPACE_1);
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            Frame::new()
                .fill(tokens.keycap_bg)
                .stroke(Stroke::new(1.0, tokens.border))
                .corner_radius(CornerRadius::same(RADIUS_MEDIUM))
                .inner_margin(Margin::same(2))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for preset in SCALE_PRESETS.into_iter().rev() {
                        let pct = (preset * 100.0).round() as i32;
                        let selected = (state.draft.ui_scale - preset).abs() < 0.01;
                        let fill = if selected {
                            tokens.control_bg
                        } else {
                            Color32::TRANSPARENT
                        };
                        let stroke = if selected {
                            Stroke::new(1.0, tokens.border_strong)
                        } else {
                            Stroke::NONE
                        };
                        let btn = egui::Button::new(
                            RichText::new(format!("{pct}%"))
                                .size(FONT_SIZE_SMALL)
                                .color(if selected {
                                    tokens.text_primary
                                } else {
                                    tokens.text_secondary
                                }),
                        )
                        .fill(fill)
                        .stroke(stroke)
                        .corner_radius(CornerRadius::same(RADIUS_SMALL));
                        if ui
                            .add(btn)
                            .on_hover_text(format!("Preview UI scale at {pct}%"))
                            .clicked()
                            && !selected
                        {
                            state.draft.ui_scale = preset;
                            actions.preview_changed = true;
                        }
                    }
                });
        });
    });
    ui.add_space(SPACE_1_5);
}

fn draw_playback_settings_pane(
    ui: &mut egui::Ui,
    state: &mut SettingsWindowState,
    tokens: &ThemeTokens,
) {
    let show_res = setting_matches_query(
        &state.search,
        "Playback resolution",
        "Decode resolution for smoother viewer playback.",
        "playback resolution full half quarter proxy viewer decode speed",
    );
    egui::ScrollArea::vertical()
        .id_salt("kiri_settings_playback_scroll")
        .max_height(ui.available_height())
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            Frame::new()
                .inner_margin(Margin {
                    left: 0,
                    right: 6,
                    top: 0,
                    bottom: 0,
                })
                .show(ui, |ui| {
                    if !show_res {
                        draw_empty_search(ui, &mut state.search, tokens);
                        return;
                    }
                    ui.add_space(SPACE_2);
                    ui.horizontal(|ui| {
                        draw_row_label(
                            ui,
                            "Playback resolution",
                            "Decode resolution for smoother viewer playback.",
                            tokens,
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            Frame::new()
                                .fill(tokens.keycap_bg)
                                .stroke(Stroke::new(1.0, tokens.border))
                                .corner_radius(CornerRadius::same(RADIUS_MEDIUM))
                                .inner_margin(Margin::same(2))
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    for mode in PlaybackResolution::ALL.into_iter().rev() {
                                        let selected = state.draft.playback_resolution == mode;
                                        let btn = egui::Button::new(
                                            RichText::new(mode.display_name())
                                                .size(FONT_SIZE_SMALL)
                                                .color(if selected {
                                                    tokens.text_primary
                                                } else {
                                                    tokens.text_secondary
                                                }),
                                        )
                                        .fill(if selected {
                                            tokens.control_bg
                                        } else {
                                            Color32::TRANSPARENT
                                        })
                                        .stroke(if selected {
                                            Stroke::new(1.0, tokens.border_strong)
                                        } else {
                                            Stroke::NONE
                                        })
                                        .corner_radius(CornerRadius::same(RADIUS_SMALL));
                                        if ui.add(btn).clicked() && !selected {
                                            state.draft.playback_resolution = mode;
                                        }
                                    }
                                });
                        });
                    });
                    ui.add_space(SPACE_2);
                });
        });
}

fn draw_media_settings_pane(
    ui: &mut egui::Ui,
    state: &mut SettingsWindowState,
    tokens: &ThemeTokens,
    actions: &mut SettingsActions,
) {
    let show_cache = setting_matches_query(
        &state.search,
        "Thumbnail cache size",
        "Maximum disk space used for cached media thumbnails.",
        "thumbnail cache disk size megabytes mb gb media clear",
    );

    egui::ScrollArea::vertical()
        .id_salt("kiri_settings_media_scroll")
        .max_height(ui.available_height())
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            Frame::new()
                .inner_margin(Margin {
                    left: 0,
                    right: 6,
                    top: 0,
                    bottom: 0,
                })
                .show(ui, |ui| {
                    if !show_cache {
                        draw_empty_search(ui, &mut state.search, tokens);
                        return;
                    }

                    ui.add_space(SPACE_2);
                    ui.horizontal(|ui| {
                        draw_row_label(
                            ui,
                            "Thumbnail cache size",
                            "Max disk space for cached thumbnails.",
                            tokens,
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let label = if state.draft.thumbnail_cache_mb >= 1024
                                && state.draft.thumbnail_cache_mb % 1024 == 0
                            {
                                format!("{} GB", state.draft.thumbnail_cache_mb / 1024)
                            } else {
                                format!("{} MB", state.draft.thumbnail_cache_mb)
                            };
                            let (val_r, _) =
                                ui.allocate_exact_size(Vec2::new(62.0, 20.0), egui::Sense::hover());
                            let galley = ui.painter().layout_no_wrap(
                                label,
                                egui::FontId::monospace(FONT_SIZE_MONOSPACE),
                                tokens.text_primary,
                            );
                            ui.painter().galley_with_override_text_color(
                                egui::pos2(
                                    val_r.right() - galley.size().x,
                                    val_r.center().y - galley.size().y * 0.5,
                                ),
                                galley,
                                tokens.text_primary,
                            );
                            ui.spacing_mut().slider_width = 148.0;
                            let mut val = state.draft.thumbnail_cache_mb;
                            let slider = ui.add(
                                egui::Slider::new(
                                    &mut val,
                                    MIN_THUMBNAIL_CACHE_MB..=MAX_THUMBNAIL_CACHE_MB,
                                )
                                .logarithmic(true)
                                .show_value(false),
                            );
                            if slider.changed() {
                                state.draft.thumbnail_cache_mb = val;
                            }
                        });
                    });
                    ui.add_space(SPACE_1);
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            Frame::new()
                                .fill(tokens.keycap_bg)
                                .stroke(Stroke::new(1.0, tokens.border))
                                .corner_radius(CornerRadius::same(RADIUS_MEDIUM))
                                .inner_margin(Margin::same(2))
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    let presets: [(u32, &str); 5] = [
                                        (1024, "1 GB"),
                                        (512, "512 MB"),
                                        (256, "256 MB"),
                                        (128, "128 MB"),
                                        (64, "64 MB"),
                                    ];
                                    for (mb, label) in presets {
                                        let selected = state.draft.thumbnail_cache_mb == mb;
                                        let btn = egui::Button::new(
                                            RichText::new(label).size(FONT_SIZE_SMALL).color(
                                                if selected {
                                                    tokens.text_primary
                                                } else {
                                                    tokens.text_secondary
                                                },
                                            ),
                                        )
                                        .fill(if selected {
                                            tokens.control_bg
                                        } else {
                                            Color32::TRANSPARENT
                                        })
                                        .stroke(if selected {
                                            Stroke::new(1.0, tokens.border_strong)
                                        } else {
                                            Stroke::NONE
                                        })
                                        .corner_radius(CornerRadius::same(RADIUS_SMALL));
                                        if ui.add(btn).clicked() && !selected {
                                            state.draft.thumbnail_cache_mb = mb;
                                        }
                                    }
                                });
                        });
                    });
                    ui.add_space(SPACE_2);
                    draw_row_divider(ui, tokens);
                    ui.add_space(SPACE_2);
                    ui.horizontal(|ui| {
                        draw_row_label(
                            ui,
                            "Clear thumbnail cache",
                            "Remove stored preview thumbnails. They regenerate on demand.",
                            tokens,
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let btn = egui::Button::new(
                                RichText::new("Clear Cache")
                                    .size(FONT_SIZE_SMALL)
                                    .color(tokens.text_primary),
                            )
                            .fill(tokens.control_bg)
                            .stroke(Stroke::new(1.0, tokens.border_strong))
                            .corner_radius(CornerRadius::same(RADIUS_SMALL))
                            .min_size(Vec2::new(96.0, 26.0));
                            if ui.add(btn).clicked() {
                                actions.clear_thumbnail_cache = true;
                            }
                        });
                    });
                    let _ = DEFAULT_THUMBNAIL_CACHE_MB;
                    ui.add_space(SPACE_2);
                });
        });
}

fn draw_project_pane(ui: &mut egui::Ui, state: &mut SettingsWindowState, tokens: &ThemeTokens) {
    let show_interval = setting_matches_query(
        &state.search,
        "Autosave interval",
        "How often unsaved project edits create a rolling backup.",
        "autosave backup interval seconds minutes recovery project off",
    );
    let show_versions = setting_matches_query(
        &state.search,
        "Versions to keep",
        "Maximum rolling autosave snapshots retained per project.",
        "autosave versions keep history snapshots limit backup project",
    );

    egui::ScrollArea::vertical()
        .id_salt("kiri_settings_project_scroll")
        .max_height(ui.available_height())
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            Frame::new()
                .inner_margin(Margin {
                    left: 0,
                    right: 6,
                    top: 0,
                    bottom: 0,
                })
                .show(ui, |ui| {
                    if !show_interval && !show_versions {
                        draw_empty_search(ui, &mut state.search, tokens);
                        return;
                    }

                    if show_interval {
                        ui.add_space(SPACE_2);
                        ui.horizontal(|ui| {
                            draw_row_label(
                                ui,
                                "Autosave interval",
                                "How often unsaved edits create a rolling backup.",
                                tokens,
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    Frame::new()
                                        .fill(tokens.keycap_bg)
                                        .stroke(Stroke::new(1.0, tokens.border))
                                        .corner_radius(CornerRadius::same(RADIUS_MEDIUM))
                                        .inner_margin(Margin::same(2))
                                        .show(ui, |ui| {
                                            ui.spacing_mut().item_spacing.x = 2.0;
                                            let presets: [(u32, &str); 5] = [
                                                (300, "5m"),
                                                (120, "2m"),
                                                (60, "1m"),
                                                (30, "30s"),
                                                (0, "Off"),
                                            ];
                                            for (secs, label) in presets {
                                                let selected =
                                                    state.draft.autosave_interval_secs == secs;
                                                let btn = egui::Button::new(
                                                    RichText::new(label)
                                                        .size(FONT_SIZE_SMALL)
                                                        .color(if selected {
                                                            tokens.text_primary
                                                        } else {
                                                            tokens.text_secondary
                                                        }),
                                                )
                                                .fill(if selected {
                                                    tokens.control_bg
                                                } else {
                                                    Color32::TRANSPARENT
                                                })
                                                .stroke(if selected {
                                                    Stroke::new(1.0, tokens.border_strong)
                                                } else {
                                                    Stroke::NONE
                                                })
                                                .corner_radius(CornerRadius::same(RADIUS_SMALL));
                                                if ui.add(btn).clicked() && !selected {
                                                    state.draft.autosave_interval_secs = secs;
                                                }
                                            }
                                        });
                                },
                            );
                        });
                        ui.add_space(SPACE_2);
                        if show_versions {
                            draw_row_divider(ui, tokens);
                        }
                    }

                    if show_versions {
                        ui.add_space(SPACE_2);
                        ui.horizontal(|ui| {
                            draw_row_label(
                                ui,
                                "Versions to keep",
                                "Rolling autosave snapshots retained per project.",
                                tokens,
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let val_text =
                                        format!("{}", state.draft.autosave_versions_to_keep);
                                    let (val_rect, _) = ui.allocate_exact_size(
                                        Vec2::new(36.0, 20.0),
                                        egui::Sense::hover(),
                                    );
                                    let g = ui.painter().layout_no_wrap(
                                        val_text,
                                        egui::FontId::monospace(FONT_SIZE_MONOSPACE),
                                        tokens.text_primary,
                                    );
                                    ui.painter().galley_with_override_text_color(
                                        egui::pos2(
                                            val_rect.right() - g.size().x,
                                            val_rect.center().y - g.size().y * 0.5,
                                        ),
                                        g,
                                        tokens.text_primary,
                                    );
                                    ui.spacing_mut().slider_width = 148.0;
                                    ui.add(
                                        egui::Slider::new(
                                            &mut state.draft.autosave_versions_to_keep,
                                            MIN_AUTOSAVE_VERSIONS..=MAX_AUTOSAVE_VERSIONS,
                                        )
                                        .show_value(false),
                                    );
                                },
                            );
                        });
                        ui.add_space(SPACE_2);
                    }
                });
        });
}

fn draw_footer_bar(
    ui: &mut egui::Ui,
    state: &mut SettingsWindowState,
    saved: &Settings,
    tokens: &ThemeTokens,
    actions: &mut SettingsActions,
    should_close: &mut bool,
) {
    let dirty = state.is_dirty(saved);
    let valid = state.hex_error.is_none();
    let can_reset = match state.active_category {
        SettingsCategory::Application => {
            !state.is_default_appearance() || state.hex_error.is_some()
        }
        SettingsCategory::Project => {
            state.draft.autosave_interval_secs != DEFAULT_AUTOSAVE_INTERVAL_SECS
                || state.draft.autosave_versions_to_keep != DEFAULT_AUTOSAVE_VERSIONS
        }
        SettingsCategory::Media => state.draft.thumbnail_cache_mb != DEFAULT_THUMBNAIL_CACHE_MB,
        SettingsCategory::Playback => {
            state.draft.playback_resolution != PlaybackResolution::default()
        }
        SettingsCategory::Shortcuts => !state.draft.shortcuts.is_empty(),
    };

    let width = ui.available_width();
    let (bar_rect, _) =
        ui.allocate_exact_size(Vec2::new(width, DIALOG_FOOTER_HEIGHT), egui::Sense::hover());

    let rounding = CornerRadius {
        nw: 0,
        ne: 0,
        sw: RADIUS_DIALOG,
        se: RADIUS_DIALOG,
    };
    ui.painter()
        .rect_filled(bar_rect, rounding, tokens.panel_header_bg);
    ui.painter().hline(
        bar_rect.x_range(),
        bar_rect.top(),
        Stroke::new(1.0, tokens.border),
    );

    let inner = bar_rect.shrink2(Vec2::new(SPACE_2, 0.0));
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            let reset_color = if can_reset {
                tokens.text_secondary
            } else {
                tokens.text_muted.gamma_multiply(0.5)
            };
            let reset_tip = match state.active_category {
                SettingsCategory::Application => {
                    "Preview default appearance (click Apply or Done to save)"
                }
                SettingsCategory::Project => {
                    "Preview default autosave settings (click Apply or Done to save)"
                }
                SettingsCategory::Media => {
                    "Preview default media cache size (click Apply or Done to save)"
                }
                SettingsCategory::Playback => {
                    "Preview default playback resolution (click Apply or Done to save)"
                }
                SettingsCategory::Shortcuts => {
                    "Preview default shortcuts (click Apply or Done to save)"
                }
            };
            let reset_btn = egui::Button::new(RichText::new("Reset").color(reset_color))
                .fill(Color32::TRANSPARENT)
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(RADIUS_SMALL));
            if ui
                .add_enabled(can_reset, reset_btn)
                .on_hover_text(reset_tip)
                .clicked()
            {
                match state.active_category {
                    SettingsCategory::Application => {
                        let defaults = Settings::default();
                        state.draft.theme = defaults.theme;
                        state.draft.editor_theme = defaults.editor_theme;
                        state.draft.accent_color = defaults.accent_color.clone();
                        state.draft.ui_scale = defaults.ui_scale;
                        state.hex_input = defaults.accent_color.as_str().to_owned();
                        state.hex_error = None;
                        actions.preview_changed = true;
                    }
                    SettingsCategory::Project => {
                        state.draft.autosave_interval_secs = DEFAULT_AUTOSAVE_INTERVAL_SECS;
                        state.draft.autosave_versions_to_keep = DEFAULT_AUTOSAVE_VERSIONS;
                    }
                    SettingsCategory::Media => {
                        state.draft.thumbnail_cache_mb = DEFAULT_THUMBNAIL_CACHE_MB;
                    }
                    SettingsCategory::Playback => {
                        state.draft.playback_resolution = PlaybackResolution::default();
                    }
                    SettingsCategory::Shortcuts => {
                        state.draft.shortcuts.clear();
                        state.recording_shortcut = None;
                    }
                }
            }

            if dirty {
                ui.add_space(SPACE_1);
                let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(6.0), egui::Sense::hover());
                ui.painter()
                    .circle_filled(dot_rect.center(), 3.0, tokens.accent);
                ui.label(
                    RichText::new("Unsaved")
                        .size(FONT_SIZE_SMALL)
                        .color(tokens.text_muted),
                );
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let done_enabled = !dirty || valid;
                let done_fg = contrast_text_on(tokens.accent);
                let done_btn = egui::Button::new(RichText::new("Done").strong().color(done_fg))
                    .fill(tokens.accent)
                    .stroke(Stroke::new(1.0, tokens.accent))
                    .min_size(Vec2::new(68.0, 28.0))
                    .corner_radius(CornerRadius::same(RADIUS_SMALL));
                if ui
                    .add_enabled(done_enabled, done_btn)
                    .on_hover_text("Save changes and close Settings")
                    .clicked()
                {
                    if dirty {
                        actions.apply_params = state.build_apply_params(saved);
                    }
                    *should_close = true;
                }

                ui.add_space(SPACE_0_5);

                let apply_enabled = dirty && valid;
                let apply_text_color = if apply_enabled {
                    tokens.text_primary
                } else {
                    tokens.text_muted.gamma_multiply(0.75)
                };
                let apply_btn = egui::Button::new(RichText::new("Apply").color(apply_text_color))
                    .fill(if apply_enabled {
                        tokens.control_bg
                    } else {
                        Color32::TRANSPARENT
                    })
                    .stroke(Stroke::new(
                        1.0,
                        if apply_enabled {
                            tokens.border_strong
                        } else {
                            tokens.border
                        },
                    ))
                    .min_size(Vec2::new(68.0, 28.0))
                    .corner_radius(CornerRadius::same(RADIUS_SMALL));
                if ui
                    .add_enabled(apply_enabled, apply_btn)
                    .on_hover_text("Save changes without closing Settings")
                    .clicked()
                {
                    actions.apply_params = state.build_apply_params(saved);
                }
            });
        },
    );
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn search_filters_settings_case_insensitively() {
        assert!(setting_matches_query("", "Theme", "Dark/Light", "mode"));
        assert!(setting_matches_query("DARK", "Theme", "Dark/Light", "mode"));
        assert!(setting_matches_query(
            "accent hex",
            "Accent colour",
            "Highlight colour",
            "hex swatch"
        ));
        assert!(setting_matches_query("dpi", "UI scale", "Size", "dpi zoom"));
        assert!(!setting_matches_query(
            "audio",
            "Theme",
            "Dark/Light",
            "mode"
        ));
        assert!(!setting_matches_query(
            "theme audio",
            "Theme",
            "Dark/Light",
            "mode"
        ));
    }

    #[test]
    fn open_with_resets_position_collapses_search_and_tracks_draft_diff() {
        let saved = Settings::default();
        let mut state = SettingsWindowState {
            window_pos: Some(egui::pos2(40.0, 80.0)),
            search_open: true,
            search: "dark".into(),
            ..Default::default()
        };
        state.open_with(&saved);

        assert!(state.open);
        assert!(state.window_pos.is_none());
        assert!(!state.search_open);
        assert!(state.search.is_empty());
        assert!(!state.is_dirty(&saved));
        assert!(state.build_apply_params(&saved).is_none());

        state.draft.theme = ThemeMode::Light;
        assert!(state.is_dirty(&saved));
        let params = state.build_apply_params(&saved).unwrap();
        assert_eq!(params["theme"], "light");
        assert!(params.get("accent_color").is_none());
    }
}
