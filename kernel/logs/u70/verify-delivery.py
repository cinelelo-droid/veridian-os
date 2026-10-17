"""Re-derive mandatory checks at a clean delivery HEAD and verify retained pins."""
import datetime
import gzip
import hashlib
import json
import os
from pathlib import Path
import subprocess
ROOT = Path(__file__).resolve().parents[3]
SCRATCH = Path('/workspace/scratch')
DEST = Path(__file__).resolve().parent
load = lambda p: json.loads(Path(p).read_text())
sha = lambda p: hashlib.sha256(Path(p).read_bytes()).hexdigest()
def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT, text=True).strip()
def main():
    assert not git('status', '--porcelain')
    head = git('rev-parse', 'HEAD')
    receipt = {'head': head, 'clean': True, 'started': datetime.datetime.now(datetime.timezone.utc).isoformat(), 'checks': []}
    for item in load(DEST / 'checks/commands.json'):
        if item['name'] == 'carried-source':
            provenance = load(DEST / 'checks/carried-source-provenance.json')
            assert sha(item['argv'][0]) == provenance['binary_sha256']
        log = SCRATCH / ('u70-prepush-' + item['name'] + '.log')
        with log.open('w') as out:
            status = subprocess.run(item['argv'], cwd=item['cwd'], env=dict(os.environ, **item['env']), stdout=out, stderr=subprocess.STDOUT).returncode
        assert status == 0, (item['name'], log)
        if item['name'] == 'carried-source':
            assert '696 passed; 0 failed;' in log.read_text()
        receipt['checks'].append({'name': item['name'], 'argv': item['argv'], 'exit': status, 'log': str(log)})
    validation = load(DEST / 'validation.json')
    assert validation['status'] == 'PASS' and validation['implementations'] == 5
    assert sha(DEST / 'collect-evidence.py') == validation['collector_sha256']
    for item in validation['artifacts']:
        path = ROOT / item['saved_path']
        assert sha(path) == item['saved']['sha256'], path
        assert path.stat().st_size == item['saved']['bytes'], path
        if path.suffix == '.gz':
            gzip.decompress(path.read_bytes())
    for name in ['desktop', 'sdk', 'process', 'launch']:
        for source, digest in load(DEST / f'host/{name}-sources.json').items():
            assert sha(ROOT / source) == digest, source
    image = load(DEST / 'tcg/image.json')
    for source, digest in image['source_sha256'].items():
        assert sha(ROOT / source) == digest, source
    protected = load(DEST / 'checks/protected.json')
    assert not git('diff', '--name-only', protected['base'], '--', *protected['protected_paths'])
    assert not git('status', '--porcelain') and git('rev-parse', 'HEAD') == head
    receipt.update(status='PASS', artifacts_verified=len(validation['artifacts']), sources_verified=True,
                   finished=datetime.datetime.now(datetime.timezone.utc).isoformat())
    (SCRATCH / 'u70-prepush-receipt.json').write_text(json.dumps(receipt, indent=2) + '\n')
    print('U70 clean delivery PASS', head, len(validation['artifacts']), 'artifacts')
if __name__ == '__main__':
    main()
