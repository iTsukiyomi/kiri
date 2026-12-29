//! History dock panel listing unlimited undo/redo entries with jump-to-state support.

use egui::{CornerRadius, Rect, RichText, Stroke, Vec2};
use kiri_engine::HistorySnapshot;

use crate::icons::{Icon, paint_icon};
use crate::theme::{
    FONT_SIZE_BODY, FONT_SIZE_KEYCAP, FONT_SIZE_SMALL, RADIUS_SMALL, SPACE_0_5, SPACE_1, SPACE_2,
    ThemeTokens,
};

/// Action emitted by the History panel when the user interacts with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryPanelAction {
    None,
    Undo,
    Redo,
    JumpTo(usize),
}

/// Renders the History panel inside `rect` using the shared Kiri studio theme.
pub fn draw_history_panel(
    ui: &mut egui::Ui,
    rect: Rect,
    snapshot: &HistorySnapshot,
    tokens: &ThemeTokens,
) -> HistoryPanelAction {
    if snapshot.entries.is_empty() {
        draw_empty_history(ui, rect, tokens);
        return HistoryPanelAction::None;
    }

    let mut action = HistoryPanelAction::None;
    let header_h = 30.0;
    let header_rect = Rect::from_min_max(rect.min, egui::pos2(rect.right(), rect.top() + header_h));
    ui.painter()
        .rect_filled(header_rect, CornerRadius::ZERO, tokens.panel_header_bg);
    ui.painter().hline(
        header_rect.x_range(),
        header_rect.bottom(),
        Stroke::new(1.0, tokens.border),
    );

    let header_inner = header_rect.shrink2(Vec2::new(SPACE_1, 0.0));
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(header_inner)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if draw_compact_icon_btn(ui, Icon::Undo, "Undo", snapshot.can_undo, tokens) {
                action = HistoryPanelAction::Undo;
            }
            if draw_compact_icon_btn(ui, Icon::Redo, "Redo", snapshot.can_redo, tokens) {
                action = HistoryPanelAction::Redo;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let count_label = if snapshot.total_steps == 1 {
                    "1 state".to_owned()
                } else {
                    format!("{} states", snapshot.total_steps)
                };
                ui.label(
                    RichText::new(count_label)
                        .size(FONT_SIZE_KEYCAP)
                        .color(tokens.text_muted),
                );
            });
        },
    );

    let list_rect = Rect::from_min_max(egui::pos2(rect.left(), header_rect.bottom()), rect.max);
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(list_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            egui::ScrollArea::vertical()
                .id_salt("kiri_history_scroll")
                .max_height(list_rect.height())
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for entry in &snapshot.entries {
                        let is_current = entry.index == snapshot.cursor;
                        let is_future = entry.index > snapshot.cursor;
                        let row_w = ui.available_width();
                        let (row_rect, resp) =
                            ui.allocate_exact_size(Vec2::new(row_w, 28.0), egui::Sense::click());
                        if is_current {
                            ui.painter().rect_filled(
                                row_rect,
                                CornerRadius::ZERO,
                                tokens.sidebar_active_bg(),
                            );
                            let bar = Rect::from_center_size(
                                egui::pos2(row_rect.left() + 1.5, row_rect.center().y),
                                Vec2::new(3.0, 14.0),
                            );
                            ui.painter()
                                .rect_filled(bar, CornerRadius::same(2), tokens.accent);
                        } else if resp.hovered() {
                            ui.painter().rect_filled(
                                row_rect,
                                CornerRadius::ZERO,
                                tokens.control_bg.gamma_multiply(0.45),
                            );
                        }

                        let fg = if is_current || resp.hovered() {
                            tokens.text_primary
                        } else if is_future {
                            tokens.text_muted.gamma_multiply(0.75)
                        } else {
                            tokens.text_secondary
                        };

                        let idx_galley = ui.painter().layout_no_wrap(
                            format!("{:02}", entry.index),
                            egui::FontId::monospace(FONT_SIZE_KEYCAP),
                            if is_current {
                                tokens.accent
                            } else {
                                tokens.text_muted
                            },
                        );
                        let idx_pos = egui::pos2(
                            row_rect.left() + 10.0,
                            row_rect.center().y - idx_galley.size().y * 0.5,
                        );
                        ui.painter().galley_with_override_text_color(
                            idx_pos,
                            idx_galley,
                            if is_current {
                                tokens.accent
                            } else {
                                tokens.text_muted
                            },
                        );

                        let label_galley = ui.painter().layout_no_wrap(
                            entry.label.clone(),
                            egui::FontId::proportional(FONT_SIZE_SMALL + 0.5),
                            fg,
                        );
                        let label_pos = egui::pos2(
                            row_rect.left() + 32.0,
                            row_rect.center().y - label_galley.size().y * 0.5,
                        );
                        ui.painter()
                            .galley_with_override_text_color(label_pos, label_galley, fg);

                        ui.painter().hline(
                            (row_rect.left() + 10.0)..=row_rect.right(),
                            row_rect.bottom(),
                            Stroke::new(1.0, tokens.border.gamma_multiply(0.4)),
                        );

                        if resp
                            .on_hover_text(format!(
                                "Jump to state #{} ({})",
                                entry.index, entry.command_id
                            ))
                            .clicked()
                            && !is_current
                        {
                            action = HistoryPanelAction::JumpTo(entry.index);
                        }
                    }
                });
        },
    );

    action
}

fn draw_compact_icon_btn(
    ui: &mut egui::Ui,
    icon: Icon,
    tooltip: &str,
    enabled: bool,
    tokens: &ThemeTokens,
) -> bool {
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), sense);
    if enabled && resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(RADIUS_SMALL), tokens.control_bg);
    }
    let color = if !enabled {
        tokens.text_muted.gamma_multiply(0.4)
    } else if resp.hovered() {
        tokens.text_primary
    } else {
        tokens.text_secondary
    };
    paint_icon(ui.painter(), rect.shrink(4.5), icon, color);
    resp.on_hover_text(tooltip).clicked() && enabled
}

fn draw_empty_history(ui: &mut egui::Ui, rect: Rect, tokens: &ThemeTokens) {
    let content_w = (rect.width() - SPACE_2 * 2.0).clamp(80.0, 300.0);
    let content_rect = Rect::from_center_size(
        rect.center(),
        Vec2::new(content_w, (rect.height() - SPACE_2).max(40.0)),
    );
    let block_h = 26.0 + 6.0 + 18.0 + 4.0 + 32.0;
    let top_pad = ((content_rect.height() - block_h) * 0.5).max(0.0);
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(content_rect)
            .layout(egui::Layout::top_down(egui::Align::Center)),
        |ui| {
            ui.add_space(top_pad);
            let alpha = if tokens.is_dark { 0.48 } else { 0.42 };
            let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::hover());
            paint_icon(
                ui.painter(),
                icon_rect,
                Icon::History,
                tokens.text_muted.gamma_multiply(alpha),
            );
            ui.add_space(SPACE_0_5 * 1.5);
            ui.label(
                RichText::new("No edit history yet")
                    .size(FONT_SIZE_BODY)
                    .strong()
                    .color(tokens.text_secondary),
            );
            ui.add_space(3.0);
            ui.label(
                RichText::new(
                    "Changes to your project will appear here for unlimited undo and redo.",
                )
                .size(FONT_SIZE_SMALL)
                .color(tokens.text_muted),
            );
        },
    );
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use kiri_engine::HistoryEntry;

    #[test]
    fn renders_empty_and_populated_history_without_panic() {
        let ctx = egui::Context::default();
        let tokens = ThemeTokens::dark();
        let rect = Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(260.0, 420.0));

        let empty = HistorySnapshot {
            entries: vec![],
            cursor: 0,
            total_steps: 0,
            can_undo: false,
            can_redo: false,
        };
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            assert_eq!(
                draw_history_panel(ui, rect, &empty, &tokens),
                HistoryPanelAction::None
            );
        });
        out.textures_delta.clear();

        let populated = HistorySnapshot {
            entries: vec![
                HistoryEntry {
                    index: 0,
                    command_id: "project.new".into(),
                    label: "Create \"Demo\"".into(),
                    revision: 0,
                },
                HistoryEntry {
                    index: 1,
                    command_id: "project.rename".into(),
                    label: "Rename to \"Cut\"".into(),
                    revision: 1,
                },
            ],
            cursor: 1,
            total_steps: 2,
            can_undo: true,
            can_redo: false,
        };
        let mut out2 = ctx.run_ui(egui::RawInput::default(), |ui| {
            assert_eq!(
                draw_history_panel(ui, rect, &populated, &tokens),
                HistoryPanelAction::None
            );
        });
        out2.textures_delta.clear();
    }
}
