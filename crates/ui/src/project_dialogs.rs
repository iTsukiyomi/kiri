//! Frameless Kiri-themed dialog for creating a new project.

use egui::{
    Color32, CornerRadius, Frame, Key, Margin, Modifiers, Pos2, RichText, Stroke, StrokeKind, Vec2,
};
use kiri_engine::FrameRate;

use crate::icons::Icon;
use crate::theme::{
    DIALOG_FOOTER_HEIGHT, FONT_SIZE_BODY, FONT_SIZE_SMALL, RADIUS_DIALOG, RADIUS_MEDIUM,
    RADIUS_SMALL, SPACE_0_5, SPACE_1, SPACE_2, ThemeTokens, center_dialog_pos, clamp_dialog_pos,
    contrast_text_on, dialog_frame, draw_dialog_header,
};

const RESOLUTION_PRESETS: [(&str, u32, u32); 3] = [
    ("1080p", 1920, 1080),
    ("720p", 1280, 720),
    ("4K", 3840, 2160),
];

/// State for the New Project dialog.
#[derive(Debug)]
pub struct NewProjectDialogState {
    pub open: bool,
    pub pos: Option<Pos2>,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub fps_index: usize,
    pub error: Option<String>,
    pub focus_name: bool,
}

impl Default for NewProjectDialogState {
    fn default() -> Self {
        Self {
            open: false,
            pos: None,
            name: "Untitled Project".into(),
            width: 1920,
            height: 1080,
            fps_index: 2, // 30 fps
            error: None,
            focus_name: false,
        }
    }
}

impl NewProjectDialogState {
    /// Opens the dialog freshly centered with default 1080p30 settings.
    pub fn open_fresh(&mut self) {
        *self = Self {
            open: true,
            focus_name: true,
            ..Default::default()
        };
    }
}

/// Parameters emitted when the user confirms creating a new project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewProjectRequest {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub fps: FrameRate,
}

/// Draws the movable New Project modal dialog.
pub fn draw_new_project_dialog(
    ui: &mut egui::Ui,
    state: &mut NewProjectDialogState,
    tokens: &ThemeTokens,
) -> Option<NewProjectRequest> {
    if !state.open {
        return None;
    }
    if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        state.open = false;
        return None;
    }

    let size = Vec2::new(456.0, 294.0);
    let screen = ui.ctx().content_rect();
    let pos = state.pos.unwrap_or_else(|| center_dialog_pos(screen, size));
    let clamped = clamp_dialog_pos(pos, screen, size);
    state.pos = Some(clamped);

    let window_id = egui::Id::unique("kiri_new_project_dialog");
    let mut drag_delta = Vec2::ZERO;
    let mut result = None;
    let mut close = false;

    egui::Window::new("New Project")
        .id(window_id)
        .title_bar(false)
        .movable(false)
        .collapsible(false)
        .resizable(false)
        .order(egui::Order::Foreground)
        .current_pos(clamped)
        .fixed_size(size)
        .frame(dialog_frame(tokens))
        .show(ui, |ui| {
            let hdr = draw_dialog_header(ui, window_id, Icon::Plus, "New Project", tokens);
            drag_delta = hdr.drag_delta;
            if hdr.close_clicked {
                close = true;
                return;
            }

            let body_h = (size.y - 36.0 - DIALOG_FOOTER_HEIGHT).max(120.0);
            let (body_rect, _) =
                ui.allocate_exact_size(Vec2::new(size.x, body_h), egui::Sense::hover());
            let inner = body_rect.shrink2(Vec2::new(SPACE_2, SPACE_2));
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(inner)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
                |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(
                        RichText::new("Project name")
                            .size(FONT_SIZE_SMALL)
                            .color(tokens.text_secondary),
                    );
                    ui.add_space(4.0);
                    let (well_rect, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 30.0),
                        egui::Sense::hover(),
                    );
                    ui.painter().rect(
                        well_rect,
                        CornerRadius::same(RADIUS_MEDIUM),
                        tokens.keycap_bg,
                        Stroke::new(1.0, tokens.border_strong),
                        StrokeKind::Inside,
                    );
                    let text_rect = well_rect.shrink2(Vec2::new(10.0, 4.0));
                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(text_rect)
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                        |ui| {
                            let edit = ui.add(
                                egui::TextEdit::singleline(&mut state.name)
                                    .frame(Frame::NONE)
                                    .font(egui::FontId::proportional(FONT_SIZE_BODY))
                                    .desired_width(text_rect.width()),
                            );
                            if state.focus_name {
                                edit.request_focus();
                                state.focus_name = false;
                            }
                        },
                    );

                    ui.add_space(SPACE_2);
                    ui.label(
                        RichText::new("Resolution")
                            .size(FONT_SIZE_SMALL)
                            .color(tokens.text_secondary),
                    );
                    ui.add_space(4.0);
                    Frame::new()
                        .fill(tokens.keycap_bg)
                        .stroke(Stroke::new(1.0, tokens.border))
                        .corner_radius(CornerRadius::same(RADIUS_MEDIUM))
                        .inner_margin(Margin::same(2))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 2.0;
                                for (label, w, h) in RESOLUTION_PRESETS {
                                    let selected = state.width == w && state.height == h;
                                    let btn = egui::Button::new(
                                        RichText::new(format!("{label} ({w}×{h})"))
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
                                    if ui.add(btn).clicked() {
                                        state.width = w;
                                        state.height = h;
                                    }
                                }
                            });
                        });

                    ui.add_space(SPACE_2);
                    ui.label(
                        RichText::new("Frame rate")
                            .size(FONT_SIZE_SMALL)
                            .color(tokens.text_secondary),
                    );
                    ui.add_space(4.0);
                    Frame::new()
                        .fill(tokens.keycap_bg)
                        .stroke(Stroke::new(1.0, tokens.border))
                        .corner_radius(CornerRadius::same(RADIUS_MEDIUM))
                        .inner_margin(Margin::same(2))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 2.0;
                                let labels = ["24", "25", "30", "60", "29.97", "59.94"];
                                for (idx, label) in labels.into_iter().enumerate() {
                                    let selected = state.fps_index == idx;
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
                                    if ui.add(btn).clicked() {
                                        state.fps_index = idx;
                                    }
                                }
                            });
                        });

                    if let Some(err) = &state.error {
                        ui.add_space(SPACE_1);
                        ui.label(RichText::new(err).size(FONT_SIZE_SMALL).color(tokens.error));
                    }
                },
            );

            // Footer bar.
            let (bar_rect, _) = ui.allocate_exact_size(
                Vec2::new(size.x, DIALOG_FOOTER_HEIGHT),
                egui::Sense::hover(),
            );
            ui.painter().rect_filled(
                bar_rect,
                CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: RADIUS_DIALOG,
                    se: RADIUS_DIALOG,
                },
                tokens.panel_header_bg,
            );
            ui.painter().hline(
                bar_rect.x_range(),
                bar_rect.top(),
                Stroke::new(1.0, tokens.border),
            );
            let footer_inner = bar_rect.shrink2(Vec2::new(SPACE_2, 0.0));
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(footer_inner)
                    .layout(egui::Layout::right_to_left(egui::Align::Center)),
                |ui| {
                    let create_fg = contrast_text_on(tokens.accent);
                    let create_btn =
                        egui::Button::new(RichText::new("Create").strong().color(create_fg))
                            .fill(tokens.accent)
                            .stroke(Stroke::new(1.0, tokens.accent))
                            .min_size(Vec2::new(76.0, 28.0))
                            .corner_radius(CornerRadius::same(RADIUS_SMALL));
                    let enter = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
                    if ui.add(create_btn).clicked() || enter {
                        let trimmed = state.name.trim();
                        if trimmed.is_empty() {
                            state.error = Some("Project name cannot be empty.".into());
                        } else {
                            let fps = FrameRate::ALL_PRESETS
                                .get(state.fps_index)
                                .copied()
                                .unwrap_or(FrameRate::FPS_30);
                            result = Some(NewProjectRequest {
                                name: trimmed.to_owned(),
                                width: state.width,
                                height: state.height,
                                fps,
                            });
                            close = true;
                        }
                    }

                    ui.add_space(SPACE_0_5);

                    let cancel_btn =
                        egui::Button::new(RichText::new("Cancel").color(tokens.text_secondary))
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::new(1.0, tokens.border))
                            .min_size(Vec2::new(72.0, 28.0))
                            .corner_radius(CornerRadius::same(RADIUS_SMALL));
                    if ui.add(cancel_btn).clicked() {
                        close = true;
                    }
                },
            );
        });

    if drag_delta != Vec2::ZERO {
        state.pos = Some(clamp_dialog_pos(clamped + drag_delta, screen, size));
    }
    if close {
        state.open = false;
    }
    result
}
