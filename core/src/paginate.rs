//! Turns a document into pages of positioned lines and decorations.
use crate::docx::{edges, list_label, number, read_sect, WATERMARK};
use crate::layout::{self, draw_line, Align, Band, Item, Look, ObjBox, ParaIn, ParaLayout};
use crate::model::*;
use crate::{art, fonts, thai, xml};
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone)]
pub struct PLine {
    pub page: usize,
    pub x: f32,
    pub y: f32,
    pub para: usize,
    pub li: usize,
    pub lay: Rc<ParaLayout>,
    /// Horizontal extent of the column or cell, for hit testing.
    pub cx: (f32, f32),
}

/// Where a picture, shape or equation ended up. `c` is its character in the paragraph.
#[derive(Clone, Debug)]
pub struct Spot {
    pub page: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub id: usize,
    pub para: usize,
    pub c: usize,
    /// 0 in the line, 1 over the text or beside it, 2 behind it
    pub layer: u8,
}

type Art = Option<Rc<Vec<Item>>>;

#[derive(Default)]
pub struct Pages {
    pub lines: Vec<PLine>,
    /// First line of each paragraph; one extra entry at the end.
    pub start: Vec<usize>,
    pub under: Vec<Vec<Item>>,
    pub over: Vec<Vec<Item>>,
    pub on_page: Vec<Vec<usize>>,
    /// Objects referenced by Item::Obj ids, with what to draw for those that are not pictures.
    pub objs: Vec<Rc<Obj>>,
    pub art: Vec<Art>,
    pub spots: Vec<Spot>,
    /// Section shown on each page, its size, and its page number as printed.
    pub sec: Vec<usize>,
    pub geo: Vec<(f32, f32)>,
    pub nums: Vec<String>,
    /// Footnote text on the pages: page, top, bottom, index of the note
    pub notes: Vec<(usize, f32, f32, usize)>,
    pub marks: bool,
}

pub type Cache = HashMap<(u64, u32), (Rc<ParaLayout>, Vec<(Rc<Obj>, Art)>)>;

const PAD: f32 = 5.4;

pub fn look(r: &RPr, c: char) -> Look {
    let cs = thai::is_thai(c);
    let pick = |a: &Option<S>, b: &Option<S>| a.clone().or(b.clone());
    let fam = if cs { pick(&r.font_cs, &r.font) } else { r.font.clone() }.unwrap_or_else(|| "Times New Roman".into());
    let (b, i) = if cs { (r.b_cs.or(r.b), r.i_cs.or(r.i)) } else { (r.b, r.i) };
    let size = if cs { r.size_cs.or(r.size) } else { r.size }.unwrap_or(10.0);
    Look {
        font: fonts::resolve(&fam, b.unwrap_or(false), i.unwrap_or(false)),
        size,
        color: r.color.as_deref().filter(|c| *c != "auto").unwrap_or("000000").to_string(),
        hl: r.hl.as_deref().filter(|h| *h != "none").map(|h| h.to_string()),
        u: r.u.unwrap_or(false),
        strike: r.strike.unwrap_or(false),
        va: r.va.unwrap_or(0),
        ul: r.ul.as_deref().map_or(0, |u| match u {
            "double" => 1,
            "thick" => 2,
            u if u.contains("ave") => 5,
            u if u.contains("otted") => 3,
            u if u.contains("ash") => 4,
            _ => 0,
        }),
        uc: r.uc.as_ref().map(|c| c.to_string()),
        dstrike: r.dstrike.unwrap_or(false),
        sp: r.sp.unwrap_or(0.0),
    }
}

fn align(a: Option<Al>) -> Align {
    match a {
        Some(Al::Center) => Align::Center,
        Some(Al::Right) => Align::Right,
        Some(Al::Justify) => Align::Justify,
        Some(Al::Thai) => Align::Thai,
        _ => Align::Left,
    }
}

/// Tab stops set on the paragraph: (position, 0 left / 1 centre / 2 right, dotted leader)
pub fn tab_stops(p: &PPr) -> Vec<(f32, u8, bool)> {
    let Some(e) = p.extra.iter().find(|e| e.0 == "w:tabs").and_then(|e| xml::parse(e.1.as_bytes()).ok()) else { return vec![] };
    let mut v: Vec<(f32, u8, bool)> = e
        .els()
        .filter_map(|t| {
            let kind = match t.attr("w:val")? {
                "clear" | "bar" => return None,
                "center" => 1,
                "right" | "end" | "decimal" => 2,
                _ => 0,
            };
            Some((t.attr("w:pos")?.parse::<f32>().ok()? / 20.0, kind, t.attr("w:leader").is_some_and(|l| l != "none")))
        })
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}

/// Every section's page setup and the block after its last one.
pub fn sections(doc: &Doc) -> Vec<(PageSetup, usize)> {
    let mut v = vec![];
    for (i, b) in doc.blocks.iter().enumerate() {
        if let Block::P(p) = b {
            if let Some(s) = p.pr.extra.iter().find(|e| e.0 == "w:sectPr") {
                v.push((read_sect(&xml::parse(s.1.as_bytes()).unwrap_or_default()), i + 1));
            }
        }
    }
    v.push((doc.page.clone(), doc.blocks.len()));
    v
}

/// 1 inserted, 2 deleted, and by whom, from the wrappers of a run.
pub fn change(r: &Run) -> Option<(u8, String)> {
    let w = r.wrap.iter().rev().find(|w| ["<w:ins ", "<w:del ", "<w:moveTo ", "<w:moveFrom "].iter().any(|t| w.starts_with(t)))?;
    let who = w.split("w:author=\"").nth(1).and_then(|s| s.split('"').next()).unwrap_or("").to_string();
    Some((if w.starts_with("<w:ins") || w.starts_with("<w:moveTo ") { 1 } else { 2 }, who))
}

const AUTHORS: [&str; 6] = ["B3261E", "1F5FBF", "1E7A4F", "8E44AD", "B45309", "0E7490"];
pub fn author_color(name: &str) -> &'static str {
    AUTHORS[name.bytes().fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize)) % AUTHORS.len()]
}

fn edge_line(x0: f32, y0: f32, x1: f32, y1: f32, e: &Edge, out: &mut Vec<Item>) {
    let color = e.color.to_string();
    match e.kind {
        1 => {
            let (dx, dy) = if x0 == x1 { (e.w, 0.0) } else { (0.0, e.w) };
            for k in [-1.0, 1.0] {
                out.push(Item::Line { x0: x0 + dx * k, y0: y0 + dy * k, x1: x1 + dx * k, y1: y1 + dy * k, w: e.w, color: color.clone() });
            }
        }
        0 => out.push(Item::Line { x0, y0, x1, y1, w: e.w, color }),
        k => out.push(Item::Path { d: vec![('M', [x0, y0, 0.0, 0.0, 0.0, 0.0]), ('L', [x1, y1, 0.0, 0.0, 0.0, 0.0])], fill: None, stroke: Some((color, e.w, k - 1)) }),
    }
}

struct Laid {
    lay: Rc<ParaLayout>,
    pp: PPr,
    label: Option<(String, Look, f32)>,
}

struct Head {
    pp: PPr,
    base: RPr,
    label: Option<(String, Look, f32)>,
    first: f32,
}

/// Enough to take back everything laid out after a point.
struct Mark {
    lines: usize,
    under: Vec<usize>,
    over: Vec<usize>,
    objs: usize,
    spots: usize,
    sec: usize,
    foot: Vec<Vec<usize>>,
    foot_h: Vec<f32>,
    counters: HashMap<i32, Vec<i32>>,
    floats: usize,
    at: (usize, f32, usize, f32, f32, i32),
}

struct Pager<'a> {
    doc: &'a Doc,
    cache: &'a mut Cache,
    fresh: Cache,
    out: Pages,
    counters: HashMap<i32, Vec<i32>>,
    secs: Vec<(PageSetup, usize)>,
    sec: usize,
    page: usize,
    y: f32,
    /// Current column and its left edge and width.
    col: usize,
    cols: Vec<(f32, f32)>,
    x0: f32,
    width: f32,
    /// Where the columns start on this page, and the lowest point reached in those already filled.
    top: f32,
    low: f32,
    /// Columns end here while they are being balanced.
    limit: f32,
    spilled: bool,
    foot: Vec<Vec<usize>>,
    foot_h: Vec<f32>,
    note_no: HashMap<(i32, bool), String>,
    note_size: HashMap<usize, f32>,
    /// Areas that text keeps out of: page, x0, y0, x1, y1
    floats: Vec<(usize, f32, f32, f32, f32)>,
    line_no: i32,
    page_text: Option<String>,
    note_label: String,
    /// In cells and boxes, objects with a place of their own stay in the line.
    boxed: bool,
    ink: Option<S>,
}

impl Pager<'_> {
    fn ps(&self) -> &PageSetup {
        &self.secs[self.sec].0
    }
    fn set_col(&mut self, i: usize) {
        self.col = i;
        (self.x0, self.width) = self.cols[i];
        self.y = self.top;
    }
    fn new_page(&mut self) {
        self.rule();
        self.page += 1;
        self.grow();
        self.top = self.ps().top;
        self.low = self.top;
        self.set_col(0);
        // A height tried for one page's columns must not follow the text onto the next.
        self.limit = f32::MAX;
        self.spilled = true;
        if self.ps().lines.is_some_and(|l| l.2 == 0) {
            self.line_no = 0;
        }
    }
    /// Next column, or the next page after the last one.
    fn next_frame(&mut self) {
        if self.col + 1 < self.cols.len() {
            self.low = self.low.max(self.y);
            self.set_col(self.col + 1);
        } else {
            self.new_page();
        }
    }
    /// Lines between the columns filled so far.
    fn rule(&mut self) {
        if !self.ps().col_line || self.cols.len() < 2 {
            return;
        }
        let end = self.low.max(self.y);
        if end > self.top + 1.0 {
            for i in 1..self.cols.len() {
                let x = (self.cols[i - 1].0 + self.cols[i - 1].1 + self.cols[i].0) / 2.0;
                self.out.under[self.page].push(Item::Line { x0: x, y0: self.top, x1: x, y1: end, w: 0.5, color: "000000".into() });
            }
        }
    }
    fn grow(&mut self) {
        while self.out.under.len() <= self.page {
            self.out.under.push(vec![]);
            self.out.over.push(vec![]);
            self.out.sec.push(self.sec);
            self.foot.push(vec![]);
            self.foot_h.push(0.0);
        }
    }
    fn bottom(&self) -> f32 {
        (self.ps().h - self.ps().bottom - self.foot_h[self.page]).min(self.limit)
    }
    /// At the top of a page's text, where moving on would not give more room.
    fn at_top(&self) -> bool {
        self.y <= self.top + 0.01 && self.top <= self.ps().top + 0.01 && self.limit == f32::MAX
    }

    fn mark(&self) -> Mark {
        Mark {
            lines: self.out.lines.len(),
            under: self.out.under.iter().map(|v| v.len()).collect(),
            over: self.out.over.iter().map(|v| v.len()).collect(),
            objs: self.out.objs.len(),
            spots: self.out.spots.len(),
            sec: self.out.sec.len(),
            foot: self.foot.clone(),
            foot_h: self.foot_h.clone(),
            counters: self.counters.clone(),
            floats: self.floats.len(),
            at: (self.page, self.y, self.col, self.top, self.low, self.line_no),
        }
    }
    fn back(&mut self, m: &Mark) {
        self.out.lines.truncate(m.lines);
        self.out.under.truncate(m.under.len());
        self.out.over.truncate(m.over.len());
        self.out.under.iter_mut().zip(&m.under).for_each(|(v, n)| v.truncate(*n));
        self.out.over.iter_mut().zip(&m.over).for_each(|(v, n)| v.truncate(*n));
        self.out.objs.truncate(m.objs);
        self.out.art.truncate(m.objs);
        self.out.spots.truncate(m.spots);
        self.out.sec.truncate(m.sec);
        self.foot = m.foot.clone();
        self.foot_h = m.foot_h.clone();
        self.counters = m.counters.clone();
        self.floats.truncate(m.floats);
        let (page, y, col, top, low, no) = m.at;
        (self.page, self.top, self.low, self.line_no) = (page, top, low, no);
        self.set_col(col);
        self.y = y;
    }

    /// Height of read-only blocks in a column of the given width.
    fn measure(&mut self, blocks: &[Block], width: f32) -> f32 {
        let m = self.mark();
        let was = (self.x0, self.width);
        (self.x0, self.width, self.y) = (0.0, width, 0.0);
        self.blocks(blocks, &mut None, false);
        let h = self.y;
        self.back(&m);
        (self.x0, self.width) = was;
        h
    }

    fn head(&mut self, p: &Para) -> Head {
        let (pp, base) = self.doc.resolve_p(&p.pr);
        let mut label = None;
        let left = pp.left.unwrap_or(0.0);
        let mut first = pp.first.unwrap_or(0.0);
        if let Some((id, lv)) = pp.num.filter(|n| n.0 != 0) {
            if let Some(levels) = self.doc.nums.get(&id) {
                let c = self.counters.entry(id).or_insert_with(|| levels.iter().map(|l| l.start - 1).collect());
                if lv < c.len() {
                    c[lv] += 1;
                    for k in lv + 1..c.len() {
                        c[k] = levels[k].start - 1;
                    }
                    let cur: Vec<i32> = c.iter().enumerate().map(|(i, v)| if i < lv { (*v).max(levels[i].start) } else { *v }).collect();
                    let s = list_label(levels, lv, &cur);
                    if !s.is_empty() {
                        let mark = self.doc.resolve_r(&p.runs.first().map(|r| r.pr.clone()).unwrap_or_else(|| p.pr.mark.clone()), &base);
                        let lk = Look { u: false, hl: None, ..look(&mark, s.chars().next().unwrap()) };
                        let (items, _) = layout::text_box(&s, &lk, 1e5, Align::Left);
                        let w = items.iter().map(|i| if let Item::Text { x, w, .. } = i { x + w } else { 0.0 }).fold(0.0, f32::max);
                        label = Some((s, lk, left + first));
                        first = if first < 0.0 { (first + w + 4.0).max(0.0) } else { first + w + 6.0 };
                    }
                }
            }
        }
        Head { pp, base, label, first }
    }

    fn para(&mut self, p: &Para, width: f32) -> Laid {
        let h = self.head(p);
        let lay = self.lay(p, &h, width, vec![]);
        Laid { lay, pp: h.pp, label: h.label }
    }

    fn lay(&mut self, p: &Para, h: &Head, width: f32, bands: Vec<Band>) -> Rc<ParaLayout> {
        let key = (p.ver, (width * 20.0).round() as u32 ^ ((h.first * 20.0) as i32 as u32) << 16 ^ (self.boxed as u32) << 31);
        let live = !bands.is_empty() || self.ink.is_some() || p.runs.iter().any(|r| r.obj.as_ref().is_some_and(|o| matches!(o.kind, ObjKind::PageNumber | ObjKind::Note { .. } | ObjKind::NoteMark)));
        let hit = if live { None } else { self.fresh.get(&key).cloned().or_else(|| self.cache.remove(&key)) };
        let (lay, objs) = hit.unwrap_or_else(|| self.build(p, h, width, bands));
        // Object ids are positions in this pass's table; rebuild them for cached layouts.
        let lay = if objs.is_empty() {
            lay
        } else {
            let mut l = (*lay).clone();
            for (b, o) in l.objs.iter_mut().zip(&objs) {
                b.1.id = self.out.objs.len();
                self.out.objs.push(o.0.clone());
                self.out.art.push(o.1.clone());
            }
            Rc::new(l)
        };
        if !live {
            self.fresh.insert(key, (lay.clone(), objs));
        }
        lay
    }

    /// Items of a shape from its top left corner.
    fn shape(&mut self, o: &Obj, s: &Shape) -> Rc<Vec<Item>> {
        let mut v = vec![];
        let d = art::outline(&s.geo, o.w, o.h, s.flip);
        if art::is_line(&s.geo) {
            let (a, b) = ((d[0].1[0], d[0].1[1]), (d[1].1[0], d[1].1[1]));
            let (c, w, dash, h1, h2) = s.line.clone().unwrap_or(("000000".into(), 0.75, 0, false, false));
            v.push(Item::Path { d, fill: None, stroke: Some((c.to_string(), w, dash)) });
            for (on, p, q) in [(h1, b, a), (h2, a, b)] {
                if on {
                    v.push(Item::Path { d: art::arrow_head(p, q, w), fill: Some(c.to_string()), stroke: None });
                }
            }
            return Rc::new(v);
        }
        if s.fill.is_some() || s.line.is_some() {
            v.push(Item::Path { d, fill: s.fill.as_ref().map(|f| f.to_string()), stroke: s.line.as_ref().map(|l| (l.0.to_string(), l.1, l.2)) });
        }
        let was = (std::mem::replace(&mut self.boxed, true), std::mem::replace(&mut self.ink, s.ink.clone()));
        let width = (o.w - s.inset[0] - s.inset[2]).max(12.0);
        let (mut y, mut text) = (0.0, vec![]);
        for p in &s.paras {
            let l = self.para(p, width);
            y += l.pp.before.unwrap_or(0.0);
            for i in 0..l.lay.lines.len() {
                draw_line(&l.lay, i, s.inset[0], y, &mut text);
                y += l.lay.lines[i].h;
            }
            y += l.pp.after.unwrap_or(0.0);
        }
        (self.boxed, self.ink) = was;
        let room = o.h - s.inset[1] - s.inset[3] - y;
        let dy = s.inset[1] + [0.0, room / 2.0, room][s.valign as usize % 3].max(0.0);
        for mut i in text {
            i.shift(0.0, dy);
            // Objects inside a box are found by the page only when they stand in the text itself.
            if !matches!(i, Item::Obj { .. }) {
                v.push(i);
            }
        }
        Rc::new(v)
    }

    fn build(&mut self, p: &Para, h: &Head, width: f32, bands: Vec<Band>) -> (Rc<ParaLayout>, Vec<(Rc<Obj>, Art)>) {
        let (pp, base) = (&h.pp, &h.base);
        let mut chars = Vec::new();
        let mut look_of = Vec::new();
        let mut looks: Vec<Look> = Vec::new();
        let (mut boxes, mut objs) = (vec![], vec![]);
        fn add(looks: &mut Vec<Look>, l: Look) -> usize {
            looks.iter().position(|x| *x == l).unwrap_or_else(|| {
                looks.push(l);
                looks.len() - 1
            })
        }
        for r in &p.runs {
            let mut rp = self.doc.resolve_r(&r.pr, base);
            if rp.color.is_none() {
                rp.color = self.ink.clone();
            }
            let ch = change(r);
            let gone = matches!(ch, Some((2, _))) && self.doc.final_view || rp.hidden == Some(true) && !self.doc.marks;
            if let (Some((k, who)), false) = (&ch, self.doc.final_view) {
                rp.color = Some(author_color(who).into());
                if *k == 1 { rp.u = Some(true) } else { rp.strike = Some(true) }
            }
            if let Some(o) = &r.obj {
                let lk = add(&mut looks, look(&rp, '1'));
                if matches!(o.kind, ObjKind::PageNumber | ObjKind::NoteMark) {
                    let n = if o.kind == ObjKind::NoteMark {
                        self.note_label.clone()
                    } else if o.xml.contains("NUMPAGES") {
                        self.out.under.len().to_string()
                    } else {
                        self.page_text.clone().unwrap_or_else(|| "1".into())
                    };
                    let n = if o.xml.contains("THAI") { thai::to_thai_digits(&n) } else { n };
                    for c in n.chars() {
                        chars.push(c);
                        look_of.push(add(&mut looks, look(&rp, c)));
                    }
                    continue;
                }
                let mut b = ObjBox { id: 0, w: o.w, h: o.h, drop: 0.0 };
                let mut art: Art = None;
                match &o.kind {
                    _ if gone || o.pos.is_some() && !self.boxed => (b.w, b.h) = (0.0, 0.0),
                    ObjKind::Shape(s) => art = Some(self.shape(o, s)),
                    ObjKind::Math { src } => {
                        let l = &looks[lk];
                        let (w, h, a, items) = art::math(src, l.size * if l.size >= 14.0 { 0.75 } else { 1.0 }, &l.color);
                        (b.w, b.h, b.drop) = (w, h, h - a);
                        art = Some(Rc::new(items));
                    }
                    ObjKind::Note { id, end } => {
                        let n = self.note_no.get(&(*id, *end)).cloned().unwrap_or_else(|| "*".into());
                        let l = Look { va: 1, u: false, ..look(&rp, n.chars().next().unwrap_or('1')) };
                        let (mut items, _) = layout::text_box(&n, &l, 1e5, Align::Left);
                        b.h = l.size * 0.8;
                        let y = items.iter().find_map(|i| if let Item::Text { y, .. } = i { Some(*y) } else { None }).unwrap_or(0.0);
                        items.iter_mut().for_each(|i| i.shift(0.0, b.h - layout::rise(&l) - y));
                        b.w = items.iter().map(|i| if let Item::Text { x, w, .. } = i { x + w } else { 0.0 }).fold(0.0, f32::max) + 0.5;
                        art = Some(Rc::new(items));
                    }
                    _ => {
                        // Pictures wider than the column are shown scaled down.
                        let k = (width / o.w.max(1.0)).min(1.0);
                        (b.w, b.h) = (o.w * k, o.h * k);
                    }
                }
                boxes.push((chars.len(), b));
                objs.push((o.clone(), art));
                chars.push('\u{fffc}');
                look_of.push(lk);
                continue;
            }
            let th = add(&mut looks, look(&rp, 'ก'));
            let la = add(&mut looks, look(&rp, 'a'));
            let sc = if rp.caps == Some(2) { Some(add(&mut looks, { let l = look(&rp, 'a'); Look { size: l.size * 0.8, ..l } })) } else { None };
            let up = matches!(rp.caps, Some(1 | 2));
            for c in r.text.chars() {
                // Text that is not shown keeps its place in the paragraph, without width.
                if gone && c != '\u{c}' {
                    chars.push('\u{1}');
                    look_of.push(la);
                    continue;
                }
                let mut big = c.to_uppercase();
                match (up, big.next(), big.next()) {
                    (true, Some(u), None) if u != c => {
                        chars.push(u);
                        look_of.push(sc.unwrap_or(la));
                    }
                    _ => {
                        chars.push(c);
                        look_of.push(if thai::is_thai(c) { th } else { la });
                    }
                }
            }
        }
        let mark = self.doc.resolve_r(&p.pr.mark, base);
        let e1 = look(&mark, 'ก');
        let e2 = look(&mark, 'a');
        let empty = if e1.size >= e2.size { e1 } else { e2 };
        let left = pp.left.unwrap_or(0.0).clamp(-200.0, (width - 20.0).max(0.0));
        let lay = layout::layout(ParaIn {
            chars,
            look_of,
            looks,
            objs: boxes,
            empty_look: &empty,
            width,
            left,
            right: pp.right.unwrap_or(0.0).clamp(-200.0, (width - left - 20.0).max(0.0)),
            first: h.first,
            align: align(pp.align),
            spacing: pp.line.unwrap_or((1.0, 0)),
            tabs: tab_stops(pp),
            bands,
        });
        (Rc::new(lay), objs)
    }

    fn put_label(&mut self, l: &Laid, x: f32, y: f32) {
        if let Some((s, lk, lx)) = &l.label {
            let (items, _) = layout::text_box(s, lk, 1e5, Align::Left);
            let own = fonts::get(lk.font).asc * lk.size;
            // Beside a picture the first line starts further in, and its label with it.
            let line = &l.lay.lines[0];
            let shift = (line.xs[0] - (l.pp.left.unwrap_or(0.0) + (l.pp.first.unwrap_or(0.0)).max(0.0)) - 60.0).max(0.0);
            for mut i in items {
                i.shift(x + lx + if shift > 0.0 { shift + 60.0 } else { 0.0 }, y + line.asc - own);
                self.out.over[self.page].push(i);
            }
        }
    }

    /// Put the objects that have a place of their own, measured from a paragraph starting at `y`.
    fn place_floats(&mut self, p: &Para, para: Option<usize>, y: f32) {
        let mut c = 0;
        for r in &p.runs {
            let at = c;
            c += r.len();
            let Some((o, a)) = r.obj.as_ref().and_then(|o| Some((o.clone(), o.pos.clone()?))) else { continue };
            if self.doc.final_view && matches!(change(r), Some((2, _))) {
                continue;
            }
            let s = self.ps().clone();
            let spot = |how: &Place, a: f32, room: f32, size: f32| match how {
                Place::At(v) => a + v,
                Place::Align(n) => a + match n.as_ref() {
                    "center" => (room - size) / 2.0,
                    "right" | "bottom" | "outside" => room - size,
                    _ => 0.0,
                },
            };
            let (hx, hw) = match a.h.0.as_ref() {
                "page" => (0.0, s.w),
                "margin" | "insideMargin" | "outsideMargin" => (s.left, s.room()),
                "leftMargin" => (0.0, s.left),
                "rightMargin" => (s.w - s.right, s.right),
                _ => (self.x0, self.width),
            };
            let (vy, vh) = match a.v.0.as_ref() {
                "page" => (0.0, s.h),
                "margin" => (s.top, s.h - s.top - s.bottom),
                "topMargin" => (0.0, s.top),
                "bottomMargin" => (s.h - s.bottom, s.bottom),
                _ => (y, 0.0),
            };
            let x = spot(&a.h.1, hx, hw, o.w).clamp(-o.w * 0.8, s.w - o.w * 0.2);
            let top = match &a.v.1 {
                Place::Align(_) if vh == 0.0 => y,
                how => spot(how, vy, vh, o.h),
            }
            .clamp(-o.h * 0.8, (s.h - o.h).max(0.0));
            let id = self.out.objs.len();
            let art = if let ObjKind::Shape(s) = &o.kind { Some(self.shape(&o, s)) } else { None };
            let id = id.max(self.out.objs.len());
            self.out.objs.push(o.clone());
            self.out.art.push(art);
            let item = Item::Obj { x, y: top, w: o.w, h: o.h, id };
            let behind = a.wrap == Wrap::Behind;
            if behind { self.out.under[self.page].push(item) } else { self.out.over[self.page].push(item) }
            if let Some(para) = para {
                self.out.spots.push(Spot { page: self.page, x, y: top, w: o.w, h: o.h, id, para, c: at, layer: 1 + behind as u8 });
            }
            let (sn, cs) = o.rot.to_radians().sin_cos();
            let (bw, bh) = (o.w * cs.abs() + o.h * sn.abs(), o.w * sn.abs() + o.h * cs.abs());
            let (cx, cy) = (x + o.w / 2.0, top + o.h / 2.0);
            let [dt, db, dl, dr] = a.dist;
            match a.wrap {
                Wrap::Square => self.floats.push((self.page, cx - bw / 2.0 - dl.max(4.0), cy - bh / 2.0 - dt, cx + bw / 2.0 + dr.max(4.0), cy + bh / 2.0 + db)),
                Wrap::TopBottom => self.floats.push((self.page, -1e4, cy - bh / 2.0 - dt, 1e4, cy + bh / 2.0 + db)),
                _ => {}
            }
        }
    }

    fn bands(&self, y: f32) -> Vec<Band> {
        self.floats
            .iter()
            .filter(|f| f.0 == self.page && f.4 > y + 0.5 && f.3 > self.x0 && f.1 < self.x0 + self.width)
            .map(|f| Band { y0: f.2 - y, y1: f.4 - y, x0: f.1 - self.x0, x1: f.3 - self.x0 })
            .collect()
    }

    /// Footnotes referred to in a paragraph: (character, index of the note)
    fn notes_in(&self, p: &Para) -> Vec<(usize, usize)> {
        let (mut c, mut v) = (0, vec![]);
        for r in &p.runs {
            if let Some(ObjKind::Note { id, end: false }) = r.obj.as_ref().map(|o| &o.kind) {
                v.extend(self.doc.notes.iter().position(|n| n.id == *id && !n.end).map(|i| (c, i)));
            }
            c += r.len();
        }
        v
    }

    fn note_height(&mut self, i: usize) -> f32 {
        if let Some(h) = self.note_size.get(&i) {
            return *h;
        }
        let (doc, room) = (self.doc, self.ps().room());
        self.note_label = self.note_no.get(&(doc.notes[i].id, false)).cloned().unwrap_or_default();
        let h = self.measure(&doc.notes[i].blocks, room);
        self.note_size.insert(i, h);
        h
    }

    fn chars_of(lay: &ParaLayout, li: usize) -> (usize, usize) {
        let l = &lay.lines[li];
        let at = |k: usize| lay.cls.get(k).map_or(lay.chars.len(), |c| c.c0);
        (at(l.k0), at(l.k1))
    }

    fn add_notes(&mut self, list: &[usize]) {
        for &i in list {
            if self.foot[self.page].contains(&i) {
                continue;
            }
            let h = self.note_height(i);
            let sep = if self.foot[self.page].is_empty() { NOTE_SEP } else { 0.0 };
            self.foot_h[self.page] += h + sep;
            self.foot[self.page].push(i);
        }
    }

    /// Is this set on the paragraph or on one of its styles?
    fn styled(&self, p: &Para, tag: &str) -> bool {
        if p.pr.extra.iter().any(|e| e.0 == tag) {
            return p.pr.has(tag);
        }
        let mut id = p.pr.style.as_deref().map(|s| s.to_string());
        for _ in 0..10 {
            let Some(s) = id.and_then(|i| self.doc.styles.get(&i)) else { return false };
            if s.ppr.has(tag) {
                return true;
            }
            id = s.based.clone();
        }
        false
    }

    /// Lay a list of blocks. `flat` is the running paragraph number, or None for read-only content.
    fn blocks(&mut self, blocks: &[Block], flat: &mut Option<usize>, flow: bool) {
        let mut prev: Option<(Option<S>, bool, f32, Option<S>)> = None;
        for (bi, b) in blocks.iter().enumerate() {
            match b {
                Block::P(p) => {
                    let h = self.head(p);
                    let mut lay = self.lay(p, &h, self.width, vec![]);
                    let pp = h.pp.clone();
                    if flow && p.pr.extra.iter().any(|e| e.0 == "w:framePr" && e.1.contains("w:dropCap=\"drop\"")) {
                        // A large first letter: the next paragraph runs around it.
                        let hh: f32 = lay.lines.iter().map(|l| l.h).sum();
                        if self.y + hh > self.bottom() && !self.at_top() {
                            self.next_frame();
                        }
                        let w = lay.lines.iter().map(|l| *l.xs.last().unwrap()).fold(0.0, f32::max);
                        let mut y = self.y;
                        for q in 0..lay.lines.len() {
                            if let Some(f) = flat {
                                self.out.lines.push(PLine { page: self.page, x: self.x0, y, para: *f, li: q, lay: lay.clone(), cx: (self.x0, self.x0 + w) });
                            }
                            y += lay.lines[q].h;
                        }
                        self.floats.push((self.page, self.x0 - 1.0, self.y, self.x0 + w + 5.0, y - 2.0));
                        if let Some(f) = flat {
                            *f += 1;
                        }
                        prev = None;
                        continue;
                    }
                    let ctx = pp.contextual.unwrap_or(false);
                    let same = prev.as_ref().is_some_and(|q| q.1 && ctx && q.0 == p.pr.style);
                    if same {
                        self.y -= prev.as_ref().unwrap().2;
                    }
                    let mut before = if same { 0.0 } else { pp.before.unwrap_or(0.0) };
                    if flow && pp.page_break == Some(true) && !(self.at_top() && self.col == 0) {
                        self.new_page();
                    }
                    if flow && self.y <= self.top + 0.01 && (self.page > 0 && self.top <= self.ps().top + 0.01 || self.col > 0) {
                        before = 0.0;
                    }
                    self.y += before;
                    let notes = if flow && flat.is_some() { self.notes_in(p) } else { vec![] };
                    let own: f32 = lay.lines.iter().map(|l| l.h).sum();
                    if flow {
                        let next = match blocks.get(bi + 1) {
                            Some(Block::P(_)) | Some(Block::T(_)) if self.styled(p, "w:keepNext") => 24.0,
                            _ => 0.0,
                        };
                        let keep = next > 0.0 || self.styled(p, "w:keepLines");
                        if keep && self.y + own + next > self.bottom() && !self.at_top() && own < self.ps().h - self.ps().bottom - self.ps().top {
                            self.next_frame();
                        }
                        if p.runs.iter().any(|r| r.obj.as_ref().is_some_and(|o| o.pos.is_some())) {
                            if self.y + lay.lines[0].h > self.bottom() + 0.5 && !self.at_top() {
                                self.next_frame();
                            }
                            self.place_floats(p, *flat, self.y);
                        }
                        let bands = self.bands(self.y);
                        if !bands.is_empty() {
                            lay = self.lay(p, &h, self.width, bands);
                        }
                    } else if p.runs.iter().any(|r| r.obj.as_ref().is_some_and(|o| o.pos.is_some())) {
                        self.place_floats(p, *flat, self.y);
                    }
                    let mut l = Laid { lay, pp, label: h.label.clone() };
                    let changed: Vec<(usize, usize)> = if flat.is_some() && !self.doc.final_view {
                        p.runs.iter().scan(0, |c, r| { let a = *c; *c += r.len(); Some((a, *c, change(r).is_some())) }).filter(|r| r.2).map(|r| (r.0, r.1)).collect()
                    } else {
                        vec![]
                    };
                    let bdr = l.pp.bdr.as_ref().map(|b| edges(b));
                    let fill = l.pp.shd.as_ref().and_then(|s| xml::parse(s.as_bytes()).ok()).and_then(|e| e.attr("w:fill").filter(|f| *f != "auto").map(|s| s.to_string()));
                    let joined = |q: Option<&Block>| matches!(q, Some(Block::P(n)) if self.doc.resolve_p(&n.pr).0.bdr == l.pp.bdr);
                    let (up, down) = (prev.as_ref().is_some_and(|q| q.3 == l.pp.bdr), joined(blocks.get(bi + 1)));
                    let after = l.pp.after.unwrap_or(0.0);

                    // Widths the lines were broken for, each with the height where it ends.
                    let mut widths: Vec<(f32, f32)> = vec![(f32::MAX, self.width)];
                    let mut li = 0;
                    while li < l.lay.lines.len() {
                        let total = l.lay.lines.len();
                        let mut n = total - li;
                        let on = |li: usize, lay: &ParaLayout| -> Vec<usize> {
                            let (a, b) = Self::chars_of(lay, li);
                            notes.iter().filter(|n| n.0 >= a && n.0 < b).map(|n| n.1).collect()
                        };
                        if flow {
                            let (mut yy, mut fit, mut extra) = (self.y, 0, 0.0);
                            for q in li..total {
                                let mut nh = 0.0;
                                if !notes.is_empty() {
                                    for i in on(q, &l.lay) {
                                        nh += self.note_height(i) + if self.foot[self.page].is_empty() && extra + nh == 0.0 { NOTE_SEP } else { 0.0 };
                                    }
                                }
                                if yy + l.lay.lines[q].h > self.bottom() - extra - nh + 0.5 {
                                    break;
                                }
                                yy += l.lay.lines[q].h;
                                extra += nh;
                                fit += 1;
                                if l.lay.lines[q].brk > 0 {
                                    break;
                                }
                            }
                            let forced = fit > 0 && l.lay.lines[li + fit - 1].brk > 0;
                            if fit < n && !forced {
                                // No single line left alone at the foot or the head of a page.
                                if n - fit == 1 && fit > 1 {
                                    fit -= 1;
                                }
                                if fit == 1 && li == 0 && total > 1 && !self.at_top() {
                                    fit = 0;
                                }
                                if fit == 0 && self.at_top() {
                                    fit = 1;
                                }
                            }
                            n = fit;
                        }
                        let (x0, y0) = (self.x0, self.y);
                        for q in li..li + n {
                            if q == 0 {
                                self.put_label(&l, x0, self.y);
                            }
                            let line_h = l.lay.lines[q].h;
                            match flat {
                                Some(f) => {
                                    self.out.lines.push(PLine { page: self.page, x: x0, y: self.y, para: *f, li: q, lay: l.lay.clone(), cx: (x0, x0 + self.width) });
                                    let (a, b) = Self::chars_of(&l.lay, q);
                                    if changed.iter().any(|c| c.0 < b && c.1 > a) {
                                        let x = self.ps().left - 9.0;
                                        self.out.over[self.page].push(Item::Line { x0: x, y0: self.y, x1: x, y1: self.y + line_h, w: 1.0, color: "808080".into() });
                                    }
                                    if let Some((by, start, _)) = self.ps().lines.filter(|_| flow) {
                                        self.line_no += 1;
                                        let v = self.line_no + start - 1;
                                        if v % by == 0 {
                                            let (mut t, _) = layout::text_box(&v.to_string(), &Look { font: fonts::resolve("Arial", false, false), size: 8.0, color: "606060".into(), ..Default::default() }, 1e4, Align::Left);
                                            let w = t.iter().map(|i| if let Item::Text { w, .. } = i { *w } else { 0.0 }).sum::<f32>();
                                            let base = l.lay.lines[q].asc - t.iter().find_map(|i| if let Item::Text { y, .. } = i { Some(*y) } else { None }).unwrap_or(0.0);
                                            t.iter_mut().for_each(|i| i.shift(x0 - 14.0 - w, self.y + base));
                                            self.out.over[self.page].append(&mut t);
                                        }
                                    }
                                }
                                None => {
                                    let (pg, y) = (self.page, self.y);
                                    draw_line(&l.lay, q, x0, y, &mut self.out.over[pg]);
                                }
                            }
                            self.y += line_h;
                            if !notes.is_empty() {
                                let v = on(q, &l.lay);
                                self.add_notes(&v);
                            }
                        }
                        let (start, end) = (li == 0, li + n >= total);
                        if n > 0 && (fill.is_some() || bdr.is_some()) {
                            let (a, z) = (x0 + l.pp.left.unwrap_or(0.0) + l.pp.first.unwrap_or(0.0).min(0.0), x0 + self.width - l.pp.right.unwrap_or(0.0));
                            let gap = |i: usize| bdr.as_ref().and_then(|b| b[i].as_ref()).map_or(0.0, |e| e.space);
                            let (x1, x2) = (a - gap(1), z + gap(3));
                            let y1 = y0 - if start && !up { gap(0) } else { 0.0 };
                            let y2 = self.y + if !end { 0.0 } else if down && bdr.is_some() { after } else { gap(2) };
                            if let Some(f) = &fill {
                                self.out.under[self.page].push(Item::Rect { x: x1, y: y1, w: x2 - x1, h: y2 - y1, color: f.clone() });
                            }
                            if let Some(b) = &bdr {
                                let o = &mut self.out.over[self.page];
                                for (e, on, q) in [(&b[0], start && !up, (x1, y1, x2, y1)), (&b[4], start && up, (x1, y1, x2, y1)), (&b[2], end && !down, (x1, y2, x2, y2)), (&b[1], true, (x1, y1, x1, y2)), (&b[3], true, (x2, y1, x2, y2))] {
                                    if let Some(e) = e.as_ref().filter(|_| on) {
                                        edge_line(q.0, q.1, q.2, q.3, e, o);
                                    }
                                }
                            }
                        }
                        li += n;
                        let brk = if n > 0 && flow { l.lay.lines[li - 1].brk } else { 0 };
                        if li < total || brk > 0 {
                            if brk == 1 { self.new_page() } else { self.next_frame() }
                            if li < total && (self.width - widths.last().unwrap().1).abs() > 0.5 && self.width >= 50.0 {
                                // The next column has another width: break the rest of the lines to fit it.
                                widths.last_mut().unwrap().0 = l.lay.lines[..li].iter().map(|l| l.h).sum();
                                widths.push((f32::MAX, self.width));
                                let base = widths.iter().map(|w| w.1).fold(0.0, f32::max);
                                let mut y = 0.0;
                                let bands = widths.iter().map(|(end, w)| Band { y0: std::mem::replace(&mut y, *end) - 0.4, y1: end - 0.6, x0: *w, x1: base + 1.0 }).filter(|b| b.x0 < base - 0.5).collect();
                                let new = self.lay(p, &h, base, bands);
                                if new.lines.len() > li {
                                    l.lay = new;
                                }
                            }
                        }
                    }
                    self.y += after;
                    prev = Some((p.pr.style.clone(), ctx, after, l.pp.bdr.clone()));
                    if let Some(f) = flat {
                        *f += 1;
                    }
                }
                Block::T(t) => {
                    if flow {
                        // Tables do not run around pictures: start below them.
                        let y = self.bands(self.y).iter().filter(|b| b.y0 < 12.0).map(|b| b.y1).fold(0.0, f32::max);
                        self.y += y;
                    }
                    self.table(t, flat, flow);
                    prev = None;
                }
                Block::Raw(r) => {
                    let mut none = None;
                    self.blocks(&r.2, &mut none, flow);
                    prev = None;
                }
            }
        }
    }

    fn table(&mut self, t: &Table, flat: &mut Option<usize>, flow: bool) {
        let width = self.width;
        let sum: f32 = t.cols.iter().sum();
        let k = if sum > width + 60.0 { width / sum } else { 1.0 };
        let cols: Vec<f32> = t.cols.iter().map(|c| c * k).collect();
        // From the left edge of the column.
        let dx = if t.center { (width - sum * k) / 2.0 } else { t.indent - if t.indent == 0.0 { PAD } else { 0.0 } };

        // Lay every cell first so merged cells can stretch the rows they cover.
        struct CLine {
            dy: f32,
            h: f32,
            para: Option<usize>,
            li: usize,
            laid: usize,
        }
        struct CellBox {
            col: usize,
            x: f32,
            w: f32,
            lines: Vec<CLine>,
            h: f32,
            valign: u8,
        }
        let was = std::mem::replace(&mut self.boxed, true);
        let mut laids: Vec<Laid> = vec![];
        let mut rows: Vec<Vec<CellBox>> = vec![];
        let mut notes: Vec<Vec<usize>> = vec![];
        for r in &t.rows {
            let mut row = vec![];
            let mut col = 0;
            let mut refs = vec![];
            for c in &r.cells {
                let x: f32 = cols.iter().take(col).sum();
                let w: f32 = cols.iter().skip(col).take(c.span).sum();
                let inner = (w - 2.0 * PAD).max(12.0);
                let mut lines = vec![];
                let mut y = 0.0;
                for it in &c.paras {
                    match it {
                        CellItem::P(p) => {
                            let l = self.para(p, inner);
                            if flow && flat.is_some() {
                                refs.extend(self.notes_in(p).iter().map(|n| n.1));
                            }
                            y += l.pp.before.unwrap_or(0.0);
                            for li in 0..l.lay.lines.len() {
                                let h = l.lay.lines[li].h;
                                lines.push(CLine { dy: y, h, para: *flat, li, laid: laids.len() });
                                y += h;
                            }
                            y += l.pp.after.unwrap_or(0.0);
                            laids.push(l);
                            if let Some(f) = flat {
                                *f += 1;
                            }
                        }
                        CellItem::Raw(r) => {
                            let p = Para::new(PPr::default(), vec![Run { text: format!("[{}]", r.1), ..Default::default() }]);
                            let l = self.para(&p, inner);
                            let h = l.lay.lines[0].h;
                            lines.push(CLine { dy: y, h, para: None, li: 0, laid: laids.len() });
                            y += h;
                            laids.push(l);
                        }
                    }
                }
                let va = c.pr_xml.iter().find(|e| e.0 == "w:vAlign").map_or(0, |e| if e.1.contains("center") { 1 } else if e.1.contains("bottom") { 2 } else { 0 });
                row.push(CellBox { col, x: dx + x, w, lines, h: y, valign: va });
                col += c.span;
            }
            rows.push(row);
            notes.push(refs);
        }
        self.boxed = was;
        let mut hs: Vec<f32> = t.rows.iter().zip(&rows).map(|(r, b)| {
            r.cells.iter().zip(b).filter(|(c, _)| c.vmerge == 0).map(|(_, b)| b.h).fold(r.min_h.max(12.0), f32::max)
        }).collect();
        let covers = |ri: usize, col: usize| t.rows.get(ri).is_some_and(|r| r.cells.iter().zip(&rows[ri]).any(|(c, b)| b.col == col && c.vmerge == 2));
        for ri in 0..rows.len() {
            for ci in 0..rows[ri].len() {
                if t.rows[ri].cells[ci].vmerge == 1 {
                    let mut e = ri;
                    while covers(e + 1, rows[ri][ci].col) {
                        e += 1;
                    }
                    let have: f32 = hs[ri..=e].iter().sum();
                    hs[e] += (rows[ri][ci].h - have).max(0.0);
                }
            }
        }

        // One row, or the part of it from `done` on that is `part` high.
        let put = |s: &mut Self, ri: usize, done: f32, part: f32, live: bool| {
            let h = hs[ri];
            let last = done + part >= h - 0.01;
            for (ci, c) in rows[ri].iter().enumerate() {
                let cell = &t.rows[ri].cells[ci];
                let cx = s.x0 + c.x;
                if let Some(f) = &cell.fill {
                    s.out.under[s.page].push(Item::Rect { x: cx, y: s.y, w: c.w, h: part, color: f.to_string() });
                }
                let spare = if cell.vmerge == 0 { (h - c.h).max(0.0) } else { 0.0 };
                let off = [0.0, spare / 2.0, spare][c.valign as usize];
                for l in &c.lines {
                    let dy = l.dy + off;
                    if dy < done - 0.01 || (!last && dy >= done + part - 0.01) {
                        continue;
                    }
                    let (x, y) = (cx + PAD, s.y + dy - done);
                    let laid = &laids[l.laid];
                    if l.li == 0 && laid.label.is_some() {
                        s.put_label(laid, x, y);
                    }
                    match l.para.filter(|_| live) {
                        Some(p) => s.out.lines.push(PLine { page: s.page, x, y, para: p, li: l.li, lay: laid.lay.clone(), cx: (cx, cx + c.w) }),
                        None => draw_line(&laid.lay, l.li, x, y, &mut s.out.over[s.page]),
                    }
                }
                let (bw, bc) = t.border.clone().unwrap_or((0.5, "000000".into()));
                let show = |side: usize| cell.bd[side] == 2 || (cell.bd[side] == 0 && t.border.is_some());
                let (x1, y0, y1) = (cx + c.w, s.y, s.y + part);
                let mut ln = |a: f32, b: f32, c: f32, d: f32| s.out.over[s.page].push(Item::Line { x0: a, y0: b, x1: c, y1: d, w: bw, color: bc.to_string() });
                if show(0) && cell.vmerge != 2 {
                    ln(cx, y0, x1, y0);
                }
                if show(1) {
                    ln(cx, y0, cx, y1);
                }
                if show(2) && !(last && covers(ri + 1, c.col)) {
                    ln(cx, y1, x1, y1);
                }
                if show(3) {
                    ln(x1, y0, x1, y1);
                }
            }
            s.y += part;
            last
        };

        // Rows marked as headings come again at the top of every page.
        let heads = t.rows.iter().take_while(|r| r.pr_xml.contains("<w:tblHeader") && !r.pr_xml.contains("<w:tblHeader w:val=\"0\"")).count();
        let head_h: f32 = hs[..heads].iter().sum();
        let heads = if head_h < (self.ps().h - self.ps().top - self.ps().bottom) / 2.0 && heads < rows.len() { heads } else { 0 };
        for ri in 0..rows.len() {
            let h = hs[ri];
            let nh: f32 = notes[ri].clone().into_iter().map(|i| self.note_height(i)).sum();
            let full = self.ps().h - self.ps().bottom - self.ps().top;
            if flow && self.y + h + nh > self.bottom() + 0.5 && h <= full && !self.at_top() {
                self.next_frame();
                if ri >= heads {
                    (0..heads).for_each(|i| { put(self, i, 0.0, hs[i], false); });
                }
            }
            // A row taller than a page is cut between lines and carried on.
            let mut done = 0.0;
            loop {
                let room = if flow { (self.bottom() - self.y).max(12.0) } else { f32::MAX };
                let mut part = (h - done).min(room);
                if part < h - done {
                    for c in &rows[ri] {
                        for l in &c.lines {
                            if l.dy < done + part - 0.01 && l.dy + l.h > done + part + 0.01 && l.dy > done + 0.01 {
                                part = l.dy - done;
                            }
                        }
                    }
                }
                let last = put(self, ri, done, part, true);
                done += part;
                if last {
                    break;
                }
                self.next_frame();
            }
            self.add_notes(&notes[ri]);
        }
    }

    /// Begin a section after the first.
    fn enter(&mut self, s: usize) {
        self.rule();
        let old = self.sec;
        self.sec = s;
        let ps = self.ps().clone();
        let same = (ps.w - self.secs[old].0.w).abs() < 1.0 && (ps.h - self.secs[old].0.h).abs() < 1.0;
        self.cols = ps.columns();
        self.line_no = if ps.lines.is_some_and(|l| l.2 == 2) { self.line_no } else { 0 };
        if ps.start.as_ref() == "continuous" && same {
            self.top = self.y.max(self.low);
            self.low = self.top;
            self.set_col(0);
            return;
        }
        // The rule of the old section is drawn already.
        let line = std::mem::take(&mut self.secs[s].0.col_line);
        self.new_page();
        let want = match ps.start.as_ref() {
            "evenPage" => Some(1),
            "oddPage" => Some(0),
            _ => None,
        };
        if want.is_some_and(|w| self.page % 2 != w) {
            self.new_page();
        }
        self.secs[s].0.col_line = line;
    }

    /// Fill the columns of a section to the same height, for a section that goes on below it.
    fn balance(&mut self, list: &[Block], flat: &mut Option<usize>) {
        let (m, f0) = (self.mark(), *flat);
        let bottom = self.bottom();
        self.blocks(list, flat, true);
        if self.page != m.at.0 {
            return;
        }
        let n = self.cols.len() as f32;
        let used = self.col as f32 * (bottom - self.top) + self.y - self.top;
        let mut h = (used / n).max(12.0);
        for _ in 0..80 {
            self.back(&m);
            *flat = f0;
            self.limit = self.top + h;
            self.spilled = false;
            self.blocks(list, flat, true);
            self.limit = f32::MAX;
            if !self.spilled {
                return;
            }
            h += 6.0;
        }
    }

    fn watermark(&self, list: &[Block]) -> Option<String> {
        list.iter().find_map(|b| match b {
            Block::P(p) => p.runs.iter().filter_map(|r| r.obj.as_ref()).find(|o| o.xml.contains(WATERMARK)).map(|o| o.xml.clone()),
            Block::Raw(r) => self.watermark(&r.2),
            _ => None,
        })
    }
}

const NOTE_SEP: f32 = 9.0;

/// Words across the page behind the text.
fn draw_mark(x: &str, w: f32, h: f32) -> Option<Item> {
    let e = xml::parse(x.as_bytes()).ok()?;
    let s = e.find("v:shape")?;
    let text = s.find("v:textpath")?.attr("string")?.to_string();
    let st = s.attr("style").unwrap_or("");
    let get = |k: &str| st.split(';').find_map(|p| p.trim().strip_prefix(k)?.strip_prefix(':').map(|v| v.trim().trim_end_matches("pt").to_string())).and_then(|v| v.parse::<f32>().ok());
    let (sw, sh, rot) = (get("width").unwrap_or(400.0), get("height").unwrap_or(120.0), get("rotation").unwrap_or(0.0));
    let color = s.attr("fillcolor").map(|c| if c.starts_with('#') { c.trim_start_matches('#').split(' ').next().unwrap_or("C0C0C0").to_string() } else { "C0C0C0".into() }).unwrap_or("C0C0C0".into());
    let (r, g, b) = crate::pdfgen::rgb(&color);
    let pale = |v: f32| ((v * 0.5 + 0.5) * 255.0) as u8;
    let font = fonts::resolve(s.find("v:textpath").and_then(|t| t.attr("style")).and_then(|s| s.split("font-family:").nth(1)).map(|f| f.trim_matches(['"', '\'', ' ']).split([';', '"']).next().unwrap_or("").to_string()).filter(|f| !f.is_empty()).as_deref().unwrap_or("Laksaman"), false, false);
    let look = |size: f32| Look { font, size, color: format!("{:02X}{:02X}{:02X}", pale(r), pale(g), pale(b)), ..Default::default() };
    let wide = |i: &[Item]| i.iter().map(|i| if let Item::Text { x, w, .. } = i { x + w } else { 0.0 }).fold(0.0, f32::max);
    let one = wide(&layout::text_box(&text, &look(100.0), 1e6, Align::Left).0).max(1.0);
    let size = (sw / one * 100.0).min(sh * 1.1).clamp(8.0, 400.0);
    let (mut items, hh) = layout::text_box(&text, &look(size), 1e6, Align::Left);
    let tw = wide(&items);
    items.iter_mut().for_each(|i| i.shift(-tw / 2.0, -hh / 2.0));
    Some(Item::Group { x: w / 2.0, y: h / 2.0, rot, items })
}

pub fn paginate(doc: &Doc, cache: &mut Cache) -> Pages {
    let mut secs = sections(doc);
    let mut note_no = HashMap::new();
    let mut count = |p: &Para, n: &mut [i32; 2]| {
        for r in &p.runs {
            if let Some(ObjKind::Note { id, end }) = r.obj.as_ref().map(|o| &o.kind) {
                n[*end as usize] += 1;
                let v = n[*end as usize];
                note_no.insert((*id, *end), if *end { number(v, "lowerRoman") } else { v.to_string() });
            }
        }
    };
    let mut n = [0, 0];
    for b in &doc.blocks {
        match b {
            Block::P(p) => count(p, &mut n),
            Block::T(t) => t.rows.iter().flat_map(|r| &r.cells).flat_map(|c| &c.paras).for_each(|i| if let CellItem::P(p) = i { count(p, &mut n) }),
            _ => {}
        }
    }
    let ends: Vec<usize> = (0..doc.notes.len()).filter(|i| doc.notes[*i].end && note_no.contains_key(&(doc.notes[*i].id, true))).collect();
    let cols = secs[0].0.columns();
    let top = secs[0].0.top;
    let mut pg = Pager {
        doc, cache, fresh: Cache::new(), out: Pages::default(), counters: HashMap::new(), secs: vec![], sec: 0, page: 0, y: top, col: 0, x0: cols[0].0, width: cols[0].1, cols, top, low: top, limit: f32::MAX, spilled: false,
        foot: vec![], foot_h: vec![], note_no, note_size: HashMap::new(), floats: vec![], line_no: 0, page_text: None, note_label: String::new(), boxed: false, ink: None,
    };
    std::mem::swap(&mut pg.secs, &mut secs);
    pg.grow();
    // A tall header or footer pushes the text away from it.
    for i in 0..pg.secs.len() {
        let (room, hd, ft) = (pg.secs[i].0.room(), pg.secs[i].0.header, pg.secs[i].0.footer);
        let (a, b) = (pg.measure(&doc.header, room), pg.measure(&doc.footer, room));
        let s = &mut pg.secs[i].0;
        if a > 0.0 && hd + a > s.top && hd + a < s.h / 2.0 {
            s.top = hd + a;
        }
        if b > 0.0 && ft + b > s.bottom && ft + b < s.h / 2.0 {
            s.bottom = ft + b;
        }
    }
    pg.counters.clear();
    pg.top = pg.secs[0].0.top;
    pg.low = pg.top;
    pg.set_col(0);

    let mut flat = Some(0);
    let mut from = 0;
    for s in 0..pg.secs.len() {
        if s > 0 {
            pg.enter(s);
        }
        let to = pg.secs[s].1;
        let list = &doc.blocks[from..to];
        if pg.cols.len() > 1 && pg.secs.get(s + 1).is_some_and(|n| n.0.start.as_ref() == "continuous") {
            pg.balance(list, &mut flat);
        } else {
            pg.blocks(list, &mut flat, true);
        }
        from = to;
    }
    if !ends.is_empty() {
        if pg.y + 30.0 > pg.bottom() {
            pg.next_frame();
        }
        pg.y += 10.0;
        let (x, y) = (pg.x0, pg.y);
        pg.out.over[pg.page].push(Item::Line { x0: x, y0: y, x1: x + pg.width / 3.0, y1: y, w: 0.5, color: "000000".into() });
        pg.y += 6.0;
        for i in ends {
            pg.note_label = pg.note_no[&(doc.notes[i].id, true)].clone();
            let (p0, y0) = (pg.page, pg.y);
            pg.blocks(&doc.notes[i].blocks, &mut None, true);
            let end = if pg.page == p0 { pg.y } else { f32::MAX };
            pg.out.notes.push((p0, y0, end, i));
        }
    }
    pg.rule();

    let count = pg.out.under.len();
    let mark = pg.watermark(&doc.header);
    let mut no = 0;
    for i in 0..count {
        pg.page = i;
        pg.sec = pg.out.sec[i];
        let ps = pg.ps().clone();
        pg.cols = vec![(ps.left, ps.room())];
        pg.top = 0.0;
        pg.set_col(0);
        let first = i == 0 || pg.out.sec[i - 1] != pg.out.sec[i];
        no = if let Some(s) = ps.num_start.filter(|_| first) { s } else { no + 1 };
        let text = number(no, ps.num_fmt.as_deref().unwrap_or("decimal"));
        pg.out.nums.push(text.clone());
        pg.out.geo.push((ps.w, ps.h));
        pg.page_text = Some(text);
        pg.counters.clear();

        // Footnotes stand on the bottom margin.
        let list = std::mem::take(&mut pg.foot[i]);
        if !list.is_empty() {
            pg.y = ps.h - ps.bottom - pg.foot_h[i];
            pg.out.over[i].push(Item::Line { x0: ps.left, y0: pg.y + 4.0, x1: ps.left + ps.room() / 3.0, y1: pg.y + 4.0, w: 0.5, color: "000000".into() });
            pg.y += NOTE_SEP;
            for k in list {
                pg.note_label = pg.note_no.get(&(doc.notes[k].id, false)).cloned().unwrap_or_default();
                let y = pg.y;
                pg.blocks(&doc.notes[k].blocks, &mut None, false);
                pg.out.notes.push((i, y, pg.y, k));
            }
        }
        if !(i == 0 && doc.title_pg) {
            if !doc.header.is_empty() {
                pg.y = ps.header;
                pg.blocks(&doc.header, &mut None, false);
            }
            if !doc.footer.is_empty() {
                // Measure first, then place so the footer ends at its distance from the page edge.
                pg.y = 0.0;
                let (a, b) = (pg.out.over[i].len(), pg.out.under[i].len());
                pg.blocks(&doc.footer, &mut None, false);
                let dy = ps.h - ps.footer - pg.y;
                pg.out.over[i][a..].iter_mut().for_each(|t| t.shift(0.0, dy));
                pg.out.under[i][b..].iter_mut().for_each(|t| t.shift(0.0, dy));
            }
        }
        if let Some((b, text, _)) = ps.border.as_ref().filter(|b| !(b.2 && i == 0)) {
            let g = |k: usize| b[k].as_ref().map_or(0.0, |e| e.space);
            let (x0, y0, x1, y1) = if *text { (ps.left - g(1), ps.top - g(0), ps.w - ps.right + g(3), ps.h - ps.bottom + g(2)) } else { (g(1), g(0), ps.w - g(3), ps.h - g(2)) };
            for (e, q) in [(&b[0], (x0, y0, x1, y0)), (&b[1], (x0, y0, x0, y1)), (&b[2], (x0, y1, x1, y1)), (&b[3], (x1, y0, x1, y1))] {
                if let Some(e) = e {
                    edge_line(q.0, q.1, q.2, q.3, e, &mut pg.out.under[i]);
                }
            }
        }
        if let Some(m) = mark.as_ref().and_then(|m| draw_mark(m, ps.w, ps.h)) {
            pg.out.under[i].insert(0, m);
        }
        if let Some(c) = &doc.back {
            pg.out.under[i].insert(0, Item::Rect { x: 0.0, y: 0.0, w: ps.w, h: ps.h, color: c.to_string() });
        }
    }
    let fresh = pg.fresh;
    let mut out = pg.out;
    *cache = fresh;
    out.marks = doc.marks;
    out.lines.sort_by_key(|l| (l.para, l.li));
    let n = flat.unwrap();
    let mut start = Vec::with_capacity(n + 1);
    let mut i = 0;
    for p in 0..n {
        while i < out.lines.len() && out.lines[i].para < p {
            i += 1;
        }
        start.push(i);
    }
    start.push(out.lines.len());
    out.start = start;
    out.on_page = vec![vec![]; count];
    for (i, l) in out.lines.iter().enumerate() {
        out.on_page[l.page].push(i);
        let line = &l.lay.lines[l.li];
        for (c, b) in &l.lay.objs {
            let k = l.lay.cls.partition_point(|q| q.c0 < *c);
            if k >= line.k0 && k < line.k1 && b.w > 0.0 && out.objs[b.id].solid() {
                let s = Spot { page: l.page, x: l.x + line.xs[k - line.k0], y: l.y + line.asc - b.h + b.drop, w: b.w, h: b.h, id: b.id, para: l.para, c: *c, layer: 0 };
                out.spots.push(s);
            }
        }
    }
    out
}

impl Pages {
    /// Replace a place holder by what the object looks like.
    fn emit(&self, it: Item, out: &mut Vec<Item>) {
        let Item::Obj { x, y, w, h, id } = it else { return out.push(it) };
        let (o, art) = (&self.objs[id], &self.art[id]);
        let mut v = match art {
            Some(a) => a.as_ref().clone(),
            // Field marks, bookmarks and the watermark's holder have nothing to show in the text.
            None if w <= 0.0 || o.xml.contains(WATERMARK) => return,
            None if matches!(o.kind, ObjKind::Image { .. } | ObjKind::Raw { .. }) => vec![Item::Obj { x: 0.0, y: 0.0, w, h, id }],
            None => return,
        };
        if o.rot != 0.0 {
            v.iter_mut().for_each(|i| i.shift(-w / 2.0, -h / 2.0));
            out.push(Item::Group { x: x + w / 2.0, y: y + h / 2.0, rot: o.rot, items: v });
        } else {
            v.iter_mut().for_each(|i| i.shift(x, y));
            out.append(&mut v);
        }
    }

    pub fn items(&self, page: usize) -> Vec<Item> {
        let mut v = vec![];
        self.under[page].iter().for_each(|i| self.emit(i.clone(), &mut v));
        for &i in &self.on_page[page] {
            let l = &self.lines[i];
            let mut t = vec![];
            draw_line(&l.lay, l.li, l.x, l.y, &mut t);
            t.into_iter().for_each(|i| self.emit(i, &mut v));
            if self.marks {
                self.signs(l, &mut v);
            }
        }
        self.over[page].iter().for_each(|i| self.emit(i.clone(), &mut v));
        v
    }

    /// Signs for spaces, tabs and ends of lines and paragraphs.
    fn signs(&self, l: &PLine, out: &mut Vec<Item>) {
        let line = &l.lay.lines[l.li];
        let mut put = |s: &str, x: f32, size: f32, mid: f32| {
            let look = Look { font: fonts::resolve("Arial", false, false), size, color: "5B7DB8".into(), ..Default::default() };
            let (mut t, _) = layout::text_box(s, &look, 1e4, Align::Left);
            let w = t.iter().map(|i| if let Item::Text { w, .. } = i { *w } else { 0.0 }).sum::<f32>();
            let y = t.iter().find_map(|i| if let Item::Text { y, .. } = i { Some(*y) } else { None }).unwrap_or(0.0);
            t.iter_mut().for_each(|i| i.shift(l.x + x + mid * (1.0 - w / mid.max(0.1)) / 2.0 * (mid > 0.0) as u8 as f32, l.y + line.asc - y));
            out.append(&mut t);
        };
        for k in line.k0..line.k1 {
            let (a, b) = (line.xs[k - line.k0], line.xs[k + 1 - line.k0]);
            let size = l.lay.looks[l.lay.cls[k].look].size;
            match l.lay.chars[l.lay.cls[k].c0] {
                ' ' => put("·", a, size, b - a),
                '\t' => put("→", a, size * 0.7, b - a),
                '\n' => put("↵", a, size * 0.7, 0.0),
                '\u{c}' => put("— ขึ้นหน้าใหม่ —", a, 8.0, 0.0),
                '\u{b}' => put("— ขึ้นคอลัมน์ใหม่ —", a, 8.0, 0.0),
                _ => {}
            }
        }
        if l.li + 1 == l.lay.lines.len() {
            put("¶", *line.xs.last().unwrap() + 1.0, line.h.min(24.0) * 0.6, 0.0);
        }
    }
}
