import hashlib, importlib.util, json, os, shutil, subprocess, time
from pathlib import Path

ROOT=Path('/workspace/scratch/sec01-irq11-implementation/tree')
OUT=ROOT.parent/'campaign-dual'
OUT.mkdir()
helper_path=Path('/workspace/veridian-os/tools/baseline_build.py')
spec=importlib.util.spec_from_file_location('build_inputs',helper_path)
build=importlib.util.module_from_spec(spec);spec.loader.exec_module(build)
def sha(p): return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def git(*args): return subprocess.check_output(['git',*args],cwd=ROOT,text=True).strip()
names=git('ls-files','--','Cargo.toml','Cargo.lock','rust-toolchain.toml','.cargo','kernel/src','kernel/Cargo.toml','kernel/linker.ld','shared','bootloader','crates','libveridian','kernel/tests/irq11-host','kernel/tests/boot-order-host').splitlines()
pins={n:sha(ROOT/n) for n in names}
target,cache=build.allocate_target(ROOT.parent/'kernel-targets',ROOT,pins,'nightly-2026-09-02')
shutil.copyfile(target/build.OWNER,OUT/'build-target.json')
data=dict(head=git('rev-parse','HEAD'),base='c1c46da607a1bdfb5a3d015860be15412c201089',source_sha256=pins,build_cache=cache,helper_sha256=sha(helper_path),steps=[],verdict='RUNNING',scope='IRQ-11 scoped production helper, default/probe kernel and matched UEFI; no full Wave host-suite or SMP certification')
assert not git('status','--porcelain')
env=dict(os.environ,RUSTUP_TOOLCHAIN='nightly-2026-09-02',CARGO_INCREMENTAL='0',CARGO_TARGET_DIR=str(target))
def save(): (OUT/'receipt.json').write_text(json.dumps(data,indent=2)+'\n')
def step(name,args,cwd=ROOT,extra=None):
    print('START',name,flush=True);start=time.monotonic()
    log=OUT/(name+'.log');actual=dict(env,**(extra or {}))
    with log.open('wb') as f:
        p=subprocess.run(args,cwd=cwd,env=actual,stdout=f,stderr=subprocess.STDOUT,timeout=600)
    record=dict(name=name,argv=list(map(str,args)),cwd=str(cwd),exit=p.returncode,timed_out=False,seconds=time.monotonic()-start,log=log.name,log_sha256=sha(log))
    data['steps'].append(record);save()
    if p.returncode: raise RuntimeError(name+' failed; log retained')
    print('PASS',name,flush=True);return log
save()
try:
    step('focused-host',['cargo','test','--locked','--manifest-path',str(ROOT/'kernel/tests/irq11-host/Cargo.toml')],cwd=ROOT.parent,extra=dict(CARGO_TARGET_DIR=str(ROOT.parent/'host-target')))
    step('boot-order-host',['cargo','test','--locked','--manifest-path',str(ROOT/'kernel/tests/boot-order-host/Cargo.toml')],cwd=ROOT.parent,extra=dict(CARGO_TARGET_DIR=str(ROOT.parent/'boot-order-target')))
    step('abi-freeze',['bash','tools/check-abi-freeze.sh'])
    for name,package,binary,triple,filename,features in [
        ('default','kernel','veridian-kernel','x86_64-unknown-none','veridian-kernel',[]),
        ('probe','kernel','veridian-kernel','x86_64-unknown-none','veridian-kernel',['sec01-irq11-selftest']),
        ('logical','kernel','veridian-kernel','x86_64-unknown-none','veridian-kernel',['r02b-i1-logical-topology']),
        ('bootloader','bootloader','veridian-bootloader','x86_64-unknown-uefi','veridian-bootloader.efi',[])]:
        s=dict(package=package,binary=binary,features=features,executable=triple+'/release/'+filename,snapshot='binaries/'+name+('.efi' if name=='bootloader' else '.elf'))
        args=['cargo','build','--locked','-p',binary,'--target',triple,'--release','--message-format=json-render-diagnostics']
        if features:args+=['--features',','.join(features)]
        log=step('build-'+name,args)
        data['steps'][-1]['build_provenance']=build.capture(log,cache,s,OUT);save()
    assert {n:sha(ROOT/n) for n in pins}==pins
    build.verify_builds(OUT,data,{s['name']:s['build_provenance']['spec'] for s in data['steps'] if 'build_provenance' in s})
    data['verdict']='PASS';save()
except Exception as e:
    data.update(verdict='FAIL',error=str(e));save();raise
