//! Functions on top of plain editing: headers and footers, links, table of contents, merged cells,
//! format painter, and text copied from or to other programs with its formatting.
use super::*;
use crate::docx::{link_target, page_number, set_child, set_tbl_prop, WATERMARK};
use crate::xml::esc;

const LINK_COLOR: &str = "0563C1";

fn al(v: &Value) -> Option<Al> {
    match v.as_str() {
        Some("center") => Some(Al::Center),
        Some("right") => Some(Al::Right),
        _ => None,
    }
}

fn al_name(a: Option<Al>) -> &'static str {
    match a {
        Some(Al::Center) => "center",
        Some(Al::Right) => "right",
        _ => "left",
    }
}

fn is_page_no(r: &Run) -> bool {
    r.obj.as_ref().is_some_and(|o| o.kind == ObjKind::PageNumber)
}

pub(super) fn raw(xml: &str) -> Run {
    Run { text: "\u{fffc}".into(), obj: Some(Rc::new(Obj::raw("", xml.into()))), ..Default::default() }
}

/// The block that holds the watermark, alone or in Word's own frame for it.
pub(super) fn is_mark(b: &Block) -> bool {
    match b {
        Block::P(p) => p.runs.iter().any(|r| r.obj.as_ref().is_some_and(|o| o.xml.contains(WATERMARK))),
        Block::Raw(r) => r.0.contains(WATERMARK) && r.0.contains("Watermarks"),
        _ => false,
    }
}

fn is_toc(b: &Block) -> bool {
    matches!(b, Block::Raw(r) if (r.0.contains("Table of Contents") || r.0.contains(" TOC ")) && !r.0.contains("\\c &quot;"))
}

/// First grid column of every cell in a row.
fn starts(r: &Row) -> Vec<usize> {
    r.cells
        .iter()
        .scan(0, |g, c| {
            let s = *g;
            *g += c.span;
            Some(s)
        })
        .collect()
}

impl Editor {
    // ---- headers and footers ----

    /// What the header and footer hold, in the terms of the dialog. `rich` = more than the dialog can show.
    pub fn hf(&self) -> Value {
        let d = &self.doc;
        let (mut num, mut pos, mut rich) = (0, "bc", false);
        let mut side = |blocks: &[Block], top: bool| {
            let mut text: Option<(String, &str)> = None;
            for b in blocks {
                let Block::P(p) = b else {
                    rich = true;
                    continue;
                };
                if p.runs.iter().any(|r| r.obj.as_ref().is_some_and(|o| o.xml.contains(WATERMARK))) {
                    continue;
                }
                let a = al_name(d.resolve_p(&p.pr).0.align);
                let t: String = p.text().replace('\u{fffc}', "");
                rich |= p.runs.iter().any(|r| r.obj.as_ref().is_some_and(|o| o.w > 0.0));
                let nums = p.runs.iter().filter(|r| is_page_no(r)).count();
                if let Some(r) = p.runs.iter().find(|r| is_page_no(r)) {
                    let thai = r.obj.as_ref().unwrap().xml.contains("THAI");
                    num = match (t.trim(), thai) {
                        ("หน้า  จาก" | "หน้า  จาก ", _) if nums == 2 => 4 + thai as i32,
                        ("", false) => 1,
                        ("", true) => 2,
                        ("-  -" | "--", _) => 3,
                        _ => {
                            rich = true;
                            1 + thai as i32
                        }
                    };
                    pos = match (top, a) {
                        (true, "right") => "tr",
                        (true, _) => "tc",
                        (false, "right") => "br",
                        _ => "bc",
                    };
                } else if !t.trim().is_empty() {
                    rich |= text.is_some();
                    text.get_or_insert((t, a));
                }
            }
            let (t, a) = text.unwrap_or((String::new(), "center"));
            json!([t, a])
        };
        let head = side(&d.header, true);
        let foot = side(&d.footer, false);
        json!({"head": head[0], "headAl": head[1], "foot": foot[0], "footAl": foot[1], "num": num, "pos": pos, "skip1": d.title_pg, "rich": rich})
    }

    pub fn set_hf(&mut self, v: &Value) {
        self.snap(false);
        let (num, pos) = (v["num"].as_i64().unwrap_or(0), v["pos"].as_str().unwrap_or("bc").to_string());
        let run = |t: &str| Run { text: t.into(), ..Default::default() };
        let make = |text: &str, a: &Value, edge: char| {
            let mut out = vec![];
            if !text.trim().is_empty() {
                out.push(Block::P(Rc::new(Para::new(PPr { align: al(a), ..Default::default() }, vec![run(&Self::clean(text).replace('\n', " "))]))));
            }
            if num > 0 && pos.starts_with(edge) {
                let n = page_number(&RPr::default(), matches!(num, 2 | 3 | 5), false);
                let runs = match num {
                    3 => vec![run("- "), n, run(" -")],
                    4 | 5 => vec![run("หน้า "), n, run(" จาก "), page_number(&RPr::default(), num == 5, true)],
                    _ => vec![n],
                };
                out.push(Block::P(Rc::new(Para::new(PPr { align: Some(if pos.ends_with('r') { Al::Right } else { Al::Center }), ..Default::default() }, runs))));
            }
            out
        };
        let mark = self.doc.header.iter().find(|b| is_mark(b)).cloned();
        self.doc.header = make(v["head"].as_str().unwrap_or(""), &v["headAl"], 't');
        self.doc.footer = make(v["foot"].as_str().unwrap_or(""), &v["footAl"], 'b');
        // The watermark lives in the header but is not part of its text.
        self.doc.header.extend(mark);
        self.title_page(v["skip1"].as_bool().unwrap_or(false));
        self.doc.hf_new = true;
        self.refresh();
    }

    // ---- links ----

    fn link_tag(&self, at: Pos) -> Option<S> {
        let mut pos = 0;
        let runs = &self.para(at.p).runs;
        let r = runs.iter().find(|r| {
            pos += r.len();
            at.c < pos
        });
        r.or(runs.last()).and_then(|r| r.wrap.iter().find(|w| w.starts_with("<w:hyperlink")).cloned())
    }

    /// Address of the link at the caret or at the start of the selection.
    pub fn link(&self) -> Option<String> {
        self.link_tag(self.sel().0).map(|t| link_target(&self.doc, &t))
    }

    /// Link the selection, the link at the caret, or new text. An empty address removes the link.
    pub fn set_link(&mut self, url: &str, text: &str) {
        let (mut a, mut b) = self.sel();
        if a == b {
            if let Some(tag) = self.link_tag(a) {
                let mut pos = 0;
                let spans: Vec<(usize, usize)> = self.para(a.p).runs.iter().map(|r| (pos, { pos += r.len(); pos }, r.wrap.contains(&tag))).filter(|r| r.2).map(|r| (r.0, r.1)).collect();
                if let (Some(f), Some(l)) = (spans.first(), spans.last()) {
                    (a.c, b.c) = (f.0, l.1);
                }
            }
        }
        if a == b && url.is_empty() {
            return;
        }
        if a == b {
            let t = if text.trim().is_empty() { url } else { text };
            let t = Self::clean(t).replace('\n', " ");
            self.insert(&t, false);
            b = self.head;
            a = Pos { p: b.p, c: b.c - t.chars().count() };
        } else {
            self.snap(false);
        }
        let tag: Option<S> = (!url.is_empty()).then(|| {
            let links = Rc::make_mut(&mut self.doc.links);
            links.push(url.to_string());
            // A place in this document has no address of its own.
            if let Some(place) = links.last().and_then(|l| l.strip_prefix('#')) {
                return format!("<w:hyperlink w:anchor=\"{}\" w:history=\"1\">", esc(place)).into();
            }
            format!("<w:hyperlink r:id=\"@KL{}@\" w:history=\"1\">", links.len() - 1).into()
        });
        for q in a.p..=b.p {
            let n = self.para(q).len();
            let p = self.para_mut(q);
            let i = p.split_at(if q == a.p { a.c } else { 0 });
            let j = p.split_at(if q == b.p { b.c } else { n });
            for r in &mut p.runs[i..j] {
                let had = r.wrap.iter().any(|w| w.starts_with("<w:hyperlink"));
                r.wrap.retain(|w| !w.starts_with("<w:hyperlink"));
                if let Some(t) = &tag {
                    r.wrap.insert(0, t.clone());
                    (r.pr.color, r.pr.u) = (Some(LINK_COLOR.into()), Some(true));
                } else if had {
                    (r.pr.color, r.pr.u, r.pr.style) = (None, None, None);
                }
            }
            p.tidy();
        }
        self.pending = tag.is_some().then(RPr::default);
        self.caret(b);
        self.refresh();
    }

    // ---- table of contents ----

    pub fn has_toc(&self) -> bool {
        self.doc.blocks.iter().any(is_toc)
    }

    fn toc_block(&self) -> Option<Block> {
        let v = self.outline();
        let heads: Vec<(String, f32, usize)> = v.as_array()?.iter().filter(|h| (1..=3).contains(&h[1].as_i64().unwrap_or(0))).map(|h| (h[2].as_str().unwrap_or("").to_string(), (h[1].as_f64().unwrap() as f32 - 1.0) * 18.0, h[3].as_u64().unwrap_or(0) as usize)).collect();
        (!heads.is_empty()).then(|| self.list_block("สารบัญ", "TOC \\o \"1-3\" \\h \\z \\u", &heads))
    }

    /// A list of lines with their page numbers: (text, indent, page)
    pub(super) fn list_block(&self, title: &str, instr: &str, list: &[(String, f32, usize)]) -> Block {
        let thai = matches!(self.hf()["num"].as_i64(), Some(2 | 3 | 5));
        let tabs = format!("<w:tabs><w:tab w:val=\"right\" w:leader=\"dot\" w:pos=\"{}\"/></w:tabs>", (self.room() * 20.0) as i32);
        let mut paras = vec![Para::new(PPr { align: Some(Al::Center), after: Some(6.0), ..Default::default() }, vec![Run { text: title.into(), pr: RPr { b: Some(true), b_cs: Some(true), ..Default::default() }, ..Default::default() }])];
        for h in list {
            let page = self.pages.nums.get(h.2).cloned().unwrap_or_default();
            let page = if thai { thai::to_thai_digits(&page) } else { page };
            let pr = PPr { left: Some(h.1), extra: Rc::new(vec![("w:tabs".into(), tabs.clone())]), ..Default::default() };
            let t = h.0.replace(['\n', '\t', '\u{c}', '\u{b}'], " ").replace('\u{fffc}', "");
            paras.push(Para::new(pr, vec![Run { text: format!("{t}\t{page}"), ..Default::default() }]));
        }
        paras[1].runs.insert(0, raw(&format!("<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> {} </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r>", esc(instr))));
        paras.last_mut().unwrap().runs.push(raw("<w:r><w:fldChar w:fldCharType=\"end\"/></w:r>"));
        let body: String = paras.iter().map(crate::docx::para_xml).collect();
        let xml = format!("<w:sdt><w:sdtPr><w:docPartObj><w:docPartGallery w:val=\"Table of Contents\"/><w:docPartUnique/></w:docPartObj></w:sdtPr><w:sdtContent>{body}</w:sdtContent></w:sdt>");
        Block::Raw(Rc::new((xml, title.into(), paras.into_iter().map(|p| Block::P(Rc::new(p))).collect())))
    }

    /// Insert or bring up to date ("update"), or remove ("remove").
    pub fn toc(&mut self, op: &str) -> Result<(), String> {
        let old = self.doc.blocks.iter().position(is_toc);
        if op == "remove" {
            if let Some(i) = old {
                self.snap(false);
                self.doc.blocks.remove(i);
                self.refresh();
            }
            return Ok(());
        }
        let first = self.toc_block().ok_or("ยังไม่มีหัวข้อ เลือกข้อความแล้วตั้งรูปแบบเป็น “หัวข้อ 1” ก่อน")?;
        self.snap(false);
        let at = old.unwrap_or_else(|| {
            let l = self.index[self.head.p];
            l.b + (l.cell.is_some() || self.head.c > 0) as usize
        });
        if old.is_some() {
            self.doc.blocks[at] = first;
        } else {
            self.doc.blocks.insert(at, first);
        }
        // The contents can push headings to later pages.
        for _ in 0..3 {
            self.refresh();
            let Some(new) = self.toc_block() else { break };
            let same = matches!((&new, &self.doc.blocks[at]), (Block::Raw(a), Block::Raw(b)) if a.0 == b.0);
            if same {
                break;
            }
            self.doc.blocks[at] = new;
        }
        self.refresh();
        Ok(())
    }

    // ---- tables ----

    /// Is this paragraph in the lower part of a merged cell? Such text would not show in Word.
    /// Whether the first page goes without header, footer and page border.
    pub(super) fn title_page(&mut self, on: bool) {
        self.doc.title_pg = on;
        let mut s = self.doc.sect.as_ref().clone();
        s.drop_kids(&["w:titlePg"]);
        if on {
            set_child(&mut s, crate::xml::El { name: "w:titlePg".into(), ..Default::default() });
        }
        if let Some(b) = s.child_mut("w:pgBorders") {
            b.set("w:display", if on { "notFirstPage" } else { "allPages" });
        }
        self.doc.page = crate::docx::read_sect(&s);
        self.doc.sect = Rc::new(s);
    }

    fn covered(&self, p: usize) -> bool {
        let l = self.index[p];
        matches!((&self.doc.blocks[l.b], l.cell), (Block::T(t), Some((r, c, _))) if t.rows[r].cells[c].vmerge == 2)
    }

    /// Keep the caret out of covered cells; `from` tells which way it was going.
    pub(super) fn uncover(&self, at: Pos, from: Option<usize>) -> Pos {
        if !self.covered(at.p) {
            return at;
        }
        if from.is_some_and(|f| at.p > f) {
            if let Some(p) = (at.p..self.count()).find(|p| !self.covered(*p)) {
                return Pos { p, c: 0 };
            }
        }
        if from.is_none() {
            // A click in a merged cell belongs to its first row.
            let l = self.index[at.p];
            if let (Block::T(t), Some((r, c, _))) = (&self.doc.blocks[l.b], l.cell) {
                let g = starts(&t.rows[r])[c];
                for q in (0..r).rev() {
                    let Some(k) = starts(&t.rows[q]).iter().position(|s| *s == g) else { break };
                    if t.rows[q].cells[k].vmerge != 2 {
                        if let Some(p) = self.index.iter().rposition(|x| x.b == l.b && x.cell.is_some_and(|x| x.0 == q && x.1 == k)) {
                            return Pos { p, c: self.para(p).len() };
                        }
                    }
                }
            }
        }
        let p = (0..at.p).rev().find(|p| !self.covered(*p)).unwrap_or(at.p);
        Pos { p, c: self.para(p).len() }
    }

    #[cfg(test)]
    pub fn index_of_cell(&self, b: usize, r: usize, c: usize) -> usize {
        self.index.iter().position(|l| l.b == b && l.cell.is_some_and(|x| x.0 == r && x.1 == c)).unwrap()
    }

    pub fn merge_cells(&mut self) -> Result<(), String> {
        let (a, z) = self.sel();
        let (la, lz) = (self.index[a.p], self.index[z.p]);
        let (Some(x), Some(y), true) = (la.cell, lz.cell, la.b == lz.b) else { return Err("ลากเลือกช่องในตารางที่จะผสานก่อน".into()) };
        let Block::T(t) = &self.doc.blocks[la.b] else { return Ok(()) };
        let (sx, sy) = (starts(&t.rows[x.0])[x.1], starts(&t.rows[y.0])[y.1]);
        let (g0, g1) = (sx.min(sy), (sx + t.rows[x.0].cells[x.1].span).max(sy + t.rows[y.0].cells[y.1].span));
        let (r0, r1) = (x.0, y.0);
        if (x.0, x.1) == (y.0, y.1) {
            return Err("เลือกอย่างน้อย 2 ช่อง".into());
        }
        let odd = || Err("ช่องที่เลือกไม่เป็นสี่เหลี่ยมพอดี เพราะมีช่องที่ผสานอยู่แล้ว ให้แยกช่องนั้นก่อน".to_string());
        let mut ranges = vec![];
        for r in r0..=r1 {
            let s = starts(&t.rows[r]);
            let hit: Vec<usize> = (0..s.len()).filter(|&i| s[i] < g1 && s[i] + t.rows[r].cells[i].span > g0).collect();
            let (Some(&f), Some(&l)) = (hit.first(), hit.last()) else { return odd() };
            if s[f] < g0 || s[l] + t.rows[r].cells[l].span > g1 || (r == r0 && hit.iter().any(|&i| t.rows[r].cells[i].vmerge == 2)) {
                return odd();
            }
            ranges.push((f, l));
        }
        if t.rows.get(r1 + 1).is_some_and(|r| starts(r).iter().zip(&r.cells).any(|(s, c)| *s >= g0 && *s < g1 && c.vmerge == 2)) {
            return odd();
        }
        self.snap(false);
        let Block::T(t) = &mut self.doc.blocks[la.b] else { return Ok(()) };
        let t = Rc::make_mut(t);
        t.ver = next_ver();
        let mut all: Vec<CellItem> = vec![];
        for (r, &(f, l)) in (r0..=r1).zip(&ranges) {
            for c in &t.rows[r].cells[f..=l] {
                all.extend(c.paras.iter().filter(|p| !matches!(p, CellItem::P(p) if p.is_empty())).cloned());
            }
        }
        let blank = || CellItem::P(Rc::new(Para::new(PPr::default(), vec![])));
        if !matches!(all.last(), Some(CellItem::P(_))) {
            all.push(blank());
        }
        for (r, &(f, l)) in (r0..=r1).zip(&ranges) {
            let row = &mut t.rows[r].cells;
            let mut c = Cell { span: g1 - g0, ..row[f].clone() };
            c.vmerge = if r0 == r1 { 0 } else { 1 + (r > r0) as u8 };
            c.paras = if r == r0 { std::mem::take(&mut all) } else { vec![blank()] };
            row.splice(f..=l, [c]);
        }
        self.reindex();
        self.goto_cell(la.b, r0, ranges[0].0);
        self.refresh();
        Ok(())
    }

    pub fn split_cell(&mut self) -> Result<(), String> {
        let Some((b, r, c)) = self.cell_at() else { return Err("วางเคอร์เซอร์ในตารางก่อน".into()) };
        let Block::T(t) = &self.doc.blocks[b] else { return Ok(()) };
        let (g, span, vm) = (starts(&t.rows[r])[c], t.rows[r].cells[c].span, t.rows[r].cells[c].vmerge);
        if span < 2 && vm != 1 {
            return Err("ช่องนี้ไม่ได้ผสานอยู่".into());
        }
        self.snap(false);
        let Block::T(t) = &mut self.doc.blocks[b] else { return Ok(()) };
        let t = Rc::make_mut(t);
        t.ver = next_ver();
        for q in r..t.rows.len() {
            let Some(k) = starts(&t.rows[q]).iter().position(|s| *s == g) else { break };
            if q > r && t.rows[q].cells[k].vmerge != 2 {
                break;
            }
            let first = Cell { span: 1, vmerge: 0, ..t.rows[q].cells[k].clone() };
            let mut new = vec![first.clone()];
            new.extend((1..span).map(|_| Cell { paras: vec![CellItem::P(Rc::new(Para::new(PPr::default(), vec![])))], ..first.clone() }));
            t.rows[q].cells.splice(k..=k, new);
            if vm != 1 {
                break;
            }
        }
        self.reindex();
        self.goto_cell(b, r, c);
        self.refresh();
        Ok(())
    }

    /// "grid"/"none" lines, "left"/"center" place, "even" columns, or "width" of the caret's column in points.
    pub fn table_look(&mut self, what: &str, v: f32) -> Result<(), String> {
        let Some((b, r, c)) = self.cell_at() else { return Err("วางเคอร์เซอร์ในตารางก่อน".into()) };
        self.snap(false);
        let room = self.room();
        let Block::T(t) = &mut self.doc.blocks[b] else { return Ok(()) };
        let t = Rc::make_mut(t);
        t.ver = next_ver();
        match what {
            "grid" | "none" => {
                let on = what == "grid";
                let x = ["top", "left", "bottom", "right", "insideH", "insideV"].map(|s| format!("<w:{s} w:val=\"{}\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>", if on { "single" } else { "none" })).concat();
                t.pr_xml = set_tbl_prop(&t.pr_xml, "w:tblBorders", &format!("<w:tblBorders>{x}</w:tblBorders>"));
                t.border = on.then(|| (0.5, "000000".into()));
                for c in t.rows.iter_mut().flat_map(|r| &mut r.cells) {
                    c.bd = [0; 4];
                    c.pr_xml.retain(|e| e.0 != "w:tcBorders");
                }
            }
            "left" | "center" => {
                t.center = what == "center";
                t.pr_xml = set_tbl_prop(&t.pr_xml, "w:jc", &format!("<w:jc w:val=\"{what}\"/>"));
            }
            "even" => {
                let w = t.cols.iter().sum::<f32>() / t.cols.len() as f32;
                t.cols.fill(w);
            }
            "width" => {
                let s = starts(&t.rows[r])[c];
                let e = (s + t.rows[r].cells[c].span).min(t.cols.len());
                let others: f32 = t.cols[s..e].iter().sum::<f32>() - t.cols[e - 1];
                t.cols[e - 1] = (v - others).clamp(14.0, room);
            }
            _ => {}
        }
        self.refresh();
        Ok(())
    }

    pub fn col_width(&self) -> f32 {
        let Some((b, r, c)) = self.cell_at() else { return 0.0 };
        let Block::T(t) = &self.doc.blocks[b] else { return 0.0 };
        t.cols.iter().skip(starts(&t.rows[r])[c]).take(t.rows[r].cells[c].span).sum()
    }

    // ---- format painter ----

    pub fn pick_format(&mut self) {
        let (a, b) = self.sel();
        let p = self.para(a.p);
        let at = p.pr_at(if a == b { a.c } else { a.c + 1 });
        let full = self.doc.resolve_r(&at, &self.doc.resolve_p(&p.pr).1);
        self.brush = Some((at, RPr { style: None, hidden: None, ..full }, p.pr.clone()));
    }

    /// Paint the selection, or the word at the caret. Whole paragraphs also get the paragraph look.
    pub fn put_format(&mut self) {
        let Some((own, full, pp)) = self.brush.clone() else { return };
        let (mut a, mut b) = self.sel();
        if a == b {
            (a, b) = self.word_at(a);
        }
        self.snap(false);
        for q in a.p..=b.p {
            let n = self.para(q).len();
            let (s, e) = (if q == a.p { a.c } else { 0 }, if q == b.p { b.c } else { n });
            let p = self.para_mut(q);
            let whole = s == 0 && e == n;
            if whole {
                p.pr = PPr { extra: p.pr.extra.clone(), page_break: p.pr.page_break, ..pp.clone() };
            }
            let r = if whole || p.pr.style == pp.style { &own } else { &full };
            let i = p.split_at(s);
            let j = p.split_at(e);
            for x in &mut p.runs[i..j] {
                x.pr = RPr { extra: x.pr.extra.clone(), ..r.clone() };
            }
            p.tidy();
        }
        self.refresh();
    }

    // ---- text from and to other programs ----

    pub fn clip_is(&self, text: &str) -> bool {
        self.clip.as_ref().is_some_and(|c| c.0 == text.replace("\r\n", "\n"))
    }

    /// The last copied text as HTML, so other programs get its formatting.
    pub fn clip_html(&self) -> String {
        let Some((_, ps)) = &self.clip else { return String::new() };
        let mut o = String::new();
        for p in ps {
            let (pp, base) = self.doc.resolve_p(&p.pr);
            let list = pp.num.filter(|n| n.0 != 0).map(|n| if self.doc.nums.get(&n.0).and_then(|l| l.first()).is_some_and(|l| l.fmt == "bullet") { "ul" } else { "ol" });
            let a = match pp.align {
                Some(Al::Justify | Al::Thai) => "justify",
                a => al_name(a),
            };
            let tag = if list.is_some() { "li" } else { "p" };
            if let Some(l) = list {
                o += &format!("<{l}>");
            }
            o += &format!("<{tag} style=\"margin:0;text-align:{a}\">");
            for r in p.runs.iter().filter(|r| r.obj.is_none()) {
                let f = self.doc.resolve_r(&r.pr, &base);
                let mut st = format!("font-family:'{}';font-size:{}pt", f.font_cs.or(f.font).as_deref().unwrap_or("Tahoma").replace(['\'', '"'], ""), f.size_cs.or(f.size).unwrap_or(10.0));
                for (on, css) in [(f.b == Some(true), ";font-weight:bold"), (f.i == Some(true), ";font-style:italic"), (f.va == Some(1), ";vertical-align:super"), (f.va == Some(-1), ";vertical-align:sub")] {
                    if on {
                        st += css;
                    }
                }
                match (f.u == Some(true), f.strike == Some(true)) {
                    (true, true) => st += ";text-decoration:underline line-through",
                    (true, false) => st += ";text-decoration:underline",
                    (false, true) => st += ";text-decoration:line-through",
                    _ => {}
                }
                for (k, c) in [("color", &f.color), ("background-color", &f.hl)] {
                    if let Some(c) = c.as_ref().filter(|c| c.len() == 6 && c.chars().all(|c| c.is_ascii_hexdigit())) {
                        st += &format!(";{k}:#{c}");
                    }
                }
                o += &format!("<span style=\"{}\">{}</span>", esc(&st), esc(&r.text.replace('\u{c}', "\n")).replace("&#10;", "<br>"));
            }
            o += &format!("</{tag}>");
            if let Some(l) = list {
                o += &format!("</{l}>");
            }
        }
        o
    }

    pub(super) fn rich_para(&self, v: &Value) -> Para {
        let style = v["head"].as_i64().and_then(|n| self.doc.styles.values().find(|s| s.name.eq_ignore_ascii_case(&format!("heading {n}")))).map(|s| S::from(s.id.as_str()));
        let mut pr = PPr { style, ..Default::default() };
        pr.align = match v["align"].as_str() {
            Some("justify") => Some(Al::Justify),
            _ => al(&v["align"]),
        };
        pr.num = v["list"].as_i64().filter(|n| crate::docx::LISTS.iter().any(|l| l.0 as i64 == *n)).map(|n| (n as i32, (v["level"].as_u64().unwrap_or(0) as usize).min(8)));
        let runs = v["t"].as_array().into_iter().flatten().map(|r| {
            let mut rp = RPr::default();
            if let Some(m) = r[1].as_object() {
                m.iter().for_each(|(k, v)| Self::patch(&mut rp, k, v));
            }
            Run { text: Self::clean(r[0].as_str().unwrap_or("")), pr: rp, ..Default::default() }
        });
        let mut p = Para::new(pr, runs.collect());
        p.tidy();
        p
    }

    /// Paste paragraphs and tables read from HTML: [{t:[[text,{style}]], align, list, head} | {rows:[[[para]]]}]
    pub fn paste_rich(&mut self, v: &Value) {
        let Some(items) = v.as_array().filter(|a| !a.is_empty()) else { return };
        self.snap(false);
        self.cut_sel();
        let in_cell = self.cell_at().is_some();
        let mut ps: Vec<Para> = vec![];
        for it in items {
            let Some(rows) = it["rows"].as_array().filter(|r| !r.is_empty()) else {
                ps.push(self.rich_para(it));
                continue;
            };
            let cell = |c: &Value| -> Vec<Para> { c.as_array().into_iter().flatten().map(|p| self.rich_para(p)).collect() };
            let grid: Vec<Vec<Vec<Para>>> = rows.iter().map(|r| r.as_array().into_iter().flatten().map(cell).collect()).collect();
            if in_cell {
                ps.extend(grid.into_iter().flatten().flatten());
                continue;
            }
            let cols = grid.iter().map(|r| r.len()).max().unwrap_or(1).clamp(1, 30);
            if !ps.is_empty() {
                self.put_paras(std::mem::take(&mut ps), true);
            }
            let mut t = self.new_table(grid.len(), cols);
            for (r, row) in grid.into_iter().enumerate() {
                for (c, paras) in row.into_iter().take(cols).enumerate().filter(|c| !c.1.is_empty()) {
                    t.rows[r].cells[c].paras = paras.into_iter().map(|p| CellItem::P(Rc::new(p))).collect();
                }
            }
            let l = self.index[self.head.p];
            let b = l.b + !self.para(self.head.p).is_empty() as usize;
            self.doc.blocks.insert(b, Block::T(Rc::new(t)));
            if !matches!(self.doc.blocks.get(b + 1), Some(Block::P(_))) {
                self.doc.blocks.insert(b + 1, Block::P(Rc::new(Para::new(PPr::default(), vec![]))));
            }
            self.reindex();
            let p = self.index.iter().position(|l| l.b == b + 1).unwrap_or(0);
            self.caret(Pos { p, c: 0 });
        }
        if !ps.is_empty() {
            self.put_paras(ps, true);
        }
        self.refresh();
    }
}
