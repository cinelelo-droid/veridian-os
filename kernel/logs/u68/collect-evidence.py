"""Retain verified native toolkit sources, original pixels and directed checks."""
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
    native=SCRATCH/'u68-release-tcg';session=load(native/'session.json');image=load(native/'image.json')
    assert session['verdict']=='PASS',session.get('error');assert image['lane']=='U68' and image['console_demand']<=60
    for name,digest in image['source_sha256'].items():
        assert sha(ROOT/name)==digest,name
        source=subprocess.check_output(['git','show',session['head']+':'+name],cwd=ROOT);assert hashlib.sha256(source).hexdigest()==digest,name
    proof={'head':session['head'],'session_dirty_preserved':session['dirty'],'all_native_inputs_match_committed_head':True,'all_native_inputs_match_delivery_sources':True,'source_sha256':image['source_sha256']}
    (SCRATCH/'u68-native-source-cleanliness.json').write_text(json.dumps(proof,indent=2)+'\n');keep(SCRATCH/'u68-native-source-cleanliness.json','native-source-cleanliness.json')
    for name,digest in image['sha256'].items():
        if name!='d1.img':assert sha(native/name)==digest,name
    builder=importlib.import_module('build_d1_disk');before=builder.build_image(extras=[('runtime.elf',(native/'stage/user-bye.elf').read_bytes()),('binary.bin',(native/'binary.bin').read_bytes())]);after=(native/'d1.img').read_bytes()
    assert hashlib.sha256(before).hexdigest()==image['sha256']['d1.img'];offset=int.from_bytes(before[16+3*80+64:16+3*80+72],'little')*512
    pattern=bytearray(range(256))*2;pattern[:22]=b'VERIDIAN-P27-SVC-WRITE'
    assert after[:offset]==before[:offset] and after[offset+512:]==before[offset+512:] and after[offset:offset+512]==pattern
    records=session['commands'];flow=next(r for r in records if r.get('native_toolkit_complete'));assert flow['implementations']==4
    crc,length=subprocess.check_output(['cksum',str(native/'stage/user-bye.elf')],text=True).split()[:2]
    assert flow['file_checksum']=={'name':'runtime.elf','crc':int(crc),'bytes':int(length)} and int(length)>4096
    assert any(r.get('shell_draft_preserved')=='echo kept-ok' and r['search_query_excluded_from_shell'] for r in records)
    raw=(native/'serial.raw.log').read_bytes().replace(b'\r',b'')
    for marker in [b'[TERMSEARCH] open=1 matches=1 row=0 col=10 query=seq status=ready',b'[EDITOR] selected=4',b'[NOTES] visible bytes=15 cursor=8 dirty=yes',
        f'[PROPERTIES] name=runtime.elf bytes={length} crc={crc} status=ready'.encode(),b'[A11Y] contrast=1 caret=1 status=ready']:
        assert marker in raw,marker
    captures=[r for r in records if 'toolkit_glyphs_verified' in r];assert len(captures)==5;masks=0;carets=0
    for row in captures:
        path=native/row['screenshot'];assert sha(path)==row['sha256'];frame=Image.open(path).convert('RGB');assert frame.size==(800,600)
        palette=row['palette'];x0,y0=row['pointer_position'];assert row['actual_pointer_pixels_verified']
        assert all(frame.getpixel((x0+x,y0+y))==tuple(palette['paper'] if pixel.u56.FACE[y]&(1<<x) else palette['ink']) for y in range(min(20,600-y0)) for x in range(min(14,800-x0)) if pixel.u56.OUTLINE[y]&(1<<x))
        for label in row['actual_browser_glyphs_verified']:
            pixel.verify_text(frame,'ui-sans',label['x'],label['y'],label['text'],tuple(label['ink']),tuple(label['background']));masks+=1
        for label in row['toolkit_glyphs_verified']:
            pixel.verify_text(frame,label['font'],label['x'],label['y'],label['text'],tuple(label['ink']),tuple(label['background']));masks+=1
        if 'strong_caret_pixels' in row:
            c=row['strong_caret_pixels'];assert (c['width'],c['height'])==(4,14)
            assert all(frame.getpixel((x,y))==tuple(c['colour']) for y in range(c['y'],c['y']+c['height']) for x in range(c['x'],c['x']+c['width']));carets+=1
        keep(path,'tcg/'+path.name)
    assert carets==1 and masks==10
    for path in native.glob('*.attempt-*.png'):keep(path,'tcg/'+path.name)
    for name in ['session.json','image.json','binary.bin','qemu.stderr.log']:keep(native/name,'tcg/'+name)
    compressed(native/'serial.raw.log','tcg/serial.raw.log.gz');keep(SCRATCH/'u68-release-tcg.log','tcg/runner.log',True)
    hosts={}
    for label,folder,log,count in [('desktop','u68-host-release','u68-host-release.log',204),('sdk','u68-sdk','u68-sdk.log',178),('process','u68-process','u68-process.log',71),('launch','u68-launch','u68-launch.log',113)]:
        assert f'{count} passed; 0 failed;' in (SCRATCH/log).read_text(),label
        manifest=SCRATCH/folder/'source-sha256.json';hosts[label]={'passed':count,'source_pins':pins(manifest)}
        keep(manifest,f'host/{label}-sources.json');keep(SCRATCH/log,f'host/{label}.log',True)
    comparison=load(SCRATCH/'u68-source-comparison.json');assert len(comparison['cases'])==43 and comparison['same_compiled_binary']
    assert comparison['binary_sha256_before']==comparison['binary_sha256_after']==sha(comparison['binary'])
    assert all(r['current']=='FAIL' and r['baseline']=='FAIL' for r in comparison['cases'])
    assert '690 passed; 0 failed;' in (SCRATCH/'u68-regression-at-head.log').read_text()
    for name in ['source-comparison.json','regression-command.json','regression-at-head-command.json','base-export.json','protected-checks.json','native-stack-frames.json','crc-vectors.json','toolchain.json']:
        keep(SCRATCH/('u68-'+name),name)
    for name in ['regression-at-head','inherited-current','inherited-baseline','fonts','manifest','observer-tests','abi','format','parked']:
        keep(SCRATCH/('u68-'+name+'.log'),'checks/'+name+'.log',True)
    assert not (SCRATCH/'u68-format.log').read_bytes();assert (SCRATCH/'u68-parked.log').read_text().count(': OK')==6
    assert 'Ran 29 tests' in (SCRATCH/'u68-observer-tests.log').read_text() and '\nOK\n' in (SCRATCH/'u68-observer-tests.log').read_text()
    assert 'CHECK PASS' in (SCRATCH/'u68-fonts.log').read_text() and 'all 27 expected members declared' in (SCRATCH/'u68-manifest.log').read_text()
    assert 'all 105 manifest-touching transition(s)' in (SCRATCH/'u68-abi.log').read_text()
    builds=load(SCRATCH/'u68-prepush-checks/build-results-final.json');assert len(builds)==2 and all(r['exit']==0 for r in builds)
    keep(SCRATCH/'u68-prepush-checks/build-results-final.json','checks/build-results.json')
    for n in [1,2]:keep(SCRATCH/f'u68-prepush-checks/cargo-{n}-final.log',f'checks/cargo-{n}.log',True)
    keep(SCRATCH/'u68-carried-host.log','findings/previous-layout-fixtures.log',True)
    keep(SCRATCH/'u68-host.log','findings/new-models-before-fixture-reaim.log',True)
    keep(SCRATCH/'u68-header-regression-before-hitbox.log','findings/shared-search-button-before-hitbox.log',True)
    compressed(SCRATCH/'u68-regression-before-theme-pins.log','findings/previous-theme-bindings.log.gz')
    trial=SCRATCH/'u68-native-tcg';previous=load(trial/'session.json');assert previous['verdict']=='PASS'
    keep(trial/'session.json','findings/header-overlap/session.json');keep(trial/'image.json','findings/header-overlap/image.json')
    keep(trial/'terminal-retained-search.png','findings/header-overlap/terminal-retained-search.png')
    compressed(trial/'serial.raw.log','findings/header-overlap/serial.raw.log.gz')
    keep(SCRATCH/'u68-native-tcg.log','findings/header-overlap/runner.log',True)
    cancelled=SCRATCH/'u68-verified-tcg'
    keep(SCRATCH/'u68-replay-cancellation.json','findings/cancelled-hitbox-replay/cancellation.json')
    for name in ['image.json','session.json']:
        if (cancelled/name).exists():keep(cancelled/name,'findings/cancelled-hitbox-replay/'+name)
    if (cancelled/'serial.raw.log').exists():compressed(cancelled/'serial.raw.log','findings/cancelled-hitbox-replay/serial.raw.log.gz')
    keep(SCRATCH/'u68-verified-tcg.log','findings/cancelled-hitbox-replay/runner.log',True)
    preformat=SCRATCH/'u68-final-tcg';prior=load(preformat/'session.json');prior_image=load(preformat/'image.json')
    assert prior['verdict']=='PASS'
    changed=[name for name,digest in image['source_sha256'].items() if prior_image['source_sha256'].get(name)!=digest]
    assert changed==['console/src/pointer_capture.rs']
    assert prior_image['sha256']['stage/console.elf']==image['sha256']['stage/console.elf']
    assert not subprocess.check_output(['git','diff','--ignore-all-space',prior['head'],session['head'],'--',changed[0]],cwd=ROOT)
    for name in ['session.json','image.json']:keep(preformat/name,'checks/pre-format-native/'+name)
    for row in prior['commands']:
        if 'toolkit_glyphs_verified' in row:keep(preformat/row['screenshot'],'checks/pre-format-native/'+row['screenshot'])
    compressed(preformat/'serial.raw.log','checks/pre-format-native/serial.raw.log.gz')
    keep(SCRATCH/'u68-final-tcg.log','checks/pre-format-native/runner.log',True)
    result={'lane':'U68','status':'PASS','implementations':4,'native':'QEMU TCG / Bochs only; no hardware/KVM claim','native_head':session['head'],'session_dirty':session['dirty'],
        'native_source_pins':len(image['source_sha256']),'screenshots':len(captures),'independently_reverified_text_masks':masks,'strong_caret_masks':carets,
        'console':{'load_pages':image['console_load_pages'],'demand':image['console_demand'],'reservation':60},'host':hosts,
        'selected_source_regression':{'passed':690,'failed':0,'inherited_exclusions':43,'comparison':'same compiled binary against current and pre-U68 sources; not independently compiled baseline'},
        'observer_tests':29,'abi_transitions':105,'file_checksum':flow['file_checksum'],'disk_delta':'only existing startup sector; properties read complete source without file mutation',
        'open_finding':'U66 fast mixed-key burst loss remains unlocalized; this observer paces four logical UI characters',
        'stack_scope':'Actual function prologues, not a whole-call-chain stack proof','collector_sha256':sha(Path(__file__)),'artifacts':artifacts}
    (DEST/'validation.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps({k:v for k,v in result.items() if k!='artifacts'},indent=2));print('artifacts',len(artifacts))
if __name__=='__main__':main()
