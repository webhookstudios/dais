//! A miniature of Dais in a Sedge palette, shown beside a hovered palette row.

use egui::{Color32, Pos2, Rect, Stroke, vec2};

use crate::theme::{self, Tokens};

/// Shows Dais in palette `id` beside `row` (a menu row the pointer is on).
pub fn show(ctx: &egui::Context, id: &str, dark: bool, row: Rect) {
    let t = Tokens::for_palette(id, dark);
    let size = vec2(256.0, 168.0);
    let screen = ctx.content_rect();
    let x = if row.right() + 14.0 + size.x <= screen.right() { row.right() + 14.0 } else { row.left() - 14.0 - size.x };
    let at = Pos2::new(x.max(screen.left() + 4.0), (row.top() - 40.0).clamp(screen.top() + 4.0, (screen.bottom() - size.y - 4.0).max(screen.top())));
    egui::Area::new(egui::Id::unique("sedge.themePreview")).order(egui::Order::Tooltip).fixed_pos(at).interactable(false).show(ctx, |ui| {
        let (frame, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(frame.expand(1.0), 9.0, t.border);
        p.rect_filled(frame, 8.0, t.chrome);
        // Title bar: name and the Present pill.
        let bar = Rect::from_min_size(frame.min, vec2(size.x, 18.0));
        p.text(bar.center(), egui::Align2::CENTER_CENTER, theme::palette_label(id), theme::medium(9.5), t.text);
        p.rect_filled(Rect::from_min_size(Pos2::new(frame.right() - 40.0, frame.top() + 4.0), vec2(32.0, 10.0)), 5.0, t.accent);
        // Toolbar card with icon dots.
        let tools = Rect::from_min_size(Pos2::new(frame.left() + 6.0, bar.bottom()), vec2(size.x - 12.0, 18.0));
        p.rect_filled(tools, 5.0, t.card);
        for i in 0..10 {
            let c = if i == 0 { t.accent } else { t.text_dim };
            p.rect_filled(Rect::from_center_size(Pos2::new(tools.left() + 12.0 + i as f32 * 15.0, tools.center().y), vec2(8.0, 6.0)), 1.5, c);
        }
        // Slide strip, canvas and slide.
        let body = Rect::from_min_max(Pos2::new(frame.left(), tools.bottom() + 5.0), frame.max - vec2(0.0, 6.0));
        let strip = Rect::from_min_size(body.min + vec2(6.0, 0.0), vec2(44.0, body.height()));
        for i in 0..4 {
            let r = Rect::from_min_size(strip.min + vec2(4.0, 4.0 + i as f32 * 27.0), vec2(36.0, 20.0));
            p.rect_filled(r, 2.0, Color32::WHITE);
            if i == 0 {
                p.rect_stroke(r, 2.0, Stroke::new(1.5, t.accent), egui::StrokeKind::Outside);
            }
        }
        let canvas = Rect::from_min_max(Pos2::new(strip.right() + 4.0, body.top()), Pos2::new(body.right() - 6.0, body.bottom()));
        p.rect_filled(canvas, 5.0, t.canvas);
        let w = (canvas.width() - 24.0).min((canvas.height() - 16.0) * 16.0 / 9.0);
        let slide = Rect::from_center_size(canvas.center(), vec2(w, w * 9.0 / 16.0));
        p.rect_filled(slide, 2.0, Color32::WHITE);
        p.rect_filled(Rect::from_min_size(slide.min + vec2(12.0, 14.0), vec2(slide.width() * 0.55, 8.0)), 1.5, Color32::from_gray(40));
        p.rect_filled(Rect::from_min_size(slide.min + vec2(12.0, 27.0), vec2(slide.width() * 0.35, 4.0)), 1.0, t.accent);
        for i in 0..3 {
            p.rect_filled(
                Rect::from_min_size(slide.min + vec2(12.0, 40.0 + i as f32 * 8.0), vec2(slide.width() * 0.7, 3.5)),
                1.0,
                Color32::from_gray(170),
            );
        }
    });
}
