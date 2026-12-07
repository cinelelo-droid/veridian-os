"""Event extension of interrupt_projection; storage/hardware facades only."""
import hashlib
import subprocess


def statement(text, needle, item):
    """Slice one whole `let ... = if ... {...} else {...};` statement.

    The old end anchor (`resident.index('        // ')`) matched the indent
    of a comment inside the condition and truncated the slice mid-`if`.
    Brace-match the then-block through the shared `item()`, consume every
    `else` block, then stop at the statement's own semicolon. Whitespace
    and comment edits inside the statement can no longer cut it short.
    """
    start = text.index(needle)
    head = item(text[start:], needle)
    tail = text[start + len(head):]
    while tail.lstrip().startswith("else"):
        head += tail[:tail.index("else")] + item(tail, "else")
        tail = text[start + len(head):]
    return head + tail[:tail.index(";") + 1]


def prelude_extension(text):
    # Real heapless::Vec has its own is_empty; the old storage facade
    # relied on slice Deref and triggered a raw-autoref lint at the new gate.
    text = text.replace('pub fn clear(&mut self)', 'pub fn is_empty(&self)->bool{self.0.is_empty()} pub fn clear(&mut self)')
    text = text.replace('struct VcpuObject {', 'pub(crate) struct VcpuObject {')
    text = text.replace('pub(crate) struct VmObject {irq_injection:Irq, boot_generation:u64}',
                        'pub(crate) struct VmObject {irq_injection:Irq, boot_generation:u64, guest_apic:ApicCell<crate::guest_apic::Bus>}')
    text = text.replace('boot_generation:0}', 'boot_generation:0,guest_apic:ApicCell(std::cell::RefCell::new(crate::guest_apic::Bus::new()))}')
    text = text.replace('table_slot:usize,', 'table_slot:usize, vm_id:usize, kick_pending:Flag, resident_cpu:Mirror, dying_mirror:Flag, latch:FakeLatch, wait_sipi:bool,')
    text = text.replace('table_slot:slot,', 'table_slot:slot,vm_id:0,kick_pending:Flag::new(false),resident_cpu:Mirror::new(u8::MAX),dying_mirror:Flag::new(false),latch:FakeLatch::default(),wait_sipi:false,')
    text = text.replace('enum VmmError {', 'enum VmmError {VcpuDying,VcpuNotParked,')
    text = text.replace('pub(crate) use super::VmObject;', 'pub(crate) use super::{VmObject,VcpuObject};')
    text = text.replace('0x4002=>Ok(CTL.get()),_=>Ok(0)', '0x4002=>Ok(CTL.get()),0x4408=>Ok(super::VECTORING.get()),_=>Ok(0)')
    text += '''
#[derive(Clone,Debug,PartialEq,Eq)]struct ApicCell<T>(std::cell::RefCell<T>);
impl<T> ApicCell<T>{fn lock(&self)->std::cell::RefMut<'_,T>{self.0.borrow_mut()}}
#[derive(Debug)]struct Flag(std::sync::atomic::AtomicBool);
impl Flag{fn new(v:bool)->Self{Self(std::sync::atomic::AtomicBool::new(v))}fn store(&self,v:bool,o:Ordering){self.0.store(v,o)}fn load(&self,o:Ordering)->bool{self.0.load(o)}fn swap(&self,v:bool,o:Ordering)->bool{self.0.swap(v,o)}}
impl Clone for Flag{fn clone(&self)->Self{Self::new(self.load(Ordering::Relaxed))}}
impl PartialEq for Flag{fn eq(&self,o:&Self)->bool{self.load(Ordering::Relaxed)==o.load(Ordering::Relaxed)}}impl Eq for Flag{}
#[derive(Debug)]struct Mirror(AtomicU8);
impl Mirror{fn new(v:u8)->Self{Self(AtomicU8::new(v))}fn store(&self,v:u8,o:Ordering){self.0.store(v,o)}fn load(&self,o:Ordering)->u8{self.0.load(o)}}
impl Clone for Mirror{fn clone(&self)->Self{Self::new(self.load(Ordering::Relaxed))}}impl PartialEq for Mirror{fn eq(&self,o:&Self)->bool{self.load(Ordering::Relaxed)==o.load(Ordering::Relaxed)}}impl Eq for Mirror{}
#[derive(Clone,Debug,Default,PartialEq,Eq)]struct FakeLatch{dying:bool,contended:bool}
impl FakeLatch{fn try_lock(&self)->Option<&Self>{(!self.contended).then_some(self)}}
const VCPU_RESIDENT_NONE:u8=u8::MAX;
#[derive(Clone,Copy,Debug)]enum VcpuRunState{Parked,Entered{cpu:u8,runner:usize}}
struct RunLatch{dying:bool,run_state:VcpuRunState}
#[derive(Clone,Copy,Debug)]enum VmExit{Kick,Continue,Halt,HaltResident,Exception{vector:u8,error_code:Option<u64>},ExternalInterrupt{vector:u8},Unknown{raw:u64}}
'''
    return text


def extension(repo, harness, read, item, slices, vm, run, cap, historical=False):
    code = '\nimpl VcpuObject {\n'
    body = item(vm, 'pub unsafe fn kick(vcpu:')
    slices.append(body); code += body + '\n}\nimpl System {\n'
    door = item(cap, 'pub(crate) fn vcpu_kick(')
    tail = door[door.index('let vm_id = vcpu.vm_id;'):]
    slices.append(tail)
    code += 'fn real_kick(&mut self,cpu:usize)->Result<(),VmmError>{let vcpu=&mut self.cpus[cpu];\n' + tail + '\n'
    for label, source in [('head', vm), ('historical', subprocess.check_output(['git','show','5a68c6075^:kernel/src/vm.rs'],cwd=repo).decode())]:
        generic = source[source.index('            if latch.dying {'):]
        generic = generic[:generic.index('            #[cfg(feature = "guest-apic-bus")]')]
        slices.append(generic)
        code += 'fn '+label+'_arm(&mut self,index:usize)->Result<VmExit,VmmError>{let mut latch=RunLatch{dying:false,run_state:VcpuRunState::Parked};let cpu=index as u8;let runner=index;let vcpu=&mut self.cpus[index] as *mut VcpuObject;let vm=&mut self.vm as *mut VmObject;\n'+generic+'\nOk(VmExit::Continue)}\n'
    # The ModelOnly race's second consume is a separate production gate.
    model = vm[vm.index('// A-36-1: `kick` after `pause`'):]
    racing = item(model, 'if unsafe { (*vcpu).kick_pending.swap(false, Ordering::AcqRel) }')
    slices.append(racing)
    code += 'fn racing_arm(&mut self,index:usize)->Result<VmExit,VmmError>{let vcpu=&mut self.cpus[index] as *mut VcpuObject;let vm=&mut self.vm as *mut VmObject;\n'+racing+'\nOk(VmExit::Continue)}\n'
    code += '}\n'
    # Both hardware-entry refusal surfaces relatch the paired event.
    reason = item(run, 'if entry_failed && intr_info & (1u64 << 31) != 0')
    status = item(run[run.index('if status != 0 {'):], 'if intr_info & (1u64 << 31) != 0')
    slices.extend([reason,status])
    code += 'fn retry(vcpu:&mut VcpuObject,event:&Event,kind:u8){let vcpu=vcpu as *mut VcpuObject;let intr_info=event.intr_info;let inject_vector=event.inject_vector;let exc=event.exc;let entry_failed=kind==2;if kind==1 {\n'+status+'\n}else{\n'+reason+'\n}}\n'
    runtime = read('kernel/src/vm/guest_apic_runtime.rs')
    controls = read('kernel/src/arch/x86_64/vmx.rs')
    bitmap = controls[controls.index('const W9_DEADLY_EXCEPTION_BITMAP:'):]
    bitmap = bitmap[:bitmap.index(';')+1]
    slices.append(bitmap);code += bitmap+'\n'
    code += 'mod apic_native {use super::{VmObject,LOG};use crate::guest_apic::Event;\n'
    for needle in ['pub struct Claim {','impl Claim {','impl Drop for Claim {','pub fn claim(']:
        body = item(runtime,needle); slices.append(body); code += body+'\n'
    code += '}\n'
    complete = item(run, 'if !entry_failed {')
    slices.append(complete)
    code += 'fn complete(vcpu:&mut VcpuObject,claim:&mut apic_native::Claim,failed:bool,vectoring:u64)->Result<(),VmmError>{let vcpu=vcpu as *mut VcpuObject;let entry_failed=failed;let apic_claim=claim;VECTORING.set(vectoring);\n'+complete+'\nOk(())}\n'
    decode = item(vm, 'VM_VMX_EXIT_REASON_EXCEPTION_OR_NMI => {')
    slices.append(decode)
    code += 'fn decode(info:u64,error:Option<u64>)->VmExit{struct Record{basic_reason:u64,interruption_info:Option<u64>,interruption_error_code:Option<u64>}let record=Record{basic_reason:0,interruption_info:Some(info),interruption_error_code:error};const VM_VMX_EXIT_REASON_EXCEPTION_OR_NMI:u64=0;match record.basic_reason {\n'+decode+'\n_=>unreachable!()}}\n'
    report = vm[vm.index('(*vcpu).reported_exception = match result {'):]
    report = report[:report.index('                // W16 (pf-delivery): the wake path')]
    slices.append(report)
    code += 'fn report(vcpu:&mut VcpuObject,result:Result<VmExit,VmmError>){let vcpu=vcpu as *mut VcpuObject;unsafe{\n'+report+'\n}}\n'
    resident = statement(vm, 'let result = if matches!(result, Ok(VmExit::Halt))', item)
    slices.append(resident)
    halted = '(*vcpu).last_exit_hlt = matches!(result, Ok(VmExit::Halt));'
    assert halted in vm;slices.append(halted)
    code += 'fn resident(vcpu:&mut VcpuObject)->Result<VmExit,VmmError>{let vcpu=vcpu as *mut VcpuObject;let result:Result<VmExit,VmmError>=Ok(VmExit::Halt);unsafe{'+halted+'}\n'+resident+'\nresult}\n'
    abi = read('shared/src/syscall_abi.rs')
    halt_constant = abi[abi.index('pub const VCPU_RUN_EXIT_HALT:'):].split(';',1)[0]+';'
    slices.append(halt_constant);code += 'mod a{'+halt_constant+'}\n'
    code += 'fn resident_wire(exit:VmExit)->(u64,u64,u64){match exit{\n'
    for needle in ['VmExit::Halt => (a::VCPU_RUN_EXIT_HALT, 0, 0),','VmExit::HaltResident => (a::VCPU_RUN_EXIT_HALT, 1, 0),']:
        assert needle in vm;slices.append(needle);code += needle+'\n'
    code += '_=>unreachable!()}}\n'
    leg = read('vmm_smoke/src/linux_leg.rs')
    resume = item(leg,'if p0 != 0 {')
    slices.append(resume)
    code += 'fn resident_resume(p0:u64)->(bool,bool,u64){let mut w15_inj_in_flight=false;let mut w15_resume_pending=false;let mut w15_slot_drains=0;\n'+resume+'\n(w15_inj_in_flight,w15_resume_pending,w15_slot_drains)}\n'
    code += '''
std::thread_local!{static VECTORING:std::cell::Cell<u64>=const{std::cell::Cell::new(0)};}
pub fn native_reset(){reset();}
pub fn native_stage(cpu:usize,v:u8,error:Option<u32>)->bool{STATE.with(|s|{let mut s=s.borrow_mut();s.real_kick(cpu).unwrap();if v<32{s.cpus[cpu].reported_exception=Some((v,error));}s.door(v).is_ok()})}
pub fn native_kick(cpu:usize){STATE.with(|s|s.borrow_mut().real_kick(cpu).unwrap());}
pub fn native_pending(cpu:usize)->Vec<(u8,Option<u32>)>{STATE.with(|s|{let s=s.borrow();let c=&s.cpus[cpu];let mut p=c.staged_inject_tail.to_vec();if let Some(v)=c.staged_inject{p.push((v,c.staged_inject_code));}if let Some(v)=s.vm.irq_injection.pending_vector{if s.vm.irq_injection.pending_dest.map_or(true,|d|d==cpu)&&!p.iter().any(|t|t.0==v){p.push((v,None));}}p})}
pub fn native_flags()->[bool;2]{STATE.with(|s|{let s=s.borrow();[s.cpus[0].kick_pending.load(Ordering::Acquire),s.cpus[1].kick_pending.load(Ordering::Acquire)]})}
pub fn native_enter(cpu:usize,flags:u64,shadow:u64,outcome:u8,historical:bool)->(bool,u64,u64){STATE.with(|s|{let mut s=s.borrow_mut();let gate=if historical{s.historical_arm(cpu)}else{s.head_arm(cpu)}.unwrap();if matches!(gate,VmExit::Kick){return(true,0,0);}let ptr=&mut s.vm as *mut VmObject;let event=consume(&mut s.cpus[cpu],unsafe{&mut *ptr},shadow,flags).unwrap();let mut claim=apic_native::claim(ptr,cpu,flags,shadow,event.armed());let info=if claim.encoding()!=0{claim.encoding()}else{event.intr_info};retry(&mut s.cpus[cpu],&event,outcome);if outcome!=1{complete(&mut s.cpus[cpu],&mut claim,outcome==2,if outcome==3{(1<<31)|(info&0x7ff)}else{0}).unwrap();}drop(claim);(false,info,event.exc_code)})}
pub fn native_racing(cpu:usize)->bool{STATE.with(|s|matches!(s.borrow_mut().racing_arm(cpu).unwrap(),VmExit::Kick))}
pub fn native_stage_reflection(info:u64,error:Option<u64>)->bool{STATE.with(|s|{let mut s=s.borrow_mut();let result=decode(info,error);report(&mut s.cpus[0],Ok(result));s.real_kick(0).unwrap();let vector=match result{VmExit::Exception{vector,..}=>vector,_=>panic!("not exception")};s.door(vector).is_ok()})}
pub fn native_bitmap()->u64{W9_DEADLY_EXCEPTION_BITMAP}
pub fn native_bus(cpu:usize,v:u8){STATE.with(|s|{let s=s.borrow();let mut b=s.vm.guest_apic.lock();b.local[cpu].enabled=true;b.local[cpu].failed(crate::guest_apic::Event::Fixed(v));});}
pub fn native_bus_pending(cpu:usize,v:u8)->bool{STATE.with(|s|s.borrow().vm.guest_apic.lock().local[cpu].pending.irr[usize::from(v)/64]&(1u64<<(v%64))!=0)}
pub fn native_halt_flow(cpu:usize)->(bool,bool,u64){STATE.with(|s|{let mut s=s.borrow_mut();let exit=resident(&mut s.cpus[cpu]).unwrap();let wire=resident_wire(exit);resident_resume(wire.1)})}
pub fn native_snapshot()->String{snapshot()}
'''
    return code
