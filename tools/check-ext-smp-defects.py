#!/usr/bin/env python3
"""Execute fixed-state assertions against live or baseline production slices."""
import argparse
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]


def function(source, name):
    start = source.index(name)
    body = source.index("{", start)
    depth = 0
    for pos in range(body, len(source)):
        depth += (source[pos] == "{") - (source[pos] == "}")
        if depth == 0:
            return source[start:pos + 1]
    raise ValueError(name)


def read(path, rev):
    if rev:
        return subprocess.check_output(["git", "show", f"{rev}:{path}"], cwd=ROOT).decode()
    return (ROOT / path).read_text()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--rev")
    parser.add_argument("--expect-red", action="store_true")
    args = parser.parse_args()
    svm = read("kernel/src/arch/x86_64/svm.rs", args.rev)
    vm = read("kernel/src/vm.rs", args.rev)
    constants = "\n".join(re.findall(
        r"const (?:VMCB_SAVE_EFER|EFER_SVME|VMCB_CONTROL_INTERCEPT_MISC[12]|"
        r"SVM_INTERCEPT_INTR|SVM_INTERCEPT_NMI|INTR_MISC[12]_INTERCEPTS):[^;]+;", svm))
    constants += "\n" + "\n".join(re.findall(r"pub const VM_SVM_EXIT_\w+:[^;]+;", vm))
    start = vm.index("let pending = if pending_own", vm.index("fn svm_vcpu_run("))
    end = vm.index("// \u00a79.4/F-VMM-1-5", start)
    pending = vm[start:end]
    # Re-anchor (s06-l8): the RIP fold moved after the kick consume and the
    # VINTR bookkeeping (3e6469b75, F-VXD-3 retire ordering), so the
    # positional gap after the exit record no longer holds it. Slice the
    # fold's semantic body: the block guarded by the NRIP predicate.
    retirement_block = function(vm, "if svm_exit_advances_rip(raw_exitcode) && !svm_efer_gp {")
    retirement = retirement_block[retirement_block.index("{") + 1:-1]
    predicate = function(vm, "pub const fn svm_exit_advances_rip(") if "pub const fn svm_exit_advances_rip(" in vm else ""
    code = r'''
#[derive(Debug)] struct SvmError;
#[derive(Debug)] enum VmmError { ProbeFailed(&'static str) }
fn svm_err_to_vmm(_:SvmError)->VmmError {VmmError::ProbeFailed("fake access")}
struct Vm { irq_injection:Irq }
struct Irq {pending_vector:Option<u8>,pending_dest:Option<usize>}
struct VmcbPage {bytes:[u8;4096],rip:u64,ctl:u32,vector:u32}
impl VmcbPage {
fn read_u32(&self,o:usize)->Result<u32,SvmError>{Ok(u32::from_le_bytes(self.bytes[o..o+4].try_into().unwrap()))}
fn read_u64(&self,o:usize)->Result<u64,SvmError>{Ok(u64::from_le_bytes(self.bytes[o..o+8].try_into().unwrap()))}
fn write_u32(&mut self,o:usize,v:u32)->Result<(),SvmError>{self.bytes[o..o+4].copy_from_slice(&v.to_le_bytes());Ok(())}
fn write_u64(&mut self,o:usize,v:u64)->Result<(),SvmError>{self.bytes[o..o+8].copy_from_slice(&v.to_le_bytes());Ok(())}
fn set_guest_rip(&mut self,v:u64)->Result<(),SvmError>{self.rip=v;Ok(())}
fn read_int_control(&self)->Result<u32,SvmError>{Ok(self.ctl)}
fn set_int_control(&mut self,v:u32)->Result<(),SvmError>{self.ctl=v;Ok(())}
fn read_int_vector(&self)->Result<u32,SvmError>{Ok(self.vector)}
fn set_int_vector(&mut self,v:u32)->Result<(),SvmError>{self.vector=v;Ok(())}
'''
    code += function(svm, "pub fn set_guest_efer(") + "\n"
    code += function(svm, "pub(crate) fn set_intr_intercepts(") + "\n}\n" + constants + "\n" + predicate
    code += "\nstruct SvmExitRecord {rip:u64,nrip:u64,exitinfo2:u64}\n"
    code += "fn retire(vmcb:&mut VmcbPage,raw_exitcode:u64,record:SvmExitRecord)->Result<(),VmmError>{\n" + retirement + "Ok(())}\n"
    code += "fn pending(vmcb:&mut VmcbPage,vm:*mut Vm)->Result<(),VmmError>{let pending_own=true;let pending=unsafe{(*vm).irq_injection.pending_vector};\n" + pending + "Ok(())}\n"
    code += r'''
fn main(){let which=std::env::args().nth(1).unwrap();let mut v=VmcbPage{bytes:[0;4096],rip:0x1000,ctl:0x100,vector:0xfb};
match which.as_str(){
"efer"=>{v.set_guest_efer(0x901).unwrap();assert_eq!(v.read_u64(0x4d0).unwrap(),0x1901,"F-SMPC-1: WRMSR EFER loses required SVME");}
"intercepts"=>{v.set_intr_intercepts().unwrap();assert_eq!(v.read_u32(0x0c).unwrap()&3,3,"F-SMPC-2: INTR/NMI absent from MISC1");assert_eq!(v.read_u32(0x10).unwrap(),0,"MISC2 VMRUN/VMMCALL must stay intact");}
"retirement"=>{retire(&mut v,0x7b,SvmExitRecord{rip:0x1000,nrip:0x1002,exitinfo2:0x1002}).unwrap();assert_eq!(v.rip,0x1002,"F-SMPC-3: IO instruction repeats at old RIP");}
"sibling-virq"=>{let mut owner=Vm{irq_injection:Irq{pending_vector:None,pending_dest:None}};pending(&mut v,&mut owner).unwrap();assert_eq!(v.ctl&0x100,0x100,"F-SMPC-4: drained VM shadow discards an armed sibling V_IRQ");assert_eq!(v.vector,0xfb);}
_=>panic!("unknown witness")}
println!("fixed-state witness {which}: PASS");}
'''
    outdir = ROOT / "target/ext-smp-defects" / (args.rev or "current")
    outdir.mkdir(parents=True, exist_ok=True)
    src = outdir / "witnesses.rs"
    exe = outdir / "witnesses"
    src.write_text(code)
    subprocess.run(["rustc", "--edition=2021", "-Awarnings", str(src), "-o", str(exe)], check=True)
    correct = True
    for index, witness in enumerate(["efer", "intercepts", "retirement", "sibling-virq"], 1):
        result = subprocess.run([str(exe), witness], capture_output=True, text=True)
        print(f"{witness}: exit={result.returncode} expected={'red' if args.expect_red else 'green'}")
        print(result.stdout + result.stderr, end="")
        if args.expect_red:
            correct &= (result.returncode == 101
                        and "assertion `left == right` failed" in result.stderr
                        and f"F-SMPC-{index}:" in result.stderr)
        else:
            correct &= result.returncode == 0
    return 0 if correct else 1


if __name__ == "__main__":
    sys.exit(main())
