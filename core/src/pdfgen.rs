//! Writes positioned draw items into PDF page content with subset fonts that keep Thai text copyable.
use crate::fonts;
use crate::layout::{eff_size, Item};
use crate::thai;
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream, StringFormat};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use subsetter::GlyphRemapper;

#[derive(Default)]
struct FontUse {
    map: GlyphRemapper,
    chars: BTreeMap<u16, char>,
    id: Option<ObjectId>,
}

/// Collects fonts and pictures shared by all pages of one output file.
#[derive(Default)]
pub struct Gen {
    fonts: BTreeMap<usize, FontUse>,
    images: HashMap<usize, (ObjectId, u32, u32)>,
}

pub fn rgb(c: &str) -> (f32, f32, f32) {
    let c = c.trim_start_matches('#');
    let g = |i: usize| c.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).unwrap_or(0) as f32 / 255.0;
    (g(0), g(2), g(4))
}

fn utf16(s: &str) -> String {
    s.encode_utf16().fold("FEFF".to_string(), |mut a, u| {
        let _ = write!(a, "{u:04X}");
        a
    })
}

/// Which character each glyph of a word stands for. The shaper reports only the base letter for
/// marks above and below it, so match glyphs by the font's own table first, then in order.
fn glyph_chars(f: &fonts::Font, s: &str, glyphs: &[(u16, f32, f32, char)]) -> Vec<char> {
    let mut left: Vec<char> = s.chars().flat_map(|c| if c == '\u{0e33}' { vec!['\u{0e4d}', '\u{0e32}'] } else { vec![c] }).collect();
    let mut out: Vec<Option<char>> = glyphs
        .iter()
        .map(|g| {
            let i = left.iter().position(|c| f.face.glyph_index(*c).is_some_and(|x| x.0 == g.0))?;
            Some(left.remove(i))
        })
        .collect();
    // What remains are alternate shapes, such as a tone mark moved to the left.
    left.retain(|c| *c > ' ');
    for (o, g) in out.iter_mut().zip(glyphs) {
        if o.is_none() {
            *o = Some(if left.is_empty() { g.3 } else { left.remove(0) });
        }
    }
    out.into_iter().flatten().collect()
}

impl Gen {
    pub fn font_id(&mut self, doc: &mut Document, font: usize) -> ObjectId {
        let f = self.fonts.entry(font).or_default();
        *f.id.get_or_insert_with(|| doc.new_object_id())
    }

    pub fn image(&mut self, doc: &mut Document, key: usize, bytes: &[u8]) -> Result<ObjectId, String> {
        if let Some(i) = self.images.get(&key) {
            return Ok(i.0);
        }
        let img = image::load_from_memory(bytes).map_err(|e| format!("รูปเสีย: {e}"))?;
        let (w, h) = (img.width(), img.height());
        let mut d = dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64, "BitsPerComponent" => 8 };
        let gray = matches!(img.color(), image::ColorType::L8);
        // Keep camera JPEGs as they are; repacking would only make them larger.
        let stream = if bytes.starts_with(b"\xff\xd8") && matches!(img.color(), image::ColorType::Rgb8 | image::ColorType::L8) {
            d.set("ColorSpace", if gray { "DeviceGray" } else { "DeviceRGB" });
            d.set("Filter", "DCTDecode");
            Stream::new(d, bytes.to_vec()).with_compression(false)
        } else {
            let rgba = img.to_rgba8();
            let mut color = Vec::with_capacity((w * h * 3) as usize);
            let mut alpha = Vec::with_capacity((w * h) as usize);
            for p in rgba.pixels() {
                color.extend_from_slice(&p.0[..3]);
                alpha.push(p.0[3]);
            }
            if alpha.iter().any(|a| *a != 255) {
                let mut m = Stream::new(
                    dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64, "BitsPerComponent" => 8, "ColorSpace" => "DeviceGray" },
                    alpha,
                );
                let _ = m.compress();
                d.set("SMask", doc.add_object(m));
            }
            d.set("ColorSpace", "DeviceRGB");
            let mut s = Stream::new(d, color);
            let _ = s.compress();
            s
        };
        let id = doc.add_object(stream);
        self.images.insert(key, (id, w, h));
        Ok(id)
    }

    /// Append items to a content stream whose space has y pointing down.
    pub fn draw(&mut self, doc: &mut Document, items: &[Item], res: &mut Dictionary, out: &mut String, img: &dyn Fn(usize) -> Option<(usize, std::rc::Rc<Vec<u8>>)>) -> Result<(), String> {
        for it in items {
            match it {
                Item::Rect { x, y, w, h, color } => {
                    let (r, g, b) = rgb(color);
                    let _ = writeln!(out, "{r:.3} {g:.3} {b:.3} rg {x:.2} {y:.2} {w:.2} {h:.2} re f");
                }
                Item::Line { x0, y0, x1, y1, w, color } => {
                    let (r, g, b) = rgb(color);
                    let _ = writeln!(out, "{r:.3} {g:.3} {b:.3} RG {w:.2} w {x0:.2} {y0:.2} m {x1:.2} {y1:.2} l S");
                }
                Item::Obj { x, y, w, h, id } => {
                    if let Some((key, bytes)) = img(*id) {
                        let oid = self.image(doc, key, &bytes)?;
                        let name = add_res(res, "XObject", "KI", oid);
                        let _ = writeln!(out, "q {w:.3} 0 0 {:.3} {x:.2} {:.2} cm /{name} Do Q", -h, y + h);
                    }
                }
                Item::Path { d, fill, stroke } => {
                    let _ = write!(out, "q ");
                    if let Some(f) = fill {
                        let (r, g, b) = rgb(f);
                        let _ = write!(out, "{r:.3} {g:.3} {b:.3} rg ");
                    }
                    if let Some((c, w, dash)) = stroke {
                        let (r, g, b) = rgb(c);
                        let _ = write!(out, "{r:.3} {g:.3} {b:.3} RG {w:.2} w ");
                        match dash {
                            1 => { let _ = write!(out, "[{:.2} {:.2}] 0 d ", w, w * 2.0); }
                            2 => { let _ = write!(out, "[{:.2} {:.2}] 0 d ", w * 4.0, w * 3.0); }
                            _ => {}
                        }
                    }
                    for (c, p) in d {
                        let _ = match c {
                            'M' => write!(out, "{:.2} {:.2} m ", p[0], p[1]),
                            'L' => write!(out, "{:.2} {:.2} l ", p[0], p[1]),
                            'C' => write!(out, "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c ", p[0], p[1], p[2], p[3], p[4], p[5]),
                            _ => write!(out, "h "),
                        };
                    }
                    *out += match (fill.is_some(), stroke.is_some()) {
                        (true, true) => "B Q\n",
                        (true, false) => "f Q\n",
                        (false, true) => "S Q\n",
                        _ => "n Q\n",
                    };
                }
                Item::Group { x, y, rot, items } => {
                    let (s, c) = rot.to_radians().sin_cos();
                    let _ = writeln!(out, "q {c:.5} {s:.5} {:.5} {c:.5} {x:.2} {y:.2} cm", -s);
                    self.draw(doc, items, res, out, img)?;
                    *out += "Q\n";
                }
                Item::Text { s, look, glyphs, .. } => {
                    let fid = self.font_id(doc, look.font);
                    let name = add_res(res, "Font", "KF", fid);
                    let size = eff_size(look);
                    let f = fonts::get(look.font);
                    let fu = self.fonts.get_mut(&look.font).unwrap();
                    let (r, g, b) = rgb(&look.color);
                    // Sara am is drawn as two glyphs, so say what the text really is.
                    let actual = s.chars().any(|c| thai::is_mark(c) || c == '\u{0e33}');
                    if actual {
                        let _ = write!(out, "/Span <</ActualText <{}>>> BDC ", utf16(s));
                    }
                    let _ = write!(out, "BT {r:.3} {g:.3} {b:.3} rg /{name} {size:.2} Tf ");
                    let mut pen: Option<(f32, f32)> = None;
                    let mut open = false;
                    let real = glyph_chars(&f, s, glyphs);
                    for ((gid, x, y, _), ch) in glyphs.iter().zip(real) {
                        let cid = fu.map.remap(*gid);
                        fu.chars.entry(cid).or_insert(ch);
                        match pen {
                            Some((px, py)) if (py - y).abs() < 0.005 => {
                                let adj = (px - x) / size * 1000.0;
                                if adj.abs() > 0.5 {
                                    let _ = write!(out, "> {adj:.0} <");
                                }
                            }
                            _ => {
                                if open {
                                    *out += ">] TJ ";
                                }
                                let _ = write!(out, "1 0 0 -1 {x:.3} {y:.3} Tm [<");
                                open = true;
                            }
                        }
                        let _ = write!(out, "{cid:04X}");
                        let adv = f.face.glyph_hor_advance(rustybuzz::ttf_parser::GlyphId(*gid)).unwrap_or(0) as f32 / f.upem * size;
                        pen = Some((x + adv, *y));
                    }
                    if open {
                        *out += ">] TJ ";
                    }
                    *out += if actual { "ET EMC\n" } else { "ET\n" };
                }
            }
        }
        Ok(())
    }

    /// Write the font objects. Call once, after every page is drawn.
    pub fn finish(self, doc: &mut Document) -> Result<(), String> {
        for (idx, u) in self.fonts {
            let Some(id) = u.id else { continue };
            let f = fonts::get(idx);
            let sub = subsetter::subset(f.data, 0, &u.map).map_err(|e| format!("ฝังฟอนต์ {} ไม่ได้: {e}", f.family))?;
            let k = 1000.0 / f.upem;
            let cff = f.face.tables().cff.is_some();
            let mut st = Stream::new(dictionary! { "Length1" => sub.len() as i64 }, sub);
            if cff {
                st.dict.set("Subtype", "OpenType");
            }
            let _ = st.compress();
            let file = doc.add_object(st);
            let tag: String = (0..6).map(|i| (b'A' + ((idx * 7 + i * 5 + 3) % 26) as u8) as char).collect();
            let name = format!("{tag}+{}{}{}", f.family.replace(' ', ""), if f.bold { "-Bold" } else { "" }, if f.italic { "Italic" } else { "" });
            let bb = f.face.global_bounding_box();
            let desc = doc.add_object(dictionary! {
                "Type" => "FontDescriptor", "FontName" => Object::Name(name.clone().into_bytes()), "Flags" => 4,
                "FontBBox" => vec![(bb.x_min as f32 * k).into(), (bb.y_min as f32 * k).into(), (bb.x_max as f32 * k).into(), (bb.y_max as f32 * k).into()],
                "ItalicAngle" => if f.italic { -12 } else { 0 }, "Ascent" => f.asc * 1000.0, "Descent" => -f.desc * 1000.0,
                "CapHeight" => 700, "StemV" => if f.bold { 120 } else { 80 },
                (if cff { "FontFile3" } else { "FontFile2" }) => file,
            });
            let widths: Vec<Object> = u.map.remapped_gids().map(|g| (f.face.glyph_hor_advance(rustybuzz::ttf_parser::GlyphId(g)).unwrap_or(0) as f32 * k).into()).collect();
            let mut cid = dictionary! {
                "Type" => "Font", "Subtype" => if cff { "CIDFontType0" } else { "CIDFontType2" }, "BaseFont" => Object::Name(name.clone().into_bytes()),
                "CIDSystemInfo" => dictionary! { "Registry" => Object::string_literal("Adobe"), "Ordering" => Object::string_literal("Identity"), "Supplement" => 0 },
                "FontDescriptor" => desc, "DW" => 0, "W" => vec![0.into(), Object::Array(widths)],
            };
            if !cff {
                cid.set("CIDToGIDMap", "Identity");
            }
            let cid = doc.add_object(cid);
            let mut cm = String::from("/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CMapName /Kradat def /CMapType 2 def 1 begincodespacerange <0000> <FFFF> endcodespacerange\n");
            let list: Vec<_> = u.chars.iter().collect();
            for part in list.chunks(100) {
                let _ = writeln!(cm, "{} beginbfchar", part.len());
                for (c, ch) in part {
                    let _ = writeln!(cm, "<{c:04X}> <{}>", &utf16(&ch.to_string())[4..]);
                }
                cm += "endbfchar\n";
            }
            cm += "endcmap CMapName currentdict /CMap defineresource pop end end";
            let mut tu = Stream::new(Dictionary::new(), cm.into_bytes());
            let _ = tu.compress();
            let tu = doc.add_object(tu);
            doc.objects.insert(
                id,
                dictionary! {
                    "Type" => "Font", "Subtype" => "Type0", "BaseFont" => Object::Name(name.into_bytes()), "Encoding" => "Identity-H",
                    "DescendantFonts" => vec![cid.into()], "ToUnicode" => tu,
                }
                .into(),
            );
        }
        Ok(())
    }
}

/// Register a resource and return its name. Never reuses a name the page already has for
/// something else, which matters when editing a file this program wrote before.
pub fn add_res(res: &mut Dictionary, kind: &str, name: &str, id: ObjectId) -> String {
    if !matches!(res.get(kind.as_bytes()), Ok(Object::Dictionary(_))) {
        res.set(kind, Dictionary::new());
    }
    let Ok(Object::Dictionary(d)) = res.get_mut(kind.as_bytes()) else { return name.into() };
    let mut n = name.to_string();
    let mut i = 0;
    while let Ok(o) = d.get(n.as_bytes()) {
        if matches!(o, Object::Reference(r) if *r == id) {
            return n;
        }
        i += 1;
        n = format!("{name}x{i}");
    }
    d.set(n.clone(), id);
    n
}

pub type PageItems = (f32, f32, Vec<Item>);

/// A complete new PDF.
pub fn write(pages: &[PageItems], title: &str, img: &dyn Fn(usize) -> Option<(usize, std::rc::Rc<Vec<u8>>)>) -> Result<Vec<u8>, String> {
    let mut doc = Document::with_version("1.7");
    let mut g = Gen::default();
    let root = doc.new_object_id();
    let mut kids = vec![];
    for (w, h, items) in pages {
        let mut res = Dictionary::new();
        let mut c = format!("1 0 0 -1 0 {h:.2} cm\n");
        g.draw(&mut doc, items, &mut res, &mut c, img)?;
        let mut s = Stream::new(Dictionary::new(), c.into_bytes());
        let _ = s.compress();
        let c = doc.add_object(s);
        kids.push(doc.add_object(dictionary! { "Type" => "Page", "Parent" => root, "MediaBox" => vec![0.into(), 0.into(), (*w).into(), (*h).into()], "Resources" => res, "Contents" => c }).into());
    }
    g.finish(&mut doc)?;
    let n = kids.len() as i64;
    doc.objects.insert(root, dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => n }.into());
    let cat = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => root, "Lang" => Object::string_literal("th-TH") });
    doc.trailer.set("Root", cat);
    let t: Vec<u8> = [0xfe, 0xff].into_iter().chain(title.encode_utf16().flat_map(|u| u.to_be_bytes())).collect();
    let info = doc.add_object(dictionary! { "Title" => Object::String(t, StringFormat::Hexadecimal), "Producer" => Object::string_literal("Kradat") });
    doc.trailer.set("Info", info);
    let mut out = vec![];
    doc.save_to(&mut out).map_err(|e| e.to_string())?;
    Ok(out)
}
