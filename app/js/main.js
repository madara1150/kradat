// App shell: tabs, opening and saving, recent files, unsaved-work recovery, command search.
import { K, start, errText } from './core.js';
import { h, icon, kindIcon, menu, closePop, toast, dialog, input } from './ui.js';
import { DocEd } from './doc.js';
import { SheetEd } from './sheet.js';
import { PdfEd } from './pdf.js';
import { updates, updateCommands } from './update.js';
import { MAC, APP, taken, keys, native, revive, macApp } from './mac.js';

const $ = id => document.getElementById(id);
const TYPES = {
  docx: ['เอกสาร Word', 'application/vnd.openxmlformats-officedocument.wordprocessingml.document'], xlsx: ['ตาราง Excel', 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet'],
  pdf: ['PDF', 'application/pdf'], csv: ['CSV', 'text/csv'], txt: ['ข้อความ', 'text/plain'],
};
const OLD = { doc: 'docx', xls: 'xlsx', odt: 'docx', ods: 'xlsx', rtf: 'docx', docm: 'docx', xlsm: 'xlsx' };
const ext = n => (n.match(/\.([^.]+)$/)?.[1] || '').toLowerCase();
const base = n => n.replace(/\.[^.]+$/, '');

// ---- small store: recent files and drafts ----
const db = new Promise((ok, no) => {
  const r = indexedDB.open('kradat', 1);
  r.onupgradeneeded = () => { r.result.createObjectStore('recent', { keyPath: 'id', autoIncrement: true }); r.result.createObjectStore('drafts', { keyPath: 'id' }); };
  r.onsuccess = () => ok(r.result); r.onerror = () => no(r.error);
});
const tx = async (s, mode, f) => { const t = (await db).transaction(s, mode), q = f(t.objectStore(s)); return new Promise((ok, no) => { t.oncomplete = () => ok(q?.result); t.onerror = t.onabort = () => no(t.error); }); };
const all = async s => (await tx(s, 'readonly', o => o.getAll())).map(r => r.handle ? Object.assign(r, { handle: revive(r.handle) }) : r);

const WIN = crypto.randomUUID();
navigator.locks?.request('kradat-' + WIN, () => new Promise(() => {}));

const app = {
  eds: [], cur: null, decode: b => text(b),

  status(parts, ed) {
    if (ed !== this.cur) return;
    const z = h('button.z', { type: 'button', title: 'พอดีหน้าต่าง', onclick: () => ed.fit?.() }, Math.round(ed.zoom * 100) + '%');
    $('status').replaceChildren(...parts.filter(Boolean).map(p => h('span', { style: 'margin-right:14px' }, p)), h('span.grow'), h('button', { type: 'button', 'aria-label': 'ย่อ', onclick: () => ed.setZoom(ed.zoom / 1.15) }, '−'), z, h('button', { type: 'button', 'aria-label': 'ขยาย', onclick: () => ed.setZoom(ed.zoom * 1.15) }, '+'));
  },
  changed(ed) {
    ed.rev = (ed.rev || 0) + 1;
    if (!ed.dirty) { ed.dirty = true; this.tabs(); }
    clearTimeout(ed.draftT);
    ed.draftT = setTimeout(() => this.draft(ed), ed.kind === 'pdf' ? 6000 : 3000);
  },
  /** Returns true when the work is kept. */
  async draft(ed) {
    if (!ed.dirty || !this.eds.includes(ed)) return false;
    try { await tx('drafts', 'readwrite', o => o.put({ id: ed.id, win: WIN, name: ed.name, ext: ed.ext, time: Date.now(), bytes: ed.bytes() })); return true; } catch (e) { console.warn('เก็บฉบับร่างไม่ได้', e); return false; }
  },
  undraft(ed) { clearTimeout(ed.draftT); return tx('drafts', 'readwrite', o => o.delete(ed.id)).catch(() => {}); },

  async add(ed, o = {}) {
    Object.assign(ed, { id: crypto.randomUUID(), name: o.name || 'ไม่มีชื่อ', handle: o.handle, stamp: o.stamp, dirty: !!o.dirty });
    await ed.ready?.();
    ed.el.hidden = true; $('main').append(ed.el); this.eds.push(ed); this.show(ed);
    if (o.dirty) this.changed(ed);
  },
  show(ed) {
    closePop();
    this.cur?.hide?.();
    this.cur = ed;
    document.body.dataset.kind = ed ? ed.kind : 'home';
    this.eds.forEach(e => { e.el.hidden = e !== ed; });
    home.hidden = !!ed;
    document.title = ed ? `${ed.name} – กระดาษ` : 'กระดาษ';
    $('tools').replaceChildren(); $('status').replaceChildren();
    if (ed) { ed.buildTools($('tools')); ed.show(); } else drawHome();
    this.tabs(); this.tint();
  },
  /** The colour of the window's own frame. */
  tint() {
    const c = rgb(getComputedStyle(document.body).backgroundColor); document.querySelector('meta[name=theme-color]').content = c;
    native?.state(this.eds.some(e => e.dirty), localStorage.theme || 'auto', c);
  },
  tabs() {
    native?.state(this.eds.some(e => e.dirty));
    $('home').ariaPressed = String(!this.cur);
    $('tabs').replaceChildren(...this.eds.map(e => h('div.tab' + (e.dirty ? '.dirty' : ''), { role: 'tab', tabIndex: 0, 'aria-selected': String(e === this.cur), title: e.name + (e.dirty ? ' (ยังไม่ได้บันทึก)' : ''), onclick: () => e !== this.cur && this.show(e), onauxclick: x => x.button === 1 && this.close(e), onkeydown: x => { if (x.key === 'Enter') this.show(e); } },
      kindIcon(e.kind), h('span.n', {}, e.name), h('button.x', { type: 'button', 'aria-label': 'ปิด ' + e.name, onclick: x => { x.stopPropagation(); this.close(e); } }, icon('x')))));
  },
  async close(ed) {
    if (ed.dirty) {
      this.show(ed);
      const a = await dialog(`บันทึก “${ed.name}” ก่อนปิดไหม`, h('p', {}, 'ถ้าไม่บันทึก สิ่งที่แก้หลังการบันทึกครั้งล่าสุดจะหายไป'), [['ไม่บันทึก', 'no'], ['ยกเลิก', null], ['บันทึก', 'yes', 'primary']]);
      if (!a || a === 'yes' && !await this.save(ed)) return;
    }
    const i = this.eds.indexOf(ed); if (i < 0) return;
    this.eds.splice(i, 1); ed.dirty = false; await this.undraft(ed);
    if (this.cur === ed) { this.cur = null; this.show(this.eds[i] || this.eds[i - 1] || null); } else this.tabs();
    ed.el.remove(); ed.close();
    if (!this.eds.some(e => e.kind === 'pdf')) K.pdf_clear();
  },

  // ---- files ----
  pick(accept, multiple) {
    if (native) return native.pick(accept, multiple).catch(e => { toast(errText(e), true); return multiple ? [] : null; });
    return new Promise(ok => { const i = h('input', { type: 'file', accept, multiple }); i.onchange = () => ok(multiple ? [...i.files] : i.files[0]); i.oncancel = () => ok(multiple ? [] : null); i.click(); });
  },
  create(kind) {
    try { return this.add(kind === 'doc' ? new DocEd(this, K.Doc.blank()) : new SheetEd(this, K.Sheet.blank()), { name: this.fresh(kind === 'doc' ? 'เอกสารใหม่' : 'ตารางใหม่') }); } catch (e) { toast(errText(e), true); }
  },
  fresh(n) { let s = n, i = 2; while (this.eds.some(e => e.name === s)) s = `${n} ${i++}`; return s; },
  async open() {
    if (!window.showOpenFilePicker) { for (const f of await this.pick('.docx,.xlsx,.pdf,.csv,.txt', true)) await this.openFile(f); return; }
    const hs = await showOpenFilePicker({ multiple: true, types: [{ description: 'เอกสาร ตาราง และ PDF', accept: Object.fromEntries(Object.entries(TYPES).map(([e, t]) => [t[1], ['.' + e]])) }] }).catch(e => { if (e.name !== 'AbortError') toast(errText(e), true); return []; });
    for (const x of hs) await this.openHandle(x);
  },
  async openHandle(x) {
    for (const e of this.eds) if (e.handle && await e.handle.isSameEntry(x)) return this.show(e);
    try { await this.openFile(await x.getFile(), x); } catch (e) { toast(e.name === 'NotFoundError' ? 'ไม่พบไฟล์นี้แล้ว อาจถูกย้ายหรือลบไป' : errText(e), true); }
  },
  async openFile(f, handle) {
    const x = ext(f.name);
    if (OLD[x]) return toast(`ยังเปิดไฟล์ .${x} ไม่ได้ ให้บันทึกเป็น .${OLD[x]} จากโปรแกรมเดิมก่อน`, true);
    if (!TYPES[x]) return toast('เปิดได้เฉพาะ .docx .xlsx .csv .txt และ .pdf', true);
    document.body.style.cursor = 'progress';
    try {
      const bytes = new Uint8Array(await f.arrayBuffer());
      const ed = await this.make(x, bytes, base(f.name));
      if (!ed) return;
      // A text or CSV file opened here is saved as .docx / .xlsx, so its handle is not kept.
      await this.add(ed, { name: base(f.name), handle: ed.ext === x ? handle : null, stamp: f.lastModified });
      if (handle) this.remember(f.name, handle);
    } catch (e) { console.error(e); toast(`เปิด “${f.name}” ไม่ได้: ${errText(e)}`, true); } finally { document.body.style.cursor = ''; }
  },
  async make(x, bytes, name) {
    if (x === 'docx') return new DocEd(this, K.Doc.open(bytes));
    if (x === 'txt') return new DocEd(this, K.Doc.from_text(text(bytes)));
    if (x === 'xlsx') return new SheetEd(this, K.Sheet.open(bytes, name));
    if (x === 'csv') return new SheetEd(this, K.Sheet.open_csv(text(bytes)));
    return PdfEd.open(this, bytes);
  },
  async remember(name, handle) {
    try {
      for (const r of await all('recent')) if (await r.handle.isSameEntry(handle)) await tx('recent', 'readwrite', o => o.delete(r.id));
      await tx('recent', 'readwrite', o => o.add({ name, handle, time: Date.now() }));
      const v = (await all('recent')).sort((a, b) => b.time - a.time);
      for (const r of v.slice(30)) await tx('recent', 'readwrite', o => o.delete(r.id));
    } catch (e) { console.warn(e); }
  },
  async write(handle, bytes) { const w = await handle.createWritable(); try { await w.write(bytes); await w.close(); } catch (e) { await w.abort().catch(() => {}); throw e; } },
  async askWhere(name, x) {
    if (!window.showSaveFilePicker) return 'download';
    return showSaveFilePicker({ suggestedName: `${name}.${x}`, types: [{ description: TYPES[x][0], accept: { [TYPES[x][1]]: ['.' + x] } }] }).catch(e => { if (e.name !== 'AbortError') throw e; return null; });
  },
  download(name, bytes, type) { const u = URL.createObjectURL(new Blob([bytes], { type })); h('a', { href: u, download: name }).click(); setTimeout(() => URL.revokeObjectURL(u), 60000); },
  /** Returns true when the file is really written. */
  async save(ed, as) {
    if (!ed || ed.saving) return false;
    ed.saving = true;
    try {
      ed.commit?.();
      let t = as || ed.copyOnly ? null : ed.handle;
      if (t && await t.queryPermission?.({ mode: 'readwrite' }) !== 'granted' && await t.requestPermission({ mode: 'readwrite' }) !== 'granted') { toast('ยังไม่ได้รับอนุญาตให้บันทึกทับไฟล์นี้', true); return false; }
      if (t) {
        const f = await t.getFile().catch(() => null);
        if (f && ed.stamp && f.lastModified !== ed.stamp && f.size && !await dialog('ไฟล์นี้ถูกแก้จากที่อื่น', h('p', {}, 'หลังจากเปิดไว้ที่นี่ มีโปรแกรมอื่นบันทึกไฟล์นี้ใหม่ ถ้าบันทึกทับ สิ่งที่แก้จากที่อื่นจะหายไป'), [['ยกเลิก', null], ['บันทึกทับ', true, 'danger']])) return false;
      } else t = await this.askWhere(ed.name + (ed.copyOnly && !as ? ' (สำเนา)' : ''), ed.ext);
      if (!t) return false;
      const rev = ed.rev, bytes = ed.bytes();
      if (t === 'download') this.download(`${ed.name}.${ed.ext}`, bytes, TYPES[ed.ext][1]);
      else {
        await this.write(t, bytes);
        ed.handle = t; ed.copyOnly = false; ed.name = base(t.name); ed.stamp = (await t.getFile()).lastModified;
        this.remember(t.name, t);
      }
      ed.saved?.();
      if (ed.rev === rev) { ed.dirty = false; this.undraft(ed); }
      this.tabs(); document.title = `${ed.name} – กระดาษ`;
      toast('บันทึกแล้ว');
      return true;
    } catch (e) { console.error(e); toast('บันทึกไม่สำเร็จ: ' + errText(e), true); return false; } finally { ed.saving = false; ed.focus?.(); }
  },
  async saveCopy(ed, x, make, name = ed.name) {
    try {
      ed.commit?.();
      const t = await this.askWhere(name, x); if (!t) return;
      const b = make();
      if (t === 'download') this.download(`${name}.${x}`, b, TYPES[x][1]); else await this.write(t, b);
      toast(`ส่งออกเป็น ${x.toUpperCase()} แล้ว`);
    } catch (e) { toast('ส่งออกไม่สำเร็จ: ' + errText(e), true); }
  },
  print(ed) {
    try {
      ed.commit?.();
      if (native) return void native.print(ed.pdf(ed.name), ed.name).catch(e => toast('พิมพ์ไม่ได้: ' + errText(e), true));
      const u = URL.createObjectURL(new Blob([ed.pdf(ed.name)], { type: 'application/pdf' }));
      document.querySelector('iframe.pr')?.remove();
      const f = h('iframe.pr', { src: u, style: 'position:fixed;right:0;bottom:0;width:1px;height:1px;border:0;opacity:0' });
      f.onload = () => setTimeout(() => { try { f.contentWindow.focus(); f.contentWindow.print(); } catch { window.open(u); } }, 300);
      document.body.append(f);
    } catch (e) { toast('พิมพ์ไม่ได้: ' + errText(e), true); }
  },
};
const text = b => { try { return new TextDecoder('utf-8', { fatal: true }).decode(b); } catch { return new TextDecoder('windows-874').decode(b); } };
const rgb = c => { const x = h('canvas', { width: 1, height: 1 }).getContext('2d'); x.fillStyle = c; x.fillRect(0, 0, 1, 1); return '#' + [...x.getImageData(0, 0, 1, 1).data].slice(0, 3).map(v => v.toString(16).padStart(2, '0')).join(''); };

// ---- start page ----
const home = h('section.homep', { 'aria-label': 'หน้าแรก' });
const ago = t => { const d = new Date(t), n = new Date(), day = Math.round((new Date(n.toDateString()) - new Date(d.toDateString())) / 864e5), hm = d.toLocaleTimeString('th-TH', { hour: '2-digit', minute: '2-digit' }); return day === 0 ? `วันนี้ ${hm}` : day === 1 ? `เมื่อวาน ${hm}` : d.toLocaleDateString('th-TH', { day: 'numeric', month: 'short', year: 'numeric' }); };
const kindOf = n => ({ docx: 'doc', txt: 'doc', xlsx: 'sheet', csv: 'sheet', pdf: 'pdf' }[ext(n)] || 'doc');
function art(kind) {
  const L = { doc: ['M22 26h40', 'M22 40h56M22 49h56M22 58h56M22 67h34', 'M22 84h56M22 93h56M22 102h44'], sheet: ['M14 24h72v84h-72zM14 24h72', 'M14 38h72M14 52h72M14 66h72M14 80h72M14 94h72M38 24v84M62 24v84', 'M43 45h13M43 59h13M67 45h13M67 73h13M43 87h13'], open: ['M30 58h14l5 6h22v26h-41z', '', 'M50 28v18M43 39l7 8 7-8'], pdf: ['M22 28h36', 'M22 44h56M22 53h56M22 71h56M22 80h30', 'M54 96c6-14 12-14 10-4s-2 10 4 4 5-2 12 0'] }[kind];
  const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), hue = { doc: 262, sheet: 158, pdf: 25, open: 262 }[kind];
  s.setAttribute('viewBox', '0 0 100 130'); s.setAttribute('class', 'pg'); s.setAttribute('aria-hidden', 'true');
  L.forEach((d, i) => { const p = document.createElementNS(s.namespaceURI, 'path'); p.setAttribute('d', d); p.setAttribute('fill', 'none'); p.setAttribute('stroke-linecap', 'round'); p.setAttribute('stroke-linejoin', 'round'); p.setAttribute('stroke', i === 1 ? `oklch(86% .02 ${hue})` : `oklch(${i ? 62 : 48}% .15 ${hue})`); p.setAttribute('stroke-width', [3, 2, 2.6][i]); s.append(p); });
  return s;
}
async function drawHome() {
  const st = (k, t, d, fn) => h('button.start', { type: 'button', onclick: fn }, art(k), h('span', {}, h('b', {}, t), h('small', {}, d)));
  const [rec, dr] = await Promise.all([all('recent'), orphans()]).catch(() => [[], []]);
  rec.sort((a, b) => b.time - a.time);
  home.replaceChildren(h('div.in', {}, h('h1', {}, 'เริ่มงานใหม่'),
    h('div.starts', {}, st('doc', 'เอกสาร', 'จดหมาย รายงาน (.docx)', () => app.create('doc')), st('sheet', 'ตาราง', 'คำนวณ บัญชี (.xlsx)', () => app.create('sheet')), st('pdf', 'แก้ไข PDF', 'แก้ข้อความ เซ็น รวมไฟล์', async () => { if (!window.showOpenFilePicker) return app.open(); const [x] = await showOpenFilePicker({ types: [{ description: 'PDF', accept: { 'application/pdf': ['.pdf'] } }] }).catch(() => []); if (x) app.openHandle(x); }), st('open', 'เปิดไฟล์', 'หรือลากไฟล์มาวางที่นี่', () => app.open())),
    dr.length > 0 && [h('div.rh', {}, h('h2', {}, 'งานที่ยังไม่ได้บันทึก')), h('div', { style: 'margin-bottom:28px' }, dr.map(d => h('div.rec', {}, kindIcon(kindOf('.' + d.ext)), h('span', {}, d.name, h('div.t', {}, 'กู้คืนได้ แก้ล่าสุด ' + ago(d.time))), h('button.btn', { type: 'button', onclick: () => recover(d) }, 'กู้คืน'), h('button.ib', { type: 'button', 'aria-label': 'ทิ้งฉบับร่าง ' + d.name, onclick: async () => { if (await dialog(`ทิ้งฉบับร่าง “${d.name}” ไหม`, h('p', {}, 'ฉบับร่างนี้จะถูกลบถาวร'), [['ยกเลิก', null], ['ทิ้ง', true, 'danger']])) { await tx('drafts', 'readwrite', o => o.delete(d.id)); drawHome(); } } }, icon('trash')))))],
    h('div.rh', {}, h('h2', {}, 'ไฟล์ล่าสุด')),
    rec.length ? rec.map(r => h('div.rec', { role: 'button', tabIndex: 0, onclick: () => reopen(r), onkeydown: e => { if (e.key === 'Enter') reopen(r); } }, kindIcon(kindOf(r.name)), h('span', {}, r.name), h('span.t', {}, ago(r.time)), h('button.ib', { type: 'button', 'aria-label': `เอา ${r.name} ออกจากรายการ`, title: 'เอาออกจากรายการ (ไม่ลบไฟล์)', onclick: async e => { e.stopPropagation(); await tx('recent', 'readwrite', o => o.delete(r.id)); drawHome(); } }, icon('x')))) : h('p', { style: 'color:var(--mute);margin:4px 0' }, 'ไฟล์ที่เปิดหรือบันทึกจะอยู่ตรงนี้')));
}
async function reopen(r) { if (await r.handle.requestPermission({ mode: 'read' }) === 'granted') app.openHandle(r.handle); }
async function orphans() {
  const live = new Set(((await navigator.locks?.query())?.held || []).map(l => l.name));
  return (await all('drafts')).filter(d => !live.has('kradat-' + d.win)).sort((a, b) => b.time - a.time);
}
async function recover(d) {
  try { const ed = await app.make(d.ext, d.bytes, d.name); await app.add(ed, { name: d.name + ' (กู้คืน)', dirty: true }); await app.draft(ed); await tx('drafts', 'readwrite', o => o.delete(d.id)); } catch (e) { toast('กู้คืนไม่ได้: ' + errText(e), true); }
}

// ---- command search ----
function theme(t) { localStorage.theme = t; applyTheme(); }
const dark = matchMedia('(prefers-color-scheme: dark)');
function applyTheme() { const t = localStorage.theme || 'auto'; document.documentElement.dataset.theme = t === 'auto' ? (dark.matches ? 'dark' : 'light') : t; app.cur?.resized?.(); app.tint(); }
dark.addEventListener('change', applyTheme);
function commands() {
  const e = app.cur, c = (label, fn, key) => ({ label, fn, key });
  return [...(e ? [c('บันทึก', () => app.save(e), 'Ctrl+S'), c('บันทึกเป็น', () => app.save(e, true), 'Ctrl+Shift+S'), c('พิมพ์', () => app.print(e), 'Ctrl+P'), ...e.exports().map(x => c('ส่งออก: ' + x.label, x.fn)), ...e.commands()] : []),
    c('เปิดไฟล์', () => app.open(), 'Ctrl+O'), c('เอกสารใหม่', () => app.create('doc')), c('ตารางใหม่', () => app.create('sheet')), c('ธีมสว่าง', () => theme('light')), c('ธีมมืด', () => theme('dark')), c('ธีมตามเครื่อง', () => theme('auto')), ...updateCommands(), ...app.eds.map(x => c('ไปที่: ' + x.name, () => app.show(x)))];
}
function palette() {
  if (document.querySelector('dialog')) return;
  const cs = commands(), list = h('div.list', { role: 'listbox' }), norm = s => s.toLowerCase().replace(/\s+/g, '');
  let i = 0, v = [];
  const run = n => { const c = v[n]; if (c) { d.close(); c.fn(); } };
  const mark = () => [...list.children].forEach((b, n) => { b.classList.toggle('cur', n === i); if (n === i) b.scrollIntoView({ block: 'nearest' }); });
  const fill = () => {
    // The query also counts when it was typed with the keyboard in the other language.
    const a = norm(q.value), b = norm(K.thai_tool('layout', q.value));
    v = cs.filter(c => { const l = norm(c.label); return l.includes(a) || b && l.includes(b); }); i = 0;
    list.replaceChildren(...(v.length ? v.map((c, n) => h('button.mi', { type: 'button', role: 'option', onclick: () => run(n) }, c.label, c.key && h('span.r', {}, keys(c.key)))) : [h('div', { style: 'padding:12px;color:var(--mute)' }, 'ไม่พบคำสั่งนี้')])); mark();
  };
  const q = h('input', { placeholder: 'พิมพ์ชื่อคำสั่ง เช่น เลขไทย ตาราง ส่งออก', 'aria-label': 'ค้นหาคำสั่ง', oninput: fill, onkeydown: e => {
    e.stopPropagation();
    if (e.key === 'Enter') { e.preventDefault(); run(i); } else if (e.key.startsWith('Arrow') && (e.key.endsWith('Down') || e.key.endsWith('Up'))) { e.preventDefault(); i = (i + (e.key.endsWith('Down') ? 1 : -1) + v.length) % (v.length || 1); mark(); }
  } });
  const d = h('dialog.pal', { onclick: e => { if (e.target === d) d.close(); }, onclose: () => { d.remove(); app.cur?.focus?.(); } }, q, list);
  document.body.append(d); fill(); d.showModal(); q.focus();
}

// ---- wiring ----
const newMenu = a => menu(a, [{ label: 'เอกสารใหม่', fn: () => app.create('doc') }, { label: 'ตารางใหม่', fn: () => app.create('sheet') }, '-', { label: 'เปิดไฟล์', ic: 'folder', key: 'Ctrl+O', fn: () => app.open() }]);
function wire() {
  $('home').append(icon('home')); $('new').append(icon('plus')); $('cmd').firstElementChild.append(icon('search'));
  $('home').onclick = () => app.show(null); $('new').onclick = () => newMenu($('new')); $('cmd').onclick = palette;
  $('save').onclick = () => app.save(app.cur);
  $('share').onclick = () => { const e = app.cur; menu($('share'), [...e.exports().map(x => ({ ic: 'dl', ...x })), '-', { label: 'บันทึกเป็น', key: 'Ctrl+Shift+S', fn: () => app.save(e, true) }, { label: 'พิมพ์', ic: 'print', key: 'Ctrl+P', fn: () => app.print(e) }]); };
  addEventListener('keydown', e => {
    if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
    // ⌃K, ⌃F, ⌃O and ⌃P move the caret on a Mac.
    if (MAC && !e.metaKey || taken(e)) return;
    const f = { KeyS: () => app.save(app.cur, e.shiftKey), KeyO: () => app.open(), KeyP: () => app.cur && app.print(app.cur), KeyK: palette, KeyF: () => app.cur?.openFind?.(true) }[e.code];
    if (f && !(e.code !== 'KeyK' && document.querySelector('dialog'))) { e.preventDefault(); f(); }
  });
  addEventListener('resize', () => app.cur?.resized?.());
  if (MAC) {
    $('cmd').querySelector('kbd').textContent = '⌘ K';
    // Safari and the Mac program tell of a pinch this way; Edge and Chrome send a wheel with Ctrl.
    let z = 1; addEventListener('gesturestart', e => { e.preventDefault(); z = app.cur?.zoom; }); addEventListener('gesturechange', e => { e.preventDefault(); app.cur?.setZoom(z * e.scale); });
  }
  // A click beside the buttons keeps the typing place in the text.
  $('tools').addEventListener('pointerdown', e => { if (!e.target.closest('button,input,select')) e.preventDefault(); });
  addEventListener('beforeunload', e => { if (app.eds.some(x => x.dirty)) { app.eds.forEach(x => x.dirty && app.draft(x)); e.preventDefault(); } });
  addEventListener('dragover', e => { if (e.dataTransfer?.types.includes('Files')) { e.preventDefault(); $('main').classList.add('drop'); } });
  addEventListener('dragleave', e => { if (!e.relatedTarget) $('main').classList.remove('drop'); });
  addEventListener('drop', async e => {
    $('main').classList.remove('drop');
    if (!e.dataTransfer?.files.length) return;
    e.preventDefault();
    const list = [...e.dataTransfer.items].filter(i => i.kind === 'file').map(i => [i.getAsFile(), i.getAsFileSystemHandle?.()]);
    for (const [f, p] of list) {
      if (f.type.startsWith('image/') && app.cur?.image) { app.cur.image(f); continue; }
      const x = await p?.catch(() => null);
      if (x?.kind === 'file') await app.openHandle(x); else await app.openFile(f);
    }
  });
  addEventListener('error', e => toast('เกิดข้อผิดพลาด: ' + (e.message || ''), true));
  window.launchQueue?.setConsumer(async p => { for (const f of p.files || []) await app.openHandle(f); });
}

$('main').append(home, h('p', { id: 'load', style: 'position:absolute;inset:0;display:grid;place-items:center;margin:0;color:var(--mute)' }, 'กำลังเปิดกระดาษ'));
home.hidden = true;
applyTheme();
try {
  await start();
  $('load').remove(); wire(); app.show(null);
  window.kradat = app; updates(app, $('up')); if (APP) macApp(app, { find: () => app.cur?.openFind?.(true), palette });
  if ('serviceWorker' in navigator && !APP) navigator.serviceWorker.register('sw.js').then(async () => {
    // Files of the first visit were loaded before the worker was there: store them now.
    const c = await caches.open('kradat'), have = new Set((await c.keys()).map(r => r.url));
    const used = [new URL('./', location).href, ...performance.getEntriesByType('resource').map(r => r.name).filter(u => u.startsWith(location.origin) && !u.startsWith(location.origin + '/update'))];
    await c.addAll([...new Set(used)].filter(u => !have.has(u)));
  }).catch(e => console.warn('เก็บไว้ใช้ออฟไลน์ไม่ได้', e));
} catch (e) { console.error(e); $('load').textContent = 'เปิดโปรแกรมไม่สำเร็จ: ' + errText(e); }
