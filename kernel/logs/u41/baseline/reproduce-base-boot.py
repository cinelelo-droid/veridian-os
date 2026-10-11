from pathlib import Path
import hashlib, importlib, json, shutil, socket, subprocess, sys, tarfile, time
sys.path.insert(0,'/workspace/veridian-os/tools')
runner=importlib.import_module('run-u41-tcg')
head=Path('/workspace/scratch/u41-tcg2')
base=Path('/workspace/scratch/u41-base-tcg')
base.mkdir(exist_ok=True)
shutil.copytree(head/'esp',base/'esp',dirs_exist_ok=True)
shutil.copyfile(head/'d1.img',base/'d1.img')
shutil.copyfile('/workspace/scratch/u41-qemu/usr/share/OVMF/OVMF_VARS_4M.fd',base/'OVMF_VARS.fd')
release=Path('/workspace/scratch/u41-baseline-target/x86_64-unknown-none/release')
shutil.copyfile(release/'init',base/'esp/EFI/veridian/init.elf')
image=json.loads((head/'image.json').read_text())
with tarfile.open(base/'esp/EFI/veridian/initramfs.tar','w',format=tarfile.USTAR_FORMAT) as archive:
    for elf in image['tar_entries']:
        path=release/('shell' if elf=='shell.elf' else 'pm') if elf in ['shell.elf','pm.elf'] else head/'stage'/elf
        archive.add(path,arcname=elf,recursive=False)
report={'base':Path('/workspace/scratch/u41-base.txt').read_text().strip(),'backend':'TCG','smp':1,'replaced_from_base':['init','shell','pm'],'verdict':'BOUND','commands_delivered':0}
report['base_source_sha256']={p:hashlib.sha256((Path('/workspace/scratch/u41-base-source')/p).read_bytes()).hexdigest() for p in ['init/src/loader.rs','shell/src/main.rs','pm/src/spawn_pool.rs']}
report['elf_sha256']={p:hashlib.sha256((release/p).read_bytes()).hexdigest() for p in ['init','shell','pm']}
report['kernel_sha256']=hashlib.sha256((base/'esp/EFI/veridian/kernel.bin').read_bytes()).hexdigest()
report['same_kernel_bytes_as_head']=report['kernel_sha256']==image['sha256']['esp/EFI/veridian/kernel.bin']
report['bootloader_sha256']=hashlib.sha256((base/'esp/EFI/BOOT/BOOTX64.EFI').read_bytes()).hexdigest()
report['same_bootloader_bytes_as_head']=report['bootloader_sha256']==image['sha256']['esp/EFI/BOOT/BOOTX64.EFI']
command=[arg.replace(str(head),str(base)) for arg in json.loads((head/'session.json').read_text())['qemu_argv']]
report['qemu_argv']=command
with (base/'qemu.stderr.log').open('wb') as err,(base/'serial.raw.log').open('wb') as log:
    qemu=subprocess.Popen(command,stdout=err,stderr=err)
    sock=socket.socket(socket.AF_UNIX)
    try:
        until=time.monotonic()+10
        while True:
            try:sock.connect(str(base/'com1.sock'));break
            except (FileNotFoundError,ConnectionRefusedError):
                if qemu.poll() is not None or time.monotonic()>=until:raise RuntimeError('serial socket unavailable')
                time.sleep(.05)
        session=runner.Session(sock,qemu,log)
        session.expect(b'U3WIRE',0,60)
        sock.sendall(b'\n')
        session.expect(b'veridian> ',0,60)
        report['verdict']='BASE_BOOT_PASS'
    except Exception as e:
        report['error']=f'{type(e).__name__}: {e}'
        report['diagnostic']=runner.diagnose(base/'monitor.sock')
    finally:
        sock.close();qemu.terminate();qemu.wait(timeout=5)
        report['qemu_returncode']=qemu.returncode
(base/'session.json').write_text(json.dumps(report,indent=2)+'\n')
print(json.dumps({k:report[k] for k in ['base','verdict','same_kernel_bytes_as_head','same_bootloader_bytes_as_head']}))
