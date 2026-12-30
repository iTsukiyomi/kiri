//! Media library panel with import controls, bins, colour labels, search, sort,
//! list/grid views, lazy background thumbnails, offline indicators, and drag-and-drop.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use egui::{
    Area, Color32, CornerRadius, Id, Key, Order, Pos2, Rect, RichText, Sense, Stroke, StrokeKind,
    TextureHandle, UiBuilder, Vec2,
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

/// Hover duration over a bin folder while dragging before it opens automatically.
pub const BIN_SPRING_LOAD_SECS: f32 = 1.0;

/// Operation stored inside the in-app Media clipboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaClipboardMode {
    Copy,
    Cut,
}

/// In-app clipboard holding Media items staged by Copy (`Ctrl+C`) or Cut (`Ctrl+X`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaClipboard {
    pub mode: MediaClipboardMode,
    pub media_ids: Vec<MediaId>,
}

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
    CopyMedia {
        media_ids: Vec<MediaId>,
        bin_id: Option<BinId>,
    },
    PasteMedia {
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
    /// Primary (active) selected item used by Inspector and instant Viewer preview.
    pub selected_media_id: Option<MediaId>,
    /// All currently selected items (always includes `selected_media_id` when non-empty).
    pub selected_media_ids: HashSet<MediaId>,
    /// Anchor item used as the starting point for `Shift+Click` range selection.
    selection_anchor: Option<MediaId>,
    /// Ordered IDs currently visible in the panel (used by `Ctrl+A` / `Ctrl+C` / `Ctrl+X`).
    pub visible_media_ids: Vec<MediaId>,
    /// In-app clipboard for Copy / Cut / Paste across bins.
    pub clipboard: Option<MediaClipboard>,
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
    dragging_media_ids: Vec<MediaId>,
    /// Tracks drag-hover target for 1s spring-load navigation (`None` = All Media root).
    drag_hover_target: Option<(Option<BinId>, Instant)>,
    marquee_start: Option<Pos2>,
    marquee_additive: bool,
    marquee_base: HashSet<MediaId>,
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
            selected_media_ids: HashSet::new(),
            selection_anchor: None,
            visible_media_ids: Vec::new(),
            clipboard: None,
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
            dragging_media_ids: Vec::new(),
            drag_hover_target: None,
            marquee_start: None,
            marquee_additive: false,
            marquee_base: HashSet::new(),
        }
    }
}

impl MediaPanelState {
    /// Clears project-specific selections and GPU thumbnail textures (on project close/open).
    pub fn reset_for_project(&mut self) {
        self.active_bin_id = None;
        self.clear_selection();
        self.visible_media_ids.clear();
        self.clipboard = None;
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
        self.dragging_media_ids.clear();
        self.drag_hover_target = None;
        self.marquee_start = None;
        self.marquee_additive = false;
        self.marquee_base.clear();
    }

    /// Returns whether `id` is currently part of the Media selection.
    #[must_use]
    pub fn is_selected(&self, id: &MediaId) -> bool {
        self.selected_media_ids.contains(id) || self.selected_media_id.as_ref() == Some(id)
    }

    /// Returns whether `id` is currently staged in a Cut clipboard operation.
    #[must_use]
    pub fn is_cut(&self, id: &MediaId) -> bool {
        self.clipboard
            .as_ref()
            .is_some_and(|c| c.mode == MediaClipboardMode::Cut && c.media_ids.contains(id))
    }

    /// Selects a single item exclusively and makes it the Shift-click anchor.
    pub fn select_only(&mut self, id: MediaId) {
        self.selected_media_ids.clear();
        self.selected_media_ids.insert(id.clone());
        self.selected_media_id = Some(id.clone());
        self.selection_anchor = Some(id);
    }

    /// Clears all selected items and the Shift-click anchor.
    pub fn clear_selection(&mut self) {
        self.selected_media_ids.clear();
        self.selected_media_id = None;
        self.selection_anchor = None;
    }

    /// Toggles `id` inside the current multi-selection (`Ctrl+Click`).
    pub fn toggle_select(&mut self, id: &MediaId) {
        if self.selected_media_ids.contains(id) {
            self.selected_media_ids.remove(id);
            if self.selected_media_id.as_ref() == Some(id) {
                self.selected_media_id = self
                    .visible_media_ids
                    .iter()
                    .find(|v| self.selected_media_ids.contains(*v))
                    .cloned()
                    .or_else(|| self.selected_media_ids.iter().next().cloned());
            }
        } else {
            self.selected_media_ids.insert(id.clone());
            self.selected_media_id = Some(id.clone());
            self.selection_anchor = Some(id.clone());
        }
    }

    /// Selects a contiguous range between the current anchor and `target` (`Shift+Click`).
    pub fn select_range(&mut self, ordered_ids: &[MediaId], target: &MediaId, additive: bool) {
        let anchor_id = self
            .selection_anchor
            .as_ref()
            .or(self.selected_media_id.as_ref());
        let anchor_idx = anchor_id.and_then(|a| ordered_ids.iter().position(|id| id == a));
        let target_idx = ordered_ids.iter().position(|id| id == target);

        match (anchor_idx, target_idx) {
            (Some(a), Some(b)) => {
                if !additive {
                    self.selected_media_ids.clear();
                }
                let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                for id in &ordered_ids[lo..=hi] {
                    self.selected_media_ids.insert(id.clone());
                }
                self.selected_media_id = Some(target.clone());
            }
            _ => {
                if additive {
                    self.selected_media_ids.insert(target.clone());
                    self.selected_media_id = Some(target.clone());
                    self.selection_anchor = Some(target.clone());
                } else {
                    self.select_only(target.clone());
                }
            }
        }
    }

    /// Selects every item currently visible in the Media panel (`Ctrl+A`).
    pub fn select_all_visible(&mut self, ordered_ids: &[MediaId]) {
        self.selected_media_ids = ordered_ids.iter().cloned().collect();
        if let Some(first) = ordered_ids.first() {
            if !self
                .selected_media_id
                .as_ref()
                .is_some_and(|id| self.selected_media_ids.contains(id))
            {
                self.selected_media_id = Some(first.clone());
            }
            if self.selection_anchor.is_none() {
                self.selection_anchor = Some(first.clone());
            }
        } else {
            self.selected_media_id = None;
            self.selection_anchor = None;
        }
    }

    /// Returns selected IDs ordered by `ordered_ids` (falling back to any extra selected IDs).
    #[must_use]
    pub fn selected_ids_ordered(&self, ordered_ids: &[MediaId]) -> Vec<MediaId> {
        let mut out: Vec<MediaId> = ordered_ids
            .iter()
            .filter(|id| self.selected_media_ids.contains(*id))
            .cloned()
            .collect();
        if out.is_empty()
            && let Some(primary) = &self.selected_media_id
        {
            out.push(primary.clone());
        }
        out
    }

    /// Returns all selected IDs when `fallback` is already selected, else just `[fallback]`.
    #[must_use]
    pub fn selected_ids_or(&self, fallback: &MediaId, ordered_ids: &[MediaId]) -> Vec<MediaId> {
        if self.selected_media_ids.contains(fallback) && self.selected_media_ids.len() > 1 {
            let ordered = self.selected_ids_ordered(ordered_ids);
            if !ordered.is_empty() {
                return ordered;
            }
        }
        vec![fallback.clone()]
    }

    /// Stages the current selection into the clipboard with `mode`. Returns `true` if non-empty.
    pub fn stage_clipboard(&mut self, mode: MediaClipboardMode) -> bool {
        let ids = self.selected_ids_ordered(&self.visible_media_ids);
        if ids.is_empty() {
            return false;
        }
        self.clipboard = Some(MediaClipboard {
            mode,
            media_ids: ids,
        });
        true
    }

    /// Removes IDs from selection/anchor/clipboard that no longer exist in `items`.
    pub fn prune_against_items(&mut self, items: &[MediaItem]) {
        let valid: HashSet<&MediaId> = items.iter().map(|m| &m.id).collect();
        self.selected_media_ids.retain(|id| valid.contains(id));
        if let Some(sel) = &self.selected_media_id
            && !valid.contains(sel)
        {
            self.selected_media_id = self.selected_media_ids.iter().next().cloned();
        } else if let Some(sel) = &self.selected_media_id
            && !self.selected_media_ids.contains(sel)
        {
            self.selected_media_ids.insert(sel.clone());
        }
        if let Some(anchor) = &self.selection_anchor
            && !valid.contains(anchor)
        {
            self.selection_anchor = self.selected_media_id.clone();
        }
        if let Some(clip) = &mut self.clipboard {
            clip.media_ids.retain(|id| valid.contains(id));
            if clip.media_ids.is_empty() {
                self.clipboard = None;
            }
        }
        self.dragging_media_ids.retain(|id| valid.contains(id));
    }

    /// Returns whether any items are currently selected.
    #[must_use]
    pub fn has_selection(&self) -> bool {
        !self.selected_media_ids.is_empty() || self.selected_media_id.is_some()
    }

    /// Returns whether the clipboard currently holds items to paste.
    #[must_use]
    pub fn has_clipboard(&self) -> bool {
        self.clipboard
            .as_ref()
            .is_some_and(|c| !c.media_ids.is_empty())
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

/// Computes the marquee (rubber-band) selection set for items intersecting `marquee`.
#[must_use]
pub fn compute_marquee_selection(
    base: &HashSet<MediaId>,
    item_rects: &[(MediaId, Rect)],
    marquee: Rect,
    additive: bool,
) -> HashSet<MediaId> {
    let mut next = if additive {
        base.clone()
    } else {
        HashSet::new()
    };
    for (id, rect) in item_rects {
        if rect.intersects(marquee) {
            next.insert(id.clone());
        }
    }
    next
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

    // Prune selection, anchor, clipboard, and drag list against live project items.
    state.prune_against_items(items);

    // Escape cancels an active internal drag cleanly.
    if !state.dragging_media_ids.is_empty() && ui.input(|i| i.key_pressed(Key::Escape)) {
        state.dragging_media_ids.clear();
        state.drag_hover_target = None;
    }

    let pointer_pos = ui.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()));
    let pointer_down = ui.input(|i| i.pointer.any_down());
    let mut dropped_on_target = false;
    let mut hovered_nav_target_this_frame = false;

    // Precompute filtered/sorted items so breadcrumb, shortcuts, and click handlers share exact order.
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
    let ordered_ids: Vec<MediaId> = filtered_items.iter().map(|m| m.id.clone()).collect();
    state.visible_media_ids = ordered_ids.clone();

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

        // Breadcrumb bar when inside a bin, filtering, multi-selecting, or holding clipboard items.
        let show_crumb = state.active_bin_id.is_some()
            || state.label_filter.is_some()
            || state.offline_only
            || state.kind_filter.is_some()
            || state.selected_media_ids.len() > 1
            || state.has_clipboard();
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
            let bin_chain = build_bin_chain(bins, state.active_bin_id.as_ref());
            ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
                ui.horizontal_centered(|ui| {
                    if !bin_chain.is_empty() {
                        let (hit_root, drop_root) = draw_breadcrumb_drop_target(
                            ui,
                            "All Media",
                            None,
                            state,
                            tokens,
                            pointer_pos,
                            pointer_down,
                            &mut action,
                        );
                        if hit_root {
                            hovered_nav_target_this_frame = true;
                        }
                        if drop_root {
                            dropped_on_target = true;
                        }

                        let last_idx = bin_chain.len() - 1;
                        for (idx, bin) in bin_chain.iter().enumerate() {
                            ui.label(
                                RichText::new("/")
                                    .size(FONT_SIZE_KEYCAP)
                                    .color(tokens.text_muted),
                            );
                            if idx < last_idx {
                                let (hit_anc, drop_anc) = draw_breadcrumb_drop_target(
                                    ui,
                                    &bin.name,
                                    Some(bin.id.clone()),
                                    state,
                                    tokens,
                                    pointer_pos,
                                    pointer_down,
                                    &mut action,
                                );
                                if hit_anc {
                                    hovered_nav_target_this_frame = true;
                                }
                                if drop_anc {
                                    dropped_on_target = true;
                                }
                            } else {
                                ui.label(
                                    RichText::new(&bin.name)
                                        .size(FONT_SIZE_KEYCAP)
                                        .color(tokens.text_primary),
                                );
                            }
                        }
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
                        if let Some(clip) = &state.clipboard {
                            let verb = if clip.mode == MediaClipboardMode::Cut {
                                "cut"
                            } else {
                                "copied"
                            };
                            let count = clip.media_ids.len();
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("×")
                                            .size(FONT_SIZE_KEYCAP)
                                            .color(tokens.text_muted),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Clear clipboard")
                                .clicked()
                            {
                                state.clipboard = None;
                            } else {
                                ui.label(
                                    RichText::new(format!("{count} {verb}"))
                                        .size(FONT_SIZE_KEYCAP)
                                        .color(tokens.accent),
                                )
                                .on_hover_text("Press Ctrl+V (or right-click) to paste");
                            }
                        } else if state.selected_media_ids.len() > 1 {
                            ui.label(
                                RichText::new(format!(
                                    "{} selected",
                                    state.selected_media_ids.len()
                                ))
                                .size(FONT_SIZE_KEYCAP)
                                .color(tokens.text_secondary),
                            );
                        }
                    });
                });
            });
            content_top = crumb_rect.bottom() + 1.0;
        }

        let body_rect = Rect::from_min_max(Pos2::new(full_rect.left(), content_top), full_rect.max);

        // Empty state when library has zero items and zero bins at this level.
        if items.is_empty() && bins.is_empty() {
            draw_empty_library(ui, body_rect, tokens, &mut action);
        } else {
            // Register empty-background interaction BEFORE child bins/items so bins/items win
            // hit-testing on themselves while gaps and empty area support marquee drag & clear.
            let bg_interact_rect = Rect::from_min_max(
                body_rect.min,
                Pos2::new(
                    (body_rect.right() - 10.0).max(body_rect.left()),
                    body_rect.bottom(),
                ),
            );
            let bg_resp = ui.interact(
                bg_interact_rect,
                Id::unique("media_panel_bg_marquee"),
                Sense::click_and_drag(),
            );
            if bg_resp.clicked() && !ui.input(|i| i.modifiers.command || i.modifiers.shift) {
                state.clear_selection();
            }
            if bg_resp.drag_started() && state.dragging_media_ids.is_empty() {
                let origin = ui.input(|i| {
                    i.pointer
                        .press_origin()
                        .or_else(|| i.pointer.interact_pos())
                });
                let mods = ui.input(|i| i.modifiers);
                state.marquee_start = origin;
                state.marquee_additive = mods.command || mods.shift;
                state.marquee_base = if state.marquee_additive {
                    state.selected_media_ids.clone()
                } else {
                    HashSet::new()
                };
            }
            bg_resp.context_menu(|ui| {
                let has_visible = !ordered_ids.is_empty();
                if menu_row_button_enabled(
                    ui,
                    None,
                    "Select All",
                    Some("Ctrl+A"),
                    has_visible,
                    tokens,
                )
                .clicked()
                    && has_visible
                {
                    state.select_all_visible(&ordered_ids);
                    ui.close();
                }
                let can_paste = state.has_clipboard();
                let paste_label = state.clipboard.as_ref().map_or_else(
                    || "Paste Here".to_owned(),
                    |c| {
                        let n = c.media_ids.len();
                        if n == 1 {
                            "Paste Item Here".to_owned()
                        } else {
                            format!("Paste {n} Items Here")
                        }
                    },
                );
                if menu_row_button_enabled(
                    ui,
                    None,
                    &paste_label,
                    Some("Ctrl+V"),
                    can_paste,
                    tokens,
                )
                .clicked()
                    && can_paste
                {
                    action = MediaPanelAction::PasteMedia {
                        bin_id: state.active_bin_id.clone(),
                    };
                    ui.close();
                }
                menu_divider(ui, tokens);
                if menu_row_button_enabled(ui, Some(Icon::BinAdd), "New Bin", None, true, tokens)
                    .clicked()
                {
                    state.creating_bin = true;
                    state.new_bin_name.clear();
                    state.focus_bin_input = true;
                    ui.close();
                }
            });

            if filtered_items.is_empty() && child_bins.is_empty() {
                draw_no_matches(ui, body_rect, tokens);
            } else {
                let mut item_rects: Vec<(MediaId, Rect)> = Vec::with_capacity(filtered_items.len());
                let inner_body = body_rect.shrink2(Vec2::new(SPACE_1, SPACE_1));
                ui.scope_builder(UiBuilder::new().max_rect(inner_body), |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("media_library_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            // Draw bins first.
                            for bin in &child_bins {
                                let (hit_bin, dropped) = draw_bin_row(
                                    ui,
                                    bin,
                                    state,
                                    tokens,
                                    pointer_pos,
                                    pointer_down,
                                    &mut action,
                                );
                                if hit_bin {
                                    hovered_nav_target_this_frame = true;
                                }
                                if dropped {
                                    dropped_on_target = true;
                                }
                            }
                            if !child_bins.is_empty() && !filtered_items.is_empty() {
                                ui.add_space(SPACE_0_5);
                            }

                            match state.view_mode {
                                MediaViewMode::List => {
                                    for item in &filtered_items {
                                        let rect = draw_media_list_row(
                                            ui,
                                            item,
                                            bins,
                                            &ordered_ids,
                                            project_rate,
                                            state,
                                            tokens,
                                            &mut action,
                                            &mut thumb_requests,
                                        );
                                        item_rects.push((item.id.clone(), rect));
                                    }
                                }
                                MediaViewMode::Grid => {
                                    draw_media_grid(
                                        ui,
                                        &filtered_items,
                                        bins,
                                        &ordered_ids,
                                        project_rate,
                                        state,
                                        tokens,
                                        &mut action,
                                        &mut thumb_requests,
                                        &mut item_rects,
                                    );
                                }
                            }
                        });
                });

                // Update live marquee selection & paint translucent selection rectangle.
                if let Some(start) = state.marquee_start {
                    if pointer_down && let Some(curr) = pointer_pos {
                        let marquee = Rect::from_two_pos(start, curr);
                        let next_sel = compute_marquee_selection(
                            &state.marquee_base,
                            &item_rects,
                            marquee,
                            state.marquee_additive,
                        );
                        state.selected_media_ids = next_sel;
                        if !state
                            .selected_media_id
                            .as_ref()
                            .is_some_and(|id| state.selected_media_ids.contains(id))
                        {
                            state.selected_media_id = ordered_ids
                                .iter()
                                .find(|id| state.selected_media_ids.contains(*id))
                                .cloned();
                        }
                        if state.marquee_start.is_some()
                            && state.selection_anchor.is_none()
                            && state.selected_media_id.is_some()
                        {
                            state.selection_anchor = state.selected_media_id.clone();
                        }
                        let painter = ui.painter().with_clip_rect(body_rect);
                        painter.rect(
                            marquee,
                            CornerRadius::same(2),
                            tokens.accent.gamma_multiply(0.16),
                            Stroke::new(1.0, tokens.accent.gamma_multiply(0.9)),
                            StrokeKind::Inside,
                        );
                    } else {
                        state.marquee_start = None;
                        state.marquee_base.clear();
                    }
                }
            }
        }

        // Clean up spring-load hover timer when pointer leaves all bin/breadcrumb targets.
        if !hovered_nav_target_this_frame {
            state.drag_hover_target = None;
        }

        // Finalize or render floating preview for active internal media drag.
        if !state.dragging_media_ids.is_empty() {
            if pointer_down {
                if let Some(pos) = pointer_pos {
                    let count = state.dragging_media_ids.len();
                    let label = if hovered_nav_target_this_frame {
                        if count == 1 {
                            "Drop here (hold 1s to open)".to_owned()
                        } else {
                            format!("Drop {count} items (hold 1s to open)")
                        }
                    } else if count == 1 {
                        "Move 1 item".to_owned()
                    } else {
                        format!("Move {count} items")
                    };
                    Area::new(Id::unique("media_drag_ghost"))
                        .order(Order::Tooltip)
                        .interactable(false)
                        .fixed_pos(pos + Vec2::new(14.0, 10.0))
                        .show(ui.ctx(), |ui| {
                            egui::Frame::new()
                                .fill(tokens.elevated_bg)
                                .stroke(Stroke::new(1.0, tokens.accent))
                                .corner_radius(CornerRadius::same(RADIUS_SMALL))
                                .inner_margin(egui::Margin::symmetric(8, 4))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(label)
                                            .size(FONT_SIZE_KEYCAP)
                                            .color(tokens.text_primary),
                                    );
                                });
                        });
                }
            } else {
                if !dropped_on_target
                    && pointer_pos.is_some_and(|p| body_rect.contains(p))
                    && matches!(action, MediaPanelAction::None)
                {
                    let target_bin = state.active_bin_id.clone();
                    let needs_move = state.dragging_media_ids.iter().any(|id| {
                        items
                            .iter()
                            .find(|m| &m.id == id)
                            .is_some_and(|m| m.bin_id != target_bin)
                    });
                    if needs_move {
                        action = MediaPanelAction::MoveMedia {
                            media_ids: state.dragging_media_ids.clone(),
                            bin_id: target_bin,
                        };
                    }
                }
                state.dragging_media_ids.clear();
                state.drag_hover_target = None;
            }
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

/// Tracks 1-second spring-load drag hover over a bin or breadcrumb target.
/// Returns `(hover_progress_0_to_1, triggered_now)`.
fn advance_spring_load(
    ctx: &egui::Context,
    slot: &mut Option<(Option<BinId>, Instant)>,
    target: Option<BinId>,
) -> (f32, bool) {
    let now = Instant::now();
    let started = match slot.as_ref() {
        Some((existing, t)) if existing == &target => *t,
        _ => {
            *slot = Some((target, now));
            now
        }
    };
    let elapsed = now.duration_since(started).as_secs_f32();
    let remaining = (BIN_SPRING_LOAD_SECS - elapsed).max(0.0);
    let progress = (elapsed / BIN_SPRING_LOAD_SECS).clamp(0.0, 1.0);
    if remaining <= 0.005 {
        *slot = None;
        ctx.request_repaint();
        (1.0, true)
    } else {
        ctx.request_repaint_after(Duration::from_secs_f32(remaining.min(0.016)));
        (progress, false)
    }
}

/// Builds the ordered ancestor chain from root down to `active_bin_id`.
fn build_bin_chain<'a>(bins: &'a [MediaBin], active_bin_id: Option<&BinId>) -> Vec<&'a MediaBin> {
    let mut chain = Vec::new();
    let mut cur = active_bin_id;
    let mut guard = 0_usize;
    while let Some(id) = cur
        && guard < 32
    {
        guard += 1;
        if let Some(bin) = bins.iter().find(|b| &b.id == id) {
            chain.push(bin);
            cur = bin.parent_id.as_ref();
        } else {
            break;
        }
    }
    chain.reverse();
    chain
}

#[allow(clippy::too_many_arguments)]
fn draw_breadcrumb_drop_target(
    ui: &mut egui::Ui,
    label: &str,
    target_bin: Option<BinId>,
    state: &mut MediaPanelState,
    tokens: &ThemeTokens,
    pointer_pos: Option<Pos2>,
    pointer_down: bool,
    action: &mut MediaPanelAction,
) -> (bool, bool) {
    let btn = ui.add(
        egui::Button::new(
            RichText::new(label)
                .size(FONT_SIZE_KEYCAP)
                .color(tokens.accent),
        )
        .frame(false),
    );
    let drag_hovered = !state.dragging_media_ids.is_empty()
        && pointer_pos.is_some_and(|p| btn.rect.expand(3.0).contains(p));
    let mut dropped = false;

    if drag_hovered {
        let hit_rect = btn.rect.expand(2.0);
        if pointer_down {
            let (progress, triggered) =
                advance_spring_load(ui.ctx(), &mut state.drag_hover_target, target_bin.clone());
            if triggered {
                state.active_bin_id = target_bin;
            } else {
                ui.painter().rect(
                    hit_rect,
                    CornerRadius::same(RADIUS_SMALL),
                    tokens.accent_soft,
                    Stroke::new(1.0, tokens.accent),
                    StrokeKind::Inside,
                );
                if progress > 0.0 {
                    let bar = Rect::from_min_size(
                        Pos2::new(hit_rect.left() + 1.0, hit_rect.bottom() - 2.0),
                        Vec2::new((hit_rect.width() - 2.0).max(0.0) * progress, 2.0),
                    );
                    ui.painter()
                        .rect_filled(bar, CornerRadius::same(1), tokens.accent);
                }
            }
        } else {
            *action = MediaPanelAction::MoveMedia {
                media_ids: state.dragging_media_ids.clone(),
                bin_id: target_bin,
            };
            state.dragging_media_ids.clear();
            state.drag_hover_target = None;
            dropped = true;
        }
    } else if btn.clicked() {
        state.active_bin_id = target_bin;
    }

    (drag_hovered, dropped)
}

#[allow(clippy::too_many_arguments)]
fn draw_bin_row(
    ui: &mut egui::Ui,
    bin: &MediaBin,
    state: &mut MediaPanelState,
    tokens: &ThemeTokens,
    pointer_pos: Option<Pos2>,
    pointer_down: bool,
    action: &mut MediaPanelAction,
) -> (bool, bool) {
    let row_h = 28.0;
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, row_h), Sense::click());
    let drag_hovered =
        !state.dragging_media_ids.is_empty() && pointer_pos.is_some_and(|p| rect.contains(p));
    let mut dropped = false;
    let mut hover_progress = 0.0_f32;

    if drag_hovered {
        if pointer_down {
            let (progress, triggered) =
                advance_spring_load(ui.ctx(), &mut state.drag_hover_target, Some(bin.id.clone()));
            if triggered {
                state.active_bin_id = Some(bin.id.clone());
                return (true, false);
            }
            hover_progress = progress;
        } else {
            *action = MediaPanelAction::MoveMedia {
                media_ids: state.dragging_media_ids.clone(),
                bin_id: Some(bin.id.clone()),
            };
            state.dragging_media_ids.clear();
            state.drag_hover_target = None;
            dropped = true;
        }
    }

    let bg = if drag_hovered {
        tokens.accent_soft
    } else if resp.hovered() {
        tokens.control_bg
    } else {
        tokens.elevated_bg.gamma_multiply(0.5)
    };
    let border_stroke = if drag_hovered {
        Stroke::new(1.5, tokens.accent)
    } else {
        Stroke::new(1.0, tokens.border.gamma_multiply(0.6))
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(RADIUS_SMALL),
        bg,
        border_stroke,
        StrokeKind::Inside,
    );
    if drag_hovered && hover_progress > 0.0 {
        let bar = Rect::from_min_size(
            Pos2::new(rect.left() + 2.0, rect.bottom() - 3.0),
            Vec2::new((rect.width() - 4.0) * hover_progress, 2.0),
        );
        ui.painter()
            .rect_filled(bar, CornerRadius::same(1), tokens.accent);
    }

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
        return (drag_hovered, dropped);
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
        let can_paste = state.has_clipboard();
        if menu_row_button_enabled(ui, None, "Paste Here", Some("Ctrl+V"), can_paste, tokens)
            .clicked()
            && can_paste
        {
            *action = MediaPanelAction::PasteMedia {
                bin_id: Some(bin.id.clone()),
            };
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
    (drag_hovered, dropped)
}

#[allow(clippy::too_many_arguments)]
fn draw_media_list_row(
    ui: &mut egui::Ui,
    item: &MediaItem,
    bins: &[MediaBin],
    ordered_ids: &[MediaId],
    project_rate: FrameRate,
    state: &mut MediaPanelState,
    tokens: &ThemeTokens,
    action: &mut MediaPanelAction,
    thumb_requests: &mut Vec<MediaId>,
) -> Rect {
    let row_h = 34.0;
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, row_h), Sense::click_and_drag());
    let selected = state.is_selected(&item.id);
    let is_cut = state.is_cut(&item.id);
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

    if is_cut {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(RADIUS_SMALL),
            tokens.panel_bg.gamma_multiply(0.45),
        );
    }

    handle_media_item_interactions(resp, item, bins, ordered_ids, state, tokens, action);
    rect
}

#[allow(clippy::too_many_arguments)]
fn draw_media_grid(
    ui: &mut egui::Ui,
    items: &[&MediaItem],
    bins: &[MediaBin],
    ordered_ids: &[MediaId],
    project_rate: FrameRate,
    state: &mut MediaPanelState,
    tokens: &ThemeTokens,
    action: &mut MediaPanelAction,
    thumb_requests: &mut Vec<MediaId>,
    item_rects: &mut Vec<(MediaId, Rect)>,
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
                item_rects.push((item.id.clone(), rect));
                let selected = state.is_selected(&item.id);
                let is_cut = state.is_cut(&item.id);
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

                if is_cut {
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(RADIUS_SMALL),
                        tokens.panel_bg.gamma_multiply(0.45),
                    );
                }

                handle_media_item_interactions(
                    resp,
                    item,
                    bins,
                    ordered_ids,
                    state,
                    tokens,
                    action,
                );
            }
        });
        ui.add_space(gap);
    }
}

fn handle_media_item_interactions(
    resp: egui::Response,
    item: &MediaItem,
    bins: &[MediaBin],
    ordered_ids: &[MediaId],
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
        let mods = resp.ctx.input(|i| i.modifiers);
        if mods.shift {
            state.select_range(ordered_ids, &item.id, mods.command);
        } else if mods.command {
            state.toggle_select(&item.id);
        } else {
            state.select_only(item.id.clone());
        }
    }
    if resp.double_clicked() {
        state.select_only(item.id.clone());
        *action = MediaPanelAction::FocusInspector;
    }
    if resp.drag_started() {
        if !state.is_selected(&item.id) {
            state.select_only(item.id.clone());
        }
        state.marquee_start = None;
        state.dragging_media_ids = state.selected_ids_ordered(ordered_ids);
    }
    if resp.secondary_clicked() {
        if !state.is_selected(&item.id) {
            state.select_only(item.id.clone());
        }
        state.context_media = Some(item.id.clone());
    }

    resp.context_menu(|ui| {
        let target_ids = state.selected_ids_or(&item.id, ordered_ids);
        let multi = target_ids.len() > 1;
        let count_suffix = if multi {
            format!(" ({})", target_ids.len())
        } else {
            String::new()
        };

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
        if menu_row_button_enabled(
            ui,
            None,
            &format!("Copy{count_suffix}"),
            Some("Ctrl+C"),
            true,
            tokens,
        )
        .clicked()
        {
            state.clipboard = Some(MediaClipboard {
                mode: MediaClipboardMode::Copy,
                media_ids: target_ids.clone(),
            });
            ui.close();
        }
        if menu_row_button_enabled(
            ui,
            None,
            &format!("Cut{count_suffix}"),
            Some("Ctrl+X"),
            true,
            tokens,
        )
        .clicked()
        {
            state.clipboard = Some(MediaClipboard {
                mode: MediaClipboardMode::Cut,
                media_ids: target_ids.clone(),
            });
            ui.close();
        }
        let can_paste = state.has_clipboard();
        if menu_row_button_enabled(ui, None, "Paste Here", Some("Ctrl+V"), can_paste, tokens)
            .clicked()
            && can_paste
        {
            *action = MediaPanelAction::PasteMedia {
                bin_id: state.active_bin_id.clone(),
            };
            ui.close();
        }
        if menu_row_button_enabled(
            ui,
            Some(Icon::Trash),
            &format!("Delete{count_suffix}"),
            Some("Delete"),
            true,
            tokens,
        )
        .clicked()
        {
            *action = MediaPanelAction::RemoveMedia {
                media_ids: target_ids.clone(),
            };
            ui.close();
        }
        menu_divider(ui, tokens);
        if !multi
            && menu_row_button_enabled(ui, Some(Icon::Folder), "Relink…", None, true, tokens)
                .clicked()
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
            let prefix = if !multi && item.label == lbl {
                "• "
            } else {
                ""
            };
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
                    media_ids: target_ids.clone(),
                    label: lbl,
                };
                ui.close();
            }
        }
        if !bins.is_empty() {
            menu_divider(ui, tokens);
            let any_in_bin = multi || item.bin_id.is_some();
            if any_in_bin
                && menu_row_button_enabled(ui, None, "Move to Root", None, true, tokens).clicked()
            {
                *action = MediaPanelAction::MoveMedia {
                    media_ids: target_ids.clone(),
                    bin_id: None,
                };
                ui.close();
            }
            for bin in bins {
                if (multi || item.bin_id.as_ref() != Some(&bin.id))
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
                        media_ids: target_ids.clone(),
                        bin_id: Some(bin.id.clone()),
                    };
                    ui.close();
                }
            }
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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn ids(count: usize) -> Vec<MediaId> {
        (1..=count)
            .map(|i| MediaId::parse(format!("med-{i}")).unwrap())
            .collect()
    }

    #[test]
    fn shift_range_and_ctrl_toggle_selection_behave_accurately() {
        let list = ids(6);
        let mut state = MediaPanelState {
            visible_media_ids: list.clone(),
            ..Default::default()
        };

        // Plain click on 1st item, then Shift+Click on 5th selects 1..=5.
        state.select_only(list[0].clone());
        state.select_range(&list, &list[4], false);
        assert_eq!(
            state.selected_ids_ordered(&list),
            vec![
                list[0].clone(),
                list[1].clone(),
                list[2].clone(),
                list[3].clone(),
                list[4].clone(),
            ]
        );
        assert_eq!(state.selected_media_id.as_ref(), Some(&list[4]));

        // Re-Shift+Click backwards to 3rd narrows range around anchor (1st) to 1..=3.
        state.select_range(&list, &list[2], false);
        assert_eq!(
            state.selected_ids_ordered(&list),
            vec![list[0].clone(), list[1].clone(), list[2].clone()]
        );

        // Ctrl+Click toggles off 2nd item and toggles on 6th item.
        state.toggle_select(&list[1]);
        state.toggle_select(&list[5]);
        assert_eq!(
            state.selected_ids_ordered(&list),
            vec![list[0].clone(), list[2].clone(), list[5].clone()]
        );

        // Select All selects every visible item.
        state.select_all_visible(&list);
        assert_eq!(state.selected_media_ids.len(), 6);
    }

    #[test]
    fn marquee_selection_handles_replace_and_additive_modes() {
        let list = ids(4);
        let item_rects = vec![
            (
                list[0].clone(),
                Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(50.0, 50.0)),
            ),
            (
                list[1].clone(),
                Rect::from_min_max(Pos2::new(60.0, 0.0), Pos2::new(110.0, 50.0)),
            ),
            (
                list[2].clone(),
                Rect::from_min_max(Pos2::new(0.0, 60.0), Pos2::new(50.0, 110.0)),
            ),
            (
                list[3].clone(),
                Rect::from_min_max(Pos2::new(200.0, 200.0), Pos2::new(250.0, 250.0)),
            ),
        ];
        let drag_box = Rect::from_min_max(Pos2::new(40.0, 40.0), Pos2::new(70.0, 70.0));
        let base: HashSet<MediaId> = [list[3].clone()].into_iter().collect();

        let replaced = compute_marquee_selection(&base, &item_rects, drag_box, false);
        assert!(replaced.contains(&list[0]));
        assert!(replaced.contains(&list[1]));
        assert!(replaced.contains(&list[2]));
        assert!(!replaced.contains(&list[3]));

        let added = compute_marquee_selection(&base, &item_rects, drag_box, true);
        assert_eq!(added.len(), 4);
    }

    #[test]
    fn clipboard_copy_and_cut_stage_ordered_ids() {
        let list = ids(4);
        let mut state = MediaPanelState {
            visible_media_ids: list.clone(),
            ..Default::default()
        };
        state.select_only(list[1].clone());
        state.toggle_select(&list[3]);

        assert!(state.stage_clipboard(MediaClipboardMode::Cut));
        assert!(state.is_cut(&list[1]));
        assert!(state.is_cut(&list[3]));
        assert!(!state.is_cut(&list[0]));

        assert!(state.stage_clipboard(MediaClipboardMode::Copy));
        assert!(!state.is_cut(&list[1]));
        assert_eq!(
            state.clipboard.as_ref().unwrap().media_ids,
            vec![list[1].clone(), list[3].clone()]
        );
    }

    #[test]
    fn bin_chain_and_spring_load_trigger_accurately() {
        let root_id = BinId::parse("bin-root").unwrap();
        let child_id = BinId::parse("bin-child").unwrap();
        let bins = vec![
            MediaBin::new(root_id.clone(), "Footage", None, MediaLabel::None).unwrap(),
            MediaBin::new(
                child_id.clone(),
                "B-Roll",
                Some(root_id.clone()),
                MediaLabel::None,
            )
            .unwrap(),
        ];
        let chain = build_bin_chain(&bins, Some(&child_id));
        let names: Vec<&str> = chain.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, vec!["Footage", "B-Roll"]);
        assert!(build_bin_chain(&bins, None).is_empty());

        let ctx = egui::Context::default();
        let mut slot: Option<(Option<BinId>, Instant)> = None;
        let (p0, t0) = advance_spring_load(&ctx, &mut slot, None);
        assert!(p0 < 0.2);
        assert!(!t0);
        assert!(slot.is_some());

        // Switching target resets the timer cleanly.
        let (p1, t1) = advance_spring_load(&ctx, &mut slot, Some(root_id.clone()));
        assert!(p1 < 0.2);
        assert!(!t1);

        // Once full duration has elapsed, triggers immediately and clears slot.
        slot = Some((
            Some(root_id.clone()),
            Instant::now() - Duration::from_secs_f32(BIN_SPRING_LOAD_SECS),
        ));
        let (p2, t2) = advance_spring_load(&ctx, &mut slot, Some(root_id));
        assert_eq!(p2, 1.0);
        assert!(t2);
        assert!(slot.is_none());
    }
}
