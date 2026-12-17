//! The start screen's cards, drawn like the other Sedge apps' (Fireside's albums, Fleece's
//! suggestions): a rounded picture with a soft shadow, its name under it on the left and a dim
//! caption, an accent ring while hovered or focused.

use egui::{Align2, Color32, CornerRadius, Painter, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::theme::{self, Tokens};

/// Corner radius of a card's picture.
pub const RADIUS: u8 = 10;
/// Height a card's name and caption take under its picture.
pub const LABEL_H: f32 = 50.0;

/// Room for a card whose picture is `thumb_w` wide and 16:9, read as a button called `name`.
/// Returns the response and the picture's rect.
pub fn allocate(ui: &mut Ui, thumb_w: f32, name: &str) -> (Response, Rect) {
    let thumb_h = thumb_w * 9.0 / 16.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(thumb_w, thumb_h + LABEL_H), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    (resp, Rect::from_min_size(rect.min, vec2(thumb_w, thumb_h)))
}

/// Before the picture: its shadow, a little stronger while `lit`.
pub fn under(p: &Painter, thumb: Rect, lit: bool, t: &Tokens) {
    let shadow = egui::epaint::Shadow {
        offset: [0, if lit { 6 } else { 2 }],
        blur: if lit { 18 } else { 8 },
        spread: 0,
        color: if lit { t.shadow } else { t.shadow.gamma_multiply(0.6) },
    };
    p.add(shadow.as_shape(thumb, CornerRadius::same(RADIUS)));
}

/// After the picture: rounds its corners off against the page colour `bg`, rings it in the accent
/// while `lit`, and writes `name` and `caption` under it.
pub fn over(p: &Painter, thumb: Rect, lit: bool, bg: Color32, name: &str, caption: &str, t: &Tokens) {
    // The picture is drawn square; a band of the page's colour rounds its corners.
    p.rect_stroke(thumb.expand(4.0), CornerRadius::same(RADIUS + 4), Stroke::new(4.0, bg), StrokeKind::Inside);
    let ring = if lit { Stroke::new(2.0, t.accent) } else { Stroke::new(1.0, t.border.gamma_multiply(0.7)) };
    p.rect_stroke(thumb, CornerRadius::same(RADIUS), ring, StrokeKind::Outside);
    let galley = p.layout(name.to_string(), theme::medium(13.0), t.text, thumb.width());
    let name_h = galley.size().y.min(18.0);
    p.galley(pos2(thumb.left() + 2.0, thumb.bottom() + 10.0), galley, t.text);
    if !caption.is_empty() {
        p.text(pos2(thumb.left() + 2.0, thumb.bottom() + 14.0 + name_h), Align2::LEFT_TOP, caption, theme::font(11.5), t.text_dim);
    }
}

/// A plain picture for a card: `fill` with nothing on it (a blank presentation).
pub fn plain(p: &Painter, thumb: Rect, fill: Color32) {
    p.rect_filled(thumb, CornerRadius::same(RADIUS), fill);
}

/// Whether a card is lit: hovered, or focused from the keyboard.
pub fn lit(resp: &Response) -> bool {
    resp.hovered() || resp.has_focus()
}

/// Gap between cards in a row.
pub const GAP: f32 = 20.0;

/// How many cards fit across `width` and how wide each is: as many as fit at `min_w` or wider,
/// sharing the row, none wider than `max_w`.
pub fn fit(width: f32, min_w: f32, max_w: f32) -> (usize, f32) {
    // A little slack: egui rounds each card to whole pixels, and a row that is exactly full wraps.
    let width = width - 4.0;
    let cols = (((width + GAP) / (min_w + GAP)).floor() as usize).max(1);
    let w = ((width - GAP * (cols as f32 - 1.0)) / cols as f32).min(max_w);
    (cols, w.max(1.0))
}
