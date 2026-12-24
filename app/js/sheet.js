// Spreadsheet editor: a canvas grid over the Rust workbook.
import { K, J, fontFor, errText } from './core.js';
import { h, tb, gap, icon, menu, closePop, colors, PALETTE, toast, dialog, field, input, select, clamp } from './ui.js';
import { findBar } from './find.js';
import { THAI_MONTHS } from './docdata.js';

const MAXR = 1048576, MAXC = 16384, HH = 24;
export const colName = c => { let s = ''; for (; c > 0; c = (c - 1) / 26 | 0) s = String.fromCharCode(65 + (c - 1) % 26) + s; return s; };
const ref = (r, c) => colName(c) + r;
const TH = '[$-107041E]';
const FORMATS = [['ทั่วไป', 'general', '1234.5'], ['ตัวเลข', '#,##0.00', '1,234.50'], ['จำนวนเต็ม', '#,##0', '1,235'], ['เงินบาท', '"฿"#,##0.00', '฿1,234.50'], ['เปอร์เซ็นต์', '0.00%', '12.50%'], ['ข้อความ', '@', '0812345678'], '-',
  ['วันที่ไทย', TH + 'd mmm yyyy', '24 ธ.ค. 2569'], ['วันที่ไทยเต็ม', TH + 'd mmmm yyyy', '24 ธันวาคม 2569'], ['วันที่ไทย เลขไทย', '[$-D07041E]d mmmm yyyy', '๒๔ ธันวาคม ๒๕๖๙'], ['วันที่สั้น พ.ศ.', TH + 'dd/mm/yyyy', '24/12/2569'], ['วันที่ ค.ศ.', 'dd/mm/yyyy', '24/12/2026'], ['เวลา', 'hh:mm', '09:30']];
const FUNCS = { SUM: 'ผลรวม', AVERAGE: 'ค่าเฉลี่ย', COUNT: 'นับช่องที่เป็นตัวเลข', COUNTA: 'นับช่องที่ไม่ว่าง', COUNTIF: 'นับตามเงื่อนไข', COUNTIFS: 'นับตามหลายเงื่อนไข', SUMIF: 'รวมตามเงื่อนไข', SUMIFS: 'รวมตามหลายเงื่อนไข', AVERAGEIF: 'เฉลี่ยตามเงื่อนไข', MAX: 'ค่ามากสุด', MIN: 'ค่าน้อยสุด', ROUND: 'ปัดเศษ', ROUNDUP: 'ปัดขึ้น', ROUNDDOWN: 'ปัดลง', IF: 'ถ้า…แล้ว…ไม่งั้น…', IFS: 'หลายเงื่อนไข', IFERROR: 'ค่าแทนเมื่อผิดพลาด', AND: 'จริงทุกข้อ', OR: 'จริงข้อใดข้อหนึ่ง', VLOOKUP: 'ค้นในคอลัมน์แรกแล้วคืนค่า', XLOOKUP: 'ค้นหาแล้วคืนค่า', INDEX: 'ค่าตามตำแหน่ง', MATCH: 'หาตำแหน่ง', TODAY: 'วันนี้', NOW: 'วันและเวลาตอนนี้', DATE: 'สร้างวันที่', YEAR: 'ปี (ค.ศ.)', MONTH: 'เดือน', DAY: 'วันที่', TEXT: 'แปลงเป็นข้อความตามรูปแบบ', CONCATENATE: 'ต่อข้อความ', LEFT: 'ตัดจากซ้าย', RIGHT: 'ตัดจากขวา', MID: 'ตัดจากกลาง', LEN: 'ความยาวข้อความ', TRIM: 'ตัดช่องว่างเกิน', PMT: 'ค่างวดผ่อนชำระ', BAHTTEXT: 'จำนวนเงินเป็นตัวหนังสือไทย' };

export class SheetEd {
  constructor(app, b) {
    this.app = app; this.kind = 'sheet'; this.ext = 'xlsx'; this.b = b; this.zoom = +localStorage.zoomSheet || 1;
    this.s = 0; this.a = [1, 1]; this.z = [1, 1]; this.ed = null; this.pos = new Map(); this.nr = 200; this.nc = 40; this.hits = [];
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
    this.top = h('div', {}, this.info.lost.length > 0 && h('div.note', { role: 'note', style: 'margin-bottom:8px' }, `ไฟล์นี้มี${this.info.lost.join(' ')} ที่โปรแกรมนี้ยังเก็บไว้ไม่ได้ เมื่อบันทึกจะให้บันทึกเป็นสำเนา ไฟล์เดิมไม่เปลี่ยน`), h('div.fx', {}, this.ref, this.fx));
    this.el = h('div.ed.xl', { style: 'grid-template-columns:1fr' }, h('div.mid', {}, this.top, this.host, this.shs));
    this.events();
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
    this.HW = Math.max(40, 14 + 8 * String(this.nr).length);
    this.inner.style.width = this.HW + this.ox[this.nc + 1] + 'px'; this.inner.style.height = HH + this.oy[this.nr + 1] + 'px';
  }
  need(r, c) {
    const d = this.info.sheets[this.s].dim, nr = Math.min(MAXR, Math.max(this.nr, r + 60, d[2] + 60)), nc = Math.min(MAXC, Math.max(this.nc, c + 12, d[3] + 8));
    if (nr !== this.nr || nc !== this.nc) { this.nr = nr; this.nc = nc; this.sizes(); }
  }
  x(c) { return this.HW + this.ox[c] - (c > this.fc ? this.stage.scrollLeft : 0); }
  y(r) { return HH + this.oy[r] - (r > this.fr ? this.stage.scrollTop : 0); }
  idx(o, n, v) { let a = 1, b = n; while (a < b) { const m = (a + b + 1) >> 1; if (o[m] <= v) a = m; else b = m - 1; } return a; }
  at(e) {
    const r = this.stage.getBoundingClientRect(), x = e.clientX - r.left, y = e.clientY - r.top;
    const fx = this.HW + this.ox[this.fc + 1], fy = HH + this.oy[this.fr + 1];
    return { x, y, c: this.idx(this.ox, this.nc, x - this.HW + (x >= fx ? this.stage.scrollLeft : 0)), r: this.idx(this.oy, this.nr, y - HH + (y >= fy ? this.stage.scrollTop : 0)), col: y < HH, row: x < this.HW };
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
    const { fr, fc, HW, ox, oy } = this;
    const c0 = Math.max(fc + 1, this.idx(ox, this.nc, st.scrollLeft + ox[fc + 1])), r0 = Math.max(fr + 1, this.idx(oy, this.nr, st.scrollTop + oy[fr + 1]));
    const c1 = this.idx(ox, this.nc, st.scrollLeft + W - HW), r1 = this.idx(oy, this.nr, st.scrollTop + H - HH);
    this.vis = [r0, c0, r1, c1];
    c.fillStyle = '#fff'; c.fillRect(0, 0, W, H);
    const fx = HW + ox[fc + 1], fy = HH + oy[fr + 1];
    const parts = [[r0, c0, r1, c1, fx, fy, W, H], fr && [1, c0, fr, c1, fx, HH, W, fy], fc && [r0, 1, r1, fc, HW, fy, fx, H], fr && fc && [1, 1, fr, fc, HW, HH, fx, fy]].filter(Boolean);
    for (const p of parts) this.quad(p);
    if (fr || fc) { c.strokeStyle = '#8a92a3'; c.lineWidth = 1; c.beginPath(); if (fc) { c.moveTo(fx - .5, HH); c.lineTo(fx - .5, H); } if (fr) { c.moveTo(HW, fy - .5); c.lineTo(W, fy - .5); } c.stroke(); }
    // headers
    const R = this.range, C = this.col;
    c.font = '12px "Segoe UI", sans-serif'; c.textAlign = 'center'; c.textBaseline = 'middle';
    c.fillStyle = C.head; c.fillRect(0, 0, W, HH); c.fillRect(0, 0, HW, H);
    const head = (i, col) => {
      const on = col ? i >= R[1] && i <= R[3] : i >= R[0] && i <= R[2], a = col ? this.x(i) : this.y(i), w = col ? ox[i + 1] - ox[i] : oy[i + 1] - oy[i];
      if (!w) return;
      const q = col ? [a, 0, w, HH] : [0, a, HW, w];
      if (on) { c.fillStyle = C.on; c.fillRect(...q); }
      c.strokeStyle = C.line; c.lineWidth = 1; c.beginPath();
      if (col) { c.moveTo(a + w - .5, 0); c.lineTo(a + w - .5, HH); } else { c.moveTo(0, a + w - .5); c.lineTo(HW, a + w - .5); } c.stroke();
      c.fillStyle = on ? C.onInk : C.ink; if (w > 9) c.fillText(col ? colName(i) : i, col ? a + w / 2 : HW / 2, col ? HH / 2 + .5 : a + w / 2 + .5);
    };
    const clip = (x, y, w, ht, f) => { c.save(); c.beginPath(); c.rect(x, y, w, ht); c.clip(); f(); c.restore(); };
    clip(fx, 0, W, HH, () => { for (let i = c0; i <= c1; i++) head(i, true); }); clip(HW, 0, fx - HW, HH, () => { for (let i = 1; i <= fc; i++) head(i, true); });
    clip(0, fy, HW, H, () => { for (let i = r0; i <= r1; i++) head(i, false); }); clip(0, HH, HW, fy - HH, () => { for (let i = 1; i <= fr; i++) head(i, false); });
    c.fillStyle = C.head; c.fillRect(0, 0, HW, HH);
    c.strokeStyle = C.line; c.beginPath(); c.moveTo(HW - .5, 0); c.lineTo(HW - .5, H); c.moveTo(0, HH - .5); c.lineTo(W, HH - .5); c.stroke();
    this.place();
  }
  view(r0, c0, r1, c1) {
    const key = [r0, c0, r1, c1].join();
    const m = this.cache ||= new Map();
    if (!m.has(key)) { if (m.size > 12) m.clear(); m.set(key, J(this.b.view(this.s, [r0, c0, r1, c1]))); }
    return m.get(key);
  }
  quad([r0, c0, r1, c1, X0, Y0, X1, Y1]) {
    const c = this.ctx, a0 = c0 > this.fc + 1 ? Math.max(this.fc + 1, c0 - 4) : c0, v = this.v = this.view(r0, a0, r1, c1), nc = c1 - a0 + 1, { ox, oy } = this, z = this.zoom;
    const cell = (r, k) => v.cells[(r - r0) * nc + k - a0];
    c.save(); c.beginPath(); c.rect(X0, Y0, X1 - X0, Y1 - Y0); c.clip();
    const merged = new Map();
    v.merges.forEach(m => { if (m[0] <= r1 && m[2] >= r0 && m[1] <= c1 && m[3] >= a0) for (let r = Math.max(m[0], r0); r <= Math.min(m[2], r1); r++) for (let k = Math.max(m[1], a0); k <= Math.min(m[3], c1); k++) merged.set(r * 20000 + k, m); });
    // fills
    for (let r = r0; r <= r1; r++) for (let k = a0; k <= c1; k++) { const s = v.styles[cell(r, k)[1]]; if (s.fill) { c.fillStyle = s.fill; c.fillRect(this.x(k), this.y(r), ox[k + 1] - ox[k], oy[r + 1] - oy[r]); } }
    if (this.info.sheets[this.s].grid) {
      c.strokeStyle = '#dfe3ea'; c.lineWidth = 1; c.beginPath();
      for (let r = r0; r <= r1; r++) { const y = this.y(r) + oy[r + 1] - oy[r] - .5; for (let k = a0; k <= c1; k++) { const s = v.styles[cell(r, k)[1]]; if (s.fill) continue; const x = this.x(k), w = ox[k + 1] - ox[k]; c.moveTo(x, y); c.lineTo(x + w, y); c.moveTo(x + w - .5, y); c.lineTo(x + w - .5, y - (oy[r + 1] - oy[r])); } }
      c.stroke();
    }
    const seen = new Set();
    const text = (t, s, num, x, y, w, ht, r, k) => {
      const px = s.sz * 96 / 72 * z; c.font = fontFor(s.font, px, s.b, s.i); c.fillStyle = s.color || '#111'; c.textBaseline = 'alphabetic';
      const al = s.h || (num ? 'right' : 'left'), pad = 4 * z, lh = px * 1.35;
      let lines = t.split('\n');
      if (s.wrap) lines = lines.flatMap(l => wrap(c, l, w - pad * 2));
      else if (lines.length > 1) lines = [lines.join(' ')];
      const tw = s.wrap ? 0 : c.measureText(lines[0]).width;
      if (num && tw > w - 2) { lines = ['#'.repeat(Math.max(1, Math.floor((w - pad) / c.measureText('#').width)))]; }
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
    for (let r = r0; r <= r1; r++) for (let k = a0; k <= c1; k++) {
      const m = merged.get(r * 20000 + k);
      let [t, si, num] = cell(r, k), s = v.styles[si], x = this.x(k), y = this.y(r), w = ox[k + 1] - ox[k], ht = oy[r + 1] - oy[r];
      if (m) {
        const id = m.join(); if (seen.has(id)) continue; seen.add(id);
        if (m[0] < r0 || m[1] < a0) { const q = this.view(m[0], m[1], m[0], m[1]); [t, si, num] = q.cells[0]; s = q.styles[si]; }
        x = this.x(m[1]); y = this.y(m[0]); w = (ox[m[3] + 1] ?? ox[this.nc + 1]) - ox[m[1]]; ht = (oy[m[2] + 1] ?? oy[this.nr + 1]) - oy[m[0]];
        c.fillStyle = s.fill || '#fff'; c.fillRect(x, y, w - 1, ht - 1);
      }
      if (t) text(t, s, num, x, y, w, ht, r, k);
    }
    for (let r = r0; r <= r1; r++) for (let k = a0; k <= c1; k++) {
      const s = v.styles[cell(r, k)[1]]; if (!(s.bt || s.bl || s.bb || s.br)) continue;
      const m = merged.get(r * 20000 + k), x = this.x(k) - .5, y = this.y(r) - .5, X = x + ox[k + 1] - ox[k], Y = y + oy[r + 1] - oy[r];
      const l = (b, ...p) => { if (!b) return; c.strokeStyle = b[1]; c.lineWidth = b[0]; c.beginPath(); c.moveTo(p[0], p[1]); c.lineTo(p[2], p[3]); c.stroke(); };
      if (!m || m[0] === r) l(s.bt, x, y, X, y); if (!m || m[2] === r) l(s.bb, x, Y, X, Y); if (!m || m[1] === k) l(s.bl, x, y, x, Y); if (!m || m[3] === k) l(s.br, X, y, X, Y);
    }
    // selection
    for (const [r, k] of this.hits) if (r >= r0 && r <= r1 && k >= a0 && k <= c1) { c.fillStyle = 'oklch(88% .16 95 / .5)'; c.fillRect(this.x(k), this.y(r), ox[k + 1] - ox[k], oy[r + 1] - oy[r]); }
    const box = R => [this.x(R[1]) - 1, this.y(R[0]) - 1, this.x(R[3]) + (ox[R[3] + 1] ?? 0) - (ox[R[3]] ?? 0), this.y(R[2]) + (oy[R[2] + 1] ?? 0) - (oy[R[2]] ?? 0)];
    const lim = R => [R[0], R[1], Math.min(R[2], this.nr), Math.min(R[3], this.nc)];
    const S = lim(this.range), [x, y, X, Y] = box(S), A = this.merge(...this.act) || [...this.act, ...this.act], [ax, ay, aX, aY] = box(lim(A));
    c.fillStyle = this.col.sel; c.save(); c.beginPath(); c.rect(x, y, X - x, Y - y); c.rect(ax, ay, aX - ax, aY - ay); c.clip('evenodd'); if (S.join() !== A.join()) c.fillRect(x, y, X - x, Y - y); c.restore();
    c.strokeStyle = this.col.acc; c.lineWidth = 2; c.strokeRect(x, y, X - x, Y - y);
    if (!this.ed) { c.fillStyle = '#fff'; c.fillRect(X - 5, Y - 5, 9, 9); c.fillStyle = this.col.acc; c.fillRect(X - 4, Y - 4, 7, 7); }
    if (this.fillTo) { const [fx, fy, fX, fY] = box(lim(this.fillTo)); c.setLineDash([4, 3]); c.lineWidth = 1.5; c.strokeRect(fx, fy, fX - fx, fY - fy); c.setLineDash([]); }
    if (this.pick) { const [fx, fy, fX, fY] = box(lim(this.pick)); c.setLineDash([5, 3]); c.lineWidth = 2; c.strokeRect(fx, fy, fX - fx, fY - fy); c.setLineDash([]); }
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
    if (t.scrollWidth > t.clientWidth) t.style.width = Math.min(t.scrollWidth + 12, this.stage.clientWidth * .7) + 'px';
    if (t.scrollHeight > t.clientHeight) t.style.height = t.scrollHeight + 4 + 'px';
  }
  refresh(o = {}) {
    this.cache = null; this.info = J(this.b.info());
    if (this.s >= this.info.sheets.length) this.s = this.info.sheets.length - 1;
    if (o.size !== false) { this.need(...this.z.map((v, i) => Math.min(v, i ? 400 : 5000))); this.sizes(); }
    if (o.change !== false) this.app.changed(this);
    this.draw(); this.bar(); this.drawTabs(); this.status();
  }
  do(name, v = null, r = this.range) {
    this.commit();
    try { const o = J(this.b.op(name, this.s, r, JSON.stringify(v))); this.refresh(); return o; } catch (e) { toast(errText(e), true); this.refresh({ change: false }); return undefined; } finally { this.focus(); }
  }
  st(k, v) { return this.do('style', [k, String(v)]); }

  // ---- selection ----
  go(r, c, ext) {
    r = clamp(r, 1, MAXR); c = clamp(c, 1, MAXC);
    this.z = [r, c]; if (!ext) this.a = [r, c]; this.walk = null;
    this.reveal(r, c); this.draw(); this.bar(); this.status();
  }
  reveal(r, c) {
    this.need(r, c);
    const s = this.stage, W = s.clientWidth, H = s.clientHeight;
    if (c > this.fc) { const x = this.HW + this.ox[c], w = this.ox[c + 1] - this.ox[c], fx = this.HW + this.ox[this.fc + 1]; if (x - s.scrollLeft < fx) s.scrollLeft = x - fx; else if (x + w - s.scrollLeft > W) s.scrollLeft = Math.min(x - fx, x + w - W + 8); }
    if (r > this.fr) { const y = HH + this.oy[r], w = this.oy[r + 1] - this.oy[r], fy = HH + this.oy[this.fr + 1]; if (y - s.scrollTop < fy) s.scrollTop = y - fy; else if (y + w - s.scrollTop > H) s.scrollTop = Math.min(y - fy, y + w - H + 8); }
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
    this.reveal(r, c); this.draw(); this.place(); this.hint();
  }
  commit(cancel) {
    const e = this.ed; if (!e) return true;
    const v = this.cell.value;
    this.ed = null; this.pick = null; this.cell.value = ''; this.sug?.remove(); this.sug = null;
    let ok = true;
    if (!cancel && v !== J(this.b.cell(e.s, e.r, e.c)).content) { try { this.b.input(e.s, e.r, e.c, v); } catch (x) { ok = false; toast('ใส่ค่านี้ไม่ได้: ' + errText(x), true); } this.refresh(); } else { this.draw(); this.bar(); }
    return ok;
  }
  hint() {
    this.sug?.remove(); this.sug = null;
    const src = document.activeElement === this.fx ? this.fx : this.cell, v = src.value, m = v.startsWith('=') && v.slice(0, src.selectionStart).match(/(?:^=|[^A-Za-z0-9."])([A-Za-z]{1,12})$/);
    if (!m) return;
    const q = m[1].toUpperCase(), list = Object.entries(FUNCS).filter(([k]) => k.startsWith(q) && k !== q).slice(0, 7);
    if (!list.length) return;
    const b = src.getBoundingClientRect();
    this.sug = h('div.pop', { style: `left:${b.left}px;top:${b.bottom + 4}px`, onpointerdown: e => e.preventDefault() }, list.map(([k, d], i) => h('button.mi' + (i ? '' : '.cur'), { type: 'button', tabIndex: -1, onclick: () => this.accept(k) }, h('span', {}, k, h('small', {}, d)))));
    this.sug.q = m[1]; document.body.append(this.sug);
  }
  accept(k) {
    const src = document.activeElement === this.fx ? this.fx : this.cell, p = src.selectionStart, n = this.sug.q.length;
    src.value = src.value.slice(0, p - n) + k + '(' + src.value.slice(p); src.setSelectionRange(p - n + k.length + 1, p - n + k.length + 1);
    this.sug.remove(); this.sug = null; this.sync(src);
  }
  sync(src) { (src === this.cell ? this.fx : this.cell).value = src.value; this.place(); }
  /** While writing a formula, clicking a cell puts its name in. */
  pointing() {
    const src = document.activeElement === this.fx ? this.fx : this.cell, v = src.value;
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
      const m = this.ref.value.trim().toUpperCase().match(/^([A-Z]{1,3})(\d+)(?::([A-Z]{1,3})(\d+))?$/), n = s => [...s].reduce((a, x) => a * 26 + x.charCodeAt(0) - 64, 0);
      if (!m) return toast('ใส่ตำแหน่งเช่น B5 หรือ A1:C10', true);
      this.commit(); this.go(+m[2], n(m[1])); if (m[3]) { this.z = [clamp(+m[4], 1, MAXR), clamp(n(m[3]), 1, MAXC)]; this.draw(); this.bar(); } this.focus();
    });
    for (const ev of ['copy', 'cut']) t.addEventListener(ev, e => { if (this.ed) return; e.preventDefault(); const s = this.copy(ev); if (s != null) e.clipboardData.setData('text/plain', s); });
    t.addEventListener('paste', e => { if (this.ed) return; e.preventDefault(); this.paste(e.clipboardData.getData('text/plain')); });
    st.addEventListener('scroll', () => {
      if (st.scrollTop + st.clientHeight > st.scrollHeight - 200 && this.nr < MAXR) { this.nr = Math.min(MAXR, this.nr + 200); this.sizes(); }
      if (st.scrollLeft + st.clientWidth > st.scrollWidth - 100 && this.nc < MAXC) { this.nc = Math.min(MAXC, this.nc + 20); this.sizes(); }
      this.draw();
    });
    st.addEventListener('wheel', e => { if (e.ctrlKey) { e.preventDefault(); this.setZoom(this.zoom * (e.deltaY < 0 ? 1.1 : 1 / 1.1)); } }, { passive: false });
    st.addEventListener('pointermove', e => { if (e.buttons || e.target === t && this.ed) return; const p = this.at(e); st.style.cursor = this.onEdge(p) ? (p.col ? 'col-resize' : 'row-resize') : this.onFill(p) ? 'crosshair' : p.col || p.row ? 'default' : ''; });
    st.addEventListener('pointerdown', e => {
      const p = this.at(e);
      if (p.x > st.clientWidth || p.y > st.clientHeight || e.target === t && this.ed) return;
      e.preventDefault();
      const src = this.pointing();
      if (src && !p.col && !p.row) { const a = [p.r, p.c]; if (e.button) return; this.putRef(src, a, a); this.drag(e, q => this.putRef(src, a, [q.r, q.c])); return; }
      if (!this.commit()) return;
      this.focus();
      const edge = this.onEdge(p);
      if (edge && !e.button) return this.resize(e, p, edge);
      if (e.button === 2) { const R = this.range; if (!(p.row || p.r >= R[0] && p.r <= R[2]) || !(p.col || p.c >= R[1] && p.c <= R[3])) this.sel(p); return; }
      if (e.button) return;
      if (this.onFill(p)) return this.fill(e);
      this.sel(p, e.shiftKey);
      const mode = p.col ? 'col' : p.row ? 'row' : '';
      this.drag(e, q => this.sel({ ...q, col: mode === 'col', row: mode === 'row' }, true));
    });
    st.addEventListener('dblclick', e => {
      if (e.target === t && this.ed) return;
      const p = this.at(e), edge = this.onEdge(p);
      if (edge) return this.autofit(edge, p.col); if (p.col || p.row) return;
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
      const r = st.getBoundingClientRect(), dx = ev.clientX > r.right - 14 ? 30 : ev.clientX < r.left + this.HW ? -30 : 0, dy = ev.clientY > r.bottom - 14 ? 24 : ev.clientY < r.top + HH ? -24 : 0;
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
  onFill(p) { const R = this.range; if (R[2] >= this.nr || R[3] >= this.nc) return false; const x = this.x(R[3]) + this.ox[R[3] + 1] - this.ox[R[3]], y = this.y(R[2]) + this.oy[R[2] + 1] - this.oy[R[2]]; return Math.abs(p.x - x) < 6 && Math.abs(p.y - y) < 6; }
  resize(e, p, i) {
    const col = p.col, o = col ? this.ox : this.oy, base = o[i + 1] - o[i], s = col ? p.x : p.y; let w = base;
    this.drag(e, q => { w = Math.max(8, base + (col ? q.x : q.y) - s); const d = w - (o[i + 1] - o[i]); for (let k = i + 1; k < o.length; k++) o[k] += d; this.draw(); }, () => {
      if (w === base) return;
      const R = this.range, many = col ? R[2] === MAXR && i >= R[1] && i <= R[3] : R[3] === MAXC && i >= R[0] && i <= R[2];
      this.do(col ? 'colw' : 'rowh', w / this.zoom, col ? [1, many ? R[1] : i, 1, many ? R[3] : i] : [many ? R[0] : i, 1, many ? R[2] : i, 1]);
    });
  }
  autofit(i, col) {
    const d = this.info.sheets[this.s].dim; let best = 0;
    const v = col ? J(this.b.view(this.s, [1, i, Math.min(d[2], 3000), i])) : J(this.b.view(this.s, [i, 1, i, Math.min(d[3], 200)]));
    v.cells.forEach(([t, s], k) => {
      if (!t) return; const y = v.styles[s], px = y.sz * 96 / 72; this.ctx.font = fontFor(y.font, px, y.b, y.i);
      if (col) { if (!this.merge(k + 1, i)) best = Math.max(best, ...t.split('\n').map(l => this.ctx.measureText(l).width + 12)); }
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
    const done = () => { e.preventDefault(); e.stopPropagation(); };
    if (this.sug && (k === 'Tab' || k === 'ArrowDown' || k === 'ArrowUp' || k === 'Escape')) {
      done(); const it = [...this.sug.children], i = it.findIndex(x => x.classList.contains('cur'));
      if (k === 'Tab') it[i].click(); else if (k === 'Escape') { this.sug.remove(); this.sug = null; } else { it[i].classList.remove('cur'); it[(i + (k === 'ArrowDown' ? 1 : -1) + it.length) % it.length].classList.add('cur'); }
      return;
    }
    const D = { ArrowUp: [-1, 0], ArrowDown: [1, 0], ArrowLeft: [0, -1], ArrowRight: [0, 1] }[k];
    if (k === 'Enter' && e.altKey && ed && src === this.cell) { done(); const p = src.selectionStart; src.setRangeText('\n', p, src.selectionEnd, 'end'); this.sync(src); return; }
    if (k === 'Enter' || k === 'Tab') { done(); if (!this.commit()) return; this.focus(); const R = this.range, many = R[0] !== R[2] || R[1] !== R[3]; if (many) this.cycle(k === 'Tab', s); else k === 'Enter' ? this.step(s ? -1 : 1, 0) : this.step(0, s ? -1 : 1); return; }
    if (k === 'Escape' && ed) { done(); this.commit(true); this.focus(); return; }
    if (ed) { if (D && ed.typed && src === this.cell && !this.cell.value.startsWith('=')) { done(); if (this.commit()) this.step(...D, s, c); } return; }
    if (D) { done(); return this.step(...D, s, c); }
    if (k === 'Home') { done(); return this.go(c ? 1 : (s ? this.z : this.a)[0], 1, s); }
    if (k === 'End' && c) { done(); const d = this.info.sheets[this.s].dim; return this.go(d[2], d[3], s); }
    if (k === 'PageDown' || k === 'PageUp') { done(); const n = Math.max(1, this.vis[2] - this.vis[0] - 1) * (k === 'PageUp' ? -1 : 1), p = s ? this.z : this.a; return c ? this.tab(this.s + Math.sign(n)) : this.go(p[0] + n, p[1], s); }
    if (k === 'F2') { done(); return this.begin('', true); }
    if (k === 'Delete') { done(); return this.do('clear', null, this.tight()); }
    if (k === 'Backspace') { done(); this.begin(''); return; }
    if (c && !e.altKey) {
      const f = { KeyZ: () => this.do(s ? 'redo' : 'undo'), KeyY: () => this.do('redo'), KeyB: () => this.flip('b'), KeyI: () => this.flip('i'), KeyU: () => this.flip('u'), KeyA: () => this.sel({ col: true, row: true }), KeyF: () => this.openFind(), KeyD: () => { const R = this.range; if (R[2] > R[0]) this.do('filldown', R[2], [R[0], R[1], R[0], R[3]]); }, Semicolon: () => { const d = new Date(); this.b.input(this.s, ...this.a, `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`); this.st('num_fmt', TH + 'd mmm yyyy'); } }[e.code];
      if (f) { done(); f(); }
    }
  }
  cycle(tab, back) {
    const R = this.tight(), [r, c] = this.act, n = R[3] - R[1] + 1, m = R[2] - R[0] + 1;
    const i = ((tab ? (r - R[0]) * n + c - R[1] : (c - R[1]) * m + r - R[0]) + (back ? -1 : 1) + n * m) % (n * m);
    this.walk = tab ? [R[0] + (i / n | 0), R[1] + i % n] : [R[0] + i % m, R[1] + (i / m | 0)];
    this.reveal(...this.walk); this.draw(); this.bar();
  }
  copy(w) { try { return J(this.b.op(w, this.s, this.tight(), 'null')); } catch (e) { toast(errText(e), true); return null; } }
  paste(t) { if (t) this.do('paste', t); }
  async clip(w) { try { if (w === 'paste') this.paste(await navigator.clipboard.readText()); else { const s = this.copy(w); if (s != null) await navigator.clipboard.writeText(s); } } catch { toast('ใช้คลิปบอร์ดจากเมนูไม่ได้ ลองกด Ctrl+C / Ctrl+V', true); } this.focus(); }
  flip(k) { const s = this.cur().style, p = { b: 'font.b', i: 'font.i', u: 'font.u', s: 'font.strike' }[k]; this.st(p, !s[k]); }
  cur() { return J(this.b.cell(this.s, ...this.act)); }

  // ---- bars ----
  buildTools(bar) {
    const b = this.b_ = {}, sw = (e, c) => { const i = h('span.swatch', { style: `background:${c}` }); e.append(i); e.sw = i; return e; };
    const al = v => b['a' + v] = tb(v, { left: 'ชิดซ้าย', center: 'กึ่งกลาง', right: 'ชิดขวา' }[v], () => this.st('alignment.horizontal', this.cur().style.h === v ? 'general' : v));
    b.size = h('button.tb.combo', { type: 'button', title: 'ขนาดตัวอักษร', 'aria-label': 'ขนาดตัวอักษร', style: 'width:60px', onpointerdown: e => e.preventDefault(), onclick: () => menu(b.size, [8, 9, 10, 11, 12, 13, 14, 16, 18, 20, 24, 28, 36, 48].map(n => ({ label: String(n), on: this.cur().style.sz === n, fn: () => this.st('font.size', n) }))) }, b.sz = h('span'), icon('car', 'i car'));
    bar.replaceChildren(b.undo = tb('undo', 'เลิกทำ', () => this.do('undo'), { key: 'Ctrl+Z' }), b.redo = tb('redo', 'ทำซ้ำ', () => this.do('redo'), { key: 'Ctrl+Y' }), gap(), b.size,
      b.b = tb('bold', 'ตัวหนา', () => this.flip('b'), { key: 'Ctrl+B' }), b.i = tb('italic', 'ตัวเอียง', () => this.flip('i'), { key: 'Ctrl+I' }), b.u = tb('under', 'ขีดเส้นใต้', () => this.flip('u'), { key: 'Ctrl+U' }), b.s = tb('strike', 'ขีดฆ่า', () => this.flip('s')),
      b.color = sw(tb('color', 'สีตัวอักษร', a => colors(a, PALETTE, c => this.st('font.color', c || '#000000'), 'สีดำ'), { menu: 1 }), '#000'), b.fill = sw(tb('fill', 'สีพื้น', a => colors(a, PALETTE, c => this.st('fill.color', c || ''), 'ไม่ลงสี'), { menu: 1 }), 'transparent'),
      tb('border', 'เส้นขอบ', a => menu(a, [['ทุกช่อง', 'All'], ['รอบนอก', 'Outer'], ['ด้านใน', 'Inner'], ['ด้านบน', 'Top'], ['ด้านล่าง', 'Bottom'], ['ด้านซ้าย', 'Left'], ['ด้านขวา', 'Right'], ['รอบนอกแบบหนา', 'Outer', 'medium'], ['ลบเส้นขอบ', 'None']].map(([l, t, w]) => ({ label: l, fn: () => this.do('border', [t, w || 'thin'], this.tight()) }))), { menu: 1 }), gap(),
      al('left'), al('center'), al('right'), tb('line', 'แนวตั้งในช่อง', a => menu(a, [['ชิดบน', 'top'], ['กึ่งกลาง', 'center'], ['ชิดล่าง', 'bottom']].map(([l, v]) => ({ label: l, on: this.cur().style.v === v, fn: () => this.st('alignment.vertical', v) }))), { menu: 1 }), b.wrap = tb('wrap', 'ตัดบรรทัดในช่อง', () => this.st('alignment.wrap_text', !this.cur().style.wrap)), b.merge = tb('center2', 'ผสานช่อง', () => this.doMerge()), gap(),
      tb('num', 'รูปแบบตัวเลขและวันที่', a => menu(a, FORMATS.map(f => f === '-' ? f : { label: f[0], key: f[2], on: this.cur().style.fmt === f[1], fn: () => this.st('num_fmt', f[1]) })), { text: 'รูปแบบ', menu: 1 }),
      tb('sum', 'รวมช่องที่เลือก', () => this.sum()), tb('sort', 'เรียงข้อมูล', a => menu(a, this.sortItems()), { menu: 1 }), tb('table', 'แถวและคอลัมน์', a => menu(a, this.rowItems()), { menu: 1 }), tb('freeze', 'ตรึงแถวและคอลัมน์', a => menu(a, this.freezeItems()), { menu: 1 }), tb('letter', 'เครื่องมือภาษาไทย', a => menu(a, this.thaiItems()), { text: 'ภาษาไทย', menu: 1 }), h('span.grow'), tb('search', 'ค้นหา', () => this.openFind(), { key: 'Ctrl+F' }));
    this.bar();
  }
  bar() {
    const b = this.b_, q = this.cur(), s = q.style, R = this.range;
    if (!this.ed) { this.fx.value = q.content; this.ref.value = this.a.join() === this.z.join() || this.merge(...this.a) ? ref(...this.a) : `${ref(R[0], R[1])}:${ref(R[2], R[3])}`; }
    if (!b?.undo?.isConnected) return;
    b.undo.disabled = !this.info.undo; b.redo.disabled = !this.info.redo; b.sz.textContent = s.sz;
    for (const k of ['b', 'i', 'u', 's']) b[k].ariaPressed = String(!!s[k]);
    for (const k of ['left', 'center', 'right']) b['a' + k].ariaPressed = String(s.h === k);
    b.wrap.ariaPressed = String(!!s.wrap); b.merge.ariaPressed = String(!!this.merge(...this.a)); b.color.sw.style.background = s.color || '#000'; b.fill.sw.style.background = s.fill || 'transparent';
  }
  doMerge() { const m = this.merge(...this.a); if (m) return this.do('unmerge', null, m); const R = this.tight(); if (R[0] === R[2] && R[1] === R[3]) return toast('เลือกมากกว่าหนึ่งช่องก่อน'); this.do('merge', null, R); this.st('alignment.horizontal', 'center'); }
  sum() { const p = this.do('sum', null, this.tight()); if (p) this.go(...p); }
  sortItems() {
    const d = this.info.sheets[this.s].dim, f = desc => () => {
      let R = this.tight(); const by = this.a[1];
      // One cell chosen: sort the whole table and leave its first row, the headings, in place.
      if (R[0] === R[2]) R = [d[0] + 1, d[1], d[2], d[3]];
      if (R[2] > R[0] && this.do('sort', [by, desc], R) !== undefined) toast(`เรียงตามคอลัมน์ ${colName(by)} แล้ว`);
    };
    return [{ label: 'น้อยไปมาก ก → ฮ', sub: `ตามคอลัมน์ ${colName(this.a[1])}`, fn: f(false) }, { label: 'มากไปน้อย ฮ → ก', sub: `ตามคอลัมน์ ${colName(this.a[1])}`, fn: f(true) }];
  }
  rowItems() {
    const R = this.tight(), nr = R[2] - R[0] + 1, nc = R[3] - R[1] + 1;
    return [{ label: `แทรก ${nr} แถวด้านบน`, fn: () => this.do('insrow', null, R) }, { label: `แทรก ${nc} คอลัมน์ทางซ้าย`, fn: () => this.do('inscol', null, R) }, '-', { label: `ลบ ${nr} แถว`, fn: () => this.do('delrow', null, R) }, { label: `ลบ ${nc} คอลัมน์`, fn: () => this.do('delcol', null, R) }, '-', { label: 'ปรับความกว้างให้พอดี', fn: () => { for (let c = R[1]; c <= Math.min(R[3], R[1] + 60); c++) this.autofit(c, true); } }, { label: 'ปรับความสูงให้พอดี', fn: () => { for (let r = R[0]; r <= Math.min(R[2], R[0] + 200); r++) this.autofit(r, false); } }];
  }
  freezeItems() { const f = this.info.sheets[this.s], g = f.grid; return [{ label: 'ตรึงแถวบนสุด', fn: () => this.do('freeze', null, [2, 1, 2, 1]) }, { label: 'ตรึงคอลัมน์แรก', fn: () => this.do('freeze', null, [1, 2, 1, 2]) }, { label: `ตรึงเหนือและซ้ายของ ${ref(...this.a)}`, off: this.a.join() === '1,1', fn: () => this.do('freeze', null, [...this.a, ...this.a]) }, { label: 'เลิกตรึง', off: !f.frozen[0] && !f.frozen[1], fn: () => this.do('unfreeze') }, '-', { label: 'แสดงเส้นตาราง', on: g, fn: () => this.do('grid', !g) }]; }
  thaiItems() {
    const each = w => () => {
      const R = this.tight(), v = J(this.b.view(this.s, R)); let n = 0;
      if (v.cells.length > 200000) return toast('ช่วงใหญ่เกินไป เลือกให้เล็กลง', true);
      v.cells.forEach(([t], i) => { if (!t) return; const r = R[0] + (i / (R[3] - R[1] + 1) | 0), c = R[1] + i % (R[3] - R[1] + 1), q = J(this.b.cell(this.s, r, c)).content; if (q.startsWith('=')) return; const o = K.thai_tool(w, q); if (o !== q) { this.b.input(this.s, r, c, o); n++; } });
      if (n) this.refresh(); toast(n ? `แก้แล้ว ${n} ช่อง` : 'ไม่มีอะไรต้องแก้'); this.focus();
    };
    const d = new Date();
    return [{ label: 'จำนวนเงินเป็นตัวหนังสือ', sub: 'ใส่สูตร BAHTTEXT ในช่องขวามือ', fn: () => { const [r, c] = this.a; this.b.input(this.s, r, c + 1, `=BAHTTEXT(${ref(r, c)})`); this.refresh(); this.go(r, c + 1); this.focus(); } }, { label: 'แสดงวันที่เป็น พ.ศ.', sub: `${d.getDate()} ${THAI_MONTHS[d.getMonth()]} ${d.getFullYear() + 543}`, fn: () => this.st('num_fmt', TH + 'd mmmm yyyy') }, '-',
      { label: 'แก้ข้อความที่ลืมเปลี่ยนภาษา', sub: 'l;ylfu → สวัสดี', fn: each('layout') }, { label: 'แปลงเลขไทยเป็นตัวเลขที่คำนวณได้', sub: '๑๒๓ → 123', fn: each('arabicdigits') }, { label: 'ซ่อมสระและวรรณยุกต์', fn: each('normalize') }];
  }
  context(e) {
    const p = this.at(e), a = { x: e.clientX, y: e.clientY };
    menu(a, [{ label: 'ตัด', key: 'Ctrl+X', fn: () => this.clip('cut') }, { label: 'คัดลอก', key: 'Ctrl+C', fn: () => this.clip('copy') }, { label: 'วาง', key: 'Ctrl+V', fn: () => this.clip('paste') }, '-', ...this.rowItems().filter((i, n) => p.col ? [1, 4, 6].includes(n) : p.row ? [0, 3, 7].includes(n) : n < 5), '-', { label: 'ลบเนื้อหา', key: 'Delete', fn: () => this.do('clear', null, this.tight()) }, { label: 'ล้างรูปแบบ', ic: 'eraser', fn: () => this.do('clearfmt', null, this.tight()) }]);
  }
  drawTabs() {
    this.shs.replaceChildren(...this.info.sheets.map((s, i) => s.hidden ? null : h('button.sh', { type: 'button', role: 'tab', 'aria-selected': String(i === this.s), onclick: () => this.tab(i), ondblclick: () => this.rename(i), oncontextmenu: e => { e.preventDefault(); this.tab(i); menu({ x: e.clientX, y: e.clientY }, this.tabItems(i)); } }, s.name)).filter(Boolean), h('button.ib', { type: 'button', style: 'width:28px;height:28px', 'aria-label': 'เพิ่มแผ่นงาน', title: 'เพิ่มแผ่นงาน', onclick: () => { this.do('addsheet'); this.tab(this.info.sheets.length - 1); } }, icon('plus')));
  }
  tabItems(i) { return [{ label: 'เปลี่ยนชื่อ', fn: () => this.rename(i) }, { label: 'ทำสำเนา', fn: () => this.do('dupsheet') }, '-', { label: 'ลบแผ่นงาน', ic: 'trash', off: this.info.sheets.length < 2, fn: () => this.do('delsheet') }]; }
  async rename(i) { const v = input(this.info.sheets[i].name, { maxLength: 31 }), n = await dialog('ชื่อแผ่นงาน', v, [['ยกเลิก', null], ['เปลี่ยนชื่อ', () => v.value.trim(), 'primary']]); if (n) { this.tab(i); this.do('rename', n); } }
  tab(i) {
    if (i < 0 || i >= this.info.sheets.length || i === this.s || this.info.sheets[i].hidden) return;
    if (this.ed && !this.pointing()) this.commit();
    this.pos.set(this.s, [this.a, this.z, this.stage.scrollLeft, this.stage.scrollTop]); this.s = i; this.cache = null; this.v = null; this.hits = [];
    this.walk = null; const p = this.pos.get(i) || [[1, 1], [1, 1], 0, 0]; this.nr = 200; this.nc = 40; this.a = p[0]; this.z = p[1]; this.need(...this.a); this.sizes(); this.stage.scrollTo(p[2], p[3]);
    this.draw(); this.bar(); this.drawTabs(); this.status(); this.focus();
  }
  openFind() {
    this.commit(); let v = [];
    findBar(this.host, { find: q => { v = this.hits = J(this.b.find(this.s, q)); this.draw(); return v.length; }, go: i => this.go(...v[i]), clear: () => { this.hits = []; this.draw(); }, done: () => this.focus() });
  }
  status() {
    if (this.app.cur !== this) return;
    clearTimeout(this.stT); this.stT = setTimeout(() => {
      if (this.app.cur !== this) return;
      const s = J(this.b.stats(this.s, this.range)), f = n => n.toLocaleString('th-TH-u-nu-latn', { maximumFractionDigits: 2 });
      this.app.status(s.nums > 1 ? [`ผลรวม ${f(s.sum)}`, `เฉลี่ย ${f(s.avg)}`, `นับ ${s.count}`] : [s.count > 1 ? `นับ ${s.count}` : this.info.sheets[this.s].name], this);
    }, 60);
  }
  setZoom(z) { this.zoom = clamp(z, .4, 3); localStorage.zoomSheet = this.zoom; this.sizes(); this.draw(); this.status(); }
  fit() { this.setZoom(1); }

  // ---- app hooks ----
  show() { this.theme(); this.need(...this.a.map(v => Math.min(v, 5000))); this.sizes(); this.draw(); this.bar(); this.drawTabs(); this.status(); this.focus(); }
  hide() { this.commit(); }
  resized() { this.theme(); this.draw(); }
  focus() { this.cell.focus({ preventScroll: true }); }
  bytes() { return this.b.save(); }
  saved() { this.top.querySelector('.note')?.remove(); }
  pdf(t, land) { return this.b.pdf(this.s, !!land, t); }
  close() { clearTimeout(this.stT); cancelAnimationFrame(this.raf); this.sug?.remove(); this.b.free(); }
  exports() { const p = l => () => this.app.saveCopy(this, 'pdf', () => this.pdf(this.name, l)); return [{ label: 'PDF แนวตั้ง', sub: 'เฉพาะแผ่นงานนี้', fn: p(false) }, { label: 'PDF แนวนอน', sub: 'เฉพาะแผ่นงานนี้', fn: p(true) }, { label: 'CSV', sub: 'เปิดใน Excel แล้วภาษาไทยไม่เพี้ยน', fn: () => this.app.saveCopy(this, 'csv', () => new TextEncoder().encode(this.b.csv(this.s))) }]; }
  commands() {
    const c = (label, fn, key) => ({ label, fn, key }), it = v => v.filter(i => i !== '-' && !i.off).map(i => c(i.label, i.fn, i.key));
    return [c('ตัวหนา', () => this.flip('b'), 'Ctrl+B'), c('รวมช่องที่เลือก', () => this.sum()), c('ผสานช่อง', () => this.doMerge()), c('ตัดบรรทัดในช่อง', () => this.st('alignment.wrap_text', !this.cur().style.wrap)), c('ค้นหา', () => this.openFind(), 'Ctrl+F'), ...FORMATS.filter(f => f !== '-').map(f => c('รูปแบบ: ' + f[0], () => this.st('num_fmt', f[1]))), ...it(this.sortItems()), ...it(this.rowItems()), ...it(this.freezeItems()), ...it(this.thaiItems())];
  }
}

const seg = new Intl.Segmenter('th', { granularity: 'word' });
function wrap(c, t, w) {
  const out = []; let l = '';
  for (const { segment: s } of seg.segment(t)) { if (l && c.measureText(l + s).width > w) { out.push(l.trimEnd()); l = s.trimStart(); } else l += s; }
  out.push(l); return out;
}
