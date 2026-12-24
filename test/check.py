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
print('ok')
