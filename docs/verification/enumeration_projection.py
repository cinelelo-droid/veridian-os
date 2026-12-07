"""EXT-ENUM compiler extension; graph and exact-prefix runner remain shared.

Only the CPUID/MSR exit arms execute. Register/syscall facades supply explicit
inputs and successful door operations; no event injection, PCI or IRQ code.
Native bitmap and EFER legality bodies execute with byte storage/vmread facades.
"""
from pathlib import Path
import hashlib
import re


def extend(repo, harness, read, item, slices, inputs):
    src = harness / "kernel/tests/r01a-host/src"
    for rel in ["vmm_smoke/src/boot/mod.rs", "vmm_smoke/src/boot/consumer.rs", "vmm_smoke/src/boot/smp.rs"]:
        read(rel)
    code = '#![allow(warnings)]\n'
    code += f'#[path="{repo / "vmm_smoke/src/boot/mod.rs"}"] mod boot;\n'
    policy = repo / "vmm_smoke/src/boot/enumeration.rs"
    inputs["enumeration_policy_present"] = policy.exists()
    if not policy.exists():
        policy = harness / "vmm_smoke/src/boot/enumeration.rs"
    inputs[str(policy)] = hashlib.sha256(policy.read_bytes()).hexdigest()
    code += f'#[path="{policy}"] mod enum_policy;\n'
    code += f'#[path="{src / "pm_tests/virtq_graph_products.rs"}"] mod bfs;\n'
    shared = (src / "interrupt_products.rs").read_text(encoding="utf-8")
    prefixes = item(shared, "pub(crate) fn prefixes(")
    trace = '#[derive(Clone, Debug)]\n' + item(shared, "pub(crate) struct Trace {")
    slices.extend([trace, prefixes])
    code += 'mod products {use crate::bfs::{self,Counts};\n' + trace + '\n' + prefixes + '\n}\n'
    for rel in ["pm_tests/virtq_graph_products.rs", "interrupt_products.rs", "enumeration_products.rs"]:
        inputs[str(src / rel)] = hashlib.sha256((src / rel).read_bytes()).hexdigest()
    helper = harness / "docs/verification/enumeration_projection.py"
    inputs[str(helper)] = hashlib.sha256(helper.read_bytes()).hexdigest()

    # Register storage is a hardware/door boundary, not a replacement policy.
    facade = r'''
mod enum_dispatch {
use crate::boot::consumer as con;
#[cfg(feature="ext-smp-ipi")] use crate::boot::smp;
const VCPU_REG_RAX:u32=0; const VCPU_REG_RBX:u32=1;
const VCPU_REG_RCX:u32=2; const VCPU_REG_RDX:u32=3;
const VCPU_SREG_EFER:u32=0; const VCPU_SREG_FS_BASE:u32=1; const VCPU_SREG_GS_BASE:u32=2;
thread_local! {static REGS:std::cell::RefCell<[[u64;4];4]>=const{std::cell::RefCell::new([[0;4];4])};
 static SREGS:std::cell::RefCell<[[u64;3];4]>=const{std::cell::RefCell::new([[0;3];4])};}
fn vcpu_reg_write(c:u64,r:u32,v:u64)->Result<(),()>{REGS.with(|s|s.borrow_mut()[c as usize][r as usize]=v);Ok(())}
fn vcpu_sreg_write(c:u64,r:u32,v:u64)->Result<(),()>{SREGS.with(|s|s.borrow_mut()[c as usize][r as usize]=v);Ok(())}
fn vcpu_sreg_read(c:u64,r:u32)->Result<u64,()>{Ok(SREGS.with(|s|s.borrow()[c as usize][r as usize]))}
fn print(_: &str){} fn print_hex(_:u64){} fn print_u64(_:u64){}
pub fn reset(){REGS.with(|s|*s.borrow_mut()=[[0;4];4]);SREGS.with(|s|*s.borrow_mut()=[[0;3];4]);}
pub fn native(c:usize,r:usize,v:u64){SREGS.with(|s|s.borrow_mut()[c][r]=v);}
pub fn door(c:usize)->[u64;3]{SREGS.with(|s|s.borrow()[c])}
#[derive(Clone,Copy)] enum HostDuty { AnswerCpuid, EmulateMsr }
pub struct Cpu { pub lapic:con::Lapic, pub shadow:[u64;3], pub stopped:bool }
impl Cpu {pub fn new()->Self{Self{lapic:con::Lapic::new(),shadow:[0;3],stopped:false}}
fn stop(&mut self,_:&str){self.stopped=true;}
'''
    code += facade
    leg = read("vmm_smoke/src/linux_leg.rs")
    ap = read("vmm_smoke/src/linux_leg/smp_entry.rs")
    bsp_cpuid = item(leg, "Some(HostDuty::AnswerCpuid) => {")
    bsp_msr = item(leg, "Some(HostDuty::EmulateMsr) => {")
    ap_cpuid = item(ap, "VCPU_RUN_EXIT_CPUID => {")
    ap_msr = item(ap, "VCPU_RUN_EXIT_MSR => {")
    slices.extend([bsp_cpuid, bsp_msr, ap_cpuid, ap_msr])
    # A one-iteration loop preserves carrier `break`/failure control flow.
    code += '''pub fn bsp(&mut self,c:usize,cpuid:bool,p0:u64,p1:u64)->[u64;4]{
let vcpu_cptr=c as u64; let mut efer=self.shadow[0];let mut fs_base=self.shadow[1];let mut gs_base=self.shadow[2];
let lapic=&mut self.lapic;let mut unsupported_msr=0;let mut w21_efer_writes=0;let mut w15_efer_sce_seen=false;let exits=0;
#[allow(non_upper_case_globals)] const VCPU_RUN_EXIT_CPUID:u32=1;
#[allow(non_upper_case_globals)] const VCPU_RUN_EXIT_MSR:u32=2;
REGS.with(|s|s.borrow_mut()[c]=[0xdead_beef_ffff_ffff;4]);
loop { match Some(if cpuid { HostDuty::AnswerCpuid } else { HostDuty::EmulateMsr }) {
'''
    code += bsp_cpuid + '\n' + bsp_msr + '\n_=>unreachable!(),}\nbreak;}\n'
    code += 'self.shadow=[efer,fs_base,gs_base];REGS.with(|s|s.borrow()[c])}\n'
    code += '''#[cfg(feature="ext-smp-ipi")]
pub fn ap(&mut self,c:usize,cpuid:bool,p0:u64,p1:u64)->[u64;4]{let cap=c as u64;
#[allow(non_upper_case_globals)] const VCPU_RUN_EXIT_CPUID:u32=1;
#[allow(non_upper_case_globals)] const VCPU_RUN_EXIT_MSR:u32=2;
REGS.with(|s|s.borrow_mut()[c]=[0xdead_beef_ffff_ffff;4]);
loop{match if cpuid{1}else{2}{
'''
    code += ap_cpuid + '\n' + ap_msr + '\n_=>unreachable!(),}\nbreak;}\nREGS.with(|s|s.borrow()[c])}\n}\n}\n'

    native = read("kernel/src/arch/x86_64/vmx.rs")
    code += 'mod enum_native {\n'
    for name in ["IA32_SYSENTER_CS", "IA32_SYSENTER_ESP", "IA32_SYSENTER_EIP", "IA32_STAR", "IA32_LSTAR", "IA32_CSTAR", "IA32_SFMASK", "IA32_KERNEL_GS_BASE", "EFER_SCE", "EFER_LME", "EFER_LMA", "EFER_NXE", "EFER_WRITE_MASK", "CR0_PG", "VMCS_GUEST_CR0", "VMCS_GUEST_EFER"]:
        line = next(l for l in native.splitlines() if re.match(r'(?:pub\(crate\) )?const '+name+r':', l))
        slices.append(line); code += line + '\n'
    swap = native[native.index("const W15_SWAP_MSRS:"):native.index("\n];", native.index("const W15_SWAP_MSRS:")) + 3]
    bitmap = item(native, "fn w15_msr_bitmap_pass(")
    legality = item(native, "pub(crate) fn efer_wrmsr_illegal(")
    slices.extend([swap, bitmap, legality])
    code += swap + '\n' + bitmap + '\n'
    code += '''#[derive(Debug)]pub struct VmxError;
thread_local!{static VMREAD:std::cell::Cell<(u64,u64)>=const{std::cell::Cell::new((0,0))};}
unsafe fn vmread(r:u64)->Result<u64,VmxError>{Ok(VMREAD.with(|s|if r==VMCS_GUEST_CR0{s.get().0}else{s.get().1}))}
'''
    code += legality + '\n'
    code += '''pub fn illegal(value:u64,cr0:u64,efer:u64)->bool{VMREAD.with(|s|s.set((cr0,efer)));efer_wrmsr_illegal(value).unwrap()}
pub fn bitmap()->[u8;4096]{let mut b=[0xff;4096];for &i in &W15_SWAP_MSRS{w15_msr_bitmap_pass(b.as_mut_ptr() as u64,i);}b}
pub fn swaps()->[u32;8]{W15_SWAP_MSRS}
pub fn intercept(b:&[u8;4096],index:u32,write:bool)->bool{
if index>0x1fff && !(0xc000_0000..=0xc000_1fff).contains(&index){return true;}
let band=if index>=0xc000_0000{0x400}else{0};let lo=(index&0x1fff)as usize;
b[band+(lo>>3)+if write{0x800}else{0}]&(1<<(lo&7))!=0}
}\n'''
    svm = read("kernel/src/arch/x86_64/svm.rs")
    code += 'mod enum_svm {\n'
    for name in ["MSRPM_RANGE_BASES", "MSRPM_RANGE_MSRS", "MSRPM_RANGE_BYTES"]:
        line = next(l for l in svm.splitlines() if l.startswith("const " + name + ":"))
        slices.append(line); code += line + '\n'
    program = item(svm, "pub fn intercept_msr(")
    start = svm.index("            for msr in [0x1b,")
    end = svm.index("\n        }", start)
    defaults = svm[start:end]
    slices.extend([program, defaults])
    code += '''#[derive(Debug)]enum SvmError{BadBitmap(&'static str)}
struct Page{virt:u64}struct SvmInterceptBitmaps{msrpm:Page}
impl SvmInterceptBitmaps {
'''+program+'''\n}
pub fn bitmap()->[u8;8192]{let mut b=[0u8;8192];
fn fill(maps:&mut SvmInterceptBitmaps)->Result<(),SvmError>{
'''+defaults+'''
Ok(())}fill(&mut SvmInterceptBitmaps{msrpm:Page{virt:b.as_mut_ptr() as u64}}).unwrap();b}
pub fn program(b:&mut [u8;8192],index:u32,read:bool,write:bool,intercept:bool)->bool {
SvmInterceptBitmaps{msrpm:Page{virt:b.as_mut_ptr() as u64}}.intercept_msr(index,read,write,intercept).is_ok()}
pub fn intercept(b:&[u8;8192],index:u32,write:bool)->bool{
let Some((band,base))=MSRPM_RANGE_BASES.iter().enumerate().find(|(_,base)|index>=**base&&index<**base+MSRPM_RANGE_MSRS)else{return true;};
let offset=band*2048+((index-base)/4)as usize;let bit=2*(index&3)+u32::from(write);b[offset]&(1<<bit)!=0}
}\n'''
    code += f'#[path="{src / "enumeration_products.rs"}"] mod enumeration_products;\n'
    code += 'fn main(){enumeration_products::run();}\n'
    return code
