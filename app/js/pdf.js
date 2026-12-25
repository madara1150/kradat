// PDF editor. The page list and added objects live here as plain data that is never changed in place,
// so undo is a list of earlier states; the Rust core reads, rewrites and exports the pages.
import { K, J, draw, fontFor, errText } from './core.js';
import { h, tb, gap, icon, menu, colors, PALETTE, MARKS, toast, dialog, field, input, select, clamp } from './ui.js';
import { cmd, keys } from './mac.js';
import { findBar } from './find.js';

const GAP = 16, SHAPES = { rect: 'กรอบสี่เหลี่ยม', oval: 'วงรี', arrow: 'ลูกศร', line: 'เส้นตรง' };
const FONTS = ['TH Sarabun New', 'Angsana New', 'Loma', 'Garuda', 'Noto Sans Thai', 'Arial', 'Times New Roman', 'Calibri', 'Courier New'];
const mod = r => ((r % 360) + 360) % 360;

export class PdfEd {
  static async open(app, bytes) {
    const d = await PdfEd.load(bytes); if (!d) return null;
    return new PdfEd(app, d);
  }
  static async load(bytes) {
    let pw = '';
    for (let n = 0; ; n++) {
      try { return J(K.pdf_open(bytes, pw)); } catch (e) {
        if (!errText(e).includes('PASSWORD')) throw e;
        const i = input('', { type: 'password', autocomplete: 'off' });
        pw = await dialog('ไฟล์นี้มีรหัสผ่าน', [n > 0 && h('p', { style: 'color:var(--bad)' }, 'รหัสผ่านไม่ถูกต้อง ลองอีกครั้ง'), field('รหัสผ่าน', i)], [['ยกเลิก', null], ['เปิด', () => i.value, 'primary']]);
        if (pw == null) return null;
      }
    }
  }
  constructor(app, d) {
    this.app = app; this.kind = 'pdf'; this.ext = 'pdf'; this.locked = d.locked; this.zoom = 1; this.tool = 'cursor'; this.uid = 1;
    this.st = d.pages.map(([w, ht], i) => this.mk(d.src, i, w, ht)); this.past = []; this.next = [];
    this.opt = { color: '#d42a1e', mark: '#ffff00', ink: '#1f3f8f', sw: 2, fill: false, font: 'TH Sarabun New', size: 16, tcolor: '#000000' };
    this.bmp = new Map(); this.tx = new Map(); this.imgs = new Map(); this.boxes = new Map(); this.els = []; this.picked = new Set([0]); this.sel = null; this.hits = [];
    this.inner = h('div', { style: 'position:relative' }); this.stage = h('div.stage', { tabIndex: 0, 'aria-label': 'หน้า PDF' }, this.inner);
    this.list = h('div'); this.side = h('nav.side', { 'aria-label': 'หน้าทั้งหมด', style: 'width:196px', hidden: localStorage.sidePdf === '0' || innerWidth < 820 });
    this.host = h('div', { style: 'position:relative;min-width:0;min-height:0;display:grid' }, this.stage);
    const notes = [d.locked && 'ไฟล์นี้มีรหัสผ่านหรือถูกจำกัดสิทธิ์ จึงเปิดอ่านได้อย่างเดียว', d.signed && 'ไฟล์นี้มีลายเซ็นดิจิทัล ถ้าบันทึกหลังแก้ไข ลายเซ็นนั้นจะใช้ไม่ได้'].filter(Boolean);
    this.el = h('div.ed.pdf', { style: 'grid-template-rows:auto 1fr' }, h('div', { style: 'grid-column:1/-1;margin-bottom:-8px' }, notes.map(n => h('div.note', { role: 'note', style: 'margin-bottom:8px' }, n))), this.side, this.host);
    const pt = (n, l, f) => tb(n, l, f);
    this.side.append(this.pt = h('div.pg-tools', {}, pt('rotr', 'หมุนหน้า', () => this.rotate()), pt('trash', 'ลบหน้า', () => this.removePages()), pt('merge', 'แทรกหน้าจาก PDF อื่น', () => this.mergeFile()), pt('extract', 'แยกหน้าที่เลือกเป็นไฟล์ใหม่', () => this.extract())), this.list);
    if (d.locked) this.pt.hidden = true;
    this.events();
  }
  mk(src, page, w, ht) { return { id: this.uid++, src, page, rot: 0, edit: null, w, h: ht, objs: [] }; }

  // ---- state ----
  set(st, o = {}) {
    if (st === this.st) return;
    this.past.push(this.st); if (this.past.length > 200) this.past.shift(); this.next = []; this.st = st;
    this.app.changed(this); this.after(o);
  }
  after(o = {}) {
    if (this.sel && !this.obj(this.sel)) this.sel = null;
    this.picked = new Set([...this.picked].filter(i => i < this.st.length)); if (!this.picked.size) this.picked.add(0);
    if (o.light) this.overlays(); else this.layout();
    this.thumbs(); this.tools(); this.status();
  }
  undo(redo) {
    this.endText(); const [a, b] = redo ? [this.next, this.past] : [this.past, this.next]; if (!a.length) return;
    b.push(this.st); this.st = a.pop(); this.app.changed(this); this.after();
  }
  page(i, f) { return this.st.map((p, j) => j === i ? { ...p, ...f(p) } : p); }
  obj(s) { return this.st[s[0]]?.objs.find(o => o.id === s[1]); }
  putObj(i, o, more = {}) { o = { id: this.uid++, ...o }; this.set(this.page(i, p => ({ ...more, objs: [...p.objs, o] })), { light: !('edit' in more) }); this.sel = [i, o.id]; this.overlays(); this.tools(); return o; }
  change(s, f) { this.set(this.page(s[0], p => ({ objs: p.objs.map(o => o.id === s[1] ? { ...o, ...f(o) } : o) })), { light: true }); }
  delObj() { if (!this.sel) return; const [i, id] = this.sel; this.sel = null; this.set(this.page(i, p => ({ objs: p.objs.filter(o => o.id !== id) })), { light: true }); }

  // ---- geometry ----
  get k() { return this.zoom * 96 / 72; }
  dim(p) { return p.rot % 180 ? [p.h, p.w] : [p.w, p.h]; }
  /** Matrix from page coordinates seen at user rotation `pr` to those seen at the present one. */
  mat(p, pr, to = p.rot) { const [W, H] = pr % 180 ? [p.h, p.w] : [p.w, p.h]; return { 0: [1, 0, 0, 1, 0, 0], 90: [0, 1, -1, 0, H, 0], 180: [-1, 0, 0, -1, W, H], 270: [0, -1, 1, 0, 0, W] }[mod(to - pr)]; }
  inv(p, pr, x, y) { const [a, b, c, d, e, f] = this.mat(p, pr); return [a * (x - e) + b * (y - f), c * (x - e) + d * (y - f)]; }
  fwd(p, pr, x, y) { const [a, b, c, d, e, f] = this.mat(p, pr); return [a * x + c * y + e, b * x + d * y + f]; }
  rectTo(p, pr, r) { const a = this.fwd(p, pr, r[0], r[1]), b = this.fwd(p, pr, r[0] + r[2], r[1] + r[3]); return [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.abs(a[0] - b[0]), Math.abs(a[1] - b[1])]; }
  at(e) {
    const r = this.inner.getBoundingClientRect(), y = e.clientY - r.top; let i = this.els.findIndex(q => y < q.top + q.H + GAP / 2); if (i < 0) i = this.els.length - 1;
    const q = this.els[i]; return { i, x: (e.clientX - r.left - q.left) / this.k, y: (y - q.top) / this.k };
  }

  // ---- drawing ----
  layout() {
    const k = this.k, max = Math.max(...this.st.map(p => this.dim(p)[0])) * k, w = Math.max(this.stage.clientWidth, max + 40); let top = GAP;
    const old = new Map(this.els.map(q => [q.id, q]));
    this.els = this.st.map(p => {
      const [pw, ph] = this.dim(p), q = old.get(p.id) || { id: p.id, el: h('div.sheet-of', {}, h('canvas.ov'), h('div.sels'), h('div.lines')) }; old.delete(p.id);
      q.W = Math.round(pw * k); q.H = Math.round(ph * k); q.left = Math.round((w - q.W) / 2); q.top = top; top += q.H + GAP;
      Object.assign(q.el.style, { left: q.left + 'px', top: q.top + 'px', width: q.W + 'px', height: q.H + 'px' }); return q;
    });
    old.forEach(q => q.el.remove()); this.els.forEach(q => { if (!q.el.isConnected) this.inner.append(q.el); });
    this.inner.style.width = w + 'px'; this.inner.style.height = top + 'px';
    this.paint(); this.overlays();
  }
  seen() { const s = this.stage, a = s.scrollTop - 100, b = s.scrollTop + s.clientHeight + 100; return this.els.map((q, i) => i).filter(i => this.els[i].top < b && this.els[i].top + this.els[i].H > a); }
  key(p, sc) { return [p.src, p.page, p.edit, sc].join(); }
  /** Page picture as a bitmap; kept for the most recent pages. */
  raster(p, sc) {
    const key = this.key(p, sc); let b = this.bmp.get(key);
    if (!b) {
      const x = K.pdf_render(p.src, p.page, p.edit ?? undefined, sc), w = x.w, ht = x.h;
      b = h('canvas', { width: w, height: ht }); b.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(x.take().buffer), w, ht), 0, 0); x.free();
    } else this.bmp.delete(key);
    this.bmp.set(key, b); let area = 0;
    for (const c of this.bmp.values()) area += c.width * c.height;
    for (const [q, c] of this.bmp) { if (area < 9e7 || q === key) break; area -= c.width * c.height; this.bmp.delete(q); }
    return b;
  }
  blit(cv, p, b) {
    const t = p.rot % 180, w = t ? b.height : b.width, ht = t ? b.width : b.height; cv.width = w; cv.height = ht;
    const c = cv.getContext('2d'); c.translate(w / 2, ht / 2); c.rotate(p.rot * Math.PI / 180); c.drawImage(b, -b.width / 2, -b.height / 2);
  }
  paint() {
    if (this.painting || this.app.cur !== this) return; const sc = Math.round(Math.min(this.k * (devicePixelRatio || 1), 6) * 1000) / 1000;
    const vis = this.seen(); this.els.forEach((q, i) => { if (!vis.includes(i) && q.cv) { q.cv.remove(); q.cv = null; q.key = ''; } });
    const i = vis.find(i => this.els[i].key !== this.key(this.st[i], sc) + ',' + this.st[i].rot); if (i == null) return;
    // One page per frame, so scrolling stays responsive.
    const q = this.els[i], p = this.st[i];
    try { const b = this.raster(p, sc); if (!q.cv) { q.cv = h('canvas'); q.el.prepend(q.cv); } this.blit(q.cv, p, b); } catch (e) { console.error(e); if (!this.warned) { this.warned = true; toast('แสดงบางหน้าไม่ได้: ' + errText(e), true); } }
    q.key = this.key(p, sc) + ',' + p.rot; this.painting = true; requestAnimationFrame(() => { this.painting = false; this.paint(); });
  }
  overlays() {
    if (!this.els.length) return; const k = this.k, r = devicePixelRatio || 1;
    for (const i of this.seen()) {
      const q = this.els[i], p = this.st[i], cv = q.el.querySelector('.ov'); cv.width = Math.round(q.W * r); cv.height = Math.round(q.H * r);
      // Highlights darken what is under them, as they will in the saved file.
      cv.style.mixBlendMode = 'multiply'; const c = cv.getContext('2d'); let plain = false;
      for (const o of [...p.objs, ...(this.live?.i === i ? [this.live.o] : [])]) { if (o.id === this.editing?.id) continue; if (o.t !== 'hl') plain = true; this.drawObj(c, p, o, k * r); }
      if (plain && p.objs.every(o => o.t !== 'hl') && this.live?.o.t !== 'hl') cv.style.mixBlendMode = '';
      else if (plain) this.split(q, p, k * r); if (!(plain && cv.style.mixBlendMode)) q.el.querySelector('.ov2')?.remove();
      this.marks(q, p, i); this.lines(q, p, i);
    }
  }
  /** Highlights on one canvas (multiply), everything else on a second one above it. */
  split(q, p, s) {
    let b = q.el.querySelector('.ov2'); const a = q.el.querySelector('.ov'); if (!b) { b = h('canvas.ov.ov2'); a.after(b); } b.width = a.width; b.height = a.height;
    const ca = a.getContext('2d'), cb = b.getContext('2d'); ca.setTransform(1, 0, 0, 1, 0, 0); ca.clearRect(0, 0, a.width, a.height);
    for (const o of [...p.objs, ...(this.live && this.els[this.live.i] === q ? [this.live.o] : [])]) if (o.id !== this.editing?.id) this.drawObj(o.t === 'hl' ? ca : cb, p, o, s);
  }
  drawObj(c, p, o, s) {
    const [a, b, cc, d, e, f] = this.mat(p, o.pr); c.setTransform(a, b, cc, d, e * s, f * s); c.lineCap = c.lineJoin = 'round'; c.strokeStyle = c.fillStyle = o.color || '#000'; c.lineWidth = (o.sw || 1) * s;
    const ln = () => { c.beginPath(); c.moveTo(o.x * s, o.y * s); c.lineTo(o.x1 * s, o.y1 * s); };
    if (o.t === 'text') { c.translate(o.x * s, o.y * s); draw(c, this.box(o).items, s); } else if (o.t === 'hl') for (const r of o.rects) c.fillRect(...r.map(v => v * s));
    else if (o.t === 'line') for (const r of o.rects) { const y = (r[1] + r[3] * (o.strike ? .58 : .93)) * s; c.lineWidth = Math.max(r[3] / 18, .6) * s; c.beginPath(); c.moveTo(r[0] * s, y); c.lineTo((r[0] + r[2]) * s, y); c.stroke(); }
    else if (o.t === 'rect') o.fill ? c.fillRect(o.x * s, o.y * s, o.w * s, o.h * s) : c.strokeRect(o.x * s, o.y * s, o.w * s, o.h * s);
    else if (o.t === 'oval') { c.beginPath(); c.ellipse((o.x + o.w / 2) * s, (o.y + o.h / 2) * s, o.w / 2 * s, o.h / 2 * s, 0, 0, 7); o.fill ? c.fill() : c.stroke(); }
    else if (o.t === 'arrow') { ln(); if (o.head) { const g = Math.atan2(o.y1 - o.y, o.x1 - o.x), l = 6 + o.sw * 3; c.moveTo((o.x1 - l * Math.cos(g - .45)) * s, (o.y1 - l * Math.sin(g - .45)) * s); c.lineTo(o.x1 * s, o.y1 * s); c.lineTo((o.x1 - l * Math.cos(g + .45)) * s, (o.y1 - l * Math.sin(g + .45)) * s); } c.stroke(); }
    else if (o.t === 'ink') { c.beginPath(); const P = o.pts; c.moveTo(P[0][0] * s, P[0][1] * s); if (P.length === 1) c.lineTo(P[0][0] * s + .01, P[0][1] * s); for (let i = 1; i < P.length; i++) { const u = P[i - 1], v = P[i]; c.quadraticCurveTo(u[0] * s, u[1] * s, (u[0] + v[0]) / 2 * s, (u[1] + v[1]) / 2 * s); } const l = P.at(-1); c.lineTo(l[0] * s, l[1] * s); c.stroke(); }
    else if (o.t === 'img') { const m = this.imgs.get(o.img); if (m) c.drawImage(m, o.x * s, o.y * s, o.w * s, o.h * s); }
  }
  box(o) { let b = this.boxes.get(o); if (!b) { b = J(K.pdf_text_box(JSON.stringify(o))); if (this.boxes.size > 400) this.boxes.clear(); this.boxes.set(o, b); } return b; }
  bounds(o) {
    if (o.t === 'text') { const b = this.box(o); return [o.x, o.y, o.w, b.h]; } if (o.x1 != null) return [Math.min(o.x, o.x1), Math.min(o.y, o.y1), Math.abs(o.x1 - o.x), Math.abs(o.y1 - o.y)]; if (o.w != null) return [o.x, o.y, o.w, o.h];
    const P = o.pts || o.rects.flatMap(r => [[r[0], r[1]], [r[0] + r[2], r[1] + r[3]]]), X = P.map(q => q[0]), Y = P.map(q => q[1]); return [Math.min(...X), Math.min(...Y), Math.max(...X) - Math.min(...X), Math.max(...Y) - Math.min(...Y)];
  }
  marks(q, p, i) {
    const k = this.k, s = q.el.querySelector('.sels'), css = r => `left:${r[0] * k}px;top:${r[1] * k}px;width:${r[2] * k}px;height:${r[3] * k}px`; s.replaceChildren();
    this.hits.forEach((x, n) => { if (x.i === i) s.append(h('i' + (n === this.hit ? '.hit.cur' : '.hit'), { style: css(this.rectTo(p, 0, x.r)) })); });
    if (this.range?.i === i) this.range.rects.forEach(r => s.append(h('i', { style: css(this.rectTo(p, 0, r)) })));
    const o = this.sel?.[0] === i && this.obj(this.sel); if (!o || this.editing) return;
    const r = this.rectTo(p, o.pr, this.bounds(o)), size = ['img', 'rect', 'oval', 'text', 'arrow'].includes(o.t);
    s.append(h('div.box', { style: css([r[0] - 3 / k, r[1] - 3 / k, r[2] + 6 / k, r[3] + 6 / k]) }, size && h('b', { onpointerdown: e => this.grip(e) })));
  }

  // ---- text on the page ----
  text(p) {
    const key = [p.src, p.page, p.edit].join(); let t = this.tx.get(key);
    if (!t) { try { t = J(K.pdf_text(p.src, p.page, p.edit ?? undefined)); } catch (e) { console.warn(e); t = []; } if (this.tx.size > 60) this.tx.delete(this.tx.keys().next().value); this.tx.set(key, t); } return t;
  }
  /** Box around part of a line, `a` to `b` points along it; the line may run in any direction. */
  part(l, a, b) {
    const t = l.angle * Math.PI / 180, c = Math.cos(t), s = Math.sin(t), P = [[a, -.3], [b, -.3], [a, .95], [b, .95]].map(([u, v]) => [l.x + u * c + v * l.size * s, l.y + u * s - v * l.size * c]), X = P.map(q => q[0]), Y = P.map(q => q[1]);
    return [Math.min(...X), Math.min(...Y), Math.max(...X) - Math.min(...X), Math.max(...Y) - Math.min(...Y)];
  }
  lineRect(l) { return this.part(l, 0, l.w); }
  skew(l) { return Math.abs(l.angle - Math.round(l.angle / 90) * 90) > 1; }
  lines(q, p, i) {
    const el = q.el.querySelector('.lines'), key = this.tool === 'edit' ? [p.src, p.page, p.edit, p.rot, this.k].join() : ''; if (q.lk === key) return; q.lk = key; el.replaceChildren(); if (!key) return;
    for (const l of this.text(p)) {
      if (this.skew(l)) continue; const r = this.rectTo(p, 0, this.lineRect(l)), k = this.k;
      el.append(h('div.tl', { style: `left:${r[0] * k}px;top:${r[1] * k}px;width:${r[2] * k}px;height:${r[3] * k}px`, title: l.id == null ? 'ข้อความนี้อยู่ในส่วนที่ยังแก้ไม่ได้' : null, onclick: () => this.editLine(i, l) }));
    }
  }
  /** Line and letter position nearest to a point (page's own coordinates). */
  spot(p, x, y) {
    let best = null, bd = 1e9; const T = this.text(p), along = l => { const t = l.angle * Math.PI / 180, c = Math.cos(t), s = Math.sin(t); return [(x - l.x) * c + (y - l.y) * s, (x - l.x) * s - (y - l.y) * c]; };
    T.forEach((l, n) => { const [u, v] = along(l), dx = Math.max(-u, 0, u - l.w), dy = Math.max(v - l.size * .95, 0, -.3 * l.size - v), d = dy * 3 + dx; if (d < bd) { bd = d; best = [n, l]; } });
    if (!best) return null; const [n, l] = best, u = along(l)[0]; let c = 0; while (c < l.xs.length - 1 && (l.xs[c] + l.xs[c + 1]) / 2 < u) c++; return { n, c, d: bd };
  }
  between(p, a, b) {
    if (a.n > b.n || a.n === b.n && a.c > b.c) [a, b] = [b, a]; const T = this.text(p), rects = [], s = [];
    for (let n = a.n; n <= b.n; n++) { const l = T[n], t = [...(l.raw ?? l.s)], i = n === a.n ? a.c : 0, j = n === b.n ? b.c : l.xs.length - 1; if (j <= i) continue; rects.push(this.part(l, l.xs[i], l.xs[j])); s.push(K.thai_tool('normalize', t.slice(i, j).join(''))); }
    return { rects, text: s.join('\n') };
  }

  // ---- text boxes ----
  family(f) { const n = f.replace(/^[A-Z]{6}\+/, '').replace(/[-,](Bold|Italic|Regular|Oblique).*$/i, '').replace(/PSMT$|MT$|PS$/, ''); return /sarabun/i.test(n) ? 'TH Sarabun New' : /angsana/i.test(n) ? 'Angsana New' : /timesnew/i.test(n) ? 'Times New Roman' : n; }
  editLine(i, l) {
    if (this.locked) return toast('ไฟล์นี้อ่านได้อย่างเดียว', true); if (l.id == null) return toast('ข้อความนี้อยู่ในส่วนที่ยังแก้ไม่ได้', true);
    this.endText(); const pr = mod(-Math.round(l.angle / 90) * 90), M = this.mat(this.st[i], 0, pr), X = M[0] * l.x + M[2] * l.y + M[4], Y = M[1] * l.x + M[3] * l.y + M[5];
    const o = { t: 'text', pr, x: X, y: 0, w: Math.max(l.w * 1.02 + 2, 20), text: l.s, font: this.family(l.font), size: +l.size.toFixed(2), color: l.color.startsWith('#') ? l.color : '#' + l.color, b: l.b, i: /ital|obli/i.test(l.font), align: '' };
    o.y = Y - (this.box(o).items.find(x => x[0] === 't')?.[2] ?? l.size); this.typeIn(i, o, { line: l });
  }
  addText(i, x, y) { const p = this.st[i], [w] = this.dim(p), g = this.opt; this.typeIn(i, { t: 'text', pr: p.rot, x, y: y - g.size * .7, w: Math.max(60, Math.min(260, w - x - 12)), text: '', font: g.font, size: g.size, color: g.tcolor, b: false, i: false, align: '' }, { fresh: true }); }
  typeIn(i, o, how) {
    const p = this.st[i], q = this.els[i], k = this.k, [a, b, c, d, e, f] = this.mat(p, o.pr), one = J(K.pdf_text_box(JSON.stringify({ ...o, text: 'ก', w: 500 })));
    const t = h('textarea.tedit', { value: o.text, spellcheck: false, 'aria-label': 'ข้อความในหน้า PDF' });
    const look = () => { const n = this.editing.o; Object.assign(t.style, { font: fontFor(n.font, n.size * k, n.b, n.i), lineHeight: J(K.pdf_text_box(JSON.stringify({ ...n, text: 'ก', w: 500 }))).h * k + 'px', color: n.color, width: n.w * k + 2 + 'px' }); fit(); };
    const fit = () => { if (how.line) { t.style.whiteSpace = 'pre'; t.style.width = '10px'; t.style.width = Math.max(o.w * k, t.scrollWidth + 6) + 'px'; } t.style.height = '4px'; t.style.height = Math.max(one.h * k, t.scrollHeight) + 'px'; };
    this.editing = { id: o.id, i, o, how, t, look }; t.style.left = t.style.top = 0; t.style.transformOrigin = '0 0'; t.style.transform = `matrix(${a},${b},${c},${d},${e * k},${f * k}) translate(${o.x * k - 1.5}px,${o.y * k - 1.5}px)`;
    if (how.line) t.style.background = '#fff';
    t.addEventListener('input', fit); t.addEventListener('keydown', x => { x.stopPropagation(); if (x.key === 'Escape') { x.preventDefault(); this.endText(true); } if (x.key === 'Enter' && (how.line || cmd(x))) { x.preventDefault(); this.endText(); } if (cmd(x) && x.code === 'KeyS') { x.preventDefault(); this.app.save(this); } });
    t.addEventListener('pointerdown', x => x.stopPropagation()); q.el.append(t); look(); this.sel = null; this.overlays(); this.tools(); t.focus(); if (how.line) t.select();
  }
  endText(cancel) {
    const E = this.editing; if (!E) return; this.editing = null; const { t, i, o, how, id } = E, v = t.value.replace(/\s+$/, ''), wide = t.offsetWidth / this.k; t.remove();
    const { line } = how;
    if (cancel) { this.overlays(); this.tools(); return; }
    if (line) {
      if (v === line.s && !E.styled) { this.overlays(); this.tools(); return; }
      try { const p = this.st[i], edit = K.pdf_remove_text(p.src, p.page, p.edit ?? undefined, new Uint32Array([line.id])); if (v) this.putObj(i, { ...o, text: v, w: Math.max(wide, o.w) + o.size * .3 }, { edit }); else this.set(this.page(i, () => ({ edit }))); } catch (e) { toast(errText(e), true); this.overlays(); }
    } else if (how.fresh) { if (v) this.putObj(i, this.snug({ ...o, text: v })); else this.overlays(); } else if (!v) { this.sel = [i, id]; this.delObj(); } else if (v !== this.obj([i, id])?.text || E.styled) { this.change([i, id], () => ({ ...o, text: v })); this.sel = [i, id]; this.overlays(); } else { this.sel = [i, id]; this.overlays(); }
    this.tools();
  }
  /** A new one-line box only as wide as its text. */
  snug(o) { const t = this.box({ ...o, w: 5000 }).items.filter(x => x[0] === 't'), one = this.box(o).items.filter(x => x[0] === 't'), w = Math.max(...t.map(x => x[1] + x[7])); return one.every(x => x[2] === one[0]?.[2]) ? { ...o, w: Math.max(12, w + o.size * .3) } : o; }
  commit() { this.endText(); }

  // ---- pointer and keys ----
  events() {
    const st = this.stage;
    st.addEventListener('scroll', () => { cancelAnimationFrame(this.raf); this.raf = requestAnimationFrame(() => { this.paint(); this.overlays(); this.status(); this.markThumb(); }); });
    st.addEventListener('wheel', e => { if (e.ctrlKey) { e.preventDefault(); this.setZoom(this.zoom * (e.deltaY < 0 ? 1.1 : 1 / 1.1)); } }, { passive: false });
    st.addEventListener('pointerdown', e => this.down(e)); st.addEventListener('dblclick', e => { if (this.tool !== 'cursor' && this.tool !== 'text') return; const q = this.at(e), o = this.hitObj(q); if (o?.t === 'text' && !this.editing) this.typeIn(q.i, o, {}); });
    this.el.addEventListener('keydown', e => this.keys(e));
    this.el.addEventListener('copy', e => { if (this.range?.text && !this.editing) { e.clipboardData.setData('text/plain', this.range.text); e.preventDefault(); } });
    this.el.addEventListener('paste', e => { const f = [...e.clipboardData.files].find(f => f.type.startsWith('image/')); if (f && !this.editing) { e.preventDefault(); this.image(f); } });
    st.addEventListener('contextmenu', e => { e.preventDefault(); const q = this.at(e), o = this.hitObj(q); if (o) { this.sel = [q.i, o.id]; this.overlays(); this.tools(); } menu({ x: e.clientX, y: e.clientY }, [{ label: 'คัดลอกข้อความ', key: 'Ctrl+C', off: !this.range?.text, fn: () => navigator.clipboard.writeText(this.range.text).then(() => toast('คัดลอกแล้ว'), () => toast('คัดลอกไม่ได้ ลองกด Ctrl+C', true)) }, o?.t === 'text' && { label: 'แก้ข้อความ', fn: () => this.typeIn(q.i, o, {}) }, o && { label: 'ลบสิ่งนี้', ic: 'trash', key: 'Delete', fn: () => this.delObj() }, !this.locked && '-', !this.locked && { label: 'หมุนหน้านี้', ic: 'rotr', fn: () => { this.picked = new Set([q.i]); this.rotate(); } }]); });
  }
  keys(e) {
    const c = e.ctrlKey || e.metaKey, done = () => { e.preventDefault(); e.stopPropagation(); }; if (e.target.closest('.find, .tedit')) return;
    if (c && e.code === 'KeyZ') { done(); this.undo(e.shiftKey); } else if (c && e.code === 'KeyY') { done(); this.undo(true); } else if (c && e.code === 'KeyA' && this.side.contains(document.activeElement)) { done(); this.picked = new Set(this.st.keys()); this.markThumb(true); }
    else if (e.key === 'Delete' || e.key === 'Backspace') { if (this.sel) { done(); this.delObj(); } else if (this.side.contains(document.activeElement)) { done(); this.removePages(); } }
    else if (e.key === 'Escape') { this.sel = null; this.range = null; this.setTool('cursor'); }
    else if (e.key.startsWith('Arrow') && this.sel) { done(); const d = e.shiftKey ? 10 : 1, [x, y] = { ArrowLeft: [-d, 0], ArrowRight: [d, 0], ArrowUp: [0, -d], ArrowDown: [0, d] }[e.key]; this.shift(x, y); }
  }
  hitObj({ i, x, y }) { const p = this.st[i], m = 4 / this.k; return [...p.objs].reverse().find(o => { const [a, b] = this.inv(p, o.pr, x, y), r = this.bounds(o); if (a < r[0] - m || b < r[1] - m || a > r[0] + r[2] + m || b > r[1] + r[3] + m) return false; if (o.t !== 'arrow') return true; const L = Math.hypot(o.x1 - o.x, o.y1 - o.y) || 1; return Math.abs((o.x1 - o.x) * (o.y - b) - (o.x - a) * (o.y1 - o.y)) / L < m + o.sw; }); }
  moved(o, dx, dy) { if (o.pts) return { pts: o.pts.map(q => [q[0] + dx, q[1] + dy]) }; if (o.rects) return { rects: o.rects.map(r => [r[0] + dx, r[1] + dy, r[2], r[3]]) }; return { x: o.x + dx, y: o.y + dy, ...(o.x1 != null ? { x1: o.x1 + dx, y1: o.y1 + dy } : {}) }; }
  /** A movement on screen, turned into the object's own directions. */
  dir(p, o, dx, dy) { const [a, b, c, d] = this.mat(p, o.pr); return [a * dx + b * dy, c * dx + d * dy]; }
  shift(dx, dy) { const s = this.sel, p = this.st[s[0]]; this.change(s, o => this.moved(o, ...this.dir(p, o, dx, dy))); }
  follow(e, mv, up) { const st = this.stage; st.setPointerCapture(e.pointerId); let last = e; const m = ev => { last = ev; mv(ev); }; st.addEventListener('pointermove', m); const end = () => { st.removeEventListener('pointermove', m); up(last); }; st.addEventListener('pointerup', end, { once: true }); }
  down(e) {
    if (e.button || !this.els.length || e.offsetX > this.stage.clientWidth && e.target === this.stage) return;
    if (this.editing) { this.endText(); if (this.tool === 'text') { e.preventDefault(); return; } } const q = this.at(e), { i, x, y } = q, p = this.st[i], T = this.tool; if (e.target.closest('.tl') || e.target.closest('.find')) return;
    this.stage.focus({ preventScroll: true });
    const to = ev => { const el = this.els[i], r = this.inner.getBoundingClientRect(); return [(ev.clientX - r.left - el.left) / this.k, (ev.clientY - r.top - el.top) / this.k]; };
    if (T === 'cursor' || T === 'edit') {
      const o = this.hitObj(q); this.range = null; if (o && T === 'edit' && o.t === 'text') { e.preventDefault(); return this.typeIn(i, o, {}); }
      this.sel = o ? [i, o.id] : null; this.overlays(); this.tools();
      if (o && !this.locked) { const st0 = this.st; let d = null; return this.follow(e, ev => { const [a, b] = to(ev); if (!d && Math.hypot(a - x, b - y) * this.k < 3) return; d = this.dir(p, o, a - x, b - y); this.st = this.page(i, p => ({ objs: st0[i].objs.map(z => z.id === o.id ? { ...z, ...this.moved(o, ...d) } : z) })); this.overlays(); }, () => { if (d) { const n = this.st; this.st = st0; this.set(n, { light: true }); } }); }
      if (T === 'cursor') this.selectText(e, i, p, x, y, to);
      return;
    }
    if (this.locked) return toast('ไฟล์นี้อ่านได้อย่างเดียว', true);
    e.preventDefault();
    if (T === 'text') { const o = this.hitObj(q); return o?.t === 'text' ? this.typeIn(i, o, {}) : this.addText(i, x, y); }
    if (T === 'hl' || T === 'ul' || T === 'st') return this.selectText(e, i, p, x, y, to, T);
    const g = this.opt; let o = T === 'pen' ? { t: 'ink', pr: p.rot, pts: [[x, y]], color: g.ink, sw: g.sw } : T === 'arrow' || T === 'line' ? { t: 'arrow', pr: p.rot, x, y, x1: x, y1: y, color: g.color, sw: g.sw, head: T === 'arrow' } : { t: T, pr: p.rot, x, y, w: 0, h: 0, color: g.color, sw: g.sw, fill: g.fill };
    const mv = ev => {
      let [a, b] = to(ev);
      if (T === 'pen') { const pts = o.pts; for (const c of ev.getCoalescedEvents?.() || [ev]) { const z = to(c), l = pts.at(-1); if (Math.hypot(z[0] - l[0], z[1] - l[1]) * this.k > 1.5) pts.push(z); } }
      else if (T === 'arrow' || T === 'line') { if (ev.shiftKey) { const n = Math.round(Math.atan2(b - y, a - x) / (Math.PI / 4)) * Math.PI / 4, l = Math.hypot(a - x, b - y); a = x + l * Math.cos(n); b = y + l * Math.sin(n); } o = { ...o, x1: a, y1: b }; }
      else { let w = a - x, ht = b - y; if (ev.shiftKey) { const s = Math.max(Math.abs(w), Math.abs(ht)); w = s * Math.sign(w || 1); ht = s * Math.sign(ht || 1); } o = { ...o, x: Math.min(x, x + w), y: Math.min(y, y + ht), w: Math.abs(w), h: Math.abs(ht) }; }
      this.live = { i, o }; this.overlays();
    };
    this.follow(e, mv, () => { this.live = null; const r = this.bounds(o); if (T === 'pen' || Math.max(r[2], r[3]) * this.k > 5) { this.putObj(i, o); if (T === 'pen') this.sel = null; else this.setTool('cursor', true); } this.overlays(); });
  }
  selectText(e, i, p, x, y, to, mark) {
    const a = this.spot(p, ...this.inv(p, 0, x, y)), scan = mark && (!a || a.d > 25); let box = null;
    this.follow(e, ev => {
      const [u, v] = to(ev);
      if (scan) { box = [Math.min(x, u), Math.min(y, v), Math.abs(u - x), Math.abs(v - y)]; this.live = { i, o: mark === 'hl' ? { t: 'hl', pr: p.rot, rects: [box], color: this.opt.mark } : { t: 'line', pr: p.rot, rects: [box], color: this.opt.color, strike: mark === 'st' } }; } else if (a) { const b = this.spot(p, ...this.inv(p, 0, u, v)); this.range = b && { i, ...this.between(p, a, b) }; } this.overlays();
    }, () => {
      const L = this.live, R = this.range; this.live = null; if (!mark) { this.tools(); return; } this.range = null;
      if (scan) { if (box && box[2] * this.k > 5) this.putObj(i, L.o); } else if (R?.rects.length) this.putObj(i, mark === 'hl' ? { t: 'hl', pr: 0, rects: R.rects, color: this.opt.mark } : { t: 'line', pr: 0, rects: R.rects, color: this.opt.color, strike: mark === 'st' }); this.sel = null; this.overlays(); this.tools();
    });
  }
  grip(e) {
    e.preventDefault(); e.stopPropagation(); const s = this.sel, i = s[0], p = this.st[i], o = this.obj(s), st0 = this.st, X = e.clientX, Y = e.clientY; let did = false;
    this.follow(e, ev => {
      const [dx, dy] = this.dir(p, o, (ev.clientX - X) / this.k, (ev.clientY - Y) / this.k); did = true; let n;
      if (o.t === 'text') n = { w: Math.max(12, o.w + dx) }; else if (o.t === 'arrow') n = { x1: o.x1 + dx, y1: o.y1 + dy }; else if (o.t === 'img') { const w = Math.max(8, o.w + (Math.abs(dx) > Math.abs(dy) ? dx : dy * o.w / o.h)); n = { w, h: w * o.h / o.w }; } else n = { w: Math.max(4, o.w + dx), h: Math.max(4, o.h + dy) };
      this.st = this.page(i, () => ({ objs: st0[i].objs.map(z => z.id === o.id ? { ...z, ...n } : z) })); this.overlays();
    }, () => { if (did) { const n = this.st; this.st = st0; this.set(n, { light: true }); } });
  }
  setTool(t, keep) { this.endText(); this.tool = t; this.el.dataset.tool = t; if (!keep) this.sel = null; if (t !== 'cursor') this.range = null; this.overlays(); this.tools(); }

  // ---- pictures and signature ----
  async pickImage() { const f = await this.app.pick('image/png,image/jpeg'); if (f) this.image(f); }
  async image(f, wide) {
    if (this.locked) return toast('ไฟล์นี้อ่านได้อย่างเดียว', true);
    try {
      const b = new Uint8Array(await f.arrayBuffer()), m = J(K.pdf_image(b)); this.imgs.set(m.img, await createImageBitmap(f)); const i = this.now(), p = this.st[i], [W, H] = this.dim(p), s = Math.min((wide || W * .5) / m.w, H * .5 / m.h, 1), w = m.w * s, ht = m.h * s, q = this.els[i];
      const cy = clamp((this.stage.scrollTop + this.stage.clientHeight / 2 - q.top) / this.k, ht / 2 + 10, H - ht / 2 - 10); this.setTool('cursor'); this.putObj(i, { t: 'img', pr: p.rot, x: (W - w) / 2, y: cy - ht / 2, w, h: ht, img: m.img });
    } catch (e) { toast(errText(e), true); }
  }
  async sign() {
    const cv = h('canvas.sig', { 'aria-label': 'พื้นที่เซ็นชื่อ' }), all = [], ink = select([['#12235e', 'น้ำเงิน'], ['#000000', 'ดำ']], '#12235e'); let cur = null;
    const paint = (c, s) => { c.lineCap = c.lineJoin = 'round'; c.strokeStyle = ink.value; c.lineWidth = 2.6 * s; for (const P of all) { c.beginPath(); c.moveTo(P[0][0] * s, P[0][1] * s); if (P.length === 1) c.lineTo(P[0][0] * s + .1, P[0][1] * s); for (let i = 1; i < P.length; i++) c.quadraticCurveTo(P[i - 1][0] * s, P[i - 1][1] * s, (P[i - 1][0] + P[i][0]) / 2 * s, (P[i - 1][1] + P[i][1]) / 2 * s); c.stroke(); } };
    const re = () => { const r = devicePixelRatio || 1; cv.width = cv.clientWidth * r; cv.height = cv.clientHeight * r; paint(cv.getContext('2d'), r); };
    cv.onpointerdown = e => { cv.setPointerCapture(e.pointerId); all.push(cur = [[e.offsetX, e.offsetY]]); re(); }; cv.onpointermove = e => { if (cur) { for (const c of e.getCoalescedEvents?.() || [e]) cur.push([c.offsetX, c.offsetY]); re(); } }; cv.onpointerup = () => { cur = null; }; ink.onchange = re;
    const ok = await dialog('เซ็นชื่อ', [h('p', {}, 'เซ็นด้วยเมาส์ ปากกา หรือนิ้ว แล้ววางลงบนหน้าที่เปิดอยู่'), cv, h('div.row', {}, h('label', {}, 'สีหมึก'), ink, h('button.btn', { type: 'button', onclick: () => { all.length = 0; re(); } }, 'ล้าง'))], [['ยกเลิก', null], ['วางลายเซ็น', true, 'primary']]); if (!ok || !all.length) return;
    const P = all.flat(), x0 = Math.min(...P.map(q => q[0])) - 4, y0 = Math.min(...P.map(q => q[1])) - 4, w = Math.max(...P.map(q => q[0])) + 4 - x0, ht = Math.max(...P.map(q => q[1])) + 4 - y0, o = h('canvas', { width: Math.ceil(w * 3), height: Math.ceil(ht * 3) }), c = o.getContext('2d');
    c.translate(-x0 * 3, -y0 * 3); paint(c, 3); o.toBlob(b => this.image(b, 150), 'image/png');
  }

  // ---- pages ----
  sel_() { return [...this.picked].sort((a, b) => a - b); }
  rotate() { if (this.locked) return; this.endText(); const s = this.picked; this.set(this.st.map((p, i) => s.has(i) ? { ...p, rot: mod(p.rot + 90) } : p)); }
  removePages() { if (this.locked) return; this.endText(); const n = this.picked.size; if (n >= this.st.length) return toast('ต้องเหลืออย่างน้อย 1 หน้า', true); const s = this.picked, f = Math.min(...s); this.picked = new Set([Math.min(f, this.st.length - n - 1)]); this.set(this.st.filter((p, i) => !s.has(i))); toast(`ลบแล้ว ${n} หน้า กด Ctrl+Z เพื่อเอาคืน`); }
  move(to) { const s = this.sel_(), a = s.map(i => this.st[i]), r = this.st.filter((p, i) => !this.picked.has(i)), at = to - s.filter(i => i < to).length, n = [...r.slice(0, at), ...a, ...r.slice(at)]; if (n.every((p, i) => p === this.st[i])) return; this.picked = new Set(a.map((p, i) => at + i)); this.set(n); }
  async mergeFile() {
    if (this.locked) return; const fs = await this.app.pick('.pdf', true); this.endText(); let at = Math.max(...this.picked) + 1; const add = [];
    for (const f of fs) { try { const d = await PdfEd.load(new Uint8Array(await f.arrayBuffer())); if (!d) continue; if (d.locked) { toast(`“${f.name}” ถูกจำกัดสิทธิ์ จึงนำมารวมไม่ได้`, true); continue; } d.pages.forEach(([w, ht], i) => add.push(this.mk(d.src, i, w, ht))); } catch (e) { toast(`เปิด “${f.name}” ไม่ได้: ${errText(e)}`, true); } }
    if (!add.length) return; this.picked = new Set(add.map((p, i) => at + i)); this.set([...this.st.slice(0, at), ...add, ...this.st.slice(at)]); this.goto(at); toast(`แทรกแล้ว ${add.length} หน้า`);
  }
  extract() { if (this.locked) return; this.endText(); const v = this.sel_(); this.app.saveCopy(this, 'pdf', () => this.out(v.map(i => this.st[i])), `${this.name} หน้า ${v.length > 3 ? `${v[0] + 1}-${v.at(-1) + 1}` : v.map(i => i + 1).join(',')}`); }
  thumbs() {
    const old = new Map([...this.list.children].map(b => [b._id, b]));
    this.list.replaceChildren(...this.st.map((p, i) => {
      let b = old.get(p.id);
      if (!b) {
        b = h('button.th', { type: 'button', draggable: !this.locked }, h('canvas', { width: 1, height: 1 }), h('span')); b._id = p.id; const at = () => [...this.list.children].indexOf(b);
        b.onclick = e => { const i = at(); if (e.shiftKey) { const a = this.last ?? i; this.picked = new Set(); for (let j = Math.min(a, i); j <= Math.max(a, i); j++) this.picked.add(j); } else if (cmd(e)) { this.picked.has(i) && this.picked.size > 1 ? this.picked.delete(i) : this.picked.add(i); this.last = i; } else { this.picked = new Set([i]); this.last = i; this.goto(i); } this.markThumb(true); };
        b.ondragstart = e => { const i = at(); if (!this.picked.has(i)) { this.picked = new Set([i]); this.markThumb(true); } e.dataTransfer.effectAllowed = 'move'; e.dataTransfer.setData('text/kradat', '1'); this.dragging = true; };
        const side = e => { const r = b.getBoundingClientRect(); return e.clientY > r.top + r.height / 2; }, clear = () => b.classList.remove('before', 'after');
        b.ondragover = e => { if (!this.dragging) return; e.preventDefault(); b.classList.toggle('after', side(e)); b.classList.toggle('before', !side(e)); }; b.ondragleave = clear; b.ondragend = () => { this.dragging = false; clear(); }; b.ondrop = e => { if (!this.dragging) return; e.preventDefault(); e.stopPropagation(); clear(); this.dragging = false; this.move(at() + (side(e) ? 1 : 0)); };
        this.io ||= new IntersectionObserver(v => { for (const x of v) x.target._see = x.isIntersecting; this.drawThumbs(); }, { root: this.side, rootMargin: '200px' }); this.io.observe(b);
      }
      b._p = p; b.lastChild.textContent = i + 1; b.setAttribute('aria-label', `หน้า ${i + 1}`); return b;
    }));
    old.forEach((b, id) => { if (!this.st.some(p => p.id === id)) this.io?.unobserve(b); }); this.markThumb(); this.drawThumbs();
  }
  drawThumbs() {
    if (this.thT) return; this.thT = setTimeout(() => {
      this.thT = 0; const b = [...this.list.children].find(b => b._see && b._done !== b._p); if (!b || this.app.cur !== this) return; const p = b._p, [w, ht] = this.dim(p), r = devicePixelRatio || 1, s = Math.min(150 / w, 190 / ht) * r, cv = b.firstChild;
      try { const x = K.pdf_render(p.src, p.page, p.edit ?? undefined, s), im = h('canvas', { width: x.w, height: x.h }); im.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(x.take().buffer), im.width, im.height), 0, 0); x.free(); this.blit(cv, p, im); const c = cv.getContext('2d'); for (const o of p.objs) { c.globalCompositeOperation = o.t === 'hl' ? 'multiply' : 'source-over'; this.drawObj(c, p, o, s); } } catch (e) { console.warn(e); }
      cv.style.width = cv.width / r + 'px'; cv.style.height = cv.height / r + 'px'; b._done = p; this.drawThumbs();
    }, 30);
  }
  markThumb(force) { const n = this.now(); [...this.list.children].forEach((b, i) => { b.ariaSelected = String(this.picked.has(i)); if (i === n && n !== this.lastNow && !force) b.scrollIntoView({ block: 'nearest' }); }); this.lastNow = n; }
  now() { const m = this.stage.scrollTop + this.stage.clientHeight / 3, i = this.els.findIndex(q => m < q.top + q.H + GAP); return i < 0 ? Math.max(0, this.els.length - 1) : i; }
  goto(i) { if (this.els[i]) this.stage.scrollTop = this.els[i].top - GAP; }

  // ---- bars ----
  buildTools(bar) {
    const b = this.b = {}, t = (id, ic, l, o) => b[id] = tb(ic, l, () => this.setTool(this.tool === id && id !== 'cursor' ? 'cursor' : id), o);
    const sw = e => { const i = h('span.swatch'); e.append(i); e.sw = i; return e; };
    bar.replaceChildren(b.side = tb('side', 'หน้าทั้งหมด', () => { this.side.hidden = !this.side.hidden; localStorage.sidePdf = this.side.hidden ? '0' : '1'; this.layout(); this.tools(); }), b.undo = tb('undo', 'เลิกทำ', () => this.undo(), { key: 'Ctrl+Z' }), b.redo = tb('redo', 'ทำซ้ำ', () => this.undo(true), { key: 'Ctrl+Y' }), gap(),
      t('cursor', 'cursor', 'เลือกและคัดลอก', { key: 'Esc' }), t('edit', 'textedit', 'แก้ข้อความเดิม', { text: 'แก้ข้อความ' }), t('text', 'addtext', 'เพิ่มข้อความ', { text: 'เพิ่มข้อความ' }), gap(), t('hl', 'hl', 'เน้นข้อความ'), t('ul', 'under', 'ขีดเส้นใต้'), t('st', 'strike', 'ขีดฆ่า'), t('pen', 'pen', 'เขียนด้วยปากกา'),
      b.shape = tb('rect', 'รูปทรง', a => menu(a, Object.entries(SHAPES).map(([k, l]) => ({ label: l, ic: k === 'line' ? null : k, on: this.tool === k, fn: () => { this.setTool(k); } }))), { menu: 1 }), tb('image', 'แทรกรูป', () => this.pickImage()), tb('sign', 'เซ็นชื่อ', () => this.sign(), { text: 'เซ็นชื่อ' }), gap(),
      b.color = sw(tb('color', 'สี', a => colors(a, this.what() === 'mark' ? MARKS : PALETTE, c => this.style({ color: c })), { menu: 1 })), b.width = tb('line', 'ความหนาเส้น', a => menu(a, [.75, 1.5, 2, 3, 5, 8].map(n => ({ label: `${n} พอยต์`, on: this.get('sw') === n, fn: () => this.style({ sw: n }) })).concat('-', { label: 'ระบายเต็มรูป', on: !!this.get('fill'), fn: () => this.style({ fill: !this.get('fill') }) })), { menu: 1 }),
      b.font = tb('font', 'ฟอนต์และขนาด', a => menu(a, [...[10, 12, 14, 16, 18, 20, 24, 32, 48].map(n => ({ label: `ขนาด ${n}`, on: this.get('size') === n, fn: () => this.style({ size: n }) })), '-', { label: 'ตัวหนา', ic: 'bold', on: !!this.get('b'), fn: () => this.style({ b: !this.get('b') }) }, { label: 'ตัวเอียง', ic: 'italic', on: !!this.get('i'), fn: () => this.style({ i: !this.get('i') }) }, '-', ...FONTS.map(f => ({ label: f, on: this.get('font') === f, fn: () => this.style({ font: f }) }))]), { menu: 1 }),
      h('span.grow'), b.del = tb('trash', 'ลบสิ่งที่เลือก', () => this.delObj(), { key: 'Delete' }), tb('search', 'ค้นหา', () => this.openFind(), { key: 'Ctrl+F' }));
    if (this.locked) for (const e of bar.querySelectorAll('.tb')) if (!['หน้าทั้งหมด', 'เลือกและคัดลอก (Esc)', keys('ค้นหา (Ctrl+F)')].includes(e.title)) e.style.display = 'none';
    if (this.locked) for (const e of bar.querySelectorAll('.gap')) e.remove();
    this.tools();
  }
  cur() { return this.editing?.o || this.sel && this.obj(this.sel) || null; }
  what() { const o = this.cur(), t = o ? o.t : this.tool; return t === 'hl' ? 'mark' : t === 'text' || t === 'edit' ? 'text' : t === 'ink' || t === 'pen' ? 'ink' : t === 'img' || t === 'cursor' ? '' : 'shape'; }
  get(k) { const o = this.cur(); if (o) return o[k]; const g = this.opt; return k === 'color' ? { mark: g.mark, text: g.tcolor, ink: g.ink }[this.what()] || g.color : g[k]; }
  style(s) {
    const w = this.what(), g = this.opt; if ('color' in s) g[{ mark: 'mark', text: 'tcolor', ink: 'ink' }[w] || 'color'] = s.color; for (const k of ['sw', 'fill', 'font', 'size']) if (k in s) g[k] = s[k];
    if (this.editing) { this.editing.o = { ...this.editing.o, ...s }; this.editing.styled = true; this.editing.look(); this.editing.t.focus(); } else if (this.sel) this.change(this.sel, () => s); this.tools();
  }
  tools() {
    const b = this.b; if (!b?.undo?.isConnected) return; b.undo.disabled = !this.past.length; b.redo.disabled = !this.next.length; b.side.ariaPressed = String(!this.side.hidden);
    for (const k of ['cursor', 'edit', 'text', 'hl', 'ul', 'st', 'pen']) b[k].ariaPressed = String(this.tool === k); b.shape.ariaPressed = String(this.tool in SHAPES); const w = this.what(), o = this.cur();
    b.color.disabled = !w; b.color.sw.style.background = w ? this.get('color') : 'transparent'; b.width.disabled = !(w === 'shape' || w === 'ink') || o?.t === 'line'; b.font.disabled = w !== 'text'; b.del.disabled = !this.sel;
  }
  openFind() {
    this.endText(); findBar(this.host, {
      find: q => { q = q.toLowerCase(); this.hits = []; this.st.forEach((p, i) => { for (const l of this.text(p)) { const s = l.s.toLowerCase(), n = [...l.s].length, same = l.xs.length === n + 1; for (let a = s.indexOf(q); a >= 0; a = s.indexOf(q, a + q.length)) { const c0 = [...s.slice(0, a)].length, c1 = c0 + [...q].length, f = c => same ? l.xs[c] : l.w * c / n; this.hits.push({ i, r: this.part(l, f(c0), f(c1)) }); } } }); this.hit = 0; this.overlays(); return this.hits.length; },
      go: n => { this.hit = n; const x = this.hits[n], r = this.rectTo(this.st[x.i], 0, x.r), t = this.els[x.i].top + r[1] * this.k, s = this.stage; if (t < s.scrollTop + 60 || t > s.scrollTop + s.clientHeight - 60) s.scrollTop = t - s.clientHeight / 3; this.overlays(); }, clear: () => { this.hits = []; this.overlays(); }, done: () => this.focus(),
    });
  }
  status() {
    if (this.app.cur !== this) return; const tip = { edit: 'คลิกบรรทัดที่ต้องการแก้ ลบให้ว่างเพื่อเอาบรรทัดนั้นออก', text: 'คลิกตำแหน่งที่จะพิมพ์', hl: 'ลากผ่านข้อความ', ul: 'ลากผ่านข้อความ', st: 'ลากผ่านข้อความ', pen: 'ลากเพื่อเขียน' }[this.tool] || (this.tool in SHAPES ? 'ลากเพื่อวาด กด Shift ค้างให้ได้สัดส่วน' : ''); this.app.status([`หน้า ${this.now() + 1} จาก ${this.st.length}`, this.picked.size > 1 && `เลือก ${this.picked.size} หน้า`, tip], this);
  }
  setZoom(z) { this.endText(); const s = this.stage, i = this.now(), q = this.els[i], f = (s.scrollTop - q.top) / q.H; this.zoom = clamp(z, .2, 5); this.layout(); s.scrollTop = this.els[i].top + f * this.els[i].H; this.status(); }
  fit() { this.setZoom((this.stage.clientWidth - 40) / (Math.max(...this.st.map(p => this.dim(p)[0])) * 96 / 72)); }

  // ---- app hooks ----
  show() { if (!this.shown) { this.shown = true; const w = Math.max(...this.st.map(p => this.dim(p)[0])) * 96 / 72; this.zoom = clamp((this.stage.clientWidth - 40) / w, .4, 1.25); } this.el.dataset.tool = this.tool; this.layout(); this.thumbs(); this.tools(); this.status(); this.focus(); }
  hide() { this.endText(); }
  resized() { if (this.els.length) this.layout(); }
  focus() { if (!this.editing) this.stage.focus({ preventScroll: true }); }
  out(ps) { return K.pdf_export(JSON.stringify(ps.map(({ src, page, rot, edit, objs }) => ({ src, page, rot, edit, objs })))); }
  bytes() { return this.out(this.st); }
  pdf() { return this.bytes(); }
  close() { clearTimeout(this.thT); cancelAnimationFrame(this.raf); this.io?.disconnect(); this.bmp.clear(); this.imgs.forEach(m => m.close()); }
  exports() { return this.locked ? [] : [{ label: 'หน้าที่เลือกเป็น PDF ใหม่', sub: `เลือกอยู่ ${this.picked.size} หน้า`, fn: () => this.extract() }, { label: 'ข้อความล้วน (.txt)', fn: () => this.app.saveCopy(this, 'txt', () => new TextEncoder().encode('\ufeff' + this.st.map(p => this.text(p).map(l => l.s).join('\r\n')).join('\r\n\r\n'))) }]; }
  commands() { const c = (label, fn, key) => ({ label, fn, key }); return this.locked ? [c('ค้นหา', () => this.openFind(), 'Ctrl+F')] : [c('แก้ข้อความเดิม', () => this.setTool('edit')), c('เพิ่มข้อความ', () => this.setTool('text')), c('เน้นข้อความ', () => this.setTool('hl')), c('ขีดเส้นใต้', () => this.setTool('ul')), c('ขีดฆ่า', () => this.setTool('st')), c('ปากกา', () => this.setTool('pen')), ...Object.entries(SHAPES).map(([k, l]) => c('วาด' + l, () => this.setTool(k))), c('แทรกรูป', () => this.pickImage()), c('เซ็นชื่อ', () => this.sign()), c('หมุนหน้า', () => this.rotate()), c('ลบหน้าที่เลือก', () => this.removePages()), c('รวม PDF: แทรกหน้าจากไฟล์อื่น', () => this.mergeFile()), c('แยกหน้าที่เลือกเป็นไฟล์ใหม่', () => this.extract()), c('ค้นหา', () => this.openFind(), 'Ctrl+F')]; }
}
