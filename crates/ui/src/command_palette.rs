//! Frameless, keyboard-driven Command Palette displaying every registered Kiri command
//! with live effective shortcut chips.

use std::collections::BTreeMap;

use egui::{CornerRadius, Frame, Key, Margin, Modifiers, Rect, RichText, Stroke, StrokeKind, Vec2};
use kiri_engine::{CommandDescriptor, KeyBinding};

use crate::icons::{Icon, paint_icon};
use crate::shortcuts::format_binding;
use crate::theme::{
    FONT_SIZE_BODY, FONT_SIZE_KEYCAP, FONT_SIZE_SMALL, RADIUS_DIALOG, RADIUS_SMALL, SPACE_1,
    SPACE_1_5, ThemeTokens, dialog_frame,
};

const PALETTE_WIDTH: f32 = 520.0;
const PALETTE_MAX_LIST_H: f32 = 380.0;
const PALETTE_ROW_H: f32 = 34.0;

/// One row displayed in the Command Palette.
#[derive(Debug, Clone)]
pub struct PaletteItem {
    pub id: String,
    pub title: String,
    pub category: String,
    pub description: String,
    pub enabled: bool,
    pub shortcut: Option<String>,
}

/// UI state owned by the Command Palette modal.
#[derive(Debug, Default)]
pub struct CommandPaletteState {
    pub open: bool,
    pub query: String,
    pub selected: usize,
    pub focus_next_frame: bool,
}

impl CommandPaletteState {
    /// Opens the palette with a cleared query and focuses the search bar.
    pub fn open(&mut self) {
        self.open = true;
        self.query.clear();
        self.selected = 0;
        self.focus_next_frame = true;
    }

    /// Closes the palette and clears transient state.
    pub fn close(&mut self) {
        self.open = false;
        self.query.clear();
        self.selected = 0;
        self.focus_next_frame = false;
    }
}

/// Filters and ranks commands by multi-term substring match against title, category, ID, and description.
#[must_use]
pub fn filter_palette_items<'a>(query: &str, items: &'a [PaletteItem]) -> Vec<&'a PaletteItem> {
    let trimmed = query.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return items.iter().collect();
    }
    let terms: Vec<&str> = trimmed.split_whitespace().collect();
    let mut scored: Vec<(u8, &'a PaletteItem)> = items
        .iter()
        .filter_map(|item| {
            let title_lc = item.title.to_ascii_lowercase();
            let id_lc = item.id.to_ascii_lowercase();
            let cat_lc = item.category.to_ascii_lowercase();
            let desc_lc = item.description.to_ascii_lowercase();
            let matches_all = terms.iter().all(|t| {
                title_lc.contains(t)
                    || id_lc.contains(t)
                    || cat_lc.contains(t)
                    || desc_lc.contains(t)
            });
            if !matches_all {
                return None;
            }
            let rank = if title_lc.starts_with(&trimmed) {
                0
            } else if title_lc.contains(&trimmed) {
                1
            } else if id_lc.starts_with(&trimmed) {
                2
            } else {
                3
            };
            Some((rank, item))
        })
        .collect();
    scored.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.title.cmp(&b.1.title)));
    scored.into_iter().map(|(_, item)| item).collect()
}

/// Helper converting registered [`CommandDescriptor`] entries into palette rows.
#[must_use]
pub fn build_palette_items(
    ctx: &egui::Context,
    commands: &[CommandDescriptor],
    keymap: &BTreeMap<String, KeyBinding>,
    can_undo: bool,
    can_redo: bool,
    has_project: bool,
) -> Vec<PaletteItem> {
    commands
        .iter()
        .filter(|cmd| {
            !matches!(
                cmd.id.as_str(),
                "settings.set"
                    | "layout.set"
                    | "shortcuts.set"
                    | "history.jump"
                    | "media.commit_import"
            )
        })
        .map(|cmd| {
            let enabled = match cmd.id.as_str() {
                "project.undo" => has_project && can_undo,
                "project.redo" => has_project && can_redo,
                "project.info"
                | "project.rename"
                | "project.save"
                | "project.save_as"
                | "project.close"
                | "sequence.add"
                | "track.add"
                | "clip.add"
                | "clip.remove"
                | "autosave.run"
                | "autosave.list"
                | "frame.render"
                | "ui.save_project"
                | "ui.save_as"
                | "ui.import_media"
                | "ui.import_folder"
                | "media.import"
                | "media.list"
                | "media.info"
                | "media.remove"
                | "media.move"
                | "media.set_label"
                | "media.check_offline"
                | "media.relink"
                | "bin.create"
                | "bin.rename"
                | "bin.remove"
                | "bin.set_label" => has_project,
                _ => true,
            };
            let shortcut = keymap.get(&cmd.id).map(|b| format_binding(ctx, b));
            PaletteItem {
                id: cmd.id.clone(),
                title: cmd.title.clone(),
                category: cmd.category.clone(),
                description: cmd.description.clone(),
                enabled,
                shortcut,
            }
        })
        .collect()
}

/// Draws the Command Palette modal and returns the command ID chosen by the user, if any.
pub fn draw_command_palette(
    ui: &mut egui::Ui,
    state: &mut CommandPaletteState,
    items: &[PaletteItem],
    tokens: &ThemeTokens,
) -> Option<String> {
    draw_command_palette_with_scroll(ui, state, items, tokens).0
}

fn draw_command_palette_with_scroll(
    ui: &mut egui::Ui,
    state: &mut CommandPaletteState,
    items: &[PaletteItem],
    tokens: &ThemeTokens,
) -> (Option<String>, f32) {
    if !state.open {
        return (None, 0.0);
    }

    if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        state.close();
        return (None, 0.0);
    }

    let filtered = filter_palette_items(&state.query, items);
    if !filtered.is_empty() && state.selected >= filtered.len() {
        state.selected = filtered.len() - 1;
    } else if filtered.is_empty() {
        state.selected = 0;
    }

    let mut scroll_to_selected = false;
    if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) && !filtered.is_empty() {
        state.selected = (state.selected + 1) % filtered.len();
        scroll_to_selected = true;
    }
    if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp)) && !filtered.is_empty() {
        state.selected = if state.selected == 0 {
            filtered.len() - 1
        } else {
            state.selected - 1
        };
        scroll_to_selected = true;
    }

    let mut chosen: Option<String> = None;
    if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter))
        && let Some(item) = filtered.get(state.selected)
        && item.enabled
    {
        chosen = Some(item.id.clone());
    }

    let bar_h = 44.0;
    let empty_h = 64.0;
    let list_h = if filtered.is_empty() {
        empty_h
    } else {
        (filtered.len() as f32 * PALETTE_ROW_H + 8.0).min(PALETTE_MAX_LIST_H)
    };
    let screen = ui.ctx().content_rect();
    let width = PALETTE_WIDTH.min((screen.width() - 32.0).max(280.0));
    let total_h = (bar_h + list_h).min((screen.height() - 64.0).max(160.0));
    let pos = egui::pos2(
        screen.center().x - width * 0.5,
        (screen.top() + screen.height() * 0.14).max(screen.top() + 44.0),
    );

    // Paint click-away scrim in its own Foreground Area right behind the palette Window
    // so it cleanly dims dialogs (like Settings) underneath.
    let mut scrim_clicked = false;
    egui::Area::new(egui::Id::unique("kiri_palette_scrim_area"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ui.ctx(), |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter().rect_filled(
                rect,
                CornerRadius::ZERO,
                egui::Color32::from_black_alpha(if tokens.is_dark { 104 } else { 48 }),
            );
            scrim_clicked = resp.clicked();
        });
    if scrim_clicked {
        state.close();
        return (None, 0.0);
    }

    let mut scroll_offset_y = 0.0_f32;
    egui::Window::new("Command Palette")
        .id(egui::Id::unique("kiri_command_palette"))
        .title_bar(false)
        .movable(false)
        .collapsible(false)
        .resizable(false)
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .fixed_size(Vec2::new(width, total_h))
        .frame(dialog_frame(tokens))
        .show(ui, |ui| {
            // Top search bar inside recessed header strip.
            let (bar_rect, _) =
                ui.allocate_exact_size(Vec2::new(width, bar_h), egui::Sense::hover());
            let top_round = CornerRadius {
                nw: RADIUS_DIALOG,
                ne: RADIUS_DIALOG,
                sw: 0,
                se: 0,
            };
            ui.painter()
                .rect_filled(bar_rect, top_round, tokens.panel_header_bg);
            ui.painter().hline(
                bar_rect.x_range(),
                bar_rect.bottom(),
                Stroke::new(1.0, tokens.border),
            );

            let bar_inner = bar_rect.shrink2(Vec2::new(SPACE_1_5, 0.0));
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(bar_inner)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| {
                    let (icon_rect, _) =
                        ui.allocate_exact_size(Vec2::splat(15.0), egui::Sense::hover());
                    paint_icon(ui.painter(), icon_rect, Icon::Search, tokens.accent);
                    ui.add_space(SPACE_1);

                    let edit_w = (bar_inner.width() - 64.0).max(80.0);
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut state.query)
                            .hint_text("Type a command or action…")
                            .font(egui::FontId::proportional(FONT_SIZE_BODY))
                            .frame(Frame::NONE)
                            .desired_width(edit_w),
                    );
                    if edit.changed() {
                        state.selected = 0;
                        scroll_to_selected = true;
                    }
                    if state.focus_next_frame {
                        edit.request_focus();
                        state.focus_next_frame = false;
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        draw_keycap(ui, "Esc", tokens);
                    });
                },
            );

            if filtered.is_empty() {
                Frame::new()
                    .inner_margin(Margin::symmetric(SPACE_1_5 as i8, 24))
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "No commands match \"{}\"",
                                    state.query.trim()
                                ))
                                .color(tokens.text_muted),
                            );
                        });
                    });
                return;
            }

            let body_h = (total_h - bar_h).max(40.0);
            let pointer_moved = ui.input(|i| i.pointer.delta() != Vec2::ZERO);
            let scroll_out = egui::ScrollArea::vertical()
                .id_salt("kiri_palette_scroll")
                .max_height(body_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.add_space(4.0);
                    for (idx, item) in filtered.iter().enumerate() {
                        let is_selected = idx == state.selected;
                        let (row_rect, resp) = ui.allocate_exact_size(
                            Vec2::new(width, PALETTE_ROW_H),
                            egui::Sense::click(),
                        );
                        if is_selected {
                            ui.painter().rect_filled(
                                row_rect,
                                CornerRadius::ZERO,
                                tokens.sidebar_active_bg(),
                            );
                            let bar = Rect::from_center_size(
                                egui::pos2(row_rect.left() + 1.5, row_rect.center().y),
                                Vec2::new(3.0, 18.0),
                            );
                            ui.painter()
                                .rect_filled(bar, CornerRadius::same(2), tokens.accent);
                        } else if resp.hovered() {
                            ui.painter().rect_filled(
                                row_rect,
                                CornerRadius::ZERO,
                                tokens.control_bg.gamma_multiply(0.45),
                            );
                            if pointer_moved {
                                state.selected = idx;
                            }
                        }

                        // Only auto-scroll on keyboard navigation / query reset — never on mouse hover.
                        if is_selected && scroll_to_selected {
                            resp.scroll_to_me(None);
                        }

                        let title_color = if !item.enabled {
                            tokens.text_muted.gamma_multiply(0.6)
                        } else if is_selected {
                            tokens.text_primary
                        } else {
                            tokens.text_secondary
                        };

                        let mut x = row_rect.left() + 14.0;
                        if !item.category.is_empty() {
                            let cat_galley = ui.painter().layout_no_wrap(
                                format!("{}:", item.category),
                                egui::FontId::proportional(FONT_SIZE_SMALL),
                                tokens.text_muted,
                            );
                            let cat_pos =
                                egui::pos2(x, row_rect.center().y - cat_galley.size().y * 0.5);
                            let cat_w = cat_galley.size().x;
                            ui.painter().galley_with_override_text_color(
                                cat_pos,
                                cat_galley,
                                tokens.text_muted,
                            );
                            x += cat_w + 6.0;
                        }

                        let title_galley = ui.painter().layout_no_wrap(
                            item.title.clone(),
                            egui::FontId::proportional(FONT_SIZE_BODY - 0.5),
                            title_color,
                        );
                        let title_pos =
                            egui::pos2(x, row_rect.center().y - title_galley.size().y * 0.5);
                        ui.painter().galley_with_override_text_color(
                            title_pos,
                            title_galley,
                            title_color,
                        );

                        if let Some(sc) = &item.shortcut {
                            let sc_galley = ui.painter().layout_no_wrap(
                                sc.clone(),
                                egui::FontId::monospace(FONT_SIZE_KEYCAP),
                                if is_selected {
                                    tokens.text_secondary
                                } else {
                                    tokens.text_muted
                                },
                            );
                            let chip_w = sc_galley.size().x + 10.0;
                            let chip_h = 18.0;
                            let chip_rect = Rect::from_min_size(
                                egui::pos2(
                                    row_rect.right() - 12.0 - chip_w,
                                    row_rect.center().y - chip_h * 0.5,
                                ),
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
                            ui.painter().galley_with_override_text_color(
                                sc_pos,
                                sc_galley,
                                if is_selected {
                                    tokens.text_secondary
                                } else {
                                    tokens.text_muted
                                },
                            );
                        }

                        if resp.on_hover_text(&item.description).clicked() && item.enabled {
                            chosen = Some(item.id.clone());
                        }
                    }
                    ui.add_space(4.0);
                });
            scroll_offset_y = scroll_out.state.clamped_offset().y;
        });

    if chosen.is_some() {
        state.close();
    }
    (chosen, scroll_offset_y)
}

fn draw_keycap(ui: &mut egui::Ui, label: &str, tokens: &ThemeTokens) {
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        egui::FontId::monospace(FONT_SIZE_KEYCAP),
        tokens.text_muted,
    );
    let size = Vec2::new(galley.size().x + 10.0, 18.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect(
        rect,
        CornerRadius::same(RADIUS_SMALL),
        tokens.keycap_bg,
        Stroke::new(1.0, tokens.border),
        StrokeKind::Inside,
    );
    let pos = egui::pos2(
        rect.center().x - galley.size().x * 0.5,
        rect.center().y - galley.size().y * 0.5,
    );
    ui.painter()
        .galley_with_override_text_color(pos, galley, tokens.text_muted);
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn palette_filter_ranks_prefix_matches_first() {
        let items = vec![
            PaletteItem {
                id: "app.info".into(),
                title: "About Metadata".into(),
                category: "Help".into(),
                description: "Reset details".into(),
                enabled: true,
                shortcut: None,
            },
            PaletteItem {
                id: "layout.reset".into(),
                title: "Reset Layout".into(),
                category: "View".into(),
                description: "Restore panels".into(),
                enabled: true,
                shortcut: Some("Ctrl+Shift+0".into()),
            },
            PaletteItem {
                id: "settings.reset".into(),
                title: "Reset Settings".into(),
                category: "Settings".into(),
                description: "Restore defaults".into(),
                enabled: true,
                shortcut: None,
            },
        ];
        let matched = filter_palette_items("reset", &items);
        assert_eq!(matched.len(), 3);
        assert_eq!(matched[0].id, "layout.reset");
        assert_eq!(matched[1].id, "settings.reset");
        assert_eq!(matched[2].id, "app.info");

        assert!(filter_palette_items("nonexistent-xyz", &items).is_empty());
    }

    #[test]
    fn hovering_lower_palette_row_does_not_auto_scroll() {
        let ctx = egui::Context::default();
        let tokens = ThemeTokens::dark();
        let mut state = CommandPaletteState::default();
        state.open();

        let items: Vec<PaletteItem> = (0..20)
            .map(|i| PaletteItem {
                id: format!("cmd.{i:02}"),
                title: format!("Command {i:02}"),
                category: "Test".into(),
                description: "Test command".into(),
                enabled: true,
                shortcut: None,
            })
            .collect();

        let screen = Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1366.0, 768.0));

        // Initial frame to establish layout.
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ui| {
                let _ = draw_command_palette(ui, &mut state, &items, &tokens);
            },
        );
        out.textures_delta.clear();

        // Move pointer over a lower visible row (~row 9 inside the scrollable list).
        let palette_left = screen.center().x - PALETTE_WIDTH * 0.5;
        let palette_top = screen.top() + screen.height() * 0.14;
        let hover_pos = egui::pos2(palette_left + 120.0, palette_top + 44.0 + 34.0 * 8.5);

        let mut offset_y = 0.0_f32;
        for pos in [
            egui::pos2(hover_pos.x, hover_pos.y - 4.0),
            hover_pos,
            hover_pos,
        ] {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events: vec![egui::Event::PointerMoved(pos)],
                    ..Default::default()
                },
                |ui| {
                    let (_, y) = draw_command_palette_with_scroll(ui, &mut state, &items, &tokens);
                    offset_y = y;
                },
            );
            out.textures_delta.clear();
        }

        // Scroll offset must stay at 0.0 when only hovering (no wheel / no arrow key).
        assert!(
            offset_y.abs() < 0.1,
            "expected scroll offset to stay 0 on hover, got {offset_y}"
        );
    }
}
