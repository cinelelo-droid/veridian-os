"""Retain U41 evidence with separate raw and normalized saved receipts."""

import hashlib
import json
from pathlib import Path

ROOT = Path('/workspace/veridian-os')
SCRATCH = Path('/workspace/scratch')
DEST = ROOT / 'kernel/logs/u41'


def stats(data):
    return {'sha256': hashlib.sha256(data).hexdigest(),
            'bytes': len(data), 'lf_count': data.count(b'\n')}


def retain(source, destination, normalize=False):
    source = Path(source)
    data = source.read_bytes()
    saved = data
    if normalize:
        lines = [line.rstrip(b' \t\r')
                 for line in data.replace(b'\r\n', b'\n').split(b'\n')]
        while lines and not lines[-1]:
            lines.pop()
        saved = b'\n'.join(lines) + (b'\n' if lines else b'')
    path = DEST / destination
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(saved)
    return {'raw_path': str(source), 'saved_path': str(path.relative_to(ROOT)),
            'normalization': 'CRLF to LF; strip trailing SP/TAB/CR; drop terminal blank lines' if normalize else 'byte-verbatim',
            'raw': stats(data), 'saved': stats(saved)}


def main():
    files = [
        ('u41-native-host-final.log', 'host/native-44.log'),
        ('u41-host-complete.log', 'host/regressions-135.log'),
        ('u41-observer-tests-final.log', 'host/observer-4.log'),
        ('u41-kernel-check.log', 'build/default-check.log'),
        ('u41-featured-content-check.log', 'build/featured-check.log'),
        ('u41-tcg-clock3/build.log', 'build/native-image.log'),
        ('u41-image-clock3-build.log', 'build/native-image-summary.log'),
        ('u41-base-init.log', 'baseline/init-build.log'),
        ('u41-base-shell-pm.log', 'baseline/shell-pm-build.log'),
        ('u41-base-boot.log', 'baseline/boot-summary.log'),
        ('u41-abi-content-final.log', 'abi/initial-content.log'),
        ('u41-abi-content-rebased.log', 'integration-probe/abi-failure.log'),
        ('u41-native-host-rebased.log', 'integration-probe/native-44.log'),
        ('u41-host-rebased.log', 'integration-probe/regressions-135.log'),
        ('u41-observer-tests-rebased.log', 'integration-probe/observer-4.log'),
        ('u41-kernel-check-rebased.log', 'integration-probe/default-check.log'),
        ('u41-featured-check-rebased.log', 'integration-probe/featured-check.log'),
        ('u41-tcg-rebased/build.log', 'integration-probe/native-image-build.log'),
    ]
    verbatim = [
        ('u41-host-drive-final/source-sha256.json', 'host/source-sha256.json'),
        ('u41-inherited-census.json', 'inherited-census.json'),
        ('u41-base-boot.py', 'baseline/reproduce-base-boot.py'),
        ('u41-host-tools-rebased-status.json', 'integration-probe/host-tools-status.json'),
        ('u41-native-build-rebased-status.json', 'integration-probe/build-status.json'),
        ('u41-host-drive-rebased/source-sha256.json', 'integration-probe/source-sha256.json'),
        ('u41-tcg-rebased/image.json', 'integration-probe/image.json'),
    ]
    for source, destination in [
        ('u41-tcg2', 'tcg/default-u41'),
        ('u41-base-tcg', 'tcg/default-baseline'),
        ('u41-tcg-final', 'tcg/auto-before-uart-change'),
        ('u41-tcg-interactive', 'tcg/auto-uart-one-byte'),
        ('u41-tcg-clock3', 'tcg/fixed3-final'),
    ]:
        files += [(source + '/' + name, destination + '/' + saved)
                  for name, saved in [('serial.raw.log', 'serial.log'),
                                      ('qemu.stderr.log', 'qemu.stderr.log')]]
        for name in ['session.json', 'image.json', 'early-diagnostic.json', 'apic-diagnostic.json']:
            if (SCRATCH / source / name).exists():
                verbatim.append((source + '/' + name, destination + '/' + name))
    receipts = []
    for source, destination in files:
        receipts.append(retain(SCRATCH / source, destination, normalize=True))
    for source, destination in verbatim:
        receipts.append(retain(SCRATCH / source, destination))
    result = {'initial_integration_base': 'df9d1096319cfc7ffc7aa3a05033d7133fa36784',
              'latest_integration_probe': '8d91458c2a4bf1eec5aa3312fd975a87df4ee79b',
              'receipts': receipts}
    (DEST / 'receipts.json').write_text(json.dumps(result, indent=2) + '\n')
    print('retained', len(receipts), 'artifacts')


if __name__ == '__main__':
    main()
