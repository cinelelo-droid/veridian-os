"""Verify U65 source pins, original VGA pixels, native work receipts and exact saved bytes."""
import gzip
import hashlib
import importlib
import importlib.util
import json
from pathlib import Path
import re
import subprocess
import sys
from PIL import Image
ROOT=Path(__file__).resolve().parents[3]
DEST=Path(__file__).resolve().parent
SCRATCH=Path('/workspace/scratch')
spec=importlib.util.spec_from_file_location('retain',DEST/'retain-evidence.py')
retain=importlib.util.module_from_spec(spec);spec.loader.exec_module(retain)
sys.path.insert(0,str(ROOT/'tools'))
pixel=importlib.import_module('run-u57-tcg')
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
load=lambda p:json.loads(Path(p).read_text())
artifacts=[]
def keep(source,target,normalize=False):artifacts.append(retain.retain(source,target,normalize))
def uart(source,target):
    raw=Path(source).read_bytes();p=DEST/target;p.parent.mkdir(parents=True,exist_ok=True)
    p.write_bytes(gzip.compress(raw,mtime=0));assert gzip.decompress(p.read_bytes())==raw
    artifacts.append({'raw_path':str(source),'saved_path':str(p.relative_to(ROOT)),
        'normalization':'lossless gzip mtime=0','raw':retain.stats(raw),'saved':retain.stats(p.read_bytes())})
def pins(path):
    data=load(path)
    for p,digest in data.items():assert sha(ROOT/p)==digest,p
    return len(data)

def main():
    native=SCRATCH/'u65-native-tcg';session=load(native/'session.json');image=load(native/'image.json')
    assert session['verdict']=='PASS',session.get('error')
    assert not session['dirty'] and image['lane']=='U65' and image['console_demand']<=60
    for p,digest in image['source_sha256'].items():assert sha(ROOT/p)==digest,p
    for p,digest in image['sha256'].items():
        if p!='d1.img':assert sha(native/p)==digest,p
    builder=importlib.import_module('build_d1_disk')
    before=builder.build_image(extras=[('runtime.elf',(native/'stage/user-bye.elf').read_bytes()),('binary.bin',(native/'binary.bin').read_bytes())])
    after=(native/'d1.img').read_bytes();assert hashlib.sha256(before).hexdigest()==image['sha256']['d1.img']
    offset=int.from_bytes(before[16+3*80+64:16+3*80+72],'little')*512
    pattern=bytearray(range(256))*2;pattern[:22]=b'VERIDIAN-P27-SVC-WRITE'
    assert after[:offset]==before[:offset] and after[offset+512:]==before[offset+512:] and after[offset:offset+512]==pattern
    records=session['commands'];flow=next(r for r in records if r.get('native_damage_workflow'))
    works=[r for r in records if 'render_work' in r];assert len(works)==8
    raw=(native/'serial.raw.log').read_bytes();normalized=raw.replace(b'\r\n',b'\n')
    for w in works:
        marker=f"[RENDER] strips={w['strips']} pixels={w['clipped_scene_pixels']} full={int(w['full_invalidation'])}\n".encode()
        start,end=w['raw_interval'];assert 0<=start<end<=len(raw)
        assert marker in raw[start:end].replace(b'\r',b'')
        assert marker in normalized
        if w['render_work']=='cursor':assert w['clipped_scene_pixels']<72000 and not w['full_invalidation']
        if w['render_work']=='edit':assert w['clipped_scene_pixels']<336000 and not w['full_invalidation']
        if w['render_work']=='noop':assert w['strips']==w['clipped_scene_pixels']==0
        if w['render_work']=='full':assert w['full_invalidation'] and w['clipped_scene_pixels']>=480000
    response=next(r['response'].encode() for r in records if r.get('command')=='run cat tmp:u65-fast.txt')
    visible,positions=importlib.import_module('run-u43-tcg').echo_view(response)
    found=re.search(rb'spawned cat pid=(\d+) state=live\n(.*?)wait pid=\1 exited code=0',visible,re.S)
    assert found and found[2]==b'Fast notesx'
    saved={'response_sha256':hashlib.sha256(response).hexdigest(),'payload_sha256':hashlib.sha256(found[2]).hexdigest(),
        'bytes':len(found[2]),'raw_span':[positions[found.start(2)],positions[found.end(2)-1]+1],
        'scope':'exact payload between observed spawn and same PID exit0 after excluding only known complete diagnostic lines'}
    (SCRATCH/'u65-saved-file-postvalidation.json').write_text(json.dumps(saved,indent=2)+'\n')
    keep(SCRATCH/'u65-saved-file-postvalidation.json','saved-file-postvalidation.json')
    captures=[r for r in records if 'actual_note_glyphs_verified' in r];assert len(captures)==3;texts=0
    for rec in captures:
        path=native/rec['screenshot'];assert sha(path)==rec['sha256'];frame=Image.open(path).convert('RGB')
        for label in rec['actual_browser_glyphs_verified']:
            pixel.verify_text(frame,'ui-sans',label['x'],label['y'],label['text'],label['ink'],label['background']);texts+=1
        for label in rec['actual_note_glyphs_verified']:
            pixel.verify_text(frame,label['font'],label['x'],label['y'],label['text'],label['ink'],label['background']);texts+=1
        palette=pixel.u56.DARK if 'dark' in path.name else pixel.u56.LIGHT;x0,y0=rec['pointer_position']
        for y in range(min(20,600-y0)):
            for x in range(min(14,800-x0)):
                if pixel.u56.OUTLINE[y]&(1<<x):assert frame.getpixel((x0+x,y0+y))==(palette['paper'] if pixel.u56.FACE[y]&(1<<x) else palette['ink'])
        keep(path,'tcg/'+path.name)
    for rec in records:
        if 'overlay_snapshot_attempt' in rec:
            path=native/rec['overlay_snapshot_attempt'];assert sha(path)==rec['sha256'];keep(path,'tcg/'+path.name)
    for name in ['session.json','image.json','build.log','qemu.stderr.log']:keep(native/name,'tcg/'+name,name.endswith('.log'))
    uart(native/'serial.raw.log','tcg/serial.raw.log.gz');keep(SCRATCH/'u65-native-tcg.log','tcg/runner.log',True)
    host={}
    for label,folder,log,count in [('desktop','u65-host-final','u65-host-final.log',155),('sdk','u65-sdk','u65-sdk-final.log',178),('process','u65-process','u65-process-final.log',71),('launch','u65-launch','u65-launch-final.log',113)]:
        source_count=pins(SCRATCH/folder/'source-sha256.json');assert f'{count} passed; 0 failed;' in (SCRATCH/log).read_text()
        keep(SCRATCH/log,f'host/{label}.log',True);keep(SCRATCH/folder/'source-sha256.json',f'host/{label}-sources.json');host[label]={'passed':count,'source_files':source_count}
    comparison=load(SCRATCH/'u65-source-comparison.json');assert len(comparison['cases'])==43 and comparison['same_compiled_binary']
    assert comparison['baseline_commit']=='594f91dd8616402984f5326228513dcd8be9c829'
    assert comparison['binary_sha256_before']==comparison['binary_sha256_after']
    assert '678 passed; 0 failed;' in (SCRATCH/'u65-regression-at-head.log').read_text()
    for name in ['source-comparison.json','regression-command.json','regression-at-head-command.json','base-export.json','protected-checks.json','prologues.json','toolchain.json']:keep(SCRATCH/('u65-'+name),name)
    for name in ['regression.log','regression-at-head.log','inherited-current.log','inherited-baseline.log','abi.log','fonts.log','manifest.log','observer-tests.log','parked-check.log','protected.log','format-check.log']:keep(SCRATCH/('u65-'+name),'checks/'+name,True)
    checks=SCRATCH/'u65-prepush-checks';rows=load(checks/'build-results-final.json');assert len(rows)==2 and all(r['exit']==0 for r in rows)
    keep(checks/'build-results-final.json','checks/build-results.json')
    for i in [1,2]:keep(checks/f'cargo-{i}-final.log',f'checks/cargo-{i}.log',True)
    assert 'all 105 manifest-touching transition(s)' in (SCRATCH/'u65-abi.log').read_text()
    assert 'Ran 29 tests' in (SCRATCH/'u65-observer-tests.log').read_text()
    protected=load(SCRATCH/'u65-protected-checks.json');assert protected['protected_delta']==[]
    result={'lane':'U65','base':comparison['baseline_commit'],
        'head_at_collection':subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip(),
        'dirty_at_collection':bool(subprocess.check_output(['git','status','--porcelain'],cwd=ROOT)),
        'host':host,'selected_source_witnesses':{'passed':678,'inherited_exclusions':43,
            'comparison':'same final compiled binary on current/pre-U65 source roots; not an independently compiled baseline'},
        'native':{'verdict':'PASS','implementation_head':session['head'],'implementation_dirty':session['dirty'],
            'scope':image['scenario'],'captures':3,'independently_reverified_texts':texts,'render_work_receipts':works,
            'source_files':len(image['source_sha256']),'console_load_pages':image['console_load_pages'],
            'console_demand':image['console_demand'],'console_band':image['console_band'],'console_elf_sha256':sha(native/'stage/console.elf'),
            'backend':'QEMU 10.0.13 TCG, cpu=max, smp1; no hardware or latency claim','workflow':flow,'saved_file_exact_bytes':saved,
            'older_full_scenarios':'not rerun; production H models carried',
            'startup_disk_scratch':{'range':[offset,offset+512],'before_sha256':image['sha256']['d1.img'],'after_sha256':sha(native/'d1.img')}},
        'mandatory_checks':2,'abi_transitions':105,'observer_tests':29,
        'observer_test_sources':{str(p.relative_to(ROOT)):sha(p) for p in sorted((ROOT/'tools').glob('test_u*_tcg.py'))},
        'kernel_census':protected['kernel_census'],'fonts_bytes':11906,'artifacts':artifacts}
    (DEST/'validation.json').write_text(json.dumps(result,indent=2)+'\n')
    for row in artifacts:
        p=ROOT/row['saved_path'];assert sha(p)==row['saved']['sha256'] and p.stat().st_size==row['saved']['bytes']
    print(json.dumps({k:v for k,v in result.items() if k!='artifacts'},indent=2));print('Retained artifacts',len(artifacts))
if __name__=='__main__':main()
