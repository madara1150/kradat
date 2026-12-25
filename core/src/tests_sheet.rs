//! What the ribbon of the sheet part does, through a saved file and back where the file must carry it.
use crate::sheet::{extra::*, Book};
use serde_json::{json, Value};

fn fill(rows: &[&[&str]]) -> Book {
    let mut b = Book::new().unwrap();
    for (r, row) in rows.iter().enumerate() {
        for (c, t) in row.iter().enumerate() {
            if !t.is_empty() {
                b.input(0, r as i32 + 1, c as i32 + 1, t).unwrap();
            }
        }
    }
    b
}
fn shop() -> Book {
    fill(&[
        &["สาขา", "สินค้า", "จำนวน", "ราคา"],
        &["กรุงเทพ", "ปากกา", "10", "12"],
        &["เชียงใหม่", "สมุด", "5", "30"],
        &["กรุงเทพ", "สมุด", "7", "30"],
        &["ขอนแก่น", "ปากกา", "20", "12"],
        &["เชียงใหม่", "ปากกา", "3", "12"],
    ])
}
fn op(b: &mut Book, n: &str, r: R4, v: Value) -> Value {
    b.op(n, 0, r, &v).unwrap_or_else(|e| panic!("{n}: {e}"))
}
fn again(b: &Book) -> Book {
    Book::open(&b.save().unwrap(), "x").unwrap()
}
fn shown(b: &Book, a: i32, z: i32) -> Vec<i32> {
    b.sizes(0, true, a, z).iter().enumerate().filter(|x| *x.1 > 0.0).map(|x| a + x.0 as i32).collect()
}
fn col(b: &Book, c: i32, a: i32, z: i32) -> String {
    (a..=z).map(|r| b.text(0, r, c)).collect::<Vec<_>>().join(" ")
}

#[test]
fn one_undo_for_one_command() {
    let mut b = shop();
    op(&mut b, "sort", [1, 1, 6, 4], json!({"keys": [[1, false], [3, true]], "head": true}));
    assert_eq!(col(&b, 3, 2, 6), "10 7 20 5 3");
    op(&mut b, "undo", [1; 4], Value::Null);
    assert_eq!(col(&b, 3, 2, 6), "10 5 7 20 3");
    op(&mut b, "redo", [1; 4], Value::Null);
    assert_eq!(col(&b, 3, 2, 6), "10 7 20 5 3");
    op(&mut b, "undo", [1; 4], Value::Null);
    op(&mut b, "table_add", [2, 2, 2, 2], json!({}));
    op(&mut b, "undo", [1; 4], Value::Null);
    assert_eq!(b.extra(0)["tables"], json!([]));
    // A command that fails leaves nothing behind, and nothing to undo.
    let n = b.save().unwrap().len();
    assert!(b.op("subtotal", 0, [1, 1, 6, 4], &json!({"by": 1, "fn": 9, "cols": []})).is_err());
    assert_eq!(b.save().unwrap().len(), n);
    for _ in 0..24 {
        op(&mut b, "undo", [1; 4], Value::Null);
    }
    assert_eq!(b.info()["undo"], json!(false));
    assert_eq!(b.text(0, 1, 1), "");
}

#[test]
fn filters() {
    let mut b = shop();
    op(&mut b, "filter", [3, 2, 3, 2], Value::Null);
    assert_eq!(b.extra(0)["filter"]["r"], json!([1, 1, 6, 4]));
    let v = b.ask("filter_vals", 0, [1; 4], &json!({"col": 1})).unwrap();
    // Thai dictionary order: เชียงใหม่ sorts under ช.
    assert_eq!(v["vals"], json!([["กรุงเทพ", 2, true], ["ขอนแก่น", 1, true], ["เชียงใหม่", 2, true]]));
    op(&mut b, "filter_set", [1; 4], json!({"col": 1, "crit": {"t": "values", "v": ["กรุงเทพ"], "blank": false}}));
    assert_eq!(shown(&b, 1, 7), [1, 2, 4, 7]);
    op(&mut b, "filter_set", [1; 4], json!({"col": 3, "crit": {"t": "custom", "a": ["greaterThan", "8"], "b": null, "and": false}}));
    assert_eq!(shown(&b, 1, 7), [1, 2, 7]);
    let mut c = again(&b);
    assert_eq!(c.extra(0)["filter"], b.extra(0)["filter"]);
    assert_eq!(shown(&c, 1, 7), [1, 2, 7]);
    op(&mut c, "filter_clear", [1; 4], Value::Null);
    assert_eq!(shown(&c, 1, 7), [1, 2, 3, 4, 5, 6, 7]);
    op(&mut c, "filter_set", [1; 4], json!({"col": 3, "crit": {"t": "top", "n": 2, "percent": false, "bottom": false}}));
    assert_eq!(shown(&c, 1, 6), [1, 2, 5]);
    op(&mut c, "filter_set", [1; 4], json!({"col": 3, "crit": {"t": "average", "above": false}}));
    assert_eq!(shown(&c, 1, 6), [1, 3, 4, 6]);
    op(&mut c, "filter", [3, 2, 3, 2], Value::Null);
    assert_eq!(shown(&c, 1, 6).len(), 6);
    assert!(c.extra(0)["filter"].is_null());
}

#[test]
fn tables() {
    let mut b = shop();
    op(&mut b, "table_add", [2, 2, 2, 2], json!({"style": "TableStyleMedium2"}));
    assert_eq!(b.extra(0)["tables"][0]["r"], json!([1, 1, 6, 4]));
    let v = b.view(0, [1, 1, 3, 1], false).unwrap();
    let fill = |v: &Value, i: usize| v["styles"][v["cells"][i][1].as_u64().unwrap() as usize]["fill"].clone();
    assert!(fill(&v, 0).is_string() && fill(&v, 1).is_string() && fill(&v, 2).is_null());
    // Typing below makes the table longer.
    b.input(0, 7, 1, "ภูเก็ต").unwrap();
    assert_eq!(b.extra(0)["tables"][0]["r"], json!([1, 1, 7, 4]));
    b.input(0, 7, 3, "4").unwrap();
    // A second heading with the same text gets its own.
    b.input(0, 1, 5, "ราคา").unwrap();
    assert_eq!(b.text(0, 1, 5), "ราคา2");
    op(&mut b, "table_set", [1; 4], json!({"i": 0, "total": true, "name": "ขาย"}));
    assert_eq!(b.text(0, 8, 3), "49");
    let mut c = again(&b);
    assert_eq!(c.extra(0)["tables"], b.extra(0)["tables"]);
    op(&mut c, "table_set", [1; 4], json!({"i": 0, "total": false}));
    assert_eq!(c.text(0, 8, 3), "");
    op(&mut c, "table_del", [1; 4], json!(0));
    let v = c.view(0, [1, 1, 3, 1], false).unwrap();
    assert!(fill(&v, 0).is_string() && fill(&v, 2).is_null());
    assert_eq!(c.extra(0)["tables"], json!([]));
}

#[test]
fn rules_for_input() {
    let mut b = shop();
    op(&mut b, "dv_set", [2, 6, 20, 6], json!({"kind": "list", "f1": "ใช่, ไม่ใช่"}));
    op(&mut b, "dv_set", [2, 7, 20, 7], json!({"kind": "list", "f1": "=$A$2:$A$4"}));
    op(&mut b, "dv_set", [2, 8, 20, 8], json!({"kind": "whole", "op": "between", "f1": "1", "f2": "=$C$2", "emsg": "ผิด"}));
    op(&mut b, "dv_set", [2, 9, 20, 9], json!({"kind": "custom", "f1": "=COUNTIF($I$2:$I$20,I2)=1"}));
    op(&mut b, "dv_set", [2, 10, 20, 10], json!({"kind": "date", "op": "greaterThan", "f1": "1/1/2569"}));
    let mut b = again(&b);
    let mut bad = |r: i32, c: i32, t: &str| !b.ask("check", 0, [r, c, r, c], &json!(t)).unwrap().is_null();
    assert!(!bad(2, 6, "ใช่") && bad(2, 6, "อาจจะ"));
    assert!(!bad(5, 7, "เชียงใหม่") && bad(5, 7, "ยะลา"));
    assert!(!bad(2, 8, "10") && bad(2, 8, "11") && bad(2, 8, "1.5") && bad(2, 8, "ก"));
    assert!(!bad(2, 10, "24/12/2569") && bad(2, 10, "24/12/2568"));
    b.input(0, 2, 9, "X1").unwrap();
    assert!(!b.ask("check", 0, [3, 9, 3, 9], &json!("X1")).unwrap().is_null());
    assert!(b.ask("check", 0, [3, 9, 3, 9], &json!("X2")).unwrap().is_null());
    assert_eq!(b.ask("dv", 0, [4, 7, 4, 7], &Value::Null).unwrap()["items"], json!(["กรุงเทพ", "เชียงใหม่", "กรุงเทพ"]));
    b.input(0, 4, 6, "ผิด").unwrap();
    assert_eq!(b.ask("invalid", 0, [1; 4], &Value::Null).unwrap(), json!([[4, 6]]));
    // Rules follow their cells.
    op(&mut b, "inscol", [1, 1, 1, 1], Value::Null);
    let d = b.ask("dv", 0, [4, 8, 4, 8], &Value::Null).unwrap();
    assert_eq!(d["rule"]["f1"], json!("$B$2:$B$4"));
    op(&mut b, "dv_del", [5, 7, 6, 7], Value::Null);
    assert!(b.ask("dv", 0, [5, 7, 5, 7], &Value::Null).unwrap().is_null());
    assert!(!b.ask("dv", 0, [4, 7, 4, 7], &Value::Null).unwrap().is_null());
}

#[test]
fn data_tools() {
    let mut b = fill(&[&["ก,ข"], &["\"x,y\",007"], &["1,2,3"]]);
    assert_eq!(op(&mut b, "textcols", [1, 1, 3, 1], json!({"seps": ","})), json!(3));
    assert_eq!((b.text(0, 1, 2), b.text(0, 2, 1), b.text(0, 2, 2), b.text(0, 3, 3)), ("ข".into(), "x,y".into(), "007".into(), "3".into()));

    let mut b = shop();
    assert_eq!(op(&mut b, "dedup", [1, 1, 6, 4], json!({"cols": [1], "head": true})), json!([2, 3]));
    assert_eq!(col(&b, 1, 1, 6), "สาขา กรุงเทพ เชียงใหม่ ขอนแก่น  ");

    let mut b = fill(&[&["1000", "=A1*1.07+5"]]);
    let x = op(&mut b, "goal", [1, 2, 1, 2], json!({"by": [1, 1], "value": 2145}));
    assert!((x.as_f64().unwrap() - 2000.0).abs() < 1e-3, "{x}");
    assert_eq!(b.text(0, 1, 2), "2145");
    b.input(0, 1, 2, "=A1*A1").unwrap();
    assert!(b.op("goal", 0, [1, 2, 1, 2], &json!({"by": [1, 1], "value": -4})).is_err());
    assert_eq!(b.text(0, 1, 1), "2000");

    let mut b = fill(&[&["31/1/2026", "2", "0.1"]]);
    op(&mut b, "series", [1, 1, 4, 1], json!({"kind": "month", "step": 1, "down": true}));
    let m = |s: &str| s.split('/').map(|x| x.parse::<i32>().unwrap()).collect::<Vec<_>>();
    assert_eq!(m(&b.text(0, 2, 1))[..2], [28, 2]);
    assert_eq!(m(&b.text(0, 3, 1))[..2], [31, 3]);
    op(&mut b, "series", [1, 2, 1, 2], json!({"kind": "growth", "step": 2, "stop": 20, "down": true}));
    assert_eq!(col(&b, 2, 1, 5), "2 4 8 16 ");
    op(&mut b, "series", [1, 3, 4, 3], json!({"kind": "linear", "step": 0.1, "down": true}));
    assert_eq!(col(&b, 3, 1, 4), "0.1 0.2 0.3 0.4");

    let mut b = fill(&[&["cat", "Cat dog", "=\"cat\""], &["a*b", "category"]]);
    assert_eq!(b.find(0, &json!({"q": "CAT"})).len(), 4);
    assert_eq!(b.find(0, &json!({"q": "cat", "whole": true})).len(), 2);
    assert_eq!(b.find(0, &json!({"q": "cat", "case": true})).len(), 3);
    assert_eq!(b.find(0, &json!({"q": "c?t*dog"})).len(), 1);
    assert_eq!(op(&mut b, "replace", [1; 4], json!({"q": "cat", "to": "แมว"})), json!(4));
    assert_eq!((b.text(0, 1, 2), b.text(0, 1, 3)), ("แมว dog".into(), "แมว".into()));
}

#[test]
fn subtotals_and_groups() {
    let mut b = shop();
    op(&mut b, "sort", [1, 1, 6, 4], json!({"keys": [[1, false]], "head": true}));
    op(&mut b, "subtotal", [2, 1, 2, 1], json!({"by": 1, "fn": 9, "cols": [3]}));
    assert_eq!(col(&b, 1, 2, 10), "กรุงเทพ กรุงเทพ กรุงเทพ รวม ขอนแก่น ขอนแก่น รวม เชียงใหม่ เชียงใหม่ เชียงใหม่ รวม รวมทั้งหมด");
    assert_eq!((b.text(0, 4, 3), b.text(0, 10, 3)), ("17".into(), "45".into()));
    let b2 = again(&b);
    assert_eq!(b2.extra(0)["rows"], b.extra(0)["rows"]);
    op(&mut b, "fold", [1; 4], json!([true, 2, 3, true]));
    assert_eq!(shown(&b, 1, 4), [1, 4]);
    op(&mut b, "subtotal_del", [2, 1, 2, 1], Value::Null);
    assert_eq!(col(&b, 3, 2, 7), "10 7 20 5 3 ");
    assert_eq!(b.extra(0)["rows"], json!({}));
}

#[test]
fn summary_follows_the_data() {
    let mut b = shop();
    let t = op(&mut b, "pivot", [2, 2, 2, 2], json!({"rows": [1], "col": 2, "val": 3, "fn": "SUM"})).as_u64().unwrap() as u32;
    let row = |b: &Book, r: i32| (1..=4).map(|c| b.text(t, r, c)).collect::<Vec<_>>().join("|");
    assert_eq!(row(&b, 3), "สาขา|ปากกา|สมุด|รวม");
    assert_eq!(row(&b, 4), "กรุงเทพ|10|7|17");
    assert_eq!(row(&b, 7), "รวมทั้งหมด|33|12|45");
    b.input(0, 2, 3, "11").unwrap();
    assert_eq!(row(&b, 4), "กรุงเทพ|11|7|18");
    assert_eq!(b.info()["sheets"][t as usize]["name"], json!("สรุป"));
}

#[test]
fn charts_through_a_file() {
    crate::tests::load_fonts();
    let mut b = shop();
    let id = op(&mut b, "chart_add", [1, 2, 4, 3], json!({"kind": "col", "at": [8, 1, 0, 0]})).as_u64().unwrap() as u32;
    let c = b.extra(0)["charts"][0].clone();
    assert_eq!(c["title"], json!("จำนวน"));
    assert_eq!(c["ser"][0]["vals"]["r"], json!([2, 3, 4, 3]));
    let v: Value = serde_json::from_str(&b.chart_view(0, id, 520.0, 320.0)).unwrap();
    assert_eq!(v["hits"].as_array().unwrap().len(), 3);
    for k in ["bar", "line", "area", "pie", "doughnut", "scatter", "radar"] {
        op(&mut b, "chart_set", [1; 4], json!({"id": id, "kind": k}));
        let v: Value = serde_json::from_str(&b.chart_view(0, id, 520.0, 320.0)).unwrap();
        assert!(v["items"].as_array().unwrap().len() > 5, "{k}");
        let d = again(&b);
        let e = d.extra(0)["charts"][0].clone();
        assert_eq!((&e["kind"], &e["ser"][0]["vals"], &e["title"]), (&json!(k), &c["ser"][0]["vals"], &json!("จำนวน")), "{k}");
        assert!(d.lost.is_empty());
    }
    // Rows put in above the data move the chart's cells and the chart.
    op(&mut b, "insrow", [1, 1, 2, 1], Value::Null);
    let e = b.extra(0)["charts"][0].clone();
    assert_eq!((&e["ser"][0]["vals"]["r"], &e["at"][0]), (&json!([4, 3, 6, 3]), &json!(10.0)));
}

#[test]
fn notes_page_and_protection() {
    crate::tests::load_fonts();
    let mut b = shop();
    op(&mut b, "note", [2, 2, 2, 2], json!({"who": "ก", "text": "ดูก่อน"}));
    op(&mut b, "link", [3, 1, 3, 1], json!({"target": "example.com"}));
    op(&mut b, "page", [1; 4], json!({"land": true, "paper": 8, "head": "&Cหน้า &P/&N", "trows": [1, 1], "area": [1, 1, 5, 3], "grid": true}));
    op(&mut b, "break", [4, 1, 4, 1], Value::Null);
    op(&mut b, "fx", [2, 1, 2, 1], json!({"by": 2}));
    op(&mut b, "fx", [2, 3, 6, 3], json!({"locked": false}));
    op(&mut b, "sheetcolor", [1; 4], json!("#FF0000"));
    let salt: Vec<u8> = (0..16).collect();
    op(&mut b, "protect", [1; 4], json!({"pw": "ลับ", "salt": salt, "allow": ["formatCells"]}));
    let mut c = again(&b);
    let (x, y) = (b.extra(0), c.extra(0));
    for k in ["notes", "page", "links", "protect"] {
        assert_eq!(x[k], y[k], "{k}");
    }
    assert_eq!(c.info()["sheets"][0]["color"], json!("#FF0000"));
    assert!(c.input(0, 1, 1, "x").is_err());
    c.input(0, 2, 3, "99").unwrap();
    c.op("style", 0, [1; 4], &json!(["font.b", "true"])).unwrap();
    assert!(c.op("delrow", 0, [2, 1, 2, 1], &Value::Null).is_err());
    assert!(c.op("unprotect", 0, [1; 4], &json!("ผิด")).is_err());
    op(&mut c, "unprotect", [1; 4], json!("ลับ"));
    c.input(0, 1, 1, "x").unwrap();
    // A page break after three rows, inside the print area.
    assert_eq!(c.pages(0, "f", "1/1/2569 10:00").len(), 2);
    assert_eq!(crate::sheet::header("&L&P&Cหน้า &P/&N&R&\"Arial,Bold\"&12&A && B", 2, 5, "f", "ก", ""), ["2".to_string(), "หน้า 2/5".into(), "ก & B".into()]);
}

#[test]
fn special_paste_and_styles() {
    let mut b = fill(&[&["1", "=A1*2"], &["3", "=A2*2"]]);
    op(&mut b, "copy", [1, 1, 2, 2], Value::Null);
    op(&mut b, "pastespecial", [5, 1, 5, 1], json!({"what": "values"}));
    assert_eq!(b.cell(0, 6, 2)["content"], json!("6"));
    op(&mut b, "pastespecial", [5, 4, 5, 4], json!({"what": "all", "flip": true}));
    assert_eq!(b.cell(0, 6, 5)["content"], json!("=E5*2"));
    assert_eq!(b.text(0, 6, 5), "6");
    op(&mut b, "pastespecial", [5, 1, 5, 1], json!({"what": "values", "calc": "add"}));
    assert_eq!(b.text(0, 6, 2), "12");
    op(&mut b, "font", [1, 1, 1, 2], json!("TH Sarabun New"));
    op(&mut b, "style", [1, 1, 1, 1], json!([["font.b", "true"], ["fill.color", "#FFFF00"]]));
    op(&mut b, "paint", [9, 1, 10, 2], json!({"s": 0, "r": [1, 1, 1, 1]}));
    let s = again(&b).cell(0, 10, 2)["style"].clone();
    assert_eq!((&s["font"], &s["b"], &s["fill"]), (&json!("TH Sarabun New"), &json!(true), &json!("#FFFF00")));
    op(&mut b, "ctrld", [1, 1, 4, 1], Value::Null);
    assert_eq!(col(&b, 1, 1, 4), "1 1 1 1");
}

#[test]
fn conditional_formats_and_names() {
    let mut b = shop();
    for v in [
        json!({"kind": "gt", "a": "6", "fill": "#FFC7CE", "color": "#9C0006"}),
        json!({"kind": "has", "a": "ปาก", "fill": "#FFEB9C"}),
        json!({"kind": "between", "a": "1", "b2": "5", "fill": "#C6EFCE"}),
        json!({"kind": "dup", "fill": "#FFC7CE"}),
        json!({"kind": "top", "n": 2, "fill": "#FFC7CE"}),
        json!({"kind": "bar", "color": "#638EC6"}),
        json!({"kind": "scale", "colors": ["#F8696B", "#FFEB84", "#63BE7B"]}),
        json!({"kind": "icons", "set": "3TrafficLights1"}),
        json!({"kind": "formula", "a": "=$C2>5", "fill": "#C6EFCE"}),
        json!({"kind": "date", "a": "today", "fill": "#C6EFCE"}),
    ] {
        op(&mut b, "cf_add", [2, 3, 6, 3], v);
    }
    let c = again(&b).ask("cf", 0, [1; 4], &Value::Null).unwrap();
    assert_eq!(c.as_array().unwrap().len(), 10, "{c:#}");
    let v = b.view(0, [2, 3, 6, 3], false).unwrap();
    assert!(v["marks"].as_array().unwrap().iter().any(|m| !m[2]["ic"].is_null() && !m[2]["bar"].is_null()), "{}", v["marks"]);
    op(&mut b, "cf_clear", [2, 3, 2, 3], json!(false));
    assert_eq!(b.ask("cf", 0, [1; 4], &Value::Null).unwrap(), json!([]));

    op(&mut b, "name_set", [1; 4], json!({"name": "ยอดทั้งนี้", "ref": "C2:C6"}));
    b.input(0, 9, 1, "=SUM(ยอดทั้งนี้)").unwrap();
    assert_eq!(b.text(0, 9, 1), "45");
    let mut c = again(&b);
    assert_eq!((c.text(0, 9, 1), c.cell(0, 9, 1)["content"].clone()), ("45".into(), json!("=SUM(ยอดทั้งนี้)")));
    let l = c.ask("names", 0, [1; 4], &Value::Null).unwrap();
    assert_eq!(l[0]["name"], json!("ยอดทั้งนี้"));
    let t = c.ask("trace", 0, [9, 3, 9, 3], &Value::Null).unwrap();
    assert_eq!(t["pre"], json!([]));
    c.input(0, 10, 1, "=C2+C3").unwrap();
    assert_eq!(c.ask("trace", 0, [10, 1, 10, 1], &Value::Null).unwrap()["pre"].as_array().unwrap().len(), 2);
    assert_eq!(c.ask("trace", 0, [2, 3, 2, 3], &Value::Null).unwrap()["dep"], json!([[0, [10, 1, 10, 1]]]));
}

#[test]
fn pictures_and_copied_sheets() {
    let mut b = shop();
    let mut png = std::io::Cursor::new(vec![]);
    image::DynamicImage::new_rgb8(8, 6).write_to(&mut png, image::ImageFormat::Png).unwrap();
    let id = b.pic_add(0, png.into_inner(), [2.0, 5.0, 4.0, 4.0], None).unwrap();
    op(&mut b, "obj_move", [1; 4], json!({"id": id, "at": [3, 5, 0, 0], "size": [80, 60]}));
    op(&mut b, "chart_add", [1, 2, 4, 3], json!({"kind": "line"}));
    let c = again(&b);
    let p = c.extra(0)["pics"][0].clone();
    assert_eq!((&p["at"], &p["size"]), (&json!([3.0, 5.0, 0.0, 0.0]), &json!([80.0, 60.0])));
    assert!(c.pic(0, p["id"].as_u64().unwrap() as u32).is_some_and(|d| d.len() > 20));
    op(&mut b, "dupsheet", [1; 4], Value::Null);
    let x = b.extra(1);
    assert_eq!(x["charts"][0]["ser"][0]["vals"]["s"], b.info()["sheets"][1]["id"]);
    assert_eq!(x["pics"].as_array().unwrap().len(), 1);
}

#[test]
fn thai_sheet_names_in_formulas() {
    let mut b = fill(&[&["5"]]);
    b.op("rename", 0, [1; 4], &json!("แผ่น1")).unwrap();
    b.op("addsheet", 0, [1; 4], &Value::Null).unwrap();
    b.input(1, 1, 1, "=แผ่น1!A1*2").unwrap();
    assert_eq!(b.text(1, 1, 1), "10");
    // As Excel may write it: without quotes.
    let mut p = crate::docx::unzip(&b.save().unwrap()).unwrap();
    let k = "xl/worksheets/sheet2.xml".to_string();
    let x = String::from_utf8_lossy(&p[&k]).replace("&apos;แผ่น1&apos;!", "แผ่น1!");
    assert!(x.contains("<f>แผ่น1!A1*2</f>"), "{x}");
    p.insert(k, std::rc::Rc::new(x.into_bytes()));
    let b = Book::open(&crate::docx::zip_parts(&p).unwrap(), "x").unwrap();
    assert_eq!(b.text(1, 1, 1), "10");
}

#[test]
fn xnpv_with_two_values_is_refused_not_a_crash() {
    let mut b = Book::new().unwrap();
    for f in ["=XNPV(,1)", "=1+xnpv(0.1,A1:A3)", "=XNPV(MAX(1,2),{1,2})"] {
        assert!(b.input(0, 1, 1, f).is_err(), "{f}");
    }
    assert!(b.input(0, 1, 1, "=XNPV(0.1,A2:A3,B2:B3)").is_ok());
}

#[test]
fn merging_full_cells_keeps_the_first() {
    let mut b = Book::new().unwrap();
    for (r, c, t) in [(1, 1, "ก"), (1, 2, "ข"), (2, 1, "ค"), (2, 2, "ง")] {
        b.input(0, r, c, t).unwrap();
    }
    assert!(b.op("merge", 0, [1, 1, 2, 2], &Value::Null).is_err());
    b.op("mergeacross", 0, [1, 1, 2, 2], &json!(true)).unwrap();
    assert_eq!((b.text(0, 1, 1), b.text(0, 2, 1), b.text(0, 2, 2)), ("ก".into(), "ค".into(), String::new()));
    b.op("undo", 0, [1, 1, 1, 1], &Value::Null).unwrap();
    assert_eq!(b.text(0, 2, 2), "ง");
    b.op("mergecenter", 0, [1, 1, 2, 2], &json!(true)).unwrap();
    assert_eq!((b.text(0, 1, 1), b.text(0, 2, 1)), ("ก".into(), String::new()));
}

#[test]
fn a_column_of_words_is_not_a_series() {
    let mut b = Book::new().unwrap();
    for (r, row) in [["สาขา", "ไตรมาส", "ขาย"], ["ก", "Q1", "5"], ["ข", "Q2", "7"]].iter().enumerate() {
        for (c, t) in row.iter().enumerate() {
            b.input(0, r as i32 + 1, c as i32 + 1, t).unwrap();
        }
    }
    b.op("chart_add", 0, [1, 1, 3, 3], &json!({"kind": "col", "at": [1, 5, 0, 0], "size": [400, 240]})).unwrap();
    let x = b.extra(0);
    assert_eq!(x["charts"][0]["ser"].as_array().unwrap().len(), 1);
    assert_eq!(x["charts"][0]["ser"][0]["vals"]["r"], json!([2, 3, 3, 3]));
}

#[test]
fn the_best_icon_goes_to_the_highest_number() {
    let mut b = Book::new().unwrap();
    for (i, n) in ["10", "50", "90"].iter().enumerate() {
        b.input(0, i as i32 + 1, 1, n).unwrap();
    }
    b.op("cf_add", 0, [1, 1, 3, 1], &json!({"kind": "icons", "set": "3TrafficLights1"})).unwrap();
    let m = b.view(0, [1, 1, 3, 1], false).unwrap()["marks"].to_string();
    let at = |c: &str| m.find(c).unwrap();
    assert!(at("f8696b") < at("ffeb84") && at("ffeb84") < at("63be7b"), "{m}");
}

#[test]
fn a_newer_picture_stays_over_an_older_chart() {
    let mut b = Book::new().unwrap();
    for (i, n) in ["ก", "10", "20"].iter().enumerate() {
        b.input(0, i as i32 + 1, 1, n).unwrap();
    }
    b.op("chart_add", 0, [1, 1, 3, 1], &json!({"kind": "col", "at": [1, 3, 0, 0]})).unwrap();
    let mut png = std::io::Cursor::new(vec![]);
    image::DynamicImage::new_rgb8(20, 20).write_to(&mut png, image::ImageFormat::Png).unwrap();
    let id = b.pic_add(0, png.into_inner(), [2.0, 4.0, 0.0, 0.0], None).unwrap();
    assert_eq!(id, 2);
    let again = Book::open(&b.save().unwrap(), "x").unwrap();
    let x: serde_json::Value = serde_json::from_str(&again.extra(0).to_string()).unwrap();
    assert_eq!((x["charts"][0]["id"].as_u64(), x["pics"][0]["id"].as_u64()), (Some(1), Some(2)));
}
