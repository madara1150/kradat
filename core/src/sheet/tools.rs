//! What the ribbon does beyond plain cell edits: undo steps, filters, tables, rules, sorting, summaries.
use super::extra::*;
use super::*;
use ironcalc_base::cell::CellValue;
use ironcalc_base::cf_types::{CfRuleInput, Cfvo, ColorScaleThreshold, Icon, IconThreshold, PeriodType, TextOperator, ValueOperator};
use ironcalc_base::types::{Dxf, DxfFont, Fill, Link};
use std::collections::{BTreeMap, HashSet};

type Res<T = ()> = Result<T, String>;

const MAX_CELLS: i64 = 300_000;

fn field<T: serde::de::DeserializeOwned>(v: &Value) -> Res<T> {
    serde_json::from_value(v.clone()).map_err(|e| format!("ค่าที่ส่งมาไม่ถูกต้อง: {e}"))
}
fn int(v: &Value, d: i32) -> i32 {
    v.as_i64().map_or(d, |v| v as i32)
}

/// Days since 1900 for a date typed day first, in either era.
fn typed_date(s: &str) -> Option<f64> {
    let p: Vec<i32> = s.split(['/', '-']).map(|x| x.trim().parse().ok()).collect::<Option<_>>()?;
    let [d, m, y] = p[..] else { return None };
    let y = if y > 2400 { y - 543 } else { y };
    if !(1..=31).contains(&d) || !(1..=12).contains(&m) || !(1900..=9999).contains(&y) {
        return None;
    }
    let (a, m) = if m <= 2 { (y as i64 - 1, m as i64 + 12) } else { (y as i64, m as i64) };
    Some((365 * a + a / 4 - a / 100 + a / 400 + (153 * (m - 3) + 2) / 5 + d as i64 - 1 + 60 - 693_959) as f64)
}

pub fn number(s: &str) -> Option<f64> {
    let t = crate::thai::to_arabic_digits(s.trim()).replace(',', "");
    match t.strip_suffix('%') {
        Some(p) => p.trim().parse::<f64>().ok().map(|v| v / 100.0),
        None => t.parse().ok().or_else(|| typed_date(&t)),
    }
}

impl Book {
    // ---- sheets ----

    pub fn id(&self, s: u32) -> u32 {
        self.um.get_model().workbook.worksheet(s).map_or(u32::MAX, |w| w.sheet_id)
    }
    pub(super) fn index(&self, id: u32) -> Option<u32> {
        self.um.get_model().workbook.worksheets.iter().position(|w| w.sheet_id == id).map(|i| i as u32)
    }
    pub(super) fn sheet_list(&self) -> Vec<(u32, String)> {
        self.um.get_model().workbook.worksheets.iter().map(|w| (w.sheet_id, w.name.clone())).collect()
    }
    pub(super) fn x(&self, s: u32) -> &SheetX {
        self.ex.get(&self.id(s)).unwrap_or(&self.none)
    }
    fn xm(&mut self, s: u32) -> &mut SheetX {
        let (id, none) = (self.id(s), self.none.clone());
        Rc::make_mut(&mut self.ex).entry(id).or_insert(none)
    }
    pub(super) fn color(&self, c: &Color) -> Option<String> {
        (!matches!(c, Color::None)).then(|| self.um.resolve_color(c))
    }
    pub(super) fn theme_color(&self, n: &str) -> String {
        let i = match n {
            "lt1" | "bg1" => 0,
            "dk1" | "tx1" => 1,
            "lt2" | "bg2" => 2,
            "dk2" | "tx2" => 3,
            _ => match n.strip_prefix("accent").and_then(|n| n.parse::<i32>().ok()) {
                Some(n) => n + 3,
                None => return String::new(),
            },
        };
        self.um.resolve_color(&Color::Theme(i, 0.0)).trim_start_matches('#').to_uppercase()
    }

    // ---- undo ----

    /// Run `f` as one step the user can undo; nothing of it stays when it fails.
    pub(super) fn step<T>(&mut self, f: impl FnOnce(&mut Self) -> Res<T>) -> Res<T> {
        let st = Step { mark: self.um.get_name(), ex: self.ex.clone() };
        self.count += 1;
        self.um.set_name(&format!("#{}", self.count));
        self.steps.push(st);
        match f(self) {
            Ok(v) => {
                self.undone.clear();
                Ok(v)
            }
            Err(e) => {
                self.um.resume_evaluation();
                self.back()?;
                Err(e)
            }
        }
    }

    fn back(&mut self) -> Res<Option<(usize, Step)>> {
        let Some(st) = self.steps.pop() else { return Ok(None) };
        let now = Step { mark: self.um.get_name(), ex: std::mem::replace(&mut self.ex, st.ex) };
        let mut n = 0;
        self.um.pause_evaluation();
        while self.um.get_name() != st.mark && self.um.can_undo() {
            self.um.undo()?;
            n += 1;
        }
        self.um.resume_evaluation();
        self.um.evaluate();
        Ok(Some((n, now)))
    }

    fn undo(&mut self) -> Res {
        if let Some(d) = self.back()? {
            self.undone.push(d);
        }
        Ok(())
    }

    fn redo(&mut self) -> Res {
        let Some((n, st)) = self.undone.pop() else { return Ok(()) };
        self.steps.push(Step { mark: self.um.get_name(), ex: std::mem::replace(&mut self.ex, st.ex) });
        self.um.pause_evaluation();
        for _ in 0..n {
            self.um.redo()?;
        }
        self.um.resume_evaluation();
        self.um.evaluate();
        Ok(())
    }

    /// Many changes with one calculation at the end.
    fn quiet<T>(&mut self, f: impl FnOnce(&mut Self) -> Res<T>) -> Res<T> {
        self.um.pause_evaluation();
        let v = f(self);
        self.um.resume_evaluation();
        self.um.evaluate();
        v
    }

    // ---- protection ----

    pub(super) fn guard(&self, name: &str, s: u32, r: R4) -> Res {
        let x = self.x(s);
        let Some(p) = &x.protect else { return Ok(()) };
        // Excel writes "0" for what is still allowed.
        let may = |k: &str| p.get(k).is_some_and(|v| v == "0" || v == "false");
        let ok = match name {
            "undo" | "redo" | "copy" | "showf" | "freeze" | "unfreeze" | "grid" | "addsheet" | "movesheet" | "hidesheet" | "showsheet" | "sheetcolor" | "rename" | "protect" | "unprotect" | "page" | "break" | "name_set" | "name_del" | "dupsheet" => true,
            "style" | "border" | "clearfmt" | "font" | "fx" | "paint" | "cellstyle" | "cf_add" | "cf_del" | "cf_clear" | "cf_move" => may("formatCells"),
            "colw" | "hidecol" | "showcol" => may("formatColumns"),
            "rowh" | "hiderow" | "showrow" => may("formatRows"),
            "insrow" => may("insertRows"),
            "inscol" => may("insertColumns"),
            "delrow" => may("deleteRows"),
            "delcol" => may("deleteColumns"),
            "sort" => may("sort"),
            "filter_set" | "filter_clear" | "filter_again" => may("autoFilter"),
            "chart_add" | "chart_set" | "obj_move" | "obj_del" | "pic_add" | "note" | "delnote" => !p.get("objects").is_some_and(|v| v == "1" || v == "true"),
            "input" | "clear" | "paste" | "cut" | "filldown" | "fillright" | "ctrld" | "ctrlr" | "replace" => {
                let d = self.dim(s);
                let big = (r[2] - r[0]) as i64 * (r[3] - r[1]) as i64 > MAX_CELLS;
                let r = if big { [r[0], r[1], r[2].min(d[2]), r[3].min(d[3])] } else { r };
                (r[0]..=r[2]).all(|a| (r[1]..=r[3]).all(|b| x.fx.get(&(a, b)).is_some_and(|f| f.unlocked)))
            }
            _ => false,
        };
        if ok { Ok(()) } else { Err("แผ่นงานนี้ป้องกันการแก้ไขอยู่ ยกเลิกได้ที่แท็บ รีวิว › เลิกป้องกัน".into()) }
    }

    fn pass(pw: &str, salt: &[u8], spins: u32) -> Vec<u8> {
        use sha2::{Digest, Sha512};
        let w: Vec<u8> = pw.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let mut h = Sha512::digest([salt, &w[..]].concat()).to_vec();
        for i in 0..spins {
            h = Sha512::digest([&h[..], &i.to_le_bytes()].concat()).to_vec();
        }
        h
    }

    /// The short check value older files use.
    fn old_pass(pw: &str) -> String {
        let b = pw.as_bytes();
        let mut h: u16 = 0;
        for c in b.iter().rev() {
            h = ((h >> 14) & 1) | ((h << 1) & 0x7fff);
            h ^= *c as u16;
        }
        h = ((h >> 14) & 1) | ((h << 1) & 0x7fff);
        format!("{:04X}", h ^ b.len() as u16 ^ 0xCE4B)
    }

    fn unprotect(&mut self, s: u32, pw: &str) -> Res {
        let p = self.x(s).protect.clone().unwrap_or_default();
        let ok = if let Some(h) = p.get("hashValue") {
            if p.get("algorithmName").map(String::as_str) != Some("SHA-512") {
                return Err("รหัสผ่านของไฟล์นี้ใช้วิธีที่โปรแกรมยังตรวจไม่ได้".into());
            }
            let salt = unb64(p.get("saltValue").map_or("", |s| s));
            let n = p.get("spinCount").and_then(|n| n.parse().ok()).unwrap_or(100_000u32).min(1_000_000);
            unb64(h) == Self::pass(pw, &salt, n)
        } else {
            p.get("password").is_none_or(|h| h.is_empty() || h.eq_ignore_ascii_case(&Self::old_pass(pw)))
        };
        if !ok {
            return Err("รหัสผ่านไม่ถูกต้อง".into());
        }
        self.xm(s).protect = None;
        Ok(())
    }

    // ---- commands ----

    pub fn op(&mut self, name: &str, s: u32, r: R4, v: &Value) -> Res<Value> {
        self.guard(name, s, r)?;
        match name {
            "undo" => self.undo()?,
            "redo" => self.redo()?,
            "showf" => self.show_formulas = v.as_bool().unwrap_or(!self.show_formulas),
            "copy" | "cut" => return Ok(self.basic(name, s, r, v)?.unwrap_or_default()),
            _ => {
                let out = self.step(|b| {
                    let out = match b.basic(name, s, r, v)? {
                        Some(o) => o,
                        None => b.more(name, s, r, v)?,
                    };
                    if name == "dupsheet" {
                        b.copy_extras(s);
                    }
                    if !matches!(name, "style" | "border" | "colw" | "rowh" | "delsheet") {
                        b.fix_tables(s, r)?;
                    }
                    Ok(out)
                })?;
                self.recalc();
                return Ok(out);
            }
        }
        self.recalc();
        Ok(Value::Null)
    }

    fn copy_extras(&mut self, s: u32) {
        let known: HashSet<u32> = self.ex.keys().copied().collect();
        let from = self.id(s);
        let Some(id) = self.sheet_list().into_iter().map(|x| x.0).filter(|i| *i != from && !known.contains(i)).max() else { return };
        let mut x = self.x(s).clone();
        for c in &mut x.charts {
            c.raw = None;
            for q in &mut c.ser {
                for f in [&mut q.nref, &mut q.cats, &mut q.vals].into_iter().flatten().filter(|f| f.s == from) {
                    f.s = id;
                }
            }
        }
        let mut used: Vec<String> = self.table_names();
        for t in &mut x.tables {
            t.name = free_name(&t.name, &used);
            used.push(t.name.to_lowercase());
        }
        Rc::make_mut(&mut self.ex).insert(id, x);
    }

    pub(super) fn shift(&mut self, s: u32, h: Shift) {
        let names: BTreeMap<u32, String> = self.sheet_list().into_iter().collect();
        let id = self.id(s);
        extra::shift(Rc::make_mut(&mut self.ex), id, h, &names);
    }

    /// Notes, cell settings and rules go along with copied cells.
    pub(super) fn paste_extras(&mut self, src: u32, f: R4, s: u32, to: [i32; 2], cut: bool) {
        let x = self.x(src);
        let (dr, dc) = (to[0] - f[0], to[1] - f[1]);
        let notes: Vec<_> = x.notes.iter().filter(|n| inside(f, n.0 .0, n.0 .1)).map(|(p, n)| ((p.0 + dr, p.1 + dc), n.clone())).collect();
        let fx: Vec<_> = x.fx.iter().filter(|n| inside(f, n.0 .0, n.0 .1)).map(|(p, n)| ((p.0 + dr, p.1 + dc), *n)).collect();
        let dv: Vec<Dv> = x.dv.iter().filter(|d| d.r.iter().any(|r| overlap(*r, f))).map(|d| Dv {
            r: d.r.iter().filter(|r| overlap(**r, f)).map(|r| [r[0].max(f[0]) + dr, r[1].max(f[1]) + dc, r[2].min(f[2]) + dr, r[3].min(f[3]) + dc]).collect(),
            ..d.clone()
        }).collect();
        let t = [to[0], to[1], f[2] + dr, f[3] + dc];
        let has = |x: &SheetX| x.notes.keys().any(|p| inside(t, p.0, p.1)) || x.fx.keys().any(|p| inside(t, p.0, p.1)) || x.dv.iter().any(|d| d.r.iter().any(|r| overlap(*r, t)));
        if notes.is_empty() && fx.is_empty() && dv.is_empty() && !has(self.x(s)) {
            return;
        }
        if cut {
            let y = self.xm(src);
            y.notes.retain(|p, _| !inside(f, p.0, p.1));
            y.fx.retain(|p, _| !inside(f, p.0, p.1));
            cut_rules(&mut y.dv, f);
        }
        let y = self.xm(s);
        y.notes.retain(|p, _| !inside(t, p.0, p.1));
        y.fx.retain(|p, _| !inside(t, p.0, p.1));
        cut_rules(&mut y.dv, t);
        y.notes.extend(notes);
        y.fx.extend(fx);
        y.dv.extend(dv);
    }

    /// A selection of whole columns or rows only needs its used part.
    fn used(&self, s: u32, r: R4) -> R4 {
        let d = self.dim(s);
        let mut r = r;
        if r[2] - r[0] > 50_000 {
            r[2] = d[2].max(r[0]);
        }
        if r[3] - r[1] > 5_000 {
            r[3] = d[3].max(r[1]);
        }
        r
    }

    /// Change the style of each cell in ways the engine has no path for.
    fn restyle(&mut self, s: u32, r: R4, f: impl Fn(i32, i32, &mut Style)) -> Res {
        let r = self.used(s, r);
        if (r[2] - r[0] + 1) as i64 * (r[3] - r[1] + 1) as i64 > MAX_CELLS {
            return Err("เลือกช่องมากเกินไป ลองเลือกให้แคบลง".into());
        }
        let mut st = vec![];
        for a in r[0]..=r[2] {
            let mut row = vec![];
            for b in r[1]..=r[3] {
                let mut x = self.um.get_model().get_style_for_cell(s, a, b)?;
                f(a, b, &mut x);
                row.push(x);
            }
            st.push(row);
        }
        self.select(s, r)?;
        self.um.on_paste_styles(&st)
    }

    fn value(&self, s: u32, r: i32, c: i32) -> CellValue {
        self.um.get_model().get_cell_value_by_index(s, r, c).unwrap_or(CellValue::None)
    }
    pub(super) fn num(&self, s: u32, r: i32, c: i32) -> Option<f64> {
        if let CellValue::Number(n) = self.value(s, r, c) { Some(n) } else { None }
    }
    /// The value of a cell as something that can be typed into another.
    fn as_input(&self, s: u32, r: i32, c: i32) -> String {
        if let Some(t) = self.baht.get(&(s, r, c)) {
            return t.clone();
        }
        match self.value(s, r, c) {
            CellValue::None => String::new(),
            CellValue::Number(n) => n.to_string(),
            CellValue::Boolean(b) => if b { "TRUE" } else { "FALSE" }.into(),
            CellValue::String(t) => if t.starts_with(['=', '\'']) || number(&t).is_some() || matches!(t.to_uppercase().as_str(), "TRUE" | "FALSE") { format!("'{t}") } else { t },
        }
    }
    /// Put a value back without the engine guessing a new number format for it.
    fn set(&mut self, s: u32, r: i32, c: i32, t: &str) -> Res {
        self.um.set_user_input(s, r, c, &if t.starts_with('=') { names::encode(t) } else { t.into() })
    }

    fn more(&mut self, name: &str, s: u32, r: R4, v: &Value) -> Res<Value> {
        let sv = v.as_str().unwrap_or("");
        let mut out = Value::Null;
        match name {
            "rename" => self.rename(s, sv)?,
            "font" => {
                let n = sv.to_string();
                self.restyle(s, r, |_, _, x| {
                    x.font.name.clone_from(&n);
                    x.font.scheme = ironcalc_base::types::FontScheme::None;
                })?;
            }
            "fx" => {
                let r = self.used(s, r);
                if (r[2] - r[0] + 1) as i64 * (r[3] - r[1] + 1) as i64 > 50_000 {
                    return Err("เลือกช่องมากเกินไป ลองเลือกให้แคบลง".into());
                }
                // The cell must exist in the file to carry the setting.
                self.restyle(s, r, |_, _, _| {})?;
                let x = self.xm(s);
                for a in r[0]..=r[2] {
                    for b in r[1]..=r[3] {
                        let f = x.fx.entry((a, b)).or_default();
                        if let Some(d) = v["by"].as_i64() {
                            f.indent = (f.indent as i64 + d).clamp(0, 15) as u8;
                        }
                        if let Some(d) = v["indent"].as_u64() {
                            f.indent = d.min(15) as u8;
                        }
                        if let Some(d) = v["rot"].as_u64() {
                            f.rot = d as u16;
                        }
                        if let Some(l) = v["locked"].as_bool() {
                            f.unlocked = !l;
                        }
                        if *f == Fx::default() {
                            x.fx.remove(&(a, b));
                        }
                    }
                }
            }
            "paint" => {
                let from: R4 = field(&v["r"])?;
                let (fs, from) = (int(&v["s"], s as i32) as u32, self.used(fs_of(v, s), from));
                let (h, w) = (from[2] - from[0] + 1, from[3] - from[1] + 1);
                let mut st = vec![];
                for a in from[0]..=from[2] {
                    st.push((from[1]..=from[3]).map(|b| self.um.get_model().get_style_for_cell(fs, a, b)).collect::<Result<Vec<_>, _>>()?);
                }
                let fx = self.x(fs).fx.clone();
                let to = self.used(s, r);
                self.select(s, to)?;
                self.um.on_paste_styles(&st)?;
                let x = self.xm(s);
                for a in to[0]..=to[2].max(to[0] + h - 1) {
                    for b in to[1]..=to[3].max(to[1] + w - 1) {
                        match fx.get(&(from[0] + (a - to[0]) % h, from[1] + (b - to[1]) % w)) {
                            Some(f) => { x.fx.insert((a, b), *f); }
                            None => { x.fx.remove(&(a, b)); }
                        }
                    }
                }
            }
            "cellstyle" => {
                let r = self.used(s, r);
                self.select(s, r)?;
                self.um.on_apply_named_style(sv)?;
            }
            "ctrld" | "ctrlr" => {
                let r = self.used(s, r);
                self.quiet(|b| {
                    if name == "ctrld" {
                        if r[2] > r[0] {
                            b.um.auto_fill_rows(&area(s, [r[0], r[1], r[0], r[3]]), r[2])?;
                            // Filling down copies; it does not count on.
                            for c in r[1]..=r[3] {
                                b.spread(s, [r[0], c], [r[0] + 1, c, r[2], c])?;
                            }
                        }
                    } else if r[3] > r[1] {
                        b.um.auto_fill_columns(&area(s, [r[0], r[1], r[2], r[1]]), r[3])?;
                        for a in r[0]..=r[2] {
                            b.spread(s, [a, r[1]], [a, r[1] + 1, a, r[3]])?;
                        }
                    }
                    Ok(())
                })?;
            }
            "pastespecial" => self.paste_special(s, r, v)?,
            "link" => {
                let t = v["target"].as_str().unwrap_or("").trim().to_string();
                let tooltip = v["tip"].as_str().filter(|t| !t.is_empty()).map(str::to_string);
                let web = t.contains("://") || t.starts_with("mailto:");
                if t.is_empty() {
                    return Err("ยังไม่ได้ใส่ที่อยู่ของลิงก์".into());
                }
                let low = t.to_lowercase();
                if low.starts_with("javascript:") || low.starts_with("data:") || low.starts_with("vbscript:") {
                    return Err("ลิงก์แบบนี้ไม่ปลอดภัย จึงไม่รับ".into());
                }
                let l = if v["inside"].as_bool().unwrap_or(false) {
                    if refs(&t).is_empty() {
                        return Err("ใส่ตำแหน่งในไฟล์ เช่น แผ่น1!A1".into());
                    }
                    Link::Internal { location: t.clone(), tooltip }
                } else {
                    Link::External { target: if web { t.clone() } else if t.contains('@') { format!("mailto:{t}") } else { format!("https://{t}") }, tooltip }
                };
                let label = v["label"].as_str().filter(|t| !t.is_empty()).map(str::to_string).or_else(|| self.text(s, r[0], r[1]).is_empty().then_some(t));
                self.um.set_cell_link(s, r[0], r[1], l, label.as_deref())?;
            }
            "unlink" => {
                let r = self.used(s, r);
                for a in r[0]..=r[2] {
                    for b in r[1]..=r[3] {
                        if self.um.get_cell_link(s, a, b)?.is_some() {
                            self.um.delete_cell_link(s, a, b)?;
                        }
                    }
                }
            }
            "note" => {
                let n: Note = field(v)?;
                self.xm(s).notes.insert((r[0], r[1]), n);
            }
            "delnote" => self.xm(s).notes.retain(|p, _| !inside(r, p.0, p.1)),
            "chart_add" => out = json!(self.chart_add(s, r, v)?),
            "chart_set" => {
                let id = int(&v["id"], 0) as u32;
                let x = self.xm(s);
                let c = x.charts.iter_mut().find(|c| c.id == id).ok_or("ไม่พบกราฟ")?;
                let mut j = serde_json::to_value(&*c).map_err(|e| e.to_string())?;
                if let (Value::Object(j), Value::Object(v)) = (&mut j, v) {
                    j.extend(v.clone());
                }
                *c = field(&j)?;
            }
            "chart_data" => {
                // Same looks, other cells.
                let id = int(&v["id"], 0) as u32;
                let ser = self.guess(s, r, v["byrow"].as_bool(), self.x(s).charts.iter().find(|c| c.id == id).is_some_and(|c| c.kind == "scatter"))?;
                let x = self.xm(s);
                let c = x.charts.iter_mut().find(|c| c.id == id).ok_or("ไม่พบกราฟ")?;
                c.ser = ser.into_iter().enumerate().map(|(i, n)| Ser { color: c.ser.get(i).map(|o| o.color.clone()).unwrap_or_default(), kind: c.ser.get(i).map(|o| o.kind.clone()).unwrap_or_default(), ..n }).collect();
                c.raw = None;
            }
            "obj_move" => {
                let id = int(&v["id"], 0) as u32;
                let (at, size): (Option<[f64; 4]>, Option<[f64; 2]>) = (field(&v["at"])?, field(&v["size"])?);
                let x = self.xm(s);
                let (a, z) = match x.charts.iter_mut().find(|c| c.id == id) {
                    Some(c) => (&mut c.at, &mut c.size),
                    None => x.pics.iter_mut().find(|c| c.id == id).map(|p| (&mut p.at, &mut p.size)).ok_or("ไม่พบรูป")?,
                };
                *a = at.unwrap_or(*a);
                *z = size.unwrap_or(*z).map(|v| v.max(16.0));
            }
            "obj_del" => {
                let id = int(v, 0) as u32;
                let x = self.xm(s);
                x.charts.retain(|c| c.id != id);
                x.pics.retain(|c| c.id != id);
            }
            "pic_alt" => {
                let id = int(&v["id"], 0) as u32;
                if let Some(p) = self.xm(s).pics.iter_mut().find(|p| p.id == id) {
                    p.alt = v["alt"].as_str().unwrap_or("").into();
                }
            }
            "filter" => {
                // On or off, as the button does.
                if let Some(i) = self.x(s).tables.iter().position(|t| inside(t.r, r[0], r[1])) {
                    let t = self.x(s).tables[i].clone();
                    if t.filter.is_some() {
                        self.show_all(s, t.r)?;
                        self.xm(s).tables[i].filter = None;
                    } else if t.head {
                        self.xm(s).tables[i].filter = Some(Filter { r: body_and_head(&t), ..Default::default() });
                    }
                } else if let Some(f) = self.x(s).filter.clone() {
                    self.show_all(s, f.r)?;
                    self.xm(s).filter = None;
                } else {
                    let r = if r[0] == r[2] { self.region(s, r) } else { self.used(s, r) };
                    if r[0] == r[2] {
                        return Err("เลือกช่องในตารางข้อมูลที่มีหัวตารางก่อน".into());
                    }
                    self.xm(s).filter = Some(Filter { r, ..Default::default() });
                }
            }
            "filter_set" => {
                let (w, c) = (int(&v["which"], -1), int(&v["col"], 0));
                let k: Option<Crit> = field(&v["crit"])?;
                let f = self.filter_mut(s, w).ok_or("ไม่พบตัวกรอง")?;
                match k {
                    Some(k) => { f.cols.insert(c, k); }
                    None => { f.cols.remove(&c); }
                }
                self.refilter(s, w)?;
            }
            "filter_clear" => {
                for w in self.filters(s) {
                    if let Some(f) = self.filter_mut(s, w) {
                        f.cols.clear();
                    }
                    self.refilter(s, w)?;
                }
            }
            "filter_again" => {
                for w in self.filters(s) {
                    self.refilter(s, w)?;
                }
            }
            "sort" => {
                let (keys, head): (Vec<(i32, bool)>, bool) = if v.is_array() {
                    (vec![(int(&v[0], r[1]), v[1].as_bool().unwrap_or(false))], false)
                } else {
                    (field::<Vec<(i32, bool)>>(&v["keys"])?, v["head"].as_bool().unwrap_or(false))
                };
                let r = if head { [r[0] + 1, r[1], r[2], r[3]] } else { r };
                self.sort(s, r, &keys)?;
            }
            "dedup" => {
                let (cols, head): (Vec<i32>, bool) = (field(&v["cols"])?, v["head"].as_bool().unwrap_or(false));
                let r = self.used(s, r);
                let r = [r[0] + head as i32, r[1], r[2].min(self.dim(s)[2]), r[3]];
                let mut seen = HashSet::new();
                let keep: Vec<i32> = (r[0]..=r[2]).filter(|a| seen.insert(cols.iter().map(|c| self.text(s, *a, *c).to_lowercase()).collect::<Vec<_>>())).collect();
                let gone = (r[2] - r[0] + 1) as usize - keep.len();
                if gone > 0 {
                    self.reorder(s, r, &keep)?;
                }
                out = json!([gone, keep.len()]);
            }
            "textcols" => out = json!(self.text_cols(s, r, v)?),
            "series" => self.series(s, r, v)?,
            "replace" => out = json!(self.replace(s, v)?),
            "goal" => out = json!(self.goal(s, r, v)?),
            "subtotal" => self.subtotal(s, r, v)?,
            "subtotal_del" => self.subtotal_del(s, r)?,
            "pivot" => out = json!(self.pivot(s, r, v)?),
            "group" | "ungroup" => {
                let rows = v.as_bool().unwrap_or(true);
                let (a, b) = if rows { (r[0], r[2]) } else { (r[1], r[3]) };
                if b - a > 5000 {
                    return Err("เลือกมากเกินไป ลองเลือกให้แคบลง".into());
                }
                let x = self.xm(s);
                let g = if rows { &mut x.rows } else { &mut x.cols };
                for i in a..=b {
                    let l = g.get(&i).copied().unwrap_or(0);
                    if name == "group" { g.insert(i, (l + 1).min(7)); } else if l > 1 { g.insert(i, l - 1); } else { g.remove(&i); }
                }
                if name == "ungroup" {
                    if rows { self.um.set_rows_hidden(s, a, b, false)? } else { self.um.set_columns_hidden(s, a, b, false)? }
                }
            }
            "fold" => {
                // One group, or a list of them for the level buttons.
                let one = [v.clone()];
                let l = if v[0].is_array() { v.as_array().map_or(&one[..], |l| &l[..]) } else { &one[..] };
                for v in l {
                    let (rows, a, b, hide) = (v[0].as_bool().unwrap_or(true), int(&v[1], 1), int(&v[2], 1), v[3].as_bool().unwrap_or(true));
                    if rows { self.um.set_rows_hidden(s, a, b, hide)? } else { self.um.set_columns_hidden(s, a, b, hide)? }
                }
            }
            "dv_set" => {
                let mut d: Dv = field(v)?;
                let r = self.used_or(s, r);
                d.r = vec![r];
                if matches!(d.kind.as_str(), "list" | "custom") && d.f1.trim().is_empty() {
                    return Err("ยังไม่ได้ใส่รายการหรือสูตร".into());
                }
                if d.kind == "list" && !d.f1.trim_start().starts_with('=') {
                    // Typed choices are kept as "a,b,c", at most 255 letters as Excel allows.
                    let t: Vec<&str> = d.f1.split([',', '\n']).map(|t| t.trim().trim_matches('"')).filter(|t| !t.is_empty()).collect();
                    d.f1 = format!("\"{}\"", t.join(","));
                    if d.f1.chars().count() > 257 {
                        return Err("รายการที่พิมพ์เองยาวได้ไม่เกิน 255 ตัวอักษร ถ้ายาวกว่านี้ให้พิมพ์รายการไว้ในช่อง แล้วใส่ช่วงช่องแทน เช่น =$A$1:$A$20".into());
                    }
                }
                d.f1 = d.f1.trim().trim_start_matches('=').into();
                d.f2 = d.f2.trim().trim_start_matches('=').into();
                if matches!(d.kind.as_str(), "date" | "whole" | "decimal" | "textLength" | "time") {
                    for f in [&mut d.f1, &mut d.f2] {
                        if let Some(n) = number(f) {
                            *f = n.to_string();
                        }
                    }
                    if d.f1.is_empty() || matches!(d.op.as_str(), "between" | "notBetween") && d.f2.is_empty() {
                        return Err("ใส่ค่าที่ยอมรับให้ครบ".into());
                    }
                }
                let x = self.xm(s);
                cut_rules(&mut x.dv, r);
                x.dv.push(d);
            }
            "dv_del" => {
                let r = self.used_or(s, r);
                cut_rules(&mut self.xm(s).dv, r);
            }
            "cf_add" => {
                let rule = cf_rule(v)?;
                self.um.add_conditional_formatting(s, &ref_text(self.used_or(s, r), [false; 4]), rule)?;
            }
            "cf_del" => self.um.delete_conditional_formatting(s, int(v, 0) as u32)?,
            "cf_move" => {
                let i = int(&v[0], 0) as u32;
                if v[1].as_bool().unwrap_or(true) { self.um.raise_conditional_formatting_priority(s, i)? } else { self.um.lower_conditional_formatting_priority(s, i)? }
            }
            "cf_clear" => {
                let all = v.as_bool().unwrap_or(false);
                let mut l: Vec<usize> = self.um.get_conditional_formatting_list(s)?.into_iter().filter(|c| all || parse_ranges(&c.range).iter().any(|q| overlap(*q, r))).map(|c| c.index).collect();
                l.sort_unstable();
                for i in l.into_iter().rev() {
                    self.um.delete_conditional_formatting(s, i as u32)?;
                }
            }
            "table_add" => {
                let r = if r[0] == r[2] && r[1] == r[3] { self.region(s, r) } else { self.used(s, r) };
                let head = v["head"].as_bool().unwrap_or(true);
                if self.x(s).tables.iter().any(|t| overlap(t.r, r)) {
                    return Err("ช่วงนี้มีตารางอยู่แล้ว".into());
                }
                if self.um.get_merged_cells(s)?.iter().any(|m| overlap(r, [m.row, m.column, m.row + m.height - 1, m.column + m.width - 1])) {
                    return Err("ในช่วงนี้มีช่องที่ผสานไว้ แยกช่องก่อนแล้วลองใหม่".into());
                }
                if let Some(f) = self.x(s).filter.clone().filter(|f| overlap(f.r, r)) {
                    self.show_all(s, f.r)?;
                    self.xm(s).filter = None;
                }
                let r = if r[0] == r[2] && head { [r[0], r[1], r[2] + 1, r[3]] } else { r };
                let mut t = Table { name: free_name("Table1", &self.table_names()), r, head, style: v["style"].as_str().unwrap_or("TableStyleMedium2").into(), ..Default::default() };
                if head {
                    t.filter = Some(Filter { r, ..Default::default() });
                }
                self.xm(s).tables.push(t);
            }
            "table_set" => {
                let i = int(&v["i"], 0) as usize;
                let old = self.x(s).tables.get(i).cloned().ok_or("ไม่พบตาราง")?;
                let mut j = serde_json::to_value(&old).map_err(|e| e.to_string())?;
                if let (Value::Object(j), Value::Object(v)) = (&mut j, v) {
                    j.extend(v.clone().into_iter().filter(|x| x.0 != "i" && x.0 != "total"));
                }
                let mut t: Table = field(&j)?;
                if t.name != old.name {
                    let good = t.name.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') && t.name.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.') || crate::thai::is_thai(c)) && refs(&t.name).is_empty();
                    if !good || self.table_names().contains(&t.name.to_lowercase()) {
                        return Err("ชื่อตารางต้องขึ้นต้นด้วยตัวอักษร ไม่มีเว้นวรรค และไม่ซ้ำกับชื่ออื่น".into());
                    }
                }
                if t.r[2] - t.r[0] < (t.head as i32 + t.total as i32) {
                    return Err("ตารางต้องมีข้อมูลอย่างน้อยหนึ่งแถว".into());
                }
                if let Some(total) = v["total"].as_bool().filter(|x| *x != t.total) {
                    if total {
                        let n = t.r[2] + 1;
                        self.um.insert_rows(s, n, 1)?;
                        self.shift(s, Shift { rows: true, at: n, n: 1 });
                        t.r[2] = n;
                        self.um.set_user_input(s, n, t.r[1], "ผลรวม")?;
                        for c in t.r[1] + 1..=t.r[3] {
                            if self.num(s, n - 1, c).is_some() {
                                self.um.set_user_input(s, n, c, &format!("=SUBTOTAL(109,{q}{}:{q}{})", old.r[0] + old.head as i32, n - 1, q = col_name(c)))?;
                            }
                        }
                    } else {
                        let n = t.r[2];
                        self.um.delete_rows(s, n, 1)?;
                        self.shift(s, Shift { rows: true, at: n, n: -1 });
                        t.r[2] = n - 1;
                    }
                    t.total = total;
                }
                let whole = body_and_head(&t);
                if !t.head {
                    t.filter = None;
                } else if let Some(f) = &mut t.filter {
                    f.r = whole;
                }
                self.xm(s).tables[i] = t;
            }
            "table_del" => {
                // Looks and cells stay as ordinary formatting.
                let i = int(v, 0) as usize;
                let t = self.x(s).tables.get(i).cloned().ok_or("ไม่พบตาราง")?;
                if t.filter.as_ref().is_some_and(|f| !f.cols.is_empty()) {
                    self.show_all(s, t.r)?;
                }
                let mut st = BTreeMap::new();
                for a in t.r[0]..=t.r[2] {
                    for b in t.r[1]..=t.r[3] {
                        let mut x = self.um.get_model().get_style_for_cell(s, a, b)?;
                        self.dress(s, a, b, &mut x);
                        st.insert((a, b), x);
                    }
                }
                self.xm(s).tables.remove(i);
                self.restyle(s, t.r, |a, b, x| x.clone_from(&st[&(a, b)]))?;
            }
            "name_set" => {
                let (old, new, f) = (v["old"].as_str().unwrap_or(""), v["name"].as_str().unwrap_or("").trim(), v["ref"].as_str().unwrap_or("").trim());
                let f = f.trim_start_matches('=');
                // Bare cells need their sheet; the engine keeps names for the whole file.
                let own = quote(&self.sheet_list()[s as usize].1);
                let f = rewrite(f, |x| format!("{}!{}", x.sheet.as_ref().map_or(own.clone(), |n| quote(n)), ref_text(x.r, [true; 4])));
                let (old, new, f) = (&names::encode(old), &names::encode(new), names::encode(&f));
                if old.is_empty() { self.um.new_defined_name(new, None, &f) } else { self.um.update_defined_name(old, None, new, None, &f) }
                    .map_err(|e| if e.contains("lready") || e.contains("exist") { "มีชื่อนี้อยู่แล้ว".into() } else { format!("ใช้ชื่อหรือตำแหน่งนี้ไม่ได้ ชื่อต้องไม่มีเว้นวรรคและไม่เหมือนชื่อช่อง ({e})") })?;
            }
            "name_del" => {
                let n = names::encode(sv);
                let scope = self.um.get_defined_name_list().into_iter().find(|x| x.0 == n).and_then(|x| x.1);
                self.um.delete_defined_name(&n, scope)?;
            }
            "page" => {
                let mut j = serde_json::to_value(&self.x(s).page).map_err(|e| e.to_string())?;
                if let (Value::Object(j), Value::Object(v)) = (&mut j, v) {
                    j.extend(v.clone());
                }
                let p: Page = field(&j)?;
                self.xm(s).page = p;
            }
            "break" => {
                let p = &mut self.xm(s).page;
                match sv {
                    "clear" => {
                        p.rbreaks.clear();
                        p.cbreaks.clear();
                    }
                    "del" => {
                        p.rbreaks.retain(|x| *x != r[0]);
                        p.cbreaks.retain(|x| *x != r[1]);
                    }
                    _ => {
                        if r[0] == 1 && r[1] == 1 {
                            return Err("เลือกช่องที่จะให้ขึ้นหน้าใหม่ก่อน (ไม่ใช่ A1)".into());
                        }
                        for (b, i) in [(&mut p.rbreaks, r[0]), (&mut p.cbreaks, r[1])] {
                            if i > 1 && !b.contains(&i) {
                                b.push(i);
                                b.sort_unstable();
                            }
                        }
                    }
                }
            }
            "protect" => {
                let mut p: BTreeMap<String, String> = [("objects", "1"), ("scenarios", "1")].into_iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
                for k in v["allow"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                    if k == "objects" { p.remove("objects"); } else { p.insert(k.into(), "0".into()); }
                }
                let pw = v["pw"].as_str().unwrap_or("");
                if !pw.is_empty() {
                    let salt: Vec<u8> = field(&v["salt"])?;
                    p.insert("algorithmName".into(), "SHA-512".into());
                    p.insert("hashValue".into(), b64(&Self::pass(pw, &salt, 100_000)));
                    p.insert("saltValue".into(), b64(&salt));
                    p.insert("spinCount".into(), "100000".into());
                }
                self.xm(s).protect = Some(p);
            }
            "unprotect" => self.unprotect(s, sv)?,
            _ => return Err(format!("ไม่รู้จักคำสั่ง {name}")),
        }
        Ok(out)
    }

    /// Whole columns stay whole for rules; only their size is checked.
    fn used_or(&self, _s: u32, r: R4) -> R4 {
        r
    }

    fn rename(&mut self, s: u32, new: &str) -> Res {
        let old = self.sheet_list()[s as usize].1.clone();
        self.um.rename_sheet(s, new)?;
        let id = self.id(s);
        if self.ex.values().all(|x| x.dv.is_empty() && x.charts.is_empty()) {
            return Ok(());
        }
        let q = quote(new);
        for x in Rc::make_mut(&mut self.ex).values_mut() {
            for d in &mut x.dv {
                for f in [&mut d.f1, &mut d.f2] {
                    *f = rewrite(f, |x| match &x.sheet {
                        Some(n) => format!("{}!{}", if *n == old { q.clone() } else { quote(n) }, ref_text(x.r, x.fixed)),
                        None => ref_text(x.r, x.fixed),
                    });
                }
            }
            for c in &mut x.charts {
                if c.ser.iter().any(|q| [q.nref, q.cats, q.vals].into_iter().flatten().any(|f| f.s == id)) {
                    c.raw = None;
                }
            }
        }
        Ok(())
    }

    /// Copy one cell over a range, formulas moving along.
    fn spread(&mut self, s: u32, from: [i32; 2], to: R4) -> Res {
        let t = self.um.get_cell_content(s, from[0], from[1])?;
        for a in to[0]..=to[2] {
            for b in to[1]..=to[3] {
                let n = if t.starts_with('=') { self.um.get_model().extend_to(s, from[0], from[1], a, b)? } else { t.clone() };
                if self.um.get_cell_content(s, a, b)? != n {
                    self.set(s, a, b, &n)?;
                }
            }
        }
        Ok(())
    }

    /// The block of filled cells around a cell, as Ctrl+A finds it.
    pub fn region(&self, s: u32, r: R4) -> R4 {
        let d = self.dim(s);
        let has = |q: R4| (q[0].max(1)..=q[2].min(d[2])).any(|a| (q[1].max(1)..=q[3].min(d[3])).any(|b| !matches!(self.value(s, a, b), CellValue::None)));
        let mut r = [r[0], r[1], r[0], r[1]];
        loop {
            let o = r;
            if r[0] > 1 && has([r[0] - 1, r[1] - 1, r[0] - 1, r[3] + 1]) {
                r[0] -= 1;
            }
            if has([r[2] + 1, r[1] - 1, r[2] + 1, r[3] + 1]) {
                r[2] += 1;
            }
            if r[1] > 1 && has([r[0] - 1, r[1] - 1, r[2] + 1, r[1] - 1]) {
                r[1] -= 1;
            }
            if has([r[0] - 1, r[3] + 1, r[2] + 1, r[3] + 1]) {
                r[3] += 1;
            }
            if o == r {
                break;
            }
        }
        // An empty starting cell can leave blank edges.
        while r[0] < r[2] && !has([r[0], r[1], r[0], r[3]]) {
            r[0] += 1;
        }
        while r[1] < r[3] && !has([r[0], r[1], r[2], r[1]]) {
            r[1] += 1;
        }
        r
    }

    // ---- tables ----

    fn table_names(&self) -> Vec<String> {
        self.ex.values().flat_map(|x| x.tables.iter().map(|t| t.name.to_lowercase())).chain(self.um.get_defined_name_list().into_iter().map(|n| names::decode(&n.0).to_lowercase())).collect()
    }

    /// Tables grow when something is typed right below or beside them, and every heading has its own text.
    pub(super) fn fix_tables(&mut self, s: u32, r: R4) -> Res {
        if self.x(s).tables.is_empty() {
            return Ok(());
        }
        for i in 0..self.x(s).tables.len() {
            let t = self.x(s).tables[i].clone();
            let one = r[0] == r[2] && r[1] == r[3] && !matches!(self.value(s, r[0], r[1]), CellValue::None);
            let mut q = t.r;
            if one && !t.total && r[0] == t.r[2] + 1 && r[1] >= t.r[1] && r[1] <= t.r[3] {
                q[2] += 1;
            }
            if one && r[1] == t.r[3] + 1 && r[0] >= t.r[0] && r[0] <= t.r[2] {
                q[3] += 1;
            }
            if q != t.r && !self.x(s).tables.iter().enumerate().any(|(j, o)| j != i && overlap(o.r, q)) {
                let x = &mut self.xm(s).tables[i];
                x.r = q;
                let f = body_and_head(x);
                if let Some(k) = &mut x.filter {
                    k.r = f;
                }
                // New rows continue the formulas of the row above.
                if q[2] > t.r[2] && t.r[2] > t.r[0] + t.head as i32 {
                    for c in q[1]..=q[3] {
                        if self.um.get_cell_content(s, q[2], c)?.is_empty() && self.um.get_cell_content(s, q[2] - 1, c)?.starts_with('=') {
                            let f = self.um.get_model().extend_to(s, q[2] - 1, c, q[2], c)?;
                            self.set(s, q[2], c, &f)?;
                        }
                    }
                }
            }
            if t.head {
                let mut used: Vec<String> = vec![];
                for c in q[1]..=q[3] {
                    let v = self.value(s, q[0], c);
                    let mut n = self.text(s, q[0], c);
                    let was = n.clone();
                    if n.is_empty() {
                        n = format!("คอลัมน์{}", c - q[1] + 1);
                    }
                    if used.contains(&n.to_lowercase()) {
                        let base = n.clone();
                        let mut k = 2;
                        while used.contains(&n.to_lowercase()) {
                            n = format!("{base}{k}");
                            k += 1;
                        }
                    }
                    used.push(n.to_lowercase());
                    if n != was || !matches!(v, CellValue::String(_)) || self.um.get_cell_content(s, q[0], c)?.starts_with('=') {
                        let t = if number(&n).is_some() || n.starts_with('=') { format!("'{n}") } else { n };
                        self.set(s, q[0], c, &t)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Paint a table's style under the cell's own.
    pub(super) fn dress(&self, s: u32, r: i32, c: i32, st: &mut Style) {
        let Some(t) = self.x(s).tables.iter().find(|t| inside(t.r, r, c)) else { return };
        let (fam, n) = match t.style.strip_prefix("TableStyle") {
            Some(x) => {
                let i = x.find(|c: char| c.is_ascii_digit()).unwrap_or(x.len());
                (&x[..i], x[i..].parse::<i32>().unwrap_or(1).max(1))
            }
            None => return,
        };
        let hue = (n - 1) % 7;
        let accent = if hue == 0 { "595959".to_string() } else { self.theme_color(&format!("accent{hue}")) };
        let tint = |t: f32| Color::Rgb(format!("#{}", chart::tint(&accent, t)));
        let solid = Color::Rgb(format!("#{accent}"));
        let white = Color::Rgb("#FFFFFF".into());
        let head = t.head && r == t.r[0];
        let total = t.total && r == t.r[2];
        let odd = (r - t.r[0] - t.head as i32) % 2 == 0;
        let band = !head && !total && (t.rows && odd || t.cols && (c - t.r[1]) % 2 == 0);
        let group = (n - 1) / 7;
        let (mut fill, mut ink, mut line) = (None, None, None);
        match fam {
            "Light" => {
                line = Some(tint(if group == 0 { 0.35 } else { 0.1 }));
                match group {
                    0 | 2 => fill = band.then(|| tint(0.82)),
                    _ => if head { fill = Some(solid.clone()); ink = Some(white.clone()) },
                }
            }
            "Dark" => {
                fill = Some(if head { Color::Rgb("#1F1F1F".into()) } else if band { tint(0.12) } else { tint(0.3) });
                ink = Some(white.clone());
            }
            _ => {
                if head && group != 3 {
                    fill = Some(solid.clone());
                    ink = Some(white.clone());
                } else {
                    fill = match group {
                        0 => band.then(|| tint(0.82)),
                        1 => Some(if band { tint(0.6) } else { tint(0.82) }),
                        2 => band.then(|| Color::Rgb("#E3E3E3".into())),
                        _ => Some(if band && !head { tint(0.6) } else { tint(0.8) }),
                    };
                }
                line = Some(match group { 1 => white.clone(), 2 => Color::Rgb("#262626".into()), _ => tint(0.45) });
            }
        }
        if matches!(st.fill.color, Color::None) {
            if let Some(f) = fill {
                st.fill.color = f;
            }
        }
        let plain = match &st.font.color { Color::None => true, Color::Theme(1, t) => *t == 0.0, Color::Rgb(c) => c == "#000000", _ => false };
        if let Some(i) = ink.filter(|_| plain) {
            st.font.color = i;
        }
        st.font.b |= head || total || t.first && c == t.r[1] || t.last && c == t.r[3];
        if let Some(l) = line {
            let it = |style| Some(BorderItem { style, color: l.clone() });
            let all = fam == "Medium" && matches!(group, 1 | 3) || fam == "Light" && group == 2;
            let edge = fam != "Medium" || group != 2;
            let b = &mut st.border;
            if b.top.is_none() && (total || r == t.r[0] || all || edge && (group == 0 || group == 1) && fam == "Medium" || fam == "Light" && group == 1) {
                b.top = it(if total { BorderStyle::Double } else { BorderStyle::Thin });
            }
            if b.bottom.is_none() && (head || r == t.r[2] || all) {
                b.bottom = it(BorderStyle::Thin);
            }
            if b.left.is_none() && (all || edge && c == t.r[1] && !(fam == "Light" && group == 0)) {
                b.left = it(BorderStyle::Thin);
            }
            if b.right.is_none() && (all || edge && c == t.r[3] && !(fam == "Light" && group == 0)) {
                b.right = it(BorderStyle::Thin);
            }
        }
    }

    // ---- filters ----

    fn filters(&self, s: u32) -> Vec<i32> {
        let x = self.x(s);
        x.filter.iter().map(|_| -1).chain(x.tables.iter().enumerate().filter(|t| t.1.filter.is_some()).map(|t| t.0 as i32)).collect()
    }
    fn filter_of(&self, s: u32, w: i32) -> Option<&Filter> {
        let x = self.x(s);
        if w < 0 { x.filter.as_ref() } else { x.tables.get(w as usize)?.filter.as_ref() }
    }
    fn filter_mut(&mut self, s: u32, w: i32) -> Option<&mut Filter> {
        let x = self.xm(s);
        if w < 0 { x.filter.as_mut() } else { x.tables.get_mut(w as usize)?.filter.as_mut() }
    }

    pub(super) fn hidden_rows(&self, s: u32) -> HashSet<i32> {
        self.um.get_model().workbook.worksheet(s).map(|w| w.rows.iter().filter(|r| r.hidden).map(|r| r.r).collect()).unwrap_or_default()
    }
    fn show_all(&mut self, s: u32, r: R4) -> Res {
        let h = self.hidden_rows(s);
        self.set_hidden(s, r[0], r[2], &h, |_| false)
    }

    fn set_hidden(&mut self, s: u32, a: i32, b: i32, now: &HashSet<i32>, want: impl Fn(i32) -> bool) -> Res {
        let mut i = a;
        while i <= b {
            let w = want(i);
            if now.contains(&i) == w {
                i += 1;
                continue;
            }
            let mut e = i;
            while e < b && want(e + 1) == w && now.contains(&(e + 1)) != w {
                e += 1;
            }
            self.um.set_rows_hidden(s, i, e, w)?;
            i = e + 1;
        }
        Ok(())
    }

    fn passes(&self, s: u32, r: i32, c: i32, k: &Crit, limit: f64) -> bool {
        match k {
            Crit::Values { v, blank } => {
                let t = self.text(s, r, c);
                if t.is_empty() { *blank } else { v.iter().any(|x| x.eq_ignore_ascii_case(&t) || x.to_lowercase() == t.to_lowercase()) }
            }
            Crit::Custom { a, b, and } => {
                let one = |(op, val): &(String, String)| {
                    let t = self.text(s, r, c);
                    let n = self.num(s, r, c);
                    match (n, number(val)) {
                        (Some(n), Some(v)) if op != "contains" => match op.as_str() {
                            "greaterThan" => n > v,
                            "greaterThanOrEqual" => n >= v,
                            "lessThan" => n < v,
                            "lessThanOrEqual" => n <= v,
                            "notEqual" => (n - v).abs() > 1e-9,
                            _ => (n - v).abs() <= 1e-9 || t == *val,
                        },
                        (None, Some(_)) if op.contains("Than") => false,
                        _ => match op.as_str() {
                            "notEqual" => !wild(val, &t),
                            "greaterThan" => thai_key(&t) > thai_key(val),
                            "greaterThanOrEqual" => thai_key(&t) >= thai_key(val),
                            "lessThan" => !t.is_empty() && thai_key(&t) < thai_key(val),
                            "lessThanOrEqual" => !t.is_empty() && thai_key(&t) <= thai_key(val),
                            _ => wild(val, &t),
                        },
                    }
                };
                match b {
                    Some(b) if *and => one(a) && one(b),
                    Some(b) => one(a) || one(b),
                    None => one(a),
                }
            }
            Crit::Top { bottom, .. } => self.num(s, r, c).is_some_and(|n| if *bottom { n <= limit } else { n >= limit }),
            Crit::Average { above } => self.num(s, r, c).is_some_and(|n| if *above { n > limit } else { n < limit }),
        }
    }

    fn limit(&self, s: u32, f: &Filter, c: i32, k: &Crit) -> f64 {
        let all = || (f.r[0] + 1..=f.r[2]).filter_map(|r| self.num(s, r, c)).collect::<Vec<_>>();
        match k {
            Crit::Top { n, percent, bottom } => {
                let mut v = all();
                v.sort_by(f64::total_cmp);
                if !bottom {
                    v.reverse();
                }
                let n = if *percent { (v.len() * *n as usize / 100).max(1) } else { *n as usize };
                v.get(n.clamp(1, v.len().max(1)) - 1).copied().unwrap_or(0.0)
            }
            Crit::Average { .. } => {
                let v = all();
                v.iter().sum::<f64>() / v.len().max(1) as f64
            }
            _ => 0.0,
        }
    }

    fn refilter(&mut self, s: u32, w: i32) -> Res {
        let Some(f) = self.filter_of(s, w).cloned() else { return Ok(()) };
        let lim: Vec<f64> = f.cols.iter().map(|(c, k)| self.limit(s, &f, *c, k)).collect();
        let now = self.hidden_rows(s);
        let end = f.r[2].min(self.dim(s)[2].max(f.r[0]));
        let hide: HashSet<i32> = (f.r[0] + 1..=end).filter(|r| !f.cols.iter().zip(&lim).all(|((c, k), l)| self.passes(s, *r, *c, k, *l))).collect();
        self.set_hidden(s, f.r[0] + 1, end, &now, |r| hide.contains(&r))
    }

    /// Filters this app has no name for become a list of the values they left showing.
    pub(super) fn settle_filters(&mut self) {
        for s in 0..self.sheet_list().len() as u32 {
            for w in self.filters(s) {
                let Some(f) = self.filter_of(s, w).cloned() else { continue };
                for (c, k) in &f.cols {
                    if !matches!(k, Crit::Values { v, .. } if v.first().is_some_and(|v| v == xlsx::SHOWN)) {
                        continue;
                    }
                    let h = self.hidden_rows(s);
                    let mut v: Vec<String> = (f.r[0] + 1..=f.r[2].min(self.dim(s)[2])).filter(|r| !h.contains(r)).map(|r| self.text(s, r, *c)).collect();
                    v.sort();
                    v.dedup();
                    let blank = v.first().is_some_and(String::is_empty);
                    v.retain(|t| !t.is_empty());
                    if let Some(f) = self.filter_mut(s, w) {
                        f.cols.insert(*c, Crit::Values { v, blank });
                    }
                }
            }
        }
    }

    // ---- moving rows ----

    fn sort(&mut self, s: u32, r: R4, keys: &[(i32, bool)]) -> Res {
        let d = self.dim(s);
        let r = [r[0], r[1], r[2].min(d[2]), r[3].min(d[3])];
        let mut rows: Vec<(Vec<(Option<f64>, String)>, i32)> = (r[0]..=r[2]).map(|a| (keys.iter().map(|k| (self.num(s, a, k.0), thai_key(&self.text(s, a, k.0)))).collect(), a)).collect();
        rows.sort_by(|a, b| {
            for (i, (_, desc)) in keys.iter().enumerate() {
                let (x, y) = (&a.0[i], &b.0[i]);
                let none = |v: &(Option<f64>, String)| v.0.is_none() && v.1 == "\0";
                // Empty cells stay last either way.
                let e = none(x).cmp(&none(y));
                let o = match (x.0, y.0) {
                    (Some(p), Some(q)) => p.total_cmp(&q),
                    (Some(_), None) => std::cmp::Ordering::Less,
                    (None, Some(_)) => std::cmp::Ordering::Greater,
                    _ => x.1.cmp(&y.1),
                };
                let o = e.then(if *desc { o.reverse() } else { o });
                if o.is_ne() {
                    return o;
                }
            }
            std::cmp::Ordering::Equal
        });
        self.reorder(s, r, &rows.iter().map(|x| x.1).collect::<Vec<_>>())?;
        for w in self.filters(s) {
            self.refilter(s, w)?;
        }
        Ok(())
    }

    /// Put the listed rows of `r` one under another from its top; rows left over become empty.
    fn reorder(&mut self, s: u32, r: R4, order: &[i32]) -> Res {
        if self.um.get_merged_cells(s)?.iter().any(|m| overlap(r, [m.row, m.column, m.row + m.height - 1, m.column + m.width - 1])) {
            return Err("ในช่วงนี้มีช่องที่ผสานไว้ จึงย้ายแถวไม่ได้ แยกช่องก่อนแล้วลองใหม่".into());
        }
        if order.iter().enumerate().all(|(i, a)| *a == r[0] + i as i32) && order.len() as i32 == r[2] - r[0] + 1 {
            return Ok(());
        }
        // Formulas that only use their own row move with it, as if copied there.
        let (mut moved, mut styles, mut mixed) = (vec![], vec![], false);
        let first: Vec<Style> = (r[1]..=r[3]).map(|c| self.um.get_model().get_style_for_cell(s, r[0], c)).collect::<Result<_, _>>()?;
        for a in r[0]..=r[2] {
            for c in r[1]..=r[3] {
                if leaves_row(&self.um.get_cell_content(s, a, c)?, a) {
                    return Err(format!("สูตรในช่อง {}{a} อ้างถึงแถวอื่น ถ้าย้ายแถวแล้วผลจะผิด จึงยังไม่ทำให้", col_name(c)));
                }
            }
        }
        for i in 0..=r[2] - r[0] {
            let from = order.get(i as usize).copied();
            let mut cells = vec![];
            let mut st = vec![];
            for c in r[1]..=r[3] {
                let Some(from) = from else {
                    cells.push(String::new());
                    st.push(self.um.get_model().get_style_for_cell(s, r[0] + i, c)?);
                    continue;
                };
                let t = self.um.get_cell_content(s, from, c)?;
                cells.push(if t.starts_with('=') { self.um.get_model().extend_to(s, from, c, r[0] + i, c)? } else { t });
                let y = self.um.get_model().get_style_for_cell(s, from, c)?;
                mixed |= y != first[(c - r[1]) as usize];
                st.push(y);
            }
            moved.push(cells);
            styles.push(st);
        }
        let x = self.x(s);
        let notes: Vec<_> = x.notes.iter().filter(|n| inside(r, n.0 .0, n.0 .1)).map(|(p, n)| (*p, n.clone())).collect();
        self.quiet(|b| {
            for (i, cells) in moved.iter().enumerate() {
                for (j, t) in cells.iter().enumerate() {
                    let (row, c) = (r[0] + i as i32, r[1] + j as i32);
                    if b.um.get_cell_content(s, row, c)? != *t {
                        b.set(s, row, c, t)?;
                    }
                }
            }
            if mixed {
                b.select(s, r)?;
                b.um.on_paste_styles(&styles)?;
            }
            Ok(())
        })?;
        if !notes.is_empty() {
            let x = self.xm(s);
            x.notes.retain(|p, _| !inside(r, p.0, p.1));
            for ((a, c), n) in notes {
                if let Some(i) = order.iter().position(|o| *o == a) {
                    x.notes.insert((r[0] + i as i32, c), n);
                }
            }
        }
        Ok(())
    }

    // ---- data tools ----

    fn paste_special(&mut self, s: u32, r: R4, v: &Value) -> Res {
        let c = self.clip.clone().ok_or("ยังไม่ได้คัดลอกช่องในไฟล์นี้")?.1;
        let g = |i: usize| c["range"][i].as_i64().unwrap_or(1) as i32;
        let fs = c["sheet"].as_u64().unwrap_or(0) as u32;
        let f = self.used(fs, [g(0), g(1), g(2), g(3)]);
        let what = v["what"].as_str().unwrap_or("all");
        let flip = v["flip"].as_bool().unwrap_or(false);
        let calc = v["calc"].as_str().unwrap_or("");
        let skip = v["skip"].as_bool().unwrap_or(false);
        if what == "widths" {
            for i in 0..=f[3] - f[1] {
                let w = self.um.get_column_width(fs, f[1] + i)?;
                self.um.set_columns_width(s, r[1] + i, r[1] + i, w)?;
            }
            return Ok(());
        }
        let mut cells = vec![];
        for a in f[0]..=f[2] {
            for b in f[1]..=f[3] {
                let (dr, dc) = (a - f[0], b - f[1]);
                let (y, x) = if flip { (r[0] + dc, r[1] + dr) } else { (r[0] + dr, r[1] + dc) };
                let raw = self.um.get_cell_content(fs, a, b)?;
                let t = if what == "values" || !raw.starts_with('=') {
                    self.as_input(fs, a, b)
                } else if flip {
                    let mut t = rewrite(&raw, |q| {
                        let sh = q.sheet.as_ref().map_or(String::new(), |n| quote(n) + "!");
                        let p = |i: usize, own: i32, other: i32| other + q.r[i] - own;
                        // Down becomes across; fixed cells stay where they are.
                        if q.fixed.iter().any(|f| *f) {
                            return sh + &ref_text(q.r, q.fixed);
                        }
                        sh + &ref_text([p(1, b, y), p(0, a, x), p(3, b, y), p(2, a, x)], [false; 4])
                    });
                    if t.contains("-") && refs(&t).len() != refs(&raw).len() {
                        t = self.as_input(fs, a, b);
                    }
                    t
                } else {
                    moved(&raw, y - a, x - b)
                };
                let st = self.um.get_model().get_style_for_cell(fs, a, b)?;
                cells.push((y, x, t, st, self.num(fs, a, b)));
            }
        }
        self.quiet(|k| {
            for (y, x, t, st, n) in &cells {
                if skip && t.is_empty() {
                    continue;
                }
                if what != "formats" {
                    let t = match (calc, n) {
                        ("", _) => t.clone(),
                        (_, None) => continue,
                        (op, Some(n)) => {
                            let old = k.um.get_cell_content(s, *y, *x)?;
                            let q = match op { "sub" => '-', "mul" => '*', "div" => '/', _ => '+' };
                            if let Some(old) = old.strip_prefix('=') {
                                format!("=({old}){q}({n})")
                            } else {
                                let m = k.num(s, *y, *x).unwrap_or(0.0);
                                let v = match q { '-' => m - n, '*' => m * n, '/' => m / n, _ => m + n };
                                if v.is_finite() { v.to_string() } else { format!("={m}/{n}") }
                            }
                        }
                    };
                    let keep = k.um.get_model().get_style_for_cell(s, *y, *x)?;
                    k.set(s, *y, *x, &t)?;
                    if matches!(what, "values" | "formulas") && k.um.get_model().get_style_for_cell(s, *y, *x)? != keep {
                        k.select(s, [*y, *x, *y, *x])?;
                        k.um.on_paste_styles(&[vec![keep]])?;
                    }
                }
                if matches!(what, "all" | "formats" | "valfmt") {
                    k.select(s, [*y, *x, *y, *x])?;
                    k.um.on_paste_styles(&[vec![st.clone()]])?;
                }
            }
            Ok(())
        })
    }

    fn text_cols(&mut self, s: u32, r: R4, v: &Value) -> Res<i32> {
        let seps: Vec<char> = v["seps"].as_str().unwrap_or(",").chars().collect();
        let (join, as_text) = (v["join"].as_bool().unwrap_or(false), v["text"].as_bool().unwrap_or(false));
        let r = self.used(s, r);
        let mut rows = vec![];
        let mut most = 1;
        for a in r[0]..=r[2].min(self.dim(s)[2]) {
            let t = self.text(s, a, r[1]);
            let (mut p, mut cur, mut q) = (vec![], String::new(), false);
            for c in t.chars() {
                if c == '"' {
                    q = !q;
                } else if !q && seps.contains(&c) {
                    if !(join && cur.is_empty() && !p.is_empty()) {
                        p.push(std::mem::take(&mut cur));
                    }
                } else {
                    cur.push(c);
                }
            }
            p.push(cur);
            most = most.max(p.len() as i32);
            rows.push((a, p));
        }
        if most == 1 {
            return Err("ไม่พบตัวคั่นที่เลือกในข้อความ".into());
        }
        if !v["over"].as_bool().unwrap_or(false) && rows.iter().any(|(a, p)| (1..p.len() as i32).any(|i| !matches!(self.value(s, *a, r[1] + i), CellValue::None))) {
            return Ok(-most);
        }
        self.quiet(|b| {
            for (a, p) in &rows {
                for (i, t) in p.iter().enumerate() {
                    let t = t.trim();
                    let code = t.len() > 1 && t.starts_with('0') && t.bytes().all(|b| b.is_ascii_digit());
                    if t.is_empty() {
                        b.set(s, *a, r[1] + i as i32, "")?;
                    } else {
                        b.put(s, *a, r[1] + i as i32, &if as_text || code || t.starts_with('=') { format!("'{t}") } else { t.to_string() })?;
                    }
                }
            }
            Ok(())
        })?;
        Ok(most)
    }

    fn series(&mut self, s: u32, r: R4, v: &Value) -> Res {
        let rows = v["down"].as_bool().unwrap_or(r[2] - r[0] >= r[3] - r[1]);
        let step = v["step"].as_f64().unwrap_or(1.0);
        let stop = v["stop"].as_f64();
        let kind = v["kind"].as_str().unwrap_or("linear").to_string();
        let lines = if rows { r[3] - r[1] } else { r[2] - r[0] };
        self.quiet(|b| {
            for l in 0..=lines {
                let (a, c) = if rows { (r[0], r[1] + l) } else { (r[0] + l, r[1]) };
                let Some(first) = b.num(s, a, c) else { continue };
                let n = if rows { r[2] - r[0] } else { r[3] - r[1] };
                let n = if n == 0 && stop.is_some() { 10_000 } else { n };
                let st = b.um.get_model().get_style_for_cell(s, a, c)?;
                let mut x = first;
                let ymd = crate::thai::serial_to_ymd(first);
                for i in 1..=n {
                    x = match kind.as_str() {
                        "growth" => x * step,
                        "weekday" => {
                            let mut y = x;
                            let mut left = step.abs().max(1.0) as i32;
                            while left > 0 {
                                y += step.signum();
                                if !matches!((y as i64 + 6).rem_euclid(7), 0 | 6) {
                                    left -= 1;
                                }
                            }
                            y
                        }
                        "month" | "year" => {
                            let (y, m, d) = ymd.ok_or("ช่องแรกต้องเป็นวันที่")?;
                            let k = (if kind == "year" { 12.0 } else { 1.0 } * step) as i32 * i;
                            let t = y * 12 + m as i32 - 1 + k;
                            let (y, m) = (t.div_euclid(12), t.rem_euclid(12) + 1);
                            // The 31st becomes the last day of shorter months.
                            let last = [31, if y % 4 == 0 && y % 100 != 0 || y % 400 == 0 { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][m as usize - 1];
                            typed_date(&format!("{}/{m}/{y}", d.min(last))).unwrap_or(0.0)
                        }
                        _ => first + step * i as f64,
                    };
                    if stop.is_some_and(|e| if step >= 0.0 { x > e + 1e-9 } else { x < e - 1e-9 }) || !x.is_finite() {
                        break;
                    }
                    let (a, c) = if rows { (a + i, c) } else { (a, c + i) };
                    // 0.1 + 0.2 should read 0.3
                    let x = (x * 1e12).round() / 1e12;
                    b.set(s, a, c, &x.to_string())?;
                    b.select(s, [a, c, a, c])?;
                    b.um.on_paste_styles(&[vec![st.clone()]])?;
                }
            }
            Ok(())
        })
    }

    pub fn find(&self, s: u32, v: &Value) -> Vec<[i32; 3]> {
        let q = v["q"].as_str().unwrap_or("").to_string();
        let (case, whole, inf, all) = (v["case"] == true, v["whole"] == true, v["formulas"] == true, v["all"] == true);
        if q.is_empty() {
            return vec![];
        }
        let low = q.to_lowercase();
        let special = q.contains(['*', '?', '~']);
        let hit = |t: &str| {
            if special {
                wild(&if whole { q.clone() } else { format!("*{q}*") }, t)
            } else if case {
                if whole { t == q } else { t.contains(&q) }
            } else {
                let t = t.to_lowercase();
                if whole { t == low } else { t.contains(&low) }
            }
        };
        let only: Option<R4> = field(&v["r"]).ok();
        let mut out = vec![];
        for k in if all { (0..self.sheet_list().len() as u32).collect::<Vec<_>>() } else { vec![s] } {
            let d = self.dim(k);
            let d = only.map_or(d, |r| [r[0].max(d[0]), r[1].max(d[1]), r[2].min(d[2]), r[3].min(d[3])]);
            for r in d[0]..=d[2] {
                for c in d[1]..=d[3] {
                    let t = if inf { self.content(k, r, c) } else { self.text(k, r, c) };
                    if !t.is_empty() && hit(&t) {
                        out.push([k as i32, r, c]);
                    }
                }
            }
        }
        out
    }

    fn replace(&mut self, s: u32, v: &Value) -> Res<usize> {
        let (q, to) = (v["q"].as_str().unwrap_or("").to_string(), v["to"].as_str().unwrap_or("").to_string());
        let mut f = v.clone();
        f["formulas"] = json!(true);
        let mut hits = self.find(s, &f);
        if let Ok(one) = field::<[i32; 3]>(&v["at"]) {
            hits.retain(|h| *h == one);
        }
        let case = v["case"] == true;
        for h in &hits {
            self.guard("replace", h[0] as u32, [h[1], h[2], h[1], h[2]])?;
        }
        self.quiet(|b| {
            for [k, r, c] in &hits {
                let k = *k as u32;
                let t = b.content(k, *r, *c);
                let n = if v["whole"] == true || q.contains(['*', '?']) {
                    to.clone()
                } else if case {
                    t.replace(&q, &to)
                } else {
                    swap_any_case(&t, &q, &to)
                };
                let n = if t.starts_with('\'') && !n.starts_with('\'') { format!("'{n}") } else { n };
                b.set(k, *r, *c, &n)?;
            }
            Ok(())
        })?;
        Ok(hits.len())
    }

    fn goal(&mut self, s: u32, r: R4, v: &Value) -> Res<f64> {
        let by: [i32; 2] = field(&v["by"])?;
        let want = v["value"].as_f64().ok_or("ใส่ค่าที่ต้องการเป็นตัวเลข")?;
        if !self.um.get_cell_content(s, r[0], r[1])?.starts_with('=') {
            return Err("ช่องเป้าหมายต้องเป็นสูตร".into());
        }
        if self.um.get_cell_content(s, by[0], by[1])?.starts_with('=') {
            return Err("ช่องที่ให้เปลี่ยนต้องเป็นตัวเลข ไม่ใช่สูตร".into());
        }
        let mut m = Model::from_bytes(&self.um.to_bytes(), "en")?;
        let mut f = |x: f64| -> Option<f64> {
            m.set_user_input(s, by[0], by[1], x.to_string()).ok()?;
            m.evaluate();
            match m.get_cell_value_by_index(s, r[0], r[1]) {
                Ok(CellValue::Number(n)) => Some(n - want),
                _ => None,
            }
        };
        let x0 = self.num(s, by[0], by[1]).unwrap_or(0.0);
        let bad = "หาค่าที่ทำให้ได้ผลตามต้องการไม่พบ";
        let near = (want.abs() * 1e-9).max(1e-9);
        let (mut a, mut fa) = (x0, f(x0).ok_or("สูตรเป้าหมายไม่ได้ผลเป็นตัวเลข")?);
        let mut b = if x0 == 0.0 { 1.0 } else { x0 * 1.1 };
        let mut fb = f(b).ok_or(bad)?;
        let mut best = if fa.abs() < fb.abs() { (a, fa) } else { (b, fb) };
        for _ in 0..60 {
            if best.1.abs() <= near {
                break;
            }
            if fb == fa {
                b = b * 2.0 + 1.0;
                fb = f(b).ok_or(bad)?;
                if fb == fa {
                    continue;
                }
            }
            let c = b - fb * (b - a) / (fb - fa);
            if !c.is_finite() {
                break;
            }
            let Some(fc) = f(c) else { break };
            (a, fa, b, fb) = (b, fb, c, fc);
            if fc.abs() < best.1.abs() {
                best = (c, fc);
            }
        }
        // Curves that throw the straight-line guess off: look for a change of sign and halve it.
        if best.1.abs() > near * 1000.0 {
            let mut w = x0.abs().max(1.0) * 0.1;
            let f0 = f(x0).ok_or(bad)?;
            'out: for _ in 0..60 {
                for x in [x0 - w, x0 + w] {
                    if let Some(y) = f(x) {
                        if y.signum() != f0.signum() {
                            let (mut l, mut h) = (x0, x);
                            for _ in 0..200 {
                                let c = (l + h) / 2.0;
                                let Some(y) = f(c) else { break };
                                if y.abs() < best.1.abs() {
                                    best = (c, y);
                                }
                                if y.signum() == f0.signum() { l = c } else { h = c }
                            }
                            break 'out;
                        }
                    }
                }
                w *= 1.6;
            }
        }
        if best.1.abs() > (want.abs() * 1e-6).max(1e-6) {
            return Err(bad.into());
        }
        let x = (best.0 * 1e10).round() / 1e10;
        self.set(s, by[0], by[1], &x.to_string())?;
        Ok(x)
    }

    fn subtotal(&mut self, s: u32, r: R4, v: &Value) -> Res {
        let r = if r[0] == r[2] { self.region(s, r) } else { self.used(s, r) };
        let r = [r[0], r[1], r[2].min(self.dim(s)[2]), r[3]];
        let by = int(&v["by"], r[1]);
        let fun = int(&v["fn"], 9);
        let cols: Vec<i32> = field(&v["cols"])?;
        if cols.is_empty() {
            return Err("เลือกคอลัมน์ที่จะคำนวณอย่างน้อยหนึ่งคอลัมน์".into());
        }
        if self.x(s).tables.iter().any(|t| overlap(t.r, r)) {
            return Err("ผลรวมย่อยใช้ในตารางที่จัดรูปแบบไว้ไม่ได้ แปลงเป็นช่วงธรรมดาก่อน".into());
        }
        let word = match fun { 1 => "เฉลี่ย", 3 => "จำนวน", 4 => "มากสุด", 5 => "น้อยสุด", _ => "รวม" };
        let mut groups: Vec<(i32, i32, String)> = vec![];
        for a in r[0] + 1..=r[2] {
            let t = self.text(s, a, by);
            match groups.last_mut() {
                Some(g) if g.2 == t => g.1 = a,
                _ => groups.push((a, a, t)),
            }
        }
        if groups.is_empty() {
            return Err("ไม่มีแถวข้อมูลใต้หัวตาราง".into());
        }
        let first = r[0] + 1;
        self.quiet(|b| {
            for g in groups.iter().rev() {
                b.um.insert_rows(s, g.1 + 1, 1)?;
                b.shift(s, Shift { rows: true, at: g.1 + 1, n: 1 });
            }
            let mut line = |at: i32, a: i32, z: i32, label: String| -> Res {
                b.set(s, at, by, &label)?;
                for c in &cols {
                    let q = col_name(*c);
                    b.set(s, at, *c, &format!("=SUBTOTAL({fun},{q}{a}:{q}{z})"))?;
                }
                b.um.update_range_style(&area(s, [at, r[1], at, r[3]]), "font.b", "true")
            };
            let mut at = 0;
            for (i, g) in groups.iter().enumerate() {
                at = g.1 + i as i32 + 1;
                line(at, g.0 + i as i32, at - 1, format!("{} {word}", if g.2.is_empty() { "(ว่าง)" } else { &g.2 }))?;
            }
            line(at + 1, first, at, format!("{word}ทั้งหมด"))?;
            let x = b.xm(s);
            for (i, g) in groups.iter().enumerate() {
                for k in g.0 + i as i32..=g.1 + i as i32 {
                    x.rows.insert(k, 2);
                }
                x.rows.insert(g.1 + i as i32 + 1, 1);
            }
            Ok(())
        })
    }

    fn subtotal_del(&mut self, s: u32, r: R4) -> Res {
        let r = if r[0] == r[2] { self.region(s, r) } else { self.used(s, r) };
        self.show_all(s, r)?;
        self.quiet(|b| {
            for a in (r[0]..=r[2]).rev() {
                let hit = (r[1]..=r[3]).any(|c| b.um.get_cell_content(s, a, c).is_ok_and(|t| t.to_uppercase().starts_with("=SUBTOTAL(")));
                if hit {
                    b.um.delete_rows(s, a, 1)?;
                    b.shift(s, Shift { rows: true, at: a, n: -1 });
                }
            }
            b.xm(s).rows.retain(|k, _| *k < r[0] || *k > r[2]);
            Ok(())
        })
    }

    /// A summary on a new sheet, made of formulas, so it follows the data.
    fn pivot(&mut self, s: u32, r: R4, v: &Value) -> Res<u32> {
        let r = if r[0] == r[2] { self.region(s, r) } else { self.used(s, r) };
        let r = [r[0], r[1], r[2].min(self.dim(s)[2]), r[3].min(self.dim(s)[3])];
        let rows: Vec<i32> = field(&v["rows"])?;
        let col: Option<i32> = field(&v["col"])?;
        let val = int(&v["val"], 0);
        let fun = v["fn"].as_str().unwrap_or("SUM").to_string();
        if r[2] <= r[0] || rows.is_empty() || val < r[1] {
            return Err("เลือกตารางที่มีหัวตาราง แล้วเลือกคอลัมน์สำหรับแถวและค่า".into());
        }
        let own = quote(&self.sheet_list()[s as usize].1);
        let rng = |c: i32| format!("{own}!{}", ref_text([r[0] + 1, c, r[2], c], [true; 4]));
        // Different values in reading order; numbers before text.
        let sorted = |b: &Book, cs: &[i32]| -> Vec<Vec<(String, String)>> {
            let mut seen = HashSet::new();
            let mut l: Vec<(Vec<(Option<f64>, String)>, Vec<(String, String)>)> = vec![];
            for a in r[0] + 1..=r[2] {
                let k: Vec<(String, String)> = cs.iter().map(|c| (b.as_input(s, a, *c), b.um.get_model().get_style_for_cell(s, a, *c).map(|s| s.num_fmt).unwrap_or_default())).collect();
                if k.iter().all(|x| x.0.is_empty()) || !seen.insert(k.iter().map(|x| x.0.to_lowercase()).collect::<Vec<_>>()) {
                    continue;
                }
                l.push((cs.iter().map(|c| (b.num(s, a, *c), thai_key(&b.text(s, a, *c)))).collect(), k));
            }
            l.sort_by(|a, b| {
                for (x, y) in a.0.iter().zip(&b.0) {
                    let o = match (x.0, y.0) { (Some(p), Some(q)) => p.total_cmp(&q), (Some(_), None) => std::cmp::Ordering::Less, (None, Some(_)) => std::cmp::Ordering::Greater, _ => x.1.cmp(&y.1) };
                    if o.is_ne() {
                        return o;
                    }
                }
                std::cmp::Ordering::Equal
            });
            l.into_iter().map(|x| x.1).collect()
        };
        let rl = sorted(self, &rows);
        let cl = col.map(|c| sorted(self, &[c])).unwrap_or_default();
        if rl.len() > 5000 || cl.len() > 200 {
            return Err("ค่าที่ต่างกันมีมากเกินไป ลองเลือกคอลัมน์อื่น".into());
        }
        let title = |c: i32| self.text(s, r[0], c);
        let names: Vec<String> = rows.iter().map(|c| title(*c)).collect();
        let word = match fun.as_str() { "COUNT" => "จำนวน", "AVERAGE" => "ค่าเฉลี่ย", "MAX" => "มากสุดของ", "MIN" => "น้อยสุดของ", _ => "ผลรวมของ" };
        let what = format!("{word} {}", title(val));
        let vfmt = self.um.get_model().get_style_for_cell(s, r[0] + 1, val)?.num_fmt;
        self.um.new_sheet()?;
        let t = self.sheet_list().len() as u32 - 1;
        let base = "สรุป";
        let used: Vec<String> = self.sheet_list().into_iter().map(|x| x.1.to_lowercase()).collect();
        self.um.rename_sheet(t, &free_name(base, &used))?;
        let k = rows.len() as i32;
        let wide = cl.len().max(1) as i32;
        let (top, last) = (3, 3 + rl.len() as i32 + 1);
        let sum = move |crit: Vec<String>| {
            let c = crit.join(",");
            match (fun.as_str(), crit.is_empty()) {
                ("COUNT", true) => format!("=COUNTA({})", rng(val)),
                ("COUNT", _) => format!("=COUNTIFS({c},{},\"<>\")", rng(val)),
                ("AVERAGE" | "MAX" | "MIN", true) => format!("={fun}({})", rng(val)),
                ("AVERAGE", _) => format!("=IFERROR(AVERAGEIFS({},{c}),\"\")", rng(val)),
                ("MAX" | "MIN", _) => format!("={fun}IFS({},{c})", rng(val)),
                (_, true) => format!("=SUM({})", rng(val)),
                _ => format!("=SUMIFS({},{c})", rng(val)),
            }
        };
        self.quiet(|b| {
            b.set(t, 1, 1, &what)?;
            for (i, n) in names.iter().enumerate() {
                b.set(t, top, 1 + i as i32, n)?;
            }
            let label = |b: &mut Book, y: i32, x: i32, l: &(String, String)| -> Res {
                b.set(t, y, x, if l.0.is_empty() { "(ว่าง)" } else { &l.0 })?;
                if l.1 != "general" {
                    b.um.update_range_style(&area(t, [y, x, y, x]), "num_fmt", &l.1)?;
                }
                Ok(())
            };
            for (j, l) in cl.iter().enumerate() {
                label(b, top, k + 1 + j as i32, &l[0])?;
            }
            let own_rng = |c: i32| format!("{own}!{}", ref_text([r[0] + 1, c, r[2], c], [true; 4]));
            for i in 0..=rl.len() {
                let y = top + 1 + i as i32;
                let total = i == rl.len();
                if total {
                    b.set(t, y, 1, "รวมทั้งหมด")?;
                } else {
                    for (j, l) in rl[i].iter().enumerate() {
                        label(b, y, 1 + j as i32, l)?;
                    }
                }
                for j in 0..=if col.is_some() { wide } else { 0 } {
                    let mut crit = vec![];
                    if !total {
                        for (q, c) in rows.iter().enumerate() {
                            crit.push(if rl[i][q].0.is_empty() { format!("{},\"=\"", own_rng(*c)) } else { format!("{},${}{y}", own_rng(*c), col_name(1 + q as i32)) });
                        }
                    }
                    if let Some(c) = col.filter(|_| j < wide && !cl.is_empty()) {
                        crit.push(if cl[j as usize][0].0.is_empty() { format!("{},\"=\"", own_rng(c)) } else { format!("{},{}${top}", own_rng(c), col_name(k + 1 + j)) });
                    }
                    b.set(t, y, k + 1 + j, &sum(crit))?;
                }
            }
            let end = k + if col.is_some() { wide + 1 } else { 1 };
            b.set(t, top, end, if col.is_some() { "รวม" } else { &what })?;
            let st = |b: &mut Book, r: R4, p: &str, v: &str| b.um.update_range_style(&area(t, r), p, v);
            if vfmt != "general" {
                st(b, [top + 1, k + 1, last, end], "num_fmt", &vfmt)?;
            }
            st(b, [1, 1, 1, 1], "font.b", "true")?;
            st(b, [1, 1, 1, 1], "font.size", "15")?;
            st(b, [top, 1, top, end], "font.b", "true")?;
            st(b, [top, 1, top, end], "fill.color", "#1E7A4F")?;
            st(b, [top, 1, top, end], "font.color", "#FFFFFF")?;
            st(b, [last, 1, last, end], "font.b", "true")?;
            st(b, [last, 1, last, end], "fill.color", "#E4F1EA")?;
            b.um.set_columns_width(t, 1, k, 150.0)?;
            b.um.set_columns_width(t, k + 1, end, if col.is_some() { 110.0 } else { 190.0 })?;
            b.um.set_frozen_rows_count(t, top)
        })?;
        Ok(t)
    }

    // ---- charts and pictures ----

    fn next_obj(&self, s: u32) -> u32 {
        let x = self.x(s);
        x.charts.iter().map(|c| c.id).chain(x.pics.iter().map(|p| p.id)).max().unwrap_or(0) + 1
    }

    /// Which cells are names, categories and numbers in a block picked for a chart.
    fn guess(&self, s: u32, r: R4, by_row: Option<bool>, scatter: bool) -> Res<Vec<Ser>> {
        let r = if r[0] == r[2] && r[1] == r[3] { self.region(s, r) } else { self.used(s, r) };
        let d = self.dim(s);
        let r = [r[0], r[1], r[2].min(d[2]).max(r[0]), r[3].min(d[3]).max(r[1])];
        let id = self.id(s);
        let text = |a: i32, b: i32| !matches!(self.value(s, a, b), CellValue::Number(_));
        let date = |a: i32, b: i32| self.um.get_model().get_style_for_cell(s, a, b).is_ok_and(|s| s.num_fmt.to_lowercase().contains(['y', 'b']) || s.num_fmt.contains("mmm"));
        let year = |a: i32, b: i32| self.num(s, a, b).is_some_and(|n| n.fract() == 0.0 && ((1900.0..2100.0).contains(&n) || (2443.0..2643.0).contains(&n)));
        let (h, w) = (r[2] - r[0] + 1, r[3] - r[1] + 1);
        // A corner cell that is empty means numbers beside or above it are names too.
        let corner = matches!(self.value(s, r[0], r[1]), CellValue::None);
        let label = |a: i32, b: i32| text(a, b) || date(a, b) || year(a, b);
        let head = h > 1 && ((r[1] + (w > 1) as i32..=r[3]).all(|b| label(r[0], b)) && ((r[1] + (w > 1) as i32..=r[3]).any(|b| text(r[0], b) || date(r[0], b)) || corner));
        let first = r[0] + head as i32;
        let side = w > 1 && (corner && head || (first..=r[2]).all(|a| label(a, r[1])) || scatter);
        let by_row = by_row.unwrap_or((r[2] - first + 1) < (r[3] - r[1] + 1 - side as i32) && h > 1 && side);
        let left = r[1] + side as i32;
        let rf = |q: R4| Some(Rf { s: id, r: q });
        let mut out = vec![];
        if by_row {
            for a in first..=r[2] {
                out.push(Ser { nref: side.then(|| rf([a, r[1], a, r[1]])).flatten(), cats: head.then(|| rf([r[0], left, r[0], r[3]])).flatten(), vals: rf([a, left, a, r[3]]), ..Default::default() });
            }
        } else {
            for b in left..=r[3] {
                out.push(Ser { nref: head.then(|| rf([r[0], b, r[0], b])).flatten(), cats: side.then(|| rf([first, r[1], r[2], r[1]])).flatten(), vals: rf([first, b, r[2], b]), ..Default::default() });
            }
        }
        let any = |x: &Ser, f: &dyn Fn(i32, i32) -> bool| x.vals.is_some_and(|v| (v.r[0]..=v.r[2]).any(|a| (v.r[1]..=v.r[3]).any(|b| f(a, b))));
        // Words between the names and the numbers, such as a quarter beside a branch, are not a series.
        out.retain(|x| any(x, &|a, b| self.num(s, a, b).is_some()) || !any(x, &|a, b| matches!(self.value(s, a, b), CellValue::String(_))));
        if !out.iter().any(|x| any(x, &|a, b| self.num(s, a, b).is_some())) {
            return Err("ช่วงที่เลือกไม่มีตัวเลขให้ทำกราฟ".into());
        }
        out.truncate(60);
        Ok(out)
    }

    fn chart_add(&mut self, s: u32, r: R4, v: &Value) -> Res<u32> {
        let mut c: Chart = field(v)?;
        if c.ser.is_empty() {
            c.ser = self.guess(s, r, v["byrow"].as_bool(), c.kind == "scatter")?;
        }
        if c.kind == "combo" {
            c.kind = "col".into();
            if let Some(l) = c.ser.last_mut().filter(|_| v["ser"].is_null()) {
                l.kind = "line".into();
            }
        }
        if c.ser.len() == 1 && c.title.is_empty() {
            c.title = c.ser[0].nref.and_then(|f| self.index(f.s).map(|i| self.text(i, f.r[0], f.r[1]))).unwrap_or_default();
        }
        c.id = self.next_obj(s);
        let id = c.id;
        self.xm(s).charts.push(c);
        Ok(id)
    }

    pub fn pic_add(&mut self, s: u32, bytes: Vec<u8>, at: [f64; 4], size: Option<[f64; 2]>) -> Res<u32> {
        self.guard("pic_add", s, [1; 4])?;
        let i = image::load_from_memory(&bytes).map_err(|_| "ใช้ได้เฉพาะรูป PNG และ JPEG".to_string())?;
        let k = (480.0 / i.width() as f64).min(360.0 / i.height() as f64).min(1.0);
        let size = size.unwrap_or([i.width() as f64 * k, i.height() as f64 * k]);
        self.step(|b| {
            let id = b.next_obj(s);
            b.xm(s).pics.push(Pic { id, at, size, alt: String::new(), data: Rc::new(bytes) });
            Ok(id)
        })
    }

    pub fn pic(&self, s: u32, id: u32) -> Option<Rc<Vec<u8>>> {
        self.x(s).pics.iter().find(|p| p.id == id).map(|p| p.data.clone())
    }

    pub(super) fn chart_data(&self, c: &Chart) -> chart::Data {
        let mut d = chart::Data::default();
        let mut hidden: std::collections::HashMap<u32, (HashSet<i32>, HashSet<i32>)> = Default::default();
        let mut cells = |f: Option<Rf>| -> Vec<(u32, i32, i32)> {
            let Some((f, s)) = f.and_then(|f| Some((f, self.index(f.s)?))) else { return vec![] };
            let h = hidden.entry(s).or_insert_with(|| (self.hidden_rows(s), self.um.get_model().workbook.worksheet(s).map(|w| w.cols.iter().filter(|c| c.hidden).flat_map(|c| c.min..=c.max.min(c.min + 2000)).collect()).unwrap_or_default()));
            let e = self.dim(s);
            let r = [f.r[0], f.r[1], if f.r[2] > 100_000 { e[2] } else { f.r[2] }, if f.r[3] > 5_000 { e[3] } else { f.r[3] }];
            (r[0]..=r[2]).filter(|a| !h.0.contains(a)).flat_map(|a| (r[1]..=r[3]).map(move |b| (a, b))).filter(|p| !h.1.contains(&p.1)).take(20_000).map(|(a, b)| (s, a, b)).collect()
        };
        for (i, x) in c.ser.iter().enumerate() {
            let name = cells(x.nref).iter().map(|p| self.text(p.0, p.1, p.2)).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
            let vals = cells(x.vals);
            let cats = cells(x.cats);
            if d.cats.is_empty() {
                d.cats = cats.iter().map(|p| self.text(p.0, p.1, p.2)).collect();
            }
            if i == 0 {
                d.percent = vals.first().is_some_and(|p| self.um.get_model().get_style_for_cell(p.0, p.1, p.2).is_ok_and(|s| s.num_fmt.contains('%')));
            }
            d.ser.push(chart::Points {
                name: if !name.is_empty() { name } else if x.name.is_empty() { format!("ชุดที่ {}", i + 1) } else { x.name.clone() },
                vals: vals.iter().map(|p| self.num(p.0, p.1, p.2)).collect(),
                text: vals.iter().map(|p| self.text(p.0, p.1, p.2)).collect(),
                xs: if c.kind == "scatter" { cats.iter().map(|p| self.num(p.0, p.1, p.2)).collect() } else { vec![] },
            });
        }
        d
    }

    /// Items and pointer spots of a chart as JSON.
    pub fn chart_view(&self, s: u32, id: u32, w: f32, h: f32) -> String {
        let Some(c) = self.x(s).charts.iter().find(|c| c.id == id) else { return "null".into() };
        let (its, hits) = chart::draw(c, &self.chart_data(c), w, h, 1.0);
        format!("{{\"items\":{},\"hits\":{}}}", layout::items_json(&its), json!(hits))
    }

    // ---- questions ----

    /// Everything extra on a sheet, for the screen.
    pub fn extra(&self, s: u32) -> Value {
        let x = self.x(s);
        json!({
            "notes": x.notes.iter().map(|(p, n)| json!([p.0, p.1, n.who, n.text])).collect::<Vec<_>>(),
            "filter": x.filter, "tables": x.tables, "dv": x.dv, "charts": x.charts, "pics": x.pics, "page": x.page,
            "protect": x.protect.as_ref().map(|p| p.contains_key("hashValue") || p.get("password").is_some_and(|p| !p.is_empty())),
            "rows": x.rows, "cols": x.cols,
            "links": self.um.get_links_list(s).ok().and_then(|l| serde_json::to_value(l).ok()),
        })
    }

    pub fn ask(&mut self, name: &str, s: u32, r: R4, v: &Value) -> Res<Value> {
        Ok(match name {
            "region" => json!(self.region(s, r)),
            "names" => json!(self.um.get_defined_name_list().into_iter().filter(|n| !n.0.starts_with("_xlnm")).map(|n| json!({"name": names::decode(&n.0), "scope": n.1, "ref": names::decode(&n.2)})).collect::<Vec<_>>()),
            "styles" => json!(self.um.get_builtin_named_styles().into_iter().map(|(n, st)| json!([n, self.style_json(&st)])).collect::<Vec<_>>()),
            "cf" => serde_json::from_str(&names::decode(&json!(self.um.get_conditional_formatting_list(s)?.into_iter().map(|c| {
                let d = self.um.get_dxf_for_conditional_formatting(s, c.index as u32).ok().flatten();
                json!({"index": c.index, "range": c.range, "rule": c.cf_rule, "fill": d.as_ref().and_then(|d| d.fill.as_ref()).and_then(|f| self.color(&f.color)), "color": d.as_ref().and_then(|d| d.font.as_ref()).and_then(|f| self.color(&f.color))})
            }).collect::<Vec<_>>()).to_string())).map_err(|e| e.to_string())?,
            "filter_vals" => {
                let (w, c) = (int(&v["which"], -1), int(&v["col"], 1));
                let f = self.filter_of(s, w).cloned().ok_or("ไม่พบตัวกรอง")?;
                // Rows other columns already hide are not offered, as in Excel.
                let lim: Vec<f64> = f.cols.iter().map(|(c, k)| self.limit(s, &f, *c, k)).collect();
                let mut m: BTreeMap<(bool, u64, String), (String, usize, bool)> = BTreeMap::new();
                for a in f.r[0] + 1..=f.r[2].min(self.dim(s)[2]) {
                    if !f.cols.iter().zip(&lim).all(|((q, k), l)| *q == c || self.passes(s, a, *q, k, *l)) {
                        continue;
                    }
                    let t = self.text(s, a, c);
                    let n = self.num(s, a, c);
                    // Order numbers by value: shift the bits so that they sort.
                    let bits = n.map_or(0, |n| { let b = n.to_bits(); if b >> 63 == 1 { !b } else { b | 1 << 63 } });
                    let on = f.cols.iter().zip(&lim).find(|((q, _), _)| **q == c).is_none_or(|((_, k), l)| self.passes(s, a, c, k, *l));
                    let e = m.entry((n.is_none(), bits, thai_key(&t))).or_insert((t, 0, on));
                    e.1 += 1;
                }
                let nums = m.keys().filter(|k| !k.0).count();
                json!({"vals": m.into_values().take(5000).collect::<Vec<_>>(), "nums": nums, "crit": f.cols.get(&c)})
            }
            "dv" => match self.rule_at(s, r[0], r[1]) {
                Some(d) => json!({"rule": d, "items": if d.kind == "list" { self.choices(s, &d, r[0], r[1]) } else { vec![] }}),
                None => Value::Null,
            },
            "check" => self.check(s, r[0], r[1], v.as_str().unwrap_or("")),
            "invalid" => {
                let mut out = vec![];
                for d in self.x(s).dv.clone() {
                    for q in d.r.clone() {
                        let q = self.used(s, q);
                        for a in q[0]..=q[2].min(self.dim(s)[2]) {
                            for b in q[1]..=q[3].min(self.dim(s)[3]) {
                                let t = self.as_input(s, a, b);
                                if !t.is_empty() && out.len() < 500 && !self.check(s, a, b, &t).is_null() {
                                    out.push([a, b]);
                                }
                            }
                        }
                    }
                }
                json!(out)
            }
            "trace" => {
                let me = &self.sheet_list()[s as usize].1;
                let f = self.um.get_cell_content(s, r[0], r[1])?;
                let find = |n: &Option<String>| n.as_ref().map_or(Some(s as usize), |n| self.sheet_list().iter().position(|x| x.1.eq_ignore_ascii_case(n)));
                let pre: Vec<Value> = if f.starts_with('=') { refs(&f).iter().filter_map(|x| Some(json!([find(&x.sheet)?, x.r]))).collect() } else { vec![] };
                let mut dep = vec![];
                for c in self.um.get_model().get_all_cells() {
                    let Ok(Some(g)) = self.um.get_model().get_cell_formula(c.index, c.row, c.column) else { continue };
                    if refs(&g).iter().any(|x| x.sheet.as_ref().map_or(c.index == s, |n| n.eq_ignore_ascii_case(me)) && inside(x.r, r[0], r[1])) {
                        dep.push(json!([c.index, [c.row, c.column, c.row, c.column]]));
                    }
                    if dep.len() >= 500 {
                        break;
                    }
                }
                json!({"pre": pre, "dep": dep})
            }
            "errors" => {
                let d = self.dim(s);
                let mut o = vec![];
                for a in d[0]..=d[2] {
                    for b in d[1]..=d[3] {
                        let t = self.text(s, a, b);
                        if t.starts_with('#') && matches!(self.um.get_cell_type(s, a, b), Ok(ironcalc_base::types::CellType::ErrorValue)) {
                            o.push(json!([a, b, t]));
                        }
                    }
                }
                json!(o)
            }
            "heads" => {
                let r = if r[0] == r[2] { self.region(s, r) } else { self.used(s, r) };
                let r = [r[0], r[1], r[2].min(self.dim(s)[2]).max(r[0]), r[3].min(self.dim(s)[3]).max(r[1])];
                let head = r[2] > r[0] && (r[1]..=r[3]).all(|c| !matches!(self.value(s, r[0], c), CellValue::Number(_)));
                json!({"r": r, "head": head, "cols": (r[1]..=r[3]).map(|c| json!([c, self.text(s, r[0], c), self.num(s, r[0] + 1, c).is_some()])).collect::<Vec<_>>()})
            }
            // A number as a format code shows it.
            "fmt" => {
                let (n, f) = (v[0].as_f64().unwrap_or(0.0), v[1].as_str().unwrap_or("general"));
                json!(super::thai_format(n, f).unwrap_or_else(|| ironcalc_base::formatter::format::format_number(n, f, ironcalc_base::locale::get_locale("en-GB").unwrap_or(ironcalc_base::locale::get_default_locale())).text))
            }
            "f4" => {
                let t = v[0].as_str().unwrap_or("");
                let (o, a, b) = self.um.cycle_reference(t, v[1].as_u64().unwrap_or(0) as usize, v[2].as_u64().unwrap_or(0) as usize)?;
                json!([o, a, b])
            }
            "refs" => json!(refs(v.as_str().unwrap_or("")).into_iter().map(|x| json!([x.a, x.b, x.sheet, x.r])).collect::<Vec<_>>()),
            "ref" => json!(ref_text(r, [v.as_bool().unwrap_or(false); 4])),
            _ => return Err(format!("ไม่รู้จักคำสั่ง {name}")),
        })
    }

    // ---- validation ----

    fn rule_at(&self, s: u32, r: i32, c: i32) -> Option<Dv> {
        self.x(s).dv.iter().find(|d| d.r.iter().any(|q| inside(*q, r, c))).cloned()
    }

    /// Work a formula out at a cell without leaving a trace; a range gives all of its cells.
    fn eval(&self, s: u32, r: i32, c: i32, f: &str, put: Option<&str>) -> Vec<String> {
        let Ok(mut m) = Model::from_bytes(&self.um.to_bytes(), "en") else { return vec![] };
        if let Some(t) = put {
            let _ = m.set_user_input(s, r, c, if t.starts_with('=') { names::encode(t) } else { t.into() });
        }
        // Far away from anything in use, on the same sheet.
        let (y, x) = (self.dim(s)[2].min(1_000_000) + 10, 16_000);
        let _ = m.set_user_input(s, y, x, names::encode(&format!("={f}")));
        m.evaluate();
        (0..5000).map(|i| m.get_formatted_cell_value(s, y + i, x).unwrap_or_default()).take_while(|t| !t.is_empty()).collect()
    }

    fn relative(d: &Dv, f: &str, r: i32, c: i32) -> String {
        let (a, b) = (d.r.iter().map(|q| q[0]).min().unwrap_or(r), d.r.iter().map(|q| q[1]).min().unwrap_or(c));
        moved(f, r - a, c - b)
    }

    fn choices(&self, s: u32, d: &Dv, r: i32, c: i32) -> Vec<String> {
        let f = d.f1.trim();
        if let Some(t) = f.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
            return t.split(',').map(|x| x.trim().to_string()).collect();
        }
        let f = Self::relative(d, f, r, c);
        let q = refs(&f);
        if let [x] = &q[..] {
            if x.a == 0 && x.b == f.chars().count() {
                let k = match &x.sheet { Some(n) => self.sheet_list().iter().position(|y| y.1.eq_ignore_ascii_case(n)).map(|i| i as u32), None => Some(s) };
                let Some(k) = k else { return vec![] };
                let e = self.used(k, x.r);
                let e = [e[0], e[1], e[2].min(self.dim(k)[2].max(e[0])), e[3]];
                return (e[0]..=e[2]).flat_map(|a| (e[1]..=e[3]).map(move |b| (a, b))).map(|(a, b)| self.text(k, a, b)).filter(|t| !t.is_empty()).take(5000).collect();
            }
        }
        self.eval(s, r, c, &f, None)
    }

    /// Null when the text may go in, else what to say.
    fn check(&self, s: u32, r: i32, c: i32, t: &str) -> Value {
        let Some(d) = self.rule_at(s, r, c) else { return Value::Null };
        if !d.err || d.kind == "none" || t.is_empty() {
            return Value::Null;
        }
        let t = t.strip_prefix('\'').unwrap_or(t);
        let bound = |f: &str| number(f).or_else(|| self.eval(s, r, c, &Self::relative(&d, f, r, c), None).first().and_then(|v| number(v)));
        let ok = match d.kind.as_str() {
            "list" => {
                let l = self.choices(s, &d, r, c);
                l.iter().any(|x| x == t.trim() || number(x).is_some_and(|a| number(t) == Some(a)))
            }
            "custom" => {
                let v = self.eval(s, r, c, &Self::relative(&d, &d.f1, r, c), Some(t));
                v.first().is_some_and(|v| v.eq_ignore_ascii_case("TRUE") || number(v).is_some_and(|n| n != 0.0))
            }
            k => {
                // Formulas are judged by what they give.
                let t = if t.starts_with('=') { self.eval(s, r, c, t.trim_start_matches('='), None).into_iter().next().unwrap_or_default() } else { t.to_string() };
                let n = if k == "textLength" { Some(t.chars().count() as f64) } else if k == "time" && t.contains(':') { t.split(':').map(|p| p.trim().parse::<f64>().ok()).collect::<Option<Vec<_>>>().map(|p| p.iter().zip([24.0, 1440.0, 86400.0]).map(|(a, b)| a / b).sum()) } else { number(&t) };
                match (n, bound(&d.f1)) {
                    (Some(n), Some(a)) if k != "whole" || n.fract() == 0.0 => {
                        let b = || bound(&d.f2).unwrap_or(a);
                        match d.op.as_str() {
                            "notBetween" => n < a || n > b(),
                            "equal" => n == a,
                            "notEqual" => n != a,
                            "greaterThan" => n > a,
                            "lessThan" => n < a,
                            "greaterThanOrEqual" => n >= a,
                            "lessThanOrEqual" => n <= a,
                            _ => n >= a && n <= b(),
                        }
                    }
                    (_, None) => true,
                    _ => false,
                }
            }
        };
        if ok { Value::Null } else { json!({"style": d.style, "title": d.etitle, "msg": d.emsg}) }
    }
}

fn fs_of(v: &Value, s: u32) -> u32 {
    int(&v["s"], s as i32) as u32
}

fn body_and_head(t: &Table) -> R4 {
    [t.r[0], t.r[1], t.r[2] - t.total as i32, t.r[3]]
}

/// Take a block out of the ranges of every rule.
fn cut_rules(v: &mut Vec<Dv>, c: R4) {
    for d in v.iter_mut() {
        d.r = d.r.iter().flat_map(|r| {
            if !overlap(*r, c) {
                return vec![*r];
            }
            let (t, b) = (r[0].max(c[0]), r[2].min(c[2]));
            [[r[0], r[1], c[0] - 1, r[3]], [c[2] + 1, r[1], r[2], r[3]], [t, r[1], b, c[1] - 1], [t, c[3] + 1, b, r[3]]].into_iter().filter(|q| q[0] <= q[2] && q[1] <= q[3]).collect()
        }).collect();
    }
    v.retain(|d| !d.r.is_empty());
}

fn free_name(want: &str, used: &[String]) -> String {
    if !used.contains(&want.to_lowercase()) {
        return want.into();
    }
    let base = want.trim_end_matches(|c: char| c.is_ascii_digit());
    (2..).map(|i| format!("{base}{i}")).find(|n| !used.contains(&n.to_lowercase())).unwrap_or_default()
}

fn swap_any_case(t: &str, q: &str, to: &str) -> String {
    let (c, l): (Vec<char>, Vec<char>) = (t.chars().collect(), q.chars().collect());
    let same = |a: char, b: char| a == b || a.to_lowercase().eq(b.to_lowercase());
    let mut o = String::new();
    let mut i = 0;
    while i < c.len() {
        if i + l.len() <= c.len() && l.iter().enumerate().all(|(k, x)| same(c[i + k], *x)) {
            o += to;
            i += l.len();
        } else {
            o.push(c[i]);
            i += 1;
        }
    }
    o
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
fn b64(b: &[u8]) -> String {
    b.chunks(3).flat_map(|c| {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        (0..4).map(move |i| if i <= c.len() { B64[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' })
    }).collect()
}
fn unb64(s: &str) -> Vec<u8> {
    let v: Vec<u32> = s.bytes().filter_map(|b| B64.iter().position(|x| *x == b).map(|i| i as u32)).collect();
    v.chunks(4).flat_map(|c| {
        let n = c.iter().enumerate().fold(0, |a, (i, x)| a | x << (18 - 6 * i));
        (0..c.len().saturating_sub(1)).map(move |i| (n >> (16 - 8 * i)) as u8)
    }).collect()
}

/// A conditional format from the small description the menus send.
fn cf_rule(v: &Value) -> Res<CfRuleInput> {
    let t = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let rgb = |c: &str| Color::Rgb(if c.starts_with('#') { c.into() } else { format!("#{c}") });
    let color = |k: &str| v[k].as_str().filter(|c| !c.is_empty()).map(rgb);
    let format = Dxf {
        font: (color("color").is_some() || v["b"] == true).then(|| DxfFont { b: (v["b"] == true).then_some(true), color: color("color").unwrap_or_default(), ..Default::default() }),
        fill: color("fill").map(|color| Fill { color }),
        ..Default::default()
    };
    let stop_if_true = v["stop"] == true;
    // Numbers as typed, text in quotes, formulas as they are.
    let val = |k: &str| -> Res<String> {
        let x = t(k);
        if x.trim().is_empty() {
            return Err("ใส่ค่าที่ใช้เปรียบเทียบก่อน".into());
        }
        Ok(match (x.strip_prefix('='), number(&x)) {
            (Some(f), _) => names::encode(f),
            (_, Some(n)) => n.to_string(),
            _ => format!("\"{}\"", x.replace('"', "\"\"")),
        })
    };
    let rank = v["n"].as_u64().unwrap_or(10).clamp(1, 1000) as u32;
    let percent = v["percent"] == true;
    let text = |operator| CfRuleInput::Text { operator, value: t("a"), format: format.clone(), stop_if_true };
    let is = |operator, two: bool| -> Res<CfRuleInput> { Ok(CfRuleInput::CellIs { operator, formula: val("a")?, formula2: if two { Some(val("b2")?) } else { None }, format: format.clone(), stop_if_true }) };
    Ok(match t("kind").as_str() {
        "gt" => is(ValueOperator::GreaterThan, false)?,
        "ge" => is(ValueOperator::GreaterThanOrEqual, false)?,
        "lt" => is(ValueOperator::LessThan, false)?,
        "le" => is(ValueOperator::LessThanOrEqual, false)?,
        "eq" => is(ValueOperator::Equal, false)?,
        "ne" => is(ValueOperator::NotEqual, false)?,
        "between" => is(ValueOperator::Between, true)?,
        "outside" => is(ValueOperator::NotBetween, true)?,
        "has" => text(TextOperator::Contains),
        "hasnot" => text(TextOperator::DoesNotContain),
        "begins" => text(TextOperator::BeginsWith),
        "ends" => text(TextOperator::EndsWith),
        "date" => CfRuleInput::TimePeriod {
            time_period: match t("a").as_str() {
                "yesterday" => PeriodType::Yesterday,
                "tomorrow" => PeriodType::Tomorrow,
                "last7" => PeriodType::Last7Days,
                "lastweek" => PeriodType::LastWeek,
                "week" => PeriodType::ThisWeek,
                "nextweek" => PeriodType::NextWeek,
                "lastmonth" => PeriodType::LastMonth,
                "month" => PeriodType::ThisMonth,
                "nextmonth" => PeriodType::NextMonth,
                _ => PeriodType::Today,
            },
            date1: None,
            date2: None,
            format,
            stop_if_true,
        },
        "dup" => CfRuleInput::DuplicateValues { format, stop_if_true },
        "unique" => CfRuleInput::UniqueValues { format, stop_if_true },
        "blank" => CfRuleInput::Blanks { format, stop_if_true },
        "notblank" => CfRuleInput::NotBlanks { format, stop_if_true },
        "error" => CfRuleInput::Errors { format, stop_if_true },
        "top" => CfRuleInput::Top10 { rank, percent, format, stop_if_true },
        "bottom" => CfRuleInput::Bottom10 { rank, percent, format, stop_if_true },
        "above" => CfRuleInput::AboveAverage { format, stop_if_true },
        "below" => CfRuleInput::BelowAverage { format, stop_if_true },
        "formula" => CfRuleInput::Formula { formula: names::encode(t("a").trim().trim_start_matches('=')), format, stop_if_true },
        "bar" => CfRuleInput::DataBar { min: None, max: None, positive_color: rgb(v["color"].as_str().unwrap_or("#638EC6")), negative_color: rgb("#FF0000"), is_gradient: v["solid"] != true, show_value: true },
        "scale" => {
            let c: Vec<String> = field(&v["colors"])?;
            let n = c.len();
            CfRuleInput::ColorScale { thresholds: c.iter().enumerate().map(|(i, c)| ColorScaleThreshold { cfvo: if i == 0 { Cfvo::Min } else if i == n - 1 { Cfvo::Max } else { Cfvo::Percentile(50.0) }, color: rgb(c) }).collect() }
        }
        "icons" => {
            // Lowest first, as the engine reads them.
            let set = ironcalc_base::cf_types::icon_set_icons(&t("set")).ok_or("ไม่รู้จักชุดไอคอน")?;
            let n = set.len();
            CfRuleInput::IconSet {
                thresholds: set.into_iter().enumerate().map(|(i, (icon, color)): (usize, (Icon, Color))| IconThreshold { icon, color, cfvo: Cfvo::Percent((i as f64 * 100.0 / n as f64).round()), is_strict: true }).collect(),
                show_value: true,
            }
        }
        k => return Err(format!("ไม่รู้จักกฎ {k}")),
    })
}

/// XNPV called with two values, which the engine cannot take.
pub fn short_xnpv(f: &str) -> bool {
    let b = f.to_ascii_uppercase();
    b.match_indices("XNPV(").any(|(i, _)| {
        let (mut depth, mut commas, mut quoted) = (0, 0, false);
        for c in b[i + 4..].chars() {
            match c {
                '"' => quoted = !quoted,
                _ if quoted => {}
                '(' | '{' => depth += 1,
                ')' | '}' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                ',' if depth == 1 => commas += 1,
                _ => {}
            }
        }
        commas == 1
    })
}
