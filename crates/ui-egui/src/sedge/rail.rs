//! The icon rail down the left edge: the Assistant at the top, then one button per toolbar (what the classic ribbon showed as
//! tabs), the selection's own toolbars below a divider, and Templates, Help and the fold arrow at
//! the foot. The open toolbar is marked with an accent pill; every button names itself on hover.

use egui::{CornerRadius, Rect, Sense, Ui, pos2, vec2};
use serde_json::json;

use crate::SlideApp;
use crate::icons::{self, Icon};
use crate::theme::Tokens;

/// The rail's width.
pub const WIDTH: f32 = 48.0;
const BUTTON: f32 = 38.0;

/// Quill's own rail icon for the toolbars that match one of its panels.
pub fn tab_svg(tab: &str) -> Option<&'static str> {
    match tab {
        "Insert" => Some("insertPanel"),
        "Draw" => Some("draw"),
        "View" => Some("railView"),
        _ => None,
    }
}

/// The icon for toolbar `tab`.
pub fn tab_icon(tab: &str) -> Icon {
    match tab {
        "Home" => Icon::Home,
        "Insert" => Icon::Plus,
        "Draw" => Icon::Pen,
        "Design" => Icon::Themes,
        "Transitions" => Icon::Preview,
        "Animations" => Icon::AnimEntrance,
        "Slide Show" => Icon::PlayFromStart,
        "Record" => Icon::Record,
        "Review" => Icon::Spelling,
        "View" => Icon::Eye,
        "Shape Format" => Icon::ShapeFill,
        "Picture Format" => Icon::Picture,
        "Table Design" => Icon::Table,
        "Layout" => Icon::MergeCells,
        "Chart Design" => Icon::Chart,
        "Playback" => Icon::Play,
        "Slide Master" | "Handout Master" | "Notes Master" => Icon::SlideMaster,
        _ => Icon::SmartArt,
    }
}

/// One rail button; clicked → true.
fn button(ui: &mut Ui, (icon, svg): (Icon, Option<&str>), tip: &str, active: bool, contextual: bool) -> bool {
    let t = Tokens::get(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(WIDTH, BUTTON + 2.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, active, tip));
    let b = Rect::from_center_size(rect.center(), vec2(BUTTON, BUTTON));
    let p = ui.painter();
    if active {
        p.rect_filled(b, CornerRadius::same(10), t.selected);
        p.rect_filled(Rect::from_min_size(pos2(rect.left() + 1.0, b.top() + 9.0), vec2(3.0, BUTTON - 18.0)), CornerRadius::same(2), t.accent);
    } else if resp.is_pointer_button_down_on() {
        p.rect_filled(b, CornerRadius::same(10), t.pressed);
    } else if resp.hovered() || resp.has_focus() {
        p.rect_filled(b, CornerRadius::same(10), t.hover);
    }
    let ink = if contextual && !active { t.contextual } else { t.text };
    if !svg.is_some_and(|n| icons::svg::paint_named(p, b.shrink(10.0), n, ink, false)) {
        icons::paint(p, b.shrink(10.0), icon, ink, false);
    }
    let resp = resp.on_hover_text(tip);
    resp.clicked()
}

/// The rail, as a left panel. Shown below the header for an open presentation.
pub fn show(app: &mut SlideApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    egui::Panel::left("sedge_rail").exact_size(WIDTH).resizable(false).frame(egui::Frame::NONE.fill(t.chrome)).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let ctx_tabs = crate::ribbon::contextual(app);
        let mut pick = None;
        ui.add_space(4.0);
        if button(ui, (Icon::Assistant, None), "Assistant", app.ui.pane.as_deref() == Some("assistant"), false) {
            let _ = app.run("view.pane", json!({"pane": "assistant", "toggle": true}));
        }
        let (r, _) = ui.allocate_exact_size(vec2(WIDTH, 9.0), Sense::hover());
        ui.painter().hline(r.x_range().shrink(12.0), r.center().y, egui::Stroke::new(1.0, t.separator));
        for tab in crate::ribbon::TABS {
            let active = app.ui.tab == tab && !app.ui.ribbon_collapsed;
            if button(ui, (tab_icon(tab), tab_svg(tab)), tab, active, false) {
                pick = Some(tab.to_string());
            }
        }
        if !ctx_tabs.is_empty() {
            ui.add_space(4.0);
            let (r, _) = ui.allocate_exact_size(vec2(WIDTH, 9.0), Sense::hover());
            ui.painter().hline(r.x_range().shrink(12.0), r.center().y, egui::Stroke::new(1.0, t.separator));
            for tab in &ctx_tabs {
                let active = app.ui.tab == *tab && !app.ui.ribbon_collapsed;
                if button(ui, (tab_icon(tab), tab_svg(tab)), crate::ribbon::tab_label(tab), active, true) {
                    pick = Some((*tab).to_string());
                }
            }
        }
        // Foot: templates, help, fold.
        let foot_h = 3.0 * (BUTTON + 2.0) + 8.0;
        let free = ui.available_height() - foot_h;
        if free > 0.0 {
            ui.add_space(free);
        }
        if button(ui, (Icon::Grid, Some("railTemplates")), "Templates", app.ui.pane.as_deref() == Some("templates"), false) {
            let _ = app.run("view.pane", json!({"pane": "templates", "toggle": true}));
        }
        if button(ui, (Icon::Help, None), "Help", app.sedge.help.open, false) {
            app.sedge.help.open = !app.sedge.help.open;
        }
        let (icon, tip) =
            if app.ui.ribbon_collapsed { (Icon::Expand, "Show the toolbar (Ctrl+F1)") } else { (Icon::Collapse, "Hide the toolbar (Ctrl+F1)") };
        if button(ui, (icon, None), tip, false, false) {
            let _ = app.run("view.collapseRibbon", json!({}));
        }
        if let Some(tab) = pick {
            if app.ui.tab == tab {
                let _ = app.run("view.collapseRibbon", json!({}));
            } else {
                let _ = app.run("view.tab", json!({"tab": tab}));
            }
        }
    });
}
