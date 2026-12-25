//! Sheets on paper: page breaks, repeated titles, headers, charts and pictures; also the small icons of conditional formats.
use super::extra::*;
use super::*;
use crate::layout::Seg;
use ironcalc_base::cf_types::{CfIcon, Icon};

fn m(x: f32, y: f32) -> Seg {
    ('M', [x, y, 0.0, 0.0, 0.0, 0.0])
}
fn l(x: f32, y: f32) -> Seg {
    ('L', [x, y, 0.0, 0.0, 0.0, 0.0])
}
const Z: Seg = ('Z', [0.0; 6]);

/// `max` icons in 14 by 14 boxes, the first `count` in colour.
pub fn icon_items(i: &CfIcon, count: u32, max: u32, color: &str) -> Vec<Item> {
    let color = color.trim_start_matches('#').to_string();
    let mut out = vec![];
    for n in 0..max {
        let c = if n < count { color.clone() } else { "D9DBE0".into() };
        let poly = |p: &[(f32, f32)]| -> Item {
            let mut d: Vec<Seg> = p.iter().enumerate().map(|(i, p)| if i == 0 { m(p.0, p.1) } else { l(p.0, p.1) }).collect();
            d.push(Z);
            Item::Path { d, fill: Some(c.clone()), stroke: None }
        };
        let line = |p: Vec<Seg>, w: f32, c: &str| Item::Path { d: p, fill: None, stroke: Some((c.to_string(), w, 0)) };
        let disc = || {
            let (r, k) = (5.5, 5.5 * 0.5523);
            Item::Path { d: vec![m(7.0 - r, 7.0), ('C', [7.0 - r, 7.0 - k, 7.0 - k, 7.0 - r, 7.0, 7.0 - r]), ('C', [7.0 + k, 7.0 - r, 7.0 + r, 7.0 - k, 7.0 + r, 7.0]), ('C', [7.0 + r, 7.0 + k, 7.0 + k, 7.0 + r, 7.0, 7.0 + r]), ('C', [7.0 - k, 7.0 + r, 7.0 - r, 7.0 + k, 7.0 - r, 7.0]), Z], fill: Some(c.clone()), stroke: None }
        };
        let arrow = |deg: f32| {
            let a = deg.to_radians();
            let p: Vec<(f32, f32)> = [(0.0, -5.5), (4.6, -0.6), (1.6, -0.6), (1.6, 5.5), (-1.6, 5.5), (-1.6, -0.6), (-4.6, -0.6)].iter().map(|(x, y): &(f32, f32)| (7.0 + x * a.cos() - y * a.sin(), 7.0 + x * a.sin() + y * a.cos())).collect();
            poly(&p)
        };
        let v = match i.icon {
            Icon::ArrowUp => vec![arrow(0.0)],
            Icon::ArrowAngleUp => vec![arrow(45.0)],
            Icon::ArrowRight => vec![arrow(90.0)],
            Icon::ArrowAngleDown => vec![arrow(135.0)],
            Icon::ArrowDown => vec![arrow(180.0)],
            Icon::Circle => vec![disc()],
            Icon::TriangleUp | Icon::TriangleUpFilled => vec![poly(&[(7.0, 2.0), (12.5, 11.5), (1.5, 11.5)])],
            Icon::TriangleDown | Icon::TriangleDownFilled => vec![poly(&[(1.5, 2.5), (12.5, 2.5), (7.0, 12.0)])],
            Icon::FlatRectangle => vec![poly(&[(1.5, 5.5), (12.5, 5.5), (12.5, 8.5), (1.5, 8.5)])],
            Icon::Rhombus => vec![poly(&[(7.0, 1.5), (12.5, 7.0), (7.0, 12.5), (1.5, 7.0)])],
            Icon::Flag => vec![poly(&[(3.5, 1.5), (12.0, 4.5), (4.7, 7.5), (4.7, 12.5), (3.5, 12.5)])],
            Icon::Check => vec![line(vec![m(2.5, 7.5), l(5.8, 10.8), l(11.8, 3.5)], 2.2, &c)],
            Icon::Cross => vec![line(vec![m(3.0, 3.0), l(11.0, 11.0), m(11.0, 3.0), l(3.0, 11.0)], 2.2, &c)],
            Icon::Exclamation => vec![disc(), line(vec![m(7.0, 4.0), l(7.0, 7.6)], 1.6, "FFFFFF"), poly2("FFFFFF", &[(6.2, 9.0), (7.8, 9.0), (7.8, 10.5), (6.2, 10.5)])],
            Icon::Heart => vec![Item::Path { d: vec![m(7.0, 12.3), ('C', [0.5, 7.8, 1.0, 2.2, 4.2, 2.2]), ('C', [5.6, 2.2, 6.6, 3.0, 7.0, 4.0]), ('C', [7.4, 3.0, 8.4, 2.2, 9.8, 2.2]), ('C', [13.0, 2.2, 13.5, 7.8, 7.0, 12.3]), Z], fill: Some(c.clone()), stroke: None }],
            Icon::ThumbsUp => vec![poly(&[(2.0, 6.5), (4.5, 6.5), (7.0, 1.5), (8.7, 2.3), (8.2, 5.5), (12.0, 5.5), (11.0, 12.0), (2.0, 12.0)])],
            Icon::ThumbsDown => vec![poly(&[(2.0, 7.5), (4.5, 7.5), (7.0, 12.5), (8.7, 11.7), (8.2, 8.5), (12.0, 8.5), (11.0, 2.0), (2.0, 2.0)])],
            Icon::Star => vec![poly(&(0..10).map(|k| { let (a, r) = ((k as f32 * 36.0 - 90.0).to_radians(), if k % 2 == 0 { 6.0 } else { 2.6 }); (7.0 + r * a.cos(), 7.3 + r * a.sin()) }).collect::<Vec<_>>())],
        };
        for mut i in v {
            i.shift(n as f32 * 15.0, 0.0);
            out.push(i);
        }
    }
    out
}

fn poly2(c: &str, p: &[(f32, f32)]) -> Item {
    let mut d: Vec<Seg> = p.iter().enumerate().map(|(i, p)| if i == 0 { m(p.0, p.1) } else { l(p.0, p.1) }).collect();
    d.push(Z);
    Item::Path { d, fill: Some(c.into()), stroke: None }
}

/// Left, middle and right of a header as Excel writes them, with its codes filled in.
pub fn header(src: &str, page: usize, all: usize, file: &str, sheet: &str, now: &str) -> [String; 3] {
    let mut o = [String::new(), String::new(), String::new()];
    let mut at = 1;
    let c: Vec<char> = src.chars().collect();
    let mut i = 0;
    let (day, time) = now.split_once(' ').unwrap_or((now, ""));
    while i < c.len() {
        if c[i] != '&' || i + 1 >= c.len() {
            o[at].push(c[i]);
            i += 1;
            continue;
        }
        i += 1;
        match c[i] {
            'L' => at = 0,
            'C' => at = 1,
            'R' => at = 2,
            'P' => o[at] += &page.to_string(),
            'N' => o[at] += &all.to_string(),
            'D' => o[at] += day,
            'T' => o[at] += time,
            'F' => o[at] += file,
            'A' => o[at] += sheet,
            '&' => o[at].push('&'),
            // Font name, size and looks are left to the page.
            '"' => {
                i += 1;
                while i < c.len() && c[i] != '"' {
                    i += 1;
                }
            }
            'K' => i += 6.min(c.len() - i - 1),
            d if d.is_ascii_digit() => {
                while i + 1 < c.len() && c[i + 1].is_ascii_digit() {
                    i += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    o
}

type Line = (i32, f32, f32);

impl Book {
    /// Cells, charts and pictures that would be printed.
    fn printed(&self, s: u32) -> R4 {
        let x = self.x(s);
        if let Some(a) = x.page.area {
            let d = self.dim(s);
            return [a[0], a[1], if a[2] > 100_000 { d[2] } else { a[2] }, if a[3] > 5_000 { d[3] } else { a[3] }];
        }
        let mut r = self.dim(s);
        r[0] = 1;
        r[1] = 1;
        for t in &x.tables {
            r[2] = r[2].max(t.r[2]);
            r[3] = r[3].max(t.r[3]);
        }
        for (at, size) in x.charts.iter().map(|c| (c.at, c.size)).chain(x.pics.iter().map(|p| (p.at, p.size))) {
            for (i, rows) in [(0, true), (1, false)] {
                let mut left = size[1 - i] + at[2 + i];
                let mut k = at[i] as i32;
                while left > 0.0 && k < at[i] as i32 + 3000 {
                    left -= self.sizes(s, rows, k, k)[0];
                    k += 1;
                }
                let e = if rows { &mut r[2] } else { &mut r[3] };
                *e = (*e).max(k - 1);
            }
        }
        r
    }

    /// Pages for printing: page width, height and what is on it.
    pub fn pages(&self, s: u32, file: &str, now: &str) -> Vec<(f32, f32, Vec<Item>)> {
        let p = self.x(s).page.clone();
        let (pw, ph) = p.paper_size();
        let mg: Vec<f32> = p.m.iter().map(|v| *v as f32 * 72.0).collect();
        let (aw, ah) = ((pw - mg[0] - mg[1]).max(50.0), (ph - mg[2] - mg[3]).max(50.0));
        let r = self.printed(s);
        let ws: Vec<(i32, f32)> = (r[1]..=r[3]).zip(self.sizes(s, false, r[1], r[3])).filter(|x| x.1 > 0.0).map(|(i, w)| (i, w as f32 * 0.75)).collect();
        let hs: Vec<(i32, f32)> = (r[0]..=r[2]).zip(self.sizes(s, true, r[0], r[2])).filter(|x| x.1 > 0.0).map(|(i, w)| (i, w as f32 * 0.75)).collect();
        let (hw, hh) = if p.heads { (26.0, 15.0) } else { (0.0, 0.0) };
        let mut k = p.scale as f32 / 100.0;
        if let Some([fw, fh]) = p.fit {
            k = 1.0;
            if fw > 0 {
                k = k.min(aw * fw as f32 / (ws.iter().map(|w| w.1).sum::<f32>() + hw * fw as f32).max(1.0));
            }
            if fh > 0 {
                k = k.min(ah * fh as f32 / (hs.iter().map(|w| w.1).sum::<f32>() + hh * fh as f32).max(1.0));
            }
            k = k.max(0.1);
        }
        // Lines of each page, with the repeated ones in front.
        let cut = |v: &[(i32, f32)], room: f32, breaks: &[i32], rep: Option<[i32; 2]>| -> Vec<Vec<Line>> {
            let size = |i: i32| v.iter().find(|x| x.0 == i).map(|x| x.1 * k);
            let rep: Vec<(i32, f32)> = rep.map(|t| (t[0]..=t[1]).filter_map(|i| Some((i, size(i)?))).collect()).unwrap_or_default();
            let mut out: Vec<Vec<Line>> = vec![];
            let mut cur: Vec<Line> = vec![];
            let mut at = 0.0;
            for (i, w) in v.iter().map(|(i, w)| (*i, w * k)) {
                let forced = breaks.contains(&i) && !cur.is_empty();
                if forced || at + w > room + 0.5 && !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                    at = 0.0;
                    let own: f32 = rep.iter().map(|x| x.1).sum();
                    if own < room * 0.7 {
                        for (j, w) in rep.iter().filter(|x| x.0 < i) {
                            cur.push((*j, at, *w));
                            at += w;
                        }
                    }
                }
                cur.push((i, at, w));
                at += w;
            }
            if !cur.is_empty() || out.is_empty() {
                out.push(cur);
            }
            out
        };
        let cols = cut(&ws, aw - hw * k, &p.cbreaks, p.tcols);
        let rows = cut(&hs, ah - hh * k, &p.rbreaks, p.trows);
        let total = cols.len() * rows.len();
        let name = self.sheet_list().get(s as usize).map(|x| x.1.clone()).unwrap_or_default();
        let mut out = vec![];
        for cs in &cols {
            for rs in &rows {
                let wide = cs.last().map_or(0.0, |c| c.1 + c.2) + hw * k;
                let tall = rs.last().map_or(0.0, |c| c.1 + c.2) + hh * k;
                let x0 = mg[0] + if p.hc { ((aw - wide) / 2.0).max(0.0) } else { 0.0 } + hw * k;
                let y0 = mg[2] + if p.vc { ((ah - tall) / 2.0).max(0.0) } else { 0.0 } + hh * k;
                let mut items = self.block(s, (cs, rs), (x0, y0), k, p.grid);
                if p.heads {
                    let look = Look { font: fonts::resolve("Liberation Sans", false, false), size: 8.0 * k, color: "555555".into(), ..Default::default() };
                    let mut put = |t: &str, x: f32, y: f32, w: f32, h: f32| {
                        items.push(Item::Rect { x, y, w, h, color: "F0F1F4".into() });
                        for (a, b, c, d) in [(x, y, x + w, y), (x, y + h, x + w, y + h), (x, y, x, y + h), (x + w, y, x + w, y + h)] {
                            items.push(Item::Line { x0: a, y0: b, x1: c, y1: d, w: 0.4 * k, color: "B9BDC6".into() });
                        }
                        let (its, th) = layout::text_box(t, &look, w, Align::Center);
                        for mut i in its {
                            i.shift(x, y + (h - th) / 2.0);
                            items.push(i);
                        }
                    };
                    for c in cs {
                        put(&col_name(c.0), x0 + c.1, y0 - hh * k, c.2, hh * k);
                    }
                    for r in rs {
                        put(&r.0.to_string(), x0 - hw * k, y0 + r.1, hw * k, r.2);
                    }
                }
                self.objects(s, (cs, rs), (x0, y0), k, &mut items);
                let n = out.len() + 1;
                let look = Look { font: fonts::resolve("Laksaman", false, false), size: 11.0, color: "333333".into(), ..Default::default() };
                for (src, top) in [(&p.head, true), (&p.foot, false)] {
                    if src.is_empty() {
                        continue;
                    }
                    for (t, al) in header(src, n, total, file, &name, now).iter().zip([Align::Left, Align::Center, Align::Right]) {
                        if t.is_empty() {
                            continue;
                        }
                        let (its, h) = layout::text_box(t, &look, aw, al);
                        let y = if top { mg[4] } else { ph - mg[5] - h };
                        for mut i in its {
                            i.shift(mg[0], y);
                            items.push(i);
                        }
                    }
                }
                out.push((pw, ph, items));
            }
        }
        out
    }

    fn objects(&self, s: u32, (cs, rs): (&[Line], &[Line]), (x0, y0): (f32, f32), k: f32, out: &mut Vec<Item>) {
        let x = self.x(s);
        let place = |at: &[f64; 4]| -> Option<(f32, f32)> {
            let c = cs.iter().rev().find(|c| c.0 == at[1] as i32)?;
            let r = rs.iter().rev().find(|r| r.0 == at[0] as i32)?;
            Some((x0 + c.1 + at[3] as f32 * 0.75 * k, y0 + r.1 + at[2] as f32 * 0.75 * k))
        };
        // From the bottom up: what was added last lies on top.
        let mut all: Vec<(u32, Vec<Item>)> = vec![];
        for p in &x.pics {
            if let Some((x, y)) = place(&p.at) {
                all.push((p.id, vec![Item::Obj { x, y, w: p.size[0] as f32 * 0.75 * k, h: p.size[1] as f32 * 0.75 * k, id: p.id as usize }]));
            }
        }
        for c in &x.charts {
            if let Some((x, y)) = place(&c.at) {
                let (w, h) = (c.size[0] as f32, c.size[1] as f32);
                let mut out = vec![];
                for mut i in chart::draw(c, &self.chart_data(c), w, h, 0.75 * k).0 {
                    i.shift(x, y);
                    out.push(i);
                }
                let (w, h) = (w * 0.75 * k, h * 0.75 * k);
                out.push(Item::Path { d: vec![m(x, y), l(x + w, y), l(x + w, y + h), l(x, y + h), Z], fill: None, stroke: Some(("D5D8DE".into(), 0.6 * k, 0)) });
                all.push((c.id, out));
            }
        }
        all.sort_by_key(|a| a.0);
        out.extend(all.into_iter().flat_map(|a| a.1));
    }

    fn block(&self, s: u32, (cs, rs): (&[Line], &[Line]), (x0, y0): (f32, f32), k: f32, grid: bool) -> Vec<Item> {
        let mut out: Vec<Item> = vec![];
        let merges = self.um.get_merged_cells(s).unwrap_or_default();
        let hex = |c: &Color| self.um.resolve_color(c).trim_start_matches('#').to_string();
        let (mut texts, mut lines) = (vec![], vec![]);
        for &(r, ry, h) in rs {
            for (ci, &(c, cx, cw)) in cs.iter().enumerate() {
                let (x, y) = (x0 + cx, y0 + ry);
                let (mut w, mut ch, mut from) = (cw, h, Some((r, c)));
                if let Some(g) = merges.iter().find(|g| r >= g.row && r < g.row + g.height && c >= g.column && c < g.column + g.width) {
                    // The part of a merged cell that is on this page, drawn once from its first cell here.
                    let inx = |i: &&Line| i.0 >= g.column && i.0 < g.column + g.width;
                    let iny = |i: &&Line| i.0 >= g.row && i.0 < g.row + g.height;
                    let first = cs.iter().find(inx).map(|i| i.0) == Some(c) && rs.iter().find(iny).map(|i| i.0) == Some(r);
                    from = first.then_some((g.row, g.column));
                    w = cs.iter().filter(inx).map(|i| i.2).sum();
                    ch = rs.iter().filter(iny).map(|i| i.2).sum();
                }
                let look_at = |r: i32, c: i32| {
                    let e = self.um.get_extended_cell_style(s, r, c).ok();
                    let mut st = e.as_ref().map(|e| e.style.clone()).unwrap_or_default();
                    self.dress(s, r, c, &mut st);
                    (e, st)
                };
                let (e, st) = look_at(r, c);
                let b = &st.border;
                for (q, a) in [(&b.top, [x, y, x + cw, y]), (&b.bottom, [x, y + h, x + cw, y + h]), (&b.left, [x, y, x, y + h]), (&b.right, [x + cw, y, x + cw, y + h])] {
                    match q {
                        Some(q) => {
                            let t = match q.style { BorderStyle::Thin | BorderStyle::Dotted => 0.5, BorderStyle::Double => 0.5, BorderStyle::Thick => 1.8, _ => 1.1 } * k;
                            let color = if matches!(q.color, Color::None) { "000000".into() } else { hex(&q.color) };
                            if q.style == BorderStyle::Double {
                                let d = 0.9 * k;
                                let (dx, dy) = if a[0] == a[2] { (d, 0.0) } else { (0.0, d) };
                                for g in [-1.0, 1.0] {
                                    lines.push(Item::Line { x0: a[0] + dx * g, y0: a[1] + dy * g, x1: a[2] + dx * g, y1: a[3] + dy * g, w: t, color: color.clone() });
                                }
                            } else {
                                let dash = match q.style { BorderStyle::Dotted => 1, BorderStyle::MediumDashed | BorderStyle::MediumDashDot | BorderStyle::MediumDashDotDot | BorderStyle::SlantDashDot => 2, _ => 0 };
                                lines.push(Item::Path { d: vec![m(a[0], a[1]), l(a[2], a[3])], fill: None, stroke: Some((color, t, dash)) });
                            }
                        }
                        None if grid && from == Some((r, c)) && w == cw => lines.push(Item::Line { x0: a[0], y0: a[1], x1: a[2], y1: a[3], w: 0.3 * k, color: "B9BDC6".into() }),
                        None => {}
                    }
                }
                let Some((r, c)) = from else { continue };
                let (e, st) = if (r, c) == (rs.iter().find(|q| y0 + q.1 == y).map_or(0, |q| q.0), cs[ci].0) { (e, st) } else { look_at(r, c) };
                if !matches!(st.fill.color, Color::None) {
                    out.push(Item::Rect { x, y, w, h: ch, color: hex(&st.fill.color) });
                }
                let mut show = true;
                let mut left = 0.0;
                if let Some(e) = &e {
                    if let Some(d) = &e.data_bar {
                        show &= d.show_value;
                        let (a, v) = (d.axis_position as f32, d.value as f32);
                        let full = w - 3.0 * k;
                        let c = hex(if v >= 0.0 { &d.positive_color } else { &d.negative_color });
                        let c = if d.is_gradient { chart::tint(&c, 0.35) } else { c };
                        let (p, q) = if v >= 0.0 { (a, v) } else { (a + v, -v) };
                        out.push(Item::Rect { x: x + 1.5 * k + full * p.clamp(0.0, 1.0), y: y + 1.5 * k, w: full * q.clamp(0.0, 1.0), h: ch - 3.0 * k, color: c });
                    }
                    let icons = match (&e.icon, &e.rating) {
                        (Some(i), _) => Some((icon_items(i, 1, 1, &hex(&i.color)), 1, i.show_value)),
                        (_, Some(q)) => Some((icon_items(&CfIcon { icon: q.icon.clone(), color: q.color.clone(), show_value: true }, q.count, q.max, &hex(&q.color)), q.max, q.show_value)),
                        _ => None,
                    };
                    if let Some((its, n, v)) = icons {
                        show &= v;
                        let z = 0.75 * k;
                        left = (n as f32 * 15.0 + 3.0) * z;
                        texts.extend(its.into_iter().map(|i| scaled(i, z, x + 2.0 * k, y + ch - 14.0 * z - 2.0 * k)));
                    }
                }
                let t = if self.show_formulas { self.content(s, r, c) } else { self.styled_text(s, r, c, Some(&st)) };
                if t.is_empty() || !show {
                    continue;
                }
                let look = Look { font: fonts::resolve(&st.font.name, st.font.b, st.font.i), size: st.font.sz as f32 * k, color: if matches!(st.font.color, Color::None) { "000000".into() } else { hex(&st.font.color) }, u: st.font.u, strike: st.font.strike, ..Default::default() };
                let al = st.alignment.clone().unwrap_or_default();
                let num = matches!(self.um.get_cell_type(s, r, c), Ok(ironcalc_base::types::CellType::Number)) && !self.baht.contains_key(&(s, r, c));
                let align = match al.horizontal {
                    HorizontalAlignment::Center | HorizontalAlignment::CenterContinuous => Align::Center,
                    HorizontalAlignment::Right => Align::Right,
                    HorizontalAlignment::General if num => Align::Right,
                    _ => Align::Left,
                };
                let fx = self.x(s).fx.get(&(r, c)).copied().unwrap_or_default();
                let pad = 2.5 * k;
                let ind = fx.indent as f32 * 7.0 * k;
                if fx.rot > 0 && fx.rot != 255 {
                    let deg = if fx.rot <= 90 { -(fx.rot as f32) } else { fx.rot as f32 - 90.0 };
                    let (its, th) = layout::text_box(&t, &look, 1e4, Align::Left);
                    let tw = its.iter().map(|i| if let Item::Text { x, w, .. } = i { x + w } else { 0.0 }).fold(0.0, f32::max);
                    let items = its.into_iter().map(|mut i| { i.shift(-tw / 2.0, -th / 2.0); i }).collect();
                    let up = (tw * deg.to_radians().sin().abs() + th * deg.to_radians().cos().abs()) / 2.0;
                    let cy = match al.vertical { VerticalAlignment::Top => y + up + pad, VerticalAlignment::Center => y + ch / 2.0, _ => y + ch - up - pad };
                    texts.push(Item::Group { x: x + w / 2.0, y: cy, rot: deg, items });
                    continue;
                }
                let t = if fx.rot == 255 { t.chars().map(String::from).collect::<Vec<_>>().join("\n") } else { t };
                // Text runs on over empty cells to its right, as on screen.
                let mut room = w;
                if !al.wrap_text && align == Align::Left && !num {
                    for q in cs[ci + 1..].iter().take(60) {
                        if !self.text(s, r, q.0).is_empty() {
                            break;
                        }
                        room += q.2;
                    }
                }
                let bw = if al.wrap_text || align != Align::Left { w - 2.0 * pad - ind - left } else { 1e4 };
                let (mut its, mut th) = layout::text_box(&t, &look, bw.max(4.0), align);
                let ends = |its: &[Item]| its.iter().map(|i| if let Item::Text { x, w, .. } = i { x + w } else { 0.0 }).fold(0.0, f32::max);
                if bw > 9e3 && ends(&its) > room - pad - ind - left {
                    let mut c: Vec<char> = t.chars().collect();
                    while c.len() > 1 && ends(&its) > room - pad - ind - left {
                        let keep = (c.len() as f32 * (room - pad - ind - left) / ends(&its)) as usize;
                        c.truncate(keep.clamp(1, c.len() - 1));
                        (its, th) = layout::text_box(&c.iter().collect::<String>(), &look, 1e4, align);
                    }
                }
                let dx = pad + left + if align == Align::Right { 0.0 } else { ind };
                let dy = match al.vertical { VerticalAlignment::Top => 0.0, VerticalAlignment::Center => (ch - th) / 2.0, _ => ch - th };
                for mut i in its {
                    i.shift(x + dx, y + dy);
                    texts.push(i);
                }
            }
        }
        out.extend(lines);
        out.extend(texts);
        out
    }
}

/// An icon at another size.
fn scaled(i: Item, z: f32, x: f32, y: f32) -> Item {
    match i {
        Item::Path { d, fill, stroke } => Item::Path {
            d: d.into_iter().map(|(c, p)| (c, [p[0] * z + x, p[1] * z + y, p[2] * z + x, p[3] * z + y, p[4] * z + x, p[5] * z + y])).collect(),
            fill,
            stroke: stroke.map(|s| (s.0, s.1 * z, s.2)),
        },
        i => i,
    }
}
