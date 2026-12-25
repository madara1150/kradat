//! Thai names and sheet names in formulas. The engine reads names that start with a Latin letter and stops
//! at Thai tone marks, so inside it each Thai letter of a name is stored as a letter from a block it accepts.
use super::Parts;
use crate::{thai::is_thai, xml};
use std::rc::Rc;

/// Yi syllables: letters without upper case, in no Thai workbook.
const BLOCK: u32 = 0xA000;

fn hide(c: char) -> char {
    if is_thai(c) { char::from_u32(c as u32 - 0xE00 + BLOCK).unwrap_or(c) } else { c }
}
fn hidden(c: char) -> bool {
    (BLOCK..BLOCK + 0x80).contains(&(c as u32))
}
fn word(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '.') || is_thai(c)
}

/// A formula, or a name, as the engine can read it.
pub fn encode(f: &str) -> String {
    if !f.contains(is_thai) {
        return f.into();
    }
    let c: Vec<char> = f.chars().collect();
    let mut o = String::new();
    let mut i = 0;
    while i < c.len() {
        if matches!(c[i], '"' | '\'' | '[') {
            // Text, quoted sheet names and columns of tables stay.
            let q = if c[i] == '[' { ']' } else { c[i] };
            let a = i;
            i += 1;
            while i < c.len() && c[i] != q {
                i += 1;
            }
            i = (i + 1).min(c.len());
            o.extend(&c[a..i]);
            continue;
        }
        if !word(c[i]) {
            o.push(c[i]);
            i += 1;
            continue;
        }
        let a = i;
        while i < c.len() && word(c[i]) {
            i += 1;
        }
        let w = &c[a..i];
        if !w.iter().any(|c| is_thai(*c)) || matches!(c.get(i), Some('[' | '(')) {
            o.extend(w);
        } else if c.get(i) == Some(&'!') {
            o.push('\'');
            o.extend(w);
            o.push('\'');
        } else {
            if w.iter().find(|c| **c != '_').is_some_and(|c| is_thai(*c)) {
                o.push('_');
            }
            o.extend(w.iter().map(|c| hide(*c)));
        }
    }
    o
}

pub fn decode(f: &str) -> String {
    if !f.contains(hidden) {
        return f.into();
    }
    let c: Vec<char> = f.chars().collect();
    let mut o = String::new();
    for (i, x) in c.iter().enumerate() {
        let starts = *x == '_' && (i == 0 || !word(c[i - 1])) && c[i..].iter().find(|c| **c != '_').is_some_and(|c| hidden(*c));
        if !starts {
            o.push(if hidden(*x) { char::from_u32(*x as u32 - BLOCK + 0xE00).unwrap_or(*x) } else { *x });
        }
    }
    o
}

/// Change the text between `<tag …>` and `</tag>` wherever it occurs.
fn inside_tag(x: &str, tag: &str, f: fn(&str) -> String) -> Option<String> {
    let (open, close) = (format!("<{tag}"), format!("</{tag}>"));
    let (mut o, mut at, mut any) = (String::new(), 0, false);
    while let Some(a) = x[at..].find(&open).map(|a| a + at) {
        let rest = &x[a + open.len()..];
        let Some(g) = rest.find('>') else { break };
        let from = a + open.len() + g + 1;
        if !rest.starts_with([' ', '>', '\n', '\r', '\t']) || rest[..g].ends_with('/') {
            o += &x[at..from];
            at = from;
            continue;
        }
        let Some(e) = x[from..].find(&close).map(|e| e + from) else { break };
        let t = xml::unesc(&x[from..e]);
        let n = f(&t);
        o += &x[at..from];
        if n == t { o += &x[from..e] } else { o += &xml::esc(&n) }
        any |= n != t;
        at = e;
    }
    o += &x[at..];
    any.then_some(o)
}

fn names_in(x: &str, f: fn(&str) -> String) -> Option<String> {
    let mut o = String::new();
    let mut any = false;
    for (i, p) in x.split("<definedName ").enumerate() {
        if i > 0 {
            o += "<definedName ";
            if let Some((a, e)) = p.find("name=\"").and_then(|a| Some((a + 6, a + 6 + p[a + 6..].find('"')?))) {
                let was = xml::unesc(&p[a..e]);
                let n = f(&was);
                any |= n != was;
                o += &p[..a];
                o += &xml::esc(&n);
                o += &p[e..];
                continue;
            }
        }
        o += p;
    }
    let y = inside_tag(&o, "definedName", f);
    if y.is_some() { y } else { any.then_some(o) }
}

/// `seen` is a quick look at whether there is anything to do; letters may also be written as `&#3588;`.
fn parts(p: &mut Parts, f: fn(&str) -> String, seen: fn(char) -> bool) -> bool {
    let mut any = false;
    for (k, v) in p.iter_mut() {
        let book = k == "xl/workbook.xml";
        if !book && !(k.starts_with("xl/worksheets/") && k.ends_with(".xml")) {
            continue;
        }
        let Ok(x) = std::str::from_utf8(v) else { continue };
        if !x.contains(seen) && !x.contains("&#") {
            continue;
        }
        let n = if book {
            names_in(x, f)
        } else {
            let mut n: Option<String> = None;
            for t in ["f", "formula", "formula1", "formula2"] {
                n = inside_tag(n.as_deref().unwrap_or(x), t, f).or(n);
            }
            n
        };
        if let Some(n) = n {
            *v = Rc::new(n.into_bytes());
            any = true;
        }
    }
    any
}

/// Ready a file for the engine; false when nothing had to change.
pub fn encode_parts(p: &mut Parts) -> bool {
    parts(p, encode, is_thai)
}
pub fn decode_parts(p: &mut Parts) {
    parts(p, decode, hidden);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back() {
        for f in ["=SUM(ยอดค้าง)+a_ใหม่*_ก&\"ข้อความ\"", "='แผ่น 1'!A1+x"] {
            let e = encode(f);
            assert_eq!(decode(&e), f);
            assert_eq!(encode(&e), e);
        }
        assert_eq!(encode("=แผ่น1!A1"), "='แผ่น1'!A1");
        assert_eq!(encode("=ตาราง[ยอด]"), "=ตาราง[ยอด]");
        assert_eq!(inside_tag("<f>ก&amp;1</f><fx>ก</fx><f t=\"shared\" si=\"0\"/><f>A1</f>", "f", encode).unwrap(), format!("<f>{}&amp;1</f><fx>ก</fx><f t=\"shared\" si=\"0\"/><f>A1</f>", encode("ก")));
    }
}
