//! Your templates: the presentation files in the personal templates folder
//! (`file.userTemplates`), shown as tiles that slowly flip through their slides while the
//! pointer rests on them, plus the "Add a template" window that says where the folder is and
//! where free templates can be found.
//!
//! The folder is the whole store: a file saved into it shows here, and a file deleted from it
//! goes away. Slide previews render off the UI thread and are kept per file and change time.

use std::collections::HashMap;
use std::path::PathBuf;

use egui::{Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use serde_json::{Value, json};

use crate::SlideApp;
use crate::theme::{self, Tokens};

/// Slides rendered for a preview, at most.
#[cfg(not(target_arch = "wasm32"))]
const PREVIEW_SLIDES: usize = 8;
/// Width of a rendered preview, in pixels.
#[cfg(not(target_arch = "wasm32"))]
const PREVIEW_W: u32 = 360;
/// Seconds each slide shows while the pointer rests on a tile.
const FLIP_SECS: f64 = 1.1;
/// How often the folder is read again while a gallery is on screen.
const RESCAN_SECS: f64 = 2.0;

/// Free template sites offered in the Add a template window.
pub const SITES: &[(&str, &str)] = &[("Slidesgo", "https://slidesgo.com/"), ("SlidesCarnival", "https://www.slidescarnival.com/")];

/// One file in the folder.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub modified: u64,
}

enum Preview {
    #[cfg(not(target_arch = "wasm32"))]
    Loading(std::sync::mpsc::Receiver<Option<Vec<egui::ColorImage>>>),
    #[cfg_attr(target_arch = "wasm32", expect(dead_code, reason = "the web build renders no previews"))]
    Ready(Vec<egui::TextureHandle>),
    Failed,
}

/// The gallery's state (UI only, never saved).
#[derive(Default)]
pub struct Templates {
    pub folder: Option<PathBuf>,
    pub entries: Vec<Entry>,
    /// Why the folder couldn't be read or made, shown in place of the tiles.
    pub error: Option<String>,
    scanned_at: Option<f64>,
    previews: HashMap<PathBuf, (u64, Preview)>,
    /// When the pointer arrived on each tile (UI time).
    hover_since: HashMap<PathBuf, f64>,
    /// The Add a template window is open.
    pub add_open: bool,
}

impl Templates {
    /// Read the folder through `file.userTemplates` when it hasn't been read for a while.
    pub fn refresh(app: &mut SlideApp, now: f64, force: bool) {
        // UI tests never read or make the real templates folder.
        if cfg!(test) && std::env::var_os("DAIS_TEMPLATES_DIR").is_none() {
            return;
        }
        let due = force || app.sedge.templates.scanned_at.is_none_or(|at| now - at > RESCAN_SECS || now < at);
        if !due {
            return;
        }
        app.sedge.templates.scanned_at = Some(now);
        match app.session.execute("file.userTemplates", &json!({})) {
            Ok(v) => {
                let tpl = &mut app.sedge.templates;
                tpl.error = None;
                tpl.folder = v.get("folder").and_then(Value::as_str).map(PathBuf::from);
                tpl.entries = v
                    .get("templates")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|t| {
                                Some(Entry {
                                    name: t.get("name")?.as_str()?.to_string(),
                                    path: PathBuf::from(t.get("path")?.as_str()?),
                                    modified: t.get("modified").and_then(Value::as_u64).unwrap_or(0),
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let live: Vec<PathBuf> = tpl.entries.iter().map(|e| e.path.clone()).collect();
                tpl.previews.retain(|p, _| live.contains(p));
                tpl.hover_since.retain(|p, _| live.contains(p));
            }
            Err(e) => app.sedge.templates.error = Some(e.to_string()),
        }
    }

    /// The preview textures for `e`, starting a render when there are none yet.
    fn textures(&mut self, ctx: &egui::Context, e: &Entry) -> Option<&[egui::TextureHandle]> {
        let stale = self.previews.get(&e.path).is_none_or(|(m, _)| *m != e.modified);
        if stale {
            self.previews.insert(e.path.clone(), (e.modified, start_render(ctx, e.path.clone())));
        }
        let (_, preview) = self.previews.get_mut(&e.path)?;
        #[cfg(not(target_arch = "wasm32"))]
        if let Preview::Loading(rx) = preview {
            match rx.try_recv() {
                Ok(Some(images)) => {
                    let tex = images
                        .into_iter()
                        .enumerate()
                        .map(|(i, img)| ctx.load_texture(format!("user-template-{}-{i}", e.path.display()), img, egui::TextureOptions::LINEAR))
                        .collect();
                    *preview = Preview::Ready(tex);
                }
                Ok(None) | Err(std::sync::mpsc::TryRecvError::Disconnected) => *preview = Preview::Failed,
                Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(120)),
            }
        }
        match preview {
            Preview::Ready(t) if !t.is_empty() => Some(t),
            _ => None,
        }
    }
}

/// Render the first slides of the file at `path` on a worker thread.
#[cfg(not(target_arch = "wasm32"))]
fn start_render(ctx: &egui::Context, path: PathBuf) -> Preview {
    let (tx, rx) = std::sync::mpsc::channel();
    let ctx = ctx.clone();
    let spawned = std::thread::Builder::new().name("template-preview".into()).spawn(move || {
        let images = dais_engine::cmd::file::read_presentation_file(&path.to_string_lossy()).ok().map(|f| {
            let doc = f.doc;
            let scale = f64::from(PREVIEW_W) / doc.slide_size.width.max(1.0);
            let h = (doc.slide_size.height * scale).round().max(1.0) as u32;
            (0..doc.slides.len().min(PREVIEW_SLIDES))
                .filter(|i| !doc.slides[*i].hidden)
                .map(|i| {
                    let opts = dais_render::RenderOpts { scale, size: Some((PREVIEW_W, h)), threads: 0, ..Default::default() };
                    crate::textures::to_color_image(&dais_render::render_slide(&doc, i, &opts), false)
                })
                .collect::<Vec<_>>()
        });
        let _ = tx.send(images);
        ctx.request_repaint();
    });
    if spawned.is_err() { Preview::Failed } else { Preview::Loading(rx) }
}

#[cfg(target_arch = "wasm32")]
fn start_render(_ctx: &egui::Context, _path: PathBuf) -> Preview {
    Preview::Failed
}

/// One template tile: its slides (flipping while hovered) over its name. Clicked → true.
fn tile(app: &mut SlideApp, ui: &mut Ui, e: &Entry, thumb_w: f32) -> bool {
    let t = Tokens::get(ui.ctx());
    let thumb_h = thumb_w * 9.0 / 16.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(thumb_w + 16.0, thumb_h + 44.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} (your template)", e.name)));
    let now = ui.input(|i| i.time);
    let hovered = resp.hovered() || resp.has_focus();
    let since = if hovered { Some(*app.sedge.templates.hover_since.entry(e.path.clone()).or_insert(now)) } else { None };
    if !hovered {
        app.sedge.templates.hover_since.remove(&e.path);
    }
    let thumb = Rect::from_min_size(rect.min + vec2(8.0, 10.0), vec2(thumb_w, thumb_h));
    let p = ui.painter().clone();
    if hovered {
        p.rect_filled(rect, CornerRadius::same(8), t.hover);
    }
    let tex = app.sedge.templates.textures(ui.ctx(), e).map(<[egui::TextureHandle]>::to_vec);
    match tex {
        Some(tex) => {
            let n = tex.len();
            let shown = since.map_or(0, |s| (((now - s) / FLIP_SECS) as usize) % n);
            let size = tex[shown].size_vec2();
            let fit = (thumb.width() / size.x).min(thumb.height() / size.y);
            let r = Rect::from_center_size(thumb.center(), size * fit);
            p.image(tex[shown].id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            p.rect_stroke(r, CornerRadius::same(2), Stroke::new(1.0, t.border), StrokeKind::Inside);
            if n > 1 && hovered {
                // Where the flip is: one dot per slide.
                let y = thumb.bottom() - 8.0;
                let x0 = thumb.center().x - (n as f32 - 1.0) * 5.0;
                for i in 0..n {
                    let c = if i == shown { t.accent } else { Color32::from_black_alpha(90) };
                    p.circle_filled(pos2(x0 + i as f32 * 10.0, y), 3.0, c);
                }
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(150));
            }
        }
        None => {
            p.rect_filled(thumb, CornerRadius::same(2), t.card);
            p.rect_stroke(thumb, CornerRadius::same(2), Stroke::new(1.0, t.border), StrokeKind::Inside);
            p.text(thumb.center(), egui::Align2::CENTER_CENTER, "Preview loading…", theme::font(11.0), t.text_dim);
        }
    }
    if hovered {
        p.rect_stroke(thumb, CornerRadius::same(2), Stroke::new(2.0, t.accent), StrokeKind::Outside);
    }
    let galley = p.layout(e.name.clone(), theme::font(12.0), t.text, rect.width() - 8.0);
    p.galley(pos2(rect.center().x - galley.size().x / 2.0, thumb.bottom() + 8.0), galley, t.text);
    resp.on_hover_text(format!("New presentation from {}", e.name)).clicked()
}

/// The "Add a template" tile: a dashed slide with a plus. Clicked → true.
pub fn add_tile(ui: &mut Ui, thumb_w: f32) -> bool {
    let t = Tokens::get(ui.ctx());
    let thumb_h = thumb_w * 9.0 / 16.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(thumb_w + 16.0, thumb_h + 44.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Add a template"));
    let p = ui.painter();
    if resp.hovered() || resp.has_focus() {
        p.rect_filled(rect, CornerRadius::same(8), t.hover);
    }
    let thumb = Rect::from_min_size(rect.min + vec2(8.0, 10.0), vec2(thumb_w, thumb_h));
    let ink = if resp.hovered() { t.accent } else { t.text_dim };
    let pts = [thumb.left_top(), thumb.right_top(), thumb.right_bottom(), thumb.left_bottom(), thumb.left_top()];
    for w in pts.windows(2) {
        p.extend(egui::Shape::dashed_line(&[w[0], w[1]], Stroke::new(1.2, ink), 6.0, 4.0));
    }
    let c = thumb.center();
    p.line_segment([c - vec2(10.0, 0.0), c + vec2(10.0, 0.0)], Stroke::new(2.0, ink));
    p.line_segment([c - vec2(0.0, 10.0), c + vec2(0.0, 10.0)], Stroke::new(2.0, ink));
    let galley = p.layout("Add a template".to_string(), theme::font(12.0), t.text, rect.width() - 8.0);
    p.galley(pos2(rect.center().x - galley.size().x / 2.0, thumb.bottom() + 8.0), galley, t.text);
    resp.on_hover_text("Add your own templates to the templates folder").clicked()
}

/// Your templates as tiles (with an Add a template tile first). `query` filters by name.
pub fn gallery(app: &mut SlideApp, ui: &mut Ui, query: &str, thumb_w: f32) {
    let now = ui.input(|i| i.time);
    Templates::refresh(app, now, false);
    ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(RESCAN_SECS));
    let q = query.trim().to_lowercase();
    let entries: Vec<Entry> = app.sedge.templates.entries.iter().filter(|e| q.is_empty() || e.name.to_lowercase().contains(&q)).cloned().collect();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
        if q.is_empty() && add_tile(ui, thumb_w) {
            app.sedge.templates.add_open = true;
        }
        for e in &entries {
            if tile(app, ui, e, thumb_w) {
                match app.run("file.new", json!({"file": e.path.to_string_lossy()})) {
                    Ok(_) => {
                        app.backstage = None;
                    }
                    Err(err) => app.set_status(format!("Couldn't open the template {}: {err}", e.name)),
                }
            }
        }
    });
    if let Some(err) = app.sedge.templates.error.clone() {
        ui.label(egui::RichText::new(err).color(Tokens::get(ui.ctx()).text_dim));
    } else if entries.is_empty() && q.is_empty() {
        ui.label(
            egui::RichText::new("Templates you save into your templates folder show here. Delete a file from the folder to remove it.")
                .color(Tokens::get(ui.ctx()).text_dim),
        );
    }
}

/// Open `dir` in the system file manager.
pub fn reveal(dir: &std::path::Path) -> std::io::Result<()> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = dir;
        Err(std::io::Error::other("folders can't be opened from the browser"))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let program = if cfg!(target_os = "macos") {
            "open"
        } else if cfg!(windows) {
            "explorer"
        } else {
            "xdg-open"
        };
        std::process::Command::new(program).arg(dir).spawn().map(|_| ())
    }
}

/// The Add a template window: where the folder is, how to fill it, and the disclosure.
pub fn add_window(app: &mut SlideApp, ctx: &egui::Context) {
    if !app.sedge.templates.add_open {
        return;
    }
    if app.sedge.templates.folder.is_none() {
        let now = ctx.input(|i| i.time);
        Templates::refresh(app, now, true);
    }
    let t = Tokens::get(ctx);
    let folder = app.sedge.templates.folder.clone();
    let mut open = true;
    let mut close = false;
    egui::Window::new("Add a template")
        .id(egui::Id::unique("sedge.addTemplate"))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .default_width(460.0)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.set_width(460.0);
            ui.label(egui::RichText::new("Add your own templates").font(theme::display(22.0)));
            ui.add_space(4.0);
            ui.label("Dais lists every presentation file in your templates folder. To add one, download a template as a PowerPoint file (.pptx) and save it into this folder:");
            ui.add_space(8.0);
            match &folder {
                Some(dir) => {
                    let mut text = dir.display().to_string();
                    egui::Frame::NONE.fill(t.text_field).corner_radius(CornerRadius::same(6)).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                        ui.add(egui::TextEdit::singleline(&mut text).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace).frame(egui::Frame::NONE))
                            .on_hover_text("The templates folder");
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button("Open folder").clicked()
                            && let Err(e) = reveal(dir)
                        {
                            app.set_status(format!("Couldn't open the folder: {e}"));
                        }
                        if ui.button("Copy path").clicked() {
                            app.pending_copy = Some(dir.display().to_string());
                            app.set_status("Copied the templates folder's path");
                        }
                    });
                }
                None => {
                    ui.label(egui::RichText::new(app.sedge.templates.error.clone().unwrap_or_else(|| "There is no templates folder on this device.".into())).color(t.text_dim));
                }
            }
            ui.add_space(10.0);
            ui.label(egui::RichText::new("Where to find free templates").font(theme::bold(13.0)));
            for (name, url) in SITES {
                ui.horizontal(|ui| {
                    if ui.link(*name).on_hover_text(*url).clicked() {
                        app.open_url(url);
                    }
                    ui.label(egui::RichText::new(*url).color(t.text_dim).font(theme::font(11.5)));
                });
            }
            ui.add_space(4.0);
            ui.label("On those sites, pick a template and choose the PowerPoint download. Save the .pptx file into the folder above; it shows in your templates within a few seconds. To remove a template, delete its file from the folder.");
            ui.add_space(10.0);
            egui::Frame::NONE.fill(t.canvas.gamma_multiply(0.6)).corner_radius(CornerRadius::same(6)).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                ui.label(
                    egui::RichText::new(
                        "Dais and Webhook Studios are not affiliated with, endorsed by, or connected to Slidesgo, SlidesCarnival or Microsoft PowerPoint. \
                         Those names belong to their owners. Templates you download are covered by each site's own terms and license, which may ask you to credit the author.",
                    )
                    .font(theme::font(11.5))
                    .color(t.text_dim),
                );
            });
            ui.add_space(8.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(egui::Button::new(egui::RichText::new("Done").color(t.accent_text)).fill(t.accent)).clicked() {
                    close = true;
                }
            });
        });
    if !open || close {
        app.sedge.templates.add_open = false;
        let now = ctx.input(|i| i.time);
        Templates::refresh(app, now, true);
    }
}

/// The Templates pane: built-in starter decks, then your templates.
pub fn pane(app: &mut SlideApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let w = ((ui.available_width() - 32.0) / 2.0).clamp(90.0, 200.0);
    ui.label(egui::RichText::new("Your templates").font(theme::bold(13.0)).color(t.text));
    ui.add_space(4.0);
    gallery(app, ui, "", w);
    ui.add_space(14.0);
    ui.label(egui::RichText::new("Starter decks").font(theme::bold(13.0)).color(t.text));
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
        for starter in dais_engine::templates::starters() {
            let theme = dais_model::theme::builtin_themes().into_iter().find(|th| th.name == starter.theme);
            let (rect, resp) = ui.allocate_exact_size(vec2(w + 16.0, w * 9.0 / 16.0 + 44.0), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, starter.name));
            if resp.hovered() {
                ui.painter().rect_filled(rect, CornerRadius::same(8), t.hover);
            }
            let thumb = Rect::from_min_size(rect.min + vec2(8.0, 10.0), vec2(w, w * 9.0 / 16.0));
            if let Some(th) = &theme {
                crate::ribbon::paint_theme_tile(ui.painter(), thumb, th);
            }
            let galley = ui.painter().layout(starter.name.to_string(), theme::font(12.0), t.text, rect.width() - 8.0);
            ui.painter().galley(pos2(rect.center().x - galley.size().x / 2.0, thumb.bottom() + 8.0), galley, t.text);
            if resp.on_hover_text(starter.summary).clicked() {
                let _ = app.run("file.new", json!({"template": starter.name}));
            }
        }
    });
}
