"""Local real HTTP/subprocess integration; artifacts stay in ignored build/."""
import base64
import io
import json
import os
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
import urllib.request
import urllib.error
from pathlib import Path

ROOT=Path(__file__).resolve().parents[3]
sys.path.insert(0,str(ROOT/'packages/document-worker'))


def run():
    with tempfile.TemporaryDirectory(prefix='http06-',dir=ROOT/'build/import06') as directory:
        work=Path(directory)
        sock=socket.socket();sock.bind(('127.0.0.1',0));port=sock.getsockname()[1];sock.close()
        env={**os.environ,'BRUSH_DATA_DIR':str(work),'BRUSH_LISTEN':f'127.0.0.1:{port}',
             'BRUSH_DOCUMENT_PYTHON':sys.executable,'BRUSH_DOCUMENT_SCRIPT':str(ROOT/'packages/document-worker/worker.py'),
             'BRUSH_DOCUMENT_TMP':str(work/'tmp'),'BRUSH_DOCUMENT_LOCK':str(work/'worker.lock')}
        log=(work/'server.log').open('wb')
        def start():
            binary='brush-server.exe' if os.name=='nt' else 'brush-server'
            return subprocess.Popen([str(ROOT/'build/cargo-target/debug'/binary)],cwd=ROOT,env=env,stdout=log,stderr=log)
        process=start()
        base=f'http://127.0.0.1:{port}/api/v1/'
        def call(path,body=None,token=None):
            request=urllib.request.Request(base+path,data=json.dumps(body).encode() if body is not None else None,
                headers={'Content-Type':'application/json',**({'Authorization':'Bearer '+token} if token else {})})
            try:
                with urllib.request.urlopen(request,timeout=20) as response:
                    raw=response.read();return response.status,json.loads(raw) if raw else None
            except urllib.error.HTTPError as error:
                return error.code,json.loads(error.read())
        def ready():
            for _ in range(60):
                try:
                    if call('health')[0]==200:return
                except OSError:pass
                time.sleep(.1)
            raise AssertionError('server did not start')
        def upload(name,data,token,request_id=None):
            return call('imports/upload',{'request_id':request_id or os.urandom(16).hex(),'filename':name,'mode':'direct','data':base64.b64encode(data).decode()},token)
        def wait_job(id,token):
            for _ in range(600):
                rows=call('imports',token=token)[1]
                row=next(j for j in rows if j['id']==id)
                if row['status'] not in ('queued','processing'):return row
                time.sleep(.1)
            raise AssertionError('job timeout')
        checks=[]
        try:
            ready()
            for username in ['owner06','other06']:
                assert call('auth/register',{'username':username,'password':'testing-pass-123','confirmation':'testing-pass-123'})[0]==201
            a=call('auth/login',{'username':'owner06','password':'testing-pass-123'})[1]['token']
            b=call('auth/login',{'username':'other06','password':'testing-pass-123'})[1]['token']
            source='题干,A,B,答案,章节\n原题,甲,乙,B,第一章\n缺答案,甲,乙,,第一章\n'.encode('utf-8')
            rid=os.urandom(16).hex();status,job=upload('original.csv',source,a,rid);assert status==200
            assert upload('original.csv',source,a,rid)[1]['id']==job['id']
            done=wait_job(job['id'],a);assert done['status']=='partial',done
            bank=done['bank_id'];questions=call(f'banks/{bank}/questions',token=a)[1]
            assert questions['total']==2
            assert questions['items'][0]['answer']=='B'
            assert questions['items'][1]['answer']=='' and not questions['items'][1]['can_grade']
            assert call(f'banks/{bank}/questions',token=b)[0]==404
            assert call(f'banks/{bank}/questions')[0]==401
            assert call(f'imports/{job["id"]}/evidence',token=b)[0]==404
            source_id=questions['items'][0]['source_attachment_id']
            assert base64.b64decode(call(f'banks/{bank}/assets/{source_id}',token=a)[1]['data'])==source
            assert call(f'banks/{bank}/assets/{source_id}',token=b)[0]==404
            for _ in range(2):
                assert call(f'imports/{job["id"]}/retry',{},a)[1]['bank_id']==bank
                assert upload('original.csv',source,a,rid)[1]['bank_id']==bank
            assert len(call('banks',token=a)[1])==1
            checks.append('HTTP upload, private questions/assets, originals, missing answer, idempotent commit')
            from docx import Document
            word = Document()
            word.add_paragraph('1、第一空（B），第二空（A）。')
            word.add_paragraph('A. 甲 B. 乙')
            word.add_paragraph('2–3题共用选项')
            word.add_paragraph('A. 丙 B. 丁')
            word.add_paragraph('（2）第一问（A）')
            word.add_paragraph('（3）第二问（B）')
            word.add_paragraph('4、表格选项（A）')
            word.add_paragraph('A.   B.')
            for value in ('甲', '乙'):
                word.add_table(rows=1, cols=1).cell(0, 0).text = value
            content = io.BytesIO()
            word.save(content)
            status, word_job = upload('groups.docx', content.getvalue(), a)
            assert status == 200
            imported = wait_job(word_job['id'], a)
            assert imported['status'] == 'partial', imported
            items = call(f'banks/{imported["bank_id"]}/questions', token=a)[1]['items']
            assert [(q['number'], q['answer']) for q in items] == [('1', 'B；A'), ('2', 'A'), ('3', 'B'), ('4', 'A')]
            assert items[0]['blanks'] == [{'number': 1, 'answer': 'B'}, {'number': 2, 'answer': 'A'}]
            assert items[1]['group']['number'] == '2-3'
            assert items[1]['options'] == items[2]['options']
            assert '（空 1）' in items[0]['practice_stem']
            assert [option['table']['rows'] for option in items[3]['options']] == [[['甲']], [['乙']]]
            assert '（A）' in items[3]['stem'] and '（A）' not in items[3]['practice_stem']
            assert all(q['can_grade'] and q['sources'][0]['paragraph'] for q in items), [(q['number'], q['issues']) for q in items]
            checks.append('Word grouped questions, shared options, ordered blanks and source persistence')
            # Mapping is explicit and private; no invalid/stale mapping can write a bank.
            mapping=upload('map.csv','foo,bar\n待映射原题,已有答案\n'.encode(),a)[1]
            mapped=wait_job(mapping['id'],a);assert mapped['status']=='mapping'
            assert call(f'imports/{mapping["id"]}/mapping',{'stem':0,'answer':1},b)[0]==404
            assert call(f'imports/{mapping["id"]}/mapping',{'stem':0,'answer':0},a)[0]==400
            assert call(f'imports/{mapping["id"]}/mapping',{'stem':0,'answer':1},a)[0]==204
            mapped=wait_job(mapping['id'],a);assert mapped['question_count']==1
            checks.append('field mapping, invalid mapping and ownership')
            # Queued cancellation with the worker stopped, then restart/retry.
            process.terminate();process.wait(timeout=10)
            db=sqlite3.connect(work/'auth.sqlite')
            account=db.execute("SELECT id FROM accounts WHERE username='owner06'").fetchone()[0]
            canceled=os.urandom(16).hex()
            db.execute("INSERT INTO import_jobs(id,owner_id,request_id,filename,mode,status,content,created_at) VALUES(?,?,?,'cancel.csv','direct','uploaded',?,unixepoch())",(canceled,account,os.urandom(16).hex(),source))
            db.execute("INSERT INTO import_processing(job_id,state) VALUES(?,'canceled')",(canceled,))
            recovered=os.urandom(16).hex()
            db.execute("INSERT INTO import_jobs(id,owner_id,request_id,filename,mode,status,content,created_at) VALUES(?,?,?,'restart.csv','direct','uploaded',?,unixepoch())",(recovered,account,os.urandom(16).hex(),source))
            db.execute("INSERT INTO import_processing(job_id,state) VALUES(?,'processing')",(recovered,))
            db.commit();db.close()
            process=start();ready()
            resumed=wait_job(recovered,a);assert resumed['bank_id']
            rows=call('imports',token=a)[1];assert next(j for j in rows if j['id']==canceled)['status']=='canceled'
            call(f'imports/{canceled}/retry',{},a);assert wait_job(canceled,a)['bank_id']
            checks.append('processing recovery after service restart; canceled job does not restart until retry')
            # A real active worker is killed on cancellation, with no late bank commit.
            slow=work/'slow.py';slow.write_text("import time\ntime.sleep(30)\n",encoding='utf-8')
            process.terminate();process.wait(timeout=10);env['BRUSH_DOCUMENT_SCRIPT']=str(slow)
            process=start();ready()
            pending=upload('cancel-active.csv',source,a)[1]
            for _ in range(50):
                status=next(j for j in call('imports',token=a)[1] if j['id']==pending['id'])['status']
                if status=='processing':break
                time.sleep(.1)
            assert status=='processing'
            before=len(call('banks',token=a)[1])
            assert call(f'imports/{pending["id"]}/cancel',{},a)[1]['status']=='canceled'
            time.sleep(1)
            assert len(call('banks',token=a)[1])==before
            checks.append('active cancellation fences late results')
            result={'passed':checks}
            (ROOT/'build/import06/http-results.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8')
            print(json.dumps(result,ensure_ascii=False))
        finally:
            process.terminate();process.wait(timeout=10);log.close()

if __name__=='__main__':run()
