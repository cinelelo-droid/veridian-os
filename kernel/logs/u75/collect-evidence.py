#!/usr/bin/env python3
"""Retain only verified U75 results; fail on stale sources, images or test receipts."""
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
OUT = ROOT / 'kernel/logs/u75'
sys.path.insert(0, str(ROOT / 'tools'))
native = importlib.import_module('run-u75-tcg')
BASE = '186842a595adcf9ef708030c2a1812ae4a9c366c'


def sha(data):
    return hashlib.sha256(data).hexdigest()


def git(*argv):
    return subprocess.check_output(['git', *argv], cwd=ROOT)


def main():
    run = SCRATCH / 'u75-search-bound-tcg'
    closure = SCRATCH / 'u75-contact-closure-tcg'
    session = json.loads((run / 'session.json').read_text())
    image = json.loads((run / 'image.json').read_text())
    command = json.loads((SCRATCH / 'u75-search-bound-command.json').read_text())
    closed = json.loads((closure/'session.json').read_text())
    closure_image = json.loads((closure/'image.json').read_text())
    closure_command = json.loads((SCRATCH/'u75-contact-closure-command.json').read_text())
    legacy_observer=['tools/run-u75-tcg.py']
    assert session['verdict']=='BOUND' and command['exit']==1
    assert "pixels=0 contacts=1 focus=0" in session['error']
    assert b'[CREATIVE] pixels=20 contacts=1 focus=0' in (run/'serial.raw.log').read_bytes()
    assert closed['verdict']=='PASS' and closure_command['exit']==0
    for c,record in [(command,session),(closure_command,closed)]:
        assert c['argv'][c['argv'].index('--icount')+1]=='3'
        assert record['backend']=='TCG' and record['smp']==1 and not record['dirty']
        assert c['head']==record['head'] and not c['dirty']
    completed=next(r for r in closed['commands']if r.get('native_contact_closure_complete'))
    assert completed['implementation_groups']==1 and completed['drawn_pixels']==20 and completed['live_notes']==4
    assert completed['physical_input_batch_limit']==4 and completed['set2_bytes_upper_bound']==12 and completed['report_complete_pacing']
    assert completed['input_batches']
    assert all(1<=b['logical_characters']<=4 and b['set2_bytes_upper_bound']<=12 and b['set2_bytes_upper_bound']==3*(b['logical_characters']+b['shifted_characters']) for b in completed['input_batches'])
    native.validate(image,run)
    importlib.import_module('run-u75-contact-tcg').validate(closure_image,closure)
    for folder,metadata,record in [(run,image,session),(closure,closure_image,closed)]:
        for name,digest in metadata['source_sha256'].items():
            assert sha(git('show',record['head']+':'+name))==digest,name
            if folder==closure or name not in legacy_observer:
                assert sha((ROOT/name).read_bytes())==digest,name
        for name,digest in metadata['sha256'].items():
            if name!='d1.img':assert sha((folder/name).read_bytes())==digest,name
    original_observer=git('show',session['head']+':tools/run-u75-tcg.py')
    before_ack=b"text('ada',lambda n:b'[CREATIVE] pixels=0 contacts=1 focus=0')"
    after_ack=b"text('ada',lambda n:b' contacts=1 focus=0 cell=')"
    assert original_observer.count(before_ack)==1
    assert (ROOT/'tools/run-u75-tcg.py').read_bytes()==original_observer.replace(before_ack,after_ack)
    (SCRATCH/'u75-primary-observer.py').write_bytes(original_observer)
    assert {p.name for p in (run/'stage').glob('*.elf')}=={p.name for p in (closure/'stage').glob('*.elf')}
    for elf in (run/'stage').glob('*.elf'):
        assert elf.read_bytes()==(closure/'stage'/elf.name).read_bytes(),elf.name
    assert (run/'stage/console.elf').read_bytes()==(closure/'stage/console.elf').read_bytes()
    assert (run/'esp/EFI/veridian/init.elf').read_bytes()==(closure/'esp/EFI/veridian/init.elf').read_bytes()
    builder=importlib.import_module('build_d1_disk')
    for folder,metadata in [(run,image),(closure,closure_image)]:
        before=builder.build_image(extras=[('runtime.elf',(folder/'stage/user-bye.elf').read_bytes()),('binary.bin',(folder/'binary.bin').read_bytes())])
        after=(folder/'d1.img').read_bytes()
        assert sha(before)==metadata['sha256']['d1.img']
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

    budget=json.loads((run/'creative-stack-budget.json').read_text())
    assert budget['verdict']=='PASS' and budget['elf_sha256']==sha((run/'stage/console.elf').read_bytes())
    importlib.import_module('check-u75-stack').validate({n:r['reservation']for n,r in budget['frames'].items()})
    for name in ['session.json','image.json','resource-survey.json','stack-budget.json','creative-stack-budget.json']:
        keep(run/name, 'tcg/'+name)
    for name in ['serial.raw.log','build.log','qemu.stderr.log']:
        keep(run/name, 'tcg/'+name+'.gz', True)
    keep(SCRATCH/'u75-search-bound-command.json', 'tcg/command.json')
    keep(SCRATCH/'u75-search-bound.log', 'tcg/runner.log.gz', True)
    keep(SCRATCH/'u75-qemu-version.log','tcg/qemu-version.log.gz',True)
    for source, name in [(run/'stage/console.elf','console.elf.gz'), (run/'esp/EFI/veridian/init.elf','init.elf.gz')]:
        keep(source,'tcg/'+name,True)
    for name in ['session.json','image.json','resource-survey.json','stack-budget.json','creative-stack-budget.json']:
        keep(closure/name,'tcg/contact-closure/'+name)
    for name in ['serial.raw.log','build.log','qemu.stderr.log']:
        keep(closure/name,'tcg/contact-closure/'+name+'.gz',True)
    keep(SCRATCH/'u75-primary-observer.py','tcg/observer-source.py.gz',True)
    keep(ROOT/'tools/run-u75-tcg.py','tcg/contact-closure/corrected-full-observer.py.gz',True)
    keep(ROOT/'tools/run-u75-contact-tcg.py','tcg/contact-closure/observer-source.py.gz',True)
    keep(SCRATCH/'u75-contact-closure-command.json','tcg/contact-closure/command.json')
    keep(SCRATCH/'u75-contact-closure.log','tcg/contact-closure/runner.log.gz',True)
    keep(closure/'stage/console.elf','tcg/contact-closure/console.elf.gz',True)
    main_records=[r for r in session['commands']if 'screenshot'in r]
    closure_records=[r for r in closed['commands']if 'screenshot'in r]
    assert len(main_records)==9 and {r['screenshot']for r in closure_records}=={'contacts-regression-saved.png','contacts-search.png'}
    assert [r['screenshot']for r in main_records]==['pixel-drawing.png','pixel-pbm-note.png','text-transform-preview.png','text-transform-applied.png','data-sha256-verified.png','data-digest-saved-ram.png','worksheet-calculated.png','worksheet-results-note.png','contacts-saved.png']
    captures=[];text_masks=0
    def check_frame(folder,record):
        p=folder/record['screenshot'];assert sha(p.read_bytes())==record['sha256']
        frame=Image.open(p).convert('RGB');assert frame.size==(800,600)
        for mask in record['suite_glyphs_verified']:
            native.u57.verify_text(frame,mask['font'],mask['x'],mask['y'],mask['text'],tuple(mask['ink']),tuple(mask['background']))
        x,y=record['pointer_position'];assert record['actual_pointer_pixels_verified'];palette=record['palette']
        assert all(frame.getpixel((x+dx,y+dy))==tuple(palette['paper']if native.u57.u56.FACE[dy]&(1<<dx)else palette['ink'])
            for dy in range(min(20,600-y))for dx in range(min(14,800-x))if native.u57.u56.OUTLINE[dy]&(1<<dx))
        return p
    selected=[(run,r)for r in main_records]+[(closure,next(r for r in closure_records if r['screenshot']=='contacts-search.png'))]
    for folder,record in selected:
        p=check_frame(folder,record);keep(p,'tcg/'+p.name);captures.append(p.name);text_masks+=len(record['suite_glyphs_verified'])
    assert len(captures)==10 and text_masks==24
    extra=next(r for r in closure_records if r['screenshot']=='contacts-regression-saved.png')
    p=check_frame(closure,extra);keep(p,'tcg/contact-closure/'+p.name)
    drawing=Image.open(run/'pixel-drawing.png').convert('RGB');colours=native.palette(0)
    for y in range(12):
        for x in range(24):
            colour=colours['ink']if 1<=x<=5 and 1<=y<=4 else colours['paper']
            assert drawing.getpixel((128+x*16+8,208+y*16+8))==tuple(colour),(x,y)
    for folder,receipt_name,expected in [(run,'u75-search-bound-image-review.json',[r['screenshot']for r in main_records]),
                                         (closure,'u75-closure-image-review.json',[r['screenshot']for r in closure_records])]:
        review=json.loads((SCRATCH/receipt_name).read_text());assert set(review['reviewed_original_images'])==set(expected)
        assert set(r['name']for r in review['images'])==set(expected)
        for item in review['images']:assert sha((folder/item['name']).read_bytes())==item['sha256'],item['name']
        keep(SCRATCH/receipt_name,'checks/'+receipt_name)
    attempts=[]
    for folder,records,prefix in [(run,main_records,'main'),(closure,closure_records,'closure')]:
        accepted={r['screenshot']for r in records}
        for p in sorted(folder.glob('*.png')):
            if p.name not in accepted:
                keep(p,'findings/native-snapshot-attempts/'+prefix+'/'+p.name);attempts.append(prefix+'/'+p.name)

    suites = [('gui','u75-final-gui','u75-gui.log',454),
              ('sdk','u75-sdk','u75-sdk.log',178),('process','u75-process','u75-process.log',71),
              ('launch','u75-launch','u75-launch.log',113)]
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
    checks=json.loads((SCRATCH/'u75-checks.json').read_text())
    assert len(checks)==6 and all(c['exit']==0 for c in checks)
    compiled=json.loads((SCRATCH/'u75-source-compile-command.json').read_text())
    assert compiled['exit']==0 and compiled['fresh_compilation'] and not compiled['dirty']
    assert sha(Path(compiled['binary']).read_bytes())==compiled['binary_sha256']
    assert sha((ROOT/'kernel/tests/r01a-host/src/lib.rs').read_bytes())==compiled['registry_sha256']
    assert not git('diff',compiled['head'],'--','kernel/tests/r01a-host/src')
    assert len(compiled['inherited_exclusions'])==43
    assert 'test result: ok. 696 passed; 0 failed;' in (SCRATCH/'u75-source-compile.log').read_text()
    assert 'test result: ok. 696 passed; 0 failed;' in (SCRATCH/'u75-carried-source.log').read_text()
    for name in ['source-compile-command.json','source-current-command.json','carried-source-provenance.json','checks.json']:
        keep(SCRATCH/('u75-'+name),'checks/'+name)
    for name in ['source-compile','carried-source','cargo-1','cargo-2','abi','manifest','parked']:
        keep(SCRATCH/('u75-'+name+'.log'),'checks/'+name+'.log.gz',True)
    for name in ['observers-all','fonts','format']:
        keep(SCRATCH/('u75-'+name+'.log'),'checks/'+name+'.log.gz',True)
    assert 'Ran 57 tests' in (SCRATCH/'u75-observers-all.log').read_text()
    assert '11906 bytes; CHECK PASS' in (SCRATCH/'u75-fonts.log').read_text()
    formatting=json.loads((SCRATCH/'u75-format-command.json').read_text())
    assert formatting['exit']==0 and len([a for a in formatting['argv']if a.endswith(('.rs','.rs.in'))])==9
    keep(SCRATCH/'u75-format-command.json','checks/format-command.json')
    for name in ['observers-all','fonts']:
        keep(SCRATCH/('u75-'+name+'-command.json'),'checks/'+name+'-command.json')
    for name in ['u75-development-findings.md','u75-cache-archives.json','u75-source-binary-archive.json',
                 'u75-source-launch-path-finding.log','u75-source-launch-path-command.json',
                 'u75-gui-dev.log','u75-gui-cases.log','u75-gui-cases-fixed.log',
                 'u75-observer-dev.log','u75-console-dev-build.log']:
        keep(SCRATCH/name,'findings/development/'+name+'.gz',True)
    for name in ['session.json','image.json','serial.raw.log','build.log','stage/console.elf']:
        source=SCRATCH/'u75-pre-separator-tcg'/name
        if source.exists():keep(source,'findings/worksheet-separator/'+name+'.gz',True)
    for name in ['u75-pre-separator-native-command.json','u75-pre-separator-native.log',
                 'u75-pre-separator-gui-command.json','u75-pre-separator-gui.log']:
        keep(SCRATCH/name,'findings/worksheet-separator/'+name+'.gz',True)
    keep(SCRATCH/'u75-pre-separator-gui/source-sha256.json','findings/worksheet-separator/gui-sources.json')
    bound=SCRATCH/'u75-catalogue-bound-tcg'
    original=json.loads((bound/'session.json').read_text())
    assert original['verdict']=='BOUND' and 'mode=0 query= selected=0' in original['error']
    for name in ['session.json','image.json','serial.raw.log','build.log','stage/console.elf']:
        keep(bound/name,'findings/catalogue-transition/'+name+'.gz',True)
    for record in original['commands']:
        if 'screenshot'in record:keep(bound/record['screenshot'],'findings/catalogue-transition/'+record['screenshot'])
    for name in ['u75-catalogue-bound-command.json','u75-catalogue-bound.log','u75-catalogue-bound-image-review.json']:
        keep(SCRATCH/name,'findings/catalogue-transition/'+name+'.gz',True)
    reviewed=SCRATCH/'u75-viewport-review-tcg'
    for name in ['session.json','image.json','serial.raw.log','build.log','stage/console.elf']:
        if (reviewed/name).exists():keep(reviewed/name,'findings/pbm-viewport/'+name+'.gz',True)
    for frame in sorted(reviewed.glob('*.png')):
        keep(frame,'findings/pbm-viewport/'+frame.name)
    for name in ['u75-viewport-review-command.json','u75-viewport-review.log','u75-viewport-review-image-review.json',
                 'u75-pre-viewport-gui.log','u75-pre-viewport-gui-command.json']:
        keep(SCRATCH/name,'findings/pbm-viewport/'+name+'.gz',True)
    keep(SCRATCH/'u75-pre-viewport-gui/source-sha256.json','findings/pbm-viewport/gui-sources.json')
    caret=SCRATCH/'u75-caret-bound-tcg'
    failed=json.loads((caret/'session.json').read_text())
    assert failed['verdict']=='BOUND' and 'real glyph absent' in failed['error']
    for name in ['session.json','image.json','serial.raw.log','build.log','stage/console.elf']:
        keep(caret/name,'findings/pbm-caret/'+name+'.gz',True)
    for frame in sorted(caret.glob('*.png')):
        keep(frame,'findings/pbm-caret/'+frame.name)
    for name in ['u75-caret-bound-command.json','u75-caret-bound.log','u75-caret-bound-image-review.json',
                 'u75-pre-caret-gui.log','u75-pre-caret-gui-command.json']:
        keep(SCRATCH/name,'findings/pbm-caret/'+name+'.gz',True)
    keep(SCRATCH/'u75-pre-caret-gui/source-sha256.json','findings/pbm-caret/gui-sources.json')
    for name in ['gui','sdk','process','launch']:
        keep(SCRATCH/('u75-'+name+'-command.json'),'checks/'+name+'-command.json')
    for name in ['sdk','process','launch']:
        receipt=json.loads((SCRATCH/('u75-'+name+'-command.json')).read_text())
        assert receipt['exit']==0 and not receipt['dirty']
    gui=json.loads((SCRATCH/'u75-gui-command.json').read_text())
    assert gui['exit']==0 and not gui['dirty'] and '--test-filter' not in gui['argv']
    old=json.loads((ROOT/'kernel/logs/u74/checks/source-compile-command.json').read_text())
    assert compiled['inherited_exclusions']==old['inherited_exclusions']
    assert b'[DOCUMENT] operation=save name=digest.txt status=ready' in (run/'serial.raw.log').read_bytes()
    protected=['kernel/src', 'shared', 'shell', 'tmpfs', 'userland_rt', 'libveridian', 'registry', 'pm', 'user', 'manifest', 'Cargo.toml', 'Cargo.lock', 'agent.ld', 'console/assets', 'docs/ring0', 'conformance/abi-freeze-1.0.manifest.txt', 'init', 'console/src/document_worker.rs', 'console/src/file_worker.rs', 'console/src/file_read.rs', 'console/src/document_ops.rs', 'console/src/file_exchange.rs', 'console/src/theme.rs', 'console/src/appearance.rs', 'console/src/accessibility.rs']
    assert not git('diff',BASE,'--',*protected)
    previous=git('show',BASE+':TRACK-U-NATIVE-USERLAND.md')
    ledger=(ROOT/'TRACK-U-NATIVE-USERLAND.md').read_bytes()
    assert ledger.startswith(previous) and ledger[len(previous):].count(b'| U75 |')==1
    assert (run/'esp/EFI/veridian/init.elf').read_bytes()==(SCRATCH/'u74-native-tcg/esp/EFI/veridian/init.elf').read_bytes()
    changed_elfs=[]
    for p in sorted((run/'stage').glob('*.elf')):
        old=SCRATCH/'u74-native-tcg/stage'/p.name
        assert old.exists()
        if old.read_bytes()!=p.read_bytes():changed_elfs.append(p.name)
    assert changed_elfs==['console.elf'],changed_elfs
    report={'verdict':'PASS','scope':'QEMU 10 TCG CPU max smp1 Bochs800x600 fixed icount3; RAM/session only','native_head':session['head'],'native_clean_start':True,'native_validation_mode':'composed same-ELF coverage; primary BOUND plus targeted closure PASS',
        'legacy_observer_inputs':legacy_observer,'closure_head':closed['head'],'closure_source_pins':len(closure_image['source_sha256']),
        'full_replay_after_final_observer_fix_executed':False,'primary_native_verdict':'BOUND','closure_native_verdict':'PASS',
        'native_source_pins':len(image['source_sha256']),'implementation_groups':5,
        'qemu_version':(SCRATCH/'u75-qemu-version.log').read_text().splitlines()[0],
        'console':{'band':image['console_band'],'load_pages':image['console_load_pages'],'stack_pages':4,'ddenv_pages':1,'demand':image['console_demand'],'headroom':140-image['console_demand']},
        'host':hosts,'source':{'selected_passed':696,'inherited_exclusions':43,'fresh_compilation':True,'compiled_test_cases':compiled['compiled_test_cases'],'full_suite_executed':False},
        'native_captures':captures,'retained_snapshot_attempts':attempts,'independently_rechecked_text_masks':text_masks,
        'independently_rechecked_pointer_masks':len(captures),'closure_additional_text_masks':len(extra['suite_glyphs_verified']),'independently_rechecked_canvas_pixels':288,'disk_mutation':'only established P27 startup512-byte service-write sector',
        'stage_elf_count':len(list((run/'stage').glob('*.elf'))),'stage_elfs_changed_from_u74':changed_elfs,'init_elf_changed':False,
        'protected_paths':protected,'collector_sha256':sha(Path(__file__).read_bytes()),'artifacts':artifacts}
    (OUT/'validation.json').write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps({k:report[k] for k in ['verdict','native_head','native_source_pins','console','host','source','independently_rechecked_text_masks']}))


if __name__=='__main__':
    main()
