//! Tests of the functions beyond plain editing.
use crate::editor::{Editor, Pos};
use crate::layout::Item;
use crate::tests::load_fonts;
use crate::docx;
use serde_json::{json, Value};

const LINE: &str = "ให้ส่งหลักฐานภายในสามสิบวันนับแต่วันที่เดินทางกลับ และให้ผู้บังคับบัญชาพิจารณาอนุมัติ ";

fn ed(text: &str) -> Editor {
    load_fonts();
    let mut e = Editor::new(docx::blank());
    e.insert(text, false);
    e.cmd("who", &json!({"name": "สมชาย <ก>", "date": "2026-01-02T03:04:05Z"})).unwrap();
    e
}

fn go(e: &mut Editor, name: &str, v: Value) -> Value {
    e.cmd(name, &v).unwrap_or_else(|x| panic!("{name}: {x}"))
}

fn at(e: &mut Editor, p: usize, a: usize, b: usize) {
    e.set_sel(Pos { p, c: a }, Pos { p, c: b });
}

/// Save, check that every part is sound XML, open again and save: the second file must equal the first.
fn again(e: &Editor, name: &str) -> Editor {
    let bytes = docx::save(&e.doc).unwrap();
    std::fs::write(format!("/tmp/kdw-{name}.docx"), &bytes).unwrap();
    let parts = docx::unzip(&bytes).unwrap();
    for (n, b) in parts.iter().filter(|p| p.0.ends_with(".xml") || p.0.ends_with(".rels")) {
        crate::xml::parse(b).unwrap_or_else(|x| panic!("{n}: {x}"));
    }
    let f = Editor::new(docx::open(&bytes).unwrap());
    let two = docx::unzip(&docx::save(&f.doc).unwrap()).unwrap();
    assert_eq!(String::from_utf8_lossy(&two["word/document.xml"]), String::from_utf8_lossy(&parts["word/document.xml"]), "{name}");
    f
}

fn body(e: &Editor) -> String {
    String::from_utf8_lossy(&docx::unzip(&docx::save(&e.doc).unwrap()).unwrap()["word/document.xml"]).into_owned()
}

fn part(e: &Editor, n: &str) -> String {
    docx::unzip(&docx::save(&e.doc).unwrap()).unwrap().get(n).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default()
}

fn texts(e: &Editor) -> Vec<String> {
    (0..e.count()).map(|p| e.para(p).text().replace('\u{fffc}', "")).collect()
}

fn flat(v: Vec<Item>) -> Vec<Item> {
    v.into_iter().flat_map(|i| match i { Item::Group { items, .. } => flat(items), i => vec![i] }).collect()
}

fn drawn(e: &Editor, page: usize) -> String {
    flat(e.pages.items(page)).iter().filter_map(|i| if let Item::Text { s, .. } = i { Some(s.as_str()) } else { None }).collect()
}

fn paths(e: &Editor, page: usize) -> usize {
    flat(e.pages.items(page)).iter().filter(|i| matches!(i, Item::Path { .. })).count()
}

#[test]
fn columns_flow_and_balance() {
    let mut e = ed(&LINE.repeat(30));
    let before = e.pages.under.len();
    go(&mut e, "cols", json!({"n": 2, "gap": 24, "line": true}));
    let xs: std::collections::BTreeSet<i32> = e.pages.lines.iter().map(|l| l.x as i32).collect();
    assert_eq!(xs.len(), 2, "two columns");
    assert!(e.pages.under.len() <= before + 1);
    let f = again(&e, "cols");
    assert_eq!(f.state()["cols"], 2);
    assert_eq!(f.state()["colline"], true);
    // Chosen paragraphs only: the columns end at the same height and the text goes on below.
    let mut e = ed(&format!("ก่อน\n{}\nหลัง", LINE.repeat(12)));
    at(&mut e, 1, 0, 5);
    go(&mut e, "cols", json!({"n": 3, "gap": 12, "sel": true}));
    assert_eq!(e.state()["secs"], 3);
    let l = |p: usize| e.pages.lines.iter().filter(|l| l.para == p).collect::<Vec<_>>();
    let ends: Vec<f32> = { let mut m = std::collections::BTreeMap::new(); l(1).iter().for_each(|l| { m.insert(l.x as i32, l.y); }); m.into_values().collect() };
    assert_eq!(ends.len(), 3);
    assert!(ends[0] - ends[2] < 60.0, "{ends:?}");
    assert!(l(2)[0].y > ends[0] && l(2)[0].page == 0);
    assert_eq!(again(&e, "cols-sel").state()["secs"], 3);
}

#[test]
fn unequal_columns_keep_all_text() {
    let mut e = ed(&LINE.repeat(40));
    go(&mut e, "cols", json!({"n": 2, "gap": 24, "kind": "left"}));
    let n: usize = e.pages.lines.iter().map(|l| l.lay.lines[l.li].k1 - l.lay.lines[l.li].k0).sum();
    assert_eq!(n, e.pages.lines[0].lay.cls.len());
    for l in &e.pages.lines {
        let k = &l.lay.lines[l.li];
        assert!(k.xs.last().unwrap() - 8.0 <= l.cx.1 - l.cx.0, "line {} is {} in {:?}", l.li, k.xs.last().unwrap(), l.cx);
    }
    again(&e, "cols-left");
}

#[test]
fn sections_have_their_own_page() {
    let mut e = ed("หนึ่ง\nสอง");
    at(&mut e, 0, 5, 5);
    go(&mut e, "break", json!({"kind": "nextPage"}));
    at(&mut e, 2, 0, 0);
    go(&mut e, "page", json!({"landscape": true}));
    assert!(e.pages.geo[0].0 < e.pages.geo[0].1 && e.pages.geo[1].0 > e.pages.geo[1].1, "{:?}", e.pages.geo);
    let mut f = again(&e, "sections");
    assert_eq!(f.pages.geo, e.pages.geo);
    at(&mut f, 0, 0, 0);
    go(&mut f, "unbreak", json!({}));
    assert_eq!(f.pages.geo.len(), 1);
    let mut e = ed("ก\nข");
    at(&mut e, 1, 0, 0);
    go(&mut e, "break", json!({"kind": "oddPage"}));
    assert_eq!(e.pages.geo.len(), 3, "an empty page before the odd one");
    // Removing the paragraph end removes the section with it.
    let mut e = ed("ก\nข");
    at(&mut e, 0, 1, 1);
    go(&mut e, "break", json!({"kind": "continuous"}));
    at(&mut e, 1, 0, 0);
    e.delete(true, false);
    assert_eq!(e.state()["secs"], 1);
}

#[test]
fn page_look() {
    let mut e = ed("ก\nข\nค");
    go(&mut e, "back", json!({"color": "FFF8E1"}));
    go(&mut e, "pageborder", json!({"style": "double", "color": "1F5FBF", "w": 1.5}));
    go(&mut e, "lines", json!({"mode": "page", "by": 1}));
    go(&mut e, "pagenum", json!({"start": 5, "fmt": "thaiNumbers"}));
    go(&mut e, "watermark", json!({"text": "ร่าง & ลับ", "color": "C0C0C0"}));
    e.set_hf(&json!({"head": "หัว", "foot": "", "num": 1, "pos": "bc"}));
    let t = drawn(&e, 0);
    assert!(t.contains("ร่าง & ลับ") && t.contains("123") && t.contains('๕'), "{t}");
    let mut f = again(&e, "look");
    assert_eq!(drawn(&f, 0).replace(' ', ""), t.replace(' ', ""));
    assert_eq!(f.hf()["head"], "หัว");
    assert!(part(&f, "word/settings.xml").contains("displayBackgroundShape"));
    let s = f.state();
    assert_eq!((s["back"].as_str(), s["pageborder"].as_bool(), s["lines"].as_str(), s["numstart"].as_i64(), s["watermark"].as_bool()), (Some("FFF8E1"), Some(true), Some("page"), Some(5), Some(true)));
    go(&mut f, "watermark", json!({"text": null}));
    go(&mut f, "back", json!({"color": null}));
    assert!(!drawn(&f, 0).contains("ลับ") && !body(&f).contains("w:background"));
    assert_eq!(f.hf()["head"], "หัว");
}

#[test]
fn shapes_and_text_boxes() {
    let mut e = ed(&LINE.repeat(8));
    at(&mut e, 0, 0, 0);
    go(&mut e, "shape", json!({"geo": "roundRect", "w": 150, "h": 60, "fill": "1F5FBF", "line": "000000", "text": "ในกล่อง\nสอง", "ts": {"color": "FFFFFF", "size": 14}, "align": "center", "wrap": "square", "x": 100, "y": 10}));
    let o = e.state()["obj"].clone();
    assert_eq!((o["kind"].as_str(), o["wrap"].as_str(), o["text"].as_str()), (Some("shape"), Some("square"), Some("ในกล่อง\nสอง")));
    assert!(drawn(&e, 0).contains("ในกล่อง") && paths(&e, 0) == 1);
    // Text keeps clear of the box.
    let b: Vec<f32> = o["box"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f32).collect();
    for i in e.pages.items(0) {
        if let Item::Text { x, y, w, s, .. } = i {
            let inside = x + w > b[1] + 1.0 && x < b[1] + b[3] - 1.0 && y > b[2] + 6.0 && y < b[2] + b[4];
            assert!(!inside || "ในกล่องสอง".contains(s.trim()), "{s} runs into the box");
        }
    }
    go(&mut e, "obj_set", json!({"rot": 30, "fill": "none", "dash": 2, "alt": "คำอธิบาย \"ก\"", "text": "ใหม่"}));
    let mut f = again(&e, "shape");
    at(&mut f, 0, 0, 1);
    let g = f.state()["obj"].clone();
    assert_eq!((g["rot"].as_f64(), g["fill"].is_null(), g["line"]["dash"].as_i64(), g["text"].as_str(), g["ts"]["size"].as_f64(), g["align"].as_str()), (Some(30.0), true, Some(2), Some("ใหม่"), Some(14.0), Some("center")));
    // Move, hit, change to a line of text, delete.
    go(&mut f, "obj_move", json!({"page": 0, "x": 200, "y": 300}));
    let s = f.state();
    assert!((s["obj"]["box"][1].as_f64().unwrap() - 200.0).abs() < 0.5 && (s["obj"]["box"][2].as_f64().unwrap() - 300.0).abs() < 0.5, "{}", s["obj"]["box"]);
    at(&mut f, 0, 3, 3);
    assert_eq!(go(&mut f, "obj_hit", json!({"page": 0, "x": 275, "y": 330})), true);
    assert_eq!(f.state()["obj"]["kind"], "shape");
    assert_eq!(go(&mut f, "obj_hit", json!({"page": 0, "x": 20, "y": 700})), false);
    go(&mut f, "obj_set", json!({"wrap": "inline", "w": 60, "rot": 0}));
    assert_eq!(f.state()["obj"]["wrap"], "inline");
    again(&f, "shape-inline");
    f.delete_sel();
    assert_eq!(paths(&f, 0), 0);
    f.undo(false);
    assert_eq!(paths(&f, 0), 1);
}

#[test]
fn drawing_a_shape_is_one_step() {
    let mut e = ed(&LINE.repeat(3));
    go(&mut e, "shape", json!({"geo": "line", "w": 80, "h": 40, "line": "000000", "flip": "v", "wrap": "front", "at": [0, 150, 400]}));
    let b = e.state()["obj"]["box"].clone();
    assert!((b[1].as_f64().unwrap() - 150.0).abs() < 0.5 && (b[2].as_f64().unwrap() - 400.0).abs() < 0.5, "{b}");
    again(&e, "drawn");
    go(&mut e, "obj_set", json!({"w": 100, "at": [0, 130, 400]}));
    e.undo(false);
    assert_eq!(e.state()["pages"], 1);
    e.undo(false);
    assert_eq!(paths(&e, 0), 0);
}

#[test]
fn every_shape_can_be_drawn_and_saved() {
    let mut e = ed("x");
    for g in ["line", "straightConnector1", "rect", "roundRect", "ellipse", "triangle", "rtTriangle", "diamond", "parallelogram", "trapezoid", "pentagon", "hexagon", "octagon", "plus", "star4", "star5", "star6", "star8", "rightArrow", "leftArrow", "upArrow", "downArrow", "leftRightArrow", "upDownArrow", "homePlate", "chevron", "heart", "cloud", "sun", "moon", "wedgeRectCallout", "wedgeRoundRectCallout", "wedgeEllipseCallout", "flowChartProcess", "flowChartDecision", "flowChartTerminator", "flowChartInputOutput", "flowChartDocument", "flowChartConnector", "bracePair", "bracketPair"] {
        go(&mut e, "shape", json!({"geo": g, "fill": "DDDDDD", "line": "000000", "tail": true}));
        assert_eq!(e.state()["obj"]["geo"], g);
        let v = go(&mut e, "shape_view", json!({"geo": g}));
        let plain = go(&mut e, "shape_view", json!({"geo": "rect"}));
        assert!(v[0][1] != plain[0][1] || matches!(g, "rect" | "flowChartProcess"), "{g} has no outline of its own");
        assert_eq!(v[0][2].is_null(), g == "line" || g == "straightConnector1", "{g}");
    }
    again(&e, "shapes");
}

#[test]
fn equations() {
    let mut e = ed("ก");
    go(&mut e, "equation", json!({"src": "x=(-b±√(b^2-4ac))/(2a)"}));
    assert!(e.state()["obj"].is_null());
    let c = e.head.c;
    at(&mut e, 0, c - 1, c);
    assert_eq!(e.state()["obj"]["kind"], "math");
    go(&mut e, "obj_set", json!({"src": "a^2+b^2=c^2"}));
    let f = again(&e, "math");
    assert!(drawn(&f, 0).contains("ก") && body(&f).contains("<m:sSup>"));
    assert!(go(&mut e, "equation_view", json!({"src": "1/2"}))["w"].as_f64().unwrap() > 5.0);
}

#[test]
fn notes_at_the_foot_and_the_end() {
    let mut e = ed(&LINE.repeat(10));
    at(&mut e, 0, 9, 9);
    go(&mut e, "note", json!({"text": "ที่มา <ก>"}));
    at(&mut e, 0, 5, 5);
    go(&mut e, "note", json!({"text": "มาก่อน"}));
    let n = e.para(0).len();
    at(&mut e, 0, n, n);
    go(&mut e, "note", json!({"text": "ท้ายเรื่อง", "end": true}));
    let t = drawn(&e, 0);
    let (i, j) = (t.find("มาก่อน").unwrap(), t.find("ที่มา <ก>").unwrap());
    assert!(i < j, "numbered in reading order");
    assert!(e.pages.notes.iter().any(|n| n.2 > 780.0), "stands on the bottom margin {:?}", e.pages.notes);
    let mut f = again(&e, "notes");
    assert_eq!(drawn(&f, 0).replace(' ', ""), t.replace(' ', ""));
    assert_eq!(go(&mut f, "note_text", json!({"id": 1, "end": false})), "ที่มา <ก>");
    go(&mut f, "note", json!({"id": 1, "end": false, "text": "แก้แล้ว"}));
    let g = again(&f, "notes2");
    assert!(drawn(&g, 0).contains("แก้แล้ว") && !drawn(&g, 0).contains("ที่มา"));
    // Text never runs into the notes, however many there are.
    let mut e = ed("");
    for i in 0..40 {
        e.insert(&format!("ข้อ {i} {LINE}"), false);
        go(&mut e, "note", json!({"text": format!("หมายเหตุ {i} {LINE}")}));
        e.enter();
    }
    let all: String = (0..e.pages.under.len()).map(|p| drawn(&e, p)).collect();
    for i in 0..40 {
        assert!(all.contains(&format!("หมายเหตุ {i} ")), "note {i} is shown");
    }
    for l in &e.pages.lines {
        let first = e.pages.notes.iter().filter(|n| n.0 == l.page).map(|n| n.1).fold(f32::MAX, f32::min);
        assert!(l.y + l.lay.lines[l.li].h <= first + 1.0, "page {} line at {} notes at {first}", l.page, l.y);
    }
}

#[test]
fn captions_references_and_lists_of_figures() {
    let mut e = ed("บทนำ\nดู \nท้าย");
    at(&mut e, 2, 0, 0);
    go(&mut e, "caption", json!({"label": "รูปที่", "text": "แมว", "thai": true}));
    at(&mut e, 0, 0, 0);
    go(&mut e, "caption", json!({"label": "รูปที่", "text": "หมา", "thai": true}));
    assert_eq!(texts(&e), ["บทนำ", "รูปที่ ๑  หมา", "ดู ", "ท้าย", "รูปที่ ๒  แมว"]);
    let list = go(&mut e, "targets", json!({}));
    assert_eq!(list.as_array().unwrap().len(), 2);
    at(&mut e, 2, 3, 3);
    go(&mut e, "xref", json!({"p": 4, "what": "label"}));
    go(&mut e, "xref", json!({"p": 4, "what": "page"}));
    assert_eq!(texts(&e)[2], "ดู รูปที่ ๒1");
    at(&mut e, 0, 0, 0);
    go(&mut e, "figs", json!({"label": "รูปที่"}));
    assert!(drawn(&e, 0).contains("สารบัญรูปภาพ"));
    let mut f = again(&e, "refs");
    // Take the first picture's caption away: numbers and references follow.
    at(&mut f, 1, 0, 0);
    let n = f.para(1).len();
    at(&mut f, 1, 0, n);
    f.delete_sel();
    go(&mut f, "update", json!({}));
    assert!(texts(&f).iter().any(|t| t == "ดู รูปที่ ๑1"), "{:?}", texts(&f));
    assert!(!drawn(&f, 0).contains("หมา"));
    assert!(!f.has_toc());
}

#[test]
fn bookmarks_and_links_to_them() {
    let mut e = ed("หนึ่ง สอง\nสาม");
    at(&mut e, 0, 6, 9);
    go(&mut e, "bookmark", json!({"name": "จุด หนึ่ง"}));
    assert_eq!(go(&mut e, "bookmarks", json!({}))[0][0], "จุด_หนึ่ง");
    at(&mut e, 1, 0, 3);
    e.set_link("#จุด_หนึ่ง", "");
    let mut f = again(&e, "bookmark");
    at(&mut f, 1, 1, 1);
    assert_eq!(f.link().as_deref(), Some("#จุด_หนึ่ง"));
    go(&mut f, "goto", json!({"name": "จุด_หนึ่ง"}));
    assert_eq!(f.head.p, 0);
    go(&mut f, "bookmark_del", json!({"name": "จุด_หนึ่ง"}));
    assert!(!body(&f).contains("bookmark"));
    assert!(f.cmd("bookmark", &json!({"name": "1x"})).is_err());
}

#[test]
fn drop_cap_on_and_off() {
    let mut e = ed(&LINE.repeat(6));
    at(&mut e, 0, 3, 3);
    go(&mut e, "dropcap", json!({"lines": 3}));
    assert_eq!(e.count(), 2);
    let l: Vec<_> = e.pages.lines.iter().filter(|l| l.para == 1).collect();
    let x = |i: usize| l[i].lay.lines[l[i].li].xs[0];
    assert!(x(0) > 15.0 && x(1) > 15.0 && x(4) < 1.0, "{} {} {}", x(0), x(1), x(4));
    assert_eq!(l[0].y, e.pages.lines[0].y);
    let mut f = again(&e, "dropcap");
    at(&mut f, 1, 2, 2);
    go(&mut f, "dropcap", json!({"lines": 0}));
    assert_eq!(texts(&f), [LINE.repeat(6)]);
    assert_eq!(f.para(0).runs[0].pr.size, None);
}

#[test]
fn comments_round_trip() {
    let mut e = ed("ข้อความแรก\nข้อความสอง");
    at(&mut e, 0, 0, 7);
    let id = go(&mut e, "comment_add", json!({"text": "แก้ด้วย\nสองบรรทัด"}));
    at(&mut e, 1, 0, 3);
    go(&mut e, "comment_add", json!({"text": "ตรงนี้"}));
    let v = go(&mut e, "comments", json!({}));
    assert_eq!((v[0]["quote"].as_str(), v[0]["author"].as_str()), (Some("ข้อความ"), Some("สมชาย <ก>")));
    let mut f = again(&e, "comments");
    let w = go(&mut f, "comments", json!({}));
    assert_eq!((w[0]["text"].as_str(), w.as_array().unwrap().len()), (Some("แก้ด้วย\nสองบรรทัด"), 2));
    go(&mut f, "comment_set", json!({"id": id, "text": "ใหม่"}));
    go(&mut f, "comment_del", json!({"id": w[1]["id"]}));
    let g = part(&f, "word/comments.xml");
    assert!(g.contains("ใหม่") && !g.contains("ตรงนี้") && body(&f).matches("commentReference").count() == 1);
}

#[test]
fn tracked_changes() {
    let mut e = ed("หนึ่ง สอง สาม\nสี่");
    go(&mut e, "track", json!({"on": true}));
    at(&mut e, 0, 6, 9);
    e.insert("ใหม่", false);
    e.insert("ๆ", true);
    assert_eq!(texts(&e)[0], "หนึ่ง สองใหม่ๆ สาม".replace("สองใหม่ๆ", "ใหม่ๆสอง"));
    // Taking back one's own addition leaves no trace.
    e.delete(true, false);
    assert_eq!(texts(&e)[0], "หนึ่ง ใหม่สอง สาม");
    at(&mut e, 1, 0, 2);
    e.format(&json!({"b": true}));
    let n = e.para(1).len();
    at(&mut e, 1, n, n);
    e.enter();
    e.insert("ห้า", false);
    let list = go(&mut e, "changes", json!({}));
    let kinds: Vec<i64> = list.as_array().unwrap().iter().map(|c| c["kind"].as_i64().unwrap()).collect();
    assert_eq!(kinds, [1, 2, 3, 4, 1], "{list}");
    assert_eq!(list[0]["who"], "สมชาย <ก>");
    let f = again(&e, "track");
    assert!(body(&f).contains("<w:delText") && part(&f, "word/settings.xml").contains("trackRevisions"));
    let mut yes = again(&e, "track");
    go(&mut yes, "change", json!({"op": "accept", "all": true}));
    assert_eq!(texts(&yes), ["หนึ่ง ใหม่ สาม", "สี่", "ห้า"]);
    assert_eq!(yes.para(1).runs[0].pr.b, Some(true));
    let mut no = again(&e, "track");
    go(&mut no, "change", json!({"op": "reject", "all": true}));
    assert_eq!(texts(&no), ["หนึ่ง สอง สาม", "สี่"]);
    assert_eq!(no.para(1).runs[0].pr.b, None);
    for d in [&yes, &no] {
        let b = body(d);
        assert!(!b.contains("<w:ins") && !b.contains("<w:del") && !b.contains("rPrChange"), "{b}");
    }
    // One at a time.
    at(&mut e, 0, 7, 7);
    go(&mut e, "change", json!({"op": "reject"}));
    assert_eq!(texts(&e)[0], "หนึ่ง สอง สาม");
    // The view without marks hides what was deleted.
    go(&mut e, "final", json!({"on": true}));
    assert!(!drawn(&e, 0).contains("สอง"), "{}", drawn(&e, 0));
    go(&mut e, "final", json!({"on": false}));
    assert!(drawn(&e, 0).contains("สอง"));
}

#[test]
fn deleting_paragraph_ends_is_tracked() {
    let mut e = ed("ก\nข\nค");
    go(&mut e, "track", json!({"on": true}));
    e.set_sel(Pos { p: 0, c: 1 }, Pos { p: 2, c: 0 });
    e.delete_sel();
    assert_eq!(e.count(), 3);
    let mut f = again(&e, "track-para");
    go(&mut f, "change", json!({"op": "accept", "all": true}));
    assert_eq!(texts(&f), ["กค"]);
    go(&mut e, "change", json!({"op": "reject", "all": true}));
    assert_eq!(texts(&e), ["ก", "ข", "ค"]);
}

#[test]
fn compare_two_versions() {
    let mut a = ed("หัวข้อ\nราคา 100 บาท ต่อคน\nจะถูกลบ\nท้าย");
    at(&mut a, 3, 4, 4);
    a.insert_table(1, 2);
    a.insert("ช่อง เก่า", false);
    let mut b = ed("หัวข้อ\nราคา 250 บาท ต่อคน\nท้าย\nเพิ่มใหม่");
    at(&mut b, 2, 4, 4);
    b.insert_table(1, 2);
    b.insert("ช่อง เก่า แก้", false);
    b.table_op("rowbelow").unwrap();
    b.insert("แถวใหม่", false);
    let c = Editor::new(b.compared(&a, "ผู้ตรวจ"));
    let mut yes = again(&c, "compare");
    go(&mut yes, "change", json!({"op": "accept", "all": true}));
    assert_eq!(texts(&yes), texts(&b));
    let mut no = again(&c, "compare");
    go(&mut no, "change", json!({"op": "reject", "all": true}));
    assert_eq!(texts(&no).into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>(), texts(&a).into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>());
}

#[test]
fn styles_can_be_changed_and_added() {
    let mut e = ed("หัวเรื่อง\nเนื้อหา");
    at(&mut e, 0, 0, 0);
    e.format_para(&json!({"style": "Heading1"}));
    go(&mut e, "styles", json!({"list": [{"name": "heading 1", "text": {"color": "AA0000", "size": 30}, "para": {"after": 12, "border": {"kind": "bottom"}}}]}));
    let look = |e: &Editor| e.state()["color"].as_str().unwrap().to_string();
    assert_eq!(look(&e), "AA0000");
    e.undo(false);
    assert_ne!(look(&e), "AA0000");
    e.undo(true);
    at(&mut e, 1, 0, 7);
    e.format(&json!({"i": true, "color": "00AA00"}));
    go(&mut e, "style_new", json!({"name": "ของฉัน"}));
    assert!(e.para(1).pr.style.is_some() && e.para(1).runs[0].pr.i.is_none());
    let mut f = again(&e, "styles");
    assert_eq!(look(&f), "AA0000");
    at(&mut f, 1, 1, 1);
    assert_eq!((look(&f).as_str(), f.state()["italic"].as_bool()), ("00AA00", Some(true)));
    assert!(f.styles().to_string().contains("ของฉัน"));
    assert!(f.cmd("style_new", &json!({"name": "ของฉัน"})).is_err());
}

#[test]
fn lists_start_again() {
    let mut e = ed("ก\nข\nค\nง");
    e.set_sel(Pos { p: 0, c: 0 }, Pos { p: 3, c: 1 });
    e.format_para(&json!({"list": 9002}));
    at(&mut e, 2, 0, 0);
    go(&mut e, "restart", json!({"start": 1}));
    assert_eq!(drawn(&e, 0).matches("1.").count(), 2);
    let mut f = again(&e, "restart");
    assert_eq!(drawn(&f, 0).matches("2.").count(), 2);
    at(&mut f, 2, 0, 0);
    go(&mut f, "restart", json!({}));
    assert!(drawn(&f, 0).contains("4."));
    let mut e = ed("ก\nข");
    e.set_sel(Pos { p: 0, c: 0 }, Pos { p: 1, c: 1 });
    e.format_para(&json!({"list": 9005}));
    at(&mut e, 1, 0, 0);
    e.format_para(&json!({"indent": 1}));
    assert!(drawn(&e, 0).contains("1.1"));
    again(&e, "multilevel");
}

#[test]
fn table_functions() {
    let mut e = ed("ชื่อ,ราคา\nส้ม,20\nกล้วย,1,000\nแตง,3.5");
    e.set_sel(Pos { p: 0, c: 0 }, Pos { p: 3, c: 3 });
    go(&mut e, "text_table", json!({"sep": ","}));
    assert_eq!(e.state()["table"]["rows"], 4);
    let p = |e: &Editor, t: &str| texts(e).iter().position(|x| x == t).unwrap();
    let q = p(&e, "ส้ม");
    at(&mut e, q, 0, 0);
    go(&mut e, "sort", json!({"head": true}));
    let names: Vec<usize> = ["ชื่อ", "กล้วย", "แตง", "ส้ม"].iter().map(|t| p(&e, t)).collect();
    assert!(names.is_sorted(), "{:?}", texts(&e));
    let q = p(&e, "ส้ม");
    at(&mut e, q + 1, 0, 0);
    e.table_op("rowbelow").unwrap();
    assert_eq!(go(&mut e, "formula", json!({"fn": "sum", "dir": "above"})), "24.50");
    go(&mut e, "table_style", json!({"head": "1F5FBF", "ink": "FFFFFF", "band": "EAF1FB", "line": "9DB8E0"}));
    at(&mut e, 0, 0, 0);
    go(&mut e, "row_head", json!({}));
    go(&mut e, "row_height", json!({"v": 40}));
    go(&mut e, "cell_valign", json!({"v": "center"}));
    go(&mut e, "cell_border", json!({"v": "none"}));
    go(&mut e, "table_fit", json!({}));
    let mut f = again(&e, "table");
    let s = f.state()["table"].clone();
    assert_eq!((s["head"].as_bool(), s["minh"].as_f64(), s["valign"].as_str()), (Some(true), Some(40.0), Some("center")));
    go(&mut f, "table_text", json!({"sep": "\t"}));
    assert!(texts(&f).contains(&"ส้ม\t20\t".to_string()), "{:?}", texts(&f));
}

#[test]
fn heading_rows_repeat() {
    let mut e = ed("");
    e.insert_table(60, 2);
    e.insert("หัวตาราง", false);
    go(&mut e, "row_head", json!({}));
    assert!(e.pages.under.len() > 1);
    assert!((0..e.pages.under.len()).all(|p| drawn(&e, p).contains("หัวตาราง")));
    assert_eq!(e.pages.lines.iter().filter(|l| l.para == 0).count(), 1, "the caret has one place only");
}

#[test]
fn mail_merge() {
    let mut e = ed("เรียน ");
    go(&mut e, "merge_field", json!({"name": "ชื่อ"}));
    e.insert(" ยอด ", false);
    go(&mut e, "merge_field", json!({"name": "ยอด เงิน"}));
    assert_eq!(texts(&e), ["เรียน «ชื่อ» ยอด «ยอด เงิน»"]);
    let mut f = again(&e, "merge");
    assert_eq!(go(&mut f, "merge_names", json!({})), json!(["ชื่อ", "ยอด เงิน"]));
    let m = Editor::new(f.merged(&json!({"fields": ["ชื่อ", "ยอด เงิน"], "rows": [["ก", 10], ["ข", "20"]]})).unwrap());
    assert_eq!(texts(&m), ["เรียน ก ยอด 10", "เรียน ข ยอด 20"]);
    assert_eq!(m.pages.under.len(), 2);
    assert!(!body(&m).contains("MERGEFIELD"));
}

#[test]
fn text_effects_and_paragraph_borders() {
    let mut e = ed("Hello โลก\nสอง\nสาม");
    at(&mut e, 0, 0, 9);
    e.format(&json!({"ul": "wave", "uc": "FF0000", "caps": 1, "sp": 2, "dstrike": true}));
    assert!(drawn(&e, 0).contains("HELLO"));
    e.set_sel(Pos { p: 0, c: 0 }, Pos { p: 1, c: 1 });
    e.format_para(&json!({"border": {"kind": "box", "color": "1F5FBF", "w": 1}, "shade": "EAF1FB", "tabs": [[100, "right", true]], "keepnext": true}));
    let f = again(&e, "effects");
    let r = &f.para(0).runs[0].pr;
    assert_eq!((r.ul.as_deref(), r.uc.as_deref(), r.caps, r.sp, r.dstrike), (Some("wave"), Some("FF0000"), Some(1), Some(2.0), Some(true)));
    let rects: Vec<f32> = f.pages.items(0).iter().filter_map(|i| if let Item::Rect { h, color, .. } = i { (color == "EAF1FB").then_some(*h) } else { None }).collect();
    assert_eq!(rects.len(), 2);
    // Two paragraphs with the same border share one box: four sides, the upright ones in two parts.
    let lines = f.pages.items(0).iter().filter(|i| matches!(i, Item::Line { color, .. } if color == "1F5FBF")).count();
    assert_eq!(lines, 6);
}

#[test]
fn cover_blank_page_and_rule() {
    let mut e = ed("เนื้อหา");
    at(&mut e, 0, 0, 0);
    go(&mut e, "blank", json!({}));
    assert_eq!(e.pages.under.len(), 3);
    go(&mut e, "cover", json!({"bands": [{"color": "1F5FBF", "y": 0, "h": 200}], "paras": [{"t": [["ชื่อรายงาน", {"size": 36, "b": true}]], "align": "center", "before": 200}, {"t": [["ผู้จัดทำ", {}]]}]}));
    assert_eq!(e.pages.under.len(), 4);
    assert!(drawn(&e, 0).contains("ชื่อรายงาน") && paths(&e, 0) == 1);
    let end = e.count() - 1;
    let n = e.para(end).len();
    at(&mut e, end, n, n);
    go(&mut e, "rule", json!({}));
    again(&e, "cover");
}

#[test]
fn marks_view() {
    let mut e = ed("a b\tc");
    go(&mut e, "marks", json!({"on": true}));
    let t = drawn(&e, 0);
    assert!(t.contains('·') && t.contains('¶') && t.contains('→'), "{t}");
}

#[test]
fn balancing_columns_ends() {
    // The first height tried is lower than one line, right at the top of a page.
    let mut e = ed("สั้น");
    go(&mut e, "cols", json!({"n": 3, "gap": 18, "all": true}));
    go(&mut e, "break", json!({"kind": "continuous"}));
    e.insert(&LINE.repeat(3), false);
    assert_eq!(e.pages.under.len(), 1);
    assert!(drawn(&e, 0).starts_with("สั้น"));
}

/// Commands in any order must neither panic nor hang, must undo, and must leave a file that opens the same.
#[test]
fn any_order_of_commands_holds() {
    let list: Vec<(&str, Value)> = vec![
        ("break", json!({"kind": "continuous"})), ("break", json!({"kind": "nextPage"})), ("break", json!({"kind": "oddPage"})), ("unbreak", json!({})),
        ("cols", json!({"n": 2, "gap": 24, "line": true})), ("cols", json!({"n": 3, "gap": 12, "all": true})), ("cols", json!({"n": 1})), ("cols", json!({"n": 2, "kind": "left", "gap": 20, "sel": true})),
        ("page", json!({"w": 300, "h": 260, "top": 40, "bottom": 40, "left": 40, "right": 40})), ("page", json!({"landscape": true, "all": true})), ("page", json!({"w": 595.3, "h": 841.9})),
        ("lines", json!({"mode": "page", "by": 1, "start": 1})), ("lines", json!({"mode": "none"})), ("pageborder", json!({"style": "double", "w": 1.5, "color": "FF0000"})),
        ("watermark", json!({"text": "ร่าง", "diag": true})), ("back", json!({"color": "FFF8E0"})),
        ("shape", json!({"geo": "cloud", "w": 120, "h": 80, "wrap": "square", "text": "ก"})), ("shape", json!({"geo": "rect", "w": 400, "h": 300, "wrap": "topbottom"})), ("equation", json!({"src": "a/b"})),
        ("note", json!({"end": false, "text": LINE})), ("note", json!({"end": true, "text": "ท้าย"})), ("dropcap", json!({"lines": 3})), ("caption", json!({"label": "รูปที่", "text": "x"})), ("figs", json!({"label": "รูปที่"})), ("update", json!({})),
        ("track", json!({"on": true})), ("track", json!({"on": false})), ("change", json!({"op": "accept", "all": true})), ("change", json!({"op": "reject", "all": true})), ("comment_add", json!({"text": "ดู"})),
        ("table_text", json!({"sep": "tab"})), ("text_table", json!({"sep": "tab"})), ("row_head", json!({})), ("sort", json!({"desc": true})), ("formula", json!({"fn": "SUM", "dir": "ABOVE"})), ("table_fit", json!({})),
        ("cover", json!({"paras": [{"text": "ปก"}], "bands": []})), ("blank", json!({})), ("rule", json!({"style": "dotted", "w": 1, "color": "000000"})), ("bookmark", json!({"name": "ที่หนึ่ง"})), ("merge_field", json!({"name": "ชื่อ"})),
        ("obj_set", json!({"w": 500, "h": 700, "rot": 30, "wrap": "square"})), ("obj_set", json!({"wrap": "inline"})),
    ];
    // More runs on request: SEEDS=100 bash tools.sh test any_order
    let seeds = std::env::var("SEEDS").ok().and_then(|v| v.parse().ok()).unwrap_or(8u64);
    let turn = std::sync::atomic::AtomicU64::new(1);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            s.spawn(|| loop {
                let seed = turn.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if seed > seeds {
                    return;
                }
                let mut r = seed * 7919;
                let mut next = |n: usize| {
                    r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    (r >> 33) as usize % n
                };
                let mut e = ed(&LINE.repeat(2));
                for step in 0..90 {
                    let t = std::time::Instant::now();
                    let k = next(list.len() + 14);
                    let what = match k.checked_sub(list.len()) {
                        None => {
                            // A command may say that it does not apply here.
                            let _ = e.cmd(list[k].0, &list[k].1);
                            format!("{} {}", list[k].0, list[k].1)
                        }
                        Some(0..=3) => { e.insert(&format!("{}\n", LINE.repeat(1 + next(3))), false); "insert".into() }
                        Some(4) => { e.insert_table(3, 3); "table".into() }
                        Some(5 | 6) => { e.undo(false); "undo".into() }
                        Some(7) => { e.undo(true); "redo".into() }
                        Some(8) => { e.delete(true, true); "delete".into() }
                        _ => {
                            let (p, q) = (next(e.count()), next(e.count()));
                            let (a, b) = (next(e.para(p).len() + 1), next(e.para(q).len() + 1));
                            e.set_sel(Pos { p, c: a }, if next(3) == 0 { Pos { p: q, c: b } } else { Pos { p, c: a } });
                            "move".into()
                        }
                    };
                    assert!(t.elapsed().as_secs() < 5, "seed {seed} step {step}: {what} is slow");
                    assert!(e.pages.under.len() < 400, "seed {seed} step {step}: {what} makes endless pages");
                }
                // Opening adds an empty last paragraph when the text ends in a field block, so the second round is compared.
                let f = Editor::new(docx::open(&docx::save(&e.doc).unwrap()).unwrap());
                assert_eq!(texts(&e).concat(), texts(&f).concat(), "seed {seed}");
                again(&f, &format!("any{seed}"));
                while e.undo(false) {}
            });
        }
    });
}

#[test]
fn a_comment_behind_the_last_word_covers_it() {
    let mut e = ed("มีเชิงอรรถ");
    go(&mut e, "comment_add", json!({"text": "ดู"}));
    let c = go(&mut e, "comments", json!({}));
    assert_eq!(c[0]["quote"], "เชิงอรรถ");
}

#[test]
fn a_cover_goes_without_header_and_border() {
    let mut e = ed("เนื้อหา");
    e.set_hf(&json!({"head": "หัวกระดาษ", "num": 1, "pos": "bc"}));
    go(&mut e, "pageborder", json!({"style": "single", "w": 1, "color": "FF0000"}));
    go(&mut e, "watermark", json!({"text": "ลับ"}));
    go(&mut e, "cover", json!({"paras": [{"runs": [{"text": "รายงาน"}]}], "bands": []}));
    let red = |e: &Editor, p: usize| e.pages.items(p).iter().filter(|i| matches!(i, Item::Line { color, .. } if color == "FF0000")).count();
    for e in [&e, &again(&e, "cover-plain")] {
        assert!(!drawn(e, 0).contains("หัวกระดาษ") && drawn(e, 1).contains("หัวกระดาษ"));
        assert_eq!((red(e, 0), red(e, 1)), (0, 4));
        let left: Vec<_> = e.pages.items(1).iter().filter_map(|i| if let Item::Obj { id, w, .. } = i { Some((e.pages.objs[*id].xml.to_string(), *w)) } else { None }).collect();
        assert!(left.is_empty(), "place holders left: {left:?}");
    }
    assert!(e.undo(false));
    assert!(drawn(&e, 0).contains("หัวกระดาษ"));
}

#[test]
fn a_page_break_at_the_end_leaves_no_empty_line() {
    let mut e = ed("ก");
    e.insert_special('\u{c}');
    e.insert("ข", false);
    assert_eq!(texts(&e), ["ก\u{c}", "ข"]);
    let top = |e: &Editor| e.pages.lines.iter().find(|l| l.page == 1).map(|l| (l.para, l.y)).unwrap();
    assert_eq!(top(&e), (1, crate::paginate::sections(&e.doc)[0].0.top));
    assert_eq!(top(&again(&e, "break-end")), top(&e));
    e.undo(false);
    e.undo(false);
    assert_eq!(texts(&e), ["ก"]);
}

#[test]
fn text_never_takes_over_the_change_of_a_paragraph_mark() {
    let mut e = ed("");
    go(&mut e, "track", json!({"on": true}));
    e.insert("ก\n\nข", false);
    // Enter and typing in an empty paragraph whose mark is tracked already.
    e.set_sel(Pos { p: 1, c: 0 }, Pos { p: 1, c: 0 });
    e.insert("ค\nง", false);
    let b = body(&e);
    for r in b.split("<w:rPr>").skip(1).map(|r| r.split("</w:rPr>").next().unwrap()) {
        assert!(r.matches("<w:ins ").count() < 2, "{r}");
    }
    assert!(!b.split("<w:r>").skip(1).any(|r| r.split("</w:r>").next().unwrap().contains("<w:ins ")), "{b}");
    again(&e, "track-empty");
}

#[test]
fn half_a_comment_is_not_written() {
    let mut e = ed("หนึ่ง สอง สาม");
    at(&mut e, 0, 6, 9);
    go(&mut e, "comment_add", json!({"text": "ดู"}));
    let n = e.para(0).len();
    at(&mut e, 0, 8, n);
    e.delete(true, false);
    assert!(!body(&e).contains("comment"), "{}", body(&e));
}

#[test]
fn half_a_bookmark_is_mended() {
    let mut e = ed("หนึ่ง สอง สาม");
    at(&mut e, 0, 6, 9);
    go(&mut e, "bookmark", json!({"name": "ก"}));
    // The start goes, then the same name is set elsewhere.
    at(&mut e, 0, 3, 8);
    e.delete(true, false);
    assert!(!body(&e).contains("bookmark"), "{}", body(&e));
    at(&mut e, 0, 0, 2);
    go(&mut e, "bookmark", json!({"name": "ก"}));
    let b = body(&e);
    assert_eq!((b.matches("<w:bookmarkStart").count(), b.matches("<w:bookmarkEnd").count()), (1, 1), "{b}");
    // The end goes.
    let n = e.para(0).len();
    at(&mut e, 0, 1, n);
    e.delete(true, false);
    let b = body(&e);
    assert_eq!((b.matches("<w:bookmarkStart").count(), b.matches("<w:bookmarkEnd").count()), (1, 1), "{b}");
}

#[test]
fn enter_after_a_caption_goes_back_to_normal_text() {
    let mut e = ed("รูป");
    go(&mut e, "caption", json!({"label": "รูปที่", "text": "แมว"}));
    assert_eq!(e.para(1).pr.align, Some(crate::model::Al::Center));
    e.enter();
    e.insert("เนื้อความ", false);
    assert_eq!((e.para(2).pr.align, e.para(2).text().as_str()), (None, "เนื้อความ"));
    // In the middle both halves stay a caption line.
    at(&mut e, 1, 3, 3);
    e.enter();
    assert_eq!(e.para(2).pr.align, Some(crate::model::Al::Center));
}
