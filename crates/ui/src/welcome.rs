//! Calm, studio-styled Welcome Screen shown when no project is open.

use std::path::Path;

use egui::{Color32, CornerRadius, Frame, Margin, Rect, RichText, Stroke, StrokeKind, Vec2};
use kiri_engine::RecoveryCandidate;

use crate::icons::{Icon, paint_icon};
use crate::theme::{
    FONT_SIZE_BODY, FONT_SIZE_HEADING, FONT_SIZE_KEYCAP, FONT_SIZE_SMALL, RADIUS_DIALOG,
    RADIUS_MEDIUM, RADIUS_SMALL, SPACE_0_5, SPACE_1, SPACE_1_5, SPACE_2, SPACE_3, ThemeTokens,
    contrast_text_on,
};

/// Action emitted by user interaction on the Welcome screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WelcomeAction {
    None,
    NewProject,
    OpenProject,
    OpenRecent(String),
    ClearRecent,
    Recover(String),
    DiscardRecovery(String),
}

/// Renders the centered Welcome screen over the recessed `canvas_bg`.
pub fn draw_welcome_screen(
    ui: &mut egui::Ui,
    recent_projects: &[String],
    recovery: &[RecoveryCandidate],
    new_shortcut: Option<&str>,
    open_shortcut: Option<&str>,
    palette_shortcut: Option<&str>,
    tokens: &ThemeTokens,
) -> WelcomeAction {
    let mut action = WelcomeAction::None;
    let avail = ui.available_rect_before_wrap();
    ui.painter()
        .rect_filled(avail, CornerRadius::ZERO, tokens.canvas_bg);

    let card_w = 720.0_f32.min((avail.width() - 32.0).max(420.0));
    let recovery_h = if recovery.is_empty() { 0.0 } else { 78.0 };
    let card_h = (368.0_f32 + recovery_h).min((avail.height() - 32.0).max(300.0));
    let card_rect = Rect::from_center_size(avail.center(), Vec2::new(card_w, card_h));

    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(card_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            // Optional crash-recovery banner perched cleanly above the main card.
            if let Some(first) = recovery.first() {
                Frame::new()
                    .fill(
                        tokens
                            .error
                            .gamma_multiply(if tokens.is_dark { 0.14 } else { 0.09 }),
                    )
                    .stroke(Stroke::new(1.0, tokens.error.gamma_multiply(0.55)))
                    .corner_radius(CornerRadius::same(RADIUS_DIALOG))
                    .inner_margin(Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (icon_r, _) =
                                ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::hover());
                            paint_icon(ui.painter(), icon_r, Icon::Warning, tokens.error);
                            ui.add_space(4.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                let extra = if recovery.len() > 1 {
                                    format!(" (+{} more)", recovery.len() - 1)
                                } else {
                                    String::new()
                                };
                                ui.label(
                                    RichText::new(format!(
                                        "Recover unsaved work: \"{}\"{extra}",
                                        first.project_name
                                    ))
                                    .size(FONT_SIZE_BODY - 0.5)
                                    .strong()
                                    .color(tokens.text_primary),
                                );
                                let edits_word = if first.entry_count == 1 {
                                    "edit"
                                } else {
                                    "edits"
                                };
                                ui.label(
                                    RichText::new(format!(
                                        "Rev {} · {} journaled {edits_word}",
                                        first.revision, first.entry_count
                                    ))
                                    .size(FONT_SIZE_SMALL)
                                    .color(tokens.text_secondary),
                                );
                            });

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let rec_fg = contrast_text_on(tokens.accent);
                                    let rec_btn = egui::Button::new(
                                        RichText::new("Recover").strong().color(rec_fg),
                                    )
                                    .fill(tokens.accent)
                                    .stroke(Stroke::new(1.0, tokens.accent))
                                    .corner_radius(CornerRadius::same(RADIUS_SMALL))
                                    .min_size(Vec2::new(76.0, 28.0));
                                    if ui
                                        .add(rec_btn)
                                        .on_hover_text(
                                            "Restore unsaved edits from recovery journal",
                                        )
                                        .clicked()
                                    {
                                        action = WelcomeAction::Recover(first.project_id.clone());
                                    }

                                    ui.add_space(4.0);

                                    let disc_btn = egui::Button::new(
                                        RichText::new("Discard").color(tokens.text_secondary),
                                    )
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::new(1.0, tokens.border_strong))
                                    .corner_radius(CornerRadius::same(RADIUS_SMALL))
                                    .min_size(Vec2::new(68.0, 28.0));
                                    if ui
                                        .add(disc_btn)
                                        .on_hover_text("Delete recovery journal")
                                        .clicked()
                                    {
                                        action = WelcomeAction::DiscardRecovery(
                                            first.project_id.clone(),
                                        );
                                    }
                                },
                            );
                        });
                    });
                ui.add_space(SPACE_1_5);
            }

            // Main two-column Welcome island card.
            let body_h = ui.available_height().max(260.0);
            let (shell_rect, _) =
                ui.allocate_exact_size(Vec2::new(card_w, body_h), egui::Sense::hover());
            ui.painter().rect(
                shell_rect,
                CornerRadius::same(RADIUS_DIALOG),
                tokens.elevated_bg,
                Stroke::new(1.0, tokens.border_strong),
                StrokeKind::Inside,
            );

            let left_w = (card_w * 0.43).clamp(240.0, 310.0);
            let left_rect = Rect::from_min_size(shell_rect.min, Vec2::new(left_w, body_h));
            let right_rect = Rect::from_min_max(
                egui::pos2(left_rect.right(), shell_rect.top()),
                shell_rect.max,
            );

            // Recessed left brand & action rail.
            ui.painter().rect_filled(
                left_rect,
                CornerRadius {
                    nw: RADIUS_DIALOG,
                    ne: 0,
                    sw: RADIUS_DIALOG,
                    se: 0,
                },
                tokens.sidebar_bg(),
            );
            ui.painter().vline(
                left_rect.right(),
                left_rect.y_range(),
                Stroke::new(1.0, tokens.border),
            );

            let left_inner = left_rect.shrink2(Vec2::new(SPACE_3, SPACE_3));
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(left_inner)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
                |ui| {
                    ui.horizontal(|ui| {
                        let (badge_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(36.0), egui::Sense::hover());
                        ui.painter().rect(
                            badge_rect,
                            CornerRadius::same(RADIUS_MEDIUM),
                            tokens.accent_soft,
                            Stroke::new(1.0, tokens.accent.gamma_multiply(0.45)),
                            StrokeKind::Inside,
                        );
                        paint_icon(
                            ui.painter(),
                            badge_rect.shrink(7.0),
                            Icon::KiriMark,
                            tokens.accent,
                        );
                        ui.add_space(SPACE_0_5);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(
                                RichText::new("Kiri")
                                    .size(FONT_SIZE_HEADING + 4.0)
                                    .strong()
                                    .color(tokens.text_primary),
                            );
                            ui.label(
                                RichText::new("Offline video editor")
                                    .size(FONT_SIZE_SMALL)
                                    .color(tokens.text_muted),
                            );
                        });
                    });

                    ui.add_space(SPACE_3);

                    let btn_w = ui.available_width();
                    let new_fg = contrast_text_on(tokens.accent);
                    if draw_welcome_action_btn(
                        ui,
                        btn_w,
                        Icon::Plus,
                        "New Project",
                        new_shortcut,
                        tokens.accent,
                        Stroke::new(1.0, tokens.accent),
                        new_fg,
                        tokens,
                    ) {
                        action = WelcomeAction::NewProject;
                    }

                    ui.add_space(SPACE_1);

                    if draw_welcome_action_btn(
                        ui,
                        btn_w,
                        Icon::Folder,
                        "Open Project…",
                        open_shortcut,
                        tokens.keycap_bg,
                        Stroke::new(1.0, tokens.border_strong),
                        tokens.text_primary,
                        tokens,
                    ) {
                        action = WelcomeAction::OpenProject;
                    }

                    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                        let hint = palette_shortcut.map_or_else(
                            || "Press Ctrl+K for commands".to_owned(),
                            |sc| format!("Press {sc} for Command Palette"),
                        );
                        ui.label(
                            RichText::new(hint)
                                .size(FONT_SIZE_KEYCAP)
                                .color(tokens.text_muted),
                        );
                    });
                },
            );

            // Right recent projects pane.
            let right_inner = right_rect.shrink2(Vec2::new(SPACE_2 + 4.0, SPACE_2 + 2.0));
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(right_inner)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
                |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Recent projects")
                                .size(FONT_SIZE_BODY)
                                .strong()
                                .color(tokens.text_primary),
                        );
                        if !recent_projects.is_empty() {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let clr = egui::Button::new(
                                        RichText::new("Clear")
                                            .size(FONT_SIZE_SMALL)
                                            .color(tokens.text_muted),
                                    )
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE);
                                    if ui
                                        .add(clr)
                                        .on_hover_text("Clear recent projects list")
                                        .clicked()
                                    {
                                        action = WelcomeAction::ClearRecent;
                                    }
                                },
                            );
                        }
                    });
                    ui.add_space(SPACE_0_5);
                    let (div_r, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 1.0),
                        egui::Sense::hover(),
                    );
                    ui.painter().hline(
                        div_r.x_range(),
                        div_r.center().y,
                        Stroke::new(1.0, tokens.border),
                    );

                    if recent_projects.is_empty() {
                        let empty_r = ui.available_rect_before_wrap();
                        let block_h = 26.0 + 8.0 + 18.0 + 16.0;
                        let pad_top = ((empty_r.height() - block_h) * 0.5).max(0.0);
                        ui.vertical_centered(|ui| {
                            ui.add_space(pad_top);
                            let (ir, _) =
                                ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::hover());
                            paint_icon(
                                ui.painter(),
                                ir,
                                Icon::Folder,
                                tokens.text_muted.gamma_multiply(0.45),
                            );
                            ui.add_space(SPACE_1);
                            ui.label(
                                RichText::new("No recent projects")
                                    .size(FONT_SIZE_BODY - 0.5)
                                    .strong()
                                    .color(tokens.text_secondary),
                            );
                            ui.label(
                                RichText::new("Create or open a .kiri project to get started.")
                                    .size(FONT_SIZE_SMALL)
                                    .color(tokens.text_muted),
                            );
                        });
                        return;
                    }

                    egui::ScrollArea::vertical()
                        .id_salt("kiri_welcome_recent_scroll")
                        .max_height(ui.available_height())
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.add_space(6.0);
                            for raw_path in recent_projects {
                                let p = Path::new(raw_path);
                                let name = p
                                    .file_stem()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or(raw_path.as_str());
                                let parent = p
                                    .parent()
                                    .map_or_else(String::new, |d| d.display().to_string());
                                let exists = p.exists();
                                let row_w = ui.available_width();
                                let (row_r, resp) = ui.allocate_exact_size(
                                    Vec2::new(row_w, 44.0),
                                    egui::Sense::click(),
                                );
                                if resp.hovered() {
                                    ui.painter().rect_filled(
                                        row_r,
                                        CornerRadius::same(RADIUS_MEDIUM),
                                        tokens.control_bg.gamma_multiply(0.55),
                                    );
                                }
                                let title_col = if exists {
                                    tokens.text_primary
                                } else {
                                    tokens.text_muted
                                };
                                let text_max_w = (row_r.width() - 20.0).max(40.0);
                                let title_text = if exists {
                                    name.to_owned()
                                } else {
                                    format!("{name} (missing)")
                                };
                                let title_g = layout_truncated_line(
                                    ui.painter(),
                                    &title_text,
                                    egui::FontId::proportional(FONT_SIZE_BODY - 0.5),
                                    title_col,
                                    text_max_w,
                                );
                                let sub_g = layout_truncated_line(
                                    ui.painter(),
                                    &parent,
                                    egui::FontId::proportional(FONT_SIZE_KEYCAP),
                                    tokens.text_muted,
                                    text_max_w,
                                );
                                let row_painter = ui.painter().with_clip_rect(row_r);
                                row_painter.galley_with_override_text_color(
                                    egui::pos2(row_r.left() + 10.0, row_r.top() + 7.0),
                                    title_g,
                                    title_col,
                                );
                                row_painter.galley_with_override_text_color(
                                    egui::pos2(row_r.left() + 10.0, row_r.top() + 24.0),
                                    sub_g,
                                    tokens.text_muted,
                                );
                                if resp.on_hover_text(raw_path).clicked() {
                                    action = WelcomeAction::OpenRecent(raw_path.clone());
                                }
                            }
                        });
                },
            );
        },
    );

    action
}

#[allow(clippy::too_many_arguments)]
fn draw_welcome_action_btn(
    ui: &mut egui::Ui,
    width: f32,
    icon: Icon,
    label: &str,
    shortcut: Option<&str>,
    fill: Color32,
    stroke: Stroke,
    fg: Color32,
    tokens: &ThemeTokens,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 36.0), egui::Sense::click());
    let draw_fill = if resp.hovered() && fill == tokens.keycap_bg {
        tokens.control_bg
    } else if resp.hovered() && fill == tokens.accent {
        tokens.accent_hover
    } else {
        fill
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(RADIUS_MEDIUM),
        draw_fill,
        stroke,
        StrokeKind::Inside,
    );
    let icon_r = Rect::from_center_size(
        egui::pos2(rect.left() + 18.0, rect.center().y),
        Vec2::splat(14.0),
    );
    paint_icon(ui.painter(), icon_r, icon, fg);
    let label_g = ui.painter().layout_no_wrap(
        label.to_owned(),
        egui::FontId::proportional(FONT_SIZE_BODY - 0.5),
        fg,
    );
    ui.painter().galley_with_override_text_color(
        egui::pos2(rect.left() + 34.0, rect.center().y - label_g.size().y * 0.5),
        label_g,
        fg,
    );
    if let Some(sc) = shortcut {
        let sc_col = if fill == tokens.accent {
            fg.gamma_multiply(0.8)
        } else {
            tokens.text_muted
        };
        let sc_g = ui.painter().layout_no_wrap(
            sc.to_owned(),
            egui::FontId::monospace(FONT_SIZE_KEYCAP),
            sc_col,
        );
        ui.painter().galley_with_override_text_color(
            egui::pos2(
                rect.right() - 12.0 - sc_g.size().x,
                rect.center().y - sc_g.size().y * 0.5,
            ),
            sc_g,
            sc_col,
        );
    }
    resp.clicked()
}

fn layout_truncated_line(
    painter: &egui::Painter,
    text: &str,
    font_id: egui::FontId,
    color: Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font_id, color, max_width);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width);
    painter.layout_job(job)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_recent_path_truncates_within_max_width() {
        let ctx = egui::Context::default();
        let max_width = 240.0;
        let long_path =
            r"C:\Users\nero\AppData\Local\Temp\kiri_very_long_directory_name_1234567890\projects";
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(800.0, 600.0),
                )),
                ..Default::default()
            },
            |ui| {
                let galley = layout_truncated_line(
                    ui.painter(),
                    long_path,
                    egui::FontId::proportional(FONT_SIZE_KEYCAP),
                    Color32::WHITE,
                    max_width,
                );
                assert!(
                    galley.size().x <= max_width + 2.0,
                    "truncated path width {} exceeded max {}",
                    galley.size().x,
                    max_width
                );
            },
        );
        out.textures_delta.clear();
    }
}
