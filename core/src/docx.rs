//! Read and write .docx. Parts and elements this program does not edit are kept unchanged.
use crate::model::*;
use crate::xml::{self, esc, El, X};
use std::collections::{BTreeMap, HashMap};
use std::io::{Cursor, Read, Write};
use std::rc::Rc;

type Parts = BTreeMap<String, Rc<Vec<u8>>>;

const MAX_UNPACKED: u64 = 800 << 20;

pub fn unzip(bytes: &[u8]) -> Result<Parts, String> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| "ไฟล์นี้ไม่ใช่เอกสาร Office ที่เปิดได้ (อาจเสีย หรือมีรหัสผ่าน)")?;
    let mut out = Parts::new();
    let mut total = 0;
    for i in 0..z.len() {
        let f = z.by_index(i).map_err(|e| format!("อ่านไฟล์ไม่ได้: {e}"))?;
        if f.is_dir() {
            continue;
        }
        let name = f.name().map_err(|e| e.to_string())?.trim_start_matches('/').to_string();
        let mut v = Vec::new();
        f.take(MAX_UNPACKED - total + 1).read_to_end(&mut v).map_err(|e| format!("อ่านไฟล์ไม่ได้: {e}"))?;
        total += v.len() as u64;
        if total > MAX_UNPACKED {
            return Err("ไฟล์ใหญ่เกินไปเมื่อแตกออก".into());
        }
        out.insert(name, Rc::new(v));
    }
    Ok(out)
}

pub fn zip_parts(parts: &Parts) -> Result<Vec<u8>, String> {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default();
    let e = |e: zip::result::ZipError| format!("บันทึกไม่ได้: {e}");
    // Office expects the content types first.
    let first = "[Content_Types].xml";
    for (k, v) in parts.iter().filter(|p| p.0 == first).chain(parts.iter().filter(|p| p.0 != first)) {
        z.start_file(k.as_str(), opt).map_err(e)?;
        z.write_all(v).map_err(|e| e.to_string())?;
    }
    Ok(z.finish().map_err(e)?.into_inner())
}

/// rId to (type, target path) for a part.
fn rels(parts: &Parts, part: &str) -> HashMap<String, (String, String)> {
    let (dir, file) = part.rsplit_once('/').unwrap_or(("", part));
    let mut out = HashMap::new();
    let path = if dir.is_empty() { format!("_rels/{file}.rels") } else { format!("{dir}/_rels/{file}.rels") };
    if let Some(root) = parts.get(&path).and_then(|b| xml::parse(b).ok()) {
        for r in root.els() {
            let (id, ty, t) = (r.attr("Id").unwrap_or(""), r.attr("Type").unwrap_or(""), r.attr("Target").unwrap_or(""));
            let full = if let Some(t) = t.strip_prefix('/') {
                t.to_string()
            } else {
                let mut segs: Vec<&str> = dir.split('/').filter(|s| !s.is_empty()).collect();
                for s in t.split('/') {
                    match s {
                        ".." => {
                            segs.pop();
                        }
                        "." | "" => {}
                        s => segs.push(s),
                    }
                }
                segs.join("/")
            };
            let kind = ty.rsplit('/').next().unwrap_or("").to_string();
            out.insert(id.to_string(), (kind, if r.attr("TargetMode") == Some("External") { t.to_string() } else { full }));
        }
    }
    out
}

fn tw(s: Option<&str>) -> Option<f32> {
    s?.parse::<f32>().ok().map(|v| v / 20.0)
}

fn on(e: &El) -> bool {
    !matches!(e.attr("w:val"), Some("0" | "false" | "off" | "none"))
}

const HL: [(&str, &str); 16] = [
    ("yellow", "FFFF00"), ("green", "00FF00"), ("cyan", "00FFFF"), ("magenta", "FF00FF"), ("blue", "0000FF"), ("red", "FF0000"),
    ("darkBlue", "000080"), ("darkCyan", "008080"), ("darkGreen", "008000"), ("darkMagenta", "800080"), ("darkRed", "800000"),
    ("darkYellow", "808000"), ("darkGray", "808080"), ("lightGray", "C0C0C0"), ("black", "000000"), ("white", "FFFFFF"),
];

pub fn read_rpr(e: &El) -> RPr {
    let mut r = RPr::default();
    let mut extra = Vec::new();
    for c in e.els() {
        let v = c.attr("w:val");
        match c.name.as_str() {
            "w:rStyle" => r.style = v.map(Into::into),
            "w:rFonts" => {
                let theme = |a: &str| c.attr(a).map(|t| S::from(format!("+{t}")));
                r.font = theme("w:asciiTheme").or(c.attr("w:ascii").or(c.attr("w:hAnsi")).map(Into::into));
                r.font_cs = theme("w:cstheme").or(c.attr("w:cs").map(Into::into));
            }
            "w:sz" => r.size = v.and_then(|v| v.parse::<f32>().ok()).map(|v| v / 2.0),
            "w:szCs" => r.size_cs = v.and_then(|v| v.parse::<f32>().ok()).map(|v| v / 2.0),
            "w:b" => r.b = Some(on(c)),
            "w:bCs" => r.b_cs = Some(on(c)),
            "w:i" => r.i = Some(on(c)),
            "w:iCs" => r.i_cs = Some(on(c)),
            "w:u" => {
                r.u = Some(on(c));
                r.ul = v.filter(|v| !matches!(*v, "single" | "none" | "words")).map(Into::into);
                r.uc = c.attr("w:color").filter(|c| *c != "auto").map(Into::into);
            }
            "w:dstrike" => r.dstrike = Some(on(c)),
            "w:caps" => r.caps = Some(if on(c) { 1 } else { r.caps.unwrap_or(0) }),
            "w:smallCaps" => r.caps = Some(if on(c) && r.caps != Some(1) { 2 } else { r.caps.unwrap_or(0) }),
            "w:spacing" => r.sp = tw(v),
            "w:strike" => r.strike = Some(on(c)),
            "w:vanish" => r.hidden = Some(on(c)),
            "w:color" => r.color = v.map(Into::into),
            "w:highlight" => r.hl = v.map(|v| HL.iter().find(|h| h.0 == v).map_or("none", |h| h.1).into()),
            "w:shd" if r.hl.is_none() => r.hl = c.attr("w:fill").map(|f| if f == "auto" { "none".into() } else { f.into() }),
            "w:vertAlign" => {
                r.va = Some(match v {
                    Some("superscript") => 1,
                    Some("subscript") => -1,
                    _ => 0,
                })
            }
            _ => extra.push((c.name.clone(), c.xml())),
        }
    }
    r.extra = Rc::new(extra);
    r
}

pub fn read_ppr(e: &El) -> PPr {
    let mut p = PPr::default();
    let mut extra = Vec::new();
    for c in e.els() {
        let v = c.attr("w:val");
        match c.name.as_str() {
            "w:pStyle" => p.style = v.map(Into::into),
            "w:jc" => {
                p.align = Some(match v {
                    Some("center") => Al::Center,
                    Some("right" | "end") => Al::Right,
                    Some("both" | "distribute") => Al::Justify,
                    Some("thaiDistribute") => Al::Thai,
                    _ => Al::Left,
                })
            }
            "w:ind" => {
                p.left = tw(c.attr("w:left").or(c.attr("w:start")));
                p.right = tw(c.attr("w:right").or(c.attr("w:end")));
                p.first = tw(c.attr("w:hanging")).map(|v| -v).or(tw(c.attr("w:firstLine")));
            }
            "w:spacing" => {
                p.before = tw(c.attr("w:before"));
                p.after = tw(c.attr("w:after"));
                if let Some(l) = c.attr("w:line").and_then(|v| v.parse::<f32>().ok()) {
                    p.line = Some(match c.attr("w:lineRule") {
                        Some("exact") => (l / 20.0, 1),
                        Some("atLeast") => (l / 20.0, 2),
                        _ => (l / 240.0, 0),
                    });
                }
            }
            "w:numPr" => {
                let id = c.val("w:numId").and_then(|v| v.parse().ok());
                let lv = c.val("w:ilvl").and_then(|v| v.parse().ok()).unwrap_or(0);
                if let Some(id) = id {
                    p.num = Some((id, lv));
                }
            }
            "w:pageBreakBefore" => p.page_break = Some(on(c)),
            "w:contextualSpacing" => p.contextual = Some(on(c)),
            "w:shd" => p.shd = Some(c.xml().into()),
            "w:pBdr" => p.bdr = Some(c.xml().into()),
            "w:rPr" => p.mark = read_rpr(c),
            _ => extra.push((c.name.clone(), c.xml())),
        }
    }
    p.extra = Rc::new(extra);
    p
}

fn read_border(b: Option<&El>) -> Option<(f32, S)> {
    let b = b?;
    let side = b.child("w:insideH").or(b.child("w:top")).or(b.child("w:left"))?;
    if matches!(side.attr("w:val"), Some("nil" | "none") | None) {
        return None;
    }
    let w = side.attr("w:sz").and_then(|v| v.parse::<f32>().ok()).unwrap_or(4.0) / 8.0;
    let c = side.attr("w:color").filter(|c| *c != "auto").unwrap_or("000000");
    Some((w.max(0.25), c.into()))
}

/// Colour inside a DrawingML fill.
fn dml_color(e: &El, theme: &HashMap<String, String>) -> Option<S> {
    let c = e.els().find(|c| c.name.ends_with("Clr"))?;
    let v = c.attr("val")?;
    let base = match c.name.as_str() {
        "a:srgbClr" => v.to_string(),
        "a:sysClr" => c.attr("lastClr")?.to_string(),
        "a:schemeClr" => theme.get(match v { "tx1" => "dk1", "bg1" => "lt1", "tx2" => "dk2", "bg2" => "lt2", v => v })?.clone(),
        _ => return None,
    };
    let part = |n: &str| c.child(n).and_then(|m| m.attr("val")).and_then(|v| v.parse::<f32>().ok()).map(|v| v / 100_000.0);
    let (k, add) = (part("a:lumMod").or(part("a:shade")).unwrap_or(1.0), part("a:lumOff").unwrap_or(0.0));
    let (r, g, b) = crate::pdfgen::rgb(&base);
    let f = |v: f32| ((v * k + add).clamp(0.0, 1.0) * 255.0).round() as u8;
    Some(format!("{:02X}{:02X}{:02X}", f(r), f(g), f(b)).into())
}

fn emu(s: Option<&str>) -> Option<f32> {
    s?.parse::<f32>().ok().map(|v| v / 12700.0)
}

fn read_anchor(e: &El) -> Anchor {
    let place = |n: &str| {
        let p = e.child(n);
        let from: S = p.and_then(|p| p.attr("relativeFrom")).unwrap_or("column").into();
        let how = match p.and_then(|p| p.child("wp:align")) {
            Some(a) => Place::Align(a.text().trim().into()),
            None => Place::At(p.and_then(|p| p.child("wp:posOffset")).and_then(|o| o.text().trim().parse::<f32>().ok()).unwrap_or(0.0) / 12700.0),
        };
        (from, how)
    };
    Anchor {
        wrap: if e.child("wp:wrapNone").is_some() {
            if e.attr("behindDoc") == Some("1") { Wrap::Behind } else { Wrap::Front }
        } else if e.child("wp:wrapTopAndBottom").is_some() {
            Wrap::TopBottom
        } else {
            Wrap::Square
        },
        h: place("wp:positionH"),
        v: place("wp:positionV"),
        dist: ["distT", "distB", "distL", "distR"].map(|k| emu(e.attr(k)).unwrap_or(0.0)),
    }
}

struct Ctx<'a> {
    parts: &'a Parts,
    rels: HashMap<String, (String, String)>,
    media: Vec<Media>,
    styles: &'a HashMap<String, Style>,
    /// In headers and footers PAGE fields become live page numbers.
    live_fields: bool,
    /// Open fields, innermost last: is it PAGE or NUMPAGES, are we past "separate", Thai digits, is it NUMPAGES
    fields: Vec<(bool, bool, bool, bool)>,
    /// Theme colours by name.
    colors: &'a HashMap<String, String>,
}

impl Ctx<'_> {
    fn image(&mut self, e: &El) -> Option<Obj> {
        let (rid, mut w, mut h);
        if let Some(b) = e.find("a:blip") {
            rid = b.attr("r:embed")?;
            let x = e.find("wp:extent")?;
            w = x.attr("cx")?.parse::<f32>().ok()? / 12700.0;
            h = x.attr("cy")?.parse::<f32>().ok()? / 12700.0;
        } else {
            rid = e.find("v:imagedata")?.attr("r:id")?;
            let st = e.find("v:shape")?.attr("style")?;
            let dim = |k: &str| {
                let v = st.split(';').find_map(|p| p.trim().strip_prefix(k)?.strip_prefix(':'))?.trim().to_string();
                let (n, u) = v.split_at(v.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(v.len()));
                n.parse::<f32>().ok().map(|n| if u == "in" { n * 72.0 } else if u == "px" { n * 0.75 } else { n })
            };
            w = dim("width")?;
            h = dim("height")?;
        }
        let path = self.rels.get(rid)?.1.clone();
        let bytes = self.parts.get(&path)?.clone();
        if !(w.is_finite() && h.is_finite()) || w <= 0.0 || h <= 0.0 {
            (w, h) = (72.0, 72.0);
        }
        let ok = bytes.starts_with(b"\x89PNG") || bytes.starts_with(b"\xff\xd8") || bytes.starts_with(b"GIF8") || bytes.starts_with(b"BM");
        if !ok {
            return Some(Obj { w, h, ..Obj::raw("รูปภาพ (แสดงไม่ได้)", String::new()) });
        }
        let media = self.media.iter().position(|m| m.name == path).unwrap_or_else(|| {
            self.media.push(Media { name: path, bytes });
            self.media.len() - 1
        });
        let rot = e.find("a:xfrm").and_then(|x| x.attr("rot")).and_then(|r| r.parse::<f32>().ok()).unwrap_or(0.0) / 60000.0;
        Some(Obj { kind: ObjKind::Image { media }, xml: e.xml(), w, h, rot, pos: e.find("wp:anchor").map(|a| Rc::new(read_anchor(a))) })
    }

    /// One drawn shape or text box. None for groups and outlines this program does not know.
    fn shape(&mut self, e: &El) -> Option<Obj> {
        let sp = e.find("wps:wsp")?;
        if e.find("wpg:wgp").is_some() || e.find("wpc:wpc").is_some() {
            return None;
        }
        let ext = e.find("wp:extent")?;
        let (w, h) = (emu(ext.attr("cx"))?, emu(ext.attr("cy"))?);
        let pr = sp.child("wps:spPr")?;
        let geo = pr.child("a:prstGeom")?.attr("prst")?.to_string();
        let style = |n: &str| sp.child("wps:style").and_then(|s| s.child(n)).filter(|r| r.attr("idx") != Some("0")).and_then(|r| dml_color(r, self.colors));
        let fill = match pr.child("a:solidFill") {
            Some(f) => dml_color(f, self.colors),
            None if pr.els().any(|e| matches!(e.name.as_str(), "a:noFill" | "a:gradFill" | "a:blipFill" | "a:pattFill")) => pr.child("a:gradFill").and_then(|g| g.find("a:gs")).and_then(|g| dml_color(g, self.colors)),
            None => style("a:fillRef"),
        };
        let ln = pr.child("a:ln");
        let end = |n: &str| ln.and_then(|l| l.child(n)).and_then(|e| e.attr("type")).is_some_and(|t| t != "none");
        let color = match ln.and_then(|l| l.child("a:solidFill")) {
            Some(f) => dml_color(f, self.colors),
            None if ln.is_some_and(|l| l.child("a:noFill").is_some()) => None,
            None => style("a:lnRef"),
        };
        let dash = ln.and_then(|l| l.child("a:prstDash")).and_then(|d| d.attr("val")).map_or(0, |v| match v {
            "solid" => 0,
            "dot" | "sysDot" => 1,
            _ => 2,
        });
        let line = color.map(|c| (c, emu(ln.and_then(|l| l.attr("w"))).unwrap_or(0.75).max(0.25), dash, end("a:headEnd"), end("a:tailEnd")));
        let mut paras = vec![];
        if let Some(t) = sp.child("wps:txbx").and_then(|t| t.child("w:txbxContent")) {
            for b in self.blocks(t) {
                let Block::P(p) = b else { return None };
                paras.push(p);
            }
        }
        let body = sp.child("wps:bodyPr");
        let ins = |k: &str, d: f32| emu(body.and_then(|b| b.attr(k))).unwrap_or(d);
        let x = pr.child("a:xfrm");
        let flag = |k: &str| x.and_then(|x| x.attr(k)) == Some("1");
        let s = Shape {
            geo,
            flip: (flag("flipH"), flag("flipV")),
            fill,
            line,
            paras,
            inset: [ins("lIns", 7.2), ins("tIns", 3.6), ins("rIns", 7.2), ins("bIns", 3.6)],
            valign: match body.and_then(|b| b.attr("anchor")) {
                Some("ctr") => 1,
                Some("b") => 2,
                _ => 0,
            },
            ink: style("a:fontRef"),
        };
        let rot = x.and_then(|x| x.attr("rot")).and_then(|r| r.parse::<f32>().ok()).unwrap_or(0.0) / 60000.0;
        Some(Obj { kind: ObjKind::Shape(Rc::new(s)), xml: e.xml(), w, h, rot, pos: e.find("wp:anchor").map(|a| Rc::new(read_anchor(a))) })
    }

    fn raw(label: &str, xml: String) -> Run {
        Run { text: "\u{fffc}".into(), obj: Some(Rc::new(Obj::raw(label, xml))), ..Default::default() }
    }

    fn run(&mut self, e: &El, wrap: &[S], out: &mut Vec<Run>) {
        let rp = e.child("w:rPr");
        let pr = rp.map(read_rpr).unwrap_or_default();
        let solo = |c: &El| {
            let mut s = format!("{}{}", e.open_tag(), rp.map(|r| r.xml()).unwrap_or_default());
            c.write(&mut s);
            s + "</w:r>"
        };
        let mut text = String::new();
        let flush = |text: &mut String, out: &mut Vec<Run>| {
            if !text.is_empty() {
                out.push(Run { text: std::mem::take(text), pr: pr.clone(), obj: None, wrap: wrap.to_vec() });
            }
        };
        for c in e.els() {
            let skip_result = self.live_fields && self.fields.iter().any(|f| f.0 && f.1);
            match c.name.as_str() {
                "w:rPr" | "w:lastRenderedPageBreak" => {}
                "w:t" if skip_result => {}
                "w:t" | "w:delText" => text.extend(c.text().chars().filter(|c| *c >= ' ' && *c != '\u{fffc}')),
                "w:tab" | "w:ptab" => text.push('\t'),
                "w:cr" => text.push('\n'),
                "w:br" if c.attr("w:type") == Some("page") => text.push('\u{c}'),
                "w:br" if c.attr("w:type") == Some("column") => text.push('\u{b}'),
                "w:br" if c.attr("w:type").is_none() => text.push('\n'),
                "w:noBreakHyphen" => text.push('\u{2011}'),
                "w:softHyphen" => text.push('\u{ad}'),
                name => {
                    flush(&mut text, out);
                    if name == "w:fldChar" {
                        match c.attr("w:fldCharType") {
                            Some("begin") => self.fields.push((false, false, false, false)),
                            Some("separate") => {
                                if let Some(f) = self.fields.last_mut() {
                                    f.1 = true
                                }
                            }
                            _ => {
                                if let Some(f) = self.fields.pop().filter(|f| f.0 && self.live_fields) {
                                    out.push(page_number(&pr, f.2, f.3));
                                }
                            }
                        }
                    }
                    if name == "w:instrText" && matches!(c.text().trim().split(' ').next(), Some("PAGE" | "NUMPAGES")) {
                        if let Some(f) = self.fields.last_mut() {
                            f.0 = true;
                            f.3 = c.text().contains("NUMPAGES");
                            f.2 = c.text().to_uppercase().contains("THAI");
                        }
                    }
                    let drawn = matches!(name, "w:drawing" | "w:pict" | "mc:AlternateContent" | "w:object");
                    let shape = if drawn { self.shape(c) } else { None };
                    let mut r = match name {
                        _ if drawn => match shape.or_else(|| self.image(c)) {
                            Some(o) if o.solid() => {
                                Run { text: "\u{fffc}".into(), pr: pr.clone(), obj: Some(Rc::new(o)), wrap: vec![] }
                            }
                            Some(mut o) => {
                                o.xml = solo(c);
                                Run { text: "\u{fffc}".into(), obj: Some(Rc::new(o)), ..Default::default() }
                            }
                            None => {
                                let t = c.find("w:txbxContent").map(|t| t.text()).unwrap_or_default();
                                let xml = solo(c);
                                let label = if xml.contains(WATERMARK) { String::new() } else if t.trim().is_empty() { "รูปวาด".to_string() } else { format!("กล่องข้อความ: {}", clip(&t, 24)) };
                                Self::raw(&label, xml)
                            }
                        },
                        "w:footnoteReference" | "w:endnoteReference" => {
                            let kind = ObjKind::Note { id: c.attr("w:id").and_then(|v| v.parse().ok()).unwrap_or(0), end: name == "w:endnoteReference" };
                            Run { text: "\u{fffc}".into(), pr: pr.clone(), obj: Some(Rc::new(Obj { kind, ..Obj::raw("", solo(c)) })), wrap: vec![] }
                        }
                        "w:footnoteRef" | "w:endnoteRef" => Run { text: "\u{fffc}".into(), pr: pr.clone(), obj: Some(Rc::new(Obj { kind: ObjKind::NoteMark, ..Obj::raw("", solo(c)) })), wrap: vec![] },
                        "w:sym" => Self::raw("□", solo(c)),
                        _ => Self::raw("", solo(c)),
                    };
                    r.wrap = wrap.to_vec();
                    out.push(r);
                }
            }
        }
        flush(&mut text, out);
    }

    fn inline(&mut self, e: &El, wrap: &[S], out: &mut Vec<Run>) {
        for c in e.els() {
            match c.name.as_str() {
                "w:pPr" | "w:proofErr" => {}
                "w:r" => self.run(c, wrap, out),
                "w:hyperlink" | "w:ins" | "w:del" | "w:moveTo" | "w:moveFrom" | "w:smartTag" => {
                    let mut w = wrap.to_vec();
                    w.push(c.open_tag().into());
                    self.inline(c, &w, out);
                }
                "w:fldSimple" if self.live_fields && c.attr("w:instr").is_some_and(|i| matches!(i.trim().split(' ').next(), Some("PAGE" | "NUMPAGES"))) => {
                    out.push(page_number(&c.find("w:rPr").map(read_rpr).unwrap_or_default(), c.attr("w:instr").is_some_and(|i| i.to_uppercase().contains("THAI")), c.attr("w:instr").is_some_and(|i| i.contains("NUMPAGES"))))
                }
                "m:oMath" | "m:oMathPara" if c.find("m:oMath").and_then(crate::art::math_src).is_some_and(|s| !s.is_empty()) => {
                    let src = c.find("m:oMath").and_then(crate::art::math_src).unwrap_or_default();
                    out.push(Run { text: "\u{fffc}".into(), pr: RPr::default(), obj: Some(Rc::new(Obj { kind: ObjKind::Math { src }, w: 10.0, h: 10.0, ..Obj::raw("", c.xml()) })), wrap: wrap.to_vec() });
                }
                n => {
                    let label = match n {
                        "w:sdt" | "m:oMath" | "m:oMathPara" | "w:fldSimple" => clip(&c.text(), 40),
                        _ => String::new(),
                    };
                    let mut r = Self::raw(&label, c.xml());
                    r.wrap = wrap.to_vec();
                    out.push(r);
                }
            }
        }
    }

    fn para(&mut self, e: &El) -> Para {
        let pr = e.child("w:pPr").map(read_ppr).unwrap_or_default();
        let mut runs = Vec::new();
        self.inline(e, &[], &mut runs);
        let mut p = Para::new(pr, runs);
        p.tidy();
        p
    }

    fn table(&mut self, e: &El) -> Table {
        let pr = e.child("w:tblPr");
        let mut cols: Vec<f32> =
            e.child("w:tblGrid").map(|g| g.els().filter(|c| c.name == "w:gridCol").map(|c| tw(c.attr("w:w")).unwrap_or(72.0)).collect()).unwrap_or_default();
        let mut rows = Vec::new();
        for r in e.els().filter(|r| r.name == "w:tr") {
            let mut cells = Vec::new();
            for c in r.els().filter(|c| c.name == "w:tc") {
                let tp = c.child("w:tcPr");
                let mut paras = Vec::new();
                for k in c.els() {
                    match k.name.as_str() {
                        "w:p" => paras.push(CellItem::P(Rc::new(self.para(k)))),
                        "w:tcPr" => {}
                        "w:tbl" => paras.push(CellItem::Raw(Rc::new((k.xml(), "ตารางซ้อนในช่อง".into())))),
                        _ => paras.push(CellItem::Raw(Rc::new((k.xml(), clip(&k.text(), 30))))),
                    }
                }
                if !matches!(paras.last(), Some(CellItem::P(_))) {
                    paras.push(CellItem::P(Rc::new(Para::new(PPr::default(), vec![]))));
                }
                cells.push(Cell {
                    paras,
                    span: tp.and_then(|t| t.val("w:gridSpan")).and_then(|v| v.parse().ok()).unwrap_or(1).clamp(1, 200),
                    vmerge: match tp.and_then(|t| t.child("w:vMerge")) {
                        None => 0,
                        Some(v) if v.attr("w:val") == Some("restart") => 1,
                        _ => 2,
                    },
                    fill: tp.and_then(|t| t.child("w:shd")).and_then(|s| s.attr("w:fill")).filter(|f| *f != "auto").map(Into::into),
                    pr_xml: tp
                        .map(|t| {
                            t.els()
                                .filter(|c| !matches!(c.name.as_str(), "w:gridSpan" | "w:vMerge" | "w:shd" | "w:tcW"))
                                .map(|c| (c.name.clone(), c.xml()))
                                .collect()
                        })
                        .unwrap_or_default(),
                    bd: ["w:top", "w:left", "w:bottom", "w:right"].map(|side| {
                        match tp.and_then(|t| t.child("w:tcBorders")).and_then(|b| b.child(side)).and_then(|b| b.attr("w:val")) {
                            None => 0,
                            Some("nil" | "none") => 1,
                            _ => 2,
                        }
                    }),
                });
            }
            let used: usize = cells.iter().map(|c| c.span).sum();
            while cols.len() < used {
                cols.push(72.0);
            }
            let tp = r.child("w:trPr");
            rows.push(Row {
                cells,
                pr_xml: tp.map(|t| t.xml()).unwrap_or_default(),
                min_h: tp.and_then(|t| t.child("w:trHeight")).and_then(|h| tw(h.attr("w:val"))).unwrap_or(0.0),
            });
        }
        rows.retain(|r| !r.cells.is_empty());
        let border = match pr.and_then(|p| p.child("w:tblBorders")) {
            Some(b) => read_border(Some(b)),
            None => {
                let mut id = pr.and_then(|p| p.val("w:tblStyle")).map(|s| s.to_string());
                let mut found = None;
                for _ in 0..10 {
                    let Some(s) = id.and_then(|i| self.styles.get(&i)) else { break };
                    if s.border.is_some() {
                        found = s.border.clone();
                        break;
                    }
                    id = s.based.clone();
                }
                found
            }
        };
        Table {
            ver: next_ver(),
            cols,
            rows,
            pr_xml: pr.map(|p| p.xml()).unwrap_or_default(),
            border,
            indent: pr.and_then(|p| p.child("w:tblInd")).and_then(|i| tw(i.attr("w:w"))).unwrap_or(0.0),
            center: pr.and_then(|p| p.val("w:jc")) == Some("center"),
        }
    }

    fn blocks(&mut self, e: &El) -> Vec<Block> {
        let mut out = Vec::new();
        for c in e.els() {
            match c.name.as_str() {
                "w:p" => out.push(Block::P(Rc::new(self.para(c)))),
                "w:tbl" => {
                    let t = self.table(c);
                    if t.rows.is_empty() {
                        out.push(Block::Raw(Rc::new((c.xml(), String::new(), vec![]))));
                    } else {
                        out.push(Block::T(Rc::new(t)));
                    }
                }
                "w:sectPr" => {}
                "w:sdt" => {
                    let inner = c.child("w:sdtContent").map(|s| self.blocks(s)).unwrap_or_default();
                    out.push(Block::Raw(Rc::new((c.xml(), "ส่วนอัตโนมัติ (แก้ใน Word)".into(), inner))));
                }
                _ => out.push(Block::Raw(Rc::new((c.xml(), String::new(), vec![])))),
            }
        }
        out
    }
}

/// A live page number; its field code is kept as the object's xml.
pub fn page_number(pr: &RPr, thai: bool, total: bool) -> Run {
    let xml = format!(" {}{} ", if total { "NUMPAGES" } else { "PAGE" }, if thai { " \\* THAIARABIC" } else { "" });
    Run {
        text: "\u{fffc}".into(),
        pr: pr.clone(),
        obj: Some(Rc::new(Obj { kind: ObjKind::PageNumber, ..Obj::raw("", xml) })),
        wrap: vec![],
    }
}

fn clip(s: &str, n: usize) -> String {
    let t = s.trim();
    if t.chars().count() > n {
        t.chars().take(n).collect::<String>() + "…"
    } else {
        t.to_string()
    }
}

fn main_part(parts: &Parts) -> String {
    rels(parts, "").values().find(|r| r.0 == "officeDocument").map(|r| r.1.clone()).unwrap_or_else(|| "word/document.xml".into())
}

fn read_styles(root: &El) -> (HashMap<String, Style>, Vec<String>, PPr, RPr) {
    let mut m = HashMap::new();
    let mut order = Vec::new();
    let d = root.child("w:docDefaults");
    let dp = d.and_then(|d| d.child("w:pPrDefault")).and_then(|p| p.child("w:pPr")).map(read_ppr).unwrap_or_default();
    let dr = d.and_then(|d| d.child("w:rPrDefault")).and_then(|p| p.child("w:rPr")).map(read_rpr).unwrap_or_default();
    for s in root.els().filter(|s| s.name == "w:style") {
        let Some(id) = s.attr("w:styleId") else { continue };
        let para = s.attr("w:type") == Some("paragraph");
        if para && s.child("w:semiHidden").is_none() {
            order.push(id.to_string());
        }
        m.insert(
            id.to_string(),
            Style {
                id: id.into(),
                name: s.val("w:name").unwrap_or(id).into(),
                based: s.val("w:basedOn").map(Into::into),
                ppr: s.child("w:pPr").map(read_ppr).unwrap_or_default(),
                rpr: s.child("w:rPr").map(read_rpr).unwrap_or_default(),
                para,
                border: read_border(s.child("w:tblPr").and_then(|t| t.child("w:tblBorders"))),
            },
        );
    }
    (m, order, dp, dr)
}

fn read_nums(root: &El) -> HashMap<i32, Vec<Level>> {
    let mut abs: HashMap<&str, Vec<Level>> = HashMap::new();
    for a in root.els().filter(|a| a.name == "w:abstractNum") {
        let lv = a
            .els()
            .filter(|l| l.name == "w:lvl")
            .map(|l| {
                let p = l.child("w:pPr").map(read_ppr).unwrap_or_default();
                Level {
                    fmt: l.val("w:numFmt").unwrap_or("decimal").into(),
                    text: l.val("w:lvlText").unwrap_or("").into(),
                    start: l.val("w:start").and_then(|v| v.parse().ok()).unwrap_or(1),
                    left: p.left,
                    first: p.first,
                }
            })
            .collect();
        abs.insert(a.attr("w:abstractNumId").unwrap_or(""), lv);
    }
    let mut out = HashMap::new();
    for n in root.els().filter(|n| n.name == "w:num") {
        let (Some(id), Some(a)) = (n.attr("w:numId").and_then(|v| v.parse().ok()), n.val("w:abstractNumId")) else { continue };
        let mut lv = abs.get(a).cloned().unwrap_or_default();
        for o in n.els().filter(|o| o.name == "w:lvlOverride") {
            let i: usize = o.attr("w:ilvl").and_then(|v| v.parse().ok()).unwrap_or(0);
            if let (Some(l), Some(s)) = (lv.get_mut(i), o.val("w:startOverride").and_then(|v| v.parse().ok())) {
                l.start = s;
            }
        }
        out.insert(id, lv);
    }
    out
}

/// Lists this program can add. Ids are far from the ones Word hands out.
pub const LISTS: [(i32, &str, &str); 16] = [
    (9001, "bullet", "•"), (9002, "decimal", "%1."), (9003, "thaiNumbers", "%1."), (9004, "thaiLetters", "%1."),
    // "+" = every level shows the numbers above it: 1.  1.1  1.1.1
    (9005, "decimal", "+"), (9006, "thaiNumbers", "+"), (9007, "decimal", "(%1)"), (9008, "thaiNumbers", "(%1)"),
    (9009, "lowerLetter", "%1)"), (9010, "upperRoman", "%1."), (9011, "bullet", "◦"), (9012, "bullet", "▪"),
    (9013, "bullet", "–"), (9014, "bullet", "✓"), (9015, "thaiNumbers", "ข้อ %1"), (9016, "decimal", "ข้อ %1"),
];

fn builtin_levels(id: i32) -> Vec<Level> {
    let (_, fmt, text) = LISTS.iter().find(|l| l.0 == id).unwrap();
    (0..9)
        .map(|i| Level {
            fmt: fmt.to_string(),
            text: if *fmt == "bullet" {
                if i == 0 { text.to_string() } else { ["•", "–", "▪"][i % 3].into() }
            } else if *text == "+" {
                (1..=i + 1).map(|n| format!("%{n}")).collect::<Vec<_>>().join(".") + if i == 0 { "." } else { "" }
            } else {
                text.replace("%1", &format!("%{}", i + 1))
            },
            start: 1,
            left: Some(if *text == "+" { 24.0 + 22.0 * i as f32 } else { 18.0 + 18.0 * (i as f32 + 1.0) }),
            first: Some(if *text == "+" { -(24.0 + 6.0 * i as f32) } else { -18.0 }),
        })
        .collect()
}

pub fn list_label(levels: &[Level], lv: usize, counters: &[i32]) -> String {
    let Some(l) = levels.get(lv) else { return String::new() };
    if l.fmt == "none" {
        return String::new();
    }
    if l.fmt == "bullet" {
        // Word stores bullets as private-use codes of the Symbol and Wingdings fonts.
        return l.text.chars().map(|c| match c {
            '\u{f0b7}' => '•',
            '\u{f0a7}' => '▪',
            '\u{f0d8}' | '\u{f0fc}' => '–',
            'o' => '◦',
            c if ('\u{e000}'..='\u{f8ff}').contains(&c) => '•',
            c => c,
        }).collect();
    }
    let mut s = l.text.clone();
    for i in 0..=lv {
        let f = levels.get(i).map_or("decimal", |l| l.fmt.as_str());
        s = s.replace(&format!("%{}", i + 1), &number(*counters.get(i).unwrap_or(&1), f));
    }
    s
}

pub fn number(n: i32, fmt: &str) -> String {
    let alpha = |base: &[char]| {
        let n = (n - 1).max(0) as usize;
        base[n % base.len()].to_string().repeat(n / base.len() + 1)
    };
    match fmt {
        "thaiNumbers" => crate::thai::to_thai_digits(&n.to_string()),
        "thaiLetters" => alpha(&"กขคงจฉชซฌญฎฏฐฑฒณดตถทธนบปผฝพฟภมยรลวศษสหฬอฮ".chars().collect::<Vec<_>>()),
        "lowerLetter" => alpha(&('a'..='z').collect::<Vec<_>>()),
        "upperLetter" => alpha(&('A'..='Z').collect::<Vec<_>>()),
        "decimalZero" => format!("{n:02}"),
        "lowerRoman" | "upperRoman" => {
            let mut s = String::new();
            let mut n = n.clamp(0, 4999);
            for (v, r) in [(1000, "m"), (900, "cm"), (500, "d"), (400, "cd"), (100, "c"), (90, "xc"), (50, "l"), (40, "xl"), (10, "x"), (9, "ix"), (5, "v"), (4, "iv"), (1, "i")] {
                while n >= v {
                    s += r;
                    n -= v;
                }
            }
            if fmt == "upperRoman" { s.to_uppercase() } else { s }
        }
        _ => n.to_string(),
    }
}

fn read_edge(e: Option<&El>) -> Option<Edge> {
    let e = e?;
    let v = e.attr("w:val")?;
    if matches!(v, "nil" | "none") {
        return None;
    }
    Some(Edge {
        w: (e.attr("w:sz").and_then(|v| v.parse::<f32>().ok()).unwrap_or(4.0) / 8.0).max(0.25),
        color: e.attr("w:color").filter(|c| *c != "auto").unwrap_or("000000").into(),
        space: e.attr("w:space").and_then(|v| v.parse().ok()).unwrap_or(0.0),
        kind: match v {
            "double" => 1,
            "dotted" => 2,
            v if v.contains("ash") => 3,
            _ => 0,
        },
    })
}

/// top, left, bottom, right, between
pub fn edges(xml: &str) -> [Option<Edge>; 5] {
    let e = xml::parse(xml.as_bytes()).unwrap_or_default();
    ["w:top", "w:left", "w:bottom", "w:right", "w:between"].map(|n| read_edge(e.child(n)))
}

pub fn read_sect(s: &El) -> PageSetup {
    let mut p = PageSetup::default();
    if let Some(z) = s.child("w:pgSz") {
        p.w = tw(z.attr("w:w")).unwrap_or(p.w).clamp(72.0, 4000.0);
        p.h = tw(z.attr("w:h")).unwrap_or(p.h).clamp(72.0, 4000.0);
    }
    if let Some(m) = s.child("w:pgMar") {
        let g = |k: &str, d: f32| tw(m.attr(k)).map_or(d, |v| v.abs());
        p.top = g("w:top", p.top);
        p.bottom = g("w:bottom", p.bottom);
        p.left = g("w:left", p.left);
        p.right = g("w:right", p.right);
        p.header = g("w:header", p.header);
        p.footer = g("w:footer", p.footer);
    }
    p.start = s.val("w:type").unwrap_or("nextPage").into();
    if let Some(l) = s.child("w:lnNumType") {
        let n = |k: &str, d: i32| l.attr(k).and_then(|v| v.parse().ok()).unwrap_or(d);
        let how = match l.attr("w:restart") {
            Some("newSection") => 1,
            Some("continuous") => 2,
            _ => 0,
        };
        p.lines = l.attr("w:countBy").is_some().then(|| (n("w:countBy", 1).max(1), n("w:start", 0) + 1, how));
    }
    if let Some(b) = s.child("w:pgBorders") {
        let [t, l, m, r, _] = edges(&b.xml());
        p.border = [&t, &l, &m, &r].iter().any(|e| e.is_some()).then_some(([t, l, m, r], b.attr("w:offsetFrom") != Some("page"), b.attr("w:display") == Some("notFirstPage")));
    }
    if let Some(n) = s.child("w:pgNumType") {
        p.num_start = n.attr("w:start").and_then(|v| v.parse().ok());
        p.num_fmt = n.attr("w:fmt").map(Into::into);
    }
    if p.w - p.left - p.right < 36.0 {
        p.left = 18.0;
        p.right = 18.0;
    }
    if p.h - p.top - p.bottom < 72.0 {
        p.top = 18.0;
        p.bottom = 18.0;
    }
    if let Some(c) = s.child("w:cols") {
        p.col_line = c.attr("w:sep").is_some_and(|v| v != "0" && v != "false");
        let own: Vec<(f32, f32)> = c.els().filter(|e| e.name == "w:col").map(|e| (tw(e.attr("w:w")).unwrap_or(72.0), tw(e.attr("w:space")).unwrap_or(0.0))).collect();
        let n = c.attr("w:num").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).clamp(1, 12);
        let gap = tw(c.attr("w:space")).unwrap_or(36.0);
        let w = (p.room() - gap * (n - 1) as f32) / n as f32;
        if own.len() > 1 && c.attr("w:equalWidth") != Some("1") {
            p.cols = own;
        } else if n > 1 && w > 14.0 {
            p.cols = vec![(w, gap); n];
        }
    }
    p
}

/// Section properties for a page setup.
pub fn sect_xml(p: &PageSetup) -> El {
    let mut s = El { name: "w:sectPr".into(), ..Default::default() };
    set_page(&mut s, p);
    s
}

pub fn elem(name: &str, attrs: &[(&str, String)]) -> El {
    El { name: name.into(), attrs: attrs.iter().map(|a| (a.0.into(), a.1.clone())).collect(), kids: vec![] }
}

/// Write page size, margins and columns into a section.
pub fn set_page(s: &mut El, p: &PageSetup) {
    let n = |v: f32| t20(v).to_string();
    let mut sz = elem("w:pgSz", &[("w:w", n(p.w)), ("w:h", n(p.h))]);
    if p.w > p.h {
        sz.set("w:orient", "landscape");
    }
    set_child(s, sz);
    let gutter = s.child("w:pgMar").and_then(|m| m.attr("w:gutter")).unwrap_or("0").to_string();
    set_child(s, elem("w:pgMar", &[("w:top", n(p.top)), ("w:right", n(p.right)), ("w:bottom", n(p.bottom)), ("w:left", n(p.left)), ("w:header", n(p.header)), ("w:footer", n(p.footer)), ("w:gutter", gutter)]));
}

pub fn open(bytes: &[u8]) -> Result<Doc, String> {
    let parts = unzip(bytes)?;
    let main = main_part(&parts);
    let root = xml::parse(parts.get(&main).ok_or("ไม่พบเนื้อหาเอกสาร Word ในไฟล์นี้")?)?;
    let body = root.child("w:body").ok_or("รูปแบบเอกสารนี้ยังไม่รองรับ")?;
    let main_rels = rels(&parts, &main);
    let part = |kind: &str| main_rels.values().find(|r| r.0 == kind).and_then(|r| parts.get(&r.1)).and_then(|b| xml::parse(b).ok());
    let (mut styles, style_order, def_ppr, mut def_rpr) = part("styles").map(|r| read_styles(&r)).unwrap_or_default();
    let mut nums = part("numbering").map(|r| read_nums(&r)).unwrap_or_default();
    for l in LISTS {
        nums.entry(l.0).or_insert_with(|| builtin_levels(l.0));
    }

    // Theme fonts ("+minorHAnsi") are looked up once and used for display only.
    let mut theme = HashMap::new();
    if let Some(t) = part("theme") {
        for (tag, pre) in [("a:majorFont", "major"), ("a:minorFont", "minor")] {
            if let Some(f) = t.find(tag) {
                let get = |e: &str| f.child(e).and_then(|l| l.attr("typeface")).filter(|s| !s.is_empty()).map(|s| s.to_string());
                let thai = f.els().find(|e| e.attr("script") == Some("Thai")).and_then(|e| e.attr("typeface")).map(|s| s.to_string());
                for (suffix, v) in [("HAnsi", get("a:latin")), ("Ascii", get("a:latin")), ("Bidi", get("a:cs").or(thai))] {
                    if let Some(v) = v {
                        theme.insert(format!("+{pre}{suffix}"), v);
                    }
                }
            }
        }
    }
    let fix = |r: &mut RPr| {
        for f in [&mut r.font, &mut r.font_cs] {
            if let Some(n) = f.as_ref().filter(|n| n.starts_with('+')) {
                *f = theme.get(n.as_ref()).map(|v| v.as_str().into());
            }
        }
    };
    fix(&mut def_rpr);
    styles.values_mut().for_each(|s| fix(&mut s.rpr));

    let colors: HashMap<String, String> = part("theme")
        .and_then(|t| t.find("a:clrScheme").map(|c| c.els().filter_map(|e| Some((e.name.trim_start_matches("a:").to_string(), e.els().next()?)).and_then(|(n, c)| Some((n, c.attr("lastClr").or(c.attr("val"))?.to_string())))).collect()))
        .unwrap_or_default();
    let mut cx = Ctx { parts: &parts, rels: main_rels.clone(), media: vec![], styles: &styles, live_fields: false, fields: vec![], colors: &colors };
    let mut blocks = cx.blocks(body);
    if !matches!(blocks.last(), Some(Block::P(_))) {
        blocks.push(Block::P(Rc::new(Para::new(PPr::default(), vec![]))));
    }
    let sect = body.els().filter(|e| e.name == "w:sectPr").last().cloned();
    let page = sect.as_ref().map(read_sect).unwrap_or_default();
    let mut notes = vec![];
    for (kind, end) in [("footnotes", false), ("endnotes", true)] {
        let Some((_, path)) = main_rels.values().find(|r| r.0 == kind) else { continue };
        let Some(root) = parts.get(path).and_then(|b| xml::parse(b).ok()) else { continue };
        cx.rels = rels(&parts, path);
        for n in root.els().filter(|n| n.attr("w:type").is_none_or(|t| t == "normal")) {
            let Some(id) = n.attr("w:id").and_then(|v| v.parse().ok()) else { continue };
            notes.push(Note { id, end, blocks: cx.blocks(n), new: false });
        }
    }
    let comments = part("comments").map(|r| r.els().filter(|c| c.name == "w:comment").filter_map(|c| {
        let text = c.els().filter(|p| p.name == "w:p").map(|p| p.text()).collect::<Vec<_>>().join("\n");
        Some(Comment { id: c.attr("w:id")?.parse().ok()?, author: c.attr("w:author").unwrap_or("").into(), date: c.attr("w:date").unwrap_or("").into(), text, xml: Some(c.xml()) })
    }).collect()).unwrap_or_default();
    let track = part("settings").and_then(|s| s.child("w:trackRevisions").map(on)).unwrap_or(false);
    let title_pg = sect.as_ref().and_then(|s| s.child("w:titlePg")).is_some_and(on);
    let mut hf = |tag: &str| -> Vec<Block> {
        let id = sect.as_ref().and_then(|s| s.els().find(|e| e.name == tag && e.attr("w:type") == Some("default"))).and_then(|e| e.attr("r:id"));
        let Some((_, path)) = id.and_then(|i| main_rels.get(i)) else { return vec![] };
        let Some(root) = parts.get(path).and_then(|b| xml::parse(b).ok()) else { return vec![] };
        cx.rels = rels(&parts, path);
        cx.live_fields = true;
        cx.fields.clear();
        cx.blocks(&root)
    };
    let header = hf("w:headerReference");
    let footer = hf("w:footerReference");
    let media = std::mem::take(&mut cx.media);
    let mut doc = Doc {
        blocks,
        page,
        header,
        footer,
        style_order: Rc::new(style_order),
        def_ppr,
        def_rpr,
        nums: Rc::new(nums),
        media: Rc::new(media),
        hf_new: false,
        title_pg,
        links: Default::default(),
        notes: Rc::new(notes),
        comments: Rc::new(comments),
        back: root.child("w:background").and_then(|b| b.attr("w:color")).filter(|c| c.len() == 6).map(Into::into),
        track,
        track_was: track,
        sect: Rc::new(sect.unwrap_or_else(|| sect_xml(&PageSetup::default()))),
        root_attrs: Rc::new(root.attrs.clone()),
        styles: Rc::new(styles),
        parts: Rc::new(parts),
        ..Default::default()
    };
    doc.theme_runs(&theme);
    Ok(doc)
}

impl Doc {
    /// Swap theme font names in direct formatting for real ones, only where a run uses them.
    fn theme_runs(&mut self, theme: &HashMap<String, String>) {
        let fix_p = |p: &mut Rc<Para>| {
            let uses = |r: &RPr| [&r.font, &r.font_cs].iter().any(|f| f.as_ref().is_some_and(|f| f.starts_with('+')));
            if p.runs.iter().any(|r| uses(&r.pr)) {
                for r in &mut Rc::make_mut(p).runs {
                    for f in [&mut r.pr.font, &mut r.pr.font_cs] {
                        if let Some(n) = f.as_ref().filter(|n| n.starts_with('+')) {
                            *f = theme.get(n.as_ref()).map(|v| v.as_str().into());
                        }
                    }
                }
            }
        };
        let notes = Rc::make_mut(&mut self.notes).iter_mut().flat_map(|n| &mut n.blocks);
        for b in self.blocks.iter_mut().chain(&mut self.header).chain(&mut self.footer).chain(notes) {
            match b {
                Block::P(p) => fix_p(p),
                Block::T(t) => {
                    for c in Rc::make_mut(t).rows.iter_mut().flat_map(|r| &mut r.cells) {
                        for i in &mut c.paras {
                            if let CellItem::P(p) = i {
                                fix_p(p)
                            }
                        }
                    }
                }
                Block::Raw(_) => {}
            }
        }
    }
}

const RORDER: &str = "ins del moveFrom moveTo rStyle rFonts b bCs i iCs caps smallCaps strike dstrike outline shadow emboss imprint noProof snapToGrid vanish webHidden color spacing w kern position sz szCs highlight u effect bdr shd fitText vertAlign rtl cs em lang eastAsianLayout specVanish oMath rPrChange";
const PORDER: &str = "pStyle keepNext keepLines pageBreakBefore framePr widowControl numPr suppressLineNumbers pBdr shd tabs suppressAutoHyphens kinsoku wordWrap overflowPunct topLinePunct autoSpaceDE autoSpaceDN bidi adjustRightInd snapToGrid spacing ind contextualSpacing mirrorIndents suppressOverlap jc textDirection textAlignment textboxTightWrap outlineLvl divId cnfStyle rPr sectPr pPrChange";
const TBLORDER: &str = "tblStyle tblpPr tblOverlap bidiVisual tblStyleRowBandSize tblStyleColBandSize tblW jc tblCellSpacing tblInd tblBorders shd tblLayout tblCellMar tblLook tblCaption tblDescription";
const SECTORDER: &str = "headerReference footerReference footnotePr endnotePr type pgSz pgMar paperSrc pgBorders lnNumType pgNumType cols formProt vAlign noEndnote titlePg textDirection bidi rtlGutter docGrid printerSettings sectPrChange";
const SETORDER: &str = "writeProtection view zoom removePersonalInformation removeDateAndTime doNotDisplayPageBoundaries displayBackgroundShape printPostScriptOverText printFractionalCharacterWidth printFormsData embedTrueTypeFonts embedSystemFonts saveSubsetFonts saveFormsData mirrorMargins alignBordersAndEdges bordersDoNotSurroundHeader bordersDoNotSurroundFooter gutterAtTop hideSpellingErrors hideGrammaticalErrors activeWritingStyle proofState formsDesign attachedTemplate linkStyles stylePaneFormatFilter stylePaneSortMethod documentType mailMerge revisionView trackRevisions";
const TCORDER: &str = "cnfStyle tcW gridSpan hMerge vMerge tcBorders shd noWrap tcMar textDirection tcFitText vAlign hideMark";

/// Word is strict about element order inside property blocks.
/// Deleting text can leave half of a comment's or a bookmark's marks behind. Only whole ones are written.
fn tidy_marks(body: String, known: &[Comment]) -> String {
    const KINDS: [&str; 5] = ["<w:commentRangeStart", "<w:commentRangeEnd", "<w:commentReference", "<w:bookmarkStart", "<w:bookmarkEnd"];
    struct M {
        at: usize,
        end: usize,
        id: String,
        kind: usize,
    }
    let mut all: Vec<M> = vec![];
    let mut from = 0;
    while let Some(at) = body[from..].find("<w:").map(|i| i + from) {
        from = at + 3;
        let Some(kind) = KINDS.iter().position(|k| body[at..].starts_with(k)) else { continue };
        let Some(end) = body[at..].find('>').map(|i| at + i + 1) else { break };
        from = end;
        if let Some(id) = body[at..end].split("w:id=\"").nth(1).and_then(|s| s.split('"').next()) {
            all.push(M { at, end, id: id.into(), kind });
        }
    }
    let mut place: HashMap<(usize, &str), Vec<usize>> = HashMap::new();
    for m in &all {
        place.entry((m.kind, &m.id)).or_default().push(m.at);
    }
    let has = |kind: usize, id: &str, f: &dyn Fn(usize) -> bool| place.get(&(kind, id)).is_some_and(|v| v.iter().any(|p| f(*p)));
    let (mut out, mut at) = (String::with_capacity(body.len()), 0);
    for m in &all {
        let known = m.kind > 2 || known.iter().any(|c| m.id.parse() == Ok(c.id));
        let keep = known
            && match m.kind {
                0 => has(1, &m.id, &|p| p > m.at) && has(2, &m.id, &|_| true),
                1 => has(0, &m.id, &|p| p < m.at) && has(2, &m.id, &|_| true),
                4 => {
                    let open = place.get(&(3, &m.id)).and_then(|v| v.iter().rfind(|p| **p < m.at)).copied();
                    open.is_some_and(|o| !has(4, &m.id, &|p| p > o && p < m.at))
                }
                _ => true,
            };
        out += &body[at..m.at];
        if keep {
            out += &body[m.at..m.end];
        }
        if m.kind == 3 && !has(4, &m.id, &|p| p > m.at) {
            // The end was deleted with the text around it: the place itself is still marked.
            out += &format!("<w:bookmarkEnd w:id=\"{}\"/>", m.id);
        }
        at = m.end;
    }
    out + &body[at..]
}

fn ordered(mut v: Vec<(String, String)>, order: &str) -> String {
    let rank = |n: &str| {
        let n = n.strip_prefix("w:").unwrap_or(n);
        order.split(' ').position(|o| o == n).unwrap_or(usize::MAX)
    };
    v.sort_by_key(|e| rank(&e.0));
    v.into_iter().map(|e| e.1).collect()
}

/// Replace one property in a table's `w:tblPr`.
pub fn set_tbl_prop(pr_xml: &str, name: &str, new: &str) -> String {
    let old = xml::parse(pr_xml.as_bytes()).unwrap_or_default();
    let mut v: Vec<(String, String)> = old.els().filter(|e| e.name != name).map(|e| (e.name.clone(), e.xml())).collect();
    v.push((name.into(), new.into()));
    format!("<w:tblPr>{}</w:tblPr>", ordered(v, TBLORDER))
}

/// Address a `w:hyperlink` tag leads to; "#name" is a place in the document.
pub fn link_target(d: &Doc, tag: &str) -> String {
    let e = xml::parse(format!("{}/>", tag.trim_end_matches('>')).as_bytes()).unwrap_or_default();
    let place = e.attr("w:anchor").map(|a| format!("#{a}")).unwrap_or_default();
    let Some(id) = e.attr("r:id") else { return place };
    if let Some(i) = id.strip_prefix("@KL").and_then(|s| s.strip_suffix('@')).and_then(|s| s.parse::<usize>().ok()) {
        return d.links.get(i).cloned().unwrap_or_default();
    }
    rels(&d.parts, &main_part(&d.parts)).get(id).map(|r| r.1.clone()).unwrap_or(place)
}

pub fn write_rpr(r: &RPr) -> String {
    let mut v = r.extra.as_ref().clone();
    let mut add = |n: &str, attrs: String| v.push((format!("w:{n}"), format!("<w:{n}{attrs}/>")));
    let val = |s: &str| format!(" w:val=\"{}\"", esc(s));
    if let Some(s) = &r.style {
        add("rStyle", val(s));
    }
    if r.font.is_some() || r.font_cs.is_some() {
        let mut a = String::new();
        if let Some(f) = &r.font {
            a += &format!(" w:ascii=\"{0}\" w:hAnsi=\"{0}\"", esc(f));
        }
        if let Some(f) = &r.font_cs {
            a += &format!(" w:cs=\"{}\"", esc(f));
        }
        add("rFonts", a);
    }
    for (n, b) in [("b", r.b), ("bCs", r.b_cs), ("i", r.i), ("iCs", r.i_cs), ("strike", r.strike), ("dstrike", r.dstrike), ("vanish", r.hidden)] {
        if let Some(b) = b {
            add(n, if b { String::new() } else { val("0") });
        }
    }
    if let Some(c) = &r.color {
        add("color", val(c));
    }
    if let Some(s) = r.size {
        add("sz", val(&format!("{}", (s * 2.0).round() as i32)));
    }
    if let Some(s) = r.size_cs {
        add("szCs", val(&format!("{}", (s * 2.0).round() as i32)));
    }
    if let Some(h) = &r.hl {
        match HL.iter().find(|x| x.1 == h.as_ref()) {
            Some(n) => add("highlight", val(n.0)),
            None if h.as_ref() == "none" => add("highlight", val("none")),
            None => add("shd", format!(" w:val=\"clear\" w:color=\"auto\" w:fill=\"{}\"", esc(h))),
        }
    }
    if let Some(u) = r.u {
        let color = r.uc.as_ref().filter(|_| u).map(|c| format!(" w:color=\"{}\"", esc(c))).unwrap_or_default();
        add("u", val(if u { r.ul.as_deref().unwrap_or("single") } else { "none" }) + &color);
    }
    match r.caps {
        Some(1) => add("caps", String::new()),
        Some(2) => add("smallCaps", String::new()),
        Some(_) => {
            add("caps", val("0"));
            add("smallCaps", val("0"));
        }
        None => {}
    }
    if let Some(s) = r.sp {
        add("spacing", val(&t20(s).to_string()));
    }
    if let Some(a) = r.va {
        add("vertAlign", val(["subscript", "baseline", "superscript"][(a + 1) as usize]));
    }
    if v.is_empty() {
        return String::new();
    }
    format!("<w:rPr>{}</w:rPr>", ordered(v, RORDER))
}

fn t20(v: f32) -> i32 {
    (v * 20.0).round() as i32
}

pub fn write_ppr(p: &PPr) -> String {
    let mut v = p.extra.as_ref().clone();
    let mut add = |n: &str, x: String| v.push((format!("w:{n}"), x));
    if let Some(s) = &p.shd {
        add("shd", s.to_string());
    }
    if let Some(s) = &p.bdr {
        add("pBdr", s.to_string());
    }
    if let Some(s) = &p.style {
        add("pStyle", format!("<w:pStyle w:val=\"{}\"/>", esc(s)));
    }
    if let Some(b) = p.page_break {
        add("pageBreakBefore", format!("<w:pageBreakBefore w:val=\"{}\"/>", b as u8));
    }
    if let Some(b) = p.contextual {
        add("contextualSpacing", format!("<w:contextualSpacing w:val=\"{}\"/>", b as u8));
    }
    if let Some((id, lv)) = p.num {
        add("numPr", format!("<w:numPr><w:ilvl w:val=\"{lv}\"/><w:numId w:val=\"{id}\"/></w:numPr>"));
    }
    if p.before.is_some() || p.after.is_some() || p.line.is_some() {
        let mut a = String::new();
        if let Some(b) = p.before {
            a += &format!(" w:before=\"{}\"", t20(b));
        }
        if let Some(b) = p.after {
            a += &format!(" w:after=\"{}\"", t20(b));
        }
        if let Some((l, r)) = p.line {
            let (n, rule) = match r {
                0 => ((l * 240.0).round() as i32, "auto"),
                1 => (t20(l), "exact"),
                _ => (t20(l), "atLeast"),
            };
            a += &format!(" w:line=\"{n}\" w:lineRule=\"{rule}\"");
        }
        add("spacing", format!("<w:spacing{a}/>"));
    }
    if p.left.is_some() || p.right.is_some() || p.first.is_some() {
        let mut a = String::new();
        if let Some(l) = p.left {
            a += &format!(" w:left=\"{}\"", t20(l));
        }
        if let Some(l) = p.right {
            a += &format!(" w:right=\"{}\"", t20(l));
        }
        if let Some(f) = p.first {
            a += &if f < 0.0 { format!(" w:hanging=\"{}\"", t20(-f)) } else { format!(" w:firstLine=\"{}\"", t20(f)) };
        }
        add("ind", format!("<w:ind{a}/>"));
    }
    if let Some(a) = p.align {
        let s = match a {
            Al::Left => "left",
            Al::Center => "center",
            Al::Right => "right",
            Al::Justify => "both",
            Al::Thai => "thaiDistribute",
        };
        add("jc", format!("<w:jc w:val=\"{s}\"/>"));
    }
    let m = write_rpr(&p.mark);
    if !m.is_empty() {
        add("rPr", m);
    }
    if v.is_empty() {
        return String::new();
    }
    format!("<w:pPr>{}</w:pPr>", ordered(v, PORDER))
}

fn close_tag(open: &str) -> String {
    let n = open.trim_start_matches('<').split([' ', '>']).next().unwrap_or("");
    format!("</{n}>")
}

fn write_para(p: &Para, o: &mut String) {
    *o += "<w:p>";
    *o += &write_ppr(&p.pr);
    let mut open: Vec<S> = vec![];
    for r in &p.runs {
        let same = open.iter().zip(&r.wrap).take_while(|(a, b)| a == b).count();
        while open.len() > same {
            *o += &close_tag(&open.pop().unwrap());
        }
        for w in &r.wrap[same..] {
            *o += w;
            open.push(w.clone());
        }
        if let Some(ob) = &r.obj {
            match ob.kind {
                ObjKind::Image { .. } | ObjKind::Shape(_) => *o += &format!("<w:r>{}{}</w:r>", write_rpr(&r.pr), ob.xml),
                ObjKind::Raw { .. } | ObjKind::Math { .. } | ObjKind::Note { .. } | ObjKind::NoteMark => *o += &ob.xml,
                ObjKind::PageNumber => {
                    let rp = write_rpr(&r.pr);
                    let part = |x: &str| format!("<w:r>{rp}{x}</w:r>");
                    *o += &[part("<w:fldChar w:fldCharType=\"begin\"/>"), part(&format!("<w:instrText xml:space=\"preserve\">{}</w:instrText>", esc(&ob.xml))), part("<w:fldChar w:fldCharType=\"separate\"/>"), part("<w:t>1</w:t>"), part("<w:fldChar w:fldCharType=\"end\"/>")].concat();
                }
            }
            continue;
        }
        *o += "<w:r>";
        *o += &write_rpr(&r.pr);
        let mut t = String::new();
        let tag = if r.wrap.iter().any(|w| w.starts_with("<w:del ")) { "delText" } else { "t" };
        let flush = |t: &mut String, o: &mut String| {
            if !t.is_empty() {
                *o += &format!("<w:{tag} xml:space=\"preserve\">{}</w:{tag}>", esc(t));
                t.clear();
            }
        };
        for c in r.text.chars() {
            let tag = match c {
                '\t' => "<w:tab/>",
                '\n' => "<w:br/>",
                '\u{c}' => "<w:br w:type=\"page\"/>",
                '\u{b}' => "<w:br w:type=\"column\"/>",
                '\u{2011}' => "<w:noBreakHyphen/>",
                '\u{ad}' => "<w:softHyphen/>",
                c => {
                    t.push(c);
                    continue;
                }
            };
            flush(&mut t, o);
            *o += tag;
        }
        flush(&mut t, o);
        *o += "</w:r>";
    }
    while let Some(w) = open.pop() {
        *o += &close_tag(&w);
    }
    *o += "</w:p>";
}

pub fn para_xml(p: &Para) -> String {
    let mut o = String::new();
    write_para(p, &mut o);
    o
}

fn write_table(t: &Table, o: &mut String) {
    *o += "<w:tbl>";
    *o += &t.pr_xml;
    *o += "<w:tblGrid>";
    for c in &t.cols {
        *o += &format!("<w:gridCol w:w=\"{}\"/>", t20(*c));
    }
    *o += "</w:tblGrid>";
    for r in &t.rows {
        *o += "<w:tr>";
        *o += &r.pr_xml;
        let mut col = 0;
        for c in &r.cells {
            let w: f32 = t.cols.iter().skip(col).take(c.span).sum();
            col += c.span;
            let mut v = c.pr_xml.clone();
            v.push(("w:tcW".into(), format!("<w:tcW w:w=\"{}\" w:type=\"dxa\"/>", t20(w))));
            if c.span > 1 {
                v.push(("w:gridSpan".into(), format!("<w:gridSpan w:val=\"{}\"/>", c.span)));
            }
            match c.vmerge {
                1 => v.push(("w:vMerge".into(), "<w:vMerge w:val=\"restart\"/>".into())),
                2 => v.push(("w:vMerge".into(), "<w:vMerge/>".into())),
                _ => {}
            }
            if let Some(f) = &c.fill {
                v.push(("w:shd".into(), format!("<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{}\"/>", esc(f))));
            }
            *o += &format!("<w:tc><w:tcPr>{}</w:tcPr>", ordered(v, TCORDER));
            for i in &c.paras {
                match i {
                    CellItem::P(p) => write_para(p, o),
                    CellItem::Raw(r) => *o += &r.0,
                }
            }
            *o += "</w:tc>";
        }
        *o += "</w:tr>";
    }
    *o += "</w:tbl>";
}

const WPS: &str = "http://schemas.microsoft.com/office/word/2010/wordprocessingShape";
const W_NS: [(&str, &str); 9] = [
    ("xmlns:w", "http://schemas.openxmlformats.org/wordprocessingml/2006/main"),
    ("xmlns:r", "http://schemas.openxmlformats.org/officeDocument/2006/relationships"),
    ("xmlns:wp", "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"),
    ("xmlns:a", "http://schemas.openxmlformats.org/drawingml/2006/main"),
    ("xmlns:pic", "http://schemas.openxmlformats.org/drawingml/2006/picture"),
    ("xmlns:mc", "http://schemas.openxmlformats.org/markup-compatibility/2006"),
    ("xmlns:v", "urn:schemas-microsoft-com:vml"),
    ("xmlns:m", "http://schemas.openxmlformats.org/officeDocument/2006/math"),
    ("xmlns:wps", WPS),
];
const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// Drawing markup for a picture added in this program. "@RID@" is filled in on save.
pub fn picture_xml(media: usize, w: f32, h: f32) -> String {
    let (cx, cy) = ((w * 12700.0) as i64, (h * 12700.0) as i64);
    let id = media + 5000;
    format!("<w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:docPr id=\"{id}\" name=\"Picture {id}\"/><a:graphic xmlns:a=\"{}\"><a:graphicData uri=\"{}\"><pic:pic xmlns:pic=\"{}\"><pic:nvPicPr><pic:cNvPr id=\"{id}\" name=\"Picture {id}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"@KD{media}@\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing>", W_NS[3].1, W_NS[4].1, W_NS[4].1)
}

/// Drawing markup for a new shape; `sync` fills in the rest.
pub fn shape_xml(geo: &str) -> String {
    let id = next_ver() + 9000;
    let line = crate::art::is_line(geo);
    let kind = if line { "<wps:cNvCnPr/>" } else { "<wps:cNvSpPr/>" };
    format!("<mc:AlternateContent xmlns:mc=\"{}\"><mc:Choice xmlns:wps=\"{WPS}\" Requires=\"wps\"><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"1\" cy=\"1\"/><wp:docPr id=\"{id}\" name=\"Shape {id}\"/><wp:cNvGraphicFramePr/><a:graphic xmlns:a=\"{}\"><a:graphicData uri=\"{WPS}\"><wps:wsp>{kind}<wps:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"1\" cy=\"1\"/></a:xfrm><a:prstGeom prst=\"{geo}\"><a:avLst/></a:prstGeom></wps:spPr><wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:inline></w:drawing></mc:Choice></mc:AlternateContent>", W_NS[5].1, W_NS[3].1)
}

/// Write size, turn, place and look of a picture or shape into its markup.
pub fn sync(o: &mut Obj) {
    let mut e = xml::parse(o.xml.as_bytes()).unwrap_or_default();
    let eu = |v: f32| ((v * 12700.0).round() as i64).to_string();
    e.drop_kids(&["mc:Fallback"]);
    let turn = ((o.rot.rem_euclid(360.0)) * 60000.0).round() as i64;
    let (w, h) = (eu(o.w), eu(o.h));
    e.each(&mut |x| match x.name.as_str() {
        "wp:extent" | "a:ext" if x.attr("cx").is_some() => {
            x.set("cx", w.clone());
            x.set("cy", h.clone());
        }
        "a:xfrm" => {
            x.attrs.retain(|a| a.0 != "rot");
            if turn != 0 {
                x.set("rot", turn.to_string());
            }
        }
        // Old picture markup has its size in a style.
        "v:shape" => {
            if let Some(s) = x.attr("style") {
                let keep: Vec<String> = s.split(';').filter(|p| !p.trim_start().starts_with("width:") && !p.trim_start().starts_with("height:")).map(Into::into).collect();
                let s = format!("width:{:.1}pt;height:{:.1}pt;{}", o.w, o.h, keep.join(";"));
                x.set("style", s);
            }
        }
        _ => {}
    });
    let name = if e.find("wp:anchor").is_some() { "wp:anchor" } else { "wp:inline" };
    if let Some(c) = e.find_mut(name) {
        let keep: Vec<X> = c.kids.drain(..).filter(|k| matches!(k, X::El(x) if matches!(x.name.as_str(), "wp:docPr" | "wp:cNvGraphicFramePr" | "a:graphic"))).collect();
        let ext = X::El(elem("wp:extent", &[("cx", w.clone()), ("cy", h.clone())]));
        let old = c.attrs.clone();
        let was = |k: &str| old.iter().find(|a| a.0 == k).map(|a| a.1.clone());
        *c = match o.pos.as_deref() {
            None => {
                let mut n = elem("wp:inline", &[("distT", "0".into()), ("distB", "0".into()), ("distL", "0".into()), ("distR", "0".into())]);
                n.kids.push(ext);
                n
            }
            Some(p) => {
                let d = p.dist.map(eu);
                let mut n = elem("wp:anchor", &[
                    ("distT", d[0].clone()), ("distB", d[1].clone()), ("distL", d[2].clone()), ("distR", d[3].clone()), ("simplePos", "0".into()),
                    ("relativeHeight", was("relativeHeight").unwrap_or_else(|| (251_658_240 + next_ver() % 100_000).to_string())),
                    ("behindDoc", if p.wrap == Wrap::Behind { "1" } else { "0" }.into()), ("locked", "0".into()), ("layoutInCell", "1".into()), ("allowOverlap", "1".into()),
                ]);
                n.kids.push(X::El(elem("wp:simplePos", &[("x", "0".into()), ("y", "0".into())])));
                for (tag, (from, how)) in [("wp:positionH", &p.h), ("wp:positionV", &p.v)] {
                    let mut q = elem(tag, &[("relativeFrom", from.to_string())]);
                    let (t, v) = match how {
                        Place::At(v) => ("wp:posOffset", eu(*v)),
                        Place::Align(a) => ("wp:align", a.to_string()),
                    };
                    q.kids.push(X::El(El { name: t.into(), attrs: vec![], kids: vec![X::Text(v)] }));
                    n.kids.push(X::El(q));
                }
                n.kids.push(ext);
                n.kids.push(X::El(match p.wrap {
                    Wrap::Square => elem("wp:wrapSquare", &[("wrapText", "bothSides".into())]),
                    Wrap::TopBottom => elem("wp:wrapTopAndBottom", &[]),
                    _ => elem("wp:wrapNone", &[]),
                }));
                n
            }
        };
        c.kids.extend(keep);
    }
    if let (ObjKind::Shape(s), Some(p)) = (&o.kind, e.find_mut("wps:wsp")) {
        let solid = |c: &str| format!("<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>", esc(c));
        let part = |x: String| X::El(xml::parse(x.as_bytes()).unwrap_or_default());
        if let Some(sp) = p.child_mut("wps:spPr") {
            sp.drop_kids(&["a:solidFill", "a:noFill", "a:gradFill", "a:pattFill", "a:ln", "a:prstGeom"]);
            let at = sp.kids.iter().position(|k| matches!(k, X::El(e) if e.name == "a:xfrm")).map_or(0, |i| i + 1);
            let ln = match &s.line {
                None => "<a:ln><a:noFill/></a:ln>".to_string(),
                Some((c, w, dash, a, b)) => format!("<a:ln w=\"{}\">{}{}{}{}</a:ln>", eu(*w), solid(c), ["", "<a:prstDash val=\"sysDot\"/>", "<a:prstDash val=\"dash\"/>"][*dash as usize % 3], if *a { "<a:headEnd type=\"triangle\"/>" } else { "" }, if *b { "<a:tailEnd type=\"triangle\"/>" } else { "" }),
            };
            sp.kids.splice(at..at, [part(format!("<a:prstGeom prst=\"{}\"><a:avLst/></a:prstGeom>", esc(&s.geo))), part(s.fill.as_ref().map_or("<a:noFill/>".into(), |c| solid(c))), part(ln)]);
            if let Some(x) = sp.child_mut("a:xfrm") {
                x.attrs.retain(|a| a.0 != "flipH" && a.0 != "flipV");
                if s.flip.0 {
                    x.set("flipH", "1");
                }
                if s.flip.1 {
                    x.set("flipV", "1");
                }
            }
        }
        p.drop_kids(&["wps:txbx", "wps:bodyPr", "wps:linkedTxbx"]);
        if !s.paras.is_empty() {
            let t: String = s.paras.iter().map(|p| para_xml(p)).collect();
            p.kids.push(part(format!("<wps:txbx><w:txbxContent>{t}</w:txbxContent></wps:txbx>")));
        }
        let i = s.inset.map(eu);
        p.kids.push(part(format!("<wps:bodyPr rot=\"0\" vert=\"horz\" wrap=\"square\" lIns=\"{}\" tIns=\"{}\" rIns=\"{}\" bIns=\"{}\" anchor=\"{}\"><a:noAutofit/></wps:bodyPr>", i[0], i[1], i[2], i[3], ["t", "ctr", "b"][s.valign as usize % 3])));
    }
    o.xml = e.xml();
}

fn numbering_xml(ids: &[i32]) -> (String, String) {
    let (mut abs, mut num) = (String::new(), String::new());
    for &id in ids {
        abs += &format!("<w:abstractNum w:abstractNumId=\"{id}\"><w:multiLevelType w:val=\"{}\"/>", if matches!(id, 9005 | 9006) { "multilevel" } else { "hybridMultilevel" });
        for (i, l) in builtin_levels(id).iter().enumerate() {
            abs += &format!("<w:lvl w:ilvl=\"{i}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{}\"/><w:lvlText w:val=\"{}\"/><w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"{}\" w:hanging=\"{}\"/></w:pPr></w:lvl>", l.fmt, l.text, t20(l.left.unwrap()), t20(-l.first.unwrap()));
        }
        abs += "</w:abstractNum>";
        num += &format!("<w:num w:numId=\"{id}\"><w:abstractNumId w:val=\"{id}\"/></w:num>");
    }
    (abs, num)
}

/// Replace or add a child, where the format's fixed order wants it.
fn put_child(s: &mut El, order: &str, e: El) {
    let rank = |n: &str| order.split(' ').position(|o| Some(o) == n.strip_prefix("w:")).unwrap_or(usize::MAX);
    let name = e.name.clone();
    s.drop_kids(&[&name]);
    let at = s.kids.iter().position(|k| matches!(k, X::El(x) if rank(&x.name) > rank(&name))).unwrap_or(s.kids.len());
    s.kids.insert(at, X::El(e));
}

/// Set one property of a section.
pub fn set_child(s: &mut El, e: El) {
    put_child(s, SECTORDER, e)
}

pub fn save(d: &Doc) -> Result<Vec<u8>, String> {
    let mut parts = d.parts.as_ref().clone();
    let main = if parts.is_empty() { "word/document.xml".to_string() } else { main_part(&parts) };
    let (dir, file) = main.rsplit_once('/').map(|(a, b)| (format!("{a}/"), b.to_string())).unwrap_or((String::new(), main.clone()));
    let mut body = String::new();
    for b in &d.blocks {
        match b {
            Block::P(p) => write_para(p, &mut body),
            Block::T(t) => write_table(t, &mut body),
            Block::Raw(r) => body += &r.0,
        }
    }

    let rel_path = format!("{dir}_rels/{file}.rels");
    let mut rel = match parts.get(&rel_path) {
        Some(b) => xml::parse(b)?,
        None => El { name: "Relationships".into(), attrs: vec![("xmlns".into(), "http://schemas.openxmlformats.org/package/2006/relationships".into())], kids: vec![] },
    };
    let mut ct = match parts.get("[Content_Types].xml") {
        Some(b) => xml::parse(b)?,
        None => xml::parse(format!("<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/{main}\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/></Types>").as_bytes())?,
    };
    let el = |name: &str, attrs: &[(&str, &str)]| El { name: name.into(), attrs: attrs.iter().map(|a| (a.0.into(), a.1.into())).collect(), kids: vec![] };
    fn add_rel(rel: &mut El, id: &str, kind: &str, target: &str) {
        rel.kids.retain(|k| !matches!(k, X::El(e) if e.attr("Id") == Some(id)));
        rel.kids.push(X::El(El { name: "Relationship".into(), attrs: vec![("Id".into(), id.into()), ("Type".into(), format!("{REL}/{kind}")), ("Target".into(), target.into())], kids: vec![] }));
    }
    fn free_id(rel: &El, want: &str) -> String {
        let mut id = want.to_string();
        while rel.els().any(|e| e.attr("Id") == Some(&id)) {
            id.push('x');
        }
        id
    }
    fn add_ct(ct: &mut El, part: &str, ty: &str) {
        let p = format!("/{part}");
        if !ct.els().any(|e| e.attr("PartName") == Some(&p)) {
            ct.kids.push(X::El(El { name: "Override".into(), attrs: vec![("PartName".into(), p), ("ContentType".into(), ty.into())], kids: vec![] }));
        }
    }
    let wml = "application/vnd.openxmlformats-officedocument.wordprocessingml";

    if d.parts.is_empty() {
        parts.insert("_rels/.rels".into(), Rc::new(format!("{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/officeDocument\" Target=\"{main}\"/></Relationships>").into_bytes()));
        parts.insert(format!("{dir}styles.xml"), Rc::new(NEW_STYLES.as_bytes().to_vec()));
        add_rel(&mut rel, "rId1", "styles", "styles.xml");
        add_ct(&mut ct, &format!("{dir}styles.xml"), &format!("{wml}.styles+xml"));
    }

    // Pictures added here.
    for (i, m) in d.media.iter().enumerate() {
        let tag = format!("@KD{i}@");
        if body.contains(&tag) {
            // Names and ids already used by the file must not be taken over.
            let id = free_id(&rel, &format!("rIdKd{i}"));
            let mut name = m.name.clone();
            while parts.get(&format!("{dir}{name}")).is_some_and(|b| *b != m.bytes) {
                name = name.replacen("media/", "media/n", 1);
            }
            parts.insert(format!("{dir}{name}"), m.bytes.clone());
            add_rel(&mut rel, &id, "image", &name);
            body = body.replace(&tag, &id);
            let ext = m.name.rsplit('.').next().unwrap_or("png");
            if !ct.els().any(|e| e.attr("Extension").is_some_and(|x| x.eq_ignore_ascii_case(ext))) {
                let ty = if ext == "png" { "image/png" } else { "image/jpeg" };
                ct.kids.insert(0, X::El(el("Default", &[("Extension", ext), ("ContentType", ty)])));
            }
        }
    }

    // Links added here.
    for (i, url) in d.links.iter().enumerate() {
        let tag = format!("@KL{i}@");
        if body.contains(&tag) {
            let id = free_id(&rel, &format!("rIdKl{i}"));
            add_rel(&mut rel, &id, "hyperlink", url);
            if let Some(X::El(e)) = rel.kids.last_mut() {
                e.attrs.push(("TargetMode".into(), "External".into()));
            }
            body = body.replace(&tag, &id);
        }
    }

    // Lists added here.
    let used = |id: i32| body.contains(&format!("<w:numId w:val=\"{id}\"/>"));
    let again: Vec<(i32, i32, i32)> = d.num_new.iter().copied().filter(|n| used(n.0)).collect();
    let mut ids: Vec<i32> = LISTS.iter().map(|l| l.0).filter(|id| used(*id) || again.iter().any(|n| n.1 == *id)).collect();
    let num_path = rels(&d.parts, &main).values().find(|r| r.0 == "numbering").map(|r| r.1.clone());
    let old = num_path.as_ref().and_then(|p| parts.get(p)).map(|b| xml::parse(b)).transpose()?;
    if let Some(o) = &old {
        ids.retain(|id| !o.els().any(|n| n.name == "w:num" && n.attr("w:numId") == Some(&id.to_string())));
    }
    if !ids.is_empty() || !again.is_empty() {
        let (abs, mut num) = numbering_xml(&ids);
        for (id, base, start) in again {
            let from = old.as_ref().and_then(|o| o.els().find(|n| n.name == "w:num" && n.attr("w:numId") == Some(&base.to_string()))).and_then(|n| n.val("w:abstractNumId")).map_or(base.to_string(), |s| s.to_string());
            num += &format!("<w:num w:numId=\"{id}\"><w:abstractNumId w:val=\"{from}\"/><w:lvlOverride w:ilvl=\"0\"><w:startOverride w:val=\"{start}\"/></w:lvlOverride></w:num>");
        }
        let wrap = |s: String| xml::parse(format!("<x>{s}</x>").as_bytes()).map(|e| e.kids);
        let mut root = old.unwrap_or_else(|| el("w:numbering", &[W_NS[0]]));
        let at = root.kids.iter().position(|k| matches!(k, X::El(e) if e.name == "w:num")).unwrap_or(root.kids.len());
        root.kids.splice(at..at, wrap(abs)?);
        let end = root.kids.iter().rposition(|k| matches!(k, X::El(e) if matches!(e.name.as_str(), "w:num" | "w:abstractNum"))).map_or(root.kids.len(), |i| i + 1);
        root.kids.splice(end..end, wrap(num)?);
        let path = num_path.unwrap_or_else(|| {
            add_rel(&mut rel, "rIdKdNum", "numbering", "numbering.xml");
            format!("{dir}numbering.xml")
        });
        parts.insert(path.clone(), Rc::new((HEAD.to_string() + &root.xml()).into_bytes()));
        add_ct(&mut ct, &path, &format!("{wml}.numbering+xml"));
    }

    // Header and footer written here, the same in every section.
    let mut refs: Vec<El> = vec![];
    if d.hf_new {
        let was = rels(&d.parts, &main);
        for (what, tag, blocks) in [("header", "w:hdr", &d.header), ("footer", "w:ftr", &d.footer)] {
            let re = format!("w:{what}Reference");
            // Pictures in the file's own header keep their addresses.
            let from = d.sect.els().find(|e| e.name == re && e.attr("w:type") == Some("default")).and_then(|e| was.get(e.attr("r:id")?)).map(|r| r.1.clone());
            let mark = |b: &Block| matches!(b, Block::P(p) if p.runs.iter().any(|r| r.obj.as_ref().is_some_and(|o| o.xml.contains(WATERMARK))));
            for (ty, list) in [("default", blocks.iter().collect::<Vec<_>>()), ("first", blocks.iter().filter(|b| d.title_pg && mark(b)).collect())] {
                if list.is_empty() {
                    continue;
                }
                let (name, id) = (format!("{what}Kd{}.xml", if ty == "first" { "1" } else { "" }), format!("rIdKd{what}{}", if ty == "first" { "1" } else { "" }));
                let mut x = String::new();
                for b in list {
                    match b {
                        Block::P(p) => write_para(p, &mut x),
                        Block::T(t) => write_table(t, &mut x),
                        Block::Raw(r) => x += &r.0,
                    }
                }
                if !x.ends_with("</w:p>") {
                    x += "<w:p/>";
                }
                let mut r = El { name: tag.into(), attrs: d.root_attrs.as_ref().clone(), kids: vec![] };
                W_NS.iter().filter(|n| d.root_attrs.iter().all(|a| a.0 != n.0)).for_each(|(k, v)| r.attrs.push((k.to_string(), v.to_string())));
                let path = format!("{dir}{name}");
                if let Some(old) = from.as_ref().filter(|f| **f != path) {
                    let of = |p: &str| p.rsplit_once('/').map_or(format!("_rels/{p}.rels"), |(d, f)| format!("{d}/_rels/{f}.rels"));
                    if let Some(b) = parts.get(&of(old)).cloned() {
                        parts.insert(of(&path), b);
                    }
                }
                parts.insert(path.clone(), Rc::new(format!("{HEAD}{}{x}</{tag}>", r.open_tag()).into_bytes()));
                add_rel(&mut rel, &id, what, &name);
                add_ct(&mut ct, &path, &format!("{wml}.{what}+xml"));
                refs.push(el(&re, &[("w:type", ty), ("r:id", &id)]));
            }
        }
    }
    let finish = |s: &mut El| {
        if d.hf_new {
            s.kids.retain(|k| !matches!(k, X::El(e) if e.name == "w:titlePg" || matches!(e.name.as_str(), "w:headerReference" | "w:footerReference") && e.attr("w:type") != Some("even")));
            s.kids.splice(0..0, refs.iter().cloned().map(X::El));
        }
    };
    let mut sect = d.sect.as_ref().clone();
    finish(&mut sect);
    if d.hf_new {
        let (mut out, mut rest, mut first) = (String::new(), body.as_str(), true);
        while let Some((a, b)) = rest.find("<w:sectPr").and_then(|a| Some((a, a + rest[a..].find("</w:sectPr>")? + 11))) {
            let mut s = xml::parse(&rest.as_bytes()[a..b])?;
            finish(&mut s);
            if d.title_pg && std::mem::take(&mut first) {
                set_child(&mut s, el("w:titlePg", &[]));
            }
            out += &rest[..a];
            out += &s.xml();
            rest = &rest[b..];
        }
        if d.title_pg && first {
            set_child(&mut sect, el("w:titlePg", &[]));
        }
        body = out + rest;
    }

    // Footnotes and endnotes written here.
    let old_rels = rels(&d.parts, &main);
    let own = |kind: &str| old_rels.values().find(|r| r.0 == kind).map(|r| r.1.clone());
    for (kind, tag, end) in [("footnotes", "w:footnote", false), ("endnotes", "w:endnote", true)] {
        let list: Vec<&Note> = d.notes.iter().filter(|n| n.end == end && n.new && body.contains(&format!("<{tag}Reference w:id=\"{}\"", n.id))).collect();
        if list.is_empty() {
            continue;
        }
        let path = own(kind).unwrap_or_else(|| {
            add_rel(&mut rel, &format!("rIdKd{kind}"), kind, &format!("{kind}.xml"));
            format!("{dir}{kind}.xml")
        });
        let mut root = match parts.get(&path) {
            Some(b) => xml::parse(b)?,
            None => {
                let sep = |id: i32, ty: &str, m: &str| format!("<{tag} w:type=\"{ty}\" w:id=\"{id}\"><w:p><w:r><w:{m}/></w:r></w:p></{tag}>");
                let ns: String = W_NS.iter().map(|n| format!(" {}=\"{}\"", n.0, n.1)).collect();
                xml::parse(format!("<w:{kind}{ns}>{}{}</w:{kind}>", sep(-1, "separator", "separator"), sep(0, "continuationSeparator", "continuationSeparator")).as_bytes())?
            }
        };
        for n in list {
            let id = n.id.to_string();
            root.kids.retain(|k| !matches!(k, X::El(e) if e.attr("w:id") == Some(&id)));
            let x: String = n.blocks.iter().map(|b| if let Block::P(p) = b { para_xml(p) } else { String::new() }).collect();
            root.kids.push(X::El(xml::parse(format!("<{tag} w:id=\"{id}\">{x}</{tag}>").as_bytes())?));
        }
        parts.insert(path.clone(), Rc::new((HEAD.to_string() + &root.xml()).into_bytes()));
        add_ct(&mut ct, &path, &format!("{wml}.{kind}+xml"));
    }

    let mut body = tidy_marks(body, &d.comments);
    if d.comments_new {
        let path = own("comments").unwrap_or_else(|| {
            add_rel(&mut rel, "rIdKdComments", "comments", "comments.xml");
            format!("{dir}comments.xml")
        });
        let mut root = match parts.get(&path) {
            Some(b) => xml::parse(b)?,
            None => el("w:comments", &[W_NS[0]]),
        };
        root.kids.clear();
        let mut x = root.open_tag();
        for c in d.comments.iter().filter(|c| body.contains(&format!("<w:commentReference w:id=\"{}\"", c.id))) {
            x += &c.xml.clone().unwrap_or_else(|| {
                let text: String = c.text.split('\n').map(|t| format!("<w:p><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>", esc(t))).collect();
                let short: String = c.author.split(' ').filter_map(|w| w.chars().next()).take(3).collect();
                format!("<w:comment w:id=\"{}\" w:author=\"{}\" w:date=\"{}\" w:initials=\"{}\">{text}</w:comment>", c.id, esc(&c.author), esc(&c.date), esc(&short))
            });
        }
        parts.insert(path.clone(), Rc::new(format!("{HEAD}{x}</w:comments>").into_bytes()));
        add_ct(&mut ct, &path, &format!("{wml}.comments+xml"));
    }

    // Styles changed here.
    let styles_path = own("styles").unwrap_or_else(|| format!("{dir}styles.xml"));
    if let Some(b) = parts.get(&styles_path).filter(|_| !d.styles_new.is_empty()) {
        let mut root = xml::parse(b)?;
        for id in d.styles_new.iter() {
            let Some(s) = d.styles.get(id) else { continue };
            if !root.els().any(|e| e.name == "w:style" && e.attr("w:styleId") == Some(id)) {
                let based = s.based.as_ref().map(|b| format!("<w:basedOn w:val=\"{}\"/>", esc(b))).unwrap_or_default();
                root.kids.push(X::El(xml::parse(format!("<w:style w:type=\"paragraph\" w:customStyle=\"1\" w:styleId=\"{}\"><w:name w:val=\"{}\"/>{based}<w:qFormat/></w:style>", esc(id), esc(&s.name)).as_bytes())?));
            }
            let Some(e) = root.kids.iter_mut().find_map(|k| if let X::El(e) = k { (e.attr("w:styleId") == Some(id)).then_some(e) } else { None }) else { continue };
            e.drop_kids(&["w:pPr", "w:rPr"]);
            let at = e.kids.iter().position(|k| matches!(k, X::El(x) if x.name.starts_with("w:t") && x.name.ends_with("Pr"))).unwrap_or(e.kids.len());
            let new: Vec<X> = [write_ppr(&s.ppr), write_rpr(&s.rpr)].iter().filter(|x| !x.is_empty()).map(|x| Ok(X::El(xml::parse(x.as_bytes())?))).collect::<Result<_, String>>()?;
            e.kids.splice(at..at, new);
        }
        parts.insert(styles_path, Rc::new((HEAD.to_string() + &root.xml()).into_bytes()));
    }

    if d.track != d.track_was || d.back_new {
        let path = own("settings").unwrap_or_else(|| {
            add_rel(&mut rel, "rIdKdSettings", "settings", "settings.xml");
            format!("{dir}settings.xml")
        });
        let mut root = match parts.get(&path) {
            Some(b) => xml::parse(b)?,
            None => el("w:settings", &[W_NS[0]]),
        };
        root.drop_kids(&["w:trackRevisions"]);
        if d.track {
            put_child(&mut root, SETORDER, el("w:trackRevisions", &[]));
        }
        if d.back.is_some() {
            put_child(&mut root, SETORDER, el("w:displayBackgroundShape", &[]));
        }
        parts.insert(path.clone(), Rc::new((HEAD.to_string() + &root.xml()).into_bytes()));
        add_ct(&mut ct, &path, &format!("{wml}.settings+xml"));
    }
    if let Some(c) = &d.back {
        body.insert_str(0, "<w:body>");
        body.insert_str(0, &format!("<w:background w:color=\"{}\"/>", esc(c)));
    } else {
        body.insert_str(0, "<w:body>");
    }

    // Tracked changes made here are numbered now.
    let mut parts_of = body.split("w:id=\"@R@\"");
    let mut numbered = parts_of.next().unwrap_or("").to_string();
    for (i, s) in parts_of.enumerate() {
        numbered += &format!("w:id=\"{}\"{s}", 90_000 + i);
    }
    let body = numbered;

    let mut root = El { name: "w:document".into(), attrs: d.root_attrs.as_ref().clone(), kids: vec![] };
    for (k, v) in W_NS {
        if root.attr(k).is_none() {
            root.attrs.push((k.into(), v.into()));
        }
    }
    parts.insert(main.clone(), Rc::new(format!("{HEAD}{}{body}{}</w:body></w:document>", root.open_tag(), sect.xml()).into_bytes()));
    parts.insert(rel_path, Rc::new((HEAD.to_string() + &rel.xml()).into_bytes()));
    parts.insert("[Content_Types].xml".into(), Rc::new((HEAD.to_string() + &ct.xml()).into_bytes()));
    zip_parts(&parts)
}

/// Word finds its own watermarks by this name.
pub const WATERMARK: &str = "PowerPlusWaterMarkObject";

const NEW_STYLES: &str = include_str!("styles.xml");

pub fn blank() -> Doc {
    let (styles, order, def_ppr, def_rpr) = read_styles(&xml::parse(NEW_STYLES.as_bytes()).unwrap());
    Doc {
        blocks: vec![Block::P(Rc::new(Para::new(PPr::default(), vec![])))],
        styles: Rc::new(styles),
        style_order: Rc::new(order),
        def_ppr,
        def_rpr,
        nums: Rc::new(LISTS.iter().map(|l| (l.0, builtin_levels(l.0))).collect()),
        sect: Rc::new(sect_xml(&PageSetup::default())),
        ..Default::default()
    }
}
