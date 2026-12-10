//! Spreadsheets as a grid of text, for a chart's data: Excel (.xlsx, .xlsm, 97-2003 .xls),
//! OpenDocument (.ods), and comma- or tab-separated text, read with `craft-xlsx`, `craft-xls` and
//! `craft-ods`. Adapted from Quill's mail-merge reader (`quill-formats::sheet`).

use std::collections::BTreeMap;

use craft_sheet::{CellRef, Value};

/// The file types the picker offers.
pub const EXTENSIONS: &[&str] = &["xlsx", "xlsm", "xls", "ods", "csv", "tsv", "txt"];
const MAX_ROWS: usize = 100_000;
const MAX_COLS: usize = 1_000;
const MAX_CELL_CHARS: usize = 32_767;

/// A workbook's sheet names and one sheet's rows (`sheet`: a name, or the first sheet).
/// Text files have one unnamed sheet.
pub fn read(bytes: &[u8], sheet: Option<&str>) -> Result<(Vec<String>, usize, Vec<Vec<String>>), String> {
    if craft_xls::is_xls(bytes) {
        let read = craft_xls::read(bytes).map_err(|e| e.to_string())?;
        let names: Vec<String> = read.workbook.sheets.iter().map(|s| s.name.clone()).collect();
        let i = pick(&names, sheet)?;
        return Ok((names.clone(), i, cells_to_rows(&read.workbook.sheets[i].cells, |c| format_value(&c.value))));
    }
    if bytes.starts_with(b"PK") {
        if let Ok(mut pkg) = craft_xlsx::Package::open(bytes, &craft_xlsx::Limits::default())
            && let Ok(wb) = pkg.workbook()
        {
            let names: Vec<String> = wb.sheets.iter().map(|s| s.name.clone()).collect();
            let i = pick(&names, sheet)?;
            let strings = pkg.shared_strings().map_err(|e| e.to_string())?;
            let mut grid: BTreeMap<(u32, u32), String> = BTreeMap::new();
            pkg.sheet(&wb.sheets[i], |row| {
                for cell in &row.cells {
                    if (cell.at.row as usize) < MAX_ROWS && (cell.at.col as usize) < MAX_COLS {
                        let s = format_value(&cell.value.resolve(&strings, wb.date_1904));
                        if !s.is_empty() {
                            grid.insert((cell.at.row, cell.at.col), s);
                        }
                    }
                }
                Ok(())
            })
            .map_err(|e| e.to_string())?;
            return Ok((names, i, grid_to_rows(&grid)));
        }
        if let Ok(book) = craft_ods::read(bytes, &craft_ods::Options::default()) {
            let names: Vec<String> = book.sheets.iter().map(|s| s.name.clone()).collect();
            let i = pick(&names, sheet)?;
            let rows = cells_to_rows(&book.sheets[i].cells, |c| {
                if !c.text.is_empty() { clamp(c.text.clone()) } else { c.value().map(|v| format_value(&v)).unwrap_or_default() }
            });
            return Ok((names, i, rows));
        }
        return Err("this file isn't a spreadsheet Dais can read; save it as .xlsx, .ods or .csv and try again".into());
    }
    let text = String::from_utf8_lossy(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes)).into_owned();
    if text.contains('\0') || text.trim_start().starts_with('<') {
        return Err("this file isn't a spreadsheet; save it as .xlsx, .ods or .csv and try again".into());
    }
    let tabs = text.lines().next().is_some_and(|l| l.contains('\t'));
    Ok((Vec::new(), 0, parse_delimited(&text, if tabs { '\t' } else { ',' })))
}

fn pick(names: &[String], want: Option<&str>) -> Result<usize, String> {
    if names.is_empty() {
        return Err("the workbook has no sheets".into());
    }
    match want.map(str::trim).filter(|w| !w.is_empty()) {
        None => Ok(0),
        Some(w) => names
            .iter()
            .position(|n| n == w)
            .or_else(|| names.iter().position(|n| n.eq_ignore_ascii_case(w)))
            .ok_or_else(|| format!("no sheet named `{w}`")),
    }
}

/// Comma- (or tab-) separated text with quoted fields ("a, b", "say ""hi""").
pub fn parse_delimited(text: &str, sep: char) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            '"' if quoted => quoted = false,
            '"' if field.is_empty() => quoted = true,
            c if c == sep && !quoted => row.push(std::mem::take(&mut field)),
            '\r' if !quoted => {}
            '\n' if !quoted => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
                if rows.len() >= MAX_ROWS {
                    return rows;
                }
            }
            c => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

fn clamp(mut s: String) -> String {
    if s.chars().count() > MAX_CELL_CHARS {
        s = s.chars().take(MAX_CELL_CHARS).collect();
    }
    s
}

fn format_value(v: &Value) -> String {
    match v {
        Value::Empty => String::new(),
        Value::Text(s) => clamp(s.to_string()),
        Value::Number(n) if n.is_finite() => {
            if n.fract() == 0.0 && n.abs() < 1e15 {
                format!("{n:.0}")
            } else {
                format!("{n}")
            }
        }
        Value::Number(_) => String::new(),
        Value::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
        Value::Error(e) => e.to_string(),
    }
}

fn cells_to_rows<C>(cells: &BTreeMap<CellRef, C>, fmt: impl Fn(&C) -> String) -> Vec<Vec<String>> {
    let mut grid: BTreeMap<(u32, u32), String> = BTreeMap::new();
    for (r, c) in cells {
        if (r.row as usize) < MAX_ROWS && (r.col as usize) < MAX_COLS {
            let s = fmt(c);
            if !s.is_empty() {
                grid.insert((r.row, r.col), s);
            }
        }
    }
    grid_to_rows(&grid)
}

/// Rows from the first one with a value; each row as long as its last value.
fn grid_to_rows(grid: &BTreeMap<(u32, u32), String>) -> Vec<Vec<String>> {
    let Some(last) = grid.keys().map(|k| k.0).max() else { return Vec::new() };
    let mut rows: Vec<Vec<String>> = vec![Vec::new(); last as usize + 1];
    for ((r, c), v) in grid {
        let row = &mut rows[*r as usize];
        if row.len() <= *c as usize {
            row.resize(*c as usize + 1, String::new());
        }
        row[*c as usize] = v.clone();
    }
    rows
}

/// `A1:D6` (either corner first, `$` allowed) as 0-based (first row, first column, last row, last column).
pub fn parse_range(r: &str) -> Option<(usize, usize, usize, usize)> {
    let cell = |c: &str| -> Option<(usize, usize)> {
        let c = c.trim().replace('$', "").to_ascii_uppercase();
        let letters: String = c.chars().take_while(char::is_ascii_alphabetic).collect();
        let digits = c.get(letters.len()..)?;
        if letters.is_empty() || letters.len() > 3 || digits.is_empty() {
            return None;
        }
        let col = letters.bytes().try_fold(0usize, |n, b| n.checked_mul(26)?.checked_add(usize::from(b - b'A') + 1))? - 1;
        let row = digits.parse::<usize>().ok()?.checked_sub(1)?;
        Some((row, col))
    };
    let (a, b) = r.split_once(':').unwrap_or((r, r));
    let ((r0, c0), (r1, c1)) = (cell(a)?, cell(b)?);
    Some((r0.min(r1), c0.min(c1), r0.max(r1), c0.max(c1)))
}

/// Column `c` (0-based) as spreadsheet letters: A, B, … Z, AA…
pub fn column_letters(mut c: usize) -> String {
    let mut s = Vec::new();
    loop {
        s.push(b'A' + (c % 26) as u8);
        if c < 26 {
            break;
        }
        c = c / 26 - 1;
    }
    s.reverse();
    String::from_utf8(s).unwrap_or_default()
}

/// The range as `A1:D6`.
pub fn range_text((r0, c0, r1, c1): (usize, usize, usize, usize)) -> String {
    format!("{}{}:{}{}", column_letters(c0), r0 + 1, column_letters(c1), r1 + 1)
}

/// The block of cells that holds the data: from the first row with anything in it down to the row
/// before the next empty one (so notes under a table stay out), across the columns those rows use.
pub fn used_range(rows: &[Vec<String>]) -> Option<(usize, usize, usize, usize)> {
    let filled = |r: &Vec<String>| r.iter().any(|c| !c.trim().is_empty());
    let r0 = rows.iter().position(filled)?;
    let r1 = rows[r0..].iter().position(|r| !filled(r)).map_or(rows.len() - 1, |n| r0 + n - 1);
    let cols = |r: &Vec<String>| r.iter().enumerate().filter(|(_, c)| !c.trim().is_empty()).map(|(i, _)| i).collect::<Vec<_>>();
    let all: Vec<usize> = rows[r0..=r1].iter().flat_map(cols).collect();
    Some((r0, *all.iter().min()?, r1, *all.iter().max()?))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn ranges_read_either_way_round_and_print_back() {
        assert_eq!(parse_range("B2:D5"), Some((1, 1, 4, 3)));
        assert_eq!(parse_range("$D$5:b2"), Some((1, 1, 4, 3)));
        assert_eq!(parse_range("2:B"), None);
        assert_eq!(range_text((1, 1, 4, 27)), "B2:AB5");
        let rows = parse_delimited("\nName,Sales\nA,1\nB,2\n\nNotes,later\n", ',');
        assert_eq!(used_range(&rows), Some((1, 0, 3, 1)), "the first table, not the notes under it");
    }

    #[test]
    fn quoted_csv_fields_keep_commas_and_quotes() {
        let rows = parse_delimited("Name,\"Sales, $\"\r\n\"Say \"\"hi\"\"\",12\n", ',');
        assert_eq!(rows, vec![vec!["Name".to_string(), "Sales, $".into()], vec!["Say \"hi\"".into(), "12".into()]]);
    }

    #[test]
    fn a_workbook_reads_by_sheet_name() {
        let bytes = craft_xlsx::testing::workbook(
            &[("First", r#"<row r="1"><c r="A1" t="s"><v>0</v></c></row>"#), ("Data", r#"<row r="2"><c r="B2"><v>42</v></c></row>"#)],
            &["Hello"],
        )
        .unwrap();
        let (names, i, rows) = read(&bytes, Some("data")).unwrap();
        assert_eq!(names, ["First", "Data"]);
        assert_eq!(i, 1);
        assert_eq!(rows[1][1], "42");
        assert!(read(&bytes, Some("Missing")).is_err());
    }
}
