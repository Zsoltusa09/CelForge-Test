"""Package the Pixel-Art-216 skill and Rust executables without other working files."""
import argparse
import hashlib
from pathlib import Path
import platform
import zipfile

root = Path(__file__).resolve().parent
parser = argparse.ArgumentParser()
parser.add_argument('output')
args = parser.parse_args()
out = Path(args.output).resolve()
out.mkdir(parents=True, exist_ok=True)
if (platform.system(), platform.machine()) != ('Linux', 'x86_64'):
    raise SystemExit('Build these archives on Linux x86-64.')
skill = root / '.agents/skills/celforge-test'
cli = root / 'target/release/celforge'
editor = root / 'target/release/cel-editor'
files = {'SKILL.md': skill/'SKILL.md', 'PLANNER.md': skill/'PLANNER.md', 'DRAWING.md': skill/'DRAWING.md', 'REVIEWER.md': skill/'REVIEWER.md', 'scripts/run.py': skill/'scripts/run.py',
         'bin/celforge': cli, 'LICENSE': root/'LICENSE', 'THIRD_PARTY.txt': root/'THIRD_PARTY.txt'}
refs = skill/'references'
pack = refs/'Pixel-Art-216'
names = ['index.json'] + [f'overview-{i}.jpg' for i in range(1,5)]
paths = [refs/name for name in names]
paths.extend(pack/name for name in ['README.md','viewer.html','sequences.json','metadata.jsonl'])
for ext in ('png','txt'):
    items = list(pack.rglob('*.'+ext))
    if len(items) != 256:
        raise SystemExit(f'Expected 256 {ext} files')
    paths.extend(sorted(items))
for path in paths:
    if not path.is_file() or not path.resolve().is_relative_to(refs.resolve()):
        raise SystemExit(f'Invalid reference {path}')
    files[path.relative_to(skill).as_posix()] = path
with zipfile.ZipFile(out/'celforge-test.zip','w',zipfile.ZIP_DEFLATED) as z:
    for name, path in files.items():
        z.write(path,'celforge-test/'+name)
    z.writestr('celforge-test/bin/sha256.txt',hashlib.sha256(cli.read_bytes()).hexdigest())
with zipfile.ZipFile(out/'CelForge-Test-linux-x86_64.zip','w',zipfile.ZIP_DEFLATED) as z:
    for path in [cli,editor,root/'LICENSE',root/'THIRD_PARTY.txt']:
        z.write(path,path.name)
(out/'SHA256SUMS.txt').write_text(''.join(hashlib.sha256((out/n).read_bytes()).hexdigest()+'  '+n+'\n'
    for n in ('celforge-test.zip','CelForge-Test-linux-x86_64.zip')))
