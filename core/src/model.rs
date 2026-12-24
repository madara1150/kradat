//! Document model. Formatting is stored exactly as set (Option = "not set here"), so saving
//! writes only direct formatting and styles keep working in Word.
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

pub type S = Rc<str>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RPr {
    pub style: Option<S>,
    pub font: Option<S>,
    /// Word keeps a separate font, size, bold and italic for Thai ("complex script") text.
    pub font_cs: Option<S>,
    pub size: Option<f32>,
    pub size_cs: Option<f32>,
    pub b: Option<bool>,
    pub b_cs: Option<bool>,
    pub i: Option<bool>,
    pub i_cs: Option<bool>,
    pub u: Option<bool>,
    pub strike: Option<bool>,
    pub color: Option<S>,
    pub hl: Option<S>,
    pub va: Option<i8>,
    pub hidden: Option<bool>,
    /// Underline other than a plain one, such as "double" or "wave", and its colour.
    pub ul: Option<S>,
    pub uc: Option<S>,
    pub dstrike: Option<bool>,
    /// 0 none, 1 all capitals, 2 small capitals
    pub caps: Option<u8>,
    /// Extra space between letters, in points.
    pub sp: Option<f32>,
    /// Elements this program does not edit: (tag, xml)
    pub extra: Rc<Vec<(String, String)>>,
}

impl RPr {
    /// `self` on top of `base`.
    pub fn over(&self, base: &RPr) -> RPr {
        macro_rules! o { ($($f:ident),*) => { RPr { $($f: self.$f.clone().or_else(|| base.$f.clone()),)* extra: self.extra.clone() } } }
        let mut r = o!(style, font, font_cs, size, size_cs, b, b_cs, i, i_cs, u, strike, color, hl, va, hidden, ul, uc, dstrike, caps, sp);
        if self.u.is_some() {
            (r.ul, r.uc) = (self.ul.clone(), self.uc.clone());
        }
        r
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Al {
    Left,
    Center,
    Right,
    Justify,
    Thai,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PPr {
    pub style: Option<S>,
    pub align: Option<Al>,
    pub left: Option<f32>,
    pub right: Option<f32>,
    /// First line indent; negative is hanging.
    pub first: Option<f32>,
    pub before: Option<f32>,
    pub after: Option<f32>,
    /// (value, rule): 0 multiple, 1 exact pt, 2 at least pt
    pub line: Option<(f32, u8)>,
    /// (numId, level); numId 0 switches numbering off
    pub num: Option<(i32, usize)>,
    pub page_break: Option<bool>,
    pub contextual: Option<bool>,
    /// `w:shd` and `w:pBdr` as they are in the file.
    pub shd: Option<S>,
    pub bdr: Option<S>,
    pub mark: RPr,
    pub extra: Rc<Vec<(String, String)>>,
}

impl PPr {
    pub fn over(&self, base: &PPr) -> PPr {
        macro_rules! o { ($($f:ident),*) => { PPr { $($f: self.$f.clone().or_else(|| base.$f.clone()),)* mark: self.mark.over(&base.mark), extra: self.extra.clone() } } }
        o!(style, align, left, right, first, before, after, line, num, page_break, contextual, shd, bdr)
    }
    pub fn has(&self, tag: &str) -> bool {
        self.extra.iter().any(|e| e.0 == tag && !e.1.contains("\"0\"") && !e.1.contains("\"false\""))
    }
    /// Set or remove one of the elements kept as XML.
    pub fn put(&mut self, tag: &str, xml: Option<String>) {
        if xml.is_none() && !self.extra.iter().any(|e| e.0 == tag) {
            return;
        }
        let v = Rc::make_mut(&mut self.extra);
        v.retain(|e| e.0 != tag);
        if let Some(x) = xml {
            v.push((tag.into(), x));
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ObjKind {
    Image { media: usize },
    /// Kept word for word, shown as a small label. Empty label = invisible.
    Raw { label: String },
    PageNumber,
    /// Drawn shape or text box.
    Shape(Rc<Shape>),
    /// Equation in the one-line form it is typed in.
    Math { src: String },
    /// Reference to a footnote or endnote.
    Note { id: i32, end: bool },
    /// The note's own number at the start of its text.
    NoteMark,
}

#[derive(Clone, Debug, Default)]
pub struct Shape {
    /// Name of the outline in DrawingML, such as "rect" or "rightArrow".
    pub geo: String,
    pub flip: (bool, bool),
    pub fill: Option<S>,
    /// colour, width, 0 solid / 1 dots / 2 dashes, arrow heads at the start and end
    pub line: Option<(S, f32, u8, bool, bool)>,
    pub paras: Vec<Rc<Para>>,
    /// left, top, right, bottom
    pub inset: [f32; 4],
    /// 0 top, 1 middle, 2 bottom
    pub valign: u8,
    /// Colour of text that sets none.
    pub ink: Option<S>,
}

impl PartialEq for Shape {
    fn eq(&self, o: &Shape) -> bool {
        std::ptr::eq(self, o)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wrap {
    Square,
    TopBottom,
    Front,
    Behind,
}

/// Place of an object that is not in the text line.
#[derive(Clone, Debug, PartialEq)]
pub struct Anchor {
    pub wrap: Wrap,
    /// (measured from, how): from "column", "margin", "page"...; how is an offset or a name such as "center"
    pub h: (S, Place),
    pub v: (S, Place),
    /// Distance to the text: top, bottom, left, right
    pub dist: [f32; 4],
}

#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    At(f32),
    Align(S),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Obj {
    pub kind: ObjKind,
    pub xml: String,
    pub w: f32,
    pub h: f32,
    /// Degrees clockwise.
    pub rot: f32,
    pub pos: Option<Rc<Anchor>>,
}

impl Obj {
    pub fn raw(label: &str, xml: String) -> Obj {
        let n = label.chars().filter(|c| !crate::thai::is_mark(*c)).count() as f32;
        let (w, h) = if label.is_empty() { (0.0, 0.0) } else { (n * 6.0 + 14.0, 14.0) };
        Obj { kind: ObjKind::Raw { label: label.into() }, xml, w, h, rot: 0.0, pos: None }
    }
    /// Something the user can select, move and size.
    pub fn solid(&self) -> bool {
        matches!(self.kind, ObjKind::Image { .. } | ObjKind::Shape(_) | ObjKind::Math { .. })
    }
}

/// Text uses '\t' tab, '\n' line break, U+000C page break, U+000B column break, U+FFFC one object.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub text: String,
    pub pr: RPr,
    pub obj: Option<Rc<Obj>>,
    /// Opening tags of wrappers around the run (hyperlink, tracked insertion).
    pub wrap: Vec<S>,
}

impl Run {
    pub fn len(&self) -> usize {
        self.text.chars().count()
    }
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }
}

#[derive(Clone, Debug, Default)]
pub struct Para {
    /// Changes on every edit; layout is cached under it.
    pub ver: u64,
    pub pr: PPr,
    pub runs: Vec<Run>,
}

#[derive(Clone, Debug)]
pub struct Cell {
    pub paras: Vec<CellItem>,
    pub span: usize,
    /// 0 none, 1 start of a vertical merge, 2 continues it
    pub vmerge: u8,
    pub fill: Option<S>,
    pub pr_xml: Vec<(String, String)>,
    /// top, left, bottom, right: 0 as the table, 1 no line, 2 line
    pub bd: [u8; 4],
}

#[derive(Clone, Debug)]
pub enum CellItem {
    P(Rc<Para>),
    Raw(Rc<(String, String)>),
}

#[derive(Clone, Debug)]
pub struct Row {
    pub cells: Vec<Cell>,
    pub pr_xml: String,
    pub min_h: f32,
}

#[derive(Clone, Debug)]
pub struct Table {
    pub ver: u64,
    pub cols: Vec<f32>,
    pub rows: Vec<Row>,
    pub pr_xml: String,
    pub border: Option<(f32, S)>,
    pub indent: f32,
    pub center: bool,
}

#[derive(Clone, Debug)]
pub enum Block {
    P(Rc<Para>),
    T(Rc<Table>),
    /// xml, label, read-only preview (tables of contents and other content controls)
    Raw(Rc<(String, String, Vec<Block>)>),
}

#[derive(Clone, Debug, Default)]
pub struct Style {
    pub id: String,
    pub name: String,
    pub based: Option<String>,
    pub ppr: PPr,
    pub rpr: RPr,
    pub para: bool,
    pub border: Option<(f32, S)>,
}

#[derive(Clone, Debug)]
pub struct Level {
    pub fmt: String,
    pub text: String,
    pub start: i32,
    pub left: Option<f32>,
    pub first: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    pub w: f32,
    pub color: S,
    pub space: f32,
    /// 0 single, 1 double, 2 dotted, 3 dashed
    pub kind: u8,
}

/// Page and column layout of one section.
#[derive(Clone, Debug, PartialEq)]
pub struct PageSetup {
    pub w: f32,
    pub h: f32,
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
    pub header: f32,
    pub footer: f32,
    /// Column widths with the space after each; empty = one column.
    pub cols: Vec<(f32, f32)>,
    pub col_line: bool,
    /// How the section starts: "nextPage", "continuous", "evenPage", "oddPage"
    pub start: S,
    /// Line numbers: every n lines, first number, 0 restart on each page / 1 in each section / 2 never
    pub lines: Option<(i32, i32, u8)>,
    /// Page border: top, left, bottom, right, whether it is measured from the text, and whether the first page has none.
    pub border: Option<([Option<Edge>; 4], bool, bool)>,
    pub num_start: Option<i32>,
    pub num_fmt: Option<S>,
}

impl PageSetup {
    pub fn room(&self) -> f32 {
        self.w - self.left - self.right
    }
    /// (left edge, width) of every column on the page.
    pub fn columns(&self) -> Vec<(f32, f32)> {
        if self.cols.len() < 2 {
            return vec![(self.left, self.room())];
        }
        let mut x = self.left;
        self.cols
            .iter()
            .map(|(w, gap)| {
                let c = (x, *w);
                x += w + gap;
                c
            })
            .collect()
    }
}

impl Default for PageSetup {
    fn default() -> Self {
        // Thai official letters: 3 cm left, 2 cm right, 2.5 cm top.
        PageSetup { w: 595.3, h: 841.9, top: 70.9, bottom: 56.7, left: 85.05, right: 56.7, header: 35.4, footer: 28.35, cols: vec![], col_line: false, start: "nextPage".into(), lines: None, border: None, num_start: None, num_fmt: None }
    }
}

#[derive(Clone, Debug)]
pub struct Media {
    pub name: String,
    pub bytes: Rc<Vec<u8>>,
}

/// Footnote or endnote.
#[derive(Clone)]
pub struct Note {
    pub id: i32,
    pub end: bool,
    pub blocks: Vec<Block>,
    /// Written here, so the file's own version is replaced.
    pub new: bool,
}

#[derive(Clone)]
pub struct Comment {
    pub id: i32,
    pub author: String,
    pub date: String,
    pub text: String,
    /// As in the file, when it was not changed here.
    pub xml: Option<String>,
}

#[derive(Clone, Default)]
pub struct Doc {
    pub blocks: Vec<Block>,
    pub page: PageSetup,
    pub header: Vec<Block>,
    pub footer: Vec<Block>,
    pub styles: Rc<HashMap<String, Style>>,
    pub style_order: Rc<Vec<String>>,
    pub def_ppr: PPr,
    pub def_rpr: RPr,
    pub nums: Rc<HashMap<i32, Vec<Level>>>,
    pub media: Rc<Vec<Media>>,
    /// The header and footer were written here and replace those of the file.
    pub hf_new: bool,
    /// First page without header and footer.
    pub title_pg: bool,
    /// Addresses of links added here; "@KL0@" in a link tag points at the first.
    pub links: Rc<Vec<String>>,
    pub notes: Rc<Vec<Note>>,
    pub comments: Rc<Vec<Comment>>,
    pub comments_new: bool,
    /// Page colour.
    pub back: Option<S>,
    pub back_new: bool,
    /// Styles changed or added here, saved over those of the file.
    pub styles_new: Rc<std::collections::BTreeSet<String>>,
    /// Lists that start again: (id, id of the list they copy, first number)
    pub num_new: Rc<Vec<(i32, i32, i32)>>,
    /// Record changes, under this name.
    pub track: bool,
    pub track_was: bool,
    pub author: String,
    /// Shown but not saved: paragraph marks; changes as they will be when accepted.
    pub marks: bool,
    pub final_view: bool,
    /// The last section; `page` is what it says.
    pub sect: Rc<crate::xml::El>,
    pub root_attrs: Rc<Vec<(String, String)>>,
    /// Every part of the opened file, so untouched parts are saved as they were.
    pub parts: Rc<BTreeMap<String, Rc<Vec<u8>>>>,
}

thread_local!(static VER: std::cell::Cell<u64> = const { std::cell::Cell::new(1) });
pub fn next_ver() -> u64 {
    VER.with(|v| {
        v.set(v.get() + 1);
        v.get()
    })
}

impl Para {
    pub fn new(pr: PPr, runs: Vec<Run>) -> Para {
        Para { ver: next_ver(), pr, runs }
    }
    pub fn len(&self) -> usize {
        self.runs.iter().map(|r| r.len()).sum()
    }
    pub fn is_empty(&self) -> bool {
        self.runs.iter().all(|r| r.is_empty())
    }
    pub fn text(&self) -> String {
        self.runs.iter().map(|r| r.text.as_str()).collect()
    }
    /// Make `at` a run boundary; returns the index of the run that starts there.
    pub fn split_at(&mut self, at: usize) -> usize {
        let mut pos = 0;
        for i in 0..self.runs.len() {
            let n = self.runs[i].len();
            if at <= pos {
                return i;
            }
            if at < pos + n {
                let b = self.runs[i].text.char_indices().nth(at - pos).unwrap().0;
                let mut tail = self.runs[i].clone();
                tail.text = self.runs[i].text[b..].to_string();
                self.runs[i].text.truncate(b);
                self.runs.insert(i + 1, tail);
                return i + 1;
            }
            pos += n;
        }
        self.runs.len()
    }
    pub fn tidy(&mut self) {
        self.runs.retain(|r| !r.text.is_empty());
        let mut out: Vec<Run> = Vec::with_capacity(self.runs.len());
        for r in self.runs.drain(..) {
            match out.last_mut() {
                Some(p) if p.obj.is_none() && r.obj.is_none() && p.pr == r.pr && p.wrap == r.wrap => p.text += &r.text,
                _ => out.push(r),
            }
        }
        self.runs = out;
        self.ver = next_ver();
    }
    /// Formatting that typed text gets at a position: that of the character before it.
    pub fn pr_at(&self, at: usize) -> RPr {
        let mut pos = 0;
        for r in &self.runs {
            pos += r.len();
            if at <= pos && r.obj.is_none() && (at > pos - r.len() || pos - r.len() == 0) {
                return r.pr.clone();
            }
        }
        self.runs.iter().rev().find(|r| r.obj.is_none()).map(|r| r.pr.clone()).unwrap_or_else(|| self.pr.mark.plain())
    }
}

/// Notes of a tracked change on a paragraph mark. They never belong to text.
const CHANGES: [&str; 5] = ["w:ins", "w:del", "w:moveFrom", "w:moveTo", "w:rPrChange"];

impl RPr {
    /// The look alone, for text that takes it over from a paragraph mark.
    pub fn plain(&self) -> RPr {
        let mut r = self.clone();
        if r.extra.iter().any(|e| CHANGES.contains(&e.0.as_str())) {
            Rc::make_mut(&mut r.extra).retain(|e| !CHANGES.contains(&e.0.as_str()));
        }
        r
    }
    /// Mark a paragraph mark as inserted or deleted, instead of what it was.
    pub fn set_change(&mut self, name: &str, tag: &str) {
        *self = self.plain();
        Rc::make_mut(&mut self.extra).push((name.into(), tag.replace('>', "/>")));
    }
    pub fn changes(&self) -> impl Iterator<Item = &(String, String)> {
        self.extra.iter().filter(|e| CHANGES.contains(&e.0.as_str()))
    }
}

impl Doc {
    pub fn style_chain(&self, id: Option<&str>) -> (PPr, RPr) {
        let (mut p, mut r) = (PPr::default(), RPr::default());
        let mut cur = id.map(|s| s.to_string());
        let mut depth = 0;
        while let Some(s) = cur.and_then(|c| self.styles.get(&c)) {
            p = p.over(&s.ppr);
            r = r.over(&s.rpr);
            cur = s.based.clone();
            depth += 1;
            if depth > 20 {
                break;
            }
        }
        (p, r)
    }
    pub fn default_style(&self) -> Option<&str> {
        ["Normal", "a"].into_iter().find(|s| self.styles.contains_key(*s))
    }
    pub fn resolve_p(&self, p: &PPr) -> (PPr, RPr) {
        let (sp, sr) = self.style_chain(p.style.as_deref().or(self.default_style()));
        let mut out = p.over(&sp);
        // Indents come from the list level unless the paragraph sets its own.
        if let Some((id, lv)) = out.num {
            if let Some(l) = self.nums.get(&id).and_then(|l| l.get(lv)) {
                out.left = p.left.or(l.left).or(out.left);
                out.first = p.first.or(l.first).or(out.first);
            }
        }
        (out.over(&self.def_ppr), sr.over(&self.def_rpr))
    }
    pub fn resolve_r(&self, r: &RPr, base: &RPr) -> RPr {
        match &r.style {
            Some(s) => r.over(&self.style_chain(Some(s)).1.over(base)),
            None => r.over(base),
        }
    }
}
