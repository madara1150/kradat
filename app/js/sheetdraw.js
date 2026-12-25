// What lies on and around the cells: icons and bars, charts, pictures, notes, filter buttons, groups, arrows. Mixed into SheetEd.
import { J, draw, fontFor, errText } from './core.js';
import { h, icon, menu, pop, closePop, input, toast, clamp } from './ui.js';
import { cmd, keys } from './mac.js';

export const REFS = ['#257DE0', '#C2410C', '#008A17', '#6A4CE2', '#B4246B', '#0E7C86'];
const STEP = 14;
const inside = (R, r, c) => r >= R[0] && r <= R[2] && c >= R[1] && c <= R[3];
const tint = (hex, a) => { const n = parseInt(hex.slice(1), 16); return `rgba(${n >> 16},${n >> 8 & 255},${n & 255},${a})`; };

export const Over = {
  /** Read what the sheet holds besides its cells. */
  load() {
    this.ex = J(this.b.extra(this.s)); this.charts = new Map();
    const runs = o => {
      const out = [], ks = Object.keys(o).map(Number).sort((a, b) => a - b), max = Math.max(0, ...Object.values(o));
      for (let L = 1; L <= max; L++) for (let i = 0; i < ks.length; i++) if (o[ks[i]] >= L) { const a = ks[i]; while (ks[i + 1] === ks[i] + 1 && o[ks[i + 1]] >= L) i++; out.push([L, a, ks[i]]); }
      return { max, out };
    };
    this.groups = { rows: runs(this.ex.rows), cols: runs(this.ex.cols) };
    this.links = new Map((this.ex.links || []).map(l => [l.row * 20000 + l.column, l]));
    this.notes = new Map(this.ex.notes.map(n => [n[0] * 20000 + n[1], n]));
    this.filts = [this.ex.filter && [-1, this.ex.filter], ...this.ex.tables.map((t, i) => t.filter && [i, t.filter])].filter(Boolean);
    if (this.obj && !this.objs().some(o => o.id === this.obj)) this.obj = null;
  },
  /** From the bottom up: what was added last lies on top. */
  objs() { return [...this.ex.pics, ...this.ex.charts].sort((a, b) => a.id - b.id); },
  chosen() { return this.obj ? this.ex.charts.find(o => o.id === this.obj) || this.ex.pics.find(o => o.id === this.obj) : null; },
  isChart(o) { return !!o?.ser; },
  tableAt(r = this.act[0], c = this.act[1]) { const i = this.ex.tables.findIndex(t => inside(t.r, r, c)); return i < 0 ? null : { i, ...this.ex.tables[i] }; },
  ruleAt(r, c) { return this.ex.dv.find(d => d.r.some(q => inside(q, r, c))); },

  // ---- in a cell ----
  /** Bar and icons of a cell; gives the room they take on the left. */
  mark(m, x, y, w, ht) {
    const c = this.ctx, z = this.zoom;
    if (m.bar) {
      const [v, a, pos, neg, grad] = m.bar, full = w - 4 * z, p = v >= 0 ? a : a + v, q = Math.abs(v), col = v >= 0 ? pos : neg, X = x + 2 * z + full * clamp(p, 0, 1), W = full * clamp(q, 0, 1);
      if (W > 0) { if (grad) { const g = c.createLinearGradient(X, 0, X + W, 0); g.addColorStop(v >= 0 ? 0 : 1, tint(col, .8)); g.addColorStop(v >= 0 ? 1 : 0, tint(col, .15)); c.fillStyle = g; } else c.fillStyle = col; c.fillRect(X, y + 2 * z, W, ht - 4 * z - 1); }
      if (a > 0 && a < 1) { c.strokeStyle = '#8a92a3'; c.setLineDash([2, 2]); c.lineWidth = 1; c.beginPath(); c.moveTo(x + 2 * z + full * a, y + 1); c.lineTo(x + 2 * z + full * a, y + ht - 2); c.stroke(); c.setLineDash([]); }
    }
    if (!m.ic) return 0;
    c.save(); c.beginPath(); c.rect(x, y, w - 1, ht - 1); c.clip(); c.translate(x + 3 * z, y + ht - 17 * z); draw(c, m.ic, z); c.restore();
    return ((m.icn || 1) * 15 + 3) * z;
  },
  corner(m, x, y, w) {
    if (!m.note) return;
    const c = this.ctx, q = 7 * Math.min(1.4, Math.max(.8, this.zoom)); c.fillStyle = '#d11f1f'; c.beginPath(); c.moveTo(x + w - 1 - q, y); c.lineTo(x + w - 1, y); c.lineTo(x + w - 1, y + q); c.fill();
  },

  // ---- objects ----
  box(o) {
    if (this.live?.id === o.id) return this.live.b;
    const z = this.zoom, [r, c, dy, dx] = o.at; return [(this.ox[c] ?? 0) + dx * z, (this.oy[r] ?? 0) + dy * z, o.size[0] * z, o.size[1] * z];
  },
  unbox([x, y, w, ht]) {
    x = Math.max(0, x); y = Math.max(0, y); const z = this.zoom, c = this.idx(this.ox, this.nc, x), r = this.idx(this.oy, this.nr, y);
    return { at: [r, c, (y - this.oy[r]) / z, (x - this.ox[c]) / z], size: [w / z, ht / z] };
  },
  chart(o, w, ht) {
    const k = Math.round(w) + 'x' + Math.round(ht); let q = this.charts.get(o.id);
    if (q?.k !== k) { try { q = { k, ...J(this.b.chart(this.s, o.id, w, ht)) }; } catch (e) { q = { k, items: [], hits: [], bad: errText(e) }; } this.charts.set(o.id, q); }
    return q;
  },
  bitmap(id) {
    const m = this.imgs ||= new Map(), k = this.info.sheets[this.s].id + ':' + id;
    if (!m.has(k)) { m.set(k, null); createImageBitmap(new Blob([this.b.pic(this.s, id)])).then(i => { m.set(k, i); this.draw(); }).catch(() => {}); }
    return m.get(k);
  },
  /** Charts and pictures over one part of the grid. sx, sy: how far that part is scrolled. */
  things(sx, sy, [X0, Y0, X1, Y1]) {
    const c = this.ctx, z = this.zoom;
    for (const o of this.objs()) {
      const [ax, ay, w, ht] = this.box(o), x = this.HW + ax - sx, y = this.HH + ay - sy;
      if (x > X1 || y > Y1 || x + w < X0 || y + ht < Y0) continue;
      c.save();
      if (this.isChart(o)) {
        const q = this.chart(o, w / z, ht / z);
        c.fillStyle = '#fff'; c.fillRect(x, y, w, ht); c.beginPath(); c.rect(x, y, w, ht); c.clip(); c.translate(x, y); c.textAlign = 'left'; c.textBaseline = 'alphabetic'; draw(c, q.items, z);
        if (q.bad) { c.fillStyle = '#4a5060'; c.font = fontFor('Noto Sans Thai', 13, false, false); c.fillText(q.bad, 12, 24); }
        c.restore(); c.save(); c.strokeStyle = '#cfd4de'; c.lineWidth = 1; c.strokeRect(x + .5, y + .5, w - 1, ht - 1);
      } else { const i = this.bitmap(o.id); if (i) c.drawImage(i, x, y, w, ht); else { c.fillStyle = '#eef0f4'; c.fillRect(x, y, w, ht); } }
      c.restore();
      if (this.obj !== o.id) continue;
      c.strokeStyle = this.col.acc; c.lineWidth = 1.5; c.strokeRect(x, y, w, ht);
      for (const [n, fx, fy] of [['nw', 0, 0], ['n', .5, 0], ['ne', 1, 0], ['e', 1, .5], ['se', 1, 1], ['s', .5, 1], ['sw', 0, 1], ['w', 0, .5]]) {
        const hx = x + w * fx, hy = y + ht * fy; c.beginPath(); c.arc(hx, hy, 5, 0, 7); c.fillStyle = '#fff'; c.fill(); c.lineWidth = 2; c.stroke(); this.heat(hx - 8, hy - 8, 16, 16, { t: 'size', n, o }, [X0, Y0, X1, Y1]);
      }
    }
  },
  /** Remember a place that can be clicked, as far as it is visible. */
  heat(x, y, w, ht, d, [X0, Y0, X1, Y1]) { const a = Math.max(x, X0), b = Math.max(y, Y0), A = Math.min(x + w, X1), B = Math.min(y + ht, Y1); if (A > a && B > b) this.hot.push([a, b, A, B, d]); },
  hotAt(p) { return this.hot.findLast(q => p.x >= q[0] && p.x < q[2] && p.y >= q[1] && p.y < q[3])?.[4]; },
  /** The pointer in sheet pixels, scrolling taken in. */
  abs(p) { return [p.x - this.HW + (p.x >= this.HW + this.ox[this.fc + 1] ? this.stage.scrollLeft : 0), p.y - this.HH + (p.y >= this.HH + this.oy[this.fr + 1] ? this.stage.scrollTop : 0)]; },
  objAt(p) { if (p.col || p.row) return null; const [x, y] = this.abs(p); return this.objs().findLast(o => { const b = this.box(o); return x >= b[0] && x <= b[0] + b[2] && y >= b[1] && y <= b[1] + b[3]; }); },
  chooseObj(id) { this.obj = id; this.draw(); this.bar(); if (id) this.setTab(this.isChart(this.chosen()) ? 'chart' : 'pic'); },
  moveObj(e, o, grip) {
    const s = this.abs(this.at(e)), b0 = this.box(o), ratio = b0[2] / b0[3], keep = !this.isChart(o); let moved = false;
    this.drag(e, q => {
      const p = this.abs(q), dx = p[0] - s[0], dy = p[1] - s[1]; let [x, y, w, ht] = b0;
      if (!moved && Math.hypot(dx, dy) < 3) return; moved = true;
      if (!grip) { x = Math.max(0, x + dx); y = Math.max(0, y + dy); } else {
        if (grip.includes('e')) w += dx; if (grip.includes('s')) ht += dy; if (grip.includes('w')) w -= dx; if (grip.includes('n')) ht -= dy;
        const min = 24 * this.zoom; w = Math.max(min, w); ht = Math.max(min, ht);
        if (keep && grip.length === 2) { if (w / ht > ratio) ht = w / ratio; else w = ht * ratio; }
        if (grip.includes('w')) x = Math.max(0, b0[0] + b0[2] - w); if (grip.includes('n')) y = Math.max(0, b0[1] + b0[3] - ht);
      }
      this.live = { id: o.id, b: [x, y, w, ht] }; this.draw();
    }, () => { const l = this.live; this.live = null; if (l && moved) this.do('obj_move', { id: o.id, ...this.unbox(l.b) }); else this.draw(); });
  },

  // ---- filter buttons, list button, breaks, coloured references ----
  buttons(v, a0, c1, clip) {
    const c = this.ctx, z = clamp(this.zoom, .8, 1.3), seen = r => v.ix.has(r), q = 17 * z;
    const btn = (x, y, on, d) => {
      c.fillStyle = on ? this.col.acc : '#fff'; c.strokeStyle = on ? this.col.acc : '#aab1bf'; c.lineWidth = 1; c.beginPath(); c.roundRect(x + .5, y + .5, q - 1, q - 1, 3); c.fill(); c.stroke();
      c.strokeStyle = c.fillStyle = on ? '#fff' : '#444b59'; c.lineWidth = 1.5; c.beginPath();
      if (on) { c.moveTo(x + q * .25, y + q * .3); c.lineTo(x + q * .75, y + q * .3); c.lineTo(x + q * .56, y + q * .53); c.lineTo(x + q * .56, y + q * .78); c.lineTo(x + q * .44, y + q * .7); c.lineTo(x + q * .44, y + q * .53); c.closePath(); c.fill(); } else { c.moveTo(x + q * .3, y + q * .42); c.lineTo(x + q * .5, y + q * .62); c.lineTo(x + q * .7, y + q * .42); c.stroke(); }
      this.heat(x, y, q, q, d, clip);
    };
    for (const [w, f] of this.filts) if (seen(f.r[0])) for (let k = Math.max(a0, f.r[1]); k <= Math.min(c1, f.r[3]); k++) { const W = this.ox[k + 1] - this.ox[k]; if (W > q) btn(this.x(k) + W - q - 2, this.y(f.r[0]) + this.oy[f.r[0] + 1] - this.oy[f.r[0]] - q - 2, !!f.cols[k], { t: 'filter', w, k }); }
    const [r, k] = this.act, d = this.ruleAt(r, k);
    if (d?.kind === 'list' && d.drop && seen(r) && k >= a0 && k <= c1 && !this.ed) { const m = this.merge(r, k) || [r, k, r, k], x = this.x(m[3]) + this.ox[m[3] + 1] - this.ox[m[3]]; btn(x + 2, this.y(m[2]) + this.oy[m[2] + 1] - this.oy[m[2]] - q - 1, false, { t: 'list', r, c: k }); }
    const pg = this.ex.page; c.strokeStyle = '#5b6577'; c.lineWidth = 1; c.setLineDash([6, 4]); c.beginPath();
    for (const i of pg.rbreaks) if (seen(i)) { const y = this.y(i) - .5; c.moveTo(clip[0], y); c.lineTo(clip[2], y); }
    for (const i of pg.cbreaks) if (i >= a0 && i <= c1) { const x = this.x(i) - .5; c.moveTo(x, clip[1]); c.lineTo(x, clip[3]); }
    c.stroke(); c.setLineDash([]);
  },
  coloured(lim, box) {
    if (!this.refs || !this.ed) return; const c = this.ctx, me = this.info.sheets[this.s].name.toLowerCase(), home = this.ed.s === this.s;
    this.refs.forEach(([, , sh, R], i) => { if (sh ? sh.toLowerCase() !== me : !home) return; const [x, y, X, Y] = box(lim(R)); c.fillStyle = tint(REFS[i % 6], .1); c.fillRect(x, y, X - x, Y - y); c.strokeStyle = REFS[i % 6]; c.lineWidth = 1.5; c.strokeRect(x + .5, y + .5, X - x - 1, Y - y - 1); });
  },

  // ---- arrows between formulas ----
  async trace(way) {
    const [r, c] = this.act, t = J(this.b.ask('trace', this.s, [r, c, r, c], 'null')), l = t[way];
    if (!l.length) return toast(way === 'pre' ? 'ช่องนี้ไม่ได้ใช้ค่าจากช่องอื่น' : 'ไม่มีช่องไหนใช้ค่าจากช่องนี้');
    (this.arrows ||= []).push(...l.map(([s, R]) => ({ s: this.s, at: [r, c], R, off: s !== this.s && this.info.sheets[s]?.name, pre: way === 'pre' })));
    const o = l.filter(x => x[0] !== this.s).length; if (o) toast(`${o} จุดอยู่ในแผ่นงานอื่น`); this.draw();
  },
  arrowLines() {
    const c = this.ctx, mid = R => [(this.x(R[1]) + this.x(R[1]) + this.ox[R[1] + 1] - this.ox[R[1]]) / 2, (this.y(R[0]) * 2 + this.oy[R[0] + 1] - this.oy[R[0]]) / 2];
    for (const a of this.arrows || []) {
      if (a.s !== this.s) continue; const lim = [a.R[0], a.R[1], Math.min(a.R[2], this.nr), Math.min(a.R[3], this.nc)], me = mid([...a.at, ...a.at]);
      if (!a.off && (lim[0] > this.nr || lim[1] > this.nc)) continue;
      const it = a.off ? [me[0] - 60, me[1] - 34] : mid(lim), [f, t] = a.pre ? [it, me] : [me, it], g = Math.atan2(t[1] - f[1], t[0] - f[0]);
      c.strokeStyle = c.fillStyle = '#1D4ED8'; c.lineWidth = 1.5; if (a.off) c.setLineDash([4, 3]);
      if (!a.off && a.pre && (lim[0] !== lim[2] || lim[1] !== lim[3])) c.strokeRect(this.x(lim[1]) + .5, this.y(lim[0]) + .5, this.x(lim[3]) + this.ox[lim[3] + 1] - this.ox[lim[3]] - this.x(lim[1]) - 1, this.y(lim[2]) + this.oy[lim[2] + 1] - this.oy[lim[2]] - this.y(lim[0]) - 1);
      c.beginPath(); c.moveTo(...f); c.lineTo(...t); c.stroke(); c.setLineDash([]); c.beginPath(); c.arc(...f, 3.5, 0, 7); c.fill();
      c.beginPath(); c.moveTo(...t); c.lineTo(t[0] - 11 * Math.cos(g - .4), t[1] - 11 * Math.sin(g - .4)); c.lineTo(t[0] - 11 * Math.cos(g + .4), t[1] - 11 * Math.sin(g + .4)); c.fill();
      if (a.off) { c.font = '12px "Segoe UI", "Noto Sans Thai", sans-serif'; c.textAlign = 'center'; c.textBaseline = 'middle'; c.fillText(a.off, it[0], it[1] - 11); }
    }
  },

  // ---- groups ----
  outline(W, H) {
    const c = this.ctx, C = this.col, { rows, cols } = this.groups, { GL, GT, HW, HH } = this;
    const box = (x, y, t, d, clip) => { c.fillStyle = '#fff'; c.strokeStyle = '#8a92a3'; c.lineWidth = 1; c.beginPath(); c.roundRect(x + .5, y + .5, 12, 12, 2); c.fill(); c.stroke(); c.fillStyle = '#333a47'; c.font = '11px "Segoe UI", sans-serif'; c.textAlign = 'center'; c.textBaseline = 'middle'; c.fillText(t, x + 6.5, y + 7); this.heat(x - 1, y - 1, 15, 15, d, clip); };
    const side = (g, byRow) => {
      if (!g.max) return; const o = byRow ? this.oy : this.ox, clip = byRow ? [0, HH, GL, H] : [HW, 0, W, GT], pos = i => byRow ? this.y(i) : this.x(i);
      c.save(); c.beginPath(); c.rect(clip[0], clip[1], clip[2] - clip[0], clip[3] - clip[1]); c.clip();
      for (const [L, a, b] of g.out) {
        if (b + 1 >= o.length) continue;
        const shut = o[b + 1] === o[a], at = 4 + (L - 1) * STEP, n = pos(b + 1), z = Math.min(12, (o[b + 2] ?? o[b + 1] + 20) - o[b + 1]), bx = n + (z > 0 ? ((o[b + 2] ?? o[b + 1] + 20) - o[b + 1] - 13) / 2 : 0);
        if (!shut) { c.strokeStyle = C.ink; c.lineWidth = 1.5; c.beginPath(); const s = pos(a) + 3; if (byRow) { c.moveTo(at + 11, s); c.lineTo(at + 6, s); c.lineTo(at + 6, bx); } else { c.moveTo(s, at + 11); c.lineTo(s, at + 6); c.lineTo(bx, at + 6); } c.stroke(); }
        if (z > 0) byRow ? box(at, bx, shut ? '+' : '−', { t: 'fold', v: [true, a, b, !shut] }, clip) : box(bx, at, shut ? '+' : '−', { t: 'fold', v: [false, a, b, !shut] }, clip);
      }
      c.restore();
      for (let n = 1; n <= g.max + 1; n++) { const at = 4 + (n - 1) * STEP; byRow ? box(at, HH - 17, n, { t: 'level', rows: true, n }, [0, 0, GL, HH]) : box(HW - 17, at, n, { t: 'level', rows: false, n }, [0, 0, HW, GT]); }
    };
    side(rows, true); side(cols, false);
  },
  level(byRow, n) { const g = byRow ? this.groups.rows : this.groups.cols; this.do('fold', [...g.out.filter(q => q[0] === 1).map(q => [byRow, q[1], q[2], false]), ...g.out.filter(q => q[0] === n).map(q => [byRow, q[1], q[2], true])]); },

  // ---- hover ----
  hover(e, p) {
    let t = '', st = '', key = '';
    const o = this.objAt(p), d = this.hotAt(p);
    if (d) { key = d.t + (d.k || ''); t = { filter: 'กรองและเรียง', list: 'เลือกจากรายการ', fold: d.v?.[3] ? 'ยุบกลุ่ม' : 'ขยายกลุ่ม', level: 'แสดงถึงระดับนี้' }[d.t] || ''; st = d.t === 'size' ? { nw: 'nwse', se: 'nwse', ne: 'nesw', sw: 'nesw', n: 'ns', s: 'ns', e: 'ew', w: 'ew' }[d.n] + '-resize' : 'default'; }
    else if (o) {
      st = 'move'; if (!this.isChart(o)) t = o.alt || ''; else {
        const [x, y] = this.abs(p), b = this.box(o), z = this.zoom, X = (x - b[0]) / z, Y = (y - b[1]) / z;
        // The mark under the pointer, or the nearest point within reach.
        const hits = this.charts.get(o.id)?.hits || [], far = q => Math.hypot(Math.max(q[0] - X, 0, X - q[0] - q[2]), Math.max(q[1] - Y, 0, Y - q[1] - q[3])), n = hits.map(q => [far(q), q]).filter(q => q[0] < 8).sort((a, b) => a[0] - b[0])[0];
        t = n ? n[1][4] : '';
      }
      key = 'o' + t;
    } else if (!p.col && !p.row) {
      const k = (this.merge(p.r, p.c) || [p.r, p.c]).slice(0, 2), i = k[0] * 20000 + k[1], n = this.notes.get(i), l = this.links.get(i);
      if (n) t = [n[2] && h('b', {}, n[2]), n[3]]; else if (l) t = [this.target(l), h('small', {}, keys('กด Ctrl ค้างแล้วคลิกเพื่อเปิด'))];
      if (l && cmd(e)) st = 'pointer'; key = 'c' + i + !!n + !!l;
    }
    if (!t || !t.length) return this.untip(), st;
    if (this.tipKey !== key || !this.tipEl) { this.untip(); this.tipKey = key; this.tipEl = h('div.xtip', {}, t); document.body.append(this.tipEl); }
    const w = this.tipEl.offsetWidth, ht = this.tipEl.offsetHeight; this.tipEl.style.left = Math.min(e.clientX + 14, innerWidth - w - 8) + 'px'; this.tipEl.style.top = (e.clientY + 18 + ht > innerHeight - 8 ? e.clientY - ht - 10 : e.clientY + 18) + 'px';
    return st;
  },
  untip() { this.tipEl?.remove(); this.tipEl = null; this.tipKey = ''; },
  target(l) { return l.location ? 'ไปที่ ' + l.location : l.target || ''; },
  openLink(r, c) {
    const l = this.links.get(r * 20000 + c); if (!l) return false; const t = this.target(l);
    if (t.startsWith('ไปที่ ')) { this.jump(t.slice(6)); return true; }
    if (!/^(https?|mailto|ftp|tel):/i.test(t)) { toast('เปิดลิงก์แบบนี้ไม่ได้: ' + t, true); return true; }
    window.open(t, '_blank', 'noopener'); return true;
  },
  /** The message of a rule stays beside its cell while the cell is active. */
  message() {
    const [r, c] = this.act, d = this.ruleAt(r, c), show = d && (d.ptitle || d.pmsg) && !this.obj;
    if (!show) { this.msg?.remove(); this.msg = null; return; }
    const k = d.ptitle + '\n' + d.pmsg; if (this.msg?.k !== k) { this.msg?.remove(); this.msg = h('div.xtip.msg', {}, d.ptitle && h('b', {}, d.ptitle), d.pmsg); this.msg.k = k; this.host.append(this.msg); }
    const x = this.x(c) + 12, y = this.y(r) + this.oy[r + 1] - this.oy[r] + 8, on = r > this.fr && this.y(r) < this.HH || c > this.fc && this.x(c) < this.HW; this.msg.hidden = on; this.msg.style.left = x + 'px'; this.msg.style.top = y + 'px';
  },

  // ---- lists that open from the grid ----
  screen(x, y) { const r = this.stage.getBoundingClientRect(); return { x: r.left + x, y: r.top + y }; },
  press(d, e) {
    if (d.t === 'size') return this.moveObj(e, d.o, d.n);
    if (d.t === 'fold') return void this.do('fold', d.v);
    if (d.t === 'level') return this.level(d.rows, d.n);
    if (d.t === 'list') return this.listMenu(d.r, d.c);
    if (d.t === 'filter') return this.filterMenu(d.w, d.k);
  },
  listMenu(r, c) {
    const q = J(this.b.ask('dv', this.s, [r, c, r, c], 'null')), cur = this.cur().text, m = this.merge(r, c) || [r, c, r, c];
    if (!q?.items.length) return toast('รายการนี้ยังไม่มีค่าให้เลือก');
    menu(this.screen(this.x(c), this.y(m[2]) + this.oy[m[2] + 1] - this.oy[m[2]] - 2), q.items.slice(0, 500).map(t => ({ label: t, on: t === cur, fn: () => { this.put(r, c, t); this.focus(); } })));
  },
  filterMenu(w, k) {
    const f = this.filts.find(q => q[0] === w)[1], q = J(this.b.ask('filter_vals', this.s, [1, 1, 1, 1], JSON.stringify({ which: w, col: k }))), R = f.r, at = this.screen(this.x(k), this.y(R[0]) + this.oy[R[0] + 1] - this.oy[R[0]]);
    const all = q.vals, on = all.map(v => v[2]), numeric = q.nums > all.length / 2, set = crit => { closePop(); const r = this.do('filter_set', { which: w, col: k, crit }); if (r !== undefined) this.countRows(f); };
    const sort = desc => { closePop(); if (this.do('sort', { keys: [[k, desc]], head: true }, w >= 0 && this.ex.tables[w].total ? [R[0], R[1], R[2] - 1, R[3]] : R) !== undefined) toast(desc ? 'เรียงจากมากไปน้อยแล้ว' : 'เรียงจากน้อยไปมากแล้ว'); };
    const it = (ic, l, fn, o = {}) => h('button.mi', { type: 'button', disabled: o.off, onclick: fn }, icon(ic), h('span', {}, l), o.on && h('span.r', {}, icon('check')));
    let shown = [];
    const list = h('div.flist'), head = h('input', { type: 'checkbox' }), box = input('', { placeholder: 'ค้นหาค่า', 'aria-label': 'ค้นหาค่า', style: 'width:100%', oninput: () => fill() });
    const sync = () => { const n = shown.filter(i => on[i]).length; head.checked = n === shown.length && n > 0; head.indeterminate = n > 0 && n < shown.length; };
    const fill = () => {
      const s = box.value.trim().toLowerCase(); shown = all.map((_, i) => i).filter(i => !s || all[i][0].toLowerCase().includes(s));
      if (s) shown.forEach(i => { on[i] = true; }); else if (box.was) all.forEach((v, i) => { on[i] = v[2]; }); box.was = s;
      list.replaceChildren(...shown.slice(0, 600).map(i => h('label.ck', {}, h('input', { type: 'checkbox', checked: on[i], onchange: e => { on[i] = e.target.checked; sync(); } }), h('span', {}, all[i][0] || '(ช่องว่าง)'), h('small', {}, all[i][1].toLocaleString()))), ...(shown.length > 600 ? [h('p.tip', {}, `อีก ${(shown.length - 600).toLocaleString()} ค่า พิมพ์ค้นหาเพื่อดู`)] : shown.length ? [] : [h('p.tip', {}, 'ไม่พบค่านี้')])); sync();
    };
    head.onchange = () => { shown.forEach(i => { on[i] = head.checked; }); fill2(); };
    const fill2 = () => { list.querySelectorAll('input').forEach((x, n) => { x.checked = on[shown[n]]; }); sync(); };
    const ok = () => {
      const s = new Set(shown), pick = all.filter((_, i) => on[i] && s.has(i)); if (!pick.length) return toast('เลือกอย่างน้อยหนึ่งค่า');
      set(pick.length === all.length ? null : { t: 'values', v: pick.filter(v => v[0]).map(v => v[0]), blank: pick.some(v => !v[0]) });
    };
    const more = () => {
      const c = (l, op, wrap = v => v) => ({ label: l + '…', fn: () => this.askFilter(w, k, l, op, wrap, numeric) });
      menu(at, [...(numeric ? [c('เท่ากับ', 'equal'), c('ไม่เท่ากับ', 'notEqual'), c('มากกว่า', 'greaterThan'), c('มากกว่าหรือเท่ากับ', 'greaterThanOrEqual'), c('น้อยกว่า', 'lessThan'), c('น้อยกว่าหรือเท่ากับ', 'lessThanOrEqual'), c('อยู่ระหว่าง', 'between'), '-', c('10 อันดับแรก', 'top'), { label: 'สูงกว่าค่าเฉลี่ย', fn: () => set({ t: 'average', above: true }) }, { label: 'ต่ำกว่าค่าเฉลี่ย', fn: () => set({ t: 'average', above: false }) }]
        : [c('เท่ากับ', 'equal'), c('ไม่เท่ากับ', 'notEqual'), '-', c('ขึ้นต้นด้วย', 'equal', v => v + '*'), c('ลงท้ายด้วย', 'equal', v => '*' + v), c('มีคำว่า', 'equal', v => `*${v}*`), c('ไม่มีคำว่า', 'notEqual', v => `*${v}*`)])]);
    };
    fill();
    const p = pop(at, h('div.filt', {}, it('up', numeric ? 'เรียงน้อยไปมาก' : 'เรียง ก → ฮ', () => sort(false)), it('down', numeric ? 'เรียงมากไปน้อย' : 'เรียง ฮ → ก', () => sort(true)), h('hr'), it('eraser', 'ล้างตัวกรองคอลัมน์นี้', () => set(null), { off: !q.crit }), it('filter', numeric ? 'กรองตามตัวเลข…' : 'กรองตามข้อความ…', more, { on: q.crit && q.crit.t !== 'values' }), h('hr'), box, h('label.ck.all', {}, head, 'เลือกทั้งหมด'), list, h('div.end', {}, h('button.btn', { type: 'button', onclick: closePop }, 'ยกเลิก'), h('button.btn.primary', { type: 'button', onclick: ok }, 'ตกลง'))));
    p?.addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); e.stopPropagation(); ok(); } }); box.focus({ preventScroll: true });
  },
  countRows(f) { const n = this.b.sizes(this.s, true, f.r[0] + 1, f.r[2]), k = [...n].filter(Boolean).length; toast(`แสดง ${k.toLocaleString()} จาก ${n.length.toLocaleString()} แถว`); },
};
