// Runs the app in real Edge (hidden, with its own empty profile): editing, installed fonts, and opening with the server off.
// node test/edge.mjs <empty folder for the profile>
import { spawn } from 'node:child_process';
import { existsSync } from 'node:fs';
import assert from 'node:assert/strict';
const root = new URL('../', import.meta.url), URL_ = 'http://127.0.0.1:4817/', wait = t => new Promise(r => setTimeout(r, t));
const srv = spawn(process.execPath, [new URL('server.mjs', root).pathname.slice(1)], { stdio: 'inherit' });
const exe = [process.env['ProgramFiles(x86)'], process.env.ProgramFiles].map(p => p + '\\Microsoft\\Edge\\Application\\msedge.exe').find(existsSync);
const edge = spawn(exe, ['--headless=new', '--no-first-run', '--remote-debugging-port=9333', '--window-size=1300,850', '--user-data-dir=' + process.argv[2], 'about:blank'], { stdio: 'ignore' });
let ws, n = 0; const wt = new Map(), errs = [], warns = [];
const cmd = (method, params = {}) => new Promise((ok, no) => { const id = ++n; wt.set(id, [ok, no]); ws.send(JSON.stringify({ id, method, params })); });
const run = async f => { const r = await cmd('Runtime.evaluate', { expression: `(${f})()`, awaitPromise: true, returnByValue: true, userGesture: true }); if (r.exceptionDetails) throw Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text); return r.result.value; };
const ready = async () => { for (let i = 0; i < 80; i++) { if (await run(() => !!window.kradat).catch(() => 0)) return; await wait(100); } throw Error('the app did not start'); };
try {
  let t; for (let i = 0; i < 60 && !t; i++) { await wait(150); t = (await fetch('http://127.0.0.1:9333/json').then(r => r.json()).catch(() => [])).find(x => x.type === 'page'); }
  ws = new WebSocket(t.webSocketDebuggerUrl); await new Promise(r => { ws.onopen = r; });
  ws.onmessage = e => { const m = JSON.parse(e.data); if (m.id) { const [ok, no] = wt.get(m.id); m.error ? no(Error(m.error.message)) : ok(m.result); } else if (m.method === 'Runtime.consoleAPICalled' && m.params.type === 'warning') warns.push(m.params.args.map(a => a.value || a.description).join(' ')); else if (m.method === 'Runtime.exceptionThrown') errs.push(m.params.exceptionDetails.exception?.description); };
  await cmd('Runtime.enable'); await cmd('Page.enable'); await cmd('Browser.grantPermissions', { permissions: ['localFonts'], origin: URL_.slice(0, -1) });
  await cmd('Page.navigate', { url: URL_ }); await ready();
  console.log('fonts', await run(async () => {
    await kradat.create('doc'); const e = kradat.cur, b = JSON.parse(e.d.state()).font; await e.ready();
    await e.font('Angsana New'); e.do(d => d.insert('ภาษาไทย', false)); const c = await import('./js/core.js'); const pdf = new TextDecoder('latin1').decode(e.d.pdf('t'));
    return [b, c.localFamilies().length, c.isReal('Angsana New'), /AngsanaNew|Angsana/.test(pdf)].join(' | ');
  }));
  // Real clicks and keys: select the line, open the size box, type a size, press Enter.
  const at = f => run(f), click = async ([x, y], n = 1) => { for (let c = 1; c <= n; c++) for (const type of ['mousePressed', 'mouseReleased']) await cmd('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: c }); };
  await run(async () => { await kradat.create('doc'); kradat.cur.do(d => d.insert('ขนาดอักษร', false)); });
  await click(await at(() => { const r = kradat.cur.caret.getBoundingClientRect(); return [r.x - 8, r.y + r.height / 2]; }), 3);
  await click(await at(() => { const r = kradat.cur.b.size.getBoundingClientRect(); return [r.x + 10, r.y + 10]; })); await wait(150);
  await cmd('Input.insertText', { text: '40' });
  for (const type of ['keyDown', 'keyUp']) await cmd('Input.dispatchKeyEvent', { type, key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, text: type === 'keyDown' ? '\r' : undefined });
  assert.deepEqual(await run(() => [kradat.cur.s.size, kradat.cur.d.text()]), [40, 'ขนาดอักษร']); console.log('size by hand ok');
  const app = await cmd('Page.getAppManifest'); assert.deepEqual(app.errors, []); const inst = await cmd('Page.getInstallabilityErrors'); console.log('install problems', JSON.stringify(inst.installabilityErrors));
  await run(async () => { await navigator.serviceWorker.ready; for (let i = 0; i < 100 && (await (await caches.open('kradat')).keys()).length < 45; i++) await new Promise(r => setTimeout(r, 100)); kradat.eds.forEach(e => { e.dirty = false; }); });
  const kept = await run(async () => { const k = (await (await caches.open('kradat')).keys()).map(r => new URL(r.url).pathname); return [k.includes('/') && k.includes('/js/main.js') && k.includes('/js/update.js') && k.some(u => u.endsWith('.wasm')), k.some(u => u.startsWith('/update'))]; });
  assert.deepEqual(kept, [true, false]); assert.ok(!warns.some(w => w.includes('ออฟไลน์')), warns.join()); console.log('kept for offline use ok');
  srv.kill(); await wait(300); await assert.rejects(fetch(URL_));
  await cmd('Page.reload'); await wait(500); await ready();
  console.log('without the server', await run(async () => { await kradat.create('sheet'); const e = kradat.cur; e.b.input(0, 1, 1, '=BAHTTEXT(21)'); return JSON.parse(e.b.cell(0, 1, 1)).text; }));
  assert.deepEqual(errs, []); console.log('ok');
} finally { srv.kill(); await cmd('Browser.close').catch(() => {}); edge.kill(); }
process.exit();
