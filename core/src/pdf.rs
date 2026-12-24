//! PDF viewing and editing.
//!
//! The page list and the added objects live in the user interface, so undo is only a matter of
//! keeping old copies there. This module holds opened files and rewritten page contents.
use crate::layout::{self, Align, Item, Look};
use crate::pdfgen::{add_res, rgb, Gen};
use crate::{fonts, thai};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::{PixmapSettings, RenderCache, RenderSettings};
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Dictionary, Document, LoadOptions, Object, ObjectId, Stream};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};
use std::fmt::Write;
use std::rc::Rc;

type M = [f32; 6];

fn mul(a: M, b: M) -> M {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}
fn apply(m: M, x: f32, y: f32) -> (f32, f32) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

struct Src {
    doc: Document,
    pages: Vec<ObjectId>,
    view: Pdf,
    /// Permission-restricted or password files are view-only.
    locked: bool,
}

struct Edited {
    src: usize,
    page: usize,
    content: Rc<Vec<u8>>,
    view: Pdf,
}

#[derive(Default)]
pub struct Store {
    srcs: Vec<Src>,
    edits: Vec<Edited>,
    images: Vec<Rc<Vec<u8>>>,
    checked: HashMap<(usize, usize), bool>,
}

#[derive(Deserialize, Debug)]
pub struct OutPage {
    pub src: usize,
    pub page: usize,
    /// Extra clockwise rotation in degrees
    #[serde(default)]
    pub rot: i64,
    pub edit: Option<usize>,
    #[serde(default)]
    pub objs: Vec<Ov>,
}

/// One added object. Coordinates are points from the top left of the page as it was shown when added.
#[derive(Deserialize, Debug)]
#[serde(tag = "t")]
pub enum Ov {
    #[serde(rename = "text")]
    Text { pr: i64, x: f32, y: f32, w: f32, text: String, font: String, size: f32, color: String, #[serde(default)] b: bool, #[serde(default)] i: bool, #[serde(default)] align: String },
    #[serde(rename = "hl")]
    Highlight { pr: i64, rects: Vec<[f32; 4]>, color: String },
    #[serde(rename = "line")]
    TextLine { pr: i64, rects: Vec<[f32; 4]>, color: String, strike: bool },
    #[serde(rename = "rect")]
    Rect { pr: i64, x: f32, y: f32, w: f32, h: f32, color: String, sw: f32, fill: bool },
    #[serde(rename = "oval")]
    Oval { pr: i64, x: f32, y: f32, w: f32, h: f32, color: String, sw: f32, fill: bool },
    #[serde(rename = "arrow")]
    Arrow { pr: i64, x: f32, y: f32, x1: f32, y1: f32, color: String, sw: f32, head: bool },
    #[serde(rename = "ink")]
    Ink { pr: i64, pts: Vec<[f32; 2]>, color: String, sw: f32 },
    #[serde(rename = "img")]
    Img { pr: i64, x: f32, y: f32, w: f32, h: f32, img: usize },
}

fn num(o: &Object) -> f32 {
    o.as_float().unwrap_or(0.0)
}

fn deref<'a>(d: &'a Document, o: &'a Object) -> &'a Object {
    d.dereference(o).map(|x| x.1).unwrap_or(&Object::Null)
}

/// Page attribute, looked up through the page tree.
fn inherited<'a>(d: &'a Document, page: ObjectId, key: &[u8]) -> Option<&'a Object> {
    let mut id = page;
    for _ in 0..64 {
        let dict = d.get_dictionary(id).ok()?;
        if let Ok(o) = dict.get(key) {
            return Some(deref(d, o));
        }
        id = dict.get(b"Parent").ok()?.as_reference().ok()?;
    }
    None
}

fn rect_of(d: &Document, o: Option<&Object>) -> Option<[f32; 4]> {
    let a = o?.as_array().ok()?;
    if a.len() != 4 {
        return None;
    }
    let v: Vec<f32> = a.iter().map(|x| num(deref(d, x))).collect();
    let r = [v[0].min(v[2]), v[1].min(v[3]), v[0].max(v[2]), v[1].max(v[3])];
    (r[2] - r[0] > 1.0 && r[3] - r[1] > 1.0).then_some(r)
}

fn page_box(d: &Document, p: ObjectId) -> [f32; 4] {
    let m = rect_of(d, inherited(d, p, b"MediaBox")).unwrap_or([0.0, 0.0, 612.0, 792.0]);
    let c = rect_of(d, inherited(d, p, b"CropBox")).unwrap_or(m);
    let r = [m[0].max(c[0]), m[1].max(c[1]), m[2].min(c[2]), m[3].min(c[3])];
    if r[2] - r[0] > 1.0 && r[3] - r[1] > 1.0 { r } else { m }
}

fn page_rot(d: &Document, p: ObjectId) -> i64 {
    inherited(d, p, b"Rotate").map_or(0, |r| (num(r) as i64).rem_euclid(360) / 90 * 90)
}

/// Shown page (top-left origin, y down) to PDF user space.
fn from_view(b: [f32; 4], rot: i64) -> M {
    match rot.rem_euclid(360) {
        90 => [0.0, 1.0, 1.0, 0.0, b[0], b[1]],
        180 => [-1.0, 0.0, 0.0, 1.0, b[2], b[1]],
        270 => [0.0, -1.0, -1.0, 0.0, b[2], b[3]],
        _ => [1.0, 0.0, 0.0, -1.0, b[0], b[3]],
    }
}
fn to_view(b: [f32; 4], rot: i64) -> M {
    match rot.rem_euclid(360) {
        90 => [0.0, 1.0, 1.0, 0.0, -b[1], -b[0]],
        180 => [-1.0, 0.0, 0.0, 1.0, b[2], -b[1]],
        270 => [0.0, -1.0, -1.0, 0.0, b[3], b[2]],
        _ => [1.0, 0.0, 0.0, -1.0, -b[0], b[3]],
    }
}

const MAX_STREAM: usize = 400 << 20;

fn content_of(d: &Document, page: ObjectId) -> Result<Vec<u8>, String> {
    let Ok(dict) = d.get_dictionary(page) else { return Ok(vec![]) };
    let Ok(c) = dict.get(b"Contents") else { return Ok(vec![]) };
    let mut out = vec![];
    let mut add = |o: &Object| -> Result<(), String> {
        if let Object::Stream(s) = deref(d, o) {
            let b = if s.filters().is_ok_and(|f| !f.is_empty()) { s.decompressed_content_with_limit(MAX_STREAM).map_err(|e| format!("อ่านเนื้อหาหน้าไม่ได้: {e}"))? } else { s.content.clone() };
            out.extend(b);
            out.push(b'\n');
        }
        Ok(())
    };
    match deref(d, c) {
        Object::Array(a) => a.iter().try_for_each(&mut add)?,
        _ => add(c)?,
    }
    Ok(out)
}

// ---------------------------------------------------------------- fonts in the file

struct PFont {
    two_byte: bool,
    widths: HashMap<u32, f32>,
    dw: f32,
    uni: HashMap<u32, String>,
    name: String,
    /// Fallback metrics for the standard fonts, which need no width table.
    std: Option<usize>,
}

fn parse_cmap(s: &[u8]) -> HashMap<u32, String> {
    let mut m = HashMap::new();
    let t = String::from_utf8_lossy(s);
    let hex = |h: &str| -> String { h.chars().filter(|c| c.is_ascii_hexdigit()).collect() };
    let code = |h: &str| u32::from_str_radix(&hex(h), 16).ok();
    let text = |h: &str| -> String {
        let h = hex(h);
        let u: Vec<u16> = h.as_bytes().chunks(4).filter_map(|c| u16::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect();
        String::from_utf16_lossy(&u)
    };
    // Tokens: <hex>, [ and ]
    let toks = |b: &str| -> Vec<String> {
        let mut v = vec![];
        let mut it = b.char_indices();
        while let Some((i, c)) = it.next() {
            match c {
                '<' => {
                    let e = b[i..].find('>').map_or(b.len(), |e| i + e);
                    v.push(b[i + 1..e].to_string());
                    while it.clone().next().is_some_and(|n| n.0 <= e) {
                        it.next();
                    }
                }
                '[' | ']' => v.push(c.to_string()),
                _ => {}
            }
        }
        v
    };
    for (open, close, range) in [("beginbfchar", "endbfchar", false), ("beginbfrange", "endbfrange", true)] {
        let mut rest = t.as_ref();
        while let Some(i) = rest.find(open) {
            rest = &rest[i + open.len()..];
            let e = rest.find(close).unwrap_or(rest.len());
            let v = toks(&rest[..e]);
            let mut k = 0;
            while k + if range { 2 } else { 1 } < v.len() {
                if !range {
                    if let Some(c) = code(&v[k]) {
                        m.insert(c, text(&v[k + 1]));
                    }
                    k += 2;
                    continue;
                }
                let (Some(a), Some(b)) = (code(&v[k]), code(&v[k + 1])) else { break };
                k += 2;
                if v[k] == "[" {
                    k += 1;
                    let mut c = a;
                    while k < v.len() && v[k] != "]" {
                        m.insert(c, text(&v[k]));
                        c += 1;
                        k += 1;
                    }
                    k += 1;
                } else {
                    let base = text(&v[k]);
                    k += 1;
                    let mut ch: Vec<char> = base.chars().collect();
                    for c in a..=b.min(a + 0xffff) {
                        m.insert(c, ch.iter().collect());
                        if let Some(l) = ch.last_mut() {
                            *l = char::from_u32(*l as u32 + 1).unwrap_or(*l);
                        }
                    }
                }
            }
            rest = &rest[e..];
        }
    }
    m
}

const NAMES: &str = "space  exclam ! quotedbl \" numbersign # dollar $ percent % ampersand & quotesingle ' parenleft ( parenright ) asterisk * plus + comma , hyphen - period . slash / zero 0 one 1 two 2 three 3 four 4 five 5 six 6 seven 7 eight 8 nine 9 colon : semicolon ; less < equal = greater > question ? at @ bracketleft [ backslash \\ bracketright ] asciicircum ^ underscore _ grave ` braceleft { bar | braceright } asciitilde ~ bullet • endash – emdash — quoteleft ‘ quoteright ’ quotedblleft “ quotedblright ” ellipsis … fi fi fl fl degree ° copyright © registered ® multiply × divide ÷ minus − nbspace  baht ฿";

fn glyph_char(n: &str) -> Option<String> {
    if n.chars().count() == 1 {
        return Some(n.into());
    }
    if n == "space" || n == "nbspace" {
        return Some(" ".into());
    }
    if let Some(h) = n.strip_prefix("uni").or(n.strip_prefix('u')) {
        if let Some(c) = h.get(..4).and_then(|h| u32::from_str_radix(h, 16).ok()).and_then(char::from_u32) {
            return Some(c.to_string());
        }
    }
    let v: Vec<&str> = NAMES.split(' ').collect();
    v.iter().position(|x| *x == n).and_then(|i| v.get(i + 1)).map(|s| s.to_string())
}

/// Windows Latin-1, or TIS-620/Windows-874 when the font says it is Thai.
fn byte_char(b: u8, thai: bool) -> char {
    if thai && (0xa1..=0xfb).contains(&b) {
        return char::from_u32(b as u32 - 0xa1 + 0x0e01).unwrap_or('?');
    }
    match b {
        0x80 => '€',
        0x85 => '…',
        0x91 => '‘',
        0x92 => '’',
        0x93 => '“',
        0x94 => '”',
        0x95 => '•',
        0x96 => '–',
        0x97 => '—',
        0x99 => '™',
        b => b as char,
    }
}

fn load_font(d: &Document, f: &Dictionary) -> PFont {
    let get = |dict: &Dictionary, k: &[u8]| dict.get(k).ok().map(|o| deref(d, o).clone());
    let raw = get(f, b"BaseFont").and_then(|o| o.as_name().ok().map(|n| String::from_utf8_lossy(n).into_owned())).unwrap_or_default();
    let name = raw.split_once('+').filter(|p| p.0.len() == 6).map(|p| p.1.to_string()).unwrap_or(raw);
    let mut p = PFont { two_byte: false, widths: HashMap::new(), dw: 0.0, uni: HashMap::new(), name, std: None };
    if let Some(Object::Stream(s)) = get(f, b"ToUnicode") {
        p.uni = parse_cmap(&s.get_plain_content_with_limit(MAX_STREAM).unwrap_or_default());
    }
    if f.get(b"Subtype").and_then(|s| s.as_name()).is_ok_and(|n| n == b"Type0") {
        p.two_byte = true;
        p.dw = 1.0;
        let df = get(f, b"DescendantFonts").and_then(|a| a.as_array().ok().and_then(|a| a.first().cloned())).map(|o| deref(d, &o).clone());
        if let Some(Object::Dictionary(df)) = df {
            if let Some(w) = get(&df, b"DW") {
                p.dw = num(&w) / 1000.0;
            }
            if let Some(Object::Array(w)) = get(&df, b"W") {
                let mut i = 0;
                while i + 1 < w.len() {
                    let a = num(deref(d, &w[i])) as u32;
                    match deref(d, &w[i + 1]) {
                        Object::Array(l) => {
                            for (k, v) in l.iter().enumerate() {
                                p.widths.insert(a + k as u32, num(deref(d, v)) / 1000.0);
                            }
                            i += 2;
                        }
                        o if i + 2 < w.len() => {
                            let (b, v) = (num(o) as u32, num(deref(d, &w[i + 2])) / 1000.0);
                            (a..=b.min(a + 0xffff)).for_each(|c| {
                                p.widths.insert(c, v);
                            });
                            i += 3;
                        }
                        _ => break,
                    }
                }
            }
        }
        return p;
    }
    let t3 = f.get(b"Subtype").and_then(|s| s.as_name()).is_ok_and(|n| n == b"Type3");
    let scale = if t3 {
        get(f, b"FontMatrix").and_then(|m| m.as_array().ok().and_then(|a| a.first().map(num))).unwrap_or(0.001)
    } else {
        0.001
    };
    let first = get(f, b"FirstChar").map_or(0, |o| num(&o) as u32);
    if let Some(Object::Array(w)) = get(f, b"Widths") {
        for (i, v) in w.iter().enumerate() {
            p.widths.insert(first + i as u32, num(deref(d, v)) * scale);
        }
    } else {
        let low = p.name.to_lowercase();
        p.std = Some(fonts::resolve(&p.name, low.contains("bold"), low.contains("italic") || low.contains("oblique")));
    }
    if let Some(Object::Dictionary(fd)) = get(f, b"FontDescriptor") {
        p.dw = get(&fd, b"MissingWidth").map_or(0.0, |o| num(&o) * scale);
    }
    let thai_font = p.name.to_lowercase().contains("upc") || p.name.to_lowercase().contains("thai") || fonts::alias(&p.name) == "Laksaman";
    let mut enc: HashMap<u32, String> = (0..256u32).map(|b| (b, byte_char(b as u8, thai_font).to_string())).collect();
    if let Some(Object::Dictionary(e)) = get(f, b"Encoding") {
        if let Some(Object::Array(diff)) = get(&e, b"Differences") {
            let mut c = 0;
            for o in &diff {
                match deref(d, o) {
                    Object::Name(n) => {
                        if let Some(s) = glyph_char(&String::from_utf8_lossy(n)) {
                            enc.insert(c, s);
                        }
                        c += 1;
                    }
                    o => c = num(o) as u32,
                }
            }
        }
    }
    for (c, s) in enc {
        p.uni.entry(c).or_insert(s);
    }
    p
}

impl PFont {
    fn width(&self, c: u32) -> f32 {
        if let Some(w) = self.widths.get(&c) {
            return *w;
        }
        if let Some(i) = self.std {
            let f = fonts::get(i);
            let ch = self.uni.get(&c).and_then(|s| s.chars().next()).unwrap_or(' ');
            return f.face.glyph_index(ch).and_then(|g| f.face.glyph_hor_advance(g)).unwrap_or(500) as f32 / f.upem;
        }
        self.dw
    }
}

// ---------------------------------------------------------------- text extraction

#[derive(Clone, Debug)]
struct Ch {
    op: usize,
    item: usize,
    at: usize,
    len: usize,
    s: String,
    x: f32,
    y: f32,
    /// Advance along the baseline, on the shown page.
    dx: f32,
    dy: f32,
    size: f32,
    /// Advance in thousandths of the text size, to keep its place when removed.
    gap: f32,
    color: String,
    font: Rc<String>,
}

#[derive(Clone)]
struct Gs {
    ctm: M,
    font: Option<Rc<PFont>>,
    size: f32,
    tc: f32,
    tw: f32,
    th: f32,
    tl: f32,
    ts: f32,
    mode: i64,
    fill: String,
}

struct Walk<'a> {
    d: &'a Document,
    out: Vec<Ch>,
    /// Text inside form objects can be read but not edited.
    forms: Vec<Ch>,
    fonts: HashMap<ObjectId, Rc<PFont>>,
}

fn hex(r: f32, g: f32, b: f32) -> String {
    let h = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("{:02X}{:02X}{:02X}", h(r), h(g), h(b))
}

impl Walk<'_> {
    fn res<'b>(&'b self, res: &'b Dictionary, kind: &[u8], name: &[u8]) -> Option<(Option<ObjectId>, &'b Object)> {
        let k = deref(self.d, res.get(kind).ok()?).as_dict().ok()?;
        self.d.dereference(k.get(name).ok()?).ok()
    }

    fn run(&mut self, ops: &[Operation], res: &Dictionary, base: M, depth: usize) {
        let mut gs = Gs { ctm: base, font: None, size: 0.0, tc: 0.0, tw: 0.0, th: 1.0, tl: 0.0, ts: 0.0, mode: 0, fill: "000000".into() };
        let mut stack = vec![];
        let id: M = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        let (mut tm, mut lm) = (id, id);
        for (oi, op) in ops.iter().enumerate() {
            let a = &op.operands;
            let n = |i: usize| a.get(i).map_or(0.0, num);
            let m6 = || -> M { [n(0), n(1), n(2), n(3), n(4), n(5)] };
            match op.operator.as_str() {
                "q" => stack.push(gs.clone()),
                "Q" => {
                    if let Some(g) = stack.pop() {
                        gs = g
                    }
                }
                "cm" => gs.ctm = mul(m6(), gs.ctm),
                "BT" => (tm, lm) = (id, id),
                "Tf" => {
                    gs.size = n(1);
                    let found = a.first().and_then(|f| f.as_name().ok()).and_then(|f| self.res(res, b"Font", f)).and_then(|(i, o)| o.as_dict().ok().map(|d| (i, d.clone())));
                    gs.font = found.map(|(i, f)| match i.and_then(|i| self.fonts.get(&i)) {
                        Some(p) => p.clone(),
                        None => {
                            let p = Rc::new(load_font(self.d, &f));
                            if let Some(i) = i {
                                self.fonts.insert(i, p.clone());
                            }
                            p
                        }
                    });
                }
                "Tc" => gs.tc = n(0),
                "Tw" => gs.tw = n(0),
                "Tz" => gs.th = n(0) / 100.0,
                "TL" => gs.tl = n(0),
                "Ts" => gs.ts = n(0),
                "Tr" => gs.mode = n(0) as i64,
                "Td" | "TD" => {
                    if op.operator == "TD" {
                        gs.tl = -n(1);
                    }
                    lm = mul([1.0, 0.0, 0.0, 1.0, n(0), n(1)], lm);
                    tm = lm;
                }
                "Tm" => {
                    lm = m6();
                    tm = lm;
                }
                "T*" | "'" | "\"" => {
                    lm = mul([1.0, 0.0, 0.0, 1.0, 0.0, -gs.tl], lm);
                    tm = lm;
                    if op.operator == "\"" {
                        gs.tw = n(0);
                        gs.tc = n(1);
                    }
                    if let Some(s) = a.last().filter(|_| op.operator != "T*") {
                        self.show(&gs, &mut tm, oi, 0, s, depth);
                    }
                }
                "Tj" => {
                    if let Some(s) = a.first() {
                        self.show(&gs, &mut tm, oi, 0, s, depth);
                    }
                }
                "TJ" => {
                    if let Some(Object::Array(v)) = a.first() {
                        for (i, o) in v.iter().enumerate() {
                            if matches!(o, Object::String(..)) {
                                self.show(&gs, &mut tm, oi, i, o, depth);
                            } else {
                                tm = mul([1.0, 0.0, 0.0, 1.0, -num(o) / 1000.0 * gs.size * gs.th, 0.0], tm);
                            }
                        }
                    }
                }
                "g" => gs.fill = hex(n(0), n(0), n(0)),
                "rg" => gs.fill = hex(n(0), n(1), n(2)),
                "k" => gs.fill = cmyk(n(0), n(1), n(2), n(3)),
                "cs" => gs.fill = "000000".into(),
                "sc" | "scn" => {
                    gs.fill = match a.iter().filter(|o| o.as_float().is_ok()).count() {
                        1 => hex(n(0), n(0), n(0)),
                        3 => hex(n(0), n(1), n(2)),
                        4 => cmyk(n(0), n(1), n(2), n(3)),
                        _ => gs.fill.clone(),
                    }
                }
                "Do" if depth < 8 => {
                    let form = a.first().and_then(|f| f.as_name().ok()).and_then(|f| self.res(res, b"XObject", f)).and_then(|(_, o)| o.as_stream().ok().cloned());
                    let Some(f) = form.filter(|f| f.dict.get(b"Subtype").and_then(|s| s.as_name()).is_ok_and(|n| n == b"Form")) else { continue };
                    let m = f.dict.get(b"Matrix").ok().and_then(|m| deref(self.d, m).as_array().ok()).filter(|m| m.len() == 6).map(|m| std::array::from_fn(|i| num(&m[i]))).unwrap_or(id);
                    let r = f.dict.get(b"Resources").ok().and_then(|r| deref(self.d, r).as_dict().ok()).cloned().unwrap_or_else(|| res.clone());
                    if let Ok(c) = f.get_plain_content_with_limit(MAX_STREAM).map_err(|_| ()).and_then(|b| Content::decode(&b).map_err(|_| ())) {
                        self.run(&c.operations, &r, mul(m, gs.ctm), depth + 1);
                    }
                }
                _ => {}
            }
        }
    }

    fn show(&mut self, g: &Gs, tm: &mut M, op: usize, item: usize, s: &Object, depth: usize) {
        let (Object::String(b, _), Some(f)) = (s, &g.font) else { return };
        let step = if f.two_byte { 2 } else { 1 };
        let name = Rc::new(f.name.clone());
        for (k, c) in b.chunks(step).enumerate() {
            let code = c.iter().fold(0u32, |a, b| a << 8 | *b as u32);
            let space = if step == 1 && code == 32 { g.tw } else { 0.0 };
            let w = (f.width(code) * g.size + g.tc + space) * g.th;
            let m = mul([1.0, 0.0, 0.0, 1.0, 0.0, g.ts], mul(*tm, g.ctm));
            let (x, y) = apply(m, 0.0, 0.0);
            let (x1, y1) = apply(m, w, 0.0);
            let (ux, uy) = apply(m, 0.0, g.size);
            let ch = Ch {
                op,
                item,
                at: k * step,
                len: c.len(),
                s: f.uni.get(&code).cloned().unwrap_or_default(),
                x,
                y,
                dx: x1 - x,
                dy: y1 - y,
                size: (ux - x).hypot(uy - y),
                gap: if g.size != 0.0 && g.th != 0.0 { w / g.th / g.size * 1000.0 } else { 0.0 },
                color: g.fill.clone(),
                font: name.clone(),
            };
            if g.mode != 3 && g.mode != 7 {
                if depth == 0 { &mut self.out } else { &mut self.forms }.push(ch);
            } else {
                // Invisible text (scans with OCR): searchable, not editable.
                self.forms.push(ch);
            }
            *tm = mul([1.0, 0.0, 0.0, 1.0, w, 0.0], *tm);
        }
    }
}

fn cmyk(c: f32, m: f32, y: f32, k: f32) -> String {
    hex((1.0 - c) * (1.0 - k), (1.0 - m) * (1.0 - k), (1.0 - y) * (1.0 - k))
}

fn bold(n: &str) -> bool {
    let n = n.to_lowercase();
    n.contains("bold") || n.contains("black") || n.contains("heavy")
}

/// Split characters into lines of one look. Each entry is (visible characters, shadow copies).
///
/// Many programs fake bold by drawing the same word twice almost in the same place. The second
/// copy is kept out of the text but goes away together with the first.
fn group(ch: &[Ch]) -> Vec<(Vec<usize>, Vec<usize>)> {
    let mut twin: Vec<Option<usize>> = vec![None; ch.len()];
    for i in 0..ch.len() {
        let c = &ch[i];
        twin[i] = (i.saturating_sub(400)..i).rev().find(|&j| {
            let p = &ch[j];
            twin[j].is_none() && p.s == c.s && p.op != c.op && (p.x - c.x).abs() < 0.1 * c.size && (p.y - c.y).abs() < 0.1 * c.size && (p.size - c.size).abs() < 0.1 * c.size
        });
    }
    let lines = group_main(ch, &twin);
    let mut home = vec![usize::MAX; ch.len()];
    let mut out: Vec<(Vec<usize>, Vec<usize>)> = vec![];
    for (g, v) in lines.into_iter().enumerate() {
        v.iter().for_each(|i| home[*i] = g);
        out.push((v, vec![]));
    }
    for (i, t) in twin.iter().enumerate() {
        if let Some(g) = t.and_then(|t| out.get_mut(home[t])) {
            g.1.push(i);
        }
    }
    out
}

fn group_main(ch: &[Ch], twin: &[Option<usize>]) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = vec![];
    let angle_of = |v: &Vec<usize>| {
        let far = v.iter().rev().find(|i| ch[**i].dx.hypot(ch[**i].dy) > 0.01).map(|i| &ch[*i]);
        far.map(|c| {
            let l = c.dx.hypot(c.dy);
            (c.dx / l, c.dy / l)
        })
        .unwrap_or((1.0, 0.0))
    };
    for i in 0..ch.len() {
        if ch[i].size < 0.5 || twin[i].is_some() {
            continue;
        }
        let join = out.last().is_some_and(|v| {
            let p = &ch[*v.last().unwrap()];
            let c = &ch[i];
            let (ux, uy) = angle_of(v);
            let (ex, ey) = (c.x - p.x - p.dx, c.y - p.y - p.dy);
            let (along, across) = (ex * ux + ey * uy, (ey * ux - ex * uy).abs());
            let s = p.size.max(c.size);
            let mark = c.s.chars().next().is_some_and(thai::is_mark) || p.s.chars().next().is_some_and(thai::is_mark);
            let same = bold(&p.font) == bold(&c.font) && p.color == c.color && (p.size - c.size).abs() < 0.12 * s;
            // Many Thai PDFs place tone marks as separate shifted text.
            (same && across < 0.15 * s && along < 0.9 * s && along > -0.5 * s) || (mark && across < 0.6 * s && along.abs() < 1.2 * s)
        });
        if join {
            out.last_mut().unwrap().push(i);
        } else {
            out.push(vec![i]);
        }
    }
    out
}

fn line_text(ch: &[Ch], v: &[usize]) -> (String, Vec<f32>) {
    let mut s = String::new();
    let mut edges = vec![];
    let a = &ch[v[0]];
    let mut prev: Option<&Ch> = None;
    let along = |c: &Ch| (c.x - a.x).hypot(c.y - a.y);
    for i in v {
        let c = &ch[*i];
        if let Some(p) = prev {
            let gap = along(c) - along(p) - p.dx.hypot(p.dy);
            if gap > 0.18 * c.size && !p.s.ends_with(' ') && !c.s.starts_with(' ') && !c.s.chars().next().is_some_and(thai::is_mark) {
                s.push(' ');
                edges.push(along(p) + p.dx.hypot(p.dy));
            }
        }
        for _ in c.s.chars() {
            edges.push(along(c));
        }
        s += &c.s;
        prev = Some(c);
    }
    let last = &ch[*v.last().unwrap()];
    edges.push(v.iter().map(|i| along(&ch[*i]) + ch[*i].dx.hypot(ch[*i].dy)).fold(along(last), f32::max));
    (s, edges)
}

impl Store {
    pub fn open(&mut self, bytes: Vec<u8>, password: &str) -> Result<Value, String> {
        let view = Pdf::new_with_password(bytes.clone(), password).map_err(|e| {
            let e = format!("{e:?}");
            if e.contains("Decrypt") || e.contains("assword") { "PASSWORD".to_string() } else { format!("เปิด PDF ไม่ได้: {e}") }
        })?;
        let opt = LoadOptions { password: (!password.is_empty()).then(|| password.to_string()), max_decompressed_size: Some(MAX_STREAM), ..Default::default() };
        let doc = Document::load_mem_with_options(&bytes, opt).map_err(|e| format!("อ่านโครงสร้าง PDF ไม่ได้: {e}"))?;
        let locked = doc.is_encrypted() || doc.was_encrypted();
        let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
        if pages.is_empty() || pages.len() != view.pages().len() {
            return Err("โครงสร้างหน้าของ PDF นี้เสีย เปิดแก้ไขไม่ได้".into());
        }
        let info: Vec<Value> = pages
            .iter()
            .map(|p| {
                let (b, r) = (page_box(&doc, *p), page_rot(&doc, *p));
                let (w, h) = (b[2] - b[0], b[3] - b[1]);
                if r % 180 == 90 { json!([h, w]) } else { json!([w, h]) }
            })
            .collect();
        let signed = doc.objects.values().any(|o| o.as_dict().is_ok_and(|d| d.get(b"FT").and_then(|t| t.as_name()).is_ok_and(|n| n == b"Sig") && d.has(b"V")));
        self.srcs.push(Src { doc, pages, view, locked });
        Ok(json!({"src": self.srcs.len() - 1, "pages": info, "locked": locked, "signed": signed}))
    }

    /// Forget opened files. Ids given out before are no longer valid.
    pub fn clear(&mut self) {
        *self = Store::default();
    }

    pub fn add_image(&mut self, bytes: Vec<u8>) -> Result<Value, String> {
        let i = image::load_from_memory(&bytes).map_err(|_| "เปิดรูปนี้ไม่ได้ (รองรับ PNG และ JPEG)")?;
        self.images.push(Rc::new(bytes));
        Ok(json!({"img": self.images.len() - 1, "w": i.width(), "h": i.height()}))
    }

    pub fn image(&self, i: usize) -> Option<Rc<Vec<u8>>> {
        self.images.get(i).cloned()
    }

    fn src(&self, src: usize, page: usize) -> Result<(&Src, ObjectId), String> {
        let s = self.srcs.get(src).ok_or("ไม่พบไฟล์ต้นทาง")?;
        Ok((s, *s.pages.get(page).ok_or("ไม่พบหน้า")?))
    }

    /// Width, height and RGBA pixels.
    pub fn render(&self, src: usize, page: usize, edit: Option<usize>, scale: f32) -> Result<(u32, u32, Vec<u8>), String> {
        let (s, _) = self.src(src, page)?;
        match edit.and_then(|e| self.edits.get(e)) {
            Some(e) => raster(&e.view, 0, scale),
            None => raster(&s.view, page, scale),
        }
    }

    fn content(&self, src: usize, page: usize, edit: Option<usize>) -> Result<Rc<Vec<u8>>, String> {
        if let Some(e) = edit.and_then(|e| self.edits.get(e)).filter(|e| e.src == src && e.page == page) {
            return Ok(e.content.clone());
        }
        let (s, id) = self.src(src, page)?;
        Ok(Rc::new(content_of(&s.doc, id)?))
    }

    fn chars(&self, src: usize, page: usize, edit: Option<usize>) -> Result<(Vec<Ch>, Vec<Ch>, Vec<Operation>), String> {
        let (s, id) = self.src(src, page)?;
        let c = Content::decode(&self.content(src, page, edit)?).map_err(|e| format!("อ่านข้อความในหน้านี้ไม่ได้: {e}"))?;
        let res = inherited(&s.doc, id, b"Resources").and_then(|r| r.as_dict().ok()).cloned().unwrap_or_default();
        let mut w = Walk { d: &s.doc, out: vec![], forms: vec![], fonts: HashMap::new() };
        w.run(&c.operations, &res, to_view(page_box(&s.doc, id), page_rot(&s.doc, id)), 0);
        Ok((w.out, w.forms, c.operations))
    }

    /// Text lines of a page. Ids are valid for the same `edit` only.
    pub fn text(&self, src: usize, page: usize, edit: Option<usize>) -> Result<Value, String> {
        let (out, forms, _) = self.chars(src, page, edit)?;
        let locked = self.srcs[src].locked;
        let mut v = vec![];
        for (ch, editable) in [(&out, !locked), (&forms, false)] {
            for (gi, (g, _)) in group(ch).into_iter().enumerate() {
                let (raw, edges) = line_text(ch, &g);
                if raw.trim().is_empty() {
                    continue;
                }
                let a = &ch[g[0]];
                let l = g.iter().map(|i| &ch[*i]).find(|c| c.dx.hypot(c.dy) > 0.01).unwrap_or(a);
                let angle = l.dy.atan2(l.dx).to_degrees();
                let fixed = thai::normalize(&raw);
                v.push(json!({
                    "id": if editable { json!(gi) } else { Value::Null }, "s": fixed, "raw": if fixed == raw { Value::Null } else { json!(raw) },
                    "x": a.x, "y": a.y, "w": edges.last(), "size": a.size, "angle": angle, "color": a.color, "font": *a.font, "b": bold(&a.font), "xs": edges,
                }));
            }
        }
        Ok(Value::Array(v))
    }

    /// Take text lines out of the page content for good. Returns the new edit id.
    pub fn remove_text(&mut self, src: usize, page: usize, edit: Option<usize>, ids: &[usize]) -> Result<usize, String> {
        if self.srcs.get(src).is_some_and(|s| s.locked) {
            return Err("ไฟล์นี้มีรหัสผ่านหรือถูกจำกัดสิทธิ์ จึงแก้ไขไม่ได้".into());
        }
        let (ch, _, mut ops) = self.chars(src, page, edit)?;
        if !self.checked.contains_key(&(src, page)) {
            let ok = self.safe_to_rewrite(src, page)?;
            self.checked.insert((src, page), ok);
        }
        if !self.checked[&(src, page)] {
            return Err("หน้านี้มีโครงสร้างพิเศษ แก้ข้อความเดิมแล้วอาจเพี้ยน จึงไม่แก้ให้ ใช้เครื่องมือเพิ่มข้อความแทนได้".into());
        }
        let groups = group(&ch);
        let mut gone: HashMap<(usize, usize), Vec<&Ch>> = HashMap::new();
        for id in ids {
            let (line, shadow) = groups.get(*id).ok_or("ข้อความเปลี่ยนไปแล้ว ลองเลือกใหม่")?;
            for i in line.iter().chain(shadow) {
                gone.entry((ch[*i].op, ch[*i].item)).or_default().push(&ch[*i]);
            }
        }
        let touched: BTreeSet<usize> = gone.keys().map(|k| k.0).collect();
        // Copies of the text kept for copying and screen readers would still tell what was removed.
        let mut open: Vec<usize> = vec![];
        let mut strip = BTreeSet::new();
        for (i, op) in ops.iter().enumerate() {
            match op.operator.as_str() {
                "BDC" | "BMC" => open.push(i),
                "EMC" => {
                    open.pop();
                }
                _ if touched.contains(&i) => strip.extend(open.iter().copied()),
                _ => {}
            }
        }
        for i in strip {
            if let Some(Object::Dictionary(d)) = ops[i].operands.get_mut(1) {
                for k in [&b"ActualText"[..], b"Alt", b"E"] {
                    d.remove(k);
                }
            }
        }
        for oi in touched.into_iter().rev() {
            let op = &ops[oi];
            let items: Vec<Object> = match op.operator.as_str() {
                "TJ" => op.operands[0].as_array().cloned().unwrap_or_default(),
                _ => vec![op.operands.last().cloned().unwrap_or(Object::Null)],
            };
            let mut new = vec![];
            for (ii, it) in items.into_iter().enumerate() {
                let (Some(cut), Object::String(b, f)) = (gone.get(&(oi, ii)), &it) else {
                    new.push(it);
                    continue;
                };
                let mut keep: Vec<u8> = vec![];
                let mut gap = 0.0;
                let mut at = 0;
                while at < b.len() {
                    if let Some(c) = cut.iter().find(|c| c.at == at) {
                        if !keep.is_empty() {
                            new.push(Object::String(std::mem::take(&mut keep), *f));
                        }
                        gap += c.gap;
                        at += c.len.max(1);
                    } else {
                        if gap != 0.0 {
                            new.push(Object::Real((-gap).into()));
                            gap = 0.0;
                        }
                        keep.push(b[at]);
                        at += 1;
                    }
                }
                if !keep.is_empty() {
                    new.push(Object::String(keep, *f));
                }
                if gap != 0.0 {
                    new.push(Object::Real((-gap).into()));
                }
            }
            let show = Operation::new("TJ", vec![Object::Array(new)]);
            let old = std::mem::replace(&mut ops[oi], show);
            let mut before = vec![];
            if old.operator == "\"" {
                before.push(Operation::new("Tw", vec![old.operands[0].clone()]));
                before.push(Operation::new("Tc", vec![old.operands[1].clone()]));
            }
            if old.operator == "\"" || old.operator == "'" {
                before.push(Operation::new("T*", vec![]));
            }
            ops.splice(oi..oi, before);
        }
        let content = Content { operations: ops }.encode().map_err(|e| e.to_string())?;
        let view = self.single(src, page, &content)?;
        self.edits.push(Edited { src, page, content: Rc::new(content), view });
        Ok(self.edits.len() - 1)
    }

    /// Decode and re-encode the page untouched and compare the pictures.
    fn safe_to_rewrite(&self, src: usize, page: usize) -> Result<bool, String> {
        let c = self.content(src, page, None)?;
        let again = Content::decode(&c).and_then(|c| c.encode()).map_err(|e| e.to_string())?;
        let a = self.render(src, page, None, 1.0)?;
        let b = raster(&self.single(src, page, &again)?, 0, 1.0)?;
        if a.0 != b.0 || a.1 != b.1 {
            return Ok(false);
        }
        let bad = a.2.iter().zip(&b.2).filter(|(x, y)| x.abs_diff(**y) > 24).count();
        Ok(bad * 5000 < a.2.len())
    }

    /// One-page PDF with other content, for display.
    fn single(&self, src: usize, page: usize, content: &[u8]) -> Result<Pdf, String> {
        let (s, id) = self.src(src, page)?;
        let mut d = Document::with_version("1.7");
        let root = d.new_object_id();
        let mut map = HashMap::new();
        let p = copy_page(&s.doc, id, &mut d, root, &mut map);
        let c = d.add_object(Stream::new(Dictionary::new(), content.to_vec()));
        if let Ok(pd) = d.get_dictionary_mut(p) {
            pd.set("Contents", c);
        }
        d.objects.insert(root, dictionary! { "Type" => "Pages", "Kids" => vec![p.into()], "Count" => 1 }.into());
        let cat = d.add_object(dictionary! { "Type" => "Catalog", "Pages" => root });
        d.trailer.set("Root", cat);
        let mut out = vec![];
        d.save_to(&mut out).map_err(|e| e.to_string())?;
        Pdf::new(out).map_err(|e| format!("สร้างหน้าที่แก้แล้วไม่ได้: {e:?}"))
    }

    pub fn export(&self, pages: &[OutPage]) -> Result<Vec<u8>, String> {
        if pages.is_empty() {
            return Err("ต้องมีอย่างน้อย 1 หน้า".into());
        }
        if pages.iter().any(|p| self.srcs.get(p.src).is_none_or(|s| s.locked)) {
            return Err("ไฟล์นี้มีรหัสผ่านหรือถูกจำกัดสิทธิ์ จึงบันทึกฉบับแก้ไขไม่ได้".into());
        }
        // Start from the first file, so bookmarks, form fields and metadata stay.
        let base = pages[0].src;
        let mut d = self.srcs[base].doc.clone();
        let mut maps: HashMap<usize, HashMap<ObjectId, ObjectId>> = HashMap::new();
        let root = d.new_object_id();
        let mut used = BTreeSet::new();
        let mut kids: Vec<ObjectId> = vec![];
        let mut g = Gen::default();
        for p in pages {
            let (s, id) = self.src(p.src, p.page)?;
            let (bx, rot) = (page_box(&s.doc, id), page_rot(&s.doc, id));
            let nid = if p.src == base && used.insert(id) {
                // Pull inherited attributes down, because the page tree is rebuilt flat.
                let mut dict = d.get_dictionary(id).map_err(|e| e.to_string())?.clone();
                for k in [&b"Resources"[..], b"MediaBox", b"CropBox"] {
                    if !dict.has(k) {
                        if let Some(o) = inherited(&s.doc, id, k) {
                            dict.set(k, o.clone());
                        }
                    }
                }
                dict.set("Parent", root);
                d.objects.insert(id, dict.into());
                id
            } else if p.src == base {
                // The same page twice: a shallow copy that shares fonts and pictures.
                let mut dict = d.get_dictionary(kids.iter().copied().find(|k| *k == id).unwrap_or(id)).map_err(|e| e.to_string())?.clone();
                dict.remove(b"Annots");
                if let Ok(c) = s.doc.get_dictionary(id).and_then(|x| x.get(b"Contents")) {
                    dict.set("Contents", c.clone());
                }
                if let Some(r) = inherited(&s.doc, id, b"Resources") {
                    dict.set("Resources", r.clone());
                }
                d.add_object(dict)
            } else {
                copy_page(&s.doc, id, &mut d, root, maps.entry(p.src).or_default())
            };
            kids.push(nid);
            if p.edit.is_none() && p.objs.is_empty() {
                let dict = d.get_dictionary_mut(nid).map_err(|e| e.to_string())?;
                dict.set("Rotate", (rot + p.rot).rem_euclid(360));
                continue;
            }
            // Own copy of the resources: pages often share one dictionary.
            let mut res = d.get_dictionary(nid).ok().and_then(|x| x.get(b"Resources").ok()).map(|r| deref(&d, r).clone()).and_then(|r| r.as_dict().ok().cloned()).unwrap_or_default();
            for k in ["Font", "XObject", "ExtGState"] {
                if let Some(Object::Dictionary(x)) = res.get(k.as_bytes()).ok().map(|o| deref(&d, o).clone()) {
                    res.set(k, x);
                }
            }
            let mut c = String::from("\nQ\n");
            for o in &p.objs {
                self.draw_ov(o, &mut d, &mut g, &mut res, &mut c, bx, rot)?;
            }
            let st = |d: &mut Document, b: Vec<u8>| {
                let mut s = Stream::new(Dictionary::new(), b);
                let _ = s.compress();
                d.add_object(s)
            };
            let mut parts: Vec<Object> = vec![st(&mut d, b"q\n".to_vec()).into()];
            match p.edit.and_then(|e| self.edits.get(e)) {
                Some(e) => parts.push(st(&mut d, e.content.to_vec()).into()),
                None => {
                    if let Some(o) = d.get_dictionary(nid).ok().and_then(|x| x.get(b"Contents").ok()).cloned() {
                        match deref(&d, &o).clone() {
                            Object::Array(a) => parts.extend(a),
                            _ => parts.push(o),
                        }
                    }
                }
            }
            parts.push(st(&mut d, c.into_bytes()).into());
            let dict = d.get_dictionary_mut(nid).map_err(|e| e.to_string())?;
            dict.set("Contents", parts);
            dict.set("Resources", res);
            dict.set("Rotate", (rot + p.rot).rem_euclid(360));
            // A preview made before the edit would show the old page.
            dict.remove(b"Thumb");
        }
        g.finish(&mut d)?;
        // Drop pages that were taken out, even when a bookmark still points at them.
        for id in &self.srcs[base].pages {
            if !used.contains(id) {
                d.objects.remove(id);
            }
        }
        let n = kids.len() as i64;
        d.objects.insert(root, dictionary! { "Type" => "Pages", "Kids" => kids.into_iter().map(Object::from).collect::<Vec<_>>(), "Count" => n }.into());
        let rewritten = pages.iter().any(|p| p.edit.is_some());
        let cat = d.catalog_mut().map_err(|e| e.to_string())?;
        cat.set("Pages", root);
        if rewritten {
            // Accessibility text lives in the structure tree and would no longer match.
            cat.remove(b"StructTreeRoot");
            cat.remove(b"MarkInfo");
        }
        d.prune_objects();
        d.renumber_objects();
        let mut out = vec![];
        d.save_to(&mut out).map_err(|e| format!("บันทึก PDF ไม่ได้: {e}"))?;
        Ok(out)
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_ov(&self, o: &Ov, d: &mut Document, g: &mut Gen, res: &mut Dictionary, c: &mut String, bx: [f32; 4], rot: i64) -> Result<(), String> {
        let pr = match o {
            Ov::Text { pr, .. } | Ov::Highlight { pr, .. } | Ov::TextLine { pr, .. } | Ov::Rect { pr, .. } | Ov::Oval { pr, .. } | Ov::Arrow { pr, .. } | Ov::Ink { pr, .. } | Ov::Img { pr, .. } => *pr,
        };
        let m = from_view(bx, rot + pr);
        let _ = writeln!(c, "q {} {} {} {} {:.3} {:.3} cm", m[0], m[1], m[2], m[3], m[4], m[5]);
        let paint = |c: &mut String, color: &str, sw: f32, fill: bool| {
            let (r, gg, b) = rgb(color);
            let _ = if fill { writeln!(c, "{r:.3} {gg:.3} {b:.3} rg") } else { writeln!(c, "{r:.3} {gg:.3} {b:.3} RG {sw:.2} w 1 J 1 j") };
        };
        match o {
            Ov::Text { x, y, w, .. } => {
                let _ = w;
                let (mut items, _) = overlay_text(o).unwrap_or_default();
                items.iter_mut().for_each(|i| i.shift(*x, *y));
                g.draw(d, &items, res, c, &|_| None)?;
            }
            Ov::Highlight { rects, color, .. } => {
                let gs = d.add_object(dictionary! { "Type" => "ExtGState", "BM" => "Multiply", "ca" => 1.0 });
                let name = add_res(res, "ExtGState", "KG", gs);
                let _ = write!(c, "/{name} gs ");
                paint(c, color, 0.0, true);
                for r in rects {
                    let _ = write!(c, "{:.2} {:.2} {:.2} {:.2} re ", r[0], r[1], r[2], r[3]);
                }
                *c += "f\n";
            }
            Ov::TextLine { rects, color, strike, .. } => {
                paint(c, color, 1.0, false);
                for r in rects {
                    let y = r[1] + r[3] * if *strike { 0.58 } else { 0.93 };
                    let _ = writeln!(c, "{:.2} w {:.2} {y:.2} m {:.2} {y:.2} l S", (r[3] / 18.0).max(0.6), r[0], r[0] + r[2]);
                }
            }
            Ov::Rect { x, y, w, h, color, sw, fill, .. } => {
                paint(c, color, *sw, *fill);
                let _ = writeln!(c, "{x:.2} {y:.2} {w:.2} {h:.2} re {}", if *fill { "f" } else { "S" });
            }
            Ov::Oval { x, y, w, h, color, sw, fill, .. } => {
                paint(c, color, *sw, *fill);
                let (rx, ry) = (w / 2.0, h / 2.0);
                let (cx, cy, k) = (x + rx, y + ry, 0.5523);
                let _ = write!(c, "{:.2} {cy:.2} m ", cx + rx);
                for (a, b, e, f, x, y) in [(rx, k * ry, k * rx, ry, 0.0, ry), (-k * rx, ry, -rx, k * ry, -rx, 0.0), (-rx, -k * ry, -k * rx, -ry, 0.0, -ry), (k * rx, -ry, rx, -k * ry, rx, 0.0)] {
                    let _ = write!(c, "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c ", cx + a, cy + b, cx + e, cy + f, cx + x, cy + y);
                }
                *c += if *fill { "f\n" } else { "S\n" };
            }
            Ov::Arrow { x, y, x1, y1, color, sw, head, .. } => {
                paint(c, color, *sw, false);
                let _ = write!(c, "{x:.2} {y:.2} m {x1:.2} {y1:.2} l ");
                if *head {
                    let a = (y1 - y).atan2(x1 - x);
                    let l = 6.0 + sw * 3.0;
                    let (p, q) = ((x1 - l * (a - 0.45).cos(), y1 - l * (a - 0.45).sin()), (x1 - l * (a + 0.45).cos(), y1 - l * (a + 0.45).sin()));
                    let _ = write!(c, "{:.2} {:.2} m {x1:.2} {y1:.2} l {:.2} {:.2} l ", p.0, p.1, q.0, q.1);
                }
                *c += "S\n";
            }
            Ov::Ink { pts, color, sw, .. } => {
                paint(c, color, *sw, false);
                if let Some(p) = pts.first() {
                    let _ = write!(c, "{:.2} {:.2} m ", p[0], p[1]);
                    if pts.len() == 1 {
                        let _ = write!(c, "{:.2} {:.2} l ", p[0] + 0.01, p[1]);
                    }
                    for w in pts.windows(2) {
                        // Curves through midpoints, the same smoothing the screen uses.
                        let mid = ((w[0][0] + w[1][0]) / 2.0, (w[0][1] + w[1][1]) / 2.0);
                        let _ = write!(c, "{:.2} {:.2} {:.2} {:.2} v ", w[0][0], w[0][1], mid.0, mid.1);
                    }
                    let l = pts.last().unwrap();
                    let _ = writeln!(c, "{:.2} {:.2} l S", l[0], l[1]);
                }
            }
            Ov::Img { x, y, w, h, img, .. } => {
                let bytes = self.image(*img).ok_or("ไม่พบรูปที่แทรก")?;
                let id = g.image(d, *img, &bytes)?;
                let name = add_res(res, "XObject", "KI", id);
                let _ = writeln!(c, "{w:.3} 0 0 {:.3} {x:.2} {:.2} cm /{name} Do", -h, y + h);
            }
        }
        *c += "Q\n";
        Ok(())
    }
}

/// Text of an added text box, laid out from (0, 0).
pub fn overlay_text(o: &Ov) -> Option<(Vec<Item>, f32)> {
    let Ov::Text { w, text, font, size, color, b, i, align, .. } = o else { return None };
    let look = Look { font: fonts::resolve(font, *b, *i), size: *size, color: color.trim_start_matches('#').into(), hl: None, u: false, strike: false, va: 0, ..Default::default() };
    let al = match align.as_str() {
        "center" => Align::Center,
        "right" => Align::Right,
        _ => Align::Left,
    };
    Some(layout::text_box(text, &look, w.max(4.0), al))
}

fn raster(pdf: &Pdf, page: usize, scale: f32) -> Result<(u32, u32, Vec<u8>), String> {
    let p = pdf.pages().get(page).ok_or("ไม่พบหน้า")?;
    let (w, h) = p.render_dimensions();
    let scale = scale.min(8000.0 / w.max(h)).max(0.02);
    let px = hayro::render(
        p,
        &RenderCache::new(),
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &PixmapSettings { x_scale: scale, y_scale: scale, bg_color: hayro::vello_cpu::color::palette::css::WHITE },
    );
    Ok((px.width() as u32, px.height() as u32, px.data_as_u8_slice().to_vec()))
}

/// Copy a page and everything it uses into another document.
fn copy_page(from: &Document, page: ObjectId, to: &mut Document, root: ObjectId, map: &mut HashMap<ObjectId, ObjectId>) -> ObjectId {
    let mut dict = from.get_dictionary(page).cloned().unwrap_or_default();
    for k in [&b"Resources"[..], b"MediaBox", b"CropBox", b"Rotate"] {
        if !dict.has(k) {
            if let Some(o) = inherited(from, page, k) {
                dict.set(k, o.clone());
            }
        }
    }
    // Links to other pages and form fields would drag the whole file along.
    for k in [&b"Parent"[..], b"Annots", b"B", b"StructParents", b"Thumb"] {
        dict.remove(k);
    }
    let mut todo = vec![];
    let mut o = Object::Dictionary(dict);
    remap(&mut o, to, map, &mut todo);
    while let Some((old, new)) = todo.pop() {
        let mut x = from.get_object(old).cloned().unwrap_or(Object::Null);
        remap(&mut x, to, map, &mut todo);
        to.objects.insert(new, x);
    }
    if let Object::Dictionary(d) = &mut o {
        d.set("Parent", root);
    }
    to.add_object(o)
}

fn remap(o: &mut Object, to: &mut Document, map: &mut HashMap<ObjectId, ObjectId>, todo: &mut Vec<(ObjectId, ObjectId)>) {
    match o {
        Object::Reference(r) => {
            *r = *map.entry(*r).or_insert_with(|| {
                let n = to.new_object_id();
                todo.push((*r, n));
                n
            })
        }
        Object::Array(a) => a.iter_mut().for_each(|x| remap(x, to, map, todo)),
        Object::Dictionary(d) => d.iter_mut().for_each(|(_, x)| remap(x, to, map, todo)),
        Object::Stream(s) => s.dict.iter_mut().for_each(|(_, x)| remap(x, to, map, todo)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Editor;
    use crate::{docx, pdfgen};

    fn sample(lines: &[&str]) -> Vec<u8> {
        crate::tests::load_fonts();
        let mut e = Editor::new(docx::blank());
        e.insert(&lines.join("\n"), false);
        let pages: Vec<pdfgen::PageItems> = (0..e.pages.under.len()).map(|i| (e.doc.page.w, e.doc.page.h, e.pages.items(i))).collect();
        pdfgen::write(&pages, "t", &|_| None).unwrap()
    }

    fn texts(v: &Value) -> Vec<String> {
        v.as_array().unwrap().iter().map(|l| l["s"].as_str().unwrap().to_string()).collect()
    }

    fn page(src: usize, page: usize) -> OutPage {
        OutPage { src, page, rot: 0, edit: None, objs: vec![] }
    }

    #[test]
    fn views_agree() {
        for r in [0, 90, 180, 270] {
            let m = mul(from_view([10.0, 20.0, 110.0, 220.0], r), to_view([10.0, 20.0, 110.0, 220.0], r));
            for (a, b) in m.iter().zip([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]) {
                assert!((a - b).abs() < 1e-3, "{r}: {m:?}");
            }
        }
    }

    #[test]
    fn edit_existing_text() {
        let bytes = sample(&["ชื่อ นายสมชาย ใจดี", "น้ำหนัก ๗๐ กก.", "ลับมาก 1234"]);
        let mut s = Store::default();
        s.open(bytes, "").unwrap();
        let t = s.text(0, 0, None).unwrap();
        assert_eq!(texts(&t), ["ชื่อ นายสมชาย ใจดี", "น้ำหนัก ๗๐ กก.", "ลับมาก 1234"]);
        let e = s.remove_text(0, 0, None, &[2]).unwrap();
        assert_eq!(texts(&s.text(0, 0, Some(e)).unwrap()), ["ชื่อ นายสมชาย ใจดี", "น้ำหนัก ๗๐ กก."]);
        // The other lines stay where they were.
        assert_eq!(s.text(0, 0, Some(e)).unwrap()[1]["x"], t[1]["x"]);
        let ov: Vec<Ov> = serde_json::from_value(json!([
            {"t": "text", "pr": 0, "x": 85, "y": 300, "w": 300, "text": "แก้แล้ว ผู้ที่น้ำใจ", "font": "TH Sarabun New", "size": 20, "color": "#0000FF"},
            {"t": "hl", "pr": 0, "rects": [[85, 75, 100, 20]], "color": "#FFEB3B"},
            {"t": "oval", "pr": 0, "x": 100, "y": 400, "w": 80, "h": 40, "color": "#FF0000", "sw": 2, "fill": false},
            {"t": "ink", "pr": 0, "pts": [[200, 400], [220, 420], [240, 400]], "color": "#000000", "sw": 2},
            {"t": "arrow", "pr": 0, "x": 300, "y": 400, "x1": 380, "y1": 440, "color": "#008000", "sw": 2, "head": true}
        ])).unwrap();
        let out = s.export(&[OutPage { edit: Some(e), objs: ov, ..page(0, 0) }]).unwrap();
        std::fs::write("/tmp/kd-edit.pdf", &out).unwrap();
        let mut z = Store::default();
        z.open(out, "").unwrap();
        assert_eq!(texts(&z.text(0, 0, None).unwrap()), ["ชื่อ นายสมชาย ใจดี", "น้ำหนัก ๗๐ กก.", "แก้แล้ว ผู้ที่น้ำใจ"]);
        // Nothing of the removed line is left anywhere in the file.
        let d = &z.srcs[0].doc;
        for o in d.objects.values() {
            if let Ok(st) = o.as_stream() {
                let b = st.get_plain_content().unwrap_or_default();
                let actual: String = "ลับมาก".encode_utf16().map(|u| format!("{u:04X}")).collect();
                assert!(!String::from_utf8_lossy(&b).contains(&actual));
            }
        }
    }

    #[test]
    fn pages_move_merge_rotate() {
        let a = sample(&["หน้าเอ"]);
        let long: Vec<String> = (0..80).map(|i| format!("บรรทัด {i}")).collect();
        let b = sample(&long.iter().map(|s| s.as_str()).collect::<Vec<_>>());
        let mut s = Store::default();
        s.open(b, "").unwrap();
        s.open(a, "").unwrap();
        let n = s.srcs[0].pages.len();
        assert!(n >= 2);
        let stamp = json!([{"t": "text", "pr": 90, "x": 50, "y": 50, "w": 300, "text": "ตราประทับ", "font": "x", "size": 20, "color": "#000000"}]);
        let out = s.export(&[page(0, 1), OutPage { rot: 90, objs: serde_json::from_value(stamp).unwrap(), ..page(1, 0) }, page(0, 1), page(0, 0)]).unwrap();
        let mut z = Store::default();
        let info = z.open(out, "").unwrap();
        assert_eq!(info["pages"].as_array().unwrap().len(), 4);
        assert!(info["pages"][1][0].as_f64() > info["pages"][1][1].as_f64(), "rotated page is wide");
        let t = z.text(0, 1, None).unwrap();
        let st = t.as_array().unwrap().iter().find(|l| l["s"] == "ตราประทับ").unwrap();
        assert!(st["angle"].as_f64().unwrap().abs() < 0.1, "upright on the rotated page");
        assert!((st["x"].as_f64().unwrap() - 50.0).abs() < 0.5);
        assert_eq!(texts(&z.text(0, 0, None).unwrap()), texts(&z.text(0, 2, None).unwrap()));
        assert_eq!(texts(&z.text(0, 3, None).unwrap())[0], "บรรทัด 0");
    }

    #[test]
    fn real_files() {
        // Any PDFs the developer drops in here are opened, edited and saved again.
        let Ok(dir) = std::fs::read_dir("/root/pdf-samples") else { return };
        crate::tests::load_fonts();
        for f in dir.flatten() {
            let mut s = Store::default();
            let info = s.open(std::fs::read(f.path()).unwrap(), "").unwrap();
            let t = s.text(0, 0, None).unwrap();
            let lines = texts(&t);
            println!("{:?}: {} pages, {} lines, {:?}", f.file_name(), info["pages"].as_array().unwrap().len(), lines.len(), &lines[..lines.len().min(12)]);
            if let Some(id) = t.as_array().unwrap().iter().find_map(|l| l["id"].as_u64()) {
                match s.remove_text(0, 0, None, &[id as usize]) {
                    Ok(e) => {
                        assert_eq!(texts(&s.text(0, 0, Some(e)).unwrap()).len(), lines.len() - 1);
                        s.export(&[OutPage { edit: Some(e), ..page(0, 0) }]).unwrap();
                    }
                    Err(e) => println!("  not edited: {e}"),
                }
            }
        }
    }
}
