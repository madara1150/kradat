//! What a workbook holds besides its cells: charts, pictures, notes, filters, tables, rules, page setup.
//! The calculation engine knows none of these, so they live here and follow the cells when rows or columns move.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::rc::Rc;

/// first row, first column, last row, last column
pub type R4 = [i32; 4];

/// Everything extra, by the sheet's own id, which stays the same when sheets are moved or renamed.
pub type Extras = BTreeMap<u32, SheetX>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SheetX {
    pub notes: BTreeMap<(i32, i32), Note>,
    pub filter: Option<Filter>,
    pub dv: Vec<Dv>,
    pub charts: Vec<Chart>,
    pub pics: Vec<Pic>,
    pub page: Page,
    /// Attributes of <sheetProtection>, as Excel names them.
    pub protect: Option<BTreeMap<String, String>>,
    pub tables: Vec<Table>,
    /// Outline levels of grouped rows and columns.
    pub rows: BTreeMap<i32, u8>,
    pub cols: BTreeMap<i32, u8>,
    pub fx: BTreeMap<(i32, i32), Fx>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    pub who: String,
    pub text: String,
}

/// Cell settings the engine's styles do not have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(default)]
pub struct Fx {
    pub indent: u8,
    /// Degrees as in the file: 1-90 up, 91-180 down, 255 letters on top of each other.
    pub rot: u16,
    pub unlocked: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Crit {
    Values { v: Vec<String>, blank: bool },
    Custom { a: (String, String), b: Option<(String, String)>, and: bool },
    Top { n: u32, percent: bool, bottom: bool },
    Average { above: bool },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Filter {
    pub r: R4,
    pub cols: BTreeMap<i32, Crit>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Table {
    pub name: String,
    pub r: R4,
    pub head: bool,
    pub total: bool,
    pub style: String,
    pub rows: bool,
    pub cols: bool,
    pub first: bool,
    pub last: bool,
    pub filter: Option<Filter>,
}

impl Default for Table {
    fn default() -> Self {
        Table { name: String::new(), r: [1; 4], head: true, total: false, style: "TableStyleMedium2".into(), rows: true, cols: false, first: false, last: false, filter: None }
    }
}

/// Data validation rule.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dv {
    pub r: Vec<R4>,
    /// list, whole, decimal, date, time, textLength, custom or none
    pub kind: String,
    pub op: String,
    pub f1: String,
    pub f2: String,
    pub blank: bool,
    pub drop: bool,
    /// stop, warning or information
    pub style: String,
    pub err: bool,
    pub etitle: String,
    pub emsg: String,
    pub ptitle: String,
    pub pmsg: String,
}

impl Default for Dv {
    fn default() -> Self {
        let e = String::new;
        Dv { r: vec![], kind: "list".into(), op: "between".into(), f1: e(), f2: e(), blank: true, drop: true, style: "stop".into(), err: true, etitle: e(), emsg: e(), ptitle: e(), pmsg: e() }
    }
}

/// Cells on some sheet, by sheet id.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rf {
    pub s: u32,
    pub r: R4,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ser {
    pub name: String,
    pub nref: Option<Rf>,
    pub cats: Option<Rf>,
    pub vals: Option<Rf>,
    pub color: String,
    /// Kind of this series when it differs from the chart's: bars with a line on top.
    pub kind: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chart {
    pub id: u32,
    /// col, bar, line, area, pie, doughnut, scatter, radar
    pub kind: String,
    /// clustered, stacked or percent
    pub group: String,
    pub title: String,
    pub xt: String,
    pub yt: String,
    /// b, r, t, l or empty for none
    pub legend: String,
    pub labels: bool,
    pub grid: bool,
    pub marks: bool,
    pub smooth: bool,
    /// Bars run from the top down.
    pub rev: bool,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub ser: Vec<Ser>,
    pub at: [f64; 4],
    pub size: [f64; 2],
    /// The chart part as it came, written back until the chart is changed here.
    #[serde(skip)]
    pub raw: Option<Rc<Vec<u8>>>,
}

impl Default for Chart {
    fn default() -> Self {
        let e = String::new;
        Chart { id: 0, kind: "col".into(), group: "clustered".into(), title: e(), xt: e(), yt: e(), legend: "b".into(), labels: false, grid: true, marks: false, smooth: false, rev: true, min: None, max: None, ser: vec![], at: [1.0, 1.0, 0.0, 0.0], size: [520.0, 320.0], raw: None }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pic {
    pub id: u32,
    /// row, column, pixels down and pixels right inside that cell
    pub at: [f64; 4],
    pub size: [f64; 2],
    pub alt: String,
    #[serde(skip)]
    pub data: Rc<Vec<u8>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Page {
    pub land: bool,
    /// Excel's number: 9 A4, 8 A3, 11 A5, 1 Letter, 5 Legal
    pub paper: u32,
    /// left, right, top, bottom, header, footer in inches
    pub m: [f64; 6],
    pub scale: u32,
    /// Pages wide and tall; 0 is as many as needed.
    pub fit: Option<[u32; 2]>,
    pub head: String,
    pub foot: String,
    pub grid: bool,
    pub heads: bool,
    pub hc: bool,
    pub vc: bool,
    pub area: Option<R4>,
    pub trows: Option<[i32; 2]>,
    pub tcols: Option<[i32; 2]>,
    /// First row or column of a new page.
    pub rbreaks: Vec<i32>,
    pub cbreaks: Vec<i32>,
}

impl Default for Page {
    fn default() -> Self {
        Page { land: false, paper: 9, m: [0.5, 0.5, 0.5, 0.5, 0.3, 0.3], scale: 100, fit: Some([1, 0]), head: String::new(), foot: String::new(), grid: false, heads: false, hc: false, vc: false, area: None, trows: None, tcols: None, rbreaks: vec![], cbreaks: vec![] }
    }
}

impl Page {
    pub fn paper_size(&self) -> (f32, f32) {
        let (w, h) = match self.paper {
            1 => (612.0, 792.0),
            5 => (612.0, 1008.0),
            8 => (841.9, 1190.6),
            11 => (419.5, 595.3),
            _ => (595.3, 841.9),
        };
        if self.land { (h, w) } else { (w, h) }
    }
}

// ---- rows and columns put in or taken out ----

/// `n` lines put in before `at`, or taken out from `at` on when negative.
#[derive(Clone, Copy)]
pub struct Shift {
    pub rows: bool,
    pub at: i32,
    pub n: i32,
}

impl Shift {
    fn one(&self, i: i32) -> Option<i32> {
        if i < self.at {
            Some(i)
        } else if self.n < 0 && i < self.at - self.n {
            None
        } else {
            Some(i + self.n)
        }
    }
    fn span(&self, a: i32, b: i32) -> Option<(i32, i32)> {
        let end = self.at - self.n.min(0);
        if self.n < 0 && a >= self.at && b < end {
            return None;
        }
        Some((self.one(a).unwrap_or(self.at), self.one(b).unwrap_or(self.at - 1)))
    }
    pub fn area(&self, r: R4) -> Option<R4> {
        if self.rows {
            self.span(r[0], r[2]).map(|(a, b)| [a, r[1], b, r[3]])
        } else {
            self.span(r[1], r[3]).map(|(a, b)| [r[0], a, r[2], b])
        }
    }
    fn cell(&self, p: (i32, i32)) -> Option<(i32, i32)> {
        if self.rows { self.one(p.0).map(|r| (r, p.1)) } else { self.one(p.1).map(|c| (p.0, c)) }
    }
}

fn shift_filter(f: &mut Option<Filter>, h: Shift) {
    let Some(x) = f else { return };
    match h.area(x.r) {
        Some(r) => {
            x.r = r;
            if !h.rows {
                x.cols = std::mem::take(&mut x.cols).into_iter().filter_map(|(c, v)| h.one(c).map(|c| (c, v))).collect();
            }
        }
        None => *f = None,
    }
}

/// Move everything that points at sheet `id`. `name` is that sheet's name, `names` gives every sheet's own.
pub fn shift(x: &mut Extras, id: u32, h: Shift, names: &BTreeMap<u32, String>) {
    let empty = String::new();
    let name = names.get(&id).unwrap_or(&empty);
    for (sid, sh) in x.iter_mut() {
        for c in &mut sh.charts {
            for s in &mut c.ser {
                for f in [&mut s.nref, &mut s.cats, &mut s.vals] {
                    if let Some(rf) = f.filter(|f| f.s == id) {
                        let n = h.area(rf.r).map(|r| Rf { s: id, r });
                        if *f != n {
                            *f = n;
                            c.raw = None;
                        }
                    }
                }
            }
        }
        let own = names.get(sid).unwrap_or(&empty);
        for d in &mut sh.dv {
            for f in [&mut d.f1, &mut d.f2] {
                *f = map_refs(f, |t, r| if t.unwrap_or(own) == name { h.area(r) } else { Some(r) });
            }
        }
    }
    let Some(s) = x.get_mut(&id) else { return };
    s.notes = std::mem::take(&mut s.notes).into_iter().filter_map(|(p, n)| h.cell(p).map(|p| (p, n))).collect();
    s.fx = std::mem::take(&mut s.fx).into_iter().filter_map(|(p, n)| h.cell(p).map(|p| (p, n))).collect();
    shift_filter(&mut s.filter, h);
    s.tables.retain_mut(|t| {
        shift_filter(&mut t.filter, h);
        h.area(t.r).map(|r| t.r = r).is_some()
    });
    s.dv.retain_mut(|d| {
        d.r = d.r.iter().filter_map(|r| h.area(*r)).collect();
        !d.r.is_empty()
    });
    let k = if h.rows { 0 } else { 1 };
    for at in s.charts.iter_mut().map(|c| &mut c.at).chain(s.pics.iter_mut().map(|p| &mut p.at)) {
        at[k] = h.one(at[k] as i32).unwrap_or(h.at) as f64;
    }
    let g = if h.rows { &mut s.rows } else { &mut s.cols };
    *g = std::mem::take(g).into_iter().filter_map(|(i, l)| h.one(i).map(|i| (i, l))).collect();
    let p = &mut s.page;
    p.area = p.area.and_then(|r| h.area(r));
    let (t, b) = if h.rows { (&mut p.trows, &mut p.rbreaks) } else { (&mut p.tcols, &mut p.cbreaks) };
    *t = t.and_then(|t| h.span(t[0], t[1])).map(|(a, b)| [a, b]);
    *b = b.iter().filter_map(|i| h.one(*i)).collect();
}

// ---- cell names inside formulas ----

pub fn col_num(s: &str) -> i32 {
    s.bytes().fold(0, |a, b| a * 26 + (b.to_ascii_uppercase() - b'A' + 1) as i32)
}

/// One reference in a formula: where it is written, its sheet name and its cells.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub a: usize,
    pub b: usize,
    pub sheet: Option<String>,
    pub r: R4,
    /// Which of the four numbers are fixed with $.
    pub fixed: [bool; 4],
}

/// Read `$A$1` at `i`; gives the end, row, column and which are fixed.
fn one_ref(c: &[char], mut i: usize) -> Option<(usize, i32, i32, bool, bool)> {
    let fc = c.get(i) == Some(&'$');
    i += fc as usize;
    let a = i;
    while c.get(i).is_some_and(|c| c.is_ascii_alphabetic()) {
        i += 1;
    }
    if i == a || i - a > 3 {
        return None;
    }
    let col = col_num(&c[a..i].iter().collect::<String>());
    let fr = c.get(i) == Some(&'$');
    i += fr as usize;
    let d = i;
    while c.get(i).is_some_and(|c| c.is_ascii_digit()) {
        i += 1;
    }
    let row: i32 = c[d..i].iter().collect::<String>().parse().ok()?;
    if !(1..=1_048_576).contains(&row) || col > 16_384 || c.get(i).is_some_and(|c| c.is_alphanumeric() || matches!(c, '(' | '_' | '.')) {
        return None;
    }
    Some((i, row, col, fr, fc))
}

/// `A:C` or `2:5`, whole columns and rows.
fn lines_ref(c: &[char], i: usize) -> Option<(usize, R4, [bool; 4])> {
    let part = |mut i: usize, col: bool| -> Option<(usize, i32, bool)> {
        let f = c.get(i) == Some(&'$');
        i += f as usize;
        let a = i;
        while c.get(i).is_some_and(|c| if col { c.is_ascii_alphabetic() } else { c.is_ascii_digit() }) {
            i += 1;
        }
        let s: String = c[a..i].iter().collect();
        let n = if col { (1..=3).contains(&s.len()).then(|| col_num(&s))? } else { s.parse().ok()? };
        Some((i, n, f))
    };
    let col = c[i..].iter().find(|c| **c != '$')?.is_ascii_alphabetic();
    let (j, a, fa) = part(i, col)?;
    if c.get(j) != Some(&':') {
        return None;
    }
    let (e, b, fb) = part(j + 1, col)?;
    if c.get(e).is_some_and(|c| c.is_alphanumeric() || matches!(c, '(' | '_' | '.' | '$')) {
        return None;
    }
    let (a, b) = (a.min(b), a.max(b));
    Some(if col { (e, [1, a, 1_048_576, b], [true, fa, true, fb]) } else { (e, [a, 1, b, 16_384], [fa, true, fb, true]) })
}

/// Every cell or range named in a formula. Positions count characters.
pub fn refs(f: &str) -> Vec<Found> {
    let c: Vec<char> = f.chars().collect();
    let mut out = vec![];
    let mut i = 0;
    while i < c.len() {
        if c[i] == '"' {
            i += 1;
            while i < c.len() && c[i] != '"' {
                i += 1;
            }
            i += 1;
            continue;
        }
        let start = i;
        let mut sheet = None;
        let mut k = i;
        if c[i] == '\'' {
            let mut n = String::new();
            k += 1;
            while k < c.len() {
                if c[k] == '\'' {
                    if c.get(k + 1) != Some(&'\'') {
                        break;
                    }
                    k += 1;
                }
                n.push(c[k]);
                k += 1;
            }
            if c.get(k + 1) != Some(&'!') {
                i = k + 1;
                continue;
            }
            sheet = Some(n);
            k += 2;
        } else if c[i].is_alphanumeric() || matches!(c[i], '_' | '$') || crate::thai::is_thai(c[i]) {
            let mut e = i;
            while e < c.len() && (c[e].is_alphanumeric() || matches!(c[e], '_' | '.') || crate::thai::is_thai(c[e])) {
                e += 1;
            }
            if e > i && c.get(e) == Some(&'!') {
                sheet = Some(c[i..e].iter().collect());
                k = e + 1;
            }
        } else {
            i += 1;
            continue;
        }
        if k < c.len() {
            if let Some((e, r, fixed)) = lines_ref(&c, k) {
                out.push(Found { a: start, b: e, sheet, r, fixed });
                i = e;
                continue;
            }
            if let Some((e, r, q, fr, fc)) = one_ref(&c, k) {
                let mut x = Found { a: start, b: e, sheet, r: [r, q, r, q], fixed: [fr, fc, fr, fc] };
                if c.get(e) == Some(&':') {
                    if let Some((e, r2, q2, fr2, fc2)) = one_ref(&c, e + 1) {
                        x = Found { b: e, r: [r.min(r2), q.min(q2), r.max(r2), q.max(q2)], fixed: [fr, fc, fr2, fc2], ..x };
                    }
                }
                i = x.b;
                out.push(x);
                continue;
            }
        }
        // Some other word: skip all of it, so LOG10 or name1 is not read as a cell.
        i = k.max(i + 1);
        while i < c.len() && (c[i].is_alphanumeric() || matches!(c[i], '_' | '.' | '$') || crate::thai::is_thai(c[i])) {
            i += 1;
        }
    }
    out
}

pub fn ref_text(r: R4, fixed: [bool; 4]) -> String {
    let d = |b: bool| if b { "$" } else { "" };
    let col = super::col_name;
    if r[0] == 1 && r[2] == 1_048_576 {
        return format!("{}{}:{}{}", d(fixed[1]), col(r[1]), d(fixed[3]), col(r[3]));
    }
    if r[1] == 1 && r[3] == 16_384 {
        return format!("{}{}:{}{}", d(fixed[0]), r[0], d(fixed[2]), r[2]);
    }
    let a = format!("{}{}{}{}", d(fixed[1]), col(r[1]), d(fixed[0]), r[0]);
    if r[0] == r[2] && r[1] == r[3] { a } else { format!("{a}:{}{}{}{}", d(fixed[3]), col(r[3]), d(fixed[2]), r[2]) }
}

/// Sheet name as formulas write it.
pub fn quote(name: &str) -> String {
    let plain = !name.is_empty() && !name.starts_with(|c: char| c.is_ascii_digit()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && refs(name).is_empty();
    if plain { name.to_string() } else { format!("'{}'", name.replace('\'', "''")) }
}

/// Rewrite each reference; None turns it into #REF!.
pub fn map_refs(f: &str, g: impl Fn(Option<&String>, R4) -> Option<R4>) -> String {
    rewrite(f, |x| {
        let s = x.sheet.as_ref().map_or(String::new(), |s| quote(s) + "!");
        g(x.sheet.as_ref(), x.r).map_or("#REF!".into(), |r| s + &ref_text(r, x.fixed))
    })
}

pub fn rewrite(f: &str, g: impl Fn(&Found) -> String) -> String {
    let c: Vec<char> = f.chars().collect();
    let mut o = String::new();
    let mut at = 0;
    for x in refs(f) {
        o.extend(&c[at..x.a]);
        o += &g(&x);
        at = x.b;
    }
    o.extend(&c[at..]);
    o
}

/// The same formula seen from a cell `dr` rows and `dc` columns away.
pub fn moved(f: &str, dr: i32, dc: i32) -> String {
    rewrite(f, |x| {
        let s = x.sheet.as_ref().map_or(String::new(), |s| quote(s) + "!");
        let mut r = x.r;
        for (i, v) in r.iter_mut().enumerate() {
            if !x.fixed[i] {
                *v += if i % 2 == 0 { dr } else { dc };
            }
        }
        if r.iter().any(|v| *v < 1) { "#REF!".into() } else { s + &ref_text(r, x.fixed) }
    })
}

/// "A1:B5 D2" as in the file.
pub fn parse_ranges(s: &str) -> Vec<R4> {
    s.split_whitespace().filter_map(|p| refs(p).first().map(|x| x.r)).collect()
}

pub fn inside(r: R4, row: i32, col: i32) -> bool {
    row >= r[0] && row <= r[2] && col >= r[1] && col <= r[3]
}

pub fn overlap(a: R4, b: R4) -> bool {
    a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3]
}

/// `*` and `?` in filter and search text; `~` before one makes it plain.
pub fn wild(pat: &str, text: &str) -> bool {
    let (p, t): (Vec<char>, Vec<char>) = (pat.to_lowercase().chars().collect(), text.to_lowercase().chars().collect());
    fn go(p: &[char], t: &[char]) -> bool {
        match p.first() {
            None => t.is_empty(),
            Some('*') => (0..=t.len()).any(|i| go(&p[1..], &t[i..])),
            Some('?') => !t.is_empty() && go(&p[1..], &t[1..]),
            Some('~') if p.len() > 1 => t.first() == Some(&p[1]) && go(&p[2..], &t[1..]),
            Some(c) => t.first() == Some(c) && go(&p[1..], &t[1..]),
        }
    }
    go(&p, &t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_refs() {
        let f = "=SUM($A$1:B2)+'แผ่น 1'!C3*LOG10(D4)&\"E5\"+ยอด!A:A+name1+3:4";
        let r: Vec<_> = refs(f).into_iter().map(|x| (x.sheet, x.r)).collect();
        assert_eq!(r, [(None, [1, 1, 2, 2]), (Some("แผ่น 1".into()), [3, 3, 3, 3]), (None, [4, 4, 4, 4]), (Some("ยอด".into()), [1, 1, 1_048_576, 1]), (None, [3, 1, 4, 16_384])]);
        assert_eq!(map_refs(f, |_, r| Some(r)), "=SUM($A$1:B2)+'แผ่น 1'!C3*LOG10(D4)&\"E5\"+'ยอด'!A:A+name1+3:4");
        assert_eq!(moved("=A1+$B$2+C$3", 2, 1), "=B3+$B$2+D$3");
        assert!(wild("ก*ข?", "กaaaขx") && !wild("a", "ab") && wild("~*", "*"));
    }

    #[test]
    fn shifts() {
        let ins = Shift { rows: true, at: 3, n: 2 };
        assert_eq!(ins.area([1, 1, 5, 2]), Some([1, 1, 7, 2]));
        let del = Shift { rows: true, at: 2, n: -3 };
        assert_eq!(del.area([1, 1, 3, 2]), Some([1, 1, 1, 2]));
        assert_eq!(del.area([3, 1, 8, 2]), Some([2, 1, 5, 2]));
        assert_eq!(del.area([2, 1, 4, 2]), None);
    }
}
