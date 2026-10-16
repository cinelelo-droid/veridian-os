"""Verify original native artifacts and production-source pins, then retain scoped U61 evidence."""
import gzip
import hashlib
import importlib.util
import json
from pathlib import Path
import re
import subprocess
import sys
from PIL import Image
ROOT = Path(__file__).resolve().parents[3]
DEST = Path(__file__).resolve().parent
SCRATCH = Path('/workspace/scratch')
spec = importlib.util.spec_from_file_location('retain', DEST/'retain-evidence.py')
retainer = importlib.util.module_from_spec(spec); spec.loader.exec_module(retainer)
sys.path.insert(0,str(ROOT/'tools'))
import importlib
pixel = importlib.import_module('run-u57-tcg')
sha = lambda p: hashlib.sha256(Path(p).read_bytes()).hexdigest()
artifacts = []

def keep(source, relative, normalize=False):
    row=retainer.retain(source,relative,normalize);artifacts.append(row);return row

def load(path): return json.loads(Path(path).read_text())

def verify_sources(path):
    data=load(path)
    for name,digest in data.items(): assert sha(ROOT/name)==digest,(name,'source drift')
    return len(data)


def main():
    native=SCRATCH/'u61-editor-final-tcg'
    session=load(native/'session.json');image=load(native/'image.json')
    assert session['verdict']=='PASS',session.get('error')
    assert image['lane']=='U61' and image['console_demand']<=60
    for name,digest in image['source_sha256'].items(): assert sha(ROOT/name)==digest,name
    for name,digest in image['sha256'].items():
        if name != 'd1.img': assert sha(native/name)==digest,name
    # Existing D2/D3 startup validation writes only the designated scratch sector.
    disk_builder=importlib.import_module('build_d1_disk')
    before=disk_builder.build_image(extras=[('runtime.elf',(native/'stage/user-bye.elf').read_bytes()),('binary.bin',(native/'binary.bin').read_bytes())])
    after=(native/'d1.img').read_bytes()
    assert hashlib.sha256(before).hexdigest()==image['sha256']['d1.img']
    offset=int.from_bytes(before[16+3*80+64:16+3*80+72],'little')*512
    expected=bytearray(range(256))*2
    # Exact 22-byte prefix of the established D3 startup fixture.
    literal=b"VERIDIAN-P27-SVC-WRITE"
    assert len(literal)==22
    expected[:22]=literal
    assert after[:offset]==before[:offset] and after[offset+512:]==before[offset+512:]
    assert after[offset:offset+512]==expected
    disk_receipt={'before_sha256':image['sha256']['d1.img'],'after_sha256':sha(native/'d1.img'),
        'changed_range':[offset,offset+512],'scope':'Existing D2/D3 startup scratch-sector write/readback, not a Notes disk writer',
        'anchors':['tools/build_d1_disk.py','crates/virtio-blk-driver/src/main.rs:1505']}

    records=session['commands'] if 'commands' in session else session['records']
    completed=[r for r in records if r.get('editor_native_workflow')]
    assert len(completed)==1 and completed[0]['saved_revision_restored_clean']
    captures=[r for r in records if 'editor_glyphs_verified' in r]
    assert len(captures)==4,len(captures)
    glyphs=0
    for record in captures:
        path=native/record['screenshot']
        assert path.is_file() and sha(path)==record['sha256'],record
        frame=Image.open(path).convert('RGB')
        for receipt in record['editor_glyphs_verified']:
            pixel.verify_text(frame,receipt['font'],receipt['x'],receipt['y'],receipt['text'],receipt['ink'],receipt['background']);glyphs+=1
        for receipt in record['actual_browser_glyphs_verified']:
            pixel.verify_text(frame,'ui-sans',receipt['x'],receipt['y'],receipt['text'],receipt['ink'],receipt['background']);glyphs+=1
        palette=pixel.u56.DARK if 'dark' in path.name else pixel.u56.LIGHT
        x0,y0=record['pointer_position']
        for y in range(min(20,600-y0)):
            for x in range(min(14,800-x0)):
                if pixel.u56.OUTLINE[y] & (1<<x):
                    expected=palette['paper'] if pixel.u56.FACE[y] & (1<<x) else palette['ink']
                    assert frame.getpixel((x0+x,y0+y))==expected,(path.name,'pointer')
        keep(path,'tcg/final/'+path.name)
    for retry in [r for r in records if 'overlay_snapshot_attempt' in r]:
        path=native/retry['overlay_snapshot_attempt'];assert sha(path)==retry['sha256'];keep(path,'tcg/final/'+path.name)
    for filename in ['session.json','image.json','build.log','qemu.stderr.log']:
        keep(native/filename,'tcg/final/'+filename,filename.endswith('.log'))
    raw=(native/'serial.raw.log').read_bytes()
    compressed=DEST/'tcg/final/serial.raw.log.gz';compressed.write_bytes(gzip.compress(raw,mtime=0))
    assert gzip.decompress(compressed.read_bytes())==raw
    artifacts.append({'raw_path':str(native/'serial.raw.log'),'saved_path':str(compressed.relative_to(ROOT)), 'normalization':'lossless gzip mtime=0','raw':retainer.stats(raw),'saved':retainer.stats(compressed.read_bytes())})
    # The intentionally stopped pre-polish session retains its original BOUND verdict.
    trial=SCRATCH/'u61-native-tcg'
    assert load(trial/'session.json')['verdict']=='BOUND'
    for filename in ['session.json','image.json']:
        keep(trial/filename,'tcg/stopped-before-editor-proof/'+filename)
    keep(SCRATCH/'u61-first-run-stop.json','tcg/stopped-before-editor-proof/stop-reason.json')
    trial_raw=(trial/'serial.raw.log').read_bytes()
    target=DEST/'tcg/stopped-before-editor-proof/serial.raw.log.gz';target.write_bytes(gzip.compress(trial_raw,mtime=0))
    artifacts.append({'raw_path':str(trial/'serial.raw.log'),'saved_path':str(target.relative_to(ROOT)), 'normalization':'lossless gzip mtime=0','raw':retainer.stats(trial_raw),'saved':retainer.stats(target.read_bytes())})
    host_counts={}
    for label,path,count in [('editor',SCRATCH/'u61-host-final',109),('sdk',SCRATCH/'u61-sdk',92),('process',SCRATCH/'u61-process',71),('launch',SCRATCH/'u61-launch',113)]:
        pins=verify_sources(path/'source-sha256.json')
        log=SCRATCH/('u61-host-final.log' if label=='editor' else f'u61-{label}.log')
        assert f'{count} passed; 0 failed;' in log.read_text()
        keep(log,f'host/{label}.log',True);keep(path/'source-sha256.json',f'host/{label}-sources.json')
        host_counts[label]={'passed':count,'source_files':pins}
    comparison=load(SCRATCH/'u61-source-comparison.json')
    assert len(comparison['cases'])==43 and comparison['same_compiled_binary']
    assert comparison['binary_sha256_before']==comparison['binary_sha256_after']
    assert comparison['baseline_commit']=='04bc21045ab704276b87f227dac3c0c7e78414e5'
    selected=(SCRATCH/'u61-regression-at-head.log').read_text()
    assert '662 passed; 0 failed;' in selected
    for name in ['u61-source-comparison.json','u61-regression-command.json','u61-regression-at-head-command.json','u61-base-export.json','u61-protected-checks.json','u61-prologues.json','u61-toolchain.json']:
        keep(SCRATCH/name,name.removeprefix('u61-'))
    for name in ['u61-regression.log','u61-regression-at-head.log','u61-inherited-current.log','u61-inherited-baseline.log','u61-abi.log','u61-fonts.log','u61-manifest.log','u61-observer-tests.log','u61-parked-check.log','u61-protected.log','u61-format-check.log']:
        keep(SCRATCH/name,'checks/'+name.removeprefix('u61-'),True)
    mandatory=SCRATCH/'u61-prepush-checks'
    checks=load(mandatory/'build-results-final.json');assert len(checks)==2 and all(c['exit']==0 for c in checks)
    keep(mandatory/'build-results-final.json','checks/build-results.json')
    for i in [1,2]:keep(mandatory/f'cargo-{i}-final.log',f'checks/cargo-{i}.log',True)
    assert 'all 105 manifest-touching transition(s)' in (SCRATCH/'u61-abi.log').read_text()
    assert '11906 bytes; CHECK PASS' in (SCRATCH/'u61-fonts.log').read_text()
    assert 'Ran 26 tests' in (SCRATCH/'u61-observer-tests.log').read_text()
    protected=load(SCRATCH/'u61-protected-checks.json');assert protected['protected_delta']==[]
    result={'lane':'U61','base':'04bc21045ab704276b87f227dac3c0c7e78414e5',
        'head_at_collection':subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip(),
        'dirty_at_collection':bool(subprocess.check_output(['git','status','--porcelain'],cwd=ROOT)),
        'host':host_counts,'selected_source_witnesses':{'passed':662,'inherited_exclusions':43,'comparison':'same final compiled binary against current and pre-U61 source roots, not an independently compiled baseline'},
        'native':{'verdict':'PASS','implementation_head':session['head'],'implementation_dirty':session['dirty'],'scope':image['scenario'],'captures':len(captures),'independently_reverified_texts':glyphs,'source_files':len(image['source_sha256']),'console_demand':image['console_demand'],'console_band':image['console_band'],'console_elf_sha256':sha(native/'stage/console.elf'),'startup_disk_scratch':disk_receipt,'backend':'QEMU TCG, smp1; no hardware/performance claim','older_full_scenarios':'not rerun; carried production model tests only','stopped_trial':'BOUND, intentionally stopped before editor proof; no PASS credited'},
        'mandatory_checks':2,'abi_transitions':105,'kernel_census':protected['kernel_census'],'fonts_bytes':11906,'observer_tests':26,'artifacts':artifacts}
    (DEST/'validation.json').write_text(json.dumps(result,indent=2)+'\n')
    for row in artifacts:
        path=ROOT/row['saved_path'];assert sha(path)==row['saved']['sha256'];assert path.stat().st_size==row['saved']['bytes']
    print(json.dumps({k:v for k,v in result.items() if k!='artifacts'},indent=2))
    print('Retained artifacts',len(artifacts))
if __name__=='__main__':main()
