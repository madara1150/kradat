// Updates an installed copy from inside the app, with real clicks in Edge, in Windows Sandbox.  node test/update.mjs
// Uses two test builds that look for updates at a small server inside the sandbox instead of GitHub.
// With --github, after a release: the old test build updates itself to the version that is really published there.
import { mkdtempSync, mkdirSync, copyFileSync, writeFileSync, readFileSync, existsSync, appendFileSync, rmSync, readdirSync } from 'node:fs';
import { execFileSync, spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
const wait = t => new Promise(r => setTimeout(r, t)), OLD = '1.0.9', GH = process.argv.includes('--github'), NEW = GH ? process.argv.at(-1) : '9.9.9';

if (!process.argv.includes('--inside')) {
  const root = fileURLToPath(new URL('../', import.meta.url)), real = GH ? JSON.parse(readFileSync(path.join(root, 'package.json'), 'utf8')).version : '', tmp = mkdtempSync(path.join(os.tmpdir(), 'kradat-sandbox-')), In = path.join(tmp, 'in'), Out = path.join(tmp, 'out');
  mkdirSync(In); mkdirSync(Out);
  for (const v of GH ? [OLD] : [OLD, NEW]) { execFileSync(process.execPath, [path.join(root, 'win/build.mjs'), '--test', v, ...GH ? ['--github'] : []], { stdio: 'inherit' }); copyFileSync(path.join(root, 'dist', `test-${v}.exe`), path.join(In, v + '.exe')); }
  copyFileSync(process.execPath, path.join(In, 'node.exe')); copyFileSync(fileURLToPath(import.meta.url), path.join(In, 'test.mjs'));
  const map = (h, s, ro) => `<MappedFolder><HostFolder>${h}</HostFolder><SandboxFolder>${s}</SandboxFolder><ReadOnly>${ro}</ReadOnly></MappedFolder>`;
  writeFileSync(path.join(tmp, 'k.wsb'), `<Configuration><Networking>${GH ? 'Enable' : 'Disable'}</Networking><MappedFolders>${map(In, 'C:\\in', true)}${map(Out, 'C:\\out', false)}</MappedFolders><LogonCommand><Command>C:\\in\\node.exe C:\\in\\test.mjs --inside${GH ? ' --github ' + real : ''}</Command></LogonCommand></Configuration>`);
  const ids = () => execFileSync('wsb.exe', ['list'], { encoding: 'utf8' }).split(/\s+/).filter(x => /^[0-9a-f-]{36}$/.test(x));
  if (ids().length) { console.error('Windows Sandbox เปิดอยู่แล้ว ปิดก่อนแล้วลองใหม่'); process.exit(1); }
  spawn(path.join(process.env.WINDIR, 'System32', 'WindowsSandbox.exe'), [path.join(tmp, 'k.wsb')], { detached: true, stdio: 'ignore' }).unref();
  const log = path.join(Out, 'log.txt'), read = () => existsSync(log) ? readFileSync(log, 'utf8') : '';
  for (let i = 0; i < 150 && !read().includes('\nEND'); i++) await wait(1000);
  for (const id of ids()) execFileSync('wsb.exe', ['stop', '--id', id]);
  const t = read(); console.log(t, '\npictures:', Out);
  process.exit(t.includes('\nEND') && !/FAIL|ERROR/.test(t) ? 0 : 1);
}

const log = t => appendFileSync('C:\\out\\log.txt', t + '\n'), check = (n, ok, more = '') => log(`${ok ? 'PASS' : 'FAIL'} ${n} ${ok ? '' : JSON.stringify(more)}`);
try {
  const setup = GH ? Buffer.alloc(0) : readFileSync(`C:\\in\\${NEW}.exe`), sum = createHash('sha256').update(setup).digest('hex'), seen = []; let good = false;
  http.createServer(async (q, r) => {
    seen.push(q.url);
    if (q.url === '/latest') return r.end(JSON.stringify({ tag_name: 'v' + NEW, body: '"name":"KradatSetup.exe"', assets: [{ name: 'other.txt', size: 1, digest: null }, { name: 'KradatSetup.exe', size: setup.length, digest: 'sha256:' + (good ? sum : '0'.repeat(64)) }] }));
    if (q.url !== `/v${NEW}/KradatSetup.exe`) { r.writeHead(404); return r.end(); }
    r.writeHead(200, { 'Content-Length': setup.length });
    for (let i = 0; i < setup.length; i += 1 << 20) { r.write(setup.subarray(i, i + (1 << 20))); await wait(good ? 150 : 5); }
    r.end();
  }).listen(4900, '127.0.0.1');

  const dir = path.join(process.env.LOCALAPPDATA, 'Programs\\Kradat'), exe = path.join(dir, 'Kradat.exe'), desk = path.join(process.env.USERPROFILE, 'Desktop', 'กระดาษ.lnk');
  const ps = c => execFileSync('powershell.exe', ['-NoProfile', '-Command', c], { encoding: 'utf8' }).trim();
  const api = (p = '', method = 'GET', headers = { 'X-Kradat': '1' }) => new Promise((ok, no) => { const q = http.request({ host: '127.0.0.1', port: 4817, path: '/update' + p, method, headers }, r => { let b = ''; r.setEncoding('utf8'); r.on('data', d => { b += d; }).on('end', () => ok({ code: r.statusCode, ...b ? JSON.parse(b) : {} })); }); q.on('error', no).end(); });
  const left = () => readdirSync(os.tmpdir()).filter(f => f.startsWith('kradat-update-'));
  const serve = async () => { spawn(exe, ['--serve'], { detached: true, stdio: 'ignore' }).unref(); for (let i = 0; i < 80; i++) { await wait(100); if (await api('', 'GET', {}).catch(() => 0)) return; } throw Error('no server'); };
  const shot = n => ps(`Add-Type -AssemblyName System.Drawing,System.Windows.Forms; $s=[Windows.Forms.Screen]::PrimaryScreen.Bounds; $b=New-Object Drawing.Bitmap $s.Width,$s.Height; [Drawing.Graphics]::FromImage($b).CopyFromScreen(0,0,0,0,$b.Size); $b.Save('C:\\out\\${n}.png')`);

  copyFileSync(`C:\\in\\${OLD}.exe`, 'C:\\Users\\Public\\old.exe'); execFileSync('C:\\Users\\Public\\old.exe', ['/S']);
  rmSync(desk); await serve();
  check('no header, no answer', (await api('', 'GET', {})).code === 403 && (await api('/get', 'POST', {})).code === 403 && (await api('/get', 'OPTIONS', { 'Access-Control-Request-Headers': 'x-kradat', Origin: 'https://evil.example' })).code === 403);
  let s = await api(); check('sees the new version', s.now === OLD && s.next === NEW && (GH ? s.size > 5e6 : s.size === setup.length) && s.state === 'idle', s);
  if (!GH) await api('', 'GET'), check('asks once', seen.length === 1, seen);
  s = await api('/run', 'POST'); check('nothing runs before the download', s.state === 'idle', s);

  const edge = ['ProgramFiles(x86)', 'ProgramFiles'].map(v => process.env[v] + '\\Microsoft\\Edge\\Application\\msedge.exe').find(existsSync);
  spawn(edge, ['--app=http://127.0.0.1:4817/', '--no-first-run', '--remote-debugging-port=9333', '--user-data-dir=C:\\Users\\Public\\edge', '--window-size=1200,800'], { detached: true, stdio: 'ignore' }).unref();
  let t; for (let i = 0; i < 150 && !t; i++) { await wait(200); t = (await fetch('http://127.0.0.1:9333/json').then(r => r.json()).catch(() => [])).find(x => x.type === 'page' && x.url.includes('4817')); }
  const ws = new WebSocket(t.webSocketDebuggerUrl), wt = new Map(); let n = 0; await new Promise(r => { ws.onopen = r; });
  ws.onmessage = e => { const m = JSON.parse(e.data); if (m.id) wt.get(m.id)(m); };
  const cmd = (method, params = {}) => new Promise(ok => { const id = ++n; wt.set(id, ok); ws.send(JSON.stringify({ id, method, params })); });
  const run = async f => { const r = (await cmd('Runtime.evaluate', { expression: `(${f})()`, awaitPromise: true, returnByValue: true })).result; if (r?.exceptionDetails) throw Error(r.exceptionDetails.exception?.description); return r?.result?.value; };
  const until = async (f, sec = 20) => { for (let i = 0; i < sec * 5; i++) { const v = await run(f).catch(() => null); if (v) return v; await wait(200); } return null; };
  const click = async sel => { const p = await until(`() => { const r = ${sel}?.getBoundingClientRect(); return r?.width ? [r.x + r.width / 2, r.y + r.height / 2] : null; }`); if (!p) throw Error('nothing to click: ' + sel); for (const type of ['mousePressed', 'mouseReleased']) await cmd('Input.dispatchMouseEvent', { type, x: p[0], y: p[1], button: 'left', clickCount: 1 }); await wait(250); };
  const btn = "document.querySelector('#up:not([hidden])')", say = () => document.querySelector('dialog')?.innerText;

  log('button: ' + await until(`() => ${btn}?.textContent`)); await wait(600); shot('1-button');
  if (!GH) { await click(btn);
  const bad = await until(() => /ยังไม่ได้อัปเดต/.test(document.querySelector('dialog')?.innerText) && document.querySelector('dialog').innerText); log(String(bad)); check('a wrong file is refused', /ไม่ตรงกับต้นฉบับ/.test(bad)); shot('2-refused');
  check('nothing was started', !/KradatSetup/.test(ps('(Get-Process).Name -join " "')));
  await click("document.querySelector('dialog .btn')"); }

  good = true; ps('Stop-Process -Name Kradat'); await wait(500); await serve();
  check('the refused file is removed', !left().length, left());
  await run(async () => { await kradat.create('sheet'); kradat.cur.b.input(0, 1, 1, 'งานค้าง'); kradat.cur.refresh(); kradat.changed(kradat.cur); });
  if (!GH) { await click(btn); await wait(500); log('while loading: ' + await run(say)); shot('3-loading');
  await click("document.querySelector('dialog.up .btn')"); check('cancel closes', !await run(say)); await wait(4000); s = await api(); check('cancel does not install', s.now === OLD && s.state === 'ready', s); }
  await click(btn); await wait(1500); shot('4-installing');
  const toast = await until(() => /อัปเดตเป็นรุ่น/.test(document.getElementById('toasts')?.innerText) && document.getElementById('toasts').innerText, GH ? 90 : 40); shot('5-after');
  check('the window opens again by itself', toast?.includes(NEW), toast); s = await api(); check('new version runs, no more button', s.now === NEW && !s.next && !await run(`() => !!${btn}`), s);
  const home = await until(() => /กู้คืน/.test(document.querySelector('.homep')?.innerText) && document.querySelector('.homep').innerText); check('unsaved work can be recovered', /ตารางใหม่/.test(home), home);
  await click("[...document.querySelectorAll('.homep .btn')].find(b => b.textContent === 'กู้คืน')"); check('and it is whole', await until(() => kradat.cur && JSON.parse(kradat.cur.b.cell(0, 1, 1)).text === 'งานค้าง'));
  await wait(1500); const ver = ps("(Get-ItemProperty 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Kradat').DisplayVersion"); check('registry', ver === NEW, ver);
  ps('Stop-Process -Name Kradat'); await wait(500); await serve(); await wait(3000); check('the used installer is removed at the next start', !left().length, left());
  check('removed desktop link stays away', !existsSync(desk)); const ps2 = ps('(Get-Process Kradat, KradatSetup -EA 0).Name -join " "'); check('one server, installer closed', ps2 === 'Kradat', ps2);
  await run(() => { document.getElementById('cmd').click(); const i = document.querySelector('dialog.pal input'); i.value = 'เช็กรุ่น'; i.dispatchEvent(new Event('input')); }); log(await run(say)); shot('6-commands');
} catch (e) { log('ERROR ' + e.stack); }
log('END'); process.exit();
