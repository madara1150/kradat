//! Font registry, Office-name aliases and text shaping.
use rustybuzz::{Face, UnicodeBuffer};
use std::cell::RefCell;
use std::rc::Rc;

pub struct Font {
    pub family: String,
    pub bold: bool,
    pub italic: bool,
    pub data: &'static [u8],
    pub face: Face<'static>,
    pub upem: f32,
    /// Line metrics as a fraction of the font size.
    pub asc: f32,
    pub desc: f32,
}

thread_local! {
    static FONTS: RefCell<Vec<Rc<Font>>> = const { RefCell::new(Vec::new()) };
}

pub fn add(family: &str, bold: bool, italic: bool, data: Vec<u8>) -> Result<usize, String> {
    // Fonts live as long as the app, so the bytes are leaked on purpose. Validate first.
    if Face::from_slice(&data, 0).is_none() {
        return Err("ไฟล์ฟอนต์เสียหรือไม่รองรับ".into());
    }
    let data: &'static [u8] = Box::leak(data.into_boxed_slice());
    let face = Face::from_slice(data, 0).ok_or("bad font")?;
    let upem = face.units_per_em() as f32;
    let (mut a, mut d) = (face.ascender() as f32, -(face.descender() as f32));
    if let Some(os2) = face.tables().os2 {
        if !os2.use_typographic_metrics() {
            let (wa, wd) = (os2.windows_ascender() as f32, -(os2.windows_descender() as f32));
            if wa > 0.0 {
                a = wa;
                d = wd.abs();
            }
        }
    }
    let f = Font { family: family.into(), bold, italic, data, face, upem, asc: a / upem, desc: d.abs() / upem };
    Ok(FONTS.with(|l| {
        let mut l = l.borrow_mut();
        l.push(Rc::new(f));
        l.len() - 1
    }))
}

pub fn get(i: usize) -> Rc<Font> {
    FONTS.with(|l| l.borrow()[i].clone())
}

pub fn count() -> usize {
    FONTS.with(|l| l.borrow().len())
}

/// Bundled font that stands in for a common Office font when the real one is not loaded.
pub fn alias(family: &str) -> &'static str {
    let f = family.to_lowercase();
    let has = |s: &str| f.contains(s);
    if has("sarabun") || has("laksaman") || has("niramit") || has("th ") || has("chakra") {
        "Laksaman"
    } else if has("angsana") || has("norasi") || has("browallia") || has("kinnari") {
        "Norasi"
    } else if has("cordia") || has("loma") || has("tahoma") || has("leelawadee") {
        "Loma"
    } else if has("garuda") {
        "Garuda"
    } else if has("calibri") || has("carlito") || has("aptos") {
        "Carlito"
    } else if has("times") || has("cambria") || has("georgia") || has("garamond") || has("serif") && !has("sans") {
        "Liberation Serif"
    } else if has("courier") || has("consolas") || has("mono") {
        "Liberation Mono"
    } else {
        "Liberation Sans"
    }
}

fn find(family: &str, bold: bool, italic: bool) -> Option<usize> {
    FONTS.with(|l| {
        let l = l.borrow();
        let mut best = None;
        for (i, f) in l.iter().enumerate() {
            if f.family.eq_ignore_ascii_case(family) {
                let score = (f.bold == bold) as i32 * 2 + (f.italic == italic) as i32;
                if best.is_none_or(|(s, _)| score > s) {
                    best = Some((score, i));
                }
            }
        }
        best.map(|b| b.1)
    })
}

pub fn resolve(family: &str, bold: bool, italic: bool) -> usize {
    find(family, bold, italic).or_else(|| find(alias(family), bold, italic)).unwrap_or(0)
}

/// Font to use for a cluster: the wanted one when it has every glyph, else a fallback that does.
pub fn covering(want: usize, chars: &[char]) -> usize {
    let ok = |i: usize| {
        let f = get(i);
        chars.iter().all(|&c| c < ' ' || c == '\u{200b}' || c == '\u{fffc}' || f.face.glyph_index(c).is_some())
    };
    if ok(want) {
        return want;
    }
    let w = get(want);
    for fam in ["Loma", "Noto Sans Thai", "Liberation Sans", "Norasi", "Carlito", "Garuda"] {
        if let Some(i) = find(fam, w.bold, w.italic) {
            if ok(i) {
                return i;
            }
        }
    }
    (0..count()).find(|&i| ok(i)).unwrap_or(want)
}

#[derive(Clone, Copy, Debug)]
pub struct Glyph {
    pub gid: u16,
    /// Char index (into the shaped text) this glyph belongs to.
    pub ch: u32,
    pub adv: f32,
    pub dx: f32,
    pub dy: f32,
}

/// Shape text with one font. Advances are in em units (multiply by the font size).
pub fn shape(font: usize, text: &[char]) -> Vec<Glyph> {
    let f = get(font);
    let mut s = String::new();
    let mut byte_to_char = Vec::new();
    for (i, &c) in text.iter().enumerate() {
        let c = if c < ' ' { ' ' } else { c };
        for _ in 0..c.len_utf8() {
            byte_to_char.push(i as u32);
        }
        s.push(c);
    }
    let mut buf = UnicodeBuffer::new();
    buf.push_str(&s);
    buf.guess_segment_properties();
    buf.set_direction(rustybuzz::Direction::LeftToRight);
    let out = rustybuzz::shape(&f.face, &[], buf);
    out.glyph_infos()
        .iter()
        .zip(out.glyph_positions())
        .map(|(i, p)| Glyph {
            gid: i.glyph_id as u16,
            ch: byte_to_char[i.cluster as usize],
            adv: p.x_advance as f32 / f.upem,
            dx: p.x_offset as f32 / f.upem,
            dy: p.y_offset as f32 / f.upem,
        })
        .collect()
}
