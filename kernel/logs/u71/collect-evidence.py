#!/usr/bin/env python3
"""Retain only verified U71 results; fail on stale sources, images or test receipts."""
import gzip
import hashlib
import importlib
import json
from pathlib import Path
import re
import subprocess
import sys
from PIL import Image

ROOT = Path(__file__).resolve().parents[3]
SCRATCH = Path('/workspace/scratch')
OUT = ROOT / 'kernel/logs/u71'
sys.path.insert(0, str(ROOT / 'tools'))
native = importlib.import_module('run-u71-tcg')
BASE = '3d7a9b5d605dc8aaf2b07c75b3aad52f517f9037'


def sha(data):
    return hashlib.sha256(data).hexdigest()


def git(*argv):
    return subprocess.check_output(['git', *argv], cwd=ROOT)


def main():
    run = SCRATCH / 'u71-delivery-tcg'
    session = json.loads((run / 'session.json').read_text())
    image = json.loads((run / 'image.json').read_text())
    command = json.loads((SCRATCH / 'u71-delivery-command.json').read_text())
    assert session['verdict'] == 'PASS' and session['backend'] == 'TCG' and session['smp'] == 1
    assert not session['dirty'] and command['exit'] == 0 and command['head'] == session['head']
    completed=next(r for r in session['commands']if r.get('native_workbench_complete'))
    assert completed['physical_input_batch_limit']==4 and completed['set2_bytes_upper_bound']==12
    assert completed['input_batches']
    assert all(1<=b['logical_characters']<=4 and b['set2_bytes_upper_bound']<=12 and b['set2_bytes_upper_bound']==3*(b['logical_characters']+b['shifted_characters']) for b in completed['input_batches'])
    native.validate(image, run)
    for name, digest in image['source_sha256'].items():
        assert sha((ROOT / name).read_bytes()) == digest, name
        assert sha(git('show', session['head']+':'+name)) == digest, name
    for name,digest in image['sha256'].items():
        if name!='d1.img': assert sha((run/name).read_bytes())==digest,name
    builder=importlib.import_module('build_d1_disk')
    before=builder.build_image(extras=[('runtime.elf',(run/'stage/user-bye.elf').read_bytes()),('binary.bin',(run/'binary.bin').read_bytes())])
    after=(run/'d1.img').read_bytes()
    assert sha(before)==image['sha256']['d1.img']
    offset=int.from_bytes(before[16+3*80+64:16+3*80+72],'little')*512
    pattern=bytearray(range(256))*2;pattern[:22]=b'VERIDIAN-P27-SVC-WRITE'
    assert after[:offset]==before[:offset] and after[offset+512:]==before[offset+512:]
    assert after[offset:offset+512]==pattern
    artifacts = {}

    def keep(source, name, compress=False):
        source = Path(source)
        raw = source.read_bytes()
        data = gzip.compress(raw, compresslevel=9, mtime=0) if compress else raw
        target = OUT / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
        artifacts[str(target.relative_to(ROOT))] = dict(bytes=len(data), sha256=sha(data),
            source=str(source), source_bytes=len(raw), source_sha256=sha(raw), gzip=compress)

    for name in ['session.json','image.json','resource-survey.json']:
        keep(run/name, 'tcg/'+name)
    for name in ['serial.raw.log','build.log','qemu.stderr.log']:
        keep(run/name, 'tcg/'+name+'.gz', True)
    keep(SCRATCH/'u71-delivery-command.json', 'tcg/command.json')
    keep(SCRATCH/'u71-delivery.log', 'tcg/runner.log.gz', True)
    keep(SCRATCH/'u71-qemu-version.log','tcg/qemu-version.log.gz',True)
    for source, name in [(run/'stage/console.elf','console.elf.gz'), (run/'esp/EFI/veridian/init.elf','init.elf.gz')]:
        keep(source,'tcg/'+name,True)
    captures = []
    text_masks = 0
    for record in session['commands']:
        if 'screenshot' not in record:
            continue
        p = run/record['screenshot']
        assert sha(p.read_bytes()) == record['sha256']
        frame = Image.open(p).convert('RGB')
        assert frame.size == (800,600)
        for mask in record['workbench_glyphs_verified']:
            native.u57.verify_text(frame, mask['font'], mask['x'], mask['y'], mask['text'], tuple(mask['ink']), tuple(mask['background']))
            text_masks += 1
        # Recheck the original physical pointer outline/face independently.
        x,y = record['pointer_position']
        assert record['actual_pointer_pixels_verified']
        palette=record['palette']
        assert all(frame.getpixel((x+dx,y+dy))==tuple(palette['paper'] if native.u57.u56.FACE[dy] & (1<<dx) else palette['ink'])
            for dy in range(min(20,600-y)) for dx in range(min(14,800-x)) if native.u57.u56.OUTLINE[dy] & (1<<dx))
        keep(p,'tcg/'+p.name)
        captures.append(p.name)
    assert len(captures) == 10 and text_masks == 25
    attempts=[]
    for p in sorted(run.glob('*.png')):
        if p.name not in captures:
            keep(p,'findings/native-snapshot-attempts/'+p.name)
            attempts.append(p.name)

    suites = [('gui','u71-presentation-host','u71-presentation-host.log',287),
              ('sdk','u71-sdk','u71-sdk.log',178),('process','u71-process','u71-process.log',71),
              ('launch','u71-launch','u71-launch.log',113)]
    hosts = {}
    for name, folder, logfile, count in suites:
        pins=json.loads((SCRATCH/folder/'source-sha256.json').read_text())
        for source,digest in pins.items():
            assert sha((ROOT/source).read_bytes())==digest, (name,source)
        log=(SCRATCH/logfile).read_text()
        assert re.search(rf'test result: ok\. {count} passed; 0 failed;',log),name
        keep(SCRATCH/folder/'source-sha256.json',f'host/{name}-sources.json')
        keep(SCRATCH/logfile,f'host/{name}.log.gz',True)
        hosts[name]={'passed':count,'failed':0,'source_pins':len(pins)}
    # SDK validation used the unchanged executable from U70; prove byte identity.
    assert (run/'stage/user-bye.elf').read_bytes()==(SCRATCH/'u70-final-tcg/stage/user-bye.elf').read_bytes()
    checks=json.loads((SCRATCH/'u71-checks.json').read_text())
    assert len(checks)==6 and all(c['exit']==0 for c in checks)
    compiled=json.loads((SCRATCH/'u71-source-compile-command.json').read_text())
    assert compiled['exit']==0 and compiled['fresh_compilation'] and not compiled['dirty']
    assert sha(Path(compiled['binary']).read_bytes())==compiled['binary_sha256']
    assert sha((ROOT/'kernel/tests/r01a-host/src/lib.rs').read_bytes())==compiled['registry_sha256']
    assert not git('diff',compiled['head'],'--','kernel/tests/r01a-host/src')
    assert len(compiled['inherited_exclusions'])==43
    assert 'test result: ok. 696 passed; 0 failed;' in (SCRATCH/'u71-source-compile.log').read_text()
    assert 'test result: ok. 696 passed; 0 failed;' in (SCRATCH/'u71-carried-source.log').read_text()
    for name in ['source-compile-command.json','source-current-command.json','carried-source-provenance.json','checks.json']:
        keep(SCRATCH/('u71-'+name),'checks/'+name)
    for name in ['source-compile','carried-source','cargo-1','cargo-2','abi','manifest','parked']:
        keep(SCRATCH/('u71-'+name+'.log'),'checks/'+name+'.log.gz',True)
    for name in ['observers-all','fonts','format']:
        keep(SCRATCH/('u71-'+name+'.log'),'checks/'+name+'.log.gz',True)
    assert 'Ran 37 tests' in (SCRATCH/'u71-observers-all.log').read_text()
    assert '11906 bytes; CHECK PASS' in (SCRATCH/'u71-fonts.log').read_text()
    formatting=json.loads((SCRATCH/'u71-format-command.json').read_text())
    assert formatting['exit']==0 and formatting['files']==12
    keep(SCRATCH/'u71-format-command.json','checks/format-command.json')
    for name in ['cache-recovery.json','resource-negative-initial.log','shared-render-trial.patch','render-host.log','render-build.log']:
        keep(SCRATCH/('u71-'+name),'findings/'+name+('.gz' if not name.endswith('.json') else ''),not name.endswith('.json'))
    for name in ['source-first-command.json','source-first-provenance.json','interrupted-native.json']:
        keep(SCRATCH/('u71-'+name),'findings/'+name)
    keep(SCRATCH/'u71-source-first-failure.log','findings/source-first-failure.log.gz',True)
    initial=SCRATCH/'u71-native-tcg'
    first=json.loads((initial/'session.json').read_text())
    first_image=json.loads((initial/'image.json').read_text())
    assert first['verdict']=='BOUND' and not first['dirty']
    for name,digest in first_image['source_sha256'].items():
        assert sha(git('show',first['head']+':'+name))==digest,name
    for name in ['session.json','image.json','notes-document-template.png']:
        keep(initial/name,'findings/menu-overlap/'+name)
    keep(initial/'serial.raw.log','findings/menu-overlap/serial.raw.log.gz',True)
    keep(SCRATCH/'u71-native-command.json','findings/menu-overlap/command.json')
    keep(SCRATCH/'u71-native.log','findings/menu-overlap/runner.log.gz',True)
    presentation=SCRATCH/'u71-final-tcg'
    old_session=json.loads((presentation/'session.json').read_text())
    old_image=json.loads((presentation/'image.json').read_text())
    assert not old_session['dirty']
    for name,digest in old_image['source_sha256'].items():
        assert sha(git('show',old_session['head']+':'+name))==digest,name
    for name in ['session.json','image.json']:
        keep(presentation/name,'findings/presentation-before/'+name)
    keep(presentation/'serial.raw.log','findings/presentation-before/serial.raw.log.gz',True)
    keep(SCRATCH/'u71-final-command.json','findings/presentation-before/command.json')
    keep(SCRATCH/'u71-final.log','findings/presentation-before/runner.log.gz',True)
    for p in sorted(presentation.glob('*.png')):
        keep(p,'findings/presentation-before/'+p.name)
    mapping=SCRATCH/'u71-release-tcg'
    mapping_session=json.loads((mapping/'session.json').read_text())
    mapping_image=json.loads((mapping/'image.json').read_text())
    assert mapping_session['verdict']=='BOUND' and not mapping_session['dirty']
    for name,digest in mapping_image['source_sha256'].items():
        assert sha(git('show',mapping_session['head']+':'+name))==digest,name
    for name in ['session.json','image.json']:
        keep(mapping/name,'findings/observer-mapping/'+name)
    for name in ['serial.raw.log','qemu.stderr.log']:
        keep(mapping/name,'findings/observer-mapping/'+name+'.gz',True)
    keep(SCRATCH/'u71-release-command.json','findings/observer-mapping/command.json')
    keep(SCRATCH/'u71-release.log','findings/observer-mapping/runner.log.gz',True)
    keep(SCRATCH/'u71-observer-mapping-interruption.json','findings/observer-mapping/interruption.json')
    for p in sorted(mapping.glob('*.png')):
        keep(p,'findings/observer-mapping/'+p.name)
    synchronization=SCRATCH/'u71-verified-tcg'
    sync_session=json.loads((synchronization/'session.json').read_text())
    sync_image=json.loads((synchronization/'image.json').read_text())
    assert sync_session['verdict']=='BOUND' and not sync_session['dirty']
    for name,digest in sync_image['source_sha256'].items():
        assert sha(git('show',sync_session['head']+':'+name))==digest,name
    for name in ['session.json','image.json']:
        keep(synchronization/name,'findings/observer-synchronization/'+name)
    for name in ['serial.raw.log','qemu.stderr.log']:
        keep(synchronization/name,'findings/observer-synchronization/'+name+'.gz',True)
    keep(SCRATCH/'u71-verified-command.json','findings/observer-synchronization/command.json')
    keep(SCRATCH/'u71-verified.log','findings/observer-synchronization/runner.log.gz',True)
    for p in sorted(synchronization.glob('*.png')):
        keep(p,'findings/observer-synchronization/'+p.name)
    interrupted=SCRATCH/'u71-detached-interruption-tcg'
    interrupted_image=json.loads((interrupted/'image.json').read_text())
    interrupted_command=json.loads((SCRATCH/'u71-detached-interruption-command.json').read_text())
    assert 'exit' not in interrupted_command and not (interrupted/'session.json').exists()
    for name,digest in interrupted_image['source_sha256'].items():
        assert sha(git('show',interrupted_command['head']+':'+name))==digest,name
    keep(interrupted/'image.json','findings/detached-interruption/image.json')
    keep(interrupted/'serial.raw.log','findings/detached-interruption/serial.raw.log.gz',True)
    keep(SCRATCH/'u71-detached-interruption-command.json','findings/detached-interruption/command.json')
    keep(SCRATCH/'u71-detached-interruption.log','findings/detached-interruption/runner.log.gz',True)
    protected=['kernel/src','shared','shell','tmpfs','userland_rt','libveridian','registry','pm','user','manifest','Cargo.toml','agent.ld','console/assets','docs/ring0','conformance/abi-freeze-1.0.manifest.txt']
    assert not git('diff',BASE,'--',*protected)
    previous=git('show',BASE+':TRACK-U-NATIVE-USERLAND.md')
    ledger=(ROOT/'TRACK-U-NATIVE-USERLAND.md').read_bytes()
    assert ledger.startswith(previous) and ledger[len(previous):].count(b'| U71 |')==1
    changed_elfs=[]
    for p in sorted((run/'stage').glob('*.elf')):
        old=SCRATCH/'u70-final-tcg/stage'/p.name
        assert old.exists()
        if old.read_bytes()!=p.read_bytes():changed_elfs.append(p.name)
    assert changed_elfs==['console.elf'],changed_elfs
    report={'verdict':'PASS','native_head':session['head'],'native_clean_start':True,
        'native_source_pins':len(image['source_sha256']),'implementation_groups':15,
        'qemu_version':(SCRATCH/'u71-qemu-version.log').read_text().splitlines()[0],
        'console':{'band':image['console_band'],'load_pages':image['console_load_pages'],'stack_pages':4,'ddenv_pages':1,'demand':image['console_demand'],'headroom':140-image['console_demand']},
        'host':hosts,'source':{'selected_passed':696,'inherited_exclusions':43,'fresh_compilation':True,'compiled_test_cases':compiled['compiled_test_cases'],'full_suite_executed':False},
        'native_captures':captures,'retained_snapshot_attempts':attempts,'independently_rechecked_text_masks':text_masks,
        'independently_rechecked_pointer_masks':len(captures),'disk_mutation':'only established P27 startup512-byte service-write sector',
        'stage_elfs_changed_from_u70':changed_elfs,'init_elf_changed':'explicit staging relocation',
        'protected_paths':protected,'collector_sha256':sha(Path(__file__).read_bytes()),'artifacts':artifacts}
    (OUT/'validation.json').write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps({k:report[k] for k in ['verdict','native_head','native_source_pins','console','host','source','independently_rechecked_text_masks']}))


if __name__=='__main__':
    main()
