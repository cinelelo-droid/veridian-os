"""Verify U66 source pins, original VGA pixels, pointer capture receipts and exact saved bytes."""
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
    native=SCRATCH/'u66-verified-tcg';session=load(native/'session.json');image=load(native/'image.json')
    assert session['verdict']=='PASS',session.get('error')
    assert image['lane']=='U66' and image['console_demand']<=60
    committed=load(SCRATCH/'u66-native-source-cleanliness.json')
    assert committed['head']==session['head'] and committed['all_native_inputs_match_committed_head']
    assert committed['source_sha256']==image['source_sha256']
    keep(SCRATCH/'u66-native-source-cleanliness.json','native-source-cleanliness.json')
    for p,digest in image['source_sha256'].items():assert sha(ROOT/p)==digest,p
    for p,digest in image['sha256'].items():
        if p!='d1.img':assert sha(native/p)==digest,p
    builder=importlib.import_module('build_d1_disk')
    before=builder.build_image(extras=[('runtime.elf',(native/'stage/user-bye.elf').read_bytes()),('binary.bin',(native/'binary.bin').read_bytes())])
    after=(native/'d1.img').read_bytes();assert hashlib.sha256(before).hexdigest()==image['sha256']['d1.img']
    offset=int.from_bytes(before[16+3*80+64:16+3*80+72],'little')*512
    pattern=bytearray(range(256))*2;pattern[:22]=b'VERIDIAN-P27-SVC-WRITE'
    assert after[:offset]==before[:offset] and after[offset+512:]==before[offset+512:] and after[offset:offset+512]==pattern
    records=session['commands'];flow=next(r for r in records if r.get('native_pointer_workflow'))
    scrolls=[r for r in records if 'scroll_receipt' in r];assert len(scrolls)==12
    raw=(native/'serial.raw.log').read_bytes()
    for record in scrolls:
        start,end=record['raw_interval'];assert 0<=start<end<=len(raw)
        assert record['scroll_receipt'].encode() in raw[start:end].replace(b'\r',b'')
    assert flow['note_scroll']=={'rows':21,'top':0,'bottom':7,'caret':40,'bytes':40}
    assert flow['preview_scroll']=={'bytes':2051,'captured':1024,'last_page':5}
    response=next(r['response'].encode() for r in records if r.get('command')=='run cat tmp:u66-drag.txt')
    visible,positions=importlib.import_module('run-u43-tcg').echo_view(response)
    found=re.search(rb'spawned cat pid=(\d+) state=live\n(.*?)wait pid=\1 exited code=0',visible,re.S)
    assert found and found[2]==b'Alpha'
    saved={'response_sha256':hashlib.sha256(response).hexdigest(),'payload_sha256':hashlib.sha256(found[2]).hexdigest(),
        'bytes':len(found[2]),'raw_span':[positions[found.start(2)],positions[found.end(2)-1]+1],
        'scope':'exact payload between observed spawn and same PID exit0 after excluding only known complete diagnostic lines'}
    (SCRATCH/'u66-saved-file-postvalidation.json').write_text(json.dumps(saved,indent=2)+'\n')
    keep(SCRATCH/'u66-saved-file-postvalidation.json','saved-file-postvalidation.json')
    captures=[r for r in records if r.get('pointer_workbench_capture')];assert len(captures)==6;texts=0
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
    preview_frame=Image.open(native/'pointer-file-preview-last-page-dark.png').convert('RGB')
    hex_text=importlib.import_module('run-u58-tcg').hex_line((native/'binary.bin').read_bytes(),900)
    pixel.verify_text(preview_frame,'terminal-mono',200,175,hex_text,pixel.u56.DARK['ink'],pixel.u56.DARK['paper'])
    file_mask={'screenshot':'pointer-file-preview-last-page-dark.png','font':'terminal-mono','x':200,'y':175,
        'file_offset':900,'text':hex_text,'scope':'independent postvalidation of actual final-page binary content'}
    texts+=1
    rows=re.findall(rb'\[MONITOR\] row pid=(\d+) state=\d+ code=\d+ name=([^\r\n]*)',raw)
    first=flow['monitor_last_page']*6;assert first<len(rows)
    pid,name=rows[first];name=name.decode('ascii')
    monitor_frame=Image.open(native/'pointer-process-last-page-dark.png').convert('RGB')
    pixel.verify_text(monitor_frame,'ui-sans',132,289,name,pixel.u56.DARK['ink'],pixel.u56.DARK['paper'])
    monitor_mask={'screenshot':'pointer-process-last-page-dark.png','font':'ui-sans','x':132,'y':289,
        'pid':int(pid),'text':name,'scope':'actual first process on last page, bound to backend row receipt'}
    texts+=1
    for rec in records:
        if 'overlay_snapshot_attempt' in rec:
            path=native/rec['overlay_snapshot_attempt'];assert sha(path)==rec['sha256'];keep(path,'tcg/'+path.name)
    for name in ['session.json','image.json','build.log','qemu.stderr.log']:keep(native/name,'tcg/'+name,name.endswith('.log'))
    uart(native/'serial.raw.log','tcg/serial.raw.log.gz');keep(SCRATCH/'u66-verified-tcg.log','tcg/runner.log',True)
    keep(SCRATCH/'u66-host.log','checks/initial-fixture-compile.log',True)
    # The original burst remains BOUND. Pacing is an observer change, not a product fix.
    trial=SCRATCH/'u66-native-tcg';old=load(trial/'session.json');old_image=load(trial/'image.json')
    assert old['verdict']=='BOUND' and "visible bytes=8 cursor=8" in old['error']
    trial_raw=(trial/'serial.raw.log').read_bytes()
    assert b'[NOTES] visible bytes=7 cursor=7' in trial_raw
    assert b'UI action refused:' not in trial_raw
    assert sha(trial/'stage/console.elf')==sha(native/'stage/console.elf')
    observer=subprocess.check_output(['git','show',old['head']+':tools/run-u66-tcg.py'],cwd=ROOT)
    assert hashlib.sha256(observer).hexdigest()==old_image['source_sha256']['tools/run-u66-tcg.py']
    for name,digest in old_image['source_sha256'].items():
        if name!='tools/run-u66-tcg.py':assert sha(ROOT/name)==digest,name
    finding={'original_verdict':'BOUND','expected_first_mixed_batch_bytes':8,'last_visible_bytes':7,
        'intended_batch_hex':'410a420a430a440a','layer':'unlocalized: QMP injection, emulated device or input delivery',
        'product_fix_claimed':False,'same_console_elf_sha256':sha(native/'stage/console.elf'),
        'replay_scope':'GUI text paced in batches of at most4 logical characters; original120-second expectations and glyph masks unchanged',
        'limitation':'Paced native PASS does not establish lossless mixed keyboard bursts',
        'original_observer_sha256':hashlib.sha256(observer).hexdigest()}
    (SCRATCH/'u66-input-finding.json').write_text(json.dumps(finding,indent=2)+'\n')
    keep(SCRATCH/'u66-input-finding.json','findings/unpaced-burst/finding.json')
    for name in ['session.json','image.json','qemu.stderr.log']:keep(trial/name,'findings/unpaced-burst/'+name,name.endswith('.log'))
    keep(SCRATCH/'u66-native-tcg.log','findings/unpaced-burst/runner.log',True)
    uart(trial/'serial.raw.log','findings/unpaced-burst/serial.raw.log.gz')
    for rec in old['commands']:
        if rec.get('pointer_workbench_capture'):
            path=trial/rec['screenshot'];assert sha(path)==rec['sha256'];keep(path,'findings/unpaced-burst/'+path.name)
    sampler=SCRATCH/'u66-paced-tcg';sampler_report=load(sampler/'session.json')
    assert sampler_report['verdict']=='BOUND' and sampler_report['error']=='AssertionError: '
    sampler_raw=(sampler/'serial.raw.log').read_bytes();assert sampler_raw.endswith(b'[MONITOR] visible rows=')
    sampler_image=load(sampler/'image.json')
    previous_observer=subprocess.check_output(['git','show',sampler_report['head']+':tools/run-u66-tcg.py'],cwd=ROOT)
    assert hashlib.sha256(previous_observer).hexdigest()==sampler_image['source_sha256']['tools/run-u66-tcg.py']
    assert sha(sampler/'stage/console.elf')==sha(native/'stage/console.elf')
    readiness={'original_verdict':'BOUND','reason':'Generic status=ready matched an earlier backend receipt while monitor presentation line was incomplete',
        'last_uart_suffix':'[MONITOR] visible rows=','correction':'Wait for unique filter=all status=ready presentation suffix',
        'same_console_elf_sha256':sha(native/'stage/console.elf'),'product_fix_claimed':False,'glyph_masks_and_timeouts_unchanged':True}
    (SCRATCH/'u66-monitor-readiness-finding.json').write_text(json.dumps(readiness,indent=2)+'\n')
    keep(SCRATCH/'u66-monitor-readiness-finding.json','findings/monitor-readiness/finding.json')
    for name in ['session.json','image.json','qemu.stderr.log']:keep(sampler/name,'findings/monitor-readiness/'+name,name.endswith('.log'))
    keep(SCRATCH/'u66-paced-tcg.log','findings/monitor-readiness/runner.log',True)
    uart(sampler/'serial.raw.log','findings/monitor-readiness/serial.raw.log.gz')
    for rec in sampler_report['commands']:
        if rec.get('pointer_workbench_capture'):
            path=sampler/rec['screenshot'];assert sha(path)==rec['sha256'];keep(path,'findings/monitor-readiness/'+path.name)
    host={}
    for label,folder,log,count in [('desktop','u66-host-final','u66-host-final.log',167),('sdk','u66-sdk','u66-sdk-final.log',178),('process','u66-process','u66-process-final.log',71),('launch','u66-launch','u66-launch-final.log',113)]:
        source_count=pins(SCRATCH/folder/'source-sha256.json');assert f'{count} passed; 0 failed;' in (SCRATCH/log).read_text()
        keep(SCRATCH/log,f'host/{label}.log',True);keep(SCRATCH/folder/'source-sha256.json',f'host/{label}-sources.json');host[label]={'passed':count,'source_files':source_count}
    comparison=load(SCRATCH/'u66-source-comparison.json');assert len(comparison['cases'])==43 and comparison['same_compiled_binary']
    assert comparison['baseline_commit']=='dc1f9488428a083feae61287e5936758a6ecf9ed'
    assert comparison['binary_sha256_before']==comparison['binary_sha256_after']
    assert '682 passed; 0 failed;' in (SCRATCH/'u66-regression-at-head.log').read_text()
    for name in ['source-comparison.json','regression-command.json','regression-at-head-command.json','base-export.json','protected-checks.json','prologues.json','toolchain.json']:keep(SCRATCH/('u66-'+name),name)
    for name in ['regression.log','regression-at-head.log','inherited-current.log','inherited-baseline.log','abi.log','fonts.log','manifest.log','observer-tests.log','parked-check.log','protected.log','format-check.log']:keep(SCRATCH/('u66-'+name),'checks/'+name,True)
    checks=SCRATCH/'u66-prepush-checks';rows=load(checks/'build-results-final.json');assert len(rows)==2 and all(r['exit']==0 for r in rows)
    keep(checks/'build-results-final.json','checks/build-results.json')
    for i in [1,2]:keep(checks/f'cargo-{i}-final.log',f'checks/cargo-{i}.log',True)
    assert 'all 105 manifest-touching transition(s)' in (SCRATCH/'u66-abi.log').read_text()
    assert 'Ran 29 tests' in (SCRATCH/'u66-observer-tests.log').read_text()
    protected=load(SCRATCH/'u66-protected-checks.json');assert protected['protected_delta']==[]
    result={'lane':'U66','base':comparison['baseline_commit'],
        'head_at_collection':subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip(),
        'dirty_at_collection':bool(subprocess.check_output(['git','status','--porcelain'],cwd=ROOT)),
        'host':host,'selected_source_witnesses':{'passed':682,'inherited_exclusions':43,
            'comparison':'same final compiled binary on current/pre-U66 source roots; not an independently compiled baseline'},
        'native':{'verdict':'PASS','implementation_head':session['head'],'implementation_dirty':session['dirty'],
            'scope':image['scenario'],'captures':6,'independently_reverified_texts':texts,'scroll_receipts':scrolls,
            'source_files':len(image['source_sha256']),'console_load_pages':image['console_load_pages'],
            'console_demand':image['console_demand'],'console_band':image['console_band'],'console_elf_sha256':sha(native/'stage/console.elf'),
            'backend':'QEMU 10.0.13 TCG, cpu=max, smp1; no hardware or latency claim','workflow':flow,'saved_file_exact_bytes':saved,'actual_file_content_mask':file_mask,'actual_monitor_content_mask':monitor_mask,
            'older_full_scenarios':'not rerun; production H models carried',
            'startup_disk_scratch':{'range':[offset,offset+512],'before_sha256':image['sha256']['d1.img'],'after_sha256':sha(native/'d1.img')}},
        'mandatory_checks':2,'abi_transitions':105,'observer_tests':29,
        'observer_test_sources':{str(p.relative_to(ROOT)):sha(p) for p in sorted((ROOT/'tools').glob('test_u*_tcg.py'))},
        'kernel_census':protected['kernel_census'],'fonts_bytes':11906,'input_delivery_finding':finding,'monitor_readiness_finding':readiness,'artifacts':artifacts}
    (DEST/'validation.json').write_text(json.dumps(result,indent=2)+'\n')
    for row in artifacts:
        p=ROOT/row['saved_path'];assert sha(p)==row['saved']['sha256'] and p.stat().st_size==row['saved']['bytes']
    print(json.dumps({k:v for k,v in result.items() if k!='artifacts'},indent=2));print('Retained artifacts',len(artifacts))
if __name__=='__main__':main()
