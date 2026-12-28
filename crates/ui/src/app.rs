//! Main Kiri workspace shell implemented on top of `kiri-engine`.

use egui::{
    Align2, CentralPanel, CornerRadius, Frame, Key, KeyboardShortcut, Margin, Modifiers, Panel,
    RichText, Stroke, Vec2, ViewportCommand, menu,
};
use kiri_engine::{AppInfo, Engine};
use serde_json::json;

use crate::icons::{Icon, icon_widget};
use crate::theme::{
    INSPECTOR_DEFAULT_WIDTH, INSPECTOR_MIN_WIDTH, MEDIA_DEFAULT_WIDTH, MEDIA_MIN_WIDTH,
    MENU_BAR_HEIGHT, RADIUS_MEDIUM, SPACE_0_5, SPACE_1, SPACE_2, SPACE_3, TIMELINE_DEFAULT_HEIGHT,
    TIMELINE_MIN_HEIGHT, ThemeTokens, apply_theme,
};

/// Keyboard shortcut for Quit (`Ctrl+Q`, or `Cmd+Q` on macOS).
const QUIT_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Q);

/// Native desktop shell state. All application metadata and state go through [`Engine`].
pub struct KiriApp {
    engine: Engine,
    tokens: ThemeTokens,
    about_open: bool,
    about_info: Option<AppInfo>,
    about_error: Option<String>,
}

impl KiriApp {
    /// Creates a new Kiri UI shell attached to the given [`Engine`].
    #[must_use]
    pub fn new(ctx: &egui::Context, engine: Engine) -> Self {
        let tokens = ThemeTokens::dark();
        apply_theme(ctx, &tokens);
        Self {
            engine,
            tokens,
            about_open: false,
            about_info: None,
            about_error: None,
        }
    }

    /// Triggers the `app.info` engine command and opens the About dialog.
    pub fn open_about(&mut self) {
        self.about_open = true;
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

    /// Returns whether the About dialog is currently visible.
    #[must_use]
    pub const fn is_about_open(&self) -> bool {
        self.about_open
    }

    fn draw_menu_bar(&mut self, ui: &mut egui::Ui) {
        let frame = Frame::new()
            .fill(self.tokens.panel_header_bg)
            .inner_margin(Margin::symmetric(SPACE_1 as i8, SPACE_0_5 as i8))
            .stroke(Stroke::new(1.0, self.tokens.border));

        Panel::top("menu_bar")
            .exact_size(MENU_BAR_HEIGHT)
            .show_separator_line(false)
            .frame(frame)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    let _ = icon_widget(ui, Icon::KiriMark, 18.0, self.tokens.accent);
                    ui.label(
                        RichText::new("Kiri")
                            .strong()
                            .color(self.tokens.text_primary),
                    );
                    ui.add_space(SPACE_1);

                    menu::MenuBar::new().ui(ui, |ui| {
                        ui.menu_button("File", |ui| {
                            let shortcut = ui.ctx().format_shortcut(&QUIT_SHORTCUT);
                            if ui
                                .add(egui::Button::new("Quit").shortcut_text(shortcut.clone()))
                                .on_hover_text(format!("Close Kiri ({shortcut})"))
                                .clicked()
                            {
                                ui.close();
                                ui.send_viewport_cmd(ViewportCommand::Close);
                            }
                        });

                        ui.menu_button("Help", |ui| {
                            if ui
                                .button("About")
                                .on_hover_text("Show version and licence information")
                                .clicked()
                            {
                                ui.close();
                                self.open_about();
                            }
                        });
                    });
                });
            });
    }

    fn draw_timeline_panel(&self, ui: &mut egui::Ui) {
        let frame = Frame::new()
            .fill(self.tokens.panel_bg)
            .stroke(Stroke::new(1.0, self.tokens.border));

        Panel::bottom("timeline_panel")
            .resizable(true)
            .default_size(TIMELINE_DEFAULT_HEIGHT)
            .min_size(TIMELINE_MIN_HEIGHT)
            .show_separator_line(false)
            .frame(frame)
            .show(ui, |ui| {
                self.draw_panel_header(ui, Icon::Timeline, "Timeline");
                self.draw_empty_state(
                    ui,
                    "No clips on the timeline yet",
                    "Timeline editing will appear here once clips are added.",
                );
            });
    }

    fn draw_media_panel(&self, ui: &mut egui::Ui) {
        let frame = Frame::new()
            .fill(self.tokens.panel_bg)
            .stroke(Stroke::new(1.0, self.tokens.border));

        Panel::left("media_panel")
            .resizable(true)
            .default_size(MEDIA_DEFAULT_WIDTH)
            .min_size(MEDIA_MIN_WIDTH)
            .show_separator_line(false)
            .frame(frame)
            .show(ui, |ui| {
                self.draw_panel_header(ui, Icon::Media, "Media");
                self.draw_empty_state(
                    ui,
                    "No media in this project",
                    "Imported video, audio, and images will appear here.",
                );
            });
    }

    fn draw_inspector_panel(&self, ui: &mut egui::Ui) {
        let frame = Frame::new()
            .fill(self.tokens.panel_bg)
            .stroke(Stroke::new(1.0, self.tokens.border));

        Panel::right("inspector_panel")
            .resizable(true)
            .default_size(INSPECTOR_DEFAULT_WIDTH)
            .min_size(INSPECTOR_MIN_WIDTH)
            .show_separator_line(false)
            .frame(frame)
            .show(ui, |ui| {
                self.draw_panel_header(ui, Icon::Inspector, "Inspector");
                self.draw_empty_state(
                    ui,
                    "Nothing selected",
                    "Select a clip or item to view its properties here.",
                );
            });
    }

    fn draw_viewer_panel(&self, ui: &mut egui::Ui) {
        let frame = Frame::new().fill(self.tokens.canvas_bg);

        CentralPanel::default().frame(frame).show(ui, |ui| {
            self.draw_panel_header(ui, Icon::Viewer, "Viewer");

            let well_frame = Frame::new()
                .fill(self.tokens.viewer_bg)
                .stroke(Stroke::new(1.0, self.tokens.border))
                .corner_radius(CornerRadius::same(RADIUS_MEDIUM))
                .outer_margin(Margin::same(SPACE_2 as i8))
                .inner_margin(Margin::same(SPACE_3 as i8));

            well_frame.show(ui, |ui| {
                self.draw_empty_state(
                    ui,
                    "No frame to display",
                    "Rendered frames will appear here once a project is loaded.",
                );
            });
        });
    }

    fn draw_panel_header(&self, ui: &mut egui::Ui, icon: Icon, title: &str) {
        let header_frame = Frame::new()
            .fill(self.tokens.panel_header_bg)
            .inner_margin(Margin::symmetric(SPACE_1 as i8, SPACE_0_5 as i8))
            .stroke(Stroke::new(1.0, self.tokens.border));

        header_frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let _ = icon_widget(ui, icon, 14.0, self.tokens.text_secondary);
                ui.label(
                    RichText::new(title)
                        .small()
                        .strong()
                        .color(self.tokens.text_secondary),
                );
            });
        });
    }

    fn draw_empty_state(&self, ui: &mut egui::Ui, heading: &str, hint: &str) {
        let avail = ui.available_size();
        ui.allocate_ui_with_layout(
            avail,
            egui::Layout::centered_and_justified(egui::Direction::TopDown),
            |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(heading)
                            .strong()
                            .color(self.tokens.text_secondary),
                    );
                    ui.add_space(SPACE_0_5);
                    ui.label(RichText::new(hint).small().color(self.tokens.text_muted));
                });
            },
        );
    }

    fn draw_about_window(&mut self, ui: &mut egui::Ui) {
        if !self.about_open {
            return;
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            self.about_open = false;
            return;
        }
        let mut open = self.about_open;
        egui::Window::new("About Kiri")
            .id(egui::Id::unique("kiri_about_dialog"))
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .default_size(Vec2::new(360.0, 180.0))
            .open(&mut open)
            .show(ui, |ui| {
                ui.add_space(SPACE_1);
                ui.horizontal(|ui| {
                    let _ = icon_widget(ui, Icon::KiriMark, 28.0, self.tokens.accent);
                    ui.vertical(|ui| {
                        let title = self.about_info.as_ref().map_or_else(
                            || "Kiri".to_owned(),
                            |i| format!("{} {}", i.name, i.version),
                        );
                        ui.label(
                            RichText::new(title)
                                .strong()
                                .color(self.tokens.text_primary),
                        );
                        if let Some(info) = &self.about_info {
                            ui.label(
                                RichText::new(format!("Licence: {}", info.license))
                                    .small()
                                    .color(self.tokens.text_muted),
                            );
                        }
                    });
                });

                ui.add_space(SPACE_2);
                if let Some(info) = &self.about_info {
                    ui.label(RichText::new(&info.description).color(self.tokens.text_secondary));
                    ui.add_space(SPACE_1);
                    ui.label(
                        RichText::new(format!("Project schema version: {}", info.schema_version))
                            .small()
                            .color(self.tokens.text_muted),
                    );
                } else if let Some(err) = &self.about_error {
                    ui.label(RichText::new(err).color(self.tokens.text_primary));
                }

                ui.add_space(SPACE_2);
                ui.horizontal(|ui| {
                    if ui.button("Close").clicked() {
                        self.about_open = false;
                    }
                });
            });
        if !open {
            self.about_open = false;
        }
    }
}

impl eframe::App for KiriApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if ui.input_mut(|i| i.consume_shortcut(&QUIT_SHORTCUT)) {
            ui.send_viewport_cmd(ViewportCommand::Close);
        }

        // Order matters: top, bottom, left, right, then central fills remaining space.
        self.draw_menu_bar(ui);
        self.draw_timeline_panel(ui);
        self.draw_media_panel(ui);
        self.draw_inspector_panel(ui);
        self.draw_viewer_panel(ui);
        self.draw_about_window(ui);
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
    fn renders_cleanly_at_1366x768_and_minimum_size() {
        let ctx = egui::Context::default();
        let mut app = KiriApp::new(&ctx, Engine::new());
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
                // Verify all panel drawing paths run cleanly with zero panics.
                app.draw_menu_bar(ui);
                app.draw_timeline_panel(ui);
                app.draw_media_panel(ui);
                app.draw_inspector_panel(ui);
                app.draw_viewer_panel(ui);
                app.draw_about_window(ui);
            });
            output.textures_delta.clear();
            assert!(!output.shapes.is_empty());
        }

        fn assert_app<T: App>() {}
        assert_app::<KiriApp>();
    }
}
