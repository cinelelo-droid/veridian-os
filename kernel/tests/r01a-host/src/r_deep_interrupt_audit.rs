//! Executable source slices of the merged door/VMX transitions.
//! Hardware, capability lookup and locking are abstracted; queue capacity,
//! atomics, source branches and vector/code/age mutations execute verbatim.

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::OnceLock;

    fn root() -> PathBuf {
        std::env::var_os("R01A_HOST_REPO_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.."))
    }

    fn source(path: &str) -> String {
        fs::read_to_string(root().join(path)).unwrap()
    }

    fn between<'a>(s: &'a str, start: &str, end: &str) -> &'a str {
        let s = &s[s.find(start).unwrap_or_else(|| panic!("missing {start}"))..];
        &s[..s.find(end).unwrap_or_else(|| panic!("missing {end}"))]
    }

    fn function<'a>(s: &'a str, name: &str) -> &'a str {
        let start = s.find(name).unwrap_or_else(|| panic!("missing {name}"));
        let body = start + s[start..].find('{').unwrap();
        let mut depth = 0;
        for (offset, ch) in s[body..].char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return &s[start..body + offset + 1];
                    }
                }
                _ => {}
            }
        }
        panic!("unclosed {name}")
    }

    fn engine() -> &'static PathBuf {
        static ENGINE: OnceLock<PathBuf> = OnceLock::new();
        ENGINE.get_or_init(|| {
            let vm = source("kernel/src/vm.rs");
            let run = source("kernel/src/arch/x86_64/vmxrun.rs");
            let cap = source("kernel/src/cap/space.rs");
            let leg = source("vmm_smoke/src/linux_leg.rs");
            let mut code = PRELUDE.to_owned();
            // The first `if w17r_pending {` is a short BSP-reboot bail-out;
            // the reset transaction is the block carrying the inject-in-flight
            // defer (w17r_defer). Select that block semantically.
            let reset = leg
                .match_indices("if w17r_pending {")
                .map(|(at, _)| function(&leg[at..], "if w17r_pending {"))
                .find(|block| block.contains("if w15_inj_in_flight"))
                .unwrap();
            let author = function(&leg, "fn author_vcpu_entry(");
            let reset_preserves_delivery = reset.contains("if w15_inj_in_flight")
                && !reset.contains("staged_inject_tail")
                && !reset.contains("staged_inject =")
                && !reset.contains("pending_vector")
                && !author.contains("staged_inject_tail")
                && !author.contains("pending_vector");
            code.push_str(&format!(
                "const RESET_PRESERVES_DELIVERY:bool={reset_preserves_delivery};\n"
            ));
            code.push_str(between(&run, "const W17_STAGED_INJECT_MAX_PARK:", "pub(crate) fn vcpu_run"));
            code.push_str("impl VmObject {\n");
            for name in [
                "pub fn inject_interrupt(&mut self, vector:",
                "pub fn inject_pending_demotable(",
                "pub fn inject_occupied(",
                "pub fn inject_demotable(",
                "pub fn inject_interrupt_vcpu(",
                "pub fn inject_dest(&self)",
                "pub fn take_inject_dest(&mut self)",
                "pub fn reset_delivery_epoch(",
            ] {
                code.push_str(function(&vm, name));
            }
            code.push_str("}\nimpl System { fn door(&mut self, vector:u8) -> Result<(),VmmError> { let vm_id=0; let mut latched: std::vec::Vec<_> = self.cpus.iter_mut().map(|c| (c as *mut VcpuObject, ())).collect();\n");
            let door = function(&cap, "pub(crate) fn vm_inject_interrupt(");
            code.push_str(&door[door.find("let pending_demotable =").unwrap()..]);
            code.push_str("}\nfn consume(vcpu:&mut VcpuObject, vm:&mut VmObject, intst:u64, flags:u64) -> Result<Event,VmmError> { vmx::set(intst); let vcpu=vcpu as *mut VcpuObject; let vm=vm as *mut VmObject; let regs=Regs {rflags:flags}; let caps=Caps {int_window:true};\n");
            code.push_str(between(&run, "let (inject_vector, exc, staged_slot)", "// W16 (pf-delivery): delivery-side census"));
            code.push_str("Ok(Event { intr_info, exc_code, inject_vector, exc, deferred_vector, deferred_ext }) }\n");
            code.push_str("fn relatch(vcpu:&mut VcpuObject, event:&Event, reason_surface:bool) { let vcpu=vcpu as *mut VcpuObject; let intr_info=event.intr_info; let inject_vector=event.inject_vector; let exc=event.exc; let entry_failed=true; if reason_surface {\n");
            code.push_str(function(&run, "if entry_failed && intr_info & (1u64 << 31) != 0"));
            code.push_str("} else {\n");
            let status = &run[run.find("if status != 0 {").unwrap()..];
            code.push_str(function(status, "if intr_info & (1u64 << 31) != 0"));
            code.push_str("}}\n");
            code.push_str(SCENARIOS);
            let dir = root().join("target/deep-interrupt-audit-host");
            fs::create_dir_all(&dir).unwrap();
            let input = dir.join("transitions.rs");
            let output = dir.join("transitions");
            fs::write(&input, code).unwrap();
            let result = Command::new("rustc")
                .args(["--edition=2021", "--cfg", "feature=\"hypervisor-vmx\"", "-O"])
                .arg(&input)
                .arg("-o")
                .arg(&output)
                .output()
                .unwrap();
            assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
            output
        })
    }

    fn scenario(name: &str) {
        let output = Command::new(engine()).arg(name).output().unwrap();
        assert!(
            output.status.success(),
            "{name}:\n{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        if name == "graph" {
            print!("{}", String::from_utf8_lossy(&output.stdout));
        }
    }

    const PRELUDE: &str = r#"
#![allow(dead_code, unused_variables, unreachable_patterns)]
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::sync::Mutex;
use std::collections::{HashSet,VecDeque};
static LOG: Mutex<std::vec::Vec<String>> = Mutex::new(std::vec::Vec::new());
#[macro_export]
macro_rules! serial_println { ($($a:tt)*) => { LOG.lock().unwrap().push(format!($($a)*)) }; }
mod heapless {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Vec<T,const N:usize>(std::vec::Vec<T>);
    impl<T,const N:usize> Vec<T,N> {
        pub fn new() -> Self { Self(std::vec::Vec::new()) }
        pub fn push(&mut self,v:T) -> Result<(),T> { if self.0.len()==N {Err(v)} else {self.0.push(v);Ok(())} }
        pub fn insert(&mut self,i:usize,v:T) -> Result<(),T> { if self.0.len()==N {Err(v)} else {self.0.insert(i,v);Ok(())} }
        pub fn remove(&mut self,i:usize) -> T { self.0.remove(i) }
        pub fn clear(&mut self) { self.0.clear() }
    }
    impl<T,const N:usize> std::ops::Deref for Vec<T,N> { type Target=[T]; fn deref(&self)->&[T] {&self.0} }
}
#[derive(Clone,Debug,PartialEq,Eq)]
enum VcpuBackendState { ModelOnly {}, Vmx {} }
#[derive(Clone,Debug,PartialEq,Eq)]
struct VcpuObject {
    backend_state:VcpuBackendState,
    // F-IRQ-7: the destination gate keys on the production
    // `table_slot`; the facade carries it verbatim.
    table_slot:usize,
    staged_inject:Option<u8>, staged_inject_code:Option<u32>, staged_inject_age:u32,
    staged_inject_tail:heapless::Vec<(u8,Option<u32>),4>,
    reported_exception:Option<(u8,Option<u32>)>, last_exit_hlt:bool,
    reported_pf_qual:Option<u64>,
}
impl VcpuObject {
    fn new(model:bool, slot:usize) -> Self { Self { backend_state:if model {VcpuBackendState::ModelOnly{}} else {VcpuBackendState::Vmx{}}, table_slot:slot, staged_inject:None, staged_inject_code:None, staged_inject_age:0, staged_inject_tail:heapless::Vec::new(), reported_exception:None, last_exit_hlt:false, reported_pf_qual:None } }
}
// F-IRQ-7: `inject_dest` is atomic in production; the facade mirrors
// the field shape and hand-implements the derives AtomicU8 cannot.
#[derive(Debug)]
struct Irq { pending_vector:Option<u8>, inject_dest:AtomicU8, pending_dest:Option<usize> }
impl Clone for Irq { fn clone(&self)->Self { Self { pending_vector:self.pending_vector, inject_dest:AtomicU8::new(self.inject_dest.load(Ordering::Relaxed)), pending_dest:self.pending_dest } } }
impl PartialEq for Irq { fn eq(&self,o:&Self)->bool { self.pending_vector==o.pending_vector && self.inject_dest.load(Ordering::Relaxed)==o.inject_dest.load(Ordering::Relaxed) && self.pending_dest==o.pending_dest } }
impl Eq for Irq {}
#[derive(Clone,Debug,Default,PartialEq,Eq)]
struct VmResetCensus {pending_vector:u32,staged_head:u32,staged_code:u32,tail_elems:u32,aged_heads:u32,exceptions:u32,pf_quals:u32,hlt_marks:u32,backend_surfaces:u32,backend_errors:u32}
#[derive(Clone,Debug,PartialEq,Eq)]
struct VmObject {irq_injection:Irq, boot_generation:u64}
#[derive(Debug,PartialEq,Eq)]
enum VmmError {InjectOccupied, VmNotFound, BackendNotCompiled(&'static str), ProbeFailed(&'static str), VmBusy, VmGenerationExhausted}
fn vmx_err_to_vmm(_:(),s:&'static str)->VmmError {VmmError::ProbeFailed(s)}
mod vm {pub(crate) use super::VmObject; pub(crate) const INJECT_DEST_NONE:u8=u8::MAX;}
struct System {vm:VmObject,cpus:std::vec::Vec<VcpuObject>}
impl System {
    fn new(n:usize)->Self {Self {vm:VmObject {irq_injection:Irq {pending_vector:None,inject_dest:AtomicU8::new(vm::INJECT_DEST_NONE),pending_dest:None},boot_generation:0},cpus:(0..n).map(|i| VcpuObject::new(false,i)).collect()}}
    fn vm_object(&self,_:usize)->Option<&VmObject> {Some(&self.vm)}
    fn vm_object_mut(&mut self,_:usize)->Option<&mut VmObject> {Some(&mut self.vm)}
    fn step(&mut self,cpu:usize,i:u64,f:u64)->Event {consume(&mut self.cpus[cpu],&mut self.vm,i,f).unwrap()}
    fn reflect(&mut self,v:u8,c:Option<u32>)->Result<(),VmmError> {self.cpus[0].reported_exception=Some((v,c)); self.door(v)}
    // W19 (vm-reset-op): the door epilogue is hand-modeled like
    // `door()`'s prologue -- the transaction CORE is the extracted
    // production body (`reset_delivery_epoch`, emitted into
    // `impl VmObject` below); the cap/right/parked-guard half lives
    // in cap::space::vm_reset and is pinned at source level.
    fn reset(&mut self)->Result<(u64,VmResetCensus),VmmError> {
        let mut ptrs: std::vec::Vec<*mut VcpuObject> = self.cpus.iter_mut().map(|c| c as *mut VcpuObject).collect();
        let (gen,mut census)=self.vm.reset_delivery_epoch(ptrs.as_mut_slice())?;
        census.backend_surfaces+=vmx::clear_surface() as u32;
        Ok((gen,census))
    }
}
struct Regs {rflags:u64}
struct Caps {int_window:bool}
#[derive(Debug)]
struct Event {intr_info:u64,exc_code:u64,inject_vector:Option<u8>,exc:Option<(u8,Option<u32>)>,deferred_vector:Option<u8>,deferred_ext:bool}
impl Event {fn armed(&self)->bool {self.intr_info & (1<<31)!=0} fn vector(&self)->Option<u8> {self.armed().then_some((self.intr_info&255) as u8)}}
mod vmx {
    use std::cell::Cell;
    thread_local! {static INTST:Cell<u64>=const{Cell::new(0)}; static CTL:Cell<u64>=const{Cell::new(0)};}
    pub fn set(v:u64) {INTST.set(v); CTL.set(0);}
    pub unsafe fn vmread_field(f:u64)->Result<u64,()> {match f {0x4824=>if INTST.get()==u64::MAX {Err(())} else {Ok(INTST.get())},0x4002=>Ok(CTL.get()),_=>Ok(0)}}
    pub unsafe fn vmwrite_field(f:u64,v:u64)->Result<(),()> {match f {0x4824=>INTST.set(v),0x4002=>CTL.set(v),_=>{}};Ok(())}
    pub fn state()->u64 {INTST.get()}
    pub fn window()->bool {CTL.get()&4!=0}
    // W19: the mock's shared ctl cell stands in for the per-vCPU
    // entry-window arm; returns the armed-surface count.
    pub fn clear_surface()->u64 {let a=if CTL.get()&4!=0 {1} else {0}; CTL.set(CTL.get()&!4); a}
}
static W17_DEMOTE_DROP:AtomicU64=AtomicU64::new(0);
static W17_DEMOTED:AtomicU64=AtomicU64::new(0);
static W16_DEFER_SEEN:AtomicU64=AtomicU64::new(0);
"#;

    const SCENARIOS: &str = r##"
fn queued(vectors:&[u8])->System {
    let mut s=System::new(1);
    for &v in vectors {s.door(v).unwrap(); assert!(!s.step(0,1,0x200).armed());}
    s
}
fn unique(s:&System) {
    for c in &s.cpus {
        let t=&c.staged_inject_tail;
        for i in 0..t.len() {assert_ne!(Some(t[i].0),c.staged_inject); for j in 0..i {assert_ne!(t[i].0,t[j].0);}}
        assert!(c.staged_inject_age<=32);
    }
}
fn graph() {
    fn visit(mut s:System,seen:&mut HashSet<String>,todo:&mut VecDeque<System>) {
        unique(&s);
        let c=&mut s.cpus[0];
        let mut names=[None;256];let mut next=48;
        let mut rename=|v:u8| {if v<32 {v} else {if names[v as usize].is_none() {names[v as usize]=Some(next);next+=1;} names[v as usize].unwrap()}};
        for i in 0..c.staged_inject_tail.len() {
            let old=c.staged_inject_tail.remove(i); c.staged_inject_tail.insert(i,(rename(old.0),old.1)).unwrap();
        }
        c.staged_inject=c.staged_inject.map(&mut rename);
        s.vm.irq_injection.pending_vector=s.vm.irq_injection.pending_vector.map(&mut rename);
        c.reported_exception=c.reported_exception.map(|(v,code)|(rename(v),code));
        // W19: the quotient is over delivery surfaces; the epoch
        // counter is boundary metadata, not an occupant, so it
        // canonicalizes like the vectors.
        s.vm.boot_generation=0;
        let key=format!("{:?}/{:?}",s.vm,c);
        if seen.insert(key) {todo.push_back(s);}
    }
    fn copy(s:&System)->System {System {vm:s.vm.clone(),cpus:s.cpus.clone()}}
    let mut seen=HashSet::new();let mut todo=VecDeque::new();let mut edges=0u64;
    let mut occupancy=HashSet::new();let mut tails=HashSet::new();
    visit(System::new(1),&mut seen,&mut todo);
    let mut late=System::new(0);late.door(48).unwrap();late.cpus.push(VcpuObject::new(false,late.cpus.len()));
    visit(late,&mut seen,&mut todo);
    while let Some(s)=todo.pop_front() {
        let c=&s.cpus[0];
        occupancy.insert((s.vm.irq_injection.pending_vector.is_some(),c.staged_inject.is_some(),!c.staged_inject_tail.is_empty()));
        tails.insert(c.staged_inject_tail.len());
        // W19 (vm-reset-op): the real reset transition -- the
        // extracted production body, not a candidate model. It
        // lands on the canonical all-clear state, so the quotient
        // re-closes at the same state count with one extra edge
        // per state (the reset edge). Old-epoch delivery is
        // unreachable: the only path back into an occupied cell
        // runs through a door commit on the new epoch.
        {let mut n=copy(&s);if n.reset().is_ok() {visit(n,&mut seen,&mut todo);}edges+=1;}
        for v in [2,6,14,48,49,50,51,52] {
            let mut n=copy(&s);if n.door(v).is_ok() {visit(n,&mut seen,&mut todo);}edges+=1;
        }
        for intst in (0..16).chain(std::iter::once(u64::MAX)) {for flags in [0,0x200] {
            let mut n=copy(&s);let e=n.step(0,intst,flags);unique(&n);edges+=1;
            if e.deferred_vector.is_some() {assert!(!e.armed());}
            if c.staged_inject.map_or(s.vm.irq_injection.pending_vector.map_or(true,|v|v>=32),|v|v>=32)
                && c.staged_inject_tail.iter().any(|(v,_)|*v<32) {
                assert!(e.inject_vector.unwrap()<32);
            }
            for surface in [false,true] {
                let mut failed=copy(&n);relatch(&mut failed.cpus[0],&e,surface);
                if surface {failed.cpus[0].last_exit_hlt=false;failed.cpus[0].reported_exception=None;}
                visit(failed,&mut seen,&mut todo);edges+=1;
            }
            if e.vector()==Some(14)&&e.intr_info&(1<<11)==0 {continue;}
            for report in [None,Some((6,None)),Some((14,Some(5)))] {for halted in [false,true] {
                if halted&&report.is_some() {continue;}
                let mut normal=copy(&n);normal.cpus[0].reported_exception=report;normal.cpus[0].last_exit_hlt=halted;
                visit(normal,&mut seen,&mut todo);edges+=1;
            }}
        }}
    }
    assert_eq!(occupancy.len(),8);assert_eq!(tails.len(),5);
    // W19: the quotient re-closes at the pre-reset state count
    // (every reset edge lands on the already-seen all-clear
    // state) with exactly one extra edge per canonical state.
    assert_eq!(seen.len(),3518);
    assert_eq!(edges,844212+seen.len() as u64);
    println!("graph closure: {} canonical states; {edges} transitions; 8 occupancy cells; tail lengths 0..4",seen.len());
}
fn main() {
    match std::env::args().nth(1).unwrap().as_str() {
        "starvation"=> {
            let mut s=queued(&[48]);
            for _ in 0..64 {
                s.door(49).unwrap();
                let e=s.step(0,0,0x200);
                if e.vector()==Some(48) {return;}
                assert_eq!(e.vector(),Some(49));
                assert_eq!(&*s.cpus[0].staged_inject_tail,&[(48,None)]);
            }
            panic!("older deliverable 48 starved through 64 fresh 49 commits; stable repeat cycle");
        }
        "fifo"=> {
            let mut s=queued(&[48,49]);
            assert!(!s.step(0,1,0x200).armed());
            assert_eq!(s.step(0,0,0x200).vector(),Some(48),"blocked retry must retain FIFO head");
        }
        "nmi_shadow"=> {
            let mut s=System::new(1);
            s.door(2).unwrap(); assert_eq!(s.step(0,0,0).vector(),Some(2));
            s.cpus[0].last_exit_hlt=true;
            s.door(48).unwrap(); assert_eq!(s.step(0,8,0x200).vector(),Some(48));
            let saved=vmx::state();
            s.door(2).unwrap(); let e=s.step(0,saved,0x200);
            assert!(!e.armed(),"NMI handler HLT has not executed IRET: nested NMI must remain blocked");
        }
        "reflect_target"=> {
            let mut s=System::new(2);
            s.reflect(14,Some(5)).unwrap();
            let fault_cpu=s.step(0,0,0x200); assert_eq!(fault_cpu.vector(),Some(14)); assert_eq!(fault_cpu.exc_code,5);
            let sibling=s.step(1,0,0x200);
            assert!(!sibling.armed(),"#PF reflected from CPU0 must not inject a code-free #PF on CPU1");
        }
        "drop_log"=> {
            let mut s=queued(&[48,49,50,51]);
            let before=LOG.lock().unwrap().iter().filter(|s|s.contains("tail drop")).count();
            for v in 52..61 {s.door(v).unwrap(); assert!(!s.step(0,1,0x200).armed());}
            assert_eq!(W17_TAIL_DROP.load(Ordering::Relaxed),9);
            let after=LOG.lock().unwrap().iter().filter(|s|s.contains("tail drop")).count();
            assert_eq!(after-before,9,"every lost vector must leave census evidence including ninth drop");
        }
        "reset_epoch"=> {
            let mut s=System::new(1);
            s.door(48).unwrap();
            assert!(!s.step(0,1,0x200).armed());
            assert_eq!(&*s.cpus[0].staged_inject_tail,&[(48,None)]);
            assert!(RESET_PRESERVES_DELIVERY,"the leg's commit path must still defer on the inject-in-flight window");
            // Seed every contract surface the transaction must
            // discard, then cut the epoch.
            s.cpus[0].staged_inject=Some(49);
            s.cpus[0].staged_inject_code=Some(5);
            s.cpus[0].staged_inject_age=3;
            s.cpus[0].reported_exception=Some((14,Some(5)));
            s.cpus[0].reported_pf_qual=Some(0xdead);
            s.cpus[0].last_exit_hlt=true;
            s.vm.irq_injection.pending_vector=Some(50);
            let (gen,census)=s.reset().unwrap();
            assert_eq!(gen,1);assert_eq!(s.vm.boot_generation,1);
            assert_eq!(s.vm.irq_injection.pending_vector,None,"reset epoch 1 retained the VM latch from epoch 0");
            assert!(s.cpus[0].staged_inject_tail.is_empty(),"reset epoch 1 retained vector 48 from epoch 0");
            assert_eq!((s.cpus[0].staged_inject,s.cpus[0].staged_inject_code),(None,None));
            assert_eq!((s.cpus[0].staged_inject_age,s.cpus[0].reported_exception,s.cpus[0].reported_pf_qual),(0,None,None));
            assert!(!s.cpus[0].last_exit_hlt);
            assert_eq!((census.pending_vector,census.staged_head,census.staged_code,census.tail_elems,census.aged_heads,census.exceptions,census.pf_quals,census.hlt_marks),(1,1,1,1,1,1,1,1),"per-surface census must count every discarded occupant");
            // A post-reset consume cannot arm a prior-epoch event.
            assert!(!s.step(0,0,0x200).armed(),"post-reset entry armed a prior-epoch event");
            // The NMI witness is dead: armed NMI -> re-latched
            // NMI -> reset -> consume refuses to deliver.
            let mut n=System::new(1);
            n.door(2).unwrap();assert_eq!(n.step(0,0,0).vector(),Some(2));
            n.door(2).unwrap();
            let (gen,_)=n.reset().unwrap();assert_eq!(gen,1);
            assert!(!n.step(0,0,0).armed(),"prior-epoch NMI survived the reset transaction");
            // Generation exhaustion refuses with no mutation.
            let mut e=System::new(1);e.vm.boot_generation=u64::MAX;e.door(48).unwrap();
            let before=(e.vm.clone(),e.cpus.clone());
            assert_eq!(e.reset().map(|(g,_)|g),Err(VmmError::VmGenerationExhausted));
            assert_eq!((e.vm,e.cpus),before);
        }
        "admit"=> {
            for model in [false,true] {for old in 0..=255 {for new in 0..=255 {
                let mut c=VcpuObject::new(model, 0); c.staged_inject=Some(old);
                assert_eq!(VmObject::inject_demotable(&c,new),new<32&&old>=32);
                assert!(VmObject::inject_occupied(&c));
                let mut v=VmObject {irq_injection:Irq {pending_vector:Some(old),inject_dest:AtomicU8::new(vm::INJECT_DEST_NONE),pending_dest:None},boot_generation:0};
                assert_eq!(v.inject_pending_demotable(new),new<32&&old>=32);
                let saved=v.clone(); assert_eq!(v.inject_interrupt(new),Err(VmmError::InjectOccupied)); assert_eq!(v,saved);
            }}}
            for old in [2,14,48] {for new in [2,14,48] {
                let mut s=System::new(2); s.door(old).unwrap();
                let before=(s.vm.clone(),s.cpus.clone());
                if new<32&&old>=32 {s.door(new).unwrap();assert_eq!(s.vm.irq_injection.pending_vector,Some(old));}
                else {assert_eq!(s.door(new),Err(VmmError::InjectOccupied));assert_eq!((s.vm,s.cpus),before);}
            }}
        }
        "symmetry"=> {
            for tail_len in 0..=4 {for old in [None,Some(2),Some(14),Some(48)] {for new in [2,14,48,49] {
                let mut a=VcpuObject::new(false, 0); a.staged_inject=old;
                for v in 48..48+tail_len {a.staged_inject_tail.push((v,None)).unwrap();}
                a.reported_exception=Some((14,Some(5))); a.staged_inject_age=7;
                let mut b=a.clone(); b.backend_state=VcpuBackendState::ModelOnly{};
                assert_eq!(VmObject::inject_interrupt_vcpu(&mut a,new),VmObject::inject_interrupt_vcpu(&mut b,new));
                b.backend_state=VcpuBackendState::Vmx{};assert_eq!(a,b);
            }}}
        }
        "ownership"=> {
            for vectors in [&[48][..],&[48,49],&[48,49,50],&[48,49,50,51]] {
                let seed=queued(vectors); unique(&seed);
                for halted in [false,true] {for intst in (0..16).chain(std::iter::once(u64::MAX)) {for f in [0,0x200] {
                    let mut s=System {vm:seed.vm.clone(),cpus:seed.cpus.clone()}; s.cpus[0].last_exit_hlt=halted;
                    let e=s.step(0,intst,f);unique(&s);
                    if e.deferred_vector.is_some() {assert!(!e.armed());}
                    for surface in [false,true] {
                        let mut c=s.cpus[0].clone();let saved=c.clone();relatch(&mut c,&e,surface);
                        if e.armed() {assert_eq!(c.staged_inject,e.inject_vector);assert_eq!(c.staged_inject_age,0);}
                        else {assert_eq!(c,saved);}
                    }
                }}}
                for incoming in [2,14,48,49,52] {
                    let mut s=System {vm:seed.vm.clone(),cpus:seed.cpus.clone()};
                    s.door(incoming).unwrap();unique(&s);s.step(0,1,0x200);unique(&s);
                }
            }
        }
        "priority_pending"=> {
            for n in 0..=3 {
                let mut s=queued(&(49..49+n).collect::<std::vec::Vec<_>>());
                s.door(48).unwrap();assert!(!s.step(0,0,0).armed());
                s.reflect(14,Some(5)).unwrap();unique(&s);
                let e=s.step(0,0,0x200);assert_eq!(e.vector(),Some(14));assert_eq!(e.exc_code,5);assert_ne!(e.intr_info&(1<<11),0);
                assert_eq!(s.vm.irq_injection.pending_vector,None);unique(&s);
            }
            let mut s=queued(&[49,50,51,52]);s.door(48).unwrap();s.reflect(14,Some(5)).unwrap();
            let e=s.step(0,0,0x200);assert_eq!(e.vector(),Some(14));assert_eq!(s.vm.irq_injection.pending_vector,Some(48));
            s.step(0,0,0x200);assert_eq!(s.vm.irq_injection.pending_vector,None);
            let mut s=System::new(1);s.door(2).unwrap();
            for _ in 0..33 {assert!(!s.step(0,8,0x200).armed());}
            assert_eq!(&*s.cpus[0].staged_inject_tail,&[(2,None)]);
            s.door(48).unwrap();assert_eq!(s.step(0,0,0x200).vector(),Some(2));
            assert_eq!(&*s.cpus[0].staged_inject_tail,&[(48,None)]);unique(&s);
        }
        "age"=> {
            for vector in [2,48] {let mut s=System::new(1);s.door(vector).unwrap();
                for age in 1..=32 {assert!(!s.step(0,if vector==2 {8} else {0},0).armed());assert_eq!(s.cpus[0].staged_inject,Some(vector));assert_eq!(s.cpus[0].staged_inject_age,age);}
                assert!(!s.step(0,if vector==2 {8} else {0},0).armed());assert_eq!(s.cpus[0].staged_inject,None);assert_eq!(s.cpus[0].staged_inject_age,0);assert_eq!(&*s.cpus[0].staged_inject_tail,&[(vector,None)]);
                assert!(!s.step(0,if vector==2 {8} else {0},0).armed());assert_eq!(s.cpus[0].staged_inject_age,1);
            }
        }
        "gate_relatch"=> {
            for halted in [false,true] {for intst in (0..16).chain(std::iter::once(u64::MAX)) {for flags in [0,0x200] {for vector in [2,14,48] {
                let mut s=System::new(1);s.cpus[0].last_exit_hlt=halted;s.reflect(vector,if vector==14 {Some(5)} else {None}).unwrap();
                let e=s.step(0,intst,flags);
                let armed=if vector==14 {true} else if vector==2 {intst&15==0} else {intst!=u64::MAX && flags!=0 && (halted || intst&7==0)};
                assert_eq!(e.armed(),armed,"vec={vector} intst={intst} hlt={halted} flags={flags}");
                if !armed {assert_eq!(e.intr_info,0);assert_eq!(e.exc_code,0);}
                assert_eq!(vmx::window(),e.deferred_ext);
                for surface in [false,true] {
                    let mut c=s.cpus[0].clone();let before=c.clone();relatch(&mut c,&e,surface);
                    if armed {assert_eq!(c.staged_inject,Some(vector));assert_eq!(c.staged_inject_age,0);assert_eq!(c.staged_inject_code,if vector==14 {Some(5)} else {None});}
                    else {assert_eq!(c,before);}
                }
                unique(&s);
            }}}}
        }
        "graph"=>graph(),
        _=>panic!("unknown scenario"),
    }
}
"##;

    #[test]
    fn defect_da1_older_tail_cannot_starve_behind_new_commits() {
        scenario("starvation");
    }

    #[test]
    fn defect_da2_running_defer_preserves_tail_fifo() {
        scenario("fifo");
    }

    #[test]
    fn defect_da3_halt_swallow_preserves_active_nmi_block() {
        scenario("nmi_shadow");
    }

    #[test]
    fn defect_da4_reflection_is_local_to_faulting_vcpu() {
        scenario("reflect_target");
    }

    #[test]
    fn defect_da5_ninth_drop_is_census_visible() {
        scenario("drop_log");
    }

    #[test]
    fn defect_da6_reset_discards_prior_epoch_delivery_state() {
        scenario("reset_epoch");
    }

    #[test]
    fn green_exhaustive_door_admission_and_refusal() {
        scenario("admit");
    }

    #[test]
    fn green_modelonly_vmx_commit_symmetry() {
        scenario("symmetry");
    }

    #[test]
    fn green_logical_ownership_and_exclusive_defer_relatch() {
        scenario("ownership");
    }

    #[test]
    fn green_exception_priority_and_pending_preservation() {
        scenario("priority_pending");
    }

    #[test]
    fn green_slot_age_bound_and_tail_repromotion() {
        scenario("age");
    }

    #[test]
    fn green_all_interruptibility_masks_and_both_relatch_surfaces() {
        scenario("gate_relatch");
    }

    #[test]
    fn green_reachable_symbolic_graph_closure() {
        scenario("graph");
    }

    #[test]
    fn green_drain_and_serialization_source_contracts() {
        let run = source("kernel/src/arch/x86_64/vmxrun.rs");
        assert!(
            run.find("let _run_gate = VMX_RUN_GATE.lock()").unwrap()
                < run.find("pending_vector.take()").unwrap()
        );
        assert!(
            run.find("if cpu != 0").unwrap()
                < run.find("let _run_gate = VMX_RUN_GATE.lock()").unwrap()
        );
        let door = source("kernel/src/cap/space.rs");
        let door = function(&door, "pub(crate) fn vm_inject_interrupt(");
        let compact: String = door.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            compact.find("letlatch=unsafe{&*latch_ptr}.lock()").unwrap()
                < compact.find("letoccupied=").unwrap()
        );
        assert!(
            door.find("if occupied").unwrap() < door.find(".inject_interrupt(vector)?").unwrap()
        );
        let leg = source("vmm_smoke/src/linux_leg.rs");
        for name in ["ioapic", "pic"] {
            let index = if name == "ioapic" { "pin" } else { "irq" };
            let marker = format!("while let Some(({index}, vec)) = {name}.peek_pending()");
            let body = function(&leg, &marker);
            assert!(body.find("vm_inject_interrupt").unwrap() < body.find("let _ =").unwrap());
            assert!(body.contains("is_err()"));
            assert!(body.contains("w15_inj_in_flight = true;"));
            assert!(body.contains("break;"));
        }
        let park = function(&leg, "if vm_inject_interrupt(vm_cptr, vec).is_ok()");
        for latch in [
            "take_nmi()",
            "take_due()",
            "take_ipi_kind()",
            "ioapic.take_pending()",
            "pic.take_pending()",
        ] {
            assert!(park.contains(latch));
        }
        assert!(function(&leg, "fn w14_deliver(").contains("lapic.msi_write(addr, data)"));
        assert!(leg.contains("if w15_inj_in_flight"));
        assert!(leg.contains("w15_inj_in_flight = false;"));
    }

    #[test]
    fn green_audit_bookkeeping_and_ascii() {
        let report = source("kernel/logs/deep-interrupt-audit/DEEP-AUDIT-INTERRUPT-DELIVERY.md");
        for id in ["F-DA-1", "F-DA-2", "F-DA-3", "F-DA-4", "F-DA-5", "F-DA-6"] {
            assert!(report.contains(id));
        }
        let lib = source("kernel/tests/r01a-host/src/lib.rs");
        assert!(lib.contains("\"r_deep_interrupt_audit\""));
        assert!(lib.contains("\"| deep-interrupt-audit |\""));
        assert!(lib.contains("pub mod r_deep_interrupt_audit;"));
        assert!(source("TRACK-U-NATIVE-USERLAND.md").contains("| deep-interrupt-audit |"));
        assert!(source(".gitignore").contains("!kernel/logs/deep-interrupt-audit/**/*.log"));
        for path in [
            "kernel/logs/deep-interrupt-audit/DEEP-AUDIT-INTERRUPT-DELIVERY.md",
            "kernel/logs/solo-integration/deep-interrupt-audit.cmd.txt",
            "kernel/tests/r01a-host/src/r_deep_interrupt_audit.rs",
        ] {
            assert!(source(path).is_ascii(), "non-ASCII: {path}");
        }
    }
}
