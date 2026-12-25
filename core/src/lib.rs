//! Kradat core: everything the app computes. The functions here are what the page calls.
mod art;
pub mod docx;
pub mod editor;
pub mod fonts;
pub mod layout;
pub mod model;
pub mod paginate;
pub mod pdf;
pub mod pdfgen;
pub mod sheet;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_word;
#[cfg(test)]
mod tests_sheet;
pub mod thai;
pub mod xml;

use editor::{Editor, Pos};
use serde_json::{json, Value};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

type R<T> = Result<T, JsError>;

fn err(e: String) -> JsError {
    JsError::new(&e)
}

fn parse(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console, js_name = error)]
    fn console_error(s: &str);
}

#[wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|i| console_error(&i.to_string())));
}

#[wasm_bindgen]
pub fn font_add(family: &str, bold: bool, italic: bool, data: Vec<u8>) -> R<usize> {
    fonts::add(family, bold, italic, data).map_err(err)
}

/// The font that will really be used for a family name.
#[wasm_bindgen]
pub fn font_resolve(family: &str, bold: bool, italic: bool) -> usize {
    fonts::resolve(family, bold, italic)
}

#[wasm_bindgen]
pub fn thai_tool(what: &str, s: &str) -> String {
    match what {
        "layout" => thai::swap_layout(s),
        "normalize" => thai::normalize(s),
        "thaidigits" => thai::to_thai_digits(s),
        "arabicdigits" => thai::to_arabic_digits(s),
        "baht" => thai::to_arabic_digits(s).replace([',', ' ', '฿'], "").parse().map(thai::baht_text).unwrap_or_default(),
        _ => s.to_string(),
    }
}

// ------------------------------------------------------------------ documents

#[wasm_bindgen]
pub struct Doc {
    e: Editor,
}

#[wasm_bindgen]
impl Doc {
    pub fn blank() -> Doc {
        Doc { e: Editor::new(docx::blank()) }
    }
    pub fn open(bytes: &[u8]) -> R<Doc> {
        Ok(Doc { e: Editor::new(docx::open(bytes).map_err(err)?) })
    }
    pub fn from_text(s: &str) -> Doc {
        let mut e = Editor::new(docx::blank());
        e.insert(s.trim_start_matches('\u{feff}'), false);
        let doc = std::mem::take(&mut e.doc);
        Doc { e: Editor::new(doc) }
    }
    pub fn save(&self) -> R<Vec<u8>> {
        docx::save(&self.e.doc).map_err(err)
    }
    pub fn text(&self) -> String {
        let n = self.e.count() - 1;
        self.e.text_range(Pos::default(), Pos { p: n, c: self.e.para(n).len() })
    }
    pub fn pdf(&self, title: &str) -> R<Vec<u8>> {
        let e = &self.e;
        let pages: Vec<pdfgen::PageItems> = (0..e.pages.under.len()).map(|i| (e.pages.geo[i].0, e.pages.geo[i].1, e.pages.items(i))).collect();
        let img = |id: usize| match &e.pages.objs.get(id)?.kind {
            model::ObjKind::Image { media } => Some((*media, e.doc.media[*media].bytes.clone())),
            _ => None,
        };
        pdfgen::write(&pages, title, &img).map_err(err)
    }
    /// Lay out again, after fonts were added.
    pub fn refresh(&mut self) {
        let doc = std::mem::take(&mut self.e.doc);
        self.e = Editor::new(doc);
    }
    pub fn state(&self) -> String {
        self.e.state().to_string()
    }
    pub fn page(&self, i: usize) -> String {
        self.e.page_json(i)
    }
    pub fn obj(&self, id: usize) -> String {
        self.e.obj_info(id).to_string()
    }
    pub fn media(&self, id: usize) -> Vec<u8> {
        self.e.doc.media.get(id).map(|m| m.bytes.to_vec()).unwrap_or_default()
    }
    /// Every font name the document asks for, so the page can load the ones this computer has.
    pub fn fonts(&self) -> String {
        let d = &self.e.doc;
        let mut v: std::collections::BTreeSet<String> = Default::default();
        let mut add = |r: &model::RPr| v.extend([&r.font, &r.font_cs].into_iter().flatten().map(|f| f.to_string()));
        add(&d.def_rpr);
        d.styles.values().for_each(|s| add(&s.rpr));
        editor::insert::each_para(d, &mut |p| p.runs.iter().for_each(|r| add(&r.pr)));
        json!(v).to_string()
    }
    pub fn styles(&self) -> String {
        self.e.styles().to_string()
    }
    pub fn outline(&self) -> String {
        self.e.outline().to_string()
    }
    pub fn stats(&self) -> String {
        self.e.stats().to_string()
    }
    pub fn insert(&mut self, s: &str, typing: bool) {
        self.e.insert(s, typing)
    }
    pub fn enter(&mut self) {
        self.e.enter()
    }
    pub fn tab(&mut self, back: bool) {
        self.e.tab(back)
    }
    pub fn special(&mut self, what: &str) {
        self.e.insert_special(if what == "page" { '\u{c}' } else if what == "column" { '\u{b}' } else { '\n' })
    }
    pub fn delete(&mut self, back: bool, word: bool) {
        self.e.delete(back, word)
    }
    pub fn delete_sel(&mut self) {
        self.e.delete_sel()
    }
    pub fn nav(&mut self, how: &str, extend: bool) {
        self.e.move_caret(how, extend)
    }
    pub fn click(&mut self, page: usize, x: f32, y: f32, extend: bool, count: u32) {
        let p = self.e.hit(page, x, y);
        match count {
            2 => {
                let (a, b) = self.e.word_at(p);
                self.e.set_sel(a, b)
            }
            3 => {
                let n = self.e.para(p.p).len();
                self.e.set_sel(Pos { p: p.p, c: 0 }, Pos { p: p.p, c: n })
            }
            _ => {
                let a = if extend { self.e.anchor } else { p };
                self.e.set_sel(a, p)
            }
        }
    }
    pub fn select(&mut self, ap: usize, ac: usize, bp: usize, bc: usize) {
        self.e.set_sel(Pos { p: ap, c: ac }, Pos { p: bp, c: bc })
    }
    pub fn select_all(&mut self) {
        let n = self.e.count() - 1;
        let c = self.e.para(n).len();
        self.e.set_sel(Pos::default(), Pos { p: n, c })
    }
    pub fn sel_rects(&self) -> String {
        let (a, b) = self.e.sel();
        json!(self.e.rects(a, b)).to_string()
    }
    pub fn rects(&self, ap: usize, ac: usize, bp: usize, bc: usize) -> String {
        json!(self.e.rects(Pos { p: ap, c: ac }, Pos { p: bp, c: bc })).to_string()
    }
    pub fn copy(&mut self) -> String {
        self.e.copy()
    }
    pub fn paste(&mut self, s: &str) {
        self.e.paste(s)
    }
    pub fn format(&mut self, patch: &str) {
        self.e.format(&parse(patch))
    }
    pub fn format_para(&mut self, patch: &str) {
        self.e.format_para(&parse(patch))
    }
    /// With nothing selected, a keyboard-language fix applies to what was typed since the last space.
    pub fn transform(&mut self, what: &str) -> usize {
        let (a, h) = self.e.sel();
        if what != "layout" || a != h {
            return self.e.transform(what);
        }
        let t = self.e.para(h.p).text();
        let back = t.chars().take(h.c).collect::<Vec<_>>().iter().rev().take_while(|c| !c.is_whitespace()).count();
        self.e.set_sel(Pos { p: h.p, c: h.c - back }, h);
        let n = if back > 0 { self.e.transform(what) } else { 0 };
        let e = self.e.sel().1;
        self.e.set_sel(e, e);
        n
    }
    pub fn undo(&mut self, redo: bool) -> bool {
        self.e.undo(redo)
    }
    pub fn find(&self, q: &str, case: bool) -> String {
        let v: Vec<_> = self.e.find(q, case).into_iter().map(|(a, b)| [a.p, a.c, b.p, b.c]).collect();
        json!(v).to_string()
    }
    pub fn replace_all(&mut self, q: &str, with: &str, case: bool) -> usize {
        self.e.replace_all(q, with, case)
    }
    pub fn insert_image(&mut self, bytes: Vec<u8>) -> R<()> {
        self.e.insert_image(bytes).map_err(err)
    }
    /// Everything beyond plain editing: a command name with its options, and what it answers, as JSON.
    pub fn cmd(&mut self, name: &str, v: &str) -> R<String> {
        self.e.cmd(name, &parse(v)).map(|v| v.to_string()).map_err(err)
    }
    /// A new document with one copy for every row of data.
    pub fn merge(&self, rows: &str) -> R<Doc> {
        Ok(Doc { e: Editor::new(self.e.merged(&parse(rows)).map_err(err)?) })
    }
    /// This document with the differences to an older version as tracked changes.
    pub fn compare(&self, old: &Doc, author: &str) -> Doc {
        Doc { e: Editor::new(self.e.compared(&old.e, author)) }
    }
    pub fn insert_table(&mut self, rows: usize, cols: usize) {
        self.e.insert_table(rows, cols)
    }
    pub fn table_op(&mut self, op: &str) -> R<()> {
        self.e.table_op(op).map_err(err)
    }
    pub fn cell_fill(&mut self, color: Option<String>) {
        self.e.cell_fill(color.as_deref())
    }
    pub fn hf(&self) -> String {
        self.e.hf().to_string()
    }
    pub fn set_hf(&mut self, v: &str) {
        self.e.set_hf(&parse(v))
    }
    pub fn set_link(&mut self, url: &str, text: &str) {
        self.e.set_link(url, text)
    }
    pub fn toc(&mut self, op: &str) -> R<()> {
        self.e.toc(op).map_err(err)
    }
    pub fn merge_cells(&mut self) -> R<()> {
        self.e.merge_cells().map_err(err)
    }
    pub fn split_cell(&mut self) -> R<()> {
        self.e.split_cell().map_err(err)
    }
    pub fn table_look(&mut self, what: &str, v: f32) -> R<()> {
        self.e.table_look(what, v).map_err(err)
    }
    pub fn col_width(&self) -> f32 {
        self.e.col_width()
    }
    pub fn pick_format(&mut self) {
        self.e.pick_format()
    }
    pub fn put_format(&mut self) {
        self.e.put_format()
    }
    pub fn clip_is(&self, text: &str) -> bool {
        self.e.clip_is(text)
    }
    pub fn clip_html(&self) -> String {
        self.e.clip_html()
    }
    pub fn paste_rich(&mut self, v: &str) {
        self.e.paste_rich(&parse(v))
    }
    /// Words and characters in the selection.
    pub fn sel_stats(&self) -> Vec<u32> {
        let (a, b) = self.e.sel();
        let t = self.e.text_range(a, b);
        vec![thai::count_words(&t) as u32, t.chars().filter(|c| *c >= ' ').count() as u32]
    }
}

// ------------------------------------------------------------------ spreadsheets

fn rng(r: &[i32]) -> [i32; 4] {
    let g = |i: usize| r.get(i).copied().unwrap_or(1).max(1);
    [g(0).min(g(2)), g(1).min(g(3)), g(0).max(g(2)).min(1_048_576), g(1).max(g(3)).min(16_384)]
}

#[wasm_bindgen]
pub struct Sheet {
    b: sheet::Book,
}

#[wasm_bindgen]
impl Sheet {
    pub fn blank() -> R<Sheet> {
        Ok(Sheet { b: sheet::Book::new().map_err(err)? })
    }
    pub fn open(bytes: &[u8], name: &str) -> R<Sheet> {
        Ok(Sheet { b: sheet::Book::open(bytes, name).map_err(err)? })
    }
    pub fn open_csv(s: &str) -> R<Sheet> {
        Ok(Sheet { b: sheet::Book::open_csv(s).map_err(err)? })
    }
    pub fn save(&self) -> R<Vec<u8>> {
        self.b.save().map_err(err)
    }
    pub fn csv(&self, s: u32) -> String {
        self.b.csv(s)
    }
    /// Sheets as one PDF. `now` is the date and time that headers show.
    pub fn pdf(&self, sheets: &[u32], title: &str, now: &str) -> R<Vec<u8>> {
        let mut pages = vec![];
        for s in sheets {
            for (w, h, mut items) in self.b.pages(*s, title, now) {
                // Picture numbers repeat from sheet to sheet.
                for i in &mut items {
                    if let layout::Item::Obj { id, .. } = i {
                        *id += (*s as usize) << 20;
                    }
                }
                pages.push((w, h, items));
            }
        }
        pdfgen::write(&pages, title, &|i| self.b.pic((i >> 20) as u32, (i & 0xf_ffff) as u32).map(|b| (i, b))).map_err(err)
    }
    pub fn page_count(&self, s: u32) -> usize {
        self.b.pages(s, "", "").len()
    }
    pub fn extra(&self, s: u32) -> String {
        self.b.extra(s).to_string()
    }
    pub fn ask(&mut self, name: &str, s: u32, r: &[i32], v: &str) -> R<String> {
        self.b.ask(name, s, rng(r), &parse(v)).map(|v| v.to_string()).map_err(err)
    }
    pub fn chart(&self, s: u32, id: u32, w: f32, h: f32) -> String {
        self.b.chart_view(s, id, w, h)
    }
    pub fn pic(&self, s: u32, id: u32) -> Option<Vec<u8>> {
        self.b.pic(s, id).map(|b| b.to_vec())
    }
    pub fn add_pic(&mut self, s: u32, bytes: Vec<u8>, at: &[f64]) -> R<u32> {
        let g = |i: usize| at.get(i).copied().unwrap_or(0.0);
        let size = (at.len() > 5).then(|| [g(4), g(5)]);
        self.b.pic_add(s, bytes, [g(0).max(1.0), g(1).max(1.0), g(2), g(3)], size).map_err(err)
    }
    pub fn info(&self) -> String {
        self.b.info().to_string()
    }
    pub fn view(&self, s: u32, r: &[i32], skip: bool) -> R<String> {
        self.b.view(s, rng(r), skip).map(|v| v.to_string()).map_err(err)
    }
    pub fn sizes(&self, s: u32, rows: bool, a: i32, b: i32) -> Vec<f64> {
        self.b.sizes(s, rows, a, b)
    }
    pub fn cell(&self, s: u32, r: i32, c: i32) -> String {
        self.b.cell(s, r, c).to_string()
    }
    pub fn input(&mut self, s: u32, r: i32, c: i32, t: &str) -> R<()> {
        self.b.input(s, r, c, t).map_err(err)
    }
    pub fn op(&mut self, name: &str, s: u32, r: &[i32], v: &str) -> R<String> {
        self.b.op(name, s, rng(r), &parse(v)).map(|v| v.to_string()).map_err(err)
    }
    pub fn stats(&self, s: u32, r: &[i32]) -> String {
        self.b.stats(s, rng(r)).to_string()
    }
    pub fn find(&self, s: u32, q: &str) -> String {
        json!(self.b.find(s, &parse(q))).to_string()
    }
}

// ------------------------------------------------------------------ PDF

thread_local!(static PDF: RefCell<pdf::Store> = RefCell::default());

#[wasm_bindgen]
pub struct Pixels {
    pub w: u32,
    pub h: u32,
    data: Vec<u8>,
}

#[wasm_bindgen]
impl Pixels {
    pub fn take(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.data)
    }
}

#[wasm_bindgen]
pub fn pdf_open(bytes: Vec<u8>, password: &str) -> R<String> {
    PDF.with(|p| p.borrow_mut().open(bytes, password)).map(|v| v.to_string()).map_err(err)
}
#[wasm_bindgen]
pub fn pdf_clear() {
    PDF.with(|p| p.borrow_mut().clear())
}
#[wasm_bindgen]
pub fn pdf_render(src: usize, page: usize, edit: Option<usize>, scale: f32) -> R<Pixels> {
    PDF.with(|p| p.borrow().render(src, page, edit, scale)).map(|(w, h, data)| Pixels { w, h, data }).map_err(err)
}
#[wasm_bindgen]
pub fn pdf_text(src: usize, page: usize, edit: Option<usize>) -> R<String> {
    PDF.with(|p| p.borrow().text(src, page, edit)).map(|v| v.to_string()).map_err(err)
}
#[wasm_bindgen]
pub fn pdf_remove_text(src: usize, page: usize, edit: Option<usize>, ids: Vec<usize>) -> R<usize> {
    PDF.with(|p| p.borrow_mut().remove_text(src, page, edit, &ids)).map_err(err)
}
#[wasm_bindgen]
pub fn pdf_image(bytes: Vec<u8>) -> R<String> {
    PDF.with(|p| p.borrow_mut().add_image(bytes)).map(|v| v.to_string()).map_err(err)
}
#[wasm_bindgen]
pub fn pdf_export(pages: &str) -> R<Vec<u8>> {
    let pages: Vec<pdf::OutPage> = serde_json::from_str(pages).map_err(|e| err(e.to_string()))?;
    PDF.with(|p| p.borrow().export(&pages)).map_err(err)
}
/// Draw items and height of an added text box.
#[wasm_bindgen]
pub fn pdf_text_box(o: &str) -> R<String> {
    let o: pdf::Ov = serde_json::from_str(o).map_err(|e| err(e.to_string()))?;
    let (items, h) = pdf::overlay_text(&o).unwrap_or_default();
    Ok(format!("{{\"h\":{h},\"items\":{}}}", layout::items_json(&items)))
}
