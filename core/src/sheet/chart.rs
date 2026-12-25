//! Charts: drawn as plain items for the screen and for PDF, and read from and written to chart parts.
use super::extra::{refs, Chart, Rf, Ser};
use crate::fonts;
use crate::layout::{self, Align, Item, Look, Seg};
use crate::xml::{self, esc, El};

/// Series colours in fixed order; checked for colour-blind readers.
pub const COLORS: [&str; 8] = ["257DE0", "F47230", "00B894", "F2A600", "EE7FAC", "008A17", "6A4CE2", "EC4647"];
const INK: &str = "191919";
const SOFT: &str = "666666";
const GRID: &str = "E3E5E9";

#[derive(Clone, Debug, Default)]
pub struct Points {
    pub name: String,
    pub vals: Vec<Option<f64>>,
    /// The values as their cells show them.
    pub text: Vec<String>,
    /// Horizontal values, for scatter charts.
    pub xs: Vec<Option<f64>>,
}

#[derive(Clone, Debug, Default)]
pub struct Data {
    pub cats: Vec<String>,
    pub ser: Vec<Points>,
    pub percent: bool,
}

/// Something under the pointer: x, y, width, height, text.
pub type Hit = (f32, f32, f32, f32, String);

pub fn color(c: &Chart, i: usize) -> String {
    match c.ser.get(i) {
        Some(s) if s.color.len() >= 6 => s.color.trim_start_matches('#').to_uppercase(),
        _ => COLORS[i % COLORS.len()].into(),
    }
}

/// Mix towards white: 0 keeps the colour, 1 is white.
pub fn tint(c: &str, t: f32) -> String {
    let (r, g, b) = crate::pdfgen::rgb(c);
    let f = |v: f32| ((v + (1.0 - v) * t) * 255.0).round() as u8;
    format!("{:02X}{:02X}{:02X}", f(r), f(g), f(b))
}

struct Pen {
    k: f32,
    out: Vec<Item>,
}

impl Pen {
    fn look(&self, size: f32, bold: bool, color: &str) -> Look {
        Look { font: fonts::resolve("Noto Sans Thai", bold, false), size: size * self.k, color: color.into(), ..Default::default() }
    }
    fn wide(&self, s: &str, size: f32, bold: bool) -> f32 {
        let (its, _) = layout::text_box(s, &self.look(size, bold, INK), 1e5, Align::Left);
        its.iter().map(|i| if let Item::Text { x, w, .. } = i { x + w } else { 0.0 }).fold(0.0, f32::max) / self.k
    }
    /// Cut with … until it fits.
    fn cut(&self, s: &str, size: f32, max: f32) -> String {
        if self.wide(s, size, false) <= max {
            return s.into();
        }
        let mut c: Vec<char> = s.chars().collect();
        while c.len() > 1 {
            c.pop();
            while c.len() > 1 && c.last().is_some_and(|c| crate::thai::is_mark(*c)) {
                c.pop();
            }
            let t: String = c.iter().collect::<String>() + "…";
            if self.wide(&t, size, false) <= max {
                return t;
            }
        }
        "…".into()
    }
    /// `ax` 0 left, .5 middle, 1 right of x; y is the middle of the text.
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, s: &str, x: f32, y: f32, size: f32, ax: f32, bold: bool, color: &str) {
        let l = self.look(size, bold, color);
        let (its, h) = layout::text_box(s, &l, 1e5, Align::Left);
        let w = self.wide(s, size, bold);
        for mut i in its {
            i.shift((x - w * ax) * self.k, y * self.k - h / 2.0);
            self.out.push(i);
        }
    }
    fn turned(&mut self, s: &str, x: f32, y: f32, size: f32) {
        let mut p = Pen { k: self.k, out: vec![] };
        p.text(s, 0.0, 0.0, size, 0.5, false, SOFT);
        self.out.push(Item::Group { x: x * self.k, y: y * self.k, rot: -90.0, items: p.out });
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: &str) {
        let k = self.k;
        self.out.push(Item::Rect { x: x * k, y: y * k, w: w * k, h: h * k, color: c.into() });
    }
    fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, w: f32, c: &str) {
        let k = self.k;
        self.out.push(Item::Line { x0: x0 * k, y0: y0 * k, x1: x1 * k, y1: y1 * k, w: w * k, color: c.into() });
    }
    fn path(&mut self, mut d: Vec<Seg>, fill: Option<&str>, stroke: Option<(&str, f32)>) {
        for s in &mut d {
            for v in &mut s.1 {
                *v *= self.k;
            }
        }
        self.out.push(Item::Path { d, fill: fill.map(Into::into), stroke: stroke.map(|(c, w)| (c.into(), w * self.k, 0)) });
    }
    /// Bar with a rounded end where the value is.
    fn bar(&mut self, r: [f32; 4], end: char, c: &str) {
        let [x, y, w, h] = r;
        let q = 3f32.min(w / 2.0).min(h / 2.0);
        if q < 0.8 {
            return self.rect(x, y, w.max(0.5), h.max(0.5), c);
        }
        let (m, l) = (|x, y| ('M', [x, y, 0.0, 0.0, 0.0, 0.0]), |x, y| ('L', [x, y, 0.0, 0.0, 0.0, 0.0]));
        let z = ('Z', [0.0; 6]);
        let (r, b) = (x + w, y + h);
        let d = match end {
            't' => vec![m(x, b), l(x, y + q), ('C', [x, y, x, y, x + q, y]), l(r - q, y), ('C', [r, y, r, y, r, y + q]), l(r, b), z],
            'b' => vec![m(x, y), l(r, y), l(r, b - q), ('C', [r, b, r, b, r - q, b]), l(x + q, b), ('C', [x, b, x, b, x, b - q]), z],
            'r' => vec![m(x, y), l(r - q, y), ('C', [r, y, r, y, r, y + q]), l(r, b - q), ('C', [r, b, r, b, r - q, b]), l(x, b), z],
            _ => vec![m(r, y), l(x + q, y), ('C', [x, y, x, y, x, y + q]), l(x, b - q), ('C', [x, b, x, b, x + q, b]), l(r, b), z],
        };
        self.path(d, Some(c), None);
    }
    fn dot(&mut self, x: f32, y: f32, r: f32, c: &str) {
        for (r, c) in [(r + 1.5, "FFFFFF"), (r, c)] {
            let q = r * 0.5523;
            let d = vec![('M', [x - r, y, 0.0, 0.0, 0.0, 0.0]), ('C', [x - r, y - q, x - q, y - r, x, y - r]), ('C', [x + q, y - r, x + r, y - q, x + r, y]), ('C', [x + r, y + q, x + q, y + r, x, y + r]), ('C', [x - q, y + r, x - r, y + q, x - r, y]), ('Z', [0.0; 6])];
            self.path(d, Some(c), None);
        }
    }
}

/// Clean axis steps that cover the values.
pub fn ticks(mut lo: f64, mut hi: f64, n: f64) -> (f64, f64, f64) {
    if hi - lo < 1e-12 {
        hi = if lo.abs() < 1e-12 { 1.0 } else { lo + lo.abs() };
        if lo < 0.0 && hi <= 0.0 {
            hi = 0.0;
        }
    }
    let raw = (hi - lo) / n;
    let p = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0].into_iter().map(|m| m * p).find(|s| *s >= raw * 0.999).unwrap_or(raw);
    lo = (lo / step + 1e-9).floor() * step;
    hi = (hi / step - 1e-9).ceil() * step;
    (lo, hi, step)
}

pub fn num(v: f64, step: f64) -> String {
    let d = if step >= 1.0 || step <= 0.0 { if step.fract().abs() > 1e-9 { 1 } else { 0 } } else { (-step.log10()).ceil() as usize + usize::from((step * 10f64.powf((-step.log10()).ceil())).fract() > 1e-6) };
    let s = format!("{:.*}", d.min(8), v.abs());
    let (a, b) = s.split_once('.').unwrap_or((s.as_str(), ""));
    let mut o = String::new();
    for (i, c) in a.chars().enumerate() {
        if i > 0 && (a.len() - i) % 3 == 0 {
            o.push(',');
        }
        o.push(c);
    }
    if !b.is_empty() {
        o += &format!(".{b}");
    }
    if v < 0.0 && o.chars().any(|c| ('1'..='9').contains(&c)) { format!("-{o}") } else { o }
}

/// Curve through the points.
fn curve(p: &[(f32, f32)], smooth: bool) -> Vec<Seg> {
    let mut d = vec![];
    for (i, a) in p.iter().enumerate() {
        if i == 0 {
            d.push(('M', [a.0, a.1, 0.0, 0.0, 0.0, 0.0]));
        } else if smooth {
            let (b, z, n) = (p[i - 1], p[i.saturating_sub(2)], p[(i + 1).min(p.len() - 1)]);
            d.push(('C', [b.0 + (a.0 - z.0) / 6.0, b.1 + (a.1 - z.1) / 6.0, a.0 - (n.0 - b.0) / 6.0, a.1 - (n.1 - b.1) / 6.0, a.0, a.1]));
        } else {
            d.push(('L', [a.0, a.1, 0.0, 0.0, 0.0, 0.0]));
        }
    }
    d
}

/// Draw in a `w` by `h` box; everything is multiplied by `k`.
pub fn draw(c: &Chart, d: &Data, w: f32, h: f32, k: f32) -> (Vec<Item>, Vec<Hit>) {
    let mut p = Pen { k, out: vec![] };
    let mut hits: Vec<Hit> = vec![];
    p.rect(0.0, 0.0, w, h, "FFFFFF");
    let (mut x0, mut y0, mut x1, mut y1) = (14.0, 12.0, w - 14.0, h - 12.0);
    if !c.title.is_empty() {
        let t = p.cut(&c.title, 14.0, w - 28.0);
        p.text(&t, w / 2.0, y0 + 9.0, 14.0, 0.5, true, INK);
        y0 += 28.0;
    }
    let round = matches!(c.kind.as_str(), "pie" | "doughnut");
    let n = d.cats.len().max(d.ser.iter().map(|s| s.vals.len()).max().unwrap_or(0));
    if d.ser.is_empty() || n == 0 || d.ser.iter().all(|s| s.vals.iter().all(|v| v.is_none())) {
        p.text("ยังไม่มีตัวเลขในช่วงที่เลือก", w / 2.0, (y0 + y1) / 2.0, 12.0, 0.5, false, SOFT);
        return (p.out, hits);
    }
    let cat = |i: usize| d.cats.get(i).cloned().unwrap_or_else(|| (i + 1).to_string());
    let slice = |i: usize| COLORS[i % 8].to_string();
    // Legend
    let names: Vec<(String, String)> = if round {
        (0..n).map(|i| (cat(i), slice(i))).collect()
    } else if d.ser.len() > 1 {
        d.ser.iter().enumerate().map(|(i, s)| (s.name.clone(), color(c, i))).collect()
    } else {
        vec![]
    };
    if !c.legend.is_empty() && !names.is_empty() {
        let side = matches!(c.legend.as_str(), "r" | "l");
        let max = if side { w * 0.32 } else { w * 0.5 };
        let its: Vec<(String, f32, &String)> = names.iter().map(|(t, c)| { let t = p.cut(t, 11.0, max); let l = p.wide(&t, 11.0, false); (t, l + 16.0, c) }).collect();
        if side {
            let lw = its.iter().map(|i| i.1).fold(0.0, f32::max);
            let rows = its.len().min(((y1 - y0) / 18.0) as usize);
            let lx = if c.legend == "r" { x1 - lw } else { x0 };
            let mut y = (y0 + y1) / 2.0 - rows as f32 * 9.0 + 9.0;
            for (t, _, col) in its.iter().take(rows) {
                p.rect(lx, y - 5.0, 10.0, 10.0, col);
                p.text(t, lx + 15.0, y, 11.0, 0.0, false, SOFT);
                y += 18.0;
            }
            if c.legend == "r" { x1 -= lw + 14.0 } else { x0 += lw + 14.0 }
        } else {
            let mut rows: Vec<Vec<usize>> = vec![vec![]];
            let mut at = 0.0;
            for (i, t) in its.iter().enumerate() {
                if at + t.1 > w - 28.0 && !rows.last().unwrap().is_empty() {
                    rows.push(vec![]);
                    at = 0.0;
                }
                rows.last_mut().unwrap().push(i);
                at += t.1 + 14.0;
            }
            rows.truncate(((h * 0.3 / 18.0) as usize).max(1));
            let lh = rows.len() as f32 * 18.0;
            let mut y = if c.legend == "t" { y0 + 9.0 } else { y1 - lh + 11.0 };
            for r in &rows {
                let tw: f32 = r.iter().map(|i| its[*i].1 + 14.0).sum::<f32>() - 14.0;
                let mut x = (w - tw) / 2.0;
                for i in r {
                    p.rect(x, y - 5.0, 10.0, 10.0, its[*i].2);
                    p.text(&its[*i].0, x + 15.0, y, 11.0, 0.0, false, SOFT);
                    x += its[*i].1 + 14.0;
                }
                y += 18.0;
            }
            if c.legend == "t" { y0 += lh + 6.0 } else { y1 -= lh + 6.0 }
        }
    }
    if x1 - x0 < 30.0 || y1 - y0 < 30.0 {
        return (p.out, hits);
    }
    let val = |s: &Points, i: usize| s.vals.get(i).copied().flatten();
    let shown = |s: &Points, i: usize| s.text.get(i).cloned().unwrap_or_default();
    if round {
        let rings = if c.kind == "pie" { 1 } else { d.ser.len() };
        let (cx, cy, rad) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0, ((x1 - x0).min(y1 - y0) / 2.0 - if c.labels { 6.0 } else { 0.0 }).max(10.0));
        let hole = if c.kind == "pie" { 0.0 } else { rad * 0.55 };
        for (ri, s) in d.ser.iter().take(rings).enumerate() {
            let sum: f64 = (0..n).filter_map(|i| val(s, i)).filter(|v| *v > 0.0).sum();
            let (ro, rn) = (rad - (rad - hole) / rings as f32 * ri as f32, rad - (rad - hole) / rings as f32 * (ri + 1) as f32);
            let mut a = -std::f32::consts::FRAC_PI_2;
            for i in 0..n {
                let Some(v) = val(s, i).filter(|v| *v > 0.0) else { continue };
                let part = (v / sum) as f32;
                let da = part * std::f32::consts::TAU;
                let steps = (da / 0.7).ceil().max(1.0) as usize;
                let arc = |r: f32, from: f32, to: f32, first: char| -> Vec<Seg> {
                    let st = (to - from) / steps as f32;
                    let q = 4.0 / 3.0 * (st / 4.0).tan() * r;
                    let pt = |t: f32| (cx + r * t.cos(), cy + r * t.sin());
                    let f = pt(from);
                    let mut o = vec![(first, [f.0, f.1, 0.0, 0.0, 0.0, 0.0])];
                    for j in 0..steps {
                        let (t0, t1) = (from + st * j as f32, from + st * (j + 1) as f32);
                        let (u, v) = (pt(t0), pt(t1));
                        o.push(('C', [u.0 - q * t0.sin(), u.1 + q * t0.cos(), v.0 + q * t1.sin(), v.1 - q * t1.cos(), v.0, v.1]));
                    }
                    o
                };
                let mut path = arc(ro, a, a + da, 'M');
                if rn > 0.0 {
                    path.extend(arc(rn, a + da, a, 'L'));
                } else if part < 0.9999 {
                    path.push(('L', [cx, cy, 0.0, 0.0, 0.0, 0.0]));
                }
                path.push(('Z', [0.0; 6]));
                let col = slice(i);
                p.path(path, Some(&col), Some(("FFFFFF", 2.0)));
                let (mid, rm) = (a + da / 2.0, if rn > 0.0 { (ro + rn) / 2.0 } else { ro * 0.66 });
                let (mx, my) = (cx + rm * mid.cos(), cy + rm * mid.sin());
                let t = format!("{:.*}%", usize::from(part < 0.095), part * 100.0);
                if c.labels && da * rm > 26.0 && ro - rn > 16.0 {
                    p.text(&t, mx, my, 11.0, 0.5, true, if i % 8 == 3 { "0B0B0B" } else { "FFFFFF" });
                }
                hits.push((mx - 16.0, my - 16.0, 32.0, 32.0, format!("{}\n{} ({t})", cat(i), shown(s, i))));
                a += da;
            }
        }
        return (p.out, hits);
    }
    let stacked = c.group != "clustered" && c.kind != "scatter" && c.kind != "radar";
    let kind = |i: usize| c.ser.get(i).map(|s| s.kind.as_str()).filter(|k| !k.is_empty()).unwrap_or(&c.kind).to_string();
    let total = |i: usize| d.ser.iter().filter_map(|s| val(s, i)).map(f64::abs).sum::<f64>().max(1e-300);
    let get = |s: &Points, i: usize| val(s, i).map(|v| if c.group == "percent" && stacked { v / total(i) } else { v });
    // Value range
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for i in 0..n {
        let (mut pos, mut neg) = (0.0, 0.0);
        for (j, s) in d.ser.iter().enumerate() {
            let Some(v) = get(s, i) else { continue };
            if stacked && kind(j) == c.kind {
                if v >= 0.0 { pos += v } else { neg += v }
                lo = lo.min(neg);
                hi = hi.max(pos);
            } else {
                lo = lo.min(v);
                hi = hi.max(v);
            }
        }
    }
    let from_zero = !matches!(c.kind.as_str(), "line" | "scatter") || lo > 0.0 && lo < (hi - lo) * 5.0;
    if from_zero {
        lo = lo.min(0.0);
        hi = hi.max(0.0);
    }
    let along = if c.kind == "bar" { (x1 - x0) / 80.0 } else { (y1 - y0) / 42.0 } as f64;
    let (mut lo, mut hi, step) = ticks(c.min.unwrap_or(lo), c.max.unwrap_or(hi), along.clamp(2.0, 8.0));
    lo = c.min.unwrap_or(lo);
    hi = c.max.filter(|m| *m > lo).unwrap_or(hi);
    let pct = d.percent || c.group == "percent" && stacked;
    let label = |v: f64| if pct { format!("{}%", num(v * 100.0, step * 100.0)) } else { num(v, step) };
    let marks: Vec<f64> = (0..200).map(|i| (lo / step).ceil() * step + step * i as f64).take_while(|v| *v <= hi + step * 1e-6).collect();
    if c.kind == "radar" {
        let (cx, cy, rad) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0, ((x1 - x0) / 2.0 - 40.0).min((y1 - y0) / 2.0 - 16.0).max(10.0));
        let pt = |i: usize, v: f64| {
            let (a, r) = (i as f32 / n as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2, ((v - lo) / (hi - lo)).clamp(0.0, 1.0) as f32 * rad);
            (cx + r * a.cos(), cy + r * a.sin())
        };
        let ring = |v: &[(f32, f32)]| { let mut s = curve(v, false); s.push(('Z', [0.0; 6])); s };
        for m in &marks {
            p.path(ring(&(0..n).map(|i| pt(i, *m)).collect::<Vec<_>>()), None, Some((GRID, 1.0)));
        }
        for i in 0..n {
            let (a, b) = pt(i, hi);
            p.line(cx, cy, a, b, 1.0, GRID);
            let (tx, ty) = (cx + (a - cx) * (1.0 + 10.0 / rad), cy + (b - cy) * (1.0 + 10.0 / rad));
            let t = p.cut(&cat(i), 11.0, 90.0);
            p.text(&t, tx, ty, 11.0, if (a - cx).abs() < 2.0 { 0.5 } else if a > cx { 0.0 } else { 1.0 }, false, SOFT);
        }
        for (j, s) in d.ser.iter().enumerate() {
            let v: Vec<_> = (0..n).map(|i| pt(i, val(s, i).unwrap_or(lo))).collect();
            let col = color(c, j);
            p.path(ring(&v), None, Some((&col, 2.0)));
            for (i, q) in v.iter().enumerate() {
                if c.marks {
                    p.dot(q.0, q.1, 3.5, &col);
                }
                hits.push((q.0 - 8.0, q.1 - 8.0, 16.0, 16.0, format!("{} · {}\n{}", s.name, cat(i), shown(s, i))));
            }
        }
        for m in &marks {
            p.text(&label(*m), cx - 4.0, pt(0, *m).1, 9.0, 1.0, false, SOFT);
        }
        return (p.out, hits);
    }
    let flat = c.kind == "bar";
    if !c.yt.is_empty() {
        if flat { p.text(&c.yt, (x0 + x1) / 2.0, y1 - 6.0, 11.0, 0.5, false, SOFT); y1 -= 18.0; } else { p.turned(&c.yt, x0 + 6.0, (y0 + y1) / 2.0, 11.0); x0 += 18.0; }
    }
    if !c.xt.is_empty() {
        if flat { p.turned(&c.xt, x0 + 6.0, (y0 + y1) / 2.0, 11.0); x0 += 18.0; } else { p.text(&c.xt, (x0 + x1) / 2.0, y1 - 6.0, 11.0, 0.5, false, SOFT); y1 -= 18.0; }
    }
    let labels: Vec<String> = marks.iter().map(|m| label(*m)).collect();
    let lab_w = labels.iter().map(|l| p.wide(l, 10.5, false)).fold(0.0, f32::max);
    if flat {
        let cw = (0..n).map(|i| p.wide(&cat(i), 11.0, false)).fold(0.0, f32::max).min(w * 0.34);
        x0 += cw + 8.0;
        x1 -= lab_w / 2.0;
        y1 -= 18.0;
    } else {
        x0 += lab_w + 8.0;
        y1 -= 20.0;
        y0 += 5.0;
    }
    if x1 - x0 < 20.0 || y1 - y0 < 20.0 {
        return (p.out, hits);
    }
    let pos = |v: f64| {
        let t = ((v - lo) / (hi - lo)).clamp(0.0, 1.0) as f32;
        if flat { x0 + t * (x1 - x0) } else { y1 - t * (y1 - y0) }
    };
    for (m, l) in marks.iter().zip(&labels) {
        let q = pos(*m);
        if flat {
            if c.grid {
                p.line(q, y0, q, y1, 1.0, GRID);
            }
            p.text(l, q, y1 + 11.0, 10.5, 0.5, false, SOFT);
        } else {
            if c.grid {
                p.line(x0, q, x1, q, 1.0, GRID);
            }
            p.text(l, x0 - 7.0, q, 10.5, 1.0, false, SOFT);
        }
    }
    let base = pos(0f64.clamp(lo, hi));
    if c.kind == "scatter" {
        let xs = |s: &Points, i: usize| s.xs.get(i).copied().flatten().unwrap_or(i as f64 + 1.0);
        let all: Vec<f64> = d.ser.iter().flat_map(|s| (0..s.vals.len()).filter(|i| val(s, *i).is_some()).map(|i| xs(s, i))).collect();
        let (mut a, b) = (all.iter().copied().fold(f64::MAX, f64::min), all.iter().copied().fold(f64::MIN, f64::max));
        if a > 0.0 && a < (b - a) * 5.0 {
            a = 0.0;
        }
        let (a, b, st) = ticks(a, b, ((x1 - x0) / 80.0).clamp(2.0, 8.0) as f64);
        let px = |v: f64| x0 + ((v - a) / (b - a)) as f32 * (x1 - x0);
        let mut v = a;
        while v <= b + st * 1e-6 {
            if c.grid {
                p.line(px(v), y0, px(v), y1, 1.0, GRID);
            }
            p.text(&num(v, st), px(v), y1 + 11.0, 10.5, 0.5, false, SOFT);
            v += st;
        }
        p.line(x0, base, x1, base, 1.0, "B9BDC6");
        for (j, s) in d.ser.iter().enumerate() {
            let col = color(c, j);
            let pts: Vec<(usize, f32, f32)> = (0..s.vals.len()).filter_map(|i| val(s, i).map(|v| (i, px(xs(s, i)), pos(v)))).collect();
            if c.smooth {
                p.path(curve(&pts.iter().map(|q| (q.1, q.2)).collect::<Vec<_>>(), true), None, Some((&col, 2.0)));
            }
            for (i, x, y) in pts {
                p.dot(x, y, 4.0, &col);
                if c.labels {
                    p.text(&shown(s, i), x, y - 12.0, 10.0, 0.5, false, INK);
                }
                hits.push((x - 8.0, y - 8.0, 16.0, 16.0, format!("{}\n{}, {}", s.name, num(xs(s, i), st / 10.0), shown(s, i))));
            }
        }
        return (p.out, hits);
    }
    // Categories
    let band = if flat { (y1 - y0) / n as f32 } else { (x1 - x0) / n as f32 };
    let rev = flat && !c.rev;
    let mid = |i: usize| {
        let i = if rev { n - 1 - i } else { i } as f32;
        if flat { y0 + band * (i + 0.5) } else { x0 + band * (i + 0.5) }
    };
    let every = if flat {
        (15.0 / band).ceil().max(1.0) as usize
    } else {
        let wide = (0..n).map(|i| p.wide(&cat(i), 10.5, false)).fold(0.0, f32::max);
        // Long names are cut before most of them are left out.
        ((wide.min(70.0) + 8.0) / band).ceil().max(1.0) as usize
    };
    for i in (0..n).step_by(every) {
        if flat {
            let t = p.cut(&cat(i), 11.0, w * 0.34);
            p.text(&t, x0 - 7.0, mid(i), 11.0, 1.0, false, SOFT);
        } else {
            let t = p.cut(&cat(i), 10.5, (band * every as f32 - 6.0).max(12.0));
            p.text(&t, mid(i), y1 + 11.0, 10.5, 0.5, false, SOFT);
        }
    }
    // Areas, then bars, then lines on top.
    let of = |k: &str| (0..d.ser.len()).filter(|j| { let q = kind(*j); q == k || k == "col" && q == "bar" }).collect::<Vec<_>>();
    let areas = of("area");
    let mut under = vec![0.0; n];
    let mut layers = vec![];
    for j in &areas {
        let s = &d.ser[*j];
        let top: Vec<f64> = (0..n).map(|i| get(s, i).unwrap_or(0.0) + if stacked { under[i] } else { 0.0 }).collect();
        let bot = if stacked { under.clone() } else { vec![0f64.clamp(lo, hi); n] };
        if stacked {
            under.clone_from(&top);
        }
        layers.push((*j, top, bot));
    }
    let ax = |i: usize| if n > 1 && areas.len() == d.ser.len() { x0 + (x1 - x0) * i as f32 / (n - 1) as f32 } else { mid(i) };
    for (j, top, bot) in &layers {
        let col = color(c, *j);
        let up: Vec<_> = (0..n).map(|i| (ax(i), pos(top[i]))).collect();
        let mut path = curve(&up, false);
        path.extend((0..n).rev().map(|i| ('L', [ax(i), pos(bot[i]), 0.0, 0.0, 0.0, 0.0])));
        path.push(('Z', [0.0; 6]));
        p.path(path, Some(&tint(&col, if stacked { 0.45 } else { 0.72 })), None);
        p.path(curve(&up, false), None, Some((&col, 2.0)));
        for i in 0..n {
            hits.push((up[i].0 - band.min(24.0) / 2.0, up[i].1 - 8.0, band.min(24.0), 16.0, format!("{} · {}\n{}", d.ser[*j].name, cat(i), shown(&d.ser[*j], i))));
        }
    }
    let bars = of("col");
    if !bars.is_empty() {
        let slots = if stacked { 1.0 } else { bars.len() as f32 };
        let gap = if stacked || band * 0.72 / slots < 6.0 { 0.0 } else { 2.0 };
        let bw = ((band * 0.72 - gap * (slots - 1.0)) / slots).clamp(0.6, 46.0);
        let group = bw * slots + gap * (slots - 1.0);
        for i in 0..n {
            let (mut up, mut dn) = (0.0, 0.0);
            for (o, j) in bars.iter().enumerate() {
                let s = &d.ser[*j];
                let Some(v) = get(s, i) else { continue };
                let (a, b) = if stacked {
                    let acc = if v >= 0.0 { &mut up } else { &mut dn };
                    let a = *acc;
                    *acc += v;
                    (pos(a), pos(*acc))
                } else {
                    (base, pos(v))
                };
                let q = mid(i) - group / 2.0 + if stacked { 0.0 } else { o as f32 * (bw + gap) };
                let (s0, s1) = (a.min(b), a.max(b));
                let cut = if stacked && s1 - s0 > 4.0 { 1.5 } else { 0.0 };
                let col = color(c, *j);
                let inside = !(crate::pdfgen::rgb(&col).0 > 0.9 && crate::pdfgen::rgb(&col).1 > 0.6);
                let on = if inside { "FFFFFF" } else { "0B0B0B" };
                if flat {
                    let r = [if v < 0.0 { s0 } else { s0 + if a > base { cut } else { 0.0 } }, q, s1 - s0 - if a > base { cut } else { 0.0 }, bw];
                    p.bar(r, if v >= 0.0 { 'r' } else { 'l' }, &col);
                    if c.labels && bw > 9.0 {
                        let t = shown(s, i);
                        let tw = p.wide(&t, 10.0, false);
                        if stacked {
                            if tw + 6.0 < s1 - s0 { p.text(&t, (s0 + s1) / 2.0, q + bw / 2.0, 10.0, 0.5, false, on); }
                        } else {
                            p.text(&t, if v >= 0.0 { s1 + 4.0 } else { s0 - 4.0 }, q + bw / 2.0, 10.0, if v >= 0.0 { 0.0 } else { 1.0 }, false, INK);
                        }
                    }
                    hits.push((s0, q, (s1 - s0).max(6.0), bw.max(6.0), format!("{} · {}\n{}", s.name, cat(i), shown(s, i))));
                } else {
                    let r = [q, s0, bw, s1 - s0 - if a < base { cut } else { 0.0 }];
                    p.bar(r, if v >= 0.0 { 't' } else { 'b' }, &col);
                    if c.labels {
                        let t = shown(s, i);
                        let tw = p.wide(&t, 10.0, false);
                        if stacked {
                            if s1 - s0 > 15.0 && tw < bw - 2.0 { p.text(&t, q + bw / 2.0, (s0 + s1) / 2.0, 10.0, 0.5, false, on); }
                        } else if tw < bw + gap + (band - group) * 0.6 {
                            p.text(&t, q + bw / 2.0, if v >= 0.0 { s0 - 8.0 } else { s1 + 8.0 }, 10.0, 0.5, false, INK);
                        }
                    }
                    hits.push((q, s0, bw.max(6.0), (s1 - s0).max(6.0), format!("{} · {}\n{}", s.name, cat(i), shown(s, i))));
                }
            }
        }
    }
    if flat { p.line(base, y0, base, y1, 1.0, "B9BDC6") } else { p.line(x0, base, x1, base, 1.0, "B9BDC6") }
    let mut sum = vec![0.0; n];
    for j in of("line") {
        let s = &d.ser[j];
        let col = color(c, j);
        let mut run: Vec<(f32, f32)> = vec![];
        let mut all = vec![];
        for i in 0..=n {
            let v = if i < n { get(s, i) } else { None };
            match v {
                Some(v) => {
                    let v = if stacked && c.kind == "line" { sum[i] += v; sum[i] } else { v };
                    let q = (mid(i), pos(v));
                    run.push(q);
                    all.push((i, q));
                }
                None => {
                    if run.len() > 1 {
                        p.path(curve(&run, c.smooth), None, Some((&col, 2.0)));
                    } else if let Some(q) = run.first() {
                        p.dot(q.0, q.1, 3.0, &col);
                    }
                    run.clear();
                }
            }
        }
        for (i, q) in all {
            if c.marks {
                p.dot(q.0, q.1, 4.0, &col);
            }
            if c.labels {
                p.text(&shown(s, i), q.0, q.1 - 11.0, 10.0, 0.5, false, INK);
            }
            hits.push((q.0 - band.min(24.0) / 2.0, q.1 - 9.0, band.min(24.0), 18.0, format!("{} · {}\n{}", s.name, cat(i), shown(s, i))));
        }
    }
    (p.out, hits)
}

// ---- chart parts ----

fn local(e: &El) -> &str {
    e.name.rsplit(':').next().unwrap_or("")
}
/// Child by name, whatever the prefix.
pub fn kid<'a>(e: &'a El, n: &str) -> Option<&'a El> {
    e.els().find(|x| local(x) == n)
}
pub fn kids<'a>(e: &'a El, n: &'a str) -> impl Iterator<Item = &'a El> {
    e.els().filter(move |x| local(x) == n)
}
pub fn deep<'a>(e: &'a El, n: &str) -> Option<&'a El> {
    if local(e) == n { Some(e) } else { e.els().find_map(|x| deep(x, n)) }
}
fn val<'a>(e: &'a El, n: &str) -> Option<&'a str> {
    kid(e, n)?.attr("val")
}
fn flag(e: &El, n: &str) -> bool {
    kid(e, n).is_some_and(|x| !matches!(x.attr("val"), Some("0" | "false")))
}
fn rich(e: Option<&El>) -> String {
    fn go(e: &El, o: &mut String) {
        for x in e.els() {
            if local(x) == "p" && !o.is_empty() {
                o.push(' ');
            }
            if matches!(local(x), "t" | "v") { *o += &x.text() } else { go(x, o) }
        }
    }
    let mut o = String::new();
    if let Some(e) = e {
        go(e, &mut o);
    }
    o
}

/// None when it is a kind this app cannot show. `sheet` finds a sheet id, `theme` a theme colour.
pub fn read(bytes: &[u8], sheet: &dyn Fn(&str) -> Option<u32>, theme: &dyn Fn(&str) -> String) -> Option<Chart> {
    let x = xml::parse(bytes).ok()?;
    let ch = deep(&x, "chart")?;
    let plot = kid(ch, "plotArea")?;
    let mut c = Chart { legend: String::new(), grid: false, ..Default::default() };
    let find = |e: Option<&El>| -> Option<Rf> {
        let f = deep(e?, "f")?.text();
        let r = refs(f.trim().trim_matches(|c| c == '(' || c == ')')).into_iter().next()?;
        Some(Rf { s: sheet(r.sheet.as_deref()?)?, r: r.r })
    };
    let paint = |e: &El| -> String {
        let sp = kid(e, "spPr");
        let f = sp.and_then(|s| kid(s, "solidFill").or(kid(s, "ln").and_then(|l| kid(l, "solidFill"))));
        f.and_then(|f| f.els().next().map(|c| if local(c) == "srgbClr" { c.attr("val").unwrap_or("").to_string() } else { theme(c.attr("val").unwrap_or("")) })).unwrap_or_default()
    };
    let mut first = true;
    for g in plot.els() {
        let kind = match local(g) {
            "barChart" | "bar3DChart" => if val(g, "barDir") == Some("bar") { "bar" } else { "col" },
            "lineChart" | "line3DChart" => "line",
            "areaChart" | "area3DChart" => "area",
            "pieChart" | "pie3DChart" | "ofPieChart" => "pie",
            "doughnutChart" => "doughnut",
            "scatterChart" => "scatter",
            "radarChart" => "radar",
            n if n.ends_with("Chart") => return None,
            _ => continue,
        };
        if first {
            c.kind = kind.into();
            c.group = match val(g, "grouping") { Some("stacked") => "stacked", Some("percentStacked") => "percent", _ => "clustered" }.into();
        }
        c.labels |= kid(g, "dLbls").is_some_and(|d| flag(d, "showVal") || flag(d, "showPercent"));
        for s in kids(g, "ser") {
            let tx = kid(s, "tx");
            let scatter = kind == "scatter";
            c.ser.push(Ser {
                name: rich(tx),
                nref: find(tx),
                cats: find(kid(s, if scatter { "xVal" } else { "cat" })),
                vals: find(kid(s, if scatter { "yVal" } else { "val" })),
                color: paint(s),
                kind: if kind == c.kind { String::new() } else { kind.into() },
            });
            c.labels |= kid(s, "dLbls").is_some_and(|d| flag(d, "showVal") || flag(d, "showPercent"));
            c.smooth |= kid(s, "smooth").is_some() && flag(s, "smooth");
            c.marks |= if kind == "line" { kid(s, "marker").and_then(|m| val(m, "symbol")).map_or(flag(g, "marker") && kid(g, "marker").is_some(), |m| m != "none") } else { kind == "scatter" };
        }
        first = false;
    }
    if first || c.ser.is_empty() || c.ser.iter().all(|s| s.vals.is_none()) {
        return None;
    }
    if let Some(t) = kid(ch, "title") {
        c.title = rich(kid(t, "tx"));
        if c.title.is_empty() && c.ser.len() == 1 {
            c.title.clone_from(&c.ser[0].name);
        }
    } else if c.ser.len() == 1 && !flag(ch, "autoTitleDeleted") {
        c.title.clone_from(&c.ser[0].name);
    }
    let mut vals = 0;
    for a in plot.els() {
        let title = rich(kid(a, "title").and_then(|t| kid(t, "tx")));
        match local(a) {
            "catAx" | "dateAx" => {
                c.xt = title;
                c.rev = kid(a, "scaling").and_then(|s| val(s, "orientation")) == Some("maxMin");
            }
            // The first value axis of a scatter chart is the horizontal one.
            "valAx" if c.kind == "scatter" && vals == 0 => {
                vals += 1;
                c.xt = title;
            }
            "valAx" if vals <= 1 => {
                vals += 2;
                c.yt = title;
                c.grid = kid(a, "majorGridlines").is_some();
                let s = kid(a, "scaling");
                c.min = s.and_then(|s| val(s, "min")).and_then(|v| v.parse().ok());
                c.max = s.and_then(|s| val(s, "max")).and_then(|v| v.parse().ok());
            }
            _ => {}
        }
    }
    if let Some(l) = kid(ch, "legend") {
        c.legend = match val(l, "legendPos") { Some("t") => "t", Some("b") => "b", Some("l") => "l", _ => "r" }.into();
    }
    Some(c)
}

fn title_xml(t: &str, size: u32, turned: bool) -> String {
    if t.is_empty() {
        return String::new();
    }
    let rot = if turned { r#" rot="-5400000" vert="horz""# } else { "" };
    format!(r#"<c:title><c:tx><c:rich><a:bodyPr{rot}/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="{size}" b="{b}"/></a:pPr><a:r><a:rPr lang="th-TH" sz="{size}" b="{b}"/><a:t>{}</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>"#, esc(t), b = u8::from(size > 1100))
}

pub fn write(c: &Chart, d: &Data, name: &dyn Fn(Rf) -> String) -> String {
    let fill = |col: &str| format!(r#"<a:solidFill><a:srgbClr val="{col}"/></a:solidFill>"#);
    let text = |r: Option<Rf>, v: &[String]| -> String {
        let pts: String = v.iter().enumerate().map(|(i, t)| format!(r#"<c:pt idx="{i}"><c:v>{}</c:v></c:pt>"#, esc(t))).collect();
        match r {
            Some(r) => format!(r#"<c:strRef><c:f>{}</c:f><c:strCache><c:ptCount val="{}"/>{pts}</c:strCache></c:strRef>"#, esc(&name(r)), v.len()),
            None => format!(r#"<c:strLit><c:ptCount val="{}"/>{pts}</c:strLit>"#, v.len()),
        }
    };
    let nums = |r: Rf, v: &[Option<f64>]| -> String {
        let pts: String = v.iter().enumerate().filter_map(|(i, t)| t.map(|t| format!(r#"<c:pt idx="{i}"><c:v>{t}</c:v></c:pt>"#))).collect();
        format!(r#"<c:numRef><c:f>{}</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="{}"/>{pts}</c:numCache></c:numRef>"#, esc(&name(r)), v.len())
    };
    let round = matches!(c.kind.as_str(), "pie" | "doughnut");
    let lab = |pct: bool| format!(r#"<c:dLbls><c:showLegendKey val="0"/><c:showVal val="{}"/><c:showCatName val="0"/><c:showSerName val="0"/><c:showPercent val="{}"/><c:showBubbleSize val="0"/></c:dLbls>"#, u8::from(!pct), u8::from(pct));
    let kind = |i: usize| if c.ser[i].kind.is_empty() { c.kind.clone() } else { c.ser[i].kind.clone() };
    let mut order: Vec<String> = vec![c.kind.clone()];
    for i in 0..c.ser.len() {
        if !order.contains(&kind(i)) {
            order.push(kind(i));
        }
    }
    let mut plot = String::new();
    for k in &order {
        let mut sers = String::new();
        for (i, s) in c.ser.iter().enumerate().filter(|(i, _)| kind(*i) == *k) {
            let Some(v) = s.vals else { continue };
            let dd = d.ser.get(i).cloned().unwrap_or_default();
            let col = color(c, i);
            let tx = match s.nref {
                Some(r) => format!("<c:tx>{}</c:tx>", text(Some(r), std::slice::from_ref(&dd.name))),
                None if s.name.is_empty() => String::new(),
                None => format!("<c:tx><c:v>{}</c:v></c:tx>", esc(&s.name)),
            };
            let line = matches!(k.as_str(), "line" | "scatter" | "radar");
            let sp = if round {
                String::new()
            } else if k == "scatter" && !c.smooth {
                r#"<c:spPr><a:ln w="19050"><a:noFill/></a:ln></c:spPr>"#.into()
            } else if line {
                format!(r#"<c:spPr><a:ln w="25400" cap="rnd">{}<a:round/></a:ln></c:spPr>"#, fill(&col))
            } else {
                format!("<c:spPr>{}</c:spPr>", fill(&col))
            };
            let inv = if matches!(k.as_str(), "col" | "bar") { r#"<c:invertIfNegative val="0"/>"# } else { "" };
            let mark = if !line {
                String::new()
            } else if c.marks || k == "scatter" {
                format!(r#"<c:marker><c:symbol val="circle"/><c:size val="7"/><c:spPr>{}<a:ln w="9525"><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill></a:ln></c:spPr></c:marker>"#, fill(&col))
            } else {
                r#"<c:marker><c:symbol val="none"/></c:marker>"#.into()
            };
            let dpt: String = if round {
                (0..dd.vals.len()).map(|i| format!(r#"<c:dPt><c:idx val="{i}"/><c:bubble3D val="0"/><c:spPr>{}<a:ln w="19050"><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill></a:ln></c:spPr></c:dPt>"#, fill(COLORS[i % 8]))).collect()
            } else {
                String::new()
            };
            let (ct, vt) = if k == "scatter" { ("xVal", "yVal") } else { ("cat", "val") };
            let cat = s.cats.map_or(String::new(), |r| format!("<c:{ct}>{}</c:{ct}>", if k == "scatter" { nums(r, &dd.xs) } else { text(Some(r), &d.cats) }));
            let smooth = if matches!(k.as_str(), "line" | "scatter") { format!(r#"<c:smooth val="{}"/>"#, u8::from(c.smooth)) } else { String::new() };
            sers += &format!(r#"<c:ser><c:idx val="{i}"/><c:order val="{i}"/>{tx}{sp}{inv}{mark}{dpt}{cat}<c:{vt}>{}</c:{vt}>{smooth}</c:ser>"#, nums(v, &dd.vals));
        }
        let labels = if c.labels { lab(round) } else { String::new() };
        let group = |clustered: &str| match c.group.as_str() { "stacked" => "stacked".to_string(), "percent" => "percentStacked".into(), _ => clustered.into() };
        const AX: &str = r#"<c:axId val="111111111"/><c:axId val="222222222"/>"#;
        plot += &match k.as_str() {
            "line" => format!(r#"<c:lineChart><c:grouping val="{}"/><c:varyColors val="0"/>{sers}{labels}<c:marker val="1"/>{AX}</c:lineChart>"#, if c.kind == "line" { group("standard") } else { "standard".into() }),
            "area" => format!(r#"<c:areaChart><c:grouping val="{}"/><c:varyColors val="0"/>{sers}{labels}{AX}</c:areaChart>"#, group("standard")),
            "pie" => format!(r#"<c:pieChart><c:varyColors val="1"/>{sers}{labels}<c:firstSliceAng val="0"/></c:pieChart>"#),
            "doughnut" => format!(r#"<c:doughnutChart><c:varyColors val="1"/>{sers}{labels}<c:firstSliceAng val="0"/><c:holeSize val="55"/></c:doughnutChart>"#),
            "scatter" => format!(r#"<c:scatterChart><c:scatterStyle val="lineMarker"/><c:varyColors val="0"/>{sers}{labels}{AX}</c:scatterChart>"#),
            "radar" => format!(r#"<c:radarChart><c:radarStyle val="marker"/><c:varyColors val="0"/>{sers}{labels}{AX}</c:radarChart>"#),
            _ => format!(r#"<c:barChart><c:barDir val="{k}"/><c:grouping val="{}"/><c:varyColors val="0"/>{sers}{labels}<c:gapWidth val="60"/>{}{AX}</c:barChart>"#, group("clustered"), if c.group == "clustered" { "" } else { r#"<c:overlap val="100"/>"# }),
        };
    }
    if !round {
        let flat = c.kind == "bar";
        let down = flat && c.rev;
        let soft = r#"<c:spPr><a:ln w="9525"><a:solidFill><a:srgbClr val="B9BDC6"/></a:solidFill></a:ln></c:spPr>"#;
        let (cp, vp) = if flat { ("l", "b") } else { ("b", "l") };
        let grid = if c.grid { r#"<c:majorGridlines><c:spPr><a:ln w="9525"><a:solidFill><a:srgbClr val="E3E5E9"/></a:solidFill></a:ln></c:spPr></c:majorGridlines>"# } else { "" };
        let tail = |cross: &str| format!(r#"<c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="{}"/>{soft}<c:crossAx val="{cross}"/>"#, if c.min.is_some_and(|m| m < 0.0) || cross == "222222222" { "low" } else { "nextTo" });
        let lim = |n: &str, v: Option<f64>| v.map_or(String::new(), |v| format!(r#"<c:{n} val="{v}"/>"#));
        let fmt = if d.percent || c.group == "percent" { r#"<c:numFmt formatCode="0%" sourceLinked="0"/>"# } else { r#"<c:numFmt formatCode="General" sourceLinked="1"/>"# };
        plot += &if c.kind == "scatter" {
            format!(r#"<c:valAx><c:axId val="111111111"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/>{grid}{}{}<c:crosses val="autoZero"/><c:crossBetween val="midCat"/></c:valAx>"#, title_xml(&c.xt, 1000, false), tail("222222222"))
        } else {
            format!(r#"<c:catAx><c:axId val="111111111"/><c:scaling><c:orientation val="{}"/></c:scaling><c:delete val="0"/><c:axPos val="{cp}"/>{}{}<c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx>"#, if down { "maxMin" } else { "minMax" }, title_xml(&c.xt, 1000, flat), tail("222222222"))
        };
        plot += &format!(
            r#"<c:valAx><c:axId val="222222222"/><c:scaling><c:orientation val="minMax"/>{}{}</c:scaling><c:delete val="0"/><c:axPos val="{vp}"/>{grid}{}{fmt}{}<c:crosses val="{}"/><c:crossBetween val="{}"/></c:valAx>"#,
            lim("max", c.max),
            lim("min", c.min),
            title_xml(&c.yt, 1000, !flat),
            tail("111111111"),
            if down { "max" } else { "autoZero" },
            if matches!(c.kind.as_str(), "scatter" | "area") { "midCat" } else { "between" }
        );
    }
    let legend = if c.legend.is_empty() || !round && c.ser.len() < 2 { String::new() } else { format!(r#"<c:legend><c:legendPos val="{}"/><c:overlay val="0"/></c:legend>"#, c.legend) };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:roundedCorners val="0"/><c:chart>{}<c:autoTitleDeleted val="{}"/><c:plotArea><c:layout/>{plot}</c:plotArea>{legend}<c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart><c:spPr><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:ln w="9525"><a:solidFill><a:srgbClr val="D5D8DE"/></a:solidFill></a:ln></c:spPr></c:chartSpace>"#,
        title_xml(&c.title, 1400, false),
        u8::from(c.title.is_empty())
    )
}
