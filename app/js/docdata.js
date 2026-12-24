// Lists the document editor offers: fonts, papers, shapes, and ready-made looks.
export const CM = 72 / 2.54;
export const FONTS = ['TH Sarabun New', 'Angsana New', 'Cordia New', 'Tahoma', 'Laksaman', 'Norasi', 'Loma', 'Garuda', 'Noto Sans Thai', 'Calibri', 'Arial', 'Times New Roman', 'Courier New'];
export const SIZES = [8, 9, 10, 11, 12, 14, 16, 18, 20, 22, 24, 28, 32, 36, 48, 72];
export const STYLE_TH = { normal: 'เนื้อความ', title: 'ชื่อเรื่อง', 'heading 1': 'หัวข้อ 1', 'heading 2': 'หัวข้อ 2', 'heading 3': 'หัวข้อ 3', 'heading 4': 'หัวข้อ 4', quote: 'ข้อความยกมา', subtitle: 'ชื่อรอง', 'list paragraph': 'รายการ', caption: 'คำบรรยาย', header: 'หัวกระดาษ', footer: 'ท้ายกระดาษ', 'footnote text': 'ข้อความเชิงอรรถ' };
export const SYMBOLS = '฿ ๏ ๚ ๛ ฯ ๆ – — … • ◦ ▪ ■ □ ☐ ☑ ☒ ✓ ✗ ★ ☆ → ← ↑ ↓ ⇒ ± × ÷ ≈ ≠ ≤ ≥ ∞ √ ∑ π Ω µ ° ℃ ‰ ½ ¼ ¾ ² ³ ₂ € £ ¥ $ © ® ™ § ¶ “ ” ‘ ’ « » ☎ ✉'.split(' ');
export const PAPER = [['a4', 'A4 (21 × 29.7 ซม.)', 595.3, 841.9], ['a5', 'A5 (14.8 × 21 ซม.)', 419.5, 595.3], ['a3', 'A3 (29.7 × 42 ซม.)', 841.9, 1190.6], ['b5', 'B5 (17.6 × 25 ซม.)', 498.9, 708.7], ['letter', 'Letter (8.5 × 11 นิ้ว)', 612, 792], ['legal', 'Legal (8.5 × 14 นิ้ว)', 612, 1008], ['f4', 'F4 (21.5 × 33 ซม.)', 609.5, 935.5]];
export const MARGINS = [['หนังสือราชการ', 2.5, 2, 2, 3], ['ปกติ', 2.54, 2.54, 2.54, 2.54], ['แคบ', 1.27, 1.27, 1.27, 1.27], ['ปานกลาง', 2.54, 1.91, 2.54, 1.91], ['กว้าง', 2.54, 5.08, 2.54, 5.08]];
export const THAI_DAYS = ['อาทิตย์', 'จันทร์', 'อังคาร', 'พุธ', 'พฤหัสบดี', 'ศุกร์', 'เสาร์'];
export const THAI_MONTHS = ['มกราคม', 'กุมภาพันธ์', 'มีนาคม', 'เมษายน', 'พฤษภาคม', 'มิถุนายน', 'กรกฎาคม', 'สิงหาคม', 'กันยายน', 'ตุลาคม', 'พฤศจิกายน', 'ธันวาคม'];

export const BULLETS = [[9001, '•'], [9011, '◦'], [9012, '▪'], [9013, '–'], [9014, '✓']];
export const NUMBERS = [[9002, '1.  2.  3.'], [9007, '(1)  (2)  (3)'], [9003, '๑.  ๒.  ๓.'], [9008, '(๑)  (๒)  (๓)'], [9004, 'ก.  ข.  ค.'], [9009, 'a)  b)  c)'], [9010, 'I.  II.  III.'], [9015, 'ข้อ ๑  ข้อ ๒'], [9016, 'ข้อ 1  ข้อ 2']];
export const LEVELS = [[9005, '1.   1.1   1.1.1'], [9006, '๑.   ๑.๑   ๑.๑.๑']];
export const UNDERLINES = [['single', 'เส้นเดียว', 'solid 1px'], ['double', 'เส้นคู่', 'double 3px'], ['thick', 'เส้นหนา', 'solid 2px'], ['dotted', 'จุด', 'dotted 2px'], ['dash', 'ขีดประ', 'dashed 1px'], ['wave', 'คลื่น', 'wavy 1px']];

export const SHAPES = [
  ['เส้น', ['line', 'arrow', 'arrow2']],
  ['รูปทรงพื้นฐาน', ['rect', 'roundRect', 'ellipse', 'triangle', 'rtTriangle', 'diamond', 'parallelogram', 'trapezoid', 'pentagon', 'hexagon', 'octagon', 'plus', 'heart', 'cloud', 'sun', 'moon', 'bracePair', 'bracketPair']],
  ['ลูกศร', ['rightArrow', 'leftArrow', 'upArrow', 'downArrow', 'leftRightArrow', 'upDownArrow', 'homePlate', 'chevron']],
  ['ผังงาน', ['flowChartProcess', 'flowChartDecision', 'flowChartTerminator', 'flowChartInputOutput', 'flowChartDocument', 'flowChartConnector']],
  ['ดาวและคำพูด', ['star4', 'star5', 'star6', 'star8', 'wedgeRectCallout', 'wedgeRoundRectCallout', 'wedgeEllipseCallout']],
];
export const SHAPE_TH = { line: 'เส้นตรง', arrow: 'เส้นมีหัวลูกศร', arrow2: 'เส้นหัวลูกศรสองด้าน', rect: 'สี่เหลี่ยม', roundRect: 'สี่เหลี่ยมมุมมน', ellipse: 'วงรี', triangle: 'สามเหลี่ยม', rtTriangle: 'สามเหลี่ยมมุมฉาก', diamond: 'ข้าวหลามตัด', parallelogram: 'สี่เหลี่ยมด้านขนาน', trapezoid: 'สี่เหลี่ยมคางหมู', pentagon: 'ห้าเหลี่ยม', hexagon: 'หกเหลี่ยม', octagon: 'แปดเหลี่ยม', plus: 'กากบาท', heart: 'หัวใจ', cloud: 'เมฆ', sun: 'พระอาทิตย์', moon: 'พระจันทร์', bracePair: 'วงเล็บปีกกาคู่', bracketPair: 'วงเล็บคู่', rightArrow: 'ลูกศรขวา', leftArrow: 'ลูกศรซ้าย', upArrow: 'ลูกศรขึ้น', downArrow: 'ลูกศรลง', leftRightArrow: 'ลูกศรซ้ายขวา', upDownArrow: 'ลูกศรขึ้นลง', homePlate: 'ป้ายชี้ทาง', chevron: 'บั้ง', flowChartProcess: 'กระบวนการ', flowChartDecision: 'การตัดสินใจ', flowChartTerminator: 'เริ่มหรือจบ', flowChartInputOutput: 'ข้อมูลเข้าออก', flowChartDocument: 'เอกสาร', flowChartConnector: 'จุดเชื่อม', star4: 'ดาว 4 แฉก', star5: 'ดาว 5 แฉก', star6: 'ดาว 6 แฉก', star8: 'ดาว 8 แฉก', wedgeRectCallout: 'กล่องคำพูดเหลี่ยม', wedgeRoundRectCallout: 'กล่องคำพูดมุมมน', wedgeEllipseCallout: 'กล่องคำพูดวงรี' };
export const TEXTBOX = [
  ['กล่องมีเส้น', { fill: 'FFFFFF', line: '404040', lw: .75 }], ['ไม่มีเส้น', { fill: null, line: null }], ['กล่องเน้น', { fill: 'E8EEFB', line: null }],
  ['กล่องเข้ม', { fill: '1F3F8F', line: null, ts: { color: 'FFFFFF' } }], ['คำพูดเด่น', { fill: null, line: null, align: 'center', ts: { i: true, size: 20, color: '1F3F8F' } }], ['หมายเหตุ', { fill: 'FFF6D6', line: 'D9A400', lw: .75 }],
];
export const WORDART = [['1F3F8F', 0], ['C00000', 0], ['1E7A4F', 0], ['E36C0A', 0], ['7030A0', 0], ['000000', 0], ['FFFFFF', '1F3F8F'], ['FFFFFF', 'C00000']];
export const EQUATIONS = [['สูตรกำลังสอง', 'x=(-b±√(b^2-4ac))/(2a)'], ['พีทาโกรัส', 'a^2+b^2=c^2'], ['พื้นที่วงกลม', 'A=πr^2'], ['ดอกเบี้ยทบต้น', 'A=P(1+r/n)^(nt)'], ['ค่าเฉลี่ย', 'x=(x_1+x_2+x_3)/n'], ['ความเร็ว', 'v=Δs/Δt'], ['พลังงาน', 'E=mc^2'], ['ผลรวม', '∑_(i=1)^n i=(n(n+1))/2']];
export const MATH_SIGNS = '√ ^ _ / ± × ÷ ≤ ≥ ≠ ≈ ∞ ∑ ∫ π θ α β Δ λ µ σ Ω → °'.split(' ');
export const WATERMARKS = ['ลับ', 'ลับมาก', 'ด่วนที่สุด', 'ร่าง', 'สำเนา', 'ห้ามทำสำเนา', 'ตัวอย่าง'];
export const PAGE_COLORS = ['#ffffff', '#fffdf5', '#fff8e1', '#fdf0e6', '#fdecef', '#f3edfb', '#eaf1fb', '#e6f5f5', '#eaf6ec', '#f2f2f2', '#d9d9d9', '#fff2a8', '#1f2937', '#1f3f8f', '#14532d', '#7a1f1f'];

/** Colour sets for headings: name, main, second, light. */
export const THEMES = [['น้ำเงินหมึก', '1F3F8F', '3B66C4', 'E8EEFB'], ['เขียวใบไม้', '1E6B45', '2F8F60', 'E6F4EC'], ['แดงชาด', '9B1C1C', 'C24141', 'FBEAEA'], ['ม่วงมังคุด', '5B2A86', '7E4DB0', 'F2EAFA'], ['ส้มอิฐ', '9A4A12', 'C4681F', 'FCEFE3'], ['น้ำทะเล', '0F5E6E', '1C8296', 'E3F3F6'], ['เทากราไฟต์', '2F3640', '5A6472', 'ECEEF1'], ['ขาวดำ', '000000', '000000', 'F2F2F2']];

const heads = (one, two, three, title) => [{ name: 'Title', ...title }, { name: 'heading 1', ...one }, { name: 'heading 2', ...two }, { name: 'heading 3', ...three }];
/** Looks for the whole document. `m`, `s`, `l` stand for the colours of the chosen theme. */
export const STYLE_SETS = [
  ['เรียบง่าย', ([, m, s]) => heads({ text: { size: 20, b: true, color: m }, para: { before: 18, after: 6, border: null, shade: null, align: 'left' } }, { text: { size: 17, b: true, color: s }, para: { before: 12, after: 4, border: null, shade: null } }, { text: { size: 16, b: true, color: '333333' }, para: { before: 10, after: 2, border: null } }, { text: { size: 30, b: true, color: m }, para: { after: 10, align: 'left', border: null, shade: null } })],
  ['หนังสือราชการ', () => [{ name: 'Normal', text: { font: 'TH Sarabun New', size: 16 }, para: { line: 1, after: 0 } }, ...heads({ text: { font: 'TH Sarabun New', size: 18, b: true, color: '000000' }, para: { before: 12, after: 6, border: null, shade: null, align: 'left' } }, { text: { font: 'TH Sarabun New', size: 16, b: true, color: '000000' }, para: { before: 6, after: 0, border: null, shade: null } }, { text: { font: 'TH Sarabun New', size: 16, b: true, color: '000000' }, para: { before: 6, after: 0, border: null } }, { text: { font: 'TH Sarabun New', size: 24, b: true, color: '000000' }, para: { after: 12, align: 'center', border: null, shade: null } })]],
  ['มีเส้นคั่น', ([, m, s]) => heads({ text: { size: 20, b: true, color: m }, para: { before: 18, after: 8, shade: null, align: 'left', border: { kind: 'bottom', style: 'single', w: 1, color: m } } }, { text: { size: 17, b: true, color: s }, para: { before: 12, after: 4, shade: null, border: null } }, { text: { size: 16, b: true, color: s }, para: { before: 10, after: 2, border: null } }, { text: { size: 32, b: true, color: m }, para: { after: 14, align: 'left', shade: null, border: { kind: 'topbottom', style: 'single', w: 1.5, color: m } } })],
  ['แถบสี', ([, m, s, l]) => heads({ text: { size: 18, b: true, color: 'FFFFFF' }, para: { before: 18, after: 8, shade: m, border: null, align: 'left' } }, { text: { size: 16, b: true, color: m }, para: { before: 12, after: 6, shade: l, border: null } }, { text: { size: 16, b: true, color: s }, para: { before: 10, after: 2, border: null } }, { text: { size: 30, b: true, color: m }, para: { after: 12, align: 'center', border: null, shade: null } })],
  ['กลางหน้า', ([, m, s]) => heads({ text: { size: 20, b: true, color: m }, para: { before: 20, after: 8, align: 'center', shade: null, border: null } }, { text: { size: 17, b: false, color: s }, para: { before: 12, after: 4, align: 'center', shade: null, border: null } }, { text: { size: 16, b: true, color: s }, para: { before: 10, after: 2, border: null } }, { text: { size: 34, b: false, color: m }, para: { after: 16, align: 'center', shade: null, border: { kind: 'bottom', style: 'double', w: .75, color: m } } })],
];
export const SPACINGS = [['ไม่เว้นระหว่างย่อหน้า', 1, 0], ['กระชับ', 1, 4], ['พอดี', 1.15, 6], ['โปร่ง', 1.3, 8], ['สบายตา', 1.5, 10], ['สองเท่า', 2, 8]];

const T = (head, ink, band, line, rules, more) => ({ head, ink, band, line, ...(rules && { rules }), ...more });
export const TABLE_STYLES = [
  ['เส้นตาราง', T(null, null, null, '000000')], ['เส้นบาง', T(null, null, null, 'BFBFBF')],
  ...THEMES.slice(0, 7).flatMap(([n, m, s, l]) => [[`หัวเข้ม ${n}`, T(m, 'FFFFFF', l, m + '')], [`เส้นนอน ${n}`, T(null, m, null, s, 'h')]]),
];

/** Cover pages: [name, (page width, height, {title, sub, by, date}, colours) -> {bands, paras}] */
const line = (t, size, color, o = {}, r = {}) => ({ t: [[t, { size, color, ...r }]], ...o });
export const COVERS = [
  ['แถบบน', (w, h, v, [, m, s]) => ({ bands: [{ color: m, y: 0, h: h * .42 }, { color: s, y: h * .42, h: 8 }], paras: [line(v.title, 38, 'FFFFFF', { before: h * .1, line: 1 }, { b: true }), line(v.sub, 20, 'FFFFFF', { after: h * .3 }), line(v.by, 18, m, {}, { b: true }), line(v.date, 16, '404040')] })],
  ['แถบข้าง', (w, h, v, [, m, , l]) => ({ bands: [{ color: l, x: 0, y: 0, w: w * .32, h }, { color: m, x: 0, y: 0, w: 22, h }], paras: [line(v.title, 36, m, { before: h * .24, left: w * .24, line: 1 }, { b: true }), line(v.sub, 20, '404040', { left: w * .24, after: h * .28 }), line(v.by, 18, '202020', { left: w * .24 }, { b: true }), line(v.date, 16, '404040', { left: w * .24 })] })],
  ['เส้นคู่', (w, h, v, [, m, s]) => ({ bands: [{ color: m, x: w * .2, y: h * .27, w: w * .6, h: 2 }, { color: s, x: w * .2, y: h * .51, w: w * .6, h: 2 }], paras: [line(v.title, 34, m, { align: 'center', before: h * .22, line: 1 }, { b: true }), line(v.sub, 20, '404040', { align: 'center', before: 6, after: h * .26 }), line(v.by, 18, '202020', { align: 'center' }), line(v.date, 16, '404040', { align: 'center' })] })],
  ['รายงานราชการ', (w, h, v) => ({ bands: [], paras: [line('รายงาน', 24, '000000', { align: 'center', before: h * .06, after: 6 }, { b: true }), line(v.title, 28, '000000', { align: 'center', after: 4, line: 1 }, { b: true }), line(v.sub, 20, '000000', { align: 'center', after: h * .22 }), line('โดย', 18, '000000', { align: 'center', after: 6 }), line(v.by, 20, '000000', { align: 'center', after: h * .22 }, { b: true }), line(v.date, 18, '000000', { align: 'center' })] })],
  ['ฐานสี', (w, h, v, [, m, s]) => ({ bands: [{ color: m, y: h * .68, h: h * .32 }, { color: s, y: h * .665, h: 6 }], paras: [line(v.title, 38, m, { before: h * .16, line: 1 }, { b: true }), line(v.sub, 20, '404040', { after: h * .33 }), line(v.by, 20, 'FFFFFF', {}, { b: true }), line(v.date, 16, 'FFFFFF')] })],
];
