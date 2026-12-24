// The document editor's ribbon, menus and dialogs. Mixed into DocEd.
import { K, J, draw, errText, isReal, localFamilies, useLocal, openLocalFonts, canLocal } from './core.js';
import { h, tb, gap, icon, menu, pop, closePop, colors, tiles, pic, PALETTE, MARKS, toast, dialog, field, input, select, clamp } from './ui.js';
import { CM, FONTS, SIZES, STYLE_TH, SYMBOLS, PAPER, MARGINS, THAI_DAYS, THAI_MONTHS, BULLETS, NUMBERS, LEVELS, UNDERLINES, SHAPES, SHAPE_TH, TEXTBOX, WORDART, EQUATIONS, MATH_SIGNS, WATERMARKS, PAGE_COLORS, THEMES, STYLE_SETS, SPACINGS, TABLE_STYLES, COVERS } from './docdata.js';

const TABS = [['home', 'หน้าแรก'], ['insert', 'แทรก'], ['design', 'ออกแบบ'], ['layout', 'เค้าโครง'], ['refs', 'การอ้างอิง'], ['mail', 'การส่งจดหมาย'], ['review', 'รีวิว'], ['view', 'มุมมอง'], ['thai', 'ภาษาไทย'], ['table', 'ตาราง'], ['obj', 'รูปร่าง']];
const OK = [['ยกเลิก', null], ['ใช้', true, 'primary']];
const AL = [['left', 'ชิดซ้าย'], ['center', 'กึ่งกลาง'], ['right', 'ชิดขวา']];
const hex = c => c ? c.slice(1).toUpperCase() : null;
const num = v => { const x = parseFloat(K.thai_tool('arabicdigits', String(v)).replace(/,/g, '')); return Number.isFinite(x) ? x : null; };
const range = (a, b) => Array.from({ length: b - a + 1 }, (_, i) => a + i);
const swatch = c => h('i.sw', { style: `background:${c}` });

/** A dialog of fields. rows: [key, label, kind, value, options], ['', label, 'pair', [row, row]], or a node. Resolves to the values, or null. */
async function form(title, rows, buttons = OK) {
  const get = {};
  const one = ([key, label, kind, val, o = {}]) => {
    let e;
    if (kind === 'sel') { e = select(o.opts, String(val)); get[key] = () => e.value; }
    else if (kind === 'area') { e = h('textarea.f', { value: val || '', rows: o.rows || 4, placeholder: o.hint || '' }); get[key] = () => e.value; }
    else if (kind === 'color') { e = h('input.f', { type: 'color', value: '#' + (val || '000000') }); get[key] = () => hex(e.value); }
    else if (kind === 'num') {
      const u = o.unit || 1, was = val == null ? '' : String(+(val / u).toFixed(2));
      e = input(was, { inputMode: 'decimal', placeholder: o.hint || '' });
      get[key] = () => { if (e.value === was) return val ?? null; const x = num(e.value); return x == null ? null : clamp(x * u, o.min ?? 0, o.max ?? 2000); };
    } else { e = input(val || '', { placeholder: o.hint || '', ...(o.list && { list: o.list }) }); get[key] = () => e.value; }
    e.setAttribute('aria-label', label || o.label || ''); e.autofocus = !!o.first; return e;
  };
  const body = rows.filter(Boolean).map(r => {
    if (!Array.isArray(r)) return r;
    if (r[2] === 'check') { const e = h('input', { type: 'checkbox', checked: !!r[3] }); get[r[0]] = () => e.checked; return h('label.ck', {}, e, r[1]); }
    if (r[2] === 'pair') return field(r[1], h('div.two', {}, r[3].map(one)));
    const e = one(r); return r[2] === 'area' && !r[1] ? e : field(r[1], e);
  });
  const v = await dialog(title, body, buttons);
  return v == null ? null : { $: v, ...Object.fromEntries(Object.entries(get).map(([k, f]) => [k, f()])) };
}

function csv(s) {
  const sep = ['\t', ';', ','].map(c => [c, s.split('\n')[0].split(c).length]).sort((a, b) => b[1] - a[1])[0][0], out = [[]];
  let cell = '', q = false;
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (q) { if (c === '"') { if (s[i + 1] === '"') { cell += c; i++; } else q = false; } else cell += c; }
    else if (c === '"' && !cell) q = true;
    else if (c === sep) { out.at(-1).push(cell); cell = ''; }
    else if (c === '\n') { out.at(-1).push(cell); cell = ''; out.push([]); }
    else if (c !== '\r') cell += c;
  }
  out.at(-1).push(cell);
  return out.filter(r => r.some(x => x.trim()));
}

export const Menus = {
  // ---- ribbon ----
  buildTools(bar) {
    const b = this.b = {};
    const combo = (label, w, fn) => { const s = h('span'), e = h('button.tb.combo', { type: 'button', title: label, 'aria-label': label, style: `width:${w}px`, onpointerdown: x => x.preventDefault(), onclick: () => fn(e) }, s, icon('car', 'i car')); e.set = t => { if (s.textContent !== t) s.textContent = t; }; return e; };
    const al = (k, l, key) => b['a' + k] = tb(k, l, () => this.para({ align: k }), { key });
    const sw = (e, c) => { const i = h('span.swatch', { style: `background:${c}` }); e.append(i); e.sw = i; return e; };
    const big = (ic, l, fn, o = {}) => tb(ic, o.tip || l, fn, { ...o, text: l, big: true });
    const go = f => () => this.do(f), run = (n, v) => () => this.run(n, v), M = { menu: 1 };
    const grp = (label, ...kids) => h('div.grp', { role: 'group', 'aria-label': label }, kids), duo = (a, c) => h('div.duo', {}, h('div', {}, a), h('div', {}, c));
    const lists = (l, ic, set) => b[ic] = tb(ic, l, a => this.listMenu(a, set), M);
    const row = {
      home: [
        grp('คลิปบอร์ด', big('paste', 'วาง', () => this.clip('paste'), { key: 'Ctrl+V' }), h('div.duo', {}, h('div', {}, tb('cut', 'ตัด', () => this.clip('cut'), { key: 'Ctrl+X' }), tb('copy', 'คัดลอก', () => this.clip('copy'), { key: 'Ctrl+C' })), h('div', {}, b.brush = tb('brush', 'คัดลอกรูปแบบ แล้วลากทับข้อความปลายทาง', () => this.brush()), tb('eraser', 'ล้างรูปแบบ', () => this.fm({ clear: true }), { key: 'Ctrl+\\' })))),
        grp('ตัวอักษร', duo([b.font = combo('ฟอนต์', 158, a => this.fontMenu(a)), b.size = combo('ขนาดตัวอักษร', 60, a => this.sizeMenu(a)), tb('bigger', 'เพิ่มขนาดตัวอักษร', () => this.size(1), { key: 'Ctrl+]' }), tb('smaller', 'ลดขนาดตัวอักษร', () => this.size(-1), { key: 'Ctrl+[' }),
          tb('font', 'ตัวพิมพ์เล็ก ใหญ่', a => menu(a, [...[['upper', 'ตัวพิมพ์ใหญ่ทั้งหมด', 'ABC'], ['lower', 'ตัวพิมพ์เล็กทั้งหมด', 'abc'], ['title', 'ขึ้นต้นคำด้วยตัวใหญ่', 'Abc Def']].map(([k, label, r]) => ({ label, key: r, off: !this.s.sel, fn: () => this.thai(k) })), '-', { label: 'แบบอักษรทั้งหมด…', key: 'Ctrl+D', fn: () => this.fontBox() }]), M)],
        [b.bold = tb('bold', 'ตัวหนา', () => this.flip('b', 'bold'), { key: 'Ctrl+B' }), b.italic = tb('italic', 'ตัวเอียง', () => this.flip('i', 'italic'), { key: 'Ctrl+I' }), b.u = tb('under', 'ขีดเส้นใต้', a => this.underMenu(a), { ...M, key: 'Ctrl+U' }), b.strike = tb('strike', 'ขีดฆ่า', () => this.flip('strike', 'strike')),
          b.sub = tb('sub', 'ตัวห้อย', () => this.fm({ va: this.s.va === -1 ? 0 : -1 }), { key: 'Ctrl+=' }), b.sup = tb('sup', 'ตัวยก', () => this.fm({ va: this.s.va === 1 ? 0 : 1 }), { key: 'Ctrl+Shift+=' }),
          b.hl = sw(tb('hl', 'เน้นข้อความ', a => colors(a, MARKS, c => this.fm({ hl: c ? c.slice(1) : 'none' }), 'ไม่เน้น'), M), 'transparent'), b.color = sw(tb('color', 'สีตัวอักษร', a => colors(a, PALETTE, c => this.fm({ color: c ? c.slice(1) : 'auto' }), 'สีอัตโนมัติ'), M), '#000')])),
        grp('ย่อหน้า', duo([lists('จุดนำ', 'bullets', BULLETS), lists('ตัวเลข', 'numbers', NUMBERS), lists('รายการหลายระดับ', 'levels', LEVELS), tb('outdent', 'เยื้องออก', () => this.para({ indent: -36 })), tb('indent', 'เยื้องเข้า', () => this.para({ indent: 36 })), tb('sort', 'เรียงลำดับ', () => this.sortBox()), b.marks = tb('para', 'แสดงเครื่องหมายจัดรูปแบบ', () => this.marks(), { key: 'Ctrl+Shift+8' })],
          [al('left', 'ชิดซ้าย', 'Ctrl+L'), al('center', 'กึ่งกลาง', 'Ctrl+E'), al('right', 'ชิดขวา', 'Ctrl+R'), al('justify', 'เต็มแนว', 'Ctrl+J'), al('thai', 'กระจายแบบไทย', 'Ctrl+Shift+J'), tb('line', 'ระยะบรรทัดและย่อหน้า', a => this.lineMenu(a), M), tb('fill', 'แรเงาย่อหน้า', a => colors(a, PALETTE, c => this.para({ shade: hex(c) }), 'ไม่แรเงา'), M), tb('border', 'เส้นขอบย่อหน้า', a => this.borderMenu(a), M)])),
        b.gallery = h('div.grp.gallery', { role: 'group', 'aria-label': 'รูปแบบ' }), b.style = tb('car', 'รูปแบบทั้งหมด', a => this.styleMenu(a)),
        grp('แก้ไข', duo([tb('search', 'ค้นหาและแทนที่', () => this.openFind(true), { key: 'Ctrl+F', text: 'ค้นหา' })], [tb('cursor', 'เลือกทั้งหมด', () => this.move(d => d.select_all()), { key: 'Ctrl+A', text: 'เลือกหมด' })]))],
      insert: [
        grp('หน้า', big('cover', 'หน้าปก', () => this.coverBox()), big('blank', 'หน้าว่าง', run('blank')), big('pagebreak', 'ตัวแบ่งหน้า', go(d => d.special('page')), { key: 'Ctrl+Enter' })),
        grp('ภาพประกอบ', big('table', 'ตาราง', a => this.tableMenu(a), M), big('image', 'รูปภาพ', () => this.pickImage()), big('shapes', 'รูปร่าง', a => this.shapeMenu(a), M), big('textbox', 'กล่องข้อความ', a => this.textboxMenu(a), M), big('wordart', 'อักษรศิลป์', a => this.wordartMenu(a), M)),
        grp('ลิงก์', b.link = big('link', 'ลิงก์', () => this.linkBox()), big('bookmark', 'ที่คั่นหน้า', () => this.bookmarkBox()), big('comment', 'ข้อคิดเห็น', () => this.commentBox(), { key: 'Ctrl+Alt+M' })),
        grp('หัวและท้าย', big('hf', 'หัว/ท้ายกระดาษ', () => this.headFoot(), { tip: 'หัวกระดาษและท้ายกระดาษ' }), big('num', 'เลขหน้า', a => this.numMenu(a), M)),
        grp('ข้อความ', big('dropcap', 'ตัวขึ้นต้นใหญ่', a => menu(a, [0, 2, 3, 4].map(n => ({ label: n ? `สูง ${n} บรรทัด` : 'ไม่มี', on: !n && !this.s.drop, fn: run('dropcap', { lines: n }) }))), M), big('calendar', 'วันที่', a => menu(a, this.dateItems()), M), big('rule', 'เส้นคั่น', a => this.ruleMenu(a), M), big('equation', 'สมการ', a => this.equationMenu(a), M), big('omega', 'สัญลักษณ์', a => this.symbols(a), M))],
      design: [
        grp('รูปแบบเอกสาร', big('look', 'ชุดรูปแบบ', a => this.setMenu(a), M), big('palette', 'ชุดสี', a => this.themeMenu(a), M), big('font', 'ฟอนต์ทั้งเอกสาร', a => this.fontMenu(a, f => this.allFont(f)), M), big('space', 'ระยะย่อหน้า', a => menu(a, SPACINGS.map(([label, line, after]) => ({ label, sub: `บรรทัด ${line} เว้นหลัง ${after} พอยต์`, fn: run('styles', { list: [{ name: 'Normal', para: { line, before: 0, after } }] }) }))), M)),
        grp('พื้นหลังหน้า', b.watermark = big('mark', 'ลายน้ำ', a => this.markMenu(a), M), big('fill', 'สีหน้ากระดาษ', a => colors(a, PAGE_COLORS, c => this.run('back', { color: c === '#ffffff' ? null : hex(c) }), 'ไม่มีสี'), M), b.pageborder = big('pageborder', 'เส้นขอบหน้า', () => this.pageBorderBox()))],
      layout: [
        grp('ตั้งค่าหน้ากระดาษ', big('margins', 'ระยะขอบ', a => this.marginMenu(a), M), big('turn', 'การวางแนว', a => menu(a, [['แนวตั้ง', false], ['แนวนอน', true]].map(([label, l]) => ({ label, on: this.s.w > this.s.h === l, fn: run('page', { landscape: l }) }))), M), big('page', 'ขนาด', a => this.paperMenu(a), M), big('columns', 'คอลัมน์', a => this.columnMenu(a), M), big('pagebreak', 'ตัวแบ่ง', a => this.breakMenu(a), M), big('nums', 'เลขบรรทัด', a => this.lineNumMenu(a), M), big('resize', 'ตั้งค่าหน้า', () => this.pageSetup(), { tip: 'ตั้งค่าหน้ากระดาษทั้งหมด' })),
        grp('ย่อหน้า', duo([h('span.lb', {}, 'เยื้องซ้าย'), b.iL = this.spin1('เยื้องซ้าย', 'left', CM, .5), h('span.lb', {}, 'เว้นก่อน'), b.iB = this.spin1('เว้นก่อนย่อหน้า', 'before', 1, 6)], [h('span.lb', {}, 'เยื้องขวา'), b.iR = this.spin1('เยื้องขวา', 'right', CM, .5), h('span.lb', {}, 'เว้นหลัง'), b.iA = this.spin1('เว้นหลังย่อหน้า', 'after', 1, 6)]), big('line', 'ระยะบรรทัด', a => this.lineMenu(a), M), big('para', 'ย่อหน้า', () => this.paraBox(), { tip: 'ตั้งค่าย่อหน้าทั้งหมด' }))],
      refs: [
        grp('สารบัญ', b.toc = big('toc', 'สารบัญ', a => this.tocMenu(a), M), big('rotr', 'อัปเดตทั้งหมด', () => { this.run('update'); toast('อัปเดตสารบัญ เลขคำบรรยาย และการอ้างอิงแล้ว'); }, { key: 'F9' })),
        grp('เชิงอรรถ', big('note', 'เชิงอรรถ', () => this.noteBox(false), { key: 'Ctrl+Alt+F' }), big('endnote', 'อ้างอิงท้ายเรื่อง', () => this.noteBox(true), { key: 'Ctrl+Alt+D' }), big('down', 'เชิงอรรถถัดไป', () => { this.move(() => this.q('note_next')); this.focus(); })),
        grp('คำบรรยาย', big('caption', 'คำบรรยายภาพ', () => this.captionBox()), big('toc', 'สารบัญภาพ', a => menu(a, ['รูปที่', 'ตารางที่', 'แผนภูมิที่'].map(l => ({ label: `รวม “${l}”`, fn: run('figs', { label: l }) }))), M), big('xref', 'อ้างอิงโยง', () => this.xrefBox(), { tip: 'อ้างอิงถึงหัวข้อ รูป หรือที่คั่นหน้า' }))],
      mail: [
        grp('ผู้รับ', b.people = big('people', 'เลือกผู้รับ', () => this.pickPeople(), { tip: 'เลือกรายชื่อจากไฟล์ .xlsx หรือ .csv' }), b.list = big('rows', 'รายชื่อ', () => this.peopleBox(), { tip: 'ดูและเลือกผู้รับ' })),
        grp('ช่องข้อมูล', big('field', 'แทรกช่องผสาน', a => this.fieldMenu(a), M)),
        grp('ผลลัพธ์', b.preview = big('eye', 'ดูตัวอย่าง', () => this.mergeNow(true), { tip: 'เปิดจดหมายฉบับแรกในแท็บใหม่' }), b.merge1 = big('mail', 'ผสานทั้งหมด', () => this.mergeNow(false), { tip: 'สร้างเอกสารใหม่ที่มีจดหมายของทุกคน' })), h('span.hint', {}, b.mailInfo = h('span', {}, ''))],
      review: [
        grp('พิสูจน์อักษร', big('count', 'นับจำนวนคำ', () => this.countBox())),
        grp('ข้อคิดเห็น', big('comment', 'ข้อคิดเห็นใหม่', () => this.commentBox(), { key: 'Ctrl+Alt+M' }), big('prev', 'ก่อนหน้า', () => this.nextComment(-1), { tip: 'ข้อคิดเห็นก่อนหน้า' }), big('next', 'ถัดไป', () => this.nextComment(1), { tip: 'ข้อคิดเห็นถัดไป' })),
        grp('ติดตาม', b.track = big('track', 'ติดตามการแก้ไข', () => this.track(), { key: 'Ctrl+Shift+E' }), b.final = big('eye', 'มุมมองการแก้ไข', a => menu(a, [{ label: 'แสดงการแก้ไขทั้งหมด', on: !this.s.final, fn: () => this.view('final', false) }, { label: 'แสดงแบบที่ยอมรับแล้ว', on: this.s.final, fn: () => this.view('final', true) }]), M), b.pane = big('side', 'แผงรีวิว', () => this.toggleReview())),
        grp('การเปลี่ยนแปลง', big('yes', 'ยอมรับ', a => this.changeMenu(a, 'accept', 'ยอมรับ'), M), big('no', 'ปฏิเสธ', a => this.changeMenu(a, 'reject', 'ปฏิเสธ'), M), big('up', 'ก่อนหน้า', () => this.move(() => this.q('change', { op: 'prev' })), { tip: 'การแก้ไขก่อนหน้า' }), big('down', 'ถัดไป', () => this.move(() => this.q('change', { op: 'next' })), { tip: 'การแก้ไขถัดไป' })),
        grp('อื่นๆ', big('compare', 'เปรียบเทียบ', () => this.compare(), { tip: 'เทียบกับไฟล์ฉบับเดิม' }), big('people', 'ชื่อผู้รีวิว', () => this.nameBox()))],
      view: [
        grp('แสดง', b.side2 = big('side', 'โครงเรื่อง', () => this.toggleSide()), b.ruler = big('ruler', 'ไม้บรรทัด', () => { this.ruler.el.hidden = !this.ruler.el.hidden; localStorage.ruler = this.ruler.el.hidden ? '' : '1'; this.ruler.key = ''; this.update(); }), b.marks2 = big('para', 'เครื่องหมาย', () => this.marks(), { tip: 'แสดงเครื่องหมายจัดรูปแบบ' })),
        grp('ซูม', big('search', 'ซูม', a => menu(a, [50, 75, 100, 125, 150, 200, 300].map(z => ({ label: z + '%', on: Math.round(this.zoom * 100) === z, fn: () => this.setZoom(z / 100) }))), M), big('page', '100%', () => this.setZoom(1)), big('one', 'หนึ่งหน้า', () => { this.two = false; this.fitPage(); }), b.two = big('two', 'สองหน้า', () => { this.two = !this.two; if (this.two) this.fit(); else this.update(); }), big('wide', 'ความกว้างหน้า', () => this.fit())),
        grp('ไปที่', big('xref', 'ไปที่', () => this.goBox(), { key: 'Ctrl+G', tip: 'ไปที่หน้าหรือที่คั่นหน้า' }))],
      thai: [
        grp('แก้ข้อความ', big('keyb', 'แก้ลืมเปลี่ยนภาษา', () => this.thai('layout'), { key: 'Ctrl+Shift+L', tip: 'แก้ข้อความที่ลืมเปลี่ยนภาษา' }), big('letter', 'ซ่อมสระ วรรณยุกต์', () => this.thai('normalize'), { tip: 'ซ่อมสระและวรรณยุกต์' })),
        grp('ตัวเลข', big(null, 'เป็นเลขไทย', () => this.thai('thaidigits'), { glyph: '๑๒๓', tip: 'แปลงเป็นเลขไทย' }), big(null, 'เป็นเลขอารบิก', () => this.thai('arabicdigits'), { glyph: '123', tip: 'แปลงเป็นเลขอารบิก' }), big(null, 'เงินเป็นตัวหนังสือ', () => this.baht(), { glyph: '฿', tip: 'จำนวนเงินเป็นตัวหนังสือ' })),
        grp('อื่นๆ', big('calendar', 'วันที่ไทย', a => menu(a, this.dateItems()), M), big('thai', 'กระจายแบบไทย', () => this.para({ align: 'thai' }), { key: 'Ctrl+Shift+J' }))],
      table: [
        grp('ลักษณะ', big('table', 'ลักษณะตาราง', a => this.tableStyles(a), M), big('fill', 'สีพื้น', a => colors(a, PALETTE, c => this.do(d => d.cell_fill(c ? c.slice(1) : undefined)), 'ไม่ลงสี'), M), big('border', 'เส้นขอบ', a => this.cellBorders(a), M)),
        grp('แถวและคอลัมน์', big('rows', 'แถว', a => menu(a, this.tableItems().filter(i => i.g === 'r')), M), big('cols', 'คอลัมน์', a => menu(a, this.tableItems().filter(i => i.g === 'c')), M), big('merge', 'ผสานช่อง', go(d => d.merge_cells()), { tip: 'ลากเลือกหลายช่องแล้วกด เพื่อผสานเป็นช่องเดียว' }), big('split', 'แยกช่อง', go(d => d.split_cell()))),
        grp('ขนาดและการวาง', big('width', 'ขนาด', a => menu(a, [{ label: 'ความกว้างคอลัมน์นี้…', fn: () => this.colWidth() }, { label: 'ความสูงแถวนี้…', fn: () => this.rowHeight() }, '-', { label: 'พอดีกับข้อความ', fn: run('table_fit') }, { label: 'ทุกคอลัมน์กว้างเท่ากัน', fn: go(d => d.table_look('even', 0)) }]), M), big('valign', 'แนวตั้งในช่อง', a => menu(a, [['top', 'ชิดบน'], ['center', 'กึ่งกลาง'], ['bottom', 'ชิดล่าง']].map(([v, label]) => ({ label, on: this.s.table?.valign === v, fn: run('cell_valign', { v }) }))), M), big('center', 'ตำแหน่งตาราง', a => menu(a, [{ label: 'ชิดซ้าย', fn: go(d => d.table_look('left', 0)) }, { label: 'กึ่งกลางหน้า', fn: go(d => d.table_look('center', 0)) }]), M)),
        grp('ข้อมูล', b.headrow = big('headrow', 'หัวซ้ำทุกหน้า', run('row_head'), { tip: 'แสดงแถวแรกซ้ำทุกหน้า' }), big('sort', 'เรียงลำดับ', () => this.sortBox()), big('sum', 'สูตร', a => this.formulaMenu(a), M), big('totext', 'เป็นข้อความ', a => menu(a, [['\t', 'คั่นด้วยแท็บ'], [', ', 'คั่นด้วยจุลภาค'], ['\n', 'ช่องละย่อหน้า']].map(([sep, label]) => ({ label, fn: run('table_text', { sep }) }))), M), big('trash', 'ลบตาราง', go(d => d.table_op('deltable'))))],
      obj: [
        b.gShape = grp('รูปร่าง', big('shapes', 'เปลี่ยนรูปร่าง', a => this.shapeMenu(a, true), M), b.oFill = big('fill', 'สีเติม', a => colors(a, PALETTE, c => this.run('obj_set', { fill: hex(c) || 'none' }), 'ไม่เติมสี'), M), big('pen', 'เส้น', a => this.lineLook(a), M), b.oText = big('textedit', 'แก้ข้อความ', () => this.write()), b.oVal = big('valign', 'จัดข้อความ', a => menu(a, [...['ชิดบน', 'กึ่งกลาง', 'ชิดล่าง'].map((label, i) => ({ label, on: this.s.obj?.valign === i, fn: run('obj_set', { valign: i }) })), '-', ...AL.map(([v, label]) => ({ label, ic: v, on: this.s.obj?.align === v, fn: run('obj_set', { align: v }) }))]), M)),
        b.gMath = grp('สมการ', big('equation', 'แก้สมการ', () => this.equationBox())),
        b.gPlace = grp('จัดเรียง', big('flow', 'ตัดข้อความ', a => this.wrapMenu(a), M), big('place', 'ตำแหน่ง', a => this.placeMenu(a), M), big('rotr', 'หมุน', a => menu(a, [{ label: 'หมุนขวา 90°', fn: () => this.turnObj(90) }, { label: 'หมุนซ้าย 90°', fn: () => this.turnObj(-90) }, { label: 'ไม่หมุน', fn: run('obj_set', { rot: 0 }) }, ...(this.s.obj?.kind === 'shape' ? ['-', { label: 'พลิกซ้ายขวา', ic: 'flip', fn: run('obj_set', { flip: 'h' }) }, { label: 'พลิกบนล่าง', fn: run('obj_set', { flip: 'v' }) }] : [])]), M)),
        grp('ขนาด', big('resize', 'ขนาด', () => this.objSize()), big('alt', 'คำอธิบายภาพ', () => this.altBox(), { tip: 'ข้อความแทนภาพสำหรับผู้ใช้โปรแกรมอ่านจอ' }), big('caption', 'คำบรรยาย', () => this.captionBox()), big('trash', 'ลบ', go(d => d.delete_sel())))],
    };
    b.tabs = {}; b.rows = {};
    const tabs = h('div.tabs-in', { role: 'tablist', 'aria-label': 'กลุ่มเครื่องมือ' }, TABS.map(([k, l]) => b.tabs[k] = h('button.rt' + (k === 'table' || k === 'obj' ? '.ctx' : ''), { type: 'button', role: 'tab', onpointerdown: e => e.preventDefault(), onclick: () => this.setTab(k) }, l)));
    for (const [k, l] of TABS) b.rows[k] = h('div.rowt', { role: 'tabpanel', 'aria-label': l }, row[k]);
    bar.replaceChildren(h('div.top', {},
      b.side = tb('side', 'โครงเรื่อง', () => this.toggleSide()), b.undo = tb('undo', 'เลิกทำ', () => this.do(d => d.undo(false)), { key: 'Ctrl+Z' }), b.redo = tb('redo', 'ทำซ้ำ', () => this.do(d => d.undo(true)), { key: 'Ctrl+Y' }), gap(), tabs), ...Object.values(b.rows));
    this.styles = null; this.looks = '';
    this.setTab(this.tab || 'home');
  },
  /** A number box in the ribbon for one paragraph setting. */
  spin1(label, key, unit, step) {
    const put = v => { this.para({ [key]: clamp(v * unit, 0, 400) }); };
    const e = input('', { inputMode: 'decimal', 'aria-label': label, title: label + (unit === 1 ? ' (พอยต์)' : ' (ซม.)'), onchange: () => { const v = num(e.value); if (v != null) put(v); else this.tools(); }, onkeydown: x => {
      x.stopPropagation();
      if (x.key === 'Enter') { x.preventDefault(); e.blur(); this.focus(); } else if (x.key === 'Escape') { this.tools(true); this.focus(); }
      else if (x.key === 'ArrowUp' || x.key === 'ArrowDown') { x.preventDefault(); put(Math.max(0, (num(e.value) || 0) + (x.key === 'ArrowUp' ? step : -step))); e.focus(); }
    } });
    e.classList.add('f', 'spin'); e.show = () => { if (document.activeElement !== e || e.dataset.force) e.value = +((this.s[key] || 0) / unit).toFixed(2); };
    return e;
  },
  setTab(k) {
    this.tab = k; closePop();
    for (const [n] of TABS) { this.b.rows[n].hidden = n !== k; this.b.tabs[n].ariaSelected = String(n === k); }
    this.tools();
  },
  tools() {
    const b = this.b, s = this.s;
    if (!b?.undo?.isConnected || !s) return;
    const o = s.obj, press = (e, on) => { e.ariaPressed = String(!!on); };
    b.tabs.table.hidden = !s.inTable; b.tabs.obj.hidden = !o;
    if (o) { b.tabs.obj.textContent = { image: 'รูปภาพ', math: 'สมการ', shape: 'รูปร่าง' }[o.kind]; b.gShape.hidden = o.kind !== 'shape'; b.gMath.hidden = o.kind !== 'math'; b.gPlace.hidden = o.kind === 'math'; b.oFill.hidden = b.oText.hidden = b.oVal.hidden = !!o.straight; }
    if (!s.inTable && this.tab === 'table' || !o && this.tab === 'obj') return this.setTab('home');
    b.undo.disabled = !s.undo; b.redo.disabled = !s.redo;
    const l = this.look;
    for (const k of ['bold', 'italic', 'u', 'strike']) press(b[k], l[k]);
    press(b.sup, s.va === 1); press(b.sub, s.va === -1); press(b.link, s.link); press(b.brush, this.painting); press(b.marks, s.marks); press(b.marks2, s.marks);
    for (const k of ['left', 'center', 'right', 'justify', 'thai']) press(b['a' + k], l.align === k);
    const id = s.base ?? s.list, has = L => L.some(x => x[0] === id);
    press(b.bullets, s.list && (has(BULLETS) || s.listFmt === 'bullet')); press(b.levels, has(LEVELS)); press(b.numbers, s.list && !has(LEVELS) && s.listFmt !== 'bullet');
    press(b.side, !this.side.hidden); press(b.side2, !this.side.hidden); press(b.ruler, !this.ruler.el.hidden); press(b.two, this.two);
    press(b.track, s.track); press(b.final, s.final); press(b.pane, !this.rev_.hidden); press(b.watermark, s.watermark); press(b.pageborder, s.pageborder); press(b.headrow, s.table?.head);
    b.font.set(l.font); b.size.set(String(+l.size.toFixed(1)));
    b.color.sw.style.background = '#' + l.color; b.hl.sw.style.background = s.hl ? '#' + s.hl : 'transparent';
    for (const k of ['iL', 'iR', 'iB', 'iA']) b[k].show();
    const n = this.people?.rows.filter((_, i) => !this.people.off.has(i)).length;
    b.list.disabled = b.preview.disabled = b.merge1.disabled = !this.people;
    b.mailInfo.textContent = this.people ? `${this.people.name}  ผู้รับ ${n.toLocaleString()} คน` : 'เริ่มจากเลือกไฟล์รายชื่อที่แถวแรกเป็นชื่อคอลัมน์ แล้วแทรกช่องผสานลงในจดหมาย';
    if (this.tab === 'home') this.gallery();
  },
  /** Style tiles in the first tab, each in its own look. */
  gallery() {
    const g = this.b.gallery, s = this.s;
    if (!this.styles) this.styles = J(this.d.styles());
    const key = JSON.stringify(this.styles);
    if (this.looks !== key) {
      this.looks = key;
      const first = ['normal', 'title', 'subtitle', 'heading 1', 'heading 2', 'heading 3', 'quote'], at = n => { const i = first.indexOf(n.toLowerCase()); return i < 0 ? 99 : i; };
      g.replaceChildren(...[...this.styles].sort((a, b) => at(a[1]) - at(b[1])).map(([id, n, l]) => h('button.sty', { type: 'button', title: STYLE_TH[n.toLowerCase()] || n, 'data-id': id, onpointerdown: e => e.preventDefault(), onclick: () => this.para({ style: id }) }, h('span', { style: this.styleCss(l, 11, 19) }, STYLE_TH[n.toLowerCase()] || n))));
    }
    for (const e of g.children) e.ariaPressed = String(e.dataset.id === s.style);
  },
  styleCss: (l, a = 13, b = 22) => `font-family:"${l.font || 'inherit'}","Noto Sans Thai",sans-serif;font-size:${clamp((l.size || 14) * .95, a, b)}px;${l.b ? 'font-weight:700;' : ''}${l.i ? 'font-style:italic;' : ''}${l.color && l.color !== 'auto' && l.color !== '000000' && l.color !== 'FFFFFF' ? `color:color-mix(in oklch, #${l.color} 82%, var(--ink))` : ''}`,

  // ---- text ----
  brush() {
    this.painting = !this.painting; this.el.classList.toggle('paint', this.painting);
    if (this.painting) { this.d.pick_format(); toast('ลากทับข้อความที่ต้องการให้หน้าตาเหมือนกัน กด Esc เพื่อยกเลิก'); }
    this.tools(); this.focus();
  },
  paintNow() { this.painting = false; this.el.classList.remove('paint'); this.do(d => d.put_format()); },
  thai(what) {
    const all = !this.s.sel;
    const n = this.do(d => d.transform(what));
    toast(n ? (all && what !== 'layout' ? `แก้แล้วทั้งเอกสาร ${n} ย่อหน้า` : 'แก้แล้ว') : 'ไม่มีอะไรต้องแก้');
  },
  fontMenu(a, use = f => this.font(f)) {
    const fams = [...new Set([...FONTS, ...localFamilies()])], cur = this.look.font;
    const list = h('div', { style: 'max-height:340px;overflow:auto' });
    const fill = q => list.replaceChildren(...fams.filter(f => f.toLowerCase().includes(q.toLowerCase())).slice(0, 400).map(f => h('button.mi', { type: 'button', 'aria-checked': String(f === cur), onclick: () => { closePop(); use(f); } }, h('span', {}, f), !isReal(f) && !localFamilies().includes(f) && h('span.r', {}, 'ใช้ตัวใกล้เคียง'))));
    const q = input('', { placeholder: 'ค้นหาฟอนต์', style: 'width:100%;margin-bottom:5px', oninput: () => fill(q.value), onkeydown: e => { if (e.key === 'Enter') { e.preventDefault(); list.querySelector('.mi')?.click(); } } });
    fill('');
    if (pop(a, [q, list, canLocal() && !localFamilies().length && h('button.mi', { type: 'button', onclick: async () => {
      closePop();
      if (await openLocalFonts(true)) { await this.ready(); this.styles = null; this.update(); toast('ใช้ฟอนต์ในเครื่องได้แล้ว'); } else toast('ยังไม่ได้รับอนุญาตให้อ่านฟอนต์ในเครื่อง', true);
    } }, icon('folder'), 'ใช้ฟอนต์ที่ลงไว้ในเครื่องนี้')])) q.focus();
  },
  sizeMenu(a) {
    const cur = this.look.size, q = input(String(cur), { style: 'width:100%;margin-bottom:5px', inputMode: 'decimal', 'aria-label': 'ขนาด', onkeydown: e => { if (e.key === 'Enter') { e.preventDefault(); const v = num(q.value); if (v > 0) { closePop(); this.fm({ size: clamp(v, 1, 400) }); } } } });
    const p = pop(a, [q, SIZES.map(n => h('button.mi', { type: 'button', 'aria-checked': String(n === cur), onclick: () => { closePop(); this.fm({ size: n }); } }, String(n)))]);
    if (p) { p.style.minWidth = '90px'; q.select(); }
  },
  underMenu(a) {
    const s = this.s, cur = s.u ? s.ul || 'single' : null;
    menu(a, [...UNDERLINES.map(([k, label, css]) => ({ label, style: `text-decoration:underline ${css};text-underline-offset:3px`, on: cur === k, fn: () => this.fm(cur === k ? { u: false } : { ul: k }) })), '-', { label: 'ไม่ขีดเส้นใต้', off: !cur, fn: () => this.fm({ u: false }) }, { label: 'สีเส้นใต้…', off: !cur, fn: () => colors(a, PALETTE, c => this.fm({ uc: hex(c) }), 'สีเดียวกับตัวอักษร') }]);
  },
  async fontBox() {
    const s = this.s, l = this.look;
    const v = await form('แบบอักษร', [
      ['font', 'ฟอนต์', 'text', l.font], ['', 'ขนาด และสี', 'pair', [['size', '', 'num', l.size, { min: 1, max: 400, label: 'ขนาด' }], ['color', '', 'color', l.color, { label: 'สี' }]]],
      ['', 'ขีดเส้นใต้', 'pair', [['ul', '', 'sel', s.u ? s.ul || 'single' : '', { opts: [['', 'ไม่มี'], ...UNDERLINES.map(u => [u[0], u[1]])], label: 'แบบเส้นใต้' }]]],
      ['caps', 'ตัวพิมพ์อังกฤษ', 'sel', s.caps, { opts: [[0, 'ตามที่พิมพ์'], [1, 'ตัวใหญ่ทั้งหมด'], [2, 'ตัวใหญ่ขนาดเล็ก']] }], ['sp', 'ช่องไฟ (พอยต์)', 'num', s.sp, { min: -5, max: 50 }],
      h('div.cks', {}), ['b', 'ตัวหนา', 'check', l.bold], ['i', 'ตัวเอียง', 'check', s.italic], ['strike', 'ขีดฆ่า', 'check', s.strike && !s.dstrike], ['dstrike', 'ขีดฆ่าสองเส้น', 'check', s.dstrike], ['hidden', 'ซ่อนข้อความนี้', 'check', s.hidden]]);
    if (!v) return this.focus();
    const o = {}, put = (k, x, was) => { if (x !== was) o[k] = x; };
    put('font', v.font.trim() || l.font, l.font); put('size', v.size || l.size, l.size); put('color', v.color, l.color); put('caps', +v.caps, s.caps); put('sp', v.sp ?? 0, s.sp); put('b', v.b, !!l.bold); put('i', v.i, s.italic); put('hidden', v.hidden, s.hidden);
    if (v.ul !== (s.u ? s.ul || 'single' : '')) Object.assign(o, v.ul ? { ul: v.ul } : { u: false });
    if (v.dstrike !== s.dstrike) o.dstrike = v.dstrike; else if (v.strike !== (s.strike && !s.dstrike)) o.strike = v.strike;
    if (o.font) await useLocal(o.font);
    if (Object.keys(o).length) this.fm(o); else this.focus();
  },
  styleName(id) { const n = (this.styles ||= J(this.d.styles())).find(x => x[0] === id)?.[1] || 'เนื้อความ'; return STYLE_TH[n.toLowerCase()] || n; },
  styleBy(name) { const s = J(this.d.styles()).find(x => x[1].toLowerCase() === name); if (s) this.para({ style: s[0] }); },
  styleMenu(a) {
    this.styles = J(this.d.styles());
    menu(a, [...this.styles.map(([id, n, l]) => ({ label: STYLE_TH[n.toLowerCase()] || n, style: this.styleCss(l), on: this.s.style === id, fn: () => this.para({ style: id }) })), '-',
      { label: 'สร้างรูปแบบใหม่จากข้อความนี้…', fn: () => this.newStyle() }, { label: `ปรับ “${this.styleName(this.s.style)}” ให้เหมือนข้อความนี้`, sub: 'ทุกย่อหน้าที่ใช้รูปแบบนี้จะเปลี่ยนตาม', fn: () => this.setStyles('style_match', { id: this.s.style }) }, { label: `แก้รูปแบบ “${this.styleName(this.s.style)}”…`, fn: () => this.editStyle() }]);
  },
  setStyles(name, v) { const r = this.run(name, v); this.styles = null; this.tools(); return r; },
  async newStyle() { const v = await form('รูปแบบใหม่', [['name', 'ชื่อ', 'text', '', { hint: 'เช่น หมายเหตุ' }]], [['ยกเลิก', null], ['สร้าง', true, 'primary']]); if (v?.name.trim()) this.setStyles('style_new', { name: v.name }); else this.focus(); },
  async editStyle() {
    const id = this.s.style, l = (this.styles ||= J(this.d.styles())).find(x => x[0] === id)?.[2] || {}, dec = { hint: 'เท่าเดิม' };
    const v = await form(`แก้รูปแบบ “${this.styleName(id)}”`, [['font', 'ฟอนต์', 'text', l.font], ['', 'ขนาด และสี', 'pair', [['size', '', 'num', l.size, { min: 1, max: 400, label: 'ขนาด' }], ['color', '', 'color', l.color === 'auto' ? '' : l.color, { label: 'สี' }]]],
      ['align', 'จัดแนว', 'sel', '', { opts: [['', 'เท่าเดิม'], ...AL, ['justify', 'เต็มแนว'], ['thai', 'กระจายแบบไทย']] }], ['', 'เว้นก่อน / หลัง (พอยต์)', 'pair', [['before', '', 'num', null, dec], ['after', '', 'num', null, dec]]], ['line', 'ระยะบรรทัด (เท่า)', 'num', null, { ...dec, min: .5, max: 10 }], ['b', 'ตัวหนา', 'check', l.b], ['i', 'ตัวเอียง', 'check', l.i]]);
    if (!v) return this.focus();
    const text = {}, para = {}; for (const k of ['font', 'size', 'color', 'b', 'i']) if (v[k] != null && v[k] !== '' && v[k] !== (l[k] ?? (k === 'color' ? '000000' : undefined))) text[k] = v[k];
    if (v.align) para.align = v.align; for (const k of ['before', 'after', 'line']) if (v[k] != null) para[k] = v[k];
    if (text.font) await useLocal(text.font);
    this.setStyles('styles', { list: [{ id, text, para }] });
  },

  // ---- paragraphs ----
  listMenu(a, set) {
    const s = this.s, id = s.base ?? s.list;
    pop(a, [h('div.lists' + (set === BULLETS ? '.dots' : ''), {}, set.map(([n, l]) => h('button.li', { type: 'button', 'aria-pressed': String(id === n), title: l, onclick: () => { closePop(); this.para({ list: n }); } }, l.split(/\s{2,}/).map(x => h('span', {}, x))))),
      s.list > 0 && [h('hr'), h('button.mi', { type: 'button', onclick: () => { closePop(); this.para({ list: id }); } }, 'เอารายการออก'), s.listFmt !== 'bullet' && [h('button.mi', { type: 'button', onclick: () => { closePop(); this.run('restart', { start: 1 }); } }, 'เริ่มนับ 1 ใหม่ตรงนี้'), h('button.mi', { type: 'button', onclick: () => { closePop(); this.run('restart'); } }, 'นับต่อจากรายการก่อนหน้า'), h('button.mi', { type: 'button', onclick: async () => { closePop(); const v = await form('เริ่มนับจาก', [['n', 'เลขเริ่มต้น', 'num', 1, { min: 0, max: 9999 }]]); if (v) this.run('restart', { start: Math.round(v.n ?? 1) }); } }, 'เริ่มนับจากเลขอื่น…')]]]);
  },
  lineMenu(a) {
    const s = this.s;
    menu(a, [...[1, 1.15, 1.5, 2, 2.5, 3].map(n => ({ label: `ระยะบรรทัด ${n}`, on: s.line === n || n === 1 && s.line == null && s.exact == null, fn: () => this.para({ line: n }) })), '-',
      { label: 'ย่อหน้าแรก 2.5 ซม.', on: Math.abs(s.first - 2.5 * CM) < 1, fn: () => this.para({ first: s.first > 1 ? 0 : 2.5 * CM }) }, { label: 'เว้นก่อนย่อหน้า 6 พอยต์', on: s.before >= 6, fn: () => this.para({ before: s.before >= 6 ? 0 : 6 }) }, { label: 'เว้นหลังย่อหน้า 6 พอยต์', on: s.after >= 6, fn: () => this.para({ after: s.after >= 6 ? 0 : 6 }) }, '-', { label: 'ตั้งค่าย่อหน้า…', fn: () => this.paraBox() }]);
  },
  borderMenu(a) {
    const set = kind => () => this.para({ border: kind && { kind, style: 'single', w: .75, color: '000000' } });
    menu(a, [['bottom', 'เส้นล่าง'], ['top', 'เส้นบน'], ['topbottom', 'เส้นบนและล่าง'], ['box', 'กรอบทั้งสี่ด้าน'], ['between', 'กรอบและเส้นคั่นทุกย่อหน้า'], ['left', 'เส้นซ้าย'], ['right', 'เส้นขวา']].map(([k, label]) => ({ label, fn: set(k) })).concat('-', { label: 'ไม่มีเส้น', off: !this.s.bordered, fn: set(null) }, { label: 'เส้นขอบและแรเงา…', fn: () => this.borderBox() }));
  },
  async borderBox() {
    const v = await form('เส้นขอบและแรเงาย่อหน้า', [['kind', 'ด้านที่มีเส้น', 'sel', 'box', { opts: [['', 'ไม่มีเส้น'], ['box', 'กรอบทั้งสี่ด้าน'], ['between', 'กรอบและเส้นคั่น'], ['bottom', 'ล่าง'], ['top', 'บน'], ['topbottom', 'บนและล่าง'], ['left', 'ซ้าย'], ['right', 'ขวา']] }], ['style', 'แบบเส้น', 'sel', 'single', { opts: [['single', 'เส้นเดียว'], ['double', 'เส้นคู่'], ['dotted', 'จุด'], ['dashed', 'ขีดประ'], ['thick', 'เส้นหนา']] }], ['', 'หนา (พอยต์) และสี', 'pair', [['w', '', 'num', .75, { min: .25, max: 6 }], ['color', '', 'color', '000000']]], ['on', 'แรเงาพื้น', 'check', !!this.s.shade], ['shade', 'สีพื้น', 'color', this.s.shade || 'E8EEFB']]);
    if (v) this.para({ border: v.kind ? { kind: v.kind, style: v.style, w: v.w || .75, color: v.color } : null, shade: v.on ? v.shade : null }); else this.focus();
  },
  async paraBox() {
    const s = this.s, cm = { unit: CM, max: 400 };
    const v = await form('ย่อหน้า', [
      ['align', 'จัดแนว', 'sel', s.align, { opts: [...AL, ['justify', 'เต็มแนว'], ['thai', 'กระจายแบบไทย']] }], ['', 'เยื้องซ้าย / ขวา (ซม.)', 'pair', [['left', '', 'num', s.left, { ...cm, label: 'เยื้องซ้าย' }], ['right', '', 'num', s.right, { ...cm, label: 'เยื้องขวา' }]]], ['first', 'บรรทัดแรก (ซม.)', 'num', s.first, { unit: CM, min: -200, max: 300 }],
      ['', 'เว้นก่อน / หลัง (พอยต์)', 'pair', [['before', '', 'num', s.before, { max: 300, label: 'เว้นก่อน' }], ['after', '', 'num', s.after, { max: 300, label: 'เว้นหลัง' }]]], ['', 'ระยะบรรทัด', 'pair', [['ln', '', 'num', s.exact || s.line || 1, { min: .5, max: 300, label: 'ระยะบรรทัด' }], ['mode', '', 'sel', s.exact ? 'exact' : 'line', { opts: [['line', 'จำนวนเท่า'], ['exact', 'พอยต์ (คงที่)']], label: 'หน่วย' }]]],
      ['tabs', 'แท็บ (ซม.)', 'text', s.tabs.map(t => +(t[0] / CM).toFixed(2) + ['', 'c', 'r'][t[1]] + (t[2] ? '.' : '')).join('  '), { hint: 'เช่น 4  8c  15r.' }],
      ['keepnext', 'อยู่หน้าเดียวกับย่อหน้าถัดไป', 'check', s.keepnext], ['keeplines', 'ไม่แยกย่อหน้านี้ข้ามหน้า', 'check', s.keeplines], ['newpage', 'เริ่มย่อหน้านี้ที่หน้าใหม่เสมอ', 'check', s.newpage],
      h('p.tip', {}, 'บรรทัดแรกติดลบได้ เพื่อให้บรรทัดถัดไปเยื้องเข้า แท็บเติม c = กึ่งกลาง r = ชิดขวา และ . = มีจุดไข่ปลา')]);
    if (!v) return this.focus();
    // Only what was changed, so several selected paragraphs keep their other differences.
    const o = {};
    for (const k of ['left', 'right', 'first', 'before', 'after']) if (Math.abs((v[k] ?? 0) - s[k]) > .15) o[k] = v[k] ?? 0;
    for (const k of ['align', 'keepnext', 'keeplines', 'newpage']) if (v[k] !== s[k]) o[k] = v[k];
    const x = v.ln || 1; if (v.mode === 'exact') { if (x !== s.exact) o.exact = Math.max(4, x); } else if (s.exact || Math.abs(x - (s.line || 1)) > .005) o.line = Math.min(10, x);
    const tabs = [...K.thai_tool('arabicdigits', v.tabs).matchAll(/(\d+(?:\.\d+)?)\s*([cr]?)(\.?)(?=\s|,|$)/gi)].map(m => [+(m[1] * CM).toFixed(2), { c: 'center', r: 'right' }[m[2].toLowerCase()] || 'left', !!m[3]]);
    if (JSON.stringify(tabs) !== JSON.stringify(s.tabs.map(t => [+(+(t[0] / CM).toFixed(2) * CM).toFixed(2), ['left', 'center', 'right'][t[1]], t[2]]))) o.tabs = tabs;
    if (Object.keys(o).length) this.para(o); else this.focus();
  },
  async sortBox() {
    const v = await form('เรียงลำดับ', [['desc', 'ลำดับ', 'sel', '0', { opts: [['0', 'น้อยไปมาก (ก ถึง ฮ, 1 ถึง 9)'], ['1', 'มากไปน้อย (ฮ ถึง ก, 9 ถึง 1)']] }], ['head', this.s.inTable ? 'แถวแรกเป็นหัวตาราง' : 'ย่อหน้าแรกเป็นหัวข้อ', 'check', this.s.inTable], h('p.tip', {}, this.s.inTable ? 'เรียงทั้งตารางตามคอลัมน์ที่เคอร์เซอร์อยู่' : 'เรียงย่อหน้าที่เลือกไว้')], [['ยกเลิก', null], ['เรียง', true, 'primary']]);
    if (v) this.run('sort', { desc: v.desc === '1', head: v.head }); else this.focus();
  },

  // ---- insert ----
  symbols(a) { pop(a, h('div.syms', {}, SYMBOLS.map(c => h('button', { type: 'button', 'aria-label': 'แทรก ' + c, onclick: () => this.do(d => d.insert(c, false)) }, c)))); },
  dateItems() {
    const d = new Date(), y = d.getFullYear() + 543, m = THAI_MONTHS[d.getMonth()], full = `${d.getDate()} ${m} ${y}`, th = t => K.thai_tool('thaidigits', t), p = n => String(n).padStart(2, '0');
    return [full, th(full), `วัน${THAI_DAYS[d.getDay()]}ที่ ${full}`, `วันที่ ${d.getDate()} เดือน ${m} พ.ศ. ${y}`, `${p(d.getDate())}/${p(d.getMonth() + 1)}/${y}`, `${p(d.getHours())}:${p(d.getMinutes())} น.`].map(t => ({ label: t, fn: () => this.do(x => x.insert(t, false)) }));
  },
  async coverBox() {
    const s = this.s, d = new Date(), sample = { title: 'ชื่อเอกสาร', sub: 'ชื่อรอง', by: 'ผู้จัดทำ', date: `${THAI_MONTHS[d.getMonth()]} ${d.getFullYear() + 543}` };
    let cur = 0, th = 0;
    const look = i => { const { bands, paras } = COVERS[i][1](s.w, s.h, sample, THEMES[th]); let y = s.margins[0]; return pic(66, 93, [['M0 0h66v93H0z', '#fff'], ...bands.map(b => [`M${(b.x || 0) / s.w * 66} ${(b.y || 0) / s.h * 93}h${(b.w || s.w) / s.w * 66}v${Math.max(.8, b.h / s.h * 93)}h${-(b.w || s.w) / s.w * 66}z`, '#' + b.color]), ...paras.map(p => { y += p.before || 0; const sz = p.t[0][1].size, w = Math.min(1, p.t[0][0].length * sz * .45 / s.w) * 66, x = p.align === 'center' ? 33 - w / 2 : (s.margins[3] + (p.left || 0)) / s.w * 66, r = [`M${x} ${(y + sz * .5) / s.h * 93}h${w}`, null, '#' + p.t[0][1].color, sz / s.h * 60]; y += sz * 1.4 + (p.after || 0); return r; })]); };
    const box = h('div.picks', {}), dots = h('div.dots'), show = () => { box.replaceChildren(...COVERS.map(([n], i) => h('button.tile', { type: 'button', 'aria-pressed': String(i === cur), onclick: () => { cur = i; show(); } }, look(i), h('span', {}, n)))); dots.replaceChildren(...THEMES.map(([n, m], i) => h('button', { type: 'button', title: n, 'aria-label': n, 'aria-pressed': String(i === th), style: `background:#${m}`, onclick: () => { th = i; show(); } }))); };
    show();
    const v = await form('หน้าปก', [box, dots, ['title', 'ชื่อเอกสาร', 'text', '', { hint: sample.title }], ['sub', 'ชื่อรอง', 'text', '', { hint: sample.sub }], ['by', 'ผู้จัดทำ', 'text', localStorage.reviewer || '', { hint: sample.by }], ['date', 'วันที่', 'text', sample.date]], [['ยกเลิก', null], ['แทรกหน้าปก', true, 'primary']]);
    if (!v) return this.focus();
    for (const k in sample) v[k] = v[k].trim() || (k === 'sub' ? ' ' : sample[k]);
    this.run('cover', COVERS[cur][1](s.w, s.h, v, THEMES[th])); this.stage.scrollTop = 0;
  },
  shapeArt(g, w = 26, ht = 20) {
    if (g === 'arrow' || g === 'arrow2') return pic(w, ht, [[`M3 ${ht - 3}L${w - 4} 4M${w - 11} 4h7v7${g === 'arrow2' ? `M3 ${ht - 10}v7h7` : ''}`, null, 'currentColor', 1.4]]);
    if (g === 'line') return pic(w, ht, [[`M3 ${ht - 3}L${w - 3} 3`, null, 'currentColor', 1.4]]);
    const d = this.q('shape_view', { geo: g, w: w - 4, h: ht - 4 }).map(i => i[1]).join(''), p = pic(w, ht, [[d, null, 'currentColor', 1.3]]);
    p.setAttribute('viewBox', `-2 -2 ${w} ${ht}`); return p;
  },
  shapeMenu(a, change) {
    const pick = g => () => {
      if (change) return this.run('obj_set', { geo: g });
      const line = SHAPES[0][1].includes(g), t = THEMES[0];
      this.startShape(line ? { geo: 'line', line: t[1], lw: 1.5, tail: g !== 'line', head: g === 'arrow2', wrap: 'front' } : { geo: g, fill: g.endsWith('Pair') ? null : t[3], line: t[1], lw: 1, wrap: 'front', align: 'center', valign: 1, ts: { color: '000000' } });
      toast('ลากบนหน้ากระดาษเพื่อวาด หรือคลิกเพื่อวางขนาดปกติ');
    };
    pop(a, SHAPES.slice(change ? 1 : 0).map(([n, l]) => [h('div.mh', {}, n), tiles(l.map(g => ({ label: SHAPE_TH[g], art: this.shapeArt(g), on: change ? this.s.obj?.geo === g : null, fn: pick(g) })), '.shapes')]));
  },
  textboxMenu(a) {
    pop(a, [tiles(TEXTBOX.map(([label, o]) => ({ label, text: label, art: h('i.tbx', { style: `background:${o.fill ? '#' + o.fill : '#fff'};border-color:${o.line ? '#' + o.line : 'transparent'};color:#${o.ts?.color || '202020'};${o.ts?.i ? 'font-style:italic' : ''}` }, 'กขค'), fn: () => { this.startShape({ geo: 'rect', wrap: 'square', w: 180, h: 70, ...o, open: true }); toast('ลากบนหน้ากระดาษเพื่อวาดกล่อง แล้วพิมพ์ได้เลย'); } })), '.wide')]);
  },
  wordartMenu(a) {
    pop(a, tiles(WORDART.map(([c, bg]) => ({ label: 'อักษรศิลป์', art: h('b.wa', { style: `color:#${c};${bg ? `background:#${bg}` : 'background:#fff'}` }, 'กขค'), fn: async () => {
      const v = await form('อักษรศิลป์', [['text', 'ข้อความ', 'text', this.s.sel ? this.d.copy().slice(0, 80) : '', { hint: 'ข้อความของคุณ' }], ['size', 'ขนาด', 'num', 40, { min: 8, max: 200 }], ['rot', 'หมุน (องศา)', 'num', 0, { min: -360, max: 360 }]], [['ยกเลิก', null], ['แทรก', true, 'primary']]);
      if (!v) return this.focus();
      const text = v.text.trim() || 'ข้อความของคุณ', n = [...text].filter(ch => !/[\u0e31\u0e34-\u0e3a\u0e47-\u0e4e]/.test(ch)).length;
      this.run('shape', { geo: 'rect', wrap: 'topbottom', w: clamp(n * v.size * .56 + 30, 60, 480), h: v.size * 1.9, fill: bg || null, line: null, text, align: 'center', valign: 1, ts: { size: v.size, b: true, color: c } });
      if (v.rot) this.run('obj_set', { rot: v.rot }); this.setTab('obj');
    } })), '.wide'));
  },
  ruleMenu(a) { menu(a, [['single', .75, 'เส้นบาง'], ['single', 2.25, 'เส้นหนา'], ['double', .75, 'เส้นคู่'], ['dotted', 1, 'เส้นจุด'], ['dashed', 1, 'เส้นประ']].map(([style, w, label]) => ({ label, art: h('i.rl', { style: `border-top:${Math.max(style === 'double' ? 3 : 1, w)}px ${style === 'single' ? 'solid' : style}` }), fn: () => this.run('rule', { style, w, color: '404040' }) }))); },
  mathArt(src, size, dark) {
    const v = this.q('equation_view', { src, size }), r = devicePixelRatio || 1, c = h('canvas.math', { width: Math.ceil((v.w + 8) * r), height: Math.ceil((v.h + 6) * r), style: `width:${v.w + 8}px;height:${v.h + 6}px` }), x = c.getContext('2d');
    x.fillStyle = '#fff'; x.fillRect(0, 0, c.width, c.height); x.translate(4 * r, 3 * r); draw(x, v.items, r); return c;
  },
  equationMenu(a) { menu(a, [{ label: 'พิมพ์สมการใหม่…', key: 'Alt+=', fn: () => this.equationBox(true) }, '-', ...EQUATIONS.map(([label, src]) => ({ label, art: h('span.mth', {}, this.mathArt(src, 15)), fn: () => this.run('equation', { src }) }))]); },
  async equationBox(fresh) {
    const old = !fresh && this.s.obj?.kind === 'math' ? this.s.obj.src : '', view = h('div.mview'), src = h('textarea.f', { value: old, rows: 2, placeholder: 'เช่น x=(-b±√(b^2-4ac))/(2a)', 'aria-label': 'สมการ', style: 'width:100%;font-family:"Cambria Math",serif;font-size:17px' });
    const show = () => { try { view.replaceChildren(src.value.trim() ? this.mathArt(src.value, 26) : h('span', {}, 'ตัวอย่างจะขึ้นตรงนี้')); } catch (e) { view.textContent = errText(e); } };
    src.oninput = show; show();
    const v = await dialog('สมการ', [view, src, h('div.syms.sm', {}, MATH_SIGNS.map(c => h('button', { type: 'button', onclick: () => { src.setRangeText(c, src.selectionStart, src.selectionEnd, 'end'); src.focus(); show(); } }, c))), h('p.tip', {}, 'a/b เศษส่วน   x^2 ตัวยก   x_1 ตัวห้อย   √(…) ราก   ใส่วงเล็บครอบส่วนที่ยาวกว่าหนึ่งตัว')], [['ยกเลิก', null], [old ? 'ใช้' : 'แทรก', () => src.value, 'primary']]);
    if (v?.trim()) this.run(old ? 'obj_set' : 'equation', { src: v }); else this.focus();
  },
  openLink() {
    const u = this.s.link;
    if (/^(https?|mailto):/i.test(u || '')) window.open(u, '_blank', 'noopener');
    else if (u?.startsWith('#')) { this.move(() => this.q('goto', { name: u.slice(1) })); this.scrollToCaret(); } else toast('ลิงก์นี้ชี้ไปที่อื่นที่โปรแกรมนี้เปิดให้ไม่ได้', true);
  },
  async linkBox() {
    const s = this.s, old = s.link, marks = this.q('bookmarks'), web = !old?.startsWith('#');
    const v = await form('ลิงก์', [['url', 'ที่อยู่เว็บหรืออีเมล', 'text', web ? old : '', { hint: 'https://…' }], marks.length > 0 && ['to', 'หรือที่คั่นหน้า', 'sel', web ? '' : old.slice(1), { opts: [['', 'ไม่ใช้'], ...marks.map(m => [m[0], m[0]])] }], !s.sel && !old && ['text', 'ข้อความที่แสดง', 'text', '', { hint: 'เว้นว่างได้ จะใช้ที่อยู่เว็บแทน' }]], [['ยกเลิก', null], old && ['เอาลิงก์ออก', 'off'], ['ใช้', true, 'primary']].filter(Boolean));
    if (!v) return this.focus();
    const u = v.$ === 'off' ? '' : v.to ? '#' + v.to : v.url.trim();
    if (!u && v.$ !== 'off') return this.focus();
    const url = !u || /^(https?:|mailto:|#)/i.test(u) ? u : /^[^\s@/]+@[^\s@/]+$/.test(u) ? 'mailto:' + u : /^[a-z][a-z\d+.-]*:/i.test(u) ? null : 'https://' + u;
    if (url === null) return toast('ใช้ได้เฉพาะที่อยู่เว็บหรืออีเมล', true);
    this.do(d => d.set_link(url, v.text || (v.to && !s.sel && !old ? v.to : '')));
  },
  async bookmarkBox() {
    const list = this.q('bookmarks'), name = input('', { placeholder: 'เช่น สรุปผล' });
    let v; const close = x => { v = x; name.closest('dialog').close(); };
    const box = h('div.rows', {}, list.length ? list.map(([n]) => h('div.rw', {}, icon('bookmark'), h('button.out', { type: 'button', onclick: () => close(['go', n]) }, n), h('button.ib', { type: 'button', title: 'ลบ', 'aria-label': 'ลบที่คั่นหน้า ' + n, onclick: () => close(['del', n]) }, icon('trash')))) : h('div.empty', {}, 'ยังไม่มีที่คั่นหน้าในเอกสารนี้'));
    const r = await dialog('ที่คั่นหน้า', [box, field('เพิ่มที่นี่ ชื่อ', name)], [['ปิด', null], ['เพิ่ม', () => name.value.trim(), 'primary']]);
    if (v?.[0] === 'go') { this.move(() => this.q('goto', { name: v[1] })); this.scrollToCaret(); this.focus(); } else if (v) this.run('bookmark_del', { name: v[1] }); else if (r) this.run('bookmark', { name: r }); else this.focus();
  },
  async pickImage() { const f = await this.app.pick('image/png,image/jpeg'); if (f) this.image(f); },
  async image(f) { const b = new Uint8Array(await f.arrayBuffer()); this.do(d => d.insert_image(b)); },
  tableMenu(a) {
    const cap = h('div.cap', {}, 'เลือกขนาดตาราง'), cells = [];
    const g = h('div.pick', { onpointermove: e => { const i = cells.indexOf(e.target); if (i < 0) return; const r = i >> 3, c = i & 7; cells.forEach((x, j) => x.classList.toggle('on', j >> 3 <= r && (j & 7) <= c)); cap.textContent = `${r + 1} แถว × ${c + 1} คอลัมน์`; },
      onclick: e => { const i = cells.indexOf(e.target); if (i < 0) return; closePop(); this.do(d => d.insert_table((i >> 3) + 1, (i & 7) + 1)); this.setTab('table'); } });
    for (let i = 0; i < 64; i++) cells.push(g.appendChild(h('i')));
    const item = (l, fn) => h('button.mi', { type: 'button', onclick: () => { closePop(); fn(); } }, l);
    pop(a, [g, cap, h('hr'), item('กำหนดขนาดเอง…', async () => { const v = await form('แทรกตาราง', [['r', 'จำนวนแถว', 'num', 5, { min: 1, max: 500 }], ['c', 'จำนวนคอลัมน์', 'num', 3, { min: 1, max: 30 }]], [['ยกเลิก', null], ['แทรก', true, 'primary']]); if (v) { this.do(d => d.insert_table(Math.round(v.r || 1), Math.round(v.c || 1))); this.setTab('table'); } }),
      this.s.sel && !this.s.inTable && item('แปลงข้อความที่เลือกเป็นตาราง…', async () => { const v = await form('แปลงข้อความเป็นตาราง', [['sep', 'แบ่งคอลัมน์ที่', 'sel', '\t', { opts: [['\t', 'แท็บ'], [',', 'จุลภาค ( , )'], [';', 'อัฒภาค ( ; )'], ['  ', 'เว้นวรรคสองครั้ง']] }]]); if (v) { this.run('text_table', { sep: v.sep }); if (this.s.inTable) this.setTab('table'); } })]);
  },

  // ---- header, footer, page ----
  numMenu(a) { menu(a, [{ label: 'ใส่เลขหน้า…', fn: () => this.headFoot(true) }, { label: 'รูปแบบและเลขเริ่มต้น…', fn: () => this.numBox() }, { label: 'เอาเลขหน้าออก', fn: () => { const v = J(this.d.hf()); this.do(d => d.set_hf(JSON.stringify({ ...v, num: 0 }))); } }]); },
  async numBox() {
    const s = this.s, v = await form('รูปแบบเลขหน้า', [['fmt', 'ตัวเลข', 'sel', s.numfmt, { opts: [['decimal', '1, 2, 3'], ['thaiNumbers', '๑, ๒, ๓'], ['thaiLetters', 'ก, ข, ค'], ['lowerLetter', 'a, b, c'], ['upperLetter', 'A, B, C'], ['lowerRoman', 'i, ii, iii'], ['upperRoman', 'I, II, III']] }], ['start', 'เริ่มที่เลข', 'num', s.numstart, { max: 9999, hint: s.secs > 1 ? 'นับต่อจากส่วนก่อน' : '1' }], s.secs > 1 && ['all', 'ใช้กับทุกส่วนของเอกสาร', 'check', false]]);
    if (v) this.run('pagenum', { fmt: v.fmt, start: v.start == null ? null : Math.round(v.start), all: !!v.all }); else this.focus();
  },
  async headFoot(numToo) {
    const v = J(this.d.hf());
    const r = await form('หัวกระดาษ ท้ายกระดาษ และเลขหน้า', [['', 'หัวกระดาษ', 'pair', [['head', '', 'text', v.head, { hint: 'เช่น ชื่อหน่วยงาน', label: 'หัวกระดาษ' }], ['headAl', '', 'sel', v.headAl, { opts: AL }]]], ['', 'ท้ายกระดาษ', 'pair', [['foot', '', 'text', v.foot, { label: 'ท้ายกระดาษ' }], ['footAl', '', 'sel', v.footAl, { opts: AL }]]],
      ['', 'เลขหน้า', 'pair', [['num', '', 'sel', numToo && !v.num ? 1 : v.num, { opts: [[0, 'ไม่ใส่'], [1, '1, 2, 3'], [2, '๑, ๒, ๓'], [3, '- ๑ -, - ๒ -'], [4, 'หน้า 1 จาก 9'], [5, 'หน้า ๑ จาก ๙']], label: 'เลขหน้า' }], ['pos', '', 'sel', v.pos, { opts: [['tc', 'ด้านบน กึ่งกลาง'], ['tr', 'ด้านบน ชิดขวา'], ['bc', 'ด้านล่าง กึ่งกลาง'], ['br', 'ด้านล่าง ชิดขวา']], label: 'ตำแหน่ง' }]]], ['skip1', 'ไม่แสดงในหน้าแรก', 'check', v.skip1],
      v.rich && h('p.tip', {}, 'ไฟล์นี้มีหัวหรือท้ายกระดาษที่ซับซ้อนกว่านี้ เช่น รูปหรือตาราง ถ้ากด “ใช้” ของเดิมจะถูกแทนที่')]);
    if (r) this.do(d => d.set_hf(JSON.stringify({ ...r, num: +r.num }))); else this.focus();
  },
  marginMenu(a) {
    const s = this.s;
    menu(a, [...MARGINS.map(([label, t, r, b, l]) => ({ label, sub: `บน ${t} ล่าง ${b} ซ้าย ${l} ขวา ${r} ซม.`, on: [t, r, b, l].every((v, i) => Math.abs(v * CM - s.margins[i]) < 1), fn: () => this.run('page', { top: t * CM, right: r * CM, bottom: b * CM, left: l * CM }) })), '-', { label: 'กำหนดเอง…', fn: () => this.pageSetup() }]);
  },
  paperMenu(a) { const s = this.s, land = s.w > s.h, [w, ht] = land ? [s.h, s.w] : [s.w, s.h]; menu(a, [...PAPER.map(([, label, x, y]) => ({ label, on: Math.abs(x - w) < 3 && Math.abs(y - ht) < 3, fn: () => this.run('page', land ? { w: y, h: x } : { w: x, h: y }) })), '-', { label: 'กำหนดเอง…', fn: () => this.pageSetup() }]); },
  async pageSetup() {
    const s = this.s, ls = s.w > s.h, [w, ht] = ls ? [s.h, s.w] : [s.w, s.h], cur = PAPER.find(p => Math.abs(p[2] - w) < 3 && Math.abs(p[3] - ht) < 3), cm = { unit: CM, max: 1500 }, m = s.margins;
    const v = await form('ตั้งค่าหน้ากระดาษ', [['size', 'ขนาด', 'sel', cur?.[0] || '', { opts: [...PAPER.map(p => [p[0], p[1]]), ['', 'กำหนดเอง']] }], ['', 'กว้าง / สูง (ซม.)', 'pair', [['w', '', 'num', w, { ...cm, label: 'กว้าง' }], ['h', '', 'num', ht, { ...cm, label: 'สูง' }]]], ['dir', 'แนว', 'sel', ls ? 'l' : 'p', { opts: [['p', 'แนวตั้ง'], ['l', 'แนวนอน']] }],
      ['', 'ขอบบน / ล่าง (ซม.)', 'pair', [['top', '', 'num', m[0], { ...cm, label: 'ขอบบน' }], ['bottom', '', 'num', m[2], { ...cm, label: 'ขอบล่าง' }]]], ['', 'ขอบซ้าย / ขวา (ซม.)', 'pair', [['left', '', 'num', m[3], { ...cm, label: 'ขอบซ้าย' }], ['right', '', 'num', m[1], { ...cm, label: 'ขอบขวา' }]]], ['', 'หัว / ท้ายห่างขอบ (ซม.)', 'pair', [['header', '', 'num', s.hdist, { ...cm, label: 'หัวกระดาษห่างขอบบน' }], ['footer', '', 'num', s.fdist, { ...cm, label: 'ท้ายกระดาษห่างขอบล่าง' }]]],
      s.secs > 1 && ['all', 'ใช้กับทุกส่วนของเอกสาร', 'check', false]]);
    if (!v) return this.focus();
    const p = PAPER.find(x => x[0] === v.size), own = Math.abs((v.w ?? w) - w) > .5 || Math.abs((v.h ?? ht) - ht) > .5, [a, b] = p && !(own && p === cur) ? [p[2], p[3]] : [v.w || w, v.h || ht];
    this.run('page', { ...(v.dir === 'l' ? { w: b, h: a } : { w: a, h: b }), top: v.top ?? m[0], right: v.right ?? m[1], bottom: v.bottom ?? m[2], left: v.left ?? m[3], header: v.header ?? s.hdist, footer: v.footer ?? s.fdist, all: !!v.all });
  },
  columnMenu(a) {
    const s = this.s, sel = s.sel && !s.obj, set = o => () => this.run('cols', { gap: 28, ...o, sel });
    const art = cs => pic(24, 26, [['M.5 .5h23v25H.5z', '#fff', '#8a93a6'], ...cs.map(([x, w]) => [range(0, 5).map(i => `M${x} ${5 + i * 3.2}h${w}`).join(''), null, '#5a6472', 1])]);
    menu(a, [[1, '', 'หนึ่งคอลัมน์', [[4, 16]]], [2, '', 'สองคอลัมน์', [[4, 7], [13, 7]]], [3, '', 'สามคอลัมน์', [[3, 5], [9.5, 5], [16, 5]]], [2, 'left', 'ซ้ายแคบ', [[4, 4], [10, 10]]], [2, 'right', 'ขวาแคบ', [[4, 10], [16, 4]]]].map(([n, kind, label, cs]) => ({ label, art: art(cs), on: !kind && s.cols === n, fn: set({ n, kind }) })).concat('-', { label: 'กำหนดเอง…', fn: () => this.columnBox() }));
  },
  async columnBox() {
    const s = this.s, sel = s.sel && !s.obj, v = await form('คอลัมน์', [['n', 'จำนวน', 'num', s.cols, { min: 1, max: 8 }], ['gap', 'ระยะห่าง (ซม.)', 'num', s.colgap, { unit: CM, max: 200 }], ['line', 'มีเส้นคั่นระหว่างคอลัมน์', 'check', s.colline], ['to', 'ใช้กับ', 'sel', sel ? 'sel' : 'sec', { opts: [sel && ['sel', 'ข้อความที่เลือก'], ['sec', s.secs > 1 ? 'ส่วนนี้ของเอกสาร' : 'ทั้งเอกสาร'], s.secs > 1 && ['all', 'ทั้งเอกสาร']].filter(Boolean) }]]);
    if (v) this.run('cols', { n: Math.round(v.n || 1), gap: v.gap ?? 28, line: v.line, sel: v.to === 'sel', all: v.to === 'all' }); else this.focus();
  },
  breakMenu(a) {
    const br = (kind, label, sub) => ({ label, sub, fn: () => this.run('break', { kind }) });
    menu(a, [{ head: 'ตัวแบ่งหน้า' }, { label: 'หน้า', sub: 'เริ่มหน้าใหม่ตรงนี้', key: 'Ctrl+Enter', fn: () => this.do(d => d.special('page')) }, { label: 'คอลัมน์', sub: 'ข้อความต่อจากนี้ไปคอลัมน์ถัดไป', key: 'Ctrl+Shift+Enter', fn: () => this.do(d => d.special('column')) },
      { head: 'ตัวแบ่งส่วน' }, br('nextPage', 'หน้าถัดไป', 'ส่วนใหม่ตั้งขนาดและแนวกระดาษเองได้'), br('continuous', 'ต่อเนื่อง', 'ส่วนใหม่ในหน้าเดิม'), br('evenPage', 'หน้าคู่ถัดไป'), br('oddPage', 'หน้าคี่ถัดไป'), this.s.secs > 1 && '-', this.s.secs > 1 && { label: 'รวมส่วนนี้กับส่วนถัดไป', fn: () => this.run('unbreak') }]);
  },
  lineNumMenu(a) {
    const s = this.s, set = (mode, by = 1) => () => this.run('lines', { mode, by });
    menu(a, [{ label: 'ไม่มี', on: !s.lines, fn: set('none') }, { label: 'ต่อเนื่องทั้งเอกสาร', on: s.lines === 'all', fn: set('all') }, { label: 'เริ่มใหม่ทุกหน้า', on: s.lines === 'page', fn: set('page') }, { label: 'เริ่มใหม่ทุกส่วน', on: s.lines === 'section', fn: set('section') }, '-', { label: 'แสดงทุก 5 บรรทัด', on: s.linesby === 5, off: !s.lines, fn: set(s.lines || 'page', s.linesby === 5 ? 1 : 5) }]);
  },

  // ---- design ----
  setMenu(a) {
    const t = this.theme || THEMES[0];
    pop(a, [tiles(STYLE_SETS.map(([n, make]) => { const l = make(t), by = k => l.find(x => x.name === k), css = x => `color:#${x.text.color};${x.text.b ? 'font-weight:700;' : ''}text-align:${x.para.align || 'left'};${x.para.shade ? `background:#${x.para.shade};` : ''}${x.para.border ? 'border-bottom:1px solid currentColor;' : ''}`;
      return { label: n, text: n, art: h('i.sset', {}, h('b', { style: css(by('Title')) + 'font-size:12px' }, 'ชื่อเรื่อง'), h('b', { style: css(by('heading 1')) + 'font-size:10px' }, 'หัวข้อ'), h('span', {}, 'ข้อความตัวอย่าง')), fn: async () => { for (const x of l) if (x.text.font) await useLocal(x.text.font); this.setStyles('styles', { list: l }); } }; }), '.wide')]);
  },
  themeMenu(a) {
    menu(a, THEMES.map(t => ({ label: t[0], art: h('span.sws', {}, t.slice(1).map(c => swatch('#' + c))), on: this.theme === t, fn: () => { this.theme = t; this.setStyles('styles', { list: [['Title', 1], ['heading 1', 1], ['heading 2', 2], ['heading 3', 2]].map(([name, i]) => ({ name, text: { color: t[i] } })) }); } })));
  },
  async allFont(font) { await useLocal(font); this.setStyles('styles', { list: ['Normal', 'Title', 'Subtitle', 'heading 1', 'heading 2', 'heading 3'].filter(n => n === 'Normal' || J(this.d.styles()).some(s => s[1].toLowerCase() === n.toLowerCase())).map(name => ({ name, text: { font } })) }); toast(`เปลี่ยนฟอนต์ของรูปแบบทั้งหมดเป็น ${font} แล้ว ข้อความที่ตั้งฟอนต์เองไว้ยังเหมือนเดิม`); },
  markMenu(a) {
    menu(a, [...WATERMARKS.map(t => ({ label: t, fn: () => this.run('watermark', { text: t, color: 'BFBFBF', diag: true }) })), '-', { label: 'กำหนดเอง…', fn: async () => { const v = await form('ลายน้ำ', [['text', 'ข้อความ', 'text', '', { hint: 'เช่น ใช้ภายในเท่านั้น' }], ['font', 'ฟอนต์', 'text', 'TH Sarabun New'], ['color', 'สี', 'color', 'BFBFBF'], ['diag', 'วางเฉียง', 'check', true]]); if (v?.text.trim()) this.run('watermark', { text: v.text, font: v.font, color: v.color, diag: v.diag }); else this.focus(); } }, this.s.watermark && { label: 'เอาลายน้ำออก', ic: 'trash', fn: () => this.run('watermark', { text: null }) }]);
  },
  async pageBorderBox() {
    const s = this.s, v = await form('เส้นขอบหน้า', [['style', 'แบบเส้น', 'sel', 'single', { opts: [['none', 'ไม่มี'], ['single', 'เส้นเดียว'], ['double', 'เส้นคู่'], ['dotted', 'จุด'], ['dashed', 'ขีดประ'], ['thick', 'เส้นหนา']] }], ['w', 'หนา (พอยต์)', 'num', 1, { min: .25, max: 6 }], ['color', 'สี', 'color', '1F3F8F'], s.secs > 1 && ['all', 'ใช้กับทุกส่วนของเอกสาร', 'check', true]]);
    if (v) this.run('pageborder', { style: v.style, w: v.w || 1, color: v.color, all: v.all ?? true }); else this.focus();
  },

  // ---- references ----
  tocMenu(a) {
    const go = o => () => this.do(d => d.toc(o));
    menu(a, this.s.toc ? [{ label: 'อัปเดตสารบัญ', sub: 'ใช้หัวข้อและเลขหน้าล่าสุด', fn: go('update') }, { label: 'ลบสารบัญ', ic: 'trash', fn: go('remove') }] : [{ label: 'แทรกสารบัญตรงนี้', sub: 'สร้างจากหัวข้อ 1 ถึง 3 พร้อมเลขหน้า', fn: go('insert') }]);
  },
  async noteBox(end, id) {
    const name = end ? 'อ้างอิงท้ายเรื่อง' : 'เชิงอรรถ', v = await form(id == null ? name + 'ใหม่' : 'แก้' + name, [['text', '', 'area', id == null ? '' : this.q('note_text', { id, end }), { rows: 3, hint: end ? 'ข้อความจะอยู่ท้ายเอกสาร' : 'ข้อความจะอยู่ท้ายหน้านี้' }]], [['ยกเลิก', null], [id == null ? 'แทรก' : 'ใช้', true, 'primary']]);
    if (v?.text.trim()) this.run('note', { end, text: v.text.trim(), ...(id != null && { id }) }); else this.focus();
  },
  async captionBox() {
    const o = this.s.obj, t = this.s.inTable && !o, v = await form('คำบรรยาย', [['label', 'คำนำหน้า', 'sel', t ? 'ตารางที่' : 'รูปที่', { opts: ['รูปที่', 'ตารางที่', 'แผนภูมิที่', 'สมการที่'].map(x => [x, x]) }], ['text', 'คำบรรยาย', 'text', '', { hint: 'เช่น ยอดขายปี ๒๕๖๙', first: true }], ['above', 'ตำแหน่ง', 'sel', t ? '1' : '', { opts: [['', 'ใต้ย่อหน้านี้'], ['1', 'เหนือย่อหน้านี้']] }], ['thai', 'ใช้เลขไทย', 'check', localStorage.capThai === '1']], [['ยกเลิก', null], ['แทรก', true, 'primary']]);
    if (!v) return this.focus();
    localStorage.capThai = v.thai ? '1' : ''; this.run('caption', { label: v.label, text: v.text, above: !!v.above, thai: v.thai });
  },
  async xrefBox() {
    const list = this.q('targets'), kinds = { heading: 'หัวข้อ', caption: 'คำบรรยาย', bookmark: 'ที่คั่นหน้า' };
    if (!list.length) return toast('ยังไม่มีหัวข้อ คำบรรยาย หรือที่คั่นหน้าให้อ้างอิงถึง', true);
    const v = await form('อ้างอิงโยง', [['i', 'อ้างถึง', 'sel', 0, { opts: list.map((t, i) => [i, `${kinds[t.kind]}: ${t.text.slice(0, 70)}`]) }], ['what', 'แสดงเป็น', 'sel', 'text', { opts: [['text', 'ข้อความทั้งหมด'], ['label', 'คำนำหน้าและเลข (คำบรรยาย)'], ['page', 'เลขหน้า']] }]], [['ยกเลิก', null], ['แทรก', true, 'primary']]);
    if (v) { const t = list[v.i]; this.run('xref', { p: t.p, what: v.what === 'label' && t.kind !== 'caption' ? 'text' : v.what, name: t.name }); } else this.focus();
  },

  // ---- letters to many people ----
  async pickPeople() {
    const f = await this.app.pick('.xlsx,.csv,.txt'); if (!f) return this.focus();
    try {
      const b = new Uint8Array(await f.arrayBuffer()); let t;
      if (/\.xlsx$/i.test(f.name)) { const s = K.Sheet.open(b, 'x'); try { t = s.csv(0); } finally { s.free(); } } else t = this.app.decode(b).replace(/^\ufeff/, '');
      const [head, ...rows] = csv(t.replace(/^\ufeff/, '')), fields = head?.map((x, i) => x.trim() || `คอลัมน์ ${i + 1}`);
      if (!rows.length) throw Error('ไฟล์นี้ต้องมีแถวหัวตาราง และรายชื่ออย่างน้อยหนึ่งแถว');
      this.people = { name: f.name, fields, rows: rows.map(r => fields.map((_, i) => r[i] ?? '')), off: new Set() };
      this.tools(); toast(`ได้รายชื่อ ${rows.length.toLocaleString()} คน ช่องข้อมูล: ${fields.slice(0, 6).join(', ')}${fields.length > 6 ? '…' : ''}`);
    } catch (e) { toast('อ่านรายชื่อไม่ได้: ' + errText(e), true); }
    this.focus();
  },
  async peopleBox() {
    const p = this.people, box = p.rows.slice(0, 500).map((_, i) => h('input', { type: 'checkbox', checked: !p.off.has(i), 'aria-label': `ผู้รับแถวที่ ${i + 1}` }));
    const ok = await dialog(`ผู้รับจาก ${p.name}`, [h('div.grid', {}, h('table', {}, h('thead', {}, h('tr', {}, h('th'), p.fields.map(f => h('th', {}, f)))), h('tbody', {}, box.map((c, i) => h('tr', {}, h('td', {}, c), p.rows[i].map(x => h('td', {}, x))))))), p.rows.length > 500 && h('p.tip', {}, `แสดง 500 จาก ${p.rows.length} แถว แถวที่เหลือจะรวมอยู่ด้วย`)], OK);
    if (ok) { p.off = new Set(box.flatMap((c, i) => c.checked ? [] : [i])); this.tools(); } this.focus();
  },
  fieldMenu(a) {
    menu(a, [...(this.people?.fields || []).map(n => ({ label: n, ic: 'field', fn: () => this.run('merge_field', { name: n }) })), this.people && '-', { label: 'พิมพ์ชื่อช่องเอง…', fn: async () => { const v = await form('แทรกช่องผสาน', [['name', 'ชื่อคอลัมน์', 'text', '', { hint: 'เช่น ชื่อ' }]], [['ยกเลิก', null], ['แทรก', true, 'primary']]); if (v?.name.trim()) this.run('merge_field', { name: v.name.trim() }); else this.focus(); } }]);
  },
  async mergeNow(one) {
    const p = this.people, rows = p.rows.filter((_, i) => !p.off.has(i)), lost = this.q('merge_names').filter(n => !p.fields.some(f => f.toLowerCase() === n.toLowerCase()));
    if (lost.length) return toast(`ไฟล์รายชื่อไม่มีคอลัมน์ ${lost.join(', ')}`, true);
    try { await this.app.add(new this.constructor(this.app, this.d.merge(JSON.stringify({ fields: p.fields, rows: one ? rows.slice(0, 1) : rows }))), { name: `${this.name} ${one ? '(ตัวอย่าง)' : '(ผสานแล้ว)'}`, dirty: !one }); } catch (e) { toast(errText(e), true); }
  },

  // ---- review ----
  async commentBox(c) {
    const v = await form(c ? 'แก้ข้อคิดเห็น' : 'ข้อคิดเห็นใหม่', [['text', '', 'area', c?.text, { rows: 4, hint: 'พิมพ์ข้อคิดเห็น' }]], [['ยกเลิก', null], [c ? 'ใช้' : 'เพิ่ม', true, 'primary']]);
    if (!v?.text.trim()) return this.focus();
    this.do(() => { this.who(); return c ? this.q('comment_set', { id: c.id, text: v.text.trim() }) : this.q('comment_add', { text: v.text.trim() }); });
    this.toggleReview(true);
  },
  nextComment(step) {
    const l = this.notes; if (!l.length) return toast('เอกสารนี้ยังไม่มีข้อคิดเห็น');
    const [p, c] = this.s.a, cmp = x => x.a[0] - p || x.a[1] - c, t = step > 0 ? l.find(x => cmp(x) > 0) || l[0] : l.findLast(x => cmp(x) < 0) || l.at(-1);
    this.move(d => d.select(...t.a, ...t.b)); this.focus();
  },
  track() { const on = !this.s.track; if (on) this.who(); this.q('track', { on }); this.update({ change: true }); if (on) this.toggleReview(true); this.status(); this.focus(); toast(on ? 'กำลังติดตามการแก้ไข' : 'หยุดติดตามแล้ว การแก้ไขเดิมยังอยู่'); },
  view(name, on) { this.q(name, { on }); this.update(); this.focus(); },
  marks() { this.view('marks', !this.s.marks); },
  changeMenu(a, op, l) { menu(a, [{ label: `${l}รายการนี้ แล้วไปรายการถัดไป`, fn: () => this.do(() => { this.q('change', { op }); if (this.q('changes').length) this.q('change', { op: 'next' }); }) }, { label: `${l}ทั้งหมดในเอกสาร`, fn: () => this.run('change', { op, all: true }) }]); },
  async compare() {
    const f = await this.app.pick('.docx'); if (!f) return this.focus();
    let old;
    try { old = K.Doc.open(new Uint8Array(await f.arrayBuffer())); await this.app.add(new this.constructor(this.app, this.d.compare(old, localStorage.reviewer || 'เปรียบเทียบ')), { name: `${this.name} เทียบกับ ${f.name.replace(/\.docx$/i, '')}`, dirty: true }); this.app.cur.toggleReview(true); } catch (e) { toast('เปรียบเทียบไม่ได้: ' + errText(e), true); } finally { old?.free(); }
  },
  async nameBox() { const v = await form('ชื่อผู้รีวิว', [['name', 'ชื่อ', 'text', localStorage.reviewer, { hint: 'ชื่อที่จะติดไปกับข้อคิดเห็นและการแก้ไข' }]]); if (v) localStorage.reviewer = v.name.trim(); this.focus(); },
  async countBox() {
    const t = J(this.d.stats()), n = v => v.toLocaleString(), sel = this.s.sel && !this.s.obj ? this.d.sel_stats() : null;
    await dialog('จำนวนคำ', h('table.cnt', {}, sel && h('tr', {}, h('th'), h('td', {}, 'ทั้งหมด'), h('td', {}, 'ที่เลือก')), [['หน้า', this.s.pages], ['คำ', t.words, sel?.[0]], ['ตัวอักษร', t.chars, sel?.[1]], ['ย่อหน้า', t.paras]].map(([l, a, b]) => h('tr', {}, h('th', {}, l), h('td', {}, n(a)), sel && h('td', {}, b == null ? '' : n(b)))))); this.focus();
  },
  async goBox() {
    const marks = this.q('bookmarks'), v = await form('ไปที่', [['page', 'หน้า', 'num', null, { min: 1, max: this.s.pages, hint: `1 ถึง ${this.s.pages}` }], marks.length > 0 && ['name', 'หรือที่คั่นหน้า', 'sel', '', { opts: [['', 'ไม่ใช้'], ...marks.map(m => [m[0], m[0]])] }]], [['ยกเลิก', null], ['ไป', true, 'primary']]);
    if (v?.name) { this.move(() => this.q('goto', { name: v.name })); this.scrollToCaret(); } else if (v?.page) { this.move(() => this.q('goto', { page: Math.round(v.page) })); this.scrollPage(Math.round(v.page) - 1); }
    this.focus();
  },

  // ---- tables ----
  tableItems() {
    const op = (g, label, o, ic) => ({ g, label, ic, fn: () => this.do(d => d.table_op(o)) });
    return [op('r', 'แทรกแถวด้านบน', 'rowabove'), op('r', 'แทรกแถวด้านล่าง', 'rowbelow'), op('r', 'ลบแถวนี้', 'delrow', 'trash'), op('c', 'แทรกคอลัมน์ทางซ้าย', 'colleft'), op('c', 'แทรกคอลัมน์ทางขวา', 'colright'), op('c', 'ลบคอลัมน์นี้', 'delcol', 'trash')];
  },
  tableStyles(a) {
    const art = o => pic(62, 42, [['M0 0h62v42H0z', '#fff'], o.head && ['M1 1h60v8H1z', '#' + o.head], o.band && ['M1 17h60v8H1zM1 33h60v8H1z', '#' + o.band], [o.rules ? 'M1 1h60M1 9h60M1 17h60M1 25h60M1 33h60M1 41h60' : 'M1 1h60v40H1zM1 9h60M1 17h60M1 25h60M1 33h60M21 1v40M41 1v40', null, '#' + o.line, .8], [range(0, 2).map(i => `M${5 + i * 20} 5h10`).join(''), null, o.head ? '#fff' : '#' + (o.ink || '404040'), 1.6], ['M5 13h8M25 13h10M45 13h6M5 21h10M25 21h7M45 21h9M5 29h7M25 29h10M45 29h8M5 37h9M25 37h8M45 37h6', null, '#8a93a6', 1.2]].filter(Boolean));
    pop(a, tiles(TABLE_STYLES.map(([label, o]) => ({ label, art: art(o), fn: () => this.run('table_style', o) })), '.tables'));
  },
  cellBorders(a) { menu(a, [['all', 'ทุกเส้น'], ['outside', 'เฉพาะรอบนอก'], ['inside', 'เฉพาะด้านใน'], ['top', 'บน'], ['bottom', 'ล่าง'], ['left', 'ซ้าย'], ['right', 'ขวา'], ['none', 'ไม่มีเส้น']].map(([v, label]) => ({ label, fn: () => this.run('cell_border', { v }) }))); },
  formulaMenu(a) { const f = (fn, dir) => () => { const r = this.run('formula', { fn, dir }); if (r != null) toast('ผลลัพธ์ ' + r); }; menu(a, [['sum', 'ผลรวม'], ['average', 'ค่าเฉลี่ย'], ['count', 'จำนวน'], ['max', 'มากที่สุด'], ['min', 'น้อยที่สุด']].map(([k, l]) => ({ label: `${l}ของช่องด้านบน`, fn: f(k, 'above') })).concat('-', { label: 'ผลรวมของช่องทางซ้าย', fn: f('sum', 'left') }, '-', { label: 'คำนวณสูตรทั้งหมดใหม่', key: 'F9', fn: () => this.run('update') })); },
  async colWidth() { const v = await form('ความกว้างคอลัมน์', [['w', 'กว้าง (ซม.)', 'num', this.d.col_width(), { unit: CM, min: 8, max: 1200 }]]); if (v?.w) this.do(d => d.table_look('width', v.w)); else this.focus(); },
  async rowHeight() { const v = await form('ความสูงแถว', [['v', 'สูงอย่างน้อย (ซม.)', 'num', this.s.table.minh, { unit: CM, max: 700 }], h('p.tip', {}, 'แถวจะสูงขึ้นเองถ้าข้อความยาวกว่านี้ ใส่ 0 เพื่อให้พอดีข้อความ')]); if (v) this.run('row_height', { v: v.v || 0 }); else this.focus(); },

  // ---- picture and shape ----
  lineLook(a) {
    const o = this.s.obj, l = o.line, set = v => () => this.run('obj_set', v), cur = l?.w;
    menu(a, [{ label: 'สีเส้น…', art: swatch(l ? '#' + l.color : 'transparent'), fn: () => colors(a, PALETTE, c => this.run('obj_set', { line: hex(c) || 'none' }), o.straight ? null : 'ไม่มีเส้น') }, { head: 'ความหนา' }, ...[.5, 1, 1.5, 2.25, 4.5].map(w => ({ label: `${w} พอยต์`, art: h('i.rl', { style: `border-top:${Math.max(1, w)}px solid` }), on: cur === w, fn: set({ lw: w }) })), { head: 'แบบเส้น' }, ...['เส้นทึบ', 'เส้นจุด', 'เส้นประ'].map((label, i) => ({ label, on: l?.dash === i, fn: set({ dash: i }) })),
      ...(o.straight ? [{ head: 'หัวลูกศร' }, { label: 'ไม่มี', on: !l?.head && !l?.tail, fn: set({ head: false, tail: false }) }, { label: 'ปลาย', on: !l?.head && l?.tail, fn: set({ head: false, tail: true }) }, { label: 'ต้น', on: l?.head && !l?.tail, fn: set({ head: true, tail: false }) }, { label: 'ทั้งสองด้าน', on: l?.head && l?.tail, fn: set({ head: true, tail: true }) }] : [])]);
  },
  wrapMenu(a) { menu(a, [['inline', 'อยู่แนวเดียวกับข้อความ', 'ขยับไปพร้อมบรรทัด'], ['square', 'ข้อความล้อมรอบ', 'ลากไปวางตรงไหนก็ได้'], ['topbottom', 'ข้อความอยู่บนและล่าง'], ['behind', 'หลังข้อความ'], ['front', 'หน้าข้อความ']].map(([w, label, sub]) => ({ label, sub, on: this.s.obj?.wrap === w, fn: () => this.run('obj_set', { wrap: w }) }))); },
  placeMenu(a) {
    const o = this.s.obj, art = (x, y) => pic(26, 32, [['M.5 .5h25v31H.5z', '#fff', '#8a93a6'], [`M${3 + x * 6.5} ${3 + y * 9.5}h7v7h-7z`, '#3B66C4']]), H = ['left', 'center', 'right'], V = ['top', 'center', 'bottom'], HT = ['ซ้าย', 'กลาง', 'ขวา'], VT = ['บน', 'กลาง', 'ล่าง'];
    pop(a, [h('div.mh', {}, 'ตำแหน่งบนหน้า'), tiles(range(0, 8).map(i => ({ label: `${VT[i / 3 | 0]} ${HT[i % 3]}`, art: art(i % 3, i / 3 | 0), fn: () => this.run('obj_set', { ...(o.wrap === 'inline' && { wrap: 'square' }), h_align: H[i % 3], v_align: V[i / 3 | 0] }) })), '.nine'), h('p.tip', {}, 'ขยับทีละนิดได้ด้วยปุ่มลูกศร')]);
  },
  turnObj(d) { this.run('obj_set', { rot: (this.s.obj.rot + d + 360) % 360 }); },
  async objSize() {
    const o = this.s.obj, cm = { unit: CM, max: 1500 }, v = await form('ขนาด', [['w', 'กว้าง (ซม.)', 'num', o.w, cm], ['h', 'สูง (ซม.)', 'num', o.h, cm], o.kind !== 'math' && ['rot', 'หมุน (องศา)', 'num', o.rot, { min: -360, max: 360 }], ['keep', 'รักษาสัดส่วน', 'check', o.kind === 'image']]);
    if (!v) return this.focus();
    let { w, h: ht } = v; w ??= o.w; ht ??= o.h;
    if (v.keep) { if (w !== o.w) ht = o.h * w / o.w; else if (ht !== o.h) w = o.w * ht / o.h; }
    this.run('obj_set', { w, h: ht, rot: v.rot ?? o.rot });
  },
  async altBox() { const v = await form('คำอธิบายภาพ', [['alt', '', 'area', this.s.obj.alt.replace(/&quot;/g, '"').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&amp;/g, '&'), { rows: 3, hint: 'อธิบายว่าในภาพมีอะไร สำหรับคนที่ใช้โปรแกรมอ่านจอ' }]]); if (v) this.run('obj_set', { alt: v.alt }); else this.focus(); },

  // ---- Thai ----
  thaiItems() {
    const d = new Date(), y = d.getFullYear() + 543, full = `${d.getDate()} ${THAI_MONTHS[d.getMonth()]} ${y}`;
    return [{ label: 'แก้ข้อความที่ลืมเปลี่ยนภาษา', key: 'Ctrl+Shift+L', fn: () => this.thai('layout') }, { label: 'แปลงเป็นเลขไทย', fn: () => this.thai('thaidigits') }, { label: 'แปลงเป็นเลขอารบิก', fn: () => this.thai('arabicdigits') }, { label: 'ซ่อมสระและวรรณยุกต์', fn: () => this.thai('normalize') },
      { label: 'แทรกวันที่', fn: () => this.do(x => x.insert(full, false)) }, { label: 'แทรกวันที่ เลขไทย', fn: () => this.do(x => x.insert(K.thai_tool('thaidigits', full), false)) }, { label: 'เขียนจำนวนเงินเป็นตัวหนังสือ', fn: () => this.baht() }];
  },
  async baht() {
    let v = '';
    if (this.s.sel) v = this.d.copy();
    if (!K.thai_tool('baht', v)) {
      const i = input('', { inputMode: 'decimal', placeholder: 'เช่น 1,250.50' });
      v = await dialog('จำนวนเงินเป็นตัวหนังสือ', field('จำนวนเงิน (บาท)', i), [['ยกเลิก', null], ['แทรก', () => i.value, 'primary']]);
      if (v == null) return;
    }
    const t = K.thai_tool('baht', v);
    if (!t) return toast('อ่านจำนวนเงินนี้ไม่ได้', true);
    this.do(d => { if (this.s.sel) d.nav('right', false); d.insert(this.s.sel ? ` (${t})` : t, false); });
  },

  // ---- clipboard, context menu, command search ----
  async clip(what) {
    if (what !== 'paste' && !this.s.sel) return toast('เลือกข้อความก่อน');
    try {
      if (what === 'paste') {
        const get = async t => { for (const i of await navigator.clipboard.read()) if (i.types.includes(t)) return (await i.getType(t)); return null; };
        const t = (await (await get('text/plain'))?.text() || '').replace(/\r\n/g, '\n'); if (t) return this.paste(t, await (await get('text/html'))?.text() || '');
        const img = await get('image/png'); if (img) return this.image(img); return this.focus();
      }
      const t = this.d.copy(); await navigator.clipboard.write([new ClipboardItem({ 'text/plain': new Blob([t], { type: 'text/plain' }), 'text/html': new Blob([this.d.clip_html()], { type: 'text/html' }) })]); if (what === 'cut') this.do(d => d.delete_sel());
    } catch { toast('ใช้คลิปบอร์ดจากเมนูไม่ได้ ลองกด Ctrl+C / Ctrl+V', true); }
    this.focus();
  },
  context(e) {
    const s = this.s, o = s.obj, at = { x: e.clientX, y: e.clientY }, note = this.q('note_hit', { page: this.at(e)[0], y: this.at(e)[2] }) || s.note;
    const cut = [{ label: 'ตัด', ic: 'cut', key: 'Ctrl+X', off: !s.sel, fn: () => this.clip('cut') }, { label: 'คัดลอก', ic: 'copy', key: 'Ctrl+C', off: !s.sel, fn: () => this.clip('copy') }, { label: 'วาง', ic: 'paste', key: 'Ctrl+V', fn: () => this.clip('paste') }, '-'];
    if (o) return menu(at, [...cut, this.canWrite() && { label: 'แก้ข้อความ', ic: 'textedit', fn: () => this.write() }, o.kind === 'math' ? { label: 'แก้สมการ…', ic: 'equation', fn: () => this.equationBox() } : { label: 'การตัดข้อความ…', ic: 'flow', fn: () => this.wrapMenu(at) }, { label: 'ขนาด…', ic: 'resize', fn: () => this.objSize() }, { label: 'คำบรรยาย…', ic: 'caption', fn: () => this.captionBox() }, { label: 'คำอธิบายภาพ…', ic: 'alt', fn: () => this.altBox() }, '-', { label: 'ลบ', ic: 'trash', fn: () => this.do(d => d.delete_sel()) }]);
    menu(at, [...cut, note && { label: note[1] ? 'แก้อ้างอิงท้ายเรื่อง…' : 'แก้เชิงอรรถ…', ic: 'note', fn: () => this.noteBox(note[1], note[0]) }, { label: 'แก้ข้อความที่ลืมเปลี่ยนภาษา', off: !s.sel, fn: () => this.thai('layout') }, { label: 'แปลงเป็นเลขไทย', off: !s.sel, fn: () => this.thai('thaidigits') }, ...(s.inTable ? ['-', ...this.tableItems(), { label: 'ผสานช่องที่เลือก', off: !s.sel, fn: () => this.do(d => d.merge_cells()) }, { label: 'แยกช่อง', fn: () => this.do(d => d.split_cell()) }] : []), '-', s.link && { label: 'เปิดลิงก์', key: 'Ctrl+คลิก', fn: () => this.openLink() }, { label: s.link ? 'แก้ลิงก์…' : 'ใส่ลิงก์…', ic: 'link', fn: () => this.linkBox() }, { label: 'ข้อคิดเห็นใหม่…', ic: 'comment', off: !s.sel, fn: () => this.commentBox() }, { label: 'แบบอักษร…', ic: 'font', key: 'Ctrl+D', fn: () => this.fontBox() }, { label: 'ย่อหน้า…', ic: 'para', fn: () => this.paraBox() }]);
  },
  /** Every ribbon button can be found by name; menus open where their button is. */
  commands() {
    const seen = new Set(), out = [];
    for (const [k, l] of TABS) {
      if (this.b.tabs[k].hidden) continue;
      for (const e of this.b.rows[k].querySelectorAll('.tb')) {
        const n = e.ariaLabel; if (e.disabled || seen.has(n + l) || e.parentElement.hidden) continue; seen.add(n + l);
        const key = e.title.match(/ \(([^()]*(?:Ctrl|Alt|F9)[^()]*)\)$/)?.[1];
        out.push({ label: `${n}  –  ${l}`, key, fn: () => { this.setTab(k); e.click(); } });
      }
    }
    return [...out, { label: 'แบบอักษร', key: 'Ctrl+D', fn: () => this.fontBox() }, ...J(this.d.styles()).map(([id]) => ({ label: 'รูปแบบ: ' + this.styleName(id), fn: () => this.para({ style: id }) }))];
  },
};
