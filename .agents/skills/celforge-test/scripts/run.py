"""Launch CelForge Test with the caller's working directory and JSONL streams."""
from pathlib import Path
import hashlib
import os
import platform
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[1]
bundled = root / 'bin/celforge'
override = os.environ.get('CELFORGE_TEST_BIN')
if override:
    exe = Path(override).resolve(strict=True)
elif bundled.is_file() and platform.system() == 'Linux' and platform.machine() == 'x86_64':
    # Extraction tools sometimes strip executable bits. Keep the installation read-only.
    data = bundled.read_bytes()
    if hashlib.sha256(data).hexdigest() != (bundled.parent / 'sha256.txt').read_text().strip():
        raise SystemExit('CelForge Test checksum mismatch')
    with tempfile.TemporaryDirectory() as d:
        exe = Path(d) / 'celforge'
        exe.write_bytes(data)
        exe.chmod(0o700)
        raise SystemExit(subprocess.call([exe, *sys.argv[1:]]))
else:
    exe = root.parent.parent.parent / 'target/release/celforge'
    if not exe.is_file():
        raise SystemExit('Build CelForge Test with cargo build --release or set CELFORGE_TEST_BIN.')
os.execv(exe, [str(exe), *sys.argv[1:]])
