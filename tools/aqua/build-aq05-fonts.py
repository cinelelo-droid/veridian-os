#!/usr/bin/env python3
"""AQ05: subset Inter 4.1 (SIL OFL 1.1) to Latin-1 + UI punctuation for console.

Usage: build-aq05-fonts.py <Inter-4.1 extracted dir> [--check]
Inputs: extras/ttf/Inter-Regular.ttf and Inter-SemiBold.ttf from
https://github.com/rsms/inter/releases/download/v4.1/Inter-4.1.zip
(sha256 9883fdd4a49d4fb66bd8177ba6625ef9a64aa45899767dde3d36aa425756b11e).
Keeps only glyf outlines, metrics, cmap and the GPOS `kern` feature; drops
hinting, names beyond 0-2, GSUB and other layout features.
"""
import hashlib, json, subprocess, sys, tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ASSETS = ROOT / 'console/assets'
UNICODES = 'U+0020-007E,U+00A0-00FF,U+2013,U+2014,U+2018,U+2019,U+201C,U+201D,U+2022,U+2026,U+20AC,U+2190-2193,U+2318,U+2325,U+21E7,U+2303'
FACES = {'inter-regular-latin1.ttf': 'Inter-Regular.ttf', 'inter-semibold-latin1.ttf': 'Inter-SemiBold.ttf'}


def subset(source, target):
    subprocess.run(['pyftsubset', str(source), '--unicodes=' + UNICODES, '--layout-features=kern',
                    '--no-hinting', '--drop-tables+=DSIG,STAT,meta,GDEF,GSUB,gasp,post',
                    '--name-IDs=0,1,2', '--no-glyph-names', '--output-file=' + str(target)], check=True)


def main():
    inter = Path(sys.argv[1])
    check = '--check' in sys.argv
    record = {'upstream': 'Inter 4.1, https://github.com/rsms/inter, SIL Open Font License 1.1',
              'unicodes': UNICODES, 'faces': {}}
    with tempfile.TemporaryDirectory() as tmp:
        for out, name in FACES.items():
            source = inter / 'extras/ttf' / name
            built = Path(tmp) / out
            subset(source, built)
            data = built.read_bytes()
            record['faces'][out] = {'input': name, 'input_sha256': hashlib.sha256(source.read_bytes()).hexdigest(),
                                    'bytes': len(data), 'sha256': hashlib.sha256(data).hexdigest()}
            if check:
                if (ASSETS / out).read_bytes() != data:
                    sys.exit(f'{out} differs from a fresh subset')
            else:
                (ASSETS / out).write_bytes(data)
    if not check:
        (ASSETS / 'aq05-fonts.json').write_text(json.dumps(record, indent=2) + '\n')
    print(json.dumps(record, indent=2))


if __name__ == '__main__':
    main()
