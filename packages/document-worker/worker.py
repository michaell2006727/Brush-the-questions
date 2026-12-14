"""Private subprocess protocol: bounded input file -> JSON result file, no stdout data."""
import json
import os
import sys
from pathlib import Path
from parser import parse, ParseFailure

if __name__ == '__main__':
    if os.name == 'posix':
        import resource
        # Darwin rejects address/data limits; the Rust parent bounds the process
        # group's resident memory there. Linux retains its address-space cap.
        if sys.platform != 'darwin':
            resource.setrlimit(resource.RLIMIT_AS, (1536*1024*1024, 1536*1024*1024))
        resource.setrlimit(resource.RLIMIT_CPU, (240, 240))
    argument = sys.argv[1]
    if os.name == 'nt' and argument.startswith('\\\\?\\'):
        argument = argument[4:]
    work = Path(argument).resolve()
    try:
        request = json.loads((work / 'request.json').read_text(encoding='utf-8'))
        result = parse(work / ('input' + request['extension']), request.get('mapping'))
        result['ok'] = True
    except ParseFailure as error:
        result = {'ok': False, 'error': str(error)}
    except Exception:
        # Never return private paths, XML, OCR text or raw library errors in logs/errors.
        result = {'ok': False, 'error': '文档读取失败，请检查格式、加密状态或稍后重试。'}
    output = work / 'result.json'
    payload = json.dumps(result, ensure_ascii=False).encode('utf-8')
    if len(payload) > 96 * 1024 * 1024:
        payload = json.dumps({'ok': False, 'error': '处理结果过大，请拆分文档。'}, ensure_ascii=False).encode('utf-8')
    output.write_bytes(payload)
