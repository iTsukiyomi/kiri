//! Media library panel with import controls, bins, colour labels, search, sort,
//! list/grid views, lazy background thumbnails, offline indicators, and drag-and-drop.

use std::collections::{HashMap, HashSet};

use egui::{
    Color32, CornerRadius, Key, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle,
    UiBuilder, Vec2,
};
use kiri_engine::{
    BinId, FrameRate, ImportErrorEntry, MediaBin, MediaId, MediaItem, MediaKind, MediaLabel,
    MediaQuery, MediaSortField, MediaViewMode, SortOrder, Tick, filter_and_sort_media,
};

use crate::icons::{Icon, paint_icon};
use crate::theme::{
    FONT_SIZE_BODY, FONT_SIZE_KEYCAP, FONT_SIZE_SMALL, RADIUS_MEDIUM, RADIUS_SMALL, SPACE_0_5,
    SPACE_1, SPACE_1_5, SPACE_2, ThemeTokens, menu_divider, menu_popup_frame,
    menu_row_button_enabled,
};

/// Maximum cached GPU thumbnail textures retained in the UI panel.
const MAX_UI_TEXTURES: usize = 512;

/// Actions emitted by the Media panel back to `KiriApp` so all edits run through `Engine`.
#[derive(Debug, Clone)]
pub enum MediaPanelAction {
    None,
    ImportFiles,
    ImportFolder,
    CancelImport,
    CreateBin {
        name: String,
        parent_id: Option<BinId>,
    },
    RenameBin {
        bin_id: BinId,
        name: String,
    },
    RemoveBin {
        bin_id: BinId,
    },
    SetBinLabel {
        bin_id: BinId,
        label: MediaLabel,
    },
    RemoveMedia {
        media_ids: Vec<MediaId>,
    },
    MoveMedia {
        media_ids: Vec<MediaId>,
        bin_id: Option<BinId>,
    },
    SetMediaLabel {
        media_ids: Vec<MediaId>,
        label: MediaLabel,
    },
    CheckOffline,
    RelinkMedia {
        media_id: MediaId,
    },
    FocusInspector,
}

/// Interactive state owned by the Media library panel.
pub struct MediaPanelState {
    pub view_mode: MediaViewMode,
    pub sort_field: MediaSortField,
    pub sort_order: SortOrder,
    pub active_bin_id: Option<BinId>,
    pub search: String,
    pub label_filter: Option<MediaLabel>,
    pub kind_filter: Option<MediaKind>,
    pub offline_only: bool,
    pub selected_media_id: Option<MediaId>,
    pub creating_bin: bool,
    pub new_bin_name: String,
    pub focus_bin_input: bool,
    pub renaming_bin: Option<(BinId, String)>,
    pub focus_rename_input: bool,
    pub import_progress: Option<(usize, usize)>,
    pub import_errors: Vec<ImportErrorEntry>,
    pub show_error_details: bool,
    pub drop_hovered: bool,
    pub textures: HashMap<MediaId, TextureHandle>,
    pub pending_thumbs: HashSet<MediaId>,
    pub unavailable_thumbs: HashSet<MediaId>,
    context_media: Option<MediaId>,
    context_bin: Option<BinId>,
    drag_media_id: Option<MediaId>,
}

impl Default for MediaPanelState {
    fn default() -> Self {
        Self {
            view_mode: MediaViewMode::Grid,
            sort_field: MediaSortField::Name,
            sort_order: SortOrder::Asc,
            active_bin_id: None,
            search: String::new(),
            label_filter: None,
            kind_filter: None,
            offline_only: false,
            selected_media_id: None,
            creating_bin: false,
            new_bin_name: String::new(),
            focus_bin_input: false,
            renaming_bin: None,
            focus_rename_input: false,
            import_progress: None,
            import_errors: Vec::new(),
            show_error_details: false,
            drop_hovered: false,
            textures: HashMap::new(),
            pending_thumbs: HashSet::new(),
            unavailable_thumbs: HashSet::new(),
            context_media: None,
            context_bin: None,
            drag_media_id: None,
        }
    }
}

impl MediaPanelState {
    /// Clears project-specific selections and GPU thumbnail textures (on project close/open).
    pub fn reset_for_project(&mut self) {
        self.active_bin_id = None;
        self.selected_media_id = None;
        self.creating_bin = false;
        self.new_bin_name.clear();
        self.renaming_bin = None;
        self.import_errors.clear();
        self.show_error_details = false;
        self.textures.clear();
        self.pending_thumbs.clear();
        self.unavailable_thumbs.clear();
        self.context_media = None;
        self.context_bin = None;
        self.drag_media_id = None;
    }

    /// Drops cached GPU textures for removed or invalidated items.
    pub fn clear_textures(&mut self) {
        self.textures.clear();
        self.pending_thumbs.clear();
        self.unavailable_thumbs.clear();
    }

    /// Removes stale textures when a media item is removed or relinked.
    pub fn invalidate_media(&mut self, id: &MediaId) {
        self.textures.remove(id);
        self.pending_thumbs.remove(id);
        self.unavailable_thumbs.remove(id);
    }

    /// Keeps GPU texture cache bounded.
    pub fn prune_textures(&mut self, valid_ids: &HashSet<&MediaId>) {
        self.textures.retain(|id, _| valid_ids.contains(id));
        self.pending_thumbs.retain(|id| valid_ids.contains(id));
        self.unavailable_thumbs.retain(|id| valid_ids.contains(id));
        if self.textures.len() > MAX_UI_TEXTURES {
            let remove_count = self.textures.len() - MAX_UI_TEXTURES;
            let keys: Vec<MediaId> = self.textures.keys().take(remove_count).cloned().collect();
            for key in keys {
                self.textures.remove(&key);
            }
        }
    }
}

/// Draws the Media library panel inside `full_rect` and returns `(action, thumb_requests)`.
pub fn draw_media_panel(
    ui: &mut egui::Ui,
    full_rect: Rect,
    state: &mut MediaPanelState,
    items: &[MediaItem],
    bins: &[MediaBin],
    project_rate: FrameRate,
    tokens: &ThemeTokens,
) -> (MediaPanelAction, Vec<MediaId>) {
    let mut action = MediaPanelAction::None;
    let mut thumb_requests = Vec::new();

    // Ensure active_bin_id still exists (e.g. after undo/remove).
    if let Some(active) = &state.active_bin_id
        && !bins.iter().any(|b| &b.id == active)
    {
        state.active_bin_id = None;
    }

    // Ensure selected_media_id still exists.
    if let Some(sel) = &state.selected_media_id
        && !items.iter().any(|m| &m.id == sel)
    {
        state.selected_media_id = None;
    }

    ui.scope_builder(UiBuilder::new().max_rect(full_rect), |ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);

        // Compact top toolbar (32 px).
        let toolbar_rect = Rect::from_min_size(full_rect.min, Vec2::new(full_rect.width(), 34.0));
        ui.painter()
            .rect_filled(toolbar_rect, CornerRadius::ZERO, tokens.panel_header_bg);
        ui.painter().hline(
            toolbar_rect.x_range(),
            toolbar_rect.bottom(),
            Stroke::new(1.0, tokens.border),
        );

        let inner_toolbar = toolbar_rect.shrink2(Vec2::new(SPACE_1, 4.0));
        ui.scope_builder(UiBuilder::new().max_rect(inner_toolbar), |ui| {
            ui.horizontal_centered(|ui| {
                if icon_action_button(ui, Icon::Plus, "Import media files (Ctrl+I)", tokens, false)
                    .clicked()
                {
                    action = MediaPanelAction::ImportFiles;
                }
                if icon_action_button(ui, Icon::Folder, "Import folder recursively", tokens, false)
                    .clicked()
                {
                    action = MediaPanelAction::ImportFolder;
                }
                if icon_action_button(ui, Icon::BinAdd, "New bin", tokens, state.creating_bin)
                    .clicked()
                {
                    state.creating_bin = !state.creating_bin;
                    state.new_bin_name.clear();
                    state.focus_bin_input = state.creating_bin;
                }

                // Right-aligned view toggle & sort controls.
                let view_and_sort_w = 60.0;
                let search_w = (ui.available_width() - view_and_sort_w).max(52.0);
                let (search_rect, _) =
                    ui.allocate_exact_size(Vec2::new(search_w, 24.0), Sense::hover());
                ui.painter().rect(
                    search_rect,
                    CornerRadius::same(RADIUS_SMALL),
                    tokens.keycap_bg,
                    Stroke::new(1.0, tokens.border),
                    StrokeKind::Inside,
                );
                let search_inner = search_rect.shrink2(Vec2::new(6.0, 2.0));
                ui.scope_builder(
                    UiBuilder::new()
                        .max_rect(search_inner)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    |ui| {
                        let (sr, _) = ui.allocate_exact_size(Vec2::splat(11.0), Sense::hover());
                        paint_icon(ui.painter(), sr, Icon::Search, tokens.text_muted);
                        let clear_w = if state.search.is_empty() { 0.0 } else { 16.0 };
                        let edit = egui::TextEdit::singleline(&mut state.search)
                            .frame(egui::Frame::NONE)
                            .font(egui::FontId::proportional(FONT_SIZE_SMALL))
                            .hint_text(
                                RichText::new("Search")
                                    .size(FONT_SIZE_SMALL)
                                    .color(tokens.text_muted),
                            )
                            .desired_width((ui.available_width() - clear_w).max(16.0));
                        let _ = ui.add(edit);
                        if !state.search.is_empty() {
                            let (cr, cresp) =
                                ui.allocate_exact_size(Vec2::splat(14.0), Sense::click());
                            paint_icon(
                                ui.painter(),
                                cr.shrink(3.0),
                                Icon::Close,
                                if cresp.hovered() {
                                    tokens.text_primary
                                } else {
                                    tokens.text_muted
                                },
                            );
                            if cresp.on_hover_text("Clear search").clicked() {
                                state.search.clear();
                            }
                        }
                    },
                );

                // Sort popup trigger.
                let sort_resp = icon_action_button(
                    ui,
                    Icon::Sort,
                    &format!(
                        "Sort: {} ({})",
                        state.sort_field.display_name(),
                        if state.sort_order == SortOrder::Asc {
                            "ascending"
                        } else {
                            "descending"
                        }
                    ),
                    tokens,
                    state.label_filter.is_some()
                        || state.kind_filter.is_some()
                        || state.offline_only,
                );
                egui::Popup::menu(&sort_resp)
                    .frame(menu_popup_frame(tokens))
                    .show(|ui| {
                        for field in MediaSortField::ALL {
                            let active = state.sort_field == field;
                            let label = if active {
                                format!("• {}", field.display_name())
                            } else {
                                field.display_name().to_owned()
                            };
                            if menu_row_button_enabled(ui, None, &label, None, true, tokens)
                                .clicked()
                            {
                                if state.sort_field == field {
                                    state.sort_order = if state.sort_order == SortOrder::Asc {
                                        SortOrder::Desc
                                    } else {
                                        SortOrder::Asc
                                    };
                                } else {
                                    state.sort_field = field;
                                    state.sort_order = SortOrder::Asc;
                                }
                                ui.close();
                            }
                        }
                        menu_divider(ui, tokens);
                        let order_label = if state.sort_order == SortOrder::Asc {
                            "Order: Ascending"
                        } else {
                            "Order: Descending"
                        };
                        if menu_row_button_enabled(ui, None, order_label, None, true, tokens)
                            .clicked()
                        {
                            state.sort_order = if state.sort_order == SortOrder::Asc {
                                SortOrder::Desc
                            } else {
                                SortOrder::Asc
                            };
                            ui.close();
                        }
                        menu_divider(ui, tokens);
                        let off_label = if state.offline_only {
                            "• Offline only"
                        } else {
                            "Offline only"
                        };
                        if menu_row_button_enabled(
                            ui,
                            Some(Icon::Offline),
                            off_label,
                            None,
                            true,
                            tokens,
                        )
                        .clicked()
                        {
                            state.offline_only = !state.offline_only;
                            ui.close();
                        }
                        if menu_row_button_enabled(
                            ui,
                            Some(Icon::Restore),
                            "Check Offline Status",
                            None,
                            true,
                            tokens,
                        )
                        .clicked()
                        {
                            action = MediaPanelAction::CheckOffline;
                            ui.close();
                        }
                    });

                // List | Grid toggle.
                let view_resp = icon_action_button(
                    ui,
                    if state.view_mode == MediaViewMode::Grid {
                        Icon::ListView
                    } else {
                        Icon::GridView
                    },
                    if state.view_mode == MediaViewMode::Grid {
                        "Switch to list view"
                    } else {
                        "Switch to grid view"
                    },
                    tokens,
                    false,
                );
                if view_resp.clicked() {
                    state.view_mode = if state.view_mode == MediaViewMode::Grid {
                        MediaViewMode::List
                    } else {
                        MediaViewMode::Grid
                    };
                }
            });
        });

        let mut content_top = toolbar_rect.bottom() + 1.0;

        // Import progress strip when running background import.
        if let Some((done, total)) = state.import_progress {
            let strip_rect = Rect::from_min_size(
                Pos2::new(full_rect.left(), content_top),
                Vec2::new(full_rect.width(), 28.0),
            );
            ui.painter()
                .rect_filled(strip_rect, CornerRadius::ZERO, tokens.accent_soft);
            ui.painter().hline(
                strip_rect.x_range(),
                strip_rect.bottom(),
                Stroke::new(1.0, tokens.border),
            );
            let frac = if total > 0 {
                (done as f32 / total as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let inner = strip_rect.shrink2(Vec2::new(SPACE_1, 3.0));
            ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new(format!("Importing {done} / {total}"))
                            .size(FONT_SIZE_SMALL)
                            .color(tokens.text_primary),
                    );
                    let bar_w = (ui.available_width() - 56.0).max(24.0);
                    let (bar_r, _) = ui.allocate_exact_size(Vec2::new(bar_w, 5.0), Sense::hover());
                    ui.painter()
                        .rect_filled(bar_r, CornerRadius::same(3), tokens.control_bg);
                    let fill_r = Rect::from_min_size(
                        bar_r.min,
                        Vec2::new(bar_r.width() * frac, bar_r.height()),
                    );
                    ui.painter()
                        .rect_filled(fill_r, CornerRadius::same(3), tokens.accent);
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Cancel")
                                    .size(FONT_SIZE_SMALL)
                                    .color(tokens.text_secondary),
                            )
                            .frame(false),
                        )
                        .clicked()
                    {
                        action = MediaPanelAction::CancelImport;
                    }
                });
            });
            content_top = strip_rect.bottom() + 1.0;
        }

        // Dismissible import error banner for broken/unreadable files.
        if !state.import_errors.is_empty() {
            let err_h = if state.show_error_details {
                (28.0 + (state.import_errors.len().min(4) as f32) * 16.0 + 8.0).min(110.0)
            } else {
                28.0
            };
            let err_rect = Rect::from_min_size(
                Pos2::new(full_rect.left(), content_top),
                Vec2::new(full_rect.width(), err_h),
            );
            ui.painter().rect_filled(
                err_rect,
                CornerRadius::ZERO,
                tokens.error.gamma_multiply(0.14),
            );
            ui.painter().hline(
                err_rect.x_range(),
                err_rect.bottom(),
                Stroke::new(1.0, tokens.error.gamma_multiply(0.38)),
            );
            let inner = err_rect.shrink2(Vec2::new(SPACE_1, 4.0));
            ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        let (ir, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                        paint_icon(ui.painter(), ir, Icon::Warning, tokens.error);
                        let count = state.import_errors.len();
                        let msg = if count == 1 {
                            "1 file could not be imported".to_owned()
                        } else {
                            format!("{count} files could not be imported")
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(msg).size(FONT_SIZE_SMALL).color(tokens.error),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Click to toggle details")
                            .clicked()
                        {
                            state.show_error_details = !state.show_error_details;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("×")
                                            .size(FONT_SIZE_SMALL)
                                            .color(tokens.text_secondary),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Dismiss")
                                .clicked()
                            {
                                state.import_errors.clear();
                                state.show_error_details = false;
                            }
                        });
                    });
                    if state.show_error_details {
                        for entry in state.import_errors.iter().take(4) {
                            let short_name = std::path::Path::new(&entry.path)
                                .file_name()
                                .map_or(entry.path.as_str(), |n| n.to_str().unwrap_or(&entry.path));
                            ui.label(
                                RichText::new(format!("{short_name}: {}", entry.message))
                                    .size(FONT_SIZE_KEYCAP)
                                    .color(tokens.text_secondary),
                            )
                            .on_hover_text(format!("{}\n{}", entry.path, entry.message));
                        }
                    }
                });
            });
            content_top = err_rect.bottom() + 1.0;
        }

        // Inline New Bin creation strip.
        if state.creating_bin {
            let bin_strip = Rect::from_min_size(
                Pos2::new(full_rect.left(), content_top),
                Vec2::new(full_rect.width(), 32.0),
            );
            ui.painter()
                .rect_filled(bin_strip, CornerRadius::ZERO, tokens.elevated_bg);
            ui.painter().hline(
                bin_strip.x_range(),
                bin_strip.bottom(),
                Stroke::new(1.0, tokens.border),
            );
            let inner = bin_strip.shrink2(Vec2::new(SPACE_1, 4.0));
            ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
                ui.horizontal_centered(|ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut state.new_bin_name)
                            .hint_text("Bin name…")
                            .desired_width((ui.available_width() - 62.0).max(40.0)),
                    );
                    if state.focus_bin_input {
                        resp.request_focus();
                        state.focus_bin_input = false;
                    }
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    let esc = ui.input(|i| i.key_pressed(Key::Escape));
                    if esc {
                        state.creating_bin = false;
                        state.new_bin_name.clear();
                    }
                    let submit = ui
                        .add(
                            egui::Button::new(RichText::new("Add").size(FONT_SIZE_SMALL))
                                .corner_radius(CornerRadius::same(RADIUS_SMALL)),
                        )
                        .clicked()
                        || enter;
                    if submit {
                        let trimmed = state.new_bin_name.trim().to_owned();
                        if !trimmed.is_empty() {
                            action = MediaPanelAction::CreateBin {
                                name: trimmed,
                                parent_id: state.active_bin_id.clone(),
                            };
                        }
                        state.creating_bin = false;
                        state.new_bin_name.clear();
                    }
                });
            });
            content_top = bin_strip.bottom() + 1.0;
        }

        // Breadcrumb bar when inside a bin or filtering by label/offline.
        let show_crumb = state.active_bin_id.is_some()
            || state.label_filter.is_some()
            || state.offline_only
            || state.kind_filter.is_some();
        if show_crumb {
            let crumb_rect = Rect::from_min_size(
                Pos2::new(full_rect.left(), content_top),
                Vec2::new(full_rect.width(), 24.0),
            );
            ui.painter()
                .rect_filled(crumb_rect, CornerRadius::ZERO, tokens.panel_header_bg);
            ui.painter().hline(
                crumb_rect.x_range(),
                crumb_rect.bottom(),
                Stroke::new(1.0, tokens.border.gamma_multiply(0.7)),
            );
            let inner = crumb_rect.shrink2(Vec2::new(SPACE_1, 2.0));
            ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
                ui.horizontal_centered(|ui| {
                    if state.active_bin_id.is_some()
                        && ui
                            .add(
                                egui::Button::new(
                                    RichText::new("All Media")
                                        .size(FONT_SIZE_KEYCAP)
                                        .color(tokens.accent),
                                )
                                .frame(false),
                            )
                            .clicked()
                    {
                        state.active_bin_id = None;
                    }
                    if let Some(active) = &state.active_bin_id
                        && let Some(bin) = bins.iter().find(|b| &b.id == active)
                    {
                        ui.label(
                            RichText::new(format!("/ {}", bin.name))
                                .size(FONT_SIZE_KEYCAP)
                                .color(tokens.text_primary),
                        );
                    }
                    if state.offline_only {
                        ui.label(
                            RichText::new("• Offline")
                                .size(FONT_SIZE_KEYCAP)
                                .color(tokens.error),
                        );
                    }
                    if let Some(lbl) = state.label_filter {
                        ui.label(
                            RichText::new(format!("• {}", lbl.display_name()))
                                .size(FONT_SIZE_KEYCAP)
                                .color(tokens.text_secondary),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if (state.offline_only
                            || state.label_filter.is_some()
                            || state.kind_filter.is_some())
                            && ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Clear")
                                            .size(FONT_SIZE_KEYCAP)
                                            .color(tokens.accent),
                                    )
                                    .frame(false),
                                )
                                .clicked()
                        {
                            state.offline_only = false;
                            state.label_filter = None;
                            state.kind_filter = None;
                        }
                    });
                });
            });
            content_top = crumb_rect.bottom() + 1.0;
        }

        let body_rect = Rect::from_min_max(Pos2::new(full_rect.left(), content_top), full_rect.max);

        // Filter child bins at current level.
        let child_bins: Vec<&MediaBin> = if state.search.trim().is_empty() && !state.offline_only {
            bins.iter()
                .filter(|b| b.parent_id == state.active_bin_id)
                .collect()
        } else {
            Vec::new()
        };

        let query = MediaQuery {
            bin_id: state.active_bin_id.clone(),
            include_subbins: false,
            search: state.search.clone(),
            label: state.label_filter,
            kind: state.kind_filter,
            offline_only: state.offline_only,
            sort_by: state.sort_field,
            sort_order: state.sort_order,
        };
        let filtered_items = filter_and_sort_media(items, bins, &query);

        // Empty state when library has zero items and zero bins at this level.
        if items.is_empty() && bins.is_empty() {
            draw_empty_library(ui, body_rect, tokens, &mut action);
        } else if filtered_items.is_empty() && child_bins.is_empty() {
            draw_no_matches(ui, body_rect, tokens);
        } else {
            let inner_body = body_rect.shrink2(Vec2::new(SPACE_1, SPACE_1));
            ui.scope_builder(UiBuilder::new().max_rect(inner_body), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("media_library_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // Draw bins first.
                        for bin in &child_bins {
                            draw_bin_row(ui, bin, state, tokens, &mut action);
                        }
                        if !child_bins.is_empty() && !filtered_items.is_empty() {
                            ui.add_space(SPACE_0_5);
                        }

                        match state.view_mode {
                            MediaViewMode::List => {
                                for item in &filtered_items {
                                    draw_media_list_row(
                                        ui,
                                        item,
                                        bins,
                                        project_rate,
                                        state,
                                        tokens,
                                        &mut action,
                                        &mut thumb_requests,
                                    );
                                }
                            }
                            MediaViewMode::Grid => {
                                draw_media_grid(
                                    ui,
                                    &filtered_items,
                                    bins,
                                    project_rate,
                                    state,
                                    tokens,
                                    &mut action,
                                    &mut thumb_requests,
                                );
                            }
                        }
                    });
            });
        }

        // Subtle label filter strip at bottom if items exist.
        if state.drop_hovered {
            let drop_rect = body_rect.shrink(4.0);
            ui.painter().rect(
                drop_rect,
                CornerRadius::same(RADIUS_MEDIUM),
                tokens.accent_soft.gamma_multiply(0.85),
                Stroke::new(2.0, tokens.accent),
                StrokeKind::Inside,
            );
            ui.painter().text(
                drop_rect.center(),
                egui::Align2::CENTER_CENTER,
                "Drop files or folders to import",
                egui::FontId::proportional(FONT_SIZE_BODY),
                tokens.text_primary,
            );
        }
    });

    (action, thumb_requests)
}

fn draw_empty_library(
    ui: &mut egui::Ui,
    rect: Rect,
    tokens: &ThemeTokens,
    action: &mut MediaPanelAction,
) {
    let w = (rect.width() - SPACE_2 * 2.0).clamp(120.0, 260.0);
    let block_h = 132.0;
    let top_pad = ((rect.height() - block_h) * 0.5).max(8.0);
    let content_rect = Rect::from_center_size(
        rect.center(),
        Vec2::new(w, (rect.height() - 12.0).max(60.0)),
    );
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(content_rect)
            .layout(egui::Layout::top_down(egui::Align::Center)),
        |ui| {
            ui.add_space(top_pad);
            let (ir, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
            paint_icon(
                ui.painter(),
                ir,
                Icon::Media,
                tokens.text_muted.gamma_multiply(0.5),
            );
            ui.add_space(SPACE_0_5);
            ui.label(
                RichText::new("No media yet")
                    .size(FONT_SIZE_BODY)
                    .strong()
                    .color(tokens.text_secondary),
            );
            ui.add_space(2.0);
            ui.label(
                RichText::new("Drop files or folders here, or import below.")
                    .size(FONT_SIZE_SMALL)
                    .color(tokens.text_muted),
            );
            ui.add_space(SPACE_1_5);
            ui.horizontal(|ui| {
                let total_w = 152.0;
                let pad = ((ui.available_width() - total_w) * 0.5).max(0.0);
                ui.add_space(pad);
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Import Media")
                                .size(FONT_SIZE_SMALL)
                                .color(crate::theme::contrast_text_on(tokens.accent)),
                        )
                        .fill(tokens.accent)
                        .corner_radius(CornerRadius::same(RADIUS_SMALL))
                        .min_size(Vec2::new(92.0, 26.0)),
                    )
                    .clicked()
                {
                    *action = MediaPanelAction::ImportFiles;
                }
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Folder")
                                .size(FONT_SIZE_SMALL)
                                .color(tokens.text_primary),
                        )
                        .fill(tokens.control_bg)
                        .stroke(Stroke::new(1.0, tokens.border))
                        .corner_radius(CornerRadius::same(RADIUS_SMALL))
                        .min_size(Vec2::new(56.0, 26.0)),
                    )
                    .clicked()
                {
                    *action = MediaPanelAction::ImportFolder;
                }
            });
        },
    );
}

fn draw_no_matches(ui: &mut egui::Ui, rect: Rect, tokens: &ThemeTokens) {
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "No matching media",
        egui::FontId::proportional(FONT_SIZE_SMALL),
        tokens.text_muted,
    );
}

fn draw_bin_row(
    ui: &mut egui::Ui,
    bin: &MediaBin,
    state: &mut MediaPanelState,
    tokens: &ThemeTokens,
    action: &mut MediaPanelAction,
) {
    let row_h = 28.0;
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, row_h), Sense::click());
    let bg = if resp.hovered() {
        tokens.control_bg
    } else {
        tokens.elevated_bg.gamma_multiply(0.5)
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(RADIUS_SMALL),
        bg,
        Stroke::new(1.0, tokens.border.gamma_multiply(0.6)),
        StrokeKind::Inside,
    );

    if let Some((r, g, b)) = bin.label.rgb() {
        let dot_c = Color32::from_rgb(r, g, b);
        ui.painter()
            .circle_filled(Pos2::new(rect.left() + 8.0, rect.center().y), 3.0, dot_c);
    }

    let icon_x = if bin.label == MediaLabel::None {
        rect.left() + 8.0
    } else {
        rect.left() + 16.0
    };
    let icon_r =
        Rect::from_center_size(Pos2::new(icon_x + 6.0, rect.center().y), Vec2::splat(13.0));
    paint_icon(ui.painter(), icon_r, Icon::Folder, tokens.accent);

    if let Some((ren_id, buf)) = state.renaming_bin.as_mut()
        && ren_id == &bin.id
    {
        let mut finish: Option<Option<String>> = None;
        let edit_r = Rect::from_min_max(
            Pos2::new(icon_r.right() + 6.0, rect.top() + 3.0),
            Pos2::new(rect.right() - 6.0, rect.bottom() - 3.0),
        );
        ui.scope_builder(UiBuilder::new().max_rect(edit_r), |ui| {
            let te = ui.add(egui::TextEdit::singleline(buf).desired_width(edit_r.width()));
            if state.focus_rename_input {
                te.request_focus();
                state.focus_rename_input = false;
            }
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                finish = Some(None);
            } else if te.lost_focus() || ui.input(|i| i.key_pressed(Key::Enter)) {
                finish = Some(Some(buf.trim().to_owned()));
            }
        });
        if let Some(outcome) = finish {
            let target = bin.id.clone();
            state.renaming_bin = None;
            if let Some(next_name) = outcome
                && !next_name.is_empty()
                && next_name != bin.name
            {
                *action = MediaPanelAction::RenameBin {
                    bin_id: target,
                    name: next_name,
                };
            }
        }
        return;
    }

    ui.painter().text(
        Pos2::new(icon_r.right() + 6.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        &bin.name,
        egui::FontId::proportional(FONT_SIZE_SMALL),
        tokens.text_primary,
    );

    if resp.double_clicked() || resp.clicked() {
        state.active_bin_id = Some(bin.id.clone());
    }

    if resp.secondary_clicked() {
        state.context_bin = Some(bin.id.clone());
    }

    resp.context_menu(|ui| {
        if menu_row_button_enabled(ui, Some(Icon::Folder), "Open Bin", None, true, tokens).clicked()
        {
            state.active_bin_id = Some(bin.id.clone());
            ui.close();
        }
        if menu_row_button_enabled(ui, None, "Rename Bin", None, true, tokens).clicked() {
            state.renaming_bin = Some((bin.id.clone(), bin.name.clone()));
            state.focus_rename_input = true;
            ui.close();
        }
        menu_divider(ui, tokens);
        for lbl in MediaLabel::ALL {
            if menu_row_button_enabled(
                ui,
                None,
                &format!("Label: {}", lbl.display_name()),
                None,
                true,
                tokens,
            )
            .clicked()
            {
                *action = MediaPanelAction::SetBinLabel {
                    bin_id: bin.id.clone(),
                    label: lbl,
                };
                ui.close();
            }
        }
        menu_divider(ui, tokens);
        if menu_row_button_enabled(ui, Some(Icon::Trash), "Remove Bin", None, true, tokens)
            .clicked()
        {
            *action = MediaPanelAction::RemoveBin {
                bin_id: bin.id.clone(),
            };
            ui.close();
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn draw_media_list_row(
    ui: &mut egui::Ui,
    item: &MediaItem,
    bins: &[MediaBin],
    project_rate: FrameRate,
    state: &mut MediaPanelState,
    tokens: &ThemeTokens,
    action: &mut MediaPanelAction,
    thumb_requests: &mut Vec<MediaId>,
) {
    let row_h = 34.0;
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, row_h), Sense::click_and_drag());
    let selected = state.selected_media_id.as_ref() == Some(&item.id);
    if ui.is_rect_visible(rect) {
        request_thumb_if_needed(item, state, thumb_requests);
    }

    let bg = if selected {
        tokens.accent_soft
    } else if resp.hovered() {
        tokens.control_bg.gamma_multiply(0.6)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(RADIUS_SMALL), bg);
    if selected {
        let bar = Rect::from_min_size(
            Pos2::new(rect.left(), rect.top() + 5.0),
            Vec2::new(3.0, row_h - 10.0),
        );
        ui.painter()
            .rect_filled(bar, CornerRadius::same(2), tokens.accent);
    }

    // Mini thumbnail (44 x 25).
    let thumb_rect = Rect::from_center_size(
        Pos2::new(rect.left() + 28.0, rect.center().y),
        Vec2::new(42.0, 24.0),
    );
    paint_thumb_box(
        ui.painter(),
        thumb_rect,
        item,
        state.textures.get(&item.id),
        tokens,
    );

    // Label dot.
    let mut text_x = thumb_rect.right() + 8.0;
    if let Some((r, g, b)) = item.label.rgb() {
        ui.painter().circle_filled(
            Pos2::new(text_x + 3.0, rect.center().y),
            3.0,
            Color32::from_rgb(r, g, b),
        );
        text_x += 11.0;
    }

    let right_text = if item.kind == MediaKind::ImageSequence
        && let Some(count) = item.metadata.sequence_frame_count
        && item.metadata.duration.raw()
            < kiri_engine::Tick::from_seconds_i64(1).map_or(0, |t| t.raw())
    {
        format!("{count}f")
    } else {
        format_duration_short(item.metadata.duration, project_rate)
    };
    let badge_w = if item.offline {
        50.0
    } else if item.metadata.is_vfr || item.kind == MediaKind::ImageSequence {
        32.0
    } else {
        0.0
    };
    let right_reserve = 56.0 + badge_w;
    let name_max_w = (rect.right() - text_x - right_reserve).max(20.0);

    let mut job = egui::text::LayoutJob::simple(
        item.name.clone(),
        egui::FontId::proportional(FONT_SIZE_SMALL),
        if item.offline {
            tokens.error
        } else {
            tokens.text_primary
        },
        name_max_w,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(name_max_w);
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(
        Pos2::new(text_x, rect.center().y - galley.size().y * 0.5),
        galley,
        tokens.text_primary,
    );

    if item.offline {
        paint_pill_badge(
            ui.painter(),
            Pos2::new(rect.right() - 56.0 - 44.0, rect.center().y),
            "OFF",
            tokens.error,
        );
    } else if item.metadata.is_vfr {
        paint_pill_badge(
            ui.painter(),
            Pos2::new(rect.right() - 56.0 - 28.0, rect.center().y),
            "VFR",
            tokens.accent,
        );
    } else if item.kind == MediaKind::ImageSequence {
        paint_pill_badge(
            ui.painter(),
            Pos2::new(rect.right() - 56.0 - 28.0, rect.center().y),
            "SEQ",
            tokens.text_secondary,
        );
    }

    ui.painter().text(
        Pos2::new(rect.right() - 6.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        right_text,
        egui::FontId::monospace(FONT_SIZE_KEYCAP),
        tokens.text_muted,
    );

    handle_media_item_interactions(resp, item, bins, state, tokens, action);
}

#[allow(clippy::too_many_arguments)]
fn draw_media_grid(
    ui: &mut egui::Ui,
    items: &[&MediaItem],
    bins: &[MediaBin],
    project_rate: FrameRate,
    state: &mut MediaPanelState,
    tokens: &ThemeTokens,
    action: &mut MediaPanelAction,
    thumb_requests: &mut Vec<MediaId>,
) {
    let avail_w = ui.available_width().max(100.0);
    let gap = 6.0;
    let cols = ((avail_w + gap) / 118.0).floor().clamp(1.0, 6.0) as usize;
    let card_w = ((avail_w - gap * (cols.saturating_sub(1) as f32)) / cols as f32).max(84.0);
    let thumb_h = (card_w * 9.0 / 16.0).round().max(48.0);
    let card_h = thumb_h + 26.0;

    for row in items.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for item in row {
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click_and_drag());
                let selected = state.selected_media_id.as_ref() == Some(&item.id);
                if ui.is_rect_visible(rect) {
                    request_thumb_if_needed(item, state, thumb_requests);
                }

                let border_color = if selected {
                    tokens.accent
                } else if resp.hovered() {
                    tokens.border_strong
                } else {
                    tokens.border
                };
                ui.painter().rect(
                    rect,
                    CornerRadius::same(RADIUS_SMALL),
                    if selected {
                        tokens.accent_soft
                    } else {
                        tokens.elevated_bg
                    },
                    Stroke::new(if selected { 1.5 } else { 1.0 }, border_color),
                    StrokeKind::Inside,
                );

                let thumb_rect = Rect::from_min_size(
                    Pos2::new(rect.left() + 1.0, rect.top() + 1.0),
                    Vec2::new(rect.width() - 2.0, thumb_h - 1.0),
                );
                paint_thumb_box(
                    ui.painter(),
                    thumb_rect,
                    item,
                    state.textures.get(&item.id),
                    tokens,
                );

                if let Some((r, g, b)) = item.label.rgb() {
                    let stripe = Rect::from_min_size(
                        Pos2::new(thumb_rect.left(), thumb_rect.bottom() - 3.0),
                        Vec2::new(thumb_rect.width(), 3.0),
                    );
                    ui.painter().rect_filled(
                        stripe,
                        CornerRadius::ZERO,
                        Color32::from_rgb(r, g, b),
                    );
                }

                // Corner badges.
                if item.offline {
                    paint_pill_badge(
                        ui.painter(),
                        Pos2::new(thumb_rect.left() + 4.0, thumb_rect.top() + 10.0),
                        "OFFLINE",
                        tokens.error,
                    );
                } else if item.metadata.is_vfr {
                    paint_pill_badge(
                        ui.painter(),
                        Pos2::new(thumb_rect.left() + 4.0, thumb_rect.top() + 10.0),
                        "VFR",
                        tokens.accent,
                    );
                } else if item.kind == MediaKind::ImageSequence {
                    paint_pill_badge(
                        ui.painter(),
                        Pos2::new(thumb_rect.left() + 4.0, thumb_rect.top() + 10.0),
                        "SEQ",
                        tokens.text_secondary,
                    );
                }

                let dur_text = if item.kind == MediaKind::ImageSequence
                    && let Some(count) = item.metadata.sequence_frame_count
                    && item.metadata.duration.raw()
                        < kiri_engine::Tick::from_seconds_i64(1).map_or(0, |t| t.raw())
                {
                    format!("{count}f")
                } else {
                    format_duration_short(item.metadata.duration, project_rate)
                };
                if !dur_text.is_empty() && item.kind != MediaKind::Image {
                    let pill_w = (dur_text.len() as f32 * 6.2 + 8.0).max(30.0);
                    let dr = Rect::from_min_max(
                        Pos2::new(
                            thumb_rect.right() - pill_w - 3.0,
                            thumb_rect.bottom() - 18.0,
                        ),
                        Pos2::new(thumb_rect.right() - 3.0, thumb_rect.bottom() - 4.0),
                    );
                    ui.painter().rect_filled(
                        dr,
                        CornerRadius::same(2),
                        Color32::from_black_alpha(180),
                    );
                    ui.painter().text(
                        dr.center(),
                        egui::Align2::CENTER_CENTER,
                        dur_text,
                        egui::FontId::monospace(9.5),
                        Color32::WHITE,
                    );
                }

                let name_max_w = (rect.width() - 10.0).max(20.0);
                let mut job = egui::text::LayoutJob::simple(
                    item.name.clone(),
                    egui::FontId::proportional(FONT_SIZE_KEYCAP),
                    if item.offline {
                        tokens.error
                    } else {
                        tokens.text_primary
                    },
                    name_max_w,
                );
                job.wrap = egui::text::TextWrapping::truncate_at_width(name_max_w);
                let galley = ui.painter().layout_job(job);
                ui.painter().galley(
                    Pos2::new(
                        rect.left() + 5.0,
                        thumb_rect.bottom() + (26.0 - galley.size().y) * 0.5,
                    ),
                    galley,
                    tokens.text_primary,
                );

                handle_media_item_interactions(resp, item, bins, state, tokens, action);
            }
        });
        ui.add_space(gap);
    }
}

fn handle_media_item_interactions(
    resp: egui::Response,
    item: &MediaItem,
    bins: &[MediaBin],
    state: &mut MediaPanelState,
    tokens: &ThemeTokens,
    action: &mut MediaPanelAction,
) {
    let tooltip = if item.offline {
        format!("OFFLINE — {}\n{}", item.name, item.path)
    } else if item.metadata.is_vfr {
        format!(
            "{}\nVFR: {}\n{}",
            item.name,
            item.metadata
                .vfr_reason
                .as_deref()
                .unwrap_or("variable frame rate"),
            item.path
        )
    } else {
        format!("{}\n{}", item.name, item.path)
    };
    let resp = resp.on_hover_text(tooltip);

    if resp.clicked() {
        state.selected_media_id = Some(item.id.clone());
    }
    if resp.double_clicked() {
        state.selected_media_id = Some(item.id.clone());
        *action = MediaPanelAction::FocusInspector;
    }
    if resp.drag_started() {
        state.drag_media_id = Some(item.id.clone());
    }
    if resp.secondary_clicked() {
        state.selected_media_id = Some(item.id.clone());
        state.context_media = Some(item.id.clone());
    }

    resp.context_menu(|ui| {
        if menu_row_button_enabled(
            ui,
            Some(Icon::Inspector),
            "Show Properties",
            None,
            true,
            tokens,
        )
        .clicked()
        {
            state.selected_media_id = Some(item.id.clone());
            *action = MediaPanelAction::FocusInspector;
            ui.close();
        }
        if menu_row_button_enabled(ui, Some(Icon::Folder), "Relink…", None, true, tokens).clicked()
        {
            *action = MediaPanelAction::RelinkMedia {
                media_id: item.id.clone(),
            };
            ui.close();
        }
        if menu_row_button_enabled(
            ui,
            Some(Icon::Restore),
            "Check Offline Status",
            None,
            true,
            tokens,
        )
        .clicked()
        {
            *action = MediaPanelAction::CheckOffline;
            ui.close();
        }
        menu_divider(ui, tokens);
        for lbl in MediaLabel::ALL {
            let prefix = if item.label == lbl { "• " } else { "" };
            if menu_row_button_enabled(
                ui,
                None,
                &format!("{prefix}Label: {}", lbl.display_name()),
                None,
                true,
                tokens,
            )
            .clicked()
            {
                *action = MediaPanelAction::SetMediaLabel {
                    media_ids: vec![item.id.clone()],
                    label: lbl,
                };
                ui.close();
            }
        }
        if !bins.is_empty() {
            menu_divider(ui, tokens);
            if item.bin_id.is_some()
                && menu_row_button_enabled(ui, None, "Move to Root", None, true, tokens).clicked()
            {
                *action = MediaPanelAction::MoveMedia {
                    media_ids: vec![item.id.clone()],
                    bin_id: None,
                };
                ui.close();
            }
            for bin in bins {
                if item.bin_id.as_ref() != Some(&bin.id)
                    && menu_row_button_enabled(
                        ui,
                        Some(Icon::Folder),
                        &format!("Move to {}", bin.name),
                        None,
                        true,
                        tokens,
                    )
                    .clicked()
                {
                    *action = MediaPanelAction::MoveMedia {
                        media_ids: vec![item.id.clone()],
                        bin_id: Some(bin.id.clone()),
                    };
                    ui.close();
                }
            }
        }
        menu_divider(ui, tokens);
        if menu_row_button_enabled(ui, Some(Icon::Trash), "Remove", None, true, tokens).clicked() {
            *action = MediaPanelAction::RemoveMedia {
                media_ids: vec![item.id.clone()],
            };
            ui.close();
        }
    });
}

fn paint_thumb_box(
    painter: &egui::Painter,
    rect: Rect,
    item: &MediaItem,
    texture: Option<&TextureHandle>,
    tokens: &ThemeTokens,
) {
    painter.rect_filled(rect, CornerRadius::same(2), tokens.viewer_bg);
    if item.offline {
        let ir = Rect::from_center_size(rect.center(), Vec2::splat(rect.height().min(20.0) * 0.72));
        paint_icon(
            painter,
            ir,
            Icon::Offline,
            tokens.error.gamma_multiply(0.85),
        );
        return;
    }
    if let Some(tex) = texture {
        let tex_size = tex.resolution_vec2();
        if tex_size.x > 0.0 && tex_size.y > 0.0 {
            let aspect = tex_size.x / tex_size.y;
            let (dw, dh) = if rect.width() / rect.height() > aspect {
                (rect.height() * aspect, rect.height())
            } else {
                (rect.width(), rect.width() / aspect)
            };
            let fit = Rect::from_center_size(rect.center(), Vec2::new(dw, dh));
            painter.image(
                tex.id(),
                fit,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
            return;
        }
    }
    let icon = match item.kind {
        MediaKind::Video => Icon::Viewer,
        MediaKind::Audio => Icon::Audio,
        MediaKind::Image => Icon::ImageFile,
        MediaKind::ImageSequence => Icon::Sequence,
    };
    let ir = Rect::from_center_size(rect.center(), Vec2::splat(rect.height().min(22.0) * 0.7));
    paint_icon(painter, ir, icon, tokens.text_muted.gamma_multiply(0.75));
}

fn paint_pill_badge(painter: &egui::Painter, left_center: Pos2, text: &str, color: Color32) {
    let w = (text.len() as f32 * 5.8 + 8.0).max(24.0);
    let r = Rect::from_min_size(
        Pos2::new(left_center.x, left_center.y - 7.0),
        Vec2::new(w, 14.0),
    );
    painter.rect_filled(r, CornerRadius::same(3), Color32::from_black_alpha(190));
    painter.text(
        r.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::monospace(8.5),
        color,
    );
}

fn request_thumb_if_needed(
    item: &MediaItem,
    state: &mut MediaPanelState,
    thumb_requests: &mut Vec<MediaId>,
) {
    if item.offline
        || item.kind == MediaKind::Audio
        || state.textures.contains_key(&item.id)
        || state.pending_thumbs.contains(&item.id)
        || state.unavailable_thumbs.contains(&item.id)
    {
        return;
    }
    state.pending_thumbs.insert(item.id.clone());
    thumb_requests.push(item.id.clone());
}

fn icon_action_button(
    ui: &mut egui::Ui,
    icon: Icon,
    tooltip: &str,
    tokens: &ThemeTokens,
    active: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
    let bg = if active {
        tokens.accent_soft
    } else if resp.hovered() {
        tokens.control_bg
    } else {
        Color32::TRANSPARENT
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(RADIUS_SMALL), bg);
    let icon_color = if active {
        tokens.accent
    } else if resp.hovered() {
        tokens.text_primary
    } else {
        tokens.text_secondary
    };
    paint_icon(ui.painter(), rect.shrink(5.0), icon, icon_color);
    resp.on_hover_text(tooltip)
}

/// Formats a duration tick cleanly as `MM:SS` or `HH:MM:SS`.
#[must_use]
pub fn format_duration_short(duration: Tick, rate: FrameRate) -> String {
    if duration.raw() <= 0 {
        return String::new();
    }
    let Ok(tc) = duration.to_timecode(rate) else {
        return String::new();
    };
    // tc is HH:MM:SS:FF
    if tc.starts_with("00:") && tc.len() == 11 {
        tc[3..8].to_owned()
    } else if tc.len() == 11 {
        tc[0..8].to_owned()
    } else {
        tc
    }
}
