// Ruler over the page: margins, indents and tab stops that can be dragged.
import { h, clamp } from './ui.js';
import { CM } from './docdata.js';

const TIP = { ml: 'ขอบซ้ายของหน้า', mr: 'ขอบขวาของหน้า', first: 'เยื้องบรรทัดแรก', left: 'เยื้องซ้าย', right: 'เยื้องขวา' };

export class Ruler {
  constructor(ed) {
    this.ed = ed; this.kind = 'left';
    this.cv = h('canvas'); this.on = {};
    this.el = h('div.ruler', { hidden: localStorage.ruler === '', title: 'คลิกเพื่อวางแท็บ ลากแท็บลงเพื่อเอาออก', onpointerdown: e => this.down(e) }, this.cv, this.stops = h('div'));
    for (const k in TIP) this.el.append(this.on[k] = h('i.rm.' + k, { title: TIP[k], 'data-k': k }));
    this.guide = h('div.guide', { hidden: true });
    ed.host.append(this.guide);
  }
  /** Where the caret's column is, in points from the page's left edge. */
  col() { const s = this.ed.s, x = s.caret[1]; return [...s.colx].reverse().find(c => x >= c[0] - 6) || s.colx[0]; }
  px(v) { const e = this.ed; return e.box[e.s.caret[0]].x - e.stage.scrollLeft + v * e.k; }
  draw() {
    const e = this.ed, s = e.s;
    if (this.el.hidden || !s) return;
    const w = this.el.clientWidth, r = devicePixelRatio || 1, key = [w, r, e.k, e.box[s.caret[0]].x, e.stage.scrollLeft, s.w, s.margins, s.colx, s.left, s.first, s.right, s.tabs, s.inTable, document.documentElement.dataset.theme, s.caret[1] > 0 && this.col()].join();
    if (key === this.key) return;
    this.key = key;
    const cv = this.cv, c = cv.getContext('2d'), css = getComputedStyle(document.body), m = s.margins;
    cv.width = Math.round(w * r); cv.height = Math.round(22 * r); c.scale(r, r);
    const [a, b] = [this.px(0), this.px(s.w)], [x0, x1] = [this.px(m[3]), this.px(s.w - m[1])];
    c.fillStyle = css.getPropertyValue('--hover'); c.fillRect(a, 4, b - a, 14);
    c.fillStyle = css.getPropertyValue('--field'); c.fillRect(x0, 4, x1 - x0, 14);
    c.fillStyle = c.strokeStyle = css.getPropertyValue('--mute'); c.font = '10px "Segoe UI", sans-serif'; c.textAlign = 'center'; c.textBaseline = 'middle';
    const step = CM * e.k;
    for (let i = -Math.ceil((x0 - a) / step * 4); i * step / 4 + x0 < b; i++) {
      const x = x0 + i * step / 4;
      if (x < a + 2 || x > b - 2) continue;
      if (i % 4 === 0) { if (i && (step > 16 || i % 8 === 0)) c.fillText(Math.abs(i / 4), x, 11.5); } else if (step > 26 || i % 2 === 0) c.fillRect(x, i % 2 ? 10 : 9, 1, i % 2 ? 3 : 5);
    }
    const [cx, cw] = this.col(), put = (k, v, show = true) => { this.on[k].hidden = !show; this.on[k].style.left = this.px(v) + 'px'; };
    put('ml', m[3]); put('mr', s.w - m[1]);
    put('left', cx + s.left, !s.inTable); put('first', cx + s.left + s.first, !s.inTable); put('right', cx + cw - s.right, !s.inTable);
    this.stops.replaceChildren(...(s.inTable ? [] : s.tabs.map((t, i) => h('i.stop.k' + t[1], { 'data-t': i, title: 'แท็บ', style: `left:${this.px(cx + t[0])}px` }))));
  }
  down(e) {
    const ed = this.ed, s = ed.s, k = e.target.dataset.k, box = this.el.getBoundingClientRect(), [cx, cw] = this.col();
    if (e.button) return;
    e.preventDefault();
    const pt = ev => (ev.clientX - box.left - this.px(0)) / ed.k, snap = v => { const q = CM / 4, n = Math.round(v / q) * q; return Math.abs(n - v) * ed.k < 4 ? n : v; };
    let t = e.target.dataset.t == null ? -1 : +e.target.dataset.t, v = pt(e), moved = false, off = false;
    if (!k && t < 0) {
      if (s.inTable || v < cx || v > cx + cw) return;
      const at = snap(v - cx); // a click on empty ruler sets a stop
      return ed.para({ tabs: this.tabs([...s.tabs, [at, { left: 0, center: 1, right: 2 }[this.kind], false]]) });
    }
    const el = e.target; el.setPointerCapture(e.pointerId);
    const x0 = v, was = { ml: s.margins[3], mr: s.w - s.margins[1], left: cx + s.left, first: cx + s.left + s.first, right: cx + cw - s.right }[k] ?? cx + s.tabs[t][0];
    el.onpointermove = ev => {
      moved = true; v = was + pt(ev) - x0;
      v = /m/.test(k || '') ? clamp(v, 0, s.w) : cx + snap(v - cx);
      off = t >= 0 && ev.clientY > box.bottom + 18; el.style.opacity = off ? .3 : '';
      el.style.left = this.px(v) + 'px';
      Object.assign(this.guide.style, { left: this.px(v) + this.el.offsetLeft + 'px' }); this.guide.hidden = off;
    };
    el.onpointerup = el.onpointercancel = () => {
      el.onpointermove = el.onpointerup = el.onpointercancel = null; el.style.opacity = ''; this.guide.hidden = true; this.key = '';
      if (!moved) return ed.focus();
      if (t >= 0) return ed.para({ tabs: this.tabs(off ? s.tabs.filter((_, i) => i !== t) : s.tabs.map((x, i) => i === t ? [v - cx, x[1], x[2]] : x)) });
      if (k === 'ml') ed.run('page', { left: clamp(v, 0, s.w - s.margins[1] - 72) });
      else if (k === 'mr') ed.run('page', { right: clamp(s.w - v, 0, s.w - s.margins[3] - 72) });
      else if (k === 'left') ed.para({ left: clamp(v - cx, 0, cw - 36), first: s.first });
      else if (k === 'first') ed.para({ first: clamp(v - cx, 0, cw - 36) - s.left });
      else ed.para({ right: clamp(cx + cw - v, 0, cw - 36) });
    };
  }
  tabs(list) { return list.filter(t => t[0] > 0).sort((a, b) => a[0] - b[0]).map(([v, k, dots]) => [+v.toFixed(2), ['left', 'center', 'right'][k], !!dots]); }
}
