//! Things put into the text: shapes, text boxes, equations, notes, captions, references, cover pages.
//! Also the one entry point the page uses for everything beyond plain editing.
use super::design::{fields, num};
use super::*;
use crate::xml::{self, esc};

/// Every paragraph of a document, also those in tables, notes, headers and shapes.
pub fn each_para(d: &Doc, f: &mut dyn FnMut(&Para)) {
    fn para(p: &Para, f: &mut dyn FnMut(&Para)) {
        f(p);
        for r in &p.runs {
            if let Some(ObjKind::Shape(s)) = r.obj.as_ref().map(|o| &o.kind) {
                s.paras.iter().for_each(|p| para(p, f));
            }
        }
    }
    fn list(v: &[Block], f: &mut dyn FnMut(&Para)) {
        for b in v {
            match b {
                Block::P(p) => para(p, f),
                Block::T(t) => t.rows.iter().flat_map(|r| &r.cells).flat_map(|c| &c.paras).for_each(|p| if let CellItem::P(p) = p { para(p, f) }),
                Block::Raw(r) => list(&r.2, f),
            }
        }
    }
    [&d.blocks, &d.header, &d.footer].into_iter().for_each(|v| list(v, f));
    d.notes.iter().for_each(|n| list(&n.blocks, f));
}

fn run(t: &str, pr: &RPr) -> Run {
    Run { text: t.into(), pr: pr.clone(), ..Default::default() }
}

/// A field with its result.
fn field(instr: &str, text: &str, pr: &RPr) -> Vec<Run> {
    vec![
        extra::raw(&format!("<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> {} </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r>", esc(instr))),
        run(text, pr),
        extra::raw("<w:r><w:fldChar w:fldCharType=\"end\"/></w:r>"),
    ]
}

fn bookmark_name(r: &Run) -> Option<(String, String)> {
    let o = r.obj.as_ref().filter(|o| o.xml.starts_with("<w:bookmarkStart"))?;
    let e = xml::parse(o.xml.as_bytes()).ok()?;
    Some((e.attr("w:name")?.to_string(), e.attr("w:id")?.to_string()))
}

fn seq_name(instr: &str) -> Option<&str> {
    let r = instr.strip_prefix("SEQ ")?.trim_start();
    r.split(" \\").next().map(|s| s.trim().trim_matches('"'))
}

impl Editor {
    // ---- pictures and shapes ----

    /// The selected object with its box on the page.
    pub(super) fn obj_state(&self) -> Value {
        let (a, b) = self.sel();
        if a.p != b.p || b.c != a.c + 1 {
            return Value::Null;
        }
        let Some(o) = self.obj_at(a).filter(|o| o.solid()) else { return Value::Null };
        let Some(s) = self.pages.spots.iter().find(|s| s.para == a.p && s.c == a.c) else { return Value::Null };
        let alt = o.xml.split("<wp:docPr").nth(1).and_then(|x| x.split('>').next()).and_then(|x| x.split(" descr=\"").nth(1)).and_then(|x| x.split('"').next()).unwrap_or("").to_string();
        let mut v = json!({
            "box": [s.page, s.x, s.y, s.w, s.h], "w": o.w, "h": o.h, "rot": o.rot, "alt": alt,
            "wrap": o.pos.as_ref().map_or("inline", |p| match p.wrap { Wrap::Square => "square", Wrap::TopBottom => "topbottom", Wrap::Front => "front", Wrap::Behind => "behind" }),
        });
        match &o.kind {
            ObjKind::Shape(s) => {
                let first = s.paras.first();
                let pr = first.map(|p| p.runs.first().map_or(p.pr.mark.plain(), |r| r.pr.clone())).unwrap_or_default();
                let full = self.doc.resolve_r(&pr, &self.doc.resolve_p(&first.map(|p| p.pr.clone()).unwrap_or_default()).1);
                v["kind"] = json!("shape");
                v["geo"] = json!(s.geo);
                v["straight"] = json!(crate::art::is_line(&s.geo));
                v["fill"] = json!(s.fill.as_deref());
                v["line"] = json!(s.line.as_ref().map(|l| json!({"color": l.0.to_string(), "w": l.1, "dash": l.2, "head": l.3, "tail": l.4})));
                v["valign"] = json!(s.valign);
                v["text"] = json!(s.paras.iter().map(|p| p.text().replace('\u{fffc}', "")).collect::<Vec<_>>().join("\n"));
                v["align"] = json!(match first.and_then(|p| p.pr.align) { Some(Al::Center) => "center", Some(Al::Right) => "right", _ => "left" });
                v["inset"] = json!(s.inset);
                v["ts"] = json!({"font": full.font_cs.or(full.font).as_deref().unwrap_or("Times New Roman"), "size": full.size_cs.or(full.size).unwrap_or(10.0), "color": full.color.or(s.ink.clone()).as_deref().unwrap_or("000000"), "b": full.b == Some(true)});
            }
            ObjKind::Math { src } => {
                v["kind"] = json!("math");
                v["src"] = json!(src);
            }
            _ => v["kind"] = json!("image"),
        }
        v
    }

    fn select_new(&mut self, o: Obj) {
        self.insert_obj(o);
        let at = self.head;
        self.anchor = Pos { p: at.p, c: at.c - 1 };
    }

    fn shape_paras(old: &[Rc<Para>], text: &str, patch: &Value, align: Option<Al>) -> Vec<Rc<Para>> {
        Self::clean(text)
            .split('\n')
            .enumerate()
            .map(|(i, t)| {
                let src = old.get(i).or(old.last());
                let mut pr = src.map(|p| p.pr.clone()).unwrap_or_default();
                let mut rp = src.map(|p| p.runs.iter().find(|r| r.obj.is_none()).map_or(p.pr.mark.plain(), |r| r.pr.clone())).unwrap_or_default();
                patch.as_object().into_iter().flatten().for_each(|(k, v)| Self::patch(&mut rp, k, v));
                pr.align = align.or(pr.align);
                pr.mark = rp.clone();
                match src.filter(|p| p.text() == t && !t.is_empty()) {
                    // Untouched lines keep their mixed formatting.
                    Some(p) => {
                        let mut q = p.as_ref().clone();
                        q.pr = pr;
                        for r in &mut q.runs {
                            patch.as_object().into_iter().flatten().for_each(|(k, v)| Self::patch(&mut r.pr, k, v));
                        }
                        q.tidy();
                        Rc::new(q)
                    }
                    None => Rc::new(Para::new(pr, if t.is_empty() { vec![] } else { vec![run(t, &rp)] })),
                }
            })
            .collect()
    }

    /// {geo, w, h, fill, line, lw, text, ts, align, valign, wrap, inset}
    fn add_shape(&mut self, v: &Value) {
        let geo = v["geo"].as_str().unwrap_or("rect");
        let room = self.room();
        let (w, h) = (num(v, "w").unwrap_or(120.0).clamp(1.0, room.max(20.0)), num(v, "h").unwrap_or(80.0));
        let straight = crate::art::is_line(geo);
        let al = match v["align"].as_str() {
            Some("center") => Some(Al::Center),
            Some("right") => Some(Al::Right),
            _ => None,
        };
        let s = Shape {
            geo: geo.into(),
            flip: (v["flip"] == "h", v["flip"] == "v"),
            fill: v["fill"].as_str().map(Into::into),
            line: v["line"].as_str().map(|c| (c.into(), num(v, "lw").unwrap_or(1.0), v["dash"].as_u64().unwrap_or(0) as u8, v["head"] == true, v["tail"] == true)),
            paras: if straight { vec![] } else { Self::shape_paras(&[], v["text"].as_str().unwrap_or(""), &v["ts"], al) },
            inset: num(v, "inset").map_or([7.2, 3.6, 7.2, 3.6], |i| [i; 4]),
            valign: v["valign"].as_u64().unwrap_or(0) as u8,
            ink: None,
        };
        let wrap = match v["wrap"].as_str() {
            Some("inline") => None,
            Some("square") => Some(Wrap::Square),
            Some("behind") => Some(Wrap::Behind),
            Some("topbottom") => Some(Wrap::TopBottom),
            _ => Some(Wrap::Front),
        };
        let pos = wrap.filter(|_| self.cell_at().is_none()).map(|wrap| Rc::new(Anchor { wrap, h: ("column".into(), Place::At(num(v, "x").unwrap_or((room - w) / 2.0))), v: ("paragraph".into(), Place::At(num(v, "y").unwrap_or(6.0))), dist: [0.0, 0.0, 9.0, 9.0] }));
        let mut o = Obj { kind: ObjKind::Shape(Rc::new(s)), w, h, pos, ..Obj::raw("", docx::shape_xml(geo)) };
        docx::sync(&mut o);
        self.snap(false);
        self.caret(self.sel().1);
        self.select_new(o);
    }

    fn spot(&self) -> Option<crate::paginate::Spot> {
        let a = self.sel().0;
        self.pages.spots.iter().find(|s| s.para == a.p && s.c == a.c).cloned()
    }

    fn top_of(&self, p: usize) -> (usize, f32) {
        let l = &self.pages.lines[self.pages.start[p]];
        (l.page, l.y)
    }

    fn obj_set(&mut self, v: &Value) -> Result<Value, String> {
        let spot = self.spot().ok_or("เลือกรูปหรือรูปร่างก่อน")?;
        let (_, y0) = self.top_of(spot.para);
        let cell = self.cell_at().is_some();
        if v["wrap"].as_str().is_some_and(|w| w != "inline") && cell {
            return Err("รูปในตารางต้องอยู่แนวเดียวกับข้อความ".into());
        }
        let done = self.edit_obj(|o| {
            (o.w, o.h) = (num(v, "w").unwrap_or(o.w).clamp(0.0, 1500.0), num(v, "h").unwrap_or(o.h).clamp(0.0, 1500.0));
            o.rot = num(v, "rot").unwrap_or(o.rot).rem_euclid(360.0);
            if let Some(w) = v["wrap"].as_str() {
                let wrap = match w {
                    "square" => Some(Wrap::Square),
                    "topbottom" => Some(Wrap::TopBottom),
                    "front" => Some(Wrap::Front),
                    "behind" => Some(Wrap::Behind),
                    _ => None,
                };
                o.pos = wrap.map(|wrap| match &o.pos {
                    Some(p) => Rc::new(Anchor { wrap, ..p.as_ref().clone() }),
                    None => Rc::new(Anchor { wrap, h: ("page".into(), Place::At(spot.x)), v: ("paragraph".into(), Place::At(spot.y - y0)), dist: [0.0, 0.0, 9.0, 9.0] }),
                });
            }
            if let (Some(p), true) = (o.pos.as_ref(), v["h_align"].is_string() || v["v_align"].is_string()) {
                let mut p = p.as_ref().clone();
                if let Some(a) = v["h_align"].as_str() {
                    p.h = ("margin".into(), Place::Align(a.into()));
                }
                if let Some(a) = v["v_align"].as_str() {
                    p.v = ("margin".into(), Place::Align(a.into()));
                }
                o.pos = Some(Rc::new(p));
            }
            if let Some(a) = v["alt"].as_str() {
                if let Ok(mut e) = xml::parse(o.xml.as_bytes()) {
                    if let Some(d) = e.find_mut("wp:docPr") {
                        d.set("descr", a);
                    }
                    o.xml = e.xml();
                }
            }
            if let (ObjKind::Math { .. }, Some(src)) = (&o.kind, v["src"].as_str()) {
                o.xml = crate::art::math_xml(src);
                o.kind = ObjKind::Math { src: src.into() };
            }
            let ObjKind::Shape(s) = &o.kind else { return };
            let mut s = s.as_ref().clone();
            if let Some(g) = v["geo"].as_str() {
                s.geo = g.into();
            }
            if !v["fill"].is_null() {
                s.fill = v["fill"].as_str().filter(|f| *f != "none").map(Into::into);
            }
            if v["line"] == "none" {
                s.line = None;
            } else if ["line", "lw", "dash", "head", "tail"].iter().any(|k| !v[*k].is_null()) {
                let mut l = s.line.clone().unwrap_or(("000000".into(), 1.0, 0, false, false));
                l.0 = v["line"].as_str().map_or(l.0, Into::into);
                l.1 = num(v, "lw").unwrap_or(l.1);
                l.2 = v["dash"].as_u64().map_or(l.2, |d| d as u8);
                l.3 = v["head"].as_bool().unwrap_or(l.3);
                l.4 = v["tail"].as_bool().unwrap_or(l.4);
                s.line = Some(l);
            }
            s.flip = (s.flip.0 ^ (v["flip"] == "h"), s.flip.1 ^ (v["flip"] == "v"));
            s.valign = v["valign"].as_u64().map_or(s.valign, |d| d as u8);
            if v["text"].is_string() || v["ts"].is_object() || v["align"].is_string() {
                let al = v["align"].as_str().map(|a| match a { "center" => Al::Center, "right" => Al::Right, _ => Al::Left });
                let text = v["text"].as_str().map_or_else(|| s.paras.iter().map(|p| p.text()).collect::<Vec<_>>().join("\n"), str::to_string);
                s.paras = Self::shape_paras(&s.paras, &text, &v["ts"], al);
            }
            o.kind = ObjKind::Shape(Rc::new(s));
        });
        if done { Ok(Value::Null) } else { Err("เลือกรูปหรือรูปร่างก่อน".into()) }
    }

    /// Put a floating object with its corner at a point of a page.
    fn obj_move(&mut self, page: usize, x: f32, y: f32) -> Result<Value, String> {
        let a = self.sel().0;
        let o = self.obj_at(a).filter(|o| o.solid()).ok_or("เลือกรูปหรือรูปร่างก่อน")?;
        let Some(pos) = o.pos.clone() else { return Err("รูปนี้อยู่ในบรรทัดเดียวกับข้อความ เลือกการตัดข้อความแบบอื่นก่อนจึงจะลากไปวางอิสระได้".into()) };
        // It hangs on the paragraph that starts nearest above the new place, on the same page.
        let home = (0..self.count())
            .filter(|p| self.index[*p].cell.is_none())
            .map(|p| (p, self.top_of(p)))
            .filter(|(_, t)| t.0 == page)
            .min_by(|a, b| {
                let d = |t: f32| if t > y { (t - y) * 3.0 } else { y - t };
                d(a.1 .1).total_cmp(&d(b.1 .1))
            });
        let Some((p, (_, top))) = home else { return Err("หน้านั้นไม่มีย่อหน้าให้รูปเกาะ".into()) };
        let mut n = o.as_ref().clone();
        n.pos = Some(Rc::new(Anchor { h: ("page".into(), Place::At(x)), v: ("paragraph".into(), Place::At(y - top)), ..pos.as_ref().clone() }));
        docx::sync(&mut n);
        self.snap(false);
        let q = self.para_mut(a.p);
        let i = q.split_at(a.c);
        let mut r = q.runs.remove(i);
        q.tidy();
        r.obj = Some(Rc::new(n));
        self.put_run(Pos { p, c: 0 }, r);
        self.anchor = Pos { p, c: 0 };
        self.head = Pos { p, c: 1 };
        self.refresh();
        Ok(Value::Null)
    }

    /// Select the object under a point.
    fn obj_hit(&mut self, page: usize, x: f32, y: f32) -> bool {
        let inside = |s: &&crate::paginate::Spot| {
            let o = &self.pages.objs[s.id];
            let (cx, cy) = (s.x + s.w / 2.0, s.y + s.h / 2.0);
            let (sn, cs) = (-o.rot).to_radians().sin_cos();
            let (dx, dy) = ((x - cx) * cs - (y - cy) * sn, (x - cx) * sn + (y - cy) * cs);
            if s.page != page || dx.abs() > s.w / 2.0 + 3.0 || dy.abs() > s.h / 2.0 + 3.0 {
                return false;
            }
            match &o.kind {
                // A straight line is hit near its stroke only.
                ObjKind::Shape(k) if crate::art::is_line(&k.geo) => {
                    let len = s.w.hypot(s.h).max(1.0);
                    let sign = if k.flip.0 != k.flip.1 { -1.0 } else { 1.0 };
                    (dx * s.h - dy * s.w * sign).abs() / len < 6.0
                }
                _ => true,
            }
        };
        let rank = |s: &&crate::paginate::Spot| ([1, 2, 0][s.layer as usize % 3], s.id);
        let Some(s) = self.pages.spots.iter().filter(inside).max_by_key(rank).cloned() else { return false };
        // Text over something behind it can still be clicked.
        if s.layer == 2 && self.pages.on_page[page].iter().any(|i| {
            let l = &self.pages.lines[*i];
            let k = &l.lay.lines[l.li];
            y >= l.y && y <= l.y + k.h && x >= l.x + k.xs[0] - 2.0 && x <= l.x + k.xs.last().unwrap() + 2.0 && k.k1 > k.k0
        }) {
            return false;
        }
        self.set_sel(Pos { p: s.para, c: s.c }, Pos { p: s.para, c: s.c + 1 });
        true
    }

    // ---- first letter ----

    /// The paragraph with the large first letter at the caret or just before it.
    pub(super) fn drop_para(&self) -> Option<usize> {
        let is = |p: usize| self.para(p).pr.extra.iter().any(|e| e.0 == "w:framePr" && e.1.contains("w:dropCap=\"drop\""));
        let p = self.head.p;
        if is(p) { Some(p) } else { p.checked_sub(1).filter(|q| is(*q) && self.adjacent(*q, p)) }
    }

    fn drop_cap(&mut self, lines: usize) -> Result<Value, String> {
        self.snap(false);
        if let Some(p) = self.drop_para() {
            let q = self.para_mut(p);
            q.runs.iter_mut().for_each(|r| {
                (r.pr.size, r.pr.size_cs) = (None, None);
                Rc::make_mut(&mut r.pr.extra).retain(|e| e.0 != "w:position");
            });
            let mut first = q.runs.clone();
            self.doc.blocks.remove(self.index[p].b);
            self.reindex();
            let q = self.para_mut(p);
            first.append(&mut q.runs);
            q.runs = first;
            q.tidy();
            self.caret(Pos { p, c: 0 });
        }
        if lines == 0 {
            self.refresh();
            return Ok(Value::Null);
        }
        let p = self.head.p;
        let t: Vec<char> = self.para(p).text().chars().collect();
        if self.index[p].cell.is_some() || t.is_empty() || t[0] < '!' || t[0] == '\u{fffc}' {
            self.undo.pop();
            self.refresh();
            return Err("วางเคอร์เซอร์ในย่อหน้าที่ขึ้นต้นด้วยตัวอักษร (นอกตาราง) ก่อน".into());
        }
        self.refresh();
        let n = (1..t.len()).find(|i| !thai::joins(t[i - 1], t[*i])).unwrap_or(t.len());
        let l = &self.pages.lines[self.pages.start[p]];
        let tall = l.lay.lines[0].h * lines as f32;
        let f = crate::fonts::get(l.lay.looks[l.lay.cls[0].look].font);
        let size = (tall / (f.asc + f.desc) * 2.0).round() / 2.0;
        let q = self.para_mut(p);
        let k = q.split_at(n);
        let mut first: Vec<Run> = q.runs.drain(..k).collect();
        first.iter_mut().for_each(|r| (r.pr.size, r.pr.size_cs) = (Some(size), Some(size)));
        q.pr.first = Some(0.0);
        q.tidy();
        let mut pr = PPr { style: q.pr.style.clone(), before: Some(0.0), after: Some(0.0), first: Some(0.0), line: Some((tall, 1)), ..Default::default() };
        pr.put("w:framePr", Some(format!("<w:framePr w:dropCap=\"drop\" w:lines=\"{lines}\" w:hSpace=\"60\" w:wrap=\"around\" w:vAnchor=\"text\" w:hAnchor=\"text\"/>")));
        pr.put("w:keepNext", Some("<w:keepNext/>".into()));
        let b = self.index[p].b;
        self.doc.blocks.insert(b, Block::P(Rc::new(Para::new(pr, first))));
        self.reindex();
        self.caret(Pos { p: p + 1, c: 0 });
        self.refresh();
        Ok(Value::Null)
    }

    // ---- notes ----

    fn note_blocks(&self, end: bool, text: &str) -> Vec<Block> {
        let base = self.doc.resolve_p(&PPr::default()).1;
        let size = (base.size_cs.or(base.size).unwrap_or(16.0) * 0.8).round();
        let small = RPr { size: Some(size), size_cs: Some(size), ..Default::default() };
        let sup = RPr { va: Some(1), ..small.clone() };
        let mark = Obj { kind: ObjKind::NoteMark, ..Obj::raw("", format!("<w:r>{}<w:{}Ref/></w:r>", docx::write_rpr(&sup), if end { "endnote" } else { "footnote" })) };
        Self::clean(text)
            .split('\n')
            .enumerate()
            .map(|(i, t)| {
                let mut runs = vec![];
                if i == 0 {
                    runs.push(Run { text: "\u{fffc}".into(), pr: sup.clone(), obj: Some(Rc::new(mark.clone())), wrap: vec![] });
                    runs.push(run(" ", &small));
                }
                runs.push(run(t, &small));
                let mut p = Para::new(PPr { before: Some(0.0), after: Some(0.0), line: Some((1.0, 0)), mark: small.clone(), ..Default::default() }, runs);
                p.tidy();
                Block::P(Rc::new(p))
            })
            .collect()
    }

    fn note_cmd(&mut self, v: &Value) -> Result<Value, String> {
        let end = v["end"] == true;
        let text = v["text"].as_str().unwrap_or("").trim().to_string();
        if text.is_empty() {
            return Err("พิมพ์ข้อความเชิงอรรถก่อน".into());
        }
        let blocks = self.note_blocks(end, &text);
        self.snap(false);
        let notes = Rc::make_mut(&mut self.doc.notes);
        if let Some(id) = v["id"].as_i64() {
            if let Some(n) = notes.iter_mut().find(|n| n.id == id as i32 && n.end == end) {
                (n.blocks, n.new) = (blocks, true);
            }
            self.refresh();
            return Ok(Value::Null);
        }
        let id = notes.iter().filter(|n| n.end == end).map(|n| n.id).max().unwrap_or(0).max(0) + 1;
        notes.push(Note { id, end, blocks, new: true });
        self.caret(self.sel().1);
        let xml = format!("<w:r><w:rPr><w:vertAlign w:val=\"superscript\"/></w:rPr><w:{}Reference w:id=\"{id}\"/></w:r>", if end { "endnote" } else { "footnote" });
        self.insert_obj(Obj { kind: ObjKind::Note { id, end }, ..Obj::raw("", xml) });
        Ok(json!(id))
    }

    fn note_text(&self, id: i32, end: bool) -> String {
        let Some(n) = self.doc.notes.iter().find(|n| n.id == id && n.end == end) else { return String::new() };
        n.blocks.iter().map(|b| if let Block::P(p) = b { p.text().replace('\u{fffc}', "").trim().to_string() } else { String::new() }).collect::<Vec<_>>().join("\n")
    }

    // ---- captions, bookmarks and references ----

    fn caption(&mut self, v: &Value) -> Result<Value, String> {
        let label = Self::clean(v["label"].as_str().unwrap_or("รูปที่")).trim().to_string();
        let text = Self::clean(v["text"].as_str().unwrap_or("")).replace('\n', " ");
        let above = v["above"] == true;
        let fmt = if v["thai"] == true { "THAIARABIC" } else { "ARABIC" };
        self.snap(false);
        let l = self.index[self.head.p];
        let b = l.b + !above as usize;
        let pr = RPr::default();
        let mut runs = vec![run(&format!("{label} "), &pr)];
        runs.extend(field(&format!("SEQ {} \\* {fmt}", label.replace(' ', "_")), "1", &pr));
        if !text.trim().is_empty() {
            runs.push(run(&format!("  {}", text.trim()), &pr));
        }
        let mut pp = PPr { align: Some(Al::Center), before: Some(3.0), after: Some(6.0), ..Default::default() };
        if above {
            pp.put("w:keepNext", Some("<w:keepNext/>".into()));
        }
        self.doc.blocks.insert(b, Block::P(Rc::new(Para::new(pp, runs))));
        self.reindex();
        let p = self.index.iter().position(|l| l.b == b).unwrap_or(0);
        self.caret(Pos { p, c: self.para(p).len() });
        self.update_fields();
        self.refresh();
        Ok(Value::Null)
    }

    fn bookmarks(&self) -> Vec<(String, Pos, Pos)> {
        let mut open: Vec<(String, String, Pos)> = vec![];
        let mut out = vec![];
        for p in 0..self.count() {
            let mut c = 0;
            for r in &self.para(p).runs {
                if let Some((name, id)) = bookmark_name(r) {
                    open.push((id, name, Pos { p, c }));
                } else if let Some(o) = r.obj.as_ref().filter(|o| o.xml.starts_with("<w:bookmarkEnd")) {
                    let id = xml::parse(o.xml.as_bytes()).ok().and_then(|e| e.attr("w:id").map(str::to_string)).unwrap_or_default();
                    if let Some(k) = open.iter().position(|b| b.0 == id) {
                        let (_, name, a) = open.remove(k);
                        out.push((name, a, Pos { p, c }));
                    }
                }
                c += r.len();
            }
        }
        out.sort_by_key(|b| b.1);
        out
    }

    fn mark_range(&mut self, name: &str, a: Pos, b: Pos) {
        let mut id = 0;
        each_para(&self.doc, &mut |p| p.runs.iter().filter_map(bookmark_name).for_each(|n| id = id.max(n.1.parse().unwrap_or(0))));
        let id = id + 1;
        self.put_run(b, extra::raw(&format!("<w:bookmarkEnd w:id=\"{id}\"/>")));
        self.put_run(a, extra::raw(&format!("<w:bookmarkStart w:id=\"{id}\" w:name=\"{}\"/>", esc(name))));
    }

    fn drop_bookmark(&mut self, name: &str) {
        for p in 0..self.count() {
            let Some(id) = self.para(p).runs.iter().filter_map(bookmark_name).find(|n| n.0 == name).map(|n| n.1) else { continue };
            for q in p..self.count() {
                let gone = |r: &Run| bookmark_name(r).is_some_and(|n| n.0 == name) || r.obj.as_ref().is_some_and(|o| o.xml.starts_with("<w:bookmarkEnd") && o.xml.contains(&format!("w:id=\"{id}\"")));
                if self.para(q).runs.iter().any(&gone) {
                    let z = self.para_mut(q);
                    z.runs.retain(|r| !gone(r));
                    z.tidy();
                }
            }
        }
    }

    pub(super) fn is_caption(&self, p: usize) -> bool {
        fields(self.para(p)).iter().any(|f| seq_name(&f.0).is_some())
    }

    /// What a cross reference can point at.
    fn targets(&self) -> Value {
        let mut v = vec![];
        for h in self.outline().as_array().into_iter().flatten() {
            v.push(json!({"kind": "heading", "p": h[0], "text": h[2]}));
        }
        for p in 0..self.count() {
            if self.is_caption(p) {
                v.push(json!({"kind": "caption", "p": p, "text": self.para(p).text().replace('\u{fffc}', "")}));
            }
        }
        for (n, a, _) in self.bookmarks().into_iter().filter(|b| !b.0.starts_with('_')) {
            v.push(json!({"kind": "bookmark", "p": a.p, "text": n, "name": n}));
        }
        Value::Array(v)
    }

    /// {p, what: "text" | "label" | "page", name}
    fn xref(&mut self, v: &Value) -> Result<Value, String> {
        let p = v["p"].as_u64().unwrap_or(0) as usize;
        if p >= self.count() {
            return Err("ไม่พบปลายทาง".into());
        }
        let what = v["what"].as_str().unwrap_or("text");
        self.snap(false);
        self.caret(self.sel().1);
        let q = self.para(p).clone();
        let end = match what {
            // Up to the number of a caption.
            "label" => fields(&q).iter().find(|f| seq_name(&f.0).is_some()).map_or(q.len(), |f| q.runs[..=f.3].iter().map(|r| r.len()).sum()),
            _ => q.len(),
        };
        let have = self.bookmarks().into_iter().find(|b| b.1.p == p && b.2.p == p && b.0.starts_with("_Ref") && b.2.c + 1 >= end && b.2.c <= end + 1).map(|b| b.0);
        let name = v["name"].as_str().map(str::to_string).or(have.clone()).unwrap_or_else(|| format!("_Ref{}", 100_000_000 + next_ver()));
        let at = self.head;
        let pr = self.para(at.p).pr_at(at.c);
        let instr = if what == "page" { format!("PAGEREF {name} \\h") } else { format!("REF {name} \\h") };
        let q = self.para_mut(at.p);
        let k = q.split_at(at.c);
        q.runs.splice(k..k, field(&instr, "?", &pr));
        q.tidy();
        if v["name"].is_null() && have.is_none() {
            let shift = if at.p == p && at.c <= end { 3 } else { 0 };
            let from = if at.p == p && at.c == 0 { 3 } else { 0 };
            self.mark_range(&name, Pos { p, c: from }, Pos { p, c: end + shift });
        }
        self.refresh();
        self.update_fields();
        self.refresh();
        let end = fields(self.para(at.p)).into_iter().filter(|f| f.0 == instr).map(|f| self.para(at.p).runs[..=f.3].iter().map(|r| r.len()).sum()).find(|e: &usize| *e > at.c).unwrap_or(at.c);
        self.caret(Pos { p: at.p, c: end });
        Ok(Value::Null)
    }

    /// Number captions again and bring references up to date.
    fn update_fields(&mut self) -> usize {
        let mut seq: std::collections::HashMap<String, i32> = Default::default();
        let mut n = 0;
        for round in 0..2 {
            let marks = self.bookmarks();
            for p in 0..self.count() {
                for f in fields(self.para(p)).into_iter().rev().collect::<Vec<_>>() {
                    let word = f.0.split_whitespace().next().unwrap_or("");
                    let name = f.0.split_whitespace().nth(1).unwrap_or("");
                    let new = match word {
                        "SEQ" if round == 0 => {
                            let c = seq.entry(seq_name(&f.0).unwrap_or("").to_string()).or_default();
                            *c += 1;
                            let s = c.to_string();
                            Some(if f.0.contains("THAIARABIC") { thai::to_thai_digits(&s) } else { s })
                        }
                        "REF" | "PAGEREF" if round == 1 => Some(match marks.iter().find(|b| b.0 == name) {
                            Some(b) if word == "REF" => self.text_range(b.1, b.2).replace('\n', " ").trim().to_string(),
                            Some(b) => self.pages.nums.get(self.top_of(b.1.p).0).cloned().unwrap_or_default(),
                            None => "(ไม่พบปลายทาง)".into(),
                        }),
                        _ => None,
                    };
                    let Some(new) = new else { continue };
                    let old: String = self.para(p).runs[f.2..f.3].iter().map(|r| r.text.as_str()).collect();
                    if old != new {
                        let pr = self.para(p).runs[f.2..f.3].iter().find(|r| r.obj.is_none()).map(|r| r.pr.clone()).unwrap_or_default();
                        let q = self.para_mut(p);
                        q.runs.splice(f.2..f.3, [run(&new, &pr)]);
                        q.tidy();
                        n += 1;
                    }
                }
            }
        }
        (self.anchor, self.head) = (self.clamp(self.anchor), self.clamp(self.head));
        n
    }

    fn is_figs(b: &Block, label: Option<&str>) -> bool {
        matches!(b, Block::Raw(r) if r.0.contains(" TOC ") && r.0.contains("\\c &quot;") && label.is_none_or(|l| r.0.contains(&format!("\\c &quot;{}&quot;", esc(l)))))
    }

    fn figs_block(&self, label: &str) -> Option<Block> {
        let key = label.replace(' ', "_");
        let list: Vec<(String, f32, usize)> = (0..self.count())
            .filter(|p| fields(self.para(*p)).iter().any(|f| seq_name(&f.0) == Some(key.as_str())))
            .map(|p| (self.para(p).text(), 0.0, self.top_of(p).0))
            .collect();
        let title = match label {
            "รูปที่" | "ภาพที่" => "สารบัญรูปภาพ".to_string(),
            "ตารางที่" => "สารบัญตาราง".to_string(),
            l => format!("สารบัญ{l}"),
        };
        (!list.is_empty()).then(|| self.list_block(&title, &format!("TOC \\h \\z \\c \"{key}\""), &list))
    }

    fn figs(&mut self, label: &str) -> Result<Value, String> {
        let b = self.figs_block(label).ok_or(format!("ยังไม่มีคำอธิบาย “{label}” แทรกคำอธิบายภาพหรือตารางก่อน"))?;
        self.snap(false);
        let key = label.replace(' ', "_");
        match self.doc.blocks.iter().position(|b| Self::is_figs(b, Some(&key))) {
            Some(i) => self.doc.blocks[i] = b,
            None => {
                let l = self.index[self.head.p];
                self.doc.blocks.insert(l.b + (l.cell.is_some() || self.head.c > 0) as usize, b);
            }
        }
        self.refresh();
        self.refresh_figs();
        Ok(Value::Null)
    }

    fn refresh_figs(&mut self) {
        for _ in 0..2 {
            for i in 0..self.doc.blocks.len() {
                if !Self::is_figs(&self.doc.blocks[i], None) {
                    continue;
                }
                let Block::Raw(r) = &self.doc.blocks[i] else { continue };
                let label = r.0.split("\\c &quot;").nth(1).and_then(|s| s.split("&quot;").next()).unwrap_or("").replace('_', " ");
                if let Some(b) = self.figs_block(&label) {
                    self.doc.blocks[i] = b;
                }
            }
            self.refresh();
        }
    }

    // ---- whole pages ----

    /// {paras: [{t, align, before, after, ...}], band: {color, y, h}}
    fn cover(&mut self, v: &Value) {
        self.snap(false);
        let mut list: Vec<Block> = vec![];
        for (i, p) in v["paras"].as_array().into_iter().flatten().enumerate() {
            let mut q = self.rich_para(p);
            for (k, x) in p.as_object().into_iter().flatten().filter(|e| e.0 != "align") {
                Self::patch_para(&mut q.pr, k, x);
            }
            if i == 0 {
                for b in v["bands"].as_array().into_iter().flatten() {
                    let s = Shape { geo: "rect".into(), fill: b["color"].as_str().map(Into::into), ..Default::default() };
                    let pos = Anchor { wrap: Wrap::Behind, h: ("page".into(), Place::At(num(b, "x").unwrap_or(0.0))), v: ("page".into(), Place::At(num(b, "y").unwrap_or(0.0))), dist: [0.0; 4] };
                    let mut o = Obj { kind: ObjKind::Shape(Rc::new(s)), w: num(b, "w").unwrap_or(self.section().w), h: num(b, "h").unwrap_or(100.0), pos: Some(Rc::new(pos)), ..Obj::raw("", docx::shape_xml("rect")) };
                    docx::sync(&mut o);
                    q.runs.insert(0, Run { text: "\u{fffc}".into(), obj: Some(Rc::new(o)), ..Default::default() });
                }
            }
            list.push(Block::P(Rc::new(q)));
        }
        list.push(Block::P(Rc::new(Para::new(PPr::default(), vec![run("\u{c}", &RPr::default())]))));
        self.doc.blocks.splice(0..0, list);
        if !self.doc.blocks.iter().any(|b| matches!(b, Block::P(p) if p.pr.extra.iter().any(|e| e.0 == "w:sectPr"))) {
            self.title_page(true);
        }
        self.reindex();
        self.caret(Pos { p: 0, c: self.para(0).len() });
        self.refresh();
    }

    /// "at": [page, x, y] moves the object just changed there, as part of the same undo step.
    fn place(&mut self, v: &Value) {
        let Some(at) = v["at"].as_array().filter(|a| a.len() == 3) else { return };
        let f = |i: usize| at[i].as_f64().unwrap_or(0.0) as f32;
        let n = self.undo.len();
        let _ = self.obj_move(f(0) as usize, f(1), f(2));
        self.undo.truncate(n);
    }

    fn view(&mut self, f: impl FnOnce(&mut Doc)) {
        f(&mut self.doc);
        self.cache.clear();
        self.refresh();
    }

    // ---- entry point ----

    pub fn cmd(&mut self, name: &str, v: &Value) -> Result<Value, String> {
        let text = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let id = || v["id"].as_i64().unwrap_or(-1) as i32;
        match name {
            "who" => (self.doc.author, self.date) = (text("name"), text("date")),
            "track" => self.doc.track = v["on"] == true,
            "marks" => self.view(|d| d.marks = v["on"] == true),
            "final" => self.view(|d| d.final_view = v["on"] == true),
            "change" => return self.change_op(&text("op"), v["all"] == true),
            "changes" => return Ok(self.change_list()),
            "comments" => return Ok(self.comment_list()),
            "comment_add" => return self.comment_add(&text("text")),
            "comment_set" => self.comment_set(id(), Some(&text("text"))),
            "comment_del" => self.comment_set(id(), None),

            "break" | "unbreak" | "page" | "cols" | "lines" | "pageborder" | "pagenum" => return self.section_cmd(name, v),
            "watermark" => self.watermark(v),
            "back" => {
                self.snap(false);
                self.doc.back = v["color"].as_str().map(Into::into);
                self.doc.back_new = true;
                self.refresh();
            }
            "styles" => return self.style_many(&v["list"]),
            "style_new" => return self.style_from(None, text("name").trim()),
            "style_match" => return self.style_from(Some(&text("id")), ""),
            "restart" => return self.restart(v["start"].as_i64().map(|s| s as i32)),
            "table_style" | "row_head" | "row_height" | "cell_valign" | "cell_border" | "table_fit" | "formula" | "table_text" | "text_table" | "sort" => return self.table_cmd(name, v),
            "merge_names" => return Ok(json!(self.merge_names())),
            "merge_field" => {
                let n = Self::clean(&text("name")).replace(['"', '\n'], "");
                self.snap(false);
                self.cut_sel();
                let at = self.head;
                let pr = self.para(at.p).pr_at(at.c);
                let q = self.para_mut(at.p);
                let k = q.split_at(at.c);
                q.runs.splice(k..k, field(&format!("MERGEFIELD \"{n}\""), &format!("«{n}»"), &pr));
                q.tidy();
                self.caret(Pos { p: at.p, c: at.c + n.chars().count() + 4 });
                self.refresh();
            }

            "shape" => {
                self.add_shape(v);
                self.place(v);
            }
            "equation" => {
                let src = text("src");
                if src.trim().is_empty() {
                    return Err("พิมพ์สมการก่อน".into());
                }
                self.snap(false);
                self.cut_sel();
                self.insert_obj(Obj { kind: ObjKind::Math { src: src.clone() }, w: 10.0, h: 10.0, ..Obj::raw("", crate::art::math_xml(&src)) });
            }
            "equation_view" => {
                let (w, h, _, items) = crate::art::math(&text("src"), num(v, "size").unwrap_or(24.0), "000000");
                return Ok(json!({"w": w, "h": h, "items": serde_json::from_str::<Value>(&layout::items_json(&items)).unwrap_or_default()}));
            }
            "shape_view" => {
                let (w, h) = (num(v, "w").unwrap_or(24.0), num(v, "h").unwrap_or(20.0));
                let d = crate::art::outline(&text("geo"), w, h, (false, false));
                let straight = crate::art::is_line(&text("geo"));
                let item = layout::Item::Path { d, fill: (!straight).then(|| "DCE8FB".into()), stroke: Some(("1F5FBF".into(), 1.2, 0)) };
                return Ok(serde_json::from_str(&layout::items_json(&[item])).unwrap_or_default());
            }
            "obj_hit" => return Ok(json!(self.obj_hit(v["page"].as_u64().unwrap_or(0) as usize, num(v, "x").unwrap_or(0.0), num(v, "y").unwrap_or(0.0)))),
            "obj_set" => {
                self.obj_set(v)?;
                self.place(v);
            }
            "obj_move" => return self.obj_move(v["page"].as_u64().unwrap_or(0) as usize, num(v, "x").unwrap_or(0.0), num(v, "y").unwrap_or(0.0)),
            "dropcap" => return self.drop_cap(v["lines"].as_u64().unwrap_or(0) as usize),

            "note" => return self.note_cmd(v),
            "note_text" => return Ok(json!(self.note_text(id(), v["end"] == true))),
            "note_hit" => {
                let (page, y) = (v["page"].as_u64().unwrap_or(0) as usize, num(v, "y").unwrap_or(0.0));
                let hit = self.pages.notes.iter().find(|n| n.0 == page && y >= n.1 && y <= n.2).map(|n| &self.doc.notes[n.3]);
                return Ok(hit.map_or(Value::Null, |n| json!([n.id, n.end])));
            }
            "note_next" => {
                let list: Vec<Pos> = (0..self.count()).flat_map(|p| {
                    let mut c = 0;
                    self.para(p).runs.iter().filter_map(|r| { c += r.len(); matches!(r.obj.as_ref()?.kind, ObjKind::Note { .. }).then_some(Pos { p, c }) }).collect::<Vec<_>>()
                }).collect();
                let at = list.iter().find(|q| **q > self.head).or(list.first()).copied().ok_or("เอกสารนี้ยังไม่มีเชิงอรรถ")?;
                self.set_sel(at, at);
            }
            "caption" => return self.caption(v),
            "targets" => return Ok(self.targets()),
            "xref" => return self.xref(v),
            "figs" => return self.figs(&text("label")),
            "update" => {
                self.snap(false);
                let n = self.update_fields();
                self.refresh();
                self.refresh_figs();
                if self.has_toc() {
                    self.toc("update")?;
                }
                return Ok(json!(n));
            }
            "bookmarks" => return Ok(self.bookmarks().into_iter().filter(|b| !b.0.starts_with('_')).map(|b| json!([b.0, b.1.p, b.1.c])).collect()),
            "bookmark" => {
                let n: String = Self::clean(&text("name")).trim().chars().map(|c| if c.is_whitespace() { '_' } else { c }).take(40).collect();
                if n.is_empty() || n.starts_with(|c: char| c.is_ascii_digit() || c == '_') {
                    return Err("ชื่อที่คั่นหน้าต้องขึ้นต้นด้วยตัวอักษร".into());
                }
                self.snap(false);
                let (a, b) = self.sel();
                self.drop_bookmark(&n);
                let (a, b) = (self.clamp(a), self.clamp(b));
                self.mark_range(&n, a, b);
                self.refresh();
            }
            "bookmark_del" => {
                self.snap(false);
                self.drop_bookmark(&text("name"));
                self.refresh();
            }
            "goto" => {
                let at = match v["page"].as_u64() {
                    Some(n) => {
                        let n = (n as usize).clamp(1, self.pages.on_page.len()) - 1;
                        self.pages.on_page[n].iter().map(|i| &self.pages.lines[*i]).min_by(|a, b| a.y.total_cmp(&b.y)).map(|l| Pos { p: l.para, c: l.lay.cls.get(l.lay.lines[l.li].k0).map_or(0, |c| c.c0) })
                    }
                    None => self.bookmarks().into_iter().find(|b| b.0 == text("name")).map(|b| b.1),
                };
                let at = at.ok_or("ไม่พบตำแหน่งนั้น")?;
                self.set_sel(at, at);
            }
            "cover" => self.cover(v),
            "blank" => {
                if self.cell_at().is_some() {
                    return Err("วางเคอร์เซอร์นอกตารางก่อน".into());
                }
                self.snap(false);
                self.caret(self.sel().1);
                self.split_para();
                let b = self.index[self.head.p].b;
                let page = || Block::P(Rc::new(Para::new(PPr { page_break: Some(true), ..Default::default() }, vec![])));
                self.doc.blocks.insert(b, page());
                self.reindex();
                let q = self.para_mut(self.head.p + 1);
                q.pr.page_break = Some(true);
                q.ver = next_ver();
                self.refresh();
            }
            "rule" => {
                if !self.para(self.sel().1.p).is_empty() {
                    self.caret(Pos { p: self.sel().1.p, c: self.para(self.sel().1.p).len() });
                    self.enter();
                }
                self.format_para(&json!({"border": {"kind": "bottom", "style": v["style"].as_str().unwrap_or("single"), "w": v["w"].as_f64().unwrap_or(0.75), "color": v["color"].as_str().unwrap_or("000000")}}));
                self.enter();
                self.format_para(&json!({"border": null}));
            }
            _ => return Err(format!("ไม่รู้จักคำสั่ง {name}")),
        }
        Ok(Value::Null)
    }
}
