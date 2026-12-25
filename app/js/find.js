// Find bar shared by the three editors.
import { h, tb, input, toast } from './ui.js';

/** o: {find(q, on) -> count, go(i), clear(), replace?(i, w), replaceAll?(q, w), opts?: [[key, label]]} */
export function findBar(host, o, withReplace) {
  host.querySelector('.find')?.remove();
  let n = 0, at = 0;
  const q = input('', { placeholder: 'ค้นหาในไฟล์นี้', 'aria-label': 'คำค้น' }), c = h('span.c');
  const on = {}, more = o.opts && h('div.opt', {}, o.opts.map(([k, l]) => h('label.ck', {}, h('input', { type: 'checkbox', onchange: e => { on[k] = e.target.checked; run(); } }), l)));
  const r = input('', { placeholder: 'แทนที่ด้วย', 'aria-label': 'แทนที่ด้วย' });
  const show = () => { c.textContent = q.value ? (n ? `${at + 1} / ${n}` : 'ไม่พบ') : ''; };
  const run = keep => { n = q.value ? o.find(q.value, on) : (o.clear(), 0); at = keep ? Math.min(at, Math.max(0, n - 1)) : 0; if (n) o.go(at); show(); };
  const step = d => { if (n) { at = (at + d + n) % n; o.go(at); show(); } };
  const close = () => { o.clear(); bar.remove(); o.done?.(); };
  q.addEventListener('input', () => run());
  const bar = h('div.find', { role: 'search', onkeydown: e => {
    e.stopPropagation();
    if (e.key === 'Escape') close();
    if (e.key === 'Enter' && e.target === q) { e.preventDefault(); step(e.shiftKey ? -1 : 1); }
    if (e.key === 'Enter' && e.target === r) { e.preventDefault(); one(); }
  }, onpointerdown: e => e.stopPropagation() },
  h('div.row', {}, q, c, tb('up', 'ก่อนหน้า', () => step(-1)), tb('down', 'ถัดไป', () => step(1)), tb('x', 'ปิด', close)));
  const one = () => { if (n) { o.replace(at, r.value); run(true); } };
  if (o.replace && withReplace) bar.append(h('div.row', {}, r, h('button.btn', { type: 'button', onclick: one }, 'แทนที่'), h('button.btn', { type: 'button', onclick: () => { if (!q.value) return; const k = o.replaceAll(q.value, r.value); toast(k ? `แทนที่แล้ว ${k} จุด` : 'ไม่พบคำนี้'); run(); } }, 'ทั้งหมด')));
  if (more) bar.append(more);
  host.append(bar);
  q.focus();
  return { close, set: s => { q.value = s; q.select(); run(); } };
}
