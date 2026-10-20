#!/usr/bin/env python3
"""Re-derive U75 gates at a clean delivery HEAD and verify all retained evidence."""
import datetime
import gzip
import hashlib
import json
import os
from pathlib import Path
import subprocess

ROOT=Path(__file__).resolve().parents[3]
SCRATCH=Path('/workspace/scratch')
OUT=ROOT/'kernel/logs/u75'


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
        if name not in data['legacy_observer_inputs']:assert digest(ROOT/name)==sha,name
    closure=json.loads((OUT/'tcg/contact-closure/image.json').read_text())
    for name,sha in closure['source_sha256'].items():assert digest(ROOT/name)==sha,name
    assert data['primary_native_verdict']=='BOUND' and data['closure_native_verdict']=='PASS'
    assert not data['full_replay_after_final_observer_fix_executed']
    original=gzip.decompress((OUT/'tcg/observer-source.py.gz').read_bytes())
    corrected=gzip.decompress((OUT/'tcg/contact-closure/corrected-full-observer.py.gz').read_bytes())
    assert original.replace(b"text('ada',lambda n:b'[CREATIVE] pixels=0 contacts=1 focus=0')",
                            b"text('ada',lambda n:b' contacts=1 focus=0 cell=')")==corrected
    assert corrected==(ROOT/'tools/run-u75-tcg.py').read_bytes()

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
        with (SCRATCH/f"u75-prepush-{c['name']}.log").open('w') as log:
            result=subprocess.run(c['argv'],cwd=c['cwd'],env=dict(os.environ,**c['env']),stdout=log,stderr=subprocess.STDOUT)
        item.update(exit=result.returncode,finished=datetime.datetime.now(datetime.timezone.utc).isoformat())
        report['checks'].append(item)
        (SCRATCH/'u75-prepush-receipt.json').write_text(json.dumps(report,indent=2)+'\n')
        assert result.returncode==0,c['name']
    base='186842a595adcf9ef708030c2a1812ae4a9c366c'
    assert not git('diff',base,'--',*data['protected_paths'])
    assert not git('status','--porcelain')
    report.update(verdict='PASS',artifact_count=len(data['artifacts']),
        native_sources_verified=len(image['source_sha256']),native_head=data['native_head'],
        finished=datetime.datetime.now(datetime.timezone.utc).isoformat())
    (SCRATCH/'u75-prepush-receipt.json').write_text(json.dumps(report,indent=2)+'\n')
    print(f"U75 delivery {head}: PASS; {len(data['artifacts'])} artifacts, all source pins and six gates")


if __name__=='__main__':
    main()
