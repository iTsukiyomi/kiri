//! Dockable floating island panels backed by `egui_tiles` and synced with `kiri_engine::LayoutNode`.

use egui::{Color32, CornerRadius, Pos2, Rect, RichText, Stroke, StrokeKind, Vec2, Visuals};
use egui_tiles::{
    Behavior, Container, EditAction, Linear, LinearDir, SimplificationOptions, TabState, Tabs,
    Tile, TileId, Tiles, Tree, UiResponse,
};
use kiri_engine::{
    FrameRate, HistorySnapshot, LayoutAxis, LayoutNode, MediaBin, MediaId, MediaItem, PanelId,
    PlaybackResolution, ViewerState,
};

use crate::history_panel::{HistoryPanelAction, draw_history_panel};
use crate::icons::{Icon, paint_icon};
use crate::inspector_panel::draw_media_inspector;
use crate::media_panel::{MediaPanelAction, MediaPanelState, draw_media_panel};
use crate::theme::{
    FONT_SIZE_BODY, FONT_SIZE_SMALL, RADIUS_MEDIUM, SPACE_0_5, SPACE_2, TAB_BAR_HEIGHT,
    ThemeTokens, WORKSPACE_GUTTER,
};
use crate::viewer_panel::{ViewerPanelAction, ViewerPanelState, draw_viewer_panel};

/// Stable widget ID for the Kiri workspace dock tree.
#[must_use]
pub fn dock_tree_id() -> egui::Id {
    egui::Id::unique("kiri_workspace_dock")
}

/// Converts a framework-independent [`LayoutNode`] into an `egui_tiles` [`Tree`].
#[must_use]
pub fn layout_to_tree(layout: &LayoutNode) -> Tree<PanelId> {
    let valid = if layout.validate().is_ok() {
        layout
    } else {
        &LayoutNode::default_workspace()
    };
    let mut tiles = Tiles::default();
    let root = insert_node(&mut tiles, valid);
    Tree::new(dock_tree_id(), root, tiles)
}

fn insert_node(tiles: &mut Tiles<PanelId>, node: &LayoutNode) -> TileId {
    match node {
        LayoutNode::Pane { panel } => tiles.insert_pane(*panel),
        LayoutNode::Split {
            axis,
            shares,
            children,
        } => {
            let child_ids: Vec<TileId> = children.iter().map(|c| insert_node(tiles, c)).collect();
            let dir = match axis {
                LayoutAxis::Horizontal => LinearDir::Horizontal,
                LayoutAxis::Vertical => LinearDir::Vertical,
            };
            let mut linear = Linear::new(dir, child_ids.clone());
            let total: f32 = shares.iter().copied().sum();
            let count = child_ids.len() as f32;
            for (child_id, share) in child_ids.iter().zip(shares.iter()) {
                let normalized = if total > 0.0 && total.is_finite() {
                    (*share / total) * count
                } else {
                    1.0
                };
                linear.shares.set_share(*child_id, normalized.max(0.01));
            }
            tiles.insert_container(linear)
        }
        LayoutNode::Tabs { children, active } => {
            let child_ids: Vec<TileId> = children.iter().map(|c| insert_node(tiles, c)).collect();
            let active_id = child_ids.get(*active).copied();
            tiles.insert_container(Tabs {
                children: child_ids,
                active: active_id,
            })
        }
    }
}

/// Converts an `egui_tiles` [`Tree`] back into a normalized [`LayoutNode`].
#[must_use]
pub fn tree_to_layout(tree: &Tree<PanelId>) -> Option<LayoutNode> {
    let root = tree.root?;
    let node = extract_node(&tree.tiles, root)?;
    node.validate().ok()?;
    Some(node)
}

fn extract_node(tiles: &Tiles<PanelId>, tile_id: TileId) -> Option<LayoutNode> {
    match tiles.get(tile_id)? {
        Tile::Pane(panel) => Some(LayoutNode::Pane { panel: *panel }),
        Tile::Container(Container::Linear(linear)) => {
            let mut children = Vec::with_capacity(linear.children.len());
            let mut raw_shares = Vec::with_capacity(linear.children.len());
            for &child_id in &linear.children {
                if let Some(child_node) = extract_node(tiles, child_id) {
                    children.push(child_node);
                    let share = linear.shares[child_id];
                    let safe_share = if share.is_finite() && share > 0.0 {
                        share
                    } else {
                        1.0
                    };
                    raw_shares.push(safe_share);
                }
            }
            if children.is_empty() {
                return None;
            }
            if children.len() == 1 {
                return children.into_iter().next();
            }
            let total: f32 = raw_shares.iter().copied().sum();
            let shares = if total > 0.0 && total.is_finite() {
                raw_shares.into_iter().map(|s| s / total).collect()
            } else {
                let even = 1.0 / children.len() as f32;
                vec![even; children.len()]
            };
            let axis = match linear.dir {
                LinearDir::Horizontal => LayoutAxis::Horizontal,
                LinearDir::Vertical => LayoutAxis::Vertical,
            };
            Some(LayoutNode::Split {
                axis,
                shares,
                children,
            })
        }
        Tile::Container(Container::Tabs(tabs)) => {
            let mut children = Vec::with_capacity(tabs.children.len());
            let mut active = 0_usize;
            for &child_id in &tabs.children {
                if let Some(child_node) = extract_node(tiles, child_id) {
                    if tabs.active == Some(child_id) {
                        active = children.len();
                    }
                    children.push(child_node);
                }
            }
            if children.is_empty() {
                return None;
            }
            if children.len() == 1 {
                return children.into_iter().next();
            }
            let safe_active = active.min(children.len() - 1);
            Some(LayoutNode::Tabs {
                children,
                active: safe_active,
            })
        }
        Tile::Container(Container::Grid(grid)) => {
            let children: Vec<LayoutNode> = grid
                .children()
                .filter_map(|&id| extract_node(tiles, id))
                .collect();
            if children.is_empty() {
                return None;
            }
            if children.len() == 1 {
                return children.into_iter().next();
            }
            let even = 1.0 / children.len() as f32;
            Some(LayoutNode::Split {
                axis: LayoutAxis::Horizontal,
                shares: vec![even; children.len()],
                children,
            })
        }
    }
}

/// Visual and interaction behavior for Kiri's floating island dock panels.
pub struct KiriTileBehavior<'a> {
    pub tokens: &'a ThemeTokens,
    pub history: &'a HistorySnapshot,
    pub media_items: &'a [MediaItem],
    pub media_bins: &'a [MediaBin],
    pub project_rate: FrameRate,
    pub media_state: Option<&'a mut MediaPanelState>,
    pub viewer_state: Option<&'a ViewerState>,
    pub viewer_panel_state: Option<&'a mut ViewerPanelState>,
    pub playback_resolution: PlaybackResolution,
    pub history_action: HistoryPanelAction,
    pub media_action: MediaPanelAction,
    pub viewer_action: ViewerPanelAction,
    pub thumb_requests: Vec<MediaId>,
    pub layout_edited: bool,
}

impl<'a> KiriTileBehavior<'a> {
    /// Creates a new behavior using the active theme tokens and history snapshot.
    #[must_use]
    pub const fn new(tokens: &'a ThemeTokens, history: &'a HistorySnapshot) -> Self {
        Self {
            tokens,
            history,
            media_items: &[],
            media_bins: &[],
            project_rate: FrameRate::FPS_30,
            media_state: None,
            viewer_state: None,
            viewer_panel_state: None,
            playback_resolution: PlaybackResolution::Full,
            history_action: HistoryPanelAction::None,
            media_action: MediaPanelAction::None,
            viewer_action: ViewerPanelAction::None,
            thumb_requests: Vec::new(),
            layout_edited: false,
        }
    }

    /// Paints a full-height island panel body background covering the entire pane rect
    /// (preventing egui Frame shrink cutoffs) and returns the full panel rect.
    fn paint_island_body(&self, ui: &mut egui::Ui) -> Rect {
        let full_rect = ui.available_rect_before_wrap();
        ui.painter()
            .rect_filled(full_rect, CornerRadius::ZERO, self.tokens.panel_bg);
        full_rect
    }

    /// Centers a quiet icon + heading + hint inside `rect` with full horizontal & vertical centering.
    fn draw_centered_empty_state(
        &self,
        ui: &mut egui::Ui,
        rect: Rect,
        icon: Icon,
        heading: &str,
        hint: &str,
    ) {
        let content_w = (rect.width() - SPACE_2 * 2.0).clamp(80.0, 340.0);
        let content_rect = Rect::from_center_size(
            rect.center(),
            Vec2::new(content_w, (rect.height() - SPACE_2).max(40.0)),
        );
        // Reserve approximate height for icon (26) + gaps (10) + heading (18) + 1-2 line hint
        // so the block sits dead-center vertically inside the full panel rect.
        let est_lines = if hint.len() as f32 * 6.5 > content_w {
            2.0
        } else {
            1.0
        };
        let block_h = 26.0 + 6.0 + 18.0 + 4.0 + est_lines * 16.0;
        let top_pad = ((content_rect.height() - block_h) * 0.5).max(0.0);
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(content_rect)
                .layout(egui::Layout::top_down(egui::Align::Center)),
            |ui| {
                ui.add_space(top_pad);
                let icon_alpha = if self.tokens.is_dark { 0.48 } else { 0.42 };
                let (icon_rect, _) =
                    ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::hover());
                paint_icon(
                    ui.painter(),
                    icon_rect,
                    icon,
                    self.tokens.text_muted.gamma_multiply(icon_alpha),
                );
                ui.add_space(SPACE_0_5 * 1.5);
                ui.label(
                    RichText::new(heading)
                        .size(FONT_SIZE_BODY)
                        .strong()
                        .color(self.tokens.text_secondary),
                );
                ui.add_space(3.0);
                ui.label(
                    RichText::new(hint)
                        .size(FONT_SIZE_SMALL)
                        .color(self.tokens.text_muted),
                );
            },
        );
    }

    /// Paints subtle non-interactive lane guides inside the empty Timeline island.
    fn paint_timeline_guides(&self, painter: &egui::Painter, rect: Rect) {
        let guide_color = self.tokens.border.gamma_multiply(0.35);
        let stroke = Stroke::new(1.0, guide_color);
        let lanes = 3;
        let step = rect.height() / (lanes as f32 + 1.0);
        for i in 1..=lanes {
            let y = rect.top() + step * (i as f32);
            painter.hline(
                (rect.left() + SPACE_2)..=(rect.right() - SPACE_2),
                y,
                stroke,
            );
        }
    }

    /// Fits a calm 16:9 stage well with subtle safe-frame corner ticks inside the Viewer island.
    fn draw_viewer_stage(&self, ui: &mut egui::Ui, rect: Rect) {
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
            self.tokens.viewer_bg,
            Stroke::new(1.0, self.tokens.border),
            StrokeKind::Inside,
        );

        // Subtle viewfinder corner L-ticks inside the 16:9 stage.
        let inset = 12.0_f32
            .min(stage_rect.width() * 0.1)
            .min(stage_rect.height() * 0.1);
        let tick_len = 14.0_f32
            .min(stage_rect.width() * 0.12)
            .min(stage_rect.height() * 0.15);
        if tick_len > 4.0 {
            let tick_stroke = Stroke::new(1.0, self.tokens.border_strong.gamma_multiply(0.55));
            let inner = stage_rect.shrink(inset);
            let corners = [
                (inner.left_top(), 1.0, 1.0),
                (inner.right_top(), -1.0, 1.0),
                (inner.left_bottom(), 1.0, -1.0),
                (inner.right_bottom(), -1.0, -1.0),
            ];
            for (pt, dx, dy) in corners {
                painter.line_segment([pt, Pos2::new(pt.x + dx * tick_len, pt.y)], tick_stroke);
                painter.line_segment([pt, Pos2::new(pt.x, pt.y + dy * tick_len)], tick_stroke);
            }
        }

        self.draw_centered_empty_state(
            ui,
            stage_rect,
            Icon::Viewer,
            "No frame to display",
            "Rendered frames will appear here once a project is loaded.",
        );
    }
}

/// Paints a crisp 1 px outer border around every visible `Tabs` floating island panel.
pub fn paint_island_borders(painter: &egui::Painter, tree: &Tree<PanelId>, tokens: &ThemeTokens) {
    let border = Stroke::new(1.0, tokens.border);
    for (tile_id, tile) in tree.tiles.iter() {
        if matches!(tile, Tile::Container(Container::Tabs(_)))
            && tree.tiles.is_visible_in_layout(*tile_id)
            && let Some(rect) = tree.tiles.rect(*tile_id)
        {
            painter.rect_stroke(rect, CornerRadius::ZERO, border, StrokeKind::Inside);
        }
    }
}

fn panel_icon(panel: PanelId) -> Icon {
    match panel {
        PanelId::Media => Icon::Media,
        PanelId::Viewer => Icon::Viewer,
        PanelId::Inspector => Icon::Inspector,
        PanelId::History => Icon::History,
        PanelId::Timeline => Icon::Timeline,
    }
}

impl Behavior<PanelId> for KiriTileBehavior<'_> {
    fn pane_ui(&mut self, ui: &mut egui::Ui, _tile_id: TileId, pane: &mut PanelId) -> UiResponse {
        let full_rect = self.paint_island_body(ui);
        match pane {
            PanelId::Media => {
                if let Some(media_state) = self.media_state.as_deref_mut() {
                    let (action, requests) = draw_media_panel(
                        ui,
                        full_rect,
                        media_state,
                        self.media_items,
                        self.media_bins,
                        self.project_rate,
                        self.tokens,
                    );
                    if !matches!(action, MediaPanelAction::None) {
                        self.media_action = action;
                    }
                    self.thumb_requests.extend(requests);
                } else {
                    self.draw_centered_empty_state(
                        ui,
                        full_rect,
                        Icon::Media,
                        "No media in this project",
                        "Imported video, audio, and images will appear here.",
                    );
                }
            }
            PanelId::Inspector => {
                let selected_item = self
                    .media_state
                    .as_deref()
                    .and_then(|s| s.selected_media_id.as_ref())
                    .and_then(|id| self.media_items.iter().find(|m| &m.id == id));
                if let Some(item) = selected_item {
                    let action = draw_media_inspector(
                        ui,
                        full_rect,
                        item,
                        self.media_bins,
                        self.project_rate,
                        self.tokens,
                    );
                    if !matches!(action, MediaPanelAction::None) {
                        self.media_action = action;
                    }
                } else {
                    self.draw_centered_empty_state(
                        ui,
                        full_rect,
                        Icon::Inspector,
                        "Nothing selected",
                        "Select a clip or item to view its properties here.",
                    );
                }
            }
            PanelId::History => {
                let action = draw_history_panel(ui, full_rect, self.history, self.tokens);
                if action != HistoryPanelAction::None {
                    self.history_action = action;
                }
            }
            PanelId::Timeline => {
                self.paint_timeline_guides(ui.painter(), full_rect);
                self.draw_centered_empty_state(
                    ui,
                    full_rect,
                    Icon::Timeline,
                    "No clips on the timeline yet",
                    "Timeline editing will appear here once clips are added.",
                );
            }
            PanelId::Viewer => {
                if let (Some(viewer), Some(vstate)) =
                    (self.viewer_state, self.viewer_panel_state.as_deref_mut())
                {
                    let action = draw_viewer_panel(
                        ui,
                        full_rect,
                        vstate,
                        viewer,
                        self.playback_resolution,
                        self.tokens,
                    );
                    if !matches!(action, ViewerPanelAction::None) {
                        self.viewer_action = action;
                    }
                } else {
                    self.draw_viewer_stage(ui, full_rect);
                }
            }
        }
        UiResponse::None
    }

    fn tab_title_for_pane(&mut self, pane: &PanelId) -> egui::WidgetText {
        RichText::new(pane.display_name()).strong().into()
    }

    fn tab_ui(
        &mut self,
        tiles: &mut Tiles<PanelId>,
        ui: &mut egui::Ui,
        id: egui::Id,
        tile_id: TileId,
        state: &TabState,
    ) -> egui::Response {
        let icon = tiles.get(tile_id).and_then(|tile| match tile {
            Tile::Pane(panel) => Some(panel_icon(*panel)),
            Tile::Container(_) => None,
        });
        let title = self.tab_title_for_tile(tiles, tile_id);
        let font_id = egui::TextStyle::Button.resolve(ui.style());
        let galley =
            title.into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, font_id);
        let x_margin = 11.0;
        let icon_gap = if icon.is_some() { 19.0 } else { 0.0 };
        let width = galley.size().x + icon_gap + 2.0 * x_margin;
        let (_, tab_rect) = ui.allocate_space(egui::vec2(width, ui.available_height()));

        let response = ui
            .interact(tab_rect, id, egui::Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::Grab)
            .on_hover_text("Drag to dock or reorder panel");
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::Role::Button,
                ui.is_enabled(),
                state.active,
                galley.text(),
            )
        });

        if ui.is_rect_visible(tab_rect) && !state.is_being_dragged {
            if state.active {
                let pill_rect = tab_rect.shrink2(Vec2::new(4.0, 4.0));
                ui.painter().rect(
                    pill_rect,
                    CornerRadius::same(RADIUS_MEDIUM),
                    self.tokens.panel_bg,
                    Stroke::new(1.0, self.tokens.border),
                    StrokeKind::Inside,
                );
            } else if response.hovered() {
                let pill_rect = tab_rect.shrink2(Vec2::new(4.0, 4.0));
                ui.painter().rect_filled(
                    pill_rect,
                    CornerRadius::same(RADIUS_MEDIUM),
                    self.tokens.control_bg.gamma_multiply(0.55),
                );
            }

            let text_color = self.tab_text_color(ui.visuals(), tiles, tile_id, state);
            let mut text_x = tab_rect.left() + x_margin;
            if let Some(icon) = icon {
                let icon_color = if state.active {
                    self.tokens.accent
                } else {
                    text_color
                };
                let icon_rect = egui::Rect::from_center_size(
                    egui::pos2(text_x + 6.5, tab_rect.center().y),
                    egui::Vec2::splat(13.0),
                );
                paint_icon(ui.painter(), icon_rect, icon, icon_color);
                text_x += icon_gap;
            }
            let text_pos = egui::pos2(text_x, tab_rect.center().y - galley.size().y * 0.5);
            ui.painter()
                .galley_with_override_text_color(text_pos, galley, text_color);
        }

        response
    }

    fn paint_on_top_of_tile(
        &self,
        painter: &egui::Painter,
        _style: &egui::Style,
        tile_id: TileId,
        rect: Rect,
    ) {
        // Draw a single clean rounded outer border around each floating Tabs island.
        let _ = tile_id;
        let _ = painter;
        let _ = rect;
    }

    fn is_tab_closable(&self, _tiles: &Tiles<PanelId>, _tile_id: TileId) -> bool {
        false
    }

    fn tab_bar_height(&self, _style: &egui::Style) -> f32 {
        TAB_BAR_HEIGHT
    }

    fn gap_width(&self, _style: &egui::Style) -> f32 {
        WORKSPACE_GUTTER
    }

    fn min_size(&self) -> f32 {
        120.0
    }

    fn simplification_options(&self) -> SimplificationOptions {
        SimplificationOptions {
            prune_empty_tabs: true,
            prune_empty_containers: true,
            prune_single_child_tabs: true,
            prune_single_child_containers: true,
            all_panes_must_have_tabs: true,
            join_nested_linear_containers: true,
            flatten_tabs_in_tabs: true,
        }
    }

    fn tab_bar_color(&self, _visuals: &Visuals) -> Color32 {
        self.tokens.panel_header_bg
    }

    fn tab_bg_color(
        &self,
        _visuals: &Visuals,
        _tiles: &Tiles<PanelId>,
        _tile_id: TileId,
        state: &TabState,
    ) -> Color32 {
        if state.active {
            self.tokens.panel_bg
        } else {
            Color32::TRANSPARENT
        }
    }

    fn tab_outline_stroke(
        &self,
        _visuals: &Visuals,
        _tiles: &Tiles<PanelId>,
        _tile_id: TileId,
        _state: &TabState,
    ) -> Stroke {
        Stroke::NONE
    }

    fn tab_bar_hline_stroke(&self, _visuals: &Visuals) -> Stroke {
        Stroke::new(1.0, self.tokens.border)
    }

    fn tab_text_color(
        &self,
        _visuals: &Visuals,
        _tiles: &Tiles<PanelId>,
        _tile_id: TileId,
        state: &TabState,
    ) -> Color32 {
        if state.active {
            self.tokens.text_primary
        } else {
            self.tokens.text_secondary
        }
    }

    fn resize_stroke(
        &self,
        ui: &egui::Ui,
        resize_id: egui::Id,
        resize_state: egui::HighlightState,
    ) -> Stroke {
        let idle = Stroke::new(1.0, Color32::TRANSPARENT);
        ui.resize_line_stroke(resize_id, resize_state, idle)
    }

    fn drag_preview_stroke(&self, _visuals: &Visuals) -> Stroke {
        Stroke::new(2.0, self.tokens.accent)
    }

    fn drag_preview_color(&self, _visuals: &Visuals) -> Color32 {
        self.tokens.accent_soft.gamma_multiply(0.6)
    }

    fn on_edit(&mut self, edit_action: EditAction) {
        if matches!(
            edit_action,
            EditAction::TileResized | EditAction::TileDropped | EditAction::TabSelected
        ) {
            self.layout_edited = true;
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn default_layout_roundtrips_through_egui_tiles_tree() {
        let original = LayoutNode::default_workspace();
        let tree = layout_to_tree(&original);
        let recovered = tree_to_layout(&tree).unwrap();
        assert!(original.approx_eq(&recovered, 0.001));
    }

    #[test]
    fn tabbed_layout_roundtrips_active_tab_and_order() {
        let original = LayoutNode::Tabs {
            active: 2,
            children: vec![
                LayoutNode::Pane {
                    panel: PanelId::Media,
                },
                LayoutNode::Pane {
                    panel: PanelId::Viewer,
                },
                LayoutNode::Pane {
                    panel: PanelId::Inspector,
                },
                LayoutNode::Pane {
                    panel: PanelId::History,
                },
                LayoutNode::Pane {
                    panel: PanelId::Timeline,
                },
            ],
        };
        let tree = layout_to_tree(&original);
        let recovered = tree_to_layout(&tree).unwrap();
        assert_eq!(recovered, original);
    }

    #[test]
    fn single_child_tab_wrappers_collapse_cleanly() {
        let mut tiles = Tiles::default();
        let media = tiles.insert_pane(PanelId::Media);
        let viewer = tiles.insert_pane(PanelId::Viewer);
        let inspector = tiles.insert_pane(PanelId::Inspector);
        let history = tiles.insert_pane(PanelId::History);
        let timeline = tiles.insert_pane(PanelId::Timeline);
        let media_tab = tiles.insert_tab_tile(vec![media]);
        let root =
            tiles.insert_horizontal_tile(vec![media_tab, viewer, inspector, history, timeline]);
        let tree = Tree::new(dock_tree_id(), root, tiles);

        let layout = tree_to_layout(&tree).unwrap();
        let LayoutNode::Split { children, .. } = layout else {
            assert!(
                matches!(layout, LayoutNode::Split { .. }),
                "expected split layout, got {layout:?}"
            );
            return;
        };
        assert_eq!(
            children[0],
            LayoutNode::Pane {
                panel: PanelId::Media
            }
        );
    }
}
