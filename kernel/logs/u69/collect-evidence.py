"""Retain verified native desktop expansion sources, original pixels and directed checks."""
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
load=lambda p:json.loads(Path(p).read_text())
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
artifacts=[]
def keep(source,target,normalize=False):artifacts.append(retain.retain(source,target,normalize))
def compressed(source,target):
    raw=Path(source).read_bytes();path=DEST/target;path.parent.mkdir(parents=True,exist_ok=True);saved=gzip.compress(raw,mtime=0);path.write_bytes(saved);assert gzip.decompress(saved)==raw
    artifacts.append({'raw_path':str(source),'saved_path':str(path.relative_to(ROOT)),'normalization':'lossless gzip mtime=0','raw':retain.stats(raw),'saved':retain.stats(saved)})
def pins(path):
    data=load(path)
    for name,digest in data.items():assert sha(ROOT/name)==digest,name
    return len(data)
def main():
    native=SCRATCH/'u69-release-tcg';session=load(native/'session.json');info=load(native/'image.json')
    assert session['verdict']=='PASS' and not session['dirty'];assert info['lane']=='U69' and info['console_demand']<=60
    for name,digest in info['source_sha256'].items():
        assert sha(ROOT/name)==digest,name
        actual=subprocess.check_output(['git','show',session['head']+':'+name],cwd=ROOT)
        assert hashlib.sha256(actual).hexdigest()==digest,name
    for name,digest in info['sha256'].items():
        if name!='d1.img':assert sha(native/name)==digest,name
    proof={'head':session['head'],'session_dirty':session['dirty'],'all_native_inputs_match_committed_head':True,'all_native_inputs_match_delivery_sources':True,'source_sha256':info['source_sha256']}
    (SCRATCH/'u69-native-source-cleanliness.json').write_text(json.dumps(proof,indent=2)+'\n');keep(SCRATCH/'u69-native-source-cleanliness.json','native-source-cleanliness.json')
    builder=importlib.import_module('build_d1_disk');before=builder.build_image(extras=[('runtime.elf',(native/'stage/user-bye.elf').read_bytes()),('binary.bin',(native/'binary.bin').read_bytes())]);after=(native/'d1.img').read_bytes()
    assert hashlib.sha256(before).hexdigest()==info['sha256']['d1.img']
    offset=int.from_bytes(before[16+3*80+64:16+3*80+72],'little')*512;pattern=bytearray(range(256))*2;pattern[:22]=b'VERIDIAN-P27-SVC-WRITE'
    assert after[:offset]==before[:offset] and after[offset+512:]==before[offset+512:] and after[offset:offset+512]==pattern
    rows=session['commands'];flow=next(r for r in rows if r.get('native_expansion_complete'));assert flow['implementations']==5
    copy=next(r for r in rows if 'shared_reader_copy' in r);crc,length=subprocess.check_output(['cksum',str(native/'binary.bin')],text=True).split()[:2]
    assert copy['shared_reader_copy']=={'name':'tmp:u69-copy.bin','crc':int(crc),'bytes':int(length)} and int(length)==2051
    crc,length=subprocess.check_output(['cksum',str(native/'stage/user-bye.elf')],text=True).split()[:2]
    assert flow['shared_reader_properties']=={'name':'runtime.elf','crc':int(crc),'bytes':int(length)} and int(length)>4096
    assert any(r.get('terminal_capture_preserves_shell_draft')=='echo kept-ok' and r['existing_note_retained'] for r in rows)
    raw=(native/'serial.raw.log').read_bytes().replace(b'\r',b'')
    for token in [b'[CALC] input=(12+8)*3 result=60 history=1 status=ready',b'[CALC] input=1/0 result=none history=1 status=Divisao por zero.',b'[TEXTTOOLS] words=2 lines=2 query=2 status=ready',b'[TRANSCRIPT] lines=10 bytes=42 status=ready',b'[PLACES] mode=1 favorites=0 recent=1',b'[STYLE] accent=2 colour=6871982']:
        assert token in raw,token
    captures=[r for r in rows if 'toolkit_glyphs_verified' in r];assert len(captures)==9;masks=0
    for row in captures:
        path=native/row['screenshot'];assert sha(path)==row['sha256'];frame=Image.open(path).convert('RGB');assert frame.size==(800,600)
        p=row['palette'];x0,y0=row['pointer_position'];assert row['actual_pointer_pixels_verified']
        assert all(frame.getpixel((x0+x,y0+y))==tuple(p['paper'] if pixel.u56.FACE[y]&(1<<x) else p['ink']) for y in range(min(20,600-y0)) for x in range(min(14,800-x0)) if pixel.u56.OUTLINE[y]&(1<<x))
        for label in row['actual_browser_glyphs_verified']:
            pixel.verify_text(frame,'ui-sans',label['x'],label['y'],label['text'],tuple(label['ink']),tuple(label['background']));masks+=1
        for label in row['toolkit_glyphs_verified']:
            pixel.verify_text(frame,label['font'],label['x'],label['y'],label['text'],tuple(label['ink']),tuple(label['background']));masks+=1
        keep(path,'tcg/'+path.name)
    assert masks==22
    for path in native.glob('*.attempt-*.png'):keep(path,'tcg/'+path.name)
    for name in ['session.json','image.json','binary.bin','qemu.stderr.log']:keep(native/name,'tcg/'+name)
    compressed(native/'serial.raw.log','tcg/serial.raw.log.gz');keep(SCRATCH/'u69-release-tcg.log','tcg/runner.log',True)
    hosts={}
    for label,folder,log,count in [('desktop','u69-host-final','u69-host-after-modal.log',231),('sdk','u69-sdk','u69-sdk-recovery.log',178),('process','u69-process','u69-process-final.log',71),('launch','u69-launch','u69-launch-final.log',113)]:
        assert f'{count} passed; 0 failed;' in (SCRATCH/log).read_text(),label
        manifest=SCRATCH/folder/'source-sha256.json';hosts[label]={'passed':count,'source_pins':pins(manifest)}
        keep(manifest,f'host/{label}-sources.json');keep(SCRATCH/log,f'host/{label}.log',True)
    comparison=load(SCRATCH/'u69-source-comparison.json');assert len(comparison['cases'])==43 and comparison['same_compiled_binary']
    assert comparison['binary_sha256_before']==comparison['binary_sha256_after']==sha(comparison['binary'])
    assert all(r['current']=='FAIL' and r['baseline']=='FAIL' for r in comparison['cases'])
    assert '696 passed; 0 failed;' in (SCRATCH/'u69-regression-at-head.log').read_text()
    for name in ['source-comparison.json','regression-command.json','regression-at-head-command.json','base-export.json','protected-checks.json','native-stack-frames.json','toolchain.json']:
        keep(SCRATCH/('u69-'+name),name)
    for name in ['regression-at-head','inherited-current','inherited-baseline','fonts','manifest','observer-tests','abi','format','parked']:
        keep(SCRATCH/('u69-'+name+'.log'),'checks/'+name+'.log',True)
    assert not (SCRATCH/'u69-format.log').read_bytes();assert (SCRATCH/'u69-parked.log').read_text().count(': OK')==6
    assert 'Ran 29 tests' in (SCRATCH/'u69-observer-tests.log').read_text() and '\nOK\n' in (SCRATCH/'u69-observer-tests.log').read_text()
    assert 'CHECK PASS' in (SCRATCH/'u69-fonts.log').read_text() and 'all 27 expected members declared' in (SCRATCH/'u69-manifest.log').read_text()
    assert 'all 105 manifest-touching transition(s)' in (SCRATCH/'u69-abi.log').read_text()
    builds=load(SCRATCH/'u69-prepush-checks/build-results-final.json');assert len(builds)==2 and all(r['exit']==0 for r in builds)
    keep(SCRATCH/'u69-prepush-checks/build-results-final.json','checks/build-results.json')
    for n in [1,2]:keep(SCRATCH/f'u69-prepush-checks/cargo-{n}-final.log',f'checks/cargo-{n}.log',True)
    for path in (SCRATCH/'u69-capacity').iterdir():
        if path.suffix=='.log':keep(path,'capacity/'+path.name,True)
        elif path.suffix in ['.json','.ld','.toml']:keep(path,'capacity/'+path.name)
    for name in ['carried-host','tests-before-luminance-types','default-accent-contrast']:
        keep(SCRATCH/('u69-'+name+'.log'),'findings/'+name+'.log',True)
    for name in ['baseline-export-recovery','cache-recovery','baseline-dedup','replay-cancellation']:
        keep(SCRATCH/('u69-'+name+'.json'),'findings/'+name+'.json')
    for name in ['sdk','process','launch','regression-before-cache-recovery']:
        compressed(SCRATCH/('u69-'+name+'.log'),'findings/environment-'+name+'.log.gz')
    keep(SCRATCH/'u69-regression-command-before-cache-recovery.json','findings/environment-regression-command.json')
    cancelled=SCRATCH/'u69-native-tcg'
    for name in ['session.json','image.json']:
        if (cancelled/name).exists():keep(cancelled/name,'findings/cancelled-observer/'+name)
    if (cancelled/'serial.raw.log').exists():compressed(cancelled/'serial.raw.log','findings/cancelled-observer/serial.raw.log.gz')
    for p in cancelled.glob('*.png'):keep(p,'findings/cancelled-observer/'+p.name)
    keep(SCRATCH/'u69-native-tcg.log','findings/cancelled-observer/runner.log',True)
    modal=SCRATCH/'u69-verified-tcg';assert load(modal/'session.json')['verdict']=='BOUND'
    for name in ['session.json','image.json']:keep(modal/name,'findings/modal-gesture/'+name)
    for p in modal.glob('*.png'):keep(p,'findings/modal-gesture/'+p.name)
    compressed(modal/'serial.raw.log','findings/modal-gesture/serial.raw.log.gz')
    keep(SCRATCH/'u69-verified-tcg.log','findings/modal-gesture/runner.log',True)
    keep(SCRATCH/'u69-modal-regression.json','findings/modal-regression.json')
    keep(SCRATCH/'u69-modal-regression.log','findings/modal-regression.log',True)
    compressed(SCRATCH/'u69-modal-regression/pointer_capture_before.rs','findings/modal-regression/pointer_capture_before.rs.gz')
    compressed(SCRATCH/'u69-modal-regression/graphics.rs','findings/modal-regression/graphics.rs.gz')
    keep(SCRATCH/'u69-modal-regression-build.log','findings/modal-regression/build.log',True)
    compressed(SCRATCH/'u69-regression-before-reader-pin.log','findings/previous-reader-pin.log.gz')

    observer_failed=SCRATCH/'u69-final-tcg';previous=load(observer_failed/'session.json');previous_image=load(observer_failed/'image.json')
    assert previous['verdict']=='BOUND' and 'cksum' in previous['error']
    assert [name for name,digest in info['source_sha256'].items() if previous_image['source_sha256'].get(name)!=digest]==['tools/run-u69-tcg.py']
    for name,digest in info['sha256'].items():
        if name.endswith('.elf'):assert previous_image['sha256'][name]==digest,name
    for name in ['session.json','image.json']:keep(observer_failed/name,'findings/checksum-command/'+name)
    for p in observer_failed.glob('*.png'):keep(p,'findings/checksum-command/'+p.name)
    compressed(observer_failed/'serial.raw.log','findings/checksum-command/serial.raw.log.gz')
    keep(SCRATCH/'u69-final-tcg.log','findings/checksum-command/runner.log',True)
    result={'lane':'U69','status':'PASS','implementations':5,'native':'QEMU TCG / Bochs only; no hardware/KVM claim','native_head':session['head'],'session_dirty':session['dirty'],
        'native_source_pins':len(info['source_sha256']),'screenshots':len(captures),'independently_reverified_text_masks':masks,'pointer_masks':len(captures),
        'console':{'load_pages':info['console_load_pages'],'demand':info['console_demand'],'reservation':60},'host':hosts,
        'selected_source_regression':{'passed':696,'failed':0,'inherited_exclusions':43,'comparison':'same compiled binary against current and pre-U69 source-only export; not independently compiled baseline'},
        'observer_tests':29,'abi_transitions':105,'shared_reader_copy':copy['shared_reader_copy'],'shared_reader_properties':flow['shared_reader_properties'],'disk_delta':'only existing startup sector; copy stays in RAM and favorites deletion changes references only',
        'open_findings':['U66 fast mixed-key burst loss remains unlocalized; observer paces four logical UI characters','Inherited light Theme accent contrast 4.452668579:1 is preserved; five custom accents meet 4.5:1','Console memory reservation has no remaining page headroom'],
        'stack_scope':'Actual function prologues, not a whole-call-chain stack proof','collector_sha256':sha(Path(__file__)),'artifacts':artifacts}
    (DEST/'validation.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps({k:v for k,v in result.items() if k!='artifacts'},indent=2));print('artifacts',len(artifacts))
if __name__=='__main__':main()
