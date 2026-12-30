//! Interactive video viewer panel with wgpu YUV->RGB rendering, transport controls,
//! scrubbing, frame stepping, JKL shuttle indicator, fit/zoom/pan, and fullscreen toggle.

use egui::{
    Color32, CornerRadius, Margin, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle,
    UiBuilder, Vec2,
};
use kiri_engine::{PlaybackResolution, Tick, ViewerState, ViewerZoomMode};

use crate::icons::{Icon, paint_icon};
use crate::theme::{
    FONT_SIZE_BODY, FONT_SIZE_KEYCAP, FONT_SIZE_SMALL, RADIUS_MEDIUM, RADIUS_SMALL, SPACE_0_5,
    SPACE_1, SPACE_2, ThemeTokens,
};
use crate::viewer_gpu::{GpuYuvFrame, yuv_paint_callback};

/// Actions emitted by the Viewer panel back to `KiriApp` (every action routes through `Engine`).
#[derive(Debug, Clone, PartialEq)]
pub enum ViewerPanelAction {
    None,
    PlayPause,
    StepBack,
    StepForward,
    SeekFrame(i64),
    SetZoom(ViewerZoomMode),
    SetResolution(PlaybackResolution),
    ToggleFullscreen,
}

/// Client-side visual frame state held by the Viewer panel.
#[derive(Default)]
pub struct ViewerPanelState {
    pub has_wgpu: bool,
    pub gpu_yuv_frame: Option<GpuYuvFrame>,
    pub rgba_texture: Option<TextureHandle>,
    pub displayed_frame_index: Option<i64>,
    pub displayed_resolution: Option<u32>,
    pub pan_offset: Vec2,
    pub generation: u64,
    pub decode_error: Option<String>,
}

impl ViewerPanelState {
    /// Clears displayed frame buffers when switching or closing media.
    pub fn reset_frame(&mut self) {
        self.gpu_yuv_frame = None;
        self.rgba_texture = None;
        self.displayed_frame_index = None;
        self.displayed_resolution = None;
        self.pan_offset = Vec2::ZERO;
        self.decode_error = None;
    }
}

/// Draws the Viewer panel inside `full_rect` (used both docked and fullscreen).
pub fn draw_viewer_panel(
    ui: &mut egui::Ui,
    full_rect: Rect,
    state: &mut ViewerPanelState,
    viewer: &ViewerState,
    resolution: PlaybackResolution,
    tokens: &ThemeTokens,
) -> ViewerPanelAction {
    let mut action = ViewerPanelAction::None;

    if !viewer.loaded {
        draw_empty_viewer_stage(ui, full_rect, tokens);
        return action;
    }

    let transport_h = 40.0;
    let stage_outer = Rect::from_min_max(
        full_rect.min,
        Pos2::new(
            full_rect.right(),
            (full_rect.bottom() - transport_h).max(full_rect.top() + 40.0),
        ),
    );
    let transport_rect = Rect::from_min_max(
        Pos2::new(full_rect.left(), stage_outer.bottom()),
        full_rect.max,
    );

    // Stage well background.
    ui.painter()
        .rect_filled(stage_outer, CornerRadius::ZERO, tokens.viewer_bg);

    // Compute fitted / zoomed display rect preserving source aspect ratio.
    let src_w = viewer.source_width.max(1) as f32;
    let src_h = viewer.source_height.max(1) as f32;
    let src_aspect = src_w / src_h;
    let pad = SPACE_1;
    let avail_w = (stage_outer.width() - pad * 2.0).max(32.0);
    let avail_h = (stage_outer.height() - pad * 2.0).max(32.0);
    let (fit_w, fit_h) = if avail_w / avail_h > src_aspect {
        (avail_h * src_aspect, avail_h)
    } else {
        (avail_w, avail_w / src_aspect)
    };
    let (draw_w, draw_h, zoom_label) = match viewer.zoom_mode {
        ViewerZoomMode::Fit => {
            state.pan_offset = Vec2::ZERO;
            (fit_w, fit_h, "Fit".to_owned())
        }
        ViewerZoomMode::Zoom { factor } => {
            let safe = factor.clamp(0.1, 8.0);
            (
                src_w * safe,
                src_h * safe,
                format!("{}%", (safe * 100.0).round() as i32),
            )
        }
    };

    // Handle scroll-wheel zoom, drag-to-pan, and double-click Fit/100%.
    let stage_resp = ui.interact(
        stage_outer,
        egui::Id::unique("kiri_viewer_stage"),
        Sense::click_and_drag(),
    );
    if stage_resp.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.5 {
            let current_factor = match viewer.zoom_mode {
                ViewerZoomMode::Fit => fit_w / src_w,
                ViewerZoomMode::Zoom { factor } => factor,
            };
            // Gentle exponential zoom: ~10% per standard mouse notch, micro-steps on trackpads.
            let clamped_delta = scroll.clamp(-60.0, 60.0);
            let scale_step = 1.0018_f32.powf(clamped_delta);
            let next_factor = (current_factor * scale_step).clamp(0.1, 8.0);
            action = ViewerPanelAction::SetZoom(ViewerZoomMode::zoom(next_factor));
        }
    }
    if stage_resp.double_clicked() {
        action = match viewer.zoom_mode {
            ViewerZoomMode::Fit => ViewerPanelAction::SetZoom(ViewerZoomMode::zoom(1.0)),
            ViewerZoomMode::Zoom { .. } => ViewerPanelAction::SetZoom(ViewerZoomMode::Fit),
        };
    }
    if stage_resp.dragged() && matches!(viewer.zoom_mode, ViewerZoomMode::Zoom { .. }) {
        state.pan_offset += stage_resp.drag_delta();
    }

    let frame_rect = Rect::from_center_size(
        stage_outer.center() + state.pan_offset,
        Vec2::new(draw_w, draw_h),
    );
    let clipped_painter = ui.painter().with_clip_rect(stage_outer);

    if let Some(err) = &state.decode_error {
        clipped_painter.text(
            stage_outer.center(),
            egui::Align2::CENTER_CENTER,
            format!("Could not decode frame: {err}"),
            egui::FontId::proportional(FONT_SIZE_SMALL),
            tokens.error,
        );
    } else if state.has_wgpu
        && let Some(yuv) = &state.gpu_yuv_frame
    {
        clipped_painter.add(yuv_paint_callback(frame_rect, yuv.clone()));
    } else if let Some(tex) = &state.rgba_texture {
        clipped_painter.image(
            tex.id(),
            frame_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        clipped_painter.rect_stroke(
            frame_rect,
            CornerRadius::ZERO,
            Stroke::new(1.0, tokens.border),
            StrokeKind::Inside,
        );
        clipped_painter.text(
            stage_outer.center(),
            egui::Align2::CENTER_CENTER,
            "Decoding frame…",
            egui::FontId::proportional(FONT_SIZE_SMALL),
            tokens.text_muted,
        );
    }

    // Minimal top-left metadata overlay pill (source name, colour matrix/range, VFR).
    let info_text = if viewer.is_vfr {
        format!(
            "{}  ·  {} {}  ·  VFR",
            viewer.source_name,
            viewer.color_matrix.display_name(),
            viewer.color_range.short_label()
        )
    } else {
        format!(
            "{}  ·  {} {}",
            viewer.source_name,
            viewer.color_matrix.display_name(),
            viewer.color_range.short_label()
        )
    };
    let pill_w = (info_text.len() as f32 * 6.0 + 16.0).min((stage_outer.width() - 16.0).max(60.0));
    let pill_rect = Rect::from_min_size(
        Pos2::new(stage_outer.left() + 8.0, stage_outer.top() + 8.0),
        Vec2::new(pill_w, 20.0),
    );
    clipped_painter.rect_filled(
        pill_rect,
        CornerRadius::same(4),
        Color32::from_black_alpha(155),
    );
    clipped_painter.text(
        Pos2::new(pill_rect.left() + 8.0, pill_rect.center().y),
        egui::Align2::LEFT_CENTER,
        info_text,
        egui::FontId::monospace(10.0),
        Color32::from_rgb(235, 235, 240),
    );

    // Transport bar.
    ui.painter()
        .rect_filled(transport_rect, CornerRadius::ZERO, tokens.panel_header_bg);
    ui.painter().hline(
        transport_rect.x_range(),
        transport_rect.top(),
        Stroke::new(1.0, tokens.border),
    );

    // Scrub line along the top edge of the transport bar (padded inside panel border).
    let scrub_rect = Rect::from_min_size(
        Pos2::new(transport_rect.left() + 12.0, transport_rect.top() - 1.0),
        Vec2::new((transport_rect.width() - 24.0).max(24.0), 10.0),
    );
    let scrub_resp = ui.interact(
        scrub_rect,
        egui::Id::unique("kiri_viewer_scrub"),
        Sense::click_and_drag(),
    );
    let max_idx = (viewer.frame_count - 1).max(1) as f32;
    let progress = (viewer.current_frame_index as f32 / max_idx).clamp(0.0, 1.0);
    let track_y = transport_rect.top() + 3.0;
    ui.painter().line_segment(
        [
            Pos2::new(scrub_rect.left(), track_y),
            Pos2::new(scrub_rect.right(), track_y),
        ],
        Stroke::new(3.0, tokens.control_bg),
    );
    let head_x = scrub_rect.left() + scrub_rect.width() * progress;
    ui.painter().line_segment(
        [
            Pos2::new(scrub_rect.left(), track_y),
            Pos2::new(head_x, track_y),
        ],
        Stroke::new(3.0, tokens.accent),
    );
    ui.painter().circle_filled(
        Pos2::new(head_x, track_y),
        if scrub_resp.hovered() || scrub_resp.dragged() {
            5.5
        } else {
            4.0
        },
        tokens.accent,
    );

    if (scrub_resp.clicked() || scrub_resp.dragged())
        && let Some(pos) = scrub_resp.interact_pointer_pos()
    {
        let frac = ((pos.x - scrub_rect.left()) / scrub_rect.width()).clamp(0.0, 1.0);
        let target_frame = (frac * max_idx).round() as i64;
        action = ViewerPanelAction::SeekFrame(target_frame);
    }

    // Bottom transport button row.
    let btn_row = Rect::from_min_max(
        Pos2::new(transport_rect.left() + 8.0, transport_rect.top() + 8.0),
        Pos2::new(transport_rect.right() - 8.0, transport_rect.bottom() - 2.0),
    );
    ui.scope_builder(UiBuilder::new().max_rect(btn_row), |ui| {
        ui.horizontal_centered(|ui| {
            let cur_tc = Tick::from_raw(viewer.current_tick)
                .to_timecode(viewer.frame_rate)
                .unwrap_or_else(|_| "00:00:00:00".to_owned());
            let dur_tc = Tick::from_raw(viewer.duration_ticks)
                .to_timecode(viewer.frame_rate)
                .unwrap_or_else(|_| "00:00:00:00".to_owned());
            ui.label(
                RichText::new(cur_tc)
                    .size(FONT_SIZE_KEYCAP)
                    .monospace()
                    .color(tokens.text_primary),
            );
            ui.label(
                RichText::new(format!("/ {dur_tc}"))
                    .size(FONT_SIZE_KEYCAP)
                    .monospace()
                    .color(tokens.text_muted),
            );

            ui.add_space(SPACE_1);

            if transport_icon_btn(ui, Icon::StepBack, "Previous frame (Left)", tokens, false)
                .clicked()
            {
                action = ViewerPanelAction::StepBack;
            }
            if transport_icon_btn(
                ui,
                if viewer.playing {
                    Icon::Pause
                } else {
                    Icon::Play
                },
                if viewer.playing {
                    "Pause (Space)"
                } else {
                    "Play (Space)"
                },
                tokens,
                viewer.playing,
            )
            .clicked()
            {
                action = ViewerPanelAction::PlayPause;
            }
            if transport_icon_btn(ui, Icon::StepForward, "Next frame (Right)", tokens, false)
                .clicked()
            {
                action = ViewerPanelAction::StepForward;
            }

            if viewer.shuttle_rate != 0 && viewer.shuttle_rate != 1 {
                egui::Frame::new()
                    .fill(tokens.accent_soft)
                    .corner_radius(CornerRadius::same(RADIUS_SMALL))
                    .inner_margin(Margin::symmetric(5, 1))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("{}×", viewer.shuttle_rate))
                                .size(FONT_SIZE_KEYCAP)
                                .monospace()
                                .color(tokens.accent),
                        );
                    });
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let fs_icon = if viewer.fullscreen {
                    Icon::ExitFullscreen
                } else {
                    Icon::Fullscreen
                };
                if transport_icon_btn(
                    ui,
                    fs_icon,
                    if viewer.fullscreen {
                        "Exit fullscreen (F)"
                    } else {
                        "Fullscreen (F)"
                    },
                    tokens,
                    viewer.fullscreen,
                )
                .clicked()
                {
                    action = ViewerPanelAction::ToggleFullscreen;
                }

                // Zoom selector button.
                let zoom_resp = ui
                    .add(
                        egui::Button::new(
                            RichText::new(zoom_label)
                                .size(FONT_SIZE_KEYCAP)
                                .monospace()
                                .color(tokens.text_secondary),
                        )
                        .fill(tokens.keycap_bg)
                        .stroke(Stroke::new(1.0, tokens.border))
                        .corner_radius(CornerRadius::same(RADIUS_SMALL))
                        .min_size(Vec2::new(42.0, 22.0)),
                    )
                    .on_hover_text("Viewer zoom (scroll wheel or Shift+Z for Fit)");
                egui::Popup::menu(&zoom_resp).show(|ui| {
                    if ui.button("Fit").clicked() {
                        action = ViewerPanelAction::SetZoom(ViewerZoomMode::Fit);
                        ui.close();
                    }
                    for (pct, factor) in [
                        ("50%", 0.5_f32),
                        ("100%", 1.0),
                        ("200%", 2.0),
                        ("400%", 4.0),
                    ] {
                        if ui.button(pct).clicked() {
                            action = ViewerPanelAction::SetZoom(ViewerZoomMode::zoom(factor));
                            ui.close();
                        }
                    }
                });

                // Resolution pill (Full -> Half -> Quarter -> Full).
                let next_res = match resolution {
                    PlaybackResolution::Full => PlaybackResolution::Half,
                    PlaybackResolution::Half => PlaybackResolution::Quarter,
                    PlaybackResolution::Quarter => PlaybackResolution::Full,
                };
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(resolution.display_name())
                                .size(FONT_SIZE_KEYCAP)
                                .color(tokens.text_secondary),
                        )
                        .fill(tokens.keycap_bg)
                        .stroke(Stroke::new(1.0, tokens.border))
                        .corner_radius(CornerRadius::same(RADIUS_SMALL))
                        .min_size(Vec2::new(48.0, 22.0)),
                    )
                    .on_hover_text("Playback resolution (click to cycle Full / Half / Quarter)")
                    .clicked()
                {
                    action = ViewerPanelAction::SetResolution(next_res);
                }
            });
        });
    });

    action
}

fn transport_icon_btn(
    ui: &mut egui::Ui,
    icon: Icon,
    tooltip: &str,
    tokens: &ThemeTokens,
    active: bool,
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
    let bg = if active {
        tokens.accent_soft
    } else if resp.hovered() {
        tokens.control_bg
    } else {
        Color32::TRANSPARENT
    };
    ui.painter()
        .rect_filled(r, CornerRadius::same(RADIUS_SMALL), bg);
    let color = if active {
        tokens.accent
    } else if resp.hovered() {
        tokens.text_primary
    } else {
        tokens.text_secondary
    };
    paint_icon(ui.painter(), r.shrink(5.0), icon, color);
    resp.on_hover_text(tooltip)
}

/// Fits a calm 16:9 safe-frame stage well when no media is loaded in the viewer.
pub fn draw_empty_viewer_stage(ui: &mut egui::Ui, rect: Rect, tokens: &ThemeTokens) {
    let pad = SPACE_2;
    let avail_w = (rect.width() - pad * 2.0).max(40.0);
    let avail_h = (rect.height() - pad * 2.0).max(40.0);
    let target_aspect = 16.0_f32 / 9.0_f32;

    let (stage_w, stage_h) = if avail_w / avail_h > target_aspect {
        (avail_h * target_aspect, avail_h)
    } else {
        (avail_w, avail_w / target_aspect)
    };
    let stage_rect = Rect::from_center_size(rect.center(), Vec2::new(stage_w, stage_h));

    let painter = ui.painter();
    painter.rect(
        stage_rect,
        CornerRadius::same(RADIUS_MEDIUM),
        tokens.viewer_bg,
        Stroke::new(1.0, tokens.border),
        StrokeKind::Inside,
    );

    let inset = 12.0_f32
        .min(stage_rect.width() * 0.1)
        .min(stage_rect.height() * 0.1);
    let tick_len = 14.0_f32
        .min(stage_rect.width() * 0.12)
        .min(stage_rect.height() * 0.15);
    if tick_len > 4.0 {
        let tick_stroke = Stroke::new(1.0, tokens.border_strong.gamma_multiply(0.55));
        let inner = stage_rect.shrink(inset);
        for (pt, dx, dy) in [
            (inner.left_top(), 1.0, 1.0),
            (inner.right_top(), -1.0, 1.0),
            (inner.left_bottom(), 1.0, -1.0),
            (inner.right_bottom(), -1.0, -1.0),
        ] {
            painter.line_segment([pt, Pos2::new(pt.x + dx * tick_len, pt.y)], tick_stroke);
            painter.line_segment([pt, Pos2::new(pt.x, pt.y + dy * tick_len)], tick_stroke);
        }
    }

    let content_w = (stage_rect.width() - SPACE_2 * 2.0).clamp(80.0, 340.0);
    let content_rect = Rect::from_center_size(
        stage_rect.center(),
        Vec2::new(content_w, (stage_rect.height() - SPACE_2).max(40.0)),
    );
    let block_h = 26.0 + 6.0 + 18.0 + 4.0 + 16.0;
    let top_pad = ((content_rect.height() - block_h) * 0.5).max(0.0);
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(content_rect)
            .layout(egui::Layout::top_down(egui::Align::Center)),
        |ui| {
            ui.add_space(top_pad);
            let icon_alpha = if tokens.is_dark { 0.48 } else { 0.42 };
            let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
            paint_icon(
                ui.painter(),
                icon_rect,
                Icon::Viewer,
                tokens.text_muted.gamma_multiply(icon_alpha),
            );
            ui.add_space(SPACE_0_5 * 1.5);
            ui.label(
                RichText::new("No media selected")
                    .size(FONT_SIZE_BODY)
                    .strong()
                    .color(tokens.text_secondary),
            );
            ui.add_space(3.0);
            ui.label(
                RichText::new("Click any item in Media to preview it here.")
                    .size(FONT_SIZE_SMALL)
                    .color(tokens.text_muted),
            );
        },
    );
}
