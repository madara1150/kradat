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
ms('view 40 x 15 cells', () => b.view(0, [1, 1, 40, 15])); b.input(0, 3, 6, '=BAHTTEXT(D2)'); wr('excel-out.xlsx', ms('save xlsx', () => b.save()));
assert(J(K.Sheet.open(rd('chart.xlsx'), 'x').info()).lost.includes('กราฟ'));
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
