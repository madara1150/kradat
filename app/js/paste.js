// Reads formatted text from the clipboard (Word, Excel, web pages) into paragraphs and tables.
// The HTML is only parsed, never shown, so nothing in it runs or loads.
const BLOCK = new Set(['P', 'DIV', 'LI', 'H1', 'H2', 'H3', 'H4', 'H5', 'H6', 'BLOCKQUOTE', 'PRE', 'UL', 'OL', 'SECTION', 'ARTICLE', 'HEADER', 'FOOTER', 'MAIN', 'DL', 'DT', 'DD', 'FIGURE', 'FIGCAPTION', 'HR', 'CENTER']);
const SKIP = new Set(['STYLE', 'SCRIPT', 'HEAD', 'TITLE', 'META', 'LINK', 'TEMPLATE', 'NOSCRIPT', 'SVG', 'OBJECT', 'IFRAME']);
const PT = { pt: 1, px: .75, in: 72, cm: 28.35, mm: 2.835, em: 12, rem: 12 };
const NAMED = { 'xx-small': 7, 'x-small': 7.5, small: 10, medium: 12, large: 13.5, 'x-large': 18, 'xx-large': 24 };

const size = v => { const m = /^([\d.]+)(pt|px|in|cm|mm|em|rem)$/.exec(v); return m ? +m[1] * PT[m[2]] : NAMED[v]; };
const color = v => {
  const m = /^rgba?\((\d+), (\d+), (\d+)(?:, ([\d.]+))?\)$/.exec(v);
  if (m) return m[4] === '0' ? null : [m[1], m[2], m[3]].map(x => (+x).toString(16).padStart(2, '0')).join('').toUpperCase();
  const n = { windowtext: '000000', black: '000000', white: 'FFFFFF', red: 'FF0000', blue: '0000FF', yellow: 'FFFF00', green: '008000' }[v];
  return n || null;
};

export function readHtml(html) {
  const doc = new DOMParser().parseFromString(html, 'text/html');
  const rules = [];
  for (const s of doc.querySelectorAll('style')) {
    try {
      const c = new CSSStyleSheet(); c.replaceSync(s.textContent.replace(/<!--|-->/g, ''));
      for (const r of c.cssRules) if (r.selectorText && rules.length < 300) rules.push(r);
    } catch { /* a style sheet this browser cannot read only costs its formatting */ }
  }
  const styles = e => { const l = rules.filter(r => { try { return e.matches(r.selectorText); } catch { return false; } }).map(r => r.style); if (e.getAttribute('style')) l.push(e.style); return l; };

  const inherit = (e, f) => {
    const n = { ...f }, t = e.tagName;
    if (t === 'B' || t === 'STRONG' || t === 'TH') n.b = true;
    if (t === 'I' || t === 'EM') n.i = true;
    if (t === 'U' || t === 'INS') n.u = true;
    if (t === 'S' || t === 'STRIKE' || t === 'DEL') n.strike = true;
    if (t === 'SUP') n.va = 1; if (t === 'SUB') n.va = -1;
    if (t === 'MARK') n.hl = 'FFFF00';
    if (t === 'FONT') { if (e.color && /^#?[0-9a-f]{6}$/i.test(e.color)) n.color = e.color.replace('#', '').toUpperCase(); if (e.face) n.font = e.face.split(',')[0].trim(); }
    for (const s of styles(e)) {
      const w = s.fontWeight; if (w) n.b = w === 'bold' || +w >= 600;
      if (s.fontStyle) n.i = s.fontStyle !== 'normal';
      const d = s.textDecorationLine || s.textDecoration; if (d) { if (d.includes('underline')) n.u = true; if (d.includes('line-through')) n.strike = true; if (d === 'none') n.u = n.strike = false; }
      const z = size(s.fontSize); if (z) n.size = Math.round(z * 2) / 2;
      if (s.fontFamily) { const x = s.fontFamily.split(',')[0].replace(/["']/g, '').trim(); if (x && !/^(serif|sans-serif|monospace|inherit|initial|system-ui|-apple-system)$/i.test(x)) n.font = x; }
      const c = color(s.color); if (c) n.color = c;
      const bg = color(s.backgroundColor); if (bg && !BLOCK.has(t) && t !== 'TD' && t !== 'TH' && t !== 'BODY') n.hl = bg;
      if (s.verticalAlign === 'super') n.va = 1; else if (s.verticalAlign === 'sub') n.va = -1;
    }
    return n;
  };
  const clean = f => { const o = {}; for (const k of ['b', 'i', 'u', 'strike', 'va', 'size', 'font']) if (f[k]) o[k] = f[k]; if (f.color && f.color !== '000000') o.color = f.color; if (f.hl && f.hl !== 'FFFFFF') o.hl = f.hl; return o; };

  const walk = root => {
    const out = []; let p = null;
    const end = () => { if (p) { const l = p.t.at(-1); if (l) l[0] = l[0].replace(/ $/, ''); out.push(p); } p = null; };
    const open = c => p ||= { t: [], ...c };
    const add = (s, f, c, pre) => {
      if (!pre) { s = s.replace(/[ \t\r\n\f]+/g, ' '); const last = p?.t.at(-1)?.[0]; if (!last || / $/.test(last)) s = s.replace(/^ /, ''); }
      if (s) open(c).t.push([s.replace(/\u00a0/g, ' '), clean(f)]);
    };
    const go = (n, f, c, pre) => {
      if (n.nodeType === 3) return add(n.data, f, c, pre);
      if (n.nodeType !== 1 || SKIP.has(n.tagName.toUpperCase())) return;
      const st = n.getAttribute('style') || '', t = n.tagName;
      if (/mso-list:\s*ignore/i.test(st) || /display:\s*none/i.test(st)) return;
      if (t === 'BR') { if (p) p.t.push(['\u2028', {}]); else { open(c); end(); } return; }
      if (t === 'TABLE') {
        end();
        const rows = [...n.rows].slice(0, 200).map(r => [...r.cells].slice(0, 30).map(x => { const inner = walk(x); return inner.flatMap(i => i.rows ? i.rows.flat(2) : [i]); }));
        if (rows.length) out.push({ rows }); return;
      }
      const nf = inherit(n, f);
      if (!BLOCK.has(t)) { for (const k of n.childNodes) go(k, nf, c, pre || t === 'PRE'); return; }
      end();
      const nc = { ...c };
      for (const s of styles(n)) { const a = s.textAlign; if (a) nc.align = { center: 'center', right: 'right', end: 'right', justify: 'justify' }[a] || 'left'; }
      if (n.align) nc.align = n.align;
      const hd = /^H([1-3])$/.exec(t); if (hd) nc.head = +hd[1]; else delete nc.head;
      if (t === 'UL' || t === 'OL') { nc.level = c.list ? (c.level || 0) + 1 : 0; nc.list = t === 'UL' ? 9001 : 9002; }
      const mso = /mso-list:\s*l\d+ level(\d+)/i.exec(st);
      if (mso) { const mark = [...n.querySelectorAll('[style]')].find(x => /mso-list:\s*ignore/i.test(x.getAttribute('style')))?.textContent.trim() || ''; nc.list = /^[(]?\d/.test(mark) ? 9002 : /^[(]?[๐-๙]/.test(mark) ? 9003 : 9001; nc.level = mso[1] - 1; }
      for (const k of n.childNodes) go(k, nf, nc, pre || t === 'PRE');
      // An empty paragraph is a blank line; an empty wrapper is nothing.
      if (!p && t === 'P' && !n.textContent.trim()) open(nc);
      end();
    };
    for (const k of root.childNodes) go(k, {}, {}, false);
    end();
    return out;
  };
  // Line breaks inside a paragraph split it: simple, and it reads the same.
  const split = i => i.rows ? [{ rows: i.rows.map(r => r.map(c => c.flatMap(split))) }] : i.t.reduce((a, r) => { if (r[0] === '\u2028') a.push({ ...i, t: [] }); else a.at(-1).t.push(r); return a; }, [{ ...i, t: [] }]);
  const v = walk(doc.body).flatMap(split);
  while (v.length && v.at(-1).t && !v.at(-1).t.length) v.pop();
  return v;
}
