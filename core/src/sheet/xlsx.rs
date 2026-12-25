//! The extras inside an .xlsx package: read them when a file opens, write them into what the engine saved.
use super::chart::{self, deep, kid, kids, Data};
use super::extra::*;
use super::{col_name, Parts};
use crate::xml::{self, esc, El, X};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

const EMU: f64 = 9525.0;
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
/// Stands for a filter kind this app does not have; replaced by the values that are showing.
pub const SHOWN: &str = "\u{0}shown";

pub struct Env<'a> {
    /// Sheet id and name, in order.
    pub sheets: &'a [(u32, String)],
    /// Height of row or width of column `i` of a sheet, in pixels.
    pub size: &'a dyn Fn(usize, bool, i32) -> f64,
    pub theme: &'a dyn Fn(&str) -> String,
}

fn on(e: &El, a: &str, d: bool) -> bool {
    e.attr(a).map_or(d, |v| !matches!(v, "0" | "false"))
}
fn numb<T: std::str::FromStr>(e: &El, a: &str) -> Option<T> {
    e.attr(a)?.trim().parse().ok()
}
fn st(e: &El, a: &str) -> String {
    e.attr(a).unwrap_or("").to_string()
}

/// "../media/x.png" seen from a part's folder.
fn join(from: &str, target: &str) -> String {
    if let Some(t) = target.strip_prefix('/') {
        return t.into();
    }
    let mut p: Vec<&str> = from.split('/').collect();
    p.pop();
    for s in target.split('/') {
        match s {
            ".." => {
                p.pop();
            }
            "." => {}
            s => p.push(s),
        }
    }
    p.join("/")
}

pub fn rels_path(part: &str) -> String {
    let (d, f) = part.rsplit_once('/').unwrap_or(("", part));
    format!("{d}/_rels/{f}.rels")
}

/// Relationship id -> last word of its type, part it points at.
fn rels(parts: &Parts, part: &str) -> HashMap<String, (String, String)> {
    let Some(x) = parts.get(&rels_path(part)).and_then(|b| xml::parse(b).ok()) else { return HashMap::new() };
    x.els().filter_map(|r| Some((r.attr("Id")?.to_string(), (r.attr("Type")?.rsplit('/').next()?.to_string(), if r.attr("TargetMode") == Some("External") { st(r, "Target") } else { join(part, r.attr("Target")?) })))).collect()
}

/// Sheet name -> part, from the workbook.
pub fn sheet_parts(parts: &Parts) -> HashMap<String, String> {
    let rs = rels(parts, "xl/workbook.xml");
    let Some(wb) = parts.get("xl/workbook.xml").and_then(|b| xml::parse(b).ok()) else { return HashMap::new() };
    let Some(s) = kid(&wb, "sheets") else { return HashMap::new() };
    s.els().filter_map(|e| Some((e.attr("name")?.to_string(), rs.get(e.attrs.iter().find(|a| a.0.ends_with(":id"))?.1.as_str())?.1.clone()))).collect()
}

/// The sheet without its cells as a tree, and the text of the cells.
fn split(b: &[u8]) -> Option<(El, String)> {
    let s = String::from_utf8_lossy(b);
    if let (Some(a), Some(z)) = (s.find("<sheetData"), s.rfind("</sheetData>")) {
        let head = xml::parse([&s[..a], &s[z + 12..]].concat().as_bytes()).ok()?;
        return Some((head, s[a..z].to_string()));
    }
    let x = xml::parse(b).ok()?;
    let d = kid(&x, "sheetData").map(El::xml).unwrap_or_default();
    Some((x, d))
}

fn attr_in<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let k = format!(" {name}=\"");
    let a = tag.find(&k)? + k.len();
    Some(&tag[a..a + tag[a..].find('"')?])
}

fn read_filter(e: &El) -> Option<Filter> {
    let r = parse_ranges(e.attr("ref")?).first().copied()?;
    let mut f = Filter { r, ..Default::default() };
    for c in kids(e, "filterColumn") {
        let Some(id) = numb::<i32>(c, "colId") else { continue };
        let Some(k) = c.els().next() else { continue };
        let crit = match k.name.rsplit(':').next().unwrap_or("") {
            "filters" if kid(k, "dateGroupItem").is_none() => Crit::Values { v: kids(k, "filter").map(|x| st(x, "val")).collect(), blank: on(k, "blank", false) },
            "customFilters" => {
                let mut it = kids(k, "customFilter").map(|x| (x.attr("operator").unwrap_or("equal").to_string(), st(x, "val")));
                match it.next() {
                    Some(a) => Crit::Custom { a, b: it.next(), and: on(k, "and", false) },
                    None => continue,
                }
            }
            "top10" if on(k, "top", true) || k.attr("top").is_some() => Crit::Top { n: numb::<f64>(k, "val").unwrap_or(10.0) as u32, percent: on(k, "percent", false), bottom: !on(k, "top", true) },
            "dynamicFilter" if matches!(k.attr("type"), Some("aboveAverage" | "belowAverage")) => Crit::Average { above: k.attr("type") == Some("aboveAverage") },
            _ => Crit::Values { v: vec![SHOWN.into()], blank: false },
        };
        f.cols.insert(r[1] + id, crit);
    }
    Some(f)
}

fn read_dv(e: &El, out: &mut Vec<Dv>) {
    for d in e.els().filter(|d| d.name.ends_with("dataValidation")) {
        let refs = d.attr("sqref").map(str::to_string).or(kid(d, "sqref").map(El::text)).unwrap_or_default();
        let f = |n: &str| kid(d, n).map(El::text).unwrap_or_default();
        out.push(Dv {
            r: parse_ranges(&refs),
            kind: d.attr("type").unwrap_or("none").into(),
            op: d.attr("operator").unwrap_or("between").into(),
            f1: f("formula1"),
            f2: f("formula2"),
            blank: on(d, "allowBlank", false),
            // The file says the opposite of what the name promises.
            drop: !on(d, "showDropDown", false),
            style: d.attr("errorStyle").unwrap_or("stop").into(),
            err: on(d, "showErrorMessage", false),
            etitle: st(d, "errorTitle"),
            emsg: st(d, "error"),
            ptitle: st(d, "promptTitle"),
            pmsg: st(d, "prompt"),
        });
    }
}

fn read_page(x: &El) -> Page {
    let mut p = Page { fit: None, m: [0.7, 0.7, 0.75, 0.75, 0.3, 0.3], ..Default::default() };
    if let Some(m) = kid(x, "pageMargins") {
        for (i, k) in ["left", "right", "top", "bottom", "header", "footer"].iter().enumerate() {
            p.m[i] = numb(m, k).unwrap_or(p.m[i]);
        }
    }
    let fit = kid(x, "sheetPr").and_then(|s| kid(s, "pageSetUpPr")).is_some_and(|s| on(s, "fitToPage", false));
    if let Some(s) = kid(x, "pageSetup") {
        p.land = s.attr("orientation") == Some("landscape");
        p.paper = numb(s, "paperSize").unwrap_or(9);
        p.scale = numb(s, "scale").unwrap_or(100).clamp(10, 400);
        if fit {
            p.fit = Some([numb(s, "fitToWidth").unwrap_or(1), numb(s, "fitToHeight").unwrap_or(1)]);
        }
    } else if fit {
        p.fit = Some([1, 1]);
    }
    if let Some(o) = kid(x, "printOptions") {
        p.grid = on(o, "gridLines", false);
        p.heads = on(o, "headings", false);
        p.hc = on(o, "horizontalCentered", false);
        p.vc = on(o, "verticalCentered", false);
    }
    if let Some(h) = kid(x, "headerFooter") {
        p.head = kid(h, "oddHeader").map(El::text).unwrap_or_default();
        p.foot = kid(h, "oddFooter").map(El::text).unwrap_or_default();
    }
    let br = |n: &str| kid(x, n).map(|b| kids(b, "brk").filter_map(|k| numb::<i32>(k, "id")).map(|i| i + 1).collect()).unwrap_or_default();
    p.rbreaks = br("rowBreaks");
    p.cbreaks = br("colBreaks");
    p
}

fn read_comments(b: &[u8]) -> Option<BTreeMap<(i32, i32), Note>> {
    let x = xml::parse(b).ok()?;
    let who: Vec<String> = kid(&x, "authors")?.els().map(El::text).collect();
    let mut o = BTreeMap::new();
    for c in kid(&x, "commentList")?.els() {
        let Some(r) = c.attr("ref").and_then(|r| parse_ranges(r).first().copied()) else { continue };
        let mut t = String::new();
        fn go(e: &El, t: &mut String) {
            for k in e.els() {
                match k.name.rsplit(':').next() {
                    Some("t") => *t += &k.text(),
                    Some("rPh" | "phoneticPr") => {}
                    _ => go(k, t),
                }
            }
        }
        go(c, &mut t);
        let mut who = numb::<usize>(c, "authorId").and_then(|i| who.get(i).cloned()).unwrap_or_default();
        // Threaded comments leave a notice for older programs in front of the text.
        if t.starts_with("[Threaded comment]") {
            t = t.split_once("Comment:").map_or(t.clone(), |x| x.1.trim().to_string());
            who = String::new();
        }
        let t = t.replace("\r\n", "\n");
        // Excel puts the writer's name on the first line.
        let t = t.strip_prefix(&format!("{who}:\n")).filter(|_| !who.is_empty()).map(str::to_string).unwrap_or(t);
        o.insert((r[0], r[1]), Note { who, text: t });
    }
    Some(o)
}

fn read_table(b: &[u8]) -> Option<Table> {
    let x = xml::parse(b).ok()?;
    let s = kid(&x, "tableStyleInfo");
    Some(Table {
        name: x.attr("displayName").or(x.attr("name"))?.into(),
        r: parse_ranges(x.attr("ref")?).first().copied()?,
        head: x.attr("headerRowCount") != Some("0"),
        total: numb::<u32>(&x, "totalsRowCount").unwrap_or(0) > 0,
        style: s.map(|s| st(s, "name")).unwrap_or_default(),
        rows: s.is_some_and(|s| on(s, "showRowStripes", false)),
        cols: s.is_some_and(|s| on(s, "showColumnStripes", false)),
        first: s.is_some_and(|s| on(s, "showFirstColumn", false)),
        last: s.is_some_and(|s| on(s, "showLastColumn", false)),
        filter: kid(&x, "autoFilter").and_then(read_filter),
    })
}

fn read_drawing(parts: &Parts, path: &str, si: usize, env: &Env, x: &mut SheetX, lost: &mut Vec<&'static str>) {
    let Some(d) = parts.get(path).and_then(|b| xml::parse(b).ok()) else { return };
    let rs = rels(parts, path);
    let sheet = |n: &str| env.sheets.iter().find(|s| s.1.eq_ignore_ascii_case(n)).map(|s| s.0);
    for a in d.els() {
        let mark = |n: &str| -> Option<[f64; 4]> {
            let f = kid(a, n)?;
            let g = |n: &str| kid(f, n).and_then(|e| e.text().trim().parse::<f64>().ok()).unwrap_or(0.0);
            Some([g("row") + 1.0, g("col") + 1.0, g("rowOff") / EMU, g("colOff") / EMU])
        };
        let at = mark("from").unwrap_or_else(|| {
            let p = kid(a, "pos");
            let g = |n: &str| p.and_then(|p| numb::<f64>(p, n)).unwrap_or(0.0) / EMU;
            [1.0, 1.0, g("y"), g("x")]
        });
        let size = match mark("to") {
            Some(t) => {
                let len = |rows: bool, a: f64, ao: f64, b: f64, bo: f64| ((a as i32)..(b as i32).min(a as i32 + 5000)).map(|i| (env.size)(si, rows, i)).sum::<f64>() + bo - ao;
                [len(false, at[1], at[3], t[1], t[3]), len(true, at[0], at[2], t[0], t[2])]
            }
            None => kid(a, "ext").map_or([300.0, 200.0], |e| [numb::<f64>(e, "cx").unwrap_or(0.0) / EMU, numb::<f64>(e, "cy").unwrap_or(0.0) / EMU]),
        }
        .map(|v| v.max(8.0));
        let id = (x.charts.len() + x.pics.len()) as u32 + 1;
        let rid = |e: &El, k: &str| e.attrs.iter().find(|x| x.0.ends_with(k)).map(|x| x.1.clone());
        let mut done = false;
        if let Some(g) = deep(a, "graphicFrame") {
            let raw = deep(g, "chart").and_then(|c| rid(c, ":id")).and_then(|i| rs.get(&i)).and_then(|r| parts.get(&r.1));
            if let Some((b, mut c)) = raw.and_then(|b| Some((b, chart::read(b, &sheet, env.theme)?))) {
                (c.id, c.at, c.size) = (id, at, size);
                // A chart part that needs further parts cannot be copied alone.
                c.raw = (!String::from_utf8_lossy(b).contains("r:id=")).then(|| b.clone());
                x.charts.push(c);
            } else {
                lost.push("กราฟบางชนิด");
            }
            done = true;
        } else if let Some(p) = kid(a, "pic") {
            if let Some(b) = deep(p, "blip").and_then(|c| rid(c, ":embed")).and_then(|i| rs.get(&i)).and_then(|r| parts.get(&r.1)) {
                if image::load_from_memory(b).is_ok() {
                    let alt = deep(p, "cNvPr").map(|c| st(c, "descr")).unwrap_or_default();
                    if deep(p, "srcRect").is_some_and(|s| !s.attrs.is_empty()) || deep(p, "xfrm").is_some_and(|s| s.attr("rot").is_some_and(|r| r != "0")) {
                        lost.push("การครอบหรือหมุนรูป");
                    }
                    x.pics.push(Pic { id, at, size, alt, data: b.clone() });
                    done = true;
                }
            }
            if !done {
                lost.push("รูปบางชนิด");
            }
            done = true;
        }
        if !done {
            lost.push("รูปร่างและกล่องข้อความ");
        }
    }
}

pub fn read(parts: &Parts, env: &Env) -> (Extras, Vec<&'static str>) {
    let mut out = Extras::new();
    let mut lost: Vec<&'static str> = vec![];
    let any = |p: &str| parts.keys().any(|k| k.starts_with(p));
    for (p, n) in [("xl/pivot", "ตารางสรุป (Pivot)"), ("xl/vba", "มาโคร"), ("xl/slicers", "ตัวแบ่งส่วนข้อมูล"), ("xl/timelines", "เส้นเวลา"), ("xl/ctrlProps", "ปุ่มและฟอร์มควบคุม"), ("xl/activeX", "ปุ่มและฟอร์มควบคุม"), ("xl/embeddings", "ไฟล์ที่ฝังไว้"), ("xl/externalLinks", "ลิงก์ไปไฟล์อื่น"), ("xl/chartsheets", "แผ่นงานที่เป็นกราฟ"), ("xl/richData", "รูปในช่อง")] {
        if any(p) {
            lost.push(n);
        }
    }
    // Which cell formats have settings the engine drops.
    let mut fxs: HashMap<&str, Fx> = HashMap::new();
    let styles = parts.get("xl/styles.xml").and_then(|b| xml::parse(b).ok());
    let ids: Vec<String> = (0..styles.as_ref().and_then(|s| kid(s, "cellXfs")).map_or(0, |x| x.els().count())).map(|i| i.to_string()).collect();
    if let Some(xs) = styles.as_ref().and_then(|s| kid(s, "cellXfs")) {
        for (i, x) in xs.els().enumerate() {
            let a = kid(x, "alignment");
            let f = Fx { indent: a.and_then(|a| numb(a, "indent")).unwrap_or(0), rot: a.and_then(|a| numb(a, "textRotation")).unwrap_or(0), unlocked: kid(x, "protection").is_some_and(|p| !on(p, "locked", true)) };
            if f != Fx::default() {
                fxs.insert(&ids[i], f);
            }
        }
    }
    let paths = sheet_parts(parts);
    for (si, (id, name)) in env.sheets.iter().enumerate() {
        let Some(path) = paths.get(name) else { continue };
        let Some((h, cells)) = parts.get(path).and_then(|b| split(b)) else { continue };
        let mut x = SheetX { page: read_page(&h), filter: kid(&h, "autoFilter").and_then(read_filter), ..Default::default() };
        x.protect = kid(&h, "sheetProtection").filter(|p| on(p, "sheet", false)).map(|p| p.attrs.iter().cloned().collect());
        if let Some(d) = kid(&h, "dataValidations") {
            read_dv(d, &mut x.dv);
        }
        if let Some(e) = kid(&h, "extLst") {
            if let Some(d) = deep(e, "dataValidations") {
                read_dv(d, &mut x.dv);
            }
            if deep(e, "sparklineGroups").is_some() {
                lost.push("กราฟจิ๋วในช่อง (Sparkline)");
            }
        }
        if let Some(c) = kid(&h, "cols") {
            for c in c.els() {
                if let (Some(l), Some(a), Some(b)) = (numb::<u8>(c, "outlineLevel").filter(|l| *l > 0), numb::<i32>(c, "min"), numb::<i32>(c, "max")) {
                    x.cols.extend((a..=b.min(a + 2000)).map(|i| (i, l)));
                }
            }
        }
        if cells.contains("outlineLevel=") {
            for t in cells.split("<row ").skip(1) {
                let t = format!(" {}", t.split('>').next().unwrap_or(""));
                if let (Some(r), Some(l)) = (attr_in(&t, "r").and_then(|r| r.parse().ok()), attr_in(&t, "outlineLevel").and_then(|l| l.parse().ok()).filter(|l| *l > 0)) {
                    x.rows.insert(r, l);
                }
            }
        }
        if !fxs.is_empty() {
            for t in cells.split("<c ").skip(1) {
                let t = t.split('>').next().unwrap_or("");
                let Some(f) = t.contains("s=\"").then(|| format!(" {t}")).and_then(|t| attr_in(&t, "s").and_then(|s| fxs.get(s).copied())) else { continue };
                if let Some(r) = attr_in(&format!(" {t}"), "r").and_then(|r| parse_ranges(r).first().copied()) {
                    x.fx.insert((r[0], r[1]), f);
                }
            }
        }
        for (kind, target) in rels(parts, path).into_values() {
            let Some(b) = parts.get(&target) else { continue };
            match kind.as_str() {
                "comments" => x.notes = read_comments(b).unwrap_or_default(),
                "table" => x.tables.extend(read_table(b)),
                "drawing" => read_drawing(parts, &target, si, env, &mut x, &mut lost),
                _ => {}
            }
        }
        x.tables.sort_by_key(|t| (t.r[0], t.r[1]));
        out.insert(*id, x);
    }
    // Print areas and titles are names with a set spelling.
    if let Some(names) = parts.get("xl/workbook.xml").and_then(|b| xml::parse(b).ok()).as_ref().and_then(|w| kid(w, "definedNames")) {
        for n in names.els() {
            let Some(x) = numb::<usize>(n, "localSheetId").and_then(|i| env.sheets.get(i)).and_then(|s| out.get_mut(&s.0)) else { continue };
            let r = refs(&n.text());
            match n.attr("name") {
                Some("_xlnm.Print_Area") => {
                    x.page.area = r.first().map(|r| r.r);
                    if r.len() > 1 {
                        lost.push("พื้นที่พิมพ์หลายส่วน");
                    }
                }
                Some("_xlnm.Print_Titles") => {
                    for r in r {
                        if r.r[3] == 16_384 { x.page.trows = Some([r.r[0], r.r[2]]) } else { x.page.tcols = Some([r.r[1], r.r[3]]) }
                    }
                }
                _ => {}
            }
        }
    }
    let mut seen = vec![];
    lost.retain(|l| !seen.contains(l) && { seen.push(*l); true });
    (out, lost)
}

// ---- writing ----

pub fn abs(r: R4) -> String {
    ref_text(r, [true; 4])
}
fn plain(r: R4) -> String {
    ref_text(r, [false; 4])
}

fn filter_xml(f: &Filter) -> String {
    let mut o = format!("<autoFilter ref=\"{}\"", plain(f.r));
    if f.cols.is_empty() {
        return o + "/>";
    }
    o += ">";
    for (c, k) in &f.cols {
        o += &format!("<filterColumn colId=\"{}\">", c - f.r[1]);
        o += &match k {
            Crit::Values { v, blank } => format!("<filters{}>{}</filters>", if *blank { " blank=\"1\"" } else { "" }, v.iter().map(|v| format!("<filter val=\"{}\"/>", esc(v))).collect::<String>()),
            Crit::Custom { a, b, and } => {
                let one = |(op, v): &(String, String)| format!("<customFilter{} val=\"{}\"/>", if op == "equal" { String::new() } else { format!(" operator=\"{}\"", esc(op)) }, esc(v));
                format!("<customFilters{}>{}{}</customFilters>", if *and && b.is_some() { " and=\"1\"" } else { "" }, one(a), b.as_ref().map(one).unwrap_or_default())
            }
            Crit::Top { n, percent, bottom } => format!("<top10{}{} val=\"{n}\"/>", if *bottom { " top=\"0\"" } else { "" }, if *percent { " percent=\"1\"" } else { "" }),
            Crit::Average { above } => format!("<dynamicFilter type=\"{}\"/>", if *above { "aboveAverage" } else { "belowAverage" }),
        };
        o += "</filterColumn>";
    }
    o + "</autoFilter>"
}

fn dv_xml(d: &Dv) -> String {
    let a = |k: &str, v: &str| if v.is_empty() { String::new() } else { format!(" {k}=\"{}\"", esc(v)) };
    let b = |k: &str, v: bool| if v { format!(" {k}=\"1\"") } else { String::new() };
    let f = |k: &str, v: &str| if v.is_empty() { String::new() } else { format!("<{k}>{}</{k}>", esc(v.trim_start_matches('='))) };
    let op = !matches!(d.kind.as_str(), "list" | "custom" | "none") && d.op != "between";
    format!(
        "<dataValidation{}{}{}{}{}{}{}{}{}{}{} sqref=\"{}\">{}{}</dataValidation>",
        a("type", if d.kind == "none" { "" } else { &d.kind }),
        a("errorStyle", if d.style == "stop" { "" } else { &d.style }),
        a("operator", if op { &d.op } else { "" }),
        b("allowBlank", d.blank),
        b("showDropDown", d.kind == "list" && !d.drop),
        b("showInputMessage", !d.pmsg.is_empty() || !d.ptitle.is_empty()),
        b("showErrorMessage", d.err),
        a("errorTitle", &d.etitle),
        a("error", &d.emsg),
        a("promptTitle", &d.ptitle),
        a("prompt", &d.pmsg),
        d.r.iter().map(|r| plain(*r)).collect::<Vec<_>>().join(" "),
        f("formula1", &d.f1),
        f("formula2", &d.f2)
    )
}

fn breaks_xml(tag: &str, v: &[i32], max: u32) -> String {
    let v: Vec<i32> = v.iter().map(|i| i - 1).filter(|i| *i > 0).collect();
    if v.is_empty() {
        return String::new();
    }
    format!("<{tag} count=\"{n}\" manualBreakCount=\"{n}\">{}</{tag}>", v.iter().map(|i| format!("<brk id=\"{i}\" max=\"{max}\" man=\"1\"/>")).collect::<String>(), n = v.len())
}

fn page_xml(p: &Page) -> String {
    let b = |k: &str, v: bool| if v { format!(" {k}=\"1\"") } else { String::new() };
    let opt = [b("horizontalCentered", p.hc), b("verticalCentered", p.vc), b("headings", p.heads), b("gridLines", p.grid)].concat();
    let mut o = if opt.is_empty() { String::new() } else { format!("<printOptions{opt}/>") };
    let m = p.m;
    o += &format!("<pageMargins left=\"{}\" right=\"{}\" top=\"{}\" bottom=\"{}\" header=\"{}\" footer=\"{}\"/>", m[0], m[1], m[2], m[3], m[4], m[5]);
    let fit = p.fit.map_or(String::new(), |f| format!(" fitToWidth=\"{}\" fitToHeight=\"{}\"", f[0], f[1]));
    o += &format!("<pageSetup paperSize=\"{}\"{}{fit} orientation=\"{}\"/>", p.paper, if p.scale != 100 { format!(" scale=\"{}\"", p.scale) } else { String::new() }, if p.land { "landscape" } else { "portrait" });
    if !p.head.is_empty() || !p.foot.is_empty() {
        let t = |k: &str, v: &str| if v.is_empty() { String::new() } else { format!("<{k}>{}</{k}>", esc(v)) };
        o += &format!("<headerFooter>{}{}</headerFooter>", t("oddHeader", &p.head), t("oddFooter", &p.foot));
    }
    o + &breaks_xml("rowBreaks", &p.rbreaks, 16_383) + &breaks_xml("colBreaks", &p.cbreaks, 1_048_575)
}

fn kind_of(b: &[u8]) -> (&'static str, &'static str) {
    match b {
        [0xff, 0xd8, ..] => ("jpeg", "image/jpeg"),
        [b'G', b'I', b'F', ..] => ("gif", "image/gif"),
        [b'B', b'M', ..] => ("bmp", "image/bmp"),
        _ => ("png", "image/png"),
    }
}

/// What writing needs to know about cells.
pub struct Cells<'a> {
    pub text: &'a dyn Fn(u32, i32, i32) -> String,
    pub formula: &'a dyn Fn(u32, i32, i32) -> String,
    pub data: &'a dyn Fn(&Chart) -> Data,
    pub tab: &'a dyn Fn(u32) -> Option<String>,
}

pub fn write(parts: &mut Parts, ex: &Extras, sheets: &[(u32, String)], cells: &Cells) -> Result<(), String> {
    let put = |parts: &mut Parts, k: &str, v: String| {
        parts.insert(k.to_string(), Rc::new(v.into_bytes()));
    };
    let get = |parts: &Parts, k: &str| parts.get(k).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
    let name_of = |id: u32| sheets.iter().find(|s| s.0 == id).map_or("", |s| s.1.as_str());
    let (mut types, mut exts) = (String::new(), vec![]);
    let (mut nd, mut nc, mut nn, mut nt, mut ni) = (0, 0, 0, 0, 0);
    let mut names = String::new();
    let mut xfs: Vec<(String, Fx)> = vec![];
    let sx = get(parts, "xl/styles.xml");
    let base_xf = sx.split("<cellXfs").nth(1).and_then(|s| s.split("</cellXfs>").next()).map_or(0, |s| s.matches("<xf ").count());
    let none = SheetX::default();
    for (si, (id, name)) in sheets.iter().enumerate() {
        let x = ex.get(id).unwrap_or(&none);
        let path = format!("xl/worksheets/sheet{}.xml", si + 1);
        let mut s = get(parts, &path);
        let mut rel = String::new();
        let mut rn = 100;
        let mut link = |kind: &str, target: &str| {
            rn += 1;
            rel += &format!("<Relationship Id=\"rId{rn}\" Type=\"{REL}/{kind}\" Target=\"{target}\"/>");
            format!("rId{rn}")
        };
        // Cell formats with indent, turned text or no lock.
        if !x.fx.is_empty() {
            let mut o = String::with_capacity(s.len());
            let mut at = 0;
            for ((r, c), f) in &x.fx {
                let key = format!("<c r=\"{}{r}\"", col_name(*c));
                let Some(a) = s[at..].find(&key).map(|a| a + at) else { continue };
                let Some(e) = s[a..].find('>').map(|e| a + e) else { continue };
                let tag = &s[a..e];
                let old = attr_in(tag, "s").unwrap_or("0").to_string();
                let k = (old.clone(), *f);
                let i = xfs.iter().position(|x| *x == k).unwrap_or_else(|| { xfs.push(k); xfs.len() - 1 }) + base_xf;
                o += &s[at..a];
                o += &if tag.contains(" s=\"") { tag.replacen(&format!(" s=\"{old}\""), &format!(" s=\"{i}\""), 1) } else { tag.replacen(&key, &format!("{key} s=\"{i}\""), 1) };
                at = e;
            }
            o += &s[at..];
            s = o;
        }
        for (r, l) in &x.rows {
            let key = format!("<row r=\"{r}\"");
            if let Some(a) = s.find(&key) {
                s.insert_str(a + key.len(), &format!(" outlineLevel=\"{l}\""));
            } else {
                // No cells and no height of its own: put the row where it belongs.
                let mut at = s.find("</sheetData>").unwrap_or(s.len());
                let mut p = 0;
                while let Some(a) = s[p..].find("<row r=\"").map(|a| a + p) {
                    if s[a + 8..].split('"').next().and_then(|n| n.parse::<i32>().ok()).is_some_and(|n| n > *r) {
                        at = a;
                        break;
                    }
                    p = a + 8;
                }
                s.insert_str(at, &format!("<row r=\"{r}\" outlineLevel=\"{l}\"/>"));
            }
        }
        if !x.cols.is_empty() {
            s = col_levels(&s, &x.cols);
        }
        // <sheetPr> comes first, <sheetFormatPr> after the views.
        let mut pr = (cells.tab)(*id).map_or(String::new(), |c| format!("<tabColor rgb=\"FF{}\"/>", c.trim_start_matches('#').to_uppercase()));
        if x.page.fit.is_some() {
            pr += "<pageSetUpPr fitToPage=\"1\"/>";
        }
        if !pr.is_empty() {
            if let Some(a) = s.find("<dimension") {
                s.insert_str(a, &format!("<sheetPr>{pr}</sheetPr>"));
            }
        }
        if !x.rows.is_empty() || !x.cols.is_empty() {
            let m = |v: &BTreeMap<i32, u8>| v.values().max().copied().unwrap_or(0);
            s = s.replacen("</sheetViews>", &format!("</sheetViews><sheetFormatPr defaultRowHeight=\"16\" outlineLevelRow=\"{}\" outlineLevelCol=\"{}\"/>", m(&x.rows), m(&x.cols)), 1);
        }
        let mut tail = s.split_off(s.rfind("</sheetData>").map_or(s.len(), |a| a + 12));
        if let Some(p) = &x.protect {
            let mut a: String = p.iter().filter(|(k, _)| *k != "sheet").map(|(k, v)| format!(" {k}=\"{}\"", esc(v))).collect();
            a += " sheet=\"1\"";
            s += &format!("<sheetProtection{a}/>");
        }
        if let Some(f) = &x.filter {
            s += &filter_xml(f);
            names += &format!("<definedName name=\"_xlnm._FilterDatabase\" localSheetId=\"{si}\" hidden=\"1\">{}!{}</definedName>", esc(&quote(name)), abs(f.r));
        }
        if !x.dv.is_empty() {
            let v = format!("<dataValidations count=\"{}\">{}</dataValidations>", x.dv.len(), x.dv.iter().map(dv_xml).collect::<String>());
            let a = ["<hyperlinks>", "<extLst", "</worksheet>"].iter().find_map(|t| tail.find(t)).unwrap_or(tail.len());
            tail.insert_str(a, &v);
        }
        let mut end = page_xml(&x.page);
        if !x.charts.is_empty() || !x.pics.is_empty() {
            nd += 1;
            let mut d = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<xdr:wsDr xmlns:xdr=\"http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"{REL}\">");
            let mut dr = String::new();
            let anchor = |at: &[f64; 4], size: &[f64; 2], body: &str| {
                let e = |v: f64| (v * EMU).round() as i64;
                format!("<xdr:oneCellAnchor><xdr:from><xdr:col>{}</xdr:col><xdr:colOff>{}</xdr:colOff><xdr:row>{}</xdr:row><xdr:rowOff>{}</xdr:rowOff></xdr:from><xdr:ext cx=\"{}\" cy=\"{}\"/>{body}<xdr:clientData/></xdr:oneCellAnchor>", at[1] as i64 - 1, e(at[3]), at[0] as i64 - 1, e(at[2]), e(size[0]), e(size[1]))
            };
            // Later ones lie on top, so they are written in the order they were made.
            let mut all: Vec<(u32, String)> = vec![];
            let mut n = 0;
            for p in &x.pics {
                n += 1;
                ni += 1;
                let (ext, mime) = kind_of(&p.data);
                if !exts.contains(&(ext, mime)) {
                    exts.push((ext, mime));
                }
                parts.insert(format!("xl/media/image{ni}.{ext}"), p.data.clone());
                dr += &format!("<Relationship Id=\"rId{n}\" Type=\"{REL}/image\" Target=\"../media/image{ni}.{ext}\"/>");
                let e = |v: f64| (v * EMU).round() as i64;
                all.push((p.id, anchor(&p.at, &p.size, &format!("<xdr:pic><xdr:nvPicPr><xdr:cNvPr id=\"{}\" name=\"Picture {n}\" descr=\"{}\"/><xdr:cNvPicPr><a:picLocks noChangeAspect=\"1\"/></xdr:cNvPicPr></xdr:nvPicPr><xdr:blipFill><a:blip r:embed=\"rId{n}\"/><a:stretch><a:fillRect/></a:stretch></xdr:blipFill><xdr:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></xdr:spPr></xdr:pic>", n + 1, esc(&p.alt), e(p.size[0]), e(p.size[1])))));
            }
            for c in &x.charts {
                n += 1;
                nc += 1;
                let k = format!("xl/charts/chart{nc}.xml");
                match &c.raw {
                    Some(b) => {
                        parts.insert(k, b.clone());
                    }
                    None => put(parts, &k, chart::write(c, &(cells.data)(c), &|r| format!("{}!{}", quote(name_of(r.s)), abs(r.r)))),
                }
                types += &format!("<Override PartName=\"/xl/charts/chart{nc}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.drawingml.chart+xml\"/>");
                dr += &format!("<Relationship Id=\"rId{n}\" Type=\"{REL}/chart\" Target=\"../charts/chart{nc}.xml\"/>");
                all.push((c.id, anchor(&c.at, &c.size, &format!("<xdr:graphicFrame macro=\"\"><xdr:nvGraphicFramePr><xdr:cNvPr id=\"{}\" name=\"Chart {n}\"/><xdr:cNvGraphicFramePr/></xdr:nvGraphicFramePr><xdr:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/></xdr:xfrm><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/chart\"><c:chart xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\" r:id=\"rId{n}\"/></a:graphicData></a:graphic></xdr:graphicFrame>", n + 1))));
            }
            all.sort_by_key(|a| a.0);
            d.extend(all.into_iter().map(|a| a.1));
            let p = format!("xl/drawings/drawing{nd}.xml");
            put(parts, &p, d + "</xdr:wsDr>");
            put(parts, &rels_path(&p), rels_xml(&dr));
            types += &format!("<Override PartName=\"/{p}\" ContentType=\"application/vnd.openxmlformats-officedocument.drawing+xml\"/>");
            end += &format!("<drawing r:id=\"{}\"/>", link("drawing", &format!("../drawings/drawing{nd}.xml")));
        }
        if !x.notes.is_empty() {
            nn += 1;
            let mut who: Vec<&str> = vec![];
            for n in x.notes.values() {
                if !who.contains(&n.who.as_str()) {
                    who.push(&n.who);
                }
            }
            let body: String = x.notes.iter().map(|((r, c), n)| format!("<comment ref=\"{}{r}\" authorId=\"{}\"><text><r><rPr><sz val=\"9\"/><rFont val=\"Tahoma\"/></rPr><t xml:space=\"preserve\">{}</t></r></text></comment>", col_name(*c), who.iter().position(|w| *w == n.who).unwrap_or(0), esc(&n.text))).collect();
            put(parts, &format!("xl/comments{nn}.xml"), format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<comments xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><authors>{}</authors><commentList>{body}</commentList></comments>", who.iter().map(|w| format!("<author>{}</author>", esc(w))).collect::<String>()));
            types += &format!("<Override PartName=\"/xl/comments{nn}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.comments+xml\"/>");
            let boxes: String = x.notes.iter().enumerate().map(|(i, ((r, c), n))| {
                let h = 3 + n.text.chars().count() as i32 / 26 + n.text.matches('\n').count() as i32;
                format!("<v:shape id=\"_x0000_s{}\" type=\"#_x0000_t202\" style=\"position:absolute;width:180px;height:{}px;z-index:{};visibility:hidden\" fillcolor=\"#ffffe1\" o:insetmode=\"auto\"><v:fill color2=\"#ffffe1\"/><v:shadow color=\"black\" obscured=\"t\"/><v:path o:connecttype=\"none\"/><v:textbox style=\"mso-direction-alt:auto\"><div style=\"text-align:left\"></div></v:textbox><x:ClientData ObjectType=\"Note\"><x:MoveWithCells/><x:SizeWithCells/><x:Anchor>{}, 12, {}, 4, {}, 12, {}, 4</x:Anchor><x:AutoFill>False</x:AutoFill><x:Row>{}</x:Row><x:Column>{}</x:Column></x:ClientData></v:shape>", 1025 + si * 1024 + i, h * 20, i + 1, c, (r - 2).max(0), c + 2, (r - 2).max(0) + h.min(14), r - 1, c - 1)
            }).collect();
            put(parts, &format!("xl/drawings/vmlDrawing{nn}.vml"), format!("<xml xmlns:v=\"urn:schemas-microsoft-com:vml\" xmlns:o=\"urn:schemas-microsoft-com:office:office\" xmlns:x=\"urn:schemas-microsoft-com:office:excel\"><o:shapelayout v:ext=\"edit\"><o:idmap v:ext=\"edit\" data=\"{}\"/></o:shapelayout><v:shapetype id=\"_x0000_t202\" coordsize=\"21600,21600\" o:spt=\"202\" path=\"m,l,21600r21600,l21600,xe\"><v:stroke joinstyle=\"miter\"/><v:path gradientshapeok=\"t\" o:connecttype=\"rect\"/></v:shapetype>{boxes}</xml>", si + 1));
            if !exts.contains(&("vml", "application/vnd.openxmlformats-officedocument.vmlDrawing")) {
                exts.push(("vml", "application/vnd.openxmlformats-officedocument.vmlDrawing"));
            }
            link("comments", &format!("../comments{nn}.xml"));
            end += &format!("<legacyDrawing r:id=\"{}\"/>", link("vmlDrawing", &format!("../drawings/vmlDrawing{nn}.vml")));
        }
        if !x.tables.is_empty() {
            let mut tp = String::new();
            for t in &x.tables {
                nt += 1;
                put(parts, &format!("xl/tables/table{nt}.xml"), table_xml(t, nt, si as u32, cells));
                types += &format!("<Override PartName=\"/xl/tables/table{nt}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.table+xml\"/>");
                tp += &format!("<tablePart r:id=\"{}\"/>", link("table", &format!("../tables/table{nt}.xml")));
            }
            end += &format!("<tableParts count=\"{}\">{tp}</tableParts>", x.tables.len());
        }
        let a = ["<extLst", "</worksheet>"].iter().find_map(|t| tail.find(t)).unwrap_or(tail.len());
        tail.insert_str(a, &end);
        put(parts, &path, s + &tail);
        if !rel.is_empty() {
            let p = rels_path(&path);
            let old = get(parts, &p);
            put(parts, &p, if old.is_empty() { rels_xml(&rel) } else { old.replace("</Relationships>", &(rel + "</Relationships>")) });
        }
        let q = esc(&quote(name));
        if let Some(r) = x.page.area {
            names += &format!("<definedName name=\"_xlnm.Print_Area\" localSheetId=\"{si}\">{q}!{}</definedName>", abs(r));
        }
        let t: Vec<String> = [x.page.tcols.map(|t| [1, t[0], 1_048_576, t[1]]), x.page.trows.map(|t| [t[0], 1, t[1], 16_384])].into_iter().flatten().map(|r| format!("{q}!{}", abs(r))).collect();
        if !t.is_empty() {
            names += &format!("<definedName name=\"_xlnm.Print_Titles\" localSheetId=\"{si}\">{}</definedName>", t.join(","));
        }
    }
    if !xfs.is_empty() {
        let mut x = xml::parse(sx.as_bytes())?;
        if let Some(c) = x.child_mut("cellXfs") {
            let old: Vec<El> = c.els().cloned().collect();
            for (i, f) in xfs {
                let mut e = old.get(i.parse::<usize>().unwrap_or(0)).cloned().unwrap_or_default();
                if f.indent > 0 || f.rot > 0 {
                    if e.child("alignment").is_none() {
                        e.kids.insert(0, X::El(El { name: "alignment".into(), ..Default::default() }));
                    }
                    let a = e.child_mut("alignment").ok_or("styles")?;
                    if f.indent > 0 {
                        a.set("indent", f.indent.to_string());
                        if a.attr("horizontal").is_none_or(|h| h == "general") {
                            a.set("horizontal", "left");
                        }
                    }
                    if f.rot > 0 {
                        a.set("textRotation", f.rot.to_string());
                    }
                    e.set("applyAlignment", "1");
                }
                if f.unlocked {
                    e.drop_kids(&["protection"]);
                    e.kids.push(X::El(El { name: "protection".into(), attrs: vec![("locked".into(), "0".into())], kids: vec![] }));
                    e.set("applyProtection", "1");
                }
                c.kids.push(X::El(e));
            }
            let n = c.els().count().to_string();
            c.set("count", n);
        }
        put(parts, "xl/styles.xml", format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n{}", x.xml()));
    }
    // Names: the engine passes print areas through unchanged; ours are the current ones.
    let mut w = get(parts, "xl/workbook.xml");
    while let Some(a) = w.find("<definedName name=\"_xlnm.") {
        let Some(e) = w[a..].find("</definedName>").map(|e| a + e + 14) else { break };
        w.replace_range(a..e, "");
    }
    if let (Some(a), Some(b)) = (w.find("<definedNames>"), w.find("</definedNames>")) {
        let body = format!("{names}{}", w[a + 14..b].trim());
        w.replace_range(a..b + 15, &if body.is_empty() { String::new() } else { format!("<definedNames>{body}</definedNames>") });
    }
    put(parts, "xl/workbook.xml", w);
    let mut ct = get(parts, "[Content_Types].xml");
    for (e, m) in exts {
        if !ct.contains(&format!("Extension=\"{e}\"")) {
            if let Some(a) = ct.find("<Override") {
                ct.insert_str(a, &format!("<Default Extension=\"{e}\" ContentType=\"{m}\"/>"));
            }
        }
    }
    put(parts, "[Content_Types].xml", ct.replace("</Types>", &(types + "</Types>")));
    Ok(())
}

fn rels_xml(body: &str) -> String {
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{body}</Relationships>")
}

/// Give columns their outline level, splitting the engine's column spans where needed.
fn col_levels(s: &str, lv: &BTreeMap<i32, u8>) -> String {
    let (a, b) = match (s.find("<cols>"), s.find("</cols>")) {
        (Some(a), Some(b)) => (a, b + 7),
        _ => {
            let a = s.find("<sheetData").unwrap_or(0);
            (a, a)
        }
    };
    let mut spans: Vec<(i32, i32, String)> = s[a..b].split("<col ").skip(1).filter_map(|t| {
        let t = format!(" {}", t.split("/>").next()?);
        let rest: String = t.split_inclusive('"').collect::<Vec<_>>().chunks(2).filter(|c| !c[0].starts_with(" min=") && !c[0].starts_with(" max=")).map(|c| c.concat()).collect();
        Some((attr_in(&t, "min")?.parse().ok()?, attr_in(&t, "max")?.parse().ok()?, rest))
    }).collect();
    for c in lv.keys() {
        match spans.iter().position(|x| x.0 <= *c && x.1 >= *c) {
            Some(i) => {
                let (p, q, r) = spans.remove(i);
                for (m, n) in [(p, c - 1), (*c, *c), (c + 1, q)] {
                    if m <= n {
                        spans.push((m, n, r.clone()));
                    }
                }
            }
            None => spans.push((*c, *c, " width=\"10\" customWidth=\"1\"".into())),
        }
    }
    spans.sort();
    let body: String = spans.iter().map(|(p, q, r)| format!("<col min=\"{p}\" max=\"{q}\"{r}{}/>", if p == q { lv.get(p).map_or(String::new(), |l| format!(" outlineLevel=\"{l}\"")) } else { String::new() })).collect();
    format!("{}<cols>{body}</cols>{}", &s[..a], &s[b..])
}

fn table_xml(t: &Table, id: u32, s: u32, cells: &Cells) -> String {
    let b = u8::from;
    let mut used: Vec<String> = vec![];
    let cols: String = (t.r[1]..=t.r[3]).enumerate().map(|(i, c)| {
        let mut n = if t.head { (cells.text)(s, t.r[0], c) } else { String::new() };
        if n.is_empty() || used.contains(&n.to_lowercase()) {
            n = format!("Column{}", i + 1);
        }
        used.push(n.to_lowercase());
        let mut a = String::new();
        let mut inner = String::new();
        if t.total {
            let f = (cells.formula)(s, t.r[2], c);
            let sub = f.to_uppercase().strip_prefix("=SUBTOTAL(").and_then(|x| x.split(',').next().and_then(|n| n.trim().parse::<u32>().ok()));
            let fun = match sub.map(|n| n % 100) { Some(1) => "average", Some(2) => "countNums", Some(3) => "count", Some(4) => "max", Some(5) => "min", Some(7) => "stdDev", Some(9) => "sum", Some(10) => "var", _ => "" };
            if !fun.is_empty() {
                a = format!(" totalsRowFunction=\"{fun}\"");
            } else if let Some(f) = f.strip_prefix('=') {
                a = " totalsRowFunction=\"custom\"".into();
                inner = format!("<totalsRowFormula>{}</totalsRowFormula>", esc(f));
            } else if !f.is_empty() {
                a = format!(" totalsRowLabel=\"{}\"", esc(&f));
            }
        }
        // Line breaks in a header are written _x000a_ in this attribute.
        let n = esc(&n.replace('\n', "_x000a_"));
        if inner.is_empty() { format!("<tableColumn id=\"{}\" name=\"{n}\"{a}/>", i + 1) } else { format!("<tableColumn id=\"{}\" name=\"{n}\"{a}>{inner}</tableColumn>", i + 1) }
    }).collect();
    let style = if t.style.is_empty() { String::new() } else { format!(" name=\"{}\"", esc(&t.style)) };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<table xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" id=\"{id}\" name=\"{n}\" displayName=\"{n}\" ref=\"{}\"{}{}>{}<tableColumns count=\"{}\">{cols}</tableColumns><tableStyleInfo{style} showFirstColumn=\"{}\" showLastColumn=\"{}\" showRowStripes=\"{}\" showColumnStripes=\"{}\"/></table>",
        plain(t.r),
        if t.head { "" } else { " headerRowCount=\"0\"" },
        if t.total { " totalsRowCount=\"1\"" } else { " totalsRowShown=\"0\"" },
        t.filter.as_ref().filter(|_| t.head).map(filter_xml).unwrap_or_default(),
        t.r[3] - t.r[1] + 1,
        b(t.first), b(t.last), b(t.rows), b(t.cols),
        n = esc(&t.name)
    )
}
