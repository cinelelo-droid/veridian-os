"""Retain/reverify U62 source-pinned native screenshots and bounded observer findings."""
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
sys.path.insert(0,str(ROOT/'tools'));pixel=importlib.import_module('run-u57-tcg');prompt=importlib.import_module('u62_prompt_observer')
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
load=lambda p:json.loads(Path(p).read_text())
artifacts=[]
def keep(source,target,normalize=False):
    row=retain.retain(source,target,normalize);artifacts.append(row)
def uart(source,target):
    raw=Path(source).read_bytes();p=DEST/target;p.parent.mkdir(parents=True,exist_ok=True);p.write_bytes(gzip.compress(raw,mtime=0));assert gzip.decompress(p.read_bytes())==raw
    artifacts.append({'raw_path':str(source),'saved_path':str(p.relative_to(ROOT)),'normalization':'lossless gzip mtime=0','raw':retain.stats(raw),'saved':retain.stats(p.read_bytes())})
def source_pins(path):
    pins=load(path)
    for name,digest in pins.items():assert sha(ROOT/name)==digest,name
    return len(pins)
def main():
    native=SCRATCH/'u62-final-tcg';session=load(native/'session.json');image=load(native/'image.json');assert session['verdict']=='PASS',session.get('error')
    assert image['lane']=='U62' and image['console_demand']<=60
    for name,digest in image['source_sha256'].items():assert sha(ROOT/name)==digest,name
    for name,digest in image['sha256'].items():
        if name!='d1.img':assert sha(native/name)==digest,name
    builder=importlib.import_module('build_d1_disk');before=builder.build_image(extras=[('runtime.elf',(native/'stage/user-bye.elf').read_bytes()),('binary.bin',(native/'binary.bin').read_bytes())]);after=(native/'d1.img').read_bytes()
    assert hashlib.sha256(before).hexdigest()==image['sha256']['d1.img']
    offset=int.from_bytes(before[16+3*80+64:16+3*80+72],'little')*512;pattern=bytearray(range(256))*2;pattern[:22]=b'VERIDIAN-P27-SVC-WRITE'
    assert after[:offset]==before[:offset] and after[offset+512:]==before[offset+512:] and after[offset:offset+512]==pattern
    records=session['commands'];flow=[r for r in records if r.get('launcher_native_workflow')];assert len(flow)==1 and flow[0]['real_file_snapshot']==6 and flow[0]['alt_tab_retained_draft']
    assert any(r.get('command')=='echo Keep-ok' and r['completed'] for r in records)
    captures=[r for r in records if r.get('launcher_glyphs_verified')];assert len(captures)==4
    texts=0
    for rec in captures:
        path=native/rec['screenshot'];assert sha(path)==rec['sha256'];frame=Image.open(path).convert('RGB')
        for label in rec['actual_browser_glyphs_verified']:
            pixel.verify_text(frame,'ui-sans',label['x'],label['y'],label['text'],label['ink'],label['background']);texts+=1
        palette=pixel.u56.DARK if 'dark' in path.name else pixel.u56.LIGHT;x0,y0=rec['pointer_position']
        for y in range(min(20,600-y0)):
            for x in range(min(14,800-x0)):
                if pixel.u56.OUTLINE[y]&(1<<x):assert frame.getpixel((x0+x,y0+y))==(palette['paper'] if pixel.u56.FACE[y]&(1<<x) else palette['ink'])
        keep(path,'tcg/final/'+path.name)
    for rec in records:
        if 'overlay_snapshot_attempt' in rec:
            path=native/rec['overlay_snapshot_attempt'];assert sha(path)==rec['sha256'];keep(path,'tcg/final/'+path.name)
    for name in ['session.json','image.json','build.log','qemu.stderr.log']:keep(native/name,'tcg/final/'+name,name.endswith('.log'))
    uart(native/'serial.raw.log','tcg/final/serial.raw.log.gz')
    # Original trial/control verdicts remain BOUND. Only prompt bytes are postvalidated.
    post=load(SCRATCH/'u62-prompt-postvalidation.json')
    for label in ['u62-native-tcg','u62-u61-boot-control']:
        trial=SCRATCH/label;raw=(trial/'serial.raw.log').read_bytes();assert hashlib.sha256(raw).hexdigest()==post[label]['raw_sha256'];assert list(prompt.prompt_span(raw))==post[label]['prompt_span']
        report='session.json' if label=='u62-native-tcg' else 'control.json';assert load(trial/report)['verdict']=='BOUND';target='tcg/'+('prompt-observer-bound' if label=='u62-native-tcg' else 'baseline-boot-control')
        keep(trial/report,target+'/'+report);uart(trial/'serial.raw.log',target+'/serial.raw.log.gz')
        if (trial/'image.json').exists():keep(trial/'image.json',target+'/image.json')
    assert sha(native/'stage/console.elf')==sha(SCRATCH/'u62-native-tcg/stage/console.elf')
    for name in ['u62-first-run-stop.json','u62-prompt-postvalidation.json','u62-prompt-bound-diagnostic.json','u62-live-registers.json']:
        keep(SCRATCH/name,'findings/'+name.removeprefix('u62-'))
    host={}
    for label,folder,count in [('editor','u62-host-final',118),('sdk','u62-sdk',92),('process','u62-process',71),('launch','u62-launch',113)]:
        path=SCRATCH/folder;pin_count=source_pins(path/'source-sha256.json');log=SCRATCH/('u62-host-final.log' if label=='editor' else f'u62-{label}.log');assert f'{count} passed; 0 failed;' in log.read_text();keep(log,f'host/{label}.log',True);keep(path/'source-sha256.json',f'host/{label}-sources.json');host[label]={'passed':count,'source_files':pin_count}
    comparison=load(SCRATCH/'u62-source-comparison.json');assert len(comparison['cases'])==43 and comparison['same_compiled_binary'];assert comparison['baseline_commit']=='050c037258daa1d29055a140c1766c1809c998e0';assert comparison['binary_sha256_before']==comparison['binary_sha256_after']
    assert '666 passed; 0 failed;' in (SCRATCH/'u62-regression-at-head.log').read_text()
    for name in ['source-comparison.json','regression-command.json','regression-at-head-command.json','base-export.json','protected-checks.json','prologues.json','toolchain.json']:keep(SCRATCH/('u62-'+name),name)
    for name in ['regression.log','regression-at-head.log','inherited-current.log','inherited-baseline.log','abi.log','fonts.log','manifest.log','observer-tests.log','parked-check.log','protected.log','format-check.log']:keep(SCRATCH/('u62-'+name),'checks/'+name,True)
    checks=SCRATCH/'u62-prepush-checks';rows=load(checks/'build-results-final.json');assert len(rows)==2 and all(r['exit']==0 for r in rows);keep(checks/'build-results-final.json','checks/build-results.json')
    for i in [1,2]:keep(checks/f'cargo-{i}-final.log',f'checks/cargo-{i}.log',True)
    assert 'all 105 manifest-touching transition(s)' in (SCRATCH/'u62-abi.log').read_text();assert 'Ran 29 tests' in (SCRATCH/'u62-observer-tests.log').read_text()
    protected=load(SCRATCH/'u62-protected-checks.json');assert protected['protected_delta']==[]
    result={'lane':'U62','base':'050c037258daa1d29055a140c1766c1809c998e0','head_at_collection':subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip(),'dirty_at_collection':bool(subprocess.check_output(['git','status','--porcelain'],cwd=ROOT)),
        'host':host,'selected_source_witnesses':{'passed':666,'inherited_exclusions':43,'comparison':'same final compiled binary against current/pre-U62 source roots; not an independently compiled baseline'},
        'native':{'verdict':'PASS','implementation_head':session['head'],'implementation_dirty':session['dirty'],'scope':image['scenario'],'captures':4,'independently_reverified_texts':texts,'source_files':len(image['source_sha256']),'console_demand':image['console_demand'],'console_band':image['console_band'],'console_elf_sha256':sha(native/'stage/console.elf'),'same_product_elf_as_prompt_bound_trial':True,'terminal_forwarded_bytes':flow[0]['terminal_forwarded_bytes'],'backend':'QEMU TCG, smp1; no hardware/performance claim','older_full_scenarios':'not rerun; carried production H models only','observer_finding':'original trial/control stay BOUND; literal prompts independently observed across diagnostics; final corrected observer session PASS','startup_disk_scratch':{'range':[offset,offset+512],'before_sha256':image['sha256']['d1.img'],'after_sha256':sha(native/'d1.img'),'scope':'existing D2/D3 startup scratch pattern only; no launcher disk writer'}},
        'mandatory_checks':2,'abi_transitions':105,'observer_tests':29,'kernel_census':protected['kernel_census'],'fonts_bytes':11906,'observer_test_source_sha256':sha(ROOT/'tools/test_u62_tcg.py'),'artifacts':artifacts}
    (DEST/'validation.json').write_text(json.dumps(result,indent=2)+'\n')
    for row in artifacts:
        p=ROOT/row['saved_path'];assert sha(p)==row['saved']['sha256'] and p.stat().st_size==row['saved']['bytes']
    print(json.dumps({k:v for k,v in result.items() if k!='artifacts'},indent=2));print('Retained artifacts',len(artifacts))
if __name__=='__main__':main()
