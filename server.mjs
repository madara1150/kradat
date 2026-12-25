// Serves the app folder to this computer only.  node server.mjs [--open]
import http from 'node:http';
import { createReadStream, existsSync } from 'node:fs';
import { stat } from 'node:fs/promises';
import path from 'node:path';
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url)), ROOT = path.join(HERE, 'app');
const PORT = 4817, URL_ = `http://127.0.0.1:${PORT}/`;
const IDLE = 15 * 60e3; // the app keeps its own copy, so the server may leave when nothing needs it
const TYPE = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8', '.svg': 'image/svg+xml', '.png': 'image/png', '.ttf': 'font/ttf', '.wasm': 'application/wasm', '.webmanifest': 'application/manifest+json' };

const isOurs = () => fetch(URL_ + 'manifest.webmanifest').then(r => r.json()).then(m => m.id === 'kradat', () => false);

if (process.argv.includes('--open')) {
  if (!await isOurs()) {
    spawn(process.execPath, [fileURLToPath(import.meta.url), '--idle'], { detached: true, stdio: 'ignore', windowsHide: true }).unref();
    for (let i = 0; i < 50 && !await isOurs(); i++) await new Promise(r => setTimeout(r, 100));
    if (!await isOurs()) { console.error(`เปิดไม่ได้: พอร์ต ${PORT} อาจถูกโปรแกรมอื่นใช้อยู่`); process.exit(1); }
  }
  if (process.platform === 'darwin') { spawn('open', [URL_], { stdio: 'ignore' }); await new Promise(r => setTimeout(r, 300)); process.exit(0); }
  const edge = [process.env['ProgramFiles(x86)'], process.env.ProgramFiles, process.env.LOCALAPPDATA].filter(Boolean).map(p => path.join(p, 'Microsoft', 'Edge', 'Application', 'msedge.exe')).find(existsSync);
  if (!edge) { console.error(`ไม่พบ Microsoft Edge เปิด ${URL_} ในเบราว์เซอร์แทนได้`); process.exit(1); }
  spawn(edge, ['--app=' + URL_, '--window-size=1360,900'], { detached: true, stdio: 'ignore' }).unref();
  process.exit(0);
}

let last = Date.now();
http.createServer(async (q, r) => {
  last = Date.now();
  const end = (c, t = '') => { r.writeHead(c, { 'Content-Type': 'text/plain; charset=utf-8' }); r.end(t); };
  // A web page elsewhere must not reach this server under another name.
  if (![`127.0.0.1:${PORT}`, `localhost:${PORT}`].includes(q.headers.host)) return end(403);
  if (q.method !== 'GET' && q.method !== 'HEAD') return end(405);
  let p;
  try { p = decodeURIComponent(new URL(q.url, URL_).pathname); } catch { return end(400); }
  const f = path.join(ROOT, p.endsWith('/') ? p + 'index.html' : p);
  if (!f.startsWith(ROOT + path.sep) || !TYPE[path.extname(f)]) return end(404);
  const s = await stat(f).catch(() => null);
  if (!s?.isFile()) return end(404);
  const tag = `"${s.size}-${Math.round(s.mtimeMs)}"`;
  if (q.headers['if-none-match'] === tag) { r.writeHead(304); return r.end(); }
  r.writeHead(200, { 'Content-Type': TYPE[path.extname(f)], 'Content-Length': s.size, ETag: tag, 'Cache-Control': 'no-cache', 'X-Content-Type-Options': 'nosniff', 'Cross-Origin-Resource-Policy': 'same-origin' });
  if (q.method === 'HEAD') return r.end();
  createReadStream(f).on('error', () => r.destroy()).pipe(r);
}).on('error', e => { console.error(e.message); process.exit(1); }).listen(PORT, '127.0.0.1', () => console.log('กระดาษ: ' + URL_));
if (process.argv.includes('--idle')) setInterval(() => { if (Date.now() - last > IDLE) process.exit(0); }, 60e3);
