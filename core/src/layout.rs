//! Paragraph layout: styled characters in, shaped and broken lines out.
use crate::{fonts, thai};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub font: usize,
    pub size: f32,
    pub color: String,
    pub hl: Option<String>,
    pub u: bool,
    pub strike: bool,
    /// 1 superscript, -1 subscript
    pub va: i8,
    /// Underline: 0 single, 1 double, 2 thick, 3 dotted, 4 dashed, 5 wave
    pub ul: u8,
    pub uc: Option<String>,
    pub dstrike: bool,
    /// Extra space after each letter.
    pub sp: f32,
}

/// Picture or other box that sits in the text line.
#[derive(Clone, Debug)]
pub struct ObjBox {
    pub id: usize,
    pub w: f32,
    pub h: f32,
    /// How much of `h` is below the baseline.
    pub drop: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Align {
    Left,
    Center,
    Right,
    Justify,
    Thai,
}

/// Smallest unit the caret can stop at: a base character with its marks.
#[derive(Clone, Debug)]
pub struct Cl {
    pub c0: usize,
    pub c1: usize,
    pub w: f32,
    pub look: usize,
    pub g0: usize,
    pub g1: usize,
    pub brk: bool,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub k0: usize,
    pub k1: usize,
    /// Left edge of every cluster, plus the right edge of the last one.
    pub xs: Vec<f32>,
    pub asc: f32,
    pub h: f32,
    /// 1 a page break ends the line, 2 a column break
    pub brk: u8,
}

/// Part of the paragraph's area that text keeps out of, measured from the top left of its column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub y0: f32,
    pub y1: f32,
    pub x0: f32,
    pub x1: f32,
}

#[derive(Clone, Debug, Default)]
pub struct ParaLayout {
    pub chars: Vec<char>,
    pub looks: Vec<Look>,
    pub cls: Vec<Cl>,
    pub glyphs: Vec<fonts::Glyph>,
    pub objs: Vec<(usize, ObjBox)>,
    pub lines: Vec<Line>,
    /// Tab clusters drawn as a row of dots.
    pub dots: Vec<usize>,
}

pub struct ParaIn<'a> {
    pub chars: Vec<char>,
    /// Look index per character.
    pub look_of: Vec<usize>,
    pub looks: Vec<Look>,
    pub objs: Vec<(usize, ObjBox)>,
    pub empty_look: &'a Look,
    pub width: f32,
    pub left: f32,
    pub right: f32,
    pub first: f32,
    pub align: Align,
    /// (value, rule): 0 multiple, 1 exact, 2 at least
    pub spacing: (f32, u8),
    /// (position, 0 left / 1 centre / 2 right, dotted leader)
    pub tabs: Vec<(f32, u8, bool)>,
    pub bands: Vec<Band>,
}

const TAB: f32 = 36.0;

pub fn layout(p: ParaIn) -> ParaLayout {
    let mut looks = p.looks.clone();
    let mut cls: Vec<Cl> = Vec::new();
    let mut glyphs = Vec::new();
    let n = p.chars.len();

    // Clusters, with a font that really has the glyphs.
    let mut i = 0;
    while i < n {
        let mut j = i + 1;
        while j < n && thai::joins(p.chars[j - 1], p.chars[j]) {
            j += 1;
        }
        let base = p.look_of[i];
        let f = fonts::covering(looks[base].font, &p.chars[i..j]);
        let look = if f == looks[base].font {
            base
        } else {
            let mut l = looks[base].clone();
            l.font = f;
            looks.iter().position(|x| *x == l).unwrap_or_else(|| {
                looks.push(l);
                looks.len() - 1
            })
        };
        cls.push(Cl { c0: i, c1: j, w: 0.0, look, g0: 0, g1: 0, brk: false });
        i = j;
    }

    // Shape runs of equal look.
    let mut k = 0;
    while k < cls.len() {
        let mut e = k + 1;
        let special = |c: char| c < ' ' || c == '\u{fffc}';
        if !special(p.chars[cls[k].c0]) {
            while e < cls.len() && cls[e].look == cls[k].look && !special(p.chars[cls[e].c0]) {
                e += 1;
            }
        }
        let (c0, c1) = (cls[k].c0, cls[e - 1].c1);
        let look = &looks[cls[k].look];
        let size = eff_size(look);
        if special(p.chars[c0]) {
            cls[k].g0 = glyphs.len();
            cls[k].g1 = glyphs.len();
            if let Some((_, o)) = p.objs.iter().find(|o| o.0 == c0) {
                cls[k].w = o.w;
            }
        } else {
            let mut gs = fonts::shape(look.font, &p.chars[c0..c1]);
            for g in &mut gs {
                g.ch += c0 as u32;
                g.adv *= size;
                g.dx *= size;
                g.dy *= size;
            }
            let mut at = 0;
            for q in k..e {
                cls[q].g0 = glyphs.len() + at;
                while at < gs.len() && (gs[at].ch as usize) < cls[q].c1 {
                    cls[q].w += gs[at].adv;
                    at += 1;
                }
                cls[q].w += look.sp;
                cls[q].g1 = glyphs.len() + at;
            }
            // A ligature owns several clusters: share its width so the caret can stop inside.
            let mut q = k;
            while q < e {
                let mut r = q + 1;
                while r < e && cls[r].g0 == cls[r].g1 && p.chars[cls[r].c0] != '\u{200b}' {
                    r += 1;
                }
                let w = cls[q].w / (r - q) as f32;
                (q..r).for_each(|z| cls[z].w = w);
                q = r;
            }
            glyphs.extend(gs);
        }
        k = e;
    }

    let text: String = p.chars.iter().collect();
    let breaks = thai::line_breaks(&text);
    let mut bi = 0;
    for c in &mut cls {
        while bi < breaks.len() && breaks[bi] < c.c1 {
            bi += 1;
        }
        c.brk = bi < breaks.len() && breaks[bi] == c.c1;
    }

    let mut out = ParaLayout { chars: p.chars, looks, cls, glyphs, objs: p.objs, lines: Vec::new(), dots: vec![] };
    break_lines(&mut out, p.width, p.left, p.right, p.first, p.align, p.spacing, p.empty_look, &p.tabs, &p.bands);
    out
}

pub fn eff_size(l: &Look) -> f32 {
    if l.va != 0 {
        l.size * 0.65
    } else {
        l.size
    }
}

pub fn rise(l: &Look) -> f32 {
    match l.va {
        1 => l.size * 0.35,
        -1 => -l.size * 0.12,
        _ => 0.0,
    }
}

#[allow(clippy::too_many_arguments)]
fn break_lines(o: &mut ParaLayout, width: f32, left: f32, right: f32, first: f32, align: Align, spacing: (f32, u8), empty: &Look, tabs: &[(f32, u8, bool)], bands: &[Band]) {
    let mut k = 0;
    let mut y = 0.0;
    let tall = o.looks.iter().chain([empty]).map(|l| { let f = fonts::get(l.font); (f.asc + f.desc) * l.size }).fold(0.0, f32::max);
    let total = o.cls.len();
    loop {
        let indent = if o.lines.is_empty() { first } else { 0.0 };
        let (mut start, mut limit, mut down) = (left + indent, width - right, 0.0);
        if !bands.is_empty() {
            let (a, b, dy) = free(bands, y, tall, width);
            down = dy;
            if a > 0.0 {
                start = (a + indent.max(0.0)).max(start);
            }
            limit = limit.min(b).max(start + 10.0);
        }
        let mut x = start;
        let mut xs = vec![x];
        let mut last_brk: Option<usize> = None;
        let mut e = k;
        let mut forced = false;
        let mut brk = 0;
        while e < total {
            let ch = o.chars[o.cls[e].c0];
            if matches!(ch, '\n' | '\u{c}' | '\u{b}') {
                xs.push(x);
                e += 1;
                forced = true;
                brk = match ch {
                    '\u{c}' => 1,
                    '\u{b}' => 2,
                    _ => 0,
                };
                break;
            }
            if ch == '\t' {
                // The hanging indent acts as the first tab stop, as in Word.
                let next = if let Some(&(at, kind, dots)) = tabs.iter().find(|t| t.0 > x + 0.01) {
                    let rest: f32 = o.cls[e + 1..].iter().take_while(|c| o.chars[c.c0] >= ' ').map(|c| c.w).sum();
                    if dots && !o.dots.contains(&e) {
                        o.dots.push(e);
                    }
                    (at.min(limit) - [0.0, rest / 2.0, rest + 0.05][kind as usize]).max(x)
                } else if x < left - 0.01 {
                    left
                } else {
                    ((x + 0.01) / TAB).floor() * TAB + TAB
                };
                o.cls[e].w = next - x;
            }
            let w = o.cls[e].w;
            if x + w > limit + 0.01 && ch != ' ' && e > k {
                if let Some(b) = last_brk {
                    e = b;
                }
                break;
            }
            x += w;
            xs.push(x);
            e += 1;
            if o.cls[e - 1].brk {
                last_brk = Some(e);
            }
        }
        xs.truncate(e - k + 1);
        // A page break at the very end keeps the paragraph mark beside it, as in Word.
        let done = e >= total && (!forced || brk == 1);

        // Trailing spaces hang outside the measured width.
        let mut vis = e;
        while vis > k && matches!(o.chars[o.cls[vis - 1].c0], ' ' | '\n' | '\u{c}' | '\u{b}') {
            vis -= 1;
        }
        let used = xs[vis - k] - start;
        let slack = (limit - start - used).max(0.0);
        let has_tab = (k..e).any(|q| o.chars[o.cls[q].c0] == '\t');
        match align {
            Align::Center => xs.iter_mut().for_each(|v| *v += slack / 2.0),
            Align::Right => xs.iter_mut().for_each(|v| *v += slack),
            Align::Justify | Align::Thai if !done && !forced && !has_tab && vis > k + 1 => {
                let gap = |q: usize| align == Align::Thai || o.chars[o.cls[q].c0] == ' ';
                let n = (k..vis - 1).filter(|&q| gap(q)).count();
                if n > 0 {
                    let add = slack / n as f32;
                    let mut acc = 0.0;
                    for q in k..e {
                        if q < vis - 1 && gap(q) {
                            acc += add;
                        }
                        xs[q - k + 1] += acc;
                    }
                }
            }
            _ => {}
        }

        // Line box: the tallest font or object on the line.
        let (mut asc, mut desc) = (0.0f32, 0.0f32);
        for q in k..e {
            let l = &o.looks[o.cls[q].look];
            if let Some((_, b)) = o.objs.iter().find(|b| b.0 == o.cls[q].c0) {
                asc = asc.max(b.h - b.drop);
                desc = desc.max(b.drop);
                continue;
            }
            let f = fonts::get(l.font);
            asc = asc.max(f.asc * l.size);
            desc = desc.max(f.desc * l.size);
        }
        if asc == 0.0 {
            let f = fonts::get(empty.font);
            asc = f.asc * empty.size;
            desc = f.desc * empty.size;
        }
        let nat = asc + desc;
        let h = match spacing.1 {
            0 => nat * spacing.0,
            1 => spacing.0,
            _ => nat.max(spacing.0),
        };
        asc += h - nat + down;
        y += h + down;
        o.lines.push(Line { k0: k, k1: e, xs, asc, h: h + down, brk });
        k = e;
        if done {
            break;
        }
    }
}

/// Widest free stretch for a line `h` high at `y`, and how far down it has to move to get one.
fn free(bands: &[Band], y: f32, h: f32, width: f32) -> (f32, f32, f32) {
    let mut at = y;
    loop {
        let mut hit: Vec<&Band> = bands.iter().filter(|b| b.y0 < at + h - 0.5 && b.y1 > at + 0.5 && b.x1 > 0.0 && b.x0 < width).collect();
        if hit.is_empty() {
            return (0.0, width, at - y);
        }
        hit.sort_by(|a, b| a.x0.total_cmp(&b.x0));
        let (mut best, mut x) = ((0.0, 0.0), 0.0f32);
        for b in &hit {
            if b.x0 - x > best.1 - best.0 {
                best = (x, b.x0);
            }
            x = x.max(b.x1);
        }
        if width - x > best.1 - best.0 {
            best = (x, width);
        }
        if best.1 - best.0 >= 48.0 {
            return (best.0, best.1, at - y);
        }
        at = hit.iter().map(|b| b.y1).fold(f32::MAX, f32::min).max(at + 1.0);
    }
}

pub type Seg = (char, [f32; 6]);

/// What a viewer or PDF writer has to draw.
#[derive(Clone, Debug)]
pub enum Item {
    /// x, baseline y, text, look, glyphs with absolute positions
    Text { x: f32, y: f32, s: String, look: Look, glyphs: Vec<(u16, f32, f32, char)>, w: f32 },
    Rect { x: f32, y: f32, w: f32, h: f32, color: String },
    Line { x0: f32, y0: f32, x1: f32, y1: f32, w: f32, color: String },
    Obj { x: f32, y: f32, w: f32, h: f32, id: usize },
    /// Outline from M, L, C and Z steps; stroke is colour, width, 0 solid / 1 dots / 2 dashes.
    Path { d: Vec<Seg>, fill: Option<String>, stroke: Option<(String, f32, u8)> },
    /// Items around their own origin, turned `rot` degrees clockwise and put at (x, y).
    Group { x: f32, y: f32, rot: f32, items: Vec<Item> },
}

/// Emit draw items for one line whose box starts at (x, y).
pub fn draw_line(p: &ParaLayout, li: usize, x: f32, y: f32, out: &mut Vec<Item>) {
    let l = &p.lines[li];
    let base = y + l.asc;
    let mut k = l.k0;
    while k < l.k1 {
        let c = &p.cls[k];
        let ch = p.chars[c.c0];
        if ch == '\u{fffc}' {
            if let Some((_, b)) = p.objs.iter().find(|b| b.0 == c.c0) {
                out.push(Item::Obj { x: x + l.xs[k - l.k0], y: base - b.h + b.drop, w: b.w, h: b.h, id: b.id });
            }
            k += 1;
            continue;
        }
        if ch == '\t' && p.dots.contains(&k) {
            // Dots sit on a fixed grid so those of neighbouring lines line up.
            let (a, b) = (x + l.xs[k - l.k0] + 3.0, x + l.xs[k + 1 - l.k0] - 3.0);
            let color = &p.looks[c.look].color;
            let mut d = (a / 4.5).ceil() * 4.5;
            while d < b {
                out.push(Item::Rect { x: d, y: base - 1.0, w: 1.0, h: 1.0, color: color.clone() });
                d += 4.5;
            }
        }
        // Group clusters into a word: same look, natural spacing, up to a break opportunity.
        let mut e = k + 1;
        while e < l.k1
            && p.cls[e].look == c.look
            && p.looks[c.look].sp == 0.0
            && !p.cls[e - 1].brk
            && p.chars[p.cls[e].c0] >= ' '
            && p.chars[p.cls[e].c0] != '\u{fffc}'
            && p.chars[p.cls[e - 1].c0] >= ' '
            && (l.xs[e - l.k0] - l.xs[e - 1 - l.k0] - p.cls[e - 1].w).abs() < 0.01
        {
            e += 1;
        }
        let look = &p.looks[c.look];
        let (x0, x1) = (x + l.xs[k - l.k0], x + l.xs[e - l.k0]);
        let by = base - rise(look);
        if let Some(h) = &look.hl {
            let f = fonts::get(look.font);
            out.push(Item::Rect { x: x0, y: by - f.asc * look.size, w: x1 - x0, h: (f.asc + f.desc) * look.size, color: h.clone() });
        }
        let s: String = p.chars[c.c0..p.cls[e - 1].c1].iter().filter(|c| **c >= ' ').collect();
        if !s.trim().is_empty() {
            let mut gl = Vec::new();
            for q in k..e {
                let mut gx = x + l.xs[q - l.k0];
                for g in &p.glyphs[p.cls[q].g0..p.cls[q].g1] {
                    gl.push((g.gid, gx + g.dx, by - g.dy, p.chars[g.ch as usize]));
                    gx += g.adv;
                }
            }
            out.push(Item::Text { x: x0, y: by, s, look: look.clone(), glyphs: gl, w: x1 - x0 });
        }
        if (look.u || look.strike || look.dstrike) && ch >= ' ' {
            let t = (look.size / 18.0).max(0.5);
            if look.u {
                let uy = by + look.size * 0.14;
                let color = look.uc.as_ref().unwrap_or(&look.color).clone();
                match look.ul {
                    0 => out.push(Item::Line { x0, y0: uy, x1, y1: uy, w: t, color }),
                    1 => [uy - t * 0.4, uy + t * 1.6].into_iter().for_each(|y| out.push(Item::Line { x0, y0: y, x1, y1: y, w: t * 0.8, color: color.clone() })),
                    2 => out.push(Item::Line { x0, y0: uy, x1, y1: uy, w: t * 2.2, color }),
                    5 => {
                        // On a fixed grid, so the wave goes on from word to word.
                        let s = (t * 2.0).max(1.5);
                        let at = |x: f32| uy + t + if (x / s).round() as i64 % 2 == 0 { t } else { -t };
                        let mut d = vec![('M', [x0, at(x0), 0.0, 0.0, 0.0, 0.0])];
                        let mut x = (x0 / s).floor() * s + s;
                        while x < x1 {
                            d.push(('L', [x, at(x), 0.0, 0.0, 0.0, 0.0]));
                            x += s;
                        }
                        out.push(Item::Path { d, fill: None, stroke: Some((color, t * 0.8, 0)) });
                    }
                    k => out.push(Item::Path { d: vec![('M', [x0, uy, 0.0, 0.0, 0.0, 0.0]), ('L', [x1, uy, 0.0, 0.0, 0.0, 0.0])], fill: None, stroke: Some((color, t * 1.2, k - 2)) }),
                }
            }
            if look.dstrike {
                for sy in [by - look.size * 0.2, by - look.size * 0.29] {
                    out.push(Item::Line { x0, y0: sy, x1, y1: sy, w: t * 0.8, color: look.color.clone() });
                }
            }
            if look.strike {
                let sy = by - look.size * 0.24;
                out.push(Item::Line { x0, y0: sy, x1, y1: sy, w: t, color: look.color.clone() });
            }
        }
        k = e;
    }
}

impl Item {
    pub fn shift(&mut self, dx: f32, dy: f32) {
        match self {
            Item::Text { x, y, glyphs, .. } => {
                *x += dx;
                *y += dy;
                for g in glyphs {
                    g.1 += dx;
                    g.2 += dy;
                }
            }
            Item::Rect { x, y, .. } | Item::Obj { x, y, .. } | Item::Group { x, y, .. } => {
                *x += dx;
                *y += dy;
            }
            Item::Line { x0, y0, x1, y1, .. } => {
                *x0 += dx;
                *x1 += dx;
                *y0 += dy;
                *y1 += dy;
            }
            Item::Path { d, .. } => {
                for (c, p) in d {
                    let n = match c {
                        'C' => 3,
                        'Z' => 0,
                        _ => 1,
                    };
                    for q in p.chunks_mut(2).take(n) {
                        q[0] += dx;
                        q[1] += dy;
                    }
                }
            }
        }
    }
    pub fn json(&self, o: &mut String) {
        use std::fmt::Write;
        let q = |s: &str| serde_json::to_string(s).unwrap();
        let _ = match self {
            Item::Text { x, y, s, look, w, .. } => write!(o, "[\"t\",{x:.2},{y:.2},{},{},{:.2},{},{w:.2}]", q(s), look.font, eff_size(look), q(&look.color)),
            Item::Rect { x, y, w, h, color } => write!(o, "[\"r\",{x:.2},{y:.2},{w:.2},{h:.2},{}]", q(color)),
            Item::Line { x0, y0, x1, y1, w, color } => write!(o, "[\"l\",{x0:.2},{y0:.2},{x1:.2},{y1:.2},{w:.2},{}]", q(color)),
            Item::Obj { x, y, w, h, id } => write!(o, "[\"o\",{x:.2},{y:.2},{w:.2},{h:.2},{id}]"),
            Item::Path { d, fill, stroke } => {
                let (c, w, k) = stroke.clone().map_or((None, 0.0, 0), |s| (Some(s.0), s.1, s.2));
                write!(o, "[\"p\",\"{}\",{},{},{w:.2},{k}]", path_text(d), serde_json::json!(fill), serde_json::json!(c))
            }
            Item::Group { x, y, rot, items } => write!(o, "[\"g\",{x:.2},{y:.2},{rot:.2},{}]", items_json(items)),
        };
    }
}

/// Steps as SVG path data.
fn path_text(d: &[Seg]) -> String {
    let mut s = String::new();
    for (c, p) in d {
        s.push(*c);
        let n = match c {
            'C' => 6,
            'Z' => 0,
            _ => 2,
        };
        for v in &p[..n] {
            s += &format!("{v:.2} ");
        }
    }
    s
}

pub fn items_json(items: &[Item]) -> String {
    let mut o = String::from("[");
    for (i, it) in items.iter().enumerate() {
        if i > 0 {
            o.push(',');
        }
        it.json(&mut o);
    }
    o + "]"
}

/// Simple text box layout, used by PDF overlays.
pub fn text_box(text: &str, look: &Look, width: f32, align: Align) -> (Vec<Item>, f32) {
    let mut out = Vec::new();
    let mut y = 0.0;
    for para in text.split('\n') {
        let chars: Vec<char> = para.chars().collect();
        let n = chars.len();
        let p = layout(ParaIn {
            chars,
            look_of: vec![0; n],
            looks: vec![look.clone()],
            objs: vec![],
            empty_look: look,
            width,
            left: 0.0,
            right: 0.0,
            first: 0.0,
            align,
            spacing: (1.0, 0),
            tabs: vec![],
            bands: vec![],
        });
        for i in 0..p.lines.len() {
            draw_line(&p, i, 0.0, y, &mut out);
            y += p.lines[i].h;
        }
    }
    (out, y)
}
