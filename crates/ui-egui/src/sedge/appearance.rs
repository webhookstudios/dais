//! The theme menu shared by the title bar and the File tab: light or dark, then the 12 Sedge
//! palettes, each previewed while the pointer is on it.

use egui::{Rect, Sense, vec2};
use serde_json::json;

use crate::SlideApp;
use crate::theme::{self, Brightness, Tokens};

/// One palette row; true when clicked.
fn palette_row(ui: &mut egui::Ui, id: &str, active: bool, dark: bool) -> bool {
    let t = Tokens::get(ui.ctx());
    let label = theme::palette_label(id);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width().max(180.0), 26.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, active, label));
    let p = ui.painter();
    if resp.hovered() || active || resp.has_focus() {
        p.rect_filled(rect, 6.0, if resp.hovered() || resp.has_focus() { t.hover } else { t.selected });
    }
    let dot = egui::pos2(rect.left() + 14.0, rect.center().y);
    p.circle_filled(dot, 6.0, theme::palette_swatch(id, dark));
    p.circle_stroke(dot, 6.0, egui::Stroke::new(1.0, t.border));
    p.text(
        egui::pos2(rect.left() + 28.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        if active { theme::bold(13.0) } else { theme::font(13.0) },
        t.text,
    );
    if active {
        p.text(egui::pos2(rect.right() - 12.0, rect.center().y), egui::Align2::CENTER_CENTER, "✓", theme::bold(13.0), t.text);
    }
    if resp.hovered() {
        crate::sedge::theme_preview::show(ui.ctx(), id, dark, rect);
    }
    resp.clicked()
}

/// The menu body: Light / Dark, then the palettes.
pub fn menu(app: &mut SlideApp, ui: &mut egui::Ui) {
    ui.set_min_width(200.0);
    let dark = app.ui.brightness == Brightness::Dark;
    ui.label(egui::RichText::new("Mode").font(theme::bold(12.0)));
    ui.horizontal(|ui| {
        for (on, label) in [(false, "Light"), (true, "Dark")] {
            if ui.add(egui::Button::selectable(dark == on, label)).clicked() {
                let _ = app.run("view.dark", json!({"on": on}));
            }
        }
    });
    ui.separator();
    ui.label(egui::RichText::new("Theme").font(theme::bold(12.0)));
    let mut picked = None;
    for (id, ..) in theme::SEDGE_THEMES {
        if palette_row(ui, id, app.ui.palette == *id, dark) {
            picked = Some(*id);
        }
    }
    if let Some(id) = picked {
        let _ = app.run("view.palette", json!({"palette": id}));
        ui.close();
    }
    follow_rows(app, ui);
}

/// "Apply to all apps" (`view.followShared`) with how many apps follow the shared look, and a way
/// to Grove's Appearance page when Grove is installed. Nothing before the follower has started.
fn follow_rows(app: &mut SlideApp, ui: &mut egui::Ui) {
    let Some((on, following, grove)) = app.follow_state() else { return };
    let t = Tokens::get(ui.ctx());
    ui.separator();
    let mut value = on;
    if ui.checkbox(&mut value, "Apply to all apps").changed() {
        let _ = app.run("view.followShared", json!({"on": value}));
    }
    let note = match (on, following) {
        (false, _) => "Dais keeps its own look".to_string(),
        (true, 0 | 1) => "Only Dais so far".to_string(),
        (true, n) => format!("{n} apps follow it"),
    };
    ui.label(egui::RichText::new(note).font(theme::font(11.5)).color(t.text_dim));
    if grove && ui.link("Manage in Grove…").clicked() {
        let _ = app.run("view.openGrove", json!({}));
        ui.close();
    }
}

/// A round swatch button in the current accent that opens [`menu`].
pub fn button(app: &mut SlideApp, ui: &mut egui::Ui, size: f32) {
    let t = Tokens::get(ui.ctx());
    let tip = format!("Theme: {}", theme::palette_label(&app.ui.palette));
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &tip));
    if resp.hovered() {
        ui.painter().rect_filled(rect, 6.0, t.hover);
    }
    let c = Rect::from_center_size(rect.center(), vec2(14.0, 14.0));
    ui.painter().circle_filled(c.center(), 7.0, t.accent);
    ui.painter().circle_stroke(c.center(), 7.0, egui::Stroke::new(1.0, t.border));
    let resp = resp.on_hover_text(&tip);
    egui::Popup::menu(&resp).id(resp.id.with("sedge_theme_menu")).show(|ui| menu(app, ui));
}
