#!/usr/bin/env python3
"""Re-derive U73 gates at a clean delivery HEAD and verify all retained evidence."""
import datetime
import gzip
import hashlib
import json
import os
from pathlib import Path
import subprocess

ROOT=Path(__file__).resolve().parents[3]
SCRATCH=Path('/workspace/scratch')
OUT=ROOT/'kernel/logs/u73'


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def main():
    def git(*args):
        return subprocess.check_output(['git',*args],cwd=ROOT)
    assert not git('status','--porcelain'), 'delivery verification requires a clean tree'
    head=git('rev-parse','HEAD').decode().strip()
    report={'head':head,'started':datetime.datetime.now(datetime.timezone.utc).isoformat(),'checks':[]}
    data=json.loads((OUT/'validation.json').read_text())
    assert data['verdict']=='PASS'
    assert digest(OUT/'collect-evidence.py')==data['collector_sha256']
    for name,record in data['artifacts'].items():
        p=ROOT/name
        assert p.stat().st_size==record['bytes'] and digest(p)==record['sha256'],name
        raw=gzip.decompress(p.read_bytes()) if record['gzip'] else p.read_bytes()
        assert len(raw)==record['source_bytes'] and hashlib.sha256(raw).hexdigest()==record['source_sha256']
    image=json.loads((OUT/'tcg/image.json').read_text())
    for name,sha in image['source_sha256'].items():
        assert digest(ROOT/name)==sha,name
    for name in ['gui','sdk','process','launch']:
        pins=json.loads((OUT/f'host/{name}-sources.json').read_text())
        for source,sha in pins.items():
            assert digest(ROOT/source)==sha,(name,source)
    compiled=json.loads((OUT/'checks/source-compile-command.json').read_text())
    assert digest(compiled['binary'])==compiled['binary_sha256']
    assert not git('diff',compiled['head'],'--','kernel/tests/r01a-host/src')
    commands=json.loads((OUT/'checks/checks.json').read_text())
    assert len(commands)==6
    for c in commands:
        item={key:c[key] for key in ['name','argv','cwd','env']}
        item.update(head=head,started=datetime.datetime.now(datetime.timezone.utc).isoformat())
        with (SCRATCH/f"u73-prepush-{c['name']}.log").open('w') as log:
            result=subprocess.run(c['argv'],cwd=c['cwd'],env=dict(os.environ,**c['env']),stdout=log,stderr=subprocess.STDOUT)
        item.update(exit=result.returncode,finished=datetime.datetime.now(datetime.timezone.utc).isoformat())
        report['checks'].append(item)
        (SCRATCH/'u73-prepush-receipt.json').write_text(json.dumps(report,indent=2)+'\n')
        assert result.returncode==0,c['name']
    base='8b8baa7572868c445ab2e3bb2d390612b0930b21'
    assert not git('diff',base,'--',*data['protected_paths'])
    assert not git('status','--porcelain')
    report.update(verdict='PASS',artifact_count=len(data['artifacts']),
        native_sources_verified=len(image['source_sha256']),native_head=data['native_head'],
        finished=datetime.datetime.now(datetime.timezone.utc).isoformat())
    (SCRATCH/'u73-prepush-receipt.json').write_text(json.dumps(report,indent=2)+'\n')
    print(f"U73 delivery {head}: PASS; {len(data['artifacts'])} artifacts, all source pins and six gates")


if __name__=='__main__':
    main()
