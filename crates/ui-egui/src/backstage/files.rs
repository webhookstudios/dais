use super::{
    Align2, Backstage, CONTENT_W, Color32, CornerRadius, Icon, Outcome, Page, Rect, RichText, Sense, SlideApp, Stroke, StrokeKind, Tokens, Ui, Value,
    arrow_link, dim, icons, json, pos2, theme, vec2,
};
use crate::sedge::cards;

/// A new-presentation card: a design's preview drawn in code (or a blank slide) over its name.
fn tile(ui: &mut Ui, label: &str, theme: Option<&dais_model::Theme>, width: f32) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let (resp, thumb) = cards::allocate(ui, width, label);
    let lit = cards::lit(&resp);
    let p = ui.painter();
    cards::under(p, thumb, lit, &t);
    match theme {
        Some(th) => crate::ribbon::paint_theme_tile(p, thumb, th),
        None => cards::plain(p, thumb, Color32::WHITE),
    }
    let caption = if theme.is_some() { "Design" } else { "Start from nothing" };
    cards::over(p, thumb, lit, t.card, label, caption, &t);
    resp
}

/// The built-in designs, filtered by `query` (after a blank presentation when `blank`); at most
/// `limit` tiles. False when nothing matched.
fn new_tiles(app: &mut SlideApp, ui: &mut Ui, query: &str, limit: usize, blank: bool) -> bool {
    let q = query.trim().to_lowercase();
    let themes: Vec<dais_model::Theme> = dais_model::theme::builtin_themes()
        .into_iter()
        .filter(|th| th.name != "Plain" && (q.is_empty() || th.name.to_lowercase().contains(&q)))
        .collect();
    if themes.is_empty() {
        return false;
    }
    let (cols, w) = cards::fit(ui.available_width(), 160.0, 232.0);
    // One row on Home: the blank presentation and as many designs as fit beside it.
    let limit = if limit == usize::MAX { limit } else { limit.min(cols.saturating_sub(usize::from(blank))).max(1) };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(cards::GAP, 18.0);
        if blank && tile(ui, "Blank Presentation", None, w).clicked() {
            let _ = app.run("file.new", json!({}));
        }
        for th in themes.into_iter().take(limit) {
            if tile(ui, &th.name, Some(&th), w).clicked() {
                let _ = app.run("file.new", json!({"theme": th.name}));
            }
        }
    });
    true
}

/// File name and folder of a recent path, split as text (nothing on disk is read).
pub fn split_path(path: &str) -> (String, String) {
    let p = std::path::Path::new(path);
    let name = p.file_name().and_then(std::ffi::OsStr::to_str).unwrap_or(path).to_string();
    let folder = p.parent().and_then(std::path::Path::to_str).unwrap_or("").to_string();
    (name, folder)
}

/// Recent presentations whose name matches `query`, newest first, at most `limit`, as rounded
/// rows in one card. Opening one is the user's explicit choice.
fn recent_list(app: &mut SlideApp, ui: &mut Ui, query: &str, limit: usize) {
    let t = Tokens::get(ui.ctx());
    if app.ui.recent.is_empty() {
        empty_card(ui, Icon::Slide, "No recent presentations yet", "Presentations you open show up here. Use Open to browse for one.");
        return;
    }
    let q = query.trim().to_lowercase();
    let list: Vec<String> =
        app.ui.recent.iter().filter(|p| q.is_empty() || split_path(p).0.to_lowercase().contains(&q)).take(limit).cloned().collect();
    if list.is_empty() {
        dim(ui, &format!("No recent presentations match “{}”.", query.trim()));
        return;
    }
    let width = ui.available_width().min(CONTENT_W);
    egui::Frame::NONE.fill(t.chrome).corner_radius(CornerRadius::same(14)).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
        ui.set_width(width - 12.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        let width = width - 12.0;
        for path in list {
            recent_row(app, ui, &path, width, &t);
        }
    });
}

/// One recent presentation: an accent-tinted mark, its name and folder, and a remove button.
fn recent_row(app: &mut SlideApp, ui: &mut Ui, path: &str, width: f32, t: &Tokens) {
    let missing = !app.recent_exists(path);
    let (name, folder) = split_path(path);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 52.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    let ink = if missing { t.text_dim } else { t.text };
    // The row is as wide as the page's content, which a narrow window clips: keep the mark
    // and the remove button inside the visible part of the row.
    let visible_right = rect.right().min(ui.clip_rect().right() - 6.0);
    {
        let p = ui.painter();
        if resp.hovered() || resp.has_focus() {
            p.rect_filled(rect, CornerRadius::same(10), t.hover);
        }
        let mark = Rect::from_center_size(pos2(rect.left() + 28.0, rect.center().y), vec2(34.0, 34.0));
        p.rect_filled(mark, CornerRadius::same(8), super::accent_tint(t));
        icons::paint(p, mark.shrink(8.0), Icon::Slide, if missing { t.text_dim } else { t.accent }, false);
        p.text(pos2(rect.left() + 56.0, rect.center().y - 8.0), Align2::LEFT_CENTER, &name, theme::medium(13.5), ink);
        p.text(pos2(rect.left() + 56.0, rect.center().y + 10.0), Align2::LEFT_CENTER, &folder, theme::font(11.5), t.text_dim);
        // A missing file says so before it is clicked (#172).
        if missing {
            p.text(pos2(visible_right - 82.0, rect.center().y), Align2::RIGHT_CENTER, "(missing)", theme::font(11.0), t.text_dim);
        }
    }
    let resp = if missing { resp.on_hover_text(format!("{path} — this file can't be found")) } else { resp.on_hover_text(path) };
    // Remove from the list: a real labelled widget on top of the row, with a code-drawn icon
    // (a text glyph would need a font that has it).
    let x = ui.allocate_rect(Rect::from_center_size(pos2(visible_right - 24.0, rect.center().y), vec2(30.0, 30.0)), Sense::click());
    x.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Remove from Recent"));
    if x.hovered() {
        ui.painter().rect_filled(x.rect, CornerRadius::same(8), t.pressed);
    }
    if x.hovered() || resp.hovered() {
        icons::paint(ui.painter(), Rect::from_center_size(x.rect.center(), vec2(13.0, 13.0)), Icon::Close, t.text_dim, false);
    }
    if x.on_hover_text("Remove from Recent").clicked() {
        app.forget_recent(path);
    }
    if resp.clicked() {
        app.open_path_in_background(path);
    }
}

/// A quiet rounded card for an empty list: a mark, a title and a line of help.
fn empty_card(ui: &mut Ui, icon: Icon, title: &str, detail: &str) {
    let t = Tokens::get(ui.ctx());
    let width = ui.available_width().min(CONTENT_W);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 84.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(14), t.chrome);
    let mark = Rect::from_center_size(pos2(rect.left() + 42.0, rect.center().y), vec2(42.0, 42.0));
    p.rect_filled(mark, CornerRadius::same(21), super::accent_tint(&t));
    icons::paint(p, mark.shrink(11.0), icon, t.accent, false);
    p.text(pos2(rect.left() + 78.0, rect.center().y - 9.0), Align2::LEFT_CENTER, title, theme::medium(14.0), t.text);
    p.text(pos2(rect.left() + 78.0, rect.center().y + 11.0), Align2::LEFT_CENTER, detail, theme::font(12.5), t.text_dim);
}

/// A large square command button (Print, Create PDF, Check for Issues…).
pub(super) fn square_button(ui: &mut Ui, icon: Icon, label: &str, enabled: bool) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(88.0, 80.0), if enabled { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(3), if resp.hovered() && enabled { t.hover } else { t.card });
    p.rect_stroke(rect, CornerRadius::same(3), Stroke::new(1.0, if resp.hovered() && enabled { t.accent } else { t.border }), StrokeKind::Inside);
    icons::paint(p, Rect::from_center_size(pos2(rect.center().x, rect.top() + 26.0), vec2(26.0, 26.0)), icon, t.text, !enabled);
    let ink = if enabled { t.text } else { t.text_faint };
    let galley = p.layout(label.to_string(), theme::font(12.0), ink, rect.width() - 8.0);
    p.galley(pos2(rect.center().x - galley.size().x / 2.0, rect.top() + 46.0), galley, ink);
    resp
}

/// A row of a page's own list on the left (Open's places, Export's tasks).
pub(super) fn place_row(ui: &mut Ui, icon: Icon, label: &str, selected: bool, width: f32) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 44.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, label));
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, CornerRadius::same(2), t.selected);
        p.rect_stroke(rect, CornerRadius::same(2), Stroke::new(1.0, t.border), StrokeKind::Inside);
    } else if resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(2), t.hover);
    }
    icons::paint(p, Rect::from_center_size(pos2(rect.left() + 22.0, rect.center().y), vec2(24.0, 24.0)), icon, t.text, false);
    p.text(pos2(rect.left() + 46.0, rect.center().y), Align2::LEFT_CENTER, label, theme::font(13.5), t.text);
    resp
}

/// A square button with its title and description beside it (Info, Export).
pub(super) fn task(ui: &mut Ui, icon: Icon, button: &str, title: &str, detail: &str, enabled: bool) -> bool {
    let t = Tokens::get(ui.ctx());
    let mut clicked = false;
    ui.horizontal_top(|ui| {
        clicked = square_button(ui, icon, button, enabled).clicked();
        ui.add_space(12.0);
        ui.vertical(|ui| {
            ui.add_space(4.0);
            ui.label(RichText::new(title).font(theme::font(15.0)).color(t.text));
            dim(ui, detail);
        });
    });
    ui.add_space(14.0);
    clicked
}

// ---------------------------------------------------------------- pages

/// The greeting at the top of Home, by the hour of the day.
fn greeting() -> &'static str {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use chrono::Timelike;
        match chrono::Local::now().hour() {
            5..=11 => "Good morning",
            12..=17 => "Good afternoon",
            _ => "Good evening",
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        "Welcome back"
    }
}

/// A secondary pill button on the page.
fn pill(ui: &mut Ui, label: &str, icon: Icon, t: &Tokens) -> egui::Response {
    let font = theme::medium(13.0);
    let text_w = ui.painter().layout_no_wrap(label.to_string(), font.clone(), t.text).size().x;
    let (rect, resp) = ui.allocate_exact_size(vec2(text_w + 54.0, 36.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let p = ui.painter();
    let fill = if resp.is_pointer_button_down_on() {
        t.pressed
    } else if resp.hovered() {
        t.hover
    } else {
        t.chrome
    };
    p.rect_filled(rect, CornerRadius::same(18), fill);
    if resp.has_focus() {
        p.rect_stroke(rect, CornerRadius::same(18), Stroke::new(1.5, t.accent), StrokeKind::Inside);
    }
    icons::paint(p, Rect::from_center_size(pos2(rect.left() + 22.0, rect.center().y), vec2(15.0, 15.0)), icon, t.accent, false);
    p.text(pos2(rect.left() + 38.0, rect.center().y), Align2::LEFT_CENTER, label, font, t.text);
    resp
}

/// A section heading with an optional link on the right; true when the link was clicked.
fn section(ui: &mut Ui, title: &str, link: Option<&str>) -> bool {
    let t = Tokens::get(ui.ctx());
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).font(theme::display(19.0)).color(t.text));
        if let Some(link) = link {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                clicked = arrow_link(ui, link);
            });
        }
    });
    ui.add_space(12.0);
    clicked
}

/// Home: a greeting, quick actions, designs to start from (with a link to New), recent
/// presentations and your templates. The same page is the start screen.
pub(super) fn home(app: &mut SlideApp, ui: &mut Ui, bs: &mut Backstage, out: &mut Outcome) {
    let t = Tokens::get(ui.ctx());
    ui.label(RichText::new(greeting()).font(theme::display(36.0)).color(t.text));
    ui.add_space(4.0);
    ui.label(RichText::new("Make slides that look finished from the first click.").font(theme::font(14.5)).color(t.text_dim));
    ui.add_space(18.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
        if pill(ui, "Open…", Icon::OpenFolder, &t).on_hover_text("Open a presentation (Ctrl+O)").clicked() {
            let _ = app.run("app.openDialog", json!({}));
        }
        if pill(ui, "Add a template", Icon::Plus, &t).on_hover_text("Add your own templates to the templates folder").clicked() {
            app.sedge.templates.add_open = true;
        }
        if pill(ui, "Preferences…", Icon::Settings, &t).clicked() {
            let _ = app.run("app.preferences", json!({}));
        }
    });
    ui.add_space(34.0);
    let q = bs.query.clone();
    if section(ui, "Start with a design", Some("All designs")) {
        out.page = Some(Page::New);
    }
    if !new_tiles(app, ui, &q, if q.trim().is_empty() { 12 } else { usize::MAX }, q.trim().is_empty()) {
        dim(ui, &format!("No designs match “{}”.", q.trim()));
    }
    ui.add_space(34.0);
    section(ui, "Recent", None);
    recent_list(app, ui, &q, 8);
    if app.ui.recent.len() > 8 {
        ui.add_space(8.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            if arrow_link(ui, "More presentations") {
                out.page = Some(Page::Open);
            }
        });
    }
    ui.add_space(34.0);
    section(ui, "Your templates", None);
    crate::sedge::templates::gallery(app, ui, &q, cards::fit(ui.available_width(), 160.0, 232.0).1);
}

/// New: a blank presentation, then every design and your templates; the side bar's search box
/// filters them.
pub(super) fn new_page(app: &mut SlideApp, ui: &mut Ui, bs: &mut Backstage) {
    let t = Tokens::get(ui.ctx());
    ui.label(RichText::new("Pick a design to begin, or start from a blank slide.").font(theme::font(14.5)).color(t.text_dim));
    ui.add_space(22.0);
    let q = bs.query.clone();
    let (_, w) = cards::fit(ui.available_width(), 160.0, 232.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(cards::GAP, 18.0);
        if q.trim().is_empty() && tile(ui, "Blank Presentation", None, w).clicked() {
            let _ = app.run("file.new", json!({}));
        }
    });
    ui.add_space(30.0);
    section(ui, "Designs", None);
    if !new_tiles(app, ui, &q, usize::MAX, false) {
        dim(ui, &format!("No designs match “{}”.", q.trim()));
    }
    ui.add_space(34.0);
    section(ui, "Your templates", None);
    crate::sedge::templates::gallery(app, ui, &q, cards::fit(ui.available_width(), 160.0, 232.0).1);
}

/// Open: Browse (and Recover) as pill buttons, then every recent presentation; the side bar's
/// search box filters them.
pub(super) fn open_page(app: &mut SlideApp, ui: &mut Ui, bs: &mut Backstage) {
    let t = Tokens::get(ui.ctx());
    ui.label(RichText::new("Pick up where you left off, or find a file on this computer.").font(theme::font(14.5)).color(t.text_dim));
    ui.add_space(18.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
        if pill(ui, "Browse", Icon::OpenFolder, &t).on_hover_text("Open a presentation from a folder (Ctrl+O)").clicked() {
            let _ = app.run("app.openDialog", json!({}));
        }
        if app.session.recovery_dir.is_some() && pill(ui, "Recover Unsaved Presentations", Icon::Recent, &t).clicked() {
            match app.run("file.recovery.open", json!({})) {
                Ok(v) if v.get("opened").and_then(Value::as_array).is_some_and(|a| a.is_empty()) => {
                    app.set_status("There are no unsaved presentations to recover");
                }
                _ => {}
            }
        }
    });
    ui.add_space(30.0);
    section(ui, "Recent", None);
    let q = bs.query.clone();
    recent_list(app, ui, &q, usize::MAX);
}
