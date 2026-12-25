// Spreadsheet editor: a canvas grid over the Rust workbook.
import { J, fontFor, errText, isReal, localFamilies, openLocalFonts, useLocal } from './core.js';
import { MAC, cmd, taken, keys } from './mac.js';
import { h, icon, menu, closePop, toast, dialog, input, clamp } from './ui.js';
import { findBar } from './find.js';
import { MAXR, MAXC, colName, colNum, ref, TH, FORMATS, FN, FN_ORDER, CHARTS } from './sheetdata.js';
import { Over } from './sheetdraw.js';
import { SheetMenus } from './sheetmenus.js';

/** The engine speaks English; say the common things in Thai. */
const why = e => {
  const t = errText(e); if (/[\u0E00-\u0E7F]/.test(t)) return t;
  return /formula/i.test(t) ? 'สูตรนี้เขียนไม่ถูกต้อง' : /merge/i.test(t) ? 'ช่วงนี้มีช่องที่ผสานอยู่ แยกช่องก่อนแล้วลองใหม่' : /array|spill/i.test(t) ? 'แก้บางส่วนของผลลัพธ์จากสูตรชุดเดียวกันไม่ได้' : /name/i.test(t) ? 'ชื่อนี้ใช้ไม่ได้ หรือมีอยู่แล้ว' : `ทำรายการนี้ไม่ได้ (${t})`;
};

export class SheetEd {
  constructor(app, b) {
    this.app = app; this.kind = 'sheet'; this.ext = 'xlsx'; this.b = b; this.zoom = +localStorage.zoomSheet || 1;
    this.s = 0; this.a = [1, 1]; this.z = [1, 1]; this.ed = null; this.pos = new Map(); this.nr = 200; this.nc = 40; this.hits = []; this.hot = []; this.obj = null;
    this.heads = localStorage.sheet_heads !== '0'; this.fxbar = localStorage.sheet_fxbar !== '0';
    this.info = J(b.info());
    if (this.info.lost.length) this.copyOnly = true;
    this.s = Math.max(0, this.info.sheets.findIndex(x => !x.hidden));
    this.cv = h('canvas.g'); this.ctx = this.cv.getContext('2d');
    this.cell = h('textarea.cellin', { rows: 1, 'aria-label': 'ช่องตาราง', spellcheck: false, autocapitalize: 'off' });
    this.inner = h('div', { style: 'position:relative' }, this.cv, this.cell);
    this.stage = h('div.stage', { tabIndex: -1 }, this.inner);
    this.host = h('div', { style: 'position:relative;min-height:0;display:grid' }, this.stage);
    this.ref = input('', { 'aria-label': 'ตำแหน่งช่อง' }); this.ref.classList.add('ref');
    this.fx = input('', { 'aria-label': 'เนื้อหาหรือสูตร', spellcheck: false }); this.fx.classList.add('val');
    this.shs = h('div.shs', { role: 'tablist', 'aria-label': 'แผ่นงาน' });
    this.top = h('div', {}, this.info.lost.length > 0 && h('div.note', { role: 'note', style: 'margin-bottom:8px' }, `ไฟล์นี้มี${this.info.lost.join(' ')} ที่โปรแกรมนี้ยังเก็บไว้ไม่ได้ เมื่อบันทึกจะให้บันทึกเป็นสำเนา ไฟล์เดิมไม่เปลี่ยน`), h('div.fx', { hidden: !this.fxbar }, this.ref, h('button.ib', { type: 'button', title: keys('แทรกฟังก์ชัน (Shift+F3)'), 'aria-label': 'แทรกฟังก์ชัน', onpointerdown: e => e.preventDefault(), onclick: () => this.fnBox() }, icon('formula')), this.fx));
    this.el = h('div.ed.xl', { style: 'grid-template-columns:1fr' }, h('div.mid', {}, this.top, this.host, this.shs));
    this.load(); this.events();
  }

  // ---- geometry ----
  sizes() {
    const g = rows => {
      const n = rows ? this.nr : this.nc, v = this.b.sizes(this.s, rows, 1, n), o = new Float64Array(n + 2);
      for (let i = 1; i <= n; i++) o[i + 1] = o[i] + Math.round(v[i - 1] * this.zoom);
      return o;
    };
    this.oy = g(true); this.ox = g(false);
    [this.fr, this.fc] = this.info.sheets[this.s].frozen;
    const g2 = n => n ? 8 + (n + 1) * 14 : 0;
    this.GL = g2(this.groups.rows.max); this.GT = g2(this.groups.cols.max);
    this.HW = this.GL + (this.heads ? Math.max(40, 14 + 8 * String(this.nr).length) : 0); this.HH = this.GT + (this.heads ? 24 : 0);
    this.inner.style.width = this.HW + this.ox[this.nc + 1] + 'px'; this.inner.style.height = this.HH + this.oy[this.nr + 1] + 'px';
  }
  need(r, c) {
    const d = this.info.sheets[this.s].dim, nr = Math.min(MAXR, Math.max(this.nr, r + 60, d[2] + 60)), nc = Math.min(MAXC, Math.max(this.nc, c + 12, d[3] + 8));
    if (nr !== this.nr || nc !== this.nc) { this.nr = nr; this.nc = nc; this.sizes(); }
  }
  x(c) { return this.HW + this.ox[c] - (c > this.fc ? this.stage.scrollLeft : 0); }
  y(r) { return this.HH + this.oy[r] - (r > this.fr ? this.stage.scrollTop : 0); }
  idx(o, n, v) { let a = 1, b = n; while (a < b) { const m = (a + b + 1) >> 1; if (o[m] <= v) a = m; else b = m - 1; } return a; }
  at(e) {
    const r = this.stage.getBoundingClientRect(), x = e.clientX - r.left, y = e.clientY - r.top;
    const fx = this.HW + this.ox[this.fc + 1], fy = this.HH + this.oy[this.fr + 1];
    return { x, y, c: this.idx(this.ox, this.nc, x - this.HW + (x >= fx ? this.stage.scrollLeft : 0)), r: this.idx(this.oy, this.nr, y - this.HH + (y >= fy ? this.stage.scrollTop : 0)), col: y < this.HH, row: x < this.HW };
  }
  /** The active cell: normally where the selection began; Enter and Tab walk it through a selected block. */
  get act() { return this.walk || this.a; }
  get range() {
    const [a, b] = [this.a, this.z];
    let r = [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.max(a[0], b[0]), Math.max(a[1], b[1])];
    for (let k = 0; k < 9; k++) {
      const p = r.join();
      for (const m of this.v?.merges || []) if (m[0] <= r[2] && m[2] >= r[0] && m[1] <= r[3] && m[3] >= r[1]) r = [Math.min(r[0], m[0]), Math.min(r[1], m[1]), Math.max(r[2], m[2]), Math.max(r[3], m[3])];
      if (r.join() === p) break;
    }
    return r;
  }
  /** The selection without the endless empty part of a whole row or column. */
  tight(r = this.range) { const d = this.info.sheets[this.s].dim; return [r[0], r[1], r[2] === MAXR ? Math.max(r[0], d[2]) : r[2], r[3] === MAXC ? Math.max(r[1], d[3]) : r[3]]; }

  // ---- drawing ----
  draw() { if (!this.raf) this.raf = requestAnimationFrame(() => { this.raf = 0; this.paint(); }); }
  theme() { const s = getComputedStyle(document.body), g = n => s.getPropertyValue(n).trim(); this.col = { head: g('--chrome'), on: g('--on'), onInk: g('--on-ink'), ink: g('--mute'), line: g('--line'), acc: g('--acc'), sel: g('--sel') }; }
  paint() {
    if (this.app.cur !== this || !this.ox) return;
    const st = this.stage, W = st.clientWidth, H = st.clientHeight, dpr = devicePixelRatio || 1, c = this.ctx;
    if (this.cv.width !== Math.round(W * dpr) || this.cv.height !== Math.round(H * dpr)) { this.cv.width = Math.round(W * dpr); this.cv.height = Math.round(H * dpr); this.cv.style.width = W + 'px'; this.cv.style.height = H + 'px'; }
    c.setTransform(dpr, 0, 0, dpr, 0, 0);
    const { fr, fc, HW, HH, GL, GT, ox, oy } = this; this.hot = [];
    const c0 = Math.max(fc + 1, this.idx(ox, this.nc, st.scrollLeft + ox[fc + 1])), r0 = Math.max(fr + 1, this.idx(oy, this.nr, st.scrollTop + oy[fr + 1]));
    const c1 = this.idx(ox, this.nc, st.scrollLeft + W - HW), r1 = this.idx(oy, this.nr, st.scrollTop + H - HH);
    this.vis = [r0, c0, r1, c1];
    c.fillStyle = '#fff'; c.fillRect(0, 0, W, H);
    const fx = HW + ox[fc + 1], fy = HH + oy[fr + 1];
    const parts = [[r0, c0, r1, c1, fx, fy, W, H], fr && [1, c0, fr, c1, fx, HH, W, fy], fc && [r0, 1, r1, fc, HW, fy, fx, H], fr && fc && [1, 1, fr, fc, HW, HH, fx, fy]].filter(Boolean);
    for (const p of parts) this.quad(p);
    if (fr || fc) { c.strokeStyle = '#8a92a3'; c.lineWidth = 1; c.beginPath(); if (fc) { c.moveTo(fx - .5, HH); c.lineTo(fx - .5, H); } if (fr) { c.moveTo(HW, fy - .5); c.lineTo(W, fy - .5); } c.stroke(); }
    this.arrowLines();
    // headers
    const R = this.range, C = this.col, some = i => this.filts.some(([, f]) => i > f.r[0] && i <= f.r[2] && Object.keys(f.cols).length);
    c.font = '12px "Segoe UI", sans-serif'; c.textAlign = 'center'; c.textBaseline = 'middle';
    c.fillStyle = C.head; c.fillRect(0, 0, W, HH); c.fillRect(0, 0, HW, H);
    const head = (i, col) => {
      const on = col ? i >= R[1] && i <= R[3] : i >= R[0] && i <= R[2], a = col ? this.x(i) : this.y(i), w = col ? ox[i + 1] - ox[i] : oy[i + 1] - oy[i];
      if (!w) return;
      const q = col ? [a, GT, w, HH - GT] : [GL, a, HW - GL, w];
      if (on) { c.fillStyle = C.on; c.fillRect(...q); }
      c.strokeStyle = C.line; c.lineWidth = 1; c.beginPath();
      if (col) { c.moveTo(a + w - .5, GT); c.lineTo(a + w - .5, HH); } else { c.moveTo(GL, a + w - .5); c.lineTo(HW, a + w - .5); } c.stroke();
      c.fillStyle = !col && some(i) ? C.acc : on ? C.onInk : C.ink; if (w > 9) c.fillText(col ? colName(i) : i, col ? a + w / 2 : (GL + HW) / 2, col ? (GT + HH) / 2 + .5 : a + w / 2 + .5);
    };
    const clip = (x, y, w, ht, f) => { c.save(); c.beginPath(); c.rect(x, y, w, ht); c.clip(); f(); c.restore(); };
    if (this.heads) { clip(fx, 0, W, HH, () => { for (let i = c0; i <= c1; i++) head(i, true); }); clip(HW, 0, fx - HW, HH, () => { for (let i = 1; i <= fc; i++) head(i, true); });
    clip(0, fy, HW, H, () => { for (let i = r0; i <= r1; i++) head(i, false); }); clip(0, HH, HW, fy - this.HH, () => { for (let i = 1; i <= fr; i++) head(i, false); }); }
    c.fillStyle = C.head; c.fillRect(0, 0, HW, HH);
    c.strokeStyle = C.line; c.beginPath(); c.moveTo(HW - .5, 0); c.lineTo(HW - .5, H); c.moveTo(0, HH - .5); c.lineTo(W, HH - .5); c.stroke();
    this.outline(W, H); this.place(); this.message();
  }
  view(r0, c0, r1, c1) {
    const key = [r0, c0, r1, c1].join();
    const m = this.cache ||= new Map();
    if (!m.has(key)) { if (m.size > 12) m.clear(); const v = J(this.b.view(this.s, [r0, c0, r1, c1], true)); v.ix = new Map(v.rows.map((r, i) => [r, i])); v.mk = new Map(v.marks.map(q => [q[0] * 20000 + q[1], q[2]])); m.set(key, v); }
    return m.get(key);
  }
  quad([r0, c0, r1, c1, X0, Y0, X1, Y1]) {
    const c = this.ctx, a0 = c0 > this.fc + 1 ? Math.max(this.fc + 1, c0 - 4) : c0, v = this.v = this.view(r0, a0, r1, c1), nc = c1 - a0 + 1, { ox, oy } = this, z = this.zoom;
    const cell = (r, k) => v.cells[v.ix.get(r) * nc + k - a0];
    c.save(); c.beginPath(); c.rect(X0, Y0, X1 - X0, Y1 - Y0); c.clip();
    const area = [X0, Y0, X1, Y1];
    const merged = new Map();
    v.merges.forEach(m => { if (m[0] <= r1 && m[2] >= r0 && m[1] <= c1 && m[3] >= a0) for (let r = Math.max(m[0], r0); r <= Math.min(m[2], r1); r++) for (let k = Math.max(m[1], a0); k <= Math.min(m[3], c1); k++) merged.set(r * 20000 + k, m); });
    // fills
    for (const r of v.rows) for (let k = a0; k <= c1; k++) { const s = v.styles[cell(r, k)[1]]; if (s.fill) { c.fillStyle = s.fill; c.fillRect(this.x(k), this.y(r), ox[k + 1] - ox[k], oy[r + 1] - oy[r]); } }
    if (this.info.sheets[this.s].grid) {
      c.strokeStyle = '#dfe3ea'; c.lineWidth = 1; c.beginPath();
      for (const r of v.rows) { const y = this.y(r) + oy[r + 1] - oy[r] - .5; for (let k = a0; k <= c1; k++) { const s = v.styles[cell(r, k)[1]]; if (s.fill) continue; const x = this.x(k), w = ox[k + 1] - ox[k]; c.moveTo(x, y); c.lineTo(x + w, y); c.moveTo(x + w - .5, y); c.lineTo(x + w - .5, y - (oy[r + 1] - oy[r])); } }
      c.stroke();
    }
    const seen = new Set();
    const text = (t, s, num, x, y, w, ht, r, k, left, fx) => {
      const px = s.sz * 96 / 72 * z; c.font = fontFor(s.font, px, s.b, s.i); c.fillStyle = s.color || '#111'; c.textBaseline = 'alphabetic';
      const al = s.h || (num ? 'right' : 'left'), pad = 4 * z, lh = px * 1.35, by = (fx?.[0] || 0) * 9 * z;
      if (fx?.[1]) return turned(t, s, x, y, w, ht, px, al, fx[1]);
      if (al === 'left') { x += left + by; w -= left + by; } else if (al === 'right') { x += left; w -= left + by; } else { x += left; w -= left; } if (w < 1) return;
      let lines = t.split('\n');
      if (s.wrap) lines = lines.flatMap(l => wrap(c, l, w - pad * 2));
      else if (lines.length > 1) lines = [lines.join(' ')];
      const tw = s.wrap ? 0 : c.measureText(lines[0]).width;
      if (num && tw > w - 2 && s.fmt === 'general') { const n = Number(t), fit = l => c.measureText(l).width <= w - 2; let l; for (let d = Math.min(9, (t.split('.')[1] || '').length); d >= 0 && !l; d--) if (fit(n.toFixed(d)) && (d || Math.abs(n) >= 1 || !n)) l = n.toFixed(d); for (let d = 5; d >= 0 && !l; d--) if (fit(n.toExponential(d))) l = n.toExponential(d).toUpperCase(); if (l) lines = [l]; }
      if (num && c.measureText(lines[0]).width > w - 2) { lines = ['#'.repeat(Math.max(1, Math.floor((w - pad) / c.measureText('#').width)))]; }
      let cx = x, cw = w;
      if (!num && !s.wrap && tw > w - pad * 2) {
        // Long text runs over empty neighbours, as in Excel.
        if (al !== 'right') for (let j = k + 1; j <= c1 && cx + cw < x + tw + pad * 2 && !cell(r, j)[0] && !merged.has(r * 20000 + j); j++) cw += ox[j + 1] - ox[j];
        if (al !== 'left') for (let j = k - 1; j >= a0 && cx > x + w - tw - pad * 2 && !cell(r, j)[0] && !merged.has(r * 20000 + j); j--) { const d = ox[j + 1] - ox[j]; cx -= d; cw += d; }
      }
      c.save(); c.beginPath(); c.rect(cx, y, cw - 1, ht - 1); c.clip();
      if (cw > w) { c.fillStyle = '#fff'; c.fillRect(cx + (cx < x ? 1 : w - 2), y + 1, cw - w, ht - 2); c.fillStyle = s.color || '#111'; }
      const H = lh * lines.length, ty = s.v === 'top' ? y + 1 : s.v === 'center' ? y + (ht - H) / 2 : y + ht - H - 1;
      c.textAlign = al === 'center' ? 'center' : al;
      const tx = al === 'right' ? x + w - pad : al === 'center' ? x + w / 2 : x + pad;
      lines.forEach((l, i) => {
        const by = ty + lh * i + px * 1.02; c.fillText(l, tx, by);
        if (s.u || s.s) { const m = c.measureText(l).width, lx = al === 'right' ? tx - m : al === 'center' ? tx - m / 2 : tx; if (s.u) c.fillRect(lx, by + px * .14, m, Math.max(1, px / 15)); if (s.s) c.fillRect(lx, by - px * .3, m, Math.max(1, px / 15)); }
      });
      c.restore();
    };
    const turned = (t, s, x, y, w, ht, px, al, rot) => {
      c.save(); c.beginPath(); c.rect(x, y, w - 1, ht - 1); c.clip(); c.textAlign = 'center'; c.textBaseline = 'middle';
      const up = rot === 255, L = up ? [...new Intl.Segmenter('th').segment(t)].map(q => q.segment) : [t], a = up ? 0 : (rot <= 90 ? -rot : rot - 90) * Math.PI / 180, tw = Math.max(...L.map(l => c.measureText(l).width)), lh = px * 1.25;
      const W = up ? tw : Math.abs(tw * Math.cos(a)) + Math.abs(px * Math.sin(a)), H = up ? lh * L.length : Math.abs(tw * Math.sin(a)) + Math.abs(px * 1.2 * Math.cos(a)), g = 3 * z;
      c.translate(al === 'right' ? x + w - g - W / 2 : al === 'center' || Math.abs(a) > 1.5 && !s.h ? x + w / 2 : x + g + W / 2, s.v === 'top' ? y + g + H / 2 : s.v === 'center' ? y + ht / 2 : y + ht - g - H / 2); c.rotate(a);
      L.forEach((l, i) => c.fillText(l, 0, up ? (i - (L.length - 1) / 2) * lh : 0)); c.restore();
    };
    for (const r of v.rows) for (let k = a0; k <= c1; k++) {
      const m = merged.get(r * 20000 + k);
      let [t, si, num] = cell(r, k), mk = v.mk.get(r * 20000 + k), s = v.styles[si], x = this.x(k), y = this.y(r), w = ox[k + 1] - ox[k], ht = oy[r + 1] - oy[r];
      if (m) {
        const id = m.join(); if (seen.has(id)) continue; seen.add(id);
        if (m[0] < r0 || m[1] < a0 || !v.ix.has(m[0])) { const q = this.view(m[0], m[1], m[0], m[1]); if (!q.rows.length) continue; [t, si, num] = q.cells[0]; s = q.styles[si]; mk = q.mk.get(m[0] * 20000 + m[1]); }
        x = this.x(m[1]); y = this.y(m[0]); w = (ox[m[3] + 1] ?? ox[this.nc + 1]) - ox[m[1]]; ht = (oy[m[2] + 1] ?? oy[this.nr + 1]) - oy[m[0]];
        c.fillStyle = s.fill || '#fff'; c.fillRect(x, y, w - 1, ht - 1);
      }
      if (w < 1 || ht < 1) continue;
      const left = mk ? this.mark(mk, x, y, w, ht) : 0;
      if (t) text(t, s, num, x, y, w, ht, r, k, left, mk?.fx);
      if (mk) this.corner(mk, x, y, w);
    }
    for (const r of v.rows) for (let k = a0; k <= c1; k++) {
      const s = v.styles[cell(r, k)[1]]; if (!(s.bt || s.bl || s.bb || s.br)) continue;
      const m = merged.get(r * 20000 + k), x = this.x(k) - .5, y = this.y(r) - .5, X = x + ox[k + 1] - ox[k], Y = y + oy[r + 1] - oy[r];
      const l = (b, ...p) => { if (!b) return; c.strokeStyle = b[1]; c.lineWidth = b[2] === 3 ? 1 : b[0]; c.setLineDash(b[2] === 1 ? [b[0], b[0] * 2] : b[2] === 2 ? [b[0] * 4, b[0] * 2 + 1] : []); const dy = p[1] === p[3]; for (const o of b[2] === 3 ? [-1, 1] : [0]) { c.beginPath(); c.moveTo(p[0] + (dy ? 0 : o), p[1] + (dy ? o : 0)); c.lineTo(p[2] + (dy ? 0 : o), p[3] + (dy ? o : 0)); c.stroke(); } c.setLineDash([]); };
      if (!m || m[0] === r) l(s.bt, x, y, X, y); if (!m || m[2] === r) l(s.bb, x, Y, X, Y); if (!m || m[1] === k) l(s.bl, x, y, x, Y); if (!m || m[3] === k) l(s.br, X, y, X, Y);
    }
    // selection
    for (const [n, r, k] of this.hits) if (n === this.s && v.ix.has(r) && k >= a0 && k <= c1) { c.fillStyle = 'oklch(88% .16 95 / .5)'; c.fillRect(this.x(k), this.y(r), ox[k + 1] - ox[k], oy[r + 1] - oy[r]); }
    const box = R => [this.x(R[1]) - 1, this.y(R[0]) - 1, this.x(R[3]) + (ox[R[3] + 1] ?? 0) - (ox[R[3]] ?? 0), this.y(R[2]) + (oy[R[2] + 1] ?? 0) - (oy[R[2]] ?? 0)];
    const lim = R => [R[0], R[1], Math.min(R[2], this.nr), Math.min(R[3], this.nc)];
    const S = lim(this.range), [x, y, X, Y] = box(S), A = this.merge(...this.act) || [...this.act, ...this.act], [ax, ay, aX, aY] = box(lim(A));
    c.fillStyle = this.col.sel; c.save(); c.beginPath(); c.rect(x, y, X - x, Y - y); c.rect(ax, ay, aX - ax, aY - ay); c.clip('evenodd'); if (S.join() !== A.join()) c.fillRect(x, y, X - x, Y - y); c.restore();
    c.strokeStyle = this.col.acc; c.lineWidth = 2; c.strokeRect(x, y, X - x, Y - y);
    if (!this.ed && !this.obj) { c.fillStyle = '#fff'; c.fillRect(X - 5, Y - 5, 9, 9); c.fillStyle = this.col.acc; c.fillRect(X - 4, Y - 4, 7, 7); }
    if (this.fillTo) { const [fx, fy, fX, fY] = box(lim(this.fillTo)); c.setLineDash([4, 3]); c.lineWidth = 1.5; c.strokeRect(fx, fy, fX - fx, fY - fy); c.setLineDash([]); }
    if (this.pick) { const [fx, fy, fX, fY] = box(lim(this.pick)); c.setLineDash([5, 3]); c.lineWidth = 2; c.strokeRect(fx, fy, fX - fx, fY - fy); c.setLineDash([]); }
    this.coloured(lim, box); this.buttons(v, a0, c1, area);
    this.things(c0 > this.fc ? this.stage.scrollLeft : 0, r0 > this.fr ? this.stage.scrollTop : 0, area);
    c.restore();
  }
  merge(r, c) { return this.v?.merges.find(m => r >= m[0] && r <= m[2] && c >= m[1] && c <= m[3]); }
  /** Keep the text box on the active cell. */
  place() {
    const t = this.cell, e = this.ed, [r, c] = e ? [e.r, e.c] : this.act, m = this.merge(r, c) || [r, c, r, c];
    const x = this.x(c) + this.stage.scrollLeft, y = this.y(r) + this.stage.scrollTop, w = this.ox[Math.min(m[3], this.nc) + 1] - this.ox[c], ht = this.oy[Math.min(m[2], this.nr) + 1] - this.oy[r];
    const on = e && e.s === this.s;
    Object.assign(t.style, { left: x - 2 + 'px', top: y - 2 + 'px', opacity: on ? 1 : 0, pointerEvents: on ? 'auto' : 'none', minWidth: w + 3 + 'px', width: w + 3 + 'px', height: ht + 3 + 'px' });
    if (!on) return;
    const s = e.style, px = s.sz * 96 / 72 * this.zoom;
    t.style.font = fontFor(s.font, px, s.b, s.i); t.style.lineHeight = 1.35;
    const max = this.stage.clientWidth * .7; t.style.whiteSpace = s.wrap ? 'pre-wrap' : 'pre';
    if (t.scrollWidth > t.clientWidth) { if (t.scrollWidth + 12 > max) t.style.whiteSpace = 'pre-wrap'; t.style.width = Math.min(t.scrollWidth + 12, max) + 'px'; }
    if (t.scrollHeight > t.clientHeight) t.style.height = t.scrollHeight + 4 + 'px';
  }
  refresh(o = {}) {
    this.cache = null; this.info = J(this.b.info());
    if (this.s >= this.info.sheets.length) this.s = this.info.sheets.length - 1;
    this.load();
    if (o.size !== false) { this.need(...this.z.map((v, i) => Math.min(v, i ? 400 : 5000))); this.sizes(); }
    if (o.change !== false) this.app.changed(this);
    this.draw(); this.bar(); this.drawTabs(); this.status();
  }
  do(name, v = null, r = this.range) {
    if (!this.commit()) return undefined;
    try { const o = J(this.b.op(name, this.s, r, JSON.stringify(v))); this.refresh(); return o; } catch (e) { toast(why(e), true); this.refresh({ change: false }); return undefined; } finally { this.focus(); }
  }
  /** Put a value in a cell from a menu or a dialog. */
  put(r, c, t) {
    if (!this.commit()) return;
    try { this.b.input(this.s, r, c, t); } catch (e) { toast('ใส่ค่านี้ไม่ได้: ' + why(e), true); } this.refresh();
  }
  st(k, v) { return this.do('style', [k, String(v)]); }

  /** Load the fonts of this machine that the cells in view ask for. */
  async ready() {
    await openLocalFonts(false); const all = new Set(localFamilies().map(f => f.toLowerCase())); let n = 0;
    for (const f of new Set([this.cur().style.font, ...(this.v?.styles || []).map(s => s.font)])) if (!isReal(f) && all.has(f.toLowerCase())) { await useLocal(f); n++; }
    if (n) this.draw();
  }
  measure(t, y) { this.ctx.font = fontFor(y.font, y.sz * 96 / 72, y.b, y.i); return this.ctx.measureText(t).width; }

  // ---- selection ----
  /** A range as people write it, or null. */
  parse(t) {
    t = String(t).trim().replace(/^=/, '').replace(/^.*!/, '').replace(/\$/g, '').toUpperCase(); let m = t.match(/^([A-Z]{1,3})(\d+)(?::([A-Z]{1,3})(\d+))?$/), R;
    if (m) R = [+m[2], colNum(m[1]), +(m[4] || m[2]), colNum(m[3] || m[1])]; else if (m = t.match(/^([A-Z]{1,3}):([A-Z]{1,3})$/)) R = [1, colNum(m[1]), MAXR, colNum(m[2])]; else if (m = t.match(/^(\d+):(\d+)$/)) R = [+m[1], 1, +m[2], MAXC]; else return null;
    R = [Math.min(R[0], R[2]), Math.min(R[1], R[3]), Math.max(R[0], R[2]), Math.max(R[1], R[3])]; return R[0] >= 1 && R[1] >= 1 && R[2] <= MAXR && R[3] <= MAXC ? R : null;
  }
  /** Go to a range, a sheet's range, a name or a table. */
  jump(t, quiet) {
    t = t.trim().replace(/^=/, ''); const at = t.lastIndexOf('!'), sh = at > 0 ? t.slice(0, at).replace(/^'|'$/g, '').replace(/''/g, "'") : null, R = this.parse(t);
    if (R) {
      if (sh != null) { const i = this.info.sheets.findIndex(s => s.name.toLowerCase() === sh.toLowerCase()); if (i < 0) { toast(`ไม่มีแผ่นงานชื่อ ${sh}`, true); return true; } if (this.info.sheets[i].hidden) { toast(`แผ่นงาน ${sh} ซ่อนอยู่`, true); return true; } this.tab(i); }
      this.go(R[0], R[1]); if (R[0] !== R[2] || R[1] !== R[3]) { this.z = [R[2], R[3]]; this.draw(); this.bar(); this.status(); } this.focus(); return true;
    }
    const q = t.toLowerCase(), n = J(this.b.ask('names', this.s, [1, 1, 1, 1], 'null')).find(x => x.name.toLowerCase() === q); if (n && this.parse(n.ref)) return this.jump(n.ref);
    const T = this.ex.tables.find(x => x.name.toLowerCase() === q); if (T) return this.jump(`${ref(T.r[0], T.r[1])}:${ref(T.r[2], T.r[3])}`);
    if (!quiet) toast('ใส่ตำแหน่งเช่น B5 หรือ A1:C10', true); return false;
  }
  go(r, c, ext) {
    r = clamp(r, 1, MAXR); c = clamp(c, 1, MAXC);
    this.z = [r, c]; if (!ext) this.a = [r, c]; this.walk = null;
    this.reveal(r, c); this.draw(); this.bar(); this.status();
  }
  reveal(r, c) {
    this.need(r, c);
    const s = this.stage, W = s.clientWidth, H = s.clientHeight;
    if (c > this.fc) { const x = this.HW + this.ox[c], w = this.ox[c + 1] - this.ox[c], fx = this.HW + this.ox[this.fc + 1]; if (x - s.scrollLeft < fx) s.scrollLeft = x - fx; else if (x + w - s.scrollLeft > W) s.scrollLeft = Math.min(x - fx, x + w - W + 8); }
    if (r > this.fr) { const y = this.HH + this.oy[r], w = this.oy[r + 1] - this.oy[r], fy = this.HH + this.oy[this.fr + 1]; if (y - s.scrollTop < fy) s.scrollTop = y - fy; else if (y + w - s.scrollTop > H) s.scrollTop = Math.min(y - fy, y + w - H + 8); }
  }
  step(dr, dc, ext, jump) {
    let [r, c] = ext ? this.z : this.act;
    const m = !ext && this.merge(r, c);
    if (jump) {
      const has = (r, c) => !!this.b && r >= 1 && c >= 1 && r <= MAXR && c <= MAXC && this.full(r, c), d = this.info.sheets[this.s].dim;
      const out = () => dr > 0 && r >= d[2] || dc > 0 && c >= d[3] || dr < 0 && r <= 1 || dc < 0 && c <= 1;
      const run = has(r, c) && has(r + dr, c + dc);
      do { r += dr; c += dc; } while (!out() && (run ? has(r + dr, c + dc) : !has(r, c)));
      if (dr > 0 && r > d[2] || dc > 0 && c > d[3]) { r = dr > 0 ? Math.min(r, Math.max(d[2], (ext ? this.z : this.a)[0] + 1)) : r; }
    } else { r = m && dr > 0 ? m[2] + 1 : r + dr; c = m && dc > 0 ? m[3] + 1 : c + dc; }
    // Hidden rows and columns are stepped over.
    const hid = () => dr ? r > 1 && r < this.nr && this.oy[r + 1] === this.oy[r] : c > 1 && c < this.nc && this.ox[c + 1] === this.ox[c];
    while (hid()) { r += dr; c += dc; }
    r = clamp(r, 1, MAXR); c = clamp(c, 1, MAXC);
    const n = !ext && this.merge(r, c); this.go(n ? n[0] : r, n ? n[1] : c, ext);
  }
  full(r, c) { return J(this.b.cell(this.s, r, c)).content !== ''; }

  // ---- editing ----
  begin(text, keep) {
    if (this.ed) return;
    const [r, c] = this.merge(...this.act) || this.act, q = J(this.b.cell(this.s, r, c));
    this.ed = { r, c, s: this.s, style: q.style, typed: !keep };
    this.cell.value = this.fx.value = keep ? q.content : text;
    if (keep) this.cell.setSelectionRange(1e6, 1e6);
    this.obj = null; this.untip(); this.colour(); this.reveal(r, c); this.draw(); this.place(); this.hint();
  }
  commit(cancel) {
    const e = this.ed; if (!e) return true;
    const v = this.cell.value;
    let ok = true, bad = null;
    const was = J(this.b.cell(e.s, e.r, e.c)).content;
    if (!cancel && v !== was && !v.startsWith('=')) {
      bad = J(this.b.ask('check', e.s, [e.r, e.c, e.r, e.c], JSON.stringify(v)));
      if (bad?.style === 'stop') { toast(bad.msg || 'ค่านี้ไม่ตรงกับเงื่อนไขของช่อง กด Esc เพื่อเลิกแก้', true); (document.activeElement === this.fx ? this.fx : this.cell).focus(); return false; }
    }
    this.ed = null; this.pick = null; this.refs = null; this.cell.value = ''; this.sug?.remove(); this.sug = null; this.sig?.remove(); this.sig = null;
    if (!cancel && v !== was) { try { this.b.input(e.s, e.r, e.c, v); } catch (x) { ok = false; toast('ใส่ค่านี้ไม่ได้: ' + why(x), true); } this.refresh(); } else { this.draw(); this.bar(); }
    if (bad && ok) this.doubt(bad, e, was);
    return ok;
  }
  /** A value the cell's rule only warns about. */
  async doubt(bad, e, was) {
    if (bad.style === 'information') return toast(bad.msg || 'ค่านี้ไม่ตรงกับเงื่อนไขของช่อง');
    if (!await dialog(bad.title || 'ค่านี้ไม่ตรงกับเงื่อนไข', h('p', {}, bad.msg || 'จะเก็บค่านี้ไว้ไหม'), [['คืนค่าเดิม', null], ['เก็บไว้', true, 'primary']])) { this.b.input(e.s, e.r, e.c, was); this.refresh(); }
    this.focus();
  }
  src() { return document.activeElement === this.fx ? this.fx : this.cell; }
  colour() { const v = this.cell.value; this.refs = this.ed && v.startsWith('=') ? J(this.b.ask('refs', this.ed.s, [1, 1, 1, 1], JSON.stringify(v))) : null; }
  /** Function names while they are typed, and what goes into the function around the cursor. */
  hint() {
    this.sug?.remove(); this.sug = null; this.sig?.remove(); this.sig = null;
    const src = this.src(), v = src.value, left = v.slice(0, src.selectionStart); if (!this.ed || !v.startsWith('=') || (left.match(/"/g) || []).length % 2) return;
    const b = src.getBoundingClientRect(), at = `left:${b.left}px;top:${b.bottom + 4}px`, m = left.match(/(?:^=|[^A-Za-z0-9."_\u0E00-\u0E7F])([A-Za-z_\u0E00-\u0E7F][\w.\u0E00-\u0E7F]*)$/);
    if (m) {
      const q = m[1].toUpperCase(), names = J(this.b.ask('names', this.s, [1, 1, 1, 1], 'null')).map(n => [n.name, n.ref]).concat(this.ex.tables.map(t => [t.name, 'ตาราง']));
      const list = [...FN_ORDER.filter(k => k.startsWith(q) && k !== q).slice(0, 9).map(k => [k, FN.get(k).d, '(']), ...names.filter(n => n[0].toUpperCase().startsWith(q) && n[0].toUpperCase() !== q).slice(0, 5).map(n => [...n, ''])];
      if (list.length) {
        this.sug = h('div.pop', { style: at, onpointerdown: e => e.preventDefault() }, list.map(([k, d, p], i) => h('button.mi' + (i ? '' : '.cur'), { type: 'button', tabIndex: -1, onclick: () => this.accept(k + p) }, h('span', {}, k, h('small', {}, d)))));
        this.sug.q = m[1]; document.body.append(this.sug); return;
      }
    }
    // The innermost open bracket before the cursor.
    let d = 0, n = 0, i = left.length - 1, str = false;
    for (; i > 0; i--) { const x = left[i]; if (x === '"') str = !str; else if (str) continue; else if (x === ')' || x === '}') d++; else if (x === '(' || x === '{') { if (!d) break; d--; } else if (x === ',' && !d) n++; }
    const f = i > 0 && left[i] === '(' && FN.get(left.slice(0, i).match(/[A-Za-z][\w.]*$/)?.[0].toUpperCase()); if (!f || !f.a) return;
    const args = f.a.split(','), on = args.at(-1) === '…' && n >= args.length - 1 ? args.length - 1 : n;
    this.sig = h('div.pop.fnsig', { style: at, onpointerdown: e => e.preventDefault() }, h('span', {}, f.n, '(', args.map((a, j) => [j > 0 && ', ', j === on ? h('b', {}, a) : a]), ')'), h('small', {}, f.d)); document.body.append(this.sig);
  }
  accept(k) {
    const src = this.src(), p = src.selectionStart, n = this.sug.q.length;
    src.value = src.value.slice(0, p - n) + k + src.value.slice(p); src.setSelectionRange(p - n + k.length, p - n + k.length);
    this.sync(src); this.hint();
  }
  sync(src) { (src === this.cell ? this.fx : this.cell).value = src.value; this.colour(); this.place(); this.draw(); }
  /** While writing a formula, clicking a cell puts its name in. */
  pointing() {
    const src = this.src(), v = src.value;
    if (!this.ed || !v.startsWith('=')) return null;
    if (this.pickAt && v.slice(this.pickAt[0], this.pickAt[1]) === this.pickAt[2] && src.selectionStart === this.pickAt[1]) return src;
    this.pickAt = null;
    return /[=+\-*/^&(,;:<> ]$/.test(v.slice(0, src.selectionStart)) ? src : null;
  }
  putRef(src, a, b) {
    const R = [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.max(a[0], b[0]), Math.max(a[1], b[1])], own = this.ed.s === this.s ? '' : `'${this.info.sheets[this.s].name.replace(/'/g, "''")}'!`;
    const t = own + ref(R[0], R[1]) + (R[0] !== R[2] || R[1] !== R[3] ? ':' + ref(R[2], R[3]) : ''), [i, j] = this.pickAt || [src.selectionStart, src.selectionStart];
    src.value = src.value.slice(0, i) + t + src.value.slice(j); src.setSelectionRange(i + t.length, i + t.length);
    this.pickAt = [i, i + t.length, t]; this.pick = R; this.sync(src); this.draw();
  }
  events() {
    const t = this.cell, st = this.stage;
    let comp = false;
    t.addEventListener('compositionstart', () => { comp = true; }); t.addEventListener('compositionend', () => { comp = false; });
    t.addEventListener('input', () => { if (!this.ed) { const v = t.value; this.begin(v); t.value = this.fx.value = v; t.setSelectionRange(v.length, v.length); } this.pick = null; this.sync(t); this.hint(); });
    t.addEventListener('keydown', e => { if (!comp) this.key(e, t); });
    this.fx.addEventListener('focus', () => { if (!this.ed) this.begin('', true); });
    this.fx.addEventListener('input', () => { this.pick = null; this.sync(this.fx); this.hint(); });
    this.fx.addEventListener('keydown', e => this.key(e, this.fx));
    this.ref.addEventListener('focus', () => this.ref.select());
    this.ref.addEventListener('keydown', e => {
      e.stopPropagation();
      if (e.key === 'Escape') { this.bar(); this.focus(); }
      if (e.key !== 'Enter') return;
      const t = this.ref.value.trim(); if (!t) return; if (!this.commit()) return;
      if (this.jump(t, true)) return;
      // Any other word becomes the name of the selection, as in Excel.
      if (/^[\p{L}_][\p{L}\p{M}\p{N}_.]*$/u.test(t)) { const R = this.tight(); if (this.do('name_set', { old: '', name: t, ref: `'${this.info.sheets[this.s].name.replace(/'/g, "''")}'!$${colName(R[1])}$${R[0]}` + (R[0] === R[2] && R[1] === R[3] ? '' : `:$${colName(R[3])}$${R[2]}`) }) !== undefined) toast(`ตั้งชื่อช่วงนี้ว่า ${t} แล้ว`); } else toast('ใส่ตำแหน่งเช่น B5 หรือ A1:C10', true);
    });
    for (const ev of ['copy', 'cut']) t.addEventListener(ev, e => { if (this.ed) return; e.preventDefault(); const s = this.copy(ev); if (s != null) e.clipboardData.setData('text/plain', s); });
    t.addEventListener('paste', e => { if (this.ed) return; e.preventDefault(); this.paste(e.clipboardData.getData('text/plain')); });
    st.addEventListener('scroll', () => {
      this.untip(); closePop();
      if (st.scrollTop + st.clientHeight > st.scrollHeight - 200 && this.nr < MAXR) { this.nr = Math.min(MAXR, this.nr + 200); this.sizes(); }
      if (st.scrollLeft + st.clientWidth > st.scrollWidth - 100 && this.nc < MAXC) { this.nc = Math.min(MAXC, this.nc + 20); this.sizes(); }
      this.draw();
    });
    st.addEventListener('wheel', e => { if (e.ctrlKey) { e.preventDefault(); this.setZoom(this.zoom * (e.deltaY < 0 ? 1.1 : 1 / 1.1)); } }, { passive: false });
    st.addEventListener('pointermove', e => { if (e.buttons || e.target === t && this.ed) return; const p = this.at(e), o = p.x < st.clientWidth && p.y < st.clientHeight ? this.hover(e, p) : (this.untip(), 'default'); st.style.cursor = o || (this.onEdge(p) ? (p.col ? 'col-resize' : 'row-resize') : this.onFill(p) ? 'crosshair' : p.col || p.row ? 'default' : ''); });
    st.addEventListener('pointerleave', () => this.untip());
    st.addEventListener('pointerdown', e => {
      const p = this.at(e); this.untip();
      if (p.x > st.clientWidth || p.y > st.clientHeight || e.target === t && this.ed) return;
      e.preventDefault();
      const hot = !e.button && this.hotAt(p), src = this.pointing();
      if (src && !hot && !p.col && !p.row) { const a = [p.r, p.c]; if (e.button) return; this.putRef(src, a, a); this.drag(e, q => this.putRef(src, a, [q.r, q.c])); return; }
      if (!this.commit()) return;
      this.focus();
      if (hot) return this.press(hot, e);
      const o = this.objAt(p);
      if (o) { if (this.obj !== o.id) this.chooseObj(o.id); if (!e.button) this.moveObj(e, o); return; }
      if (this.obj) { this.obj = null; this.bar(); this.draw(); }
      const edge = this.onEdge(p);
      if (edge && !e.button) return this.resize(e, p, edge);
      if (e.button === 2) { const R = this.range; if (!(p.row || p.r >= R[0] && p.r <= R[2]) || !(p.col || p.c >= R[1] && p.c <= R[3])) this.sel(p); return; }
      if (e.button || p.x < this.GL || p.y < this.GT) return;
      if (cmd(e) && !p.col && !p.row && this.openLink(...(this.merge(p.r, p.c) || [p.r, p.c]).slice(0, 2))) return;
      if (this.onFill(p)) return this.fill(e);
      this.sel(p, e.shiftKey);
      const mode = p.col ? 'col' : p.row ? 'row' : '';
      this.drag(e, q => this.sel({ ...q, col: mode === 'col', row: mode === 'row' }, true), () => { const f = this.painting; if (!f) return; this.painting = null; this.el.classList.remove('paint'); this.do('paint', f); });
    });
    st.addEventListener('dblclick', e => {
      if (e.target === t && this.ed) return;
      const p = this.at(e), edge = this.onEdge(p), o = this.objAt(p);
      if (this.hotAt(p)) return; if (o) return void (this.isChart(o) ? this.chartText() : this.objSize());
      if (edge) return this.autofit(edge, p.col); if (p.col || p.row) return;
      if (this.onFill(p)) return this.fillDown();
      this.begin('', true); this.focus();
    });
    st.addEventListener('contextmenu', e => { e.preventDefault(); if (!this.ed) this.context(e); });
  }
  sel(p, ext) {
    this.walk = null;
    if (p.col && p.row) { this.a = [1, 1]; this.z = [MAXR, MAXC]; } else if (p.col) { this.a = [1, ext ? this.a[1] : p.c]; this.z = [MAXR, p.c]; } else if (p.row) { this.a = [ext ? this.a[0] : p.r, 1]; this.z = [p.r, MAXC]; } else return this.go(p.r, p.c, ext);
    this.draw(); this.bar(); this.status();
  }
  drag(e, fn, done) {
    const st = this.stage; st.setPointerCapture(e.pointerId);
    let last = e, tm;
    const mv = ev => {
      last = ev; fn(this.at(ev)); clearInterval(tm);
      const r = st.getBoundingClientRect(), dx = ev.clientX > r.right - 14 ? 30 : ev.clientX < r.left + this.HW ? -30 : 0, dy = ev.clientY > r.bottom - 14 ? 24 : ev.clientY < r.top + this.HH ? -24 : 0;
      if (dx || dy) tm = setInterval(() => { st.scrollLeft += dx; st.scrollTop += dy; fn(this.at(last)); }, 50);
    };
    const up = () => { clearInterval(tm); st.removeEventListener('pointermove', mv); done?.(this.at(last)); };
    st.addEventListener('pointermove', mv); st.addEventListener('pointerup', up, { once: true });
  }
  onEdge(p) {
    if (p.col === p.row) return 0;
    const near = (i, a, b, v) => Math.abs(b - v) < 5 ? i : i > 1 && Math.abs(a - v) < 5 ? i - 1 : 0;
    return p.col ? near(p.c, this.x(p.c), this.x(p.c) + this.ox[p.c + 1] - this.ox[p.c], p.x) : near(p.r, this.y(p.r), this.y(p.r) + this.oy[p.r + 1] - this.oy[p.r], p.y);
  }
  onFill(p) { if (this.obj) return false; const R = this.range; if (R[2] >= this.nr || R[3] >= this.nc) return false; const x = this.x(R[3]) + this.ox[R[3] + 1] - this.ox[R[3]], y = this.y(R[2]) + this.oy[R[2] + 1] - this.oy[R[2]]; return Math.abs(p.x - x) < 6 && Math.abs(p.y - y) < 6; }
  resize(e, p, i) {
    const col = p.col, o = col ? this.ox : this.oy, base = o[i + 1] - o[i], s = col ? p.x : p.y; let w = base;
    this.drag(e, q => { w = Math.max(8, base + (col ? q.x : q.y) - s); const d = w - (o[i + 1] - o[i]); for (let k = i + 1; k < o.length; k++) o[k] += d; this.draw(); }, () => {
      if (w === base) return;
      const R = this.range, many = col ? R[2] === MAXR && i >= R[1] && i <= R[3] : R[3] === MAXC && i >= R[0] && i <= R[2];
      this.do(col ? 'colw' : 'rowh', w / this.zoom, col ? [1, many ? R[1] : i, 1, many ? R[3] : i] : [many ? R[0] : i, 1, many ? R[2] : i, 1]);
    });
  }
  /** Double click on the corner: fill down as far as the column beside it goes. */
  fillDown() {
    const R = this.range, side = R[1] > 1 ? R[1] - 1 : R[3] + 1; let r = R[2]; const d = this.info.sheets[this.s].dim[2]; if (r >= d) return;
    const v = J(this.b.view(this.s, [r + 1, side, d, side], false)).cells; let n = 0; while (n < v.length && v[n][0]) n++;
    if (!n) return; r += n; this.do('filldown', r, R); this.a = [R[0], R[1]]; this.z = [r, R[3]]; this.draw(); this.status();
  }
  autofit(i, col) {
    const d = this.info.sheets[this.s].dim; let best = 0;
    const v = col ? J(this.b.view(this.s, [1, i, Math.min(d[2], 3000), i], true)) : J(this.b.view(this.s, [i, 1, i, Math.min(d[3], 200)], false));
    v.cells.forEach(([t, s], k) => {
      if (!t) return; const y = v.styles[s], px = y.sz * 96 / 72; this.ctx.font = fontFor(y.font, px, y.b, y.i);
      if (col) { if (!this.merge(v.rows[k], i)) best = Math.max(best, ...t.split('\n').map(l => this.ctx.measureText(l).width + 12)); }
      else best = Math.max(best, px * 1.35 * (y.wrap ? t.split('\n').flatMap(l => wrap(this.ctx, l, (this.ox[k + 2] - this.ox[k + 1]) / this.zoom - 8)).length : 1) + 4);
    });
    if (best) this.do(col ? 'colw' : 'rowh', clamp(best, 24, 900), col ? [1, i, 1, i] : [i, 1, i, 1]);
  }
  fill(e) {
    const R = this.range;
    this.drag(e, q => { const down = q.r - R[2], right = q.c - R[3]; this.fillTo = down <= 0 && right <= 0 ? null : down >= right ? [R[0], R[1], q.r, R[3]] : [R[0], R[1], R[2], q.c]; this.draw(); }, () => {
      const T = this.fillTo; this.fillTo = null; if (!T) return this.draw();
      const down = T[2] > R[2]; this.do(down ? 'filldown' : 'fillright', down ? T[2] : T[3], R); this.a = [R[0], R[1]]; this.z = [T[2], T[3]]; this.draw(); this.status();
    });
  }
  key(e, src) {
    const c = e.ctrlKey || e.metaKey, s = e.shiftKey, k = e.key, ed = this.ed;
    if (taken(e)) return;
    const done = () => { e.preventDefault(); e.stopPropagation(); };
    if (this.sug && (k === 'Tab' || k === 'ArrowDown' || k === 'ArrowUp' || k === 'Escape')) {
      done(); const it = [...this.sug.children], i = it.findIndex(x => x.classList.contains('cur'));
      if (k === 'Tab') it[i].click(); else if (k === 'Escape') { this.sug.remove(); this.sug = null; } else { it[i].classList.remove('cur'); it[(i + (k === 'ArrowDown' ? 1 : -1) + it.length) % it.length].classList.add('cur'); }
      return;
    }
    if (k === 'F4' && ed) { done(); const [t, a, b] = J(this.b.ask('f4', ed.s, [1, 1, 1, 1], JSON.stringify([src.value, src.selectionStart, src.selectionEnd]))); src.value = t; src.setSelectionRange(a, b); this.pickAt = null; return this.sync(src); }
    if (k === 'F3' && s) { done(); return void this.fnBox(); }
    if (this.obj && !c) {
      const N = { ArrowUp: [0, -1], ArrowDown: [0, 1], ArrowLeft: [-1, 0], ArrowRight: [1, 0] }[k], o = this.chosen();
      if (k === 'Delete' || k === 'Backspace') { done(); return this.dropObj(); } if (k === 'Escape') { done(); this.obj = null; this.draw(); return this.bar(); }
      if (N && o) { done(); const b = this.box(o), n = s ? 10 : 1; return void this.do('obj_move', { id: o.id, ...this.unbox([b[0] + N[0] * n, b[1] + N[1] * n, b[2], b[3]]) }); }
    }
    if (k === 'Escape' && !ed) { done(); if (this.painting) { this.painting = null; this.el.classList.remove('paint'); this.bar(); } this.arrows = []; this.draw(); return; }
    if (k === 'Enter' && c && ed) {
      done(); const v = src.value, R = this.tight(); if (!this.commit()) return; this.focus();
      if (R[0] === R[2] && R[1] === R[3]) return;
      if (ed.r === R[0] && ed.c === R[1]) { if (R[3] > R[1]) this.do('ctrlr', null, [R[0], R[1], R[0], R[3]]); if (R[2] > R[0]) this.do('ctrld', null, R); } else if (!v.startsWith('=')) { for (let r = R[0]; r <= Math.min(R[2], R[0] + 2000); r++) for (let x = R[1]; x <= Math.min(R[3], R[1] + 200); x++) this.b.input(this.s, r, x, v); this.refresh(); }
      return;
    }
    if (e.altKey && !ed) {
      if (k === 'ArrowDown' && !s) { done(); const [r, x] = this.act, f = this.filts.find(([, f]) => f.r[0] === r && x >= f.r[1] && x <= f.r[3]); return f ? this.filterMenu(f[0], x) : this.ruleAt(r, x)?.kind === 'list' ? this.listMenu(r, x) : undefined; }
      if (s && (k === 'ArrowRight' || k === 'ArrowLeft')) { done(); return this.group(this.range[3] === MAXC || this.range[2] !== MAXR, k === 'ArrowLeft'); }
      if (e.code === 'Equal') { done(); return this.sum(); }
    }
    if (c && e.altKey && e.code === 'KeyV' && !ed) { done(); return void this.pasteBox(); }
    const D = { ArrowUp: [-1, 0], ArrowDown: [1, 0], ArrowLeft: [0, -1], ArrowRight: [0, 1] }[k];
    if (k === 'Enter' && e.altKey && ed && src === this.cell) { done(); const p = src.selectionStart; src.setRangeText('\n', p, src.selectionEnd, 'end'); this.sync(src); return; }
    if (k === 'Enter' || k === 'Tab') { done(); if (!this.commit()) return; this.focus(); const R = this.range, many = R[0] !== R[2] || R[1] !== R[3]; if (many) this.cycle(k === 'Tab', s); else k === 'Enter' ? this.step(s ? -1 : 1, 0) : this.step(0, s ? -1 : 1); return; }
    if (k === 'Escape' && ed) { done(); this.commit(true); this.focus(); return; }
    if (ed) { if (D && ed.typed && src === this.cell && !this.cell.value.startsWith('=')) { done(); if (this.commit()) this.step(...D, s, c); } return; }
    if (D) { done(); return this.step(...D, s, c); }
    if (k === 'Home') { done(); return this.go(c ? 1 : (s ? this.z : this.a)[0], 1, s); }
    if (k === 'End' && c) { done(); const d = this.info.sheets[this.s].dim; return this.go(d[2], d[3], s); }
    if (k === 'PageDown' || k === 'PageUp') { done(); const n = Math.max(1, this.vis[2] - this.vis[0] - 1) * (k === 'PageUp' ? -1 : 1), p = s ? this.z : this.a; return c ? this.tab(this.s + Math.sign(n)) : this.go(p[0] + n, p[1], s); }
    if (k === 'F2') { done(); return s ? void this.noteBox() : this.begin('', true); }
    if (k === 'F5') { done(); return void this.goBox(); }
    if (k === 'F11' && s) { done(); return this.addSheet(); }
    if (k === ' ' && s && !c) { done(); const R = this.range; this.a = [R[0], 1]; this.z = [R[2], MAXC]; this.draw(); this.bar(); return this.status(); }
    if (k === 'Delete' || MAC && k === 'Backspace') { done(); return this.do('clear', null, this.tight()); }
    if (k === 'Backspace') { done(); this.begin(''); return; }
    if (c && !e.altKey) {
      const T = () => this.tight(), full = () => this.range[3] === MAXC, tall = () => this.range[2] === MAXR, fmt = f => () => this.st('num_fmt', f), box = () => { const [r, x] = this.act; menu(this.screen(this.x(x), this.y(r) + this.oy[r + 1] - this.oy[r]), this.rowItems()); };
      const f = (s ? { KeyZ: () => this.do('redo'), KeyL: () => this.toggleFilter(), Digit1: fmt('#,##0.00'), Digit2: fmt('hh:mm'), Digit3: fmt(TH + 'd mmm yyyy'), Digit4: fmt('"฿"#,##0.00'), Digit5: fmt('0%'), Digit6: fmt('0.00E+00'), Backquote: fmt('general'), Digit7: () => this.do('border', ['Outer', 'thin', '#000000'], T()), Minus: () => this.do('border', ['None', 'thin'], T()), Digit9: () => this.unhide(true), Digit0: () => this.unhide(false), Equal: () => full() ? this.do('insrow', null, T()) : tall() ? this.do('inscol', null, T()) : box(), Semicolon: () => this.nowItems()[1].fn(), KeyU: () => this.look('fxbar'), Digit8: () => this.region() }
        : { KeyZ: () => this.do('undo'), KeyY: () => this.do('redo'), KeyB: () => this.flip('b'), KeyI: () => this.flip('i'), KeyU: () => this.flip('u'), Digit5: () => this.flip('s'), KeyF: () => this.openFind(), KeyH: () => this.openFind(true), KeyG: () => this.goBox(), KeyT: () => this.addTable('TableStyleMedium2'), KeyL: () => this.addTable('TableStyleMedium2'), KeyD: () => this.do('ctrld', null, T()), KeyR: () => this.do('ctrlr', null, T()), Digit1: () => this.cellBox(), Digit9: () => this.do('hiderow', null, T()), Digit0: () => this.do('hidecol', null, T()), Backquote: () => this.do('showf', !this.info.formulas), Equal: () => full() ? this.do('insrow', null, T()) : tall() ? this.do('inscol', null, T()) : box(), Minus: () => full() ? this.do('delrow', null, T()) : tall() ? this.do('delcol', null, T()) : box(),
          KeyA: () => { const d = J(this.b.ask('region', this.s, this.range, 'null')); if (d.join() === this.range.join() || d[0] === d[2] && d[1] === d[3]) this.sel({ col: true, row: true }); else this.region(); }, Space: () => { const R = this.range; this.a = [1, R[1]]; this.z = [MAXR, R[3]]; this.draw(); this.bar(); this.status(); }, F3: () => this.namesBox(),
          Semicolon: () => this.nowItems()[0].fn() })[e.code];
      if (f) { done(); f(); }
    }
  }
  cycle(tab, back) {
    const R = this.tight(), [r, c] = this.act, n = R[3] - R[1] + 1, m = R[2] - R[0] + 1;
    const i = ((tab ? (r - R[0]) * n + c - R[1] : (c - R[1]) * m + r - R[0]) + (back ? -1 : 1) + n * m) % (n * m);
    this.walk = tab ? [R[0] + (i / n | 0), R[1] + i % n] : [R[0] + i % m, R[1] + (i / m | 0)];
    this.reveal(...this.walk); this.draw(); this.bar();
  }
  copy(w) { try { this.copied = true; return J(this.b.op(w, this.s, this.tight(), 'null')); } catch (e) { toast(errText(e), true); return null; } }
  paste(t) { if (t) this.do('paste', t); }
  async clip(w) {
    try { if (w === 'paste') this.paste(await navigator.clipboard.readText()); else { const s = this.copy(w); if (s != null) { this.copied = true; await navigator.clipboard.writeText(s); } } } catch {
      // Without leave to use the clipboard, cells still move inside this file.
      if (w === 'paste' && this.copied) this.do('pastespecial', { what: 'all' }); else if (w === 'paste') toast('ใช้คลิปบอร์ดจากเมนูไม่ได้ ลองกด Ctrl+C / Ctrl+V', true);
    }
    this.focus();
  }
  flip(k) { const s = this.cur().style, p = { b: 'font.b', i: 'font.i', u: 'font.u', s: 'font.strike' }[k]; this.st(p, !s[k]); }
  cur() { return J(this.b.cell(this.s, ...this.act)); }

  // ---- bars ----
  context(e) {
    const p = this.at(e), a = { x: e.clientX, y: e.clientY }, o = this.obj && this.objAt(p);
    if (o) return menu(a, this.isChart(o) ? [{ label: 'เปลี่ยนชนิดกราฟ', ic: 'chart', fn: () => this.chartMenu(a, -1, true) }, { label: 'ข้อมูลของกราฟ…', fn: () => this.chartData() }, { label: 'ชื่อกราฟและแกน…', fn: () => this.chartText() }, { label: 'ช่วงของแกน…', fn: () => this.chartAxis() }, { label: 'ขนาด…', fn: () => this.objSize() }, '-', { label: 'ลบกราฟ', ic: 'trash', key: 'Delete', fn: () => this.dropObj() }] : [{ label: 'ขนาด…', fn: () => this.objSize() }, { label: 'ลบรูป', ic: 'trash', key: 'Delete', fn: () => this.dropObj() }]);
    const rows = this.rowItems(), pick = l => l.map(i => i === '-' ? i : rows[i]), [r, c] = this.act, n = this.notes.has(r * 20000 + c), l = this.links.has(r * 20000 + c);
    menu(a, [{ label: 'ตัด', key: 'Ctrl+X', fn: () => this.clip('cut') }, { label: 'คัดลอก', key: 'Ctrl+C', fn: () => this.clip('copy') }, { label: 'วาง', key: 'Ctrl+V', fn: () => this.clip('paste') }, { label: 'วางแบบพิเศษ…', key: 'Ctrl+Alt+V', fn: () => this.pasteBox() }, '-',
      ...(p.col ? pick([1, 4, '-', 6, 8, 11, 13]) : p.row ? pick([0, 3, '-', 7, 9, 10, 12]) : pick([0, 1, 3, 4])), '-', { label: 'ลบเนื้อหา', key: 'Delete', fn: () => this.do('clear', null, this.tight()) }, { label: 'ล้างรูปแบบ', ic: 'eraser', fn: () => this.do('clearfmt', null, this.tight()) },
      ...(p.col || p.row ? [] : ['-', { label: 'เรียงข้อมูล', ic: 'sort', fn: () => menu(a, this.sortItems()) }, { label: 'กรองตามค่าในช่องนี้', ic: 'filter', fn: () => this.filterHere() }, { label: n ? 'แก้โน้ต…' : 'เพิ่มโน้ต…', ic: 'comment', key: 'Shift+F2', fn: () => this.noteBox() }, { label: l ? 'แก้ลิงก์…' : 'ลิงก์…', ic: 'link', fn: () => this.linkBox() }, { label: 'ตั้งชื่อช่วงนี้…', ic: 'tag', fn: () => this.namesBox() }]), '-', { label: 'จัดรูปแบบช่อง…', key: 'Ctrl+1', fn: () => this.cellBox() }]);
  }
  filterHere() {
    const [r, c] = this.act, t = this.cur().text, on = () => this.filts.find(([, f]) => r > f.r[0] && r <= f.r[2] && c >= f.r[1] && c <= f.r[3]);
    if (!on()) this.toggleFilter(); const f = on(); if (!f) return toast('เลือกช่องในตารางที่มีหัวตารางก่อน');
    if (this.do('filter_set', { which: f[0], col: c, crit: { t: 'values', v: t ? [t] : [], blank: !t } }) !== undefined) this.countRows(f[1]);
  }
  drawTabs() {
    this.shs.replaceChildren(...this.info.sheets.map((s, i) => s.hidden ? null : h('button.sh', { style: s.color ? `box-shadow:inset 0 -3px ${s.color}` : '', type: 'button', role: 'tab', 'aria-selected': String(i === this.s), onclick: () => this.tab(i), ondblclick: () => this.rename(i), oncontextmenu: e => { e.preventDefault(); this.tab(i); menu({ x: e.clientX, y: e.clientY }, this.tabItems(i)); } }, s.locked && icon('lock'), s.name)).filter(Boolean), h('button.ib', { type: 'button', style: 'width:28px;height:28px', 'aria-label': 'เพิ่มแผ่นงาน', title: 'เพิ่มแผ่นงาน', onclick: () => this.addSheet() }, icon('plus')));
  }
  addSheet() { if (this.do('addsheet') !== undefined) this.tab(this.info.sheets.length - 1); }
  async rename(i) { const v = input(this.info.sheets[i].name, { maxLength: 31 }), n = await dialog('ชื่อแผ่นงาน', v, [['ยกเลิก', null], ['เปลี่ยนชื่อ', () => v.value.trim(), 'primary']]); if (n) { this.tab(i); this.do('rename', n); } }
  tab(i) {
    if (i < 0 || i >= this.info.sheets.length || i === this.s || this.info.sheets[i].hidden) return;
    if (this.ed && !this.pointing() && !this.commit()) return;
    this.pos.set(this.info.sheets[this.s].id, [this.a, this.z, this.stage.scrollLeft, this.stage.scrollTop]); this.s = i; this.switched(); this.focus();
  }
  /** Show the sheet this.s now names. */
  switched() {
    this.cache = null; this.v = null; this.hits = []; this.obj = null; this.walk = null; this.untip(); this.load();
    const p = this.pos.get(this.info.sheets[this.s].id) || [[1, 1], [1, 1], 0, 0]; this.nr = 200; this.nc = 40; this.a = p[0]; this.z = p[1]; this.need(...this.a.map((v, k) => Math.min(v, k ? 400 : 5000))); this.sizes(); this.stage.scrollTo(p[2], p[3]);
    this.draw(); this.bar(); this.drawTabs(); this.status();
  }
  openFind(all) {
    if (!this.commit()) return; let v = [], last = {};
    const go = i => { const [s, r, c] = v[i]; if (s !== this.s) { this.tab(s); this.hits = v; } this.go(r, c); }, swap = (q, to, o) => { try { const n = J(this.b.op('replace', this.s, [1, 1, 1, 1], JSON.stringify({ q, to, ...o, r: null }))); this.refresh(); return n; } catch (e) { toast(errText(e), true); return 0; } };
    findBar(this.host, { opts: [['case', 'ตรงตัวพิมพ์'], ['whole', 'ทั้งช่อง'], ['formulas', 'ในสูตร'], ['all', 'ทุกแผ่นงาน']], find: (q, o = {}) => { last = { q, o }; v = this.hits = J(this.b.find(this.s, JSON.stringify({ q, ...o }))); this.draw(); return v.length; }, go, clear: () => { this.hits = []; this.draw(); }, done: () => this.focus(), replace: (i, w) => swap(last.q, w, { ...last.o, at: v[i] }), replaceAll: (q, w) => swap(q, w, last.o) }, all);
  }
  status() {
    if (this.app.cur !== this) return;
    clearTimeout(this.stT); this.stT = setTimeout(() => {
      if (this.app.cur !== this) return;
      const s = J(this.b.stats(this.s, this.range)), f = n => n.toLocaleString('th-TH-u-nu-latn', { maximumFractionDigits: 2 });
      this.app.status(s.nums > 1 ? [`เฉลี่ย ${f(s.avg)}`, `นับ ${f(s.count)}`, `ต่ำสุด ${f(s.min)}`, `สูงสุด ${f(s.max)}`, `ผลรวม ${f(s.sum)}`] : [s.count > 1 ? `นับ ${s.count}` : this.info.sheets[this.s].name], this);
    }, 60);
  }
  setZoom(z) { const was = this.zoom, st = this.stage, x = st.scrollLeft, y = st.scrollTop; this.zoom = clamp(z, .4, 3); localStorage.zoomSheet = this.zoom; this.sizes(); st.scrollTo(x * this.zoom / was, y * this.zoom / was); this.draw(); this.status(); }
  fit() { this.setZoom(1); }

  // ---- app hooks ----
  show() { this.theme(); this.load(); this.need(...this.a.map(v => Math.min(v, 5000))); this.sizes(); this.draw(); this.bar(); this.drawTabs(); this.status(); this.focus(); this.ready(); }
  hide() { if (!this.commit()) this.commit(true); this.untip(); this.msg?.remove(); this.msg = null; }
  resized() { this.theme(); this.fit(); this.draw(); }
  focus() { this.cell.focus({ preventScroll: true }); }
  bytes() { return this.b.save(); }
  saved() { this.top.querySelector('.note')?.remove(); }
  pdf(t, all) {
    const d = new Date(), p = n => String(n).padStart(2, '0'), l = all ? this.info.sheets.flatMap((x, i) => x.hidden ? [] : [i]) : [this.s];
    return this.b.pdf(new Uint32Array(l), t, `${p(d.getDate())}/${p(d.getMonth() + 1)}/${d.getFullYear() + 543} ${p(d.getHours())}:${p(d.getMinutes())}`);
  }
  close() { clearTimeout(this.stT); cancelAnimationFrame(this.raf); this.untip(); this.sug?.remove(); this.sig?.remove(); this.b.free(); }
  exports() { const p = a => () => this.app.saveCopy(this, 'pdf', () => this.pdf(this.name, a)); return [{ label: 'PDF แผ่นงานนี้', sub: 'ตามที่ตั้งไว้ในเค้าโครงหน้ากระดาษ', fn: p(false) }, { label: 'PDF ทั้งไฟล์', sub: 'ทุกแผ่นงานที่ไม่ได้ซ่อน', fn: p(true) }, { label: 'CSV', sub: 'เปิดใน Excel แล้วภาษาไทยไม่เพี้ยน', fn: () => this.app.saveCopy(this, 'csv', () => new TextEncoder().encode(this.b.csv(this.s))) }]; }
  commands() {
    const c = (label, fn, key) => ({ label, fn, key }), it = v => v.filter(i => i !== '-' && !i.off).map(i => c(i.label, i.fn, i.key));
    return [c('ตัวหนา', () => this.flip('b'), 'Ctrl+B'), c('รวมช่องที่เลือก', () => this.sum(), 'Alt+='), c('ผสานช่อง', () => this.doMerge()), c('จัดรูปแบบช่อง', () => this.cellBox(), 'Ctrl+1'), c('แทรกฟังก์ชัน', () => this.fnBox(), 'Shift+F3'), c('ตัวจัดการชื่อ', () => this.namesBox()), c('ตัวกรอง', () => this.toggleFilter(), 'Ctrl+Shift+L'), c('เรียงหลายชั้น', () => this.sortBox()), c('ตารางสรุป', () => this.pivotBox()), c('จัดรูปแบบเป็นตาราง', () => this.addTable('TableStyleMedium2'), 'Ctrl+T'), c('กฎการจัดรูปแบบตามเงื่อนไข', () => this.condList()), c('ตรวจข้อมูลที่กรอก', () => this.validBox()), c('แยกคอลัมน์', () => this.splitBox()), c('ลบค่าซ้ำ', () => this.dedupBox()), c('ผลรวมย่อย', () => this.subtotalBox()), c('หาค่าเป้าหมาย', () => this.goalBox()), c('หาจุดผิดในสูตร', () => this.errorsBox()), c('ป้องกันแผ่นงาน', () => this.protectBox()), c('โน้ต', () => this.noteBox(), 'Shift+F2'), c('ลิงก์', () => this.linkBox()), c('แทรกรูปภาพ', () => this.pickImage()), c('หัวกระดาษและท้ายกระดาษ', () => this.headFoot()), c('ดูตัวอย่างก่อนพิมพ์', () => this.preview()), c('จำนวนเงินเป็นตัวหนังสือ', () => this.baht()), c('แก้ข้อความที่ลืมเปลี่ยนภาษา', () => this.fixText('layout')),
      ...CHARTS.flatMap(g => g[1]).map(([k, g, l, o]) => c('กราฟ: ' + l, () => this.addChart(k, g, o))), ...it(this.findItems()), ...FORMATS.filter(f => f !== '-').map(f => c('รูปแบบ: ' + f[0], () => this.st('num_fmt', f[1]))), ...it(this.sortItems()).slice(0, 2), ...it(this.rowItems()), ...it(this.freezeItems())];
  }
}
Object.assign(SheetEd.prototype, Over, SheetMenus);

const seg = new Intl.Segmenter('th', { granularity: 'word' });
function wrap(c, t, w) {
  const out = []; let l = '';
  for (const { segment: s } of seg.segment(t)) { if (l && c.measureText(l + s).width > w) { out.push(l.trimEnd()); l = s.trimStart(); } else l += s; }
  out.push(l); return out;
}
