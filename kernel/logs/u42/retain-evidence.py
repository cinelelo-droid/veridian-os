"""Save U42 logs with separate raw and normalized artifact receipts."""

import hashlib
from pathlib import Path

ROOT = Path('/workspace/veridian-os')
DEST = ROOT / 'kernel/logs/u42'


def stats(data):
    return {'sha256': hashlib.sha256(data).hexdigest(),
            'bytes': len(data), 'lf_count': data.count(b'\n')}


def retain(source, relative, normalize=False):
    source = Path(source)
    raw = source.read_bytes()
    saved = raw
    if normalize:
        lines = [line.rstrip(b' \t\r') for line in raw.replace(b'\r\n', b'\n').split(b'\n')]
        while lines and not lines[-1]:
            lines.pop()
        saved = b'\n'.join(lines) + (b'\n' if lines else b'')
    path = DEST / relative
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(saved)
    return {'raw_path': str(source), 'saved_path': str(path.relative_to(ROOT)),
            'normalization': 'CRLF to LF; trailing SP/TAB/CR stripped; terminal blank lines dropped' if normalize else 'byte-verbatim',
            'raw': stats(raw), 'saved': stats(saved)}
