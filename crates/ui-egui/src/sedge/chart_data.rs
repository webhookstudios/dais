//! A chart's data the spreadsheet way.
//!
//! - **Edit Chart Data** (the `chartData` dialog: right-click a chart, or Chart Design › Edit
//!   Data): the chart's numbers in a grid with column letters and row numbers, its first row the
//!   series names and its first column the categories, with a live preview. OK runs `chart.data`.
//! - **Chart from a Spreadsheet** (`app.chartFromSheetDialog {new?}`): pick a .xlsx, .xls, .ods or
//!   .csv file, drag over its cells, and `chart.fromSheet` makes a chart of them (or gives the
//!   selected chart that data).
//! - The Insert › Chart gallery: every chart type as a small picture of itself.

use egui::{Color32, Rect, Sense, Stroke, Ui, vec2};
use serde_json::{Value, json};

use crate::SlideApp;
use crate::dialogs::Dialog;
use dais_engine::sheet::{column_letters, parse_range, range_text, used_range};
use dais_model::chart::{Chart, ChartType};

// ---- the selected chart --------------------------------------------------------------------------

/// The selected chart and its shape id.
fn selected_chart(app: &SlideApp) -> Option<(Chart, dais_model::ShapeId)> {
    app.session
        .active()?
        .selected_shapes()
        .into_iter()
        .find_map(|x| if let dais_model::ShapeKind::Chart(c) = &x.kind { Some(((**c).clone(), x.id)) } else { None })
}

/// A chart's data as a grid: the corner, the series names across, the categories down.
fn grid_of(c: &Chart) -> Vec<Vec<String>> {
    let mut g = vec![std::iter::once(String::new()).chain(c.series.iter().map(|s| s.name.clone())).collect::<Vec<_>>()];
    for (i, cat) in c.categories.iter().enumerate() {
        let mut row = vec![cat.clone()];
        for s in &c.series {
            row.push(s.values.get(i).copied().flatten().map(fmt_number).unwrap_or_default());
        }
        g.push(row);
    }
    g
}

fn fmt_number(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 { format!("{v:.0}") } else { format!("{v}") }
}

/// `base` with the data of `data` (`{categories, series}`), for previews.
fn with_data(base: &Chart, data: &Value) -> Chart {
    let mut c = base.clone();
    if let Some(cats) = data["categories"].as_array() {
        c.categories = cats.iter().map(|v| v.as_str().unwrap_or_default().to_string()).collect();
    }
    if let Some(series) = data["series"].as_array() {
        let old = std::mem::take(&mut c.series);
        c.series = series
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let mut x = old.get(i).cloned().unwrap_or_default();
                x.name = s["name"].as_str().unwrap_or_default().to_string();
                x.values = s["values"].as_array().map(|v| v.iter().map(Value::as_f64).collect()).unwrap_or_default();
                x
            })
            .collect();
    }
    c.raw = None;
    c
}

fn preview(app: &mut SlideApp, ui: &mut Ui, chart: &Chart, size: egui::Vec2) {
    let ctx = ui.ctx().clone();
    let slide = app.session.active().map_or(0, |d| d.selection.slide);
    let tex = app.session.active().and_then(|d| app.textures.chart(&ctx, &d.doc, slide, chart, (size.x * 2.0) as u32));
    let frame = egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color));
    frame.show(ui, |ui| match tex {
        Some(t) => {
            ui.add(egui::Image::new(&t).fit_to_exact_size(size)).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Chart preview"));
        }
        None => {
            ui.allocate_exact_size(size, Sense::hover());
        }
    });
}

// ---- Edit Chart Data ------------------------------------------------------------------------------

const CELL_W: f32 = 86.0;

/// The `chartData` dialog's body. Returns true when it should close.
pub(crate) fn editor(app: &mut SlideApp, ui: &mut Ui, d: &mut Dialog) -> bool {
    let Some((chart, id)) = selected_chart(app) else {
        ui.label("Select a chart first.");
        return ui.button("Close").clicked();
    };
    let mut grid: Vec<Vec<String>> = d.params.get("grid").and_then(|g| serde_json::from_value(g.clone()).ok()).unwrap_or_else(|| grid_of(&chart));
    let cols = grid.iter().map(Vec::len).max().unwrap_or(2).max(2);
    for r in &mut grid {
        r.resize(cols, String::new());
    }
    ui.label("Type the chart's numbers like a spreadsheet: the first row names each series, the first column names each category.");
    ui.add_space(6.0);
    let data = dais_engine::cmd::insert::data_from_cells(&grid, (0, 0, grid.len().saturating_sub(1), cols - 1));
    let label_tint = ui.visuals().selection.bg_fill.gamma_multiply(0.35);
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            egui::ScrollArea::both().max_height(340.0).max_width(560.0).id_salt("chartDataGrid").show(ui, |ui| {
                egui::Grid::new("chartDataCells").spacing(vec2(2.0, 2.0)).show(ui, |ui| {
                    ui.label("");
                    for c in 0..cols {
                        ui.add_sized([CELL_W, 18.0], egui::Label::new(egui::RichText::new(column_letters(c)).small().weak()));
                    }
                    ui.end_row();
                    for (r, row) in grid.iter_mut().enumerate() {
                        ui.add_sized([22.0, 22.0], egui::Label::new(egui::RichText::new((r + 1).to_string()).small().weak()));
                        for (c, cell) in row.iter_mut().enumerate() {
                            let name = format!("Cell {}{}", column_letters(c), r + 1);
                            let hint = match (r, c) {
                                (0, 0) => "",
                                (0, _) => "Series name",
                                (_, 0) => "Category",
                                _ => "",
                            };
                            let not_a_number = !cell.trim().is_empty() && cell.trim().replace([',', '$', '%'], "").parse::<f64>().is_err();
                            let mut edit = egui::TextEdit::singleline(cell).desired_width(CELL_W).hint_text(hint);
                            if r == 0 || c == 0 {
                                edit = edit.background_color(label_tint);
                            } else if not_a_number {
                                edit = edit.text_color(ui.visuals().error_fg_color);
                            } else {
                                edit = edit.align(egui::Align2::RIGHT_CENTER);
                            }
                            ui.add(edit).widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, &name));
                        }
                        ui.end_row();
                    }
                });
            });
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Add Row").clicked() {
                    grid.push(vec![String::new(); cols]);
                }
                if ui.add_enabled(grid.len() > 2, egui::Button::new("Remove Last Row")).clicked() {
                    grid.pop();
                }
                if ui.button("Add Series").clicked() {
                    for r in &mut grid {
                        r.push(String::new());
                    }
                }
                if ui.add_enabled(cols > 2, egui::Button::new("Remove Last Series")).clicked() {
                    for r in &mut grid {
                        r.pop();
                    }
                }
            });
        });
        ui.vertical(|ui| {
            ui.label(egui::RichText::new("Preview").small().weak());
            match &data {
                Ok(v) => preview(app, ui, &with_data(&chart, v), vec2(260.0, 162.0)),
                Err(e) => {
                    preview(app, ui, &chart, vec2(260.0, 162.0));
                    ui.colored_label(ui.visuals().error_fg_color, format!("Not applied yet: {e}."));
                }
            }
        });
    });
    d.params = json!({"grid": grid});
    ui.add_space(8.0);
    let mut close = false;
    ui.horizontal(|ui| {
        if ui.button("From a Spreadsheet…").on_hover_text("Take this chart's data from a .xlsx, .xls, .ods or .csv file").clicked() {
            close = true;
            if let Err(e) = open_picker(app, false) {
                app.set_status(e);
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.add_enabled(data.is_ok(), egui::Button::new("OK").min_size(vec2(72.0, 24.0))).clicked()
                && let Ok(mut v) = data.clone()
            {
                v["id"] = json!(id.0);
                if let Err(e) = app.run("chart.data", v) {
                    app.set_status(e);
                }
                close = true;
            }
            if ui.add(egui::Button::new("Cancel").min_size(vec2(72.0, 24.0))).clicked() {
                close = true;
            }
        });
    });
    close
}

// ---- Chart from a Spreadsheet ---------------------------------------------------------------------

/// A spreadsheet being picked from.
pub struct SheetPick {
    path: String,
    sheets: Vec<String>,
    sheet: Option<String>,
    rows: Vec<Vec<String>>,
    total_rows: usize,
    range: Option<(usize, usize, usize, usize)>,
    range_text: String,
    anchor: Option<(usize, usize)>,
    /// Make a new chart even when one is selected.
    new: bool,
    kind: ChartType,
    error: Option<String>,
}

/// `app.chartFromSheetDialog`: picks a spreadsheet file and opens the cell picker on it.
pub(crate) fn open_picker(app: &mut SlideApp, new: bool) -> Result<(), String> {
    open_picker_at(app, new, None)
}

/// The cell picker on `path`, or on a file picked now.
pub(crate) fn open_picker_at(app: &mut SlideApp, new: bool, path: Option<String>) -> Result<(), String> {
    let path = match path {
        Some(p) => p,
        None => {
            let Some(pick) = app.services.pick_open.as_mut() else {
                return Err("Charts from a spreadsheet file need the desktop app.".into());
            };
            let Some(path) = pick("spreadsheet") else { return Ok(()) };
            path
        }
    };
    let mut p = SheetPick {
        path,
        sheets: vec![],
        sheet: None,
        rows: vec![],
        total_rows: 0,
        range: None,
        range_text: String::new(),
        anchor: None,
        new: new || selected_chart(app).is_none(),
        kind: ChartType::Column,
        error: None,
    };
    load(app, &mut p, None)?;
    app.sedge.sheet_pick = Some(p);
    Ok(())
}

fn load(app: &mut SlideApp, p: &mut SheetPick, sheet: Option<&str>) -> Result<(), String> {
    let mut args = json!({"path": p.path});
    if let Some(s) = sheet {
        args["sheet"] = json!(s);
    }
    let r = app.run("chart.readSheet", args)?;
    p.sheets = r["sheets"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
    p.sheet = r["sheet"].as_str().map(str::to_string);
    p.rows = r["rows"]
        .as_array()
        .map(|rs| {
            rs.iter().map(|r| r.as_array().map(|c| c.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()).collect()
        })
        .unwrap_or_default();
    p.total_rows = r["totalRows"].as_u64().unwrap_or(0) as usize;
    p.range = used_range(&p.rows);
    p.range_text = p.range.map(range_text).unwrap_or_default();
    p.error = None;
    Ok(())
}

const PICK_CELL: egui::Vec2 = egui::vec2(88.0, 22.0);
const PICK_HEAD: egui::Vec2 = egui::vec2(36.0, 20.0);

/// The cell picker window.
pub(crate) fn picker_window(app: &mut SlideApp, ctx: &egui::Context) {
    let Some(mut p) = app.sedge.sheet_pick.take() else { return };
    let mut open = true;
    let mut done = false;
    let mut reload: Option<String> = None;
    let name = std::path::Path::new(&p.path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    egui::Window::new("Chart from a Spreadsheet")
        .id(egui::Id::unique("dais.chartFromSheet"))
        .collapsible(false)
        .default_size(vec2(760.0, 560.0))
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .open(&mut open)
        .show(ctx, |ui| {
            ui.label(format!("Drag over the cells to chart in {name}: the first row names each series, the first column names each category."));
            if p.sheets.len() > 1 {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Sheet:");
                    for s in &p.sheets {
                        if ui.selectable_label(p.sheet.as_deref() == Some(s.as_str()), s).clicked() && p.sheet.as_deref() != Some(s.as_str()) {
                            reload = Some(s.clone());
                        }
                    }
                });
            }
            ui.add_space(4.0);
            sheet_grid(ui, &mut p);
            if p.total_rows > p.rows.len() {
                ui.label(
                    egui::RichText::new(format!("Showing the first {} of {} rows; type a range to reach the rest.", p.rows.len(), p.total_rows))
                        .small()
                        .weak(),
                );
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let l = ui.label("Cells:");
                let r = ui.add(egui::TextEdit::singleline(&mut p.range_text).desired_width(110.0)).labelled_by(l.id);
                if r.changed()
                    && let Some(rg) = parse_range(&p.range_text)
                {
                    p.range = Some(rg);
                }
                if p.new {
                    let l = ui.label("Chart type:");
                    craft_ui::ComboBox::from_id_salt("chartFromSheetType").selected_text(p.kind.label()).show_ui(ui, |ui| {
                        for k in crate::ribbon::chart_menu_types().into_iter().flatten() {
                            ui.selectable_value(&mut p.kind, k, k.label());
                        }
                    });
                    let _ = l;
                }
            });
            let data = p.range.ok_or_else(|| "pick some cells".to_string()).and_then(|rg| dais_engine::cmd::insert::data_from_cells(&p.rows, rg));
            ui.add_space(6.0);
            ui.horizontal_top(|ui| {
                let base = if p.new { Chart::sample(p.kind) } else { selected_chart(app).map(|c| c.0).unwrap_or_else(|| Chart::sample(p.kind)) };
                match &data {
                    Ok(v) => preview(app, ui, &with_data(&base, v), vec2(240.0, 150.0)),
                    Err(e) => {
                        ui.colored_label(ui.visuals().error_fg_color, format!("{}.", capitalize(e)));
                    }
                }
                ui.vertical(|ui| {
                    if let Some(e) = &p.error {
                        ui.colored_label(ui.visuals().error_fg_color, e);
                    }
                    let label = if p.new { "Insert Chart" } else { "Use for This Chart" };
                    if ui.add_enabled(data.is_ok(), egui::Button::new(label).min_size(vec2(120.0, 26.0))).clicked() {
                        let mut args = json!({"path": p.path, "range": p.range.map(range_text), "new": p.new});
                        if let Some(s) = &p.sheet {
                            args["sheet"] = json!(s);
                        }
                        if p.new {
                            args["type"] = json!(format!("{:?}", p.kind));
                        }
                        match app.run("chart.fromSheet", args) {
                            Ok(_) => done = true,
                            Err(e) => p.error = Some(capitalize(&e)),
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        done = true;
                    }
                });
            });
        });
    if let Some(s) = reload
        && let Err(e) = load(app, &mut p, Some(&s))
    {
        p.error = Some(capitalize(&e));
    }
    if open && !done {
        app.sedge.sheet_pick = Some(p);
    }
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// The sheet's cells, drawn as a grid; a drag picks the range.
fn sheet_grid(ui: &mut Ui, p: &mut SheetPick) {
    let rows = p.rows.len().max(1);
    let cols = p.rows.iter().map(Vec::len).max().unwrap_or(0).max(1);
    let visuals = ui.visuals().clone();
    let pick_fill = visuals.selection.bg_fill.gamma_multiply(0.45);
    let line = visuals.widgets.noninteractive.bg_stroke.color;
    let text = visuals.text_color();
    egui::ScrollArea::both().max_height(330.0).id_salt("sheetPickScroll").show(ui, |ui| {
        let size = vec2(PICK_HEAD.x + PICK_CELL.x * cols as f32, PICK_HEAD.y + PICK_CELL.y * rows as f32);
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Grid, true, "Spreadsheet cells; drag to pick a range"));
        let painter = ui.painter_at(rect);
        let cell_at = |pos: egui::Pos2| -> Option<(usize, usize)> {
            let x = pos.x - rect.min.x - PICK_HEAD.x;
            let y = pos.y - rect.min.y - PICK_HEAD.y;
            (x >= 0.0 && y >= 0.0).then(|| (((y / PICK_CELL.y) as usize).min(rows - 1), ((x / PICK_CELL.x) as usize).min(cols - 1)))
        };
        if let Some(pos) = resp.interact_pointer_pos()
            && let Some((r, c)) = cell_at(pos)
        {
            if resp.drag_started() || resp.clicked() || p.anchor.is_none() {
                p.anchor = Some((r, c));
            }
            if let Some((ar, ac)) = p.anchor {
                p.range = Some((ar.min(r), ac.min(c), ar.max(r), ac.max(c)));
                p.range_text = p.range.map(range_text).unwrap_or_default();
            }
        }
        if resp.drag_stopped() || resp.clicked() {
            p.anchor = None;
        }
        let clip = ui.clip_rect();
        let font = egui::FontId::proportional(12.5);
        let head_font = egui::FontId::proportional(11.0);
        painter.rect_filled(Rect::from_min_size(rect.min, vec2(size.x, PICK_HEAD.y)), 0.0, visuals.faint_bg_color);
        painter.rect_filled(Rect::from_min_size(rect.min, vec2(PICK_HEAD.x, size.y)), 0.0, visuals.faint_bg_color);
        for c in 0..cols {
            let x = rect.min.x + PICK_HEAD.x + PICK_CELL.x * c as f32;
            painter.text(
                egui::pos2(x + PICK_CELL.x / 2.0, rect.min.y + PICK_HEAD.y / 2.0),
                egui::Align2::CENTER_CENTER,
                column_letters(c),
                head_font.clone(),
                visuals.weak_text_color(),
            );
        }
        for r in 0..rows {
            let y = rect.min.y + PICK_HEAD.y + PICK_CELL.y * r as f32;
            if y > clip.max.y || y + PICK_CELL.y < clip.min.y {
                continue;
            }
            painter.text(
                egui::pos2(rect.min.x + PICK_HEAD.x / 2.0, y + PICK_CELL.y / 2.0),
                egui::Align2::CENTER_CENTER,
                (r + 1).to_string(),
                head_font.clone(),
                visuals.weak_text_color(),
            );
            for c in 0..cols {
                let cell = Rect::from_min_size(egui::pos2(rect.min.x + PICK_HEAD.x + PICK_CELL.x * c as f32, y), PICK_CELL);
                if cell.min.x > clip.max.x || cell.max.x < clip.min.x {
                    continue;
                }
                let inside = p.range.is_some_and(|(r0, c0, r1, c1)| (r0..=r1).contains(&r) && (c0..=c1).contains(&c));
                if inside {
                    painter.rect_filled(cell, 0.0, pick_fill);
                }
                painter.rect_stroke(cell, 0.0, Stroke::new(0.5, line), egui::StrokeKind::Inside);
                if let Some(t) = p.rows.get(r).and_then(|row| row.get(c)).filter(|t| !t.is_empty()) {
                    let numeric = t.replace([',', '$', '%'], "").trim().parse::<f64>().is_ok();
                    let shown: String = if t.chars().count() > 12 { t.chars().take(11).chain(std::iter::once('…')).collect() } else { t.clone() };
                    let (pos, align) = if numeric {
                        (egui::pos2(cell.max.x - 5.0, cell.center().y), egui::Align2::RIGHT_CENTER)
                    } else {
                        (egui::pos2(cell.min.x + 5.0, cell.center().y), egui::Align2::LEFT_CENTER)
                    };
                    painter.text(pos, align, shown, font.clone(), text);
                }
            }
        }
        if let Some((r0, c0, r1, c1)) = p.range {
            let a = egui::pos2(rect.min.x + PICK_HEAD.x + PICK_CELL.x * c0 as f32, rect.min.y + PICK_HEAD.y + PICK_CELL.y * r0 as f32);
            let b = egui::pos2(rect.min.x + PICK_HEAD.x + PICK_CELL.x * (c1 + 1) as f32, rect.min.y + PICK_HEAD.y + PICK_CELL.y * (r1 + 1) as f32);
            painter.rect_stroke(Rect::from_min_max(a, b), 0.0, Stroke::new(2.0, visuals.selection.stroke.color), egui::StrokeKind::Inside);
        }
    });
}

// ---- Insert › Chart gallery -----------------------------------------------------------------------

/// Every chart type as a small picture of itself; a click inserts one, or changes the selected
/// chart's type (`change`). Ends with Chart from a Spreadsheet.
pub(crate) fn gallery(app: &mut SlideApp, ui: &mut Ui, change: Option<dais_model::ShapeId>) {
    ui.set_min_width(468.0);
    let ctx = ui.ctx().clone();
    let slide = app.session.active().map_or(0, |d| d.selection.slide);
    let current = selected_chart(app).map(|c| c.0.kind);
    egui::ScrollArea::vertical().max_height(480.0).show(ui, |ui| {
        let mut first = true;
        for group in crate::ribbon::chart_menu_types().split(Option::is_none) {
            if !first {
                ui.separator();
            }
            first = false;
            egui::Grid::new(("chartGallery", group.len(), group.first().copied().flatten().map(|k| k.label()))).spacing(vec2(6.0, 6.0)).show(
                ui,
                |ui| {
                    for (i, k) in group.iter().flatten().enumerate() {
                        // Without the sample's title, which is too small to read at this size.
                        let mut sample = Chart::sample(*k);
                        sample.title = None;
                        let tex = app.session.active().and_then(|d| app.textures.chart(&ctx, &d.doc, slide, &sample, 208));
                        let r = ui
                            .vertical_centered(|ui| {
                                ui.set_width(108.0);
                                let selected = change.is_some() && current == Some(*k);
                                let r = match &tex {
                                    Some(t) => {
                                        ui.add(egui::Button::image(egui::Image::new(t).fit_to_exact_size(vec2(104.0, 65.0))).selected(selected))
                                    }
                                    None => ui.add_sized([104.0, 65.0], egui::Button::new("").selected(selected)),
                                };
                                ui.add(egui::Label::new(egui::RichText::new(k.label()).small()).truncate().selectable(false));
                                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, k.label()));
                                r
                            })
                            .inner;
                        if r.hovered()
                            && let Some(big) = app.session.active().and_then(|d| app.textures.chart(&ctx, &d.doc, slide, &sample, 520))
                        {
                            r.show_tooltip_ui(|ui| {
                                ui.add(egui::Image::new(&big).fit_to_exact_size(vec2(320.0, 200.0)));
                            });
                        }
                        if r.clicked() {
                            let res = match change {
                                Some(id) => app.run("chart.type", json!({"id": id.0, "type": format!("{k:?}")})),
                                None => app.run("insert.chart", json!({"type": format!("{k:?}")})),
                            };
                            if let Err(e) = res {
                                app.set_status(e);
                            }
                            ui.close();
                        }
                        if i % 4 == 3 {
                            ui.end_row();
                        }
                    }
                },
            );
        }
        if change.is_none() {
            ui.separator();
            if ui.button("Chart from a Spreadsheet…").on_hover_text("Pick cells from a .xlsx, .xls, .ods or .csv file").clicked() {
                if let Err(e) = open_picker(app, true) {
                    app.set_status(e);
                }
                ui.close();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn a_charts_data_round_trips_through_the_grid() {
        let c = Chart::sample(ChartType::Column);
        let g = grid_of(&c);
        assert_eq!(g.len(), c.categories.len() + 1);
        assert_eq!(g[0].len(), c.series.len() + 1);
        let data = dais_engine::cmd::insert::data_from_cells(&g, (0, 0, g.len() - 1, g[0].len() - 1)).unwrap();
        let back = with_data(&c, &data);
        assert_eq!(back.categories, c.categories);
        assert_eq!(back.series.iter().map(|s| s.values.clone()).collect::<Vec<_>>(), c.series.iter().map(|s| s.values.clone()).collect::<Vec<_>>());
    }
}
