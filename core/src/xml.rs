//! Small XML tree. Keeps prefixes and attribute order so unknown parts can be written back as they were.
use quick_xml::events::Event;
use quick_xml::Reader;

#[derive(Clone, Debug, PartialEq)]
pub enum X {
    El(El),
    Text(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct El {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub kids: Vec<X>,
}

pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o += "&amp;",
            '<' => o += "&lt;",
            '>' => o += "&gt;",
            '"' => o += "&quot;",
            '\n' => o += "&#10;",
            '\r' => o += "&#13;",
            c if c < ' ' && c != '\t' => {}
            c => o.push(c),
        }
    }
    o
}

impl El {
    pub fn els(&self) -> impl Iterator<Item = &El> {
        self.kids.iter().filter_map(|k| if let X::El(e) = k { Some(e) } else { None })
    }
    pub fn child(&self, name: &str) -> Option<&El> {
        self.els().find(|e| e.name == name)
    }
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|a| a.0 == name).map(|a| a.1.as_str())
    }
    /// w:val of a child element.
    pub fn val(&self, child: &str) -> Option<&str> {
        self.child(child)?.attr("w:val")
    }
    pub fn text(&self) -> String {
        self.kids
            .iter()
            .map(|k| match k {
                X::Text(t) => t.clone(),
                X::El(e) => e.text(),
            })
            .collect()
    }
    pub fn find(&self, name: &str) -> Option<&El> {
        if self.name == name {
            return Some(self);
        }
        self.els().find_map(|e| e.find(name))
    }
    pub fn find_mut(&mut self, name: &str) -> Option<&mut El> {
        if self.name == name {
            return Some(self);
        }
        self.kids.iter_mut().find_map(|k| if let X::El(e) = k { e.find_mut(name) } else { None })
    }
    pub fn child_mut(&mut self, name: &str) -> Option<&mut El> {
        self.kids.iter_mut().find_map(|k| if let X::El(e) = k { (e.name == name).then_some(e) } else { None })
    }
    pub fn set(&mut self, attr: &str, v: impl Into<String>) {
        let v = v.into();
        match self.attrs.iter_mut().find(|a| a.0 == attr) {
            Some(a) => a.1 = v,
            None => self.attrs.push((attr.into(), v)),
        }
    }
    pub fn drop_kids(&mut self, names: &[&str]) {
        self.kids.retain(|k| !matches!(k, X::El(e) if names.contains(&e.name.as_str())));
    }
    /// Every element below this one.
    pub fn each(&mut self, f: &mut dyn FnMut(&mut El)) {
        for k in &mut self.kids {
            if let X::El(e) = k {
                f(e);
                e.each(f);
            }
        }
    }
    pub fn open_tag(&self) -> String {
        let mut s = format!("<{}", self.name);
        for (k, v) in &self.attrs {
            s += &format!(" {k}=\"{}\"", esc(v));
        }
        s + ">"
    }
    pub fn write(&self, o: &mut String) {
        let t = self.open_tag();
        if self.kids.is_empty() {
            *o += &t[..t.len() - 1];
            *o += "/>";
            return;
        }
        *o += &t;
        for k in &self.kids {
            match k {
                X::El(e) => e.write(o),
                X::Text(t) => *o += &esc(t),
            }
        }
        *o += &format!("</{}>", self.name);
    }
    pub fn xml(&self) -> String {
        let mut s = String::new();
        self.write(&mut s);
        s
    }
}

fn entity(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        n => {
            let n = n.strip_prefix('#')?;
            let v = match n.strip_prefix('x').or(n.strip_prefix('X')) {
                Some(h) => u32::from_str_radix(h, 16).ok()?,
                None => n.parse().ok()?,
            };
            char::from_u32(v)?
        }
    })
}

fn unescape(s: &str) -> String {
    let mut o = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        o += &rest[..i];
        rest = &rest[i + 1..];
        match rest.find(';').and_then(|j| entity(&rest[..j]).map(|c| (j, c))) {
            Some((j, c)) => {
                o.push(c);
                rest = &rest[j + 1..];
            }
            None => o.push('&'),
        }
    }
    o + rest
}

fn decode(src: &[u8]) -> String {
    match src {
        [0xff, 0xfe, r @ ..] => String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        [0xfe, 0xff, r @ ..] => String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        [0xef, 0xbb, 0xbf, r @ ..] => String::from_utf8_lossy(r).into_owned(),
        r => String::from_utf8_lossy(r).into_owned(),
    }
}

pub fn parse(src: &[u8]) -> Result<El, String> {
    let bad = |e: String| format!("XML เสีย: {e}");
    let src = decode(src);
    let mut r = Reader::from_str(&src);
    let mut stack: Vec<El> = vec![El::default()];
    let el = |e: &quick_xml::events::BytesStart| -> Result<El, String> {
        let mut out = El { name: e.name().as_ref().to_string(), ..Default::default() };
        for a in e.attributes() {
            let a = a.map_err(|e| bad(e.to_string()))?;
            out.attrs.push((
                a.key.as_ref().to_string(),
                unescape(&a.value),
            ));
        }
        Ok(out)
    };
    let push_text = |stack: &mut Vec<El>, t: &str| {
        let top = stack.last_mut().unwrap();
        if let Some(X::Text(p)) = top.kids.last_mut() {
            p.push_str(t);
        } else {
            top.kids.push(X::Text(t.to_string()));
        }
    };
    loop {
        match r.read_event().map_err(|e| bad(e.to_string()))? {
            Event::Start(e) => {
                if stack.len() > 400 {
                    return Err(bad("ซ้อนลึกเกินไป".into()));
                }
                stack.push(el(&e)?)
            }
            Event::Empty(e) => {
                let e = el(&e)?;
                stack.last_mut().unwrap().kids.push(X::El(e));
            }
            Event::End(_) => {
                let e = stack.pop().unwrap();
                stack.last_mut().ok_or_else(|| bad("แท็กปิดเกิน".into()))?.kids.push(X::El(e));
            }
            Event::Text(t) => push_text(&mut stack, &unescape(&t)),
            Event::CData(t) => push_text(&mut stack, &t),
            Event::GeneralRef(g) => {
                let n = g.to_string();
                if let Some(c) = entity(&n) {
                    push_text(&mut stack, &c.to_string());
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if stack.len() != 1 {
        return Err(bad("แท็กไม่ปิด".into()));
    }
    let root = stack.pop().unwrap();
    root.kids.into_iter().find_map(|k| if let X::El(e) = k { Some(e) } else { None }).ok_or_else(|| bad("ว่างเปล่า".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let s = r#"<w:p a="1 &amp; 2"><w:t xml:space="preserve"> ก &lt;b&gt; </w:t><w:br/></w:p>"#;
        assert_eq!(parse(s.as_bytes()).unwrap().xml(), s);
        assert_eq!(parse(b"<a>&#3585;&#xE02;</a>").unwrap().text(), "กข");
        assert!(parse(b"<a><b></a>").is_err());
    }
}
