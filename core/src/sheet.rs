//! Spreadsheet: IronCalc does the calculation, this adds Thai dates, BAHTTEXT and viewport JSON.
use crate::layout::{self, Align, Item, Look};
use crate::{docx, fonts, thai};
use ironcalc::export::save_xlsx_to_writer;
use ironcalc::import::load_from_xlsx_bytes;
use ironcalc_base::expressions::types::Area;
use ironcalc_base::types::{BorderItem, BorderStyle, Color, HorizontalAlignment, Style, VerticalAlignment};
use ironcalc_base::{BorderArea, ClipboardData, Model, UserModel};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::rc::Rc;

pub mod chart;
pub mod extra;
mod names;
mod print;
#[cfg(test)]
pub use print::header;
mod tools;
mod xlsx;
use extra::{Extras, SheetX, R4};

type Parts = std::collections::BTreeMap<String, Rc<Vec<u8>>>;

/// Day-first dates, as Thai users type them.
const LOCALE: &str = "en-GB";
const TZ: &str = "Asia/Bangkok";
pub const THAI_DATE: &str = "[$-107041E]d mmm yyyy";

pub struct Book {
    pub um: UserModel<'static>,
    clip: Option<(String, Value, bool)>,
    baht: HashMap<(u32, i32, i32), String>,
    /// Things in the opened file that saving would drop.
    pub lost: Vec<&'static str>,
    ex: Rc<Extras>,
    /// Extras of a sheet that has none.
    none: SheetX,
    /// One entry for each thing the user did, however many changes the engine made of it.
    steps: Vec<Step>,
    undone: Vec<(usize, Step)>,
    count: u64,
    pub show_formulas: bool,
}

/// Where the engine's name mark and the extras stood before (or, once undone, after) a step.
struct Step {
    mark: String,
    ex: Rc<Extras>,
}

fn area(s: u32, r: R4) -> Area {
    Area { sheet: s, row: r[0], column: r[1], height: r[2] - r[0] + 1, width: r[3] - r[1] + 1 }
}

fn inner_baht(f: &str) -> Option<&str> {
    let t = f.trim();
    let head = t.get(..10)?;
    if !head.eq_ignore_ascii_case("=BAHTTEXT(") || !t.ends_with(')') {
        return None;
    }
    // The closing bracket must belong to BAHTTEXT itself.
    let body = &t[10..t.len() - 1];
    let mut d = 0;
    for c in body.chars() {
        match c {
            '(' => d += 1,
            ')' => d -= 1,
            _ => {}
        }
        if d < 0 {
            return None;
        }
    }
    Some(body)
}

/// Dates with Thai month names, Buddhist years or Thai digits. None when the format is not one of those.
pub fn thai_format(v: f64, fmt: &str) -> Option<String> {
    let fmt = fmt.split(';').next().unwrap_or(fmt);
    let low = fmt.to_lowercase();
    let mut buddhist = low.contains("bb");
    let (mut digits, mut names) = (false, false);
    if let Some(i) = low.find("[$-") {
        let code = &low[i + 3..i + low[i..].find(']')?];
        let (tag, cal) = code.split_once(',').unwrap_or((code, code));
        names = tag == "th-th" || code.ends_with("41e");
        if names {
            let n = u32::from_str_radix(if code.contains(',') { cal } else { code }, 16).unwrap_or(0);
            let (num, c) = if code.contains(',') { (n >> 8 & 0xff, n & 0xff) } else { (n >> 24, n >> 16 & 0xff) };
            digits = num == 0xd;
            buddhist |= c == 7;
        }
    }
    if !names && !buddhist {
        return None;
    }
    let body: String = {
        let mut s = String::new();
        let mut skip = false;
        for c in fmt.chars() {
            match c {
                '[' => skip = true,
                ']' if skip => skip = false,
                c if !skip => s.push(c),
                _ => {}
            }
        }
        s
    };
    let c: Vec<char> = body.chars().collect();
    if !c.iter().any(|c| matches!(c.to_ascii_lowercase(), 'd' | 'y' | 'b' | 'm')) {
        return None;
    }
    let (y, m, d) = thai::serial_to_ymd(v)?;
    let secs = ((v - v.floor()) * 86400.0).round() as u32;
    let wd = (v.floor() as i64 + 6).rem_euclid(7) as usize;
    const DAYS: [&str; 7] = ["อาทิตย์", "จันทร์", "อังคาร", "พุธ", "พฤหัสบดี", "ศุกร์", "เสาร์"];
    const DSH: [&str; 7] = ["อา.", "จ.", "อ.", "พ.", "พฤ.", "ศ.", "ส."];
    let year = if buddhist { y + 543 } else { y };
    let mut o = String::new();
    let mut i = 0;
    let mut after_h = false;
    while i < c.len() {
        let k = c[i].to_ascii_lowercase();
        let mut n = 1;
        while i + n < c.len() && c[i + n].to_ascii_lowercase() == k {
            n += 1;
        }
        match k {
            '"' => {
                n = 1;
                while i + n < c.len() && c[i + n] != '"' {
                    o.push(c[i + n]);
                    n += 1;
                }
                n += 1;
            }
            '\\' => {
                if let Some(x) = c.get(i + 1) {
                    o.push(*x);
                }
                n = 2;
            }
            '@' | '_' | '*' => n = 1,
            'd' => match n {
                1 => o += &d.to_string(),
                2 => o += &format!("{d:02}"),
                3 => o += DSH[wd],
                _ => o += DAYS[wd],
            },
            'm' if after_h || c[(i + n).min(c.len())..].iter().find(|c| c.is_ascii_alphabetic()).is_some_and(|c| c.eq_ignore_ascii_case(&'s')) => o += &format!("{:02}", secs / 60 % 60),
            'm' => match n {
                1 => o += &m.to_string(),
                2 => o += &format!("{m:02}"),
                3 => o += thai::MONTHS_SHORT[m as usize - 1],
                _ => o += thai::MONTHS[m as usize - 1],
            },
            'y' | 'b' => o += &if n <= 2 { format!("{:02}", year % 100) } else { year.to_string() },
            'h' => o += &if n == 1 { (secs / 3600).to_string() } else { format!("{:02}", secs / 3600) },
            's' => o += &format!("{:02}", secs % 60),
            _ => {
                n = 1;
                o.push(c[i]);
            }
        }
        if k.is_ascii_alphabetic() {
            after_h = k == 'h';
        }
        i += n;
    }
    Some(if digits { thai::to_thai_digits(&o) } else { o })
}

/// "24/12/2569" typed with a Buddhist year: the same date in the common era.
fn buddhist_input(s: &str) -> Option<String> {
    let p: Vec<&str> = s.split(['/', '-']).collect();
    let [d, m, y] = p[..] else { return None };
    let (d, m, y): (u32, u32, i32) = (d.parse().ok()?, m.parse().ok()?, y.parse().ok()?);
    ((1..=31).contains(&d) && (1..=12).contains(&m) && (2443..=2643).contains(&y)).then(|| format!("{d}/{m}/{}", y - 543))
}

impl Book {
    fn wrap(um: UserModel<'static>, lost: Vec<&'static str>) -> Book {
        let mut b = Book { um, clip: None, baht: HashMap::new(), lost, ex: Rc::default(), none: SheetX { page: extra::Page { fit: Some([1, 0]), ..Default::default() }, ..Default::default() }, steps: vec![], undone: vec![], count: 0, show_formulas: false };
        b.recalc();
        b
    }

    pub fn new() -> Result<Book, String> {
        Ok(Self::wrap(UserModel::new_empty("สมุดงาน", LOCALE, TZ, "en")?, vec![]))
    }

    pub fn open(bytes: &[u8], name: &str) -> Result<Book, String> {
        let mut parts = docx::unzip(bytes)?;
        // The engine cannot follow notes written with a full path; they are read here anyway.
        let mut own = false;
        let plain = parts.clone();
        for (_, v) in parts.iter_mut().filter(|p| p.0.starts_with("xl/worksheets/_rels/")) {
            let Ok(mut x) = crate::xml::parse(v) else { continue };
            let n = x.kids.len();
            x.kids.retain(|r| !matches!(r, crate::xml::X::El(e) if e.attr("Type").is_some_and(|t| t.ends_with("/comments"))));
            if x.kids.len() != n {
                own = true;
                *v = Rc::new(x.xml().into_bytes());
            }
        }
        let packed;
        let bytes = if names::encode_parts(&mut parts) | own {
            packed = docx::zip_parts(&parts)?;
            &packed[..]
        } else {
            bytes
        };
        let wb = load_from_xlsx_bytes(bytes, name, LOCALE, TZ).map_err(|e| format!("เปิดตารางไม่ได้: {e}"))?;
        let mut m = Model::from_workbook(wb, "en")?;
        m.evaluate();
        let mut b = Self::wrap(UserModel::from_model(m), vec![]);
        let sheets = b.sheet_list();
        let (ex, lost) = {
            let size = |s: usize, rows: bool, i: i32| b.sizes(s as u32, rows, i, i)[0];
            let theme = |n: &str| b.theme_color(n);
            xlsx::read(&plain, &xlsx::Env { sheets: &sheets, size: &size, theme: &theme })
        };
        b.ex = Rc::new(ex);
        b.lost = lost;
        b.settle_filters();
        Ok(b)
    }

    pub fn open_csv(text: &str) -> Result<Book, String> {
        let mut b = Self::new()?;
        let text = text.trim_start_matches('\u{feff}');
        let first = text.lines().next().unwrap_or("");
        let sep = ['\t', ';', ','].into_iter().max_by_key(|s| first.matches(*s).count()).unwrap_or(',');
        b.um.pause_evaluation();
        let (mut row, mut col, mut cell, mut quoted) = (1, 1, String::new(), false);
        let mut it = text.chars().peekable();
        let put = |b: &mut Book, r: i32, c: i32, s: &mut String| -> Result<(), String> {
            let t = std::mem::take(s);
            if t.is_empty() {
                return Ok(());
            }
            // Codes such as 0812345678 must keep their leading zero; formulas are not run from CSV.
            let code = t.len() > 1 && t.starts_with('0') && t.bytes().all(|b| b.is_ascii_digit());
            let t = if code || t.starts_with('=') { format!("'{t}") } else { t };
            b.um.set_user_input(0, r, c, &t)
        };
        while let Some(ch) = it.next() {
            match ch {
                '"' if quoted && it.peek() == Some(&'"') => {
                    cell.push('"');
                    it.next();
                }
                '"' if quoted || cell.is_empty() => quoted = !quoted,
                '\r' if !quoted => {}
                '\n' if !quoted => {
                    put(&mut b, row, col, &mut cell)?;
                    row += 1;
                    col = 1;
                }
                c if c == sep && !quoted => {
                    put(&mut b, row, col, &mut cell)?;
                    col += 1;
                }
                c => cell.push(c),
            }
        }
        put(&mut b, row, col, &mut cell)?;
        b.um.resume_evaluation();
        b.um.evaluate();
        b.recalc();
        Ok(b)
    }

    /// Fill in BAHTTEXT results, which the calculation engine does not have.
    fn recalc(&mut self) {
        self.baht.clear();
        let mut cells = vec![];
        for i in self.um.get_model().get_all_cells() {
            if let Ok(Some(f)) = self.um.get_model().get_cell_formula(i.index, i.row, i.column) {
                if let Some(x) = inner_baht(&f) {
                    cells.push((i.index, i.row, i.column, format!("={x}")));
                }
            }
        }
        if cells.is_empty() {
            return;
        }
        let bytes = self.um.to_bytes();
        let Ok(mut m) = Model::from_bytes(&bytes, "en") else { return };
        for (s, r, c, f) in &cells {
            let _ = m.set_user_input(*s, *r, *c, f.clone());
        }
        m.evaluate();
        for (s, r, c, _) in cells {
            use ironcalc_base::cell::CellValue::*;
            let t = match m.get_cell_value_by_index(s, r, c) {
                Ok(Number(n)) => thai::baht_text(n),
                Ok(None) => thai::baht_text(0.0),
                Ok(String(t)) if t.starts_with('#') => t,
                _ => "#VALUE!".into(),
            };
            self.baht.insert((s, r, c), t);
        }
    }

    pub fn save(&self) -> Result<Vec<u8>, String> {
        let cur = save_xlsx_to_writer(self.um.get_model(), std::io::Cursor::new(Vec::new())).map_err(|e| format!("บันทึกไม่ได้: {e}"))?;
        let mut parts = docx::unzip(&cur.into_inner())?;
        names::decode_parts(&mut parts);
        // Store the real BAHTTEXT text, so other programs show it before they recalculate.
        for ((s, r, c), t) in &self.baht {
            let path = format!("xl/worksheets/sheet{}.xml", s + 1);
            let Some(x) = parts.get(&path) else { continue };
            let x = String::from_utf8_lossy(x).into_owned();
            let cell = format!("<c r=\"{}{r}\"", col_name(*c));
            let Some(a) = x.find(&cell) else { continue };
            let Some(e) = x[a..].find("</c>").map(|e| a + e) else { continue };
            let old = &x[a..e];
            let (Some(f0), Some(f1)) = (old.find("<f"), old.find("</f>")) else { continue };
            let head: String = old[..f0].split(' ').filter(|p| !p.starts_with("t=") && !p.starts_with("cm=")).collect::<Vec<_>>().join(" ");
            let head = head.trim_end_matches('>').to_string();
            // The engine does not know the function and writes it as a small-letter array formula.
            let f = old[f0..f1].split_once('>').map_or("", |f| f.1);
            let f = if f.get(..8).is_some_and(|n| n.eq_ignore_ascii_case("BAHTTEXT")) { format!("BAHTTEXT{}", &f[8..]) } else { f.to_string() };
            let new = format!("{head} t=\"str\"><f>{f}</f><v>{}</v>", crate::xml::esc(t));
            parts.insert(path, Rc::new([&x[..a], &new, &x[e..]].concat().into_bytes()));
        }
        let cells = xlsx::Cells {
            text: &|s, r, c| self.text(s, r, c),
            formula: &|s, r, c| self.content(s, r, c),
            data: &|c| self.chart_data(c),
            tab: &|id| self.um.get_worksheets_properties().iter().find(|p| p.sheet_id == id).and_then(|p| self.color(&p.color)),
        };
        xlsx::write(&mut parts, &self.ex, &self.sheet_list(), &cells)?;
        docx::zip_parts(&parts)
    }

    /// What was typed in a cell.
    pub fn content(&self, s: u32, r: i32, c: i32) -> String {
        names::decode(&self.um.get_cell_content(s, r, c).unwrap_or_default())
    }

    pub fn text(&self, s: u32, r: i32, c: i32) -> String {
        self.styled_text(s, r, c, None)
    }

    fn styled_text(&self, s: u32, r: i32, c: i32, st: Option<&Style>) -> String {
        if let Some(t) = self.baht.get(&(s, r, c)) {
            return t.clone();
        }
        let own;
        let st = match st {
            Some(s) => s,
            None => {
                own = self.um.get_cell_style(s, r, c).unwrap_or_default();
                &own
            }
        };
        if st.num_fmt.contains("[$-") || st.num_fmt.contains("bb") {
            if let Ok(ironcalc_base::cell::CellValue::Number(n)) = self.um.get_model().get_cell_value_by_index(s, r, c) {
                if let Some(t) = thai_format(n, &st.num_fmt) {
                    return t;
                }
            }
        }
        self.um.get_formatted_cell_value(s, r, c).unwrap_or_default()
    }

    pub fn input(&mut self, s: u32, r: i32, c: i32, text: &str) -> Result<(), String> {
        self.guard("input", s, [r, c, r, c])?;
        self.step(|b| {
            b.put(s, r, c, text)?;
            b.fix_tables(s, [r, c, r, c])
        })?;
        self.recalc();
        Ok(())
    }

    /// Write one cell the way a Thai user types it.
    fn put(&mut self, s: u32, r: i32, c: i32, text: &str) -> Result<(), String> {
        let t = text.trim();
        // ๑๒๓ typed as a number is a number.
        let plain = thai::to_arabic_digits(t);
        let numeric = plain != t && plain.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '/' | '%'));
        let v = if numeric { plain } else { text.to_string() };
        if let Some(d) = buddhist_input(v.trim()) {
            self.um.update_range_style(&area(s, [r, c, r, c]), "num_fmt", THAI_DATE)?;
            self.um.set_user_input(s, r, c, &d)?;
            // The engine picks its own date format while reading; put ours back.
            if self.um.get_cell_style(s, r, c)?.num_fmt != THAI_DATE {
                self.um.update_range_style(&area(s, [r, c, r, c]), "num_fmt", THAI_DATE)?;
            }
        } else {
            // The engine breaks on XNPV with two values instead of three.
            if v.starts_with('=') && tools::short_xnpv(&v) {
                return Err("XNPV ต้องมีครบ 3 ค่า: อัตรา, จำนวนเงิน, วันที่".into());
            }
            self.um.set_user_input(s, r, c, &if v.starts_with('=') { names::encode(&v) } else { v })?;
        }
        Ok(())
    }

    fn style_json(&self, st: &Style) -> Value {
        let col = |c: &Color| if matches!(c, Color::None) { Value::Null } else { json!(self.um.resolve_color(c)) };
        let bd = |b: &Option<BorderItem>| {
            b.as_ref().map_or(Value::Null, |b| {
                let w = match b.style {
                    BorderStyle::Thin | BorderStyle::Dotted => 1.0,
                    BorderStyle::Thick | BorderStyle::Double => 3.0,
                    _ => 2.0,
                };
                let c = if matches!(b.color, Color::None) { "#000000".into() } else { self.um.resolve_color(&b.color) };
                let dash = match b.style {
                    BorderStyle::Dotted => 1,
                    BorderStyle::Double => 3,
                    BorderStyle::MediumDashed | BorderStyle::MediumDashDot | BorderStyle::MediumDashDotDot | BorderStyle::SlantDashDot => 2,
                    _ => 0,
                };
                json!([w, c, dash])
            })
        };
        let al = st.alignment.clone().unwrap_or_default();
        json!({
            "b": st.font.b, "i": st.font.i, "u": st.font.u, "s": st.font.strike, "sz": st.font.sz, "font": st.font.name, "color": col(&st.font.color), "fill": col(&st.fill.color),
            "fmt": st.num_fmt, "wrap": al.wrap_text,
            "h": match al.horizontal { HorizontalAlignment::Center | HorizontalAlignment::CenterContinuous => "center", HorizontalAlignment::Right => "right", HorizontalAlignment::Left => "left", _ => "" },
            "v": match al.vertical { VerticalAlignment::Top => "top", VerticalAlignment::Center => "center", _ => "bottom" },
            "bt": bd(&st.border.top), "bl": bd(&st.border.left), "bb": bd(&st.border.bottom), "br": bd(&st.border.right),
        })
    }

    /// Cells of a block for the screen. `skip` leaves hidden rows out; "rows" tells which are there.
    pub fn view(&self, s: u32, r: [i32; 4], skip: bool) -> Result<Value, String> {
        let mut styles: Vec<(Style, Value)> = vec![];
        let mut cells = vec![];
        let mut marks = vec![];
        let x = self.x(s);
        let hidden = if skip { self.hidden_rows(s) } else { Default::default() };
        let rows: Vec<i32> = (r[0]..=r[2]).filter(|r| !hidden.contains(r)).collect();
        for &row in &rows {
            for col in r[1]..=r[3] {
                let e = self.um.get_extended_cell_style(s, row, col)?;
                let mut st = e.style;
                self.dress(s, row, col, &mut st);
                let mut t = if self.show_formulas { self.content(s, row, col) } else { self.styled_text(s, row, col, Some(&st)) };
                let mut m = serde_json::Map::new();
                if let Some(i) = &e.icon {
                    m.insert("ic".into(), serde_json::from_str(&layout::items_json(&print::icon_items(i, 1, 1, &self.color(&i.color).unwrap_or_default()))).unwrap_or_default());
                    if !i.show_value {
                        t.clear();
                    }
                }
                if let Some(q) = &e.rating {
                    let i = ironcalc_base::cf_types::CfIcon { icon: q.icon.clone(), color: q.color.clone(), show_value: true };
                    m.insert("ic".into(), serde_json::from_str(&layout::items_json(&print::icon_items(&i, q.count, q.max, &self.color(&q.color).unwrap_or_default()))).unwrap_or_default());
                    m.insert("icn".into(), json!(q.max));
                    if !q.show_value {
                        t.clear();
                    }
                }
                if let Some(d) = &e.data_bar {
                    m.insert("bar".into(), json!([d.value, d.axis_position, self.color(&d.positive_color), self.color(&d.negative_color), d.is_gradient]));
                    if !d.show_value {
                        t.clear();
                    }
                }
                if x.notes.contains_key(&(row, col)) {
                    m.insert("note".into(), json!(1));
                }
                if self.um.get_cell_link(s, row, col).ok().flatten().is_some() {
                    m.insert("link".into(), json!(1));
                }
                if let Some(f) = x.fx.get(&(row, col)).filter(|f| f.indent > 0 || f.rot > 0) {
                    m.insert("fx".into(), json!([f.indent, f.rot]));
                }
                if !m.is_empty() {
                    marks.push(json!([row, col, m]));
                }
                let i = match styles.iter().position(|x| x.0 == st) {
                    Some(i) => i,
                    None => {
                        let v = self.style_json(&st);
                        styles.push((st, v));
                        styles.len() - 1
                    }
                };
                let num = !t.is_empty() && !self.show_formulas && !self.baht.contains_key(&(s, row, col)) && matches!(self.um.get_cell_type(s, row, col), Ok(ironcalc_base::types::CellType::Number));
                cells.push(json!([t, i, num as u8]));
            }
        }
        let merges: Vec<Value> = self.um.get_merged_cells(s)?.iter().map(|m| json!([m.row, m.column, m.row + m.height - 1, m.column + m.width - 1])).collect();
        Ok(json!({"r": r, "rows": rows, "cells": cells, "styles": styles.into_iter().map(|s| s.1).collect::<Vec<_>>(), "merges": merges, "marks": marks}))
    }

    /// Sizes for a span of rows or columns, in pixels; 0 for hidden ones.
    pub fn sizes(&self, s: u32, rows: bool, a: i32, b: i32) -> Vec<f64> {
        let Ok(w) = self.um.get_model().workbook.worksheet(s) else { return vec![] };
        if rows {
            let mut v = vec![25.0; (b - a + 1).max(0) as usize];
            for r in w.rows.iter().filter(|r| r.r >= a && r.r <= b) {
                v[(r.r - a) as usize] = if r.hidden { 0.0 } else { self.um.get_row_height(s, r.r).unwrap_or(25.0) };
            }
            return v;
        }
        (a..=b).map(|i| if w.cols.iter().any(|c| c.hidden && c.min <= i && c.max >= i) { 0.0 } else { self.um.get_column_width(s, i).unwrap_or(90.0) }).collect()
    }

    pub fn info(&self) -> Value {
        json!({
            "sheets": self.um.get_worksheets_properties().iter().enumerate().map(|(i, p)| {
                let i = i as u32;
                json!({"name": p.name, "id": p.sheet_id, "color": self.color(&p.color), "hidden": p.state != "visible", "locked": self.x(i).protect.is_some(), "dim": self.dim(i), "frozen": [self.um.get_frozen_rows_count(i).unwrap_or(0), self.um.get_frozen_columns_count(i).unwrap_or(0)], "grid": self.um.get_show_grid_lines(i).unwrap_or(true)})
            }).collect::<Vec<_>>(),
            "undo": !self.steps.is_empty(), "redo": !self.undone.is_empty(), "lost": self.lost, "formulas": self.show_formulas,
        })
    }

    pub fn dim(&self, s: u32) -> [i32; 4] {
        self.um.get_model().workbook.worksheet(s).map(|w| w.dimension()).map_or([1, 1, 1, 1], |d| [d.min_row, d.min_column, d.max_row, d.max_column])
    }

    pub fn cell(&self, s: u32, r: i32, c: i32) -> Value {
        let st = self.um.get_cell_style(s, r, c).unwrap_or_default();
        json!({"content": self.content(s, r, c), "text": self.text(s, r, c), "style": self.style_json(&st)})
    }

    /// The engine's own operations; `tools.rs` holds the rest.
    fn basic(&mut self, name: &str, s: u32, r: [i32; 4], v: &Value) -> Result<Option<Value>, String> {
        let a = area(s, r);
        let sv = v.as_str().unwrap_or("");
        let um = &mut self.um;
        let mut out = Value::Null;
        match name {
            "clear" => um.range_clear_contents(&a)?,
            "clearall" => um.range_clear_all(&a)?,
            "clearfmt" => um.range_clear_formatting(&a)?,
            "style" => {
                let one = [v.clone()];
                for p in if v[0].is_array() { v.as_array().map_or(&one[..], |v| &v[..]) } else { &one[..] } {
                    um.update_range_style(&a, p[0].as_str().unwrap_or(""), p[1].as_str().unwrap_or(""))?;
                }
            }
            "border" => {
                let color = v[2].as_str().unwrap_or("#000000");
                let b: BorderArea = serde_json::from_value(json!({"item": {"style": v[1].as_str().unwrap_or("thin"), "color": color}, "type": v[0]})).map_err(|e| e.to_string())?;
                um.set_area_with_border(&a, &b)?;
            }
            "merge" | "mergecenter" | "mergeacross" => {
                let across = name == "mergeacross";
                // Asked to go on although several cells hold something: only the first of each merged cell stays.
                if v.as_bool() == Some(true) {
                    let from = if across { r[0]..=r[2] } else { r[0]..=r[0] };
                    if r[3] > r[1] {
                        for i in from {
                            um.range_clear_contents(&area(s, [i, r[1] + 1, i, r[3]]))?;
                        }
                    }
                    if !across && r[2] > r[0] {
                        um.range_clear_contents(&area(s, [r[0] + 1, r[1], r[2], r[3]]))?;
                    }
                }
                match name {
                    "merge" => um.merge_cells(&a)?,
                    "mergecenter" => um.merge_cells_center(&a)?,
                    _ => um.merge_cells_across(&a)?,
                }
            }
            "unmerge" => um.unmerge_cells(&a)?,
            "insrow" | "inscol" | "delrow" | "delcol" => {
                let rows = name.ends_with("row");
                let n = if rows { a.height } else { a.width };
                match name {
                    "insrow" => um.insert_rows(s, r[0], n)?,
                    "inscol" => um.insert_columns(s, r[1], n)?,
                    "delrow" => um.delete_rows(s, r[0], n)?,
                    _ => um.delete_columns(s, r[1], n)?,
                }
                self.shift(s, extra::Shift { rows, at: if rows { r[0] } else { r[1] }, n: if name.starts_with("ins") { n } else { -n } });
            }
            "hiderow" | "showrow" => um.set_rows_hidden(s, r[0], r[2], name == "hiderow")?,
            "hidecol" | "showcol" => um.set_columns_hidden(s, r[1], r[3], name == "hidecol")?,
            "colw" => um.set_columns_width(s, r[1], r[3], v.as_f64().unwrap_or(90.0).clamp(8.0, 1500.0))?,
            "rowh" => um.set_rows_height(s, r[0], r[2], v.as_f64().unwrap_or(25.0).clamp(8.0, 600.0))?,
            "freeze" => {
                um.set_frozen_rows_count(s, r[0] - 1)?;
                um.set_frozen_columns_count(s, r[1] - 1)?;
            }
            "unfreeze" => {
                um.set_frozen_rows_count(s, 0)?;
                um.set_frozen_columns_count(s, 0)?;
            }
            "grid" => um.set_show_grid_lines(s, v.as_bool().unwrap_or(true))?,
            "addsheet" => um.new_sheet()?,
            "dupsheet" => um.duplicate_sheet(s)?,
            "delsheet" => um.delete_sheet(s)?,
            "movesheet" => um.move_sheet(s, v.as_u64().unwrap_or(0) as u32)?,
            "hidesheet" => um.hide_sheet(s)?,
            "showsheet" => um.unhide_sheet(s)?,
            "sheetcolor" => um.set_sheet_color(s, &if sv.is_empty() { Color::None } else { Color::Rgb(sv.into()) })?,
            "filldown" => um.auto_fill_rows(&a, v.as_i64().unwrap_or(0) as i32)?,
            "fillright" => um.auto_fill_columns(&a, v.as_i64().unwrap_or(0) as i32)?,
            "copy" | "cut" => {
                self.select(s, r)?;
                let c = serde_json::to_value(self.um.copy_to_clipboard()?).map_err(|e| e.to_string())?;
                // Plain text for other programs uses what the cells show, Thai dates included.
                let d = self.dim(s);
                let mut t = vec![];
                for row in r[0]..=r[2].min(d[2]).max(r[0]) {
                    let line: Vec<String> = (r[1]..=r[3].min(d[3]).max(r[1])).map(|c| {
                        let x = self.text(s, row, c);
                        if x.contains(['\t', '\n', '"']) { format!("\"{}\"", x.replace('"', "\"\"")) } else { x }
                    }).collect();
                    t.push(line.join("\t"));
                }
                let t = t.join("\n");
                self.clip = Some((t.clone(), c, name == "cut"));
                return Ok(Some(json!(t)));
            }
            "paste" => {
                let own = self.clip.clone().filter(|c| c.0 == sv.replace("\r\n", "\n").trim_end_matches('\n'));
                match own {
                    Some((_, c, cut)) => {
                        let data: ClipboardData = serde_json::from_value(c["data"].clone()).map_err(|e| e.to_string())?;
                        let g = |i: usize| c["range"][i].as_i64().unwrap_or(1) as i32;
                        let from = [g(0), g(1), g(2), g(3)];
                        let src = c["sheet"].as_u64().unwrap_or(0) as u32;
                        let (h, w) = (from[2] - from[0] + 1, from[3] - from[1] + 1);
                        // A selection that is a whole number of copies is filled with them, as in Excel.
                        let (th, tw) = (r[2] - r[0] + 1, r[3] - r[1] + 1);
                        let fits = !cut && th % h == 0 && tw % w == 0 && th as i64 * tw as i64 <= 200_000;
                        let (nh, nw) = if fits { (th / h, tw / w) } else { (1, 1) };
                        self.um.pause_evaluation();
                        for i in 0..nh * nw {
                            let (y, x) = (r[0] + i / nw * h, r[1] + i % nw * w);
                            self.select(s, [y, x, y, x])?;
                            self.um.paste_from_clipboard(src, (from[0], from[1], from[2], from[3]), &data, cut)?;
                            self.paste_extras(src, from, s, [y, x], cut);
                        }
                        self.um.resume_evaluation();
                        self.um.evaluate();
                        if cut {
                            self.clip = None;
                        }
                    }
                    None => {
                        self.select(s, [r[0], r[1], r[0], r[1]])?;
                        self.um.paste_csv_string(&area(s, [r[0], r[1], r[0], r[1]]), sv)?;
                    }
                }
            }
            "sum" => {
                // Total under or beside the selection.
                let f = if sv.is_empty() { "SUM" } else { sv };
                let (row, col, f) = if a.height > 1 || a.width == 1 {
                    (r[2] + 1, r[1], format!("={f}({}{}:{}{})", col_name(r[1]), r[0], col_name(r[1]), r[2]))
                } else {
                    (r[0], r[3] + 1, format!("={f}({}{}:{}{})", col_name(r[1]), r[0], col_name(r[3]), r[0]))
                };
                um.set_user_input(s, row, col, &f)?;
                out = json!([row, col]);
            }
            _ => return Ok(None),
        }
        Ok(Some(out))
    }

    fn select(&mut self, s: u32, r: [i32; 4]) -> Result<(), String> {
        self.um.set_selected_sheet(s)?;
        self.um.set_selected_cell(r[0], r[1])?;
        if r[0] != r[2] || r[1] != r[3] {
            self.um.set_selected_range(r[0], r[1], r[2], r[3])?;
        }
        Ok(())
    }

    pub fn stats(&self, s: u32, r: [i32; 4]) -> Value {
        let d = self.dim(s);
        let (mut n, mut cnt, mut sum) = (0, 0, 0.0);
        let (mut min, mut max) = (f64::INFINITY, f64::NEG_INFINITY);
        let hidden = self.hidden_rows(s);
        // Rows a filter hides are not counted, as in Excel.
        for row in (r[0]..=r[2].min(d[2])).filter(|r| !hidden.contains(r)) {
            for c in r[1]..=r[3].min(d[3]) {
                match self.um.get_model().get_cell_value_by_index(s, row, c) {
                    Ok(ironcalc_base::cell::CellValue::Number(x)) => {
                        n += 1;
                        cnt += 1;
                        sum += x;
                        min = min.min(x);
                        max = max.max(x);
                    }
                    Ok(ironcalc_base::cell::CellValue::None) | Err(_) => {}
                    _ => cnt += 1,
                }
            }
        }
        json!({"count": cnt, "nums": n, "sum": sum, "avg": if n > 0 { sum / n as f64 } else { 0.0 }, "min": min, "max": max})
    }

    pub fn csv(&self, s: u32) -> String {
        let d = self.dim(s);
        let mut o = String::from("\u{feff}");
        for r in 1..=d[2] {
            let line: Vec<String> = (1..=d[3])
                .map(|c| {
                    let t = self.text(s, r, c);
                    if t.contains([',', '"', '\n']) { format!("\"{}\"", t.replace('"', "\"\"")) } else { t }
                })
                .collect();
            o += &line.join(",");
            o += "\r\n";
        }
        o
    }
}

/// Does a formula use a cell of another row, without a fixed `$` row?
fn leaves_row(f: &str, row: i32) -> bool {
    if !f.starts_with('=') {
        return false;
    }
    let c: Vec<char> = f.chars().collect();
    let (mut i, mut quote) = (1, None);
    while i < c.len() {
        match quote {
            Some(q) if c[i] == q => quote = None,
            Some(_) => {}
            None if c[i] == '"' || c[i] == '\'' => quote = Some(c[i]),
            None if c[i].is_ascii_alphabetic() && !(c[i - 1].is_alphanumeric() || matches!(c[i - 1], '_' | '.')) => {
                let a = i;
                while i < c.len() && c[i].is_ascii_alphabetic() {
                    i += 1;
                }
                let d = i;
                while i < c.len() && c[i].is_ascii_digit() {
                    i += 1;
                }
                let end = i >= c.len() || !(c[i].is_alphanumeric() || matches!(c[i], '(' | '_' | '.'));
                if d - a <= 3 && i > d && end && c[d..i].iter().collect::<String>().parse() != Ok(row) {
                    return true;
                }
                continue;
            }
            None => {}
        }
        i += 1;
    }
    false
}

/// Thai dictionary order: leading vowels sort after their consonant, tone marks last.
pub fn thai_key(s: &str) -> String {
    let c: Vec<char> = s.to_lowercase().chars().collect();
    let (mut main, mut marks) = (String::new(), String::new());
    let mut i = 0;
    while i < c.len() {
        if ('เ'..='ไ').contains(&c[i]) && i + 1 < c.len() && ('ก'..='ฮ').contains(&c[i + 1]) {
            main.push(c[i + 1]);
            main.push(c[i]);
            i += 2;
            continue;
        }
        if matches!(c[i], '\u{0e47}'..='\u{0e4e}') {
            marks.push(char::from_u32(main.chars().count() as u32 + 33).unwrap_or('~'));
            marks.push(c[i]);
        } else {
            main.push(c[i]);
        }
        i += 1;
    }
    format!("{main}\0{marks}")
}

pub fn col_name(mut c: i32) -> String {
    let mut s = String::new();
    while c > 0 {
        s.insert(0, (b'A' + ((c - 1) % 26) as u8) as char);
        c = (c - 1) / 26;
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calc_and_round_trip() {
        let mut b = Book::new().unwrap();
        b.input(0, 1, 1, "1200.50").unwrap();
        b.input(0, 2, 1, "๓๔").unwrap();
        b.input(0, 3, 1, "=SUM(A1:A2)").unwrap();
        b.input(0, 4, 1, "=BAHTTEXT(A3)").unwrap();
        b.input(0, 5, 1, "=bahttext(SUM(A1:A2)*2)").unwrap();
        b.input(0, 1, 2, "24/12/2569").unwrap();
        b.input(0, 2, 2, "24/12/2026").unwrap();
        assert_eq!(b.text(0, 3, 1), "1234.5");
        assert_eq!(b.text(0, 4, 1), "หนึ่งพันสองร้อยสามสิบสี่บาทห้าสิบสตางค์");
        assert_eq!(b.text(0, 5, 1), "สองพันสี่ร้อยหกสิบเก้าบาทถ้วน");
        assert_eq!(b.text(0, 1, 2), "24 ธ.ค. 2569");
        b.op("style", 0, [1, 1, 1, 1], &json!(["font.b", "true"])).unwrap();
        b.op("border", 0, [1, 1, 3, 1], &json!(["All", "thin"])).unwrap();
        b.op("merge", 0, [7, 1, 7, 3], &Value::Null).unwrap();
        let x = b.save().unwrap();
        let c = Book::open(&x, "t").unwrap();
        assert!(c.lost.is_empty(), "{:?}", c.lost);
        assert_eq!(c.text(0, 3, 1), "1234.5");
        assert_eq!(c.text(0, 4, 1), "หนึ่งพันสองร้อยสามสิบสี่บาทห้าสิบสตางค์");
        assert_eq!(c.text(0, 1, 2), "24 ธ.ค. 2569");
        let v = c.view(0, [1, 1, 8, 4], false).unwrap();
        assert_eq!(v["merges"], json!([[7, 1, 7, 3]]));
        assert_eq!(v["styles"][v["cells"][0][1].as_u64().unwrap() as usize]["b"], true);
        let parts = docx::unzip(&x).unwrap();
        let s = String::from_utf8_lossy(&parts["xl/worksheets/sheet1.xml"]).into_owned();
        assert!(s.contains("t=\"str\"") && s.contains("บาทห้าสิบสตางค์</v>") && !s.contains("#NAME"), "{s}");
        std::fs::write("/tmp/kd.xlsx", &x).unwrap();
        b.input(0, 1, 1, "0").unwrap();
        assert_eq!(b.text(0, 4, 1), "สามสิบสี่บาทถ้วน");
        b.op("undo", 0, [1, 1, 1, 1], &Value::Null).unwrap();
        assert_eq!(b.text(0, 3, 1), "1234.5");
    }

    #[test]
    fn copy_paste_sort_csv() {
        let mut b = Book::open_csv("ชื่อ,เบอร์\nไก่,0812345678\nเกม,2\nขวด,\"a,b\"\n").unwrap();
        assert_eq!(b.text(0, 2, 2), "0812345678");
        assert_eq!(b.text(0, 4, 2), "a,b");
        b.op("sort", 0, [2, 1, 4, 2], &json!([1, false])).unwrap();
        assert_eq!((2..5).map(|r| b.text(0, r, 1)).collect::<Vec<_>>(), ["เกม", "ไก่", "ขวด"]);
        assert_eq!(b.text(0, 3, 2), "0812345678");
        b.input(0, 1, 5, "=A2").unwrap();
        let t = b.op("copy", 0, [1, 5, 1, 5], &Value::Null).unwrap();
        b.op("paste", 0, [2, 5, 2, 5], &t).unwrap();
        assert_eq!(b.cell(0, 2, 5)["content"], "=A3");
        b.op("paste", 0, [10, 1, 10, 1], &json!("x\ty\n1\t2")).unwrap();
        assert_eq!(b.text(0, 11, 2), "2");
    }

    #[test]
    fn sort_moves_formulas_with_their_row() {
        let mut b = Book::new().unwrap();
        b.op("paste", 0, [1, 1, 1, 1], &json!("ข\t2\t10\nก\t5\t3\nค\t1\t7")).unwrap();
        for r in 1..=3 {
            b.input(0, r, 4, &format!("=B{r}*C{r}+$F$1")).unwrap();
        }
        b.input(0, 1, 6, "100").unwrap();
        b.op("sort", 0, [1, 1, 3, 4], &json!([1, false])).unwrap();
        assert_eq!((1..=3).map(|r| b.text(0, r, 4)).collect::<Vec<_>>(), ["115", "120", "107"]);
        assert_eq!(b.cell(0, 1, 4)["content"], "=B1*C1+$F$1");
        b.input(0, 2, 5, "=D1").unwrap();
        assert!(b.op("sort", 0, [1, 1, 3, 5], &json!([1, true])).is_err());
        assert!(!leaves_row("=IF(A5=\"B9\",LOG10(C5),'D8'!$A$1)", 5) && leaves_row("=SUM(B5:B6)", 5));
    }

    #[test]
    fn thai_dates() {
        assert_eq!(thai_format(46380.0, "[$-D07041E]d mmmm yyyy").unwrap(), "๒๔ ธันวาคม ๒๕๖๙");
        assert_eq!(thai_format(46380.0, "[$-41E]d mmm yy").unwrap(), "24 ธ.ค. 26");
        assert_eq!(thai_format(46380.5, "[$-th-TH,107]dddd dd/mm/yyyy hh:mm").unwrap(), "พฤหัสบดี 24/12/2569 12:00");
        assert_eq!(thai_format(46380.0, "dd/mm/bbbb").unwrap(), "24/12/2569");
        assert!(thai_format(1.0, "#,##0.00").is_none());
        assert!(thai_format(1.0, "[$-409]d mmm").is_none());
    }
}
