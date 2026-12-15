"""Synthetic fixtures only. Private originals are verified outside the repository."""
import io
import tempfile
import unittest
import zipfile
from pathlib import Path
from parser import parse, ParseFailure, text_questions, table_questions, unnumbered_questions


def block(text, page=1):
    return {'text':text,'location':{'kind':'pdf','page':page},'images':[],'issues':[]}


class ParserTests(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory()
        self.root=Path(self.temp.name)

    def tearDown(self):
        self.temp.cleanup()

    def test_word_sequential_question_touching_numeric_stem(self):
        questions, _ = text_questions([
            block('53. 第一题（B）'), block('A. 甲 B. 乙'),
            block('54.2020年发生了什么（A）'), block('A. 丙 B. 丁'),
            block('55.25 是续行中的数值'),
        ], word=True)
        self.assertEqual([q['number'] for q in questions], ['53', '54'])
        self.assertEqual([q['answer'] for q in questions], ['B', 'A'])
        self.assertTrue(questions[1]['stem'].startswith('2020年'))
        self.assertEqual([len(q['options']) for q in questions], [2, 2])

    def test_inline_answers_are_not_options(self):
        qs,_=text_questions([block('1. 请选择（ B ）'),block('A. 甲   B. 乙')])
        self.assertEqual(qs[0]['answer'],'B')
        self.assertEqual([o['label'] for o in qs[0]['options']],['A','B'])

    def test_unnumbered_sections_keep_answers_and_ambiguous_boundaries_restricted(self):
        qs,loose=unnumbered_questions([block('[单选题]'),block('第一题（B）'),block('A. 甲'),block('B. 乙'),block('第二题'),block('A. 丙'),block('B. 丁'),block('[判断题]'),block('判断陈述（错）')])
        self.assertEqual(len(qs),3)
        self.assertEqual(qs[0]['answer'],'B')
        self.assertEqual(qs[1]['answer'],'')
        self.assertEqual(qs[2]['answer'],'错')
        self.assertEqual([q['can_grade'] for q in qs], [False, False, True])
        self.assertTrue(all('无题号拆分待核对' in q['issues'] for q in qs))
        self.assertEqual(loose,[])

    def test_unnumbered_unterminated_text_is_preserved(self):
        qs,loose=unnumbered_questions([block('[单选题]'),block('题目'),block('A. 甲'),block('B. 乙'),block('未能确认的末尾文本')])
        self.assertEqual(len(qs),1)
        self.assertEqual(loose[0]['text'],'未能确认的末尾文本')
        self.assertFalse(qs[0]['can_grade'])

    def test_unnumbered_inline_answers_are_not_treated_as_options(self):
        qs,_=unnumbered_questions([block('[单选题]'),block('第一题（ A ）'),block('A. 甲'),block('B. 乙'),block('第二题（ B ）'),block('A. 丙'),block('B. 丁')])
        self.assertEqual(len(qs),2)
        self.assertEqual([q['answer'] for q in qs],['A','B'])
        self.assertEqual([[o['label'] for o in q['options']] for q in qs],[['A','B'],['A','B']])

    def test_unnumbered_wrapped_option_is_retained_and_marked(self):
        qs,loose=unnumbered_questions([block('[多选题]'),block('原题（ABC）'),block('A. 第一行'),block('跨页续行',2),block('B. 第二项',2),block('C. 第三项',2)])
        self.assertEqual(len(qs),1)
        self.assertEqual([o['label'] for o in qs[0]['options']],['A','B','C'])
        self.assertEqual(qs[0]['options'][0]['text'],'第一行\n跨页续行')
        self.assertIn('跨行选项归属待核对',qs[0]['issues'])
        self.assertEqual(loose[0]['text'],'跨页续行')
        self.assertFalse(qs[0]['can_grade'])

    def test_pdf_last_option_wrap_is_separated_from_next_stem(self):
        def line(text, n):
            b = block(text)
            b['location']['line'] = n
            return b
        qs, loose = unnumbered_questions([line('[单选题]', 1), line('第一题（B）', 3),
            line('A. 甲', 4), line('B. 乙的第一行', 5), line('乙的续行', 6),
            line('第二题（A）', 9), line('A. 丙', 10), line('B. 丁', 11)])
        self.assertEqual(qs[0]['options'][1]['text'], '乙的第一行\n乙的续行')
        self.assertEqual(qs[1]['stem'], '第二题（A）')
        self.assertEqual(loose[0]['text'], '乙的续行')
        self.assertFalse(qs[0]['can_grade'])

    def test_pdf_without_line_gap_does_not_assume_last_option_wrap(self):
        def line(text, n):
            b = block(text)
            b['location']['line'] = n
            return b
        qs, _ = unnumbered_questions([line('[单选题]', 1), line('第一题', 2),
            line('A. 甲', 3), line('B. 乙', 4), line('第二题第一行', 5),
            line('第二题第二行', 6), line('A. 丙', 7), line('B. 丁', 8)])
        self.assertEqual(qs[0]['options'][1]['text'], '乙')
        self.assertEqual(qs[1]['stem'], '第二题第一行\n第二题第二行')

    def test_inline_answer_is_masked_and_gradeable_without_unrelated_warnings(self):
        items, loose = text_questions([block('试卷标题'), block('1. 请选择（B）'),
                                      block('A. 甲 B. 乙'), block('2. 请选择（D）'),
                                      block('A. 丙 B. 丁')])
        self.assertTrue(loose)
        self.assertEqual(items[0]['stem'], '请选择（B）')
        self.assertEqual(items[0]['practice_stem'], '请选择（　）')
        self.assertTrue(items[0]['can_grade'])
        self.assertFalse(items[1]['can_grade'])

    def test_missing_answer_and_unknown_type_are_never_filled(self):
        qs,_=text_questions([block('1. 请说明原因')])
        self.assertEqual(qs[0]['answer'],'')
        self.assertFalse(qs[0]['can_grade'])
        self.assertIn('缺答案，待补充',qs[0]['issues'])

    def test_central_answers_do_not_cross_repeated_question_numbers(self):
        qs,loose=text_questions([block('一、单选题'),block('1. 甲'),block('A. 是 B. 否'),block('二、多选题'),block('1. 乙'),block('A. 是 B. 否'),block('参考答案'),block('1. A')])
        self.assertTrue(all(not q['answer'] for q in qs))
        self.assertTrue(any(b['text']=='1. A' for b in loose))

    def test_central_answers_unique_and_cross_page_sources(self):
        qs,_=text_questions([block('1. 首题'),block('A. 一 B. 二',2),block('参考答案',3),block('1. B',3)])
        self.assertEqual(qs[0]['answer'],'B')
        self.assertEqual(qs[0]['sources'][-1]['page'],3)

    def test_duplicate_requires_matching_options_and_answers(self):
        from parser import blank_question, finalize

        def question(answer, option, number, table=None):
            q = blank_question(str(number), '同题', {'kind': 'pdf', 'page': 1})
            q.update(type='multi_choice', answer=answer, options=[
                {'label': 'A', 'text': '一'},
                {'label': 'B', 'text': option, 'table': table},
            ])
            return q

        results = finalize([
            question('AB', '二', 1), question('b,a', '二', 2),
            question('AB', '另一选项', 3), question('B', '二', 4),
            question('A', '第三种选项', 5),
            question('AB', '二', 6, {'rows': [['表格选项']]}),
        ])
        self.assertEqual([q['can_grade'] for q in results], [False, False, True, True, True, True])
        self.assertTrue(all('疑似重复' in q['issues'] for q in results[:2]))

    def test_option_gap_remains_visible(self):
        questions, _ = text_questions([block('1. 同题'), block('A. 一 C. 三'), block('2. 同题')])
        self.assertNotIn('疑似重复', questions[0]['issues'])
        self.assertIn('选项缺失或顺序异常', questions[0]['issues'])

    def test_gb18030_csv_quotes_and_newline(self):
        p=self.root/'quoted.csv'
        p.write_bytes('题干;答案;解析\r\n"第一行\n第二行";已有答案;原解析\r\n'.encode('gb18030'))
        r=parse(p)
        self.assertEqual(r['questions'][0]['stem'],'第一行\n第二行')
        self.assertEqual(r['questions'][0]['sources'][0]['row'],2)

    def test_csv_mapping_keeps_rows_and_zero_based_columns(self):
        p=self.root/'map.csv';p.write_text('foo,bar\n原题,已有答案\n',encoding='utf-8')
        r=parse(p);self.assertTrue(r['mapping_preview'])
        r=parse(p,{'stem':0,'answer':1})
        self.assertEqual(r['questions'][0]['answer'],'已有答案')

    def test_xls_and_xlsx_preserve_sheet_and_formula_is_text(self):
        import xlwt,openpyxl
        headers=['题干','A','B','答案','章节']
        row=['=HYPERLINK("http://invalid")','一','二','A','第一章']
        x=self.root/'sample.xls';wb=xlwt.Workbook();s=wb.add_sheet('SheetA')
        for r,values in enumerate([headers,row]):
            for c,value in enumerate(values):s.write(r,c,value)
        wb.save(str(x))
        y=self.root/'sample.xlsx';wb2=openpyxl.Workbook();ws=wb2.active;ws.title='SheetA';ws.append(headers);ws.append(row);wb2.save(y)
        for path in [x,y]:
            q=parse(path)['questions'][0]
            self.assertEqual(q['sources'][0]['sheet'],'SheetA')
            self.assertTrue(q['stem'].startswith('='))
            self.assertFalse(q['can_grade'])

    def test_xlsx_two_cell_image_marks_every_overlapped_question(self):
        import openpyxl
        from openpyxl.drawing.image import Image as SheetImage
        from openpyxl.drawing.spreadsheet_drawing import AnchorMarker, TwoCellAnchor
        from PIL import Image

        p = self.root / 'images.xlsx'
        picture = self.root / 'picture.png'
        Image.new('RGB', (10, 10), 'white').save(picture)
        wb = openpyxl.Workbook()
        ws = wb.active
        ws.append(['题干', 'A', 'B', '答案'])
        for stem in ('第一题', '第二题', '第三题'):
            ws.append([stem, '甲', '乙', 'A'])
        image = SheetImage(str(picture))
        image.anchor = TwoCellAnchor(_from=AnchorMarker(col=0, row=1), to=AnchorMarker(col=2, row=2))
        ws.add_image(image)
        wb.save(p)

        result = parse(p)
        first, second, third = result['questions']
        for question in (first, second):
            self.assertEqual(question['images'], [result['images'][0]['id']])
            self.assertIn('Excel 图片对应关系需核对', question['issues'])
            self.assertFalse(question['can_grade'])
        self.assertEqual(third['images'], [])
        self.assertTrue(third['can_grade'])

    def test_docx_paragraph_order_and_existing_answer(self):
        from docx import Document
        p=self.root/'sample.docx';d=Document()
        for t in ['1. 原问题','A. 第一项 B. 第二项','答案：B','解析：已有解析']:d.add_paragraph(t)
        d.save(p)
        q=parse(p)['questions'][0]
        self.assertEqual(q['answer'],'B');self.assertEqual(q['analysis'],'已有解析')

    def test_word_distinguishes_written_answers_red_options_and_unmarked_judgments(self):
        from docx import Document
        from docx.shared import RGBColor

        document = Document()
        for text in ('一、单选题', '1. 流程顺序正确的是？', '1、先检查', '2、再启动',
                     'A. 1→2', 'B. 2→1', 'A', '2. 选择所有正确项',
                     'A. '):
            document.add_paragraph(text)
        document.paragraphs[-1].add_run('红色正文').font.color.rgb = RGBColor(255, 0, 0)
        document.add_paragraph().add_run('B. 红色整项').font.color.rgb = RGBColor(255, 0, 0)
        document.add_paragraph('3. 无颜色的多选答案')
        document.add_paragraph('A. 甲 B. 乙')
        document.add_paragraph('A,B')
        document.add_paragraph('二、判断题（红色为错误）')
        document.add_paragraph().add_run('1. 红色陈述').font.color.rgb = RGBColor(255, 0, 0)
        document.add_paragraph('2. 有旁注的陈述')
        document.add_paragraph('答案：错')
        document.add_paragraph('3. 无标注的陈述')
        path = self.root / 'answer-formats.docx'
        document.save(path)

        questions = parse(path)['questions']
        self.assertEqual([q['answer'] for q in questions], ['A', 'AB', 'A,B', '对', '错', ''])
        self.assertIn('2、再启动', questions[0]['stem'])
        self.assertEqual(questions[1]['type'], 'multi_choice')
        self.assertFalse(questions[-1]['can_grade'])

    def test_word_highlighted_answer_and_written_fill_blank(self):
        from docx import Document
        from docx.enum.text import WD_COLOR_INDEX

        document = Document()
        document.add_paragraph('一、单选题')
        document.add_paragraph('1. 第一题')
        document.add_paragraph('A. 甲')
        document.add_paragraph().add_run('B. 乙').font.highlight_color = WD_COLOR_INDEX.YELLOW
        document.add_paragraph('二、填空题')
        document.add_paragraph('1. 匿名函数用__lambda____。')
        path = self.root / 'highlight-and-blank.docx'
        document.save(path)

        choice, blank = parse(path)['questions']
        self.assertEqual(choice['answer'], 'B')
        self.assertEqual(blank['answer'], 'lambda')
        self.assertEqual(blank['practice_stem'], '匿名函数用______。')

    def test_docx_line_breaks_and_tabs_preserve_questions_and_options(self):
        from docx import Document
        p=self.root/'breaks.docx';d=Document()
        d.add_paragraph('一、单选题')
        d.add_paragraph('1. 第一题（A）\nA. 甲\tB. 乙\n2. 第二题（B）\nA. 丙\tB. 丁')
        d.save(p)
        qs=parse(p)['questions']
        self.assertEqual([q['number'] for q in qs],['1','2'])
        self.assertEqual([[o['label'] for o in q['options']] for q in qs],[['A','B'],['A','B']])
        self.assertEqual([q['answer'] for q in qs],['A','B'])

    def test_word_numbered_group_keeps_each_answers_and_option_boundaries(self):
        from docx import Document
        document = Document()
        document.add_paragraph('20–23题')
        document.add_paragraph('甲（20B），乙（21A），丙（22A）。')
        document.add_paragraph('（20）A.甲B.乙\tC.丙\nD.丁')
        document.add_paragraph('（21）A.甲 B.乙')
        document.add_paragraph('（22）A.甲 B.乙')
        document.add_paragraph('24、下一题')
        document.add_paragraph('A) 甲\tB ) 乙')
        document.add_paragraph('答案：A')
        path = self.root / 'group.docx'
        document.save(path)

        result = parse(path)
        first, second, third, following = result['questions']
        self.assertEqual([q['number'] for q in result['questions']], ['20', '21', '22', '24'])
        self.assertEqual([q['answer'] for q in result['questions']], ['B', 'A', 'A', 'A'])
        self.assertEqual(first['group']['stem'], '甲（20B），乙（21A），丙（22A）。')
        self.assertEqual(first['options'], [{'label': label, 'text': value}
                                             for label, value in zip('ABCD', '甲乙丙丁')])
        self.assertNotIn('21A', first['stem'])
        self.assertIn('甲（待答）', first['stem'])
        self.assertIn('乙（待答）', second['stem'])
        self.assertIn({'kind': 'word', 'paragraph': 3, 'line': 2}, first['sources'])
        self.assertIn('组合题 20-23 缺少子题 23', result['warnings'])
        self.assertFalse(third['can_grade'])
        self.assertTrue(following['can_grade'])
        self.assertEqual(following['options'][1]['text'], '乙')

    def test_word_shared_options_use_unique_centralized_answers(self):
        qs, loose = text_questions([
            block('3～4题共用选项'), block('共用选项： A.甲 B.乙'),
            block('3. 子题第一问'), block('（4）子题第二问'),
            block('参考答案'), block('3. B'), block('4. A')
        ], word=True)
        self.assertEqual(loose, [])
        self.assertEqual([q['answer'] for q in qs], ['B', 'A'])
        self.assertEqual(qs[0]['options'], qs[1]['options'])
        self.assertIn('子题第一问', qs[0]['stem'])
        self.assertTrue(all(q['can_grade'] for q in qs))

    def test_word_answers_follow_parenthesized_number_or_short_answer_marker(self):
        qs, _ = text_questions([
            block('1、甲（1）B，乙（2）C 。'),
            block('（1）A.甲 B.乙 C.丙'), block('（2）A.甲 B.乙 C.丙'),
            block('二、简答题'), block('1、原问题'), block('答：已有原答案'),
            block('2、另一问'), block('答题说明')
        ], word=True)
        self.assertEqual([q['answer'] for q in qs], ['B', 'C', '已有原答案', ''])
        self.assertEqual(qs[2]['stem'], '原问题')
        self.assertIn('答题说明', qs[3]['stem'])
        self.assertEqual([q['can_grade'] for q in qs], [True, True, False, False])

    def test_word_ordered_blanks_keep_separate_answers_and_shared_options(self):
        qs, _ = text_questions([
            block('16、第一空（B），第二空（C），第三空（A）。'),
            block('A) 甲 B) 乙 C) 丙')
        ], word=True)
        question = qs[0]
        self.assertEqual(question['type'], 'fill_blank')
        self.assertEqual(question['answer'], 'B；C；A')
        self.assertEqual(question['blanks'], [{'number': 1, 'answer': 'B'},
                                              {'number': 2, 'answer': 'C'},
                                              {'number': 3, 'answer': 'A'}])
        self.assertIn('第二空（空 2）', question['practice_stem'])
        self.assertTrue(question['can_grade'])

    def test_word_local_subquestions_preserve_ambiguous_and_duplicate_answers(self):
        qs, loose = text_questions([
            block('6、材料__(1)B__ 和__(3)A__。'),
            block('1)A.甲 B.乙'), block('2)A.甲 B.乙'),
            block('（2）重复'), block('B.重复题选项'),
            block('7、下一道普通题'), block('A.USB.接口  B.乙')
        ], word=True)
        self.assertEqual([q['number'] for q in qs], ['6.1', '6.2', '7'])
        self.assertEqual([q['answer'] for q in qs], ['B', '', ''])
        self.assertEqual([b['text'] for b in loose], ['（2）重复', 'B.重复题选项'])
        self.assertIn('组合题子题关系需核对', qs[1]['issues'])
        self.assertEqual(qs[2]['options'][0]['text'], 'USB.接口')

    def test_word_table_and_indented_option_follow_document_order(self):
        from docx import Document
        from docx.shared import Inches
        document = Document()
        document.add_paragraph('1、表格中的选项（B）')
        table = document.add_table(rows=1, cols=2)
        table.cell(0, 0).text = 'A. 第一项'
        table.cell(0, 1).text = 'B. 第二项'
        document.add_paragraph('2、题目')
        document.add_paragraph('A. 第一行')
        document.add_paragraph('续行').paragraph_format.left_indent = Inches(.5)
        document.add_paragraph('B. 末项')
        path = self.root / 'table.docx'
        document.save(path)

        first, second = parse(path)['questions']
        self.assertEqual(first['answer'], 'B')
        self.assertEqual([source['cell'] for source in first['sources'] if 'cell' in source], [1, 2])
        self.assertEqual(second['options'][0]['text'], '第一行\n续行')
        self.assertIn('跨行选项归属待核对', second['issues'])

    def test_word_preserves_table_options_and_fill_table(self):
        from docx import Document
        document = Document()
        document.add_paragraph('1、原题__B__。')
        document.add_paragraph('A.   B.')
        for value in ('甲', '乙'):
            table = document.add_table(rows=1, cols=2)
            table.cell(0, 0).text = value
            table.cell(0, 1).text = value + '二'
        document.add_paragraph('二、填表')
        table = document.add_table(rows=1, cols=2)
        table.cell(0, 0).text = '已知条件'
        path = self.root / 'table-exercises.docx'
        document.save(path)

        choice, fill = parse(path)['questions']
        self.assertEqual(choice['answer'], 'B')
        self.assertIn('__B__', choice['stem'])
        self.assertNotIn('__B__', choice['practice_stem'])
        self.assertEqual([o['table']['rows'] for o in choice['options']], [[['甲', '甲二']], [['乙', '乙二']]])
        self.assertEqual(fill['table'], {'rows': [['已知条件', '']], 'blanks': [{'row': 1, 'column': 2}]})
        self.assertFalse(fill['can_grade'])

    def test_word_subquestions_inherit_images_and_keep_answer_continuations(self):
        parent = block('1. 观察下图，回答问题')
        parent['images'] = ['image-1']
        qs, _ = text_questions([
            parent, block('1）第一问？'), block('答：第一行'), block('第二行'),
            block('2）第二问？'), block('答：第二个答案'),
            block('2. 阅读说明，回答问题'), block('【问题1】第三问？'), block('答：第三个答案'),
            block('【问题2】第四问？'), block('答：第四个答案')
        ], word=True)
        self.assertEqual([q['number'] for q in qs], ['1.1', '1.2', '2.1', '2.2'])
        self.assertEqual([q['images'] for q in qs[:2]], [['image-1'], ['image-1']])
        self.assertEqual(qs[0]['answer'], '第一行\n第二行')
        self.assertNotIn('第二行', qs[0]['stem'])
        self.assertEqual(qs[-1]['answer'], '第四个答案')

    def test_pdf_standalone_reference_follows_the_previous_judgment(self):
        qs, _ = unnumbered_questions([
            block('[判断题]'), block('甲（对）'), block('P8', 2), block('乙（错）', 2)
        ])
        self.assertEqual([q['stem'] for q in qs], ['甲（对）', '乙（错）'])
        self.assertEqual(qs[0]['textbook_pages'], ['P8'])
        self.assertEqual(qs[0]['sources'][-1]['page'], 2)

    def test_plain_section_headings_do_not_guess_true_false_answers(self):
        qs,_=text_questions([block('单项选择题'),block('1、原题'),block('A、甲 B、乙'),block('判断题'),block('1、陈述（ ）')])
        self.assertEqual([q['type'] for q in qs],['single_choice','true_false'])
        self.assertEqual(qs[1]['answer'],'')
        self.assertFalse(qs[1]['can_grade'])

    def test_text_pdf_keeps_page_and_page_image(self):
        from reportlab.pdfgen import canvas
        p=self.root/'sample.pdf';c=canvas.Canvas(str(p));c.drawString(50,750,'1. Which original option is present?');c.drawString(50,725,'A. One B. Two');c.save()
        r=parse(p)
        self.assertEqual(len(r['questions']),1)
        self.assertEqual(r['questions'][0]['sources'][0]['page'],1)
        self.assertEqual(len(r['images']),1)

    def test_scanned_pdf_ocr_and_original_image_are_retained(self):
        from PIL import Image,ImageDraw,ImageFont
        from reportlab.pdfgen import canvas
        from reportlab.lib.utils import ImageReader
        image=Image.new('RGB',(1400,600),'white');draw=ImageDraw.Draw(image)
        font_path=Path('C:/Windows/Fonts/arial.ttf')
        if not font_path.exists():font_path=Path('/System/Library/Fonts/Supplemental/Arial.ttf')
        if not font_path.exists():font_path=Path('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf')
        font=ImageFont.truetype(str(font_path),48)
        for y,t in enumerate(['1. What is shown in this document?', 'A. One    B. Two']):draw.text((40,60+y*100),t,font=font,fill='black')
        p=self.root/'scan.pdf';c=canvas.Canvas(str(p));c.drawImage(ImageReader(image),0,500,width=560,height=240);c.save()
        r=parse(p)
        self.assertGreaterEqual(len(r['questions']),1)
        self.assertIn('缺答案，待补充',r['questions'][0]['issues'])
        self.assertFalse(r['questions'][0]['can_grade'])
        self.assertTrue(r['images'])

    def test_encrypted_pdf_rejected(self):
        from pypdf import PdfWriter
        p=self.root/'locked.pdf';w=PdfWriter();w.add_blank_page(width=400,height=500);w.encrypt('private');w.write(p)
        with self.assertRaises(ParseFailure):parse(p)

    def test_xml_entity_and_archive_limits(self):
        p=self.root/'bad.docx'
        with zipfile.ZipFile(p,'w') as z:z.writestr('word/document.xml','<!DOCTYPE x [<!ENTITY x "hidden">]><x>&x;</x>')
        with self.assertRaises(Exception):parse(p)


if __name__=='__main__':unittest.main()
