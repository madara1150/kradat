// Opens files made by other programs, edits them, saves them, and measures speed.  node test/files.mjs <folder>
import { readFileSync, writeFileSync } from 'node:fs';
import assert from 'node:assert/strict';
import path from 'node:path';
import * as K from '../app/pkg/kradat_core.js';
const app = new URL('../app/', import.meta.url), dir = process.argv[2], J = JSON.parse;
const ms = (n, f) => { const t = performance.now(), r = f(); console.log(n.padEnd(46), (performance.now() - t).toFixed(1), 'ms'); return r; };
ms('load core', () => K.initSync({ module: readFileSync(new URL('pkg/kradat_core_bg.wasm', app)) }));
for (const [n, f] of [['Laksaman', 'Laksaman'], ['Loma', 'Loma'], ['Loma', 'Loma-Bold'], ['Liberation Sans', 'LiberationSans-Regular'], ['Carlito', 'Carlito-Regular'], ['Liberation Serif', 'LiberationSerif-Regular']]) K.font_add(n, f.includes('Bold'), false, readFileSync(new URL(`fonts/${f}.ttf`, app)));
const rd = f => readFileSync(path.join(dir, f)), wr = (f, b) => writeFileSync(path.join(dir, f), b);

let d = ms('open word.docx', () => K.Doc.open(rd('word.docx')));
const s = J(d.state()); console.log('pages', s.pages, 'fonts', d.fonts());
assert(d.text().includes('ช่อง 3,3')); assert.equal(J(d.outline()).length, 3);
d.replace_all('ย่อหน้าที่ 5 ', 'แก้แล้ว ', false); d.nav('docend', false);
ms('type 100 letters at the end', () => { for (let i = 0; i < 100; i++) { d.insert('ก', true); d.state(); } });
d.nav('docstart', false); ms('type 100 letters at the start', () => { for (let i = 0; i < 100; i++) { d.insert('ข', true); d.state(); } });
wr('word-out.docx', ms('save docx', () => d.save())); wr('word-out.pdf', ms('export pdf', () => d.pdf('t')));

const big = K.Doc.from_text(Array.from({ length: 3000 }, (_, i) => `ย่อหน้าที่ ${i} ` + 'ข้อความภาษาไทยสำหรับวัดความเร็วในเอกสารขนาดใหญ่มาก '.repeat(6)).join('\n'));
console.log('big document pages', J(big.state()).pages); ms('type 20 letters in the big document', () => { for (let i = 0; i < 20; i++) { big.insert('ก', true); big.state(); big.page(0); } });

const b = ms('open excel.xlsx', () => K.Sheet.open(rd('excel.xlsx'), 'x')), c = (r, k, n = 0) => J(b.cell(n, r, k));
assert.deepEqual(J(b.info()).lost, []); assert.deepEqual(J(b.info()).sheets[0].frozen, [1, 1]);
assert.equal(c(1, 6).text, '4'); assert.equal(c(2, 6).text, 'มาก'); assert.equal(c(2, 5).text, '24 ธ.ค. 2569'); assert.equal(c(1, 1).style.fill, '#1E7A4F');
const sum = +c(502, 4).text; assert.equal(sum, Array.from({ length: 500 }, (_, i) => 12.5 * (i + 2) ** 2).reduce((a, x) => a + x)); assert.equal(+c(1, 1, 1).text, sum);
ms('change one number, recalculate', () => b.input(0, 2, 2, '1000')); assert.equal(+c(2, 4).text, 25000); assert.equal(+c(1, 1, 1).text, sum - 50 + 25000);
ms('view 40 x 15 cells', () => b.view(0, [1, 1, 40, 15], true)); b.input(0, 3, 6, '=BAHTTEXT(D2)'); wr('excel-out.xlsx', ms('save xlsx', () => b.save()));
{ const x = K.Sheet.open(rd('chart.xlsx'), 'x'); assert.deepEqual(J(x.info()).lost, []); assert.equal(J(x.extra(0)).charts.length, 1); }

// A workbook of another program with everything the ribbon knows: read, saved as it is, and changed.
const e = ms('open rich.xlsx', () => K.Sheet.open(rd('rich.xlsx'), 'x')), x0 = J(e.extra(0)), x1 = J(e.extra(1)), at = (r, c, n = 0) => J(e.cell(n, r, c)), op = (n, r = [1, 1, 1, 1], v = null, s = 0) => J(e.op(n, s, r, JSON.stringify(v)));
assert.deepEqual(J(e.info()).lost, []);
assert.deepEqual(x0.charts.map(c => [c.kind, c.title, c.ser.length]), [['col', 'แท่ง', 1], ['line', 'เส้น', 1], ['pie', 'วงกลม', 1], ['scatter', 'จุด', 1]].map((c, i) => i === 3 ? [c[0], x0.charts[3].title, 1] : c));
assert.equal(x0.notes[0][3], 'ดูก่อน'); assert.deepEqual(x0.filter.cols, { 1: { t: 'values', v: ['กรุงเทพ'], blank: false } }); assert.equal(x0.dv[0].f1, '"ใช่,ไม่ใช่"'); assert.equal(x0.pics.length, 1);
assert.deepEqual([x0.page.land, x0.page.paper, x0.page.trows, x0.page.area, x0.page.foot], [true, 8, [1, 1], [1, 1, 21, 6], '&Cหน้า &P/&N']);
assert.equal(J(e.ask('cf', 0, [1, 1, 1, 1], 'null')).length, 4); assert.equal(x1.tables[0].name, 'Sales'); assert.equal(x1.protect, true); assert.deepEqual(x1.rows, { 2: 1, 3: 1, 4: 1 });
const total = Array.from({ length: 20 }, (_, i) => i * 3 % 17).reduce((a, x) => a + x);
assert.deepEqual([at(1, 4, 1).text, at(2, 4, 1).text, at(3, 4, 1).text, at(2, 4, 1).content], [`${total}`, '1000', '1000', '=SUM(ยอดทั้งหมด)']);
wr('rich-same.xlsx', ms('save it', () => e.save())); wr('rich.pdf', ms('sheets to PDF', () => e.pdf([0, 1], 'rich', '25/12/2569 10:00')));
for (const c of x0.charts) assert(J(e.chart(0, c.id, 520, 320)).items.length > 8, c.kind);
op('unprotect', [1, 1, 1, 1], 'abc', 1); op('chart_set', [1, 1, 1, 1], { id: x0.charts[0].id, kind: 'bar', title: 'แก้แล้ว', labels: true });
op('filter_clear'); op('sort', [1, 1, 21, 4], { keys: [[1, false], [3, true]], head: true }); op('subtotal', [1, 1, 21, 4], { by: 1, fn: 9, cols: [3] });
op('pivot', [1, 1, 24, 4], { rows: [1], col: 2, val: 3, fn: 'SUM' }); op('table_set', [1, 1, 1, 1], { i: 0, total: true }, 1); op('note', [3, 2, 3, 2], { who: 'ก', text: 'ใหม่' });
op('cf_add', [2, 4, 21, 4], { kind: 'icons', set: '5Arrows' }); op('dv_set', [2, 8, 9, 8], { kind: 'whole', op: 'between', f1: '1', f2: '9' }); op('protect', [1, 1, 1, 1], { pw: '', allow: ['sort'] }); op('fx', [2, 2, 2, 2], { rot: 45, locked: false }, 1);
op('chart_add', [1, 1, 6, 2], { kind: 'doughnut', at: [1, 6, 0, 0] }, 1); op('chart_add', [1, 1, 6, 2], { kind: 'area', at: [20, 6, 0, 0] }, 1); op('chart_add', [1, 1, 6, 2], { kind: 'radar', at: [40, 6, 0, 0] }, 1);
wr('rich-new.xlsx', e.save()); K.Sheet.open(e.save(), 'x');
{ // Speed on a long list.
  const n = 20000, l = ms('open 20,000 rows of CSV', () => K.Sheet.open_csv(Array.from({ length: n }, (_, i) => `สาขา ${i % 7},${i * 7919 % n},${i}`).join('\n'))), go = (k, r, v) => l.op(k, 0, r, JSON.stringify(v));
  ms('filter them', () => { go('filter', [1, 1, n, 3], null); go('filter_set', [1, 1, 1, 1], { col: 1, crit: { t: 'values', v: ['สาขา 3'], blank: false } }); }); ms('type a cell', () => l.input(0, 5, 5, '1')); ms('clear the filter', () => go('filter_clear', [1, 1, 1, 1], null));
  ms('sort them', () => go('sort', [1, 1, n, 3], { keys: [[2, false]], head: false })); assert.equal(J(l.cell(0, 2, 2)).text, '1'); ms('undo', () => go('undo', [1, 1, 1, 1], null)); assert.equal(J(l.cell(0, 2, 2)).text, '7919');
}
const p = J(ms('open pdf', () => K.pdf_open(rd('word-out.pdf'), ''))); const px = ms('draw a PDF page', () => K.pdf_render(p.src, 0, undefined, 1.5)); assert(px.w > 800);

// Everything of the Word-like tabs in one document, read back by test/check.py.
const w = K.Doc.from_text(['หัวเรื่องหลัก', 'ย่อหน้าแรกของเอกสารสำหรับทดสอบ', 'ข้อความที่จะแสดงข้อคิดเห็น', 'ก่อนตาราง', 'ท้ายเอกสาร'].join('\n')), q = (n, v = {}) => J(w.cmd(n, JSON.stringify(v)));
const pick = (p, a, b) => w.select(p, a, p, b), end = () => w.nav('docend', false);
q('who', { name: 'ผู้ตรวจ', date: '2026-12-24T10:00:00Z' });
pick(0, 0, 0); w.format_para(JSON.stringify({ style: 'Heading1' }));
pick(2, 0, 7); q('comment_add', { text: 'ช่วยดูตรงนี้' });
pick(1, 8, 8); q('note', { end: false, text: 'เชิงอรรถทดสอบ' });
end(); w.enter(); w.insert_table(3, 3); w.insert('10', false); w.tab(false); w.insert('20', false); w.tab(false); q('formula', { fn: 'sum', dir: 'left' }); q('table_style', { head: '1F3F8F', ink: 'FFFFFF', band: 'E8EEFB', line: '1F3F8F' });
end(); q('caption', { label: 'ตารางที่', text: 'ผลรวม' }); end(); w.enter(); q('equation', { src: 'x=(-b±√(b^2-4ac))/(2a)' });
end(); w.enter(); q('shape', { geo: 'roundRect', w: 160, h: 60, fill: 'E8EEFB', line: '1F3F8F', text: 'ในรูปร่าง', wrap: 'square' });
end(); w.enter(); w.insert('คอลัมน์ '.repeat(60), false); q('break', { kind: 'nextPage' }); q('cols', { n: 2, gap: 24, line: true }); w.insert('ส่วนใหม่ '.repeat(80), false);
q('watermark', { text: 'ร่าง', diag: true }); q('pageborder', { style: 'double', w: 1, color: '1F3F8F', all: true }); q('back', { color: 'FFFDF5' }); w.set_hf(JSON.stringify({ head: 'หัวเอกสาร', num: 1, pos: 'bc' }));
q('track', { on: true }); end(); w.insert(' เพิ่มทีหลัง', false); pick(4, 0, 4); w.delete(true, false); q('track', { on: false });
wr('full.docx', ms('save the full document', () => w.save())); wr('full.pdf', ms('export it to PDF', () => w.pdf('full')));
const w2 = K.Doc.open(rd('full.docx')); assert.equal(w2.text(), w.text()); assert.equal(J(w2.state()).pages, J(w.state()).pages);
const letter = K.Doc.from_text('เรียน '); letter.nav('docend', false); letter.cmd('merge_field', '{"name":"ชื่อ"}');
wr('letters.docx', letter.merge(JSON.stringify({ fields: ['ชื่อ'], rows: [['สมชาย'], ['สมหญิง'], ['A & <B>']] })).save());
wr('compared.docx', K.Doc.from_text('หนึ่ง สอง สี่\nท้าย').compare(K.Doc.from_text('หนึ่ง สอง สาม\nท้าย'), 'ผู้เทียบ').save());
console.log('ok');
