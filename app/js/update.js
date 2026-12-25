// The update button. The small server on this computer looks for new versions; without it (or with server.mjs) nothing is shown.
import { h, dialog, toast } from './ui.js';

const SITE = 'https://github.com/madara1150/kradat/releases/', wait = t => new Promise(r => setTimeout(r, t));
const ask = async (path = '', method = 'GET') => { const r = await fetch('/update' + path, { method, headers: { 'X-Kradat': '1' }, cache: 'no-store' }); if (!r.ok) throw Error(r.status); return r.json(); };
const mb = n => (n / 1048576).toFixed(1);
let app, button, found, timer;

export function updates(a, b) {
  app = a; button = b; button.onclick = () => found && update(found);
  const v = sessionStorage.updated; if (v) { delete sessionStorage.updated; toast(`อัปเดตเป็นรุ่น ${v} แล้ว`); }
  watch();
}
/** Asking every ten minutes also keeps the server awake while a window is open. */
function watch() { clearInterval(timer); if (localStorage.update === 'off') return; look(); timer = setInterval(look, 6e5); }
async function look() { try { show(await ask()); } catch { /* no server now */ } }
function show(u) { found = u.next ? u : null; button.hidden = !found; if (found) { button.textContent = 'อัปเดต ' + u.next; button.title = `มีกระดาษรุ่น ${u.next} ให้อัปเดต`; } }

export const updateCommands = () => [
  { label: 'เช็กรุ่นใหม่ตอนนี้', fn: async () => {
    try { const u = await ask('/now'); show(u); if (found) return update(found); toast(u.known ? `ใช้รุ่นล่าสุดอยู่แล้ว (${u.now})` : 'เช็กรุ่นใหม่ไม่ได้ ตรวจอินเทอร์เน็ตแล้วลองอีกครั้ง', !u.known); } catch { toast('เช็กรุ่นใหม่ได้เมื่อเปิดจากโปรแกรมที่ติดตั้งไว้ ปิดหน้าต่างนี้แล้วเปิดกระดาษอีกครั้ง', true); }
  } },
  localStorage.update === 'off' ? { label: 'เปิดการเช็กรุ่นใหม่เอง', fn: () => { delete localStorage.update; watch(); toast('จะเช็กรุ่นใหม่ให้เอง'); } } : { label: 'ปิดการเช็กรุ่นใหม่เอง', fn: () => { localStorage.update = 'off'; watch(); show({}); toast('จะไม่เช็กรุ่นใหม่เอง'); } },
];

/** One press does it all: download, keep unsaved work, install, open again. */
async function update(u) {
  if (document.querySelector('dialog')) return;
  const bar = h('progress', { max: u.size, value: 0, 'aria-label': 'ความคืบหน้า' }), say = h('p', { role: 'status' }, 'กำลังเริ่มโหลด'), stop = h('button.btn', { type: 'button', onclick: () => d.close() }, 'ยกเลิก');
  let off = false, sure = false;
  const d = h('dialog.up', { oncancel: e => { if (sure) e.preventDefault(); }, onclose: () => { off = true; d.remove(); } }, h('h2', {}, `กำลังอัปเดตเป็นรุ่น ${u.next}`), say, bar,
    app.eds.length > 0 && h('p.up-n', {}, 'หน้าต่างนี้จะเปิดใหม่เมื่อเสร็จ งานที่ยังไม่ได้บันทึกจะเก็บไว้ให้กู้คืนที่หน้าแรก'), h('a', { href: SITE + 'tag/v' + u.next, target: '_blank', rel: 'noopener' }, 'ดูว่ามีอะไรใหม่'), h('div.end', {}, stop));
  document.body.append(d); d.showModal();
  try {
    let s = await ask('/get', 'POST');
    while (s.state === 'loading') { bar.value = s.done; say.textContent = `โหลดแล้ว ${mb(s.done)} จาก ${mb(u.size)} MB`; await wait(250); if (off) return; s = await ask(); }
    if (off) return;
    if (s.state !== 'ready') throw s.error || 'โหลดตัวติดตั้งไม่สำเร็จ ลองอีกครั้ง';
    sure = true; stop.disabled = true; bar.removeAttribute('value'); say.textContent = 'กำลังเก็บงานที่ยังไม่ได้บันทึก';
    for (const e of app.eds) { e.commit?.(); if (e.dirty && !await app.draft(e)) throw `เก็บงาน “${e.name}” ไว้ไม่ได้ จึงยังไม่อัปเดต บันทึกไฟล์นี้ก่อนแล้วลองอีกครั้ง`; }
    say.textContent = 'กำลังติดตั้ง หน้าต่างนี้จะเปิดใหม่เอง';
    s = await ask('/run', 'POST'); if (s.state !== 'running') throw s.error || 'เปิดตัวติดตั้งไม่สำเร็จ';
    // The server goes away during the installation and comes back as the new version, or as the old one when it failed.
    let gone = false;
    for (let i = 0; i < 600; i++) {
      await wait(500); s = await ask().catch(() => null);
      if (!s) gone = true;
      else if (s.now === u.next) { sessionStorage.updated = u.next; app.eds.forEach(e => { e.dirty = false; }); location.reload(); return; }
      else if (gone || s.state !== 'running') throw 'ติดตั้งไม่สำเร็จ ดูสาเหตุในหน้าต่างติดตั้ง โปรแกรมรุ่นเดิมยังใช้ได้';
    }
    throw 'ติดตั้งนานผิดปกติ ปิดกระดาษแล้วเปิดใหม่ หรือโหลดตัวติดตั้งจากหน้าเว็บ';
  } catch (e) {
    if (off) return;
    const why = typeof e === 'string' ? e : 'ติดต่อโปรแกรมไม่ได้ ปิดหน้าต่างนี้แล้วเปิดกระดาษอีกครั้ง';
    d.close();
    dialog('ยังไม่ได้อัปเดต', [h('p', {}, why), h('a', { href: SITE + 'latest', target: '_blank', rel: 'noopener' }, 'เปิดหน้าดาวน์โหลด')]);
  }
}
