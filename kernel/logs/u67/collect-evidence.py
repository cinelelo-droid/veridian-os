"""Verify native sources, all original pixel masks, complete copies and final gates."""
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
ROOT = Path(__file__).resolve().parents[3]
DEST = Path(__file__).resolve().parent
SCRATCH = Path('/workspace/scratch')
spec = importlib.util.spec_from_file_location('retain', DEST/'retain-evidence.py')
retain = importlib.util.module_from_spec(spec); spec.loader.exec_module(retain)
sys.path.insert(0, str(ROOT/'tools'))
pixel = importlib.import_module('run-u57-tcg')
load = lambda p: json.loads(Path(p).read_text())
sha = lambda p: hashlib.sha256(Path(p).read_bytes()).hexdigest()
artifacts = []
def keep(source, target, normalize=False): artifacts.append(retain.retain(source, target, normalize))
def compressed(source, target):
    raw = Path(source).read_bytes(); path = DEST/target; path.parent.mkdir(parents=True, exist_ok=True)
    saved = gzip.compress(raw, mtime=0); path.write_bytes(saved); assert gzip.decompress(saved) == raw
    artifacts.append({'raw_path':str(source), 'saved_path':str(path.relative_to(ROOT)),
        'normalization':'lossless gzip mtime=0', 'raw':retain.stats(raw), 'saved':retain.stats(saved)})
def pins(path):
    values = load(path)
    for name, digest in values.items(): assert sha(ROOT/name) == digest, name
    return len(values)
def main():
    native = SCRATCH/'u67-verified-tcg'; session = load(native/'session.json'); image = load(native/'image.json')
    assert session['verdict'] == 'PASS', session.get('error')
    assert image['lane'] == 'U67' and image['console_demand'] <= 60
    committed = {}
    for name, digest in image['source_sha256'].items():
        assert sha(ROOT/name) == digest, name
        content = subprocess.check_output(['git','show', session['head']+':'+name], cwd=ROOT)
        assert hashlib.sha256(content).hexdigest() == digest, name
        committed[name] = digest
    (SCRATCH/'u67-native-source-cleanliness.json').write_text(json.dumps({'head':session['head'],
        'session_dirty_preserved':session['dirty'], 'all_native_inputs_match_committed_head':True,
        'all_native_inputs_match_delivery_sources':True, 'source_sha256':committed}, indent=2)+'\n')
    keep(SCRATCH/'u67-native-source-cleanliness.json', 'native-source-cleanliness.json')
    for name, digest in image['sha256'].items():
        if name != 'd1.img': assert sha(native/name) == digest, name
    builder = importlib.import_module('build_d1_disk')
    before = builder.build_image(extras=[('runtime.elf',(native/'stage/user-bye.elf').read_bytes()),('binary.bin',(native/'binary.bin').read_bytes())])
    after = (native/'d1.img').read_bytes(); assert hashlib.sha256(before).hexdigest() == image['sha256']['d1.img']
    offset = int.from_bytes(before[16+3*80+64:16+3*80+72], 'little')*512
    pattern = bytearray(range(256))*2; pattern[:22] = b'VERIDIAN-P27-SVC-WRITE'
    assert after[:offset] == before[:offset] and after[offset+512:] == before[offset+512:] and after[offset:offset+512] == pattern
    records = session['commands']; flow = next(r for r in records if r.get('native_productivity_complete'))
    assert flow['implementations'] == 3 and flow['copied_bytes'] == 2051
    assert flow['copy_reference'] == {'algorithm':'POSIX cksum','crc':image['binary_posix_crc'],'bytes':2051}
    crc = next(r for r in records if r.get('command') == 'run cksum tmp:u67-copy.bin')
    assert crc['completed'] and re.search(rf"\b{image['binary_posix_crc']} 2051 tmp:u67-copy\.bin\b", crc['response'])
    child = re.search(r'spawned cksum pid=(\d+) state=live\b', crc['response']); assert child
    result = crc['response'] + ''.join(r.get('response','') for r in records if r.get('command') == f'wait -t 60s {child[1]}')
    assert re.search(rf'wait pid={child[1]} exited code=0\b', result)
    raw = (native/'serial.raw.log').read_bytes().replace(b'\r', b'')
    for marker in [b'replace=1 replaced=3',b'[TERMINAL] history=12 offset=12',b'[TERMINAL] history=12 offset=0',
        b'[DOCUMENT] operation=copy name=u67-copy.bin status=ready', b'[DOCUMENT] operation=copy name=u67-copy.bin status=exists']:
        assert marker in raw, marker
    screenshots = [r for r in records if 'productivity_glyphs_verified' in r]; assert len(screenshots) == 4
    masks = 0
    for row in screenshots:
        path = native/row['screenshot']; assert sha(path) == row['sha256']; frame = Image.open(path).convert('RGB')
        assert frame.size == (800,600) and row['actual_pointer_pixels_verified']
        x0,y0 = row['pointer_position']; palette = pixel.u56.LIGHT
        assert all(frame.getpixel((x0+x,y0+y)) == (palette['paper'] if pixel.u56.FACE[y] & (1<<x) else palette['ink'])
            for y in range(min(20,600-y0)) for x in range(min(14,800-x0)) if pixel.u56.OUTLINE[y] & (1<<x))
        for label in row['actual_browser_glyphs_verified']:
            pixel.verify_text(frame,'ui-sans',label['x'],label['y'],label['text'],tuple(label['ink']),tuple(label['background'])); masks += 1
        for label in row['productivity_glyphs_verified']:
            pixel.verify_text(frame,label['font'],label['x'],label['y'],label['text'],tuple(label['ink']),tuple(label['background'])); masks += 1
        keep(path, 'tcg/'+path.name)
    for path in native.glob('*.attempt-*.png'): keep(path,'tcg/'+path.name)
    for name in ['session.json','image.json','binary.bin','qemu.stderr.log']: keep(native/name,'tcg/'+name)
    compressed(native/'serial.raw.log','tcg/serial.raw.log.gz'); keep(SCRATCH/'u67-verified-tcg.log','tcg/runner.log',True)
    hosts = {}
    for label,folder,log,count in [('desktop','u67-host-final','u67-host-final.log',183),('sdk','u67-sdk','u67-sdk.log',178),('process','u67-process','u67-process.log',71),('launch','u67-launch','u67-launch.log',113)]:
        assert f'{count} passed; 0 failed;' in (SCRATCH/log).read_text(), label
        manifest = SCRATCH/folder/'source-sha256.json'; hosts[label] = {'passed':count,'source_pins':pins(manifest)}
        keep(manifest,f'host/{label}-sources.json'); keep(SCRATCH/log,f'host/{label}.log',True)
    comparison = load(SCRATCH/'u67-source-comparison.json'); assert len(comparison['cases']) == 43 and comparison['same_compiled_binary']
    assert comparison['binary_sha256_before'] == comparison['binary_sha256_after'] == sha(comparison['binary'])
    assert all(r['current']=='FAIL' and r['baseline']=='FAIL' for r in comparison['cases'])
    assert '686 passed; 0 failed;' in (SCRATCH/'u67-regression-at-head.log').read_text()
    for name in ['source-comparison.json','regression-command.json','regression-at-head-command.json','base-export.json','protected-checks.json','native-stack-frames.json','cache-reclaim.json','toolchain.json']:
        keep(SCRATCH/('u67-'+name),name)
    for name in ['regression-at-head','inherited-current','inherited-baseline','fonts','manifest','observer-tests','abi','format','parked']:
        keep(SCRATCH/('u67-'+name+'.log'),'checks/'+name+'.log',True)
    assert not (SCRATCH/'u67-format.log').read_bytes()
    assert (SCRATCH/'u67-parked.log').read_text().count(': OK') == 6
    assert 'Ran 29 tests' in (SCRATCH/'u67-observer-tests.log').read_text() and '\nOK\n' in (SCRATCH/'u67-observer-tests.log').read_text()
    assert 'all 105 manifest-touching transition(s)' in (SCRATCH/'u67-abi.log').read_text()
    builds = load(SCRATCH/'u67-prepush-checks/build-results-final.json'); assert len(builds)==2 and all(r['exit']==0 for r in builds)
    keep(SCRATCH/'u67-prepush-checks/build-results-final.json','checks/build-results.json')
    for n in [1,2]: keep(SCRATCH/f'u67-prepush-checks/cargo-{n}-final.log',f'checks/cargo-{n}.log',True)
    # Retain pre-boot stack discovery separately; no failed native verdict is rewritten.
    keep(SCRATCH/'u67-before-resident-init-image.json','findings/preboot-stack/image.json')
    compressed(SCRATCH/'u67-before-resident-init.asm','findings/preboot-stack/console.asm.gz')
    for source,target in [('u67-host-fixture-compile.log','fixture-compile.log'),('u67-host-directory-fixture.log','fixture-selection.log'),('u67-regression-before-guard-pin.log','guard-witness.log')]:
        keep(SCRATCH/source,'findings/'+target,True)
    trial = SCRATCH/'u67-native-tcg'; previous = load(trial/'session.json'); old_image = load(trial/'image.json')
    assert previous['verdict'] == 'BOUND' and 'expect_prompt' in previous['error']
    assert old_image['sha256']['stage/console.elf'] == image['sha256']['stage/console.elf']
    keep(trial/'session.json','findings/observer-method/session.json'); keep(trial/'image.json','findings/observer-method/image.json')
    for path in trial.glob('*.png'): keep(path,'findings/observer-method/'+path.name)
    compressed(trial/'serial.raw.log','findings/observer-method/serial.raw.log.gz')
    keep(SCRATCH/'u67-native-tcg.log','findings/observer-method/runner.log',True)
    result = {'lane':'U67','status':'PASS','native':'QEMU TCG / Bochs; no hardware or KVM claim',
        'native_head':session['head'],'session_dirty':session['dirty'],'native_source_pins':len(committed),
        'implementations':3,'screenshots':len(screenshots),'independently_reverified_text_masks':masks,
        'console':{'load_pages':image['console_load_pages'],'demand':image['console_demand'],'reservation':60},
        'host':hosts,'selected_source_regression':{'passed':686,'failed':0,'inherited_exclusions':43,'comparison':'same compiled binary against current and pre-U67 source; not independently compiled baseline'},
        'observer_tests':29,'abi_transitions':105,'disk_delta':'only existing startup sector; copy destination is session RAM',
        'open_finding':'U66 fast mixed-key burst loss remains unlocalized; this driver uses explicit four-character pacing',
        'stack_scope':'Actual function prologues, not a whole-call-chain stack proof',
        'collector_sha256':sha(Path(__file__)),'artifacts':artifacts}
    (DEST/'validation.json').write_text(json.dumps(result,indent=2)+'\n')
    print(json.dumps({k:v for k,v in result.items() if k!='artifacts'},indent=2)); print('artifacts',len(artifacts))
if __name__ == '__main__': main()
