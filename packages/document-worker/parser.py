"""Deterministic original-question extraction. No network or generative models.

Evidence blocks are never discarded: unassigned blocks are returned for review.
All OCR-derived questions are restricted pending human verification.
"""
import base64
import csv
import io
import json
import os
import re
import shutil
import subprocess
import tempfile
import time
import zipfile
from pathlib import Path
from collections import Counter
from defusedxml import ElementTree as ET

MAX_BLOCKS = 50000
MAX_QUESTIONS = 2000
MAX_BYTES = 64 * 1024 * 1024
NS = {'w': 'http://schemas.openxmlformats.org/wordprocessingml/2006/main',
      'a': 'http://schemas.openxmlformats.org/drawingml/2006/main',
      'r': 'http://schemas.openxmlformats.org/officeDocument/2006/relationships'}
QSTART = re.compile(r'^\s*(?:第\s*)?(\d{1,5})\s*(?:[.．](?!\d)|[、:：)）]|题)\s*(.*)$')
OPT = re.compile(r'(?:^|\s)([A-Z])\s*[.．、:：)）]\s*|(?:^|\s{2,})([A-Z])\s+')
ANSWER = re.compile(r'^\s*(?:【|\[)?(?:参考|正确|标准)?答案(?:】|\])?\s*[:：]?\s*(.*)$')
ANALYSIS = re.compile(r'^\s*(?:【|\[)?(?:原解析|答案解析|解析)(?:】|\])?\s*[:：]?\s*(.*)$')
WRITTEN_SLOT = re.compile(r'(?<=[=＝])[ \t]*[（(]\s*([^（）()\n]+?)\s*[）)]')
WORD_SHORT_ANSWER = re.compile(r'^答\s*[:：]\s*(.+)$')
CHOICE_VALUE = r'[A-Z](?:[\s,，、]*[A-Z])*'
JUDGMENT_MARK = re.compile(r'[（(]\s*(对|错|√|×|正确|错误)\s*[）)]')
TEXTBOOK_PAGE = re.compile(r'P\.?\s*\d+(?:\s*[-–—~～]\s*\d+)?', re.I)
WORD_SUBQUESTION = re.compile(r'^【问题\s*(\d{1,5})】\s*(.*)$')
SHARED_PROMPT = re.compile(r'(?:回答|完成)(?:下列|以下|各)?(?:问题|各题|小题)|补充完整')
INLINE_CHOICE = re.compile(r'[（(]\s*(' + CHOICE_VALUE + r')\s*[）)]')
NUMBERED_BLANK = re.compile(
    r'_+[（(]\s*(\d{1,5})\s*[）)]\s*(' + CHOICE_VALUE + r')\s*_+'
    r'|[（(]\s*(\d{1,5})\s*[）)]\s*(' + CHOICE_VALUE + r')(?=\s*(?:[，。；、！？,.;!?]|$))'
    r'|[（(]\s*(\d{1,5})\s*(' + CHOICE_VALUE + r')?\s*[）)]'
)
SPACED_CHOICE = re.compile(r'(?<=\s{2})(' + CHOICE_VALUE + r')(?=\s{2,}[，。；！？,.;!?]|\s{2,}(?:用于|是|不))')
UNDERSCORED_CHOICE = re.compile(r'_+\s*(' + CHOICE_VALUE + r')\s*_+')
WORD_RANGE = re.compile(r'^(?:第\s*)?(\d{1,5})\s*[-–—~～－至到]\s*(\d{1,5})\s*(?:题(?:共用(?:题干|材料|选项))?)?\s*[、.．:：]?\s*$')
SUBQUESTION = re.compile(r'^[（(](\d{1,5})[）)]\s*(.*)$')
WORD_OPTION = re.compile(
    r'(?<![A-Za-z0-9._/＠@（(])([A-Z])\s*[.．、:：)）]\s*'
    r'|(?<!\S)[（(]([A-Z])[）)](?:\s+|(?=$))'
    r'|(?<!\S)([A-Z])\s+(?![\s.．、:：)）])'
)
BARE_WORD_OPTION = re.compile(r'(?:(?<=\s{2})|^)([A-Z])(?=\s|[\u3400-\u9fff])\s*')


class ParseFailure(Exception):
    pass


def check_zip(path):
    with zipfile.ZipFile(path) as z:
        entries = z.infolist()
        if len(entries) > 2048 or sum(x.file_size for x in entries) > MAX_BYTES:
            raise ParseFailure('文档展开后过大，请拆分文件。')
        if any(x.flag_bits & 1 for x in entries):
            raise ParseFailure('文件已加密，请解除密码保护。')


def ocr(image):
    import numpy as np
    from rapidocr_onnxruntime import RapidOCR
    if time.monotonic() - getattr(ocr, 'started', time.monotonic()) > 90:
        return [{'text': '[图片文字识别未完成，请对照原图]', 'box': [], 'confidence': 0.0}]
    if not hasattr(ocr, 'engine'):
        # A single worker handles one document at a time. Cap inference threads on larger hosts.
        cpu_count = getattr(os, 'process_cpu_count', os.cpu_count)() or 1
        ocr.engine = RapidOCR(intra_op_num_threads=min(6, cpu_count), inter_op_num_threads=1, max_side_len=1280)
    result, _ = ocr.engine(np.asarray(image.convert('RGB')))
    return [{'text': text, 'box': box, 'confidence': float(conf)}
            for box, text, conf in (result or [])]


def convert_doc(source, out):
    target = out / 'converted.docx'
    soffice = os.environ.get('BRUSH_SOFFICE') or shutil.which('soffice')
    if soffice:
        profile = out / 'lo-profile'
        user = profile / 'user'
        user.mkdir(parents=True)
        (user / 'registrymodifications.xcu').write_text('''<?xml version="1.0"?>
<oor:items xmlns:oor="http://openoffice.org/2001/registry"><item oor:path="/org.openoffice.Office.Common/Security/Scripting"><prop oor:name="MacroSecurityLevel" oor:op="fuse"><value>3</value></prop></item><item oor:path="/org.openoffice.Office.Writer/Content/Update"><prop oor:name="Link" oor:op="fuse"><value>0</value></prop></item></oor:items>''', encoding='utf-8')
        subprocess.run([soffice, '-env:UserInstallation=' + profile.as_uri(), '--headless',
                        '--convert-to', 'docx', '--outdir', str(out), str(source)],
                       stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                       stderr=subprocess.DEVNULL, timeout=90, check=True)
        converted = out / (source.stem + '.docx')
        if not converted.exists():
            raise ParseFailure('Word 转换失败或文件被加密。')
        return converted
    # Local Windows development fallback, explicit opt-in; never run user macros.
    if os.name == 'nt' and os.environ.get('BRUSH_ALLOW_WORD_COM') == '1':
        import pythoncom
        import win32com.client
        pythoncom.CoInitialize()
        app = None
        doc = None
        try:
            app = win32com.client.DispatchEx('Word.Application')
            app.Visible = False
            app.DisplayAlerts = 0
            app.AutomationSecurity = 3
            app.Options.UpdateLinksAtOpen = False
            doc = app.Documents.Open(str(source), ConfirmConversions=False, ReadOnly=True,
                                     AddToRecentFiles=False, PasswordDocument='__no_password__',
                                     WritePasswordDocument='__no_password__', NoEncodingDialog=True)
            doc.SaveAs2(str(target), FileFormat=16, AddToRecentFiles=False)
        finally:
            if doc is not None:
                doc.Close(False)
            if app is not None:
                app.Quit()
            pythoncom.CoUninitialize()
        return target
    raise ParseFailure('旧版 Word 转换服务未配置，请配置 LibreOffice 或转换为 DOCX 后上传。')


def document_blocks(path, out):
    check_zip(path)
    from PIL import Image
    blocks, images = [], []
    with zipfile.ZipFile(path) as z:
        root = ET.fromstring(z.read('word/document.xml'))
        parents = {child: parent for parent in root.iter() for child in parent}
        tables = root.findall('.//w:tbl', NS)
        numbering = ET.fromstring(z.read('word/numbering.xml')) if 'word/numbering.xml' in z.namelist() else None
        counts = {}
        rels = {}
        if 'word/_rels/document.xml.rels' in z.namelist():
            rels = {x.attrib['Id']: x.attrib.get('Target', '') for x in
                    ET.fromstring(z.read('word/_rels/document.xml.rels'))
                    if x.attrib.get('TargetMode') != 'External'}
        for index, p in enumerate(root.findall('.//w:body//w:p', NS), 1):
            location = {'kind': 'word', 'paragraph': index}
            ancestor = p
            while ancestor in parents:
                ancestor = parents[ancestor]
                if ancestor.tag == '{' + NS['w'] + '}tc':
                    row = parents.get(ancestor)
                    table = parents.get(row)
                    if table in tables:
                        location.update(table=tables.index(table)+1,
                                        row=list(table).index(row)+1,
                                        cell=list(row).index(ancestor)+1)
            indent = p.find('w:pPr/w:ind', NS)
            if indent is not None:
                left = indent.get('{' + NS['w'] + '}start') or indent.get('{' + NS['w'] + '}left')
                if left is not None:
                    location['indent'] = left
            # Word often stores several questions in one paragraph, separated
            # by line breaks or tabs. Preserve their reading order and spacing.
            pieces, red_pieces, marked_pieces = [], [], []
            for node in p.iter():
                if node.tag == '{' + NS['w'] + '}t':
                    value = node.text or ''
                    pieces.append(value)
                    run = parents.get(node)
                    color = run.find('w:rPr/w:color', NS) if run is not None else None
                    rgb = color.get('{' + NS['w'] + '}val', '').upper() if color is not None else ''
                    blank = re.sub(r'\S', ' ', value)
                    red_pieces.append(value if rgb in {'FF0000', 'C00000'} else blank)
                    highlight = run.find('w:rPr/w:highlight', NS) if run is not None else None
                    highlighted = highlight is not None and highlight.get('{' + NS['w'] + '}val') not in (None, 'none')
                    chromatic = bool(re.fullmatch(r'[0-9A-F]{6}', rgb)) and len({rgb[i:i+2] for i in (0, 2, 4)}) > 1
                    marked_pieces.append(value if highlighted or chromatic else blank)
                elif node.tag in ('{' + NS['w'] + '}br', '{' + NS['w'] + '}cr'):
                    pieces.append('\n')
                    red_pieces.append('\n')
                    marked_pieces.append('\n')
                elif node.tag == '{' + NS['w'] + '}tab':
                    pieces.append('\t')
                    red_pieces.append('\t')
                    marked_pieces.append('\t')
            text = ''.join(pieces)
            num = p.find('w:pPr/w:numPr/w:numId', NS)
            generated = False
            if num is not None and numbering is not None:
                key = num.attrib.get('{' + NS['w'] + '}val')
                level_node = p.find('w:pPr/w:numPr/w:ilvl', NS)
                level = level_node.attrib.get('{' + NS['w'] + '}val', '0') if level_node is not None else '0'
                num_node = numbering.find("w:num[@w:numId='" + key + "']/w:abstractNumId", NS)
                abstract = num_node.attrib.get('{' + NS['w'] + '}val') if num_node is not None else None
                definition = numbering.find("w:abstractNum[@w:abstractNumId='" + abstract + "']/w:lvl[@w:ilvl='" + level + "']", NS) if abstract else None
                if definition is not None:
                    fmt = definition.find('w:numFmt', NS)
                    start = definition.find('w:start', NS)
                    kind = fmt.attrib.get('{' + NS['w'] + '}val') if fmt is not None else ''
                    first = int(start.attrib.get('{' + NS['w'] + '}val', '1')) if start is not None else 1
                    count_key = (key, level)
                    counts[count_key] = counts.get(count_key, first - 1) + 1
                    if kind == 'decimal':
                        generated = True
                        text = str(counts[count_key]) + '. ' + text
                    elif kind in ('upperLetter', 'lowerLetter') and counts[count_key] <= 26:
                        text = chr((65 if kind == 'upperLetter' else 97) + counts[count_key] - 1) + '. ' + text
            ids = []
            style_node = p.find('w:pPr/w:pStyle', NS)
            style = style_node.get('{' + NS['w'] + '}val', '') if style_node is not None else ''
            red_lines = ''.join(red_pieces).splitlines()
            marked_lines = ''.join(marked_pieces).splitlines()
            for line_number, line in enumerate(text.splitlines(), 1):
                if line.strip():
                    blocks.append({'text': line, 'location': {**location, 'line': line_number},
                                   'images': ids, 'issues': []})
                    if line_number <= len(red_lines) and red_lines[line_number - 1].strip():
                        blocks[-1]['red_text'] = red_lines[line_number - 1].strip()
                    if line_number <= len(marked_lines) and marked_lines[line_number - 1].strip():
                        blocks[-1]['marked_text'] = marked_lines[line_number - 1].strip()
                    if generated and line_number == 1:
                        blocks[-1]['word_list_style'] = style
            refs = p.findall('.//a:blip', NS) + p.findall('.//{urn:schemas-microsoft-com:vml}imagedata')
            for blip in refs:
                rid = blip.attrib.get('{' + NS['r'] + '}embed') or blip.attrib.get('{' + NS['r'] + '}id')
                name = rels.get(rid, '')
                entry = 'word/' + name.lstrip('/')
                if entry not in z.namelist():
                    blocks.append({'text': '[图片无法读取]', 'location': location,
                                   'issues': ['图片缺失'], 'images': []})
                    continue
                with Image.open(io.BytesIO(z.read(entry))) as im:
                    if im.width * im.height > 16_000_000:
                        raise ParseFailure('图片分辨率过大，请缩小图片或拆分文件。')
                    im.load()
                    image = im.convert('RGB')
                buf = io.BytesIO()
                image.save(buf, format='PNG')
                if sum(len(x['data']) for x in images) + buf.tell()*4//3 > MAX_BYTES:
                    raise ParseFailure('文档图片总量过大，请拆分文件。')
                ident = 'image-' + str(len(images) + 1)
                images.append({'id': ident, 'media_type': 'image/png',
                               'data': base64.b64encode(buf.getvalue()).decode()})
                ids.append(ident)
                # Image text is evidence, never replace the image itself.
                for line in ocr(image):
                    blocks.append({'text': line['text'], 'location': {**location, 'box': line['box']},
                                   'issues': ['OCR 识别待核对', '图片对应关系待核对'], 'images': [ident]})
            if ids and not text.strip():
                blocks.append({'text': '[原文图片]', 'location': location, 'images': ids, 'issues': ['图片对应关系待核对']})
            elif not text.strip() and 'table' in location:
                blocks.append({'text': '', 'location': location, 'images': [], 'issues': []})
    return blocks, images


def pdf_blocks(path, out):
    from pypdf import PdfReader
    import pypdfium2 as pdfium
    reader = PdfReader(path)
    if reader.is_encrypted:
        raise ParseFailure('文件已加密，请解除密码保护。')
    if len(reader.pages) > 300:
        raise ParseFailure('PDF 超过 300 页，请拆分后导入。')
    blocks, images = [], []
    doc = pdfium.PdfDocument(str(path))
    for index, page in enumerate(reader.pages):
        # Keep a page image even for text pages: reliable source and missing-image fallback.
        pdf_page=doc[index]
        if pdf_page.get_width()*pdf_page.get_height()*2.25 > 16_000_000:
            raise ParseFailure('PDF 页面尺寸过大，请缩小页面。')
        rendered = pdf_page.render(scale=1.5).to_pil()
        buf = io.BytesIO()
        rendered.save(buf, format='PNG')
        if sum(len(x['data']) for x in images) + buf.tell()*4//3 > MAX_BYTES:
            raise ParseFailure('PDF 页面图片总量过大，请拆分文件。')
        ident = 'page-' + str(index + 1)
        images.append({'id': ident, 'media_type': 'image/png',
                       'data': base64.b64encode(buf.getvalue()).decode()})
        text = page.extract_text(extraction_mode='layout') or ''
        has_images = bool(page.get('/Resources', {}).get('/XObject'))
        # Mixed pages also need OCR; avoid duplicate evidence by using one reading stream.
        if len(text.strip()) < 20 or has_images:
            for line in ocr(rendered):
                blocks.append({'text': line['text'], 'location': {'kind': 'pdf', 'page': index + 1, 'box': line['box'], 'coordinate_space': 'page-image'},
                               'issues': ['OCR 识别待核对'] if line['confidence'] < 0.95 else [], 'images': [ident]})
        else:
            for ln, line in enumerate(text.splitlines(), 1):
                if line.strip():
                    blocks.append({'text': line, 'location': {'kind': 'pdf', 'page': index + 1, 'line': ln},
                                   'issues': ['PDF 阅读顺序待核对'], 'images': [ident]})
    doc.close()
    return blocks, images


ALIASES = {'stem': ['题干', '题目', '问题', '试题', 'stem', 'question'],
           'answer': ['答案', '正确答案', '参考答案', 'answer'],
           'analysis': ['解析', '原解析', '答案解析', 'analysis', 'explanation'],
           'chapter': ['章节', '分类', 'chapter'], 'type': ['题型', '类型', 'type']}


def detect_mapping(headers):
    mapping = {}
    for i, text in enumerate(headers):
        key = str(text).strip().lower()
        key = re.split(r'[（(]', key)[0].strip()
        for field, aliases in ALIASES.items():
            if key in aliases:
                mapping[field] = i
        opt = re.fullmatch(r'(?:选项)?([a-z])', key)
        if opt:
            mapping[opt[1].upper()] = i
    return mapping


def sheets(path):
    if path.suffix.lower() == '.csv':
        raw = path.read_bytes()
        for encoding in ('utf-8-sig', 'gb18030'):
            try:
                text = raw.decode(encoding)
                break
            except UnicodeDecodeError:
                pass
        else:
            raise ParseFailure('CSV 编码无法读取，请保存为 UTF-8。')
        if '\x00' in text:
            raise ParseFailure('CSV 内容无效。')
        try:
            dialect = csv.Sniffer().sniff(text[:8192], delimiters=',;\t')
        except csv.Error:
            dialect = csv.excel
        return [('CSV', list(csv.reader(io.StringIO(text), dialect)))], []
    if path.suffix.lower() == '.xls':
        import xlrd
        wb = xlrd.open_workbook(str(path))
        return [(s.name, [[str(x.value) if x.ctype != 0 else '' for x in s.row(i)]
                          for i in range(s.nrows)]) for s in wb.sheets()], ['旧版 Excel 图片需对照原文件核对']
    check_zip(path)
    import openpyxl
    wb = openpyxl.load_workbook(path, data_only=False, read_only=False, keep_links=False)
    warnings = []
    if any(s._images for s in wb):
        warnings.append('Excel 图片对应关系需对照原文件核对')
    # Read values as text, never evaluate a formula or follow an external link.
    result = [(s.title, [[str(c.value) if c.value is not None else '' for c in row]
                        for row in s.iter_rows()]) for s in wb]
    wb.close()
    return result, warnings


def blank_question(number, text, location, images=None, issues=None):
    return {'number': str(number), 'type': 'short_answer', 'stem': text, 'options': [],
            'answer': '', 'analysis': '', 'chapter': '', 'sources': [location],
            'images': list(images or []), 'issues': list(issues or [])}


def duplicate_question_key(question):
    answer = question['answer'].strip()
    if question['type'] == 'multi_choice':
        answer = ''.join(sorted(set(re.sub(r'[\s,，、;；]', '', answer).upper())))
    options = tuple((option['label'].strip(), option['text'].strip(),
                     json.dumps(option.get('table'), sort_keys=True))
                    for option in question['options'])
    return question['type'], question['stem'].strip(), options, answer


def finalize(questions):
    for q in questions:
        if q['options'] and q['type'] != 'true_false':
            word_blanks(q)
        if not q['answer'] and not (q.get('group') or q.get('blanks') or q['type'] == 'true_false'):
            inline = INLINE_CHOICE.findall(q['stem'])
            if len(inline) == 1:
                q['answer'] = inline[0]
                q['issues'].append('题内填写的答案需核对')
            elif len(inline) > 1:
                q['issues'].append('多处题内答案待核对')
        if q['type'] == 'true_false' and not q['answer']:
            marks = JUDGMENT_MARK.findall(q['stem'])
            if len(marks) == 1:
                q['answer'] = marks[0]
            elif len(marks) > 1:
                q['issues'].append('多处题内答案待核对')
        practice_stem(q)
        if not q['stem'].strip():
            q['issues'].append('题干缺失或子题关系待核对')
        if not q['answer'].strip():
            q['issues'].append('缺答案，待补充')
        letters = [o['label'] for o in q['options']]
        if len(set(letters)) != len(letters) or (letters and letters != list('ABCDEFGHIJKLMNOPQRSTUVWXYZ')[:len(letters)]):
            q['issues'].append('选项缺失或顺序异常')
        answer = re.sub(r'[\s,，、;；]', '', q['answer']).upper()
        if q['options']:
            values = [blank['answer'] for blank in q['blanks']] if q.get('blanks') else [q['answer']]
            if answer and any(set(re.sub(r'[\s,，、;；]', '', value).upper()) - set(letters)
                              for value in values):
                q['issues'].append('答案与选项匹配待核对')
            if q['type'] == 'short_answer':
                q['type'] = 'multi_choice' if len(answer) > 1 else 'single_choice'
        if q['type'] in ('single_choice', 'multi_choice') and (
                len(letters) < 2 or any(not o['text'] for o in q['options'])):
            q['issues'].append('选项缺失')
        if q['type'] == 'single_choice' and q['answer'] and len(answer) != 1:
            q['issues'].append('单选答案包含多个选项')
    keys = [duplicate_question_key(q) for q in questions]
    seen = Counter(keys)
    for q, key in zip(questions, keys):
        if seen[key] > 1:
            q['issues'].append('疑似重复')
        q['issues'] = list(dict.fromkeys(q['issues']))
        informational = {'题内填写的答案需核对', '无题号拆分待核对', 'PDF 阅读顺序待核对',
                         '逐空提取的题内答案需核对'}
        q['can_grade'] = (bool(q['answer'].strip()) and q['type'] != 'short_answer'
                          and not (set(q['issues']) - informational))
    if len(questions) > MAX_QUESTIONS:
        raise ParseFailure('候选题超过 2000 道，请拆分文件。')
    return questions


def table_questions(tables, mapping=None):
    questions, evidence, previews = [], [], []
    for sheet, rows in tables:
        if len(rows) > 50001 or any(len(r) > 128 for r in rows):
            raise ParseFailure('表格行列过多，请拆分文件。')
        nonempty = [(i, row) for i, row in enumerate(rows) if any(str(x).strip() for x in row)]
        if not nonempty:
            continue
        header = next(((i, r) for i, r in nonempty[:10] if 'stem' in detect_mapping(r)), nonempty[0])
        hi, headers = header
        fields = mapping if mapping else detect_mapping(headers)
        previews.append({'sheet': sheet, 'headers': headers, 'sample_rows': [r for _, r in nonempty if _ > hi][:3]})
        if 'stem' not in fields:
            continue
        for i, row in nonempty:
            if i <= hi:
                continue
            def cell(field):
                col = fields.get(field)
                return str(row[col]).strip() if col is not None and col < len(row) else ''
            loc = {'kind': 'table', 'sheet': sheet, 'row': i + 1}
            evidence.append({'text': json.dumps(row, ensure_ascii=False), 'location': loc, 'issues': [], 'images': []})
            if not cell('stem'):
                continue
            q = blank_question(len(questions) + 1, cell('stem'), loc)
            for k in ('answer', 'analysis', 'chapter'):
                q[k] = cell(k)
            q['options'] = [{'label': k, 'text': cell(k)} for k in 'ABCDEFGHIJKLMNOPQRSTUVWXYZ' if cell(k)]
            kind = cell('type')
            for value, words in {'single_choice': ['单选', '单项'], 'multi_choice': ['多选', '多项'], 'true_false': ['判断'], 'fill_blank': ['填空'], 'short_answer': ['简答', '问答', '解答', '计算']}.items():
                if kind == value or any(w in kind for w in words):
                    q['type'] = value
                    break
            if any(str(x).startswith('=') for x in row):
                q['issues'].append('含公式文本，未执行')
            questions.append(q)
    if any('stem' not in (mapping or detect_mapping(p['headers'])) for p in previews):
        return [], evidence, previews
    return finalize(questions), evidence, []


def unnumbered_questions(blocks):
    """Recover only explicit labelled sections; all inferred boundaries require review."""
    questions, loose, pending = [], [], []
    section, current, last_option_location = None, None, None

    def material(block):
        return block['text'].strip()

    def attach(q, block):
        if block['location'] not in q['sources']:
            q['sources'].append(block['location'])
        q['images'].extend(i for i in block.get('images', []) if i not in q['images'])
        q['issues'].extend(block.get('issues', []))

    def start(parts, kind):
        if not parts:
            return None
        q = blank_question(len(questions) + 1, '\n'.join(material(b) for b in parts),
                           parts[0]['location'], [], ['无题号拆分待核对'])
        q['type'] = kind
        q['chapter'] = section
        for b in parts:
            attach(q, b)
        return q

    for block in blocks:
        text = material(block)
        if not text:
            continue
        heading = re.fullmatch(r'[\[【](单选题|多选题|判断题)[\]】]', text)
        if heading:
            if pending:
                loose.extend(pending)
            pending = []
            section = heading.group(1)
            current = None
            last_option_location = None
            continue
        if section not in ('单选题', '多选题', '判断题'):
            loose.append(block)
            continue
        if section == '判断题':
            if not pending and questions and questions[-1]['type'] == 'true_false' and TEXTBOOK_PAGE.fullmatch(text):
                attach(questions[-1], block)
                questions[-1].setdefault('textbook_pages', []).append(text)
                continue
            pending.append(block)
            marks = JUDGMENT_MARK.findall(text)
            if marks:
                q = start(pending, 'true_false')
                if len(marks) == 1:
                    q['answer'] = marks[0]
                    q['issues'].append('题内填写的答案需核对')
                else:
                    q['issues'].append('多处题内答案待核对')
                questions.append(q)
                pending = []
            continue
        # A stem can contain "（ A ）"; only treat a line as options when
        # its first option label actually starts the line.
        options = list(OPT.finditer(text)) if re.match(r'^[A-Z]\s*[.．、:：)）]', text) else []
        first_label = (options[0][1] or options[0][2]) if options else None
        if (pending and current is not None and current['options'] and first_label
                and first_label != 'A'
                and ord(first_label) == ord(current['options'][-1]['label']) + 1):
            # A line between consecutive option labels is most likely a wrapped
            # option. Preserve its source and flag this inferred relationship.
            # Retain it as unassigned evidence as well: a missing A option or
            # unusual page layout can make this inference ambiguous.
            for fragment in pending:
                current['options'][-1]['text'] += '\n' + material(fragment)
                attach(current, fragment)
            current['issues'].append('跨行选项归属待核对')
            loose.extend(pending)
            pending = []
        if first_label == 'A' and pending:
            # PDF layout extraction retains blank lines. A contiguous run after
            # the last option, separated by a blank line from the next stem,
            # is evidence of an option wrapping before the next question.
            # Without both signals, keep the original conservative split.
            previous = last_option_location or {}
            prefix = 0
            for fragment in pending:
                loc = fragment.get('location', {})
                if (previous.get('kind') != 'pdf' or loc.get('kind') != 'pdf'
                        or previous.get('page') != loc.get('page')
                        or not isinstance(previous.get('line'), int)
                        or loc.get('line') != previous['line'] + 1):
                    break
                prefix += 1
                previous = loc
            if (current is not None and current['options'] and 0 < prefix < len(pending)
                    and pending[prefix]['location'].get('page') == previous.get('page')
                    and isinstance(pending[prefix]['location'].get('line'), int)
                    and pending[prefix]['location']['line'] > previous['line'] + 1):
                for fragment in pending[:prefix]:
                    current['options'][-1]['text'] += '\n' + material(fragment)
                    attach(current, fragment)
                current['issues'].append('跨行选项归属待核对')
                loose.extend(pending[:prefix])
                pending = pending[prefix:]
            current = start(pending, 'single_choice' if section == '单选题' else 'multi_choice')
            questions.append(current)
            pending = []
        if options and current is not None and not pending:
            attach(current, block)
            for n, option in enumerate(options):
                stop = options[n + 1].start() if n + 1 < len(options) else len(text)
                current['options'].append({'label': option[1] or option[2], 'text': text[option.end():stop].strip()})
            last_option_location = block['location']
        else:
            # A continuation after options is ambiguous with the next stem. Keep
            # it as evidence and flag the preceding item, never silently append.
            loc = block['location']
            previous = last_option_location or {}
            separated = (loc.get('kind') == previous.get('kind') == 'pdf'
                         and loc.get('page') == previous.get('page')
                         and isinstance(loc.get('line'), int)
                         and isinstance(previous.get('line'), int)
                         and loc['line'] > previous['line'] + 1)
            if current is not None and not pending and not separated:
                current['issues'].append('选项后文本与下一题边界待核对')
            pending.append(block)
    if pending:
        loose.extend(pending)
    return finalize(questions), loose


def word_options(value, existing, allow_brackets=True):
    markers = []
    expected = ord(existing[-1]['label']) + 1 if existing else ord('A')
    for match in WORD_OPTION.finditer(value):
        label = next(label for label in match.groups() if label)
        start = match.start()
        if match[2] and not allow_brackets:
            continue
        if match[3] and ((start and not value[start-2:start].isspace()) or ord(label) != expected):
            continue
        if start and value[:start].rstrip().endswith(('(', '（')):
            continue
        if start and not value[start - 1].isspace():
            # Recover a glued marker only inside an established option sequence.
            if not markers or ord(label) != expected or match[3]:
                continue
        markers.append((match, label))
        expected = ord(label) + 1
    if allow_brackets and (not markers or markers[0][0].start() > 0):
        bare = list(BARE_WORD_OPTION.finditer(value))
        expected_labels = [chr(expected + i) for i in range(len(bare))]
        if len(bare) >= 2 and bare[0].start() == 0 and [m[1] for m in bare] == expected_labels:
            markers = [(m, m[1]) for m in bare]
    options = []
    for index, (match, label) in enumerate(markers):
        stop = markers[index + 1][0].start() if index + 1 < len(markers) else len(value)
        options.append({'label': label, 'text': value[match.end():stop].strip()})
    return value[:markers[0][0].start()].strip() if markers else value, options


def word_table(blocks):
    rows = {}
    for block in blocks:
        location = block['location']
        rows.setdefault(location['row'], {}).setdefault(location['cell'], []).append(block['text'].strip())
    columns = range(min(cell for row in rows.values() for cell in row), max(cell for row in rows.values() for cell in row) + 1)
    return [['\n'.join(value for value in row.get(cell, []) if value) for cell in columns]
            for row in rows.values() if any(value for values in row.values() for value in values)]


def word_tables(blocks):
    tables = {}
    token_stream = []
    for block in blocks:
        table = block['location'].get('table')
        if table is None:
            token_stream.append(block)
        else:
            if table not in tables:
                tables[table] = []
                token_stream.append({'table_blocks': tables[table]})
            tables[table].append(block)
    return token_stream


def word_answer_slots(question):
    """Use the option set to distinguish written answer marks from surrounding text."""
    labels = {option['label'] for option in question['options']}
    if not labels:
        return []
    candidates = sorted((match for pattern in (INLINE_CHOICE, UNDERSCORED_CHOICE, SPACED_CHOICE)
                         for match in pattern.finditer(question['stem'])), key=lambda match: match.start())
    return [match for match in candidates if set(re.sub(r'[\s,，、]', '', match[1])) <= labels]


def practice_stem(question):
    stem = question['stem']
    if question['type'] == 'true_false':
        matches = list(JUDGMENT_MARK.finditer(stem))
    elif question.get('blanks'):
        return
    elif question['options']:
        matches = word_answer_slots(question)
        if not matches and question['answer']:
            matches = list(INLINE_CHOICE.finditer(stem))
    else:
        # A written value immediately following an equals sign is an explicit blank.
        matches = list(WRITTEN_SLOT.finditer(stem)) if question.get('group') and not question['answer'] else []
        if matches:
            question['blanks'] = [{'number': index, 'answer': match[1]}
                                  for index, match in enumerate(matches, 1)]
            question['answer'] = '；'.join(match[1] for match in matches)
            question['practice_stem'] = WRITTEN_SLOT.sub('（　）', stem)
            question['issues'].append('逐空提取的题内答案需核对')
        return
    if len(matches) > 1:
        question['practice_stem'] = ''.join(
            stem[start:end] + '（　）'
            for start, end in zip([0] + [m.end() for m in matches], [m.start() for m in matches])
        ) + stem[matches[-1].end():]
    if len(matches) == 1 and question['answer']:
        match = matches[0]
        normalized = re.sub(r'[\s,，、]', '', question['answer'])
        question['practice_stem'] = stem[:match.start()] + '（　）' + stem[match.end():]
        if re.sub(r'[\s,，、]', '', match[1]).upper() != normalized.upper():
            question['issues'].append('题内答案与参考答案不一致')


def add_evidence(question, block):
    question['sources'].append(block['location'])
    question['images'].extend(x for x in block.get('images', []) if x not in question['images'])
    question['issues'].extend(block.get('issues', []))


def finish_word_group(material, children, expected, warnings):
    missing = [number for number in expected if number not in children]
    if missing:
        warning = '组合题 ' + material['number'] + ' 缺少子题 ' + '、'.join(missing)
        warnings.append(warning)
        material['issues'].append(warning)
    stem = material['stem']
    numbered = {}
    for match in NUMBERED_BLANK.finditer(stem):
        number = str(int(match[1] or match[3] or match[5]))
        numbered.setdefault(number, []).append((match[2] or match[4] or match[6] or '', match.span()))
    ordered = list(children)
    inline = list(UNDERSCORED_CHOICE.finditer(stem)) if not numbered else []
    order_matches = (not numbered and ordered == [str(i) for i in range(1, len(ordered) + 1)]
                     and len(inline) == len(ordered))
    blank_spans = [span for number, slots in numbered.items()
                   for answer, span in slots if number in children or answer]
    if order_matches:
        blank_spans = [match.span() for match in inline]
    blank_spans.sort()
    # An image anchored to the first question after a shared prompt can serve the entire group.
    if children and not material['images'] and SHARED_PROMPT.search(stem):
        image_children = [child for child in children.values() if child['images']]
        if len(image_children) == 1:
            image_child = image_children[0]
            material['images'] = list(image_child['images'])
            for source in image_child['sources']:
                if 'line' not in source and source not in material['sources']:
                    material['sources'].append(source)
            material['issues'].append('共用图片归属待核对')
    for index, (number, child) in enumerate(children.items()):
        child['group'] = {'number': material['number'], 'sub_number': number, 'stem': stem}
        slots = numbered.get(number, [])
        if order_matches:
            slots = [(inline[index][1], inline[index].span())]
        if material['options'] and child['options']:
            child['issues'].append('共用选项归属待核对')
        if not child['options'] and material['options']:
            child['options'] = list(material['options'])
        if len(slots) == 1 and slots[0][0]:
            if not child['answer']:
                child['answer'] = slots[0][0]
                child['issues'].append('题内填写的答案需核对')
            elif child['answer'] != slots[0][0]:
                child['issues'].append('多个答案片段待核对')
        elif not child['answer']:
            own_answers = INLINE_CHOICE.findall(child['stem'])
            if len(own_answers) == 1:
                child['answer'] = own_answers[0]
                child['issues'].append('题内填写的答案需核对')
            elif len(own_answers) > 1:
                child['issues'].append('多处题内答案待核对')
        if not child['options'] and not child['answer'] and child['stem'].strip():
            child['issues'].append('作答内容与原题边界待核对')
        if len(slots) > 1 or (not slots and (not child['stem'].strip() or numbered)):
            child['issues'].append('组合题子题关系需核对')
        child['sources'] = list(material['sources']) + child['sources']
        child['images'] = list(dict.fromkeys(material['images'] + child['images']))
        child['issues'].extend(material['issues'])
        # Mask shared blanks in the practice stem. Original values remain in the group evidence.
        target = slots[0][1] if len(slots) == 1 else None
        view, offset = [], 0
        for start, end in blank_spans:
            view.append(stem[offset:start])
            view.append('（待答）' if (start, end) == target else '（　）')
            offset = end
        view.append(stem[offset:])
        display = ''.join(view)
        child['stem'] = '\n'.join(part for part in (display, '（子题 ' + number + '）', child['stem']) if part)


def word_blanks(question):
    if question.get('group') or question['answer']:
        return
    if question['type'] == 'fill_blank' and not question['options']:
        slots = list(re.finditer(r'_+([^_\n]+?)_+', question['stem']))
        if slots and all(slot[1].strip() for slot in slots):
            question['blanks'] = [{'number': i, 'answer': slot[1].strip()} for i, slot in enumerate(slots, 1)]
            question['answer'] = '；'.join(slot['answer'] for slot in question['blanks'])
            question['practice_stem'] = re.sub(r'_+([^_\n]+?)_+', '______', question['stem'])
            return
    matches = (word_answer_slots(question) if question['options'] else
               list(UNDERSCORED_CHOICE.finditer(question['stem'])))
    if len(matches) == 1 and question['options']:
        question['answer'] = matches[0][1]
        question['issues'].append('题内填写的答案需核对')
    elif len(matches) > 1:
        question['blanks'] = [{'number': index, 'answer': match[1]}
                              for index, match in enumerate(matches, 1)]
        question['answer'] = '；'.join(match[1] for match in matches)
        result, offset = [], 0
        for index, match in enumerate(matches, 1):
            result.extend((question['stem'][offset:match.start()], f'（空 {index}）'))
            offset = match.end()
        question['practice_stem'] = ''.join(result) + question['stem'][offset:]
        question['type'] = 'fill_blank'
        question['issues'].append('逐空提取的题内答案需核对')


WORD_ORDER_STEP = re.compile(r'^[（(]?(\d{1,2})(?:[）)]\s*[、.．]?|[、.．])\s*\D')
WORD_ORDER_OPTION = re.compile(r'^A\s*[.．、:：)]\s*(?:[（(]\s*\d+\s*[）)]|\d+\s*[-→>])')
WORD_TRUTH = re.compile(r'(?:[（(]\s*)?(正确|错误|对|错|√|×)(?:\s*[）)])?')


def word_order_steps(blocks):
    steps = set()
    for end, block in enumerate(blocks):
        if not WORD_ORDER_OPTION.match(block.get('text', '').strip()):
            continue
        start = end
        while start and WORD_ORDER_STEP.match(blocks[start - 1].get('text', '').strip()):
            line = blocks[start - 1]['text'].strip()
            if WORD_ORDER_STEP.match(line)[1] == '1':
                start -= 1
                break
            start -= 1
        lines = [item['text'].strip() for item in blocks[start:end]]
        numbers = [int(WORD_ORDER_STEP.match(line)[1]) for line in lines]
        inline = len(lines) == 1 and re.search(r'(?:^|\s)2[、.．]', lines[0])
        if numbers == list(range(1, len(lines) + 1)) and (len(lines) > 1 or inline):
            steps.update(range(start, end))
    return steps


def text_questions(blocks, *, word=False, warnings=None):
    questions, loose, current = [], [], None
    section = ''
    answer_section = False
    centralized = []
    shared = None
    children, expected = {}, []
    skipping_duplicate = False
    answer_continuation = False
    empty_options = []
    fill_heading = None
    warnings = [] if warnings is None else warnings

    def close_group():
        nonlocal shared, children, expected, skipping_duplicate
        if word and shared is not None:
            finish_word_group(shared, children, expected, warnings)
            if not children and (shared['stem'] or shared['options']):
                shared['issues'].append('组合题子题关系需核对')
                questions.append(shared)
        shared, children, expected = None, {}, []
        skipping_duplicate = False

    def add_fill_table(table_blocks, heading, *, heading_after=False):
        first = table_blocks[0]
        q = blank_question(len(questions) + 1, '填表', heading['location'])
        q['type'], q['chapter'] = 'fill_blank', heading['text'].strip()
        rows = word_table(table_blocks)
        q['table'] = {'rows': rows}
        blank_cells = [{'row': row_index, 'column': col_index}
                       for row_index, row in enumerate(rows, 1)
                       for col_index, cell in enumerate(row, 1)
                       if not cell.strip() or re.fullmatch(r'[_＿]{2,}', cell.strip())]
        if blank_cells:
            q['table']['blanks'] = blank_cells
        if heading_after:
            q['sources'] = [first['location'], heading['location']]
        for item in table_blocks:
            add_evidence(q, item)
        q['issues'].append('填表的待填单元格与原答案待核对' if blank_cells else '原表已填写，待填单元格无法确认')
        questions.append(q)

    numbered_blocks = word_tables(blocks) if word else blocks
    order_steps = word_order_steps(numbered_blocks) if word else set()
    styled_word_lists = word and any(b.get('word_list_style') not in (None, '', 'Normal') for b in blocks)
    project_context = []
    for index, block in enumerate(numbered_blocks):
        if word and 'table_blocks' in block:
            table_blocks = block['table_blocks']
            following = numbered_blocks[index+1] if index+1 < len(numbered_blocks) else {}
            following_text = following.get('text', '').strip()
            if fill_heading or (not empty_options and re.fullmatch(r'[一二三四五六七八九十]+[、.．]\s*填表[：:]?', following_text)):
                add_fill_table(table_blocks, fill_heading or following, heading_after=not fill_heading)
                current = None
                empty_options = []
                answer_continuation = False
                continue
            if current and empty_options:
                option = empty_options.pop(0)
                option['table'] = {'rows': word_table(table_blocks)}
                option['text'] = '\n'.join(' / '.join(cell for cell in row if cell) for row in option['table']['rows'])
                for item in table_blocks:
                    add_evidence(current, item)
                continue
            if current:
                cells = [word_options(item['text'].strip(), []) for item in table_blocks if item['text'].strip()]
                if cells and all(options and not prefix for prefix, options in cells):
                    for _, options in cells:
                        current['options'].extend(options)
                    for item in table_blocks:
                        add_evidence(current, item)
                    continue
                if not current['options']:
                    current.setdefault('tables', []).append({'rows': word_table(table_blocks)})
                    for item in table_blocks:
                        add_evidence(current, item)
                    continue
            # A table with no firm association stays available as original evidence.
            loose.extend(table_blocks)
            if current:
                current['issues'].append('表格归属待核对')
            continue
        # OCR engines can put question and option fragments in separate blocks.
        text = block['text'].strip()
        if not text:
            continue
        if re.fullmatch(r'(?:参考答案|答案汇总|试题答案|参考答案及解析)\s*[:：]?', text):
            close_group()
            answer_section = True
            continue
        if answer_section:
            centralized.append(block)
            continue
        range_header = (WORD_RANGE.fullmatch(text.strip('（()）')) if word else re.match(r'^(\d+)\s*[-—~～]\s*(\d+)\s*[、.．:：]?\s*$', text))
        if range_header:
            first, last = int(range_header[1]), int(range_header[2])
            if not word or 0 < last - first < MAX_QUESTIONS:
                close_group()
                shared = blank_question(range_header[1]+'-'+range_header[2], '', block['location'],
                                        block.get('images'), block.get('issues') if word else ['组合题子题关系需核对'])
                shared['chapter'] = section
                if word:
                    expected = [str(number) for number in range(first, last + 1)]
                current = None
                continue
        if re.match(r'^[一二三四五六七八九十]+[、.．]', text) or re.fullmatch(r'(?:单项选择题|多项选择题|单选题|多选题|判断题|填空题|简答题)\s*[:：]?', text):
            section = text
            project_context = []
            current = None
            close_group()
            fill_heading = block if word and re.search(r'[、.．]\s*填表[：:]?$', text) else None
            answer_continuation = False
            empty_options = []
            loose.append(block)
            continue
        # In scored Word sections, Word's list metadata distinguishes prompt
        # paragraphs from answer bullets that can each restart at 1.
        if styled_word_lists and re.search(r'(?:简答题|项目分析题).*分', section):
            if (block.get('word_list_style') not in (None, '', 'Normal')
                    or ('项目分析题' in section and re.search(r'[（(]\d+\s*分[）)]', text))):
                match = QSTART.match(text)
                stem = match[2] if match else text
                if project_context:
                    stem = '\n'.join([item['text'].strip() for item in project_context] + [stem])
                current = blank_question(len(questions) + 1, stem, block['location'], [], [])
                current['chapter'] = section
                for item in project_context:
                    add_evidence(current, item)
                questions.append(current)
            elif current:
                add_evidence(current, block)
                current['answer'] += ('\n' if current['answer'] else '') + block['text'].rstrip()
            elif '项目分析题' in section:
                project_context.append(block)
            else:
                loose.append(block)
            continue
        if index in order_steps and current and not current['options']:
            current['stem'] += '\n' + text
            add_evidence(current, block)
            continue
        match = QSTART.match(text)
        if (word and match and current and not current['options']
                and re.match(r'^\d{1,5}\s*[:：]', text)
                and current['stem'].rstrip().endswith('描述')):
            current['stem'] += ' ' + text
            add_evidence(current, block)
            continue
        if word and not match and current and current['number'].isdigit() and current['options']:
            # A question label can touch a date or another number in Word.
            # Require sequential numbering and a fresh A option to distinguish it from a decimal.
            numeric = re.fullmatch(r'(\d{1,5})[.．](\d.*)', text)
            if numeric and int(numeric[1]) == int(current['number']) + 1:
                for next_index in range(index + 1, len(numbered_blocks)):
                    following = numbered_blocks[next_index]
                    if following.get('text', '').strip() or 'table_blocks' in following:
                        prefix, options = word_options(following.get('text', '').strip(), [])
                        if options and not prefix and options[0]['label'] == 'A':
                            match = numeric
                        break
        sub = (WORD_SUBQUESTION.match(text) if word else None) or SUBQUESTION.match(text)
        if word and match and re.match(r'^\d{1,5}\s*[)）]', text):
            material = shared if shared is not None else current
            if (material and SHARED_PROMPT.search(material['stem'])
                    and (children or int(match[1]) == 1)):
                sub = match
        shared_options_header = re.fullmatch(r'(?:共用|共享)选项(?:\s*[:：]\s*(.*))?', text) if word else None
        if shared_options_header and shared is not None and current is None:
            if not shared_options_header[1]:
                add_evidence(shared, block)
                continue
            text = shared_options_header[1]
        if word and match and expected and str(int(match[1])) in expected:
            sub = match
        if (word and not sub and match and current is not None and not expected
                and re.match(r'^\d{1,5}\s*[)）]', text) and WORD_OPTION.match(match[2])):
            # A local numbered option row needs evidence of a matching blank in its parent.
            material = shared if shared is not None else current
            if any(m[2] or m[4] or m[6] for m in NUMBERED_BLANK.finditer(material['stem'])):
                sub = match
        if word and sub and expected and str(int(sub[1])) not in expected:
            if not match:
                loose.append(block)
                shared['issues'].append('组合题子题编号超出范围待核对')
                continue
            sub = None
        if skipping_duplicate and not (sub or match):
            loose.append(block)
            continue
        if word and sub and (shared is not None or current is not None):
            skipping_duplicate = False
            answer_continuation = False
            empty_options = []
            if shared is None:
                shared = current
                questions.pop()
            number = str(int(sub[1]))
            if number in children:
                loose.append(block)
                children[number]['issues'].append('组合题子题编号重复待核对')
                current = None
                skipping_duplicate = True
                continue
            question_number = number if expected else shared['number'] + '.' + number
            current = blank_question(question_number, sub[2], block['location'],
                                     block.get('images'), block.get('issues'))
            current['chapter'] = shared['chapter']
            current['stem'], current['options'] = word_options(sub[2], [], allow_brackets=False)
            children[number] = current
            questions.append(current)
            continue
        if not word and not sub and match and OPT.match(match[2]):
            sub = match
        if not word and sub and (shared is not None or current is not None):
            if shared is None:
                shared = current
                if shared in questions:
                    questions.remove(shared)
            number, value = sub[1], sub[2]
            current = blank_question(shared['number']+'.'+number, shared['stem']+'\n（子题 '+number+'）', block['location'], shared['images'], shared['issues']+['组合题子题关系需核对'])
            current['chapter'] = shared['chapter']
            current['sources'] = shared['sources'] + [block['location']]
            following = list(OPT.finditer(value))
            for n, opt in enumerate(following):
                end = following[n+1].start() if n+1<len(following) else len(value)
                current['options'].append({'label':opt[1] or opt[2], 'text':value[opt.end():end].strip()})
            questions.append(current)
            continue
        if shared is not None and current is None and not match:
            add_evidence(shared, block)
            prefix, shared_options = word_options(text, shared['options']) if word else (text, [])
            if shared_options and not prefix:
                shared['options'].extend(shared_options)
            elif word and shared['options']:
                shared['options'][-1]['text'] += '\n' + text
                shared['issues'].append('共用选项续行归属待核对')
            else:
                shared['stem'] += ('\n' if shared['stem'] else '') + text
            continue
        if match:
            close_group()
            answer_continuation = False
            empty_options = []
            current = blank_question(match[1], match[2], block['location'], block.get('images'), block.get('issues'))
            current['chapter'] = section
            for kind, heading in [('single_choice', '单选'), ('single_choice', '单项选择'), ('multi_choice', '多选'), ('multi_choice', '多项选择'), ('true_false', '判断'), ('fill_blank', '填空')]:
                if heading in section:
                    current['type'] = kind
            if word and re.search(r'单选|单项选择', section) and re.search(r'多选|多项选择', section):
                current['type'] = 'short_answer'
            questions.append(current)
        elif current is None:
            loose.append(block)
            continue
        else:
            add_evidence(current, block)
            ans, explanation = ANSWER.match(text), ANALYSIS.match(text)
            if word and not ans and current['type'] == 'short_answer' and not current['options']:
                ans = WORD_SHORT_ANSWER.match(text)
            if word and not ans and current['type'] == 'true_false':
                ans = WORD_TRUTH.fullmatch(text)
            if word and not ans and current['options'] and not current['answer']:
                letters = re.fullmatch(r'([A-Z](?:[ \t,，、;；]+[A-Z])*)', text.upper())
                if letters and set(re.findall(r'[A-Z]', letters[1])) <= {o['label'] for o in current['options']}:
                    ans = letters
            if ans:
                if current['answer']:
                    current['issues'].append('多个答案片段待核对')
                current['answer'] += ('\n' if current['answer'] else '') + ans[1]
                answer_continuation = word and bool(WORD_SHORT_ANSWER.match(text)) and current['type'] == 'short_answer'
                continue
            if explanation:
                answer_continuation = False
                current['analysis'] += ('\n' if current['analysis'] else '') + explanation[1]
                continue
            if answer_continuation and not block.get('images'):
                current['answer'] += '\n' + text
                continue
        value = current['stem'] if match else text
        if word:
            prefix, options = word_options(value, current['options'], allow_brackets=not match)
            if (not match and not prefix and len(options) > 1 and not current['options']
                    and index + 1 < len(numbered_blocks)
                    and re.match(r'^A[.．、]', numbered_blocks[index + 1].get('text', '').strip())):
                current['stem'] += '\n' + text
                continue
            if options:
                if match:
                    current['stem'] = prefix
                elif prefix:
                    current['issues'].append('选项前的原文归属待核对')
                    current['stem'] += '\n' + prefix
                current['options'].extend(options)
                if not match and not prefix and block.get('marked_text'):
                    red_text = block['marked_text']
                    marked = re.match(r'^([A-Z])[.．、:：)）]', red_text)
                    if red_text == text:
                        current.setdefault('_red_options', []).extend(option['label'] for option in options)
                    elif len(options) == 1 and (
                            red_text == options[0]['text'] or (marked and marked[1] == options[0]['label'])):
                        current.setdefault('_red_options', []).append(options[0]['label'])
                    else:
                        current['issues'].append('选项标注需核对')
                empty_options = []
                if all(not option['text'] for option in options):
                    table_run = 0
                    for next_block in numbered_blocks[index+1:index+1+len(options)+1]:
                        if 'table_blocks' not in next_block:
                            break
                        table_run += 1
                    if table_run == len(options):
                        empty_options = options
            elif not match:
                empty_options = []
                previous = current['sources'][-2]
                location = block['location']
                if current['options'] and 'table' not in location and (
                        location.get('indent') or block['text'][:1].isspace()
                        or (location.get('paragraph') and previous.get('paragraph') == location['paragraph'])):
                    current['options'][-1]['text'] += '\n' + text
                    current['issues'].append('跨行选项归属待核对')
                else:
                    if current['options']:
                        current['issues'].append('选项后的原文归属待核对')
                    current['stem'] += '\n' + text
            continue
        options = [m for m in OPT.finditer(value) if not value[:m.start()].rstrip().endswith(('(', '（'))]
        if options:
            if match:
                current['stem'] = value[:options[0].start()].strip()
            for n, opt in enumerate(options):
                stop = options[n + 1].start() if n + 1 < len(options) else len(value)
                current['options'].append({'label': opt[1] or opt[2], 'text': value[opt.end():stop].strip()})
        elif not match:
            if current['options']:
                current['issues'].append('选项后的原文归属待核对')
            current['stem'] += '\n' + text
    close_group()
    by_number = {}
    for q in questions:
        by_number.setdefault(q['number'], []).append(q)
    for b in centralized:
        text = b['text'].strip()
        compound = re.fullmatch(r'(\d{1,5}\.\d{1,5})\s*[、.．:：)）]\s*(.*)', text) if word else None
        m = compound or QSTART.match(text)
        key = m[1] if m else ''
        if m and len(by_number.get(key, [])) == 1:
            q = by_number[key][0]
            ans = ANSWER.sub(r'\1', m[2]).strip()
            if q['answer'] or not ans:
                q['issues'].append('集中答案匹配待核对')
                loose.append(b)
            else:
                q['answer'] = ans
                q['sources'].append(b['location'])
                q['issues'].extend(b.get('issues', []))
        else:
            loose.append(b)
            for q in by_number.get(key, []):
                q['issues'].append('集中答案匹配不确定')
    if word:
        source_blocks = {(b['location'].get('paragraph'), b['location'].get('line')): b for b in blocks}
        for q in questions:
            if (q['type'] == 'true_false' and not q['answer']
                    and re.search(r'红色[为是](?:错误|正确)', q['chapter'])):
                parts = [source_blocks.get((loc.get('paragraph'), loc.get('line')), {})
                         for loc in q['sources']]
                colors = {'plain' if not part.get('red_text')
                          else 'red' if part['red_text'] == part['text'].strip()
                          else 'mixed' for part in parts if part.get('text', '').strip()}
                if colors == {'red'}:
                    q['answer'] = '对'
                elif colors != {'plain'}:
                    q['issues'].append('判断题红色标记需核对')
            marked = ''.join(dict.fromkeys(q.pop('_red_options', [])))
            if marked and q['type'] == 'true_false':
                choices = [WORD_TRUTH.fullmatch(o['text']) for o in q['options'] if o['label'] in marked]
                if len(choices) == 1 and choices[0]:
                    answer = choices[0][1]
                    answer = '对' if answer in ('对', '正确', '√') else '错'
                    existing = {'正确': '对', '√': '对', '错误': '错', '×': '错'}.get(q['answer'], q['answer'])
                    if existing and existing != answer:
                        q['issues'].append('选项标注与原答案不一致')
                    elif not existing:
                        q['answer'] = answer
                else:
                    q['issues'].append('判断题红色标记需核对')
            elif marked:
                if not q['answer']:
                    q['answer'] = marked
                    if len(marked) > 1 and q['type'] in ('single_choice', 'short_answer'):
                        q['type'] = 'multi_choice'
                elif re.sub(r'[\s,，、;；]', '', q['answer']).upper() != marked:
                    q['issues'].append('选项标注与原答案不一致')
            word_blanks(q)
    return finalize(questions), loose


def parse(path, mapping=None):
    ocr.started = time.monotonic()
    suffix = path.suffix.lower()
    with tempfile.TemporaryDirectory(prefix='brush-document-') as directory:
        out = Path(directory)
        warnings = []
        if suffix in ('.xls', '.xlsx', '.csv'):
            tables, warnings = sheets(path)
            questions, evidence, previews = table_questions(tables, mapping)
            blocks, images, loose = evidence, [], []
            if suffix == '.xlsx':
                import openpyxl
                from PIL import Image
                workbook = openpyxl.load_workbook(path, keep_links=False)
                for sheet in workbook:
                    for picture in sheet._images:
                        data = picture._data()
                        with Image.open(io.BytesIO(data)) as image:
                            if image.width * image.height > 16_000_000:
                                raise ParseFailure('Excel 图片分辨率过大，请缩小图片。')
                            image.load()
                            buf = io.BytesIO()
                            image.convert('RGB').save(buf, format='PNG')
                        if sum(len(x['data']) for x in images) + buf.tell()*4//3 > MAX_BYTES:
                            raise ParseFailure('Excel 图片总量过大，请拆分文件。')
                        ident = 'sheet-image-' + str(len(images) + 1)
                        images.append({'id': ident, 'media_type': 'image/png', 'data': base64.b64encode(buf.getvalue()).decode()})
                        anchor = getattr(picture.anchor, '_from', None)
                        end = getattr(picture.anchor, 'to', None)
                        for q in questions:
                            if q['sources'][0]['sheet'] != sheet.title:
                                continue
                            row = q['sources'][0]['row'] - 1
                            # A two-cell anchor can cover multiple question rows. Its
                            # geometry does not prove which question owns the image.
                            if anchor is None or anchor.row <= row <= (end.row if end is not None else anchor.row):
                                if anchor is not None:
                                    q['images'].append(ident)
                                q['issues'].append('Excel 图片对应关系需核对')
                                q['can_grade'] = False
                workbook.close()
        else:
            if suffix == '.doc':
                path = convert_doc(path, out)
                warnings.append('旧 Word 来源定位为转换后的段落，请结合原件核对')
            blocks, images = pdf_blocks(path, out) if suffix == '.pdf' else document_blocks(path, out)
            text_blocks = blocks
            image_evidence = []
            if suffix != '.pdf' and any(QSTART.match(b['text'].strip()) and 'OCR 识别待核对' not in b.get('issues', []) for b in blocks):
                # Screenshots inside a Word exam often contain packet numbers rather than
                # question numbers. Preserve OCR evidence without inventing extra questions.
                image_evidence = [b for b in blocks if 'OCR 识别待核对' in b.get('issues', [])]
                text_blocks = [b for b in blocks if b not in image_evidence]
                if image_evidence:
                    warnings.append('图片内文字保留在原文中，未自动拆题')
            if any(re.fullmatch(r'[\[【](单选题|多选题|判断题)[\]】]', b['text'].strip()) for b in text_blocks) and not any(QSTART.match(b['text'].strip()) for b in text_blocks):
                questions, loose = unnumbered_questions(text_blocks)
            else:
                questions, loose = text_questions(text_blocks, word=suffix != '.pdf', warnings=warnings)
            loose.extend(image_evidence)
            previews = []
        if len(blocks) > MAX_BLOCKS:
            raise ParseFailure('文档内容过多，请拆分文件。')
        if not questions and not previews:
            raise ParseFailure('未识别到带题号的题目或规范表格，请检查文档结构。')
        if loose:
            warnings.append('存在未归属内容，请在原文中核对')
        return {'questions': questions, 'blocks': blocks, 'unassigned': loose,
                'images': images, 'warnings': warnings, 'mapping_preview': previews}
