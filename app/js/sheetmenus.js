// The table editor's ribbon, menus and dialogs. Mixed into SheetEd.
import { K, J, draw, errText, isReal, localFamilies, openLocalFonts, canLocal } from './core.js';
import { h, tb, gap, icon, menu, pop, closePop, colors, tiles, pic, PALETTE, toast, dialog, field, input, select, clamp } from './ui.js';
import { OK, hex, num, swatch, form } from './forms.js';
import { FONTS, SIZES, SYMBOLS, THAI_MONTHS } from './docdata.js';
import { MAXR, MAXC, colName, colNum, ref, TH, FORMATS, MORE_FORMATS, LIB, FN, CHARTS, CHART_COLORS, TABLE_LOOKS, CELL_STYLE_TH, CELL_STYLE_GROUPS, CF_LOOKS, CF_RULES, CF_DATES, BARS, SCALES, ICONS, PAPERS, PAGE_MARGINS, HF_FIELDS } from './sheetdata.js';

const TABS = [['home', 'หน้าแรก'], ['insert', 'แทรก'], ['layout', 'เค้าโครงหน้ากระดาษ'], ['formulas', 'สูตร'], ['data', 'ข้อมูล'], ['review', 'รีวิว'], ['view', 'มุมมอง'], ['thai', 'ภาษาไทย'], ['table', 'ตาราง'], ['chart', 'กราฟ'], ['pic', 'รูปภาพ']];
const CTX = ['table', 'chart', 'pic'], M = { menu: 1 };
const GO = (l, v = true) => [['ยกเลิก', null], [l, v, 'primary']];
const BORDERS = [['ทุกช่อง', 'All'], ['รอบนอก', 'Outer'], ['ด้านใน', 'Inner'], '-', ['ด้านบน', 'Top'], ['ด้านล่าง', 'Bottom'], ['ด้านซ้าย', 'Left'], ['ด้านขวา', 'Right'], '-', ['ลบเส้นขอบ', 'None']];
const LINES = [['thin', 'บาง', 'solid', 1], ['medium', 'ปานกลาง', 'solid', 2], ['thick', 'หนา', 'solid', 3], ['double', 'เส้นคู่', 'double', 3], ['dotted', 'จุด', 'dotted', 2], ['mediumdashed', 'ประ', 'dashed', 2]];
const INCH = 1 / 2.54;
const range = R => ref(R[0], R[1]) + (R[0] === R[2] && R[1] === R[3] ? '' : ':' + ref(R[2], R[3]));
const abs = R => `$${colName(R[1])}$${R[0]}` + (R[0] === R[2] && R[1] === R[3] ? '' : `:$${colName(R[3])}$${R[2]}`);
const checks = (list, on = () => true) => { const l = list.map(([v, label]) => { const e = h('input', { type: 'checkbox', checked: on(v) }); return { v, e, n: h('label.ck', {}, e, label) }; }); return { n: h('div.checks', {}, l.map(x => x.n)), get: () => l.filter(x => x.e.checked).map(x => x.v) }; };

export const SheetMenus = {
  // ---- ribbon ----
  buildTools(bar) {
    const b = this.b_ = {}, sw = (e, c) => { const i = h('span.swatch', { style: `background:${c}` }); e.append(i); e.sw = i; return e; };
    const combo = (label, w, fn) => { const s = h('span'), e = h('button.tb.combo', { type: 'button', title: label, 'aria-label': label, style: `width:${w}px`, onpointerdown: x => x.preventDefault(), onclick: () => fn(e) }, s, icon('car', 'i car')); e.set = t => { if (s.textContent !== t) s.textContent = t; }; return e; };
    const big = (ic, l, fn, o = {}) => tb(ic, o.tip || l, fn, { ...o, text: l, big: true });
    const grp = (label, ...kids) => h('div.grp', { role: 'group', 'aria-label': label }, kids), duo = (a, c) => h('div.duo', {}, h('div', {}, a), h('div', {}, c));
    const al = (v, l) => b['a' + v] = tb(v, l, () => this.st('alignment.horizontal', this.cur().style.h === v ? 'general' : v)), va = (v, ic, l) => b['v' + v] = tb(ic, l, () => this.st('alignment.vertical', v));
    const T = () => this.tight(), op = (n, v) => () => this.do(n, v, T());
    const row = {
      home: [
        grp('คลิปบอร์ด', big('paste', 'วาง', a => menu(a, this.pasteItems()), { ...M, key: 'Ctrl+V' }), duo([tb('cut', 'ตัด', () => this.clip('cut'), { key: 'Ctrl+X' }), tb('copy', 'คัดลอก', () => this.clip('copy'), { key: 'Ctrl+C' })], [b.brush = tb('brush', 'คัดลอกรูปแบบ แล้วลากทับช่องปลายทาง', () => this.brush()), tb('eraser', 'ล้าง', a => menu(a, this.clearItems()), M)])),
        grp('ตัวอักษร', duo([b.font = combo('ฟอนต์', 140, a => this.fontMenu(a)), b.size = combo('ขนาดตัวอักษร', 56, a => this.sizeMenu(a)), tb('bigger', 'เพิ่มขนาดตัวอักษร', () => this.size(1)), tb('smaller', 'ลดขนาดตัวอักษร', () => this.size(-1))],
          [b.b = tb('bold', 'ตัวหนา', () => this.flip('b'), { key: 'Ctrl+B' }), b.i = tb('italic', 'ตัวเอียง', () => this.flip('i'), { key: 'Ctrl+I' }), b.u = tb('under', 'ขีดเส้นใต้', () => this.flip('u'), { key: 'Ctrl+U' }), b.s = tb('strike', 'ขีดฆ่า', () => this.flip('s'), { key: 'Ctrl+5' }), tb('border', 'เส้นขอบ', a => this.borderMenu(a), M),
            b.fill = sw(tb('fill', 'สีพื้น', a => colors(a, PALETTE, c => this.st('fill.color', c || ''), 'ไม่ลงสี'), M), 'transparent'), b.color = sw(tb('color', 'สีตัวอักษร', a => colors(a, PALETTE, c => this.st('font.color', c || '#000000'), 'สีดำ'), M), '#000')])),
        grp('การจัดแนว', duo([va('top', 'topal', 'ชิดบน'), va('center', 'midal', 'กึ่งกลางแนวตั้ง'), va('bottom', 'botal', 'ชิดล่าง'), tb('angle', 'ทิศทางข้อความ', a => this.turnMenu(a), M), b.wrap = tb('wrap', 'ตัดบรรทัดในช่อง', () => this.st('alignment.wrap_text', !this.cur().style.wrap))],
          [al('left', 'ชิดซ้าย'), al('center', 'กึ่งกลาง'), al('right', 'ชิดขวา'), tb('outdent', 'ลดการเยื้อง', op('fx', { by: -1 })), tb('indent', 'เพิ่มการเยื้อง', op('fx', { by: 1 })), b.merge = tb('merge', 'ผสานช่อง', a => menu(a, this.mergeItems()), M)])),
        grp('ตัวเลข', duo([b.fmt = combo('รูปแบบตัวเลข', 132, a => this.formatMenu(a))], [tb('dollar', 'รูปแบบเงินบาท', () => this.st('num_fmt', FORMATS[3][1])), tb('percent', 'รูปแบบเปอร์เซ็นต์', () => this.st('num_fmt', '0%'), { key: 'Ctrl+Shift+5' }), tb('comma3', 'คั่นหลักพัน', () => this.st('num_fmt', '#,##0.00'), { key: 'Ctrl+Shift+1' }), tb('dec1', 'เพิ่มทศนิยม', () => this.decimals(1)), tb('dec0', 'ลดทศนิยม', () => this.decimals(-1))])),
        grp('รูปแบบ', big('cond', 'ตามเงื่อนไข', a => this.condMenu(a), { ...M, tip: 'จัดรูปแบบตามเงื่อนไข' }), big('table', 'เป็นตาราง', a => this.tableLooks(a), { ...M, tip: 'จัดรูปแบบเป็นตาราง' }), big('palette', 'ลักษณะช่อง', a => this.cellStyles(a), M)),
        grp('ช่อง', big('rows', 'แถวและคอลัมน์', a => menu(a, this.rowItems()), M)),
        grp('แก้ไข', big('sum', 'ผลรวม', a => menu(a, this.sumItems()), { ...M, key: 'Alt+=' }), duo([tb('down', 'เติม', a => menu(a, this.fillItems()), { ...M, text: 'เติม' })], [tb('search', 'ค้นหาและแทนที่', a => menu(a, this.findItems()), { ...M, text: 'ค้นหา' })]))],
      insert: [
        grp('ตาราง', big('pivot', 'ตารางสรุป', () => this.pivotBox(), { tip: 'สรุปข้อมูลแยกตามกลุ่ม' }), big('table', 'ตาราง', () => this.addTable('TableStyleMedium2'), { key: 'Ctrl+T' })),
        grp('ภาพประกอบ', big('image', 'รูปภาพ', () => this.pickImage())),
        grp('กราฟ', big('chart', 'คอลัมน์', a => this.chartMenu(a, 0), M), big('cbar', 'แท่ง', a => this.chartMenu(a, 1), M), big('cline', 'เส้น พื้นที่', a => this.chartMenu(a, 2), M), big('cpie', 'วงกลม อื่นๆ', a => this.chartMenu(a, 3), M)),
        grp('ลิงก์', b.link = big('link', 'ลิงก์', () => this.linkBox()), big('comment', 'โน้ต', () => this.noteBox(), { key: 'Shift+F2' })),
        grp('ข้อความ', big('calendar', 'วันที่และเวลา', a => menu(a, this.nowItems()), M), big('omega', 'สัญลักษณ์', a => pop(a, h('div.syms', {}, SYMBOLS.map(c => h('button', { type: 'button', 'aria-label': 'แทรก ' + c, onclick: () => { closePop(); this.type(c); } }, c)))), M), big('hf', 'หัว/ท้ายกระดาษ', () => this.headFoot()))],
      layout: [
        grp('ตั้งค่าหน้ากระดาษ', big('margins', 'ระยะขอบ', a => menu(a, [...PAGE_MARGINS.map(([label, m]) => ({ label, sub: `บน ${(m[2] * 2.54).toFixed(1)} ล่าง ${(m[3] * 2.54).toFixed(1)} ซ้าย ${(m[0] * 2.54).toFixed(1)} ขวา ${(m[1] * 2.54).toFixed(1)} ซม.`, on: m.join() === this.ex.page.m.join(), fn: () => this.page({ m }) })), '-', { label: 'กำหนดเอง…', fn: () => this.pageBox() }]), M),
          big('turn', 'การวางแนว', a => menu(a, [['แนวตั้ง', false], ['แนวนอน', true]].map(([label, land]) => ({ label, on: this.ex.page.land === land, fn: () => this.page({ land }) }))), M), big('page', 'ขนาด', a => menu(a, PAPERS.map(([paper, label, sub]) => ({ label, sub, on: this.ex.page.paper === paper, fn: () => this.page({ paper }) }))), M),
          b.area = big('area', 'พื้นที่พิมพ์', a => menu(a, [{ label: 'พิมพ์เฉพาะช่วงที่เลือก', sub: range(T()), fn: () => { this.page({ area: T() }); toast('จะพิมพ์เฉพาะช่วงนี้'); } }, { label: 'พิมพ์ทั้งแผ่น', off: !this.ex.page.area, fn: () => this.page({ area: null }) }]), M),
          big('pagebreak', 'ตัวแบ่งหน้า', a => menu(a, [{ label: `ขึ้นหน้าใหม่ที่ ${ref(...this.a)}`, fn: () => this.do('break', '', [...this.a, ...this.a]) }, { label: 'ลบตัวแบ่งตรงนี้', fn: () => this.do('break', 'del', [...this.a, ...this.a]) }, { label: 'ลบตัวแบ่งทั้งหมด', fn: () => this.do('break', 'clear') }]), M), b.titles = big('headrow', 'พิมพ์หัวเรื่อง', () => this.titleBox(), { tip: 'แสดงแถวหรือคอลัมน์หัวตารางซ้ำทุกหน้า' })),
        grp('ปรับให้พอดี', big('resize', 'พอดีหน้า', a => { const f = this.ex.page.fit, is = v => JSON.stringify(f) === JSON.stringify(v); menu(a, [{ label: 'กว้างพอดีหนึ่งหน้า', on: is([1, 0]), fn: () => this.page({ fit: [1, 0] }) }, { label: 'ทั้งแผ่นในหน้าเดียว', on: is([1, 1]), fn: () => this.page({ fit: [1, 1] }) }, '-', ...[100, 90, 80, 70, 60, 50].map(scale => ({ label: `ย่อเหลือ ${scale}%`, on: !f && this.ex.page.scale === scale, fn: () => this.page({ fit: null, scale }) }))]); }, M)),
        grp('พิมพ์', b.pgrid = big('table', 'เส้นตาราง', () => this.page({ grid: !this.ex.page.grid }), { tip: 'พิมพ์เส้นตารางลงกระดาษ' }), b.pheads = big('rows', 'หัวแถวคอลัมน์', () => this.page({ heads: !this.ex.page.heads }), { tip: 'พิมพ์ชื่อคอลัมน์และเลขแถว' }), big('hf', 'หัว/ท้ายกระดาษ', () => this.headFoot()), big('eye', 'ดูตัวอย่าง', () => this.preview(), { tip: 'เปิดหน้าที่จะพิมพ์เป็น PDF ในแท็บใหม่' }), big('print', 'พิมพ์', () => this.app.print(this), { key: 'Ctrl+P' }))],
      formulas: [
        grp('ไลบรารีฟังก์ชัน', big('formula', 'แทรกฟังก์ชัน', () => this.fnBox(), { key: 'Shift+F3' }), big('sum', 'ผลรวม', a => menu(a, this.sumItems()), { ...M, key: 'Alt+=' }), ...LIB.slice(0, 7).map(l => big(l.ic, l.name, a => this.fnMenu(a, l), M)), big('more', 'เพิ่มเติม', a => menu(a, LIB.slice(7).map(l => ({ label: l.name, ic: l.ic, fn: () => this.fnMenu(a, l) }))), M)),
        grp('ชื่อ', big('tag', 'ตัวจัดการชื่อ', () => this.namesBox(), { key: 'Ctrl+F3', tip: 'ตั้งชื่อให้ช่วงช่อง แล้วใช้ในสูตรแทนตำแหน่ง' })),
        grp('ตรวจสอบสูตร', big('tracein', 'ช่องต้นทาง', () => this.trace('pre'), { tip: 'ลากเส้นจากช่องที่สูตรนี้ใช้' }), big('traceout', 'ช่องปลายทาง', () => this.trace('dep'), { tip: 'ลากเส้นไปยังสูตรที่ใช้ช่องนี้' }), big('eraser', 'ลบเส้น', () => { this.arrows = []; this.draw(); }), b.showf = big('field', 'แสดงสูตร', () => this.do('showf', !this.info.formulas), { key: 'Ctrl+`' }), big('alert', 'หาจุดผิด', () => this.errorsBox(), { tip: 'หาช่องที่สูตรผิดพลาด' }))],
      data: [
        grp('เรียงและกรอง', duo([tb('up', 'น้อยไปมาก ก → ฮ', () => this.quickSort(false), { text: 'ก → ฮ' })], [tb('down', 'มากไปน้อย ฮ → ก', () => this.quickSort(true), { text: 'ฮ → ก' })]), big('sort', 'เรียงหลายชั้น', () => this.sortBox(), { tip: 'เรียงตามหลายคอลัมน์' }), b.filter = big('filter', 'ตัวกรอง', () => this.toggleFilter(), { key: 'Ctrl+Shift+L' }), duo([b.unfilter = tb('eraser', 'แสดงทุกแถว', () => this.do('filter_clear'), { text: 'ล้าง' })], [b.refilter = tb('rotr', 'กรองใหม่ตามค่าปัจจุบัน', () => this.do('filter_again'), { text: 'กรองใหม่' })])),
        grp('เครื่องมือข้อมูล', big('textcol', 'แยกคอลัมน์', () => this.splitBox(), { tip: 'แยกข้อความในช่องออกเป็นหลายคอลัมน์' }), big('dedup', 'ลบค่าซ้ำ', () => this.dedupBox()), big('valid', 'ตรวจข้อมูล', a => menu(a, [{ label: 'ตั้งเงื่อนไขการกรอก…', fn: () => this.validBox() }, { label: 'หาช่องที่ผิดเงื่อนไข', fn: () => this.findInvalid() }, { label: 'ยกเลิกเงื่อนไขในช่วงนี้', fn: () => this.do('dv_del') }]), { ...M, tip: 'กำหนดค่าที่กรอกได้ หรือทำรายการให้เลือก' }), big('target', 'หาค่าเป้าหมาย', () => this.goalBox()), big('pivot', 'ตารางสรุป', () => this.pivotBox())),
        grp('เค้าร่าง', big('group', 'จัดกลุ่ม', a => menu(a, [{ label: 'จัดกลุ่มแถว', fn: () => this.group(true) }, { label: 'จัดกลุ่มคอลัมน์', fn: () => this.group(false) }]), M), big('split', 'เลิกจัดกลุ่ม', a => menu(a, [{ label: 'เลิกกลุ่มแถว', fn: () => this.group(true, true) }, { label: 'เลิกกลุ่มคอลัมน์', fn: () => this.group(false, true) }]), M), big('sum', 'ผลรวมย่อย', () => this.subtotalBox()))],
      review: [
        grp('โน้ต', b.note = big('comment', 'โน้ต', () => this.noteBox(), { key: 'Shift+F2', tip: 'เพิ่มหรือแก้โน้ตของช่องนี้' }), big('trash', 'ลบโน้ต', () => this.do('delnote', null, T())), big('prev', 'ก่อนหน้า', () => this.nextNote(-1), { tip: 'โน้ตก่อนหน้า' }), big('next', 'ถัดไป', () => this.nextNote(1), { tip: 'โน้ตถัดไป' })),
        grp('การป้องกัน', b.protect = big('shield', 'ป้องกันแผ่นงาน', () => this.protectBox()), b.unlock = big('unlock', 'ช่องที่แก้ได้', a => menu(a, [{ label: 'ให้แก้ช่องที่เลือกได้แม้ป้องกันอยู่', ic: 'unlock', fn: () => { if (this.do('fx', { locked: false }, T()) !== undefined) toast('ปลดล็อกช่องแล้ว จะแก้ได้ต่อเมื่อป้องกันแผ่นงาน'); } }, { label: 'ล็อกช่องที่เลือก', ic: 'lock', fn: op('fx', { locked: true }) }]), M))],
      view: [
        grp('แสดง', b.grid = big('table', 'เส้นตาราง', () => this.do('grid', !this.info.sheets[this.s].grid)), b.heads = big('rows', 'หัวแถวคอลัมน์', () => this.look('heads')), b.fxbar = big('formula', 'แถบสูตร', () => this.look('fxbar'))),
        grp('หน้าต่าง', b.freeze = big('freeze', 'ตรึงแนว', a => menu(a, this.freezeItems()), M)),
        grp('ซูม', big('search', 'ซูม', a => menu(a, [50, 75, 100, 125, 150, 200, 300].map(z => ({ label: z + '%', on: Math.round(this.zoom * 100) === z, fn: () => this.setZoom(z / 100) }))), M), big('page', '100%', () => this.setZoom(1)), big('resize', 'พอดีส่วนที่เลือก', () => this.zoomSel())),
        grp('แผ่นงาน', big('eye', 'แผ่นที่ซ่อน', a => { const l = this.info.sheets.map((s, i) => [s, i]).filter(x => x[0].hidden); menu(a, l.length ? l.map(([s, i]) => ({ label: 'แสดง ' + s.name, fn: () => this.sheetOp('showsheet', i) })) : [{ label: 'ไม่มีแผ่นงานที่ซ่อนอยู่', off: true }]); }, M))],
      thai: [
        grp('ตัวเลขและวันที่', big(null, 'เงินเป็นตัวหนังสือ', () => this.baht(), { glyph: '฿', tip: 'ใส่สูตร BAHTTEXT ในช่องขวามือ' }), big('calendar', 'วันที่ พ.ศ.', a => menu(a, FORMATS.slice(10, 14).map(f => ({ label: f[0], sub: f[2], fn: () => this.st('num_fmt', f[1]) }))), M), big(null, 'เลขไทยเป็น 123', () => this.fixText('arabicdigits'), { glyph: '123', tip: 'แปลงเลขไทยเป็นตัวเลขที่คำนวณได้' }), big(null, 'เป็นเลขไทย', () => this.fixText('thaidigits'), { glyph: '๑๒๓', tip: 'แปลงเป็นข้อความเลขไทย' })),
        grp('แก้ข้อความ', big('keyb', 'แก้ลืมเปลี่ยนภาษา', () => this.fixText('layout'), { tip: 'l;ylfu → สวัสดี' }), big('letter', 'ซ่อมสระ วรรณยุกต์', () => this.fixText('normalize')))],
      table: [
        grp('คุณสมบัติ', b.tname = big('tag', 'ชื่อตาราง', () => this.tableName()), big('swap', 'ปรับขนาด', () => this.tableSize(), { tip: 'เปลี่ยนช่วงของตาราง' }), big('look', 'เป็นช่วงธรรมดา', () => { const t = this.tableAt(); if (t) this.do('table_del', t.i); }, { tip: 'เลิกเป็นตาราง แต่เก็บสีและเส้นไว้' })),
        grp('ตัวเลือก', Object.values(b.tset = Object.fromEntries([['head', 'headrow', 'แถวหัวตาราง'], ['total', 'sum', 'แถวผลรวม'], ['rows', 'rows', 'แถวสลับสี'], ['cols', 'cols', 'คอลัมน์สลับสี'], ['first', 'left', 'คอลัมน์แรกหนา'], ['last', 'right', 'คอลัมน์สุดท้ายหนา']].map(([k, ic, l]) => [k, big(ic, l, () => { const t = this.tableAt(); if (t) this.do('table_set', { i: t.i, [k]: !t[k] }); })])))),
        grp('ลักษณะ', big('palette', 'ลักษณะตาราง', a => this.tableLooks(a), M), big('filter', 'ปุ่มตัวกรอง', () => this.toggleFilter()), big('chart', 'ทำกราฟ', a => this.chartMenu(a, 0), M), big('pivot', 'ตารางสรุป', () => this.pivotBox()))],
      chart: [
        grp('ชนิดและข้อมูล', big('chart', 'เปลี่ยนชนิด', a => this.chartMenu(a, -1, true), M), big('area', 'เลือกข้อมูล', () => this.chartData()), big('swap', 'สลับแถว/คอลัมน์', () => this.chartSwap()), big('palette', 'สีของชุดข้อมูล', a => this.seriesMenu(a), M)),
        grp('ส่วนประกอบ', big('textedit', 'ชื่อกราฟและแกน', () => this.chartText()), b.clegend = big('toc', 'คำอธิบายสี', a => menu(a, [['b', 'ด้านล่าง'], ['r', 'ด้านขวา'], ['t', 'ด้านบน'], ['l', 'ด้านซ้าย'], ['', 'ไม่แสดง']].map(([legend, label]) => ({ label, on: this.chosen()?.legend === legend, fn: () => this.setChart({ legend }) }))), M), b.clabels = big('num', 'ป้ายตัวเลข', () => this.setChart({ labels: !this.chosen().labels })), b.cgrid = big('line', 'เส้นตาราง', () => this.setChart({ grid: !this.chosen().grid })), big('ruler', 'ช่วงของแกน', () => this.chartAxis())),
        grp('ขนาด', big('resize', 'ขนาด', () => this.objSize()), big('trash', 'ลบกราฟ', () => this.dropObj()))],
      pic: [grp('รูปภาพ', big('resize', 'ขนาด', () => this.objSize()), big('alt', 'คำอธิบายภาพ', async () => { const o = this.chosen(), v = await form('คำอธิบายภาพ', [['alt', '', 'area', o.alt, { label: 'คำอธิบายภาพ', rows: 3, hint: 'ข้อความที่โปรแกรมอ่านจอจะอ่านให้ฟัง' }]]); if (v) this.do('pic_alt', { id: o.id, alt: v.alt }); }), big('trash', 'ลบรูป', () => this.dropObj()))],
    };
    b.tabs = {}; b.rows = {};
    const tabs = h('div.tabs-in', { role: 'tablist', 'aria-label': 'กลุ่มเครื่องมือ' }, TABS.map(([k, l]) => b.tabs[k] = h('button.rt' + (CTX.includes(k) ? '.ctx' : ''), { type: 'button', role: 'tab', onpointerdown: e => e.preventDefault(), onclick: () => this.setTab(k) }, l)));
    for (const [k, l] of TABS) b.rows[k] = h('div.rowt', { role: 'tabpanel', 'aria-label': l }, row[k]);
    bar.replaceChildren(h('div.top', {}, b.undo = tb('undo', 'เลิกทำ', () => this.do('undo'), { key: 'Ctrl+Z' }), b.redo = tb('redo', 'ทำซ้ำ', () => this.do('redo'), { key: 'Ctrl+Y' }), gap(), tabs), ...Object.values(b.rows));
    this.setTab(this.tabName || 'home');
  },
  setTab(k) {
    if (!this.b_?.tabs) return;
    this.tabName = k; if (!CTX.includes(k)) this.lastTab = k; closePop();
    for (const [n] of TABS) { this.b_.rows[n].hidden = n !== k; this.b_.tabs[n].ariaSelected = String(n === k); }
    this.bar(); this.fit();
  },
  /** One line of tools: on a narrow window first close the gaps, then drop the words under the big icons. */
  fit() {
    const r = this.b_?.rows?.[this.tabName]; if (!r?.offsetHeight) return;
    r.classList.remove('t1', 't2');
    for (const c of ['t1', 't2']) if (r.offsetHeight > 90) r.classList.add(c);
  },
  bar() {
    const b = this.b_, q = this.cur(), s = q.style, R = this.range, o = this.chosen(), t = o ? null : this.tableAt(), press = (e, on) => { e.ariaPressed = String(!!on); };
    if (!this.ed) { this.fx.value = q.content; if (document.activeElement !== this.ref) this.ref.value = o ? (this.isChart(o) ? 'กราฟ ' : 'รูป ') + o.id : this.a.join() === this.z.join() || this.merge(...this.a) ? ref(...this.a) : range(R); }
    if (!b?.undo?.isConnected) return;
    b.tabs.table.hidden = !t; b.tabs.chart.hidden = !this.isChart(o); b.tabs.pic.hidden = !o || this.isChart(o);
    if (CTX.includes(this.tabName) && b.tabs[this.tabName].hidden) return this.setTab(this.lastTab || 'home');
    b.undo.disabled = !this.info.undo; b.redo.disabled = !this.info.redo; b.size.set(String(+(+s.sz).toFixed(1))); b.font.set(s.font);
    for (const k of ['b', 'i', 'u', 's']) press(b[k], s[k]); for (const k of ['left', 'center', 'right']) press(b['a' + k], s.h === k); for (const k of ['top', 'center', 'bottom']) press(b['v' + k], s.v === k);
    const I = this.info.sheets[this.s], p = this.ex.page, d = this.act[0] * 20000 + this.act[1];
    press(b.wrap, s.wrap); press(b.merge, this.merge(...this.a)); b.color.sw.style.background = s.color || '#000'; b.fill.sw.style.background = s.fill || 'transparent';
    b.fmt.set(FORMATS.find(f => f[1] === s.fmt)?.[0] || 'กำหนดเอง'); press(b.brush, this.painting); press(b.link, this.links.has(d)); press(b.note, this.notes.has(d));
    press(b.area, p.area); press(b.titles, p.trows || p.tcols); press(b.pgrid, p.grid); press(b.pheads, p.heads); press(b.showf, this.info.formulas);
    press(b.filter, this.filts.some(f => f[0] < 0) || t?.filter); b.unfilter.disabled = b.refilter.disabled = !this.filts.some(f => Object.keys(f[1].cols).length);
    press(b.protect, I.locked); b.protect.lastChild.textContent = I.locked ? 'เลิกป้องกัน' : 'ป้องกันแผ่นงาน'; press(b.grid, I.grid); press(b.heads, this.heads); press(b.fxbar, this.fxbar); press(b.freeze, I.frozen[0] || I.frozen[1]);
    if (t) for (const k in b.tset) press(b.tset[k], t[k]);
    if (this.isChart(o)) { press(b.clabels, o.labels); press(b.cgrid, o.grid); press(b.clegend, o.legend); }
  },
  say(name, v, r, text) { const o = this.do(name, v, r); if (o !== undefined && text) toast(typeof text === 'function' ? text(o) : text); return o; },
  /** Many settings of the style in one step. */
  styles(l, r = this.range) { return this.do('style', l, r); },
  page(v) { return this.do('page', v); },

  // ---- home ----
  fontMenu(a) {
    const fams = [...new Set([...FONTS, ...localFamilies()])], cur = this.cur().style.font, list = h('div', { style: 'max-height:340px;overflow:auto' });
    const fill = q => list.replaceChildren(...fams.filter(f => f.toLowerCase().includes(q.toLowerCase())).slice(0, 400).map(f => h('button.mi', { type: 'button', 'aria-checked': String(f === cur), onclick: () => { closePop(); this.font(f); } }, h('span', {}, f), !isReal(f) && !localFamilies().includes(f) && h('span.r', {}, 'ใช้ตัวใกล้เคียง'))));
    const q = input('', { placeholder: 'ค้นหาฟอนต์', style: 'width:100%;margin-bottom:5px', oninput: () => fill(q.value), onkeydown: e => { if (e.key === 'Enter') { e.preventDefault(); list.querySelector('.mi')?.click(); } } }); fill('');
    if (pop(a, [q, list, canLocal() && !localFamilies().length && h('button.mi', { type: 'button', onclick: async () => { closePop(); if (await openLocalFonts(true)) { await this.ready(); this.draw(); toast('ใช้ฟอนต์ในเครื่องได้แล้ว'); } else toast('ยังไม่ได้รับอนุญาตให้อ่านฟอนต์ในเครื่อง', true); } }, icon('folder'), 'ใช้ฟอนต์ที่ลงไว้ในเครื่องนี้')])) q.focus();
  },
  async font(f) { this.do('font', f); await this.ready(); this.draw(); },
  sizeMenu(a) {
    const cur = this.cur().style.sz, set = n => { closePop(); this.st('font.size', n); }, q = input(String(cur), { style: 'width:100%;margin-bottom:5px', inputMode: 'decimal', 'aria-label': 'ขนาด', onkeydown: e => { if (e.key === 'Enter') { e.preventDefault(); const v = num(q.value); if (v > 0) set(clamp(v, 1, 400)); } } });
    const p = pop(a, [q, SIZES.map(n => h('button.mi', { type: 'button', 'aria-checked': String(n === cur), onclick: () => set(n) }, String(n)))]); if (p) { p.style.minWidth = '90px'; q.select(); }
  },
  size(d) { const c = this.cur().style.sz; this.st('font.size', d > 0 ? SIZES.find(x => x > c) || c + 8 : [...SIZES].reverse().find(x => x < c) || Math.max(1, c - 1)); },
  brush() { this.commit(); this.painting = this.painting ? null : { s: this.s, r: this.tight() }; this.el.classList.toggle('paint', !!this.painting); this.bar(); if (this.painting) toast('ลากทับช่องที่จะให้มีรูปแบบเดียวกัน กด Esc เพื่อเลิก'); this.focus(); },
  borderMenu(a) {
    const b = this.pen ||= { style: 'thin', color: '#000000' }, put = t => { closePop(); this.do('border', [t, b.style, b.color], this.tight()); };
    const line = h('div.lines', { role: 'group', 'aria-label': 'แบบเส้น' }, LINES.map(([k, l, css, w]) => h('button', { type: 'button', title: l, 'aria-label': l, 'aria-pressed': String(b.style === k), onclick: e => { b.style = k; for (const x of line.children) x.ariaPressed = String(x === e.currentTarget); } }, h('i', { style: `border-top:${w}px ${css} currentColor` }))));
    const col = h('input', { type: 'color', value: b.color, 'aria-label': 'สีเส้น', style: 'margin-left:auto;width:44px;height:24px;border:0;background:none', onchange: () => { b.color = col.value; } });
    pop(a, [line, h('label.mi', {}, 'สีเส้น', col), h('hr'), BORDERS.map(x => x === '-' ? h('hr') : h('button.mi', { type: 'button', onclick: () => put(x[1]) }, h('span.bd.' + x[1].toLowerCase()), x[0]))]);
  },
  turnMenu(a) {
    const set = rot => () => { const R = this.tight(); if (this.do('fx', { rot }, R) !== undefined && rot) this.tall(R, rot); };
    menu(a, [['เอียงขึ้น 45°', 45], ['เอียงลง 45°', 135], ['ตั้งขึ้น', 90], ['ตั้งลง', 180], ['เรียงตัวลงล่าง', 255], ['แนวนอนตามปกติ', 0]].map(([label, r]) => ({ label, fn: set(r) })).concat('-', { label: 'กำหนดองศา…', fn: async () => { const v = await form('ทิศทางข้อความ', [['d', 'องศา', 'num', 0, { min: -90, max: 90 }], h('p.tip', {}, 'บวกคือเอียงขึ้น ลบคือเอียงลง ตั้งแต่ -90 ถึง 90')]); if (v) set(v.d < 0 ? 90 - Math.round(v.d) : Math.round(v.d || 0))(); } }));
  },
  /** Make rows tall enough for turned text. */
  tall(R, rot) {
    const v = J(this.b.view(this.s, [R[0], R[1], Math.min(R[2], R[0] + 300), Math.min(R[3], R[1] + 40)], true)), nc = Math.min(R[3], R[1] + 40) - R[1] + 1, z = this.b.sizes(this.s, true, R[0], R[2]), g = (rot > 90 ? rot - 90 : rot) * Math.PI / 180;
    v.rows.forEach((r, i) => { let need = 0; for (let k = 0; k < nc; k++) { const [t, s] = v.cells[i * nc + k], y = v.styles[s]; if (!t) continue; const m = this.measure(t, y); need = Math.max(need, rot === 255 ? [...t].length * y.sz * 1.8 : m * Math.sin(g) + y.sz * 1.8 * Math.cos(g)); } if (need + 6 > z[r - R[0]]) this.b.op('rowh', this.s, [r, 1, r, 1], JSON.stringify(Math.min(400, need + 6))); }); this.refresh();
  },
  mergeItems() {
    const R = this.tight(), one = R[0] === R[2] && R[1] === R[3], m = this.merge(...this.a), go = n => () => n === 'unmerge' ? this.do(n, null, R) : this.join(n, R);
    return [{ label: 'ผสานและจัดกึ่งกลาง', off: one || !!m, fn: go('mergecenter') }, { label: 'ผสานทีละแถว', off: R[1] === R[3], fn: go('mergeacross') }, { label: 'ผสานช่อง', off: one || !!m, fn: go('merge') }, { label: 'แยกช่อง', off: !m && !this.v?.merges.some(q => q[0] <= R[2] && q[2] >= R[0] && q[1] <= R[3] && q[3] >= R[1]), fn: go('unmerge') }];
  },
  doMerge() { const m = this.merge(...this.a); if (m) return this.do('unmerge', null, m); const R = this.tight(); if (R[0] === R[2] && R[1] === R[3]) return toast('เลือกมากกว่าหนึ่งช่องก่อน'); this.join('mergecenter', R); },
  async join(n, R) {
    const v = J(this.b.view(this.s, R, false)), w = R[3] - R[1] + 1, lost = v.cells.filter(([t], i) => t && (n === 'mergeacross' ? i % w : i)).length;
    if (lost && !await dialog('ผสานช่องที่มีข้อมูลอยู่หลายช่องไหม', h('p', {}, `จะเหลือเฉพาะค่าในช่องแรก อีก ${lost} ช่องจะถูกลบ (เลิกทำได้)`), GO('ผสาน'))) return this.focus();
    this.do(n, lost > 0, R);
  },
  clearItems() { const R = () => this.tight(), c = (label, n, key) => ({ label, key, fn: () => this.do(n, null, R()) }); return [c('ล้างทั้งหมด', 'clearall'), c('ล้างรูปแบบ', 'clearfmt'), c('ล้างเนื้อหา', 'clear', 'Delete'), c('ล้างโน้ต', 'delnote'), c('ล้างลิงก์', 'unlink')]; },
  pasteItems() {
    const p = (label, v, sub) => ({ label, sub, fn: () => this.do('pastespecial', v) });
    return [{ label: 'วาง', key: 'Ctrl+V', fn: () => this.clip('paste') }, p('วางเฉพาะค่า', { what: 'values' }), p('วางเฉพาะสูตร', { what: 'formulas' }), p('วางค่าและรูปแบบตัวเลข', { what: 'valfmt' }), p('วางเฉพาะรูปแบบ', { what: 'formats' }), p('วางความกว้างคอลัมน์', { what: 'widths' }), p('สลับแถวกับคอลัมน์', { what: 'all', flip: true }), '-', { label: 'วางแบบพิเศษ…', key: 'Ctrl+Alt+V', fn: () => this.pasteBox() }];
  },
  async pasteBox() {
    const v = await form('วางแบบพิเศษ', [['what', 'วาง', 'sel', 'all', { opts: [['all', 'ทั้งหมด'], ['formulas', 'สูตร'], ['values', 'ค่า'], ['formats', 'รูปแบบ'], ['valfmt', 'ค่าและรูปแบบตัวเลข'], ['widths', 'ความกว้างคอลัมน์']] }], ['calc', 'คำนวณกับค่าเดิม', 'sel', '', { opts: [['', 'ไม่คำนวณ'], ['add', 'บวก'], ['sub', 'ลบ'], ['mul', 'คูณ'], ['div', 'หาร']] }], ['skip', 'ข้ามช่องว่าง', 'check'], ['flip', 'สลับแถวกับคอลัมน์', 'check']], GO('วาง'));
    if (v) this.do('pastespecial', v); else this.focus();
  },
  formatMenu(a) { menu(a, [...FORMATS.map(f => f === '-' ? f : { label: f[0], key: f[2], on: this.cur().style.fmt === f[1], fn: () => this.st('num_fmt', f[1]) }), '-', { label: 'รูปแบบอื่นๆ…', key: 'Ctrl+1', fn: () => this.cellBox() }]); },
  decimals(d) {
    let f = this.cur().style.fmt; if (f === 'general') { const t = this.cur().text.split('.')[1]; f = '0' + (t && /^\d+$/.test(t) ? '.' + '0'.repeat(Math.min(t.length, 10)) : ''); }
    if (/[dmyhs]/i.test(f.replace(/\[[^\]]*\]|"[^"]*"/g, '')) || f === '@') return toast('ช่องนี้ไม่ได้ใช้รูปแบบตัวเลข');
    // Only the digits after the point change; the rest of the code stays.
    this.st('num_fmt', f.split(';').map(p => { const m = p.match(/^((?:"[^"]*"|\[[^\]]*\]|\\.|[^.0#"[\\])*[#,0]*0)(\.0*)?/); if (!m) return p; const n = Math.max(0, (m[2]?.length || 1) - 1 + d); return m[1] + (n ? '.' + '0'.repeat(Math.min(n, 15)) : '') + p.slice(m[0].length); }).join(';'));
  },
  async cellBox(tab = 0) {
    const q = this.cur(), s = q.style, n = +(J(this.b.stats(this.s, [...this.act, ...this.act])).sum) || 1234.5;
    const code = input(s.fmt, { spellcheck: false }), show = h('div.fmtshow'), upd = () => { try { show.textContent = /^@$/.test(code.value) ? q.text || 'ข้อความ' : J(this.b.ask('fmt', this.s, [1, 1, 1, 1], JSON.stringify([n, code.value || 'general']))); } catch { show.textContent = 'รหัสนี้ใช้ไม่ได้'; } }; code.oninput = upd;
    const list = h('div.flist.tall', {}, [...FORMATS.filter(f => f !== '-').map(f => [f[1], f[0], f[2]]), ...MORE_FORMATS].map(([c, l, x]) => h('button.mi', { type: 'button', onclick: () => { code.value = c; upd(); } }, h('span', {}, l), h('span.r', {}, x || J(this.b.ask('fmt', this.s, [1, 1, 1, 1], JSON.stringify([/[dhy]/.test(c.replace(/\[.*?\]/, '')) ? 46380.4 : /^0/.test(c) ? 812345678 : -1234567.891, c]))))))); upd();
    const fnt = input(s.font), sz = input(String(s.sz)), col = h('input.f', { type: 'color', value: s.color || '#000000' }), fil = h('input.f', { type: 'color', value: s.fill || '#ffffff' }), nof = h('input', { type: 'checkbox', checked: !s.fill }); fil.oninput = () => { nof.checked = false; };
    const ck = (l, on) => { const e = h('input', { type: 'checkbox', checked: !!on }); return [e, h('label.ck', {}, e, l)]; }, [bo, bon] = ck('ตัวหนา', s.b), [it, itn] = ck('ตัวเอียง', s.i), [un, unn] = ck('ขีดเส้นใต้', s.u), [st, stn] = ck('ขีดฆ่า', s.s), [wr, wrn] = ck('ตัดบรรทัดในช่อง', s.wrap);
    const ha = select([['general', 'อัตโนมัติ'], ['left', 'ชิดซ้าย'], ['center', 'กึ่งกลาง'], ['right', 'ชิดขวา']], s.h || 'general'), vv = select([['top', 'ชิดบน'], ['center', 'กึ่งกลาง'], ['bottom', 'ชิดล่าง']], s.v);
    const panes = [h('div', {}, show, field('รหัสรูปแบบ', code), list), h('div', {}, field('แนวนอน', ha), field('แนวตั้ง', vv), wrn), h('div', {}, field('ฟอนต์', fnt), field('ขนาด', sz), field('สี', col), h('div.checks', {}, bon, itn, unn, stn)), h('div', {}, field('สีพื้น', fil), h('label.ck', {}, nof, 'ไม่ลงสี'))];
    const tabs = h('div.seg', { role: 'tablist' }, ['ตัวเลข', 'การจัดแนว', 'ตัวอักษร', 'พื้น'].map((l, i) => h('button', { type: 'button', role: 'tab', onclick: () => pick(i) }, l))), pick = i => { panes.forEach((p, j) => { p.hidden = i !== j; }); [...tabs.children].forEach((t, j) => { t.ariaSelected = String(i === j); }); }; pick(tab);
    if (!await dialog('จัดรูปแบบช่อง', h('div.tabbed', {}, tabs, panes), OK)) return this.focus();
    const l = [], put = (k, v, was) => { if (String(v) !== String(was)) l.push([k, String(v)]); };
    put('num_fmt', code.value || 'general', s.fmt); put('alignment.horizontal', ha.value, s.h || 'general'); put('alignment.vertical', vv.value, s.v); put('alignment.wrap_text', wr.checked, !!s.wrap); put('font.b', bo.checked, !!s.b); put('font.i', it.checked, !!s.i); put('font.u', un.checked, !!s.u); put('font.strike', st.checked, !!s.s); put('font.size', num(sz.value) || s.sz, s.sz); put('font.color', col.value, s.color || '#000000'); put('fill.color', nof.checked ? '' : fil.value, s.fill || '');
    if (l.length) this.styles(l); if (fnt.value.trim() && fnt.value.trim() !== s.font) this.font(fnt.value.trim()); this.focus();
  },
  rowItems() {
    const R = this.tight(), nr = R[2] - R[0] + 1, nc = R[3] - R[1] + 1, go = (n, v = null) => () => this.do(n, v, R);
    return [{ label: `แทรก ${nr} แถวด้านบน`, fn: go('insrow') }, { label: `แทรก ${nc} คอลัมน์ทางซ้าย`, fn: go('inscol') }, '-', { label: `ลบ ${nr} แถว`, fn: go('delrow') }, { label: `ลบ ${nc} คอลัมน์`, fn: go('delcol') }, '-', { label: 'ปรับความกว้างให้พอดี', fn: () => { for (let c = R[1]; c <= Math.min(R[3], R[1] + 60); c++) this.autofit(c, true); } }, { label: 'ปรับความสูงให้พอดี', fn: () => { for (let r = R[0]; r <= Math.min(R[2], R[0] + 200); r++) this.autofit(r, false); } },
      { label: 'ความกว้างคอลัมน์…', fn: () => this.sizeBox(true) }, { label: 'ความสูงแถว…', fn: () => this.sizeBox(false) }, '-', { label: 'ซ่อนแถว', key: 'Ctrl+9', fn: go('hiderow') }, { label: 'ซ่อนคอลัมน์', key: 'Ctrl+0', fn: go('hidecol') }, { label: 'เลิกซ่อนแถว', fn: () => this.unhide(true) }, { label: 'เลิกซ่อนคอลัมน์', fn: () => this.unhide(false) }];
  },
  /** The hidden rows just around the selection come back too. */
  unhide(rows) { const R = this.tight(), z = this.b.sizes(this.s, rows, 1, (rows ? R[2] : R[3]) + 1); let a = rows ? R[0] : R[1], b = rows ? R[2] : R[3]; while (a > 1 && !z[a - 2]) a--; if (b < (rows ? MAXR : MAXC)) b++; this.do(rows ? 'showrow' : 'showcol', null, rows ? [a, 1, b, 1] : [1, a, 1, b]); },
  async sizeBox(col) { const R = this.tight(), i = col ? R[1] : R[0], w = this.b.sizes(this.s, !col, i, i)[0], v = await form(col ? 'ความกว้างคอลัมน์' : 'ความสูงแถว', [['v', 'พิกเซล', 'num', Math.round(w), { min: 8, max: col ? 1500 : 600 }]]); if (v?.v) this.do(col ? 'colw' : 'rowh', v.v, R); else this.focus(); },
  sumItems() { return [...[['ผลรวม', 'SUM'], ['ค่าเฉลี่ย', 'AVERAGE'], ['นับตัวเลข', 'COUNT'], ['ค่ามากสุด', 'MAX'], ['ค่าน้อยสุด', 'MIN']].map(([label, f], i) => ({ label, key: i ? '' : 'Alt+=', fn: () => this.sum(f) })), '-', { label: 'ฟังก์ชันอื่น…', key: 'Shift+F3', fn: () => this.fnBox() }]; },
  /** On one empty cell: a formula over the numbers above, or left of it, ready to be changed. */
  sum(f = 'SUM') {
    const [r, c] = this.a, one = this.a.join() === this.z.join();
    if (one && !this.cur().content) {
      const run = up => { const n = up ? r - 1 : c - 1, from = Math.max(1, n - (up ? 5000 : 200)); if (n < 1) return null; const v = J(this.b.view(this.s, up ? [from, c, n, c] : [r, from, r, n], false)).cells; let i = v.length - 1, a = i; while (i >= 0 && v[i][2]) i--; return i === a ? null : up ? [from + i + 1, c, n, c] : [r, from + i + 1, r, n]; };
      const R = run(true) || run(false); this.focus(); this.begin(`=${f}(${R ? range(R) : ''})`); const p = this.cell.value.length - 1; this.cell.setSelectionRange(p, p); if (R) this.pick = R; this.sync(this.cell); return this.hint();
    }
    const p = this.do('sum', f, this.tight()); if (p) this.go(...p);
  },
  fillItems() { const go = (n, v) => () => this.do(n, v, this.tight()); return [{ label: 'เติมลง', key: 'Ctrl+D', fn: go('ctrld') }, { label: 'เติมไปขวา', key: 'Ctrl+R', fn: go('ctrlr') }, '-', { label: 'เติมเป็นลำดับ…', fn: () => this.seriesBox() }]; },
  async seriesBox() {
    const R = this.tight(), v = await form('เติมเป็นลำดับ', [['kind', 'แบบ', 'sel', 'linear', { opts: [['linear', 'บวกเพิ่มทีละ'], ['growth', 'คูณเพิ่มทีละ'], ['weekday', 'วันทำงาน'], ['month', 'เดือน'], ['year', 'ปี']] }], ['down', 'ทิศทาง', 'sel', String(R[2] - R[0] >= R[3] - R[1]), { opts: [['true', 'ลงล่าง'], ['false', 'ไปขวา']] }], ['step', 'ทีละ', 'text', '1'], ['stop', 'หยุดที่', 'text', '', { hint: 'เว้นว่างได้ถ้าเลือกช่วงไว้แล้ว' }], h('p.tip', {}, 'เริ่มจากค่าในช่องแรกของช่วงที่เลือก')], GO('เติม'));
    if (v) this.do('series', { kind: v.kind, down: v.down === 'true', step: num(v.step) ?? 1, stop: v.stop.trim() ? num(v.stop) : null }, R); else this.focus();
  },
  findItems() { return [{ label: 'ค้นหา', key: 'Ctrl+F', fn: () => this.openFind() }, { label: 'แทนที่', key: 'Ctrl+H', fn: () => this.openFind(true) }, { label: 'ไปที่…', key: 'Ctrl+G', fn: () => this.goBox() }, '-', { label: 'เลือกทั้งตารางข้อมูล', key: 'Ctrl+A', fn: () => this.region() }, { label: 'หาช่องที่สูตรผิดพลาด', fn: () => this.errorsBox() }, { label: 'หาช่องที่ผิดเงื่อนไข', fn: () => this.findInvalid() }]; },
  region() { const R = J(this.b.ask('region', this.s, this.range, 'null')); this.a = [R[0], R[1]]; this.z = [R[2], R[3]]; this.walk = null; this.draw(); this.bar(); this.status(); this.focus(); },
  async goBox() {
    const names = J(this.b.ask('names', this.s, [1, 1, 1, 1], 'null')), v = await form('ไปที่', [['t', 'ตำแหน่งหรือชื่อ', 'text', '', { first: true, hint: 'เช่น B5, A1:C10 หรือ แผ่นงาน2!A1' }], names.length > 0 && h('div.flist', {}, names.map(n => h('button.mi', { type: 'button', onclick: e => { e.target.closest('dialog').querySelector('input').value = n.name; } }, h('span', {}, n.name), h('span.r', {}, n.ref))))], GO('ไป'));
    if (v?.t.trim()) this.jump(v.t); else this.focus();
  },

  // ---- conditional formats ----
  condMenu(a) {
    const add = v => () => this.do('cf_add', v, this.tight()), rule = k => ({ label: CF_RULES.find(r => r[0] === k)[1] + '…', fn: () => this.condBox(k) }), sub = items => () => menu(a, items);
    const strip = c => h('i.strip', { style: `background:linear-gradient(90deg,${c.join()})` });
    menu(a, [{ label: 'เน้นช่องที่ตรงเงื่อนไข', ic: 'cond', fn: sub(['gt', 'lt', 'between', 'eq', 'has', 'date', 'dup'].map(rule)) }, { label: 'อันดับและค่าเฉลี่ย', ic: 'sort', fn: sub(['top', 'bottom', 'above', 'below'].map(rule)) }, '-',
      { label: 'แถบข้อมูล', ic: 'cbar', fn: sub([{ head: 'ไล่สี' }, ...BARS.map(([label, color]) => ({ label, art: strip([color, color + '30']), fn: add({ kind: 'bar', color }) })), { head: 'สีทึบ' }, ...BARS.map(([label, color]) => ({ label, art: strip([color, color]), fn: add({ kind: 'bar', color, solid: true }) }))]) },
      { label: 'ระดับสี', ic: 'palette', fn: sub(SCALES.map(([label, c]) => ({ label, art: strip([...c].reverse()), fn: add({ kind: 'scale', colors: c }) }))) }, { label: 'ชุดไอคอน', ic: 'yes', fn: sub(ICONS.map(([set, label, r]) => ({ label, key: r, fn: add({ kind: 'icons', set }) }))) }, '-',
      { label: 'กฎใหม่…', fn: () => this.condBox('formula') }, { label: 'ล้างกฎในช่วงที่เลือก', fn: () => this.do('cf_clear', false, this.tight()) }, { label: 'ล้างกฎทั้งแผ่น', fn: () => this.do('cf_clear', true) }, { label: 'จัดการกฎ…', fn: () => this.condList() }]);
  },
  async condBox(k) {
    const kind = select(CF_RULES.map(r => [r[0], r[1]]), k), a = input('', { 'aria-label': 'ค่า' }), b2 = input('', { 'aria-label': 'ถึงค่า' }), d = select(CF_DATES, 'today'), n = input('10', { inputMode: 'numeric', 'aria-label': 'จำนวน' }), pc = h('input', { type: 'checkbox' });
    const ra = field('ค่า', h('div.two', {}, a, b2)), rd = field('ช่วงเวลา', d), rn = field('จำนวน', h('div.two', {}, n, h('label.ck', {}, pc, 'เป็นเปอร์เซ็นต์'))), tip = h('p.tip', {}, `สูตรเขียนโดยอ้างจากช่องแรกของช่วง เช่น =$C${this.tight()[0]}>100 จะระบายทั้งแถว`);
    const upd = () => { const t = CF_RULES.find(r => r[0] === kind.value)[2]; ra.hidden = t !== 1 && t !== 2; b2.hidden = t !== 2; rd.hidden = t !== 'd'; rn.hidden = t !== 'n'; tip.hidden = kind.value !== 'formula'; a.placeholder = kind.value === 'formula' ? '=' : 'ตัวเลข ข้อความ หรือ =ช่อง'; }; kind.onchange = upd; upd();
    let look = 0; const own = h('input.f', { type: 'color', value: '#fff2a8' }), ownt = h('input.f', { type: 'color', value: '#000000' });
    const box = h('div.looks', {}, [...CF_LOOKS, ['กำหนดเอง']].map(([l, f, c, bold], i) => h('button', { type: 'button', 'aria-pressed': String(!i), style: `${f ? `background:#${f};` : ''}${c ? `color:#${c};` : f ? 'color:#111;' : ''}${bold ? 'font-weight:700' : ''}`, onclick: e => { look = i; for (const x of box.children) x.ariaPressed = String(x === e.currentTarget); ro.hidden = i !== CF_LOOKS.length; } }, l))), ro = field('สีพื้น และสีตัวอักษร', h('div.two', {}, own, ownt)); ro.hidden = true;
    if (!await dialog('กฎการจัดรูปแบบ', h('div', {}, field('จัดรูปแบบเมื่อ', kind), ra, rd, rn, tip, box, ro, h('p.tip', {}, 'ใช้กับ ' + range(this.tight()))), GO('ใช้'))) return this.focus();
    const L = CF_LOOKS[look], t = CF_RULES.find(r => r[0] === kind.value)[2];
    this.do('cf_add', { kind: kind.value, a: t === 'd' ? d.value : a.value, b2: b2.value, n: Math.round(num(n.value) || 10), percent: pc.checked, fill: L ? L[1] : hex(own.value), color: L ? L[2] : hex(ownt.value), b: !!L?.[3] }, this.tight());
  },
  async condList() {
    const NAMES = { CellIs: { GreaterThan: 'มากกว่า', GreaterThanOrEqual: 'มากกว่าหรือเท่ากับ', LessThan: 'น้อยกว่า', LessThanOrEqual: 'น้อยกว่าหรือเท่ากับ', Equal: 'เท่ากับ', NotEqual: 'ไม่เท่ากับ', Between: 'ระหว่าง', NotBetween: 'ไม่อยู่ระหว่าง' }, Text: { Contains: 'มีคำว่า', DoesNotContain: 'ไม่มีคำว่า', BeginsWith: 'ขึ้นต้นด้วย', EndsWith: 'ลงท้ายด้วย' } }, ONE = { DuplicateValues: 'ค่าที่ซ้ำกัน', UniqueValues: 'ค่าที่ไม่ซ้ำ', Blanks: 'ช่องว่าง', NotBlanks: 'ช่องที่ไม่ว่าง', Errors: 'ช่องที่ผิดพลาด', Top10: 'อันดับสูงสุด', Bottom10: 'อันดับต่ำสุด', AboveAverage: 'สูงกว่าค่าเฉลี่ย', BelowAverage: 'ต่ำกว่าค่าเฉลี่ย', TimePeriod: 'ตามวันที่', DataBar: 'แถบข้อมูล', ColorScale: 'ระดับสี', IconSet: 'ชุดไอคอน' };
    const say = r => r.type === 'Formula' ? 'สูตร =' + r.formula : NAMES[r.type] ? `${NAMES[r.type][r.operator] || r.operator} ${r.formula ?? r.value ?? ''}${r.formula2 ? ' ถึง ' + r.formula2 : ''}` : (ONE[r.type] || r.type) + (r.rank ? ` ${r.rank}${r.percent ? '%' : ''}` : '');
    const box = h('div.rules'), ib = (ic, l, fn, off) => h('button.ib', { type: 'button', title: l, 'aria-label': l, disabled: off, onclick: () => { fn(); fill(); } }, icon(ic));
    const fill = () => { const l = J(this.b.ask('cf', this.s, [1, 1, 1, 1], 'null')); box.replaceChildren(...(l.length ? l.map((c, i) => h('div.rule', {}, h('i.sample', { style: `background:${c.fill || '#fff'};color:${c.color || '#111'}` }, 'ก1'), h('span', {}, say(c.rule), h('small', {}, c.range)), ib('up', 'ทำก่อน', () => this.do('cf_move', [c.index, true]), !i), ib('down', 'ทำทีหลัง', () => this.do('cf_move', [c.index, false]), i === l.length - 1), ib('trash', 'ลบกฎ', () => this.do('cf_del', c.index)))) : [h('p.tip', {}, 'แผ่นงานนี้ยังไม่มีกฎ')])); }; fill();
    if (await dialog('กฎการจัดรูปแบบตามเงื่อนไข', h('div', {}, box, h('p.tip', {}, 'กฎที่อยู่บนกว่ามีผลก่อน')), [['กฎใหม่', 'new'], ['เสร็จ', null, 'primary']]) === 'new') this.condBox('gt'); else this.focus();
  },

  // ---- tables and cell looks ----
  tableLooks(a) {
    const t = this.tableAt(), art = ({ hex: c, kind }) => { const d = c === '000000' ? '595959' : c, soft = d + '33', head = kind === 'อ่อน' ? null : '#' + d, all = kind === 'เข้ม' || kind === 'เส้นตาราง'; return pic(54, 38, [['M0 0h54v38H0z', '#fff'], head && ['M0 0h54v9H0z', head], ...[1, 3].map(i => [`M0 ${9 + i * 7 - 7}h54v7H0z`, '#' + soft]), kind === 'เข้ม' && ['M0 9h54v29H0z', '#' + d + '40'], [`M0 9h54M0 37.500h54M0 .5h54${all ? 'M18 0v38M36 0v38M0 16h54M0 23h54M0 30h54' : ''}`, null, '#' + d, 1], ['M5 4.500h8M23 4.500h8M41 4.500h8', null, head ? '#fff' : '#' + d, 2]].filter(Boolean)); };
    pop(a, TABLE_LOOKS.flatMap(([g, l]) => [h('div.mh', {}, g), tiles(l.map(x => ({ label: x.name, art: art(x), on: t?.style === x.id, fn: () => t ? this.do('table_set', { i: t.i, style: x.id }) : this.addTable(x.id) })), '.seven')]));
  },
  async addTable(style) {
    const q = J(this.b.ask('heads', this.s, this.tight(), 'null')), v = await form('สร้างตาราง', [['r', 'ข้อมูลอยู่ที่', 'text', range(q.r)], ['head', 'แถวแรกเป็นหัวตาราง', 'check', q.head]], GO('สร้าง'));
    if (!v) return this.focus(); const R = this.parse(v.r); if (!R) return toast('ใส่ช่วงเช่น A1:D20', true);
    if (this.do('table_add', { style, head: v.head }, R) !== undefined) { this.a = [R[0], R[1]]; this.z = [R[0], R[1]]; this.draw(); this.setTab('table'); }
  },
  async tableName() { const t = this.tableAt(), v = t && await form('ชื่อตาราง', [['name', 'ชื่อ', 'text', t.name], h('p.tip', {}, `ใช้ในสูตรได้ เช่น =SUM(${t.name}[ชื่อคอลัมน์])`)]); if (v && v.name.trim() !== t.name) this.do('table_set', { i: t.i, name: v.name.trim() }); else this.focus(); },
  async tableSize() { const t = this.tableAt(), v = t && await form('ปรับขนาดตาราง', [['r', 'ช่วงใหม่', 'text', range(t.r)]]), R = v && this.parse(v.r); if (v && !R) return toast('ใส่ช่วงเช่น A1:D20', true); if (R) this.do('table_set', { i: t.i, r: R }); else this.focus(); },
  cellStyles(a) {
    const by = new Map(J(this.b.ask('styles', this.s, [1, 1, 1, 1], 'null'))), name = n => CELL_STYLE_TH[n] || n.replace(' - Accent', ' สี ').replace('Accent', 'สี ');
    pop(a, CELL_STYLE_GROUPS.flatMap(([g, l]) => [h('div.mh', {}, g), h('div.cstyles', {}, l.filter(n => by.has(n)).map(n => { const s = by.get(n), bd = (k, b) => b ? `border-${k}:${b[0]}px solid ${b[1]};` : ''; return h('button', { type: 'button', style: `background:${s.fill || '#fff'};color:${s.color || '#111'};font-size:${clamp(s.sz, 11, 15)}px;${s.b ? 'font-weight:700;' : ''}${s.i ? 'font-style:italic;' : ''}${bd('top', s.bt)}${bd('bottom', s.bb)}`, onclick: () => { closePop(); this.do('cellstyle', n, this.tight()); } }, name(n)); }))]));
  },

  // ---- insert ----
  chartArt([kind, group, , o]) {
    const C = CHART_COLORS.map(c => '#' + c), w = 62, H = 42, P = [];
    const v = [[14, 9], [22, 14], [18, 24]], tot = 38, ax = ['M6 3v34h52', null, '#9aa3b2', 1];
    if (kind === 'col' || kind === 'combo' || kind === 'bar') v.forEach(([a, b], i) => {
      const f = group === 'percent' ? 32 / (a + b) : group === 'stacked' ? 32 / 42 : 1, x = 11 + i * 16;
      if (kind === 'bar') { const y = 6 + i * 11, s = 1.4; if (group === 'clustered') P.push([`M6 ${y}h${a * s}v4h${-a * s}z`, C[0]], [`M6 ${y + 4}h${b * s}v4h${-b * s}z`, C[1]]); else P.push([`M6 ${y}h${a * f * s}v8h${-a * f * s}z`, C[0]], [`M${6 + a * f * s} ${y}h${b * f * s}v8h${-b * f * s}z`, C[1]]); }
      else if (group === 'clustered') { P.push([`M${x} ${37 - a}h5v${a}h-5z`, C[0]]); if (kind === 'col') P.push([`M${x + 6} ${37 - b}h5v${b}h-5z`, C[1]]); } else P.push([`M${x} ${37 - a * f}h10v${a * f}h-10z`, C[0]], [`M${x} ${37 - (a + b) * f}h10v${b * f}h-10z`, C[1]]);
    });
    if (kind === 'line' || kind === 'combo') { const d = o?.smooth ? 'M9 28C18 28 20 12 30 14S44 24 54 7' : 'M9 28L23 15 38 21 54 8'; P.push([d, null, C[kind === 'combo' ? 1 : 0], 2]); if (o?.marks) P.push(['M9 28h.01M23 15h.01M38 21h.01M54 8h.01', null, C[0], 6]); if (kind === 'line') P.push(['M9 33L23 25 38 30 54 19', null, C[1], 2]); }
    if (kind === 'area') { const st = group !== 'clustered', top = group === 'percent' ? 'M7 5H56' : 'M7 20L24 10 40 14 56 5'; P.push([(st ? top : 'M7 20L24 10 40 14 56 5') + 'V37H7z', st ? C[1] : C[0] + '66'], ['M7 30L24 24 40 28 56 18V37H7z', st ? C[0] : C[1] + '88']); }
    if (kind === 'pie' || kind === 'doughnut') { const r = 18, p = a => `${31 + r * Math.sin(a)} ${21 - r * Math.cos(a)}`; [[0, 2.6], [2.6, 4.6], [4.6, 6.28318]].forEach(([a, b], i) => P.push([`M31 21L${p(a)}A${r} ${r} 0 0 1 ${p(b)}z`, C[i], '#fff', 1])); if (kind === 'doughnut') P.push(['M31 12a9 9 0 1 0 .01 0z', '#fff']); }
    if (kind === 'scatter') P.push(['M13 30h.01M20 22h.01M28 26h.01M33 15h.01M42 18h.01M50 8h.01', null, C[0], 5]);
    if (kind === 'radar') P.push(['M31 3L49 16 42 37H20L13 16z', null, '#c5cbd6', 1], ['M31 9L43 17 38 31H25L19 17z', C[0] + '55', C[0], 1.5]);
    return pic(w, H, [['M0 0h62v42H0z', '#fff'], ...(['pie', 'doughnut', 'radar'].includes(kind) ? [] : [ax]), ...P]);
  },
  chartMenu(a, only, change) {
    const put = ([kind, group, , o]) => change ? this.setChart({ kind: kind === 'combo' ? 'col' : kind, group, marks: false, smooth: false, ...o, ser: this.chosen().ser.map((s, i, l) => ({ ...s, kind: kind === 'combo' && i === l.length - 1 ? 'line' : '' })) }) : this.addChart(kind, group, o);
    const l = only >= 0 ? [CHARTS[only]] : CHARTS; pop(a, l.flatMap(([g, k]) => [l.length > 1 && h('div.mh', {}, g), tiles(k.map(x => ({ label: x[2], text: x[2], art: this.chartArt(x), fn: () => put(x) })), '.trio')]));
  },
  addChart(kind, group, o = {}) {
    this.commit(); let R = this.tight(); if (R[0] === R[2] && R[1] === R[3]) R = J(this.b.ask('region', this.s, R, 'null'));
    if (R[0] === R[2] && R[1] === R[3]) return toast('เลือกช่องที่มีข้อมูลก่อน แล้วค่อยแทรกกราฟ');
    // Right of the data when there is room on the screen, else where the view begins.
    const st = this.stage, x = this.ox[Math.min(this.nc, Math.max(R[3], J(this.b.ask('region', this.s, R, 'null'))[3])) + 1] + 16, z = this.zoom, fits = x + 520 * z < st.scrollLeft + st.clientWidth - this.HW, at = this.unbox([fits ? x : Math.max(st.scrollLeft + st.clientWidth - this.HW - 550 * z, st.scrollLeft + 20), Math.max(this.oy[R[0]], st.scrollTop) + 8, 1, 1]).at;
    const id = this.do('chart_add', { kind, group, at, size: [520, 320], ...o }, R); if (id) this.chooseObj(id);
  },
  setChart(v) { const o = this.chosen(); if (o) this.do('chart_set', { id: o.id, ...v }); },
  async chartText() { const o = this.chosen(), v = await form('ชื่อกราฟและแกน', [['title', 'ชื่อกราฟ', 'text', o.title], !['pie', 'doughnut', 'radar'].includes(o.kind) && ['xt', 'ชื่อแกนนอน', 'text', o.xt], !['pie', 'doughnut', 'radar'].includes(o.kind) && ['yt', 'ชื่อแกนตั้ง', 'text', o.yt]]); if (v) { delete v.$; this.setChart(v); } else this.focus(); },
  async chartAxis() { const o = this.chosen(), v = await form('ช่วงของแกนตัวเลข', [['min', 'ต่ำสุด', 'text', o.min ?? '', { hint: 'อัตโนมัติ' }], ['max', 'สูงสุด', 'text', o.max ?? '', { hint: 'อัตโนมัติ' }]]); if (v) this.setChart({ min: v.min.trim() ? num(v.min) : null, max: v.max.trim() ? num(v.max) : null }); else this.focus(); },
  /** The cells a chart shows, as one block. */
  chartRange(o) { let R = null; for (const s of o.ser) for (const q of [s.nref, s.cats, s.vals]) if (q) R = R ? [Math.min(R[0], q.r[0]), Math.min(R[1], q.r[1]), Math.max(R[2], q.r[2]), Math.max(R[3], q.r[3])] : q.r; return R; },
  async chartData() { const o = this.chosen(), R = this.chartRange(o), v = await form('ข้อมูลของกราฟ', [['r', 'ช่วงข้อมูล', 'text', R ? range(R) : ''], ['by', 'แต่ละชุดคือ', 'sel', '', { opts: [['', 'เลือกให้อัตโนมัติ'], ['false', 'คอลัมน์'], ['true', 'แถว']] }], h('p.tip', {}, 'รวมหัวตารางและชื่อรายการไว้ในช่วงด้วย')]), q = v && this.parse(v.r); if (v && !q) return toast('ใส่ช่วงเช่น A1:D20', true); if (q) this.do('chart_data', { id: o.id, byrow: v.by ? v.by === 'true' : null }, q); else this.focus(); },
  chartSwap() { const o = this.chosen(), R = this.chartRange(o), v = o.ser[0]?.vals?.r; if (R && v) this.do('chart_data', { id: o.id, byrow: v[0] !== v[2] }, R); },
  seriesMenu(a) { const o = this.chosen(); if (['pie', 'doughnut'].includes(o.kind)) return toast('กราฟวงกลมใช้สีคนละสีตามรายการ'); menu(a, o.ser.map((s, i) => ({ label: s.name || (s.nref ? J(this.b.cell(this.s, s.nref.r[0], s.nref.r[1])).text : '') || `ชุดที่ ${i + 1}`, art: swatch('#' + (s.color || CHART_COLORS[i % 8]).replace('#', '')), fn: () => colors(a, [...CHART_COLORS.map(c => '#' + c), ...PALETTE], c => this.setChart({ ser: o.ser.map((x, j) => j === i ? { ...x, color: c ? hex(c) : '' } : x) }), 'สีอัตโนมัติ') }))); },
  async objSize() { const o = this.chosen(), cm = 96 / 2.54, v = await form('ขนาด', [['w', 'กว้าง (ซม.)', 'num', o.size[0], { unit: cm, min: 16, max: 4000 }], ['h', 'สูง (ซม.)', 'num', o.size[1], { unit: cm, min: 16, max: 4000 }], !this.isChart(o) && ['k', 'รักษาสัดส่วน', 'check', true]]); if (!v) return this.focus(); let { w, h: ht } = v; if (v.k) { if (w !== o.size[0]) ht = w * o.size[1] / o.size[0]; else w = ht * o.size[0] / o.size[1]; } this.do('obj_move', { id: o.id, size: [w, ht] }); },
  dropObj() { const o = this.chosen(); if (o) { this.obj = null; this.do('obj_del', o.id); } },
  async pickImage() { const f = await this.app.pick('image/*'); if (f) this.image(f); },
  async image(f) {
    try {
      let b = new Uint8Array(await f.arrayBuffer());
      if (!/^image\/(png|jpeg)$/.test(f.type)) { const i = await createImageBitmap(f), c = h('canvas', { width: i.width, height: i.height }); c.getContext('2d').drawImage(i, 0, 0); b = new Uint8Array(await (await new Promise(r => c.toBlob(r, 'image/png'))).arrayBuffer()); }
      this.commit(); const id = this.b.add_pic(this.s, b, new Float64Array([this.a[0], this.a[1], 0, 0])); this.refresh(); this.chooseObj(id); this.focus();
    } catch (e) { toast('แทรกรูปนี้ไม่ได้: ' + errText(e), true); }
  },
  async linkBox() {
    const [r, c] = this.act, l = this.links.get(r * 20000 + c), v = await form('ลิงก์', [['kind', 'ลิงก์ไปที่', 'sel', l?.location ? 'in' : 'web', { opts: [['web', 'เว็บหรืออีเมล'], ['in', 'ตำแหน่งในไฟล์นี้']] }], ['target', 'ที่อยู่', 'text', l?.location || l?.target || '', { first: true, hint: 'https://… หรือ แผ่นงาน2!A1' }], ['label', 'ข้อความที่แสดง', 'text', this.cur().text], ['tip', 'คำอธิบายเมื่อชี้', 'text', l?.tooltip || '']], l ? [['เอาลิงก์ออก', 'del'], ...GO('ใช้')] : GO('แทรก'));
    if (!v) return this.focus(); if (v.$ === 'del') return this.do('unlink', null, [r, c, r, c]); this.do('link', { target: v.target, inside: v.kind === 'in', label: v.label, tip: v.tip }, [r, c, r, c]);
  },
  async noteBox() {
    const [r, c] = this.act, n = this.notes.get(r * 20000 + c), v = await form(`โน้ตที่ ${ref(r, c)}`, [['text', '', 'area', n?.[3] || '', { label: 'โน้ต', rows: 5 }], ['who', 'ชื่อผู้เขียน', 'text', n?.[2] ?? (localStorage.reviewer || '')]], n ? [['ลบโน้ต', 'del'], ...GO('บันทึก')] : GO('เพิ่มโน้ต'));
    if (!v) return this.focus(); const R = [r, c, r, c]; if (v.$ === 'del' || !v.text.trim()) return n && this.do('delnote', null, R); if (v.who.trim()) localStorage.reviewer = v.who.trim(); this.do('note', { who: v.who.trim(), text: v.text.trim() }, R);
  },
  nextNote(d) { const l = this.ex.notes.map(n => [n[0], n[1]]), [r, c] = this.act, k = r * 20000 + c, at = d > 0 ? l.find(n => n[0] * 20000 + n[1] > k) || l[0] : l.findLast(n => n[0] * 20000 + n[1] < k) || l.at(-1); if (at) { this.go(...at); toast(this.notes.get(at[0] * 20000 + at[1])[3]); } else toast('แผ่นงานนี้ยังไม่มีโน้ต'); this.focus(); },
  nowItems() { const d = new Date(), p = n => String(n).padStart(2, '0'), iso = `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`, put = (t, f) => () => { this.commit(); this.b.input(this.s, ...this.act, t); this.st('num_fmt', f); }; return [{ label: `${d.getDate()} ${THAI_MONTHS[d.getMonth()]} ${d.getFullYear() + 543}`, key: 'Ctrl+;', fn: put(iso, TH + 'd mmmm yyyy') }, { label: `${p(d.getHours())}:${p(d.getMinutes())}`, key: 'Ctrl+Shift+;', fn: put(`${d.getHours()}:${p(d.getMinutes())}`, 'hh:mm') }, '-', { label: 'วันนี้ (เปลี่ยนตามวัน)', sub: '=TODAY()', fn: put('=TODAY()', TH + 'd mmm yyyy') }, { label: 'ตอนนี้ (เปลี่ยนตามเวลา)', sub: '=NOW()', fn: put('=NOW()', TH + 'd mmm yyyy hh:mm') }]; },
  /** Put text into the cell being written, or begin with it. */
  type(t) { if (!this.ed) this.begin(this.cur().content, true); this.focus(); this.cell.setRangeText(t, this.cell.selectionStart, this.cell.selectionEnd, 'end'); this.sync(this.cell); },

  // ---- page ----
  async pageBox() { const p = this.ex.page, n = (k, i, l) => [k, '', 'num', p.m[i], { unit: INCH, min: 0, max: 8, label: l }]; const v = await form('ตั้งค่าหน้ากระดาษ', [['', 'บน และล่าง (ซม.)', 'pair', [n('t', 2, 'บน'), n('b', 3, 'ล่าง')]], ['', 'ซ้าย และขวา (ซม.)', 'pair', [n('l', 0, 'ซ้าย'), n('r', 1, 'ขวา')]], ['', 'หัว และท้าย (ซม.)', 'pair', [n('hd', 4, 'หัวกระดาษ'), n('ft', 5, 'ท้ายกระดาษ')]], ['hc', 'จัดกลางหน้าแนวนอน', 'check', p.hc], ['vc', 'จัดกลางหน้าแนวตั้ง', 'check', p.vc]]); if (v) this.page({ m: [v.l, v.r, v.t, v.b, v.hd, v.ft], hc: v.hc, vc: v.vc }); else this.focus(); },
  async titleBox() {
    const p = this.ex.page, v = await form('พิมพ์หัวเรื่องซ้ำทุกหน้า', [['r', 'แถวบนสุด', 'text', p.trows ? p.trows.join(':') : '', { hint: 'เช่น 1:1' }], ['c', 'คอลัมน์ซ้ายสุด', 'text', p.tcols ? p.tcols.map(colName).join(':') : '', { hint: 'เช่น A:A' }]]); if (!v) return this.focus();
    const two = (t, f) => { const l = t.trim().toUpperCase().replace(/\$/g, '').split(/[:-]/).filter(Boolean).map(f); return l.length && l.every(x => x > 0) ? [Math.min(...l), Math.max(...l)] : null; };
    this.page({ trows: two(v.r, x => +x), tcols: two(v.c, x => /^[A-Z]{1,3}$/.test(x) ? colNum(x) : 0) });
  },
  async headFoot() {
    const p = this.ex.page, un = t => HF_FIELDS.reduce((s, [a, b]) => s.replaceAll(b, a), t), en = t => HF_FIELDS.reduce((s, [a, b]) => s.replaceAll(a, b), t), split = t => { const o = { L: '', C: '', R: '' }; let k = 'C'; for (const x of t.split(/(&[LCR])/)) if (/^&[LCR]$/.test(x)) k = x[1]; else o[k] += x; return o; };
    const H = split(p.head), F = split(p.foot); let last; const ins = {}, line = (l, o, k) => field(l, h('div.three', {}, ['L', 'C', 'R'].map((q, i) => ins[k + q] = input(un(o[q]), { placeholder: ['ซ้าย', 'กลาง', 'ขวา'][i], 'aria-label': l + ['ซ้าย', 'กลาง', 'ขวา'][i], onfocus: e => { last = e.target; } }))));
    const body = h('div.three-w', {}, line('หัวกระดาษ', H, 'h'), line('ท้ายกระดาษ', F, 'f'), h('div.chips', {}, HF_FIELDS.map(([t]) => h('button.btn', { type: 'button', onclick: () => { const e = last || ins.fC; e.setRangeText(t, e.selectionStart, e.selectionEnd, 'end'); e.focus(); } }, t.slice(1, -1)))), h('p.tip', {}, 'กดปุ่มเพื่อแทรกลงในช่องที่กำลังพิมพ์ ค่าจริงจะขึ้นตอนพิมพ์'));
    if (!await dialog('หัวกระดาษและท้ายกระดาษ', body, OK)) return this.focus(); const join = k => ['L', 'C', 'R'].map(q => ins[k + q].value ? '&' + q + en(ins[k + q].value) : '').join(''); this.page({ head: join('h'), foot: join('f') });
  },
  async preview() { try { await this.app.openFile(new File([this.pdf(this.name)], this.name + ' (ตัวอย่างพิมพ์).pdf')); } catch (e) { toast('เปิดตัวอย่างไม่ได้: ' + errText(e), true); } },

  // ---- formulas ----
  fnMenu(a, l) { pop(a, [h('div.flist.tall', { style: 'width:330px' }, l.list.map(([n, , d]) => h('button.mi', { type: 'button', onclick: () => { closePop(); this.useFn(n); } }, h('span', {}, n, h('small', {}, d)))))]); },
  useFn(n) { if (!this.ed) { this.focus(); this.begin('='); } else this.focus(); const e = this.cell; if (!e.value.startsWith('=')) { e.value = '=' + e.value; e.setSelectionRange(1e6, 1e6); } e.setRangeText(n + '(', e.selectionStart, e.selectionEnd, 'end'); this.sync(e); this.hint(); },
  async fnBox() {
    const was = this.ed; let cur = null; const q = input('', { placeholder: 'ค้นหา เช่น ผลรวม ค้นหา วันที่ หรือ VLOOKUP', 'aria-label': 'ค้นหาฟังก์ชัน' }), cat = select([['', 'ทุกหมวด'], ...LIB.map(l => [l.key, l.name])], ''), list = h('div.flist.tall'), info = h('div.fninfo');
    const show = n => { cur = n; const f = FN.get(n); for (const x of list.children) x.ariaSelected = String(x.n === n); info.replaceChildren(h('b', {}, `${f.n}(${f.a.replace(/,/g, ', ')})`), h('span', {}, f.d)); };
    const fill = () => { const s = q.value.trim().toLowerCase(), l = [...FN.values()].filter(f => (!cat.value || f.k === cat.value) && (!s || f.n.toLowerCase().includes(s) || f.d.toLowerCase().includes(s))).sort((x, y) => (y.n.toLowerCase().startsWith(s) - x.n.toLowerCase().startsWith(s)) || 0); list.replaceChildren(...l.map(f => { const b = h('button.mi', { type: 'button', onclick: () => show(f.n), ondblclick: e => e.target.closest('form').querySelector('.primary').click() }, h('span', {}, f.n), h('span.r', {}, f.d)); b.n = f.n; return b; })); if (l[0]) show(l[0].n); else { cur = null; info.replaceChildren(h('span', {}, 'ไม่พบฟังก์ชันนี้')); } }; q.oninput = cat.onchange = fill; fill();
    if (!await dialog(`แทรกฟังก์ชัน (${FN.size} ฟังก์ชัน)`, h('div.fnbox', {}, h('div.two', {}, q, cat), list, info), GO('ต่อไป')) || !cur) return this.focus();
    const f = FN.get(cur), args = f.a ? f.a.split(',').filter(x => x !== '…') : [], old = was ? null : this.cur().content;
    if (!args.length) { if (was) return this.useFn(cur); this.put(...this.act, `=${cur}()`); return this.focus(); }
    const ins = args.map((n, i) => [n, input('', { 'aria-label': n, placeholder: /^\[/.test(n) ? 'ไม่ใส่ก็ได้' : i ? '' : 'เช่น A1:A10' })]), out = h('div.fmtshow'); if (!was && this.a.join() !== this.z.join() && /ช่วง|ตัวเลข1|ค่า1|ตาราง/.test(args[0])) ins[0][1].value = range(this.tight());
    const make = () => { const v = ins.map(x => x[1].value.trim()); while (v.length && !v.at(-1)) v.pop(); return `=${cur}(${v.map(t => /^[฀-๿]+$/.test(t) && !this.known(t) ? `"${t}"` : t).join()})`; }, upd = () => { out.textContent = make(); }; ins.forEach(x => { x[1].oninput = upd; }); upd();
    if (!await dialog(cur, h('div', {}, h('p.tip', {}, f.d), ins.map(([n, e]) => field(n.replace(/[[\]]/g, ''), e)), out), GO('ใส่สูตร'))) return this.focus();
    if (was && this.ed) { this.focus(); this.cell.setRangeText(make().slice(1), this.cell.selectionStart, this.cell.selectionEnd, 'end'); this.sync(this.cell); return; }
    const [r, c] = this.a.join() === this.z.join() ? this.act : [this.tight()[2] + 1, this.a[1]]; this.put(r, c, make()); this.go(r, c); this.focus();
  },
  known(t) { return J(this.b.ask('names', this.s, [1, 1, 1, 1], 'null')).some(n => n.name === t); },
  async namesBox() {
    const box = h('div.rules'), fill = () => { const l = J(this.b.ask('names', this.s, [1, 1, 1, 1], 'null')); box.replaceChildren(...(l.length ? l.map(n => h('div.rule', {}, h('span', {}, n.name, h('small', {}, n.ref)), h('button.ib', { type: 'button', title: 'ไปที่ช่วงนี้', 'aria-label': 'ไปที่ ' + n.name, onclick: e => { e.target.closest('dialog').close(); this.jump(n.name); } }, icon('xref')), h('button.ib', { type: 'button', title: 'ลบชื่อ', 'aria-label': 'ลบ ' + n.name, onclick: () => { this.do('name_del', n.name); fill(); } }, icon('trash')))) : [h('p.tip', {}, 'ยังไม่มีชื่อ')])); }; fill();
    const name = input('', { placeholder: 'เช่น ยอดขาย' }), at = input(`'${this.info.sheets[this.s].name}'!${abs(this.tight())}`, { spellcheck: false });
    for (;;) { if (!await dialog('ตัวจัดการชื่อ', h('div', {}, box, h('div.mh', {}, 'เพิ่มชื่อใหม่'), field('ชื่อ', name), field('หมายถึง', at), h('p.tip', {}, 'ใช้ในสูตรแทนตำแหน่งได้ เช่น =SUM(ยอดขาย)')), [['ปิด', null], ['เพิ่มชื่อ', true, 'primary']])) break; if (name.value.trim() && this.do('name_set', { old: '', name: name.value.trim(), ref: at.value.trim() }) !== undefined) name.value = ''; fill(); }
    this.focus();
  },
  async errorsBox() {
    const l = J(this.b.ask('errors', this.s, [1, 1, 1, 1], 'null')); if (!l.length) return toast('ไม่พบสูตรที่ผิดพลาดในแผ่นงานนี้');
    const WHY = { '#DIV/0!': 'หารด้วยศูนย์หรือช่องว่าง', '#N/A': 'ค้นหาไม่พบ', '#NAME?': 'ไม่รู้จักชื่อหรือฟังก์ชัน', '#REF!': 'ช่องที่อ้างถึงถูกลบไป', '#VALUE!': 'ชนิดข้อมูลไม่ถูกต้อง', '#NUM!': 'ตัวเลขอยู่นอกช่วงที่คำนวณได้', '#ERROR!': 'เขียนสูตรไม่ถูกต้อง', '#SPILL!': 'ไม่มีที่ว่างให้แสดงผล', '#CIRC!': 'สูตรอ้างถึงตัวเอง', '#CALC!': 'คำนวณไม่ได้' };
    await dialog(`พบ ${l.length} ช่องที่ผิดพลาด`, h('div.flist.tall', {}, l.slice(0, 300).map(([r, c, t]) => h('button.mi', { type: 'button', onclick: e => { e.target.closest('dialog').close(); this.go(r, c); this.focus(); } }, h('b', {}, ref(r, c)), h('span', {}, t, h('small', {}, WHY[t] || 'สูตรคำนวณไม่ได้'))))), [['ปิด', null]]); this.focus();
  },

  // ---- data ----
  sortItems() { const by = colName(this.a[1]); return [{ label: 'น้อยไปมาก ก → ฮ', sub: `ตามคอลัมน์ ${by}`, fn: () => this.quickSort(false) }, { label: 'มากไปน้อย ฮ → ก', sub: `ตามคอลัมน์ ${by}`, fn: () => this.quickSort(true) }, { label: 'เรียงหลายชั้น…', fn: () => this.sortBox() }]; },
  quickSort(desc) {
    const q = J(this.b.ask('heads', this.s, this.tight(), 'null')), by = this.a[1], t = this.tableAt(); let R = q.r, head = q.head; if (t) { R = [t.r[0], t.r[1], t.r[2] - t.total, t.r[3]]; head = t.head; }
    if (R[2] - R[0] < 1 + head) return toast('ยังไม่มีข้อมูลให้เรียง'); if (this.do('sort', { keys: [[by, desc]], head }, R) !== undefined) toast(`เรียงตามคอลัมน์ ${colName(by)} แล้ว`);
  },
  async sortBox() {
    const q = J(this.b.ask('heads', this.s, this.tight(), 'null')); if (q.r[2] <= q.r[0]) return toast('เลือกช่องในตารางข้อมูลก่อน');
    const head = h('input', { type: 'checkbox', checked: q.head }), rows = h('div.rules'), name = ([c, t]) => head.checked && t ? t : 'คอลัมน์ ' + colName(c);
    const add = (c = this.a[1]) => { const n = q.cols.find(x => x[0] === c)?.[2], s = select(q.cols.map(x => [x[0], name(x)]), String(c)), d = select(n ? [['', 'น้อยไปมาก'], ['1', 'มากไปน้อย']] : [['', 'ก → ฮ, A → Z'], ['1', 'ฮ → ก, Z → A']], ''), r = h('div.rule', {}, h('span', {}, rows.children.length ? 'แล้วตาม' : 'เรียงตาม'), s, d, h('button.ib', { type: 'button', 'aria-label': 'เอาชั้นนี้ออก', onclick: () => { if (rows.children.length > 1) r.remove(); } }, icon('x'))); r.get = () => [+s.value, !!d.value]; rows.append(r); }; add(q.cols.some(x => x[0] === this.a[1]) ? this.a[1] : q.cols[0][0]);
    head.onchange = () => rows.querySelectorAll('select:first-of-type').forEach(s => [...s.options].forEach((o, i) => { o.textContent = name(q.cols[i]); }));
    if (await dialog('เรียงข้อมูล', h('div', {}, h('p.tip', {}, 'ช่วง ' + range(q.r)), rows, h('button.btn', { type: 'button', onclick: () => add() }, 'เพิ่มชั้น'), h('label.ck', {}, head, 'แถวแรกเป็นหัวตาราง')), GO('เรียง'))) this.do('sort', { keys: [...rows.children].map(r => r.get()), head: head.checked }, q.r); else this.focus();
  },
  toggleFilter() { this.do('filter', null, this.tight()); },
  async askFilter(w, k, label, op, wrap, numeric) {
    const two = op === 'between', top = op === 'top', v = await form('กรองข้อมูล', top ? [['n', 'จำนวน', 'num', 10, { min: 1, max: 1000 }], ['bottom', 'ลำดับ', 'sel', '', { opts: [['', 'มากสุด'], ['1', 'น้อยสุด']] }], ['percent', 'เป็นเปอร์เซ็นต์', 'check']]
      : [['a', label, 'text', '', { first: true }], two ? ['b', 'ถึง', 'text', ''] : ['', 'และ/หรือ', 'pair', [['and', '', 'sel', 'true', { opts: [['true', 'และ'], ['false', 'หรือ']], label: 'และหรือ' }], ['b2', '', 'text', '', { hint: 'เว้นว่างได้', label: 'ค่าที่สอง' }]]], !two && ['op2', 'เงื่อนไขที่สอง', 'sel', numeric ? 'lessThan' : 'equal', { opts: [['equal', 'เท่ากับ'], ['notEqual', 'ไม่เท่ากับ'], ['greaterThan', 'มากกว่า'], ['lessThan', 'น้อยกว่า'], ...(numeric ? [] : [['has', 'มีคำว่า']])] }]], GO('กรอง'));
    if (!v) return this.focus(); let crit;
    if (top) crit = { t: 'top', n: Math.round(v.n || 10), percent: v.percent, bottom: !!v.bottom }; else { if (!v.a.trim()) return toast('ใส่ค่าที่ใช้กรองก่อน'); const t = x => { const n = numeric ? num(x) : null; return n == null ? x.trim() : String(n); }; crit = two ? { t: 'custom', a: ['greaterThanOrEqual', t(v.a)], b: ['lessThanOrEqual', t(v.b)], and: true } : { t: 'custom', a: [op, wrap(t(v.a))], b: v.b2.trim() ? [v.op2 === 'has' ? 'equal' : v.op2, v.op2 === 'has' ? `*${v.b2.trim()}*` : t(v.b2)] : null, and: v.and === 'true' }; }
    const f = this.filts.find(q => q[0] === w)[1]; if (this.do('filter_set', { which: w, col: k, crit }) !== undefined) this.countRows(f);
  },
  async splitBox() {
    const R = this.tight(), seps = checks([[',', 'จุลภาค ,'], [' ', 'เว้นวรรค'], [';', 'อัฒภาค ;'], ['\t', 'แท็บ'], ['-', 'ขีด -'], ['/', 'ทับ /']], c => c === ','), own = input('', { maxLength: 5 }), join = h('input', { type: 'checkbox', checked: true }), txt = h('input', { type: 'checkbox' }), out = h('div.grid');
    const val = () => seps.get().join('') + own.value, upd = () => { const s = val(), v = J(this.b.view(this.s, [R[0], R[1], Math.min(R[2], R[0] + 5), R[1]], true)).cells, sp = t => s ? t.split(new RegExp(`[${s.replace(/[\]\\^-]/g, '\\$&')}]${join.checked ? '+' : ''}`)) : [t]; out.replaceChildren(h('table', {}, v.map(([t]) => h('tr', {}, sp(t).map(x => h('td', {}, x)))))); }; for (const e of [seps.n, own, join]) e.addEventListener('input', upd); upd();
    if (!await dialog('แยกข้อความเป็นคอลัมน์', h('div', {}, h('p.tip', {}, `คอลัมน์ ${colName(R[1])} แถว ${R[0]} ถึง ${R[2]} แยกเมื่อเจอ`), seps.n, field('ตัวอื่น', own), h('label.ck', {}, join, 'ตัวคั่นติดกันนับเป็นตัวเดียว'), h('label.ck', {}, txt, 'เก็บเป็นข้อความ (เลขศูนย์ข้างหน้าไม่หาย)'), out), GO('แยก'))) return this.focus();
    const v = { seps: val(), join: join.checked, text: txt.checked }; if (!v.seps) return toast('เลือกตัวคั่นอย่างน้อยหนึ่งตัว'); let n = this.do('textcols', v, R);
    if (n < 0) { if (!await dialog('ทับข้อมูลทางขวาไหม', h('p', {}, 'คอลัมน์ทางขวามีข้อมูลอยู่แล้ว ถ้าแยก ข้อมูลเหล่านั้นจะถูกแทนที่ (เลิกทำได้)'), GO('แทนที่'))) return this.focus(); n = this.do('textcols', { ...v, over: true }, R); }
    if (n > 0) toast(`แยกแล้วได้ ${n} คอลัมน์`);
  },
  async dedupBox() {
    const q = J(this.b.ask('heads', this.s, this.tight(), 'null')), head = h('input', { type: 'checkbox', checked: q.head }), c = checks(q.cols.map(([i, t]) => [i, q.head && t ? t : 'คอลัมน์ ' + colName(i)]));
    if (!await dialog('ลบค่าซ้ำ', h('div', {}, h('p.tip', {}, `ช่วง ${range(q.r)} เก็บแถวแรกที่เจอ ลบแถวที่เหมือนกันในคอลัมน์ที่เลือก`), c.n, h('label.ck', {}, head, 'แถวแรกเป็นหัวตาราง')), GO('ลบค่าซ้ำ'))) return this.focus();
    if (!c.get().length) return toast('เลือกอย่างน้อยหนึ่งคอลัมน์'); this.say('dedup', { cols: c.get(), head: head.checked }, q.r, ([g, k]) => g ? `ลบแล้ว ${g.toLocaleString()} แถว เหลือ ${k.toLocaleString()} แถว` : 'ไม่มีแถวที่ซ้ำกัน');
  },
  async validBox() {
    const [r, c] = this.act, d = this.ruleAt(r, c) || {}, f1 = d.kind === 'list' ? d.f1.replace(/^"|"$/g, '') : d.f1 || '', val = x => d.kind === 'date' && num(x) ? J(this.b.ask('fmt', this.s, [1, 1, 1, 1], JSON.stringify([num(x), TH + 'd/m/yyyy']))) : x || '';
    const kind = select([['none', 'อะไรก็ได้'], ['list', 'รายการให้เลือก'], ['whole', 'จำนวนเต็ม'], ['decimal', 'ตัวเลข'], ['date', 'วันที่'], ['time', 'เวลา'], ['textLength', 'ความยาวข้อความ'], ['custom', 'สูตรกำหนดเอง']], d.kind || 'list'), op = select([['between', 'ระหว่าง'], ['notBetween', 'ไม่อยู่ระหว่าง'], ['equal', 'เท่ากับ'], ['notEqual', 'ไม่เท่ากับ'], ['greaterThan', 'มากกว่า'], ['lessThan', 'น้อยกว่า'], ['greaterThanOrEqual', 'มากกว่าหรือเท่ากับ'], ['lessThanOrEqual', 'น้อยกว่าหรือเท่ากับ']], d.op || 'between');
    const list = h('textarea.f', { rows: 4, value: d.kind === 'list' ? (d.f1.startsWith('"') ? f1.split(',').join('\n') : '=' + f1) : '', placeholder: 'บรรทัดละหนึ่งค่า หรือ =$A$1:$A$20' }), a = input(d.kind === 'custom' ? '=' + f1 : val(f1)), b2 = input(val(d.f2)), sty = select([['stop', 'ไม่ให้กรอก'], ['warning', 'เตือน แต่ให้เลือก'], ['information', 'แจ้งให้ทราบ']], d.style || 'stop'), et = input(d.emsg || '', { placeholder: 'เช่น เลือกจากรายการเท่านั้น' }), pt = input(d.pmsg || '', { placeholder: 'ขึ้นเมื่อเลือกช่องนี้' });
    const rl = field('รายการ', list), ro = field('เงื่อนไข', op), ra = field('ค่า', h('div.two', {}, a, b2)), tip = h('p.tip', {}, 'สูตรต้องได้ผลเป็นจริงจึงจะรับค่า เช่น =COUNTIF($A:$A,A1)=1 กันค่าซ้ำ'), upd = () => { const k = kind.value; rl.hidden = k !== 'list'; ro.hidden = ['none', 'list', 'custom'].includes(k); ra.hidden = ['none', 'list'].includes(k); b2.hidden = k === 'custom' || !/etween/.test(op.value); tip.hidden = k !== 'custom'; }; kind.onchange = op.onchange = upd; upd();
    const R = this.range, ans = await dialog('ตรวจข้อมูลที่กรอก', h('div', {}, h('p.tip', {}, 'ใช้กับ ' + range(this.tight())), field('ให้กรอก', kind), rl, ro, ra, tip, field('ถ้ากรอกผิด', sty), field('ข้อความเตือน', et), field('คำแนะนำ', pt)), GO('ใช้')); if (!ans) return this.focus();
    if (kind.value === 'none' && !pt.value.trim()) return this.do('dv_del', null, R);
    this.do('dv_set', { kind: kind.value, op: op.value, f1: kind.value === 'list' ? list.value.trim() : a.value.trim(), f2: b2.value.trim(), blank: true, drop: true, style: sty.value, err: true, etitle: d.etitle || '', emsg: et.value.trim(), ptitle: d.ptitle || '', pmsg: pt.value.trim() }, R);
  },
  findInvalid() { const l = J(this.b.ask('invalid', this.s, [1, 1, 1, 1], 'null')); if (!l.length) return toast('ทุกช่องตรงตามเงื่อนไข'); this.hits = l.map(([r, c]) => [this.s, r, c]); this.go(...l[0]); toast(`พบ ${l.length} ช่องที่ผิดเงื่อนไข ระบายสีเหลืองไว้ให้`); },
  async goalBox() {
    const v = await form('หาค่าเป้าหมาย', [['f', 'ช่องสูตร', 'text', ref(...this.act)], ['value', 'ให้ได้ค่า', 'text', '', { first: true }], ['by', 'โดยเปลี่ยนช่อง', 'text', '', { hint: 'เช่น B2' }], h('p.tip', {}, 'โปรแกรมจะลองเปลี่ยนค่าในช่องนั้นจนสูตรได้ผลตามเป้า')], GO('หาค่า')); if (!v) return this.focus();
    const f = this.parse(v.f), by = this.parse(v.by), n = num(v.value); if (!f || !by || n == null) return toast('ใส่ช่องและตัวเลขให้ครบ', true); this.say('goal', { by: [by[0], by[1]], value: n }, [f[0], f[1], f[0], f[1]], x => `${v.by.toUpperCase()} ควรเป็น ${(+x).toLocaleString(undefined, { maximumFractionDigits: 6 })}`);
  },
  group(rows, un) { const R = this.tight(); this.do(un ? 'ungroup' : 'group', rows, R); },
  async subtotalBox() {
    const q = J(this.b.ask('heads', this.s, this.tight(), 'null')); if (!q.head) return toast('เลือกตารางที่มีหัวตารางก่อน'); const name = ([c, t]) => [c, t || 'คอลัมน์ ' + colName(c)], by = select(q.cols.map(name), String(this.a[1])), fn = select([['9', 'ผลรวม'], ['3', 'จำนวน'], ['1', 'ค่าเฉลี่ย'], ['4', 'มากสุด'], ['5', 'น้อยสุด']], '9'), c = checks(q.cols.map(name), i => q.cols.find(x => x[0] === i)[2]);
    const a = await dialog('ผลรวมย่อย', h('div', {}, field('เมื่อค่านี้เปลี่ยน', by), field('ให้คำนวณ', fn), h('div.mh', {}, 'ของคอลัมน์'), c.n, h('p.tip', {}, 'ข้อมูลควรเรียงตามคอลัมน์แรกที่เลือกไว้ก่อน')), [['ลบผลรวมย่อย', 'del'], ...GO('ใช้')]); if (!a) return this.focus();
    if (a === 'del') this.do('subtotal_del', null, q.r); else this.do('subtotal', { by: +by.value, fn: +fn.value, cols: c.get() }, q.r);
  },
  async pivotBox() {
    const q = J(this.b.ask('heads', this.s, this.tight(), 'null')); if (!q.head) return toast('เลือกช่องในตารางที่มีหัวตารางก่อน'); const name = ([c, t]) => [c, t || 'คอลัมน์ ' + colName(c)], text = q.cols.filter(c => !c[2]), nums = q.cols.filter(c => c[2]);
    const v = await form('ตารางสรุป', [['r1', 'แยกแถวตาม', 'sel', (text[0] || q.cols[0])[0], { opts: q.cols.map(name) }], ['r2', 'แล้วแยกตาม', 'sel', '', { opts: [['', 'ไม่แยกต่อ'], ...q.cols.map(name)] }], ['col', 'แยกคอลัมน์ตาม', 'sel', '', { opts: [['', 'ไม่แยก'], ...q.cols.map(name)] }], ['val', 'ค่าที่สรุป', 'sel', (nums[0] || q.cols.at(-1))[0], { opts: q.cols.map(name) }], ['fn', 'วิธีสรุป', 'sel', nums.length ? 'SUM' : 'COUNT', { opts: [['SUM', 'ผลรวม'], ['COUNT', 'จำนวน'], ['AVERAGE', 'ค่าเฉลี่ย'], ['MAX', 'มากสุด'], ['MIN', 'น้อยสุด']] }], h('p.tip', {}, `จาก ${range(q.r)} ผลอยู่ในแผ่นงานใหม่และเป็นสูตร จึงเปลี่ยนตามเมื่อแก้ข้อมูล`)], GO('สร้าง')); if (!v) return this.focus();
    const i = this.do('pivot', { rows: [+v.r1, ...(v.r2 && v.r2 !== v.r1 ? [+v.r2] : [])], col: v.col ? +v.col : null, val: +v.val, fn: v.fn }, q.r); if (i !== undefined) this.tab(i);
  },

  // ---- review and view ----
  async protectBox() {
    if (this.info.sheets[this.s].locked) { const v = this.ex.protect ? await form('เลิกป้องกันแผ่นงาน', [['pw', 'รหัสผ่าน', 'text', '', { first: true }]], GO('เลิกป้องกัน')) : { pw: '' }; if (v) this.say('unprotect', v.pw, undefined, 'แก้ไขแผ่นงานได้แล้ว'); return this.focus(); }
    const pw = h('input.f', { type: 'password', autocomplete: 'new-password' }), pw2 = h('input.f', { type: 'password', autocomplete: 'new-password' }), c = checks([['formatCells', 'จัดรูปแบบช่อง'], ['formatColumns', 'ปรับคอลัมน์'], ['formatRows', 'ปรับแถว'], ['insertRows', 'แทรกแถว'], ['deleteRows', 'ลบแถว'], ['sort', 'เรียงข้อมูล'], ['autoFilter', 'ใช้ตัวกรอง'], ['objects', 'แก้กราฟและรูป']], () => false);
    for (;;) { if (!await dialog('ป้องกันแผ่นงาน', h('div', {}, field('รหัสผ่าน', pw), field('พิมพ์ซ้ำ', pw2), h('p.tip', {}, 'ไม่ใส่ก็ได้ ถ้าใส่แล้วลืม จะปลดในโปรแกรมนี้ไม่ได้ การป้องกันนี้กันการแก้โดยไม่ตั้งใจ ไม่ได้เข้ารหัสไฟล์'), h('div.mh', {}, 'ยังให้ทำสิ่งนี้ได้'), c.n), GO('ป้องกัน'))) return this.focus(); if (pw.value === pw2.value) break; toast('รหัสผ่านสองช่องไม่ตรงกัน', true); }
    this.say('protect', { pw: pw.value, salt: [...crypto.getRandomValues(new Uint8Array(16))], allow: c.get() }, undefined, 'ป้องกันแผ่นงานแล้ว แก้ได้เฉพาะช่องที่ปลดล็อกไว้');
  },
  look(k) { this[k] = !this[k]; localStorage['sheet_' + k] = this[k] ? '1' : '0'; this.top.querySelector('.fx').hidden = !this.fxbar; this.sizes(); this.draw(); this.bar(); },
  zoomSel() { const R = this.tight(), w = (this.ox[Math.min(R[3], this.nc) + 1] - this.ox[R[1]]) / this.zoom, ht = (this.oy[Math.min(R[2], this.nr) + 1] - this.oy[R[0]]) / this.zoom, st = this.stage; this.setZoom(Math.min((st.clientWidth - this.HW - 30) / w, (st.clientHeight - this.HH - 30) / ht, 3)); st.scrollTo(this.ox[R[1]] - this.ox[this.fc + 1], this.oy[R[0]] - this.oy[this.fr + 1]); },
  freezeItems() { const f = this.info.sheets[this.s]; return [{ label: 'ตรึงแถวบนสุด', fn: () => this.do('freeze', null, [2, 1, 2, 1]) }, { label: 'ตรึงคอลัมน์แรก', fn: () => this.do('freeze', null, [1, 2, 1, 2]) }, { label: `ตรึงเหนือและซ้ายของ ${ref(...this.a)}`, off: this.a.join() === '1,1', fn: () => this.do('freeze', null, [...this.a, ...this.a]) }, { label: 'เลิกตรึง', off: !f.frozen[0] && !f.frozen[1], fn: () => this.do('unfreeze') }]; },

  // ---- Thai ----
  baht() { const [r, c] = this.a; this.put(r, c + 1, `=BAHTTEXT(${ref(r, c)})`); this.go(r, c + 1); this.focus(); },
  fixText(w) {
    const R = this.tight(), nc = R[3] - R[1] + 1, v = J(this.b.view(this.s, R, false)); let n = 0; if (v.cells.length > 200000) return toast('ช่วงใหญ่เกินไป เลือกให้เล็กลง', true);
    try { v.cells.forEach(([t, , isNum], i) => { if (!t || isNum && w === 'layout') return; const r = R[0] + (i / nc | 0), c = R[1] + i % nc, q = J(this.b.cell(this.s, r, c)).content; if (q.startsWith('=')) return; const o = K.thai_tool(w, q); if (o !== q) { this.b.input(this.s, r, c, w === 'thaidigits' ? "'" + o : o); n++; } }); } catch (e) { toast(errText(e), true); }
    if (n) this.refresh(); toast(n ? `แก้แล้ว ${n} ช่อง` : 'ไม่มีอะไรต้องแก้'); this.focus();
  },

  // ---- sheets ----
  sheetOp(n, i, v) { this.commit(); const keep = this.s; this.s = i; const o = this.do(n, v ?? null); this.s = Math.min(keep, this.info.sheets.length - 1); if (this.info.sheets[this.s].hidden) this.s = this.info.sheets.findIndex(s => !s.hidden); this.switched(); return o; },
  tabItems(i) {
    const S = this.info.sheets, vis = S.filter(s => !s.hidden).length;
    return [{ label: 'เปลี่ยนชื่อ', fn: () => this.rename(i) }, { label: 'ทำสำเนา', fn: () => this.do('dupsheet') }, { label: 'ย้ายไปซ้าย', off: !i, fn: () => this.moveSheet(i, i - 1) }, { label: 'ย้ายไปขวา', off: i === S.length - 1, fn: () => this.moveSheet(i, i + 1) }, { label: 'สีแท็บ', fn: () => colors(this.shs.children[S.slice(0, i).filter(s => !s.hidden).length], PALETTE, c => this.do('sheetcolor', c || ''), 'ไม่มีสี') }, { label: S[i].locked ? 'เลิกป้องกัน' : 'ป้องกันแผ่นงาน', ic: S[i].locked ? 'unlock' : 'lock', fn: () => this.protectBox() }, '-', { label: 'ซ่อน', off: vis < 2, fn: () => this.sheetOp('hidesheet', i) }, ...S.map((s, j) => s.hidden && { label: 'แสดง ' + s.name, fn: () => this.sheetOp('showsheet', j) }).filter(Boolean), '-', { label: 'ลบแผ่นงาน', ic: 'trash', off: vis < 2, fn: () => this.dropSheet(i) }];
  },
  moveSheet(i, j) { const id = this.info.sheets[this.s].id; this.commit(); try { this.b.op('movesheet', i, [1, 1, 1, 1], JSON.stringify(j)); } catch (e) { toast(errText(e), true); } this.pos.clear(); this.info = J(this.b.info()); this.s = this.info.sheets.findIndex(s => s.id === id); this.refresh(); this.focus(); },
  async dropSheet(i) { const s = this.info.sheets[i]; if (this.full_(i) && !await dialog(`ลบแผ่นงาน “${s.name}” ไหม`, h('p', {}, 'ข้อมูล กราฟ และรูปในแผ่นนี้จะหายไป กดเลิกทำเพื่อเอากลับมาได้'), [['ยกเลิก', null], ['ลบ', true, 'danger']])) return this.focus(); this.pos.clear(); this.sheetOp('delsheet', i); },
  full_(i) { const d = this.info.sheets[i].dim, e = i === this.s ? this.ex : J(this.b.extra(i)); return d[2] > 1 || d[3] > 1 || e.charts.length || e.pics.length || !!J(this.b.cell(i, 1, 1)).content; },
};
