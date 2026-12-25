// Document editor: pages on canvas, everything else asked from the Rust core.
import { K, J, draw, errText, useLocal, openLocalFonts } from './core.js';
import { MAC, cmd, taken } from './mac.js';
import { h, icon, closePop, toast, clamp } from './ui.js';
import { findBar } from './find.js';
import { readHtml } from './paste.js';
import { Ruler } from './ruler.js';
import { Menus } from './docmenus.js';
import { SIZES } from './docdata.js';

const GAP = 18;
const HANDLES = ['nw', 'n', 'ne', 'e', 'se', 's', 'sw', 'w'];
const KINDS = { 1: 'เพิ่ม', 2: 'ลบ', 3: 'เปลี่ยนรูปแบบ', 4: 'เพิ่มย่อหน้า', 5: 'ลบย่อหน้า' };
/** Word writes the local time with a "Z", so it is read back the same way. */
const now = () => new Date(Date.now() - new Date().getTimezoneOffset() * 6e4).toISOString().slice(0, 19) + 'Z';
const when = t => { const d = new Date((t || '').replace(/Z$/, '')); return isNaN(d) ? '' : d.toLocaleString('th-TH', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' }); };

export class DocEd {
  constructor(app, d) {
    this.app = app; this.kind = 'doc'; this.ext = 'docx'; this.d = d;
    this.zoom = +localStorage.zoomDoc || 1; this.imgs = new Map(); this.pages = []; this.box = []; this.hits = []; this.notes = []; this.two = false;
    this.typer = h('textarea.typer', { 'aria-label': 'เนื้อหาเอกสาร', autocapitalize: 'off', spellcheck: false });
    this.caret = h('div.caret');
    this.grip = h('div.objbox', { hidden: true }, HANDLES.map(k => h('b.' + k, { onpointerdown: e => this.stretch(e, k) })), h('b.rot', { title: 'หมุน', onpointerdown: e => this.spin(e) }));
    this.ghost = h('div.ghost', { hidden: true });
    this.inner = h('div', { style: 'position:relative' }, this.caret, this.grip, this.ghost, this.typer);
    this.stage = h('div.stage', { tabIndex: -1 }, this.inner);
    this.side = h('nav.side', { 'aria-label': 'โครงเรื่อง', hidden: localStorage.sideDoc !== '1' || innerWidth < 820 });
    this.host = h('div.hostd', {}, this.stage);
    this.ruler = new Ruler(this); this.host.prepend(this.ruler.el);
    this.rev_ = h('aside.side.review', { 'aria-label': 'ข้อคิดเห็นและการแก้ไข', hidden: true });
    this.el = h('div.ed.doc', {}, this.side, this.host, this.rev_);
    this.events();
  }

  async ready() {
    await openLocalFonts(false);
    let any = false;
    for (const f of J(this.d.fonts())) any = await useLocal(f) || any;
    if (any) this.d.refresh();
    const s = J(this.d.state());
    if (s.comments || s.track) this.rev_.hidden = innerWidth < 1000;
  }

  // ---- layout and drawing ----
  get k() { return this.zoom * 96 / 72; }
  update(o = {}) {
    const s = this.s = J(this.d.state()), k = this.k;
    this.place();
    while (this.pages.length < s.pages) { const p = { el: h('div.sheet-of', {}, h('div.sels')), cv: null, json: '' }; this.inner.insertBefore(p.el, this.caret); this.pages.push(p); }
    while (this.pages.length > s.pages) this.pages.pop().el.remove();
    this.pages.forEach((p, i) => { const b = this.box[i], css = `left:${b.x}px;top:${b.y}px;width:${b.w}px;height:${b.h}px`; if (p.css !== css) p.el.style.cssText = p.css = css; });
    const [cp, cx, cy, ch] = s.caret, b = this.box[cp];
    Object.assign(this.caret.style, { left: b.x + cx * k + 'px', top: b.y + cy * k + 'px', height: ch * k + 'px', display: s.sel ? 'none' : '' });
    const a = this.caret.getAnimations?.()[0]; if (a) a.currentTime = 0;
    Object.assign(this.typer.style, { left: b.x + cx * k + 'px', top: b.y + cy * k + 'px', fontSize: ch * k * .7 + 'px' });
    if (o.reveal) this.reveal();
    if (o.change) { this.app.changed(this); this.later(); if (this.find) this.hits = []; }
    this.notes = s.comments ? this.q('comments') : [];
    this.paint(); this.sels(); this.tools(); this.ruler.draw();
    if (!o.change && s.sel !== this.hadSel) { this.hadSel = s.sel; this.later(); } else if (s.sel) this.later();
  }
  /** Where every page goes, in pixels. Pages may differ in size and may stand two in a row. */
  place() {
    const s = this.s, k = this.k, per = this.two && s.pages > 1 ? 2 : 1, g = s.geo.map(([w, ht]) => [Math.round(w * k), Math.round(ht * k)]), rows = [];
    for (let i = 0; i < s.pages; i += per) rows.push(g.slice(i, i + per));
    const wide = r => r.reduce((a, p) => a + p[0] + GAP, -GAP), W = Math.max(this.stage.clientWidth, Math.max(...rows.map(wide)) + 40);
    let y = GAP; this.box = [];
    for (const r of rows) {
      let x = Math.max(20, Math.round((W - wide(r)) / 2)); const ht = Math.max(...r.map(p => p[1]));
      for (const [w, hh] of r) { this.box.push({ x, y, w, h: hh }); x += w + GAP; }
      y += ht + GAP;
    }
    this.inner.style.width = W + 'px'; this.inner.style.height = y + 'px';
  }
  reveal() {
    const [p, cx, y, ch] = this.s.caret, k = this.k, b = this.box[p], t = b.y + y * k, st = this.stage;
    if (t < st.scrollTop + 30) st.scrollTop = t - 60;
    else if (t + ch * k > st.scrollTop + st.clientHeight - 30) st.scrollTop = t + Math.min(ch * k, st.clientHeight - 90) - st.clientHeight + 80;
    const x = b.x + cx * k;
    if (x < st.scrollLeft + 10) st.scrollLeft = x - 60; else if (x > st.scrollLeft + st.clientWidth - 20) st.scrollLeft = x - st.clientWidth + 80;
  }
  /** Bring the caret's line to the upper part of the window. */
  scrollToCaret() { const [p, , y] = this.s.caret; this.stage.scrollTop = this.box[p].y + y * this.k - 60; }
  paint() {
    if (!this.s) return;
    const st = this.stage, a = st.scrollTop - 200, b = st.scrollTop + st.clientHeight + 200, r = devicePixelRatio || 1;
    this.pages.forEach((p, i) => {
      const { y, w, h: ht } = this.box[i];
      if (y + ht < a || y > b) { if (p.cv) { p.cv.remove(); p.cv = null; p.json = ''; } return; }
      const json = this.d.page(i), key = w + 'x' + ht + 'x' + r;
      if (p.cv && p.json === json && p.key === key && !p.wait) return;
      if (!p.cv) { p.cv = h('canvas'); p.el.prepend(p.cv); }
      if (p.key !== key || !p.json) { p.cv.width = Math.round(w * r); p.cv.height = Math.round(ht * r); }
      p.json = json; p.key = key; p.wait = false;
      const c = p.cv.getContext('2d');
      c.fillStyle = '#fff'; c.fillRect(0, 0, p.cv.width, p.cv.height);
      draw(c, J(json), this.k * r, id => this.object(id, p));
    });
  }
  object(id, page) {
    const o = J(this.d.obj(id));
    if (o?.image == null) return o || {};
    const m = this.imgs.get(o.image);
    if (m?.bmp) return { image: m.bmp };
    page.wait = true;
    if (!m) {
      const e = {}; this.imgs.set(o.image, e);
      createImageBitmap(new Blob([this.d.media(o.image)])).then(b => { e.bmp = b; this.paint(); }, () => { e.bad = true; });
    }
    return { label: m?.bad ? 'รูปชนิดนี้ยังแสดงไม่ได้' : 'กำลังโหลดรูป' };
  }
  sels() {
    const k = this.k, s = this.s, o = s.obj;
    this.pages.forEach(p => p.el.querySelector('.sels').replaceChildren());
    const put = (rs, cls = '', color) => rs.forEach(([p, x, y, w, ht]) => this.pages[p]?.el.querySelector('.sels').append(h('i' + cls, { style: `left:${x * k}px;top:${y * k}px;width:${Math.max(w, 3) * k}px;height:${ht * k}px${color ? `;--c:#${color}` : ''}` })));
    for (const c of this.notes) put(J(this.d.rects(...c.a, ...c.b)), '.cm', c.color);
    this.hits.forEach((q, i) => put(J(this.d.rects(...q)), i === this.hit ? '.hit.cur' : '.hit'));
    if (s.sel && !this.hits.length && !o) put(J(this.d.sel_rects()));
    this.grip.hidden = !o || !!this.pen;
    if (!this.grip.hidden) {
      const [p, x, y, w, ht] = o.box, b = this.box[p];
      this.grip.className = `objbox ${o.kind}${o.straight ? ' straight' : ''}${o.wrap === 'inline' ? '' : ' free'}`;
      this.grip.style.cssText = `left:${b.x + x * k}px;top:${b.y + y * k}px;width:${w * k}px;height:${ht * k}px;rotate:${o.rot}deg`;
    }
  }
  later() { clearTimeout(this.t); if (!this.closed) this.t = setTimeout(() => { this.outline(); this.status(); this.review(); }, 400); }

  // ---- calls into the core ----
  /** A command of the core, with its answer. */
  q(name, v = {}) { return J(this.d.cmd(name, JSON.stringify(v))); }
  who() { this.q('who', { name: localStorage.reviewer || 'ผู้ใช้', date: now() }); }
  do(fn) {
    let r, ok = true;
    this.commit();
    try { if (this.s?.track) this.who(); r = fn(this.d); } catch (e) { ok = false; console.warn(e); toast(errText(e), true); }
    this.update({ change: ok, reveal: true }); this.focus();
    return r;
  }
  /** A command that changes the document. */
  run(name, v) { return this.do(() => this.q(name, v)); }
  move(fn) { try { fn(this.d); } catch (e) { toast(errText(e), true); } this.update({ reveal: true }); }

  // ---- input ----
  events() {
    const t = this.typer;
    let composing = false;
    t.addEventListener('compositionstart', () => { composing = true; this.leaveObj(); });
    const flush = () => { const v = t.value; t.value = ''; if (!v) return; if (this.canWrite()) return this.write(v); this.leaveObj(); this.do(d => d.insert(v, true)); };
    t.addEventListener('compositionend', () => { composing = false; flush(); });
    t.addEventListener('input', () => { if (!composing) flush(); });
    t.addEventListener('focus', () => { this.caret.style.visibility = ''; });
    t.addEventListener('blur', () => { this.caret.style.visibility = 'hidden'; });
    t.addEventListener('keydown', e => { if (!composing && !e.isComposing) this.key(e); });
    for (const ev of ['copy', 'cut']) t.addEventListener(ev, e => {
      e.preventDefault();
      if (!this.s.sel) return;
      e.clipboardData.setData('text/plain', this.d.copy()); e.clipboardData.setData('text/html', this.d.clip_html());
      if (ev === 'cut') this.do(d => d.delete_sel());
    });
    t.addEventListener('paste', async e => {
      e.preventDefault();
      const s = e.clipboardData.getData('text/plain');
      const img = [...e.clipboardData.files].find(f => f.type.startsWith('image/'));
      if (s) this.paste(s, e.clipboardData.getData('text/html')); else if (img) this.image(img);
    });
    this.stage.addEventListener('scroll', () => { cancelAnimationFrame(this.raf); this.raf = requestAnimationFrame(() => { this.paint(); this.status(); this.ruler.draw(); }); });
    this.stage.addEventListener('wheel', e => { if (e.ctrlKey) { e.preventDefault(); this.setZoom(this.zoom * (e.deltaY < 0 ? 1.1 : 1 / 1.1)); } }, { passive: false });
    this.stage.addEventListener('pointerdown', e => this.press(e));
    this.stage.addEventListener('contextmenu', e => { if (e.target.closest('.sedit')) return; e.preventDefault(); this.context(e); });
    this.stage.addEventListener('pointermove', e => {
      if (e.buttons || this.placing || this.painting) return;
      const o = this.s?.obj; let c = '';
      if (o && o.wrap !== 'inline') { const [p, x, y] = this.at(e), [q, a, b, w, ht] = o.box; if (p === q && x > a - 3 && x < a + w + 3 && y > b - 3 && y < b + ht + 3) c = 'move'; }
      if (this.stage.style.cursor !== c) this.stage.style.cursor = c;
    });
  }
  press(e) {
    if (e.target.closest('.sedit, .objbox b') || e.offsetX > this.stage.clientWidth && e.target === this.stage) return;
    e.preventDefault(); this.focus();
    const at = this.at(e), hitObj = () => this.q('obj_hit', { page: at[0], x: at[1], y: at[2] });
    if (e.button === 2) {
      if (hitObj()) return this.update();
      const r = this.s.sel && !this.s.obj && J(this.d.sel_rects()).some(([p, x, y, w, ht]) => p === at[0] && at[1] >= x && at[1] <= x + w && at[2] >= y && at[2] <= y + ht);
      if (!r) this.move(d => d.click(...at, false, 1)); return;
    }
    if (e.button) return;
    if (this.placing) return this.drawShape(e, at);
    // pointerdown carries no click count, so double and triple clicks are counted here.
    const l = this.last, n = l && e.timeStamp - l.t < 500 && Math.hypot(e.clientX - l.x, e.clientY - l.y) < 6 ? l.n % 3 + 1 : 1;
    this.last = { t: e.timeStamp, x: e.clientX, y: e.clientY, n };
    if (!this.painting && !e.shiftKey && hitObj()) {
      this.update();
      if (cmd(e) && this.s.link) return this.openLink();
      if (n === 2) return this.openObj();
      return this.dragObj(e, at);
    }
    if (cmd(e)) { this.move(d => d.click(...at, false, 1)); if (this.s.link) { this.openLink(); return; } }
    if (n === 2) {
      const [w, ht] = this.s.geo[at[0]], m = this.s.margins, note = this.q('note_hit', { page: at[0], y: at[2] });
      if (note) return this.noteBox(note[1], note[0]);
      if (at[1] > 0 && at[1] < w && (at[2] < Math.min(m[0], ht / 4) - 4 || at[2] > ht - Math.min(m[2], ht / 4) + 4)) return this.headFoot();
    }
    this.move(d => d.click(...at, e.shiftKey, n));
    if (n > 1) { if (this.painting) this.stage.addEventListener('pointerup', () => this.paintNow(), { once: true }); return; }
    const st = this.stage; st.setPointerCapture(e.pointerId);
    let last = e, timer;
    const drag = () => this.move(d => d.click(...this.at(last), true, 1));
    const mv = ev => {
      last = ev; drag();
      clearInterval(timer);
      const r = st.getBoundingClientRect(), dy = ev.clientY < r.top + 10 ? -24 : ev.clientY > r.bottom - 10 ? 24 : 0;
      if (dy) timer = setInterval(() => { st.scrollTop += dy; drag(); }, 40);
    };
    const up = () => { clearInterval(timer); st.removeEventListener('pointermove', mv); if (this.painting) this.paintNow(); };
    st.addEventListener('pointermove', mv);
    st.addEventListener('pointerup', up, { once: true }); st.addEventListener('pointercancel', up, { once: true });
  }
  /** Follow the pointer until it is let go: move(event), then end(moved, event). */
  follow(e, move, end) {
    e.preventDefault(); e.stopPropagation();
    const el = e.target, x0 = e.clientX, y0 = e.clientY; let moved = false;
    el.setPointerCapture(e.pointerId);
    const mv = ev => { if (!moved && Math.hypot(ev.clientX - x0, ev.clientY - y0) < 3) return; moved = true; move(ev, (ev.clientX - x0) / this.k, (ev.clientY - y0) / this.k); };
    const up = ev => { el.removeEventListener('pointermove', mv); el.removeEventListener('pointerup', up); el.removeEventListener('pointercancel', up); end(moved && ev.type === 'pointerup', ev); };
    el.addEventListener('pointermove', mv); el.addEventListener('pointerup', up); el.addEventListener('pointercancel', up);
  }

  // ---- pictures and shapes ----
  dragObj(e, at) {
    const o = this.s.obj; if (!o || o.wrap === 'inline') return;
    const [p, x, y] = o.box, k = this.k, b = this.box[p], ox = at[1] - x, oy = at[2] - y;
    this.follow(e, (ev, dx, dy) => { this.grip.style.left = b.x + (x + dx) * k + 'px'; this.grip.style.top = b.y + (y + dy) * k + 'px'; },
      (moved, ev) => { if (!moved) return this.sels(); const [q, u, v] = this.at(ev); this.run('obj_move', { page: q, x: u - ox, y: v - oy }); });
  }
  stretch(e, how) {
    const o = this.s.obj, [p, x, y, W, H] = o.box, k = this.k, b = this.box[p], a = o.rot * Math.PI / 180, cs = Math.cos(a), sn = Math.sin(a), min = o.straight ? 0 : 8;
    const sx = how.includes('e') ? 1 : how.includes('w') ? -1 : 0, sy = how.includes('s') ? 1 : how.includes('n') ? -1 : 0;
    let r;
    this.follow(e, (ev, dx, dy) => {
      const lx = dx * cs + dy * sn, ly = dy * cs - dx * sn;
      let w = Math.max(min, W + sx * lx), ht = Math.max(min, H + sy * ly);
      if (sx && sy && !o.straight && (o.kind === 'image') !== ev.shiftKey) { const f = Math.max(w / W, ht / H); w = W * f; ht = H * f; }
      // The side opposite the handle stays where it is, also when the object is turned.
      const mx = sx * (w - W) / 2, my = sy * (ht - H) / 2;
      r = { w, h: ht, x: x + W / 2 + mx * cs - my * sn - w / 2, y: y + H / 2 + mx * sn + my * cs - ht / 2 };
      Object.assign(this.grip.style, { left: b.x + r.x * k + 'px', top: b.y + r.y * k + 'px', width: w * k + 'px', height: ht * k + 'px' });
    }, moved => { if (!moved || !r) return this.sels(); const still = Math.abs(r.x - x) + Math.abs(r.y - y) < .1; this.run('obj_set', { w: r.w, h: r.h, ...(o.wrap !== 'inline' && !still && { at: [p, r.x, r.y] }) }); });
  }
  spin(e) {
    const o = this.s.obj, r = this.grip.getBoundingClientRect(), cx = r.x + r.width / 2, cy = r.y + r.height / 2; let rot = o.rot;
    this.follow(e, ev => { rot = Math.atan2(ev.clientX - cx, cy - ev.clientY) * 180 / Math.PI; const q = Math.round(rot / 15) * 15; if (ev.shiftKey || Math.abs(q - rot) < 3) rot = q; this.grip.style.rotate = rot + 'deg'; }, moved => moved ? this.run('obj_set', { rot: (rot + 360) % 360 }) : this.sels());
  }
  /** The next press on a page draws this shape. */
  startShape(v) { this.placing = v; this.el.classList.add('placing'); closePop(); this.focus(); }
  stopShape() { this.placing = null; this.el.classList.remove('placing'); this.ghost.hidden = true; }
  drawShape(e, at) {
    const v = this.placing, b = this.box[at[0]], k = this.k, g = this.ghost; let r = null, flip;
    this.follow(e, (ev, dx, dy) => {
      let [w, ht] = [Math.abs(dx), Math.abs(dy)];
      if (ev.shiftKey) { if (v.geo === 'line') { if (w > ht * 2) ht = 0; else if (ht > w * 2) w = 0; else w = ht = Math.max(w, ht); } else w = ht = Math.max(w, ht); }
      flip = [dx < 0, dy < 0]; r = { w, h: ht, x: dx < 0 ? at[1] - w : at[1], y: dy < 0 ? at[2] - ht : at[2] };
      g.hidden = false; g.style.cssText = `left:${b.x + r.x * k}px;top:${b.y + r.y * k}px;width:${w * k}px;height:${ht * k}px`;
    }, moved => {
      this.stopShape();
      if (!moved) r = null;
      this.do(d => {
        d.click(...at, false, 1);
        const line = v.geo === 'line', turn = line && r && flip[0] !== flip[1];
        // Drawn from the far end, a line keeps its arrow where the hand stopped.
        const ends = line && r && flip[0] ? { head: v.tail, tail: v.head } : {};
        return this.q('shape', { w: line ? 120 : 110, h: line ? 0 : 80, ...v, ...ends, ...(r && { w: Math.max(r.w, line ? 0 : 8), h: Math.max(r.h, line ? 0 : 8) }), ...(turn && { flip: 'v' }), at: r ? [at[0], r.x, r.y] : [at[0], at[1], at[2]] });
      });
      if (this.s.obj) this.setTab('obj');
      if (v.open) this.write();
    });
  }
  openObj() {
    const o = this.s.obj; this.setTab('obj');
    if (o?.kind === 'math') this.equationBox(); else if (this.canWrite()) this.write();
  }
  canWrite() { const o = this.s.obj; return o?.kind === 'shape' && !o.straight; }
  /** Leave the selected object so typing does not replace it. */
  leaveObj() { if (this.s.obj) { const [p, c] = this.s.b; this.move(d => d.select(p, c, p, c)); } }
  /** Type inside the selected shape. */
  write(more = '') {
    if (!this.canWrite() || this.pen) return;
    const o = this.s.obj, [p, x, y, w, ht] = o.box, k = this.k, b = this.box[p], [l, t, r, bt] = o.inset, f = o.ts;
    const ta = h('textarea.sedit', { value: more ? more : o.text, 'aria-label': 'ข้อความในรูปร่าง', style: `left:${b.x + x * k}px;top:${b.y + y * k}px;width:${w * k}px;height:${ht * k}px;padding:${t * k}px ${r * k}px ${bt * k}px ${l * k}px;font:${f.b ? 700 : 400} ${f.size * k}px "${f.font}","TH Sarabun New",Laksaman,sans-serif;color:#${f.color};text-align:${o.align};rotate:${o.rot}deg;background:${o.fill ? '#' + o.fill : '#fff'}` });
    this.pen = { ta, was: o.text };
    this.grip.hidden = true; this.inner.append(ta);
    ta.addEventListener('keydown', e => { if (e.key === 'Escape') { e.preventDefault(); this.commit(); } else if (!(cmd(e) && ['KeyS', 'KeyP'].includes(e.code))) e.stopPropagation(); });
    ta.addEventListener('blur', () => this.commit());
    ta.focus(); if (more) ta.setSelectionRange(more.length, more.length); else ta.select();
  }
  /** Take over what is being typed in a shape. */
  commit() {
    const p = this.pen; if (!p) return;
    this.pen = null; const v = p.ta.value; p.ta.remove();
    if (v !== p.was && this.s.obj) this.run('obj_set', { text: v }); else this.sels();
  }

  /** Text copied here keeps everything; HTML from elsewhere keeps what this program knows. */
  paste(text, html) {
    if (html && !this.d.clip_is(text)) {
      let v = []; try { v = readHtml(html); } catch { /* fall back to plain text */ }
      if (v.length) return this.do(d => d.paste_rich(JSON.stringify(v)));
    }
    this.do(d => d.paste(text));
  }
  /** page, x, y in points */
  at(e) {
    const r = this.inner.getBoundingClientRect(), x = e.clientX - r.left, y = e.clientY - r.top;
    let p = 0, best = Infinity;
    this.box.forEach((b, i) => { const d = Math.max(b.x - x, 0, x - b.x - b.w) + 4 * Math.max(b.y - y, 0, y - b.y - b.h); if (d < best) { best = d; p = i; } });
    return [p, (x - this.box[p].x) / this.k, (y - this.box[p].y) / this.k];
  }
  key(e) {
    const c = e.ctrlKey || e.metaKey, s = e.shiftKey, k = e.key, code = e.code, o = this.s.obj;
    if (taken(e)) return;
    // On a Mac ⌥ goes by words, ⌘ to the end of the line or the document.
    const nav = MAC ? { ArrowLeft: e.metaKey ? 'home' : e.altKey ? 'wordleft' : 'left', ArrowRight: e.metaKey ? 'end' : e.altKey ? 'wordright' : 'right', ArrowUp: e.metaKey ? 'docstart' : 'up', ArrowDown: e.metaKey ? 'docend' : 'down', Home: c ? 'docstart' : 'home', End: c ? 'docend' : 'end' }[k]
      : { ArrowLeft: c ? 'wordleft' : 'left', ArrowRight: c ? 'wordright' : 'right', ArrowUp: 'up', ArrowDown: 'down', Home: c ? 'docstart' : 'home', End: c ? 'docend' : 'end' }[k];
    let hit = true;
    if (o && o.wrap !== 'inline' && k.startsWith('Arrow') && !s) { const [p, x, y] = o.box, n = c ? 1 : 6; this.run('obj_move', { page: p, x: x + ({ ArrowLeft: -n, ArrowRight: n }[k] || 0), y: y + ({ ArrowUp: -n, ArrowDown: n }[k] || 0) }); }
    else if (nav && (MAC || !e.altKey)) this.move(d => d.nav(nav, s));
    else if (k === 'PageUp' || k === 'PageDown') { const n = Math.max(3, Math.floor(this.stage.clientHeight / (this.s.caret[3] * this.k * 1.2))); this.move(d => { for (let i = 0; i < n; i++) d.nav(k === 'PageUp' ? 'up' : 'down', s); }); }
    else if (k === 'Backspace' || k === 'Delete') this.do(d => { if (MAC && e.metaKey && !this.s.sel) d.nav(k === 'Backspace' ? 'home' : 'end', true); d.delete(k === 'Backspace', MAC ? e.altKey || e.ctrlKey : c); });
    else if (k === 'Enter' && o && !c) { if (this.canWrite()) this.write(); else { this.leaveObj(); this.do(d => d.enter()); } }
    else if (k === 'Enter') this.do(d => c ? d.special(s ? 'column' : 'page') : s ? d.special('line') : d.enter());
    else if (k === 'Tab') this.do(d => d.tab(s));
    else if (k === 'F9') this.run('update');
    else if (k === 'Escape' && (this.painting || this.placing || o)) { if (this.painting) { this.painting = false; this.el.classList.remove('paint'); this.tools(); } else if (this.placing) this.stopShape(); else this.leaveObj(); }
    else if (c && e.altKey) {
      const f = { KeyF: () => this.noteBox(false), KeyD: () => this.noteBox(true), KeyM: () => this.commentBox(), Digit1: () => this.styleBy('heading 1'), Digit2: () => this.styleBy('heading 2'), Digit3: () => this.styleBy('heading 3') }[code];
      if (f) f(); else hit = false;
    } else if (e.altKey && code === 'Equal') this.equationBox(true);
    else if (c) {
      // By physical key, so shortcuts also work while the keyboard is set to Thai.
      const f = { KeyB: () => this.flip('b', 'bold'), KeyI: () => this.flip('i', 'italic'), KeyU: () => this.flip('u', 'u'), KeyZ: () => this.do(d => d.undo(s)), KeyY: () => this.do(d => d.undo(true)), KeyA: () => this.move(d => d.select_all()),
        KeyD: () => this.fontBox(), KeyE: () => s ? this.track() : this.para({ align: 'center' }), KeyL: () => s ? this.thai('layout') : this.para({ align: 'left' }), KeyR: () => this.para({ align: 'right' }), KeyJ: () => this.para({ align: s ? 'thai' : 'justify' }), KeyG: () => this.goBox(), KeyN: s ? () => this.styleBy('normal') : null,
        Digit8: s ? () => this.marks() : null, Digit1: s ? null : () => this.para({ line: 1 }), Digit2: () => this.para({ line: 2 }), Digit5: () => this.para({ line: 1.5 }),
        KeyF: () => this.openFind(), KeyH: () => this.openFind(true), BracketRight: () => this.size(1), BracketLeft: () => this.size(-1), Period: s ? () => this.size(1) : null, Comma: s ? () => this.size(-1) : null, Equal: () => this.fm({ va: s ? (this.s.va === 1 ? 0 : 1) : this.s.va === -1 ? 0 : -1 }), Backslash: () => this.fm({ clear: true }) }[code];
      if (f) f(); else hit = false;
    } else hit = false;
    if (hit) { e.preventDefault(); e.stopPropagation(); }
  }
  /** Text settings; on a selected shape they go to the text inside it. */
  fm(p) { if (this.canWrite()) this.run('obj_set', { ts: p }); else this.do(d => d.format(JSON.stringify(p))); }
  para(p) { if (this.canWrite() && p.align) this.run('obj_set', { align: p.align }); else this.do(d => d.format_para(JSON.stringify(p))); }
  /** What the toolbar shows: the text at the caret, or the text in the selected shape. */
  get look() { const s = this.s, t = this.canWrite() && s.obj.ts; return t ? { ...s, font: t.font, size: t.size, color: t.color, bold: t.b, align: s.obj.align } : s; }
  flip(k, st) { this.fm({ [k]: !this.look[st] }); }
  size(d) { const c = this.look.size; this.fm({ size: d > 0 ? SIZES.find(x => x > c) || c + 8 : [...SIZES].reverse().find(x => x < c) || Math.max(1, c - 1) }); }
  async font(f) { closePop(); await useLocal(f); this.fm({ font: f }); }

  // ---- panes ----
  toggleSide() { this.side.hidden = !this.side.hidden; localStorage.sideDoc = this.side.hidden ? '' : '1'; this.outline(); this.update(); }
  outline() {
    if (this.side.hidden) return;
    const v = J(this.d.outline());
    this.side.replaceChildren(h('h2', {}, 'โครงเรื่อง'), ...(v.length ? v.map(([p, lv, t]) => h('button.out', { type: 'button', style: `padding-left:${8 + Math.max(0, lv - 1) * 14}px;${lv < 2 ? 'font-weight:600' : ''}`, title: t, onclick: () => { this.move(d => d.select(p, 0, p, 0)); this.scrollToCaret(); this.focus(); } }, t)) : [h('div.empty', {}, 'เลือกข้อความแล้วตั้งรูปแบบเป็น “หัวข้อ” จะเห็นโครงเรื่องที่นี่')]));
  }
  toggleReview(on = this.rev_.hidden) { this.rev_.hidden = !on; this.review(); this.update(); }
  /** Comments and tracked changes, listed beside the pages. */
  review() {
    if (this.rev_.hidden || !this.s) return;
    const go = (a, b) => { this.move(d => d.select(...a, ...b)); this.scrollToCaret(); this.focus(); }, top = this.rev_.scrollTop;
    const cs = this.s.comments ? this.q('comments') : [], ch = this.q('changes');
    const small = (ic, label, fn) => h('button.ib', { type: 'button', title: label, 'aria-label': label, onclick: e => { e.stopPropagation(); fn(); } }, icon(ic));
    const card = (color, name, date, body, tools, fn) => h('div.card', { role: 'button', tabIndex: 0, onclick: fn, onkeydown: e => { if (e.key === 'Enter' && e.target === e.currentTarget) fn(); } }, h('div.ch', {}, h('i', { style: `background:#${color}` }), h('b', {}, name || 'ไม่ระบุชื่อ'), h('small', {}, when(date)), h('span.grow'), tools), body);
    this.rev_.replaceChildren(h('h2', {}, `ข้อคิดเห็น${cs.length ? ` (${cs.length})` : ''}`),
      ...(cs.length ? cs.map(c => card(c.color, c.author, c.date, [c.quote && h('q', {}, c.quote), h('p', {}, c.text)], [small('pen', 'แก้ข้อคิดเห็น', () => this.commentBox(c)), small('trash', 'ลบข้อคิดเห็น', () => this.run('comment_del', { id: c.id }))], () => go(c.a, c.b))) : [h('div.empty', {}, 'เลือกข้อความแล้วกด “ข้อคิดเห็นใหม่” ในแท็บรีวิว')]),
      h('h2', {}, `การแก้ไขที่ติดตาม${ch.length ? ` (${ch.length})` : ''}`),
      ...(ch.length ? ch.slice(0, 200).map(c => { const pick = op => { this.move(d => d.select(c.p, c.a, c.p, c.b)); this.run('change', { op }); }; return card(c.color, c.who, c.date, h('p' + (c.kind === 2 ? '.del' : ''), {}, h('small', {}, KINDS[c.kind] + ' '), c.text), [small('check', 'ยอมรับการแก้ไขนี้', () => pick('accept')), small('x', 'ปฏิเสธการแก้ไขนี้', () => pick('reject'))], () => go([c.p, c.a], [c.p, c.b])); }) : [h('div.empty', {}, this.s.track ? 'กำลังติดตาม สิ่งที่แก้ต่อจากนี้จะขึ้นที่นี่' : 'เปิด “ติดตามการแก้ไข” แล้วทุกอย่างที่แก้จะขึ้นที่นี่')]),
      ...(ch.length > 200 ? [h('div.empty', {}, `แสดง 200 จาก ${ch.length} รายการ`)] : []));
    this.rev_.scrollTop = top;
  }
  openFind(rep) {
    const cur = this.s.sel ? this.d.copy() : '';
    let hits = [];
    this.find = findBar(this.host, {
      find: q => { hits = this.hits = J(this.d.find(q, false)); this.hit = 0; this.sels(); return hits.length; },
      go: i => { this.hit = i; this.d.select(...hits[i]); this.update({ reveal: true }); },
      clear: () => { this.hits = []; this.sels(); },
      replace: (i, w) => { if (this.s.track) this.who(); this.d.select(...hits[i]); this.d.insert(w, false); if (!w) this.d.delete_sel(); this.update({ change: true }); },
      replaceAll: (q, w) => { if (this.s.track) this.who(); const n = this.d.replace_all(q, w, false); this.update({ change: true }); return n; },
      done: () => { this.find = null; this.hits = []; this.sels(); this.focus(); },
    }, rep !== false);
    if (cur && !cur.includes('\n') && cur.length < 60) this.find.set(cur);
  }
  status() {
    if (this.app.cur !== this || !this.s) return;
    const st = J(this.d.stats()), s = this.s, y = this.stage.scrollTop + this.stage.clientHeight / 3, i = this.box.findIndex(b => b.y + b.h + GAP > y), n = (i < 0 ? s.pages - 1 : i) + 1;
    this.app.status([`หน้า ${n} จาก ${s.pages}`, s.secs > 1 && `ส่วนที่ ${s.sec + 1}`, `${st.words.toLocaleString()} คำ`, `${st.chars.toLocaleString()} ตัวอักษร`, s.track && 'กำลังติดตามการแก้ไข', ...(s.sel && !s.obj ? [(([w, c]) => `เลือก ${w.toLocaleString()} คำ ${c.toLocaleString()} ตัวอักษร`)(this.d.sel_stats())] : [])], this);
  }
  setZoom(z) {
    this.commit();
    const st = this.stage, f = (st.scrollTop + st.clientHeight / 2) / this.inner.offsetHeight;
    this.zoom = clamp(z, .1, 4); localStorage.zoomDoc = this.zoom; this.update(); st.scrollTop = f * this.inner.offsetHeight - st.clientHeight / 2; this.status();
  }
  fit() { const n = this.two && this.s.pages > 1 ? 2 : 1; this.setZoom((this.stage.clientWidth - 40 - GAP * (n - 1)) / (n * this.s.w * 96 / 72)); }
  fitPage() { this.setZoom(Math.min((this.stage.clientHeight - 2 * GAP) / (this.s.h * 96 / 72), (this.stage.clientWidth - 40) / (this.s.w * 96 / 72))); this.scrollPage(this.s.caret[0]); }
  scrollPage(i) { this.stage.scrollTop = this.box[i].y - GAP; }

  // ---- app hooks ----
  show() { this.update(); this.outline(); this.status(); this.review(); this.focus(); }
  hide() { this.commit(); }
  resized() { if (this.s) { this.ruler.key = ''; this.update(); } }
  focus() { this.typer.focus({ preventScroll: true }); }
  bytes() { return this.d.save(); }
  pdf(title) { return this.d.pdf(title); }
  close() { this.closed = true; clearTimeout(this.t); cancelAnimationFrame(this.raf); this.d.free(); this.imgs.forEach(i => i.bmp?.close()); }
  exports() { return [{ label: 'PDF', sub: 'ฝังฟอนต์ คัดลอกข้อความไทยได้', fn: () => this.app.saveCopy(this, 'pdf', () => this.pdf(this.name)) }, { label: 'ข้อความล้วน (.txt)', fn: () => this.app.saveCopy(this, 'txt', () => new TextEncoder().encode('\ufeff' + this.d.text().replace(/\n/g, '\r\n'))) }]; }
}
Object.assign(DocEd.prototype, Menus);
