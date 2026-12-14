"""Run with the previous and current release binaries, Pillow and tiktoken."""
import json
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile
import time

from PIL import Image
import tiktoken

old, new = map(lambda arg: Path(arg).resolve(), sys.argv[1:])
encoder = tiktoken.get_encoding('o200k_base')
keys = []
for frame in range(120):
    t = frame / 119
    keys.append([frame, 96*t*t*(3-2*t), 12*t*t*(3-2*t)])
layers = [dict(name=str(i), z=1, paint=[['rect', color, [150+i*80, 60, 16, 20]]])
          for i, color in enumerate(['ff0000','00ff00'])]
create = dict(cinema=True, create=dict(version=3, w=320, h=180, frames=120, fps=24, ambient=[1,1,1], layers=layers))
patches = [dict(cinema=True, base=0, patch=p) for p in
           [dict(camera=[[f,round(x,3),round(y,3)] for f,x,y in keys]), dict(pan=[[0,0,0],[119,96,12]])]]

def encode(row):
    return json.dumps(row, separators=(',',':'))+'\n'

def run(exe, rows, directory):
    wire = ''.join(map(encode, rows))
    start = time.perf_counter()
    out = subprocess.check_output([exe], input=wire, cwd=directory, text=True)
    elapsed = time.perf_counter()-start
    replies = [json.loads(line) for line in out.splitlines()]
    assert len(rows)==len(replies) and all('error' not in r for r in replies), replies[:3]
    return elapsed

def view(path, **args):
    return dict(tool='view', cinema=True, frame=60, path=path, **args)

print('camera patch tokens', [len(encoder.encode(encode(p))) for p in patches])
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    for i, exe in enumerate([old,new]):
        run(exe, [create,patches[i],dict(tool='export',cinema=True,path=f'{i}.apng')],root)
    with Image.open(root/'0.apng') as a, Image.open(root/'1.apng') as b:
        assert a.n_frames==b.n_frames==120
        for f,dx,dy in keys:
            a.seek(f)
            b.seek(f)
            assert a.info['duration']==b.info['duration'] and a.tobytes()==b.tobytes()
            for channel in (0,1):
                bounds = b.getchannel(channel).getbbox()
                assert bounds[:2]==(150+80*channel-round(dx),60-round(dy)), (f,bounds)
    print('120 frames, timing and both landmarks verified')
    large = dict(cinema=True, create=dict(create['create'],w=1920,h=1080))
    views = [view(f'{i}.png',rect=[x,y,256,256]) for i,(x,y) in
             enumerate((x,y) for y in [0,240,480] for x in [0,120,240,480])]
    times = [[],[]]
    for trial in range(5):
        for i in [trial%2,1-trial%2]:
            times[i].append(run([old,new][i],[large,patches[i],*views],root))
            data = [(root/f'{j}.png').read_bytes() for j in range(len(views))]
            if not trial and not i:
                baseline = data
            assert data==baseline
    print('12 crops seconds', times, 'medians', list(map(statistics.median,times)))
    run(new,[create,view('initial.png'),patches[1],view('moved.png'),
             dict(cinema=True,base=1,history='undo'),view('undo.png'),
             create,view('reset.png')],root)
    initial = (root/'initial.png').read_bytes()
    assert initial != (root/'moved.png').read_bytes()
    assert initial == (root/'undo.png').read_bytes() == (root/'reset.png').read_bytes()
