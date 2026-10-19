#!/usr/bin/env python3
"""Retain only verified U74 results; fail on stale sources, images or test receipts."""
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
OUT = ROOT / 'kernel/logs/u74'
sys.path.insert(0, str(ROOT / 'tools'))
native = importlib.import_module('run-u74-tcg')
BASE = '626393ed824ab27d265af28bd3aa03e37117da06'


def sha(data):
    return hashlib.sha256(data).hexdigest()


def git(*argv):
    return subprocess.check_output(['git', *argv], cwd=ROOT)


def main():
    run = SCRATCH / 'u74-native-tcg'
    session = json.loads((run / 'session.json').read_text())
    image = json.loads((run / 'image.json').read_text())
    command = json.loads((SCRATCH / 'u74-native-command.json').read_text())
    assert command['argv'][command['argv'].index('--icount')+1]=='3'
    assert session['verdict'] == 'PASS' and session['backend'] == 'TCG' and session['smp'] == 1
    assert not session['dirty'] and command['exit'] == 0 and command['head'] == session['head']
    completed=next(r for r in session['commands']if r.get('native_desktop_essentials_complete'))
    assert completed['physical_input_batch_limit']==4 and completed['set2_bytes_upper_bound']==12
    assert completed['implementation_groups']==5 and completed['report_complete_pacing']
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

    budget=json.loads((run/'essentials-stack-budget.json').read_text())
    assert budget['verdict']=='PASS' and budget['elf_sha256']==sha((run/'stage/console.elf').read_bytes())
    importlib.import_module('check-u74-stack').validate({n:r['reservation']for n,r in budget['frames'].items()})
    for name in ['session.json','image.json','resource-survey.json','stack-budget.json','essentials-stack-budget.json']:
        keep(run/name, 'tcg/'+name)
    for name in ['serial.raw.log','build.log','qemu.stderr.log']:
        keep(run/name, 'tcg/'+name+'.gz', True)
    keep(SCRATCH/'u74-native-command.json', 'tcg/command.json')
    keep(SCRATCH/'u74-native.log', 'tcg/runner.log.gz', True)
    keep(SCRATCH/'u74-qemu-version.log','tcg/qemu-version.log.gz',True)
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
        for mask in record['suite_glyphs_verified']:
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
    assert len(captures) == 11 and text_masks == 26
    review = json.loads((SCRATCH / 'u74-image-review.json').read_text())
    assert review['reviewed_original_images'] == captures
    assert [item['name'] for item in review['images']] == captures
    for item in review['images']:
        assert sha((run / item['name']).read_bytes()) == item['sha256'], item['name']
    keep(SCRATCH / 'u74-image-review.json', 'checks/image-review.json')
    attempts=[]
    for p in sorted(run.glob('*.png')):
        if p.name not in captures:
            keep(p,'findings/native-snapshot-attempts/'+p.name)
            attempts.append(p.name)

    suites = [('gui','u74-final-gui','u74-final-gui.log',412),
              ('sdk','u74-sdk','u74-sdk.log',178),('process','u74-process','u74-process.log',71),
              ('launch','u74-launch','u74-launch.log',113)]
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
    # SDK validation used the unchanged executable from U71; prove byte identity.
    assert (run/'stage/user-bye.elf').read_bytes()==(SCRATCH/'u71-delivery-tcg/stage/user-bye.elf').read_bytes()
    checks=json.loads((SCRATCH/'u74-checks.json').read_text())
    assert len(checks)==6 and all(c['exit']==0 for c in checks)
    compiled=json.loads((SCRATCH/'u74-source-compile-command.json').read_text())
    assert compiled['exit']==0 and compiled['fresh_compilation'] and not compiled['dirty']
    assert sha(Path(compiled['binary']).read_bytes())==compiled['binary_sha256']
    assert sha((ROOT/'kernel/tests/r01a-host/src/lib.rs').read_bytes())==compiled['registry_sha256']
    assert not git('diff',compiled['head'],'--','kernel/tests/r01a-host/src')
    assert len(compiled['inherited_exclusions'])==43
    assert 'test result: ok. 696 passed; 0 failed;' in (SCRATCH/'u74-source-compile.log').read_text()
    assert 'test result: ok. 696 passed; 0 failed;' in (SCRATCH/'u74-carried-source.log').read_text()
    for name in ['source-compile-command.json','source-current-command.json','carried-source-provenance.json','checks.json']:
        keep(SCRATCH/('u74-'+name),'checks/'+name)
    for name in ['source-compile','carried-source','cargo-1','cargo-2','abi','manifest','parked']:
        keep(SCRATCH/('u74-'+name+'.log'),'checks/'+name+'.log.gz',True)
    for name in ['observers-all','fonts','format']:
        keep(SCRATCH/('u74-'+name+'.log'),'checks/'+name+'.log.gz',True)
    assert 'Ran 50 tests' in (SCRATCH/'u74-observers-all.log').read_text()
    assert '11906 bytes; CHECK PASS' in (SCRATCH/'u74-fonts.log').read_text()
    formatting=json.loads((SCRATCH/'u74-format-command.json').read_text())
    assert formatting['exit']==0 and formatting['files']==10
    keep(SCRATCH/'u74-format-command.json','checks/format-command.json')
    for name in ['observers-all','fonts']:
        keep(SCRATCH/('u74-'+name+'-command.json'),'checks/'+name+'-command.json')
    keep(SCRATCH/'u74-cache-recovery.json','findings/cache-recovery.json')
    keep(SCRATCH/'u74-enter-finding.json','findings/physical-enter/finding.json')
    keep(SCRATCH/'u74-pre-enter-gui-command.json','findings/physical-enter/pre-enter-gui-command.json')
    keep(SCRATCH/'u74-pre-enter-gui.log','findings/physical-enter/pre-enter-gui.log.gz',True)
    keep(SCRATCH/'u74-pre-enter-gui/source-sha256.json','findings/physical-enter/pre-enter-gui-sources.json')
    keep(SCRATCH/'u74-enter-native-command.json','findings/physical-enter/command.json')
    keep(SCRATCH/'u74-enter-native.log','findings/physical-enter/runner.log.gz',True)
    keep(SCRATCH/'u74-enter-image-review.json','findings/physical-enter/image-review.json')
    keep(SCRATCH/'u74-enter-negative-control.log','findings/physical-enter/negative-control.log.gz',True)
    keep(SCRATCH/'u74-enter-negative-command.json','findings/physical-enter/negative-command.json')
    keep(SCRATCH/'u74-enter-negative/essentials.rs','findings/physical-enter/old-controller.rs')
    first=SCRATCH/'u74-native-enter-finding-tcg'
    for name in ['session.json','image.json','serial.raw.log','stage/console.elf']:
        keep(first/name,'findings/physical-enter/'+name+'.gz',True)
    for name in ['notes-snippet-library.png','notes-snippet-inserted.png']:
        keep(first/name,'findings/physical-enter/'+name)
    keep(SCRATCH/'u74-source-copy-archives.json','findings/source-copy-archives.json.gz',True)
    keep(SCRATCH/'u74-disk-capacity-gui-command.json','findings/disk-capacity/gui-command.json')
    keep(SCRATCH/'u74-disk-capacity-checks.json','findings/disk-capacity/checks.json')
    keep(SCRATCH/'u74-disk-capacity-final-gui.log','findings/disk-capacity/gui.log.gz',True)
    keep(SCRATCH/'u74-disk-capacity-cargo-2.log','findings/disk-capacity/cargo-2.log.gz',True)
    keep(SCRATCH/'u74-calendar-geometry-finding.json','findings/calendar-geometry/finding.json')
    keep(SCRATCH/'u74-calendar-geometry-native-command.json','findings/calendar-geometry/interrupted-build-command.json')
    keep(SCRATCH/'u74-pre-geometry-gui-command.json','findings/calendar-geometry/pre-geometry-gui-command.json')
    keep(SCRATCH/'u74-pre-geometry-gui.log','findings/calendar-geometry/pre-geometry-gui.log.gz',True)
    keep(SCRATCH/'u74-pre-geometry-gui/source-sha256.json','findings/calendar-geometry/pre-geometry-gui-sources.json')
    keep(SCRATCH/'u74-calendar-geometry-native.log','findings/calendar-geometry/interrupted-build.log.gz',True)
    keep(SCRATCH/'u74-native-calendar-geometry-preflight/build.log','findings/calendar-geometry/build.log.gz',True)
    keep(SCRATCH/'u74-first-gui-command.json','findings/inactive-row-theme/first-gui-command.json')
    keep(SCRATCH/'u74-first-full-gui.log','findings/inactive-row-theme/first-gui.log.gz',True)
    keep(SCRATCH/'u74-first-full-gui/source-sha256.json','findings/inactive-row-theme/first-gui-sources.json')
    for name in ['gui','sdk','process','launch']:
        keep(SCRATCH/('u74-'+name+'-command.json'),'checks/'+name+'-command.json')
    for name in ['sdk','process','launch']:
        receipt=json.loads((SCRATCH/('u74-'+name+'-command.json')).read_text())
        assert receipt['exit']==0 and not receipt['dirty']
    gui=json.loads((SCRATCH/'u74-gui-command.json').read_text())
    assert gui['exit']==0 and not gui['dirty'] and '--test-filter' not in gui['argv']
    old=json.loads((ROOT/'kernel/logs/u73/checks/source-compile-command.json').read_text())
    assert compiled['inherited_exclusions']==old['inherited_exclusions']
    assert completed['agenda_saved']=='tmp:agenda.txt' and completed['layout_restored']=='Notes'
    protected=['kernel/src', 'shared', 'shell', 'tmpfs', 'userland_rt', 'libveridian', 'registry', 'pm', 'user', 'manifest', 'Cargo.toml', 'Cargo.lock', 'agent.ld', 'console/assets', 'docs/ring0', 'conformance/abi-freeze-1.0.manifest.txt', 'init', 'console/src/document_worker.rs', 'console/src/file_worker.rs', 'console/src/file_read.rs', 'console/src/document_ops.rs', 'console/src/file_exchange.rs', 'console/src/theme.rs', 'console/src/appearance.rs', 'console/src/accessibility.rs']
    assert not git('diff',BASE,'--',*protected)
    previous=git('show',BASE+':TRACK-U-NATIVE-USERLAND.md')
    ledger=(ROOT/'TRACK-U-NATIVE-USERLAND.md').read_bytes()
    assert ledger.startswith(previous) and ledger[len(previous):].count(b'| U74 |')==1
    assert (run/'esp/EFI/veridian/init.elf').read_bytes()==(SCRATCH/'u73-native-tcg/esp/EFI/veridian/init.elf').read_bytes()
    changed_elfs=[]
    for p in sorted((run/'stage').glob('*.elf')):
        old=SCRATCH/'u73-native-tcg/stage'/p.name
        assert old.exists()
        if old.read_bytes()!=p.read_bytes():changed_elfs.append(p.name)
    assert changed_elfs==['console.elf'],changed_elfs
    report={'verdict':'PASS','scope':'QEMU 10 TCG CPU max smp1 Bochs800x600 fixed icount3; RAM/session only','native_head':session['head'],'native_clean_start':True,
        'native_source_pins':len(image['source_sha256']),'implementation_groups':5,
        'qemu_version':(SCRATCH/'u74-qemu-version.log').read_text().splitlines()[0],
        'console':{'band':image['console_band'],'load_pages':image['console_load_pages'],'stack_pages':4,'ddenv_pages':1,'demand':image['console_demand'],'headroom':140-image['console_demand']},
        'host':hosts,'source':{'selected_passed':696,'inherited_exclusions':43,'fresh_compilation':True,'compiled_test_cases':compiled['compiled_test_cases'],'full_suite_executed':False},
        'native_captures':captures,'retained_snapshot_attempts':attempts,'independently_rechecked_text_masks':text_masks,
        'independently_rechecked_pointer_masks':len(captures),'disk_mutation':'only established P27 startup512-byte service-write sector',
        'stage_elf_count':len(list((run/'stage').glob('*.elf'))),'stage_elfs_changed_from_u73':changed_elfs,'init_elf_changed':False,
        'protected_paths':protected,'collector_sha256':sha(Path(__file__).read_bytes()),'artifacts':artifacts}
    (OUT/'validation.json').write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps({k:report[k] for k in ['verdict','native_head','native_source_pins','console','host','source','independently_rechecked_text_masks']}))


if __name__=='__main__':
    main()
