// Installs a test build from its disk image and uses it like a person would, on a Mac: real keys, clicks and menus, files, and an update.
// node mac/test.mjs <folder for pictures and log>      It puts Kradat.app into /Applications: meant for the machines of GitHub.
import { execFileSync, spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, writeFileSync, renameSync, readFileSync, existsSync, rmSync, appendFileSync, readdirSync, createReadStream, statSync, chmodSync } from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const mac = path.dirname(fileURLToPath(import.meta.url)), root = path.dirname(mac), out = path.resolve(process.argv[2]), T = '/tmp/kradat-test', OLD = '1.0.9', NEW = '9.9.9', APP = '/Applications/Kradat.app';
const wait = t => new Promise(r => setTimeout(r, t)), sh = (c, ...a) => { try { return execFileSync(c, a, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }); } catch (e) { return 'FAILED ' + (e.stderr || e.message); } };
rmSync(out, { recursive: true, force: true }); mkdirSync(out, { recursive: true }); rmSync(T, { recursive: true, force: true }); mkdirSync(T);
const log = s => { console.log(s); appendFileSync(path.join(out, 'log.txt'), s + '\n'); };
let bad = 0;
const check = (name, ok, more = '') => { if (!ok) bad++; log(`${ok ? 'PASS' : 'FAIL'} ${name}${ok ? '' : ' ' + (typeof more === 'string' ? more : JSON.stringify(more))}`); };
const eq = (name, a, b) => check(name, JSON.stringify(a) === JSON.stringify(b), [a, b]);
const shot = n => sh('screencapture', '-x', path.join(out, n + '.png'));
/** Runs a function in the page. */
async function run(f, arg) {
  rmSync(T + '/out.json', { force: true });
  writeFileSync(T + '/in.tmp', `const ask = (what, o = {}) => webkit.messageHandlers.kradat.postMessage({ what: 'test.' + what, ...o }), wait = t => new Promise(r => setTimeout(r, t)); return JSON.stringify(await (${f})(${JSON.stringify(arg)})) ?? 'null'`); renameSync(T + '/in.tmp', T + '/in.js');
  for (let i = 0; i < 2400; i++) { await wait(50); if (existsSync(T + '/out.json')) { const o = JSON.parse(readFileSync(T + '/out.json', 'utf8')); if (o.error) throw Error(o.error); return JSON.parse(o.value); } }
  throw Error('no answer from the page');
}
const pick = (...v) => writeFileSync(T + '/pick.json', JSON.stringify(v));
const CODE = { b: 11, z: 6, c: 8, v: 9, x: 7, a: 0, s: 1, w: 13, q: 12, k: 40, h: 4, n: 45, o: 31, f: 3, '1': 18, '2': 19, '=': 24, '"': 39, '(': 25, ')': 29, ',': 43, '\r': 36, '\t': 48, '\x7f': 51, '\x1b': 53, '\uF702': 123, '\uF703': 124, '\uF700': 126, '\uF701': 125, ก: 2 };
const key = async (chars, ...mods) => { await run((o) => ask('key', o), { chars, code: CODE[chars.toLowerCase()] ?? 0, mods: /[\uF700-\uF703]/.test(chars) ? [...mods, 'fn'] : mods }); await wait(60); };
const type = async s => { for (const c of s) await key(c, ...(/["()]/.test(c) ? ['shift'] : [])); };
const click = async (sel, o = {}) => { const p = await run(s => { const e = [...document.querySelectorAll(s)].find(e => e.offsetWidth); if (!e) return null; const r = e.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }, sel); if (!p) throw Error('nothing to click: ' + sel); await run(o => ask('click', o), { x: p[0] + (o.dx || 0), y: p[1] + (o.dy || 0), count: 1, ...o }); await wait(150); };
const part = async (name, f) => { try { await f(); } catch (e) { bad++; log(`FAIL ${name}: ${e.message}`); shot('error-' + name.replaceAll(' ', '-')); } };
/** Waits for a file panel: the first one can take the system long on a Mac that has just started. */
let panels = true;
const panel = async (name, picture, open) => {
  if (!panels) return log(`SKIP ${name}: this Mac shows none, not even for an empty program`);
  await open();
  const t = Date.now(); let k = '', seen = false; while (!/Panel/.test(k = await run(() => ask('panel')) || '') && Date.now() - t < 60000) { await wait(300); if (!seen && Date.now() - t > 10000) { seen = true; log('waiting for:\n' + sh('sample', 'Kradat', '1').split('\n').filter(l => /^ {4}[ +!:|]*\d+ /.test(l)).slice(0, 60).join('\n')); } }
  log(`${name} after ${Date.now() - t} ms`); check(name, /Panel/.test(k), k); await wait(1500); shot(picture); await run(() => ask('cancel')); await wait(700); check(name + ' closes', !/Panel/.test(await run(() => ask('panel')) || ''));
};
const running = () => sh('pgrep', '-x', 'Kradat').trim().split('\n').filter(s => /^\d+$/.test(s));
const gone = async () => { for (let i = 0; i < 100 && running().length; i++) await wait(100); return !running().length; };
const start = async (...files) => { log(sh('open', '-a', APP, ...files) || 'opened'); for (let i = 0; i < 100 && !running().length; i++) await wait(100); await run(() => 1); await wait(800); };

log(`macOS ${sh('sw_vers', '-productVersion').trim()} ${os.arch()} ${sh('system_profiler', 'SPDisplaysDataType').match(/Resolution.*/)?.[0] || ''}`);
// What GitHub would answer.
let lie = false;
const image = { path: path.join(root, `dist/test-${NEW}.dmg`) }; image.sha = createHash('sha256').update(readFileSync(image.path)).digest('hex'); image.size = statSync(image.path).size;
http.createServer((q, r) => {
  if (q.url === '/latest') return r.end(JSON.stringify({ tag_name: 'v' + NEW, assets: [{ name: 'KradatSetup.exe', size: 5, digest: 'sha256:' + '0'.repeat(64) }, { name: 'Kradat.dmg', size: image.size, digest: 'sha256:' + (lie ? '1'.repeat(64) : image.sha) }] }));
  if (q.url !== `/v${NEW}/Kradat.dmg`) { r.statusCode = 404; return r.end(); }
  r.setHeader('Content-Length', image.size); createReadStream(image.path, { highWaterMark: 1 << 18 }).on('data', function () { this.pause(); setTimeout(() => this.resume(), 20); }).pipe(r);
}).listen(4900, '127.0.0.1');

await part('install', async () => {
  sh('open', path.join(root, `dist/test-${OLD}.dmg`)); await wait(6000); shot('01-disk-image');
  const vol = readdirSync('/Volumes').find(v => v.startsWith('กระดาษ')); check('the disk image opens', !!vol, readdirSync('/Volumes'));
  log(sh('ditto', `/Volumes/${vol}/Kradat.app`, APP)); sh('hdiutil', 'detach', '-force', '/Volumes/' + vol);
  eq('its signature is whole after copying', sh('codesign', '--verify', '--deep', '--strict', APP), '');
  log(sh('codesign', '-dv', APP) + sh('lipo', '-archs', APP + '/Contents/MacOS/Kradat'));
});
/** The same panel in a program that has nothing else: tells a slow Mac from a fault of ours. */
await part('a panel of an empty program', async () => {
  writeFileSync(T + '/panel.swift', `import AppKit
let a = NSApplication.shared; a.setActivationPolicy(.regular)
let w = NSWindow(contentRect: NSRect(x: 200, y: 200, width: 700, height: 500), styleMask: [.titled], backing: .buffered, defer: false); w.makeKeyAndOrderFront(nil); a.activate(ignoringOtherApps: true)
let t = Date()
func end(_ s: String) { print(s, Int(Date().timeIntervalSince(t) * 1000), "ms"); exit(0) }
DispatchQueue.main.asyncAfter(deadline: .now() + 1) { NSOpenPanel().beginSheetModal(for: w) { _ in end("closed by itself after") } }
Timer.scheduledTimer(withTimeInterval: 0.1, repeats: true) { _ in if w.attachedSheet != nil { end("up after") } else if Date().timeIntervalSince(t) > 60 { end("NOT up after") } }
a.run()
`);
  const said = sh('xcrun', 'swiftc', T + '/panel.swift', '-o', T + '/panel') + sh(T + '/panel'); panels = !/NOT up/.test(said); log('empty program: ' + said);
});
await part('start', async () => {
  const t = Date.now(); await start(); log(`start ${Date.now() - t} ms`); shot('02-home');
  log(JSON.stringify(await run(() => [navigator.userAgent, isSecureContext, innerWidth, innerHeight, devicePixelRatio, !!navigator.locks, 'serviceWorker' in navigator])));
  log(JSON.stringify(await run(() => ask('window')))); log((await run(() => ask('menus'))).join('\n'));
});
await part('document', async () => {
  await click('.homep h1', { right: true }); eq('no browser menu on the page', await run(() => 1), 1);
  await click('#new'); shot('03-new-menu'); eq('the top bar takes clicks', await run(() => document.querySelectorAll('.pop .mi').length), 3);
  await click('.pop .mi'); await wait(800);
  await type('ก b'); await key('b', 'cmd'); await type('b'); eq('typed keys', await run(() => [kradat.cur.kind, kradat.cur.d.text(), kradat.cur.s.bold]), ['doc', 'ก bb', true]);
  await key('b', 'cmd'); await click('#tools .tb[aria-label="ตัวหนา"]'); await type('c'); eq('a button of the ribbon keeps the caret', await run(() => [kradat.cur.d.text(), kradat.cur.s.bold]), ['ก bbc', true]);
  await key('\uF702', 'cmd'); await type('x'); eq('command and left go to the start of the line', await run(() => kradat.cur.d.text()), 'xก bbc');
  await key('\uF703', 'alt'); await key('\uF703', 'alt', 'shift'); await key('c', 'cmd'); eq('option goes by words, and copy', sh('pbpaste'), 'bbc');
  await key('\uF703', 'cmd'); await key('v', 'cmd'); await wait(200); eq('paste', await run(() => kradat.cur.d.text()), 'xก bbcbbc');
  await key('z', 'cmd'); eq('undo', await run(() => kradat.cur.d.text()), 'xก bbc'); await key('z', 'cmd', 'shift'); eq('redo', await run(() => kradat.cur.d.text()), 'xก bbcbbc');
  await key('\x7f', 'alt'); eq('option and delete', await run(() => kradat.cur.d.text()), 'xก ');
  await run(() => ask('menu', { title: 'เลิกทำ' })); await wait(150); eq('undo from the menu bar', await run(() => kradat.cur.d.text()), 'xก bbcbbc');
  await run(() => ask('menu', { title: 'เลือกทั้งหมด' })); await wait(150); await run(() => kradat.cur.clip('copy')); await wait(200); eq('all, and copy from a menu', sh('pbpaste'), 'xก bbcbbc');
  await run(async () => { kradat.cur.move(d => d.nav('docend', false)); await kradat.cur.clip('paste'); }); await wait(300); eq('paste from a menu keeps bold', await run(() => [kradat.cur.d.text(), kradat.cur.s.bold]), ['xก bbcbbcxก bbcbbc', true]);
  eq('labels', await run(() => [document.querySelector('#cmd kbd').textContent, document.querySelector('.tb[aria-label="ตัวหนา"]').title]), ['⌘ K', 'ตัวหนา (⌘B)']);
});
await part('fonts', async () => {
  log(JSON.stringify(await run(async () => { const e = kradat.cur, c = await import('./js/core.js'); await c.openLocalFonts(false); const v = c.localFamilies(); const ok = []; for (const f of ['Thonburi', 'Sukhumvit Set', 'Arial', 'Helvetica Neue', 'Times New Roman']) { await e.font(f); ok.push([f, v.includes(f), c.isReal(f)]); } return [v.length, ok]; })));
  check('Thonburi from this Mac', await run(async () => { const c = await import('./js/core.js'), e = kradat.cur; await e.font('Thonburi'); e.do(d => d.insert('ที่นี่ ผู้ใหญ่ น้ำปั่น ฐานทัพ ปิ่นโต', false)); return c.isReal('Thonburi') && /Thonburi/.test(new TextDecoder('latin1').decode(e.d.pdf('t'))); }));
  shot('04-document');
});
await part('files', async () => {
  const f = os.homedir() + '/Documents/รายงาน ๑.docx'; mkdirSync(path.dirname(f), { recursive: true });
  pick(f); await key('s', 'cmd'); await wait(1200); check('saved', existsSync(f) && readFileSync(f).subarray(0, 2).toString() === 'PK', readdirSync(path.dirname(f)));
  const n = existsSync(f) && statSync(f).size; eq('name and state', await run(async () => { const w = await ask('window'); return [kradat.cur.name, kradat.cur.dirty, w.title, w.edited]; }), ['รายงาน ๑', false, 'รายงาน ๑ – กระดาษ', false]);
  await type('zz'); check('the window shows unsaved work', await run(async () => (await ask('window')).edited)); await key('s', 'cmd'); await wait(800); check('saved over', !await run(() => kradat.cur.dirty) && statSync(f).size !== n, n);
  chmodSync(f, 0o444); await type('q'); await key('s', 'cmd'); await wait(800); check('a locked file is refused', await run(() => kradat.cur.dirty && /อ่านอย่างเดียว/.test(document.getElementById('toasts').textContent)), await run(() => document.getElementById('toasts').textContent)); chmodSync(f, 0o644); await key('s', 'cmd'); await wait(800);
  await key('w', 'cmd'); await wait(500); eq('command W closes the file', await run(() => kradat.eds.length), 0);
  eq('recent files', await run(() => document.querySelector('.homep .rec span')?.textContent), 'รายงาน ๑.docx'); await click('.homep .rec'); await wait(800); check('opened from the list', await run(() => kradat.cur?.d.text().includes('zz')));
  eq('dropped on the window', await run(async p => { const r = await ask('drop', { paths: [p] }); await wait(600); return [r, kradat.eds.length]; }, f), [true, 1]);
  check('other files stay out of reach', await run(async () => (await fetch('/native/file?path=/etc/hosts')).status === 403 && (await fetch('/native/file?path=/etc/hosts', { method: 'POST', body: new Uint8Array(1), headers: { 'X-Size': '1' } })).status === 403 && (await fetch('/update')).status === 403));
  await panel('the open panel', '05-open-panel', () => run(() => { kradat.open(); }));
  await panel('the save panel', '06-save-panel', () => key('s', 'cmd', 'shift'));
  await run(() => { kradat.print(kradat.cur); }); await wait(2500); check('printed', existsSync(T + '/printed.pdf') && statSync(T + '/printed.pdf').size > 1000); sh('sips', '-s', 'format', 'png', T + '/printed.pdf', '--out', path.join(out, 'printed.png'));
});
await part('sheet', async () => {
  await key('n', 'cmd', 'alt'); await wait(900); await type('12\r30\r=if(a1>5,"ok","no")\r=bahttext(a1+a2)\r'); eq('formulas typed by hand', await run(() => [1, 2, 3, 4].map(r => JSON.parse(kradat.cur.b.cell(0, r, 1)).text)), ['12', '30', 'ok', 'สี่สิบสองบาทถ้วน']);
  await key('\uF700', 'cmd'); eq('command and up stops at the first filled cell', await run(() => kradat.cur.act), [4, 1]); await key('\uF700', 'cmd'); eq('command and up', await run(() => kradat.cur.act), [1, 1]); await key('\uF701', 'cmd', 'shift'); eq('and select', await run(() => kradat.cur.range), [1, 1, 4, 1]);
  await key('c', 'cmd'); await wait(200); eq('copy cells', sh('pbpaste').trim().split('\n').length, 4);
  await run(() => { kradat.cur.sel({ r: 7, c: 3 }); }); await key('v', 'cmd'); await wait(300); eq('paste cells', await run(() => JSON.parse(kradat.cur.b.cell(0, 9, 3)).text), 'ok'); await key('\x7f'); eq('delete clears', await run(() => JSON.parse(kradat.cur.b.cell(0, 7, 3)).text), '');
  await click('.stage', { right: true }); shot('07-sheet-menu'); check('right click', await run(() => document.querySelectorAll('.pop .mi').length > 5)); await key('\x1b');
  await run(async () => { const e = kradat.cur; await wait(100); }); await click('.stage', { mods: ['ctrl'] }); check('control and click', await run(() => document.querySelectorAll('.pop .mi').length > 5)); await key('\x1b');
  await run(async () => { const e = kradat.cur, d = [['เดือน', 'ยอดขาย', 'ต้นทุน'], ['ม.ค.', 120, 80], ['ก.พ.', 150, 95], ['มี.ค.', 90, 70], ['เม.ย.', 180, 110]]; await kradat.create('sheet'); const s = kradat.cur; d.forEach((r, i) => r.forEach((v, j) => s.b.input(0, i + 1, j + 1, String(v)))); s.refresh(); s.a = [1, 1]; s.z = [5, 3]; s.draw(); });
  await run(async () => { const s = kradat.cur; const b = [...document.querySelectorAll('#tools [role=tab], #tools button')].find(b => b.textContent === 'แทรก'); b?.click(); await wait(300); }); shot('08-sheet');
  const f = os.homedir() + '/Documents/ยอดขาย.xlsx'; pick(f); await key('s', 'cmd'); await wait(1000); check('saved', existsSync(f));
});
await part('pdf', async () => {
  const f = T + '/ทดสอบ.pdf'; pick(f); await run(async () => { const e = kradat.eds.find(e => e.kind === 'doc'); await kradat.saveCopy(e, 'pdf', () => e.pdf(e.name)); }); check('exported', existsSync(f));
  pick(f); await key('o', 'cmd'); await wait(1500); eq('opened', await run(() => kradat.cur.kind), 'pdf'); shot('09-pdf');
  await run(() => { kradat.cur.setZoom(1); const e = new Event('gesturestart', { cancelable: true }); window.dispatchEvent(e); window.dispatchEvent(Object.assign(new Event('gesturechange', { cancelable: true }), { scale: 1.5 })); }); eq('pinch', await run(() => kradat.cur.zoom), 1.5);
  const p = T + '/รูป.png'; sh('sips', '-z', '80', '80', path.join(mac, 'icon.png'), '--out', p); pick(p); eq('a picture is picked', await run(async () => { const f = await kradat.pick('image/png,image/jpeg'); return [f.name, f.type, f.size > 500]; }), ['รูป.png', 'image/png', true]);
});
await part('window', async () => {
  await run(() => { localStorage.theme = 'dark'; kradat.show(kradat.eds[0]); }); await key('k', 'cmd'); await wait(300); await type('b'); shot('10-palette'); await key('\x1b'); await wait(200);
  const full = async want => { const t = Date.now(); await run(() => ask('full')); let k; while ((k = await run(async () => (await ask('window')).full && 'full' in document.documentElement.dataset)) !== want && Date.now() - t < 60000) await wait(300); await wait(1500); log(`full screen ${want} after ${Date.now() - t} ms`); return k === want; };
  const on = await full(true); shot('11-full-screen'); check('full screen', on); check('and back', await full(false));
  await click('#share'); check('export menu', await run(() => document.querySelectorAll('.pop .mi').length > 1)); await key('\x1b'); shot('12-window');
  log(JSON.stringify(await run(() => ask('window'))));
});
await part('finder', async () => {
  await run(async () => { for (const e of kradat.eds) e.dirty = false; for (const e of [...kradat.eds]) await kradat.close(e); kradat.tabs(); });
  sh('osascript', '-e', 'quit app "Kradat"'); check('quits at once without unsaved work', await gone());
  await start(os.homedir() + '/Documents/ยอดขาย.xlsx'); await wait(800); eq('a file from Finder starts the program', await run(() => [kradat.cur?.kind, kradat.cur?.name]), ['sheet', 'ยอดขาย']);
  sh('open', '-a', APP, os.homedir() + '/Documents/รายงาน ๑.docx'); await wait(1200); eq('and another one', await run(() => [kradat.eds.length, kradat.cur?.name]), [2, 'รายงาน ๑']);
  await type('w'); await run(() => ask('menu', { title: 'ออกจากกระดาษ' })); await wait(700); shot('13-quit'); check('asks about unsaved work', running().length === 1 && await run(() => /ก่อนปิดไหม/.test(document.querySelector('dialog')?.textContent)));
  await run(() => [...document.querySelectorAll('dialog button')].find(b => b.textContent === 'ยกเลิก').click()); await wait(500); check('cancel stays', running().length === 1 && await run(() => kradat.eds.length === 2 && kradat.cur.dirty));
});
await part('update', async () => {
  const btn = () => run(() => document.getElementById('up').hidden ? '' : document.getElementById('up').textContent); eq('sees the new version', await btn(), 'อัปเดต ' + NEW); shot('14-button');
  await run(() => { document.getElementById('up').click(); }); await wait(300); log('while loading: ' + await run(() => document.querySelector('dialog')?.innerText.replace(/\n+/g, ' | '))); shot('15-loading');
  const before = running()[0]; for (let i = 0; i < 400 && (running()[0] === before || !running().length); i++) await wait(100);
  if (existsSync(T + '/open.txt')) log('open said: ' + readFileSync(T + '/open.txt', 'utf8'));
  if (!running().length) { shot('not-open'); log('by hand: ' + sh('open', APP) + sh('codesign', '--verify', '--deep', '--strict', APP)); await wait(4000); log('then running: ' + running()); }
  const said = await run(async () => { for (let i = 0; i < 60; i++) { if (/อัปเดตเป็นรุ่น 9\.9\.9 แล้ว/.test(document.body.textContent)) return true; await wait(100); } return false; }); await wait(1000); shot('16-after'); log(await run(() => document.querySelector('dialog')?.innerText || '')); eq('the new version runs, no more button', [await btn(), sh('defaults', 'read', APP + '/Contents/Info', 'CFBundleShortVersionString').trim()], ['', NEW]);
  check('says so', said);
  check('unsaved work can be recovered', await run(async () => { const b = [...document.querySelectorAll('.homep button')].find(b => b.textContent === 'กู้คืน'); if (!b) return false; b.click(); await wait(900); return kradat.cur.d.text().includes('w'); }));
  eq('recent files are still there', await run(async () => { kradat.show(null); await wait(400); return document.querySelectorAll('.homep .rec[role=button]').length; }), 3);
  check('one program, no disk left', running().length === 1 && !sh('hdiutil', 'info').includes('kradat-update'), running()); check('downloads are removed', !readdirSync(os.tmpdir()).some(f => f.startsWith('kradat-update-')), readdirSync(os.tmpdir()));
  check('its signature is whole', !sh('codesign', '--verify', '--deep', '--strict', APP).startsWith('FAILED'));
});
await part('leaving', async () => {
  await run(() => { kradat.show(kradat.eds[0]); }); sh('osascript', '-e', 'ignoring application responses', '-e', 'quit app "Kradat"', '-e', 'end ignoring'); await wait(700);
  await run(() => { [...document.querySelectorAll('dialog button')].find(b => b.textContent === 'ไม่บันทึก').click(); }).catch(() => {}); check('ends after the answer', await gone());
});
await part('disk image in dark mode', async () => {
  sh('defaults', 'write', '-g', 'AppleInterfaceStyle', 'Dark'); sh('killall', 'Finder'); await wait(3000);
  sh('open', path.join(root, `dist/test-${OLD}.dmg`)); await wait(5000); shot('17-disk-image-dark');
});
for (const d of [os.homedir() + '/Library/Logs/DiagnosticReports']) for (const f of existsSync(d) ? readdirSync(d).filter(f => f.startsWith('Kradat')) : []) { bad++; log('CRASH ' + f + '\n' + readFileSync(path.join(d, f), 'utf8').slice(0, 6000)); }
for (const f of readdirSync(out).filter(f => f.endsWith('.png'))) sh('sips', '-Z', '1400', path.join(out, f));
log(bad ? `END, ${bad} bad` : 'END, all good');
process.exit(bad ? 1 : 0);
