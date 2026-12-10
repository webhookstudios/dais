//! Quill's icons (`icons/quill/*.svg`, drawn for Quill by Webhook Studios, MIT OR Apache-2.0),
//! used for every Dais icon that means the same thing, so the Sedge apps look alike. Each SVG
//! draws in `currentColor` (the theme's ink) with an accent (the theme's accent); it is rendered
//! with resvg at the button's pixel size and cached.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{Color32, ColorImage, Painter, Rect, TextureHandle, pos2};

use super::Icon;

/// Quill's accent colour as written in the SVGs, replaced by the theme's accent.
const SVG_ACCENT: &str = "#1E6FD9";

/// Dais icons drawn with Quill's SVG instead, so the two apps share their look where they mean the same thing.
const BY_ICON: &[(Icon, &str)] = &[
    (Icon::Paste, "paste"),
    (Icon::Cut, "cut"),
    (Icon::Copy, "copy"),
    (Icon::Bold, "bold"),
    (Icon::Italic, "italic"),
    (Icon::Underline, "underline"),
    (Icon::Superscript, "superscript"),
    (Icon::Subscript, "subscript"),
    (Icon::Highlight, "highlight"),
    (Icon::FontColor, "fontcolor"),
    (Icon::Bullets, "bullets"),
    (Icon::Numbering, "numbering"),
    (Icon::LineSpacing, "lineSpacing"),
    (Icon::Columns, "columns"),
    (Icon::AlignLeft, "alignLeft"),
    (Icon::AlignCenter, "alignCenter"),
    (Icon::AlignRight, "alignRight"),
    (Icon::Justify, "justify"),
    (Icon::TextDirection, "textDirection"),
    (Icon::AlignText, "alignText"),
    (Icon::Shapes, "shapes"),
    (Icon::ShapeEffects, "shapeEffects"),
    (Icon::TextFill, "textFill"),
    (Icon::TextOutline, "textOutline"),
    (Icon::Table, "table"),
    (Icon::Picture, "picture"),
    (Icon::Screenshot, "screenshot"),
    (Icon::Icons, "icons"),
    (Icon::Models3d, "models3d"),
    (Icon::SmartArt, "smartArt"),
    (Icon::Chart, "chart"),
    (Icon::Zoom, "zoom"),
    (Icon::Link, "link"),
    (Icon::Comment, "comment"),
    (Icon::TextBox, "textBox"),
    (Icon::WordArt, "wordArt"),
    (Icon::DateTime, "dateTime"),
    (Icon::Object, "object"),
    (Icon::Equation, "equation"),
    (Icon::Symbol, "symbol"),
    (Icon::Video, "video"),
    (Icon::Pen, "pen"),
    (Icon::Pencil, "pencil"),
    (Icon::Eraser, "eraser"),
    (Icon::InkToShape, "inkToShape"),
    (Icon::InkToMath, "inkToMath"),
    (Icon::Ruler, "ruler"),
    (Icon::Themes, "themes"),
    (Icon::Colors, "colors"),
    (Icon::Fonts, "fonts"),
    (Icon::Preview, "preview"),
    (Icon::Spelling, "spelling"),
    (Icon::Thesaurus, "thesaurus"),
    (Icon::Accessibility, "accessibility"),
    (Icon::Translate, "translate"),
    (Icon::Language, "language"),
    (Icon::NewComment, "newComment"),
    (Icon::DeleteComment, "deleteComment"),
    (Icon::PrevComment, "prevComment"),
    (Icon::NextComment, "nextComment"),
    (Icon::ShowComments, "showComments"),
    (Icon::Compare, "compare"),
    (Icon::Gridlines, "gridlines"),
    (Icon::NewWindow, "newWindow"),
    (Icon::Macros, "macros"),
    (Icon::BringForward, "bringForward"),
    (Icon::SendBackward, "sendBackward"),
    (Icon::Group, "group"),
    (Icon::SelectionPane, "selectionPane"),
    (Icon::Rotate, "rotate"),
    (Icon::Crop, "crop"),
    (Icon::AltText, "altText"),
    (Icon::InsertAbove, "insertAbove"),
    (Icon::InsertBelow, "insertBelow"),
    (Icon::InsertLeft, "insertLeft"),
    (Icon::InsertRight, "insertRight"),
    (Icon::DeleteTable, "deleteTable"),
    (Icon::SplitCells, "splitCells"),
    (Icon::Borders, "borders"),
    (Icon::Shading, "shading"),
    (Icon::ChangeChartType, "changeChartType"),
    (Icon::Bookmark, "bookmark"),
    (Icon::Save, "save"),
    (Icon::Undo, "undo"),
    (Icon::Redo, "redo"),
    (Icon::More, "more"),
    (Icon::Search, "search"),
    (Icon::Share, "share"),
    (Icon::File, "file"),
    (Icon::Folder, "folder"),
    (Icon::Export, "export"),
    (Icon::Print, "print"),
    (Icon::Help, "help"),
    (Icon::Assistant, "assistant"),
    (Icon::Info, "info"),
    (Icon::Close, "close"),
    (Icon::Check, "check"),
    (Icon::Plus, "plus"),
    (Icon::Minus, "minus"),
    (Icon::ChevronDown, "chevronDown"),
    (Icon::ChevronUp, "chevronUp"),
    (Icon::ChevronLeft, "chevronLeft"),
    (Icon::ChevronRight, "chevronRight"),
    (Icon::Pin, "pin"),
    (Icon::SaveAs, "saveAs"),
    (Icon::ZoomIn, "zoomIn"),
    (Icon::ZoomOut, "zoomOut"),
    (Icon::FormatPainter, "painter"),
    (Icon::Strikethrough, "strike"),
    (Icon::FontGrow, "grow"),
    (Icon::FontShrink, "shrink"),
    (Icon::ChangeCase, "case"),
    (Icon::ClearFormatting, "clear"),
    (Icon::IncreaseIndent, "indent"),
    (Icon::DecreaseIndent, "outdent"),
    (Icon::HeaderFooter, "header"),
    (Icon::SlideNumber, "pageNumber"),
    (Icon::LassoSelect, "lasso"),
    (Icon::Settings, "options"),
    (Icon::Lock, "protect"),
    (Icon::NewFile, "blankPage"),
    (Icon::OpenFolder, "open"),
    (Icon::Account, "user"),
    (Icon::ViewOutline, "outline"),
    (Icon::ViewReading, "readMode"),
    (Icon::Play, "replayPlay"),
    (Icon::Pause, "replayPause"),
    (Icon::MergeCells, "merge"),
    (Icon::EditData, "chartData"),
    (Icon::CommentsBubble, "comment"),
    (Icon::TextEffects, "effects"),
    (Icon::Image, "picture"),
    (Icon::Sparkle, "assistant"),
];

/// Every SVG kept, by name.
const FILES: &[(&str, &str)] = &[
    ("accessibility", include_str!("../../icons/quill/accessibility.svg")),
    ("alignCenter", include_str!("../../icons/quill/alignCenter.svg")),
    ("alignLeft", include_str!("../../icons/quill/alignLeft.svg")),
    ("alignRight", include_str!("../../icons/quill/alignRight.svg")),
    ("alignText", include_str!("../../icons/quill/alignText.svg")),
    ("altText", include_str!("../../icons/quill/altText.svg")),
    ("assistant", include_str!("../../icons/quill/assistant.svg")),
    ("blankPage", include_str!("../../icons/quill/blankPage.svg")),
    ("bold", include_str!("../../icons/quill/bold.svg")),
    ("bookmark", include_str!("../../icons/quill/bookmark.svg")),
    ("borders", include_str!("../../icons/quill/borders.svg")),
    ("bringForward", include_str!("../../icons/quill/bringForward.svg")),
    ("bullets", include_str!("../../icons/quill/bullets.svg")),
    ("case", include_str!("../../icons/quill/case.svg")),
    ("changeChartType", include_str!("../../icons/quill/changeChartType.svg")),
    ("chart", include_str!("../../icons/quill/chart.svg")),
    ("chartData", include_str!("../../icons/quill/chartData.svg")),
    ("check", include_str!("../../icons/quill/check.svg")),
    ("chevronDown", include_str!("../../icons/quill/chevronDown.svg")),
    ("chevronLeft", include_str!("../../icons/quill/chevronLeft.svg")),
    ("chevronRight", include_str!("../../icons/quill/chevronRight.svg")),
    ("chevronUp", include_str!("../../icons/quill/chevronUp.svg")),
    ("clear", include_str!("../../icons/quill/clear.svg")),
    ("close", include_str!("../../icons/quill/close.svg")),
    ("colors", include_str!("../../icons/quill/colors.svg")),
    ("columns", include_str!("../../icons/quill/columns.svg")),
    ("comment", include_str!("../../icons/quill/comment.svg")),
    ("compare", include_str!("../../icons/quill/compare.svg")),
    ("copy", include_str!("../../icons/quill/copy.svg")),
    ("crop", include_str!("../../icons/quill/crop.svg")),
    ("cut", include_str!("../../icons/quill/cut.svg")),
    ("dateTime", include_str!("../../icons/quill/dateTime.svg")),
    ("deleteComment", include_str!("../../icons/quill/deleteComment.svg")),
    ("deleteTable", include_str!("../../icons/quill/deleteTable.svg")),
    ("draw", include_str!("../../icons/quill/draw.svg")),
    ("effects", include_str!("../../icons/quill/effects.svg")),
    ("equation", include_str!("../../icons/quill/equation.svg")),
    ("eraser", include_str!("../../icons/quill/eraser.svg")),
    ("export", include_str!("../../icons/quill/export.svg")),
    ("file", include_str!("../../icons/quill/file.svg")),
    ("folder", include_str!("../../icons/quill/folder.svg")),
    ("fontcolor", include_str!("../../icons/quill/fontcolor.svg")),
    ("fonts", include_str!("../../icons/quill/fonts.svg")),
    ("formatPanel", include_str!("../../icons/quill/formatPanel.svg")),
    ("gridlines", include_str!("../../icons/quill/gridlines.svg")),
    ("group", include_str!("../../icons/quill/group.svg")),
    ("grow", include_str!("../../icons/quill/grow.svg")),
    ("header", include_str!("../../icons/quill/header.svg")),
    ("help", include_str!("../../icons/quill/help.svg")),
    ("highlight", include_str!("../../icons/quill/highlight.svg")),
    ("icons", include_str!("../../icons/quill/icons.svg")),
    ("indent", include_str!("../../icons/quill/indent.svg")),
    ("info", include_str!("../../icons/quill/info.svg")),
    ("inkToMath", include_str!("../../icons/quill/inkToMath.svg")),
    ("inkToShape", include_str!("../../icons/quill/inkToShape.svg")),
    ("insertAbove", include_str!("../../icons/quill/insertAbove.svg")),
    ("insertBelow", include_str!("../../icons/quill/insertBelow.svg")),
    ("insertLeft", include_str!("../../icons/quill/insertLeft.svg")),
    ("insertPanel", include_str!("../../icons/quill/insertPanel.svg")),
    ("insertRight", include_str!("../../icons/quill/insertRight.svg")),
    ("italic", include_str!("../../icons/quill/italic.svg")),
    ("justify", include_str!("../../icons/quill/justify.svg")),
    ("language", include_str!("../../icons/quill/language.svg")),
    ("lasso", include_str!("../../icons/quill/lasso.svg")),
    ("lineSpacing", include_str!("../../icons/quill/lineSpacing.svg")),
    ("link", include_str!("../../icons/quill/link.svg")),
    ("macros", include_str!("../../icons/quill/macros.svg")),
    ("merge", include_str!("../../icons/quill/merge.svg")),
    ("minus", include_str!("../../icons/quill/minus.svg")),
    ("models3d", include_str!("../../icons/quill/models3d.svg")),
    ("more", include_str!("../../icons/quill/more.svg")),
    ("newComment", include_str!("../../icons/quill/newComment.svg")),
    ("newWindow", include_str!("../../icons/quill/newWindow.svg")),
    ("nextComment", include_str!("../../icons/quill/nextComment.svg")),
    ("numbering", include_str!("../../icons/quill/numbering.svg")),
    ("object", include_str!("../../icons/quill/object.svg")),
    ("open", include_str!("../../icons/quill/open.svg")),
    ("options", include_str!("../../icons/quill/options.svg")),
    ("outdent", include_str!("../../icons/quill/outdent.svg")),
    ("outline", include_str!("../../icons/quill/outline.svg")),
    ("pageNumber", include_str!("../../icons/quill/pageNumber.svg")),
    ("painter", include_str!("../../icons/quill/painter.svg")),
    ("paste", include_str!("../../icons/quill/paste.svg")),
    ("pen", include_str!("../../icons/quill/pen.svg")),
    ("pencil", include_str!("../../icons/quill/pencil.svg")),
    ("picture", include_str!("../../icons/quill/picture.svg")),
    ("pin", include_str!("../../icons/quill/pin.svg")),
    ("plus", include_str!("../../icons/quill/plus.svg")),
    ("prevComment", include_str!("../../icons/quill/prevComment.svg")),
    ("preview", include_str!("../../icons/quill/preview.svg")),
    ("print", include_str!("../../icons/quill/print.svg")),
    ("protect", include_str!("../../icons/quill/protect.svg")),
    ("railTemplates", include_str!("../../icons/quill/railTemplates.svg")),
    ("railView", include_str!("../../icons/quill/railView.svg")),
    ("readMode", include_str!("../../icons/quill/readMode.svg")),
    ("redo", include_str!("../../icons/quill/redo.svg")),
    ("replayPause", include_str!("../../icons/quill/replayPause.svg")),
    ("replayPlay", include_str!("../../icons/quill/replayPlay.svg")),
    ("rotate", include_str!("../../icons/quill/rotate.svg")),
    ("ruler", include_str!("../../icons/quill/ruler.svg")),
    ("save", include_str!("../../icons/quill/save.svg")),
    ("saveAs", include_str!("../../icons/quill/saveAs.svg")),
    ("screenshot", include_str!("../../icons/quill/screenshot.svg")),
    ("search", include_str!("../../icons/quill/search.svg")),
    ("selectionPane", include_str!("../../icons/quill/selectionPane.svg")),
    ("sendBackward", include_str!("../../icons/quill/sendBackward.svg")),
    ("shading", include_str!("../../icons/quill/shading.svg")),
    ("shapeEffects", include_str!("../../icons/quill/shapeEffects.svg")),
    ("shapes", include_str!("../../icons/quill/shapes.svg")),
    ("share", include_str!("../../icons/quill/share.svg")),
    ("showComments", include_str!("../../icons/quill/showComments.svg")),
    ("shrink", include_str!("../../icons/quill/shrink.svg")),
    ("smartArt", include_str!("../../icons/quill/smartArt.svg")),
    ("spelling", include_str!("../../icons/quill/spelling.svg")),
    ("splitCells", include_str!("../../icons/quill/splitCells.svg")),
    ("strike", include_str!("../../icons/quill/strike.svg")),
    ("subscript", include_str!("../../icons/quill/subscript.svg")),
    ("superscript", include_str!("../../icons/quill/superscript.svg")),
    ("symbol", include_str!("../../icons/quill/symbol.svg")),
    ("table", include_str!("../../icons/quill/table.svg")),
    ("textBox", include_str!("../../icons/quill/textBox.svg")),
    ("textDirection", include_str!("../../icons/quill/textDirection.svg")),
    ("textFill", include_str!("../../icons/quill/textFill.svg")),
    ("textOutline", include_str!("../../icons/quill/textOutline.svg")),
    ("themes", include_str!("../../icons/quill/themes.svg")),
    ("thesaurus", include_str!("../../icons/quill/thesaurus.svg")),
    ("translate", include_str!("../../icons/quill/translate.svg")),
    ("underline", include_str!("../../icons/quill/underline.svg")),
    ("undo", include_str!("../../icons/quill/undo.svg")),
    ("user", include_str!("../../icons/quill/user.svg")),
    ("video", include_str!("../../icons/quill/video.svg")),
    ("wordArt", include_str!("../../icons/quill/wordArt.svg")),
    ("zoom", include_str!("../../icons/quill/zoom.svg")),
    ("zoomIn", include_str!("../../icons/quill/zoomIn.svg")),
    ("zoomOut", include_str!("../../icons/quill/zoomOut.svg")),
];

/// The Quill icon drawn for `icon`, if any.
pub fn name_for(icon: Icon) -> Option<&'static str> {
    BY_ICON.iter().find(|(i, _)| *i == icon).map(|(_, n)| *n)
}

fn source(name: &str) -> Option<&'static str> {
    FILES.iter().find(|(n, _)| *n == name).map(|(_, s)| *s)
}

fn hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

/// The SVG `name` drawn `px` pixels square in `ink` and `accent`.
fn render(name: &str, px: u32, ink: Color32, accent: Color32) -> Option<ColorImage> {
    let svg =
        source(name)?.replace("currentColor", &hex(ink)).replace(SVG_ACCENT, &hex(accent)).replace(&SVG_ACCENT.to_ascii_lowercase(), &hex(accent));
    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(px, px)?;
    let size = tree.size();
    let scale = px as f32 / size.width().max(size.height()).max(1.0);
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    // tiny-skia keeps premultiplied pixels, as egui's ColorImage wants.
    let pixels = pixmap.pixels().iter().map(|p| Color32::from_rgba_premultiplied(p.red(), p.green(), p.blue(), p.alpha())).collect();
    Some(ColorImage::new([px as usize, px as usize], pixels))
}

#[derive(Clone, Default)]
struct Cache(Arc<std::sync::Mutex<HashMap<(String, u32, [u8; 4], [u8; 4]), Option<TextureHandle>>>>);

/// Paints Quill's SVG `name` centred in `rect`. False when there is no such SVG (the caller then
/// draws its own icon).
pub fn paint_named(painter: &Painter, rect: Rect, name: &str, ink: Color32, disabled: bool) -> bool {
    if source(name).is_none() {
        return false;
    }
    let size = rect.width().min(rect.height());
    if !size.is_finite() || size <= 0.5 {
        return true;
    }
    let ctx = painter.ctx();
    let px = ((size * ctx.pixels_per_point()).round() as u32).clamp(8, 256);
    let accent = if disabled { ink } else { crate::theme::Tokens::get(ctx).accent };
    let key = (name.to_string(), px, ink.to_array(), accent.to_array());
    let cache = ctx.data_mut(|d| d.get_temp_mut_or_default::<Cache>(egui::Id::NULL).clone());
    let tex = {
        let Ok(mut map) = cache.0.lock() else { return false };
        map.entry(key.clone())
            .or_insert_with(|| {
                render(name, px, ink, accent)
                    .map(|img| ctx.load_texture(format!("quill-icon-{}-{px}-{:?}-{:?}", key.0, key.2, key.3), img, egui::TextureOptions::LINEAR))
            })
            .clone()
    };
    let Some(tex) = tex else { return false };
    let at = Rect::from_center_size(rect.center(), egui::vec2(size, size));
    let tint = if disabled { Color32::from_white_alpha(90) } else { Color32::WHITE };
    painter.image(tex.id(), at, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mapped_svg_renders_with_ink_and_accent() {
        for (icon, name) in BY_ICON {
            let img = render(name, 24, Color32::BLACK, Color32::RED).unwrap_or_else(|| panic!("{icon:?} → {name} doesn't render"));
            assert!(img.pixels.iter().any(|p| p.a() > 0), "{name} drew nothing");
        }
        for (name, _) in FILES {
            assert!(render(name, 24, Color32::BLACK, Color32::RED).is_some(), "{name}");
        }
    }

    #[test]
    fn the_assistant_matches_quill() {
        assert_eq!(name_for(Icon::Assistant), Some("assistant"));
    }
}
