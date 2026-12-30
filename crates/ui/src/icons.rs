//! Original vector icons for Kiri, drawn cleanly with `egui::Painter`.

use egui::{Color32, CornerRadius, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};

/// Original geometric icons used across Kiri's UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    /// Original Kiri brand mark (diagonal cut through a rounded frame).
    KiriMark,
    /// Media library panel glyph.
    Media,
    /// Viewer frame and play triangle glyph.
    Viewer,
    /// Inspector slider controls glyph.
    Inspector,
    /// Timeline staggered clip bars and playhead glyph.
    Timeline,
    /// About / info circled `i` glyph.
    Info,
    /// Quit exit glyph.
    Quit,
    /// Settings gear glyph.
    Settings,
    /// Search magnifying glass glyph.
    Search,
    /// Close dialog `×` glyph.
    Close,
    /// Undo counterclockwise arrow glyph.
    Undo,
    /// Redo clockwise arrow glyph.
    Redo,
    /// History clock/list glyph.
    History,
    /// Keyboard shortcut editor glyph.
    Keyboard,
    /// Command palette prompt glyph (`>_`).
    Command,
    /// Warning triangle glyph.
    Warning,
    /// New / add `+` glyph.
    Plus,
    /// Open folder glyph.
    Folder,
    /// Save disk glyph.
    Save,
    /// Restore / close project glyph.
    Restore,
    /// List view three-bar glyph.
    ListView,
    /// Grid view 2×2 tile glyph.
    GridView,
    /// Sort arrow glyph.
    Sort,
    /// Audio waveform glyph.
    Audio,
    /// Still image glyph.
    ImageFile,
    /// Stacked image sequence glyph.
    Sequence,
    /// Offline / missing file slash-circle glyph.
    Offline,
    /// Trash remove glyph.
    Trash,
    /// New bin (folder with plus) glyph.
    BinAdd,
    /// Play triangle glyph.
    Play,
    /// Pause twin-bars glyph.
    Pause,
    /// Step backward one frame glyph.
    StepBack,
    /// Step forward one frame glyph.
    StepForward,
    /// Enter fullscreen corners glyph.
    Fullscreen,
    /// Exit fullscreen inward corners glyph.
    ExitFullscreen,
}

/// Draws `icon` inside `rect` using crisp geometric strokes in `color`.
pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let min_dim = rect.width().min(rect.height());
    let stroke_w = (min_dim * 0.1).clamp(1.2, 2.0);
    let stroke = Stroke::new(stroke_w, color);
    let p = |nx: f32, ny: f32| -> Pos2 {
        Pos2::new(
            rect.left() + rect.width() * nx,
            rect.top() + rect.height() * ny,
        )
    };

    match icon {
        Icon::KiriMark => {
            let box_rect = rect.shrink(min_dim * 0.08);
            painter.rect_stroke(
                box_rect,
                CornerRadius::same((min_dim * 0.22).round() as u8),
                stroke,
                StrokeKind::Inside,
            );
            painter.line_segment([p(0.28, 0.72), p(0.72, 0.28)], stroke);
            painter.circle_filled(p(0.32, 0.32), min_dim * 0.08, color);
            painter.circle_filled(p(0.68, 0.68), min_dim * 0.08, color);
        }
        Icon::Media => {
            let back = Rect::from_min_max(p(0.24, 0.16), p(0.86, 0.68));
            let front = Rect::from_min_max(p(0.14, 0.30), p(0.76, 0.84));
            painter.rect_stroke(back, CornerRadius::same(2), stroke, StrokeKind::Inside);
            painter.rect_stroke(front, CornerRadius::same(2), stroke, StrokeKind::Inside);
            painter.line_segment([p(0.28, 0.68), p(0.42, 0.52)], stroke);
            painter.line_segment([p(0.42, 0.52), p(0.54, 0.64)], stroke);
            painter.line_segment([p(0.54, 0.64), p(0.64, 0.55)], stroke);
        }
        Icon::Viewer => {
            let frame = Rect::from_min_max(p(0.10, 0.18), p(0.90, 0.82));
            painter.rect_stroke(frame, CornerRadius::same(2), stroke, StrokeKind::Inside);
            let tri = vec![p(0.42, 0.35), p(0.66, 0.50), p(0.42, 0.65)];
            painter.add(Shape::convex_polygon(tri, color, Stroke::NONE));
        }
        Icon::Inspector => {
            painter.line_segment([p(0.14, 0.32), p(0.86, 0.32)], stroke);
            painter.circle_filled(p(0.36, 0.32), min_dim * 0.11, color);
            painter.line_segment([p(0.14, 0.68), p(0.86, 0.68)], stroke);
            painter.circle_filled(p(0.64, 0.68), min_dim * 0.11, color);
        }
        Icon::Timeline => {
            let track_a = Rect::from_min_max(p(0.12, 0.24), p(0.62, 0.44));
            let track_b = Rect::from_min_max(p(0.36, 0.56), p(0.88, 0.76));
            painter.rect_stroke(track_a, CornerRadius::same(2), stroke, StrokeKind::Inside);
            painter.rect_stroke(track_b, CornerRadius::same(2), stroke, StrokeKind::Inside);
            painter.line_segment([p(0.50, 0.12), p(0.50, 0.88)], stroke);
        }
        Icon::Info => {
            let radius = min_dim * 0.40;
            painter.circle_stroke(rect.center(), radius, stroke);
            painter.circle_filled(p(0.50, 0.33), min_dim * 0.06, color);
            painter.line_segment([p(0.50, 0.47), p(0.50, 0.71)], stroke);
        }
        Icon::Quit => {
            painter.line_segment([p(0.46, 0.16), p(0.20, 0.16)], stroke);
            painter.line_segment([p(0.20, 0.16), p(0.20, 0.84)], stroke);
            painter.line_segment([p(0.20, 0.84), p(0.46, 0.84)], stroke);
            painter.line_segment([p(0.42, 0.50), p(0.84, 0.50)], stroke);
            painter.line_segment([p(0.68, 0.34), p(0.84, 0.50)], stroke);
            painter.line_segment([p(0.68, 0.66), p(0.84, 0.50)], stroke);
        }
        Icon::Settings => {
            let center = rect.center();
            painter.circle_stroke(center, min_dim * 0.24, stroke);
            for i in 0..8 {
                let angle = (i as f32) * std::f32::consts::FRAC_PI_4;
                let dir = Vec2::new(angle.cos(), angle.sin());
                painter.line_segment(
                    [
                        center + dir * (min_dim * 0.29),
                        center + dir * (min_dim * 0.42),
                    ],
                    stroke,
                );
            }
        }
        Icon::Search => {
            let lens_center = p(0.44, 0.44);
            painter.circle_stroke(lens_center, min_dim * 0.24, stroke);
            painter.line_segment([p(0.62, 0.62), p(0.84, 0.84)], stroke);
        }
        Icon::Close => {
            painter.line_segment([p(0.24, 0.24), p(0.76, 0.76)], stroke);
            painter.line_segment([p(0.76, 0.24), p(0.24, 0.76)], stroke);
        }
        Icon::Undo => {
            painter.line_segment([p(0.18, 0.38), p(0.64, 0.38)], stroke);
            painter.line_segment([p(0.64, 0.38), p(0.82, 0.50)], stroke);
            painter.line_segment([p(0.82, 0.50), p(0.82, 0.70)], stroke);
            painter.line_segment([p(0.82, 0.70), p(0.64, 0.80)], stroke);
            painter.line_segment([p(0.64, 0.80), p(0.36, 0.80)], stroke);
            painter.line_segment([p(0.34, 0.22), p(0.18, 0.38)], stroke);
            painter.line_segment([p(0.34, 0.54), p(0.18, 0.38)], stroke);
        }
        Icon::Redo => {
            painter.line_segment([p(0.82, 0.38), p(0.36, 0.38)], stroke);
            painter.line_segment([p(0.36, 0.38), p(0.18, 0.50)], stroke);
            painter.line_segment([p(0.18, 0.50), p(0.18, 0.70)], stroke);
            painter.line_segment([p(0.18, 0.70), p(0.36, 0.80)], stroke);
            painter.line_segment([p(0.36, 0.80), p(0.64, 0.80)], stroke);
            painter.line_segment([p(0.66, 0.22), p(0.82, 0.38)], stroke);
            painter.line_segment([p(0.66, 0.54), p(0.82, 0.38)], stroke);
        }
        Icon::History => {
            painter.circle_stroke(rect.center(), min_dim * 0.38, stroke);
            painter.line_segment([p(0.50, 0.26), p(0.50, 0.52)], stroke);
            painter.line_segment([p(0.50, 0.52), p(0.68, 0.62)], stroke);
        }
        Icon::Keyboard => {
            let body = Rect::from_min_max(p(0.08, 0.26), p(0.92, 0.76));
            painter.rect_stroke(body, CornerRadius::same(2), stroke, StrokeKind::Inside);
            for nx in [0.24, 0.41, 0.59, 0.76] {
                painter.circle_filled(p(nx, 0.44), min_dim * 0.045, color);
            }
            painter.line_segment([p(0.28, 0.62), p(0.72, 0.62)], stroke);
        }
        Icon::Command => {
            let frame = Rect::from_min_max(p(0.10, 0.18), p(0.90, 0.82));
            painter.rect_stroke(frame, CornerRadius::same(2), stroke, StrokeKind::Inside);
            painter.line_segment([p(0.28, 0.38), p(0.46, 0.50)], stroke);
            painter.line_segment([p(0.46, 0.50), p(0.28, 0.62)], stroke);
            painter.line_segment([p(0.52, 0.62), p(0.72, 0.62)], stroke);
        }
        Icon::Warning => {
            let tri = [p(0.50, 0.14), p(0.90, 0.84), p(0.10, 0.84)];
            painter.line_segment([tri[0], tri[1]], stroke);
            painter.line_segment([tri[1], tri[2]], stroke);
            painter.line_segment([tri[2], tri[0]], stroke);
            painter.line_segment([p(0.50, 0.38), p(0.50, 0.59)], stroke);
            painter.circle_filled(p(0.50, 0.72), min_dim * 0.055, color);
        }
        Icon::Plus => {
            painter.line_segment([p(0.50, 0.20), p(0.50, 0.80)], stroke);
            painter.line_segment([p(0.20, 0.50), p(0.80, 0.50)], stroke);
        }
        Icon::Folder => {
            let tab = [
                p(0.12, 0.30),
                p(0.40, 0.30),
                p(0.48, 0.40),
                p(0.88, 0.40),
                p(0.88, 0.78),
                p(0.12, 0.78),
                p(0.12, 0.30),
            ];
            for pair in tab.windows(2) {
                painter.line_segment([pair[0], pair[1]], stroke);
            }
        }
        Icon::Save => {
            let body = Rect::from_min_max(p(0.16, 0.16), p(0.84, 0.84));
            painter.rect_stroke(body, CornerRadius::same(2), stroke, StrokeKind::Inside);
            let slot = Rect::from_min_max(p(0.30, 0.16), p(0.68, 0.40));
            painter.rect_stroke(slot, CornerRadius::ZERO, stroke, StrokeKind::Inside);
            let label = Rect::from_min_max(p(0.28, 0.56), p(0.72, 0.84));
            painter.rect_stroke(label, CornerRadius::ZERO, stroke, StrokeKind::Inside);
        }
        Icon::Restore => {
            let r = min_dim * 0.34;
            painter.circle_stroke(rect.center(), r, stroke);
            painter.line_segment([p(0.20, 0.22), p(0.20, 0.44)], stroke);
            painter.line_segment([p(0.20, 0.44), p(0.42, 0.44)], stroke);
        }
        Icon::ListView => {
            for ny in [0.28, 0.50, 0.72] {
                painter.circle_filled(p(0.18, ny), min_dim * 0.06, color);
                painter.line_segment([p(0.32, ny), p(0.86, ny)], stroke);
            }
        }
        Icon::GridView => {
            for (x0, y0) in [(0.16, 0.16), (0.56, 0.16), (0.16, 0.56), (0.56, 0.56)] {
                let tile = Rect::from_min_max(p(x0, y0), p(x0 + 0.28, y0 + 0.28));
                painter.rect_stroke(tile, CornerRadius::same(1), stroke, StrokeKind::Inside);
            }
        }
        Icon::Sort => {
            painter.line_segment([p(0.30, 0.20), p(0.30, 0.80)], stroke);
            painter.line_segment([p(0.18, 0.66), p(0.30, 0.80)], stroke);
            painter.line_segment([p(0.42, 0.66), p(0.30, 0.80)], stroke);
            painter.line_segment([p(0.56, 0.28), p(0.86, 0.28)], stroke);
            painter.line_segment([p(0.56, 0.50), p(0.78, 0.50)], stroke);
            painter.line_segment([p(0.56, 0.72), p(0.68, 0.72)], stroke);
        }
        Icon::Audio => {
            for (nx, top, bot) in [
                (0.18, 0.40, 0.60),
                (0.34, 0.24, 0.76),
                (0.50, 0.16, 0.84),
                (0.66, 0.30, 0.70),
                (0.82, 0.42, 0.58),
            ] {
                painter.line_segment([p(nx, top), p(nx, bot)], stroke);
            }
        }
        Icon::ImageFile => {
            let frame = Rect::from_min_max(p(0.12, 0.18), p(0.88, 0.82));
            painter.rect_stroke(frame, CornerRadius::same(2), stroke, StrokeKind::Inside);
            painter.circle_filled(p(0.34, 0.38), min_dim * 0.07, color);
            painter.line_segment([p(0.20, 0.74), p(0.46, 0.50)], stroke);
            painter.line_segment([p(0.46, 0.50), p(0.62, 0.66)], stroke);
            painter.line_segment([p(0.62, 0.66), p(0.74, 0.54)], stroke);
            painter.line_segment([p(0.74, 0.54), p(0.84, 0.74)], stroke);
        }
        Icon::Sequence => {
            let back = Rect::from_min_max(p(0.28, 0.14), p(0.88, 0.62));
            let mid = Rect::from_min_max(p(0.20, 0.24), p(0.80, 0.72));
            let front = Rect::from_min_max(p(0.12, 0.34), p(0.72, 0.82));
            painter.rect_stroke(back, CornerRadius::same(1), stroke, StrokeKind::Inside);
            painter.rect_stroke(mid, CornerRadius::same(1), stroke, StrokeKind::Inside);
            painter.rect_stroke(front, CornerRadius::same(1), stroke, StrokeKind::Inside);
        }
        Icon::Offline => {
            let r = min_dim * 0.36;
            painter.circle_stroke(rect.center(), r, stroke);
            painter.line_segment([p(0.26, 0.74), p(0.74, 0.26)], stroke);
        }
        Icon::Trash => {
            painter.line_segment([p(0.18, 0.28), p(0.82, 0.28)], stroke);
            painter.line_segment([p(0.38, 0.18), p(0.62, 0.18)], stroke);
            let body = Rect::from_min_max(p(0.24, 0.28), p(0.76, 0.84));
            painter.rect_stroke(body, CornerRadius::same(1), stroke, StrokeKind::Inside);
            painter.line_segment([p(0.42, 0.42), p(0.42, 0.72)], stroke);
            painter.line_segment([p(0.58, 0.42), p(0.58, 0.72)], stroke);
        }
        Icon::BinAdd => {
            let tab = [
                p(0.10, 0.28),
                p(0.38, 0.28),
                p(0.46, 0.38),
                p(0.88, 0.38),
                p(0.88, 0.80),
                p(0.10, 0.80),
                p(0.10, 0.28),
            ];
            for pair in tab.windows(2) {
                painter.line_segment([pair[0], pair[1]], stroke);
            }
            painter.line_segment([p(0.50, 0.48), p(0.50, 0.70)], stroke);
            painter.line_segment([p(0.39, 0.59), p(0.61, 0.59)], stroke);
        }
        Icon::Play => {
            let tri = vec![p(0.28, 0.18), p(0.80, 0.50), p(0.28, 0.82)];
            painter.add(Shape::convex_polygon(tri, color, Stroke::NONE));
        }
        Icon::Pause => {
            let left = Rect::from_min_max(p(0.24, 0.20), p(0.42, 0.80));
            let right = Rect::from_min_max(p(0.58, 0.20), p(0.76, 0.80));
            painter.rect_filled(left, CornerRadius::same(1), color);
            painter.rect_filled(right, CornerRadius::same(1), color);
        }
        Icon::StepBack => {
            painter.line_segment([p(0.24, 0.22), p(0.24, 0.78)], stroke);
            let tri = vec![p(0.76, 0.22), p(0.36, 0.50), p(0.76, 0.78)];
            painter.add(Shape::convex_polygon(tri, color, Stroke::NONE));
        }
        Icon::StepForward => {
            let tri = vec![p(0.24, 0.22), p(0.64, 0.50), p(0.24, 0.78)];
            painter.add(Shape::convex_polygon(tri, color, Stroke::NONE));
            painter.line_segment([p(0.76, 0.22), p(0.76, 0.78)], stroke);
        }
        Icon::Fullscreen => {
            painter.line_segment([p(0.16, 0.36), p(0.16, 0.16)], stroke);
            painter.line_segment([p(0.16, 0.16), p(0.36, 0.16)], stroke);
            painter.line_segment([p(0.64, 0.16), p(0.84, 0.16)], stroke);
            painter.line_segment([p(0.84, 0.16), p(0.84, 0.36)], stroke);
            painter.line_segment([p(0.84, 0.64), p(0.84, 0.84)], stroke);
            painter.line_segment([p(0.84, 0.84), p(0.64, 0.84)], stroke);
            painter.line_segment([p(0.36, 0.84), p(0.16, 0.84)], stroke);
            painter.line_segment([p(0.16, 0.84), p(0.16, 0.64)], stroke);
        }
        Icon::ExitFullscreen => {
            painter.line_segment([p(0.36, 0.16), p(0.36, 0.36)], stroke);
            painter.line_segment([p(0.36, 0.36), p(0.16, 0.36)], stroke);
            painter.line_segment([p(0.64, 0.16), p(0.64, 0.36)], stroke);
            painter.line_segment([p(0.64, 0.36), p(0.84, 0.36)], stroke);
            painter.line_segment([p(0.84, 0.64), p(0.64, 0.64)], stroke);
            painter.line_segment([p(0.64, 0.64), p(0.64, 0.84)], stroke);
            painter.line_segment([p(0.16, 0.64), p(0.36, 0.64)], stroke);
            painter.line_segment([p(0.36, 0.64), p(0.36, 0.84)], stroke);
        }
    }
}

/// Allocates a square icon widget of `size` logical pixels and paints `icon`.
pub fn icon_widget(ui: &mut egui::Ui, icon: Icon, size: f32, color: Color32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        paint_icon(ui.painter(), rect, icon, color);
    }
    response
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn all_icons_render_without_panic_in_headless_egui() {
        let ctx = egui::Context::default();
        let all = [
            Icon::KiriMark,
            Icon::Media,
            Icon::Viewer,
            Icon::Inspector,
            Icon::Timeline,
            Icon::Info,
            Icon::Quit,
            Icon::Settings,
            Icon::Search,
            Icon::Close,
            Icon::Undo,
            Icon::Redo,
            Icon::History,
            Icon::Keyboard,
            Icon::Command,
            Icon::Warning,
            Icon::Plus,
            Icon::Folder,
            Icon::Save,
            Icon::Restore,
            Icon::ListView,
            Icon::GridView,
            Icon::Sort,
            Icon::Audio,
            Icon::ImageFile,
            Icon::Sequence,
            Icon::Offline,
            Icon::Trash,
            Icon::BinAdd,
            Icon::Play,
            Icon::Pause,
            Icon::StepBack,
            Icon::StepForward,
            Icon::Fullscreen,
            Icon::ExitFullscreen,
        ];
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            for icon in all {
                let _ = icon_widget(ui, icon, 16.0, Color32::WHITE);
            }
        });
        output.textures_delta.clear();
    }
}
