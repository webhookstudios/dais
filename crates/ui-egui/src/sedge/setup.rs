//! First-run Setup, later "Change defaults…": Dais's theme and light or dark mode, then what a
//! blank presentation starts with (design, slide shape), the name on comments and the units.
//! Every choice applies as it is picked, through registered commands.

use egui::{CornerRadius, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use serde_json::json;

use crate::SlideApp;
use crate::theme::{self, Brightness, Tokens};

fn heading(ui: &mut Ui, t: &Tokens, text: &str) {
    ui.add_space(10.0);
    ui.label(RichText::new(text).font(theme::bold(14.0)).color(t.text));
    ui.add_space(4.0);
}

/// A small card: a swatch drawing over a label. Clicked → true.
fn card(ui: &mut Ui, label: &str, on: bool, w: f32, paint: impl FnOnce(&egui::Painter, Rect)) -> bool {
    let t = Tokens::get(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 74.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, label));
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(10), if resp.hovered() { t.hover } else { t.card });
    p.rect_stroke(rect, CornerRadius::same(10), Stroke::new(if on { 2.0 } else { 1.0 }, if on { t.accent } else { t.border }), StrokeKind::Inside);
    paint(p, Rect::from_min_size(rect.min + vec2(10.0, 10.0), vec2(w - 20.0, 34.0)));
    p.text(
        pos2(rect.center().x, rect.bottom() - 15.0),
        egui::Align2::CENTER_CENTER,
        label,
        if on { theme::bold(12.0) } else { theme::font(12.0) },
        t.text,
    );
    resp.clicked()
}

/// The Setup window. Opens by itself once, on the first run.
pub fn window(app: &mut SlideApp, ctx: &egui::Context) {
    if !app.ui.setup_done && app.sedge.shell {
        app.ui.setup_done = true;
        app.sedge.setup_open = true;
    }
    if !app.sedge.setup_open {
        return;
    }
    let t = Tokens::get(ctx);
    let mut open = true;
    let mut done = false;
    egui::Window::new("Setup")
        .id(egui::Id::unique("sedge.setup"))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .default_width(560.0)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.set_width(560.0);
            ui.label(RichText::new("Welcome to Dais").font(theme::display(26.0)).color(t.text));
            ui.label(
                RichText::new(
                    "Pick how Dais looks and how new presentations start. You can change all of this later from Change defaults… in the main menu.",
                )
                .color(t.text_dim),
            );
            egui::ScrollArea::vertical().max_height((ctx.content_rect().height() - 200.0).max(240.0)).show(ui, |ui| {
                heading(ui, &t, "Theme");
                let dark = app.ui.brightness == Brightness::Dark;
                let mut pick = None;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    for (id, label, _) in theme::SEDGE_THEMES {
                        let tk = Tokens::for_palette(id, dark);
                        let on = app.ui.palette == *id;
                        if card(ui, label, on, 84.0, |p, r| {
                            p.rect_filled(r, CornerRadius::same(6), tk.chrome);
                            p.rect_filled(Rect::from_min_size(r.min + vec2(4.0, 4.0), vec2(r.width() * 0.3, r.height() - 8.0)), 3.0, tk.card);
                            p.circle_filled(pos2(r.right() - 12.0, r.center().y), 7.0, tk.accent);
                        }) {
                            pick = Some(*id);
                        }
                    }
                });
                if let Some(id) = pick {
                    let _ = app.run("view.palette", json!({"palette": id}));
                }
                heading(ui, &t, "Mode");
                ui.horizontal(|ui| {
                    for (on, label) in [(false, "Light"), (true, "Dark")] {
                        let tk = Tokens::for_palette(&app.ui.palette, on);
                        if card(ui, label, dark == on, 120.0, |p, r| {
                            p.rect_filled(r, CornerRadius::same(6), tk.chrome);
                            p.rect_filled(r.shrink(6.0), 3.0, tk.card);
                            p.rect_filled(Rect::from_min_size(r.min + vec2(12.0, 12.0), vec2(40.0, 4.0)), 1.0, tk.text);
                        }) {
                            let _ = app.run("view.dark", json!({"on": on}));
                        }
                    }
                });
                heading(ui, &t, "New presentations start with");
                let current = app.session.prefs.default_theme.clone();
                let themes = dais_model::theme::builtin_themes();
                let first = themes.first().map(|th| th.name.clone()).unwrap_or_default();
                let shown = if current.is_empty() { first.clone() } else { current.clone() };
                ui.horizontal(|ui| {
                    let label = ui.label("Design");
                    let r = craft_ui::ComboBox::from_id_salt("sedge.setup.theme").selected_text(&shown).width(200.0).show_ui(ui, |ui| {
                        for th in &themes {
                            if ui.selectable_label(shown == th.name, &th.name).clicked() {
                                let _ = app.run("file.defaults", json!({"theme": th.name}));
                            }
                        }
                    });
                    let _ = r.response.labelled_by(label.id);
                });
                ui.horizontal(|ui| {
                    ui.label("Slide shape");
                    for (id, label) in [("widescreen", "Widescreen (16:9)"), ("standard", "Standard (4:3)")] {
                        if ui.add(egui::Button::selectable(app.session.prefs.default_size == id, label)).clicked() {
                            let _ = app.run("file.defaults", json!({"size": id}));
                        }
                    }
                });
                ui.horizontal(|ui| {
                    let label = ui.label("Font");
                    let current = app.session.prefs.default_font.clone();
                    let own = "The design's own";
                    let shown = if current.is_empty() { own.to_string() } else { current.clone() };
                    let fams = dais_fonts::FontDb::global().families();
                    let r = craft_ui::ComboBox::from_id_salt("sedge.setup.font").selected_text(&shown).width(200.0).height(320.0).show_ui(ui, |ui| {
                        if ui.selectable_label(current.is_empty(), own).clicked() {
                            let _ = app.run("file.defaults", json!({"font": ""}));
                        }
                        ui.separator();
                        for f in &fams {
                            if ui.selectable_label(current == *f, f).clicked() {
                                let _ = app.run("file.defaults", json!({"font": f}));
                            }
                        }
                    });
                    let _ = r.response.labelled_by(label.id);
                });
                heading(ui, &t, "You");
                ui.horizontal(|ui| {
                    let label = ui.label("Name on comments");
                    let mut name = app.session.prefs.author.clone();
                    if ui.add(egui::TextEdit::singleline(&mut name).desired_width(240.0)).labelled_by(label.id).changed() {
                        let _ = app.run("file.defaults", json!({"author": name}));
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Measure in");
                    for (id, label) in [("inches", "Inches"), ("centimeters", "Centimeters"), ("points", "Points")] {
                        let on = serde_json::to_value(app.session.prefs.units).ok().and_then(|v| v.as_str().map(|s| s == id)).unwrap_or(false);
                        if ui.add(egui::Button::selectable(on, label)).clicked() {
                            let _ = app.run("file.defaults", json!({"units": id}));
                        }
                    }
                });
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Changes apply as you pick them.").color(t.text_dim).font(theme::font(12.0)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new(RichText::new("Done").color(t.accent_text)).fill(t.accent).min_size(vec2(80.0, 28.0))).clicked() {
                        done = true;
                    }
                });
            });
        });
    if !open || done {
        app.sedge.setup_open = false;
    }
}
