//! Editing: caret, selection, typing, formatting, tables, undo.
use crate::docx;
use crate::model::*;
use crate::paginate::{paginate, Cache, Pages};
use crate::{layout, thai};
use serde_json::{json, Value};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Pos {
    pub p: usize,
    pub c: usize,
}

mod design;
mod extra;
pub mod insert;
mod review;
use review::{is_change, note_format};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Loc {
    b: usize,
    /// row, cell, item
    cell: Option<(usize, usize, usize)>,
}

#[derive(Clone)]
struct Snap {
    doc: Doc,
    anchor: Pos,
    head: Pos,
}

pub struct Editor {
    pub doc: Doc,
    pub anchor: Pos,
    pub head: Pos,
    pub pages: Pages,
    index: Vec<Loc>,
    cache: Cache,
    undo: Vec<Snap>,
    redo: Vec<Snap>,
    typing: bool,
    pending: Option<RPr>,
    goal: Option<f32>,
    clip: Option<(String, Vec<Para>)>,
    /// Format painter: direct formatting, the full look, the paragraph.
    brush: Option<(RPr, RPr, PPr)>,
    /// Time put on comments and tracked changes.
    date: String,
}

impl Editor {
    pub fn new(doc: Doc) -> Editor {
        let mut e = Editor {
            doc,
            anchor: Pos::default(),
            head: Pos::default(),
            pages: Pages::default(),
            index: vec![],
            cache: Cache::new(),
            undo: vec![],
            redo: vec![],
            typing: false,
            pending: None,
            goal: None,
            clip: None,
            brush: None,
            date: String::new(),
        };
        e.refresh();
        e
    }

    pub fn refresh(&mut self) {
        self.reindex();
        self.pages = paginate(&self.doc, &mut self.cache);
    }

    fn reindex(&mut self) {
        self.index.clear();
        for (b, k) in self.doc.blocks.iter().enumerate() {
            match k {
                Block::P(_) => self.index.push(Loc { b, cell: None }),
                Block::T(t) => {
                    for (r, row) in t.rows.iter().enumerate() {
                        for (c, cell) in row.cells.iter().enumerate() {
                            for (i, it) in cell.paras.iter().enumerate() {
                                if matches!(it, CellItem::P(_)) {
                                    self.index.push(Loc { b, cell: Some((r, c, i)) });
                                }
                            }
                        }
                    }
                }
                Block::Raw(_) => {}
            }
        }
        if self.index.is_empty() {
            self.doc.blocks.push(Block::P(Rc::new(Para::new(PPr::default(), vec![]))));
            self.index.push(Loc { b: self.doc.blocks.len() - 1, cell: None });
        }
        self.anchor = self.clamp(self.anchor);
        self.head = self.clamp(self.head);
    }

    pub fn count(&self) -> usize {
        self.index.len()
    }

    pub fn para(&self, p: usize) -> &Rc<Para> {
        let l = self.index[p];
        match (&self.doc.blocks[l.b], l.cell) {
            (Block::P(p), _) => p,
            (Block::T(t), Some((r, c, i))) => match &t.rows[r].cells[c].paras[i] {
                CellItem::P(p) => p,
                _ => unreachable!("index points at a paragraph"),
            },
            _ => unreachable!("index points at a paragraph"),
        }
    }

    fn para_mut(&mut self, p: usize) -> &mut Para {
        let l = self.index[p];
        match (&mut self.doc.blocks[l.b], l.cell) {
            (Block::P(p), _) => Rc::make_mut(p),
            (Block::T(t), Some((r, c, i))) => match &mut Rc::make_mut(t).rows[r].cells[c].paras[i] {
                CellItem::P(p) => Rc::make_mut(p),
                _ => unreachable!("index points at a paragraph"),
            },
            _ => unreachable!("index points at a paragraph"),
        }
    }

    fn clamp(&self, p: Pos) -> Pos {
        let q = p.p.min(self.index.len() - 1);
        Pos { p: q, c: if q < p.p { self.para(q).len() } else { p.c.min(self.para(q).len()) } }
    }

    pub fn sel(&self) -> (Pos, Pos) {
        (self.anchor.min(self.head), self.anchor.max(self.head))
    }

    pub fn has_sel(&self) -> bool {
        self.anchor != self.head
    }

    pub fn set_sel(&mut self, a: Pos, h: Pos) {
        self.anchor = self.uncover(self.clamp(a), None);
        self.head = self.uncover(self.clamp(h), None);
        self.typing = false;
        self.pending = None;
        self.goal = None;
    }

    fn snap(&mut self, typing: bool) {
        if !(typing && self.typing) {
            self.undo.push(Snap { doc: self.doc.clone(), anchor: self.anchor, head: self.head });
            if self.undo.len() > 300 {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.typing = typing;
        self.goal = None;
    }

    pub fn undo(&mut self, redo: bool) -> bool {
        let Some(s) = (if redo { self.redo.pop() } else { self.undo.pop() }) else { return false };
        let now = Snap { doc: std::mem::replace(&mut self.doc, s.doc), anchor: self.anchor, head: self.head };
        // Undo changes the text, not how it is being looked at.
        let d = &mut self.doc;
        (d.marks, d.final_view, d.track, d.author) = (now.doc.marks, now.doc.final_view, now.doc.track, now.doc.author.clone());
        if !Rc::ptr_eq(&d.styles, &now.doc.styles) || !Rc::ptr_eq(&d.nums, &now.doc.nums) {
            self.cache.clear();
        }
        if redo { self.undo.push(now) } else { self.redo.push(now) }
        self.reindex();
        self.anchor = self.clamp(s.anchor);
        self.head = self.clamp(s.head);
        self.typing = false;
        self.pending = None;
        self.refresh();
        true
    }

    fn caret(&mut self, p: Pos) {
        self.head = p;
        self.anchor = p;
    }

    /// Remove the selection without taking a snapshot.
    fn cut_sel(&mut self) {
        let (a, b) = self.sel();
        if a == b {
            return;
        }
        if self.doc.track {
            return self.mark_deleted(a, b);
        }
        if a.p == b.p {
            let p = self.para_mut(a.p);
            let i = p.split_at(a.c);
            let j = p.split_at(b.c);
            p.runs.drain(i..j);
            p.tidy();
        } else {
            let (la, lb) = (self.index[a.p], self.index[b.p]);
            let same_cell = match (la.cell, lb.cell) {
                (None, None) => true,
                (Some(x), Some(y)) => la.b == lb.b && x.0 == y.0 && x.1 == y.1,
                _ => false,
            };
            if same_cell {
                let mut tail = self.para(b.p).as_ref().clone();
                let j = tail.split_at(b.c);
                let rest = tail.runs.split_off(j);
                let p = self.para_mut(a.p);
                let i = p.split_at(a.c);
                p.runs.truncate(i);
                p.runs.extend(rest);
                // The end of the last paragraph stays, and with it the end of its section.
                p.pr.put("w:sectPr", tail.pr.extra.iter().find(|e| e.0 == "w:sectPr").map(|e| e.1.clone()));
                p.tidy();
                match la.cell {
                    None => {
                        self.doc.blocks.drain(la.b + 1..=lb.b);
                    }
                    Some((r, c, i)) => {
                        if let Block::T(t) = &mut self.doc.blocks[la.b] {
                            Rc::make_mut(t).rows[r].cells[c].paras.drain(i + 1..=lb.cell.unwrap().2);
                        }
                    }
                }
            } else {
                // Across cells: empty the text, keep the table.
                for q in a.p..=b.p {
                    let n = self.para(q).len();
                    let (s, e) = (if q == a.p { a.c } else { 0 }, if q == b.p { b.c } else { n });
                    let p = self.para_mut(q);
                    let i = p.split_at(s);
                    let j = p.split_at(e);
                    p.runs.drain(i..j);
                    p.tidy();
                }
            }
            self.reindex();
        }
        self.caret(a);
    }

    /// Runs with only this program's text characters.
    fn clean(s: &str) -> String {
        s.replace("\r\n", "\n").chars().map(|c| if c == '\r' { '\n' } else { c }).filter(|c| (*c >= ' ' || matches!(c, '\n' | '\t')) && *c != '\u{fffc}').collect()
    }

    pub fn insert(&mut self, s: &str, typing: bool) {
        let s = Self::clean(s);
        if s.is_empty() {
            return;
        }
        let joined = typing && !self.has_sel();
        self.snap(joined);
        // A vowel typed after its tone mark is put before it, the order Thai text is stored in.
        let one = s.chars().next().filter(|_| joined && s.chars().count() == 1);
        let vowel = one.is_some_and(|c| matches!(c, '\u{0e31}' | '\u{0e34}'..='\u{0e39}'));
        let at = self.head;
        let swap = vowel && at.c > 0 && self.para(at.p).text().chars().nth(at.c - 1).is_some_and(|c| ('\u{0e48}'..='\u{0e4b}').contains(&c));
        if swap {
            self.caret(Pos { p: at.p, c: at.c - 1 });
        }
        let pr = self.pending.take().unwrap_or_else(|| {
            let (a, b) = self.sel();
            if a == b { self.para(a.p).pr_at(a.c) } else { self.para(a.p).pr_at((a.c + 1).min(self.para(a.p).len())) }
        });
        self.cut_sel();
        let tag = self.track_tag("ins");
        for (i, part) in s.split('\n').enumerate() {
            if i > 0 {
                self.split_para();
            }
            if part.is_empty() {
                continue;
            }
            let at = self.head;
            let n = part.chars().count();
            let p = self.para_mut(at.p);
            // Typing inside a link stays inside it.
            let k = p.split_at(at.c);
            let wrap = match (k.checked_sub(1).and_then(|j| p.runs.get(j)), p.runs.get(k)) {
                (Some(a), Some(b)) => a.wrap.iter().zip(&b.wrap).take_while(|(x, y)| x == y).map(|x| x.0.clone()).collect(),
                _ => vec![],
            };
            let wrap = Self::new_wrap(wrap, tag.as_ref());
            p.runs.insert(k, Run { text: part.into(), pr: pr.clone(), obj: None, wrap });
            p.tidy();
            self.caret(Pos { p: at.p, c: at.c + n + swap as usize });
        }
        self.typing = joined;
        self.refresh();
    }

    /// A character that must be stored as is: line break or page break.
    pub fn insert_special(&mut self, c: char) {
        self.snap(false);
        self.cut_sel();
        let at = self.head;
        let pr = self.para(at.p).pr_at(at.c);
        let wrap = Self::new_wrap(vec![], self.track_tag("ins").as_ref());
        let p = self.para_mut(at.p);
        let k = p.split_at(at.c);
        p.runs.insert(k, Run { text: c.into(), pr, obj: None, wrap });
        p.tidy();
        self.caret(Pos { p: at.p, c: at.c + 1 });
        if c == '\u{c}' && at.c + 1 == self.para(at.p).len() {
            // Typing goes on at the top of the new page.
            self.split_para();
        }
        self.refresh();
    }

    fn insert_para(&mut self, after: usize, p: Para) {
        let l = self.index[after];
        match l.cell {
            None => self.doc.blocks.insert(l.b + 1, Block::P(Rc::new(p))),
            Some((r, c, i)) => {
                if let Block::T(t) = &mut self.doc.blocks[l.b] {
                    Rc::make_mut(t).rows[r].cells[c].paras.insert(i + 1, CellItem::P(Rc::new(p)));
                }
            }
        }
        self.reindex();
    }

    fn split_para(&mut self) {
        let at = self.head;
        let pr_at = self.para(at.p).pr_at(at.c);
        let heading = self.para(at.p).pr.style.as_deref().is_some_and(|s| {
            let n = self.doc.styles.get(s).map(|s| s.name.to_lowercase()).unwrap_or_default();
            n.starts_with("heading") || matches!(n.as_str(), "title" | "subtitle" | "caption")
        }) || self.is_caption(at.p);
        let tag = self.track_tag("ins");
        let p = self.para_mut(at.p);
        let k = p.split_at(at.c);
        let rest = p.runs.split_off(k);
        let mut pr = p.pr.clone();
        // A section break belongs to the last paragraph of its section.
        let sect = p.pr.extra.iter().any(|e| e.0 == "w:sectPr");
        if sect {
            Rc::make_mut(&mut p.pr.extra).retain(|e| e.0 != "w:sectPr");
        }
        p.tidy();
        // The old paragraph mark goes with the lower half, the new one ends the upper half.
        let old: Vec<_> = p.pr.mark.changes().cloned().collect();
        p.pr.mark = p.pr.mark.plain();
        if let Some(t) = &tag {
            p.pr.mark.set_change("w:ins", t);
        }
        pr.page_break = None;
        pr.mark = pr_at;
        if !old.is_empty() {
            Rc::make_mut(&mut pr.mark.extra).extend(old);
        }
        // A large first letter stays with its own paragraph.
        pr.put("w:framePr", None);
        if heading && rest.is_empty() {
            pr = PPr::default();
        }
        let mut np = Para::new(pr, rest);
        np.tidy();
        self.insert_para(at.p, np);
        self.caret(Pos { p: at.p + 1, c: 0 });
    }

    pub fn enter(&mut self) {
        self.snap(false);
        self.cut_sel();
        let p = self.para(self.head.p);
        if p.is_empty() && p.pr.num.is_some_and(|n| n.0 != 0) {
            // Enter on an empty list line leaves the list.
            let q = self.para_mut(self.head.p);
            q.pr.num = None;
            q.pr.left = None;
            q.pr.first = None;
            q.ver = next_ver();
        } else {
            self.split_para();
        }
        self.refresh();
    }

    pub fn delete(&mut self, back: bool, word: bool) {
        if self.has_sel() {
            self.snap(false);
            self.cut_sel();
            return self.refresh();
        }
        let at = self.head;
        let p = self.para(at.p).clone();
        if back && at.c == 0 {
            let has_num = p.pr.num.is_some_and(|n| n.0 != 0);
            if has_num {
                self.snap(false);
                let q = self.para_mut(at.p);
                q.pr.num = None;
                q.pr.left = None;
                q.pr.first = None;
                q.ver = next_ver();
                return self.refresh();
            }
            if at.p == 0 || !self.adjacent(at.p - 1, at.p) {
                return;
            }
            self.snap(false);
            self.anchor = Pos { p: at.p - 1, c: self.para(at.p - 1).len() };
            self.cut_sel();
            return self.refresh();
        }
        if !back && at.c == p.len() {
            if at.p + 1 >= self.count() || !self.adjacent(at.p, at.p + 1) {
                return;
            }
            self.snap(false);
            self.anchor = Pos { p: at.p + 1, c: 0 };
            self.cut_sel();
            if self.doc.track {
                self.caret(Pos { p: at.p + 1, c: 0 });
            }
            return self.refresh();
        }
        let joined = !word;
        self.snap(joined);
        let to = if word {
            self.word_step(at, if back { -1 } else { 1 }).c
        } else if back {
            // One key press removes one mark, so a wrong tone can be fixed without retyping the letter.
            at.c - 1
        } else {
            self.cluster_step(at, 1).c
        };
        self.anchor = Pos { p: at.p, c: to };
        let left = p.len();
        self.cut_sel();
        if self.doc.track && !back && self.para(at.p).len() == left {
            self.caret(Pos { p: at.p, c: to });
        }
        self.typing = joined;
        self.refresh();
    }

    /// Two paragraphs in a row in the same cell or in the body, with nothing between.
    fn adjacent(&self, a: usize, b: usize) -> bool {
        let (x, y) = (self.index[a], self.index[b]);
        match (x.cell, y.cell) {
            (None, None) => x.b + 1 == y.b,
            (Some(m), Some(n)) => x.b == y.b && m.0 == n.0 && m.1 == n.1 && m.2 + 1 == n.2,
            _ => false,
        }
    }

    fn cluster_step(&self, at: Pos, d: i32) -> Pos {
        let t: Vec<char> = self.para(at.p).text().chars().collect();
        if d > 0 {
            if at.c >= t.len() {
                return if at.p + 1 < self.count() { Pos { p: at.p + 1, c: 0 } } else { at };
            }
            let mut c = at.c + 1;
            while c < t.len() && thai::joins(t[c - 1], t[c]) {
                c += 1;
            }
            Pos { p: at.p, c }
        } else {
            if at.c == 0 {
                return if at.p > 0 { Pos { p: at.p - 1, c: self.para(at.p - 1).len() } } else { at };
            }
            let mut c = at.c - 1;
            while c > 0 && thai::joins(t[c - 1], t[c]) {
                c -= 1;
            }
            Pos { p: at.p, c }
        }
    }

    fn word_step(&self, at: Pos, d: i32) -> Pos {
        let s = self.para(at.p).text();
        let t: Vec<char> = s.chars().collect();
        if (d > 0 && at.c >= t.len()) || (d < 0 && at.c == 0) {
            return self.cluster_step(at, d);
        }
        let w = thai::word_breaks(&s);
        let c = if d > 0 {
            let mut c = w.iter().copied().find(|&b| b > at.c).unwrap_or(t.len());
            while c < t.len() && t[c] == ' ' {
                c += 1;
            }
            c
        } else {
            let mut from = at.c;
            while from > 0 && t[from - 1] == ' ' {
                from -= 1;
            }
            w.iter().rev().copied().find(|&b| b < from).unwrap_or(0)
        };
        Pos { p: at.p, c }
    }

    pub fn move_caret(&mut self, how: &str, extend: bool) {
        let (a, b) = self.sel();
        let keep_goal = self.goal;
        let mut goal = None;
        let h = self.head;
        let to = match how {
            "left" if !extend && a != b => a,
            "right" if !extend && a != b => b,
            "left" => self.visible_step(h, -1),
            "right" => self.visible_step(h, 1),
            "wordleft" => self.word_step(h, -1),
            "wordright" => self.word_step(h, 1),
            "docstart" => Pos::default(),
            "docend" => Pos { p: self.count() - 1, c: self.para(self.count() - 1).len() },
            "home" | "end" => {
                let i = self.line_of(h);
                let l = &self.pages.lines[i];
                let line = &l.lay.lines[l.li];
                if how == "home" {
                    Pos { p: h.p, c: l.lay.cls.get(line.k0).map_or(0, |c| c.c0) }
                } else {
                    self.line_end(i)
                }
            }
            "up" | "down" => {
                let i = self.line_of(h);
                let (x, _, _, _) = self.caret_box(h);
                let gx = keep_goal.unwrap_or(x);
                goal = Some(gx);
                self.vertical(i, gx, how == "up").unwrap_or(h)
            }
            _ => h,
        };
        let to = self.uncover(to, Some(h.p));
        self.typing = false;
        self.pending = None;
        self.goal = goal;
        self.head = to;
        if !extend {
            self.anchor = to;
        }
    }

    /// Step over objects that have no width (bookmarks, field codes).
    fn visible_step(&self, at: Pos, d: i32) -> Pos {
        let mut p = self.cluster_step(at, d);
        for _ in 0..200 {
            let q = if d > 0 { p.c.checked_sub(1) } else { Some(p.c) };
            let hidden = p.p == at.p && q.is_some_and(|c| self.obj_at(Pos { p: p.p, c }).is_some_and(|o| o.w == 0.0));
            if !hidden {
                break;
            }
            let n = self.cluster_step(p, d);
            if n == p {
                break;
            }
            p = n;
        }
        p
    }

    fn obj_at(&self, at: Pos) -> Option<Rc<Obj>> {
        let mut c = 0;
        for r in &self.para(at.p).runs {
            if c == at.c {
                return r.obj.clone();
            }
            c += r.len();
        }
        None
    }

    fn line_of(&self, at: Pos) -> usize {
        let (a, b) = (self.pages.start[at.p], self.pages.start[at.p + 1]);
        for i in (a..b).rev() {
            let l = &self.pages.lines[i];
            let k0 = l.lay.lines[l.li].k0;
            if l.li == 0 || l.lay.cls.get(k0).map_or(l.lay.chars.len(), |c| c.c0) <= at.c {
                return i;
            }
        }
        a
    }

    fn line_end(&self, i: usize) -> Pos {
        let l = &self.pages.lines[i];
        let line = &l.lay.lines[l.li];
        let n = l.lay.chars.len();
        if l.li + 1 == l.lay.lines.len() {
            return Pos { p: l.para, c: n };
        }
        // Before the space or break that ends the line, so the caret stays on it.
        let c = line.k1.checked_sub(1).filter(|k| *k >= line.k0).map_or(n, |k| {
            let c = &l.lay.cls[k];
            if matches!(l.lay.chars[c.c0], ' ' | '\n' | '\u{c}' | '\u{b}') { c.c0 } else { c.c1 }
        });
        Pos { p: l.para, c }
    }

    /// x, y, height, page of the caret.
    pub fn caret_box(&self, at: Pos) -> (f32, f32, f32, usize) {
        let l = &self.pages.lines[self.line_of(at)];
        let line = &l.lay.lines[l.li];
        let k = l.lay.cls.partition_point(|c| c.c0 < at.c).clamp(line.k0, line.k1);
        let x = l.x + line.xs[k - line.k0];
        // Height follows the text next to the caret, not the tallest thing on the line.
        let look = l.lay.cls.get(k.saturating_sub(1).max(line.k0)).or(l.lay.cls.last()).map(|c| &l.lay.looks[c.look]);
        let (asc, h) = match look {
            Some(k) => {
                let f = crate::fonts::get(k.font);
                (f.asc * k.size, (f.asc + f.desc) * k.size)
            }
            None => (line.asc, line.h),
        };
        (x, l.y + line.asc - asc, h, l.page)
    }

    fn at_x(&self, i: usize, x: f32) -> Pos {
        let l = &self.pages.lines[i];
        let line = &l.lay.lines[l.li];
        let rel = x - l.x;
        for k in line.k0..line.k1 {
            let (a, b) = (line.xs[k - line.k0], line.xs[k + 1 - line.k0]);
            if rel < (a + b) / 2.0 {
                return Pos { p: l.para, c: l.lay.cls[k].c0 };
            }
        }
        self.line_end(i)
    }

    fn vertical(&self, from: usize, x: f32, up: bool) -> Option<Pos> {
        let cur = &self.pages.lines[from];
        let better = |l: &crate::paginate::PLine| {
            let before = (l.page, l.y) < (cur.page, cur.y - 0.5);
            let after = (l.page, l.y) > (cur.page, cur.y + 0.5);
            if up { before } else { after }
        };
        let key = |l: &crate::paginate::PLine| {
            let dp = l.page.abs_diff(cur.page) as f32 * 1e5;
            let dy = if l.page == cur.page { (l.y - cur.y).abs() } else if up { -l.y } else { l.y };
            let dx = (l.cx.0 - x).max(x - l.cx.1).max(0.0);
            dp + dy + dx * 3.0
        };
        let i = (0..self.pages.lines.len()).filter(|&i| better(&self.pages.lines[i])).min_by(|&a, &b| key(&self.pages.lines[a]).total_cmp(&key(&self.pages.lines[b])))?;
        Some(self.at_x(i, x))
    }

    pub fn hit(&self, page: usize, x: f32, y: f32) -> Pos {
        let mut page = page.min(self.pages.on_page.len() - 1);
        // Pages holding only read-only content have no lines of their own.
        while page > 0 && self.pages.on_page[page].is_empty() {
            page -= 1;
        }
        let best = self.pages.on_page[page].iter().copied().min_by(|&a, &b| {
            let d = |i: usize| {
                let l = &self.pages.lines[i];
                let h = l.lay.lines[l.li].h;
                (l.y - y).max(y - l.y - h).max(0.0) * 4.0 + (l.cx.0 - x).max(x - l.cx.1).max(0.0)
            };
            d(a).total_cmp(&d(b))
        });
        best.map_or(Pos::default(), |i| self.at_x(i, x))
    }

    pub fn word_at(&self, at: Pos) -> (Pos, Pos) {
        let s = self.para(at.p).text();
        let w = thai::word_breaks(&s);
        let i = w.iter().rposition(|&b| b <= at.c).unwrap_or(0);
        let a = w.get(i).copied().unwrap_or(0);
        let b = w.get(i + 1).copied().unwrap_or(a);
        (Pos { p: at.p, c: a }, Pos { p: at.p, c: b })
    }

    pub fn rects(&self, a: Pos, b: Pos) -> Vec<(usize, f32, f32, f32, f32)> {
        let mut out = vec![];
        if a == b {
            return out;
        }
        for i in self.line_of(a)..=self.line_of(b) {
            let l = &self.pages.lines[i];
            let line = &l.lay.lines[l.li];
            let k = |c: usize| l.lay.cls.partition_point(|q| q.c0 < c).clamp(line.k0, line.k1);
            let s = if l.para == a.p { k(a.c) } else { line.k0 };
            let e = if l.para == b.p { k(b.c) } else { line.k1 };
            let (x0, mut x1) = (l.x + line.xs[s - line.k0], l.x + line.xs[e.max(s) - line.k0]);
            // Show that the paragraph mark is selected too.
            if l.para < b.p && e == line.k1 && l.li + 1 == l.lay.lines.len() {
                x1 += 5.0;
            }
            if x1 > x0 {
                out.push((l.page, x0, l.y, x1 - x0, line.h));
            }
        }
        out
    }

    pub fn text_range(&self, a: Pos, b: Pos) -> String {
        let mut s = String::new();
        for q in a.p..=b.p {
            let t = self.para(q).text();
            let n = t.chars().count();
            let (x, y) = (if q == a.p { a.c } else { 0 }, if q == b.p { b.c } else { n });
            if q > a.p {
                s.push('\n');
            }
            s.extend(t.chars().skip(x).take(y.saturating_sub(x)).filter(|c| *c != '\u{fffc}').map(|c| if matches!(c, '\u{c}' | '\u{b}') { '\n' } else { c }));
        }
        s
    }

    pub fn copy(&mut self) -> String {
        let (a, b) = self.sel();
        let mut ps = vec![];
        for q in a.p..=b.p {
            let mut p = self.para(q).as_ref().clone();
            let n = p.len();
            let j = p.split_at(if q == b.p { b.c } else { n });
            p.runs.truncate(j);
            let i = p.split_at(if q == a.p { a.c } else { 0 });
            p.runs.drain(..i);
            // Markers such as bookmarks and field codes must not be duplicated.
            p.runs.retain(|r| r.obj.as_ref().is_none_or(|o| o.solid()));
            // Text copied from a tracked change is plain text.
            p.runs.retain(|r| !matches!(crate::paginate::change(r), Some((2, _))));
            p.runs.iter_mut().for_each(|r| r.wrap.retain(|w| !is_change(w)));
            Rc::make_mut(&mut p.pr.extra).retain(|e| e.0 != "w:sectPr");
            ps.push(p);
        }
        let t = self.text_range(a, b);
        self.clip = Some((t.clone(), ps));
        t
    }

    pub fn paste(&mut self, text: &str) {
        let norm = |s: &str| s.replace("\r\n", "\n");
        match self.clip.clone() {
            Some((t, ps)) if norm(text) == t => {
                self.snap(false);
                self.cut_sel();
                self.put_paras(ps, false);
                self.refresh();
            }
            _ => self.insert(text, false),
        }
    }

    /// Put copied paragraphs at the caret. `whole`: the last one is a complete paragraph too.
    fn put_paras(&mut self, ps: Vec<Para>, whole: bool) {
        let n = ps.len();
        let tag = self.track_tag("ins");
        for (i, src) in ps.into_iter().enumerate() {
            if i > 0 {
                self.split_para();
            }
            let at = self.head;
            let add: usize = src.len();
            let empty = self.para(at.p).is_empty();
            let q = self.para_mut(at.p);
            if empty && (whole || (n > 1 || q.pr == PPr::default()) && i + 1 < n.max(2)) {
                q.pr = src.pr.clone();
            }
            let k = q.split_at(at.c);
            let tagged = src.runs.into_iter().map(|mut r| {
                r.wrap = Self::new_wrap(r.wrap, tag.as_ref());
                r
            });
            q.runs.splice(k..k, tagged);
            q.tidy();
            self.caret(Pos { p: at.p, c: at.c + add });
        }
    }

    pub fn delete_sel(&mut self) {
        if self.has_sel() {
            self.snap(false);
            self.cut_sel();
            self.refresh();
        }
    }

    fn patch(r: &mut RPr, k: &str, v: &Value) {
        let b = v.as_bool();
        let s = v.as_str().map(S::from);
        let f = v.as_f64().map(|v| v as f32);
        match k {
            "b" => (r.b, r.b_cs) = (b, b),
            "i" => (r.i, r.i_cs) = (b, b),
            "u" => (r.u, r.ul, r.uc) = (b, None, None),
            // The style of the underline: "single", "double", "wave"...
            "ul" => (r.u, r.ul) = (Some(s.is_some()), s.filter(|s| s.as_ref() != "single")),
            "uc" => r.uc = s,
            "strike" => (r.strike, r.dstrike) = (b, None),
            "dstrike" => (r.dstrike, r.strike) = (b, None),
            "caps" => r.caps = v.as_u64().map(|v| v as u8),
            "sp" => r.sp = f.filter(|f| *f != 0.0),
            "hidden" => r.hidden = b.filter(|b| *b),
            "font" => (r.font, r.font_cs) = (s.clone(), s),
            "size" => (r.size, r.size_cs) = (f, f),
            "color" => r.color = s,
            "hl" => r.hl = s,
            "va" => r.va = v.as_i64().map(|v| v as i8),
            "clear" => *r = RPr { extra: r.extra.clone(), ..Default::default() },
            _ => {}
        }
    }

    /// Apply {"b":true} style patches to the selection, or to the next typed text.
    pub fn format(&mut self, patch: &Value) {
        let Some(map) = patch.as_object() else { return };
        let (mut a, mut b) = self.sel();
        if a == b {
            // A caret in the middle of a word formats that word, as in Word.
            let (s, e) = self.word_at(a);
            let word: String = self.para(a.p).text().chars().skip(s.c).take(e.c - s.c).collect();
            if s.c < a.c && a.c < e.c && word.chars().any(char::is_alphanumeric) {
                (a, b) = (s, e);
            }
        }
        if a == b && !self.para(a.p).is_empty() {
            let mut r = self.pending.clone().unwrap_or_else(|| self.para(a.p).pr_at(a.c));
            map.iter().for_each(|(k, v)| Self::patch(&mut r, k, v));
            self.pending = Some(r);
            return;
        }
        self.snap(false);
        let tag = self.track_tag("rPrChange");
        for q in a.p..=b.p {
            let n = self.para(q).len();
            let (s, e) = (if q == a.p { a.c } else { 0 }, if q == b.p { b.c } else { n });
            let p = self.para_mut(q);
            let i = p.split_at(s);
            let j = p.split_at(e);
            for r in &mut p.runs[i..j] {
                if let Some(t) = &tag {
                    note_format(&mut r.pr, t);
                }
                map.iter().for_each(|(k, v)| Self::patch(&mut r.pr, k, v));
            }
            if s == 0 && e == n {
                map.iter().for_each(|(k, v)| Self::patch(&mut p.pr.mark, k, v));
            }
            p.tidy();
        }
        self.refresh();
    }

    pub fn format_para(&mut self, patch: &Value) {
        let Some(map) = patch.as_object() else { return };
        self.snap(false);
        let (a, b) = self.sel();
        for q in a.p..=b.p {
            let (cur, _) = self.doc.resolve_p(&self.para(q).pr);
            let p = self.para_mut(q);
            for (k, v) in map {
                if Self::patch_para(&mut p.pr, k, v) {
                    continue;
                }
                let f = v.as_f64().map(|v| v as f32);
                match k.as_str() {
                    "indent" => {
                        let d = f.unwrap_or(0.0);
                        match (p.pr.num, d) {
                            (Some((id, lv)), d) if id != 0 => p.pr.num = Some((id, if d > 0.0 { (lv + 1).min(8) } else { lv.saturating_sub(1) })),
                            _ => p.pr.left = Some((cur.left.unwrap_or(0.0) + d).max(0.0)),
                        }
                    }
                    "list" => {
                        let id = v.as_i64().unwrap_or(0) as i32;
                        let on = cur.num.is_some_and(|n| n.0 == id);
                        let styled = cur.num.is_some() && p.pr.num.is_none();
                        p.pr.num = if id == 0 || on { styled.then_some((0, 0)) } else { Some((id, cur.num.map_or(0, |n| n.1))) };
                        p.pr.left = None;
                        p.pr.first = None;
                    }
                    "style" => {
                        // A list the user chose stays, unless the style brings its own.
                        let was = p.pr.clone();
                        p.pr = PPr { style: v.as_str().filter(|s| !s.is_empty()).map(S::from), align: was.align, extra: was.extra, shd: was.shd, bdr: was.bdr, ..Default::default() };
                        for r in &mut p.runs {
                            r.pr = RPr { u: r.pr.u, i: r.pr.i, i_cs: r.pr.i_cs, extra: r.pr.extra.clone(), va: r.pr.va, style: r.pr.style.clone(), ..Default::default() };
                        }
                    }
                    _ => {}
                }
            }
            p.ver = next_ver();
        }
        self.refresh();
    }

    /// Thai text tools and case tools on the selection (or the whole document).
    pub fn transform(&mut self, what: &str) -> usize {
        let f: fn(&str) -> String = match what {
            "thaidigits" => thai::to_thai_digits,
            "arabicdigits" => thai::to_arabic_digits,
            "normalize" => thai::normalize,
            "layout" => thai::swap_layout,
            "upper" => |s| s.to_uppercase(),
            "lower" => |s| s.to_lowercase(),
            "title" => thai::title_case,
            _ => return 0,
        };
        let (a, b) = if self.has_sel() { self.sel() } else { (Pos::default(), Pos { p: self.count() - 1, c: self.para(self.count() - 1).len() }) };
        let had = self.has_sel();
        self.snap(false);
        let mut changed = 0;
        let mut end = b;
        for q in a.p..=b.p {
            let n = self.para(q).len();
            let (s, e) = (if q == a.p { a.c } else { 0 }, if q == b.p { b.c } else { n });
            let mut p = self.para(q).as_ref().clone();
            let i = p.split_at(s);
            let j = p.split_at(e);
            let mut hit = false;
            for r in p.runs[i..j].iter_mut().filter(|r| r.obj.is_none()) {
                let t = f(&r.text);
                if t != r.text {
                    r.text = t;
                    hit = true;
                }
            }
            if hit {
                changed += 1;
                let len: usize = p.runs[i..j].iter().map(|r| r.len()).sum();
                p.tidy();
                *self.para_mut(q) = p;
                if q == b.p {
                    end.c = s + len;
                }
            }
        }
        if changed == 0 {
            self.undo.pop();
            return 0;
        }
        self.reindex();
        if had {
            self.anchor = a;
            self.head = self.clamp(end);
        }
        self.refresh();
        changed
    }

    pub fn find(&self, q: &str, case: bool) -> Vec<(Pos, Pos)> {
        let fold = |s: &str| -> Vec<char> { s.chars().map(|c| if case { c } else { c.to_lowercase().next().unwrap_or(c) }).collect() };
        let q = fold(q);
        let mut out = vec![];
        if q.is_empty() {
            return out;
        }
        for p in 0..self.count() {
            let t = fold(&self.para(p).text());
            let mut i = 0;
            while i + q.len() <= t.len() {
                if t[i..i + q.len()] == q[..] {
                    out.push((Pos { p, c: i }, Pos { p, c: i + q.len() }));
                    i += q.len();
                } else {
                    i += 1;
                }
            }
        }
        out
    }

    pub fn replace_all(&mut self, q: &str, with: &str, case: bool) -> usize {
        let hits = self.find(q, case);
        if hits.is_empty() {
            return 0;
        }
        self.snap(false);
        let with: String = Self::clean(with).replace('\n', " ");
        for (a, b) in hits.iter().rev() {
            let pr = self.para(a.p).pr_at(a.c + 1);
            let p = self.para_mut(a.p);
            let i = p.split_at(a.c);
            let j = p.split_at(b.c);
            let wrap = p.runs[i].wrap.clone();
            p.runs.splice(i..j, [Run { text: with.clone(), pr, obj: None, wrap }]);
            p.tidy();
        }
        self.reindex();
        self.anchor = self.head;
        self.refresh();
        hits.len()
    }

    pub fn insert_image(&mut self, bytes: Vec<u8>) -> Result<(), String> {
        let img = image::load_from_memory(&bytes).map_err(|_| "เปิดรูปนี้ไม่ได้ (รองรับ PNG และ JPEG)")?;
        let ext = if bytes.starts_with(b"\x89PNG") { "png" } else { "jpeg" };
        let page = self.section();
        let room = (self.room(), (page.h - page.top - page.bottom) * 0.9);
        let (w, h) = (img.width() as f32 * 0.75, img.height() as f32 * 0.75);
        let k = (room.0 / w).min(room.1 / h).min(1.0);
        let (w, h) = (w * k, h * k);
        self.snap(false);
        self.cut_sel();
        let media = Rc::make_mut(&mut self.doc.media);
        let id = media.len();
        media.push(Media { name: format!("media/kradat{}.{ext}", next_ver()), bytes: Rc::new(bytes) });
        let obj = Obj { kind: ObjKind::Image { media: id }, w, h, ..Obj::raw("", docx::picture_xml(id, w, h)) };
        self.insert_obj(obj);
        Ok(())
    }

    fn insert_obj(&mut self, obj: Obj) {
        let at = self.head;
        let wrap = Self::new_wrap(vec![], self.track_tag("ins").as_ref());
        let pr = if obj.solid() && !matches!(obj.kind, ObjKind::Math { .. }) { RPr::default() } else { RPr { va: None, u: None, ..self.para(at.p).pr_at(at.c) } };
        let p = self.para_mut(at.p);
        let k = p.split_at(at.c);
        p.runs.insert(k, Run { text: "\u{fffc}".into(), pr, obj: Some(Rc::new(obj)), wrap });
        p.tidy();
        self.caret(Pos { p: at.p, c: at.c + 1 });
        self.refresh();
    }

    /// Change the selected picture or shape.
    pub(super) fn edit_obj(&mut self, f: impl FnOnce(&mut Obj)) -> bool {
        let (a, _) = self.sel();
        let Some(o) = self.obj_at(a).filter(|o| o.solid()) else { return false };
        let mut n = o.as_ref().clone();
        f(&mut n);
        docx::sync(&mut n);
        self.snap(false);
        let p = self.para_mut(a.p);
        let i = p.split_at(a.c);
        p.runs[i].obj = Some(Rc::new(n));
        p.ver = next_ver();
        self.refresh();
        true
    }

    fn cell_at(&self) -> Option<(usize, usize, usize)> {
        let l = self.index[self.head.p];
        l.cell.map(|c| (l.b, c.0, c.1))
    }

    fn goto_cell(&mut self, b: usize, r: usize, c: usize) {
        if let Some(p) = self.index.iter().position(|l| l.b == b && l.cell.is_some_and(|x| x.0 == r && x.1 == c)) {
            let at = self.uncover(Pos { p, c: 0 }, Some(self.head.p));
            self.caret(at);
        }
    }

    fn new_table(&self, rows: usize, cols: usize) -> Table {
        let w = self.room() / cols as f32;
        let sides = ["top", "left", "bottom", "right", "insideH", "insideV"].map(|s| format!("<w:{s} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>")).concat();
        let cell = || Cell { paras: vec![CellItem::P(Rc::new(Para::new(PPr::default(), vec![])))], span: 1, vmerge: 0, fill: None, pr_xml: vec![], bd: [0; 4] };
        Table {
            ver: next_ver(),
            cols: vec![w; cols],
            rows: (0..rows).map(|_| Row { cells: (0..cols).map(|_| cell()).collect(), pr_xml: String::new(), min_h: 0.0 }).collect(),
            pr_xml: format!("<w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/><w:tblInd w:w=\"0\" w:type=\"dxa\"/><w:tblBorders>{sides}</w:tblBorders><w:tblLayout w:type=\"fixed\"/><w:tblCellMar><w:left w:w=\"108\" w:type=\"dxa\"/><w:right w:w=\"108\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr>"),
            border: Some((0.5, "000000".into())),
            indent: 0.0,
            center: false,
        }
    }

    pub fn insert_table(&mut self, rows: usize, cols: usize) {
        let (rows, cols) = (rows.clamp(1, 200), cols.clamp(1, 30));
        self.snap(false);
        // Selected text stays: the table goes below it.
        self.caret(self.sel().1);
        let at = self.index[self.head.p];
        let t = self.new_table(rows, cols);
        // Below the current paragraph, or in its place when it is empty; after the table when inside one.
        let b = if at.cell.is_none() && self.para(self.head.p).is_empty() { at.b } else { at.b + 1 };
        self.doc.blocks.insert(b, Block::T(Rc::new(t)));
        if !matches!(self.doc.blocks.get(b + 1), Some(Block::P(_))) {
            self.doc.blocks.insert(b + 1, Block::P(Rc::new(Para::new(PPr::default(), vec![]))));
        }
        self.reindex();
        self.goto_cell(b, 0, 0);
        self.refresh();
    }

    pub fn table_op(&mut self, op: &str) -> Result<(), String> {
        let Some((b, r, c)) = self.cell_at() else { return Err("วางเคอร์เซอร์ในตารางก่อน".into()) };
        let Block::T(t) = &self.doc.blocks[b] else { return Ok(()) };
        let merged = t.rows.iter().any(|r| r.cells.iter().any(|c| c.span > 1 || c.vmerge > 0) || r.cells.len() != t.cols.len());
        if merged && matches!(op, "colleft" | "colright" | "delcol") {
            return Err("ตารางนี้มีช่องที่ผสานกัน ให้แยกช่องก่อนเพิ่มหรือลบคอลัมน์".into());
        }
        if t.rows[r].cells.iter().any(|c| c.vmerge > 0) && matches!(op, "delrow" | "rowabove" | "rowbelow") {
            return Err("แถวนี้มีช่องที่ผสานข้ามแถว ให้แยกช่องก่อนเพิ่มหรือลบแถว".into());
        }
        self.snap(false);
        let Block::T(t) = &mut self.doc.blocks[b] else { return Ok(()) };
        let t = Rc::make_mut(t);
        t.ver = next_ver();
        let blank = |src: &Cell| {
            let pr = src.paras.iter().find_map(|p| if let CellItem::P(p) = p { Some(p.pr.clone()) } else { None }).unwrap_or_default();
            Cell { paras: vec![CellItem::P(Rc::new(Para::new(pr, vec![])))], ..src.clone() }
        };
        let (mut gr, mut gc) = (r, c);
        let mut gone = false;
        match op {
            "rowabove" | "rowbelow" => {
                let row = Row { cells: t.rows[r].cells.iter().map(blank).collect(), ..t.rows[r].clone() };
                gr = r + (op == "rowbelow") as usize;
                t.rows.insert(gr, row);
            }
            "colleft" | "colright" => {
                gc = c + (op == "colright") as usize;
                let total: f32 = t.cols.iter().sum();
                t.cols.insert(gc, t.cols[c]);
                let k = total / t.cols.iter().sum::<f32>();
                t.cols.iter_mut().for_each(|w| *w *= k);
                for row in &mut t.rows {
                    let n = blank(&row.cells[c]);
                    row.cells.insert(gc, n);
                }
            }
            "delrow" => {
                t.rows.remove(r);
                gr = r.min(t.rows.len().saturating_sub(1));
                gone = t.rows.is_empty();
            }
            "delcol" => {
                t.cols.remove(c);
                t.rows.iter_mut().for_each(|r| {
                    r.cells.remove(c);
                });
                gc = c.min(t.cols.len().saturating_sub(1));
                gone = t.cols.is_empty();
            }
            "deltable" => gone = true,
            _ => {}
        }
        if gone {
            self.doc.blocks.remove(b);
            self.reindex();
            let p = self.index.iter().position(|l| l.b >= b).unwrap_or(0);
            self.caret(Pos { p, c: 0 });
        } else {
            self.reindex();
            self.goto_cell(b, gr, gc);
        }
        self.refresh();
        Ok(())
    }

    pub fn cell_fill(&mut self, color: Option<&str>) {
        let (a, z) = self.sel();
        if self.cell_at().is_none() {
            return;
        }
        self.snap(false);
        for q in a.p..=z.p {
            let l = self.index[q];
            if let (Some((r, c, _)), Block::T(t)) = (l.cell, &mut self.doc.blocks[l.b]) {
                Rc::make_mut(t).rows[r].cells[c].fill = color.map(Into::into);
            }
        }
        self.refresh();
    }

    /// Tab: next table cell (adds a row at the end), list level, or a tab character.
    pub fn tab(&mut self, back: bool) {
        if let Some((b, r, c)) = self.cell_at() {
            let Block::T(t) = &self.doc.blocks[b] else { return };
            let n = t.rows[r].cells.len();
            let last = r + 1 == t.rows.len() && c + 1 == n;
            let prev = if c > 0 { Some((r, c - 1)) } else { r.checked_sub(1).map(|r| (r, t.rows[r].cells.len() - 1)) };
            if back {
                if let Some((r, c)) = prev {
                    self.goto_cell(b, r, c);
                }
            } else if last {
                if self.table_op("rowbelow").is_ok() {
                    self.goto_cell(b, r + 1, 0);
                }
            } else if c + 1 < n {
                self.goto_cell(b, r, c + 1);
            } else {
                self.goto_cell(b, r + 1, 0);
            }
            self.typing = false;
            return;
        }
        let (cur, _) = self.doc.resolve_p(&self.para(self.head.p).pr);
        if cur.num.is_some_and(|n| n.0 != 0) && (self.head.c == 0 || self.has_sel()) || back {
            self.format_para(&json!({"indent": if back { -36.0 } else { 36.0 }}));
        } else {
            self.insert("\t", false);
        }
    }

    pub fn state(&self) -> Value {
        let (a, b) = self.sel();
        let p = self.para(self.head.p);
        let (pp, base) = self.doc.resolve_p(&p.pr);
        let raw = self.pending.clone().unwrap_or_else(|| if a == b { p.pr_at(self.head.c) } else { self.para(a.p).pr_at(a.c + 1) });
        let r = self.doc.resolve_r(&raw, &base);
        let (x, y, h, page) = self.caret_box(self.head);
        let sec = self.section();
        let mut v = json!({
            "pages": self.pages.under.len(), "w": sec.w, "h": sec.h, "geo": self.pages.geo,
            "margins": [sec.top, sec.right, sec.bottom, sec.left],
            "caret": [page, x, y, h], "sel": a != b,
            "a": [self.anchor.p, self.anchor.c], "b": [self.head.p, self.head.c],
            "undo": !self.undo.is_empty(), "redo": !self.redo.is_empty(),
            "font": r.font_cs.clone().or(r.font.clone()).unwrap_or_else(|| "Times New Roman".into()).to_string(),
            "size": r.size_cs.or(r.size).unwrap_or(10.0),
            "bold": r.b.or(r.b_cs).unwrap_or(false), "italic": r.i.or(r.i_cs).unwrap_or(false),
            "u": r.u.unwrap_or(false), "strike": r.strike.unwrap_or(false), "va": r.va.unwrap_or(0),
            "color": r.color.as_deref().filter(|c| *c != "auto").unwrap_or("000000"),
            "hl": r.hl.as_deref().filter(|c| *c != "none"),
            "align": match pp.align { Some(Al::Center) => "center", Some(Al::Right) => "right", Some(Al::Justify) => "justify", Some(Al::Thai) => "thai", _ => "left" },
            "line": pp.line.filter(|l| l.1 == 0).map(|l| l.0), "exact": pp.line.filter(|l| l.1 == 1).map(|l| l.0),
            "left": pp.left.unwrap_or(0.0), "right": pp.right.unwrap_or(0.0), "newpage": pp.page_break.unwrap_or(false),
            "link": self.link(), "toc": self.has_toc(),
            "before": pp.before.unwrap_or(0.0), "after": pp.after.unwrap_or(0.0), "first": pp.first.unwrap_or(0.0),
            "list": pp.num.map_or(0, |n| n.0),
            "style": p.pr.style.as_deref().or(self.doc.default_style()).unwrap_or(""),
            "inTable": self.cell_at().is_some(),
        });
        self.more_state(&mut v, &pp, &r, &sec);
        v
    }

    pub fn styles(&self) -> Value {
        self.doc.style_order.iter().filter_map(|s| self.doc.styles.get(s)).map(|s| {
            let r = self.doc.style_chain(Some(&s.id)).1.over(&self.doc.def_rpr);
            json!([s.id, s.name, {"font": r.font_cs.or(r.font).as_deref(), "size": r.size_cs.or(r.size), "color": r.color.as_deref(), "b": r.b == Some(true), "i": r.i == Some(true)}])
        }).collect()
    }

    /// Headings for the outline pane: [paragraph, level, text]
    pub fn outline(&self) -> Value {
        let mut v = vec![];
        for p in 0..self.count() {
            let q = self.para(p);
            let name = q.pr.style.as_deref().and_then(|s| self.doc.styles.get(s)).map(|s| s.name.to_lowercase()).unwrap_or_default();
            let lv = if name == "title" { Some(0) } else { name.strip_prefix("heading ").and_then(|n| n.parse::<u8>().ok()) };
            if let Some(lv) = lv.filter(|_| !q.is_empty()) {
                v.push(json!([p, lv, q.text().replace('\u{fffc}', ""), self.pages.lines[self.pages.start[p]].page]));
            }
        }
        Value::Array(v)
    }

    pub fn stats(&self) -> Value {
        let (mut words, mut chars) = (0, 0);
        for p in 0..self.count() {
            let t = self.para(p).text();
            words += thai::count_words(&t);
            chars += t.chars().filter(|c| *c >= ' ' && *c != '\u{fffc}').count();
        }
        json!({"words": words, "chars": chars, "paras": self.count()})
    }

    pub fn page_json(&self, page: usize) -> String {
        if page >= self.pages.under.len() {
            return "[]".into();
        }
        layout::items_json(&self.pages.items(page))
    }

    pub fn obj_info(&self, id: usize) -> Value {
        match self.pages.objs.get(id).map(|o| &o.kind) {
            Some(ObjKind::Raw { label }) if label.is_empty() => Value::Null,
            Some(ObjKind::Image { media }) => json!({"image": media}),
            Some(ObjKind::Raw { label }) => json!({"label": label}),
            _ => Value::Null,
        }
    }
}
