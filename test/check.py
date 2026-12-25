"""Reads what Kradat saved with python-docx and openpyxl."""
import sys, zipfile
from docx import Document
import openpyxl
o = sys.argv[1]
a, b = Document(o + '/word.docx'), Document(o + '/word-out.docx')
ta, tb = [p.text for p in a.paragraphs], [p.text for p in b.paragraphs]
assert len(ta) == len(tb), (len(ta), len(tb))
diff = [(x, y) for x, y in zip(ta, tb) if x != y]
assert len(diff) == 3, diff
assert [p.style.name for p in a.paragraphs] == [p.style.name for p in b.paragraphs]
assert [c.text for r in a.tables[0].rows for c in r.cells] == [c.text for r in b.tables[0].rows for c in r.cells]
assert b.sections[0].header.paragraphs[0].text == 'หัวกระดาษของบริษัท' and len(b.inline_shapes) == 1
r = next(p for p in b.paragraphs if p.text.startswith('ข้อความปกติ')).runs
assert any(x.bold and str(x.font.color.rgb) == 'C80000' for x in r), [(x.text, x.bold) for x in r]
za, zb = zipfile.ZipFile(o + '/word.docx'), zipfile.ZipFile(o + '/word-out.docx')
assert set(za.namelist()) <= set(zb.namelist()), set(za.namelist()) - set(zb.namelist())
f, v = openpyxl.load_workbook(o + '/excel-out.xlsx'), openpyxl.load_workbook(o + '/excel-out.xlsx', data_only=True)
s, t = f['ยอดขาย'], v['ยอดขาย']
assert s['D2'].value == '=B2*C2' and t['D2'].value == 25000, (s['D2'].value, t['D2'].value)
assert s['D502'].value == '=SUM(D2:D501)' and s['F1'].value == '=VLOOKUP("สินค้า 3",A2:D501,2,FALSE)', s['F1'].value
assert t['F3'].value == 'สองหมื่นห้าพันบาทถ้วน', t['F3'].value
assert s['A1'].font.bold and s['A1'].fill.fgColor.rgb.endswith('1E7A4F') and s['C2'].number_format == '#,##0.00' and s['E2'].number_format == '[$-107041E]d mmm yyyy'
assert t['E2'].value.year == 2026 and s.freeze_panes == 'B2' and 'G1:H2' in [str(m) for m in s.merged_cells.ranges]
assert s['F3'].value == '=BAHTTEXT(D2)' and s.column_dimensions['A'].width == 24, s['F3'].value

# The document with everything of the Word-like tabs.
d = Document(o + '/full.docx'); z = zipfile.ZipFile(o + '/full.docx'); x = z.read('word/document.xml').decode()
assert d.paragraphs[0].style.name.lower() == 'heading 1', d.paragraphs[0].style.name
c = z.read('word/comments.xml').decode(); assert 'ช่วยดูตรงนี้' in c and 'w:author="ผู้ตรวจ"' in c and c.count('<w:comment ') == 1 and x.count('<w:commentReference') == 1, c
assert 'เชิงอรรถทดสอบ' in z.read('word/footnotes.xml').decode() and 'w:footnoteReference' in x
t = d.tables[0]; assert [k.text for k in t.rows[0].cells] == ['10', '20', '30'], [k.text for k in t.rows[0].cells]
assert 'SEQ ตารางที่' in x and '<m:oMath' in x and 'prst="roundRect"' in x and 'ในรูปร่าง' in x and 'w:pgBorders' in x
assert len(d.sections) == 2 and d.sections[1]._sectPr.find('.//{*}cols').get('{http://schemas.openxmlformats.org/wordprocessingml/2006/main}num') == '2'
assert 'หัวเอกสาร' in d.sections[0].header.paragraphs[0].text and any('PowerPlusWaterMark' in z.read(n).decode() for n in z.namelist() if 'header' in n)
assert x.count('<w:ins ') >= 1 and '<w:delText' in x and '<w:background w:color="FFFDF5"' in x
l = '\n'.join(p.text for p in Document(o + '/letters.docx').paragraphs)
assert all(n in l for n in ('สมชาย', 'สมหญิง', 'A & <B>')) and 'MERGEFIELD' not in zipfile.ZipFile(o + '/letters.docx').read('word/document.xml').decode(), l
y = zipfile.ZipFile(o + '/compared.docx').read('word/document.xml').decode()
assert 'สาม</w:delText>' in y and 'สี่</w:t>' in y and 'ผู้เทียบ' in y

# Workbooks with everything of the Excel-like tabs.
def rich(n): return openpyxl.load_workbook(o + n), zipfile.ZipFile(o + n)
from openpyxl.worksheet.formula import ArrayFormula
w0, _ = rich('/rich.xlsx'); w1, z1 = rich('/rich-same.xlsx'); a, b = w0.worksheets, w1.worksheets
kinds = lambda s: [type(c).__name__ for c in s._charts]
for p, q in zip(a, b):
    vals = lambda s: [[str(c.value).replace("'", '').replace('Sales[ยอด]', '$B$2:$B$6') for c in r] for r in s.iter_rows(max_row=p.max_row, max_col=p.max_column)]
    assert vals(p) == vals(q), (p.title, [x for x in zip(vals(p), vals(q)) if x[0] != x[1]])
    assert kinds(p) == kinds(q) and list(p.tables) == list(q.tables), (kinds(p), kinds(q))
    assert len(p.conditional_formatting) == len(q.conditional_formatting) and len(p.data_validations.dataValidation) == len(q.data_validations.dataValidation)
    assert p.protection.sheet == q.protection.sheet and p.protection.password == q.protection.password and p.print_title_rows == q.print_title_rows and p.print_area == q.print_area, (p.print_area, q.print_area)
assert len([n for n in z1.namelist() if 'media' in n]) == 1
s = b[0]; assert s['A2'].comment.text == 'ดูก่อน' and s['A2'].comment.author == 'สมชาย' and s.auto_filter.ref == 'A1:D21' and s.row_dimensions[3].hidden and s.sheet_properties.tabColor.rgb.endswith('1E7A4F')
assert s.page_setup.orientation == 'landscape' and int(s.page_setup.paperSize) == 8 and s.oddFooter.center.text == 'หน้า &P/&N' and 'ยอดทั้งหมด' in w1.defined_names
assert b[1].row_dimensions[3].outlineLevel == 1 and b[1]['D2'].value == '=SUM(ยอดทั้งหมด)'
w2, z2 = rich('/rich-new.xlsx'); s, t = w2.worksheets[:2]
assert kinds(s) == ['BarChart', 'LineChart', 'PieChart', 'ScatterChart'] and s._charts[0].barDir == 'bar' and kinds(t) == ['DoughnutChart', 'AreaChart', 'RadarChart'], (kinds(s), kinds(t))
assert s.protection.sheet and not s.protection.sort and s['B3'].comment.text == 'ใหม่' and t.tables['Sales'].totalsRowCount == 1 and t['B2'].alignment.textRotation == 45 and not t['B2'].protection.locked
assert any('SUBTOTAL' in str(c.value) for r in s.iter_rows() for c in r) and w2.worksheets[2].title == 'สรุป'
for z in (z1, z2):
    names = set(z.namelist()); assert len(names) == len(z.namelist())
    import re, posixpath
    from xml.dom import minidom
    for n in names:
        if n.endswith(('.xml', '.rels', '.vml')): minidom.parseString(z.read(n))
        if n.endswith('.rels'):
            base = posixpath.dirname(posixpath.dirname(n))
            for r in minidom.parseString(z.read(n)).getElementsByTagName('Relationship'):
                g = r.getAttribute('Target')
                if r.getAttribute('TargetMode') != 'External': assert (g[1:] if g.startswith('/') else posixpath.normpath(posixpath.join(base, g))) in names, (n, g)
    ct = z.read('[Content_Types].xml').decode(); over = re.findall('PartName="/([^"]+)"', ct); assert set(over) <= names and len(over) == len(set(over)), set(over) - names
    order = 'sheetPr dimension sheetViews sheetFormatPr cols sheetData sheetProtection autoFilter mergeCells conditionalFormatting dataValidations hyperlinks printOptions pageMargins pageSetup headerFooter rowBreaks colBreaks drawing legacyDrawing tableParts extLst'.split()
    for n in names:
        if re.match('xl/worksheets/sheet', n):
            k = [order.index(e.tagName) for e in minidom.parseString(z.read(n)).documentElement.childNodes if e.nodeType == 1]; assert k == sorted(k), (n, [order[i] for i in k])
print('ok')
