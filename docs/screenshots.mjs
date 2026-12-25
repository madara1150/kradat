// Takes the pictures in docs/images from the real app, in hidden Edge with an empty profile.  node docs/screenshots.mjs
import { spawn } from 'node:child_process';
import { existsSync, mkdtempSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import os from 'node:os';
import path from 'node:path';
const root = fileURLToPath(new URL('../', import.meta.url)), wait = t => new Promise(r => setTimeout(r, t));
const srv = spawn(process.execPath, [path.join(root, 'server.mjs')], { stdio: 'inherit' });
const exe = [process.env['ProgramFiles(x86)'], process.env.ProgramFiles].map(p => p + '\\Microsoft\\Edge\\Application\\msedge.exe').find(existsSync);
const edge = spawn(exe, ['--headless=new', '--no-first-run', '--remote-debugging-port=9333', '--user-data-dir=' + mkdtempSync(path.join(os.tmpdir(), 'kradat-shots-')), 'about:blank'], { stdio: 'ignore' });
let ws, n = 0; const wt = new Map();
const cmd = (method, params = {}) => new Promise((ok, no) => { const id = ++n; wt.set(id, [ok, no]); ws.send(JSON.stringify({ id, method, params })); });
const run = async f => { const r = await cmd('Runtime.evaluate', { expression: `(${f})()`, awaitPromise: true, returnByValue: true, userGesture: true }); if (r.exceptionDetails) throw Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text); return r.result.value; };
const shot = async name => { await wait(900); writeFileSync(path.join(root, 'docs/images', name + '.png'), Buffer.from((await cmd('Page.captureScreenshot', { format: 'png' })).data, 'base64')); console.log(name); };
const theme = t => cmd('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: t }] });

try {
  let t; for (let i = 0; i < 60 && !t; i++) { await wait(150); t = (await fetch('http://127.0.0.1:9333/json').then(r => r.json()).catch(() => [])).find(x => x.type === 'page'); }
  ws = new WebSocket(t.webSocketDebuggerUrl); await new Promise(r => { ws.onopen = r; });
  ws.onmessage = e => { const m = JSON.parse(e.data); if (!m.id) return; const [ok, no] = wt.get(m.id); m.error ? no(Error(m.error.message)) : ok(m.result); };
  await cmd('Page.enable'); await theme('light');
  await cmd('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 1.5, mobile: false });
  await cmd('Page.navigate', { url: 'http://127.0.0.1:4817/' });
  for (let i = 0; i < 80 && !await run(() => !!window.kradat).catch(() => 0); i++) await wait(100);
  await shot('home');

  await run(async () => {
    await kradat.create('doc'); const e = kradat.cur; await e.ready();
    e.paste('x', `<h1>รายงานตลาดนัดชุมชน</h1>
      <p>ตลาดนัดเปิดทุกวันเสาร์ที่ลานหน้าวัด มีร้านค้าในชุมชนมาออกร้านต่อเนื่องตลอดไตรมาส รายงานฉบับนี้<b>สรุปยอดขาย</b> ปัญหาที่พบ และ<span style="color:#2b4c9b"><b>แผนไตรมาสถัดไป</b></span></p>
      <h2>ยอดขายแยกตามหมวด</h2>
      <table><tr><td><b>หมวด</b></td><td><b>จำนวนร้าน</b></td><td><b>ยอดขาย (บาท)</b></td></tr><tr><td>อาหารและเครื่องดื่ม</td><td>18</td><td>214,500</td></tr><tr><td>ผักและผลไม้</td><td>12</td><td>96,200</td></tr><tr><td>งานฝีมือ</td><td>7</td><td>58,750</td></tr></table>
      <h2>สิ่งที่จะทำต่อ</h2>
      <ul><li>เพิ่มที่จอดรถฝั่งโรงเรียน และทำป้ายบอกทาง</li><li>จัดจุดคัดแยกขยะสามจุดรอบลาน</li><li>เปิดโซนดนตรีของนักเรียนช่วงเย็น</li></ul>
      <p>ผู้จัดขอขอบคุณร้านค้าและอาสาสมัครทุกคนที่ช่วยกันดูแลพื้นที่ให้สะอาดเรียบร้อย</p>`);
    e.d.nav('docstart', false); e.setZoom(.85); if (e.side.hidden) e.toggleSide(); e.stage.scrollTop = 0; e.name = 'รายงานตลาดนัดชุมชน'; e.dirty = false; kradat.tabs(); e.focus();
  });
  await shot('document');

  await run(async () => {
    await kradat.create('sheet'); const e = kradat.cur, b = e.b;
    const rows = [['งบประมาณตลาดนัดชุมชน'], [], ['รายการ', 'จำนวน', 'ราคาต่อหน่วย', 'รวม'], ['ค่าเช่าเต็นท์', 12, 850], ['โต๊ะและเก้าอี้', 40, 120], ['ป้ายประชาสัมพันธ์', 6, 450], ['เครื่องเสียง', 1, 6500], ['ถังขยะแยกประเภท', 9, 390]];
    rows.forEach((r, i) => r.forEach((v, c) => b.input(0, i + 1, c + 1, String(v))));
    for (let r = 4; r <= 8; r++) b.input(0, r, 4, `=B${r}*C${r}`);
    b.input(0, 9, 1, 'รวมทั้งสิ้น'); b.input(0, 9, 4, '=SUM(D4:D8)'); b.input(0, 10, 1, 'ตัวอักษร'); b.input(0, 10, 2, '=BAHTTEXT(D9)');
    const op = (n, r, v) => b.op(n, 0, r, JSON.stringify(v)), st = (r, k, v) => op('style', r, [k, v]);
    op('colw', [1, 1, 1, 1], 210); op('colw', [1, 2, 1, 4], 130);
    st([1, 1, 1, 1], 'font.b', 'true'); st([1, 1, 1, 1], 'font.size_delta', '6'); op('rowh', [1, 1, 1, 1], 36);
    st([3, 1, 3, 4], 'font.b', 'true'); st([3, 1, 3, 4], 'fill.color', '#1E7A4F'); st([3, 1, 3, 4], 'font.color', '#FFFFFF');
    st([9, 1, 9, 4], 'font.b', 'true'); st([9, 1, 9, 4], 'fill.color', '#E3F1E9'); st([4, 3, 9, 4], 'num_fmt', '#,##0.00');
    op('border', [3, 1, 9, 4], ['All', 'thin']); op('cf_add', [4, 4, 8, 4], { kind: 'bar', color: '#63BE7B' });
    const id = +op('chart_add', [3, 1, 8, 4], { kind: 'bar', group: 'clustered', title: 'งบตามรายการ (บาท)', legend: '', at: [3, 6, 0, 0], size: [470, 290] });
    op('chart_set', [1, 1, 1, 1], { id, ser: JSON.parse(b.extra(0)).charts[0].ser.slice(-1) });
    e.name = 'งบประมาณ'; e.dirty = false; kradat.show(e); e.resized?.();
  });
  await shot('sheet');

  await run(async () => {
    const [d] = kradat.eds, f = new File([d.pdf('t')], 'รายงานตลาดนัดชุมชน.pdf'); await kradat.openFile(f);
    const e = kradat.cur; e.setZoom(.95);
    e.putObj(0, { t: 'hl', pr: 0, color: '#ffe066', rects: [[82, 363, 99, 24]] });
    e.putObj(0, { t: 'ink', pr: 0, color: '#1f3f8f', sw: 2, pts: [[392, 470], [398, 440], [405, 432], [408, 448], [404, 468], [412, 450], [420, 446], [420, 462], [428, 450], [436, 448], [438, 460], [448, 446], [458, 458], [470, 444], [492, 450]] });
    e.sel = null; e.setTool('edit'); e.dirty = false; kradat.tabs(); e.stage.scrollTop = 60;
  });
  await shot('pdf');

  await theme('dark'); await run(() => { kradat.show(kradat.eds[0]); }); await shot('document-dark');
} finally { srv.kill(); await cmd('Browser.close').catch(() => {}); edge.kill(); }
process.exit();
