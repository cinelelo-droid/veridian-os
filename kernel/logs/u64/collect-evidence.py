"""Reverify U64 model, source, native input/storage and original VGA receipts."""
import gzip
import hashlib
import importlib
import importlib.util
import json
import re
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
def uart(source,target):
    raw=Path(source).read_bytes();path=DEST/target;path.parent.mkdir(parents=True,exist_ok=True);path.write_bytes(gzip.compress(raw,mtime=0));assert gzip.decompress(path.read_bytes())==raw
    artifacts.append({'raw_path':str(source),'saved_path':str(path.relative_to(ROOT)),'normalization':'lossless gzip mtime=0','raw':retain.stats(raw),'saved':retain.stats(path.read_bytes())})
def pins(path):
    data=load(path)
    for name,digest in data.items():assert sha(ROOT/name)==digest,name
    return len(data)
def main():
    native=SCRATCH/'u64-verified-tcg';session=load(native/'session.json');image=load(native/'image.json')
    assert session['verdict']=='PASS',session.get('error')
    assert not session['dirty'] and image['lane']=='U64' and image['console_demand']<=60
    for name,digest in image['source_sha256'].items():assert sha(ROOT/name)==digest,name
    for name,digest in image['sha256'].items():
        if name!='d1.img':assert sha(native/name)==digest,name
    builder=importlib.import_module('build_d1_disk')
    before=builder.build_image(extras=[('runtime.elf',(native/'stage/user-bye.elf').read_bytes()),('binary.bin',(native/'binary.bin').read_bytes())]);after=(native/'d1.img').read_bytes()
    assert hashlib.sha256(before).hexdigest()==image['sha256']['d1.img']
    offset=int.from_bytes(before[16+3*80+64:16+3*80+72],'little')*512
    pattern=bytearray(range(256))*2;pattern[:22]=b'VERIDIAN-P27-SVC-WRITE'
    assert after[:offset]==before[:offset] and after[offset+512:]==before[offset+512:] and after[offset:offset+512]==pattern
    records=session['commands'];flows=[r for r in records if r.get('notebook_native_workflow')];assert len(flows)==1
    flow=flows[0];assert flow['capacity']==4 and flow['clipboard_across_documents'] and flow['undo_redo_per_document'] and flow['close_cancel_then_confirm'] and flow['actual_file_import_bytes']==49
    assert any(r.get('command')=='run cat tmp:u64-a.txt' and r['completed'] for r in records)
    saved=load(SCRATCH/'u64-saved-file-postvalidation.json');assert saved['session_sha256']==sha(native/'session.json')
    response=next(r['response'].encode('ascii') for r in records if r.get('command')=='run cat tmp:u64-a.txt')
    visible,positions=importlib.import_module('run-u43-tcg').echo_view(response)
    found=re.search(rb'spawned cat pid=(\d+) state=live\n(.*?)wait pid=\1 exited code=0',visible,re.S)
    assert found and found[2]==b'Alpha' and saved['bytes']==5
    assert hashlib.sha256(response).hexdigest()==saved['response_sha256']
    assert hashlib.sha256(found[2]).hexdigest()==saved['payload_sha256']
    assert [positions[found.start(2)],positions[found.end(2)-1]+1]==saved['raw_span']
    keep(SCRATCH/'u64-saved-file-postvalidation.json','saved-file-postvalidation.json')
    captures=[r for r in records if r.get('notebook_glyphs_verified')];assert len(captures)==4
    texts=0
    for rec in captures:
        path=native/rec['screenshot'];assert sha(path)==rec['sha256'];frame=Image.open(path).convert('RGB')
        for label in rec['actual_browser_glyphs_verified']:
            pixel.verify_text(frame,'ui-sans',label['x'],label['y'],label['text'],label['ink'],label['background']);texts+=1
        for label in rec.get('actual_note_glyphs_verified',[]):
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
    uart(native/'serial.raw.log','tcg/serial.raw.log.gz')
    # Candidate replay was stopped for a reproduced document-reuse defect; never reclassified.
    trial=SCRATCH/'u64-native-tcg';original=load(trial/'session.json');stop=load(SCRATCH/'u64-first-run-stop.json')
    assert original['verdict']=='BOUND' and 'search state' in stop['reason']
    old_observer=subprocess.check_output(['git','show',original['head']+':tools/run-u64-tcg.py'],cwd=ROOT)
    assert hashlib.sha256(old_observer).hexdigest()==load(trial/'image.json')['source_sha256']['tools/run-u64-tcg.py']
    for name in ['session.json','image.json']:keep(trial/name,'findings/stopped-candidate/'+name)
    uart(trial/'serial.raw.log','findings/stopped-candidate/serial.raw.log.gz')
    keep(SCRATCH/'u64-native-tcg.log','findings/stopped-candidate/runner.log',True)
    keep(SCRATCH/'u64-first-run-stop.json','findings/stopped-candidate/stop.json')
    for name in ['u64-host-initial.log','u64-search-reuse-host.log']:
        keep(SCRATCH/name,'findings/'+name,True)
    assert '142 passed; 1 failed;' in (SCRATCH/'u64-search-reuse-host.log').read_text()
    assert 'n.search.query.value().is_empty()' in (SCRATCH/'u64-search-reuse-host.log').read_text()
    sampler=SCRATCH/'u64-final-tcg';sampler_report=load(sampler/'session.json')
    assert sampler_report['verdict']=='BOUND' and 'pointer coverage absent' in sampler_report['error']
    assert sha(native/'stage/console.elf')==sha(sampler/'stage/console.elf')
    old_capture_source=subprocess.check_output(['git','show',sampler_report['head']+':tools/run-u64-tcg.py'],cwd=ROOT)
    assert hashlib.sha256(old_capture_source).hexdigest()==load(sampler/'image.json')['source_sha256']['tools/run-u64-tcg.py']
    for name in ['session.json','image.json']:keep(sampler/name,'findings/pointer-sampler-bound/'+name)
    uart(sampler/'serial.raw.log','findings/pointer-sampler-bound/serial.raw.log.gz')
    keep(SCRATCH/'u64-final-tcg.log','findings/pointer-sampler-bound/runner.log',True)
    post=load(SCRATCH/'u64-pointer-bound-postvalidation.json');assert post['texts']==4
    path=Path(post['path']);assert sha(path)==post['sha256']
    bounded=Image.open(path).convert('RGB');dark=pixel.u56.DARK
    for font,x,y,value,ink,bg in [('ui-sans',56,113,'u64-a.txt',dark['ink'],dark['menu']),('ui-sans',542,113,'Nota',dark['paper'],dark['cursor']),('ui-sans',56,150,'Sem nome',dark['ink'],dark['paper']),('terminal-mono',64,212,'Fourth',dark['ink'],dark['paper'])]:pixel.verify_text(bounded,font,x,y,value,ink,bg)
    keep(SCRATCH/'u64-pointer-bound-postvalidation.json','findings/pointer-sampler-bound/postvalidation.json')
    for rec in sampler_report['commands']:
        filename=rec.get('screenshot') or rec.get('overlay_snapshot_attempt')
        if filename:
            path=sampler/filename;assert sha(path)==rec['sha256'];keep(path,'findings/pointer-sampler-bound/'+path.name)
    host={}
    for label,folder,log,count in [('desktop','u64-host-final','u64-host-final.log',143),('sdk','u64-sdk','u64-sdk.log',178),('process','u64-process','u64-process.log',71),('launch','u64-launch','u64-launch.log',113)]:
        source_count=pins(SCRATCH/folder/'source-sha256.json');assert f'{count} passed; 0 failed;' in (SCRATCH/log).read_text()
        keep(SCRATCH/log,f'host/{label}.log',True);keep(SCRATCH/folder/'source-sha256.json',f'host/{label}-sources.json');host[label]={'passed':count,'source_files':source_count}
    comparison=load(SCRATCH/'u64-source-comparison.json');assert len(comparison['cases'])==43 and comparison['same_compiled_binary'] and comparison['baseline_commit']=='09024f60c4cf6f8d52ada0fac49261d93714f61f'
    assert comparison['binary_sha256_before']==comparison['binary_sha256_after']
    assert '674 passed; 0 failed;' in (SCRATCH/'u64-regression-at-head.log').read_text()
    for name in ['source-comparison.json','regression-command.json','regression-at-head-command.json','base-export.json','protected-checks.json','prologues.json','toolchain.json']:keep(SCRATCH/('u64-'+name),name)
    for name in ['regression.log','regression-at-head.log','inherited-current.log','inherited-baseline.log','abi.log','fonts.log','manifest.log','observer-tests.log','parked-check.log','protected.log','format-check.log']:keep(SCRATCH/('u64-'+name),'checks/'+name,True)
    checks=SCRATCH/'u64-prepush-checks';rows=load(checks/'build-results-final.json');assert len(rows)==2 and all(r['exit']==0 for r in rows)
    keep(checks/'build-results-final.json','checks/build-results.json')
    for i in [1,2]:keep(checks/f'cargo-{i}-final.log',f'checks/cargo-{i}.log',True)
    assert 'all 105 manifest-touching transition(s)' in (SCRATCH/'u64-abi.log').read_text()
    assert 'Ran 29 tests' in (SCRATCH/'u64-observer-tests.log').read_text()
    protected=load(SCRATCH/'u64-protected-checks.json');assert protected['protected_delta']==[]
    result={'lane':'U64','base':'09024f60c4cf6f8d52ada0fac49261d93714f61f','head_at_collection':subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip(),'dirty_at_collection':bool(subprocess.check_output(['git','status','--porcelain'],cwd=ROOT)),
        'host':host,'selected_source_witnesses':{'passed':674,'inherited_exclusions':43,'comparison':'same final compiled binary on current/pre-U64 source roots; not an independently compiled baseline'},
        'native':{'verdict':'PASS','implementation_head':session['head'],'implementation_dirty':session['dirty'],'scope':image['scenario'],'captures':4,'independently_reverified_texts':texts,'source_files':len(image['source_sha256']),'console_load_pages':image['console_load_pages'],'console_demand':image['console_demand'],'console_band':image['console_band'],'console_elf_sha256':sha(native/'stage/console.elf'),'same_console_elf_as_pointer_bound':True,'backend':'QEMU 10.0.13 TCG, cpu=max, smp1; no hardware/performance claim','workflow':flow,'saved_file_exact_bytes':saved,'older_full_scenarios':'not rerun; production H models carried','startup_disk_scratch':{'range':[offset,offset+512],'before_sha256':image['sha256']['d1.img'],'after_sha256':sha(native/'d1.img'),'scope':'existing D2/D3 startup scratch only; no new disk writer'}},
        'mandatory_checks':2,'abi_transitions':105,'observer_tests':29,'observer_test_sources':{str(path.relative_to(ROOT)):sha(path) for path in sorted((ROOT/'tools').glob('test_u*_tcg.py'))},'kernel_census':protected['kernel_census'],'fonts_bytes':11906,
        'findings':['pointer sampler run stays BOUND; four dark text masks postvalidated without pointer credit; complete replay uses fresh painted-position receipts with identical product ELF and unchanged8-sample retry bound','old viewport test expected16 visible lines; retargeted to14-line document area','reused document slot retained closed query; reproduced142/1, corrected143/0; candidate native replay remains BOUND after explicit stop','empty timeline record now establishes its own current baseline, never a foreign snapshot reference'],
        'artifacts':artifacts}
    (DEST/'validation.json').write_text(json.dumps(result,indent=2)+'\n')
    for row in artifacts:
        path=ROOT/row['saved_path'];assert sha(path)==row['saved']['sha256'] and path.stat().st_size==row['saved']['bytes']
    print(json.dumps({k:v for k,v in result.items() if k!='artifacts'},indent=2));print('Retained artifacts',len(artifacts))
if __name__=='__main__':main()
