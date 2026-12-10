//! The Sedge header bar: main menu, the presentation's name with its save state, Undo, Redo and
//! Search, then Comments, Format, the theme swatch, Export and Present.

use egui::{CornerRadius, Rect, Sense, Stroke, Ui, pos2, vec2};
use serde_json::json;

use crate::SlideApp;
use crate::icons::{self, Icon};
use crate::theme::{self, Tokens};

/// A square icon button (no label; the tip names it and, when greyed out, says what to do first).
pub fn icon_button(ui: &mut Ui, icon: Icon, tip: &str, enabled: bool, on: bool, size: f32) -> egui::Response {
    icon_button_svg(ui, (icon, None), tip, enabled, on, size)
}

/// [`icon_button`] drawing Quill's SVG `svg` when there is one.
pub fn icon_button_svg(ui: &mut Ui, (icon, svg): (Icon, Option<&str>), tip: &str, enabled: bool, on: bool, size: f32) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), if enabled { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, on, tip));
    let fill = if on {
        Some(t.selected)
    } else if enabled && resp.is_pointer_button_down_on() {
        Some(t.pressed)
    } else if enabled && (resp.hovered() || resp.has_focus()) {
        Some(t.hover)
    } else {
        None
    };
    if let Some(c) = fill {
        ui.painter().rect_filled(rect, CornerRadius::same(8), c);
    }
    let inset = (size - 18.0).max(2.0) / 2.0;
    if !svg.is_some_and(|n| icons::svg::paint_named(ui.painter(), rect.shrink(inset), n, t.text, !enabled)) {
        icons::paint(ui.painter(), rect.shrink(inset), icon, t.text, !enabled);
    }
    resp.on_hover_text(tip)
}

/// Three short bars: the main menu's glyph.
fn menu_glyph(ui: &Ui, rect: Rect, ink: egui::Color32) {
    let c = rect.center();
    for dy in [-5.0, 0.0, 5.0] {
        ui.painter().line_segment([pos2(c.x - 7.0, c.y + dy), pos2(c.x + 7.0, c.y + dy)], Stroke::new(1.6, ink));
    }
}

/// What the header says about the file: `Saved`, `Edited` or `Not saved`.
pub fn save_state(app: &SlideApp) -> &'static str {
    match app.session.active() {
        Some(d) if d.path.is_none() => "Not saved",
        Some(d) if d.is_dirty() => "Edited",
        Some(_) => "Saved",
        None => "",
    }
}

/// The main menu's items.
fn main_menu(app: &mut SlideApp, ui: &mut Ui) {
    ui.set_min_width(220.0);
    let has_doc = app.session.active().is_some();
    let item = |ui: &mut Ui, label: &str, enabled: bool| ui.add_enabled(enabled, egui::Button::new(label).min_size(vec2(210.0, 24.0))).clicked();
    if item(ui, "New presentation", true) {
        let _ = app.run("app.backstage", json!({"page": "new"}));
        ui.close();
    }
    if item(ui, "Open…", true) {
        let _ = app.run("app.openDialog", json!({}));
        ui.close();
    }
    if item(ui, "Save", has_doc) {
        app.save();
        ui.close();
    }
    if item(ui, "Save As…", has_doc) {
        let _ = app.run("app.saveAsDialog", json!({}));
        ui.close();
    }
    if item(ui, "Print…", has_doc) {
        let _ = app.run("app.backstage", json!({"page": "print"}));
        ui.close();
    }
    ui.separator();
    if item(ui, "Add a template…", true) {
        app.sedge.templates.add_open = true;
        ui.close();
    }
    ui.menu_button("Theme", |ui| super::appearance::menu(app, ui));
    if item(ui, "Change defaults…", true) {
        app.sedge.setup_open = true;
        ui.close();
    }
    if item(ui, "Preferences…", true) {
        let _ = app.run("app.preferences", json!({}));
        ui.close();
    }
    ui.separator();
    if item(ui, "Help", true) {
        app.sedge.help.open = true;
        ui.close();
    }
    if item(ui, "Search commands…", true) {
        let _ = app.run("app.palette", json!({}));
        ui.close();
    }
    if item(ui, "About Dais", true) {
        let _ = app.run("app.about", json!({}));
        ui.close();
    }
}

/// The header bar (in place of the classic title bar and Quick Access Toolbar).
pub fn show(app: &mut SlideApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let (height, left, control_h) = crate::ribbon::title_geometry(app.integrated_titlebar);
    let height = height.max(42.0);
    let control_h = control_h.max(28.0);
    egui::Panel::top("title_bar").exact_size(height).frame(egui::Frame::NONE.fill(t.chrome)).show(ui, |ui| {
        let rect = ui.max_rect();
        let drag = ui.interact(rect, ui.scope_id().with("titledrag"), Sense::click_and_drag());
        drag.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Window, true, "Window title bar"));
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            let max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
        }
        let has_doc = app.session.active().is_some();
        // Left: menu, name and state, then Undo, Redo and Search.
        let mut l = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_max(pos2(rect.min.x + left, rect.min.y), pos2(rect.center().x + 160.0, rect.max.y)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        l.spacing_mut().item_spacing.x = 4.0;
        let (mr, menu) = l.allocate_exact_size(vec2(control_h, control_h), Sense::click());
        menu.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Main menu"));
        if menu.hovered() || menu.has_focus() {
            l.painter().rect_filled(mr, CornerRadius::same(8), t.hover);
        }
        menu_glyph(&l, mr, t.text);
        let menu = menu.on_hover_text("Main menu");
        egui::Popup::menu(&menu).id(menu.id.with("sedge_main_menu")).show(|ui| main_menu(app, ui));
        l.add_space(6.0);
        let title = app.session.active().map_or_else(|| "Dais".to_string(), |d| d.title().to_string());
        let state = save_state(app);
        let name = l.add(egui::Label::new(egui::RichText::new(&title).font(theme::bold(14.0)).color(t.text)).sense(Sense::click()).truncate());
        if has_doc {
            let name = name.on_hover_text("Name, location and properties");
            if name.clicked() {
                let _ = app.run("app.backstage", json!({"page": "info"}));
            }
            let saved = l.add(egui::Label::new(egui::RichText::new(state).font(theme::font(12.0)).color(t.text_dim)).sense(Sense::click()));
            if saved.on_hover_text(if state == "Saved" { "All changes are saved" } else { "Save (Ctrl+S)" }).clicked() && state != "Saved" {
                app.save();
            }
            l.add_space(12.0);
            let can_undo = dais_engine::cmd::can_undo(&app.session).is_ok();
            let can_redo = dais_engine::cmd::can_redo(&app.session).is_ok();
            if icon_button(&mut l, Icon::Undo, if can_undo { "Undo (Ctrl+Z)" } else { "Undo: nothing to undo yet" }, can_undo, false, control_h)
                .clicked()
            {
                let _ = app.run("edit.undo", json!({}));
            }
            if icon_button(&mut l, Icon::Redo, if can_redo { "Redo (Ctrl+Y)" } else { "Redo: undo something first" }, can_redo, false, control_h)
                .clicked()
            {
                let _ = app.run("edit.redo", json!({}));
            }
            if icon_button(&mut l, Icon::Search, "Find text (Ctrl+F)", true, false, control_h).clicked() {
                let _ = app.run("app.find", json!({}));
            }
        }
        // Right: Present, Export, theme, Format, Comments, Search commands.
        let mut r = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_max(pos2(rect.max.x - 420.0, rect.min.y), pos2(rect.max.x - 10.0, rect.max.y)))
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        r.spacing_mut().item_spacing.x = 6.0;
        let present = r.add_enabled(
            has_doc,
            egui::Button::new(egui::RichText::new("Present").color(t.accent_text).font(theme::bold(13.0)))
                .fill(t.accent)
                .corner_radius(control_h / 2.0)
                .min_size(vec2(88.0, control_h)),
        );
        if present.on_hover_text("Play the slide show from this slide (Shift+F5)").clicked() {
            let from = app.session.active().map(|d| d.selection.slide).unwrap_or(0);
            app.start_show(from, false);
        }
        let export = r.add_enabled(
            has_doc,
            egui::Button::new(egui::RichText::new("Export").font(theme::medium(13.0)).color(t.text))
                .fill(t.card)
                .stroke(Stroke::new(1.0, t.border))
                .corner_radius(control_h / 2.0)
                .min_size(vec2(76.0, control_h)),
        );
        if export.on_hover_text("Save a copy as PDF, PowerPoint, pictures or a GIF").clicked() {
            let _ = app.run("app.exportDialog", json!({}));
        }
        r.add_space(4.0);
        super::appearance::button(app, &mut r, control_h);
        let pane = app.ui.pane.clone();
        if icon_button_svg(
            &mut r,
            (Icon::ShapeFill, Some("formatPanel")),
            if has_doc { "Format pane" } else { "Format pane: open a presentation first" },
            has_doc,
            pane.as_deref() == Some("format"),
            control_h,
        )
        .clicked()
        {
            let _ = app.run("view.pane", json!({"pane": "format", "toggle": true}));
        }
        if icon_button(
            &mut r,
            Icon::CommentsBubble,
            if has_doc { "Comments" } else { "Comments: open a presentation first" },
            has_doc,
            pane.as_deref() == Some("comments"),
            control_h,
        )
        .clicked()
        {
            let _ = app.run("view.pane", json!({"pane": "comments", "toggle": true}));
        }
    });
}
