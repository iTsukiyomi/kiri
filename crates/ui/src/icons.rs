//! Original vector icons for Kiri, drawn cleanly with `egui::Painter`.

use egui::{Color32, CornerRadius, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};

/// Icons used by the Step 01 workspace shell.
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
        ];
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            for icon in all {
                let _ = icon_widget(ui, icon, 16.0, Color32::WHITE);
            }
        });
        output.textures_delta.clear();
    }
}
