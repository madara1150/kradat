use crate::editor::{Editor, Pos};
use crate::layout::Item;
use crate::model::*;
use crate::{docx, fonts, pdfgen};
use serde_json::json;
use std::rc::Rc;

pub fn load_fonts() {
    if fonts::count() > 0 {
        return;
    }
    let dir = std::env::var("KRADAT_FONTS").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../app/fonts").into());
    for (fam, stem) in [("Laksaman", "Laksaman"), ("Loma", "Loma"), ("Norasi", "Norasi"), ("Carlito", "Carlito"), ("Liberation Sans", "LiberationSans"), ("Liberation Serif", "LiberationSerif")] {
        for (b, i, names) in [(false, false, ["", "-Regular"]), (true, false, ["-Bold", "-Bold"])] {
            for n in names {
                if let Ok(d) = std::fs::read(format!("{dir}/{stem}{n}.ttf")) {
                    fonts::add(fam, b, i, d).unwrap();
                    break;
                }
            }
        }
    }
}

fn ed() -> Editor {
    load_fonts();
    Editor::new(docx::blank())
}

fn all(e: &Editor) -> Vec<String> {
    (0..e.count()).map(|p| e.para(p).text()).collect()
}

const LONG: &str = "มหาวิทยาลัยกำหนดหลักเกณฑ์การเบิกจ่ายเงินสวัสดิการสำหรับบุคลากรที่ปฏิบัติงานนอกสถานที่ โดยให้ผู้บังคับบัญชาชั้นต้นเป็นผู้พิจารณาอนุมัติตามระเบียบที่เกี่ยวข้อง และให้ส่งหลักฐานภายในสามสิบวันนับแต่วันที่เดินทางกลับ ";

#[test]
fn type_wrap_and_undo() {
    let mut e = ed();
    for c in "สวัสดี".chars() {
        e.insert(&c.to_string(), true);
    }
    assert_eq!(all(&e), ["สวัสดี"]);
    e.undo(false);
    assert_eq!(all(&e), [""]);
    e.undo(true);
    assert_eq!(all(&e), ["สวัสดี"]);
    e.insert(&LONG.repeat(3), false);
    assert!(e.pages.lines.len() > 4, "wraps");
    for l in &e.pages.lines {
        let line = &l.lay.lines[l.li];
        assert!(*line.xs.last().unwrap() <= l.cx.1 - l.cx.0 + 8.0, "line fits the column");
        // Never break inside a caret cluster, and no line starts with a mark.
        let c = &l.lay.cls[line.k0];
        assert!(!crate::thai::is_mark(l.lay.chars[c.c0]));
    }
}

#[test]
fn backspace_removes_one_mark() {
    let mut e = ed();
    e.insert("ที่", false);
    e.delete(true, false);
    assert_eq!(all(&e), ["ที"]);
    e.move_caret("left", false);
    assert_eq!(e.head, Pos { p: 0, c: 0 });
    e.delete(false, false);
    assert_eq!(all(&e), [""]);
}

#[test]
fn vowel_after_tone_is_reordered() {
    let mut e = ed();
    for c in "ท\u{0e48}\u{0e35}นี่".chars() {
        e.insert(&c.to_string(), true);
    }
    assert_eq!(all(&e), ["ที่นี่"]);
    assert_eq!(e.head.c, 6);
}

#[test]
fn paragraphs_merge_and_split() {
    let mut e = ed();
    e.insert("หนึ่ง\nสอง\nสาม", false);
    assert_eq!(all(&e), ["หนึ่ง", "สอง", "สาม"]);
    e.set_sel(Pos { p: 0, c: 2 }, Pos { p: 2, c: 1 });
    e.delete(true, false);
    assert_eq!(all(&e), ["หนาม"]);
    e.undo(false);
    e.set_sel(Pos { p: 1, c: 0 }, Pos { p: 1, c: 0 });
    e.delete(true, false);
    assert_eq!(all(&e), ["หนึ่งสอง", "สาม"]);
}

#[test]
fn caret_hit_round_trip() {
    let mut e = ed();
    e.insert(&LONG.repeat(2), false);
    e.format_para(&json!({"align": "thai"}));
    let n = e.para(0).len();
    let text: Vec<char> = e.para(0).text().chars().collect();
    for c in 0..n {
        if c > 0 && crate::thai::joins(text[c - 1], text[c]) || c > 0 && text[c - 1] == ' ' || text[c] == ' ' {
            continue;
        }
        let (x, y, h, page) = e.caret_box(Pos { p: 0, c });
        assert_eq!(e.hit(page, x + 0.2, y + h / 2.0), Pos { p: 0, c }, "char {c} {:?}", text[c]);
    }
}

#[test]
fn docx_round_trip() {
    let mut e = ed();
    e.insert("หัวเรื่อง\nเนื้อหา <&> ทดสอบ\nรายการ", false);
    e.set_sel(Pos { p: 0, c: 0 }, Pos { p: 0, c: 0 });
    e.format_para(&json!({"style": "Heading1"}));
    e.set_sel(Pos { p: 1, c: 0 }, Pos { p: 1, c: 7 });
    e.format(&json!({"b": true, "color": "C00000", "hl": "FFFF00", "size": 20}));
    e.set_sel(Pos { p: 2, c: 0 }, Pos { p: 2, c: 0 });
    e.format_para(&json!({"list": 9003}));
    e.insert_table(2, 3);
    e.insert("ช่องแรก", false);
    let bytes = docx::save(&e.doc).unwrap();
    std::fs::write("/tmp/kd.docx", &bytes).unwrap();
    let d = docx::open(&bytes).unwrap();
    let f = Editor::new(d);
    assert_eq!(all(&f), all(&e));
    assert_eq!(f.para(0).pr.style.as_deref(), Some("Heading1"));
    let r = &f.para(1).runs[0].pr;
    assert_eq!((r.b, r.b_cs, r.size, r.size_cs, r.color.as_deref(), r.hl.as_deref()), (Some(true), Some(true), Some(20.0), Some(20.0), Some("C00000"), Some("FFFF00")));
    assert_eq!(f.para(2).pr.num, Some((9003, 0)));
    let labels: Vec<String> = f.pages.over[0].iter().filter_map(|i| if let Item::Text { s, .. } = i { Some(s.clone()) } else { None }).collect();
    assert_eq!(labels, ["๑."]);
    // Saving again changes nothing.
    let again = docx::unzip(&docx::save(&f.doc).unwrap()).unwrap();
    let first = docx::unzip(&bytes).unwrap();
    assert_eq!(String::from_utf8_lossy(&again["word/document.xml"]), String::from_utf8_lossy(&first["word/document.xml"]));
}

#[test]
fn unknown_content_survives() {
    load_fonts();
    let mut e = ed();
    e.insert("x", false);
    let mut parts = docx::unzip(&docx::save(&e.doc).unwrap()).unwrap();
    let body = r#"<w:p><w:pPr><w:keepNext/><w:pBdr><w:top w:val="single"/></w:pBdr></w:pPr><w:bookmarkStart w:id="1" w:name="a"/><w:r><w:rPr><w:emboss/></w:rPr><w:t>ก่อน</w:t></w:r><w:hyperlink r:id="rId9"><w:r><w:t>ลิงก์</w:t></w:r></w:hyperlink><w:r><w:footnoteReference w:id="2"/></w:r><w:bookmarkEnd w:id="1"/></w:p><w:sdt><w:sdtPr/><w:sdtContent><w:p><w:r><w:t>สารบัญ</w:t></w:r></w:p></w:sdtContent></w:sdt>"#;
    let xml = String::from_utf8_lossy(&parts["word/document.xml"]).replace("<w:body>", &format!("<w:body>{body}"));
    parts.insert("word/document.xml".into(), Rc::new(xml.into_bytes()));
    parts.insert("word/footnotes.xml".into(), Rc::new(b"<keep/>".to_vec()));
    let mut e = Editor::new(docx::open(&docx::zip_parts(&parts).unwrap()).unwrap());
    e.set_sel(Pos { p: 0, c: 1 }, Pos { p: 0, c: 1 });
    e.insert("!", true);
    let out = docx::unzip(&docx::save(&e.doc).unwrap()).unwrap();
    let x = String::from_utf8_lossy(&out["word/document.xml"]);
    for want in ["<w:keepNext/><w:pBdr><w:top w:val=\"single\"/></w:pBdr>", "<w:bookmarkStart w:id=\"1\" w:name=\"a\"/>", "<w:emboss/>", "<w:hyperlink r:id=\"rId9\"><w:r><w:t xml:space=\"preserve\">ลิงก์</w:t></w:r></w:hyperlink>", "<w:footnoteReference w:id=\"2\"/>", "<w:sdt><w:sdtPr/><w:sdtContent><w:p><w:r><w:t>สารบัญ</w:t></w:r></w:p></w:sdtContent></w:sdt>"] {
        assert!(x.contains(want), "lost {want}\n{x}");
    }
    assert_eq!(out["word/footnotes.xml"].as_slice(), b"<keep/>");
}

#[test]
fn new_table_keeps_the_selected_text() {
    let mut e = ed();
    e.insert("ข้อความเดิม", false);
    e.set_sel(Pos::default(), Pos { p: 0, c: 11 });
    e.insert_table(2, 2);
    assert!(all(&e).iter().any(|t| t == "ข้อความเดิม"));
}

#[test]
fn table_editing() {
    let mut e = ed();
    e.insert_table(2, 2);
    e.insert("a", false);
    e.tab(false);
    e.insert("b", false);
    e.tab(false);
    e.tab(false);
    e.tab(false);
    let Block::T(t) = &e.doc.blocks[0] else { panic!() };
    assert_eq!(t.rows.len(), 3);
    e.table_op("colright").unwrap();
    e.table_op("delrow").unwrap();
    let Block::T(t) = &e.doc.blocks[0] else { panic!() };
    assert_eq!((t.rows.len(), t.cols.len()), (2, 3));
    e.table_op("deltable").unwrap();
    assert!(e.doc.blocks.iter().all(|b| matches!(b, Block::P(_))));
}

#[test]
fn tall_row_splits_and_nothing_is_lost() {
    let mut e = ed();
    e.insert_table(1, 2);
    e.insert(&"บรรทัด\n".repeat(80), false);
    assert!(e.pages.under.len() >= 2);
    assert_eq!(e.pages.lines.len(), e.count(), "every paragraph is placed once");
    for l in &e.pages.lines {
        assert!(l.y + l.lay.lines[l.li].h <= e.doc.page.h - e.doc.page.bottom + 1.0);
    }
}

#[test]
fn pdf_export() {
    let mut e = ed();
    e.insert(&format!("{LONG}\nน้ำใจ ผู้ที่ปั่นป่วน ญี่ปุ่น ฐานะ กตัญญู abc fi 123"), false);
    e.format_para(&json!({"align": "justify"}));
    let pages: Vec<pdfgen::PageItems> = (0..e.pages.under.len()).map(|i| (e.doc.page.w, e.doc.page.h, e.pages.items(i))).collect();
    let b = pdfgen::write(&pages, "ทดสอบ", &|_| None).unwrap();
    assert!(b.starts_with(b"%PDF"));
    std::fs::write("/tmp/kd.pdf", b).unwrap();
}

#[test]
fn find_replace_and_tools() {
    let mut e = ed();
    e.insert("แมว Cat แมว 123", false);
    assert_eq!(e.find("cat", false).len(), 1);
    assert_eq!(e.replace_all("แมว", "สุนัข", false), 2);
    assert_eq!(all(&e), ["สุนัข Cat สุนัข 123"]);
    e.transform("thaidigits");
    assert_eq!(all(&e), ["สุนัข Cat สุนัข ๑๒๓"]);
}

#[test]
fn wrong_keyboard_language_since_last_space() {
    let _ = ed();
    let mut d = crate::Doc::from_text("ที่นี่ l;ylfu");
    d.nav("docend", false);
    assert_eq!(d.transform("layout"), 1);
    d.insert("!", true);
    assert_eq!(d.text(), "ที่นี่ สวัสดี!");
    assert_eq!(crate::Doc::from_text("").transform("layout"), 0);
}

fn reopen(e: &Editor) -> Editor {
    Editor::new(docx::open(&docx::save(&e.doc).unwrap()).unwrap())
}

fn drawn(e: &Editor, page: usize) -> String {
    e.pages.items(page).iter().filter_map(|i| if let Item::Text { s, .. } = i { Some(s.as_str()) } else { None }).collect()
}

#[test]
fn header_footer_round_trip() {
    let mut e = ed();
    e.insert("หนึ่ง", false);
    e.insert_special('\u{c}');
    e.insert("สอง", false);
    e.set_hf(&json!({"head": "บริษัท <ก>", "headAl": "right", "foot": "", "footAl": "left", "num": 3, "pos": "tc", "skip1": true}));
    assert!(!drawn(&e, 0).contains("บริษัท"));
    assert!(drawn(&e, 1).contains("บริษัท") && drawn(&e, 1).contains('๒'));
    let mut f = reopen(&e);
    assert_eq!(f.hf(), e.hf());
    assert_eq!(f.hf()["rich"], false);
    assert_eq!(drawn(&f, 1).replace(' ', ""), drawn(&e, 1).replace(' ', ""));
    f.set_hf(&json!({"head": "", "foot": "", "num": 0}));
    assert!(!docx_body(&f).contains("headerReference"));
}

fn docx_body(e: &Editor) -> String {
    String::from_utf8_lossy(&docx::unzip(&docx::save(&e.doc).unwrap()).unwrap()["word/document.xml"]).into_owned()
}

#[test]
fn links() {
    let mut e = ed();
    e.insert("ดูที่ เว็บ นะ", false);
    e.set_sel(Pos { p: 0, c: 6 }, Pos { p: 0, c: 10 });
    e.set_link("https://a.example/?x=1&y=2", "");
    assert_eq!(all(&e), ["ดูที่ เว็บ นะ"]);
    let mut f = reopen(&e);
    f.set_sel(Pos { p: 0, c: 7 }, Pos { p: 0, c: 7 });
    assert_eq!(f.link().as_deref(), Some("https://a.example/?x=1&y=2"));
    // A second link in a reopened file must not take over the first one.
    f.set_sel(Pos { p: 0, c: 13 }, Pos { p: 0, c: 13 });
    f.set_link("https://b.example/", "บี");
    let mut g = reopen(&f);
    g.set_sel(Pos { p: 0, c: 7 }, Pos { p: 0, c: 7 });
    assert_eq!(g.link().as_deref(), Some("https://a.example/?x=1&y=2"));
    g.set_link("", "");
    assert_eq!(g.link(), None);
    g.set_sel(Pos { p: 0, c: 14 }, Pos { p: 0, c: 14 });
    assert_eq!(g.link().as_deref(), Some("https://b.example/"));
}

#[test]
fn second_picture_keeps_the_first() {
    let png = |c: u8| {
        let mut b = std::io::Cursor::new(vec![]);
        image::RgbImage::from_pixel(4, 4, image::Rgb([c, 0, 0])).write_to(&mut b, image::ImageFormat::Png).unwrap();
        b.into_inner()
    };
    let mut e = ed();
    e.insert_image(png(1)).unwrap();
    e.insert_image(png(2)).unwrap();
    e.set_sel(Pos { p: 0, c: 0 }, Pos { p: 0, c: 1 });
    e.delete_sel();
    let mut f = reopen(&e);
    f.insert_image(png(3)).unwrap();
    let g = reopen(&f);
    let pics: Vec<Vec<u8>> = g.para(0).runs.iter().filter_map(|r| match r.obj.as_ref()?.kind { ObjKind::Image { media } => Some(g.doc.media[media].bytes.to_vec()), _ => None }).collect();
    assert_eq!(pics.len(), 2);
    assert!(pics.contains(&png(2)) && pics.contains(&png(3)));
}

#[test]
fn contents() {
    let mut e = ed();
    assert!(e.toc("insert").is_err());
    e.insert("บทนำ\nเนื้อหา", false);
    e.insert_special('\u{c}');
    e.insert("\nบทที่ 2", false);
    let last = e.count() - 1;
    for p in [0, last] {
        e.set_sel(Pos { p, c: 0 }, Pos { p, c: 0 });
        e.format_para(&json!({"style": "Heading1"}));
    }
    e.set_sel(Pos::default(), Pos::default());
    e.toc("insert").unwrap();
    assert!(e.has_toc() && drawn(&e, 0).contains("บทที่ 22"), "{}", drawn(&e, 0));
    assert!(e.pages.items(0).iter().filter(|i| matches!(i, Item::Rect { w, .. } if *w == 1.0)).count() > 40);
    let mut f = reopen(&e);
    assert!(f.has_toc() && drawn(&f, 0) == drawn(&e, 0));
    f.toc("update").unwrap();
    assert_eq!(f.doc.blocks.iter().filter(|b| matches!(b, Block::Raw(_))).count(), 1);
    f.toc("remove").unwrap();
    assert!(!f.has_toc());
}

#[test]
fn merge_and_split_cells() {
    let mut e = ed();
    e.insert_table(3, 3);
    for i in 0..9 {
        e.insert(&i.to_string(), false);
        if i < 8 {
            e.tab(false);
        }
    }
    let p = |e: &Editor, t: &str| all(e).iter().position(|x| x == t).unwrap();
    let (a, b) = (p(&e, "0"), p(&e, "4"));
    e.set_sel(Pos { p: a, c: 0 }, Pos { p: b, c: 1 });
    e.merge_cells().unwrap();
    let mut f = reopen(&e);
    let Block::T(t) = &f.doc.blocks[0] else { panic!() };
    assert_eq!((t.rows[0].cells.len(), t.rows[1].cells.len(), t.rows[0].cells[0].span, t.rows[0].cells[0].vmerge, t.rows[1].cells[0].vmerge), (2, 2, 2, 1, 2));
    assert_eq!(t.rows[0].cells[0].paras.len(), 4);
    // The covered lower cell never gets the caret.
    let at = f.index_of_cell(0, 1, 0);
    f.set_sel(Pos { p: at, c: 0 }, Pos { p: at, c: 0 });
    assert_eq!(f.para(f.head.p).text(), "4");
    assert!(f.table_op("rowbelow").is_err());
    f.split_cell().unwrap();
    let Block::T(t) = &f.doc.blocks[0] else { panic!() };
    assert!(t.rows.iter().all(|r| r.cells.len() == 3 && r.cells.iter().all(|c| c.span == 1 && c.vmerge == 0)));
    f.table_look("none", 0.0).unwrap();
    f.table_look("width", 50.0).unwrap();
    let g = reopen(&f);
    let Block::T(t) = &g.doc.blocks[0] else { panic!() };
    assert!(t.border.is_none() && (t.cols[0] - 50.0).abs() < 0.1);
}

#[test]
fn painter_and_rich_text() {
    let mut e = ed();
    e.paste_rich(&json!([{"t": [["หัว", {"b": true, "size": 30}]], "align": "center"}, {"t": [["ข้อ", {}]], "list": 9002}, {"rows": [[[{"t": [["ก", {}]]}], [{"t": [["ข", {}]]}]]]}, {"t": [["ท้าย", {}]]}]));
    assert_eq!(all(&e), ["หัว", "ข้อ", "ก", "ข", "ท้าย"]);
    assert_eq!(e.para(1).pr.num, Some((9002, 0)));
    e.set_sel(Pos { p: 0, c: 0 }, Pos { p: 0, c: 3 });
    e.pick_format();
    e.set_sel(Pos { p: 4, c: 0 }, Pos { p: 4, c: 4 });
    e.put_format();
    let q = e.para(4);
    assert_eq!((q.pr.align, q.runs[0].pr.size, q.runs[0].pr.b), (Some(Al::Center), Some(30.0), Some(true)));
    e.copy();
    let h = e.clip_html();
    assert!(h.contains("font-weight:bold") && h.contains("ท้าย") && h.contains("text-align:center"), "{h}");
}

#[test]
fn caret_inside_a_word_formats_the_word() {
    let mut e = ed();
    e.insert("one two", false);
    e.set_sel(Pos { p: 0, c: 5 }, Pos { p: 0, c: 5 });
    e.format(&json!({"size": 30}));
    let q: Vec<_> = e.para(0).runs.iter().map(|r| (r.text.as_str(), r.pr.size)).collect();
    assert_eq!(q, [("one ", None), ("two", Some(30.0))]);
    assert_eq!(e.head, Pos { p: 0, c: 5 });
    // At the end of a word only what is typed next changes.
    e.set_sel(Pos { p: 0, c: 7 }, Pos { p: 0, c: 7 });
    e.format(&json!({"size": 12}));
    e.insert("x", true);
    assert_eq!(e.para(0).runs.last().unwrap().pr.size, Some(12.0));
}
