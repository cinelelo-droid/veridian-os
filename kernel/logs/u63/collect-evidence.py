"""Reverify U63 receipts against current sources and retain original native evidence."""
import gzip
import hashlib
import importlib
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
from PIL import Image
ROOT=Path(__file__).resolve().parents[3];DEST=Path(__file__).resolve().parent;SCRATCH=Path('/workspace/scratch')
spec=importlib.util.spec_from_file_location('retain',DEST/'retain-evidence.py');retain=importlib.util.module_from_spec(spec);spec.loader.exec_module(retain)
sys.path.insert(0,str(ROOT/'tools'));pixel=importlib.import_module('run-u57-tcg')
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
load=lambda p:json.loads(Path(p).read_text())
artifacts=[]
def keep(source,target,normalize=False):artifacts.append(retain.retain(source,target,normalize))
def pins(path):
    data=load(path)
    for name,digest in data.items():assert sha(ROOT/name)==digest,name
    return len(data)
def main():
    native=SCRATCH/'u63-final-tcg';session=load(native/'session.json');image=load(native/'image.json')
    assert session['verdict']=='PASS',session.get('error')
    assert not session['dirty'] and image['lane']=='U63' and image['console_demand']<=60
    for name,digest in image['source_sha256'].items():assert sha(ROOT/name)==digest,name
    for name,digest in image['sha256'].items():
        if name!='d1.img':assert sha(native/name)==digest,name
    builder=importlib.import_module('build_d1_disk')
    before=builder.build_image(extras=[('runtime.elf',(native/'stage/user-bye.elf').read_bytes()),('binary.bin',(native/'binary.bin').read_bytes())]);after=(native/'d1.img').read_bytes()
    assert hashlib.sha256(before).hexdigest()==image['sha256']['d1.img']
    offset=int.from_bytes(before[16+3*80+64:16+3*80+72],'little')*512
    pattern=bytearray(range(256))*2;pattern[:22]=b'VERIDIAN-P27-SVC-WRITE'
    assert after[:offset]==before[:offset] and after[offset+512:]==before[offset+512:] and after[offset:offset+512]==pattern
    records=session['commands'];flows=[r for r in records if r.get('session_native_workflow')];assert len(flows)==1
    flow=flows[0];assert flow['real_operation_notices']==2 and flow['retained_draft']=='Session draftx' and flow['mark_read_clear_read']
    assert any(r.get('command')=='run cat tmp:u63-note.txt' and r['completed'] for r in records)
    captures=[r for r in records if r.get('session_glyphs_verified')];assert len(captures)==6
    texts=0
    for rec in captures:
        path=native/rec['screenshot'];assert sha(path)==rec['sha256'];frame=Image.open(path).convert('RGB')
        for label in rec['actual_browser_glyphs_verified']:
            pixel.verify_text(frame,'ui-sans',label['x'],label['y'],label['text'],label['ink'],label['background']);texts+=1
        palette=pixel.u56.DARK if 'dark' in path.name else pixel.u56.LIGHT;x0,y0=rec['pointer_position']
        for y in range(min(20,600-y0)):
            for x in range(min(14,800-x0)):
                if pixel.u56.OUTLINE[y]&(1<<x):assert frame.getpixel((x0+x,y0+y))==(palette['paper'] if pixel.u56.FACE[y]&(1<<x) else palette['ink'])
        keep(path,'tcg/'+path.name)
    # Original expanded border and absent desktop frame, beyond the font-mask receipts.
    expanded=Image.open(native/'session-maximized-light.png').convert('RGB')
    desktop=Image.open(native/'session-desktop-light.png').convert('RGB')
    assert expanded.getpixel((0,200))==(215,212,226)
    assert desktop.getpixel((0,200))!=expanded.getpixel((0,200))
    for rec in records:
        if 'overlay_snapshot_attempt' in rec:
            path=native/rec['overlay_snapshot_attempt'];assert sha(path)==rec['sha256'];keep(path,'tcg/'+path.name)
    for name in ['session.json','image.json','build.log','qemu.stderr.log']:keep(native/name,'tcg/'+name,name.endswith('.log'))
    raw=(native/'serial.raw.log').read_bytes();target=DEST/'tcg/serial.raw.log.gz';target.write_bytes(gzip.compress(raw,mtime=0));assert gzip.decompress(target.read_bytes())==raw
    artifacts.append({'raw_path':str(native/'serial.raw.log'),'saved_path':str(target.relative_to(ROOT)),'normalization':'lossless gzip mtime=0','raw':retain.stats(raw),'saved':retain.stats(target.read_bytes())})
    trial=SCRATCH/'u63-native-tcg';original=load(trial/'session.json')
    assert original['verdict']=='BOUND' and 'does not accept value' in original['error']
    assert sha(native/'stage/console.elf')==sha(trial/'stage/console.elf')
    observer=subprocess.check_output(['git','show',original['head']+':tools/run-u63-tcg.py'],cwd=ROOT)
    assert hashlib.sha256(observer).hexdigest()==load(trial/'image.json')['source_sha256']['tools/run-u63-tcg.py']
    keep(SCRATCH/'u63-native-tcg.log','findings/observer-qcode-bound/runner.log',True)
    for name in ['session.json','image.json']:keep(trial/name,'findings/observer-qcode-bound/'+name)
    trial_raw=(trial/'serial.raw.log').read_bytes();trial_target=DEST/'findings/observer-qcode-bound/serial.raw.log.gz';trial_target.write_bytes(gzip.compress(trial_raw,mtime=0));assert gzip.decompress(trial_target.read_bytes())==trial_raw
    artifacts.append({'raw_path':str(trial/'serial.raw.log'),'saved_path':str(trial_target.relative_to(ROOT)),'normalization':'lossless gzip mtime=0','raw':retain.stats(trial_raw),'saved':retain.stats(trial_target.read_bytes())})
    for rec in original['commands']:
        filename=rec.get('screenshot') or rec.get('overlay_snapshot_attempt')
        if filename:
            path=trial/filename;assert sha(path)==rec['sha256'];keep(path,'findings/observer-qcode-bound/'+path.name)
    host={}
    for label,folder,log,count in [('desktop','u63-host-final','u63-host-final.log',130),('sdk','u63-sdk','u63-sdk.log',178),('process','u63-process','u63-process.log',71),('launch','u63-launch','u63-launch.log',113)]:
        source_count=pins(SCRATCH/folder/'source-sha256.json');assert f'{count} passed; 0 failed;' in (SCRATCH/log).read_text()
        keep(SCRATCH/log,f'host/{label}.log',True);keep(SCRATCH/folder/'source-sha256.json',f'host/{label}-sources.json');host[label]={'passed':count,'source_files':source_count}
    comparison=load(SCRATCH/'u63-source-comparison.json');assert len(comparison['cases'])==43 and comparison['same_compiled_binary'] and comparison['baseline_commit']=='9d3422717794b8d6a9cb7b3ab8010884479c7210'
    assert comparison['binary_sha256_before']==comparison['binary_sha256_after']
    assert '670 passed; 0 failed;' in (SCRATCH/'u63-regression-at-head.log').read_text()
    for name in ['source-comparison.json','regression-command.json','regression-at-head-command.json','base-export.json','protected-checks.json','prologues.json','toolchain.json']:keep(SCRATCH/('u63-'+name),name)
    for name in ['regression.log','regression-at-head.log','inherited-current.log','inherited-baseline.log','abi.log','fonts.log','manifest.log','observer-tests.log','parked-check.log','protected.log','format-check.log']:keep(SCRATCH/('u63-'+name),'checks/'+name,True)
    # The initial source witness failure and mistyped unittest invocation are retained.
    for name in ['regression-initial.log','regression-initial-command.json','observer-invocation-error.log']:keep(SCRATCH/('u63-'+name),'findings/'+name,name.endswith('.log'))
    checks=SCRATCH/'u63-prepush-checks';rows=load(checks/'build-results-final.json');assert len(rows)==2 and all(r['exit']==0 for r in rows)
    keep(checks/'build-results-final.json','checks/build-results.json')
    for i in [1,2]:keep(checks/f'cargo-{i}-final.log',f'checks/cargo-{i}.log',True)
    assert 'all 105 manifest-touching transition(s)' in (SCRATCH/'u63-abi.log').read_text()
    assert 'Ran 29 tests' in (SCRATCH/'u63-observer-tests.log').read_text()
    protected=load(SCRATCH/'u63-protected-checks.json');assert protected['protected_delta']==[]
    result={'lane':'U63','base':'9d3422717794b8d6a9cb7b3ab8010884479c7210','head_at_collection':subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip(),'dirty_at_collection':bool(subprocess.check_output(['git','status','--porcelain'],cwd=ROOT)),
        'host':host,'selected_source_witnesses':{'passed':670,'inherited_exclusions':43,'comparison':'same final compiled binary on current/pre-U63 source roots; not an independently compiled baseline'},
        'native':{'verdict':'PASS','implementation_head':session['head'],'implementation_dirty':session['dirty'],'scope':image['scenario'],'captures':6,'independently_reverified_texts':texts,'source_files':len(image['source_sha256']),'console_load_pages':image['console_load_pages'],'console_demand':image['console_demand'],'console_band':image['console_band'],'console_elf_sha256':sha(native/'stage/console.elf'),'same_console_elf_as_initial_bound':True,'backend':'QEMU 10.0.13 TCG, cpu=max, smp1; no hardware/performance claim','workflow':flow,'older_full_scenarios':'not rerun; production H models carried','startup_disk_scratch':{'range':[offset,offset+512],'before_sha256':image['sha256']['d1.img'],'after_sha256':sha(native/'d1.img'),'scope':'existing D2/D3 startup scratch only; no new disk writer'}},
        'mandatory_checks':2,'abi_transitions':105,'observer_tests':29,'observer_test_sources':{str(path.relative_to(ROOT)):sha(path) for path in sorted((ROOT/'tools').glob('test_u*_tcg.py'))},'kernel_census':protected['kernel_census'],'fonts_bytes':11906,'findings':['initial native run stays BOUND because QMP rejected an unmapped punctuation key; complete replay uses mapped ASCII x with identical product console ELF','initial source witness expected fixed toolbar call; retargeted to session layout without exclusion','initial unittest invocation used nonexistent slash module paths; corrected to discover actual test files'],'artifacts':artifacts}
    (DEST/'validation.json').write_text(json.dumps(result,indent=2)+'\n')
    for row in artifacts:
        path=ROOT/row['saved_path'];assert sha(path)==row['saved']['sha256'] and path.stat().st_size==row['saved']['bytes']
    print(json.dumps({k:v for k,v in result.items() if k!='artifacts'},indent=2));print('Retained artifacts',len(artifacts))
if __name__=='__main__':main()
