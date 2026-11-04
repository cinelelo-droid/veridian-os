#!/usr/bin/env python3
"""Verify the archived four-correction campaign; no compiler, QEMU or live cache.

Run at this delivery's clean checkout. --collect retains the original executor
outputs and is only for evidence maintenance, not validation or a new campaign.
"""
import argparse
from collections import Counter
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
SCRATCH = Path('/workspace/scratch/agents-four')
BASE = '3fbbfe4d3348b01b87402e298b22f7a97f9bb776'
MARKERS = ['[MM] BSP TLB registration complete after APIC mappings',
           '[IRQ11] unbound line masked: real RTE confirmed',
           '[IRQ11] rebound line remains unmasked: real RTE confirmed',
           '[IRQ11] PASS RTE restored; BSP readback only']
ROLLBACK = '[BOOT-REGRESSIONS] rollback PASS (real UEFI allocation)'

def sha(raw): return hashlib.sha256(raw).hexdigest()
def git(*args):
    return subprocess.check_output(['git','--no-replace-objects',*args],cwd=ROOT)

def checks(boot, dispatch):
    return dict(bootinfo_initialized='as *mut MaybeUninit<BootInfo>' in boot and 'BootInfo::initialize_in(storage)' in boot,
                bounded_files='file_load::load_bounded(' in boot and 'alloc::vec![0u8; file_size]' not in boot,
                failed_claim_rollback='deposit::claim_candidate(' in boot and 'boot::free_pages(' in boot,
                one_pending_event=dispatch.count('"PENDING_AFTER_SET"')==1)

def verify(raw):
    builds = {label:json.loads(raw[label+'/receipt.json']) for label in ['after','compile-failure']}
    after = builds['after']
    assert after['verdict']=='PASS' and builds['compile-failure']['verdict']=='FAIL'
    assert b'due to 19 previous errors' in raw['compile-failure/build-probe.log']
    for label, receipt in builds.items():
        for name, digest in receipt['source_sha256'].items():
            assert sha(git('show',receipt['head']+':'+name))==digest,(label,name)
            if label=='after': assert sha((ROOT/name).read_bytes())==digest,name
        assert receipt['helper_sha256']==sha(raw['build_inputs.py'])
        for step in receipt['steps']:
            assert sha(raw[label+'/'+step['log']])==step['log_sha256']
    assert b'23 passed; 0 failed' in raw['after/agents-four-host.log']
    assert b'7 passed; 0 failed' in raw['after/focused-host.log']
    assert b'1 passed; 0 failed' in raw['after/boot-order-host.log']
    assert b'22 passed; 1 failed' in raw['checks/host-first.log']
    fixture=(ROOT/'kernel/tests/agents-four-host/src/sec01_boot_info.rs').read_bytes()
    assert raw['checks/host-first-fixture.rs']==fixture.replace(b'stride: 32,',b'stride: 128,')
    assert b'3 failed' in raw['checks/mutant.log']
    mutation=json.loads(raw['checks/mutant.json'])
    current=(ROOT/'bootloader/src/deposit.rs').read_bytes()
    assert mutation['source_restored'] and mutation['exit']!=0 and mutation['source_sha256']==sha(current)
    assert mutation['mutant_sha256']==sha(raw['checks/mutant-deposit.rs'])
    assert raw['checks/mutant-deposit.rs']==current.replace(
        b'release(base + claimed as u64 * 4096)?;',b'let _ = (&mut release, claimed); // negative control: leak prefix')
    for name in ['refusal_at_every_position_rolls_back_only_our_prefix','freed_prefix_can_be_reclaimed_by_the_next_candidate','release_failure_propagates_before_retry_or_further_side_effects']:
        assert (name+' ... FAILED').encode() in raw['checks/mutant.log']
    before=checks(git('show',BASE+':bootloader/src/main.rs').decode(),git('show',BASE+':kernel/src/syscall/mod.rs').decode())
    live=checks((ROOT/'bootloader/src/main.rs').read_text(),(ROOT/'kernel/src/syscall/mod.rs').read_text())
    structural=json.loads(raw['checks/source-regressions.json'])
    assert structural['base']==BASE and structural['after_head']==after['head']
    assert structural['checks']==dict(before=before,after=live)
    assert not any(before.values()) and all(live.values())
    observer=json.loads(raw['checks/observer.json'])
    assert observer['head']==after['head']
    for name,digest in observer['source_sha256'].items(): assert sha((ROOT/name).read_bytes())==digest
    wrapper=raw['recipes/guestctl-runner.rs']
    assert observer['wrapper_sha256']==sha(wrapper)
    assert wrapper.decode().rsplit('#[path = ',1)[0].strip() in (ROOT/'kernel/tests/r01a-host/src/lib.rs').read_text()
    for name,digest in observer['logs'].items():
        assert sha(raw['checks/'+name])==digest
        assert b'1 passed; 0 failed' in raw['checks/'+name]
    with tempfile.TemporaryDirectory(prefix='agents-four-replay-') as temporary:
        directory=Path(temporary)
        for name,content in raw.items():
            if name.startswith(('after/','compile-failure/')) or name=='build_inputs.py':
                p=directory/name;p.parent.mkdir(parents=True,exist_ok=True);p.write_bytes(content)
        spec=importlib.util.spec_from_file_location('agents_four_build_inputs',directory/'build_inputs.py')
        helper=importlib.util.module_from_spec(spec);spec.loader.exec_module(helper)
        snapshots={}
        for label,receipt in builds.items():
            plan={s['name']:s['build_provenance']['spec'] for s in receipt['steps'] if 'build_provenance' in s}
            snapshots[label]=helper.verify_builds(directory/label,receipt,plan)
        assert set(snapshots['after'])=={'build-default','build-probe','build-logical','build-bootloader','build-bootloader-diagnostic'}
    native=json.loads(raw['native/receipt.json'])
    assert native['head']==after['head'] and native['build_receipt_sha256']==sha(raw['after/receipt.json'])
    assert native['verdict']=='PASS'
    counts=Counter(case['role'] for case in native['cases'])
    assert counts==dict(normal=3,rollback=3,**{'multi-sfs':1,'oversize-kernel':1,'oversize-initrd':1,'oversize-initramfs':1})
    binding=native['image_bindings']
    assert binding['kernel_elf_sha256']==sha(raw['after/binaries/probe.elf'])
    assert binding['flat_sha256']==sha(raw['native/kernel.bin'])
    for case in native['cases']:
        assert case['verdict']=='PASS' and case['backend']=='TCG' and case['smp']==1
        role=case['role'];prefix='native/'+role+'-'+str(case['cycle'])+'/'
        serial=raw[prefix+'serial.log'];text=serial.decode(errors='replace')
        assert sha(serial)==case['serial_sha256'] and sha(raw[prefix+'qemu.log'])==case['qemu_log_sha256']
        efi='bootloader-diagnostic' if role=='rollback' else 'bootloader'
        assert case['uefi_sha256']==sha(raw['after/binaries/'+efi+'.efi'])
        assert case['image_sha256']['esp/EFI/BOOT/BOOTX64.EFI']==case['uefi_sha256']
        for name,digest in case['image_sha256'].items(): assert sha(raw[prefix+name])==digest
        if role.startswith('oversize-'):
            assert 'TooLarge' in text and 'panicked at' in text and '[KERN]' not in text and '[IRQ11]' not in text
            filename,size={'oversize-kernel':('kernel.bin',32*1024*1024+1),'oversize-initrd':('init.elf',32*1024*1024+1),'oversize-initramfs':('initramfs.tar',64*1024*1024+1)}[role]
            payload=raw[prefix+'esp/EFI/veridian/'+filename]
            assert len(payload)==size and not any(payload)
        else:
            assert not re.search(r'PANIC|panicked at|\[#PF|\[USERFAULT\]',text)
            lines=text.splitlines();assert all(lines.count(m)==1 for m in MARKERS)
            positions=[lines.index(m) for m in MARKERS];assert positions==sorted(positions)
            assert '[KERN] BootInfo validated' in text and text.count(ROLLBACK)==(1 if role=='rollback' else 0)
        member=('secondary' if role=='multi-sfs' else 'esp')+'/EFI/veridian/kernel.bin'
        if role!='oversize-kernel': assert case['image_sha256'][member]==binding['flat_sha256']
        if role=='multi-sfs': assert 'esp/EFI/veridian/kernel.bin' not in case['image_sha256']
    return dict(source=after['head'],host_regressions=23,original_guestctl_checks=2,
                prior_irq_boot_checks=8,primary_builds=5,native_cases=dict(counts),
                scope='Four corrections, scoped host and TCG smp1 evidence. No full r01a suite, userspace IPC session, SMP, KVM, hardware or integration certification.')

def collect():
    raw={}
    def keep(source,name): raw[name]=source.read_bytes()
    for label,folder in [('after','campaign-v2'),('compile-failure','campaign')]:
        directory=SCRATCH/folder
        receipt=json.loads((directory/'receipt.json').read_text())
        for name in ['receipt.json','build-target.json']: keep(directory/name,label+'/'+name)
        for step in receipt['steps']:
            keep(directory/step['log'],label+'/'+step['log'])
            if 'build_provenance' in step:
                name=step['build_provenance']['snapshot'];keep(directory/name,label+'/'+name)
    keep(Path('/workspace/veridian-os/tools/baseline_build.py'),'build_inputs.py')
    native=SCRATCH/'native';keep(native/'receipt.json','native/receipt.json');keep(native/'kernel.bin','native/kernel.bin')
    receipt=json.loads((native/'receipt.json').read_text())
    for case in receipt['cases']:
        name=case['role']+'-'+str(case['cycle']);directory=native/name
        for member in ['serial.log','qemu.log',*case['image_sha256']]: keep(directory/member,'native/'+name+'/'+member)
    for name in ['host-first.log','host-after.log','source-regressions.json','mutant.json','mutant.log','mutant-deposit.rs','observer.json','guestctl-live.log','guestctl-recorded.log','freeze-bake.log','freeze-after.log','freeze-bake-v2.log','freeze-bake-v2-final.log','cache-reclamation.json']:
        keep(SCRATCH/name,'checks/'+name)
    keep(SCRATCH/'kernel-tests/sec01_boot_info.rs','checks/host-first-fixture.rs')
    for name in ['campaign.py','campaign-v2.py','native.py','guestctl-runner.rs']:
        keep(SCRATCH/name,'recipes/'+name)
    result=verify(raw)
    manifest=dict(schema=1,result=result,artifacts={})
    for name,content in sorted(raw.items()):
        archive='artifacts/'+name+'.gz';p=OUT/archive;p.parent.mkdir(parents=True,exist_ok=True)
        compressed=gzip.compress(content,mtime=0);p.write_bytes(compressed)
        manifest['artifacts'][name]=dict(archive=archive,size=len(content),sha256=sha(content),gzip_sha256=sha(compressed))
    (OUT/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
    print('Collected',len(raw),'evidence artifacts')

def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--collect',action='store_true');args=parser.parse_args()
    if args.collect: collect();return
    assert not git('status','--porcelain'), 'Use a clean delivery checkout'
    manifest=json.loads((OUT/'manifest.json').read_text());assert manifest['schema']==1
    raw={}
    for name,record in manifest['artifacts'].items():
        p=(OUT/record['archive']).resolve();assert p.is_relative_to(OUT.resolve())
        compressed=p.read_bytes();assert sha(compressed)==record['gzip_sha256'],name
        content=gzip.decompress(compressed);assert len(content)==record['size'] and sha(content)==record['sha256'],name
        raw[name]=content
    result=verify(raw);assert result==manifest['result']
    print('Four-correction delivery verified:',json.dumps(result))

if __name__=='__main__': main()
