//! Outlines of drawn shapes, and equations typed on one line, such as (-b±√(b^2-4ac))/(2a).
use crate::fonts;
use crate::layout::{self, Align, Item, Look, Seg};
use crate::xml::{esc, El, X};

fn m(x: f32, y: f32) -> Seg {
    ('M', [x, y, 0.0, 0.0, 0.0, 0.0])
}
fn l(x: f32, y: f32) -> Seg {
    ('L', [x, y, 0.0, 0.0, 0.0, 0.0])
}
fn c(a: f32, b: f32, d: f32, e: f32, x: f32, y: f32) -> Seg {
    ('C', [a, b, d, e, x, y])
}
const Z: Seg = ('Z', [0.0; 6]);
const K: f32 = 0.5523;

fn poly(p: &[(f32, f32)]) -> Vec<Seg> {
    let mut v: Vec<Seg> = p.iter().enumerate().map(|(i, p)| if i == 0 { m(p.0, p.1) } else { l(p.0, p.1) }).collect();
    v.push(Z);
    v
}

fn oval(x: f32, y: f32, w: f32, h: f32) -> Vec<Seg> {
    let (rx, ry, cx, cy) = (w / 2.0, h / 2.0, x + w / 2.0, y + h / 2.0);
    vec![m(cx - rx, cy), c(cx - rx, cy - ry * K, cx - rx * K, cy - ry, cx, cy - ry), c(cx + rx * K, cy - ry, cx + rx, cy - ry * K, cx + rx, cy), c(cx + rx, cy + ry * K, cx + rx * K, cy + ry, cx, cy + ry), c(cx - rx * K, cy + ry, cx - rx, cy + ry * K, cx - rx, cy), Z]
}

fn round(w: f32, h: f32, r: f32) -> Vec<Seg> {
    let q = r * (1.0 - K);
    vec![m(r, 0.0), l(w - r, 0.0), c(w - q, 0.0, w, q, w, r), l(w, h - r), c(w, h - q, w - q, h, w - r, h), l(r, h), c(q, h, 0.0, h - q, 0.0, h - r), l(0.0, r), c(0.0, q, q, 0.0, r, 0.0), Z]
}

pub fn is_line(geo: &str) -> bool {
    geo == "line" || geo.contains("Connector") && !geo.starts_with("flowChart")
}

/// Outline of a shape in a box of w × h.
pub fn outline(geo: &str, w: f32, h: f32, flip: (bool, bool)) -> Vec<Seg> {
    let s = w.min(h);
    let f = |p: &[(f32, f32)]| poly(&p.iter().map(|q| (q.0 * w, q.1 * h)).collect::<Vec<_>>());
    let ring = |n: usize, inner: f32| {
        let k = if inner > 0.0 { n * 2 } else { n };
        poly(&(0..k).map(|i| {
            let a = (i as f32 / k as f32) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
            let r = if inner > 0.0 && i % 2 == 1 { inner } else { 1.0 };
            (w / 2.0 * (1.0 + r * a.cos()), h / 2.0 * (1.0 + r * a.sin()))
        }).collect::<Vec<_>>())
    };
    // A point on the ellipse that fills the box, `r` times as far from the middle.
    let on = |a: f32, r: f32| (w / 2.0 * (1.0 + r * a.cos()), h / 2.0 * (1.0 + r * a.sin()));
    let mut d = match geo {
        g if is_line(g) => vec![m(0.0, 0.0), l(w, h)],
        "roundRect" | "flowChartAlternateProcess" => round(w, h, s * 0.1667),
        "flowChartTerminator" => round(w, h, s * 0.5),
        "ellipse" | "flowChartConnector" => oval(0.0, 0.0, w, h),
        "triangle" => f(&[(0.5, 0.0), (1.0, 1.0), (0.0, 1.0)]),
        "rtTriangle" => f(&[(0.0, 0.0), (1.0, 1.0), (0.0, 1.0)]),
        "diamond" | "flowChartDecision" => f(&[(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)]),
        "parallelogram" | "flowChartInputOutput" => poly(&[(s * 0.25, 0.0), (w, 0.0), (w - s * 0.25, h), (0.0, h)]),
        "trapezoid" => poly(&[(s * 0.25, 0.0), (w - s * 0.25, 0.0), (w, h), (0.0, h)]),
        "pentagon" => f(&[(0.5, 0.0), (1.0, 0.382), (0.809, 1.0), (0.191, 1.0), (0.0, 0.382)]),
        "hexagon" => poly(&[(s * 0.25, 0.0), (w - s * 0.25, 0.0), (w, h / 2.0), (w - s * 0.25, h), (s * 0.25, h), (0.0, h / 2.0)]),
        "octagon" => {
            let a = s * 0.293;
            poly(&[(a, 0.0), (w - a, 0.0), (w, a), (w, h - a), (w - a, h), (a, h), (0.0, h - a), (0.0, a)])
        }
        "plus" => {
            let a = s * 0.25;
            poly(&[(a, 0.0), (w - a, 0.0), (w - a, a), (w, a), (w, h - a), (w - a, h - a), (w - a, h), (a, h), (a, h - a), (0.0, h - a), (0.0, a), (a, a)])
        }
        "star4" => ring(4, 0.25),
        "star5" => ring(5, 0.382),
        "star6" => ring(6, 0.577),
        "star8" => ring(8, 0.75),
        "rightArrow" | "leftArrow" | "leftRightArrow" => {
            let a = (s * 0.5).min(w * 0.5);
            match geo {
                "rightArrow" => poly(&[(0.0, h * 0.25), (w - a, h * 0.25), (w - a, 0.0), (w, h * 0.5), (w - a, h), (w - a, h * 0.75), (0.0, h * 0.75)]),
                "leftArrow" => poly(&[(w, h * 0.25), (a, h * 0.25), (a, 0.0), (0.0, h * 0.5), (a, h), (a, h * 0.75), (w, h * 0.75)]),
                _ => poly(&[(0.0, h * 0.5), (a, 0.0), (a, h * 0.25), (w - a, h * 0.25), (w - a, 0.0), (w, h * 0.5), (w - a, h), (w - a, h * 0.75), (a, h * 0.75), (a, h)]),
            }
        }
        "upArrow" | "downArrow" => {
            let a = (s * 0.5).min(h * 0.5);
            let v = [(w * 0.25, h), (w * 0.25, a), (0.0, a), (w * 0.5, 0.0), (w, a), (w * 0.75, a), (w * 0.75, h)];
            poly(&if geo == "upArrow" { v } else { v.map(|p| (p.0, h - p.1)) })
        }
        "chevron" => poly(&[(0.0, 0.0), (w - s * 0.5, 0.0), (w, h / 2.0), (w - s * 0.5, h), (0.0, h), (s * 0.5, h / 2.0)]),
        "homePlate" => poly(&[(0.0, 0.0), (w - s * 0.5, 0.0), (w, h / 2.0), (w - s * 0.5, h), (0.0, h)]),
        "heart" => vec![m(w * 0.5, h * 0.25), c(w * 0.71, -h * 0.33, w * 1.52, h * 0.25, w * 0.5, h), c(-w * 0.52, h * 0.25, w * 0.29, -h * 0.33, w * 0.5, h * 0.25), Z],
        "flowChartDocument" => vec![m(0.0, 0.0), l(w, 0.0), l(w, h * 0.8), c(w * 0.5, h * 0.8, w * 0.5, h * 1.1, 0.0, h * 0.93), Z],
        "can" | "flowChartMagneticDisk" => {
            let r = (s * 0.125).min(h * 0.25);
            let (a, b) = (w / 2.0 * K, r * K);
            let q = w / 2.0;
            vec![m(0.0, r), c(0.0, r - b, q - a, 0.0, q, 0.0), c(q + a, 0.0, w, r - b, w, r), l(w, h - r), c(w, h - r + b, q + a, h, q, h), c(q - a, h, 0.0, h - r + b, 0.0, h - r), Z, m(0.0, r), c(0.0, r + b, q - a, r * 2.0, q, r * 2.0), c(q + a, r * 2.0, w, r + b, w, r)]
        }
        "wedgeRectCallout" => poly(&[(0.0, 0.0), (w, 0.0), (w, h), (w * 0.417, h), (w * 0.292, h * 1.125), (w * 0.167, h), (0.0, h)]),
        "wedgeRoundRectCallout" => {
            let mut v = round(w, h, s * 0.1667);
            v.splice(6..6, [l(w * 0.417, h), l(w * 0.292, h * 1.125), l(w * 0.167, h)]);
            v
        }
        "wedgeEllipseCallout" => {
            let a = 0.625f32.atan2(-0.208_33);
            let mut v: Vec<_> = (0..=60).map(|i| on(a + 0.2 + i as f32 / 60.0 * (std::f32::consts::TAU - 0.4), 1.0)).collect();
            v.push((w * 0.292, h * 1.125));
            poly(&v)
        }
        "cloud" | "cloudCallout" => {
            let n = 9;
            let at = |i: usize| i as f32 / n as f32 * std::f32::consts::TAU + 0.35;
            let start = on(at(0), 0.8);
            let mut v = vec![m(start.0, start.1)];
            for i in 0..n {
                let (p, q, e) = (on(at(i) + 0.02, 1.08), on(at(i + 1) - 0.02, 1.08), on(at(i + 1), 0.8));
                v.push(c(p.0, p.1, q.0, q.1, e.0, e.1));
            }
            v.push(Z);
            v
        }
        "sun" => {
            let mut v = oval(w * 0.25, h * 0.25, w * 0.5, h * 0.5);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                v.extend(poly(&[on(a - 0.27, 0.64), on(a, 1.0), on(a + 0.27, 0.64)]));
            }
            v
        }
        "moon" => vec![m(w, 0.0), c(w * 0.45, 0.0, 0.0, h * 0.22, 0.0, h * 0.5), c(0.0, h * 0.78, w * 0.45, h, w, h), c(w * 0.7, h * 0.85, w * 0.5, h * 0.7, w * 0.5, h * 0.5), c(w * 0.5, h * 0.3, w * 0.7, h * 0.15, w, 0.0), Z],
        "upDownArrow" => {
            let a = (s * 0.5).min(h * 0.5);
            poly(&[(w * 0.5, 0.0), (w, a), (w * 0.75, a), (w * 0.75, h - a), (w, h - a), (w * 0.5, h), (0.0, h - a), (w * 0.25, h - a), (w * 0.25, a), (0.0, a)])
        }
        "bracketPair" => {
            let r = s * 0.1667;
            let q = r * (1.0 - K);
            vec![m(r, 0.0), c(q, 0.0, 0.0, q, 0.0, r), l(0.0, h - r), c(0.0, h - q, q, h, r, h), m(w - r, 0.0), c(w - q, 0.0, w, q, w, r), l(w, h - r), c(w, h - q, w - q, h, w - r, h)]
        }
        "bracePair" => {
            let r = s * 0.0833;
            let side = |x: &dyn Fn(f32) -> f32| {
                let k = h / 2.0;
                vec![m(x(2.0 * r), 0.0), c(x(1.4 * r), 0.0, x(r), r * 0.4, x(r), r), l(x(r), k - r), c(x(r), k - r * 0.4, x(r * 0.6), k, x(0.0), k), c(x(r * 0.6), k, x(r), k + r * 0.4, x(r), k + r), l(x(r), h - r), c(x(r), h - r * 0.4, x(1.4 * r), h, x(2.0 * r), h)]
            };
            let mut v = side(&|x| x);
            v.extend(side(&|x| w - x));
            v
        }
        _ => f(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]),
    };
    if flip.0 || flip.1 {
        for s in &mut d {
            for q in s.1.chunks_mut(2) {
                if flip.0 {
                    q[0] = w - q[0];
                }
                if flip.1 {
                    q[1] = h - q[1];
                }
            }
        }
    }
    d
}

/// Triangle at the end of a line going from a to b.
pub fn arrow_head(a: (f32, f32), b: (f32, f32), w: f32) -> Vec<Seg> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let n = dx.hypot(dy).max(0.01);
    let (ux, uy) = (dx / n, dy / n);
    let s = 3.0 + w * 3.0;
    poly(&[b, (b.0 - ux * s - uy * s * 0.5, b.1 - uy * s + ux * s * 0.5), (b.0 - ux * s + uy * s * 0.5, b.1 - uy * s - ux * s * 0.5)])
}

// ------------------------------------------------------------------ equations

#[derive(Clone, Debug, PartialEq)]
enum M {
    Row(Vec<M>),
    Text(String),
    Frac(Box<M>, Box<M>),
    Script(Box<M>, Option<Box<M>>, Option<Box<M>>),
    Root(Option<Box<M>>, Box<M>),
    Paren(char, char, Box<M>),
}

const NAMES: [(&str, &str); 44] = [
    ("alpha", "α"), ("beta", "β"), ("gamma", "γ"), ("delta", "δ"), ("epsilon", "ε"), ("theta", "θ"), ("lambda", "λ"), ("mu", "μ"), ("pi", "π"), ("rho", "ρ"), ("sigma", "σ"), ("tau", "τ"), ("phi", "φ"), ("omega", "ω"),
    ("Gamma", "Γ"), ("Delta", "Δ"), ("Theta", "Θ"), ("Lambda", "Λ"), ("Pi", "Π"), ("Sigma", "Σ"), ("Phi", "Φ"), ("Omega", "Ω"),
    ("sum", "∑"), ("prod", "∏"), ("int", "∫"), ("sqrt", "√"), ("infty", "∞"), ("times", "×"), ("div", "÷"), ("pm", "±"), ("le", "≤"), ("ge", "≥"), ("ne", "≠"), ("approx", "≈"), ("cdot", "⋅"), ("to", "→"), ("in", "∈"), ("partial", "∂"), ("degree", "°"), ("deg", "°"), ("angle", "∠"), ("therefore", "∴"), ("eta", "η"), ("psi", "ψ"),
];

fn tidy(s: &str) -> Vec<char> {
    let c: Vec<char> = s.chars().collect();
    let mut o = vec![];
    let mut i = 0;
    while i < c.len() {
        let mut j = i + (c[i] == '\\') as usize;
        let slash = j > i;
        while j < c.len() && c[j].is_ascii_alphabetic() {
            j += 1;
        }
        let word: String = c[i + slash as usize..j].iter().collect();
        if let Some(n) = NAMES.iter().find(|n| n.0 == word && (slash || n.0 == "sqrt")) {
            o.extend(n.1.chars());
            i = j;
        } else {
            let e = if j > i && !slash { j } else { i + 1 };
            o.extend(&c[i..e]);
            i = e;
        }
    }
    o
}

struct P {
    c: Vec<char>,
    i: usize,
}

const BIG: &str = "∑∏∫∮";

impl P {
    fn row(&mut self, end: &[char]) -> M {
        let mut v: Vec<M> = vec![];
        while self.i < self.c.len() && !end.contains(&self.c[self.i]) {
            if self.c[self.i] == '/' {
                self.i += 1;
                let top = v.pop().unwrap_or(M::Row(vec![]));
                let low = self.scripted();
                v.push(M::Frac(Box::new(bare(top)), Box::new(bare(low))));
            } else {
                let a = self.scripted();
                v.push(a);
            }
        }
        if v.len() == 1 { v.pop().unwrap() } else { M::Row(v) }
    }
    fn scripted(&mut self) -> M {
        let a = self.atom();
        let (mut lo, mut hi) = (None, None);
        while let Some(k) = self.c.get(self.i).copied().filter(|k| matches!(k, '^' | '_')) {
            self.i += 1;
            let s = Some(Box::new(bare(self.atom())));
            if k == '^' { hi = s } else { lo = s }
        }
        if lo.is_none() && hi.is_none() { a } else { M::Script(Box::new(a), lo, hi) }
    }
    fn atom(&mut self) -> M {
        let Some(&ch) = self.c.get(self.i) else { return M::Row(vec![]) };
        self.i += 1;
        match ch {
            '(' | '[' | '{' | '|' => {
                let close = match ch {
                    '(' => ')',
                    '[' => ']',
                    '{' => '}',
                    c => c,
                };
                let from = self.i;
                let inner = self.row(&[close]);
                if self.i < self.c.len() {
                    self.i += 1;
                    M::Paren(ch, close, Box::new(inner))
                } else {
                    // Not closed: an ordinary character.
                    self.i = from;
                    M::Text(ch.to_string())
                }
            }
            '√' => {
                if self.c.get(self.i) == Some(&'(') {
                    self.i += 1;
                    let a = self.row(&['&', ')']);
                    let amp = self.c.get(self.i) == Some(&'&');
                    self.i += 1;
                    if amp {
                        let b = self.row(&[')']);
                        self.i += 1;
                        return M::Root(Some(Box::new(a)), Box::new(b));
                    }
                    return M::Root(None, Box::new(a));
                }
                M::Root(None, Box::new(self.scripted()))
            }
            c if c.is_ascii_digit() || c == '.' => {
                let mut s = c.to_string();
                while let Some(&d) = self.c.get(self.i).filter(|d| d.is_ascii_digit() || matches!(**d, '.' | ',') && self.c.get(self.i + 1).is_some_and(|n| n.is_ascii_digit())) {
                    s.push(d);
                    self.i += 1;
                }
                M::Text(s)
            }
            c => {
                let mut s = c.to_string();
                while let Some(&d) = self.c.get(self.i).filter(|d| crate::thai::is_mark(**d) || crate::thai::is_thai(c) && crate::thai::is_thai(**d)) {
                    s.push(d);
                    self.i += 1;
                }
                // Names of functions stay together and upright.
                for f in ["sin", "cos", "tan", "log", "lim", "ln", "max", "min"] {
                    let n = f.len();
                    if self.c[self.i - 1..].iter().take(n).collect::<String>() == f && !self.c.get(self.i - 1 + n).is_some_and(|c| c.is_ascii_alphabetic()) {
                        self.i += n - 1;
                        return M::Text(f.into());
                    }
                }
                M::Text(s)
            }
        }
    }
}

/// Brackets that only group are not shown.
fn bare(a: M) -> M {
    match a {
        M::Paren('(', _, x) => *x,
        a => a,
    }
}

fn read(src: &str) -> M {
    let mut p = P { c: tidy(src), i: 0 };
    let mut v = vec![];
    while p.i < p.c.len() {
        v.push(p.row(&[]));
    }
    if v.len() == 1 { v.pop().unwrap() } else { M::Row(v) }
}

#[derive(Default)]
struct Bx {
    w: f32,
    /// Above and below the baseline.
    a: f32,
    d: f32,
    items: Vec<Item>,
}

impl Bx {
    fn put(&mut self, mut b: Bx, x: f32, y: f32) {
        b.items.iter_mut().for_each(|i| i.shift(x, y));
        self.items.append(&mut b.items);
        self.w = self.w.max(x + b.w);
        self.a = self.a.max(b.a - y);
        self.d = self.d.max(b.d + y);
    }
}

fn word(s: &str, size: f32, italic: bool, color: &str) -> Bx {
    let look = Look { font: fonts::resolve("Times New Roman", false, italic), size, color: color.into(), ..Default::default() };
    let own = fonts::get(look.font).asc * size;
    let (mut items, _) = layout::text_box(s, &look, 1e5, Align::Left);
    let y = items.iter().find_map(|i| if let Item::Text { y, .. } = i { Some(*y) } else { None }).unwrap_or(own);
    items.iter_mut().for_each(|i| i.shift(0.0, -y));
    let w = if s.trim().is_empty() { size * 0.25 } else { items.iter().map(|i| if let Item::Text { x, w, .. } = i { x + w } else { 0.0 }).fold(0.0, f32::max) };
    Bx { w, a: size * 0.72, d: size * 0.22, items }
}

fn stroke(p: &[(f32, f32)], w: f32, color: &str) -> Item {
    let mut d: Vec<Seg> = p.iter().map(|p| l(p.0, p.1)).collect();
    d[0].0 = 'M';
    Item::Path { d, fill: None, stroke: Some((color.into(), w, 0)) }
}

fn lay(a: &M, size: f32, col: &str) -> Bx {
    let t = (size * 0.05).max(0.5);
    let axis = size * 0.25;
    let small = (size * 0.7).max(5.0);
    match a {
        M::Text(s) => {
            let c = s.chars().next().unwrap_or(' ');
            if BIG.contains(c) {
                let mut b = word(s, size * 1.5, false, col);
                b.items.iter_mut().for_each(|i| i.shift(size * 0.05, size * 0.22));
                return Bx { w: b.w + size * 0.1, a: size * 0.95, d: size * 0.5, items: b.items };
            }
            let mut b = word(s, size, s.chars().count() == 1 && c.is_alphabetic() && !crate::thai::is_thai(c), col);
            let gap = if "=+−-±×÷<>≤≥≠≈→∈".contains(c) { size * 0.2 } else if s.len() > 1 && c.is_ascii_alphabetic() { size * 0.08 } else { 0.0 };
            b.items.iter_mut().for_each(|i| i.shift(gap, 0.0));
            b.w += gap * 2.0;
            b
        }
        M::Row(v) => {
            let mut o = Bx { a: size * 0.72, d: size * 0.22, ..Default::default() };
            for (i, m) in v.iter().enumerate() {
                let mut b = lay(m, size, col);
                // A sign at the start belongs to its number.
                if i == 0 && matches!(m, M::Text(s) if matches!(s.as_str(), "-" | "+" | "±" | "−")) {
                    b.items.iter_mut().for_each(|i| i.shift(-size * 0.2, 0.0));
                    b.w -= size * 0.35;
                }
                let x = o.w;
                o.put(b, x, 0.0);
            }
            o
        }
        M::Frac(n, d) => {
            let (n, d) = (lay(n, size * 0.9, col), lay(d, size * 0.9, col));
            let w = n.w.max(d.w) + size * 0.2;
            let mut o = Bx::default();
            let (nx, dx) = ((w - n.w) / 2.0, (w - d.w) / 2.0);
            let (ny, dy) = (-axis - t * 1.5 - n.d, -axis + t * 1.5 + d.a);
            o.put(n, nx, ny);
            o.put(d, dx, dy);
            o.items.push(stroke(&[(0.0, -axis), (w, -axis)], t, col));
            o.w = w + size * 0.08;
            o
        }
        M::Script(b, lo, hi) => {
            let big = matches!(b.as_ref(), M::Text(s) if BIG.contains(s.as_str()) && s != "∫" && s != "∮" || s == "lim");
            let mut o = lay(b, size, col);
            let (lo, hi) = (lo.as_ref().map(|m| lay(m, small, col)), hi.as_ref().map(|m| lay(m, small, col)));
            if big {
                let w = [o.w, lo.as_ref().map_or(0.0, |b| b.w), hi.as_ref().map_or(0.0, |b| b.w)].into_iter().fold(0.0, f32::max);
                let mut r = Bx::default();
                let (x, a, d) = ((w - o.w) / 2.0, o.a, o.d);
                r.put(o, x, 0.0);
                if let Some(b) = hi {
                    let (x, y) = ((w - b.w) / 2.0, -a - b.d);
                    r.put(b, x, y);
                }
                if let Some(b) = lo {
                    let (x, y) = ((w - b.w) / 2.0, d + b.a);
                    r.put(b, x, y);
                }
                r.w = w + size * 0.12;
                return r;
            }
            let (x, a, d) = (o.w, o.a, o.d);
            if let Some(b) = hi {
                let y = -(a - small * 0.35).max(size * 0.36);
                o.put(b, x, y);
            }
            if let Some(b) = lo {
                let y = (d - small * 0.05).max(size * 0.16);
                o.put(b, x, y);
            }
            o.w += size * 0.04;
            o
        }
        M::Root(n, e) => {
            let e = lay(e, size, col);
            let mut o = Bx::default();
            let mut x = 0.0;
            if let Some(n) = n {
                let n = lay(n, size * 0.55, col);
                x = (n.w - size * 0.25).max(0.0);
                o.put(n, 0.0, -size * 0.42);
            }
            let (a, d, w) = (e.a + size * 0.12, e.d, e.w);
            let s = size * 0.55;
            o.items.push(stroke(&[(x, -size * 0.22), (x + s * 0.25, -size * 0.32), (x + s * 0.55, d), (x + s, -a), (x + s + w + size * 0.08, -a)], t, col));
            o.put(e, x + s + size * 0.04, 0.0);
            o.a = o.a.max(a + t);
            o.w += size * 0.1;
            o
        }
        M::Paren(p, q, e) => {
            let e = lay(e, size, col);
            let mut o = Bx::default();
            let (a, d) = (e.a + size * 0.05, e.d + size * 0.03);
            let g = size * 0.3;
            let side = |c: char, x: f32, left: bool| {
                let (n, f) = if left { (x + g * 0.8, x + g * 0.25) } else { (x + g * 0.2, x + g * 0.75) };
                match c {
                    '(' | ')' => Item::Path { d: vec![m(n, -a), self::c(f, -a * 0.5, f, d - (a + d) * 0.25, n, d)], fill: None, stroke: Some((col.into(), t * 1.2, 0)) },
                    '[' | ']' => stroke(&[(n, -a), (f, -a), (f, d), (n, d)], t, col),
                    '{' | '}' => {
                        let (mid, k) = ((d - a) / 2.0, size * 0.12);
                        let z = if left { x + g * 0.05 } else { x + g * 0.95 };
                        stroke(&[(n, -a), (f, -a + k), (f, mid - k), (z, mid), (f, mid + k), (f, d - k), (n, d)], t, col)
                    }
                    _ => stroke(&[((n + f) / 2.0, -a), ((n + f) / 2.0, d)], t, col),
                }
            };
            let w = e.w;
            o.items.push(side(*p, 0.0, true));
            o.put(e, g, 0.0);
            o.items.push(side(*q, g + w, false));
            (o.w, o.a, o.d) = (w + g * 2.0, a, d);
            o
        }
    }
}

/// Draw an equation: width, height, height above the baseline, items from the top left.
pub fn math(src: &str, size: f32, color: &str) -> (f32, f32, f32, Vec<Item>) {
    let mut b = lay(&read(src), size, color);
    b.items.iter_mut().for_each(|i| i.shift(0.0, b.a));
    (b.w.max(4.0), b.a + b.d, b.a, b.items)
}

fn omml(a: &M, o: &mut String) {
    let arg = |tag: &str, a: &M, o: &mut String| {
        *o += &format!("<m:{tag}>");
        omml(a, o);
        *o += &format!("</m:{tag}>");
    };
    match a {
        M::Text(s) => *o += &format!("<m:r><w:rPr><w:rFonts w:ascii=\"Cambria Math\" w:hAnsi=\"Cambria Math\"/></w:rPr><m:t xml:space=\"preserve\">{}</m:t></m:r>", esc(s)),
        M::Row(v) => v.iter().for_each(|m| omml(m, o)),
        M::Frac(n, d) => {
            *o += "<m:f>";
            arg("num", n, o);
            arg("den", d, o);
            *o += "</m:f>";
        }
        M::Script(b, lo, hi) => {
            let tag = match (lo.is_some(), hi.is_some()) {
                (true, true) => "sSubSup",
                (true, false) => "sSub",
                _ => "sSup",
            };
            if let M::Text(s) = b.as_ref() {
                if s.chars().count() == 1 && BIG.contains(s.as_str()) {
                    let hide = |n: &str, on: bool| if on { format!("<m:{n} m:val=\"1\"/>") } else { String::new() };
                    *o += &format!("<m:nary><m:naryPr><m:chr m:val=\"{s}\"/><m:limLoc m:val=\"{}\"/>{}{}</m:naryPr>", if s == "∫" { "subSup" } else { "undOvr" }, hide("subHide", lo.is_none()), hide("supHide", hi.is_none()));
                    let none = M::Row(vec![]);
                    arg("sub", lo.as_deref().unwrap_or(&none), o);
                    arg("sup", hi.as_deref().unwrap_or(&none), o);
                    *o += "<m:e/></m:nary>";
                    return;
                }
            }
            *o += &format!("<m:{tag}>");
            arg("e", b, o);
            if let Some(m) = lo {
                arg("sub", m, o);
            }
            if let Some(m) = hi {
                arg("sup", m, o);
            }
            *o += &format!("</m:{tag}>");
        }
        M::Root(n, e) => {
            *o += if n.is_some() { "<m:rad>" } else { "<m:rad><m:radPr><m:degHide m:val=\"1\"/></m:radPr>" };
            arg("deg", n.as_deref().unwrap_or(&M::Row(vec![])), o);
            arg("e", e, o);
            *o += "</m:rad>";
        }
        M::Paren(p, q, e) => {
            *o += &format!("<m:d><m:dPr><m:begChr m:val=\"{p}\"/><m:endChr m:val=\"{q}\"/></m:dPr>");
            arg("e", e, o);
            *o += "</m:d>";
        }
    }
}

const M_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";

pub fn math_xml(src: &str) -> String {
    let mut o = format!("<m:oMath xmlns:m=\"{M_NS}\">");
    omml(&read(src), &mut o);
    o + "</m:oMath>"
}

/// The one-line form of an equation in a file, or None when it has something this program cannot draw.
pub fn math_src(e: &El) -> Option<String> {
    let mut o = String::new();
    for k in e.els() {
        let val = |p: &str, c: &str| k.child(p).and_then(|p| p.child(c)).map(|c| c.attr("m:val").unwrap_or("1").to_string());
        let arg = |n: &str| k.child(n).map_or(Some(String::new()), math_src);
        let one = |s: String| if s.chars().count() == 1 || s.chars().all(|c| c.is_ascii_digit()) && !s.is_empty() { s } else { format!("({s})") };
        match k.name.as_str() {
            "m:r" => o += &k.els().filter(|t| t.name == "m:t").map(|t| t.text()).collect::<String>(),
            "m:f" => o += &format!("{}/{}", one(arg("m:num")?), one(arg("m:den")?)),
            "m:sSup" => o += &format!("{}^{}", base(k)?, one(arg("m:sup")?)),
            "m:sSub" => o += &format!("{}_{}", base(k)?, one(arg("m:sub")?)),
            "m:sSubSup" => o += &format!("{}_{}^{}", base(k)?, one(arg("m:sub")?), one(arg("m:sup")?)),
            "m:rad" => {
                let (deg, e) = (arg("m:deg")?, arg("m:e")?);
                o += &if deg.is_empty() { format!("√({e})") } else { format!("√({deg}&{e})") };
            }
            "m:d" => {
                let (p, q) = (val("m:dPr", "m:begChr").unwrap_or("(".into()), val("m:dPr", "m:endChr").unwrap_or(")".into()));
                if !matches!((p.as_str(), q.as_str()), ("(", ")") | ("[", "]") | ("{", "}") | ("|", "|")) || k.els().filter(|e| e.name == "m:e").count() != 1 {
                    return None;
                }
                o += &format!("{p}{}{q}", arg("m:e")?);
            }
            "m:nary" => {
                o += &val("m:naryPr", "m:chr").unwrap_or("∫".into());
                for (n, c) in [("m:sub", '_'), ("m:sup", '^')] {
                    let s = arg(n)?;
                    if !s.is_empty() {
                        o += &format!("{c}{}", one(s));
                    }
                }
                o += &arg("m:e")?;
            }
            "m:func" => o += &format!("{} {}", arg("m:fName")?, arg("m:e")?),
            "m:box" => o += &arg("m:e")?,
            n if n.ends_with("Pr") => {}
            _ => return None,
        }
    }
    Some(o)
}

fn base(k: &El) -> Option<String> {
    let e = k.child("m:e")?;
    let s = math_src(e)?;
    let simple = e.kids.iter().filter(|k| matches!(k, X::El(_))).count() == 1 && (s.chars().count() <= 1 || e.child("m:d").is_some() || s.chars().all(|c| c.is_ascii_digit()));
    Some(if simple { s } else { format!("({s})") })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equations_round_trip() {
        for s in ["(-b±√(b^2-4ac))/(2a)", "∑_(i=1)^n x_i^2", "√(3&x+1)", "|x|=[a+b]", "sin θ/2", "พื้นที่=πr^2"] {
            let x = crate::xml::parse(math_xml(s).as_bytes()).unwrap();
            let back = math_src(&x).unwrap();
            assert_eq!(read(&back), read(s), "{s} -> {back}");
        }
        assert!(matches!(read("(a+b)/2"), M::Frac(..)));
        assert_eq!(read("\\alpha"), M::Text("α".into()));
        crate::tests::load_fonts();
        let (w, h, a, items) = math("1/2", 12.0, "000000");
        assert!(w > 5.0 && h > 14.0 && a < h && items.len() == 3);
    }
}
