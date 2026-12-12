"""Package the minimal skill and Rust executables without other working files."""
import hashlib
from pathlib import Path
import platform
import sys
import zipfile

root = Path(__file__).resolve().parent
out = Path(sys.argv[1]).resolve()
out.mkdir(parents=True, exist_ok=True)
if (platform.system(), platform.machine()) != ('Linux', 'x86_64'):
    raise SystemExit('Build these archives on Linux x86-64.')
skill = root / '.agents/skills/celforge-test'
cli = root / 'target/release/celforge'
editor = root / 'target/release/cel-editor'
files = {'SKILL.md': skill/'SKILL.md', 'scripts/run.py': skill/'scripts/run.py',
         'bin/celforge': cli, 'LICENSE': root/'LICENSE', 'THIRD_PARTY.txt': root/'THIRD_PARTY.txt'}
with zipfile.ZipFile(out/'celforge-test.zip','w',zipfile.ZIP_DEFLATED) as z:
    for name, path in files.items():
        z.write(path,'celforge-test/'+name)
    z.writestr('celforge-test/bin/sha256.txt',hashlib.sha256(cli.read_bytes()).hexdigest())
with zipfile.ZipFile(out/'CelForge-Test-linux-x86_64.zip','w',zipfile.ZIP_DEFLATED) as z:
    for path in [cli,editor,root/'LICENSE',root/'THIRD_PARTY.txt']:
        z.write(path,path.name)
(out/'SHA256SUMS.txt').write_text(''.join(hashlib.sha256((out/n).read_bytes()).hexdigest()+'  '+n+'\n'
    for n in ('celforge-test.zip','CelForge-Test-linux-x86_64.zip')))
