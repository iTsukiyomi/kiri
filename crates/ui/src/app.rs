//! Main Kiri workspace shell implemented on top of `kiri-engine`.

use egui::{
    Area, CentralPanel, CornerRadius, Frame, Key, KeyboardShortcut, Margin, Modifiers, Order,
    Panel, RichText, Stroke, Vec2, ViewportCommand,
};
use egui_tiles::{Behavior, Tree};
use kiri_engine::{AppInfo, Engine, PanelId, ThemeMode};
use serde_json::json;

use crate::dock::{KiriTileBehavior, layout_to_tree, paint_island_borders, tree_to_layout};
use crate::icons::{Icon, icon_widget};
use crate::settings_window::{SettingsWindowState, draw_settings_window};
use crate::theme::{
    FONT_SIZE_BODY, FONT_SIZE_SMALL, MENU_BAR_HEIGHT, RADIUS_SMALL, SPACE_0_5, SPACE_1, SPACE_1_5,
    SPACE_2, ThemeTokens, WORKSPACE_GUTTER, apply_theme, center_dialog_pos, clamp_dialog_pos,
    dialog_frame, draw_dialog_header, format_compact_shortcut, menu_bar_pill, menu_divider,
    menu_popup_frame, menu_row_button, resolve_is_dark,
};

/// Keyboard shortcut for Settings (`Ctrl+,`, or `Cmd+,` on macOS).
const SETTINGS_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Comma);

/// Keyboard shortcut for Quit (`Ctrl+Q`, or `Cmd+Q` on macOS).
const QUIT_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Q);

/// Top menu bar menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TopMenu {
    File,
    View,
    Help,
}

/// Native desktop shell state. All application metadata, settings, and layout go through [`Engine`].
pub struct KiriApp {
    engine: Engine,
    tokens: ThemeTokens,
    applied_is_dark: bool,
    dock_tree: Tree<PanelId>,
    layout_dirty: bool,
    open_menu: Option<TopMenu>,
    settings_window: SettingsWindowState,
    status_error: Option<String>,
    about_open: bool,
    about_pos: Option<egui::Pos2>,
    about_info: Option<AppInfo>,
    about_error: Option<String>,
}

impl KiriApp {
    /// Creates a new Kiri UI shell attached to the given [`Engine`].
    #[must_use]
    pub fn new(ctx: &egui::Context, engine: Engine) -> Self {
        let settings = engine.settings().clone();
        let is_dark = resolve_is_dark(settings.theme, ctx.system_theme());
        let tokens =
            ThemeTokens::for_editor(settings.editor_theme, is_dark, settings.accent_color.rgb());
        apply_theme(ctx, &tokens, settings.theme, settings.ui_scale);
        let dock_tree = layout_to_tree(&settings.layout);
        Self {
            engine,
            tokens,
            applied_is_dark: is_dark,
            dock_tree,
            layout_dirty: false,
            open_menu: None,
            settings_window: SettingsWindowState::default(),
            status_error: None,
            about_open: false,
            about_pos: None,
            about_info: None,
            about_error: None,
        }
    }

    /// Triggers the `app.info` engine command and opens the About dialog centered.
    pub fn open_about(&mut self) {
        self.about_open = true;
        self.about_pos = None;
        let response = self.engine.execute_envelope("app.info", &json!({}));
        if response.ok {
            match response
                .data
                .ok_or_else(|| "engine returned empty metadata".to_owned())
                .and_then(|value| {
                    serde_json::from_value::<AppInfo>(value).map_err(|e| e.to_string())
                }) {
                Ok(info) => {
                    self.about_info = Some(info);
                    self.about_error = None;
                }
                Err(msg) => {
                    tracing::error!(error = %msg, "failed to decode app.info payload");
                    self.about_info = None;
                    self.about_error = Some(format!("Could not read app metadata: {msg}"));
                }
            }
        } else {
            let msg = response
                .error
                .map_or_else(|| "unknown error".to_owned(), |e| e.message);
            tracing::error!(error = %msg, "app.info command failed");
            self.about_info = None;
            self.about_error = Some(format!("Could not read app metadata: {msg}"));
        }
    }

    /// Opens the searchable Settings window synced to current engine settings.
    pub fn open_settings(&mut self) {
        self.settings_window.open_with(self.engine.settings());
    }

    /// Resets the dockable panel layout through the `layout.reset` engine command.
    pub fn reset_layout(&mut self) {
        let resp = self.engine.execute_envelope("layout.reset", &json!({}));
        if resp.ok {
            self.dock_tree = layout_to_tree(&self.engine.settings().layout);
            self.layout_dirty = false;
            self.status_error = None;
        } else {
            let msg = resp
                .error
                .map_or_else(|| "unknown error".to_owned(), |e| e.message);
            tracing::error!(error = %msg, "layout.reset command failed");
            self.status_error = Some(format!("Could not reset layout: {msg}"));
        }
    }

    /// Applies a partial `settings.set` command and refreshes theme tokens live.
    pub fn apply_settings_command(&mut self, ctx: &egui::Context, params: &serde_json::Value) {
        let resp = self.engine.execute_envelope("settings.set", params);
        self.settings_window.sync_from(self.engine.settings());
        if resp.ok {
            self.reapply_theme(ctx);
            self.status_error = None;
        } else {
            let msg = resp
                .error
                .map_or_else(|| "unknown error".to_owned(), |e| e.message);
            tracing::error!(error = %msg, "settings.set command failed");
            self.reapply_theme(ctx);
            self.status_error = Some(format!("Could not save settings: {msg}"));
        }
    }

    /// Returns whether the About dialog is currently visible.
    #[must_use]
    pub const fn is_about_open(&self) -> bool {
        self.about_open
    }

    /// Returns whether the Settings window is currently visible.
    #[must_use]
    pub const fn is_settings_open(&self) -> bool {
        self.settings_window.open
    }

    /// Returns the active engine reference (for inspection in tests).
    #[must_use]
    pub const fn engine(&self) -> &Engine {
        &self.engine
    }

    fn reapply_theme(&mut self, ctx: &egui::Context) {
        let active = if self.settings_window.open {
            &self.settings_window.draft
        } else {
            self.engine.settings()
        };
        let is_dark = resolve_is_dark(active.theme, ctx.system_theme());
        self.tokens =
            ThemeTokens::for_editor(active.editor_theme, is_dark, active.accent_color.rgb());
        self.applied_is_dark = is_dark;
        apply_theme(ctx, &self.tokens, active.theme, active.ui_scale);
    }

    fn sync_system_theme_if_needed(&mut self, ctx: &egui::Context) {
        let active_mode = if self.settings_window.open {
            self.settings_window.draft.theme
        } else {
            self.engine.settings().theme
        };
        if active_mode == ThemeMode::System {
            let is_dark = resolve_is_dark(ThemeMode::System, ctx.system_theme());
            if is_dark != self.applied_is_dark {
                self.reapply_theme(ctx);
            }
        }
    }

    fn commit_layout_if_settled(&mut self, ui: &egui::Ui) {
        if !self.layout_dirty || ui.input(|i| i.pointer.any_down()) {
            return;
        }
        self.layout_dirty = false;
        let opts = KiriTileBehavior::new(&self.tokens).simplification_options();
        self.dock_tree.simplify(&opts);
        let Some(new_layout) = tree_to_layout(&self.dock_tree) else {
            return;
        };
        if new_layout.approx_eq(&self.engine.settings().layout, 0.001) {
            return;
        }
        let Ok(layout_json) = serde_json::to_value(&new_layout) else {
            return;
        };
        let resp = self
            .engine
            .execute_envelope("layout.set", &json!({ "layout": layout_json }));
        if !resp.ok {
            let msg = resp
                .error
                .map_or_else(|| "unknown error".to_owned(), |e| e.message);
            tracing::error!(error = %msg, "layout.set command failed");
            self.status_error = Some(format!("Could not save layout: {msg}"));
        }
    }

    fn draw_menu_bar(&mut self, ui: &mut egui::Ui) {
        let frame = Frame::new()
            .fill(self.tokens.canvas_bg)
            .inner_margin(Margin::symmetric(SPACE_1_5 as i8, SPACE_0_5 as i8));

        let mut pill_rects: [(TopMenu, egui::Rect, bool); 3] = [
            (TopMenu::File, egui::Rect::NOTHING, false),
            (TopMenu::View, egui::Rect::NOTHING, false),
            (TopMenu::Help, egui::Rect::NOTHING, false),
        ];

        Panel::top("menu_bar")
            .exact_size(MENU_BAR_HEIGHT)
            .show_separator_line(false)
            .frame(frame)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    // Brand mark seated inside a subtle accent-tinted rounded badge.
                    Frame::new()
                        .fill(self.tokens.accent_soft)
                        .stroke(Stroke::new(1.0, self.tokens.accent.gamma_multiply(0.35)))
                        .corner_radius(CornerRadius::same(RADIUS_SMALL))
                        .inner_margin(Margin::same(3))
                        .show(ui, |ui| {
                            let _ = icon_widget(ui, Icon::KiriMark, 15.0, self.tokens.accent);
                        });
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new("Kiri")
                            .strong()
                            .color(self.tokens.text_primary),
                    );
                    ui.add_space(SPACE_1_5);
                    ui.spacing_mut().item_spacing.x = 4.0;

                    let items = [
                        (TopMenu::File, "File"),
                        (TopMenu::View, "View"),
                        (TopMenu::Help, "Help"),
                    ];
                    for (idx, (menu_id, label)) in items.into_iter().enumerate() {
                        let resp =
                            menu_bar_pill(ui, label, self.open_menu == Some(menu_id), &self.tokens);
                        pill_rects[idx] = (menu_id, resp.rect, resp.hovered() || resp.clicked());
                        if resp.hovered() {
                            self.open_menu = Some(menu_id);
                        } else if resp.clicked() {
                            self.open_menu = if self.open_menu == Some(menu_id) {
                                None
                            } else {
                                Some(menu_id)
                            };
                        }
                    }
                });
            });

        // Draw active dropdown popup and auto-close when pointer leaves both pill and popup.
        let Some(active_menu) = self.open_menu else {
            return;
        };
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.open_menu = None;
            return;
        }
        let Some((_, anchor_rect, over_active_pill)) = pill_rects
            .iter()
            .copied()
            .find(|(m, _, _)| *m == active_menu)
        else {
            return;
        };

        let popup_pos = egui::pos2(anchor_rect.left(), anchor_rect.bottom() + 2.0);
        let mut close_now = false;
        let area_resp = Area::new(egui::Id::unique("kiri_active_menu_popup"))
            .order(Order::Foreground)
            .fixed_pos(popup_pos)
            .show(ui.ctx(), |ui| {
                menu_popup_frame(&self.tokens).show(ui, |ui| match active_menu {
                    TopMenu::File => {
                        let settings_sc = format_compact_shortcut(ui.ctx(), &SETTINGS_SHORTCUT);
                        if menu_row_button(
                            ui,
                            Some(Icon::Settings),
                            "Settings…",
                            Some(&settings_sc),
                            &self.tokens,
                        )
                        .on_hover_text(format!("Open settings ({settings_sc})"))
                        .clicked()
                        {
                            close_now = true;
                            self.open_settings();
                        }

                        menu_divider(ui, &self.tokens);

                        let quit_sc = format_compact_shortcut(ui.ctx(), &QUIT_SHORTCUT);
                        if menu_row_button(
                            ui,
                            Some(Icon::Quit),
                            "Quit",
                            Some(&quit_sc),
                            &self.tokens,
                        )
                        .on_hover_text(format!("Close Kiri ({quit_sc})"))
                        .clicked()
                        {
                            close_now = true;
                            ui.send_viewport_cmd(ViewportCommand::Close);
                        }
                    }
                    TopMenu::View => {
                        if menu_row_button(
                            ui,
                            Some(Icon::Timeline),
                            "Reset Layout",
                            None,
                            &self.tokens,
                        )
                        .on_hover_text("Restore the default panel arrangement")
                        .clicked()
                        {
                            close_now = true;
                            self.reset_layout();
                        }
                    }
                    TopMenu::Help => {
                        if menu_row_button(ui, Some(Icon::Info), "About", None, &self.tokens)
                            .on_hover_text("Show version and licence information")
                            .clicked()
                        {
                            close_now = true;
                            self.open_about();
                        }
                    }
                });
            });

        if close_now {
            self.open_menu = None;
            return;
        }

        // Check pointer position against the pill, a generous bridge gap, and the popup rect.
        let bridge_rect = egui::Rect::from_min_max(
            egui::pos2(
                anchor_rect.left().min(area_resp.response.rect.left()),
                anchor_rect.top(),
            ),
            egui::pos2(
                anchor_rect.right().max(area_resp.response.rect.right()),
                area_resp.response.rect.top() + 4.0,
            ),
        );
        let pointer_pos = ui.input(|i| i.pointer.hover_pos());
        let pointer_inside_active = pointer_pos.is_some_and(|p| {
            anchor_rect.expand(2.0).contains(p)
                || bridge_rect.contains(p)
                || area_resp.response.rect.expand(4.0).contains(p)
        });
        let any_pill_hovered = pill_rects.iter().any(|(_, _, h)| *h);
        if !over_active_pill && !any_pill_hovered && !pointer_inside_active {
            self.open_menu = None;
        }
    }

    fn draw_warning_bar(&mut self, ui: &mut egui::Ui) {
        let is_error = self.status_error.is_some();
        let message = self
            .status_error
            .as_deref()
            .or_else(|| self.engine.settings_warning());
        let Some(message) = message else {
            return;
        };
        let mut dismissed = false;

        let frame = Frame::new()
            .fill(self.tokens.accent_soft)
            .inner_margin(Margin::symmetric(SPACE_1 as i8, SPACE_0_5 as i8))
            .stroke(Stroke::new(1.0, self.tokens.accent));

        Panel::top("notice_bar")
            .show_separator_line(false)
            .frame(frame)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(message)
                            .size(FONT_SIZE_SMALL)
                            .color(self.tokens.text_primary),
                    );
                    if ui.small_button("Dismiss").clicked() {
                        dismissed = true;
                    }
                });
            });

        if dismissed {
            if is_error {
                self.status_error = None;
            } else {
                self.engine.clear_settings_warning();
            }
        }
    }

    fn draw_workspace(&mut self, ui: &mut egui::Ui) {
        let frame = Frame::new()
            .fill(self.tokens.canvas_bg)
            .inner_margin(Margin {
                left: WORKSPACE_GUTTER as i8,
                right: WORKSPACE_GUTTER as i8,
                top: 0,
                bottom: WORKSPACE_GUTTER as i8,
            });
        CentralPanel::default().frame(frame).show(ui, |ui| {
            let mut behavior = KiriTileBehavior::new(&self.tokens);
            self.dock_tree.ui(&mut behavior, ui);
            paint_island_borders(ui.painter(), &self.dock_tree, &self.tokens);
            if behavior.layout_edited {
                self.layout_dirty = true;
            }
        });
        self.commit_layout_if_settled(ui);
    }

    fn draw_settings_window(&mut self, ui: &mut egui::Ui) {
        let actions = draw_settings_window(
            ui,
            &mut self.settings_window,
            self.engine.settings(),
            self.engine.settings_warning(),
            &self.tokens,
        );

        let ctx = ui.ctx().clone();
        if actions.dismiss_warning {
            self.engine.clear_settings_warning();
        }
        if let Some(params) = actions.apply_params {
            self.apply_settings_command(&ctx, &params);
        } else if actions.cancelled || actions.preview_changed {
            // Cancelled reverts live preview to saved `engine.settings()`;
            // preview_changed applies `settings_window.draft` without persisting to disk.
            self.reapply_theme(&ctx);
        }
    }

    fn draw_about_window(&mut self, ui: &mut egui::Ui) {
        if !self.about_open {
            return;
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.about_open = false;
            return;
        }
        let about_size = Vec2::new(360.0, 192.0);
        let screen_rect = ui.ctx().content_rect();
        let pos = self
            .about_pos
            .unwrap_or_else(|| center_dialog_pos(screen_rect, about_size));
        let clamped_pos = clamp_dialog_pos(pos, screen_rect, about_size);
        self.about_pos = Some(clamped_pos);

        let window_id = egui::Id::unique("kiri_about_dialog");
        let mut drag_delta = Vec2::ZERO;
        egui::Window::new("About Kiri")
            .id(window_id)
            .title_bar(false)
            .movable(false)
            .frame(dialog_frame(&self.tokens))
            .current_pos(clamped_pos)
            .collapsible(false)
            .resizable(false)
            .default_size(about_size)
            .show(ui, |ui| {
                let header =
                    draw_dialog_header(ui, window_id, Icon::Info, "About Kiri", &self.tokens);
                drag_delta = header.drag_delta;
                if header.close_clicked {
                    self.about_open = false;
                    return;
                }
                Frame::new()
                    .inner_margin(Margin::symmetric(SPACE_2 as i8, SPACE_1_5 as i8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let _ = icon_widget(ui, Icon::KiriMark, 28.0, self.tokens.accent);
                            ui.vertical(|ui| {
                                let title = self.about_info.as_ref().map_or_else(
                                    || "Kiri".to_owned(),
                                    |i| format!("{} {}", i.name, i.version),
                                );
                                ui.label(
                                    RichText::new(title)
                                        .size(FONT_SIZE_BODY)
                                        .strong()
                                        .color(self.tokens.text_primary),
                                );
                                if let Some(info) = &self.about_info {
                                    ui.label(
                                        RichText::new(format!("Licence: {}", info.license))
                                            .size(FONT_SIZE_SMALL)
                                            .color(self.tokens.text_muted),
                                    );
                                }
                            });
                        });

                        ui.add_space(SPACE_2);
                        if let Some(info) = &self.about_info {
                            ui.label(
                                RichText::new(&info.description).color(self.tokens.text_secondary),
                            );
                            ui.add_space(SPACE_1);
                            ui.label(
                                RichText::new(format!(
                                    "Project schema version: {}",
                                    info.schema_version
                                ))
                                .size(FONT_SIZE_SMALL)
                                .color(self.tokens.text_muted),
                            );
                        } else if let Some(err) = &self.about_error {
                            ui.label(RichText::new(err).color(self.tokens.error));
                        }

                        ui.add_space(SPACE_2);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Close").clicked() {
                                self.about_open = false;
                            }
                        });
                    });
            });
        if drag_delta != Vec2::ZERO {
            self.about_pos = Some(clamp_dialog_pos(
                clamped_pos + drag_delta,
                screen_rect,
                about_size,
            ));
        }
    }
}

impl eframe::App for KiriApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.sync_system_theme_if_needed(ui.ctx());

        if ui.input_mut(|i| i.consume_shortcut(&QUIT_SHORTCUT)) {
            ui.send_viewport_cmd(ViewportCommand::Close);
        }
        if ui.input_mut(|i| i.consume_shortcut(&SETTINGS_SHORTCUT)) {
            self.open_settings();
        }

        // Order matters: top bars first, then central workspace dock tree fills remaining space.
        self.draw_menu_bar(ui);
        self.draw_warning_bar(ui);
        self.draw_workspace(ui);
        // Draw topmost dialog (About) before Settings so Escape closes only one window.
        self.draw_about_window(ui);
        self.draw_settings_window(ui);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use eframe::App;

    #[test]
    fn about_dialog_reads_metadata_via_engine_command() {
        let ctx = egui::Context::default();
        let mut app = KiriApp::new(&ctx, Engine::new());
        assert!(!app.is_about_open());

        app.open_about();
        assert!(app.is_about_open());
        let info = app.about_info.as_ref().unwrap();
        assert_eq!(info.name, "Kiri");
        assert_eq!(info.license, "GPL-3.0-or-later");
    }

    #[test]
    fn settings_commands_update_theme_accent_scale_and_reset_layout() {
        let ctx = egui::Context::default();
        let mut app = KiriApp::new(&ctx, Engine::new());

        app.open_settings();
        assert!(app.is_settings_open());

        app.apply_settings_command(
            &ctx,
            &json!({ "theme": "light", "accent_color": "#3b82f6", "ui_scale": 1.25 }),
        );
        assert!(!app.tokens.is_dark);
        assert_eq!(app.engine().settings().accent_color.as_str(), "#3b82f6");
        assert!((app.engine().settings().ui_scale - 1.25).abs() < f32::EPSILON);

        let custom = json!({
            "layout": {
                "kind": "tabs",
                "active": 0,
                "children": [
                    { "kind": "pane", "panel": "media" },
                    { "kind": "pane", "panel": "viewer" },
                    { "kind": "pane", "panel": "inspector" },
                    { "kind": "pane", "panel": "timeline" }
                ]
            }
        });
        let resp = app.engine.execute_envelope("layout.set", &custom);
        assert!(resp.ok);
        app.dock_tree = layout_to_tree(&app.engine().settings().layout);
        assert!(matches!(
            tree_to_layout(&app.dock_tree),
            Some(kiri_engine::LayoutNode::Tabs { .. })
        ));

        app.reset_layout();
        assert!(matches!(
            tree_to_layout(&app.dock_tree),
            Some(kiri_engine::LayoutNode::Split { .. })
        ));
    }

    #[test]
    fn renders_cleanly_at_1366x768_and_minimum_size_with_settings_and_dock() {
        let ctx = egui::Context::default();
        let mut app = KiriApp::new(&ctx, Engine::new());
        app.open_settings();
        app.open_about();

        for [w, h] in [[1366.0, 768.0], [960.0, 540.0]] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(w, h),
                )),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                app.draw_menu_bar(ui);
                app.draw_warning_bar(ui);
                app.draw_workspace(ui);
                app.draw_settings_window(ui);
                app.draw_about_window(ui);
            });
            output.textures_delta.clear();
            assert!(!output.shapes.is_empty());
        }

        fn assert_app<T: App>() {}
        assert_app::<KiriApp>();
    }

    #[test]
    fn escape_closes_only_one_window_and_failed_apply_reverts_draft() {
        let ctx = egui::Context::default();
        let mut app = KiriApp::new(&ctx, Engine::new());
        app.open_settings();
        app.open_about();

        // Failed command reverts transient inputs back to saved state.
        app.settings_window.hex_input = "#12".into();
        app.apply_settings_command(&ctx, &json!({ "accent_color": "bad" }));
        assert_eq!(app.settings_window.hex_input, "#35b5b0");

        // Single Escape closes About first, leaving Settings open.
        let esc_input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1366.0, 768.0),
            )),
            events: vec![egui::Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            ..Default::default()
        };
        let mut out = ctx.run_ui(esc_input, |ui| {
            app.draw_about_window(ui);
            app.draw_settings_window(ui);
        });
        out.textures_delta.clear();
        assert!(!app.is_about_open());
        assert!(app.is_settings_open());
    }
}
