import hashlib, importlib.util, json, os, re, shutil, signal, subprocess, time
from pathlib import Path

BASE=Path('/workspace/scratch/sec01-irq11-implementation')
RUN=BASE/'campaign-dual';OUT=BASE/'native-dual';OUT.mkdir()
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
spec=importlib.util.spec_from_file_location('build_inputs','/workspace/veridian-os/tools/baseline_build.py')
build=importlib.util.module_from_spec(spec);spec.loader.exec_module(build)
parent=json.loads((RUN/'receipt.json').read_text());assert parent['verdict']=='PASS'
snapshots=build.verify_builds(RUN,parent,{s['name']:s['build_provenance']['spec'] for s in parent['steps'] if 'build_provenance' in s})
esp=OUT/'esp';(esp/'EFI/BOOT').mkdir(parents=True);(esp/'EFI/veridian').mkdir(parents=True)
shutil.copyfile(snapshots['build-bootloader'],esp/'EFI/BOOT/BOOTX64.EFI')
sysroot=Path(subprocess.check_output(['rustc','--print','sysroot'],text=True,cwd=BASE/'tree').strip())
objcopy=next(sysroot.glob('lib/rustlib/*/bin/llvm-objcopy'))
transform=[str(objcopy),'-O','binary',str(snapshots['build-probe']),str(esp/'EFI/veridian/kernel.bin')]
subprocess.run(transform,check=True)
qemu=Path('/workspace/scratch/u41-qemu/usr/bin/qemu-system-x86_64')
code=Path('/workspace/scratch/u41-qemu/usr/share/OVMF/OVMF_CODE_4M.fd');variables=code.with_name('OVMF_VARS_4M.fd')
data=dict(head=parent['head'],build_receipt_sha256=sha(RUN/'receipt.json'),
    image_sha256={str(p.relative_to(esp)):sha(p) for p in esp.rglob('*') if p.is_file()},
    image_bindings=dict(uefi_sha256=sha(snapshots['build-bootloader']),kernel_elf_sha256=sha(snapshots['build-probe']),objcopy=transform),
    firmware_sha256={str(p):sha(p) for p in [code,variables]},
    qemu_version=subprocess.check_output([str(qemu),'--version'],text=True).splitlines()[0],qemu_sha256=sha(qemu),
    cycles=[],verdict='RUNNING',scope='TCG BSP only; actual IOAPIC mask readback, boot registry fixture and RTE restoration. No interrupt injection, Ring 3 BIND/ACK, full userland boot or SMP execution.')
markers=['[IRQ11] unbound line masked: real RTE confirmed','[IRQ11] rebound line remains unmasked: real RTE confirmed','[IRQ11] PASS RTE restored; BSP readback only']
def save():(OUT/'receipt.json').write_text(json.dumps(data,indent=2)+'\n')
def valid(text):
    if re.search(r'PANIC|panicked at|\[#PF|\[USERFAULT\]',text):return False
    lines=text.splitlines()
    return all(lines.count(m)==1 for m in markers) and [lines.index(m) for m in markers]==sorted(lines.index(m) for m in markers)
save()
try:
    for cycle in range(1,4):
        run=OUT/('tcg-'+str(cycle));run.mkdir();shutil.copyfile(variables,run/'vars.fd');serial=run/'serial.log'
        argv=[str(qemu),'-L','/workspace/scratch/u41-qemu/roms','-accel','tcg','-cpu','qemu64,+nx','-smp','1','-machine','q35','-m','256','-display','none','-net','none','-no-reboot','-no-shutdown','-drive','if=pflash,format=raw,readonly=on,file='+str(code),'-drive','if=pflash,format=raw,file='+str(run/'vars.fd'),'-drive','if=virtio,format=raw,readonly=on,file=fat:ro:'+str(esp),'-serial','file:'+str(serial)]
        result=dict(cycle=cycle,argv=argv,verdict='FAIL',smp=1,backend='TCG')
        with (run/'qemu.log').open('wb') as log:
            p=subprocess.Popen(argv,stdout=log,stderr=log,start_new_session=True);start=time.monotonic();reached=None
            try:
                while time.monotonic()-start<90:
                    text=serial.read_text(errors='replace') if serial.exists() else ''
                    if p.poll() is not None or re.search(r'PANIC|panicked at|\[#PF|\[USERFAULT\]',text):break
                    if valid(text):
                        reached=reached or time.monotonic()
                        if time.monotonic()-reached>=2:result['verdict']='PASS';break
                    else:reached=None
                    time.sleep(.1)
            finally:
                if p.poll() is None:
                    p.terminate()
                    try:p.wait(timeout=5)
                    except subprocess.TimeoutExpired:os.killpg(p.pid,signal.SIGKILL);p.wait()
                if result['verdict']=='PASS' and not valid(serial.read_text(errors='replace')):result['verdict']='FAIL'
                result.update(exit=p.returncode,seconds=time.monotonic()-start,serial_sha256=sha(serial) if serial.exists() else None,qemu_log_sha256=sha(run/'qemu.log'))
                data['cycles'].append(result);save()
        if result['verdict']!='PASS':raise RuntimeError('native case failed; original logs retained')
        print('PASS IOAPIC readback cycle',cycle,flush=True)
    assert all(sha(esp/p)==digest for p,digest in data['image_sha256'].items())
    data['verdict']='PASS';save()
except Exception as error:
    data.update(verdict='FAIL',error=str(error));save();raise
