//! Comments, tracked changes and comparing two versions.
use super::*;
use crate::docx::{read_ppr, read_rpr};
use crate::paginate::change;
use crate::xml::{self, esc};

const TAGS: [&str; 4] = ["<w:ins ", "<w:del ", "<w:moveTo ", "<w:moveFrom "];

pub(super) fn is_change(w: &S) -> bool {
    TAGS.iter().any(|t| w.starts_with(t))
}

/// Opening tag of a tracked change. The number is filled in when the file is saved.
fn tag(kind: &str, who: &str, date: &str) -> S {
    let who = if who.is_empty() { "ผู้เขียน" } else { who };
    let date = if date.is_empty() { String::new() } else { format!(" w:date=\"{}\"", esc(date)) };
    format!("<w:{kind} w:id=\"@R@\" w:author=\"{}\"{date}>", esc(who)).into()
}

/// Remember the formatting from before the first tracked change of it.
pub(super) fn note_format(r: &mut RPr, tag: &S) {
    if r.extra.iter().any(|e| e.0 == "w:rPrChange") {
        return;
    }
    let old = docx::write_rpr(r);
    let old = if old.is_empty() { "<w:rPr/>".to_string() } else { old };
    Rc::make_mut(&mut r.extra).push(("w:rPrChange".into(), format!("{tag}{old}</w:rPrChange>")));
}

fn attr(xml: &str, name: &str) -> String {
    xml.split(&format!(" {name}=\"")).nth(1).and_then(|s| s.split('"').next()).unwrap_or("").replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"")
}

/// The number in a comment marker's XML, with the kind of marker: 's'tart, 'e'nd, 'r'eference.
fn comment_mark(r: &Run) -> Option<(char, i32)> {
    let x = &r.obj.as_ref().filter(|o| matches!(o.kind, ObjKind::Raw { .. }))?.xml;
    let (k, at) = [('s', "<w:commentRangeStart"), ('e', "<w:commentRangeEnd"), ('r', "<w:commentReference")].iter().find_map(|(k, t)| x.find(t).map(|i| (*k, i)))?;
    Some((k, attr(&x[at..], "w:id").parse().ok()?))
}

pub(super) struct Change {
    pub p: usize,
    pub a: usize,
    pub b: usize,
    /// 1 inserted, 2 deleted, 3 formatting, 4 paragraph added, 5 paragraph removed
    pub kind: u8,
    pub who: String,
    pub date: String,
    pub text: String,
}

/// Longest common subsequence as pairs of (old, new) positions.
fn diff<T: PartialEq>(a: &[T], b: &[T]) -> Vec<(Option<usize>, Option<usize>)> {
    let head = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (m, n) = (a.len() - head - tail, b.len() - head - tail);
    let mut out: Vec<_> = (0..head).map(|i| (Some(i), Some(i))).collect();
    if m * n > 16_000_000 {
        out.extend((0..m).map(|i| (Some(head + i), None)));
        out.extend((0..n).map(|i| (None, Some(head + i))));
    } else {
        let mut t = vec![0u32; (m + 1) * (n + 1)];
        for i in (0..m).rev() {
            for j in (0..n).rev() {
                t[i * (n + 1) + j] = if a[head + i] == b[head + j] { t[(i + 1) * (n + 1) + j + 1] + 1 } else { t[(i + 1) * (n + 1) + j].max(t[i * (n + 1) + j + 1]) };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < m || j < n {
            if i < m && j < n && a[head + i] == b[head + j] {
                out.push((Some(head + i), Some(head + j)));
                (i, j) = (i + 1, j + 1);
            } else if j == n || i < m && t[(i + 1) * (n + 1) + j] >= t[i * (n + 1) + j + 1] {
                out.push((Some(head + i), None));
                i += 1;
            } else {
                out.push((None, Some(head + j)));
                j += 1;
            }
        }
    }
    out.extend((0..tail).map(|k| (Some(a.len() - tail + k), Some(b.len() - tail + k))));
    out
}

fn words(s: &str) -> Vec<(usize, String)> {
    let c: Vec<char> = s.chars().collect();
    let w = thai::word_breaks(s);
    w.windows(2).map(|w| (w[0], c[w[0]..w[1]].iter().collect())).collect()
}

fn slice(p: &Para, a: usize, b: usize) -> Vec<Run> {
    let mut p = p.clone();
    let j = p.split_at(b);
    p.runs.truncate(j);
    let i = p.split_at(a);
    p.runs.split_off(i)
}

struct Cmp<'a> {
    doc: &'a Doc,
    ins: S,
    del: S,
}

impl Cmp<'_> {
    fn wrapped(&self, mut v: Vec<Run>, tag: &S) -> Vec<Run> {
        // Objects of the other file cannot be shown here.
        if *tag == self.del {
            v.retain(|r| r.obj.is_none());
        }
        for r in &mut v {
            r.wrap.retain(|w| !is_change(w) && (*tag == self.ins || !w.starts_with("<w:hyperlink")));
            r.wrap.push(tag.clone());
        }
        v
    }
    fn whole(&self, p: &Para, del: bool) -> Para {
        let t = if del { &self.del } else { &self.ins };
        let mut pr = p.pr.clone();
        if del {
            pr.style = pr.style.filter(|s| self.doc.styles.contains_key(s.as_ref()));
            pr.num = pr.num.filter(|n| self.doc.nums.contains_key(&n.0));
            pr.put("w:sectPr", None);
        }
        pr.mark.set_change(if del { "w:del" } else { "w:ins" }, t);
        Para::new(pr, self.wrapped(p.runs.clone(), t))
    }
    fn mix(&self, old: &Para, new: &Para) -> Para {
        let (a, b) = (words(&old.text()), words(&new.text()));
        let (x, y): (Vec<&String>, Vec<&String>) = (a.iter().map(|w| &w.1).collect(), b.iter().map(|w| &w.1).collect());
        let len = |w: &(usize, String)| (w.0, w.0 + w.1.chars().count());
        let mut runs = vec![];
        for op in diff(&x, &y) {
            match op {
                (Some(_), Some(j)) => runs.extend(slice(new, len(&b[j]).0, len(&b[j]).1)),
                (Some(i), None) => runs.extend(self.wrapped(slice(old, len(&a[i]).0, len(&a[i]).1), &self.del)),
                (None, Some(j)) => runs.extend(self.wrapped(slice(new, len(&b[j]).0, len(&b[j]).1), &self.ins)),
                _ => {}
            }
        }
        let mut p = Para::new(new.pr.clone(), runs);
        p.tidy();
        p
    }
    fn like(old: &Para, new: &Para) -> bool {
        let (a, b) = (words(&old.text()), words(&new.text()));
        let (x, y): (Vec<&String>, Vec<&String>) = (a.iter().map(|w| &w.1).collect(), b.iter().map(|w| &w.1).collect());
        let same = diff(&x, &y).iter().filter(|o| o.0.is_some() && o.1.is_some()).count();
        same as f32 > 0.4 * x.len().max(y.len()) as f32
    }
    /// A row that is only in one version.
    fn row(&self, r: &Row, del: bool) -> Row {
        let t = if del { &self.del } else { &self.ins };
        let mut e = xml::parse(r.pr_xml.as_bytes()).unwrap_or(xml::El { name: "w:trPr".into(), ..Default::default() });
        e.kids.extend(xml::parse(t.replace('>', "/>").as_bytes()).ok().map(xml::X::El));
        let mut r = r.clone();
        r.pr_xml = e.xml();
        for p in r.cells.iter_mut().flat_map(|c| &mut c.paras) {
            if let CellItem::P(p) = p {
                *p = Rc::new(self.whole(p, del));
            }
        }
        r
    }
    fn table(&self, old: Option<&Table>, new: &Table) -> Table {
        let mut t = new.clone();
        t.ver = next_ver();
        let key = |t: &Table| -> Vec<String> { t.rows.iter().map(|r| r.cells.iter().flat_map(|c| &c.paras).map(|p| if let CellItem::P(p) = p { p.text() + "\t" } else { "?".into() }).collect()).collect() };
        let mut ops = diff(&old.map(key).unwrap_or_default(), &key(new));
        ops.push((None, None));
        t.rows.clear();
        let (mut gone, mut came) = (vec![], vec![]);
        let get = |c: &Cell| -> Vec<Rc<Para>> { c.paras.iter().filter_map(|p| if let CellItem::P(p) = p { Some(p.clone()) } else { None }).collect() };
        for op in ops {
            match op {
                (Some(i), None) => gone.push(i),
                (None, Some(j)) => came.push(j),
                _ => {
                    let paired = came.len();
                    for (k, j) in came.drain(..).enumerate() {
                        let mut row = new.rows[j].clone();
                        let Some(was) = gone.get(k).map(|i| &old.unwrap().rows[*i]) else {
                            t.rows.push(self.row(&row, false));
                            continue;
                        };
                        for (c, cell) in row.cells.iter_mut().enumerate().filter(|c| c.1.paras.iter().all(|p| matches!(p, CellItem::P(_)))) {
                            cell.paras = self.paras(&was.cells.get(c).map(get).unwrap_or_default(), &get(cell)).into_iter().map(CellItem::P).collect();
                        }
                        t.rows.push(row);
                    }
                    t.rows.extend(gone.drain(..).skip(paired).map(|i| self.row(&old.unwrap().rows[i], true)));
                    if let (Some(_), Some(j)) = op {
                        t.rows.push(new.rows[j].clone());
                    }
                }
            }
        }
        t
    }
    /// Paragraphs of two versions as one list.
    fn paras(&self, old: &[Rc<Para>], new: &[Rc<Para>]) -> Vec<Rc<Para>> {
        let (a, b): (Vec<String>, Vec<String>) = (old.iter().map(|p| p.text()).collect(), new.iter().map(|p| p.text()).collect());
        let (mut out, mut gone, mut came) = (vec![], vec![], vec![]);
        let mut ops = diff(&a, &b);
        ops.push((None, None));
        for op in ops {
            match op {
                (Some(i), None) => gone.push(i),
                (None, Some(j)) => came.push(j),
                _ => {
                    let many = gone.len() * came.len() > 400;
                    let mut at = 0;
                    for (n, &j) in came.iter().enumerate() {
                        let hit = if many { Some(n).filter(|n| *n >= at && *n < gone.len()) } else { (at..gone.len()).find(|k| Self::like(&old[gone[*k]], &new[j])) };
                        match hit {
                            Some(k) => {
                                out.extend(gone[at..k].iter().map(|i| Rc::new(self.whole(&old[*i], true))));
                                out.push(Rc::new(self.mix(&old[gone[k]], &new[j])));
                                at = k + 1;
                            }
                            None => out.push(Rc::new(self.whole(&new[j], false))),
                        }
                    }
                    out.extend(gone[at..].iter().map(|i| Rc::new(self.whole(&old[*i], true))));
                    gone.clear();
                    came.clear();
                    if let (Some(_), Some(j)) = op {
                        out.push(new[j].clone());
                    }
                }
            }
        }
        out
    }
}

fn cell_paras(t: &Table) -> Vec<Rc<Para>> {
    t.rows.iter().flat_map(|r| &r.cells).flat_map(|c| &c.paras).filter_map(|p| if let CellItem::P(p) = p { Some(p.clone()) } else { None }).collect()
}

impl Editor {
    pub(super) fn track_tag(&self, kind: &str) -> Option<S> {
        self.doc.track.then(|| tag(kind, &self.doc.author, &self.date))
    }

    /// Wrappers for text put here: those around the place, with this change instead of others.
    pub(super) fn new_wrap(mut wrap: Vec<S>, tag: Option<&S>) -> Vec<S> {
        wrap.retain(|w| !is_change(w));
        wrap.extend(tag.cloned());
        wrap
    }

    /// Join a paragraph with the one after it.
    pub(super) fn join(&mut self, q: usize) {
        let next = self.para(q + 1).as_ref().clone();
        let l = self.index[q + 1];
        let p = self.para_mut(q);
        if p.is_empty() {
            p.pr = next.pr.clone();
        }
        let sect = next.pr.extra.iter().find(|e| e.0 == "w:sectPr").map(|e| e.1.clone());
        p.pr.put("w:sectPr", sect);
        p.pr.mark = next.pr.mark.clone();
        p.runs.extend(next.runs);
        p.tidy();
        match (l.cell, &mut self.doc.blocks[l.b]) {
            (Some((r, c, i)), Block::T(t)) => {
                Rc::make_mut(t).rows[r].cells[c].paras.remove(i);
            }
            _ => {
                self.doc.blocks.remove(l.b);
            }
        }
        self.reindex();
    }

    /// Deleting while changes are recorded: mark the text, but really remove what the same person added.
    pub(super) fn mark_deleted(&mut self, a: Pos, b: Pos) {
        let t = tag("del", &self.doc.author, &self.date);
        let me = attr(&t, "w:author");
        for q in (a.p..=b.p).rev() {
            let n = self.para(q).len();
            let (s, e) = (if q == a.p { a.c } else { 0 }, if q == b.p { b.c } else { n });
            let p = self.para_mut(q);
            let i = p.split_at(s);
            let j = p.split_at(e);
            let mid: Vec<Run> = p
                .runs
                .drain(i..j)
                .filter_map(|mut r| {
                    match change(&r) {
                        Some((2, _)) => return Some(r),
                        Some((1, who)) if esc(&me) == who => return None,
                        _ => {}
                    }
                    if !r.obj.as_ref().is_some_and(|o| matches!(&o.kind, ObjKind::Raw { label } if label.is_empty())) {
                        r.wrap.push(t.clone());
                    }
                    Some(r)
                })
                .collect();
            p.runs.splice(i..i, mid);
            p.tidy();
            if q < b.p && self.adjacent(q, q + 1) {
                let m = &self.para(q).pr.mark.extra;
                if m.iter().any(|e| e.0 == "w:ins" && attr(&e.1, "w:author") == me) {
                    self.join(q);
                } else if !m.iter().any(|e| e.0 == "w:del") {
                    let p = self.para_mut(q);
                    Rc::make_mut(&mut p.pr.mark.extra).push(("w:del".into(), t.replace('>', "/>")));
                }
            }
        }
        self.caret(a);
    }

    pub(super) fn changes(&self) -> Vec<Change> {
        let mut v: Vec<Change> = vec![];
        for p in 0..self.count() {
            let q = self.para(p);
            let mut c = 0;
            for r in &q.runs {
                let n = r.len();
                let fmt = r.pr.extra.iter().find(|e| e.0 == "w:rPrChange");
                let hit = match change(r) {
                    Some((k, _)) => r.wrap.iter().rev().find(|w| is_change(w)).map(|w| (k, w.to_string())),
                    None => fmt.map(|e| (3, e.1.clone())),
                };
                if let Some((kind, x)) = hit {
                    let (who, date) = (attr(&x, "w:author"), attr(&x, "w:date"));
                    let text = r.text.replace('\u{fffc}', "");
                    match v.last_mut() {
                        Some(l) if l.p == p && l.b == c && l.kind == kind && l.who == who => {
                            l.b = c + n;
                            l.text += &text;
                        }
                        _ => v.push(Change { p, a: c, b: c + n, kind, who, date, text }),
                    }
                }
                c += n;
            }
            for (t, kind) in [("w:ins", 4), ("w:del", 5)] {
                if let Some(e) = q.pr.mark.extra.iter().find(|e| e.0 == t) {
                    // The end of a paragraph goes with the text before it.
                    if !v.last().is_some_and(|l| l.p == p && l.b == c && l.kind + 3 == kind && c > 0) {
                        v.push(Change { p, a: c, b: c, kind, who: attr(&e.1, "w:author"), date: attr(&e.1, "w:date"), text: String::new() });
                    }
                }
            }
        }
        v
    }

    fn settle(&mut self, yes: bool, a: Pos, b: Pos) {
        for q in (a.p..=b.p).rev() {
            let n = self.para(q).len();
            let (s, e) = (if q == a.p { a.c } else { 0 }, if q == b.p { b.c } else { n });
            let p = self.para_mut(q);
            let i = p.split_at(s);
            let j = p.split_at(e);
            let mid: Vec<Run> = p
                .runs
                .drain(i..j)
                .filter_map(|mut r| {
                    let has = |k: [usize; 2]| r.wrap.iter().any(|w| k.iter().any(|k| w.starts_with(TAGS[*k])));
                    if if yes { has([1, 3]) } else { has([0, 2]) } || r.obj.as_ref().is_some_and(|o| o.xml.starts_with("<w:moveFromRange") || o.xml.starts_with("<w:moveToRange")) {
                        return None;
                    }
                    r.wrap.retain(|w| !is_change(w));
                    if let Some(k) = r.pr.extra.iter().position(|e| e.0 == "w:rPrChange") {
                        let (_, x) = Rc::make_mut(&mut r.pr.extra).remove(k);
                        if !yes {
                            r.pr = xml::parse(x.as_bytes()).ok().and_then(|e| e.child("w:rPr").map(read_rpr)).unwrap_or_default();
                        }
                    }
                    Some(r)
                })
                .collect();
            p.runs.splice(i..i, mid);
            if e == n {
                if let Some(x) = p.pr.extra.iter().find(|e| e.0 == "w:pPrChange").map(|e| e.1.clone()) {
                    p.pr.put("w:pPrChange", None);
                    if let Some(old) = xml::parse(x.as_bytes()).ok().and_then(|e| e.child("w:pPr").map(read_ppr)).filter(|_| !yes) {
                        let sect = p.pr.extra.iter().find(|e| e.0 == "w:sectPr").map(|e| e.1.clone());
                        p.pr = PPr { mark: p.pr.mark.clone(), ..old };
                        p.pr.put("w:sectPr", sect);
                    }
                }
                let m = Rc::make_mut(&mut p.pr.mark.extra);
                let gone = m.iter().any(|e| e.0 == if yes { "w:del" } else { "w:ins" });
                m.retain(|e| !matches!(e.0.as_str(), "w:ins" | "w:del" | "w:moveFrom" | "w:moveTo" | "w:rPrChange"));
                p.tidy();
                if gone && q + 1 < self.count() && self.adjacent(q, q + 1) {
                    self.join(q);
                } else if gone && q > 0 && self.para(q).is_empty() && self.adjacent(q - 1, q) {
                    // Nothing after it to join: the end before it goes instead.
                    let mark = self.para(q - 1).pr.mark.clone();
                    self.join(q - 1);
                    self.para_mut(q - 1).pr.mark = mark;
                }
            } else {
                p.tidy();
            }
        }
        self.reindex();
    }

    /// "accept" or "reject" one change, those in the selection, or all of them; "next" and "prev" go to one.
    pub(super) fn change_op(&mut self, op: &str, everything: bool) -> Result<Value, String> {
        let list = self.changes();
        if matches!(op, "next" | "prev") {
            let (a, b) = self.sel();
            let hit = if op == "next" {
                list.iter().find(|c| (c.p, c.a) > (a.p, a.c) || (c.p, c.a) == (a.p, a.c) && (c.p, c.b) != (b.p, b.c)).or(list.first())
            } else {
                list.iter().rev().find(|c| (c.p, c.a) < (a.p, a.c)).or(list.last())
            };
            let c = hit.ok_or("ไม่มีการแก้ไขที่บันทึกไว้")?;
            let (s, e) = (Pos { p: c.p, c: c.a }, Pos { p: c.p, c: c.b });
            self.set_sel(s, e);
            return Ok(Value::Null);
        }
        let yes = op == "accept";
        let rows = |d: &Doc| d.blocks.iter().any(|b| matches!(b, Block::T(t) if t.rows.iter().any(|r| r.pr_xml.contains("<w:ins ") || r.pr_xml.contains("<w:del "))));
        if everything {
            if list.is_empty() && !rows(&self.doc) {
                return Err("ไม่มีการแก้ไขที่บันทึกไว้".into());
            }
            self.snap(false);
            for b in &mut self.doc.blocks {
                let Block::T(t) = b else { continue };
                if !t.rows.iter().any(|r| r.pr_xml.contains("<w:ins ") || r.pr_xml.contains("<w:del ")) {
                    continue;
                }
                let t = Rc::make_mut(t);
                t.ver = next_ver();
                t.rows.retain(|r| !r.pr_xml.contains(if yes { "<w:del " } else { "<w:ins " }));
                for r in &mut t.rows {
                    if let Ok(mut e) = xml::parse(r.pr_xml.as_bytes()) {
                        e.drop_kids(&["w:ins", "w:del", "w:trPrChange"]);
                        r.pr_xml = e.xml();
                    }
                }
            }
            self.doc.blocks.retain(|b| !matches!(b, Block::T(t) if t.rows.is_empty()));
            self.reindex();
            let n = self.count() - 1;
            let end = Pos { p: n, c: self.para(n).len() };
            self.settle(yes, Pos::default(), end);
            let at = self.clamp(self.head);
            self.caret(at);
        } else {
            let (mut a, mut b) = self.sel();
            if a == b {
                let c = list.iter().find(|c| c.p == a.p && c.a <= a.c && a.c <= c.b).ok_or("เคอร์เซอร์ไม่ได้อยู่บนข้อความที่แก้ไข กด “ถัดไป” เพื่อไปหา")?;
                (a, b) = (Pos { p: c.p, c: c.a }, Pos { p: c.p, c: c.b });
            }
            self.snap(false);
            self.settle(yes, a, b);
            let at = self.clamp(a);
            self.caret(at);
        }
        self.refresh();
        if !everything && !self.changes().is_empty() {
            self.change_op("next", false)?;
        }
        Ok(Value::Null)
    }

    pub(super) fn change_list(&self) -> Value {
        self.changes().iter().map(|c| json!({"p": c.p, "a": c.a, "b": c.b, "kind": c.kind, "who": c.who, "date": c.date, "text": c.text.chars().take(120).collect::<String>(), "color": crate::paginate::author_color(&esc(&c.who))})).collect()
    }

    // ---- comments ----

    pub(super) fn put_run(&mut self, at: Pos, r: Run) {
        let p = self.para_mut(at.p);
        let k = p.split_at(at.c);
        p.runs.insert(k, r);
        p.tidy();
    }

    pub(super) fn comment_list(&self) -> Value {
        let mut at: std::collections::HashMap<i32, [Option<Pos>; 3]> = Default::default();
        for p in 0..self.count() {
            let mut c = 0;
            for r in &self.para(p).runs {
                if let Some((k, id)) = comment_mark(r) {
                    at.entry(id).or_default()[match k { 's' => 0, 'e' => 1, _ => 2 }] = Some(Pos { p, c });
                }
                c += r.len();
            }
        }
        let mut v: Vec<(Pos, Value)> = self
            .doc
            .comments
            .iter()
            .filter_map(|c| {
                let [s, e, r] = *at.get(&c.id)?;
                let a = s.or(r)?;
                let b = e.or(r).unwrap_or(a).max(a);
                let (_, y, _, page) = self.caret_box(a);
                let quote: String = self.text_range(a, b).chars().take(80).collect();
                Some((a, json!({"id": c.id, "author": c.author, "date": c.date, "text": c.text, "a": [a.p, a.c], "b": [b.p, b.c], "page": page, "y": y, "quote": quote, "color": crate::paginate::author_color(&esc(&c.author))})))
            })
            .collect();
        v.sort_by_key(|x| x.0);
        v.into_iter().map(|x| x.1).collect()
    }

    pub(super) fn comment_add(&mut self, text: &str) -> Result<Value, String> {
        if text.trim().is_empty() {
            return Err("พิมพ์ข้อความความคิดเห็นก่อน".into());
        }
        let (mut a, mut b) = self.sel();
        if a == b {
            let at = a;
            (a, b) = self.word_at(at);
            if a == b && at.c > 0 {
                // Right behind a word at the end of the text.
                (a, b) = self.word_at(Pos { p: at.p, c: at.c - 1 });
            }
        }
        self.snap(false);
        let id = self.doc.comments.iter().map(|c| c.id).max().unwrap_or(-1) + 1;
        let c = Comment { id, author: if self.doc.author.is_empty() { "ผู้เขียน".into() } else { self.doc.author.clone() }, date: self.date.clone(), text: text.trim().into(), xml: None };
        Rc::make_mut(&mut self.doc.comments).push(c);
        self.doc.comments_new = true;
        self.put_run(b, extra::raw(&format!("<w:r><w:commentReference w:id=\"{id}\"/></w:r>")));
        self.put_run(b, extra::raw(&format!("<w:commentRangeEnd w:id=\"{id}\"/>")));
        self.put_run(a, extra::raw(&format!("<w:commentRangeStart w:id=\"{id}\"/>")));
        self.caret(Pos { p: b.p, c: b.c + if a.p == b.p { 3 } else { 2 } });
        self.refresh();
        Ok(json!(id))
    }

    pub(super) fn comment_set(&mut self, id: i32, text: Option<&str>) {
        self.snap(false);
        self.doc.comments_new = true;
        match text {
            Some(t) => {
                if let Some(c) = Rc::make_mut(&mut self.doc.comments).iter_mut().find(|c| c.id == id) {
                    (c.text, c.xml) = (t.trim().into(), None);
                }
            }
            None => {
                Rc::make_mut(&mut self.doc.comments).retain(|c| c.id != id);
                for p in 0..self.count() {
                    if self.para(p).runs.iter().any(|r| comment_mark(r).is_some_and(|m| m.1 == id)) {
                        let q = self.para_mut(p);
                        q.runs.retain(|r| comment_mark(r).is_none_or(|m| m.1 != id));
                        q.tidy();
                    }
                }
            }
        }
        self.refresh();
    }

    // ---- two versions ----

    /// This document, with what differs from an older version as tracked changes.
    pub fn compared(&self, old: &Editor, author: &str) -> Doc {
        let mut doc = self.doc.clone();
        let cmp = Cmp { doc: &self.doc, ins: tag("ins", author, &self.date), del: tag("del", author, &self.date) };
        // Tables stand between stretches of paragraphs: pair them in order when they look alike.
        let key = |b: &Block| match b {
            Block::T(t) => Some(format!("table {}", t.cols.len())),
            Block::Raw(r) => Some(format!("raw {}", r.1)),
            Block::P(_) => None,
        };
        let marks = |v: &[Block]| -> Vec<(usize, String)> { v.iter().enumerate().filter_map(|(i, b)| Some((i, key(b)?))).collect() };
        let (a, b) = (marks(&old.doc.blocks), marks(&self.doc.blocks));
        let (x, y): (Vec<&String>, Vec<&String>) = (a.iter().map(|m| &m.1).collect(), b.iter().map(|m| &m.1).collect());
        let mut pairs: Vec<(usize, usize)> = diff(&x, &y).into_iter().filter_map(|o| Some((a[o.0?].0, b[o.1?].0))).collect();
        pairs.push((old.doc.blocks.len(), self.doc.blocks.len()));
        let flat = |v: &[Block]| -> Vec<Rc<Para>> {
            v.iter().flat_map(|b| match b {
                Block::P(p) => vec![p.clone()],
                Block::T(t) => cell_paras(t),
                Block::Raw(_) => vec![],
            }).collect()
        };
        let mut out: Vec<Block> = vec![];
        let (mut i, mut j) = (0, 0);
        for (ei, ej) in pairs {
            // Tables and other blocks that are only in the new version stay whole.
            let mut from = j;
            let mut olds = flat(&old.doc.blocks[i..ei]);
            for k in j..=ej {
                let stop = k == ej || !matches!(self.doc.blocks[k], Block::P(_));
                if stop {
                    let news = flat(&self.doc.blocks[from..k]);
                    let mine = if k == ej { std::mem::take(&mut olds) } else {
                        // Old paragraphs up to the last one that is also found before this table.
                        let n = olds.iter().rposition(|o| news.iter().any(|p| p.text() == o.text())).map_or(0, |n| n + 1);
                        olds.drain(..n).collect()
                    };
                    out.extend(cmp.paras(&mine, &news).into_iter().map(Block::P));
                    if k < ej {
                        out.push(match &self.doc.blocks[k] {
                            Block::T(t) => Block::T(Rc::new(cmp.table(None, t))),
                            b => b.clone(),
                        });
                    }
                    from = k + 1;
                }
            }
            if let (Some(Block::T(o)), Some(Block::T(n))) = (old.doc.blocks.get(ei), self.doc.blocks.get(ej)) {
                let t = cmp.table(Some(o), n);
                out.push(Block::T(Rc::new(t)));
            } else if let Some(n) = self.doc.blocks.get(ej) {
                out.push(n.clone());
            }
            (i, j) = (ei + 1, ej + 1);
        }
        doc.blocks = out;
        doc
    }
}
