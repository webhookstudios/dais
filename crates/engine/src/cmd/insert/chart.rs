use super::{
    Chart, ChartType, Result, RunKind, Session, Shape, ShapeKind, Value, Xfrm, add_shape, bad, bool_param, color_value, edit_shapes, json,
    rect_param, str_param,
};

pub fn chart_type(name: &str) -> ChartType {
    match name.to_ascii_lowercase().replace(['-', '_', ' '], "").as_str() {
        "bar" | "clusteredbar" => ChartType::Bar,
        "stackedbar" => ChartType::StackedBar,
        "percentbar" => ChartType::PercentBar,
        "line" => ChartType::Line,
        "linemarkers" | "linewithmarkers" => ChartType::LineMarkers,
        "stackedline" => ChartType::StackedLine,
        "area" => ChartType::Area,
        "stackedarea" => ChartType::StackedArea,
        "pie" => ChartType::Pie,
        "doughnut" | "donut" => ChartType::Doughnut,
        "scatter" | "xy" => ChartType::Scatter,
        "bubble" => ChartType::Bubble,
        "radar" => ChartType::Radar,
        "filledradar" => ChartType::FilledRadar,
        "stackedcolumn" => ChartType::StackedColumn,
        "percentcolumn" => ChartType::PercentColumn,
        "waterfall" => ChartType::Waterfall,
        "funnel" => ChartType::Funnel,
        "histogram" => ChartType::Histogram,
        "pareto" => ChartType::Pareto,
        "treemap" => ChartType::Treemap,
        "sunburst" => ChartType::Sunburst,
        "boxwhisker" | "box" => ChartType::BoxWhisker,
        "stock" => ChartType::Stock,
        "surface" => ChartType::Surface,
        "combo" => ChartType::Combo,
        _ => ChartType::Column,
    }
}

pub(super) fn chart(s: &mut Session, p: &Value) -> Result<Value> {
    let kind = chart_type(str_param(p, "type").unwrap_or("column"));
    let mut c = Chart::sample(kind);
    if let Some(cats) = p.get("categories").and_then(Value::as_array) {
        c.categories = cats.iter().map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.to_string())).collect();
    }
    if let Some(series) = p.get("series").and_then(Value::as_array) {
        c.series = series
            .iter()
            .map(|sv| dais_model::chart::Series {
                name: sv.get("name").and_then(Value::as_str).unwrap_or("Series").to_string(),
                values: sv.get("values").and_then(Value::as_array).map(|a| a.iter().map(Value::as_f64).collect()).unwrap_or_default(),
                ..Default::default()
            })
            .collect();
    }
    if let Some(t) = p.get("title") {
        c.title = t.as_str().map(String::from);
    }
    let size = s.doc()?.doc.slide_size;
    // Below the slide's title, when it has one, so a new chart doesn't cover it.
    let title_bottom = {
        let d = s.doc()?;
        d.current_slide()
            .and_then(|sl| {
                // A placeholder usually takes its box from the layout: resolve it.
                let ctx = dais_model::resolve::Ctx::for_slide(&d.doc, sl);
                sl.shapes
                    .iter()
                    .filter(|x| matches!(x.ph_type(), Some(dais_model::PhType::Title | dais_model::PhType::CtrTitle)))
                    .map(|x| ctx.as_ref().map(|c| dais_model::resolve::xfrm(c, x)).or(x.xfrm).unwrap_or_default())
                    .map(|r| r.y + r.h)
                    .reduce(f64::max)
            })
            .filter(|b| *b > 0.0 && *b < size.height * 0.5)
    };
    let top = title_bottom.map_or(size.height * 0.15, |b| (b + size.height * 0.03).max(size.height * 0.15));
    let bottom = size.height * 0.92;
    let rect = rect_param(p, "rect").unwrap_or(Xfrm::new(size.width * 0.15, top, size.width * 0.7, (bottom - top).max(size.height * 0.3)));
    let id = add_shape(s, "insert.chart", Shape { xfrm: Some(rect), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() }, true)?;
    Ok(json!({"id": id}))
}

#[allow(dead_code)]
fn _kinds() -> RunKind {
    RunKind::Text
}

fn with_chart(s: &mut Session, p: &Value, cmd: &str, f: impl Fn(&mut Chart) -> Result<()>) -> Result<Value> {
    edit_shapes(s, p, cmd, |sh| match &mut sh.kind {
        ShapeKind::Chart(c) => f(c),
        _ => Err(bad(cmd, "not a chart")),
    })
}

pub(super) fn chart_type_cmd(s: &mut Session, p: &Value) -> Result<Value> {
    let k = chart_type(str_param(p, "type").unwrap_or("column"));
    with_chart(s, p, "chart.type", |c| {
        c.kind = k;
        c.vary_colors =
            matches!(k, ChartType::Pie | ChartType::Doughnut | ChartType::Funnel | ChartType::Treemap | ChartType::Sunburst | ChartType::Waterfall)
                || c.series.len() == 1 && c.vary_colors;
        if matches!(k, ChartType::Waterfall | ChartType::Histogram | ChartType::Pareto | ChartType::BoxWhisker) {
            c.gridlines = true;
        }
        c.raw = None;
        Ok(())
    })
}

pub(super) fn chart_data(s: &mut Session, p: &Value) -> Result<Value> {
    let cats: Option<Vec<String>> = p
        .get("categories")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.to_string())).collect());
    let series: Option<Vec<dais_model::chart::Series>> = p.get("series").and_then(Value::as_array).map(|a| {
        a.iter()
            .map(|sv| dais_model::chart::Series {
                name: sv.get("name").and_then(Value::as_str).unwrap_or("Series").to_string(),
                values: sv.get("values").and_then(Value::as_array).map(|v| v.iter().map(Value::as_f64).collect()).unwrap_or_default(),
                ..Default::default()
            })
            .collect()
    });
    let levels: Option<Vec<Vec<String>>> = p.get("levels").and_then(Value::as_array).map(|a| {
        a.iter()
            .take(dais_model::chart::MAX_LEVELS)
            .map(|l| {
                l.as_array().map(|v| v.iter().map(|x| x.as_str().map(String::from).unwrap_or_else(|| x.to_string())).collect()).unwrap_or_default()
            })
            .collect()
    });
    with_chart(s, p, "chart.data", |c| {
        if let Some(cs) = &cats {
            c.categories = cs.clone();
        }
        if let Some(l) = &levels {
            c.category_levels = l.clone();
        }
        if let Some(se) = &series {
            // Keep series formatting by position.
            let old = std::mem::take(&mut c.series);
            c.series = se
                .iter()
                .enumerate()
                .map(|(i, n)| {
                    let mut x = old.get(i).cloned().unwrap_or_default();
                    x.name = n.name.clone();
                    x.values = n.values.clone();
                    x
                })
                .collect();
        }
        c.raw = None;
        Ok(())
    })
}

fn apply_bin_options(c: &mut dais_model::chart::Chart, bin_count: Option<Option<u32>>, bin_size: Option<Option<f64>>) {
    if let Some(n) = bin_count {
        c.bin_count = n;
        if n.is_some() {
            c.bin_size = None;
        }
    }
    if let Some(w) = bin_size {
        c.bin_size = w;
        if w.is_some() {
            c.bin_count = None;
        }
    }
}

fn apply_subtotals_and_bars(c: &mut dais_model::chart::Chart, p: &Value, subtotals: Option<&[usize]>) {
    if let Some(t) = subtotals {
        let n = c.series.first().map_or(0, |s| s.values.len());
        let mut t: Vec<usize> = t.iter().copied().filter(|i| *i < n).collect();
        t.sort_unstable();
        t.dedup();
        c.subtotals = t;
    }
    if let Some(b) = p.get("upDownBars").and_then(Value::as_bool) {
        c.up_down_bars = b;
        c.raw = None;
    }
    if let Some(q) = p.get("quartiles").and_then(Value::as_str) {
        c.inclusive_quartiles = q.eq_ignore_ascii_case("inclusive");
        c.raw = None;
    }
}

pub(super) fn chart_options(s: &mut Session, p: &Value) -> Result<Value> {
    // Histogram bins: a count or a width (setting one clears the other; null for automatic).
    let bin_count = p.get("binCount").map(|v| v.as_u64().map(|n| n.clamp(1, dais_model::chart::MAX_BINS as u64) as u32));
    let bin_size = p.get("binSize").map(|v| v.as_f64().filter(|w| w.is_finite() && *w > 0.0));
    if p.get("binSize").is_some_and(|v| !v.is_null()) && bin_size.flatten().is_none() {
        return Err(bad("chart.options", "binSize must be a positive number"));
    }
    // Waterfall total points.
    let subtotals: Option<Vec<usize>> =
        p.get("subtotals").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).map(|i| i as usize).collect());
    // Colour of the chart's text (title, axes, legend, data labels); null goes back to PowerPoint's
    // default (tx1 at lumMod 65 % / lumOff 35 %).
    let text_color = match p.get("textColor") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(v) => {
            Some(Some(color_value(v).ok_or_else(|| bad("chart.options", "`textColor` is a colour: #RRGGBB, accent1…accent6, tx1…, or null"))?))
        }
    };
    with_chart(s, p, "chart.options", |c| {
        if let Some(t) = &text_color {
            c.text_color = t.clone();
            c.legend_entries.iter_mut().for_each(|e| e.color = None);
        }
        apply_bin_options(c, bin_count, bin_size);
        apply_subtotals_and_bars(c, p, subtotals.as_deref());
        if bin_count.is_some() || bin_size.is_some() || subtotals.is_some() {
            c.raw = None;
        }
        if let Some(t) = p.get("title") {
            c.title = t.as_str().map(String::from);
        }
        if let Some(l) = p.get("legend") {
            c.legend = l.as_str().map(String::from);
        }
        if let Some(v) = bool_param(p, "dataLabels") {
            c.data_labels = v;
            // A series' own setting would otherwise keep overriding the chart-wide switch.
            for series in &mut c.series {
                series.data_labels = None;
            }
        }
        if let Some(v) = bool_param(p, "gridlines") {
            c.gridlines = v;
        }
        if let Some(v) = str_param(p, "palette") {
            c.palette = v.to_string();
        }
        c.raw = None;
        Ok(())
    })
}

/// The most rows and columns `chart.readSheet` returns.
const SHOWN_ROWS: usize = 200;
const SHOWN_COLS: usize = 40;

fn sheet_bytes(p: &Value, cmd: &str) -> Result<Vec<u8>> {
    if let Some(d) = str_param(p, "data") {
        return crate::cmd::base64_decode(d.trim()).ok_or_else(|| bad(cmd, "`data` isn't valid base64"));
    }
    let path = str_param(p, "path").ok_or_else(|| bad(cmd, "`path` or `data` required"))?;
    crate::io::read_file(path).map_err(crate::EngineError::Other)
}

/// `chart.readSheet`: a workbook's sheets and the cells of one, to pick a chart's data from.
pub(super) fn chart_read_sheet(_: &mut Session, p: &Value) -> Result<Value> {
    let bytes = sheet_bytes(p, "chart.readSheet")?;
    let (sheets, i, rows) = crate::sheet::read(&bytes, str_param(p, "sheet")).map_err(|e| bad("chart.readSheet", e))?;
    let shown: Vec<Vec<String>> = rows.iter().take(SHOWN_ROWS).map(|r| r.iter().take(SHOWN_COLS).cloned().collect()).collect();
    let used = crate::sheet::used_range(&rows).map(crate::sheet::range_text);
    Ok(json!({"sheets": sheets, "sheet": sheets.get(i), "rows": shown, "totalRows": rows.len(), "used": used}))
}

/// The chart data of a range: its first row names the series, its first column the categories.
/// A cell that isn't a number is a gap.
pub fn data_from_cells(rows: &[Vec<String>], (r0, c0, r1, c1): (usize, usize, usize, usize)) -> std::result::Result<Value, String> {
    if r1 <= r0 || c1 <= c0 {
        return Err("pick at least two rows and two columns: the names, then the numbers".into());
    }
    let at = |r: usize, c: usize| rows.get(r).and_then(|row| row.get(c)).map_or("", |s| s.trim());
    let names: Vec<String> = (c0 + 1..=c1).map(|c| at(r0, c).to_string()).collect();
    let categories: Vec<String> = (r0 + 1..=r1).map(|r| at(r, c0).to_string()).collect();
    if names.len() > 64 || categories.len() > 4096 {
        return Err("a chart holds at most 64 series and 4096 categories".into());
    }
    let mut any = false;
    let series: Vec<Value> = names
        .iter()
        .enumerate()
        .map(|(j, name)| {
            let values: Vec<Value> = (0..categories.len())
                .map(|i| {
                    let t = at(r0 + 1 + i, c0 + 1 + j).replace([',', '$', '%', ' ', '€', '£'], "");
                    match t.parse::<f64>().ok().filter(|v| v.is_finite()) {
                        Some(v) => {
                            any = true;
                            json!(v)
                        }
                        None => Value::Null,
                    }
                })
                .collect();
            let name = if name.is_empty() { format!("Series {}", j + 1) } else { name.clone() };
            json!({"name": name, "values": values})
        })
        .collect();
    if !any {
        return Err("there are no numbers in those cells".into());
    }
    Ok(json!({"categories": categories, "series": series}))
}

/// `chart.fromSheet`: a range of a spreadsheet becomes the selected chart's data, or a new chart.
pub(super) fn chart_from_sheet(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "chart.fromSheet";
    let bytes = sheet_bytes(p, CMD)?;
    let (_, _, rows) = crate::sheet::read(&bytes, str_param(p, "sheet")).map_err(|e| bad(CMD, e))?;
    let range = match str_param(p, "range") {
        Some(r) => crate::sheet::parse_range(r).ok_or_else(|| bad(CMD, format!("`{r}` isn't a range like B2:E8")))?,
        None => crate::sheet::used_range(&rows).ok_or_else(|| bad(CMD, "the sheet is empty"))?,
    };
    let mut args = data_from_cells(&rows, range).map_err(|e| bad(CMD, e))?;
    let selected_chart = s.doc().ok().and_then(|d| d.selected_shapes().into_iter().find(|sh| matches!(sh.kind, ShapeKind::Chart(_))).map(|sh| sh.id));
    let new = p.get("new").and_then(Value::as_bool).unwrap_or(false);
    match selected_chart {
        Some(id) if !new => {
            args["id"] = json!(id.0);
            chart_data(s, &args)?;
            Ok(json!({"id": id.0, "range": crate::sheet::range_text(range), "inserted": false}))
        }
        _ => {
            if let Some(t) = p.get("type") {
                args["type"] = t.clone();
            }
            let r = chart(s, &args)?;
            Ok(json!({"id": r["id"], "range": crate::sheet::range_text(range), "inserted": true}))
        }
    }
}

#[cfg(test)]
mod sheet_tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn csv() -> String {
        crate::cmd::base64_encode(b"Month,North,South\nJan,10,7\nFeb,12,n/a\nMar,\"1,500\",9\n")
    }

    #[test]
    fn a_csv_range_becomes_a_new_chart_then_the_selected_ones_data() {
        let mut s = Session::with_new();
        let r = s.execute("chart.fromSheet", &json!({"data": csv(), "type": "line"})).unwrap();
        assert_eq!(r["inserted"], true);
        let chart = |s: &Session| {
            s.doc()
                .unwrap()
                .selected_shapes()
                .into_iter()
                .find_map(|sh| if let ShapeKind::Chart(c) = &sh.kind { Some((**c).clone()) } else { None })
                .unwrap()
        };
        let c = chart(&s);
        assert_eq!(c.categories, ["Jan", "Feb", "Mar"]);
        assert_eq!(c.series.len(), 2);
        assert_eq!(c.series[0].values[2], Some(1500.0), "thousands separators are read");
        assert_eq!(c.series[1].values[1], None, "text is a gap");
        assert_eq!(c.kind, ChartType::Line);
        // With the chart selected, a smaller range replaces its data instead of adding a chart.
        let before = s.doc().unwrap().doc.slides[0].shapes.len();
        let r = s.execute("chart.fromSheet", &json!({"data": csv(), "range": "A1:B3"})).unwrap();
        assert_eq!(r["inserted"], false);
        assert_eq!(s.doc().unwrap().doc.slides[0].shapes.len(), before);
        assert_eq!(chart(&s).series.len(), 1);
        assert_eq!(chart(&s).categories, ["Jan", "Feb"]);
    }

    #[test]
    fn a_new_chart_sits_below_the_slides_title() {
        let mut s = Session::with_new();
        s.execute("slide.new", &json!({"layout": "title only", "title": "Sales"})).unwrap();
        s.execute("insert.chart", &json!({})).unwrap();
        let d = s.doc().unwrap();
        let shapes = &d.current_slide().unwrap().shapes;
        let ctx = dais_model::resolve::Ctx::for_slide(&d.doc, d.current_slide().unwrap()).unwrap();
        let title = dais_model::resolve::xfrm(&ctx, shapes.iter().find(|x| x.ph_type() == Some(dais_model::PhType::Title)).unwrap());
        let chart = shapes.iter().find(|x| matches!(x.kind, ShapeKind::Chart(_))).and_then(|x| x.xfrm).unwrap();
        assert!(chart.y >= title.y + title.h, "the chart starts below the title");
        assert!(chart.y + chart.h <= d.doc.slide_size.height, "and stays on the slide");
    }

    #[test]
    fn a_range_without_numbers_is_refused() {
        let rows = vec![vec!["a".to_string(), "b".into()], vec!["c".into(), "d".into()]];
        assert!(data_from_cells(&rows, (0, 0, 1, 1)).is_err());
        assert!(data_from_cells(&rows, (0, 0, 0, 1)).is_err(), "one row is only names");
    }
}
