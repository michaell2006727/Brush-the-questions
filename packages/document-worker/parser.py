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
        ocr.engine = RapidOCR(intra_op_num_threads=2, inter_op_num_threads=1, max_side_len=1280)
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
            # Word often stores several questions in one paragraph, separated
            # by line breaks or tabs. Preserve their reading order and spacing.
            pieces = []
            for node in p.iter():
                if node.tag == '{' + NS['w'] + '}t':
                    pieces.append(node.text or '')
                elif node.tag in ('{' + NS['w'] + '}br', '{' + NS['w'] + '}cr'):
                    pieces.append('\n')
                elif node.tag == '{' + NS['w'] + '}tab':
                    pieces.append('\t')
            text = ''.join(pieces)
            num = p.find('w:pPr/w:numPr/w:numId', NS)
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
                        text = str(counts[count_key]) + '. ' + text
                    elif kind in ('upperLetter', 'lowerLetter') and counts[count_key] <= 26:
                        text = chr((65 if kind == 'upperLetter' else 97) + counts[count_key] - 1) + '. ' + text
            ids = []
            for line in text.splitlines():
                if line.strip():
                    blocks.append({'text': line, 'location': location, 'images': ids, 'issues': []})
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
                               'issues': ['OCR 识别待核对'], 'images': [ident]})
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


def finalize(questions):
    seen = Counter(q['stem'].strip() for q in questions)
    for q in questions:
        if not q['answer']:
            inline = re.findall(r'[（(]\s*([A-H](?:[\s,，、]*[A-H])*)\s*[）)]', q['stem'])
            if len(inline) == 1:
                q['answer'] = inline[0]
                q['issues'].append('题内填写的答案需核对')
            elif len(inline) > 1:
                q['issues'].append('多处题内答案待核对')
        if not q['stem'].strip():
            q['issues'].append('题干缺失或子题关系待核对')
        if not q['answer'].strip():
            q['issues'].append('缺答案，待补充')
        letters = [o['label'] for o in q['options']]
        if len(set(letters)) != len(letters) or (letters and letters != list('ABCDEFGHIJKLMNOPQRSTUVWXYZ')[:len(letters)]):
            q['issues'].append('选项缺失或顺序异常')
        if q['options']:
            answer = re.sub(r'[\s,，、;；]', '', q['answer']).upper()
            if answer and not set(answer) <= set(letters):
                q['issues'].append('答案与选项匹配待核对')
            if q['type'] == 'short_answer':
                q['type'] = 'multi_choice' if len(answer) > 1 else 'single_choice'
        elif q['type'] in ('single_choice', 'multi_choice'):
            q['issues'].append('选项缺失')
        if seen[q['stem'].strip()] > 1:
            q['issues'].append('疑似重复')
        q['issues'] = list(dict.fromkeys(q['issues']))
        q['can_grade'] = bool(q['answer']) and not q['issues'] and q['type'] != 'short_answer'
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
            pending.append(block)
            marks = re.findall(r'[（(]\s*(对|错|√|×|正确|错误)\s*[）)]', text)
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
            if current is not None and not pending:
                current['issues'].append('选项后文本与下一题边界待核对')
            pending.append(block)
    if pending:
        loose.extend(pending)
    return finalize(questions), loose


def text_questions(blocks):
    questions, loose, current = [], [], None
    section = ''
    answer_section = False
    centralized = []
    shared = None
    for block in blocks:
        # OCR engines can put question and option fragments in separate blocks.
        text = block['text'].strip()
        if not text:
            continue
        if re.fullmatch(r'(?:参考答案|答案汇总|试题答案|参考答案及解析)\s*[:：]?', text):
            answer_section = True
            continue
        if answer_section:
            centralized.append(block)
            continue
        range_header = re.match(r'^(\d+)\s*[-—~～]\s*(\d+)\s*[、.．:：]?\s*$', text)
        if range_header:
            shared = blank_question(range_header[1]+'-'+range_header[2], '', block['location'], block.get('images'), ['组合题子题关系需核对'])
            current = None
            continue
        if re.match(r'^[一二三四五六七八九十]+[、.．]', text) or re.fullmatch(r'(?:单项选择题|多项选择题|单选题|多选题|判断题|填空题|简答题)\s*[:：]?', text):
            section = text
            current = None
            shared = None
            loose.append(block)
            continue
        match = QSTART.match(text)
        sub = re.match(r'^\s*[（(](\d{1,5})[）)]\s*(.*)$', text)
        if not sub and match and OPT.match(match[2]):
            sub = match
        if sub and (shared is not None or current is not None):
            if shared is None:
                shared = current
                if shared in questions:
                    questions.remove(shared)
            number, value = sub[1], sub[2]
            current = blank_question(shared['number']+'.'+number, shared['stem']+'\n（子题 '+number+'）', block['location'], shared['images'], shared['issues']+['组合题子题关系需核对'])
            current['chapter'] = shared['chapter']
            current['sources'] = shared['sources'] + [block['location']]
            for n, opt in enumerate(list(OPT.finditer(value))):
                following = list(OPT.finditer(value))
                end = following[n+1].start() if n+1<len(following) else len(value)
                current['options'].append({'label':opt[1] or opt[2], 'text':value[opt.end():end].strip()})
            questions.append(current)
            continue
        if shared is not None and current is None and not match:
            shared['stem'] += ('\n' if shared['stem'] else '') + text
            shared['sources'].append(block['location'])
            continue
        if match:
            shared = None
            current = blank_question(match[1], match[2], block['location'], block.get('images'), block.get('issues'))
            inline = re.findall(r'[（(]\s*([A-H](?:[\s,，、]*[A-H])*)\s*[）)]', match[2])
            if len(inline) == 1:
                current['answer'] = inline[0]
                current['issues'].append('题内填写的答案需核对')
            elif len(inline) > 1:
                current['issues'].append('多处题内答案待核对')
            current['chapter'] = section
            for kind, word in [('single_choice', '单选'), ('single_choice', '单项选择'), ('multi_choice', '多选'), ('multi_choice', '多项选择'), ('true_false', '判断'), ('fill_blank', '填空')]:
                if word in section:
                    current['type'] = kind
            questions.append(current)
        elif current is None:
            loose.append(block)
            continue
        else:
            current['sources'].append(block['location'])
            current['images'].extend(x for x in block.get('images', []) if x not in current['images'])
            current['issues'].extend(block.get('issues', []))
            ans, explanation = ANSWER.match(text), ANALYSIS.match(text)
            if ans:
                if current['answer']:
                    current['issues'].append('多个答案片段待核对')
                current['answer'] += ('\n' if current['answer'] else '') + ans[1]
                continue
            if explanation:
                current['analysis'] += ('\n' if current['analysis'] else '') + explanation[1]
                continue
        value = current['stem'] if match else text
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
    by_number = {}
    for q in questions:
        by_number.setdefault(q['number'], []).append(q)
    for b in centralized:
        m = QSTART.match(b['text'].strip())
        if m and len(by_number.get(m[1], [])) == 1:
            q = by_number[m[1]][0]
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
            for q in by_number.get(m[1] if m else '', []):
                q['issues'].append('集中答案匹配不确定')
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
                        for q in questions:
                            if anchor is not None and q['sources'][0]['sheet'] == sheet.title and q['sources'][0]['row'] == anchor.row + 1:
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
                questions, loose = text_questions(text_blocks)
            loose.extend(image_evidence)
            previews = []
        if len(blocks) > MAX_BLOCKS:
            raise ParseFailure('文档内容过多，请拆分文件。')
        if not questions and not previews:
            raise ParseFailure('未识别到带题号的题目或规范表格，请检查文档结构。')
        if loose:
            warnings.append('存在未归属内容，请在原文中核对')
        for q in questions:
            q['issues'].extend(warnings)
            q['issues'] = list(dict.fromkeys(q['issues']))
            if warnings:
                q['can_grade'] = False
        return {'questions': questions, 'blocks': blocks, 'unassigned': loose,
                'images': images, 'warnings': warnings, 'mapping_preview': previews}
