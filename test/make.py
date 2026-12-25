"""Makes Word and Excel files with other libraries (python-docx, openpyxl), to test opening files Kradat did not write."""
import sys, datetime, struct, zlib
from docx import Document
from docx.shared import Pt, Cm, RGBColor
from docx.enum.text import WD_ALIGN_PARAGRAPH
import openpyxl
from openpyxl.styles import Font, PatternFill, Alignment, Border, Side
from openpyxl.chart import BarChart, Reference
out = sys.argv[1]

def png(p):
    w, h = 120, 60
    raw = b''.join(b'\0' + bytes(v for x in range(w) for v in (x * 2, y * 4, 160)) for y in range(h))
    c = lambda t, d: struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))
    open(p, 'wb').write(b'\x89PNG\r\n\x1a\n' + c(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0)) + c(b'IDAT', zlib.compress(raw)) + c(b'IEND', b''))
png(out + '/pic.png')

d = Document()
d.sections[0].header.paragraphs[0].text = 'หัวกระดาษของบริษัท'
d.sections[0].footer.paragraphs[0].text = 'ท้ายกระดาษ'
d.add_heading('รายงานประจำปี', 0)
d.add_heading('บทนำ', 1)
p = d.add_paragraph('ข้อความปกติ ')
r = p.add_run('ตัวหนาสีแดง'); r.bold = True; r.font.color.rgb = RGBColor(200, 0, 0)
r = p.add_run(' Mixed English'); r.italic = True; r.font.size = Pt(16)
for t in ['ข้อหนึ่ง', 'ข้อสอง']: d.add_paragraph(t, style='List Bullet')
for t in ['ลำดับแรก', 'ลำดับสอง']: d.add_paragraph(t, style='List Number')
d.add_picture(out + '/pic.png', width=Cm(5))
t = d.add_table(3, 3); t.style = 'Table Grid'
for i, row in enumerate(t.rows):
    for j, c in enumerate(row.cells): c.text = f'ช่อง {i+1},{j+1}'
t.cell(0, 0).merge(t.cell(0, 1))
q = d.add_paragraph('ชิดขวา'); q.alignment = WD_ALIGN_PARAGRAPH.RIGHT
d.add_page_break(); d.add_heading('หน้าสอง', 2)
for i in range(60): d.add_paragraph(f'ย่อหน้าที่ {i+1} ' + 'การทดสอบข้อความภาษาไทยที่ยาวพอจะตัดบรรทัดได้เองโดยไม่มีช่องว่าง' * 2)
d.save(out + '/word.docx')

b = openpyxl.Workbook(); s = b.active; s.title = 'ยอดขาย'
s.append(['สินค้า', 'จำนวน', 'ราคา', 'รวม', 'วันที่'])
for i in range(2, 502): s.append([f'สินค้า {i-1}', i, 12.5 * i, f'=B{i}*C{i}', datetime.date(2026, 12, 24)])
s['D502'] = '=SUM(D2:D501)'
s['F1'] = '=VLOOKUP("สินค้า 3",A2:D501,2,FALSE)'
s['F2'] = '=IF(B2>1,"มาก","น้อย")'
for c in s[1]: c.font = Font(bold=True, color='FFFFFF'); c.fill = PatternFill('solid', fgColor='1E7A4F'); c.alignment = Alignment(horizontal='center')
for r in range(2, 502): s[f'C{r}'].number_format = '#,##0.00'; s[f'E{r}'].number_format = '[$-107041E]d mmm yyyy'
s.merge_cells('G1:H2'); s['G1'] = 'ผสานช่อง'; s.column_dimensions['A'].width = 24; s.freeze_panes = 'B2'
b.create_sheet('แผ่นสอง')['A1'] = "='ยอดขาย'!D502"
b.save(out + '/excel.xlsx')
c = BarChart(); c.add_data(Reference(s, min_col=2, min_row=1, max_row=6)); s.add_chart(c, 'J2'); b.save(out + '/chart.xlsx')

# A workbook with everything of the Excel-like tabs, as another program writes it.
import datetime
from openpyxl.chart import LineChart, PieChart, ScatterChart, Series
from openpyxl.comments import Comment
from openpyxl.formatting.rule import CellIsRule, ColorScaleRule, DataBarRule, IconSetRule
from openpyxl.workbook.defined_name import DefinedName
from openpyxl.worksheet.datavalidation import DataValidation
from openpyxl.worksheet.table import Table, TableStyleInfo
b = openpyxl.Workbook(); s = b.active; s.title = 'แผ่นงาน1'
for r in [['สาขา', 'สินค้า', 'จำนวน', 'ราคา']] + [[['กรุงเทพ', 'เชียงใหม่', 'ขอนแก่น'][i % 3], f'สินค้า {i % 5}', i * 3 % 17, 10 + i] for i in range(20)]: s.append(r)
s.auto_filter.ref = 'A1:D21'; s.auto_filter.add_filter_column(0, ['กรุงเทพ'])
for r in range(2, 22):
    if s.cell(r, 1).value != 'กรุงเทพ': s.row_dimensions[r].hidden = True
s['A2'].comment = Comment('ดูก่อน', 'สมชาย')
v = DataValidation(type='list', formula1='"ใช่,ไม่ใช่"', allow_blank=True); v.error = 'เลือกจากรายการ'; v.add('F2:F20'); s.add_data_validation(v)
s.conditional_formatting.add('C2:C21', CellIsRule(operator='greaterThan', formula=['10'], fill=PatternFill('solid', bgColor='FFC7CE')))
s.conditional_formatting.add('D2:D21', DataBarRule('min', None, 'max', None, '638EC6'))
s.conditional_formatting.add('D2:D21', IconSetRule('3TrafficLights1', 'percent', [0, 33, 67]))
s.conditional_formatting.add('C2:C21', ColorScaleRule(start_type='min', start_color='F8696B', end_type='max', end_color='63BE7B'))
for i, (k, t) in enumerate([(BarChart, 'แท่ง'), (LineChart, 'เส้น'), (PieChart, 'วงกลม')]):
    c = k(); c.title = t; c.add_data(Reference(s, min_col=3, min_row=1, max_row=21), titles_from_data=True); c.set_categories(Reference(s, min_col=1, min_row=2, max_row=21)); s.add_chart(c, f'H{2 + i * 16}')
c = ScatterChart(); c.series.append(Series(Reference(s, min_col=4, min_row=2, max_row=21), Reference(s, min_col=3, min_row=2, max_row=21), title='จุด')); s.add_chart(c, 'R2')
s.page_setup.orientation = 'landscape'; s.page_setup.paperSize = 8; s.print_title_rows = '1:1'; s.print_area = 'A1:F21'; s.oddFooter.center.text = 'หน้า &P/&N'
s.sheet_properties.tabColor = '1E7A4F'
t = b.create_sheet('ตาราง'); t.append(['ชื่อ', 'ยอด'])
for i in range(5): t.append([f'คน {i}', i * 100])
t.add_table(Table(displayName='Sales', ref='A1:B6', tableStyleInfo=TableStyleInfo(name='TableStyleMedium9', showRowStripes=True)))
t['D1'] = '=SUM(แผ่นงาน1!C2:C21)'; t['D2'] = '=SUM(ยอดทั้งหมด)'; t['D3'] = '=SUM(Sales[ยอด])'
b.defined_names['ยอดทั้งหมด'] = DefinedName('ยอดทั้งหมด', attr_text="ตาราง!$B$2:$B$6")
t.row_dimensions.group(2, 4, outline_level=1); t.protection.sheet = True; t.protection.password = 'abc'
b.save(out + '/rich.xlsx')
# openpyxl's own pictures need Pillow, so this one is put in by hand.
import zipfile
z = zipfile.ZipFile(out + '/rich.xlsx'); f = {n: z.read(n) for n in z.namelist()}; z.close()
f['xl/media/image1.png'] = open(out + '/pic.png', 'rb').read()
k = 'xl/drawings/_rels/drawing1.xml.rels'; f[k] = f[k].replace(b'</Relationships>', b'<Relationship Id="rId9" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="/xl/media/image1.png"/></Relationships>')
k = 'xl/drawings/drawing1.xml'; f[k] = f[k].replace(b'</wsDr>', b'<oneCellAnchor><from><col>17</col><colOff>0</colOff><row>19</row><rowOff>0</rowOff></from><ext cx="1143000" cy="571500"/><pic><nvPicPr><cNvPr id="9" name="P" descr="x"/><cNvPicPr/></nvPicPr><blipFill><a:blip xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:embed="rId9"/></blipFill><spPr/></pic><clientData/></oneCellAnchor></wsDr>')
f['[Content_Types].xml'] = f['[Content_Types].xml'].replace(b'<Default ', b'<Default Extension="png" ContentType="image/png"/><Default ', 1)
with zipfile.ZipFile(out + '/rich.xlsx', 'w', zipfile.ZIP_DEFLATED) as z:
    for n, d in f.items(): z.writestr(n, d)
