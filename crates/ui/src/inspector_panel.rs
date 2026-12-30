//! Selection-aware Inspector panel showing probed metadata, VFR warnings,
//! offline relink actions, label swatches, and bin assignment for a selected media item.

use egui::{Color32, CornerRadius, Rect, RichText, Sense, Stroke, StrokeKind, UiBuilder, Vec2};
use kiri_engine::{FrameRate, MediaBin, MediaItem, MediaLabel};

use crate::icons::{Icon, paint_icon};
use crate::media_panel::MediaPanelAction;
use crate::theme::{
    FONT_SIZE_BODY, FONT_SIZE_KEYCAP, FONT_SIZE_SMALL, RADIUS_SMALL, SPACE_0_5, SPACE_1, SPACE_1_5,
    ThemeTokens,
};

/// Draws Inspector metadata for the selected [`MediaItem`].
pub fn draw_media_inspector(
    ui: &mut egui::Ui,
    rect: Rect,
    item: &MediaItem,
    bins: &[MediaBin],
    project_rate: FrameRate,
    tokens: &ThemeTokens,
) -> MediaPanelAction {
    let mut action = MediaPanelAction::None;
    let inner = Rect::from_min_max(
        egui::pos2(rect.left() + SPACE_1_5, rect.top() + 12.0),
        egui::pos2(
            rect.right() - SPACE_1_5,
            (rect.bottom() - 12.0).max(rect.top() + 40.0),
        ),
    );

    ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
        egui::ScrollArea::vertical()
            .id_salt("media_inspector_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;

                // Title & status badge.
                ui.label(
                    RichText::new(&item.name)
                        .size(FONT_SIZE_BODY)
                        .strong()
                        .color(tokens.text_primary),
                );

                ui.horizontal(|ui| {
                    let (badge_text, badge_color) = if item.offline {
                        ("OFFLINE", tokens.error)
                    } else {
                        ("Online", tokens.accent)
                    };
                    egui::Frame::new()
                        .fill(badge_color.gamma_multiply(0.16))
                        .stroke(Stroke::new(1.0, badge_color.gamma_multiply(0.45)))
                        .corner_radius(CornerRadius::same(RADIUS_SMALL))
                        .inner_margin(egui::Margin::symmetric(6, 2))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(badge_text)
                                    .size(FONT_SIZE_KEYCAP)
                                    .color(badge_color),
                            );
                        });
                    if item.metadata.is_vfr {
                        egui::Frame::new()
                            .fill(tokens.accent_soft)
                            .stroke(Stroke::new(1.0, tokens.accent.gamma_multiply(0.5)))
                            .corner_radius(CornerRadius::same(RADIUS_SMALL))
                            .inner_margin(egui::Margin::symmetric(6, 2))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new("VFR")
                                        .size(FONT_SIZE_KEYCAP)
                                        .color(tokens.accent),
                                );
                            });
                    }
                    ui.label(
                        RichText::new(item.kind.display_name())
                            .size(FONT_SIZE_KEYCAP)
                            .color(tokens.text_muted),
                    );
                });

                if item.offline {
                    ui.add_space(SPACE_0_5);
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Relink File…")
                                    .size(FONT_SIZE_SMALL)
                                    .color(crate::theme::contrast_text_on(tokens.accent)),
                            )
                            .fill(tokens.accent)
                            .corner_radius(CornerRadius::same(RADIUS_SMALL))
                            .min_size(Vec2::new(100.0, 26.0)),
                        )
                        .clicked()
                    {
                        action = MediaPanelAction::RelinkMedia {
                            media_id: item.id.clone(),
                        };
                    }
                }

                if item.metadata.is_vfr
                    && let Some(reason) = &item.metadata.vfr_reason
                {
                    ui.add_space(2.0);
                    egui::Frame::new()
                        .fill(tokens.accent_soft.gamma_multiply(0.7))
                        .stroke(Stroke::new(1.0, tokens.border))
                        .corner_radius(CornerRadius::same(RADIUS_SMALL))
                        .inner_margin(egui::Margin::same(6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (ir, _) =
                                    ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                                paint_icon(ui.painter(), ir, Icon::Warning, tokens.accent);
                                ui.label(
                                    RichText::new(format!("Variable frame rate: {reason}"))
                                        .size(FONT_SIZE_KEYCAP)
                                        .color(tokens.text_secondary),
                                );
                            });
                        });
                }

                ui.add_space(SPACE_0_5);
                section_divider(ui, "PROPERTIES", tokens);

                if let Some(res) = item.metadata.resolution_label() {
                    meta_row(ui, "Resolution", &res, tokens);
                }
                if let Some(fps) = item.metadata.frame_rate_label() {
                    let fps_text = if item.metadata.is_vfr {
                        format!("{fps} (VFR)")
                    } else {
                        fps
                    };
                    meta_row(ui, "Frame rate", &fps_text, tokens);
                }
                if item.metadata.duration.raw() > 0 {
                    let rate = item.metadata.frame_rate.unwrap_or(project_rate);
                    if let Ok(tc) = item.metadata.duration.to_timecode(rate) {
                        meta_row(ui, "Duration", &tc, tokens);
                    }
                }
                let is_image = matches!(
                    item.kind,
                    kiri_engine::MediaKind::Image | kiri_engine::MediaKind::ImageSequence
                );
                if let Some(c) = &item.metadata.container {
                    let row_name = if is_image { "Format" } else { "Container" };
                    meta_row(
                        ui,
                        row_name,
                        &format_container_label(c, &item.path, is_image),
                        tokens,
                    );
                }
                if !is_image && let Some(vc) = &item.metadata.video_codec {
                    meta_row(ui, "Video codec", vc, tokens);
                }
                if let Some(pf) = &item.metadata.pixel_format {
                    meta_row_with_tip(
                        ui,
                        "Pixel format",
                        &format_pixel_format_label(pf),
                        &format!("Raw pixel format: {pf}"),
                        tokens,
                    );
                }
                if let Some(ac) = &item.metadata.audio_codec {
                    meta_row(ui, "Audio codec", ac, tokens);
                }
                if let (Some(ch), Some(sr)) = (
                    item.metadata.audio_channels,
                    item.metadata.audio_sample_rate,
                ) {
                    meta_row(ui, "Audio", &format!("{ch} ch · {sr} Hz"), tokens);
                }
                if item.metadata.rotation_deg != 0 {
                    meta_row(
                        ui,
                        "Rotation",
                        &format!("{}°", item.metadata.rotation_deg),
                        tokens,
                    );
                }
                if item.metadata.file_size_bytes > 0 {
                    meta_row(
                        ui,
                        "File size",
                        &format_file_size(item.metadata.file_size_bytes),
                        tokens,
                    );
                }
                if let (Some(start), Some(end), Some(count)) = (
                    item.metadata.sequence_start,
                    item.metadata.sequence_end,
                    item.metadata.sequence_frame_count,
                ) {
                    meta_row(
                        ui,
                        "Frames",
                        &format!("{start}–{end} ({count} present)"),
                        tokens,
                    );
                    if item.metadata.sequence_missing_frames > 0 {
                        meta_row(
                            ui,
                            "Missing",
                            &format!("{} frame(s)", item.metadata.sequence_missing_frames),
                            tokens,
                        );
                    }
                }

                ui.add_space(SPACE_1);
                section_divider(ui, "LABEL", tokens);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    for lbl in MediaLabel::ALL {
                        let active = item.label == lbl;
                        let (r, resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                        let swatch = lbl.rgb().map_or(tokens.control_bg, |(rr, gg, bb)| {
                            Color32::from_rgb(rr, gg, bb)
                        });
                        ui.painter().circle_filled(r.center(), 7.0, swatch);
                        if active {
                            ui.painter().circle_stroke(
                                r.center(),
                                9.5,
                                Stroke::new(1.5, tokens.text_primary),
                            );
                        } else if resp.hovered() {
                            ui.painter().circle_stroke(
                                r.center(),
                                9.0,
                                Stroke::new(1.0, tokens.border_strong),
                            );
                        }
                        if lbl == MediaLabel::None {
                            ui.painter().line_segment(
                                [
                                    egui::pos2(r.center().x - 4.0, r.center().y + 4.0),
                                    egui::pos2(r.center().x + 4.0, r.center().y - 4.0),
                                ],
                                Stroke::new(1.2, tokens.text_muted),
                            );
                        }
                        if resp.on_hover_text(lbl.display_name()).clicked() {
                            action = MediaPanelAction::SetMediaLabel {
                                media_ids: vec![item.id.clone()],
                                label: lbl,
                            };
                        }
                    }
                });

                if !bins.is_empty() {
                    ui.add_space(SPACE_1);
                    section_divider(ui, "BIN", tokens);
                    let active_name = item
                        .bin_id
                        .as_ref()
                        .and_then(|id| bins.iter().find(|b| &b.id == id))
                        .map_or("Root", |b| b.name.as_str());
                    egui::ComboBox::from_id_salt("inspector_bin_select")
                        .selected_text(active_name)
                        .width(ui.available_width().max(80.0))
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(item.bin_id.is_none(), "Root").clicked() {
                                action = MediaPanelAction::MoveMedia {
                                    media_ids: vec![item.id.clone()],
                                    bin_id: None,
                                };
                            }
                            for bin in bins {
                                if ui
                                    .selectable_label(
                                        item.bin_id.as_ref() == Some(&bin.id),
                                        &bin.name,
                                    )
                                    .clicked()
                                {
                                    action = MediaPanelAction::MoveMedia {
                                        media_ids: vec![item.id.clone()],
                                        bin_id: Some(bin.id.clone()),
                                    };
                                }
                            }
                        });
                }

                ui.add_space(SPACE_0_5);
                section_divider(ui, "SOURCE PATH", tokens);
                let path_w = (ui.available_width() - 12.0).max(40.0);
                egui::Frame::new()
                    .fill(tokens.keycap_bg)
                    .stroke(Stroke::new(1.0, tokens.border))
                    .corner_radius(CornerRadius::same(RADIUS_SMALL))
                    .inner_margin(egui::Margin::symmetric(6, 4))
                    .show(ui, |ui| {
                        ui.set_width(path_w);
                        ui.add(
                            egui::Label::new(
                                RichText::new(&item.path)
                                    .size(FONT_SIZE_KEYCAP)
                                    .monospace()
                                    .color(tokens.text_secondary),
                            )
                            .truncate(),
                        )
                        .on_hover_text(&item.path);
                    });

                ui.add_space(14.0);
            });
    });

    action
}

fn section_divider(ui: &mut egui::Ui, label: &str, tokens: &ThemeTokens) {
    ui.label(
        RichText::new(label)
            .size(FONT_SIZE_KEYCAP)
            .strong()
            .color(tokens.text_muted),
    );
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 2.0), Sense::hover());
    ui.painter()
        .rect_stroke(r, CornerRadius::ZERO, Stroke::NONE, StrokeKind::Inside);
    ui.painter().hline(
        r.x_range(),
        r.center().y,
        Stroke::new(1.0, tokens.border.gamma_multiply(0.6)),
    );
}

fn meta_row(ui: &mut egui::Ui, label: &str, value: &str, tokens: &ThemeTokens) {
    meta_row_with_tip(ui, label, value, "", tokens);
}

fn meta_row_with_tip(
    ui: &mut egui::Ui,
    label: &str,
    value: &str,
    tooltip: &str,
    tokens: &ThemeTokens,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .size(FONT_SIZE_SMALL)
                .color(tokens.text_muted),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let resp = ui.label(
                RichText::new(value)
                    .size(FONT_SIZE_SMALL)
                    .monospace()
                    .color(tokens.text_primary),
            );
            if !tooltip.is_empty() {
                resp.on_hover_text(tooltip);
            }
        });
    });
}

fn format_container_label(raw: &str, path: &str, is_image: bool) -> String {
    if let Some(ext) = std::path::Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        && !ext.is_empty()
    {
        if is_image {
            return match ext.as_str() {
                "jpg" | "jpeg" => "JPEG".to_owned(),
                "tif" | "tiff" => "TIFF".to_owned(),
                other => other.to_ascii_uppercase(),
            };
        }
        if raw.to_ascii_lowercase().contains(&ext) {
            return ext.to_ascii_uppercase();
        }
    }
    if raw.eq_ignore_ascii_case("image2") {
        return "Image".to_owned();
    }
    raw.split(',').next().unwrap_or(raw).to_ascii_uppercase()
}

fn format_pixel_format_label(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "yuv420p" => "YUV 4:2:0".to_owned(),
        "yuvj420p" => "YUV 4:2:0 (full)".to_owned(),
        "yuv422p" => "YUV 4:2:2".to_owned(),
        "yuvj422p" => "YUV 4:2:2 (full)".to_owned(),
        "yuv444p" => "YUV 4:4:4".to_owned(),
        "yuvj444p" => "YUV 4:4:4 (full)".to_owned(),
        "yuv420p10le" => "YUV 4:2:0 10-bit".to_owned(),
        "yuv422p10le" => "YUV 4:2:2 10-bit".to_owned(),
        "yuv444p10le" => "YUV 4:4:4 10-bit".to_owned(),
        "nv12" => "NV12 (4:2:0)".to_owned(),
        "nv21" => "NV21 (4:2:0)".to_owned(),
        "rgb24" => "RGB 8-bit".to_owned(),
        "rgba" | "rgba32" => "RGBA 8-bit".to_owned(),
        "bgr24" => "BGR 8-bit".to_owned(),
        "bgra" => "BGRA 8-bit".to_owned(),
        "gray" | "gray8" => "Grayscale 8-bit".to_owned(),
        "gray16le" | "gray16be" => "Grayscale 16-bit".to_owned(),
        other => other.to_owned(),
    }
}

fn format_file_size(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    let b = bytes as f64;
    if b >= GIB {
        format!("{:.2} GB", b / GIB)
    } else if b >= MIB {
        format!("{:.1} MB", b / MIB)
    } else if b >= KIB {
        format!("{:.0} KB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_image_container_and_pixel_format_human_readably() {
        assert_eq!(format_container_label("image2", "goku.jpg", true), "JPEG");
        assert_eq!(format_container_label("png_pipe", "shot.png", true), "PNG");
        assert_eq!(
            format_container_label("mov,mp4,m4a", "clip.mp4", false),
            "MP4"
        );
        assert_eq!(format_pixel_format_label("yuvj444p"), "YUV 4:4:4 (full)");
        assert_eq!(format_pixel_format_label("yuv420p"), "YUV 4:2:0");
        assert_eq!(format_pixel_format_label("rgb24"), "RGB 8-bit");
    }
}
