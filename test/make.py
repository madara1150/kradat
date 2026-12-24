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
