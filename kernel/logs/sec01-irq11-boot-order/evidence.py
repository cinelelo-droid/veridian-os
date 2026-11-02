#!/usr/bin/env python3
"""Retain/verify the scoped IRQ mask and BSP bootstrap campaigns.

The default verifies archived bytes and source/build bindings. It does not
compile, launch QEMU, or require live Cargo targets. --collect uses the
original execution workspace and is intended for evidence maintenance only.
"""
import argparse
import gzip
import hashlib
import importlib.util
import json
from pathlib import Path
import re
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[3]
OUT = Path(__file__).resolve().parent
SCRATCH = Path('/workspace/scratch/sec01-irq11-implementation')
MARKERS = [
    '[MM] BSP TLB registration complete after APIC mappings',
    '[IRQ11] unbound line masked: real RTE confirmed',
    '[IRQ11] rebound line remains unmasked: real RTE confirmed',
    '[IRQ11] PASS RTE restored; BSP readback only',
]


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT)


def verify(raw):
    receipts = {name: json.loads(raw[name + '/receipt.json']) for name in
                ['after', 'before', 'freeze-failure', 'compile-failure']}
    after, before = receipts['after'], receipts['before']
    assert after['verdict'] == before['verdict'] == 'PASS'
    for name, digest in after['source_sha256'].items():
        assert sha(git('show', after['head'] + ':' + name)) == digest, name
        assert sha((ROOT / name).read_bytes()) == digest, name
    differences = [name for name in before['source_sha256']
                   if before['source_sha256'][name] != after['source_sha256'].get(name)]
    assert differences == ['kernel/src/mm/mod.rs']
    assert set(after['source_sha256']) - set(before['source_sha256']) == {
        'kernel/tests/boot-order-host/Cargo.toml', 'kernel/tests/boot-order-host/Cargo.lock',
        'kernel/tests/boot-order-host/src/lib.rs'}
    assert sha(raw['checks/before-mm.rs']) == before['source_sha256']['kernel/src/mm/mod.rs']
    for label in ['freeze-failure', 'compile-failure']:
        assert receipts[label]['verdict'] == 'FAIL'
    assert b'NO amendment marker' in raw['freeze-failure/abi-freeze.log']
    assert b'module `abi` is private' in raw['compile-failure/build-probe.log']
    assert b'No space left on device' in raw['checks/baseline-host.log']
    assert b'1 failed' in raw['checks/boot-order-before.log']
    assert b'1 passed; 0 failed' in raw['after/boot-order-host.log']
    assert b'7 passed; 0 failed' in raw['after/focused-host.log']
    assert b'11 passed; 0 failed' in raw['checks/source-pins-after.log']
    assert b'5 failed' in raw['checks/source-pins-before.log']
    mutant = json.loads(raw['checks/mutant.json'])
    current = (ROOT / 'kernel/src/syscall/irq_mask.rs').read_bytes()
    assert mutant['source_sha256'] == sha(current) and mutant['exit'] != 0 and mutant['source_restored']
    assert mutant['mutant_sha256'] == sha(raw['checks/mutant-irq-mask.rs'])
    assert raw['checks/mutant-irq-mask.rs'] == current.replace(b'    mask(irq)?;',
        b'    drop(entries); // negative control: restore the consult/effect gap\n    mask(irq)?;')
    assert b'2 failed' in raw['checks/mutant.log']
    for name in ['effect_runs_with_registry_excluded', 'rebind_and_ack_cannot_overtake_the_old_mask']:
        assert (name + ' ... FAILED').encode() in raw['checks/mutant.log']
    observer = json.loads(raw['checks/source-pins.json'])
    path = 'kernel/tests/r01a-host/src/r_w25_intx_latemask_records.rs'
    assert observer['source_sha256'] == sha((ROOT / path).read_bytes())
    assert observer['source_sha256'] == sha(git('show', observer['head'] + ':' + path))
    wrapper = raw['checks/source-pins-runner.rs'].decode()
    lib = (ROOT / 'kernel/tests/r01a-host/src/lib.rs').read_text()
    a = lib.index('pub fn successor_admits(')
    b = lib.index('\n}\n', a) + 3
    assert wrapper.startswith(lib[a:b] + '\n#[path = "')
    assert wrapper.endswith('/kernel/tests/r01a-host/src/r_w25_intx_latemask_records.rs"]\nmod records;\n')
    with tempfile.TemporaryDirectory(prefix='irq11-delivery-') as temp:
        directory = Path(temp)
        for name, value in raw.items():
            target = directory / name
            assert target.resolve().is_relative_to(directory)
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(value)
        spec = importlib.util.spec_from_file_location('irq11_build_inputs', directory / 'build_inputs.py')
        build = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(build)
        for label, receipt in receipts.items():
            assert receipt['helper_sha256'] == sha(raw['build_inputs.py'])
            for step in receipt['steps']:
                assert sha(raw[label + '/' + step['log']]) == step['log_sha256']
            plan = {s['name']: s['build_provenance']['spec'] for s in receipt['steps'] if 'build_provenance' in s}
            if plan:
                build.verify_builds(directory / label, receipt, plan)
    positive = json.loads(raw['native-after/receipt.json'])
    negative = json.loads(raw['native-before/receipt.json'])
    assert positive['verdict'] == 'PASS' and len(positive['cycles']) == 3
    assert negative['verdict'] == 'FAIL' and len(negative['cycles']) == 1
    for label, native, parent in [('native-after', positive, after), ('native-before', negative, before)]:
        parent_label = 'after' if label == 'native-after' else 'before'
        assert native['head'] == parent['head']
        assert native['build_receipt_sha256'] == sha(raw[parent_label + '/receipt.json'])
        binding = native['image_bindings']
        assert binding['uefi_sha256'] == sha(raw[parent_label + '/binaries/bootloader.efi'])
        assert binding['kernel_elf_sha256'] == sha(raw[parent_label + '/binaries/probe.elf'])
        assert native['image_sha256']['EFI/BOOT/BOOTX64.EFI'] == binding['uefi_sha256']
        for name, digest in native['image_sha256'].items():
            assert sha(raw[label + '/esp/' + name]) == digest
        for cycle in native['cycles']:
            prefix = label + '/tcg-' + str(cycle['cycle']) + '/'
            serial = raw[prefix + 'serial.log']
            assert sha(serial) == cycle['serial_sha256']
            assert sha(raw[prefix + 'qemu.log']) == cycle['qemu_log_sha256']
            assert cycle['backend'] == 'TCG' and cycle['smp'] == 1
            text = serial.decode(errors='replace')
            if label == 'native-after':
                assert cycle['verdict'] == 'PASS'
                assert not re.search(r'PANIC|panicked at|\[#PF|\[USERFAULT\]', text)
                lines = text.splitlines()
                assert all(lines.count(marker) == 1 for marker in MARKERS)
                indices = [lines.index(marker) for marker in MARKERS]
                assert indices == sorted(indices)
            else:
                assert cycle['verdict'] == 'FAIL' and '[IRQ11]' not in text
                assert 'cr2=0xffff8000fee00020' in text and '[VMM] PML4 at' in text
    return dict(source_head=after['head'], observer_head=observer['head'],
        source_pins=len(after['source_sha256']), focused_host=7, boot_regression=1,
        source_pins_tests=11, positive_tcg=3, retained_native_failures=1,
        scope='Production mask helper, BSP LAPIC-registration order and real RTE readback. No full r01a suite, IRQ injection, Ring 3 BIND/ACK, SMP, hardware or integrated-release certification.')


def collect():
    blobs = {}
    def keep(source, name):
        blobs[name] = source.read_bytes()
    for name, folder in [('after', 'campaign-dual'), ('before', 'campaign-v3'),
                         ('freeze-failure', 'campaign'), ('compile-failure', 'campaign-final')]:
        source = SCRATCH / folder
        receipt = json.loads((source / 'receipt.json').read_text())
        for member in ['receipt.json', 'build-target.json']:
            keep(source / member, name + '/' + member)
        for step in receipt['steps']:
            keep(source / step['log'], name + '/' + step['log'])
            if 'build_provenance' in step:
                member = step['build_provenance']['snapshot']
                keep(source / member, name + '/' + member)
    for name, folder in [('native-after', 'native-dual'), ('native-before', 'native')]:
        source = SCRATCH / folder
        receipt = json.loads((source / 'receipt.json').read_text())
        keep(source / 'receipt.json', name + '/receipt.json')
        for member in receipt['image_sha256']:
            keep(source / 'esp' / member, name + '/esp/' + member)
        for cycle in receipt['cycles']:
            for member in ['serial.log', 'qemu.log']:
                relative = 'tcg-' + str(cycle['cycle']) + '/' + member
                keep(source / relative, name + '/' + relative)
    for member in ['baseline-host.log', 'mutant.json', 'mutant.log', 'mutant-irq-mask.rs',
                   'boot-order-before.log', 'source-pins-before.log', 'source-pins-after.log',
                   'source-pins-runner.rs', 'cache-reclamation.json']:
        keep(SCRATCH / member, 'checks/' + member)
    keep(SCRATCH / 'boot-order-before-mm.rs', 'checks/before-mm.rs')
    keep(Path('/workspace/veridian-os/tools/baseline_build.py'), 'build_inputs.py')
    for member in ['campaign-v3.py', 'campaign-dual.py', 'native.py', 'native-dual.py']:
        keep(SCRATCH / member, 'recipes/' + member)
    path = 'kernel/tests/r01a-host/src/r_w25_intx_latemask_records.rs'
    blobs['checks/source-pins.json'] = (json.dumps(dict(head=git('rev-parse', 'HEAD').decode().strip(),
        source_sha256=sha((ROOT / path).read_bytes())), indent=2) + '\n').encode()
    report = verify(blobs)
    artifacts = {}
    for name, value in sorted(blobs.items()):
        compressed = name.endswith(('.log', '.elf', '.efi', '.bin'))
        stored = gzip.compress(value, compresslevel=9, mtime=0) if compressed else value
        stored_name = name + ('.gz' if compressed else '')
        target = OUT / stored_name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(stored)
        artifacts[stored_name] = dict(logical=name, compressed=compressed,
            sha256=sha(stored), bytes=len(stored), source_sha256=sha(value), source_bytes=len(value))
    manifest = dict(report=report, verifier_sha256=sha(Path(__file__).read_bytes()), artifacts=artifacts)
    (OUT / 'manifest.json').write_text(json.dumps(manifest, indent=2) + '\n')
    print('Collected', len(artifacts), 'scoped evidence artifacts')


def delivery():
    assert not git('status', '--porcelain'), 'verify a clean delivery checkout'
    manifest = json.loads((OUT / 'manifest.json').read_text())
    assert manifest['verifier_sha256'] == sha(Path(__file__).read_bytes())
    raw = {}
    for name, pin in manifest['artifacts'].items():
        stored = (OUT / name).read_bytes()
        assert sha(stored) == pin['sha256'] and len(stored) == pin['bytes']
        value = gzip.decompress(stored) if pin['compressed'] else stored
        assert sha(value) == pin['source_sha256'] and len(value) == pin['source_bytes']
        raw[pin['logical']] = value
    assert verify(raw) == manifest['report']
    print('IRQ + boot-order delivery', git('rev-parse', 'HEAD').decode().strip(),
          'verified;', len(raw), 'artifacts; full-suite/SMP/integration remain pending')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--collect', action='store_true')
    args = parser.parse_args()
    collect() if args.collect else delivery()
