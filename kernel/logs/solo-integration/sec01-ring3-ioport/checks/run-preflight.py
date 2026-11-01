import json,os,shutil,signal,subprocess,time
from pathlib import Path
r=Path('/workspace/scratch/sec01-ring3-ioport');out=r/'preflight-native';out.mkdir()
parent=Path('/workspace/scratch/val01-build-provenance/campaign');data=json.loads((parent/'receipt.json').read_text())
shutil.copytree(parent/'esp',out/'esp')
target=Path((r/'preflight-target.txt').read_text().strip())
shutil.copyfile(target/'x86_64-unknown-none/release/init',out/'esp/EFI/veridian/init.elf')
sysroot=subprocess.check_output(['rustc','--print','sysroot'],text=True).strip();objcopy=next(Path(sysroot).glob('lib/rustlib/*/bin/llvm-objcopy'))
subprocess.run([str(objcopy),'-O','binary',str(parent/'elf/default.elf'),str(out/'esp/EFI/veridian/kernel.bin')],check=True)
vars_source=next(Path(n) for n in data['firmware_sha256'] if 'VARS' in n);shutil.copyfile(vars_source,out/'vars.fd')
log=out/'serial.log'
argv=[v.replace(str(parent/'esp'),str(out/'esp')).replace(str(parent/'tcg-1/vars.fd'),str(out/'vars.fd')).replace(str(parent/'tcg-1/serial.log'),str(log)) for v in data['native'][0]['argv']]
with (out/'qemu.log').open('wb') as f:
 p=subprocess.Popen(argv,stdout=f,stderr=f,start_new_session=True);start=time.monotonic();verdict='FAIL'
 try:
  while time.monotonic()-start<60:
   text=log.read_text(errors='replace') if log.exists() else ''
   if '[IO3] PASS local Ring 3 revoke, fault and recovery' in text: verdict='PASS';break
   if '[IO3] FAIL' in text or 'KERNEL PANIC' in text or p.poll() is not None:break
   time.sleep(.1)
 finally:
  if p.poll() is None:
   p.terminate()
   try:p.wait(timeout=5)
   except subprocess.TimeoutExpired:os.killpg(p.pid,signal.SIGKILL);p.wait()
text=log.read_text(errors='replace') if log.exists() else ''
(out/'receipt.json').write_text(json.dumps(dict(verdict=verdict,argv=argv,exit=p.returncode,scope='Development preflight; previously verified default kernel plus uncommitted probe init.'),indent=2)+'\n')
print(text[-3800:]);print('preflight',verdict)
