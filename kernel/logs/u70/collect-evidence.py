"""Recheck U70 production inputs, retained gates and original QEMU pixels."""
import gzip
import hashlib
import importlib
import importlib.util
import json
import struct
import subprocess
import sys
from pathlib import Path
from PIL import Image
ROOT = Path(__file__).resolve().parents[3]
DEST = Path(__file__).resolve().parent
SCRATCH = Path('/workspace/scratch')
spec = importlib.util.spec_from_file_location('retain', DEST / 'retain-evidence.py')
retain = importlib.util.module_from_spec(spec)
spec.loader.exec_module(retain)
sys.path.insert(0, str(ROOT / 'tools'))
pixel = importlib.import_module('run-u57-tcg')
load = lambda p: json.loads(Path(p).read_text())
sha = lambda p: hashlib.sha256(Path(p).read_bytes()).hexdigest()
artifacts = []
def keep(source, target, normalized=False):
    artifacts.append(retain.retain(source, target, normalized))
def compressed(source, target):
    raw = Path(source).read_bytes()
    saved = gzip.compress(raw, mtime=0)
    path = DEST / target
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(saved)
    artifacts.append({'source': str(source), 'saved_path': str(path.relative_to(ROOT)),
                      'raw': retain.stats(raw), 'saved': retain.stats(saved), 'gzip_mtime': 0})
def pins(path):
    data = load(path)
    for name, digest in data.items():
        assert sha(ROOT / name) == digest, name
    return len(data)
def main():
    run = SCRATCH / 'u70-final-tcg'
    session, image = load(run / 'session.json'), load(run / 'image.json')
    assert load(SCRATCH / 'u70-final-command.json').get('exit') == 0
    assert session['verdict'] == 'PASS' and not session['dirty']
    assert image['lane'] == 'U70' and image['console_demand'] == 60
    for path, digest in image['source_sha256'].items():
        assert sha(ROOT / path) == digest, path
        raw = subprocess.check_output(['git', 'show', session['head'] + ':' + path], cwd=ROOT)
        assert hashlib.sha256(raw).hexdigest() == digest, path
    for path, digest in image['sha256'].items():
        if path != 'd1.img':
            assert sha(run / path) == digest, path
    builder = importlib.import_module('build_d1_disk')
    before = builder.build_image(extras=[('runtime.elf', (run / 'stage/user-bye.elf').read_bytes()), ('binary.bin', (run / 'binary.bin').read_bytes())])
    after = (run / 'd1.img').read_bytes()
    assert hashlib.sha256(before).hexdigest() == image['sha256']['d1.img']
    offset = int.from_bytes(before[16 + 3 * 80 + 64:16 + 3 * 80 + 72], 'little') * 512
    pattern = bytearray(range(256)) * 2
    pattern[:22] = b'VERIDIAN-P27-SVC-WRITE'
    assert after[:offset] == before[:offset] and after[offset + 512:] == before[offset + 512:]
    assert after[offset:offset + 512] == pattern
    rows = session['commands']
    assert next(r for r in rows if r.get('native_workflows_complete'))['implementations'] == 5
    input_row = next(r for r in rows if 'input_text' in r)
    assert len(input_row['input_text']) == 8 and input_row['contents_verified_by_native_pixels']
    assert all(b['logical_characters'] <= 2 and b['set2_queue_bytes_upper_bound'] <= 12 for b in input_row['batches'])
    captures = [r for r in rows if 'toolkit_glyphs_verified' in r]
    assert len(captures) == 9
    masks = 0
    for row in captures:
        path = run / row['screenshot']
        assert sha(path) == row['sha256']
        frame = Image.open(path).convert('RGB')
        assert frame.size == (800, 600)
        p, (x0, y0) = row['palette'], row['pointer_position']
        assert row['actual_pointer_pixels_verified']
        assert all(frame.getpixel((x0 + x, y0 + y)) == tuple(p['paper'] if pixel.u56.FACE[y] & (1 << x) else p['ink'])
                   for y in range(min(20, 600 - y0)) for x in range(min(14, 800 - x0)) if pixel.u56.OUTLINE[y] & (1 << x))
        for label in row['actual_browser_glyphs_verified']:
            pixel.verify_text(frame, 'ui-sans', label['x'], label['y'], label['text'], tuple(label['ink']), tuple(label['background']))
            masks += 1
        for label in row['toolkit_glyphs_verified']:
            pixel.verify_text(frame, label['font'], label['x'], label['y'], label['text'], tuple(label['ink']), tuple(label['background']))
            masks += 1
        keep(path, 'tcg/' + path.name)
    for path in run.glob('*.attempt-*.png'):
        keep(path, 'tcg/' + path.name)
    for name in ['session.json', 'image.json', 'qemu.stderr.log']:
        keep(run / name, 'tcg/' + name)
    compressed(run / 'serial.raw.log', 'tcg/serial.raw.log.gz')
    keep(SCRATCH / 'u70-final-tcg.log', 'tcg/runner.log', True)
    keep(SCRATCH / 'u70-final-command.json', 'tcg/command.json')
    # Derive actual LOAD-page demand from the delivered console ELF.
    raw = (run / 'stage/console.elf').read_bytes()
    phoff = struct.unpack_from('<Q', raw, 32)[0]
    size, count = struct.unpack_from('<HH', raw, 54)
    pages = 0
    for i in range(count):
        kind, flags, off, addr, physical, filesz, memsz, align = struct.unpack_from('<IIQQQQQQ', raw, phoff + i * size)
        if kind == 1:
            pages += (addr % 4096 + memsz + 4095) // 4096
    assert pages == 55
    capacity = load(SCRATCH / 'u70-console-capacity.json')
    assert capacity['sha256'] == sha(run / 'stage/console.elf') and capacity['total'] == 60
    keep(SCRATCH / 'u70-console-capacity.json', 'capacity.json')
    hosts = {}
    for label, folder, log, count in [('desktop', 'u70-host', 'u70-host-layout-final.log', 257),
                                     ('sdk', 'u70-sdk', 'u70-sdk.log', 178),
                                     ('process', 'u70-process', 'u70-process.log', 71),
                                     ('launch', 'u70-launch', 'u70-launch.log', 113)]:
        assert f'{count} passed; 0 failed;' in (SCRATCH / log).read_text(), label
        manifest = SCRATCH / folder / 'source-sha256.json'
        hosts[label] = {'passed': count, 'source_pins': pins(manifest)}
        keep(manifest, f'host/{label}-sources.json')
        keep(SCRATCH / log, f'host/{label}.log', True)
    keep(SCRATCH / 'u70-host-layout-command.json', 'host/desktop-command.json')
    assert '696 passed; 0 failed;' in (SCRATCH / 'u70-carried-source.log').read_text()
    checks = load(SCRATCH / 'u70-checks.json')
    assert len(checks) == 6 and all(r['exit'] == 0 for r in checks)
    keep(SCRATCH / 'u70-checks.json', 'checks/commands.json')
    for item in checks:
        keep(SCRATCH / ('u70-' + item['name'] + '.log'), 'checks/' + item['name'] + '.log', True)
    keep(SCRATCH / 'u70-carried-source-provenance.json', 'checks/carried-source-provenance.json')
    keep(SCRATCH / 'u70-source-compile-command.json', 'checks/source-compile-command.json')
    compressed(SCRATCH / 'u70-source-compile.log', 'checks/source-compile.log.gz')
    keep(SCRATCH / 'u70-original-source-provenance.json', 'findings/original-source-provenance.json')
    compressed(SCRATCH / 'u70-prepush-before-successor-admission.log', 'findings/unadmitted-successor.log.gz')
    assert 'all 105 manifest-touching transition(s)' in (SCRATCH / 'u70-abi.log').read_text()
    assert 'all 27 expected members declared' in (SCRATCH / 'u70-manifest.log').read_text()
    assert (SCRATCH / 'u70-parked.log').read_text().count(': OK') == 6
    assert 'Ran 29 tests' in (SCRATCH / 'u70-observer-tests.log').read_text()
    assert 'CHECK PASS' in (SCRATCH / 'u70-fonts.log').read_text()
    keep(SCRATCH / 'u70-observer-tests.log', 'checks/observers.log', True)
    keep(SCRATCH / 'u70-fonts.log', 'checks/fonts.log', True)
    keep(SCRATCH / 'u70-protected.json', 'checks/protected.json')
    keep(SCRATCH / 'u70-format.log', 'checks/format.log')
    assert not (SCRATCH / 'u70-format.log').read_bytes()
    keep(SCRATCH / 'u70-cache-recovery.json', 'findings/cache-recovery.json')
    compressed(SCRATCH / 'u70-retain-before-path-fix.log', 'findings/collector-screenshot-key.log.gz')
    # Keep the full earlier replay and its visible header defects, rather than
    # implying that text/pointer masks alone establish an unobstructed layout.
    previous = SCRATCH / 'u70-release-tcg'
    previous_session = load(previous / 'session.json')
    previous_image = load(previous / 'image.json')
    assert previous_session['verdict'] == 'PASS' and not previous_session['dirty']
    for name, digest in previous_image['source_sha256'].items():
        raw = subprocess.check_output(['git', 'show', previous_session['head'] + ':' + name], cwd=ROOT)
        assert hashlib.sha256(raw).hexdigest() == digest, name
    historical = subprocess.check_output(['git', 'show', previous_session['head'] + ':console/src/file_preview.rs'], cwd=ROOT)
    shimmed = (SCRATCH / 'u70-header-regression/file_preview.rs').read_bytes()
    restored = b''.join(line for line in shimmed.splitlines(keepends=True)
                        if not line.startswith((b'pub const NAME:', b'pub const BINARY_LABEL:')))
    assert restored == historical
    historical = subprocess.check_output(['git', 'show', previous_session['head'] + ':console/src/file_history.rs'], cwd=ROOT)
    assert (SCRATCH / 'u70-header-regression/file_history.rs').read_bytes() == historical
    changed = [name for name, digest in previous_image['sha256'].items()
               if name.startswith('stage/') and name.endswith('.elf') and image['sha256'][name] != digest]
    assert changed == ['stage/console.elf'], changed
    for name in ['session.json', 'image.json']:
        keep(previous / name, 'findings/header-layout/' + name)
    for path in previous.glob('*.png'):
        keep(path, 'findings/header-layout/' + path.name)
    compressed(previous / 'serial.raw.log', 'findings/header-layout/serial.raw.log.gz')
    keep(SCRATCH / 'u70-release-tcg.log', 'findings/header-layout/runner.log', True)
    keep(SCRATCH / 'u70-header-regression.json', 'findings/header-regression.json')
    regression = SCRATCH / 'u70-header-regression'
    assert '0 passed; 2 failed;' in (regression / 'tests.log').read_text()
    keep(regression / 'tests.log', 'findings/header-regression.log', True)
    for name in ['graphics.rs', 'file_preview.rs', 'file_history.rs']:
        compressed(regression / name, 'findings/header-regression/' + name + '.gz')
    # Never relabel the impossible all-at-once injection as a successful input test.
    failed = SCRATCH / 'u70-native-tcg'
    old = load(failed / 'session.json')
    assert old['verdict'] == 'BOUND' and 'bytes=39' in old['error']
    for name in ['session.json', 'image.json']:
        keep(failed / name, 'findings/oversized-qmp/' + name)
    compressed(failed / 'serial.raw.log', 'findings/oversized-qmp/serial.raw.log.gz')
    keep(SCRATCH / 'u70-native-tcg.log', 'findings/oversized-qmp/runner.log', True)
    # The subsequent launch failed before QEMU because cargo was absent from PATH.
    keep(SCRATCH / 'u70-verified-command.json', 'findings/toolchain-path/command.json')
    keep(SCRATCH / 'u70-verified-tcg.log', 'findings/toolchain-path/runner.log', True)
    compressed(SCRATCH / 'u70-qemu-10.0.13-ps2.c', 'findings/qemu-10.0.13-ps2.c.gz')
    for log in ['u70-host-initial.log', 'u70-host-carried.log', 'u70-host-workflows.log', 'u70-host-workflows-v2.log', 'u70-host-at-head.log', 'u70-host-layout.log']:
        compressed(SCRATCH / log, 'findings/' + log + '.gz')
    keep(SCRATCH / 'u70-host-at-head-sources.json', 'findings/help-delete-regression-sources.json')
    result = {'status': 'PASS', 'implementations': 5, 'native_head': session['head'],
              'native_clean': not session['dirty'], 'native_inputs': len(image['source_sha256']),
              'hosts': hosts, 'carried_source_witnesses': 696, 'source_witness_binary': 'fresh U70 compilation; 696 selected, not the complete suite',
              'new_gui_tests': 26, 'original_captures': len(captures), 'text_masks_rechecked': masks,
              'pointer_masks_rechecked': len(captures), 'console_demand': 60, 'console_limit': 60,
              'physical_unpaced_input_finding': 'open; successful observer uses bounded acknowledged batches',
              'qemu_source_url': 'https://raw.githubusercontent.com/qemu/qemu/v10.0.13/hw/input/ps2.c',
              'collector_sha256': sha(__file__), 'artifacts': artifacts}
    (DEST / 'validation.json').write_text(json.dumps(result, indent=2) + '\n')
    print(json.dumps({k: v for k, v in result.items() if k != 'artifacts'}, indent=2))
if __name__ == '__main__':
    main()
