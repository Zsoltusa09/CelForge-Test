"""Verify the standalone skill with no checkout, PATH or external assets."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile

with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    with zipfile.ZipFile(sys.argv[1]) as z:
        assert z.testzip() is None
        extra = set()
        if b'Pixel-Art-216' in z.read('celforge-test/SKILL.md'):
            refs = 'celforge-test/references/'
            pack = refs+'Pixel-Art-216/'
            sheets = json.loads(z.read(refs+'index.json'))
            assert set(sheets) == set('1234') and all(len(v)==64 for v in sheets.values())
            images = {name for sheet in sheets.values() for name in sheet}
            assert len(images)==256
            sequences = json.loads(z.read(pack+'sequences.json'))
            assert len(sequences)==16 and all(v and set(v)<=images for v in sequences.values())
            extra = {refs+'index.json', *(refs+f'overview-{i}.jpg' for i in sheets)}
            extra.update(pack+n for n in ('README.md','metadata.jsonl','viewer.html','sequences.json'))
            extra.update(pack+n for n in images)
            extra.update(pack+n[:-4]+'.txt' for n in images)
        assert set(z.namelist()) == extra | {'celforge-test/'+name for name in
            ('SKILL.md','PLANNER.md','DRAWING.md','REVIEWER.md','scripts/run.py','LICENSE','THIRD_PARTY.txt','bin/celforge','bin/sha256.txt')}
        assert b'[PLANNER.md](PLANNER.md)' in z.read('celforge-test/SKILL.md')
        assert b'[DRAWING.md](DRAWING.md)' in z.read('celforge-test/SKILL.md')
        assert b'1920' in z.read('celforge-test/DRAWING.md')
        assert b'two consecutive clean full reviews' in z.read('celforge-test/REVIEWER.md')
        assert b'[REVIEWER.md](REVIEWER.md)' in z.read('celforge-test/SKILL.md')
        assert b'UNVERIFIED' in z.read('celforge-test/REVIEWER.md')
        z.extractall(root)
    def run(rows,*args):
        data = ''.join(json.dumps(r)+'\n' for r in rows)
        result = subprocess.check_output([sys.executable,'-I',root/'celforge-test/scripts/run.py',*args],
            text=True,cwd=root,input=data,env={'PATH':'','HOME':tmp,'TMPDIR':tmp})
        return [json.loads(s) for s in result.splitlines()]
    responses = run([
        dict(cinema=True,create=dict(version=3,w=8,h=8,frames=2,fps=24)),
        dict(tool='view',cinema=True,frame=1,path='sample.png'),
        dict(tool='export',cinema=True,path='sample.apng'),
        dict(tool='inspect',metrics=True),
        dict(tool='inspect',motion_ref='walk'),
        dict(tool='inspect',refs={}),
        dict(tool='view',ref='missing')])
    assert responses[3]['calls']==3 and responses[3]['request_bytes']>0
    assert all('unavailable' in r['error'] for r in responses[4:])
    assert (root/'sample.png').read_bytes().startswith(b'\x89PNG')
    assert b'acTL' in (root/'sample.apng').read_bytes()
    tools = run([dict(jsonrpc='2.0',id=1,method='tools/list')],'mcp')[0]
    assert [t['name'] for t in tools['result']['tools']]==['edit','inspect','view','export']
print('Standalone ZIP, offline CLI, export, metrics, disabled engine reference API and MCP passed')
