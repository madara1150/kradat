//! Sections, columns, page look, styles, tables as a whole, lists that start again, mail merge.
use super::*;
use crate::docx::{elem, read_sect, set_child, set_tbl_prop, LISTS, WATERMARK};
use crate::paginate::sections;
use crate::xml::{self, esc, El, X};

pub(super) fn num(v: &Value, k: &str) -> Option<f32> {
    v[k].as_f64().map(|v| v as f32)
}

fn t20(v: f32) -> String {
    ((v * 20.0).round() as i32).to_string()
}

fn edge(name: &str, style: &str, w: f32, space: f32, color: &str) -> String {
    format!("<w:{name} w:val=\"{}\" w:sz=\"{}\" w:space=\"{space}\" w:color=\"{}\"/>", esc(style), (w * 8.0).round().max(2.0), esc(color))
}

/// {"kind":"box|top|bottom|left|right|topbottom|between", "style", "w", "color"}; anything else = no border
pub(super) fn border_xml(v: &Value) -> Option<String> {
    let sides: &[&str] = match v["kind"].as_str()? {
        "box" => &["top", "left", "bottom", "right"],
        "between" => &["top", "left", "bottom", "right", "between"],
        "topbottom" => &["top", "bottom"],
        "top" => &["top"],
        "bottom" => &["bottom"],
        "left" => &["left"],
        "right" => &["right"],
        _ => return None,
    };
    let x: String = sides.iter().map(|s| edge(s, v["style"].as_str().unwrap_or("single"), num(v, "w").unwrap_or(0.5), if matches!(*s, "left" | "right") { 4.0 } else { 1.0 }, v["color"].as_str().unwrap_or("000000"))).collect();
    Some(format!("<w:pBdr>{x}</w:pBdr>"))
}

/// [[position, "left|center|right", dotted]]
pub(super) fn tabs_xml(v: &Value) -> Option<String> {
    let list = v.as_array().filter(|a| !a.is_empty())?;
    let x: String = list.iter().map(|t| format!("<w:tab w:val=\"{}\"{} w:pos=\"{}\"/>", esc(t[1].as_str().unwrap_or("left")), if t[2] == true { " w:leader=\"dot\"" } else { "" }, t20(t[0].as_f64().unwrap_or(0.0) as f32))).collect();
    Some(format!("<w:tabs>{x}</w:tabs>"))
}

fn text_of(c: &Cell) -> String {
    c.paras.iter().filter_map(|p| if let CellItem::P(p) = p { Some(p.text()) } else { None }).collect::<Vec<_>>().join(" ")
}

fn as_num(s: &str) -> Option<f64> {
    let t: String = thai::to_arabic_digits(s).chars().filter(|c| !matches!(c, ',' | ' ' | '฿' | '%')).collect();
    let t = t.trim_end_matches("บาท");
    match t.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        Some(t) => t.parse::<f64>().ok().map(|v| -v),
        None => t.parse().ok(),
    }
}

/// Where fields are in a paragraph: (instruction, first run, first run of the result, last run).
pub(super) fn fields(p: &Para) -> Vec<(String, usize, usize, usize)> {
    let (mut open, mut out): (Vec<(String, usize, usize)>, Vec<_>) = (vec![], vec![]);
    for (i, r) in p.runs.iter().enumerate() {
        let Some(x) = r.obj.as_ref().filter(|o| matches!(o.kind, ObjKind::Raw { .. })).map(|o| &o.xml) else { continue };
        if !x.contains("<w:fldChar") && !x.contains("<w:instrText") {
            continue;
        }
        let Ok(e) = xml::parse(format!("<x>{x}</x>").as_bytes()) else { continue };
        for c in e.els().flat_map(|r| r.els()) {
            match (c.name.as_str(), c.attr("w:fldCharType")) {
                ("w:fldChar", Some("begin")) => open.push((String::new(), i, i + 1)),
                ("w:fldChar", Some("separate")) => {
                    if let Some(o) = open.last_mut() {
                        o.2 = i + 1;
                    }
                }
                ("w:fldChar", Some("end")) => {
                    if let Some(o) = open.pop() {
                        out.push((o.0.trim().to_string(), o.1, o.2.min(i), i));
                    }
                }
                ("w:instrText", _) => {
                    if let Some(o) = open.last_mut() {
                        o.0 += &c.text();
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// Pull out what keeps a table row as a heading or at a height.
fn row_prop(pr: &str, name: &str, new: Option<El>) -> String {
    let mut e = xml::parse(pr.as_bytes()).unwrap_or(El { name: "w:trPr".into(), ..Default::default() });
    e.drop_kids(&[name]);
    e.kids.extend(new.map(X::El));
    if e.kids.is_empty() { String::new() } else { e.xml() }
}

impl Editor {
    // ---- sections ----

    fn sec_at(&self) -> usize {
        let b = self.index[self.head.p].b;
        sections(&self.doc).iter().position(|s| b < s.1).unwrap_or(0)
    }

    pub(super) fn section(&self) -> PageSetup {
        sections(&self.doc).swap_remove(self.sec_at()).0
    }

    /// Width of the text column at the caret.
    pub(super) fn room(&self) -> f32 {
        self.section().columns()[0].1
    }

    fn edit_sect(&mut self, which: Option<usize>, f: &dyn Fn(&mut El, &PageSetup)) {
        let secs = sections(&self.doc);
        for (k, (ps, end)) in secs.iter().enumerate().filter(|s| which.is_none_or(|w| w == s.0)) {
            if k + 1 == secs.len() {
                let mut e = self.doc.sect.as_ref().clone();
                f(&mut e, ps);
                self.doc.page = read_sect(&e);
                self.doc.sect = Rc::new(e);
            } else if let Block::P(p) = &mut self.doc.blocks[end - 1] {
                let p = Rc::make_mut(p);
                let mut e = p.pr.extra.iter().find(|e| e.0 == "w:sectPr").and_then(|e| xml::parse(e.1.as_bytes()).ok()).unwrap_or_default();
                f(&mut e, ps);
                p.pr.put("w:sectPr", Some(e.xml()));
            }
        }
    }

    /// End a section with a paragraph of the body; what follows starts in the way `kind` says.
    fn end_section(&mut self, p: usize, kind: &str) {
        let b = self.index[p].b;
        let secs = sections(&self.doc);
        let k = secs.iter().position(|s| b < s.1).unwrap_or(0);
        let next = if secs[k].1 == b + 1 && k + 1 < secs.len() {
            k + 1
        } else {
            let own = if k + 1 == secs.len() { self.doc.sect.xml() } else {
                let Block::P(q) = &self.doc.blocks[secs[k].1 - 1] else { return };
                q.pr.extra.iter().find(|e| e.0 == "w:sectPr").map(|e| e.1.clone()).unwrap_or_default()
            };
            let q = self.para_mut(p);
            q.pr.put("w:sectPr", Some(own));
            q.ver = next_ver();
            k + 1
        };
        self.edit_sect(Some(next), &|e, _| {
            set_child(e, elem("w:type", &[("w:val", kind.into())]));
            // Page numbers go on, unless the new section is told to start again.
            if let Some(n) = e.child_mut("w:pgNumType") {
                n.attrs.retain(|a| a.0 != "w:start");
            }
        });
    }

    pub(super) fn section_cmd(&mut self, name: &str, v: &Value) -> Result<Value, String> {
        let which = if v["all"] == true { None } else { Some(self.sec_at()) };
        match name {
            "break" => {
                if self.cell_at().is_some() {
                    return Err("แทรกตัวแบ่งส่วนในตารางไม่ได้ วางเคอร์เซอร์นอกตารางก่อน".into());
                }
                self.snap(false);
                let at = self.sel().1;
                self.caret(at);
                self.split_para();
                self.end_section(at.p, v["kind"].as_str().unwrap_or("nextPage"));
            }
            "unbreak" => {
                let k = self.sec_at();
                let secs = sections(&self.doc);
                if secs.len() < 2 {
                    return Err("เอกสารนี้มีส่วนเดียว".into());
                }
                self.snap(false);
                // The break after this section, or the one before the last section.
                let k = k.min(secs.len() - 2);
                if let Block::P(p) = &mut self.doc.blocks[secs[k].1 - 1] {
                    let p = Rc::make_mut(p);
                    p.pr.put("w:sectPr", None);
                    p.ver = next_ver();
                }
            }
            "page" => {
                self.snap(false);
                self.edit_sect(which, &|e, ps| {
                    let mut p = ps.clone();
                    for (k, f) in [("w", &mut p.w), ("h", &mut p.h), ("top", &mut p.top), ("right", &mut p.right), ("bottom", &mut p.bottom), ("left", &mut p.left), ("header", &mut p.header), ("footer", &mut p.footer)] {
                        *f = num(v, k).unwrap_or(*f);
                    }
                    (p.w, p.h) = (p.w.clamp(72.0, 1584.0), p.h.clamp(72.0, 1584.0));
                    if let Some(l) = v["landscape"].as_bool().filter(|l| *l != (p.w > p.h)) {
                        (p.w, p.h) = (p.h, p.w);
                        // Turning the page turns its margins with it.
                        (p.top, p.right, p.bottom, p.left) = if l { (p.left, p.top, p.right, p.bottom) } else { (p.right, p.bottom, p.left, p.top) };
                    }
                    if p.room() < 60.0 {
                        (p.left, p.right) = (18.0, 18.0);
                    }
                    if p.h - p.top - p.bottom < 60.0 {
                        (p.top, p.bottom) = (18.0, 18.0);
                    }
                    docx::set_page(e, &p);
                });
            }
            "cols" => {
                let mut which = which;
                self.snap(false);
                let (a, b) = self.sel();
                if v["sel"] == true && a.p <= b.p && a != b && self.index[a.p].cell.is_none() && self.index[b.p].cell.is_none() {
                    // Only the chosen paragraphs: a section of their own.
                    if b.p + 1 < self.count() {
                        self.end_section(b.p, "continuous");
                    }
                    if a.p > 0 && self.index[a.p - 1].cell.is_none() && self.index[a.p - 1].b + 1 == self.index[a.p].b {
                        self.end_section(a.p - 1, "continuous");
                    }
                    let first = self.index[a.p].b;
                    which = sections(&self.doc).iter().position(|s| first < s.1);
                }
                let (n, gap, kind) = (v["n"].as_u64().unwrap_or(1).clamp(1, 8), num(v, "gap").unwrap_or(35.4), v["kind"].as_str().unwrap_or(""));
                self.edit_sect(which, &|e, ps| {
                    let mut c = elem("w:cols", &[("w:space", t20(gap))]);
                    if n > 1 {
                        c.set("w:num", n.to_string());
                    }
                    if v["line"] == true {
                        c.set("w:sep", "1");
                    }
                    if n == 2 && matches!(kind, "left" | "right") {
                        let small = ((ps.room() - gap) / 3.0).max(50.0);
                        let big = ps.room() - gap - small;
                        let w = if kind == "left" { [small, big] } else { [big, small] };
                        c.set("w:equalWidth", "0");
                        c.kids = vec![X::El(elem("w:col", &[("w:w", t20(w[0])), ("w:space", t20(gap))])), X::El(elem("w:col", &[("w:w", t20(w[1]))]))];
                    }
                    set_child(e, c);
                });
            }
            "lines" => {
                self.snap(false);
                self.edit_sect(which, &|e, _| {
                    e.drop_kids(&["w:lnNumType"]);
                    let how = match v["mode"].as_str() {
                        Some("page") => "newPage",
                        Some("section") => "newSection",
                        Some("all") => "continuous",
                        _ => return,
                    };
                    let mut l = elem("w:lnNumType", &[("w:countBy", num(v, "by").unwrap_or(1.0).max(1.0).to_string()), ("w:restart", how.into())]);
                    if let Some(s) = num(v, "start").filter(|s| *s > 1.0) {
                        l.set("w:start", (s - 1.0).to_string());
                    }
                    set_child(e, l);
                });
            }
            "pageborder" => {
                self.snap(false);
                let skip = if self.doc.title_pg { " w:display=\"notFirstPage\"" } else { "" };
                self.edit_sect(which, &|e, _| {
                    e.drop_kids(&["w:pgBorders"]);
                    let Some(style) = v["style"].as_str().filter(|s| *s != "none") else { return };
                    let x: String = ["top", "left", "bottom", "right"].iter().map(|s| edge(s, style, num(v, "w").unwrap_or(1.0), 24.0, v["color"].as_str().unwrap_or("000000"))).collect();
                    if let Ok(b) = xml::parse(format!("<w:pgBorders{skip} w:offsetFrom=\"page\">{x}</w:pgBorders>").as_bytes()) {
                        set_child(e, b);
                    }
                });
            }
            "pagenum" => {
                self.snap(false);
                self.edit_sect(which, &|e, _| {
                    e.drop_kids(&["w:pgNumType"]);
                    let mut n = elem("w:pgNumType", &[]);
                    if let Some(f) = v["fmt"].as_str().filter(|f| *f != "decimal") {
                        n.set("w:fmt", f);
                    }
                    if let Some(s) = v["start"].as_i64() {
                        n.set("w:start", s.max(0).to_string());
                    }
                    if !n.attrs.is_empty() {
                        set_child(e, n);
                    }
                });
            }
            _ => return Err(format!("ไม่รู้จักคำสั่ง {name}")),
        }
        self.reindex();
        self.refresh();
        Ok(Value::Null)
    }

    // ---- the page behind the text ----

    pub(super) fn watermark(&mut self, v: &Value) {
        self.snap(false);
        self.doc.header.retain(|b| !extra::is_mark(b));
        self.doc.hf_new = true;
        if let Some(t) = v["text"].as_str().map(str::trim).filter(|t| !t.is_empty()) {
            let n = t.chars().filter(|c| !thai::is_mark(*c)).count().max(2) as f32;
            let diag = v["diag"] != false;
            let ps = self.section();
            let len = if diag { ps.w.hypot(ps.h) * 0.62 } else { ps.room() * 0.95 };
            let h = (len / n * 1.9).min(190.0);
            let w = (h * n / 1.9).min(len);
            let font = esc(v["font"].as_str().unwrap_or("TH Sarabun New"));
            let id = next_ver();
            let x = format!("<w:r><w:pict><v:shapetype xmlns:o=\"urn:schemas-microsoft-com:office:office\" id=\"_x0000_t136\" coordsize=\"21600,21600\" o:spt=\"136\" adj=\"10800\" path=\"m@7,l@8,m@5,21600l@6,21600e\"><v:formulas><v:f eqn=\"sum #0 0 10800\"/><v:f eqn=\"prod #0 2 1\"/><v:f eqn=\"sum 21600 0 @1\"/><v:f eqn=\"sum 0 0 @2\"/><v:f eqn=\"sum 21600 0 @3\"/><v:f eqn=\"if @0 @3 0\"/><v:f eqn=\"if @0 21600 @1\"/><v:f eqn=\"if @0 0 @2\"/><v:f eqn=\"if @0 @4 21600\"/></v:formulas><v:path textpathok=\"t\" o:connecttype=\"rect\"/><v:textpath on=\"t\" fitshape=\"t\"/></v:shapetype><v:shape id=\"{WATERMARK}{id}\" type=\"#_x0000_t136\" style=\"position:absolute;margin-left:0;margin-top:0;width:{w:.1}pt;height:{h:.1}pt;{}z-index:-251658752;mso-position-horizontal:center;mso-position-horizontal-relative:margin;mso-position-vertical:center;mso-position-vertical-relative:margin\" fillcolor=\"#{}\" stroked=\"f\"><v:fill opacity=\".5\"/><v:textpath style=\"font-family:&quot;{font}&quot;;font-size:1pt\" string=\"{}\"/></v:shape></w:pict></w:r>", if diag { "rotation:315;" } else { "" }, esc(v["color"].as_str().unwrap_or("A6A6A6")), esc(t));
            self.doc.header.push(Block::P(Rc::new(Para::new(PPr::default(), vec![extra::raw(&x)]))));
        }
        self.refresh();
    }

    // ---- styles ----

    /// Paragraph settings shared by paragraphs and styles. False when the name is not one of them.
    pub(super) fn patch_para(p: &mut PPr, k: &str, v: &Value) -> bool {
        let f = v.as_f64().map(|v| v as f32);
        match k {
            "align" => {
                p.align = Some(match v.as_str() {
                    Some("center") => Al::Center,
                    Some("right") => Al::Right,
                    Some("justify") => Al::Justify,
                    Some("thai") => Al::Thai,
                    _ => Al::Left,
                })
            }
            "line" => p.line = f.map(|f| (f, 0)),
            "exact" => p.line = f.map(|f| (f, 1)),
            "left" => p.left = f,
            "right" => p.right = f,
            "first" => p.first = f,
            "before" => p.before = f,
            "after" => p.after = f,
            "newpage" => p.page_break = v.as_bool().filter(|b| *b),
            "keepnext" | "keeplines" => {
                let tag = if k == "keepnext" { "w:keepNext" } else { "w:keepLines" };
                p.put(tag, v.as_bool().map(|b| if b { format!("<{tag}/>") } else { format!("<{tag} w:val=\"0\"/>") }));
            }
            "shade" => p.shd = v.as_str().map(|c| format!("<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{}\"/>", esc(c)).into()),
            "border" => p.bdr = border_xml(v).map(Into::into),
            "tabs" => p.put("w:tabs", tabs_xml(v)),
            _ => return false,
        }
        true
    }

    /// Change or add styles: [{id or name, based, text: {...}, para: {...}}]
    pub(super) fn style_many(&mut self, list: &Value) -> Result<Value, String> {
        self.snap(false);
        let mut last = Value::Null;
        for v in list.as_array().into_iter().flatten() {
            let name = v["name"].as_str().unwrap_or("").trim().to_string();
            let found = v["id"].as_str().map(str::to_string).filter(|i| self.doc.styles.contains_key(i)).or_else(|| self.doc.styles.values().find(|s| s.para && s.name.eq_ignore_ascii_case(&name)).map(|s| s.id.clone()));
            let id = match found {
                Some(i) => i,
                None if name.is_empty() => return Err("ตั้งชื่อรูปแบบก่อน".into()),
                None => {
                    let plain: String = name.chars().filter(char::is_ascii_alphanumeric).collect();
                    let id = if plain.is_empty() || self.doc.styles.contains_key(&plain) { format!("Kd{}", next_ver()) } else { plain };
                    let based = v["based"].as_str().map(Into::into).or(self.doc.default_style().map(|s| s.to_string()));
                    Rc::make_mut(&mut self.doc.styles).insert(id.clone(), Style { id: id.clone(), name, based, para: true, ..Default::default() });
                    Rc::make_mut(&mut self.doc.style_order).push(id.clone());
                    id
                }
            };
            if let Some(s) = Rc::make_mut(&mut self.doc.styles).get_mut(&id) {
                v["text"].as_object().into_iter().flatten().for_each(|(k, v)| Self::patch(&mut s.rpr, k, v));
                v["para"].as_object().into_iter().flatten().for_each(|(k, v)| {
                    Self::patch_para(&mut s.ppr, k, v);
                });
            }
            Rc::make_mut(&mut self.doc.styles_new).insert(id.clone());
            last = json!(id);
        }
        self.cache.clear();
        self.refresh();
        Ok(last)
    }

    /// Make a style look like the text at the caret, or a new style from it, and use it there.
    pub(super) fn style_from(&mut self, id: Option<&str>, name: &str) -> Result<Value, String> {
        let (a, b) = self.sel();
        let p = self.para(a.p).clone();
        let own = p.pr_at(if a == b { a.c } else { a.c + 1 });
        let id = match id {
            Some(i) => i.to_string(),
            None => {
                if self.doc.styles.values().any(|s| s.name.eq_ignore_ascii_case(name)) {
                    return Err("มีรูปแบบชื่อนี้แล้ว".into());
                }
                self.style_many(&json!([{"name": name, "based": p.pr.style.as_deref()}]))?.as_str().unwrap_or("").to_string()
            }
        };
        if self.undo.is_empty() || Rc::ptr_eq(&self.undo.last().unwrap().doc.styles, &self.doc.styles) {
            self.snap(false);
        }
        if let Some(s) = Rc::make_mut(&mut self.doc.styles).get_mut(&id) {
            s.rpr = RPr { style: None, hidden: None, extra: s.rpr.extra.clone(), ..own.over(&s.rpr) };
            s.ppr = PPr { style: None, num: s.ppr.num, page_break: s.ppr.page_break, mark: s.ppr.mark.clone(), extra: s.ppr.extra.clone(), ..p.pr.over(&s.ppr) };
        }
        Rc::make_mut(&mut self.doc.styles_new).insert(id.clone());
        for q in a.p..=b.p {
            let p = self.para_mut(q);
            p.pr = PPr { style: Some(id.as_str().into()), num: p.pr.num, mark: RPr::default(), extra: p.pr.extra.clone(), ..Default::default() };
            for r in p.runs.iter_mut().filter(|r| r.pr == own) {
                r.pr = RPr { extra: r.pr.extra.clone(), ..Default::default() };
            }
            p.tidy();
        }
        self.cache.clear();
        self.refresh();
        Ok(json!(id))
    }

    // ---- lists ----

    /// Start the list at the caret again from a number, or go on from the list before it.
    pub(super) fn restart(&mut self, start: Option<i32>) -> Result<Value, String> {
        let at = self.head.p;
        let num_of = |e: &Self, p: usize| e.doc.resolve_p(&e.para(p).pr).0.num.filter(|n| n.0 != 0);
        let (id, _) = num_of(self, at).ok_or("วางเคอร์เซอร์ในรายการที่มีเลขก่อน")?;
        let fmt = |e: &Self, id: i32| e.doc.nums.get(&id).and_then(|l| l.first()).map(|l| (l.fmt.clone(), l.text.clone()));
        let to = match start {
            Some(s) => {
                let new = self.doc.nums.keys().max().copied().unwrap_or(0).max(9100) + 1;
                let base = self.doc.num_new.iter().find(|n| n.0 == id).map_or(id, |n| n.1);
                self.snap(false);
                let mut l = self.doc.nums.get(&id).cloned().unwrap_or_default();
                if let Some(l) = l.first_mut() {
                    l.start = s;
                }
                Rc::make_mut(&mut self.doc.nums).insert(new, l);
                Rc::make_mut(&mut self.doc.num_new).push((new, base, s));
                new
            }
            None => {
                let want = fmt(self, id);
                let to = (0..at).rev().filter_map(|p| num_of(self, p)).map(|n| n.0).find(|n| *n != id && fmt(self, *n) == want).ok_or("ไม่มีรายการแบบเดียวกันก่อนหน้านี้")?;
                self.snap(false);
                to
            }
        };
        for p in at..self.count() {
            if let Some((i, lv)) = num_of(self, p).filter(|n| n.0 == id) {
                debug_assert_eq!(i, id);
                let q = self.para_mut(p);
                q.pr.num = Some((to, lv));
                q.ver = next_ver();
            }
        }
        self.refresh();
        Ok(Value::Null)
    }

    // ---- tables ----

    fn table_mut(&mut self) -> Result<(&mut Table, usize, usize), String> {
        let (b, r, c) = self.cell_at().ok_or("วางเคอร์เซอร์ในตารางก่อน")?;
        self.snap(false);
        let Block::T(t) = &mut self.doc.blocks[b] else { return Err(String::new()) };
        let t = Rc::make_mut(t);
        t.ver = next_ver();
        Ok((t, r, c))
    }

    /// Rows and cells touched by the selection.
    fn picked(&self) -> Vec<(usize, usize)> {
        let (a, z) = self.sel();
        let b = self.index[self.head.p].b;
        let mut v: Vec<_> = (a.p..=z.p).filter_map(|q| self.index[q].cell.filter(|_| self.index[q].b == b).map(|c| (c.0, c.1))).collect();
        v.dedup();
        v
    }

    pub(super) fn table_cmd(&mut self, name: &str, v: &Value) -> Result<Value, String> {
        let picked = self.picked();
        let room = self.room();
        match name {
            "table_style" => {
                let (t, _, _) = self.table_mut()?;
                let s = |k: &str| v[k].as_str().map(str::to_string);
                let (head, ink, band, line) = (s("head"), s("ink"), s("band"), s("line"));
                let only_h = v["rules"] == "h";
                let x: String = ["top", "left", "bottom", "right", "insideH", "insideV"].iter().map(|n| if line.is_none() || only_h && matches!(*n, "left" | "right" | "insideV") { format!("<w:{n} w:val=\"none\" w:sz=\"0\" w:space=\"0\" w:color=\"auto\"/>") } else { edge(n, "single", 0.5, 0.0, line.as_deref().unwrap_or("000000")) }).collect();
                t.pr_xml = set_tbl_prop(&t.pr_xml, "w:tblBorders", &format!("<w:tblBorders>{x}</w:tblBorders>"));
                t.border = line.as_ref().map(|l| (0.5, l.as_str().into()));
                let n = t.rows.len();
                for (r, row) in t.rows.iter_mut().enumerate() {
                    for (c, cell) in row.cells.iter_mut().enumerate() {
                        cell.pr_xml.retain(|e| e.0 != "w:tcBorders");
                        cell.bd = if only_h { [0, 1, 0, 1] } else { [0; 4] };
                        let top = r == 0 && head.is_some();
                        cell.fill = if top { head.as_deref().filter(|h| *h != "none").map(Into::into) } else if r % 2 == head.is_none() as usize { None } else { band.as_deref().map(Into::into) };
                        let bold = top || v["first"] == true && c == 0 || v["last"] == true && r + 1 == n;
                        for p in &mut cell.paras {
                            let CellItem::P(p) = p else { continue };
                            let p = Rc::make_mut(p);
                            for q in p.runs.iter_mut().map(|r| &mut r.pr).chain([&mut p.pr.mark]) {
                                (q.b, q.b_cs) = (bold.then_some(true), bold.then_some(true));
                                q.color = if top { ink.as_deref().map(Into::into) } else { None };
                            }
                            p.tidy();
                        }
                    }
                }
            }
            "row_head" => {
                let (t, r, _) = self.table_mut()?;
                let on = !t.rows[0].pr_xml.contains("<w:tblHeader");
                for (i, row) in t.rows.iter_mut().enumerate() {
                    row.pr_xml = row_prop(&row.pr_xml, "w:tblHeader", (on && i <= r).then(|| elem("w:tblHeader", &[])));
                }
            }
            "row_height" => {
                let (t, _, _) = self.table_mut()?;
                let h = num(v, "v").unwrap_or(0.0).clamp(0.0, 700.0);
                for (r, _) in &picked {
                    t.rows[*r].min_h = h;
                    t.rows[*r].pr_xml = row_prop(&t.rows[*r].pr_xml, "w:trHeight", (h > 0.0).then(|| elem("w:trHeight", &[("w:val", t20(h)), ("w:hRule", "atLeast".into())])));
                }
            }
            "cell_valign" => {
                let (t, _, _) = self.table_mut()?;
                let k = v["v"].as_str().unwrap_or("top");
                for (r, c) in &picked {
                    let x = &mut t.rows[*r].cells[*c].pr_xml;
                    x.retain(|e| e.0 != "w:vAlign");
                    if k != "top" {
                        x.push(("w:vAlign".into(), format!("<w:vAlign w:val=\"{}\"/>", esc(k))));
                    }
                }
            }
            "cell_border" => {
                let (t, _, _) = self.table_mut()?;
                let what = v["v"].as_str().unwrap_or("all");
                let (r0, r1) = (picked.iter().map(|p| p.0).min().unwrap_or(0), picked.iter().map(|p| p.0).max().unwrap_or(0));
                let (c0, c1) = (picked.iter().map(|p| p.1).min().unwrap_or(0), picked.iter().map(|p| p.1).max().unwrap_or(0));
                for (r, c) in &picked {
                    let edge_of = [*r == r0, *c == c0, *r == r1, *c == c1];
                    let cell = &mut t.rows[*r].cells[*c];
                    for (i, side) in ["top", "left", "bottom", "right"].iter().enumerate() {
                        cell.bd[i] = match what {
                            "all" => 2,
                            "none" => 1,
                            "outside" if edge_of[i] => 2,
                            "inside" if !edge_of[i] => 2,
                            w if w == *side && edge_of[i] => 2,
                            _ => cell.bd[i],
                        };
                    }
                    let x: String = ["top", "left", "bottom", "right"].iter().zip(cell.bd).filter(|b| b.1 > 0).map(|(s, b)| if b == 1 { format!("<w:{s} w:val=\"nil\"/>") } else { edge(s, "single", 0.5, 0.0, "000000") }).collect();
                    cell.pr_xml.retain(|e| e.0 != "w:tcBorders");
                    cell.pr_xml.push(("w:tcBorders".into(), format!("<w:tcBorders>{x}</w:tcBorders>")));
                }
                // The line between two cells is drawn if either has it, so the neighbours lose theirs too.
                if what == "none" {
                    for (r, c) in &picked {
                        let mut off = |r: usize, c: usize, side: usize| {
                            if let Some(x) = t.rows.get_mut(r).and_then(|x| x.cells.get_mut(c)).filter(|x| x.bd[side] != 1) {
                                x.bd[side] = 1;
                                let s: String = ["top", "left", "bottom", "right"].iter().zip(x.bd).filter(|b| b.1 > 0).map(|(s, b)| if b == 1 { format!("<w:{s} w:val=\"nil\"/>") } else { edge(s, "single", 0.5, 0.0, "000000") }).collect();
                                x.pr_xml.retain(|e| e.0 != "w:tcBorders");
                                x.pr_xml.push(("w:tcBorders".into(), format!("<w:tcBorders>{s}</w:tcBorders>")));
                            }
                        };
                        if *r > 0 {
                            off(r - 1, *c, 2);
                        }
                        off(r + 1, *c, 0);
                        if *c > 0 {
                            off(*r, c - 1, 3);
                        }
                        off(*r, c + 1, 1);
                    }
                }
            }
            "table_fit" => {
                let (t, _, _) = self.table_mut()?;
                let k = room / t.cols.iter().sum::<f32>().max(1.0);
                t.cols.iter_mut().for_each(|w| *w *= k);
            }
            "formula" => {
                let (b, r, c) = self.cell_at().ok_or("วางเคอร์เซอร์ในช่องที่จะใส่ผลลัพธ์ก่อน")?;
                let Block::T(t) = &self.doc.blocks[b] else { return Ok(Value::Null) };
                let cells: Vec<String> = if v["dir"] == "left" { t.rows[r].cells[..c].iter().map(text_of).collect() } else { t.rows[..r].iter().filter_map(|x| x.cells.get(c)).map(text_of).collect() };
                let n: Vec<f64> = cells.iter().filter_map(|s| as_num(s)).collect();
                if n.is_empty() {
                    return Err(if v["dir"] == "left" { "ไม่มีตัวเลขทางซ้ายของช่องนี้" } else { "ไม่มีตัวเลขเหนือช่องนี้" }.into());
                }
                let sum: f64 = n.iter().sum();
                let x = match v["fn"].as_str() {
                    Some("average") => sum / n.len() as f64,
                    Some("count") => n.len() as f64,
                    Some("max") => n.iter().copied().fold(f64::MIN, f64::max),
                    Some("min") => n.iter().copied().fold(f64::MAX, f64::min),
                    _ => sum,
                };
                let dec = if cells.iter().any(|s| s.contains('.')) || (x - x.round()).abs() > 1e-9 { 2 } else { 0 };
                let s = format!("{:.dec$}", x.abs());
                let (i, f) = s.split_once('.').map_or((s.as_str(), None), |(a, b)| (a, Some(b)));
                let mut o = String::new();
                for (k, d) in i.chars().enumerate() {
                    if k > 0 && (i.len() - k) % 3 == 0 {
                        o.push(',');
                    }
                    o.push(d);
                }
                let mut o = format!("{}{o}{}", if x < 0.0 { "-" } else { "" }, f.map(|f| format!(".{f}")).unwrap_or_default());
                if cells.iter().any(|s| s.chars().any(|c| ('๐'..='๙').contains(&c))) {
                    o = thai::to_thai_digits(&o);
                }
                let n = self.para(self.head.p).len();
                self.set_sel(Pos { p: self.head.p, c: 0 }, Pos { p: self.head.p, c: n });
                self.insert(&o, false);
                return Ok(json!(o));
            }
            "table_text" => {
                let (b, _, _) = self.cell_at().ok_or("วางเคอร์เซอร์ในตารางก่อน")?;
                self.snap(false);
                let sep = v["sep"].as_str().unwrap_or("\t").to_string();
                let Block::T(t) = &self.doc.blocks[b] else { return Ok(Value::Null) };
                let rows: Vec<Block> = t.rows.iter().map(|r| {
                    let mut runs = vec![];
                    for (i, c) in r.cells.iter().enumerate() {
                        if i > 0 {
                            runs.push(Run { text: sep.clone(), ..Default::default() });
                        }
                        for (k, p) in c.paras.iter().enumerate() {
                            if let CellItem::P(p) = p {
                                if k > 0 && !p.is_empty() {
                                    runs.push(Run { text: " ".into(), ..Default::default() });
                                }
                                runs.extend(p.runs.clone());
                            }
                        }
                    }
                    let mut p = Para::new(PPr::default(), runs);
                    p.tidy();
                    Block::P(Rc::new(p))
                }).collect();
                self.doc.blocks.splice(b..=b, rows);
                self.reindex();
                let p = self.index.iter().position(|l| l.b == b).unwrap_or(0);
                self.caret(Pos { p, c: 0 });
            }
            "text_table" => {
                let (a, z) = self.sel();
                let (la, lz) = (self.index[a.p], self.index[z.p]);
                if a == z || la.cell.is_some() || lz.cell.is_some() || lz.b - la.b != z.p - a.p {
                    return Err("เลือกย่อหน้าที่จะแปลงเป็นตารางก่อน (ต้องไม่มีตารางอยู่ในนั้น)".into());
                }
                let sep = v["sep"].as_str().unwrap_or("\t").to_string();
                let rows: Vec<Vec<Para>> = (a.p..=z.p).map(|q| self.para(q).clone()).filter(|p| !p.is_empty()).map(|p| {
                    let t: Vec<char> = p.text().chars().collect();
                    let s: Vec<char> = sep.chars().collect();
                    let (mut from, mut i, mut out) = (0, 0, vec![]);
                    while i <= t.len() {
                        let end = i == t.len();
                        if end || !s.is_empty() && t[i..].starts_with(&s) {
                            let mut q = p.as_ref().clone();
                            let j = q.split_at(i);
                            q.runs.truncate(j);
                            let k = q.split_at(from);
                            q.runs.drain(..k);
                            q.pr = PPr { align: q.pr.align, ..Default::default() };
                            q.tidy();
                            out.push(q);
                            from = i + s.len();
                            i = if end { i + 1 } else { from };
                        } else {
                            i += 1;
                        }
                    }
                    out
                }).collect();
                let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1).min(30);
                self.snap(false);
                let mut t = self.new_table(rows.len().max(1), cols);
                for (r, row) in rows.into_iter().enumerate() {
                    for (c, p) in row.into_iter().take(cols).enumerate() {
                        t.rows[r].cells[c].paras = vec![CellItem::P(Rc::new(p))];
                    }
                }
                self.doc.blocks.splice(la.b..=lz.b, [Block::T(Rc::new(t))]);
                if !matches!(self.doc.blocks.get(la.b + 1), Some(Block::P(_))) {
                    self.doc.blocks.insert(la.b + 1, Block::P(Rc::new(Para::new(PPr::default(), vec![]))));
                }
                self.reindex();
                self.goto_cell(la.b, 0, 0);
            }
            "sort" => {
                let desc = v["desc"] == true;
                let cmp = |a: &str, b: &str| {
                    let o = match (as_num(a), as_num(b)) {
                        (Some(x), Some(y)) => x.total_cmp(&y),
                        (Some(_), None) => std::cmp::Ordering::Less,
                        (None, Some(_)) => std::cmp::Ordering::Greater,
                        _ => crate::sheet::thai_key(a.trim()).cmp(&crate::sheet::thai_key(b.trim())),
                    };
                    if desc { o.reverse() } else { o }
                };
                if self.cell_at().is_some() {
                    let head = v["head"] == true;
                    let (t, _, c) = self.table_mut()?;
                    if t.rows.iter().any(|r| r.cells.iter().any(|c| c.vmerge > 0) || r.cells.len() != t.cols.len()) {
                        self.undo.pop();
                        return Err("ตารางนี้มีช่องที่ผสานกัน เรียงไม่ได้".into());
                    }
                    let from = (head as usize).min(t.rows.len());
                    t.rows[from..].sort_by(|a, b| cmp(&text_of(&a.cells[c]), &text_of(&b.cells[c])));
                } else {
                    let (a, z) = self.sel();
                    let (x, y) = (self.index[a.p], self.index[z.p]);
                    if a.p == z.p || x.cell.is_some() || y.cell.is_some() || y.b - x.b != z.p - a.p {
                        return Err("เลือกอย่างน้อย 2 ย่อหน้าที่จะเรียงก่อน".into());
                    }
                    self.snap(false);
                    self.doc.blocks[x.b..=y.b].sort_by(|a, b| match (a, b) {
                        (Block::P(a), Block::P(b)) => cmp(&a.text(), &b.text()),
                        _ => std::cmp::Ordering::Equal,
                    });
                }
            }
            _ => return Err(format!("ไม่รู้จักคำสั่ง {name}")),
        }
        self.reindex();
        self.refresh();
        Ok(Value::Null)
    }

    // ---- mail merge ----

    /// Names of the merge fields in the text.
    pub(super) fn merge_names(&self) -> Vec<String> {
        let mut v: Vec<String> = vec![];
        for p in 0..self.count() {
            for f in fields(self.para(p)) {
                if let Some(n) = merge_name(&f.0).filter(|n| !v.contains(n)) {
                    v.push(n);
                }
            }
        }
        v
    }

    /// One copy of the document for every row: {"fields": [...], "rows": [[...]]}
    pub fn merged(&self, v: &Value) -> Result<Doc, String> {
        let names: Vec<&str> = v["fields"].as_array().into_iter().flatten().filter_map(|f| f.as_str()).collect();
        let rows = v["rows"].as_array().filter(|r| !r.is_empty()).ok_or("ไม่มีรายชื่อผู้รับ")?;
        if self.merge_names().is_empty() {
            return Err("เอกสารยังไม่มีช่องผสาน แทรกช่องผสานอย่างน้อยหนึ่งช่องก่อน".into());
        }
        if rows.len() * self.doc.blocks.len() > 60_000 {
            return Err("รายชื่อมากเกินไปสำหรับเอกสารเดียว แบ่งเป็นหลายไฟล์ก่อน".into());
        }
        let mut doc = self.doc.clone();
        doc.blocks.clear();
        for (i, row) in rows.iter().enumerate() {
            let get = |n: &str| names.iter().position(|x| x.eq_ignore_ascii_case(n)).map(|k| row[k].as_str().map(str::to_string).unwrap_or_else(|| if row[k].is_null() { String::new() } else { row[k].to_string() }));
            let fill = |p: &Rc<Para>| -> Rc<Para> {
                let mut q = p.as_ref().clone();
                for f in fields(p).into_iter().rev() {
                    let Some(val) = merge_name(&f.0).and_then(|n| get(&n)) else { continue };
                    let pr = q.runs[f.2..f.3].iter().find(|r| r.obj.is_none()).map(|r| r.pr.clone()).unwrap_or_default();
                    q.runs.splice(f.1..=f.3, [Run { text: Self::clean(&val), pr, ..Default::default() }]);
                }
                if i > 0 {
                    // Bookmark names may be used once only.
                    q.runs.retain(|r| !r.obj.as_ref().is_some_and(|o| o.xml.starts_with("<w:bookmark")));
                }
                q.tidy();
                Rc::new(q)
            };
            let mut list: Vec<Block> = self.doc.blocks.iter().map(|b| match b {
                Block::P(p) => Block::P(fill(p)),
                Block::T(t) => {
                    let mut t = t.as_ref().clone();
                    t.ver = next_ver();
                    for p in t.rows.iter_mut().flat_map(|r| &mut r.cells).flat_map(|c| &mut c.paras) {
                        if let CellItem::P(p) = p {
                            *p = fill(p);
                        }
                    }
                    Block::T(Rc::new(t))
                }
                b => b.clone(),
            }).collect();
            if i > 0 {
                match list.first_mut() {
                    Some(Block::P(p)) => Rc::make_mut(p).pr.page_break = Some(true),
                    _ => list.insert(0, Block::P(Rc::new(Para::new(PPr { page_break: Some(true), line: Some((1.0, 1)), ..Default::default() }, vec![])))),
                }
            }
            doc.blocks.extend(list);
        }
        Ok(doc)
    }

    // ---- what the ribbon shows ----

    pub(super) fn more_state(&self, v: &mut Value, pp: &PPr, r: &RPr, sec: &PageSetup) {
        let p = self.para(self.head.p);
        let page = v["caret"][0].as_u64().unwrap_or(0) as usize;
        let fill = |x: &Option<S>| x.as_ref().and_then(|s| xml::parse(s.as_bytes()).ok()).and_then(|e| e.attr("w:fill").filter(|f| *f != "auto").map(|s| s.to_string()));
        let near = [Some(self.head.c), self.head.c.checked_sub(1)].into_iter().flatten().find_map(|c| match self.obj_at(Pos { p: self.head.p, c })?.kind {
            ObjKind::Note { id, end } => Some((id, end)),
            _ => None,
        });
        let table = self.cell_at().and_then(|(b, r, c)| match &self.doc.blocks[b] {
            Block::T(t) => Some(json!({"r": r, "c": c, "rows": t.rows.len(), "cols": t.cols.len(), "head": t.rows[0].pr_xml.contains("<w:tblHeader"), "minh": t.rows[r].min_h, "valign": t.rows[r].cells[c].pr_xml.iter().find(|e| e.0 == "w:vAlign").map_or("top", |e| if e.1.contains("center") { "center" } else { "bottom" })})),
            _ => None,
        });
        let more = json!({
            "obj": self.obj_state(), "table": table,
            "ul": r.ul.as_deref(), "dstrike": r.dstrike.unwrap_or(false), "caps": r.caps.unwrap_or(0), "sp": r.sp.unwrap_or(0.0), "hidden": r.hidden.unwrap_or(false),
            "keepnext": p.pr.has("w:keepNext"), "keeplines": p.pr.has("w:keepLines"), "shade": fill(&pp.shd), "bordered": pp.bdr.is_some(),
            "tabs": crate::paginate::tab_stops(&p.pr),
            "level": pp.num.map_or(0, |n| n.1), "listFmt": pp.num.and_then(|n| self.doc.nums.get(&n.0)).and_then(|l| l.first()).map(|l| l.fmt.clone()),
            "base": self.doc.num_new.iter().find(|n| pp.num.is_some_and(|p| p.0 == n.0)).map(|n| n.1).filter(|b| LISTS.iter().any(|l| l.0 == *b)),
            "sec": self.sec_at(), "secs": sections(&self.doc).len(),
            "cols": sec.cols.len().max(1), "colgap": sec.cols.first().map_or(35.4, |c| c.1), "colline": sec.col_line, "colx": sec.columns(),
            "hdist": sec.header, "fdist": sec.footer,
            "lines": sec.lines.map(|l| match l.2 { 1 => "section", 2 => "all", _ => "page" }), "linesby": sec.lines.map_or(1, |l| l.0),
            "pageborder": sec.border.is_some(), "numfmt": sec.num_fmt.as_deref().unwrap_or("decimal"), "numstart": sec.num_start,
            "label": self.pages.nums.get(page), "back": self.doc.back.as_deref(), "watermark": self.doc.header.iter().any(extra::is_mark),
            "track": self.doc.track, "marks": self.doc.marks, "final": self.doc.final_view, "comments": self.doc.comments.len(),
            "note": near.map(|n| json!([n.0, n.1])), "drop": self.drop_para().is_some(),
        });
        if let (Some(a), Value::Object(b)) = (v.as_object_mut(), more) {
            a.extend(b);
        }
    }
}

fn merge_name(instr: &str) -> Option<String> {
    let rest = instr.trim().strip_prefix("MERGEFIELD")?.trim();
    let name = match rest.strip_prefix('"') {
        Some(q) => q.split('"').next()?,
        None => rest.split([' ', '\\']).next()?,
    };
    Some(name.to_string()).filter(|n| !n.is_empty())
}
