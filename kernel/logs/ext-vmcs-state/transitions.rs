#![allow(dead_code, unused_variables, unreachable_patterns)]
use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
static LOG: Mutex<std::vec::Vec<String>> = Mutex::new(std::vec::Vec::new());
#[macro_export]
macro_rules! serial_println { ($($a:tt)*) => { LOG.lock().unwrap().push(format!($($a)*)) }; }
mod heapless {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Vec<T, const N: usize>(std::vec::Vec<T>);
    impl<T, const N: usize> Vec<T, N> {
        pub fn new() -> Self {
            Self(std::vec::Vec::new())
        }
        pub fn push(&mut self, v: T) -> Result<(), T> {
            if self.0.len() == N {
                Err(v)
            } else {
                self.0.push(v);
                Ok(())
            }
        }
        pub fn insert(&mut self, i: usize, v: T) -> Result<(), T> {
            if self.0.len() == N {
                Err(v)
            } else {
                self.0.insert(i, v);
                Ok(())
            }
        }
        pub fn remove(&mut self, i: usize) -> T {
            self.0.remove(i)
        }
        pub fn clear(&mut self) {
            self.0.clear()
        }
    }
    impl<T, const N: usize> std::ops::Deref for Vec<T, N> {
        type Target = [T];
        fn deref(&self) -> &[T] {
            &self.0
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
enum VcpuBackendState {
    ModelOnly {},
    Vmx {},
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct VcpuObject {
    backend_state: VcpuBackendState,
    staged_inject: Option<u8>,
    staged_inject_code: Option<u32>,
    staged_inject_age: u32,
    staged_inject_tail: heapless::Vec<(u8, Option<u32>), 4>,
    reported_exception: Option<(u8, Option<u32>)>,
    last_exit_hlt: bool,
    reported_pf_qual: Option<u64>,
}
impl VcpuObject {
    fn new(model: bool) -> Self {
        Self {
            backend_state: if model {
                VcpuBackendState::ModelOnly {}
            } else {
                VcpuBackendState::Vmx {}
            },
            staged_inject: None,
            staged_inject_code: None,
            staged_inject_age: 0,
            staged_inject_tail: heapless::Vec::new(),
            reported_exception: None,
            last_exit_hlt: false,
            reported_pf_qual: None,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Irq {
    pending_vector: Option<u8>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct VmResetCensus {
    pending_vector: u32,
    staged_head: u32,
    staged_code: u32,
    tail_elems: u32,
    aged_heads: u32,
    exceptions: u32,
    pf_quals: u32,
    hlt_marks: u32,
    backend_surfaces: u32,
    backend_errors: u32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct VmObject {
    irq_injection: Irq,
    boot_generation: u64,
}
#[derive(Debug, PartialEq, Eq)]
enum VmmError {
    InjectOccupied,
    VmNotFound,
    BackendNotCompiled(&'static str),
    ProbeFailed(&'static str),
    VmBusy,
    VmGenerationExhausted,
}
fn vmx_err_to_vmm(_: (), s: &'static str) -> VmmError {
    VmmError::ProbeFailed(s)
}
mod vm {
    pub(crate) use super::VmObject;
}
struct System {
    vm: VmObject,
    cpus: std::vec::Vec<VcpuObject>,
}
impl System {
    fn new(n: usize) -> Self {
        Self {
            vm: VmObject {
                irq_injection: Irq {
                    pending_vector: None,
                },
                boot_generation: 0,
            },
            cpus: (0..n).map(|_| VcpuObject::new(false)).collect(),
        }
    }
    fn vm_object(&self, _: usize) -> Option<&VmObject> {
        Some(&self.vm)
    }
    fn vm_object_mut(&mut self, _: usize) -> Option<&mut VmObject> {
        Some(&mut self.vm)
    }
    fn step(&mut self, cpu: usize, i: u64, f: u64) -> Event {
        consume(&mut self.cpus[cpu], &mut self.vm, i, f).unwrap()
    }
    fn reflect(&mut self, v: u8, c: Option<u32>) -> Result<(), VmmError> {
        self.cpus[0].reported_exception = Some((v, c));
        self.door(v)
    }
    // W19 (vm-reset-op): the door epilogue is hand-modeled like
    // `door()`'s prologue -- the transaction CORE is the extracted
    // production body (`reset_delivery_epoch`, emitted into
    // `impl VmObject` below); the cap/right/parked-guard half lives
    // in cap::space::vm_reset and is pinned at source level.
    fn reset(&mut self) -> Result<(u64, VmResetCensus), VmmError> {
        let mut ptrs: std::vec::Vec<*mut VcpuObject> =
            self.cpus.iter_mut().map(|c| c as *mut VcpuObject).collect();
        let (gen, mut census) = self.vm.reset_delivery_epoch(ptrs.as_mut_slice())?;
        census.backend_surfaces += vmx::clear_surface() as u32;
        Ok((gen, census))
    }
}
struct Regs {
    rflags: u64,
}
struct Caps {
    int_window: bool,
}
#[derive(Debug)]
struct Event {
    intr_info: u64,
    exc_code: u64,
    inject_vector: Option<u8>,
    exc: Option<(u8, Option<u32>)>,
    deferred_vector: Option<u8>,
    deferred_ext: bool,
}
impl Event {
    fn armed(&self) -> bool {
        self.intr_info & (1 << 31) != 0
    }
    fn vector(&self) -> Option<u8> {
        self.armed().then_some((self.intr_info & 255) as u8)
    }
}
mod vmx {
    use std::cell::Cell;
    thread_local! {static INTST:Cell<u64>=const{Cell::new(0)}; static CTL:Cell<u64>=const{Cell::new(0)};}
    pub fn set(v: u64) {
        INTST.set(v);
        CTL.set(0);
    }
    pub unsafe fn vmread_field(f: u64) -> Result<u64, ()> {
        match f {
            0x4824 => {
                if INTST.get() == u64::MAX {
                    Err(())
                } else {
                    Ok(INTST.get())
                }
            }
            0x4002 => Ok(CTL.get()),
            _ => Ok(0),
        }
    }
    pub unsafe fn vmwrite_field(f: u64, v: u64) -> Result<(), ()> {
        match f {
            0x4824 => INTST.set(v),
            0x4002 => CTL.set(v),
            _ => {}
        };
        Ok(())
    }
    pub fn state() -> u64 {
        INTST.get()
    }
    pub fn window() -> bool {
        CTL.get() & 4 != 0
    }
    // W19: the mock's shared ctl cell stands in for the per-vCPU
    // entry-window arm; returns the armed-surface count.
    pub fn clear_surface() -> u64 {
        let a = if CTL.get() & 4 != 0 { 1 } else { 0 };
        CTL.set(CTL.get() & !4);
        a
    }
}
static W17_DEMOTE_DROP: AtomicU64 = AtomicU64::new(0);
static W17_DEMOTED: AtomicU64 = AtomicU64::new(0);
static W16_DEFER_SEEN: AtomicU64 = AtomicU64::new(0);
const W17_STAGED_INJECT_MAX_PARK: u32 = 32;

/// W17: starvation-fix censuses -- parked-head demotes and drops on a
/// full tail, silent tail-push drops (the named bonus), preserved
/// pending-door vectors, same-commit shadows, and the fail-closed
/// 0x4824 phantom persisting across entries. Bounded prints; the
/// counters are unbounded.
static W17_STARVE_DEMOTED: AtomicU64 = AtomicU64::new(0);
static W17_STARVE_DROP: AtomicU64 = AtomicU64::new(0);
static W17_TAIL_DROP: AtomicU64 = AtomicU64::new(0);
static W17_TAIL_DUP: AtomicU64 = AtomicU64::new(0);
static W17_RELATCH: AtomicU64 = AtomicU64::new(0);
static W17_PEND_QUEUED: AtomicU64 = AtomicU64::new(0);
static W17_PEND_KEPT: AtomicU64 = AtomicU64::new(0);
static W17_PEND_DUP: AtomicU64 = AtomicU64::new(0);
static W17_PHANTOM: AtomicU64 = AtomicU64::new(0);
/// W21 (efer-door): fold-side refusal count for guest `WRMSR` writes
/// to EFER that silicon rejects with `#GP(0)`.
static W21_EFER_GP: AtomicU64 = AtomicU64::new(0);

/// \u{a7}9.4's VMX arm \u{2014} entered with the vCPU latch held `Entered`,
/// `kick_pending` already consumed by the generic entry (a parked-kick
/// run reports `Kick` having dispatched no backend). Returns the
/// decoded `VmExit` of this entry; typed errors leave `ever_entered`
/// unwritten exactly like a refused arm (\u{a7}9.5 currency is entry-commit
/// only).
///
/// The raw-pointer params are `run()`'s own contract \u{2014} the caller is
/// the vCPU object's sole entry point and the objects resolve pinned,
/// live `CAP_SPACE`-respected lifetimes; `cpu` is the caller's logical
/// index (must be 0 \u{2014} the arm is BSP-bound; the `vmxon` session and
/// the loaded VMCS are per-BSP state). The deref sites carry their own
/// `unsafe` blocks, same as the SVM twin's plain `fn` shape.
impl VmObject {
    pub fn inject_interrupt(&mut self, vector: u8) -> Result<(), VmmError> {
        if self.irq_injection.pending_vector.is_some() {
            return Err(VmmError::InjectOccupied);
        }
        self.irq_injection.pending_vector = Some(vector);
        Ok(())
    }
    pub fn inject_pending_demotable(&self, vector: u8) -> bool {
        matches!(self.irq_injection.pending_vector, Some(pv) if vector < 32 && pv >= 32)
    }
    pub fn inject_occupied(vcpu: &VcpuObject) -> bool {
        match &vcpu.backend_state {
            VcpuBackendState::ModelOnly { .. } => vcpu.staged_inject.is_some(),
            #[cfg(feature = "hypervisor-svm")]
            VcpuBackendState::Svm { vmcb, .. } => {
                let v_irq = 1u32 << 8;
                vmcb.read_int_control()
                    .map(|ctl| ctl & v_irq != 0)
                    .unwrap_or(true)
            }
            #[cfg(feature = "hypervisor-vmx")]
            VcpuBackendState::Vmx { .. } => vcpu.staged_inject.is_some(),
            #[allow(unreachable_patterns)]
            _ => false,
        }
    }
    pub fn inject_demotable(vcpu: &VcpuObject, vector: u8) -> bool {
        if vector >= 32 {
            return false;
        }
        match &vcpu.backend_state {
            VcpuBackendState::ModelOnly { .. } => {
                matches!(vcpu.staged_inject, Some(v) if v >= 32)
            }
            #[cfg(feature = "hypervisor-svm")]
            VcpuBackendState::Svm { .. } => false,
            #[cfg(feature = "hypervisor-vmx")]
            VcpuBackendState::Vmx { .. } => {
                matches!(vcpu.staged_inject, Some(v) if v >= 32)
            }
            #[allow(unreachable_patterns)]
            _ => false,
        }
    }
    pub fn inject_interrupt_vcpu(vcpu: &mut VcpuObject, vector: u8) -> Result<(), VmmError> {
        match &mut vcpu.backend_state {
            VcpuBackendState::ModelOnly { .. } => {
                // W16 union (merge pf-delivery x corr-nohz-broadcast): an
                // occupied slot still refuses visibly (F-W16NB-REV-1 --
                // the cap door's occupancy pre-pass refuses before this
                // arm ever sees it, so the collision class the pf tail
                // queue absorbed is refused upstream); a free slot
                // stages the vector WITH its error code paired
                // (F-pf: `reported_exception` matching the vector rides
                // `staged_inject_code`, so a queued reflect's code
                // survives interleaved non-Exception exits).
                let code = match vcpu.reported_exception {
                    Some((v, c)) if v == vector => c,
                    _ => None,
                };
                // W17 (inject-starvation): an exception-class commit
                // demotes a parked ext-int head to the tail -- the
                // `inject_demotable` pre-pass already admits this
                // shape; the demote itself rides the same queue a
                // consume-side defer uses, and a full tail drops the
                // ext-int with census rather than the exception.
                // F-W16PF-REV-7: a tail already holding the vector
                // absorbs the demote -- the same vector never lives
                // twice.
                if let Some(staged) = vcpu.staged_inject {
                    if vector < 32 && staged >= 32 {
                        if vcpu.staged_inject_tail.iter().any(|(v, _)| *v == staged) {
                            let n = W17_TAIL_DUP.fetch_add(1, Ordering::Relaxed);
                            if n < 8 {
                                crate::serial_println!("[HYP] w17 tail dup vec={:#x}", staged);
                            }
                        } else {
                            let demoted = (staged, vcpu.staged_inject_code.take());
                            // corr-deep-audit (F-DA-2): the demote
                            // keeps the parked head's tail ordinal --
                            // age > 0 marks the selected oldest (it
                            // predates every queued element), so it
                            // re-takes the front; a fresh commit at
                            // age 0 appends at the end, its true
                            // position.
                            let demote_ok = if vcpu.staged_inject_age > 0 {
                                vcpu.staged_inject_tail.insert(0, demoted).is_ok()
                            } else {
                                vcpu.staged_inject_tail.push(demoted).is_ok()
                            };
                            if !demote_ok {
                                let n = W17_DEMOTE_DROP.fetch_add(1, Ordering::Relaxed);
                                if n < 8 {
                                    crate::serial_println!(
                                        "[HYP] w17 demote drop vec={:#x}",
                                        staged
                                    );
                                } else if n % 8 == 0 {
                                    crate::serial_println!(
                                        "[HYP] w17 demote drop vec={:#x} n={}",
                                        staged,
                                        n + 1
                                    );
                                }
                            } else {
                                let n = W17_DEMOTED.fetch_add(1, Ordering::Relaxed);
                                if n < 8 {
                                    crate::serial_println!(
                                        "[HYP] w17 demote vec={:#x} exc={:#x}",
                                        staged,
                                        vector
                                    );
                                }
                            }
                        }
                        vcpu.staged_inject = None;
                    }
                }
                if vcpu.staged_inject.is_some() {
                    return Err(VmmError::InjectOccupied);
                }
                // F-W16PF-REV-7: the door's occupancy read never
                // inspects the tail -- a queued copy of this vector
                // would live twice after this commit stages it.
                // The fresh commit supersedes the queued copy.
                if let Some(pos) = vcpu
                    .staged_inject_tail
                    .iter()
                    .position(|(v, _)| *v == vector)
                {
                    let _ = vcpu.staged_inject_tail.remove(pos);
                    let n = W17_TAIL_DUP.fetch_add(1, Ordering::Relaxed);
                    if n < 8 {
                        crate::serial_println!("[HYP] w17 tail dup vec={:#x}", vector);
                    }
                }
                vcpu.staged_inject = Some(vector);
                vcpu.staged_inject_code = code;
                vcpu.staged_inject_age = 0;
                Ok(())
            }
            #[cfg(feature = "hypervisor-svm")]
            VcpuBackendState::Svm { vmcb, .. } => {
                // Vector goes to the dedicated `int_vector` field; INT_CTL
                // only carries V_IRQ (bit 8).  INT_CTL[7:0] is V_TPR, not
                // the vector (R0.5 2.4). A still-armed V_IRQ is the SVM
                // arm's occupied slot; a failed read counts as occupied
                // (fail closed rather than clobber on a phantom free).
                let v_irq = 1u32 << 8;
                let armed = vmcb
                    .read_int_control()
                    .map(|ctl| ctl & v_irq != 0)
                    .unwrap_or(true);
                if armed {
                    return Err(VmmError::InjectOccupied);
                }
                vmcb.set_int_vector(vector as u32)
                    .map_err(|_| VmmError::InvalidVector)?;
                vmcb.set_int_control(v_irq)
                    .map_err(|_| VmmError::InvalidVector)?;
                Ok(())
            }
            // VMCS entry-intr-info is written at vmlaunch (A3); the VMCS
            // cannot be `vmwrite`-d without a loaded session.
            #[cfg(feature = "hypervisor-vmx")]
            VcpuBackendState::Vmx { .. } => {
                // W16 union (merge pf-delivery x corr-nohz-broadcast): an
                // occupied slot still refuses visibly (F-W16NB-REV-1 --
                // the cap door's occupancy pre-pass refuses before this
                // arm ever sees it, so the collision class the pf tail
                // queue absorbed is refused upstream); a free slot
                // stages the vector WITH its error code paired
                // (F-pf: `reported_exception` matching the vector rides
                // `staged_inject_code`, so a queued reflect's code
                // survives interleaved non-Exception exits).
                let code = match vcpu.reported_exception {
                    Some((v, c)) if v == vector => c,
                    _ => None,
                };
                // W17 (inject-starvation): an exception-class commit
                // demotes a parked ext-int head to the tail -- the
                // `inject_demotable` pre-pass already admits this
                // shape; the demote itself rides the same queue a
                // consume-side defer uses, and a full tail drops the
                // ext-int with census rather than the exception.
                // F-W16PF-REV-7: a tail already holding the vector
                // absorbs the demote -- the same vector never lives
                // twice.
                if let Some(staged) = vcpu.staged_inject {
                    if vector < 32 && staged >= 32 {
                        if vcpu.staged_inject_tail.iter().any(|(v, _)| *v == staged) {
                            let n = W17_TAIL_DUP.fetch_add(1, Ordering::Relaxed);
                            if n < 8 {
                                crate::serial_println!("[HYP] w17 tail dup vec={:#x}", staged);
                            }
                        } else {
                            let demoted = (staged, vcpu.staged_inject_code.take());
                            // corr-deep-audit (F-DA-2): the demote
                            // keeps the parked head's tail ordinal --
                            // age > 0 marks the selected oldest (it
                            // predates every queued element), so it
                            // re-takes the front; a fresh commit at
                            // age 0 appends at the end, its true
                            // position.
                            let demote_ok = if vcpu.staged_inject_age > 0 {
                                vcpu.staged_inject_tail.insert(0, demoted).is_ok()
                            } else {
                                vcpu.staged_inject_tail.push(demoted).is_ok()
                            };
                            if !demote_ok {
                                let n = W17_DEMOTE_DROP.fetch_add(1, Ordering::Relaxed);
                                if n < 8 {
                                    crate::serial_println!(
                                        "[HYP] w17 demote drop vec={:#x}",
                                        staged
                                    );
                                } else if n % 8 == 0 {
                                    crate::serial_println!(
                                        "[HYP] w17 demote drop vec={:#x} n={}",
                                        staged,
                                        n + 1
                                    );
                                }
                            } else {
                                let n = W17_DEMOTED.fetch_add(1, Ordering::Relaxed);
                                if n < 8 {
                                    crate::serial_println!(
                                        "[HYP] w17 demote vec={:#x} exc={:#x}",
                                        staged,
                                        vector
                                    );
                                }
                            }
                        }
                        vcpu.staged_inject = None;
                    }
                }
                if vcpu.staged_inject.is_some() {
                    return Err(VmmError::InjectOccupied);
                }
                // F-W16PF-REV-7: the door's occupancy read never
                // inspects the tail -- a queued copy of this vector
                // would live twice after this commit stages it.
                // The fresh commit supersedes the queued copy.
                if let Some(pos) = vcpu
                    .staged_inject_tail
                    .iter()
                    .position(|(v, _)| *v == vector)
                {
                    let _ = vcpu.staged_inject_tail.remove(pos);
                    let n = W17_TAIL_DUP.fetch_add(1, Ordering::Relaxed);
                    if n < 8 {
                        crate::serial_println!("[HYP] w17 tail dup vec={:#x}", vector);
                    }
                }
                vcpu.staged_inject = Some(vector);
                vcpu.staged_inject_code = code;
                vcpu.staged_inject_age = 0;
                Ok(())
            }
            #[allow(unreachable_patterns)]
            _ => Err(VmmError::BackendNotCompiled("no vcpu backend compiled")),
        }
    }
    pub fn reset_delivery_epoch(
        &mut self,
        latched: &mut [*mut VcpuObject],
    ) -> Result<(u64, VmResetCensus), VmmError> {
        let next = self
            .boot_generation
            .checked_add(1)
            .ok_or(VmmError::VmGenerationExhausted)?;
        let mut census = VmResetCensus::default();
        if self.irq_injection.pending_vector.take().is_some() {
            census.pending_vector = 1;
        }
        for vcpu_ptr in latched.iter_mut() {
            // SAFETY: same contract as `inject_interrupt_vcpu` -- the
            // door hands out raw pointers only while holding the
            // target vCPU's latch, and the populated-table set cannot
            // alias (each vCPU id appears once).
            let vcpu = unsafe { &mut **vcpu_ptr };
            if vcpu.staged_inject.take().is_some() {
                census.staged_head += 1;
            }
            if vcpu.staged_inject_code.take().is_some() {
                census.staged_code += 1;
            }
            census.tail_elems += vcpu.staged_inject_tail.len() as u32;
            vcpu.staged_inject_tail.clear();
            if vcpu.staged_inject_age != 0 {
                census.aged_heads += 1;
            }
            vcpu.staged_inject_age = 0;
            if vcpu.reported_exception.take().is_some() {
                census.exceptions += 1;
            }
            if vcpu.reported_pf_qual.take().is_some() {
                census.pf_quals += 1;
            }
            if vcpu.last_exit_hlt {
                census.hlt_marks += 1;
            }
            vcpu.last_exit_hlt = false;
        }
        self.boot_generation = next;
        Ok((next, census))
    }
}
impl System {
    fn door(&mut self, vector: u8) -> Result<(), VmmError> {
        let vm_id = 0;
        let mut latched: std::vec::Vec<_> = self
            .cpus
            .iter_mut()
            .map(|c| (c as *mut VcpuObject, ()))
            .collect();
        let pending_demotable = self
            .vm_object(vm_id)
            .map(|vm| vm.inject_pending_demotable(vector))
            .unwrap_or(false);
        let occupied = self
            .vm_object(vm_id)
            .map(|vm| vm.irq_injection.pending_vector.is_some() && !pending_demotable)
            .unwrap_or(false)
            || latched.iter().any(|(vcpu_ptr, _latch)| unsafe {
                // W17 (inject-starvation): exception priority -- an
                // exception-class commit (vector <32) passes a staged
                // ext-int head, which it demotes to the tail inside
                // `inject_interrupt_vcpu`; every other occupancy
                // still refuses visibly (F-W16NB-REV-1).
                vm::VmObject::inject_occupied(&**vcpu_ptr)
                    && !vm::VmObject::inject_demotable(&**vcpu_ptr, vector)
            });
        if occupied {
            return Err(VmmError::InjectOccupied);
        }

        if !pending_demotable {
            self.vm_object_mut(vm_id)
                .ok_or(VmmError::VmNotFound)?
                .inject_interrupt(vector)?;
        }

        // corr-deep-audit-2 (F-DA-4): a committed vector <32 that at
        // least one live vCPU reported is a synchronous reflection --
        // it belongs to the faulting context, not to every latched
        // vCPU. Stage it on each reporter (each still draws its own
        // error code inside `inject_interrupt_vcpu`); a sibling that
        // never faulted keeps its own instruction stream instead of
        // receiving a code-free copy of the fault. A <32 commit no
        // vCPU reported -- a host-driven NMI/exception -- keeps the
        // external broadcast policy, and every >=32 commit is a
        // broadcast by definition. The shared latch still shadows the
        // commit for occupancy; the run arms keep it off siblings
        // that carry no staged copy.
        let reflection_targeted = vector < 32
            && latched.iter().any(|(vcpu_ptr, _latch)| unsafe {
                matches!(
                    (**vcpu_ptr).reported_exception,
                    Some((reported, _)) if reported == vector
                )
            });
        for (vcpu_ptr, _latch) in latched.iter_mut() {
            let vcpu = unsafe { &mut **vcpu_ptr };
            if reflection_targeted
                && !matches!(
                    vcpu.reported_exception,
                    Some((reported, _)) if reported == vector
                )
            {
                continue;
            }
            vm::VmObject::inject_interrupt_vcpu(vcpu, vector)?;
        }
        Ok(())
    }
}
fn consume(
    vcpu: &mut VcpuObject,
    vm: &mut VmObject,
    intst: u64,
    flags: u64,
) -> Result<Event, VmmError> {
    vmx::set(intst);
    let vcpu = vcpu as *mut VcpuObject;
    let vm = vm as *mut VmObject;
    let regs = Regs { rflags: flags };
    let caps = Caps { int_window: true };
    let (inject_vector, exc, staged_slot) = unsafe {
        let staged = (*vcpu).staged_inject.take();
        let mut head_code = if staged.is_some() {
            (*vcpu).staged_inject_code.take()
        } else {
            None
        };
        // corr-deep-audit-2 (F-DA-4): the Vm latch shadows a
        // commit, it is not a second event -- every live vCPU the
        // door committed to already holds the same staged copy, so
        // the first consume clears the latch as the counted dup.
        // A synchronous commit (<32) the door targeted at a
        // REPORTING sibling is not this vCPU's event: it staged
        // nothing here and this vCPU reported no matching vector.
        // Taking the latch arms a code-free exception on the wrong
        // instruction stream AND destroys the faulting vCPU's
        // shadow -- leave it latched for its owner's consume, which
        // still coalesces it verbatim.
        let pending = match (*vm).irq_injection.pending_vector {
            Some(pv)
                if pv < 32
                    && staged != Some(pv)
                    && !matches!(
                        (*vcpu).reported_exception,
                        Some((reported, _)) if reported == pv
                    ) =>
            {
                None
            }
            _ => (*vm).irq_injection.pending_vector.take(),
        };
        let mut head = staged.or(pending);
        // W17 (inject-starvation): the `or` above eats `pending`
        // whenever a staged head exists -- while a deferred vector
        // parks the slot, a VM-door inject (the LAPIC tick's `w10
        // inject` commit) latches `pending_vector` and dies silently
        // at this take. A pending equal to the staged vector is the
        // same commit's shadow (the door writes both) and rides it;
        // any other value is a real second inject -- queue it behind
        // the staged head, or restore the latch when the tail cannot
        // take it. It is never dropped uncounted.
        if let Some(pv) = pending {
            if let Some(sv) = staged {
                if sv != pv {
                    // F-W16PF-REV-7: the same vector never lives
                    // twice -- a tail already holding pv absorbs
                    // this latch (dup census), else it queues.
                    if (*vcpu).staged_inject_tail.iter().any(|(v, _)| *v == pv) {
                        let n = W17_TAIL_DUP.fetch_add(1, Ordering::Relaxed);
                        if n < 8 {
                            crate::serial_println!("[HYP] w17 tail dup vec={:#x}", pv);
                        }
                    } else if (*vcpu).staged_inject_tail.push((pv, None)).is_err() {
                        (*vm).irq_injection.pending_vector = Some(pv);
                        let n = W17_PEND_KEPT.fetch_add(1, Ordering::Relaxed);
                        if n < 8 {
                            crate::serial_println!("[HYP] w17 pend keep vec={:#x}", pv);
                        }
                    } else {
                        let n = W17_PEND_QUEUED.fetch_add(1, Ordering::Relaxed);
                        if n < 8 {
                            crate::serial_println!("[HYP] w17 pend queued vec={:#x}", pv);
                        }
                    }
                } else {
                    W17_PEND_DUP.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
        // corr-deep-audit (F-DA-1): an eligible older tail event must
        // compete ahead of a fresh commit. A head taken from the staged
        // slot at age 0 -- or a latched pending head, whose door was
        // the last successful commit -- is always the youngest
        // undelivered vector: the door refuses behind an occupied
        // slot, so nothing queued here can postdate it. It therefore
        // appends at the tail end (its true FIFO position) while the
        // oldest queued element takes this entry. A reparked head
        // (age > 0) was already the selected oldest and does not
        // rotate; a <32 head keeps class priority in the block below.
        if let Some(h) = head {
            let fresh = staged.map_or(true, |_| (*vcpu).staged_inject_age == 0);
            if h >= 32 && fresh {
                if let Some(next) = (*vcpu).staged_inject_tail.first().copied() {
                    let _ = (*vcpu).staged_inject_tail.remove(0);
                    if (*vcpu).staged_inject_tail.push((h, None)).is_err() {
                        let n = W17_TAIL_DROP.fetch_add(1, Ordering::Relaxed);
                        if n < 8 {
                            crate::serial_println!("[HYP] w17 tail drop vec={:#x}", h);
                        } else if n % 8 == 0 {
                            crate::serial_println!("[HYP] w17 tail drop vec={:#x} n={}", h, n + 1);
                        }
                    }
                    head = Some(next.0);
                    head_code = next.1;
                }
            }
        }
        if head.is_none() {
            if let Some(next) = (*vcpu).staged_inject_tail.first().copied() {
                let _ = (*vcpu).staged_inject_tail.remove(0);
                head = Some(next.0);
                head_code = next.1;
            }
        }
        if let Some(h) = head {
            if h >= 32 {
                if let Some(pos) = (*vcpu).staged_inject_tail.iter().position(|(v, _)| *v < 32) {
                    let ahead = (*vcpu).staged_inject_tail.remove(pos);
                    let _ = (*vcpu).staged_inject_tail.insert(0, (h, None));
                    head = Some(ahead.0);
                    head_code = ahead.1;
                }
            }
        }
        // The error-code pairing survives while its vector is still
        // queued: `reported_exception` is only consumed when it will
        // actually be paired this entry -- a queued reflect's code
        // rides the tail element itself (an interleaved non-Exception
        // exit clears the report), so a deferred #PF still arrives
        // with the error-code bit VM-entry requires.
        let exc = match ((*vcpu).reported_exception, head) {
            (Some((v, _)), Some(hv)) if v == hv => (*vcpu).reported_exception.take(),
            _ => None,
        }
        .or_else(|| head.map(|hv| (hv, head_code)));
        (head, exc, staged)
    };
    // W16 (nohz-broadcast): VM-entry rejects a vectoring event while
    // guest interruptibility blocks it -- the rejection is the guest
    // non-register-state check at SDM Vol.3C 26.3.1.5 (26.6.1 defines
    // the interruptibility-state field's semantics). Every committed
    // wake into the parked guest's `sti; hlt` shadow was a
    // reason-0x8000_0021 entry-fail, the `take()` above dropped the
    // vector, and the halt re-armed: the lane's verbatim bound. The
    // door now keeps an undeliverable inject staged instead -- no
    // entry event is written, and CPU_BASED bit 2 (the
    // interrupt-window exit) is armed so the vCPU exits at its first
    // interruptible boundary; the next entry then carries the vector
    // through the same single inject path. Deliverability per the
    // 26.3.1.5 bullets: an external interrupt needs bits[1:0] clear
    // plus RFLAGS.IF, an NMI needs bits 1 and 3 clear, a hardware
    // exception needs no bits; the mask `intst & 0b0111 == 0` applies
    // bits[2:0] to every type as an intentional superset -- an
    // over-block only defers the vector a boundary, never loses it.
    // A platform folding the window bit off keeps the staged latch --
    // the vector then waits at the next deliverable exit rather than
    // dying in the entry-fail image.
    let mut deferred_vector = None;
    let mut deferred_ext = false;
    let (intr_info, exc_code) = match inject_vector {
        Some(vector) => {
            // Bits[10:8] carry the VM-entry event type: 0 external,
            // 2 NMI, 3 hardware-exception. Vectors 0-31 are
            // architecturally exception space \u{2014} no OS sources an
            // external interrupt there \u{2014} so a leg reflecting a trapped
            // guest fault (the w9 deadly-exception bitmap exits it
            // here) encodes HW-exception; vector 2 stays NMI (not
            // IF-maskable \u{2014} a guest parked IF=0 awaiting an ICR
            // self-NMI would deadlock under ext-int staging).
            let ty = if vector == 2 {
                2u64
            } else if vector < 32 {
                3
            } else {
                0
            };
            let code = exc.and_then(|(v, c)| if v == vector { c } else { None });
            // W16 union (merge pf-delivery x corr-nohz-broadcast): three
            // shapes preserved.
            //   ext-int: pf's halt-swallow (a halted `sti;hlt` site reads a
            //     stale block-by-STI shadow that swallows the wake; clear
            //     it, and only on a good read -- u64::MAX is the
            //     F-W16NB-REV-3 fail-closed value, never a real shadow to
            //     clear), then the nohz deliverability gate (clean
            //     interruptibility + RFLAGS.IF). A running guest's real
            //     block re-queues on the pf tail for the next consume
            //     pass (window-exit armed to pull the boundary exit
            //     forward); a still-blocked halted guest takes the nohz
            //     staged park instead. Both defer channels are exclusive
            //     -- a vector never lives in two places.
            //   NMI: not IF-maskable, but blocked-by-NMI defers -- staged
            //     UNARMED (the window exit certifies ext-int readiness
            //     only, F-W16NB-REV-2).
            //   exceptions: pf's unconditional delivery with the SDM
            //     26.2.1.3 code pairing (event injection of a hardware
            //     exception is not interruptibility-blocked; bit11 rides
            //     `code.is_some()`).
            if ty == 0 {
                // VMCS_GUEST_INTERRUPTIBILITY = 0x4824 (module-private in
                // vmx.rs); RFLAGS rides the regs image already applied.
                // F-W16NB-REV-3: the read fails CLOSED -- u64::MAX has
                // every block bit set, so a phantom read defers.
                let guest_intst = unsafe { vmx::vmread_field(0x4824) }.unwrap_or(u64::MAX);
                if guest_intst == u64::MAX {
                    // W17: the fail-closed phantom persisted across an
                    // entry -- every block bit set, never deliverable,
                    // and correctly never window-armed (bit2 is set in
                    // MAX, so `deferred_ext` refuses the arm below).
                    let n = W17_PHANTOM.fetch_add(1, Ordering::Relaxed);
                    if n < 8 {
                        crate::serial_println!("[HYP] w17 phantom vec={:#x}", vector);
                    }
                }
                // W16 (pf-delivery): the halted edge comes from the
                // recorded exit kind -- the VMCS activity field reads
                // ACTIVE after a HLT exit, so 0x4826 cannot tell a parked
                // guest.
                let halted = unsafe { (*vcpu).last_exit_hlt };
                let mut intst = guest_intst;
                if halted && guest_intst & 0xf != 0 {
                    // W16 (pf-delivery) halt-swallow: a halted `sti;hlt`
                    // site reports a stale block-by-STI shadow that
                    // swallows the wake -- clear it. Only a real shadow
                    // clears: u64::MAX is the fail-closed phantom, not a
                    // block state to lift (acting on it would fabricate
                    // a deliverable image).
                    // corr-deep-audit-2 (F-DA-3): the clear covers the
                    // stale instruction shadows (STI/MOV-SS) plus the
                    // legacy SMI-block bit, NOT blocking-by-NMI -- bit3
                    // is the architectural mark that an NMI handler is
                    // in flight, and only the handler's own IRET
                    // releases it (SDM Vol.3C: blocking by NMI). A
                    // halted NMI-handler's wake must leave bit3 armed
                    // or a second NMI nests inside the first.
                    if guest_intst != u64::MAX {
                        unsafe {
                            let _ = vmx::vmwrite_field(0x4824, guest_intst & !0x7);
                        }
                        intst = guest_intst & !0x7;
                    }
                }
                // corr-nohz deliverability gate (SDM 26.6.1 superset):
                // clean interruptibility bits + RFLAGS.IF.
                let deliverable = intst & 0b0111 == 0 && regs.rflags & 0x200 != 0;
                if deliverable {
                    ((vector as u64) | (ty << 8) | (1u64 << 31), 0)
                } else if !halted && guest_intst & 0xf != 0 {
                    // W16 (pf-delivery): a running guest's real block
                    // re-queues to the tail -- the consume pass promotes
                    // it at the next entry, and the window-exit arm pulls
                    // that boundary exit forward. The tail and the staged
                    // park are exclusive defer channels -- a vector never
                    // lives in two places.
                    unsafe {
                        // F-W16PF-REV-7: the same vector never lives
                        // twice in the tail -- a copy already queued
                        // absorbs this requeue (dup census). And a
                        // tail push that still silently drops on a
                        // full Vec<_,4> is now counted (the bound
                        // stays a named follow-up).
                        if (*vcpu).staged_inject_tail.iter().any(|(v, _)| *v == vector) {
                            let n = W17_TAIL_DUP.fetch_add(1, Ordering::Relaxed);
                            if n < 8 {
                                crate::serial_println!("[HYP] w17 tail dup vec={:#x}", vector);
                            }
                        } else if (&(*vcpu).staged_inject_tail).is_empty() {
                            if (*vcpu).staged_inject_tail.push((vector, None)).is_err() {
                                let n = W17_TAIL_DROP.fetch_add(1, Ordering::Relaxed);
                                if n < 8 {
                                    crate::serial_println!("[HYP] w17 tail drop vec={:#x}", vector);
                                }
                            }
                        // corr-deep-audit (F-DA-2): a blocked retry
                        // keeps its tail ordinal -- re-insert at
                        // index 0, the slot a tail-origin head just
                        // vacated (a reparked or pending head equally
                        // predates the queued elements). A full tail
                        // here can only hold the rotate path's
                        // appended fresh commit -- the youngest -- so
                        // it takes the loss with census and the retry
                        // re-takes its place.
                        } else if (*vcpu)
                            .staged_inject_tail
                            .insert(0, (vector, None))
                            .is_err()
                        {
                            let lost = (*vcpu)
                                .staged_inject_tail
                                .remove((&(*vcpu).staged_inject_tail).len() - 1);
                            let n = W17_TAIL_DROP.fetch_add(1, Ordering::Relaxed);
                            if n < 8 {
                                crate::serial_println!("[HYP] w17 tail drop vec={:#x}", lost.0);
                            } else if n % 8 == 0 {
                                crate::serial_println!(
                                    "[HYP] w17 tail drop vec={:#x} n={}",
                                    lost.0,
                                    n + 1
                                );
                            }
                            let _ = (*vcpu).staged_inject_tail.insert(0, (vector, None));
                        }
                    }
                    deferred_ext = ty == 0 && intst & 0b0100 == 0;
                    static W16_DEFERRED: core::sync::atomic::AtomicU64 =
                        core::sync::atomic::AtomicU64::new(0);
                    let n = W16_DEFERRED.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
                    if n < 400 {
                        crate::serial_println!(
                            "[HYP] w16 def vec={:#x} intst={:#x} hlt={} rip={:#x}",
                            vector,
                            intst,
                            halted as u64,
                            unsafe { vmx::vmread_field(0x681E) }.unwrap_or(0)
                        );
                    }
                    (0, 0)
                } else {
                    // nohz park slot: halted-and-still-blocked (a `cli;hlt`
                    // class guest), a running guest masked on IF alone, or
                    // the fail-closed phantom -- stage the vector and arm
                    // the window on the same SDM rule.
                    deferred_ext = ty == 0 && intst & 0b0100 == 0;
                    deferred_vector = Some(vector);
                    (0, 0)
                }
            } else if ty == 2 {
                // NMI: not IF-maskable, but a blocked-by-NMI shadow defers
                // -- staged UNARMED (the window exit certifies ext-int
                // readiness only, F-W16NB-REV-2).
                let intst = unsafe { vmx::vmread_field(0x4824) }.unwrap_or(u64::MAX);
                if intst == u64::MAX {
                    // W17: same fail-closed phantom, NMI arm.
                    let n = W17_PHANTOM.fetch_add(1, Ordering::Relaxed);
                    if n < 8 {
                        crate::serial_println!("[HYP] w17 phantom vec={:#x}", vector);
                    }
                }
                if intst & 0b1111 != 0 {
                    deferred_vector = Some(vector);
                    (0, 0)
                } else {
                    ((vector as u64) | (ty << 8) | (1u64 << 31), 0)
                }
            } else {
                (
                    (vector as u64)
                        | (ty << 8)
                        | (((ty == 3 && code.is_some()) as u64) << 11)
                        | (1u64 << 31),
                    code.map_or(0, u64::from),
                )
            }
        }
        None => (0, 0),
    };
    if deferred_vector.is_some() {
        unsafe {
            // W17 (inject-starvation): a parked vector that survives a
            // bounded number of consume passes without landing demotes
            // to `staged_inject_tail` -- the single slot frees so a
            // mandatory exception reflect or a fresh door inject can
            // stage, and the demoted vector re-competes through the
            // consume path's own priority rules. A different vector's
            // park restarts the count; a full tail drops the vector
            // with census rather than re-parking it forever.
            let age = if deferred_vector == staged_slot {
                (*vcpu).staged_inject_age.saturating_add(1)
            } else {
                1
            };
            if age <= W17_STAGED_INJECT_MAX_PARK {
                (*vcpu).staged_inject = deferred_vector;
                (*vcpu).staged_inject_age = age;
                if exc.is_some() {
                    (*vcpu).reported_exception = exc;
                }
            } else if (*vcpu)
                .staged_inject_tail
                .iter()
                .any(|(v, _)| Some(*v) == deferred_vector)
            {
                // F-W16PF-REV-7: a copy already queued absorbs the
                // demote -- the slot frees either way.
                (*vcpu).staged_inject_age = 0;
                let n = W17_TAIL_DUP.fetch_add(1, Ordering::Relaxed);
                if n < 8 {
                    crate::serial_println!(
                        "[HYP] w17 tail dup vec={:#x}",
                        deferred_vector.unwrap_or(0)
                    );
                }
            } else {
                // corr-deep-audit (F-DA-2): the demote keeps the
                // parked head's tail ordinal -- it was the selected
                // oldest (the tail froze while it parked: doors
                // refuse behind the occupied slot), so it re-takes
                // the front rather than rotating behind the elements
                // it predates. An empty tail's index 0 is its end.
                let queued = if (&(*vcpu).staged_inject_tail).is_empty() {
                    (*vcpu)
                        .staged_inject_tail
                        .push((deferred_vector.unwrap_or(0), None))
                        .is_ok()
                } else {
                    (*vcpu)
                        .staged_inject_tail
                        .insert(0, (deferred_vector.unwrap_or(0), None))
                        .is_ok()
                };
                if queued {
                    (*vcpu).staged_inject_age = 0;
                    let n = W17_STARVE_DEMOTED.fetch_add(1, Ordering::Relaxed);
                    if n < 8 {
                        crate::serial_println!(
                            "[HYP] w17 demote vec={:#x} age={}",
                            deferred_vector.unwrap_or(0),
                            age
                        );
                    }
                } else {
                    (*vcpu).staged_inject_age = 0;
                    let n = W17_STARVE_DROP.fetch_add(1, Ordering::Relaxed);
                    if n < 8 {
                        crate::serial_println!(
                            "[HYP] w17 starve drop vec={:#x}",
                            deferred_vector.unwrap_or(0)
                        );
                    } else if n % 8 == 0 {
                        crate::serial_println!(
                            "[HYP] w17 starve drop vec={:#x} n={}",
                            deferred_vector.unwrap_or(0),
                            n + 1
                        );
                    }
                }
            }
        }
        let n = W16_DEFER_SEEN.fetch_add(1, Ordering::Relaxed);
        if n < 8 {
            crate::serial_println!(
                "[HYP] w16 inject defer vec={:#x} window={}",
                deferred_vector.unwrap_or(0),
                caps.int_window
            );
        }
    }
    // VMCS_CTRL_CPU_BASED = 0x4002; the interrupt-window arm lives in
    // bit 2. `configure_vmcs_execution_controls` rewrote the field
    // this run, so the arm is per-entry: set only while a deferred
    // EXTERNAL interrupt waits (F-W16NB-REV-2 -- the exit certifies
    // exactly ext-int readiness), clear otherwise. The capability
    // fold decides whether the bit is writable at all.
    // F-W16NB-REV-3: a failed controls read skips the RMW entirely --
    // building `want` on a phantom zero would wipe every other
    // CPU_BASED bit.
    if caps.int_window {
        // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
        if let Ok(proc) = unsafe { vmx::vmread_field(0x4002) } {
            let want = if deferred_ext {
                proc | 0b100
            } else {
                proc & !0b100u64
            };
            if want != proc {
                // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
                unsafe { vmx::vmwrite_field(0x4002, want) }
                    .map_err(|e| vmx_err_to_vmm(e, "cpu-based window arm failed"))?;
            }
        }
    }
    // VMCS_CTRL_VM_ENTRY_INTR_INFO = 0x4016 and
    // VM_ENTRY_EXCEPTION_ERROR_CODE = 0x4018 (module-private in vmx.rs).
    // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
    unsafe {
        vmx::vmwrite_field(0x4016, intr_info)
            .map_err(|e| vmx_err_to_vmm(e, "entry intr info failed"))?;
        vmx::vmwrite_field(0x4018, exc_code)
            .map_err(|e| vmx_err_to_vmm(e, "entry exc error code failed"))?;
    }
    Ok(Event {
        intr_info,
        exc_code,
        inject_vector,
        exc,
        deferred_vector,
        deferred_ext,
    })
}
fn relatch(vcpu: &mut VcpuObject, event: &Event, reason_surface: bool) {
    let vcpu = vcpu as *mut VcpuObject;
    let intr_info = event.intr_info;
    let inject_vector = event.inject_vector;
    let exc = event.exc;
    let entry_failed = true;
    if reason_surface {
        if entry_failed && intr_info & (1u64 << 31) != 0 {
            unsafe {
                (*vcpu).staged_inject = inject_vector;
                (*vcpu).staged_inject_code =
                    exc.and_then(|(v, c)| if Some(v) == inject_vector { c } else { None });
                (*vcpu).staged_inject_age = 0;
            }
            let n = W17_RELATCH.fetch_add(1, Ordering::Relaxed);
            if n < 8 {
                crate::serial_println!("[HYP] w17 relatch vec={:#x}", intr_info & 0xff);
            }
        }
    } else {
        if intr_info & (1u64 << 31) != 0 {
            unsafe {
                (*vcpu).staged_inject = inject_vector;
                (*vcpu).staged_inject_code =
                    exc.and_then(|(v, c)| if Some(v) == inject_vector { c } else { None });
                (*vcpu).staged_inject_age = 0;
            }
            let n = W17_RELATCH.fetch_add(1, Ordering::Relaxed);
            if n < 8 {
                crate::serial_println!("[HYP] w17 relatch vec={:#x}", intr_info & 0xff);
            }
        }
    }
}
mod consumer {
    pub fn cpuid_result(_: u32, _: u32) -> (u64, u64, u64, u64) {
        (0, 0, 0, 0)
    }
}
mod startup {
    use super::consumer;

    pub const AP_SLOT: u64 = 9;
    pub const AP_ID: u32 = 1;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Phase {
        Absent,
        WaitSipi,
        Active,
        Stopped,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Action {
        None,
        ColdInit,
        Start(u8),
        SelectiveResetDecision,
        TargetedInterruptDecision,
        UnresolvedDestination,
    }

    pub struct Startup {
        pub phase: Phase,
        pub icr: u64,
        pub init: u64,
        pub deassert: u64,
        pub sipi: u64,
        pub dropped: u64,
        pub remote: u64,
        pub vector: u8,
    }

    impl Startup {
        pub const fn new() -> Self {
            Self {
                phase: Phase::Absent,
                icr: 0,
                init: 0,
                deassert: 0,
                sipi: 0,
                dropped: 0,
                remote: 0,
                vector: 0,
            }
        }

        pub fn accept(&mut self, value: u64, x2: bool, blocked: bool) -> Action {
            self.icr += 1;
            let lo = value as u32;
            let mode = (lo >> 8) & 7;
            let shorthand = (lo >> 18) & 3;
            let target = match shorthand {
                0 if lo & (1 << 11) != 0 => return Action::UnresolvedDestination,
                0 => {
                    let hi = (value >> 32) as u32;
                    (if x2 { hi } else { hi >> 24 }) == AP_ID
                }
                1 => false,
                2 | 3 => true,
                _ => false,
            };
            if !target {
                self.remote += 1;
                return Action::None;
            }
            match mode {
                5 => {
                    if lo & (1 << 15) != 0 && lo & (1 << 14) == 0 {
                        self.deassert += 1;
                        return Action::None;
                    }
                    self.init += 1;
                    if self.phase == Phase::Absent && shorthand != 2 {
                        self.phase = Phase::WaitSipi;
                        Action::ColdInit
                    } else {
                        self.phase = Phase::Stopped;
                        Action::SelectiveResetDecision
                    }
                }
                6 => {
                    self.sipi += 1;
                    if self.phase == Phase::WaitSipi && !blocked {
                        self.vector = lo as u8;
                        self.phase = Phase::Active;
                        Action::Start(self.vector)
                    } else {
                        self.dropped += 1;
                        Action::None
                    }
                }
                0 | 1 | 4 | 7 if self.phase != Phase::Absent => {
                    self.phase = Phase::Stopped;
                    Action::TargetedInterruptDecision
                }
                _ => Action::None,
            }
        }
    }

    pub fn cpuid(id: u32, leaf: u32, sub: u32) -> (u64, u64, u64, u64) {
        let (a, mut b, c, mut d) = consumer::cpuid_result(leaf, sub);
        match leaf {
            1 => {
                b = (b & !0xffff_0000) | (2 << 16) | (u64::from(id) << 24);
                d |= 1 << 28;
                (a, b, c, d)
            }
            4 if sub == 0 => (a | (1 << 26), b, c, d),
            0xb => match sub {
                0 => (0, 1, 1 << 8, u64::from(id)),
                1 => (1, 2, (2 << 8) | 1, u64::from(id)),
                _ => (0, 0, u64::from(sub), u64::from(id)),
            },
            _ => (a, b, c, d),
        }
    }
}
const SWITCH_CLEARS: bool = false;
const POST_CR_SNAPSHOT: bool = true;

mod lifecycle {
    use std::sync::{Mutex, MutexGuard};
    pub struct State {
        pub current_vmcs_phys: Option<u64>,
        pub vmcs_launched: bool,
    }
    struct Host(Mutex<State>);
    impl Host {
        fn lock(&self) -> MutexGuard<'_, State> {
            self.0.lock().unwrap()
        }
    }
    static BSP_HOST: Host = Host(Mutex::new(State {
        current_vmcs_phys: None,
        vmcs_launched: false,
    }));
    pub struct Vmcs(pub u64);
    struct Phys(u64);
    impl Phys {
        fn as_u64(&self) -> u64 {
            self.0
        }
    }
    impl Vmcs {
        fn phys(&self) -> Phys {
            Phys(self.0)
        }
    }
    type VmxError = ();
    unsafe fn vmclear_instruction(_: u64) -> Result<(), ()> {
        Ok(())
    }
    unsafe fn vmptrld_instruction(_: u64) -> Result<(), ()> {
        Ok(())
    }
    pub fn set(current: Option<usize>, launched: bool) {
        let mut s = BSP_HOST.lock();
        s.current_vmcs_phys = current.map(|v| v as u64);
        s.vmcs_launched = launched;
    }
    pub(crate) fn ensure_current_vmcs(vmcs: &Vmcs) -> Result<bool, VmxError> {
        let phys = vmcs.phys().as_u64();
        let mut state = BSP_HOST.lock();
        if state.current_vmcs_phys == Some(phys) {
            // Still loaded. `vmcs_launched == false` means the previous
            // launch faulted \u{2014} the VMCS is clear again and must relaunch.
            return Ok(!state.vmcs_launched);
        }
        // SAFETY: callee contract -- caller is in VMX operation; `phys` names the VMCS region.
        unsafe {
            vmclear_instruction(phys)?;
            vmptrld_instruction(phys)?;
        }
        state.current_vmcs_phys = Some(phys);
        state.vmcs_launched = false;
        Ok(true)
    }
    pub(crate) fn mark_vmcs_launched() {
        BSP_HOST.lock().vmcs_launched = true;
    }
}
fn copy(s: &System) -> System {
    System {
        vm: s.vm.clone(),
        cpus: s.cpus.clone(),
    }
}

fn unique(s: &System) {
    for c in &s.cpus {
        for (i, (v, _)) in c.staged_inject_tail.iter().enumerate() {
            assert_ne!(Some(*v), c.staged_inject);
            assert!(!c.staged_inject_tail[..i].iter().any(|(old, _)| old == v));
        }
        assert!(c.staged_inject_age <= 32);
    }
}

fn clear(c: &VcpuObject) -> bool {
    c.staged_inject.is_none()
        && c.staged_inject_code.is_none()
        && c.staged_inject_tail.is_empty()
        && c.staged_inject_age == 0
        && c.reported_exception.is_none()
        && c.reported_pf_qual.is_none()
        && !c.last_exit_hlt
}

fn visit(mut s: System, seen: &mut HashSet<String>, todo: &mut VecDeque<System>, pruned: &mut u64) {
    unique(&s);
    for c in &mut s.cpus {
        if (1..32).contains(&c.staged_inject_age) {
            c.staged_inject_age = 31;
        }
    }
    s.vm.boot_generation = 0;
    if format!("{:?}", s.cpus[0]) > format!("{:?}", s.cpus[1]) {
        s.cpus.swap(0, 1);
    }
    let key = format!("{:?}/{:?}", s.vm, s.cpus);
    if seen.insert(key) {
        assert!(
            seen.len() < 1_000_000,
            "explicit graph resource bound exceeded"
        );
        todo.push_back(s);
    }
}

fn delivery() {
    let (mut seen, mut todo, mut pruned, mut edges) = (HashSet::new(), VecDeque::new(), 0, 0u64);
    visit(System::new(2), &mut seen, &mut todo, &mut pruned);
    while let Some(s) = todo.pop_front() {
        for v in [14, 48] {
            let mut n = copy(&s);
            let before = (n.vm.clone(), n.cpus.clone());
            if n.door(v).is_err() {
                assert_eq!((n.vm.clone(), n.cpus.clone()), before);
            }
            visit(n, &mut seen, &mut todo, &mut pruned);
            edges += 1;
        }
        let mut n = copy(&s);
        n.reset().unwrap();
        assert!(n.cpus.iter().all(clear));
        assert!(n.vm.irq_injection.pending_vector.is_none());
        for cpu in 0..2 {
            assert!(!n.step(cpu, 0, 0x200).armed());
        }
        visit(n, &mut seen, &mut todo, &mut pruned);
        edges += 1;
        for cpu in 0..2 {
            let other = 1 - cpu;
            let mut reported = copy(&s);
            reported.cpus[cpu].reported_exception = Some((14, Some(5)));
            reported.cpus[cpu].reported_pf_qual = Some(0xdead);
            visit(reported, &mut seen, &mut todo, &mut pruned);
            edges += 1;
            for intst in [0, 1, 8, u64::MAX] {
                for flags in [0, 0x200] {
                    let mut n = copy(&s);
                    let e = n.step(cpu, intst, flags);
                    assert_eq!(
                        n.cpus[other], s.cpus[other],
                        "consume changed a sibling slot"
                    );
                    if e.deferred_vector.is_some() {
                        assert!(!e.armed());
                    }
                    if s.vm.irq_injection.pending_vector == Some(14)
                        && s.cpus[cpu].staged_inject != Some(14)
                        && !matches!(s.cpus[cpu].reported_exception, Some((14, _)))
                    {
                        assert_eq!(
                            n.vm.irq_injection.pending_vector,
                            Some(14),
                            "sibling stole reflection shadow"
                        );
                        assert_ne!(e.vector(), Some(14));
                    }
                    if s.cpus[cpu].staged_inject == Some(14) {
                        assert_eq!(
                            e.vector(),
                            Some(14),
                            "sibling external wake stalled exception"
                        );
                    }
                    visit(copy(&n), &mut seen, &mut todo, &mut pruned);
                    edges += 1;
                    // Nonterminal ages share a control branch; the self-edge
                    // covers any number of retries before the threshold edge.
                    if s.cpus[cpu].staged_inject_age == 31 && n.cpus[cpu].staged_inject_age == 32 {
                        let mut wait = copy(&n);
                        wait.cpus[cpu].staged_inject_age = 31;
                        visit(wait, &mut seen, &mut todo, &mut pruned);
                        edges += 1;
                    }
                    for reason in [false, true] {
                        let mut fail = copy(&n);
                        relatch(&mut fail.cpus[cpu], &e, reason);
                        assert_eq!(fail.cpus[other], s.cpus[other]);
                        if e.armed() {
                            assert_eq!(fail.cpus[cpu].staged_inject, e.inject_vector);
                            assert_eq!(fail.cpus[cpu].staged_inject_age, 0);
                        } else {
                            assert_eq!(fail.cpus[cpu], n.cpus[cpu]);
                        }
                        visit(fail, &mut seen, &mut todo, &mut pruned);
                        edges += 1;
                    }
                    let mut halt = copy(&n);
                    halt.cpus[cpu].last_exit_hlt = true;
                    visit(halt, &mut seen, &mut todo, &mut pruned);
                    edges += 1;
                }
            }
        }
        LOG.lock().unwrap().clear();
    }
    println!("delivery closure: {} CPU-symmetric two-vCPU states; {edges} attempted transitions; {pruned} exclusions; capacity=4; vectors=14,48; age=0/nonterminal/32; intst=0,1,8,read-fail; IF=0,1", seen.len());
    assert_eq!((seen.len(), edges, pruned), (4178, 289896, 0));
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
struct Locks {
    owner: [u8; 2],
    flight: [bool; 2],
    payload: [u8; 2],
    phase: u8,
    reset: bool,
}

fn locks() {
    let initial = Locks {
        owner: [0; 2],
        flight: [false; 2],
        payload: [0; 2],
        phase: 0,
        reset: false,
    };
    let mut seen = HashSet::from([initial]);
    let mut todo = VecDeque::from([initial]);
    let (mut edges, mut busy, mut partial) = (0u64, 0u64, 0u64);
    while let Some(s) = todo.pop_front() {
        let mut next = Vec::new();
        for cpu in 0..2 {
            if s.phase == 0 && s.owner[cpu] == 0 {
                let mut n = s;
                n.owner[cpu] = 2;
                n.flight[cpu] = true;
                next.push(n);
            }
            if s.owner[cpu] == 2 {
                let mut n = s;
                n.payload[cpu] = 1;
                n.flight[cpu] = false;
                n.owner[cpu] = 0;
                next.push(n);
                let mut fail = n;
                fail.payload[cpu] = 2;
                next.push(fail);
            }
        }
        if s.phase == 0 {
            let mut n = s;
            n.phase = 1;
            n.reset = false;
            next.push(n);
            if s.flight.iter().any(|v| *v) {
                busy += 1;
                next.push(s);
            } else {
                n.reset = true;
                next.push(n);
            }
        } else {
            let mut n = s;
            match s.phase {
                1 if s.owner[0] == 0 => {
                    n.owner[0] = 1;
                    n.phase = 2;
                    next.push(n);
                }
                2 if s.owner[1] == 0 => {
                    n.owner[1] = 1;
                    n.phase = 3;
                    next.push(n);
                }
                3 => {
                    assert_eq!(s.owner, [1, 1]);
                    assert_eq!(s.flight, [false, false]);
                    n.payload[0] = if s.reset { 0 } else { 3 };
                    n.phase = 4;
                    next.push(n);
                }
                4 => {
                    assert_eq!(s.owner, [1, 1]);
                    n.payload[1] = if s.reset { 0 } else { 3 };
                    n.phase = 5;
                    next.push(n);
                }
                5 => {
                    n.owner[1] = 0;
                    n.phase = 6;
                    next.push(n);
                }
                6 => {
                    n.owner[0] = 0;
                    n.phase = 0;
                    next.push(n);
                }
                _ => {}
            }
        }
        if s.phase == 4 {
            partial += 1;
            assert_eq!(s.owner, [1, 1]);
        }
        for n in next {
            if s.phase == 4 {
                assert!(n.flight.iter().all(|v| !*v), "observer entered half commit");
            }
            edges += 1;
            if seen.insert(n) {
                todo.push_back(n);
            }
        }
    }
    println!("lock closure: {} states; {edges} transitions; {busy} active reset refusals; {partial} half-commit states unobservable; owners=free/door/run; CAP_SPACE prepare gate; slot-order acquire; release after both writes",seen.len());
    assert_eq!((seen.len(), edges, busy, partial), (244, 710, 69, 8));
}

fn reflection() {
    let mut cases = 0;
    for vector in 0..32 {
        for target in 0..2 {
            for other_first in [false, true] {
                for both in [false, true] {
                    let mut s = System::new(2);
                    s.cpus[target].reported_exception = Some((vector, Some(5)));
                    if both {
                        s.cpus[1 - target].reported_exception = Some((vector, Some(7)));
                    }
                    s.door(vector).unwrap();
                    for cpu in if other_first {
                        [1 - target, target]
                    } else {
                        [target, 1 - target]
                    } {
                        let e = s.step(cpu, 0, 0x200);
                        if cpu == target || both {
                            assert_eq!(e.vector(), Some(vector));
                            if e.intr_info & (1 << 11) != 0 {
                                assert_eq!(e.exc_code, if cpu == target { 5 } else { 7 });
                            }
                        } else {
                            assert!(!e.armed(),"reflection leaked vec={vector} target={target} order={other_first}");
                        }
                    }
                    cases += 1;
                }
            }
        }
    }
    println!("reflection class: {cases} cases; all 32 exception-class vectors; both targets; both consume orders; single and simultaneous reporters; independent codes 5/7");
    assert_eq!(cases, 256);
}

fn capacity() {
    let mut cases = 0;
    for cpu in 0..2 {
        for len in 0..=4 {
            for vector in [2, 14, 48] {
                let mut s = System::new(2);
                for v in 49..49 + len {
                    VmObject::inject_interrupt_vcpu(&mut s.cpus[cpu], v).unwrap();
                    assert!(!s.step(cpu, 1, 0x200).armed());
                }
                let sibling = s.cpus[1 - cpu].clone();
                VmObject::inject_interrupt_vcpu(&mut s.cpus[cpu], vector).unwrap();
                for intst in (0..16).chain(std::iter::once(u64::MAX)) {
                    for flags in [0, 0x200] {
                        let mut n = copy(&s);
                        let e = n.step(cpu, intst, flags);
                        assert_eq!(n.cpus[1 - cpu], sibling);
                        unique(&n);
                        for reason in [false, true] {
                            let mut c = n.cpus[cpu].clone();
                            relatch(&mut c, &e, reason);
                            if e.armed() {
                                assert_eq!(c.staged_inject, e.inject_vector);
                                assert_eq!(c.staged_inject_age, 0);
                            } else {
                                assert_eq!(c, n.cpus[cpu]);
                            }
                            cases += 1;
                        }
                    }
                }
            }
        }
    }
    println!("capacity/relatch: {cases} cases; both CPUs; tail lengths 0..4; NMI/PF/external; all intst 0..15+read-fail; IF=0,1; both fail surfaces");
    assert_eq!(cases, 2040);
}

fn startup(phase: startup::Phase, vector: u8) -> startup::Startup {
    let mut s = startup::Startup::new();
    s.phase = phase;
    s.vector = vector;
    s
}

fn ipi() {
    use startup::{Action, Phase};
    let mut todo = VecDeque::from([(Phase::Absent, 0u8)]);
    let mut seen = HashSet::from([format!("{:?}/0", Phase::Absent)]);
    let (mut edges, mut drops, mut decisions) = (0u64, 0u64, 0u64);
    while let Some((phase, vec)) = todo.pop_front() {
        for mode in [0, 5, 6] {
            for vector in [0x99, 0x9a] {
                for blocked in [false, true] {
                    for x2 in [false, true] {
                        for dest in [0, 1, 2] {
                            for shorthand in 0..4 {
                                for logical in [false, true] {
                                    let mut s = startup(phase, vec);
                                    let hi = if x2 { dest } else { dest << 24 };
                                    let value = ((hi as u64) << 32)
                                        | ((shorthand as u64) << 18)
                                        | ((logical as u64) << 11)
                                        | ((mode as u64) << 8)
                                        | vector;
                                    let action = s.accept(value, x2, blocked);
                                    if mode == 6 && (blocked || phase != Phase::WaitSipi) {
                                        assert!(!matches!(action, Action::Start(_)));
                                    }
                                    if matches!(action, Action::Start(_)) {
                                        assert_eq!(phase, Phase::WaitSipi);
                                        assert!(!blocked);
                                    }
                                    drops += s.dropped;
                                    decisions +=
                                        u64::from(action == Action::SelectiveResetDecision);
                                    let key = format!("{:?}/{}", s.phase, s.vector);
                                    edges += 1;
                                    if seen.insert(key) {
                                        todo.push_back((s.phase, s.vector));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    println!("IPI closure: {} states; {edges} transitions; {drops} SIPI drops; {decisions} selective-INIT decisions; phases absent/wait/active/stopped; xAPIC+x2APIC; physical+logical; all shorthands; vectors 0x99/0x9a; blocked=0,1",seen.len());
    assert_eq!((seen.len(), edges, drops, decisions), (7, 4032, 676, 672));
}

fn init_clear() {
    use startup::{Action, Phase};
    let mut ap = startup(Phase::Absent, 0);
    assert_eq!(
        ap.accept((1u64 << 56) | 0xc500, false, false),
        Action::ColdInit
    );
    assert_eq!(
        ap.accept((1u64 << 56) | 0x699, false, false),
        Action::Start(0x99)
    );
    let mut s = System::new(2);
    s.door(48).unwrap();
    assert!(!s.step(1, 1, 0x200).armed());
    let bsp = s.cpus[0].clone();
    let action = ap.accept((1u64 << 56) | 0xc500, false, true);
    println!("minimal INIT witness: cold INIT -> SIPI(0x99) -> VM door ext48 -> target blocked consume -> warm target INIT; action={action:?}; target={:?}; BSP={bsp:?}",s.cpus[1]);
    assert_eq!(s.cpus[0], bsp, "target INIT modified BSP");
    assert!(clear(&s.cpus[1]),"fixed contract requires target-only delivery reset before WaitSipi; current ABI has only VM-wide reset");
    assert_eq!(ap.phase, Phase::WaitSipi);
}

struct Life {
    s: System,
    current: Option<usize>,
    ever: [bool; 2],
    block: [u64; 2],
    active: [bool; 2],
    path: Vec<String>,
}

fn life_copy(s: &Life) -> Life {
    Life {
        s: copy(&s.s),
        current: s.current,
        ever: s.ever,
        block: s.block,
        active: s.active,
        path: s.path.clone(),
    }
}

fn life_visit(mut n: Life, seen: &mut HashSet<String>, todo: &mut VecDeque<Life>) {
    for c in &mut n.s.cpus {
        if (1..32).contains(&c.staged_inject_age) {
            c.staged_inject_age = 31;
        }
    }
    let key = format!(
        "{:?}/{:?}/{:?}/{:?}/{:?}/{:?}",
        n.s.vm, n.s.cpus, n.current, n.ever, n.block, n.active
    );
    if seen.insert(key) {
        todo.push_back(n);
    }
}

fn vmcs_switch() {
    let mut seen = HashSet::new();
    let mut todo = VecDeque::new();
    life_visit(
        Life {
            s: System::new(2),
            current: None,
            ever: [false; 2],
            block: [0; 2],
            active: [false; 2],
            path: Vec::new(),
        },
        &mut seen,
        &mut todo,
    );
    let (mut edges, mut violations, mut witness) = (0u64, 0u64, None);
    while let Some(s) = todo.pop_front() {
        let mut door = life_copy(&s);
        if door.s.door(2).is_ok() {
            door.path.push("VM NMI door (broadcast)".into());
            life_visit(door, &mut seen, &mut todo);
        }
        edges += 1;
        for cpu in 0..2 {
            let mut n = life_copy(&s);
            lifecycle::set(s.current, true);
            let vmcs_clear = lifecycle::ensure_current_vmcs(&lifecycle::Vmcs(cpu as u64)).unwrap();
            if !s.ever[cpu] || (vmcs_clear && SWITCH_CLEARS) {
                n.block[cpu] = 0;
            }
            let e = n.s.step(cpu, n.block[cpu], 0x200);
            n.path.push(format!(
                "CPU {cpu} entry: switched={vmcs_clear} intst={:#x} armed={:?}",
                n.block[cpu],
                e.vector()
            ));
            if e.vector() == Some(2) && e.armed() {
                if s.active[cpu] {
                    violations += 1;
                    if witness.is_none() {
                        witness = Some(n.path.clone());
                    }
                }
                n.active[cpu] = true;
                n.block[cpu] = 8;
            }
            lifecycle::mark_vmcs_launched();
            n.ever[cpu] = true;
            n.current = Some(cpu);
            life_visit(n, &mut seen, &mut todo);
            edges += 1;
            if s.active[cpu] {
                let mut iret = life_copy(&s);
                iret.active[cpu] = false;
                iret.block[cpu] = 0;
                iret.path.push(format!("CPU {cpu} IRET"));
                life_visit(iret, &mut seen, &mut todo);
                edges += 1;
            }
        }
        LOG.lock().unwrap().clear();
    }
    println!("VMCS lifecycle closure: {} states; {edges} transitions; {violations} nested-NMI violations; source ensure_current_vmcs; source first-entry/init interruptibility predicate; SDM NMI entry sets bit3, IRET clears; age quotient",seen.len());
    if let Some(trace) = witness {
        println!(
            "minimal reachable nested-NMI witness ({} transitions):",
            trace.len()
        );
        for (i, t) in trace.iter().enumerate() {
            println!("  {}. {t}", i + 1);
        }
    }
    assert_eq!(
        violations, 0,
        "fixed state: switching VMCS must preserve active NMI blocking"
    );
}

fn cr_snapshot() {
    let written = 0x8005_0033u64;
    let old = written & !0x8000_0000;
    let observed = if POST_CR_SNAPSHOT { written } else { old };
    println!("CR fold witness: AP mov CR0 -> exit snapshot {old:#x} -> emulate_CR0({written:#x}) -> sibling VMCS entry -> AP first-entry image restores {observed:#x}; post-emulation snapshot={POST_CR_SNAPSHOT}");
    assert_eq!(
        observed, written,
        "fixed state: the parked image must include the emulated CR write before a VMCS switch"
    );
}

fn prior_main() {
    match std::env::args().nth(1).unwrap().as_str() {
        "delivery" => delivery(),
        "locks" => locks(),
        "reflection" => reflection(),
        "capacity" => capacity(),
        "ipi" => ipi(),
        "init_clear" => init_clear(),
        "vmcs_switch" => vmcs_switch(),
        "cr_snapshot" => cr_snapshot(),
        _ => panic!("unknown scenario"),
    }
}
mod syscall {
    pub const VCPU_REG_END: u64 = 19;
    pub const VCPU_SREG_ES_SEL: u64 = 19;
    pub const VCPU_SREG_CS_SEL: u64 = 20;
    pub const VCPU_SREG_SS_SEL: u64 = 21;
    pub const VCPU_SREG_DS_SEL: u64 = 22;
    pub const VCPU_SREG_FS_SEL: u64 = 23;
    pub const VCPU_SREG_GS_SEL: u64 = 24;
    pub const VCPU_SREG_LDTR_SEL: u64 = 25;
    pub const VCPU_SREG_TR_SEL: u64 = 26;
    pub const VCPU_SREG_ES_BASE: u64 = 27;
    pub const VCPU_SREG_CS_BASE: u64 = 28;
    pub const VCPU_SREG_SS_BASE: u64 = 29;
    pub const VCPU_SREG_DS_BASE: u64 = 30;
    pub const VCPU_SREG_FS_BASE: u64 = 31;
    pub const VCPU_SREG_GS_BASE: u64 = 32;
    pub const VCPU_SREG_LDTR_BASE: u64 = 33;
    pub const VCPU_SREG_TR_BASE: u64 = 34;
    pub const VCPU_SREG_ES_LIMIT: u64 = 35;
    pub const VCPU_SREG_CS_LIMIT: u64 = 36;
    pub const VCPU_SREG_SS_LIMIT: u64 = 37;
    pub const VCPU_SREG_DS_LIMIT: u64 = 38;
    pub const VCPU_SREG_FS_LIMIT: u64 = 39;
    pub const VCPU_SREG_GS_LIMIT: u64 = 40;
    pub const VCPU_SREG_LDTR_LIMIT: u64 = 41;
    pub const VCPU_SREG_TR_LIMIT: u64 = 42;
    pub const VCPU_SREG_ES_AR: u64 = 43;
    pub const VCPU_SREG_CS_AR: u64 = 44;
    pub const VCPU_SREG_SS_AR: u64 = 45;
    pub const VCPU_SREG_DS_AR: u64 = 46;
    pub const VCPU_SREG_FS_AR: u64 = 47;
    pub const VCPU_SREG_GS_AR: u64 = 48;
    pub const VCPU_SREG_LDTR_AR: u64 = 49;
    pub const VCPU_SREG_TR_AR: u64 = 50;
    pub const VCPU_SREG_GDTR_BASE: u64 = 51;
    pub const VCPU_SREG_GDTR_LIMIT: u64 = 52;
    pub const VCPU_SREG_IDTR_BASE: u64 = 53;
    pub const VCPU_SREG_IDTR_LIMIT: u64 = 54;
    pub const VCPU_SREG_CR0: u64 = 55;
    pub const VCPU_SREG_CR3: u64 = 56;
    pub const VCPU_SREG_CR4: u64 = 57;
    pub const VCPU_SREG_EFER: u64 = 58;
    pub const VCPU_SREG_END: u64 = 59;
}
mod parked_image {
    pub const VCPU_SREG_IMAGE_LEN: usize = 40;
    pub const SREG_AR_DATA: u64 = 0x93;
    pub const SREG_AR_CODE: u64 = 0x9b;
    pub const SREG_AR_TR_BUSY: u64 = 0x8b;
    pub const SREG_AR_UNUSABLE: u64 = 1 << 16;
    #[derive(Debug)]
    pub(crate) struct VmxGuestState {
        pub interruptibility: u64,
        pub activity: u64,
        pub pending_debug: u64,
        pub dr7: u64,
        pub sysenter_cs: u64,
        pub sysenter_esp: u64,
        pub sysenter_eip: u64,
        pub pat: u64,
        pub debugctl: u64,
    }
    #[derive(Debug)]
    pub struct VcpuSregImage {
        fields: [u64; VCPU_SREG_IMAGE_LEN],
        dirty: u64,
        pub(crate) evolved: VmxGuestState,
    }
    impl VcpuSregImage {
        /// The real-mode create image: selectors and bases 0, 64 KiB
        /// limits, the AR profile above, GDTR/IDTR base 0 limit 0xffff.
        /// `cr0`/`cr4` arrive pre-clamped by the caller -- the VMX arm
        /// computes them through the CR0/CR4 fixed windows; ModelOnly
        /// passes the profile's canonical literals (`SREG_CR0_NE`,
        /// `SREG_CR4_REAL_MODE`).
        pub const fn new(cr0: u64, cr4: u64) -> Self {
            let mut fields = [0u64; VCPU_SREG_IMAGE_LEN];
            let mut seg = 0usize;
            while seg < 8 {
                fields[seg] = 0; // *_SEL
                fields[8 + seg] = 0; // *_BASE
                fields[16 + seg] = 0xffff; // *_LIMIT
                seg += 1;
            }
            fields[crate::syscall::VCPU_SREG_ES_AR as usize
                - crate::syscall::VCPU_REG_END as usize] = SREG_AR_DATA;
            fields[crate::syscall::VCPU_SREG_CS_AR as usize
                - crate::syscall::VCPU_REG_END as usize] = SREG_AR_CODE;
            fields[crate::syscall::VCPU_SREG_SS_AR as usize
                - crate::syscall::VCPU_REG_END as usize] = SREG_AR_DATA;
            fields[crate::syscall::VCPU_SREG_DS_AR as usize
                - crate::syscall::VCPU_REG_END as usize] = SREG_AR_DATA;
            fields[crate::syscall::VCPU_SREG_FS_AR as usize
                - crate::syscall::VCPU_REG_END as usize] = SREG_AR_DATA;
            fields[crate::syscall::VCPU_SREG_GS_AR as usize
                - crate::syscall::VCPU_REG_END as usize] = SREG_AR_DATA;
            fields[crate::syscall::VCPU_SREG_LDTR_AR as usize
                - crate::syscall::VCPU_REG_END as usize] = SREG_AR_UNUSABLE;
            fields[crate::syscall::VCPU_SREG_TR_AR as usize
                - crate::syscall::VCPU_REG_END as usize] = SREG_AR_TR_BUSY;
            fields[crate::syscall::VCPU_SREG_GDTR_LIMIT as usize
                - crate::syscall::VCPU_REG_END as usize] = 0xffff;
            fields[crate::syscall::VCPU_SREG_IDTR_LIMIT as usize
                - crate::syscall::VCPU_REG_END as usize] = 0xffff;
            fields
                [crate::syscall::VCPU_SREG_CR0 as usize - crate::syscall::VCPU_REG_END as usize] =
                cr0;
            fields
                [crate::syscall::VCPU_SREG_CR4 as usize - crate::syscall::VCPU_REG_END as usize] =
                cr4;
            Self {
                fields,
                dirty: 0,
                evolved: VmxGuestState {
                    interruptibility: 0,
                    activity: 0,
                    pending_debug: 0,
                    dr7: 0x400,
                    sysenter_cs: 0,
                    sysenter_esp: 0,
                    sysenter_eip: 0,
                    pat: 0x0007_0406_0007_0406,
                    debugctl: 0,
                },
            }
        }

        /// Door read -- `idx` is `sreg_id \u{2212} VCPU_REG_END`.
        pub fn get(&self, idx: usize) -> u64 {
            self.fields[idx]
        }

        /// Door write -- marks the field dirty until the next apply.
        pub fn set(&mut self, idx: usize, value: u64) {
            self.fields[idx] = value;
            self.dirty |= 1 << idx;
        }

        /// Fields the door wrote since the last apply (apply clears).
        pub fn dirty_mask(&self) -> u64 {
            self.dirty
        }

        /// Number of dirty fields -- the apply marker's count.
        pub fn dirty_count(&self) -> u32 {
            self.dirty.count_ones()
        }

        /// Every field applied -- the post-configure posture.
        pub fn clear_dirty(&mut self) {
            self.dirty = 0;
        }

        /// Post-exit sync -- the effective entered field lands verbatim
        /// (dirty bits untouched: an authored field awaiting the next
        /// entry stays authored).
        pub fn sync(&mut self, idx: usize, value: u64) {
            self.fields[idx] = value;
        }
    }
}
mod projected {
    use super::parked_image as vm;
    // VMREAD/VMWRITE are total register-bank operations; CPU fixed windows are
    // NE-only for CR0 and VMXE for CR4. Hardware entry validation is abstracted.
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    static BANK: Mutex<BTreeMap<u64, u64>> = Mutex::new(BTreeMap::new());

    #[derive(Debug)]
    enum VmxError {}

    unsafe fn vmread(field: u64) -> Result<u64, VmxError> {
        Ok(*BANK.lock().unwrap().get(&field).unwrap_or(&0))
    }

    unsafe fn vmwrite(field: u64, value: u64) -> Result<(), VmxError> {
        BANK.lock().unwrap().insert(field, value);
        Ok(())
    }

    unsafe fn vmwrite_checked(field: u64, value: u64, _: &str) -> Result<(), VmxError> {
        unsafe { vmwrite(field, value) }
    }

    unsafe fn read_msr(msr: u32) -> u64 {
        match msr {
            IA32_VMX_CR0_FIXED0 => CR0_NE,
            IA32_VMX_CR4_FIXED0 => CR4_VMXE,
            IA32_VMX_CR0_FIXED1 | IA32_VMX_CR4_FIXED1 => u64::MAX,
            _ => panic!("unexpected model MSR {msr:#x}"),
        }
    }
    const IA32_VMX_CR0_FIXED0: u32 = 0x0000_0486;
    const IA32_VMX_CR0_FIXED1: u32 = 0x0000_0487;
    const IA32_VMX_CR4_FIXED0: u32 = 0x0000_0488;
    const IA32_VMX_CR4_FIXED1: u32 = 0x0000_0489;
    const CR0_PE: u64 = 1 << 0;
    const CR0_NE: u64 = 1 << 5;
    const CR0_PG: u64 = 1 << 31;
    const CR4_VMXE: u64 = 1 << 13;
    const CR4_SMXE: u64 = 1 << 14;
    const EFER_SCE: u64 = 1 << 0;
    const EFER_LME: u64 = 1 << 8;
    pub(crate) const EFER_LMA: u64 = 1 << 10;
    const EFER_NXE: u64 = 1 << 11;
    const EFER_WRITE_MASK: u64 = EFER_SCE | EFER_LME | EFER_LMA | EFER_NXE;
    const VMCS_VPID: u64 = 0x0000;
    const VMCS_CTRL_PIN_BASED: u64 = 0x4000;
    const VMCS_VMX_PREEMPTION_TIMER_VALUE: u64 = 0x482e;
    const VMCS_CTRL_CPU_BASED: u64 = 0x4002;
    const VMCS_CTRL_EXCEPTION_BITMAP: u64 = 0x4004;
    const VMCS_CTRL_PAGE_FAULT_ERROR_CODE_MASK: u64 = 0x4006;
    const VMCS_CTRL_PAGE_FAULT_ERROR_CODE_MATCH: u64 = 0x4008;
    const VMCS_CTRL_CR3_TARGET_COUNT: u64 = 0x400a;
    const VMCS_CTRL_VM_EXIT_CONTROLS: u64 = 0x400c;
    const VMCS_CTRL_VM_EXIT_MSR_STORE_COUNT: u64 = 0x400e;
    const VMCS_CTRL_VM_EXIT_MSR_LOAD_COUNT: u64 = 0x4010;
    pub(crate) const VMCS_CTRL_VM_ENTRY_CONTROLS: u64 = 0x4012;
    const VMCS_CTRL_VM_ENTRY_MSR_LOAD_COUNT: u64 = 0x4014;
    const VMCS_CTRL_VM_ENTRY_INTR_INFO: u64 = 0x4016;
    const VMCS_CTRL_VM_ENTRY_EXCEPTION_ERROR_CODE: u64 = 0x4018;
    const VMCS_CTRL_VM_ENTRY_INSTRUCTION_LEN: u64 = 0x401a;
    const VMCS_CTRL_TPR_THRESHOLD: u64 = 0x401c;
    const VMCS_CTRL_SECONDARY_CPU_BASED: u64 = 0x401e;
    const VMCS_CTRL_EPT_POINTER: u64 = 0x201a;
    const VMCS_CTRL_MSR_BITMAP: u64 = 0x2004;
    const VMCS_EXIT_MSR_STORE_ADDR: u64 = 0x2006;
    const VMCS_EXIT_MSR_LOAD_ADDR: u64 = 0x2008;
    const VMCS_ENTRY_MSR_LOAD_ADDR: u64 = 0x200a;
    const VMCS_CTRL_CR0_GUEST_HOST_MASK: u64 = 0x6000;
    const VMCS_CTRL_CR4_GUEST_HOST_MASK: u64 = 0x6002;
    pub(crate) const VMCS_CTRL_CR0_READ_SHADOW: u64 = 0x6004;
    pub(crate) const VMCS_CTRL_CR4_READ_SHADOW: u64 = 0x6006;
    const VMCS_RO_GUEST_PHYSICAL_ADDRESS: u64 = 0x2400;
    const VMCS_RO_VM_INSTRUCTION_ERROR: u64 = 0x4400;
    const VMCS_RO_VM_EXIT_REASON: u64 = 0x4402;
    const VMCS_RO_VM_EXIT_INTERRUPTION_INFO: u64 = 0x4404;
    const VMCS_RO_VM_EXIT_INTERRUPTION_ERROR_CODE: u64 = 0x4406;
    const VMCS_RO_VM_EXIT_INSTRUCTION_LEN: u64 = 0x440c;
    const VMCS_RO_EXIT_QUALIFICATION: u64 = 0x6400;
    const VMCS_GUEST_ES_SELECTOR: u64 = 0x0800;
    const VMCS_GUEST_CS_SELECTOR: u64 = 0x0802;
    const VMCS_GUEST_SS_SELECTOR: u64 = 0x0804;
    const VMCS_GUEST_DS_SELECTOR: u64 = 0x0806;
    const VMCS_GUEST_FS_SELECTOR: u64 = 0x0808;
    const VMCS_GUEST_GS_SELECTOR: u64 = 0x080a;
    const VMCS_GUEST_LDTR_SELECTOR: u64 = 0x080c;
    const VMCS_GUEST_TR_SELECTOR: u64 = 0x080e;
    const VMCS_GUEST_ES_LIMIT: u64 = 0x4800;
    const VMCS_GUEST_CS_LIMIT: u64 = 0x4802;
    const VMCS_GUEST_SS_LIMIT: u64 = 0x4804;
    const VMCS_GUEST_DS_LIMIT: u64 = 0x4806;
    const VMCS_GUEST_FS_LIMIT: u64 = 0x4808;
    const VMCS_GUEST_GS_LIMIT: u64 = 0x480a;
    const VMCS_GUEST_LDTR_LIMIT: u64 = 0x480c;
    const VMCS_GUEST_TR_LIMIT: u64 = 0x480e;
    const VMCS_GUEST_GDTR_LIMIT: u64 = 0x4810;
    const VMCS_GUEST_IDTR_LIMIT: u64 = 0x4812;
    const VMCS_GUEST_ES_AR: u64 = 0x4814;
    pub(crate) const VMCS_GUEST_CS_AR: u64 = 0x4816;
    const VMCS_GUEST_SS_AR: u64 = 0x4818;
    const VMCS_GUEST_DS_AR: u64 = 0x481a;
    const VMCS_GUEST_FS_AR: u64 = 0x481c;
    const VMCS_GUEST_GS_AR: u64 = 0x481e;
    const VMCS_GUEST_LDTR_AR: u64 = 0x4820;
    const VMCS_GUEST_TR_AR: u64 = 0x4822;
    const VMCS_GUEST_INTERRUPTIBILITY: u64 = 0x4824;
    const VMCS_GUEST_ACTIVITY_STATE: u64 = 0x4826;
    const VMCS_GUEST_SMBASE: u64 = 0x4828;
    const VMCS_GUEST_SYSENTER_CS: u64 = 0x482a;
    const VMCS_GUEST_VMCS_LINK_POINTER: u64 = 0x2800;
    const VMCS_GUEST_DEBUGCTL: u64 = 0x2802;
    const VMCS_GUEST_PAT: u64 = 0x2804;
    pub(crate) const VMCS_GUEST_EFER: u64 = 0x2806;
    pub(crate) const VMCS_GUEST_PDPTR0: u64 = 0x280a;
    pub(crate) const VMCS_GUEST_PDPTR1: u64 = 0x280c;
    pub(crate) const VMCS_GUEST_PDPTR2: u64 = 0x280e;
    pub(crate) const VMCS_GUEST_PDPTR3: u64 = 0x2810;
    pub(crate) const VMCS_GUEST_CR0: u64 = 0x6800;
    pub(crate) const VMCS_GUEST_CR3: u64 = 0x6802;
    pub(crate) const VMCS_GUEST_CR4: u64 = 0x6804;
    const VMCS_GUEST_ES_BASE: u64 = 0x6806;
    const VMCS_GUEST_CS_BASE: u64 = 0x6808;
    const VMCS_GUEST_SS_BASE: u64 = 0x680a;
    const VMCS_GUEST_DS_BASE: u64 = 0x680c;
    const VMCS_GUEST_FS_BASE: u64 = 0x680e;
    const VMCS_GUEST_GS_BASE: u64 = 0x6810;
    const VMCS_GUEST_LDTR_BASE: u64 = 0x6812;
    const VMCS_GUEST_TR_BASE: u64 = 0x6814;
    const VMCS_GUEST_GDTR_BASE: u64 = 0x6816;
    const VMCS_GUEST_IDTR_BASE: u64 = 0x6818;
    const VMCS_GUEST_DR7: u64 = 0x681a;
    const VMCS_GUEST_RSP: u64 = 0x681c;
    const VMCS_GUEST_RIP: u64 = 0x681e;
    const VMCS_GUEST_RFLAGS: u64 = 0x6820;
    const VMCS_GUEST_PENDING_DEBUG_EXCEPTIONS: u64 = 0x6822;
    const VMCS_GUEST_SYSENTER_ESP: u64 = 0x6824;
    const VMCS_GUEST_SYSENTER_EIP: u64 = 0x6826;
    const VMCS_GUEST_BNDCFGS: u64 = 0x2812;
    const VMCS_HOST_ES_SELECTOR: u64 = 0x0c00;
    const VMCS_HOST_CS_SELECTOR: u64 = 0x0c02;
    const VMCS_HOST_SS_SELECTOR: u64 = 0x0c04;
    const VMCS_HOST_DS_SELECTOR: u64 = 0x0c06;
    const VMCS_HOST_FS_SELECTOR: u64 = 0x0c08;
    const VMCS_HOST_GS_SELECTOR: u64 = 0x0c0a;
    const VMCS_HOST_TR_SELECTOR: u64 = 0x0c0c;
    const VMCS_HOST_SYSENTER_CS: u64 = 0x4c00;
    const VMCS_HOST_CR0: u64 = 0x6c00;
    const VMCS_HOST_CR3: u64 = 0x6c02;
    const VMCS_HOST_CR4: u64 = 0x6c04;
    const VMCS_HOST_FS_BASE: u64 = 0x6c06;
    const VMCS_HOST_GS_BASE: u64 = 0x6c08;
    const VMCS_HOST_TR_BASE: u64 = 0x6c0a;
    const VMCS_HOST_GDTR_BASE: u64 = 0x6c0c;
    const VMCS_HOST_IDTR_BASE: u64 = 0x6c0e;
    const VMCS_HOST_SYSENTER_ESP: u64 = 0x6c10;
    const VMCS_HOST_SYSENTER_EIP: u64 = 0x6c12;
    const VMCS_HOST_RSP: u64 = 0x6c14;
    const VMCS_HOST_RIP: u64 = 0x6c16;
    const SREG_VMCS_FIELDS: [u64; crate::parked_image::VCPU_SREG_IMAGE_LEN] = [
        VMCS_GUEST_ES_SELECTOR,
        VMCS_GUEST_CS_SELECTOR,
        VMCS_GUEST_SS_SELECTOR,
        VMCS_GUEST_DS_SELECTOR,
        VMCS_GUEST_FS_SELECTOR,
        VMCS_GUEST_GS_SELECTOR,
        VMCS_GUEST_LDTR_SELECTOR,
        VMCS_GUEST_TR_SELECTOR,
        VMCS_GUEST_ES_BASE,
        VMCS_GUEST_CS_BASE,
        VMCS_GUEST_SS_BASE,
        VMCS_GUEST_DS_BASE,
        VMCS_GUEST_FS_BASE,
        VMCS_GUEST_GS_BASE,
        VMCS_GUEST_LDTR_BASE,
        VMCS_GUEST_TR_BASE,
        VMCS_GUEST_ES_LIMIT,
        VMCS_GUEST_CS_LIMIT,
        VMCS_GUEST_SS_LIMIT,
        VMCS_GUEST_DS_LIMIT,
        VMCS_GUEST_FS_LIMIT,
        VMCS_GUEST_GS_LIMIT,
        VMCS_GUEST_LDTR_LIMIT,
        VMCS_GUEST_TR_LIMIT,
        VMCS_GUEST_ES_AR,
        VMCS_GUEST_CS_AR,
        VMCS_GUEST_SS_AR,
        VMCS_GUEST_DS_AR,
        VMCS_GUEST_FS_AR,
        VMCS_GUEST_GS_AR,
        VMCS_GUEST_LDTR_AR,
        VMCS_GUEST_TR_AR,
        VMCS_GUEST_GDTR_BASE,
        VMCS_GUEST_GDTR_LIMIT,
        VMCS_GUEST_IDTR_BASE,
        VMCS_GUEST_IDTR_LIMIT,
        VMCS_GUEST_CR0,
        VMCS_GUEST_CR3,
        VMCS_GUEST_CR4,
        VMCS_GUEST_EFER,
    ];
    fn sreg_field_name(idx: usize) -> &'static str {
        match idx {
            0..=7 => "guest_selector",
            8..=15 => "guest_base",
            16..=23 => "guest_limit",
            24..=31 => "guest_ar",
            32..=33 => "guest_gdtr",
            34..=35 => "guest_idtr",
            _ => "guest_ctrl",
        }
    }
    fn sreg_shadow_field(idx: usize) -> Option<u64> {
        if idx == (crate::syscall::VCPU_SREG_CR0 - crate::syscall::VCPU_REG_END) as usize {
            Some(VMCS_CTRL_CR0_READ_SHADOW)
        } else if idx == (crate::syscall::VCPU_SREG_CR4 - crate::syscall::VCPU_REG_END) as usize {
            Some(VMCS_CTRL_CR4_READ_SHADOW)
        } else {
            None
        }
    }
    fn sreg_effective(idx: usize, value: u64) -> u64 {
        if idx == (crate::syscall::VCPU_SREG_CR0 - crate::syscall::VCPU_REG_END) as usize {
            // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
            let fixed0 = unsafe { read_msr(IA32_VMX_CR0_FIXED0) };
            // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
            let fixed1 = unsafe { read_msr(IA32_VMX_CR0_FIXED1) };
            (value | (fixed0 & !(CR0_PE | CR0_PG)) | CR0_NE) & fixed1
        } else if idx == (crate::syscall::VCPU_SREG_CR4 - crate::syscall::VCPU_REG_END) as usize {
            // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
            let fixed0 = unsafe { read_msr(IA32_VMX_CR4_FIXED0) };
            // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
            let fixed1 = unsafe { read_msr(IA32_VMX_CR4_FIXED1) };
            // W7 (linux-guest-init): fixed0 as probed on this nested
            // carrier carries VMXE, and KVM's nested guest-state check
            // binds it into the L2's VMCS field \u{2014} authoring CR4 without
            // it fails VM-entry (vm_instruction_error=0x5). The bit stays;
            // the cr4_mask+shadow pair is what keeps the guest's own
            // `mov cr4` writes from #GP-ing on it.
            (value | fixed0) & fixed1
        } else if idx == (crate::syscall::VCPU_SREG_EFER - crate::syscall::VCPU_REG_END) as usize {
            // W7 (linux-guest-init corr): compose LMA instead of landing
            // the authored word verbatim \u{2014} a door-authored EFER carries
            // SCE|LME|NXE but never LMA (hardware derives it from
            // LME&&PG), and a verbatim write would let the
            // `sync_ia32e_entry_bit` re-glue clear entry bit9 while the
            // guest is in IA-32e. EFER is the last SREG_VMCS_FIELDS arm so
            // the live CR0 field already carries this apply's clamped
            // value when the arm runs.
            // W8 (sparse-init-null, corr F-W8SIN-REV-3): same
            // hardware-derivation rationale \u{2014} `EFER.LMA` is not
            // door-writable (a guest `wrmsr` carries SCE/LME/NXE while LMA
            // reads back but clears on write; `emulate_cr0_write` owns the
            // live tracking). Union of both legs: forward the authored
            // door word AND re-derive LMA architecturally from authored
            // LME && landed CR0.PG \u{2014} strictly stronger on both axes: a
            // spurious authored LMA bit can no longer stick, and a missing
            // one is re-derived on the admitted door input.
            // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
            let cr0 = unsafe { vmread(VMCS_GUEST_CR0).unwrap_or(0) };
            let lma = if value & EFER_LME != 0 && cr0 & CR0_PG != 0 {
                EFER_LMA
            } else {
                0
            };
            (value & !EFER_LMA) | lma
        } else {
            value
        }
    }
    fn sync_ia32e_entry_bit(efer: u64) -> Result<(), VmxError> {
        const VM_ENTRY_IA32E_MODE: u64 = 1 << 9;
        // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
        unsafe {
            let mut ctls = vmread(VMCS_CTRL_VM_ENTRY_CONTROLS)?;
            if efer & EFER_LMA != 0 {
                ctls |= VM_ENTRY_IA32E_MODE;
            } else {
                ctls &= !VM_ENTRY_IA32E_MODE;
            }
            vmwrite_checked(VMCS_CTRL_VM_ENTRY_CONTROLS, ctls, "entry_ctls_ia32e_sync")
        }
    }
    pub(crate) fn emulate_cr0_write(value: u64) -> Result<(), VmxError> {
        // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
        unsafe {
            vmwrite(VMCS_GUEST_CR0, value)?;
            vmwrite(VMCS_CTRL_CR0_READ_SHADOW, value)?;
            let mut efer = vmread(VMCS_GUEST_EFER)?;
            if value & CR0_PG != 0 {
                efer |= EFER_LMA;
            } else {
                efer &= !EFER_LMA;
            }
            vmwrite(VMCS_GUEST_EFER, efer)?;
            sync_ia32e_entry_bit(efer)
        }
    }
    pub(crate) fn emulate_cr4_write(value: u64) -> Result<(), VmxError> {
        // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
        let fixed0 = unsafe { read_msr(IA32_VMX_CR4_FIXED0) };
        // SAFETY: callee contract -- the MSR is architecturally defined under this path's feature gate.
        let fixed1 = unsafe { read_msr(IA32_VMX_CR4_FIXED1) };
        // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
        unsafe {
            vmwrite(VMCS_GUEST_CR4, (value | fixed0) & fixed1)?;
            vmwrite(VMCS_CTRL_CR4_READ_SHADOW, value)
        }
    }
    pub(crate) fn configure_vmcs_guest_state(
        sregs: &mut crate::parked_image::VcpuSregImage,
    ) -> Result<(), VmxError> {
        // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
        unsafe {
            for idx in 0..crate::parked_image::VCPU_SREG_IMAGE_LEN {
                vmwrite_checked(
                    SREG_VMCS_FIELDS[idx],
                    sreg_effective(idx, sregs.get(idx)),
                    sreg_field_name(idx),
                )?;
                // W7 (linux-guest-init): CR0/CR4 read shadows carry the
                // authored (pre-clamp) value \u{2014} the guest's own `mov from
                // cr` reads the image it wrote, not the fixed0-forced
                // effective.
                if let Some(shadow) = sreg_shadow_field(idx) {
                    vmwrite_checked(shadow, sregs.get(idx), "sreg read shadow")?;
                }
            }

            vmwrite_checked(VMCS_GUEST_RIP, 0, "guest_rip")?;
            vmwrite_checked(VMCS_GUEST_RSP, 0, "guest_rsp")?;
            // Bit 1 is the architecturally reserved 1 \u{2014} the reset value.
            vmwrite_checked(VMCS_GUEST_RFLAGS, 0x2, "guest_rflags")?;

            vmwrite_checked(VMCS_GUEST_DR7, sregs.evolved.dr7, "guest_dr7")?;
            vmwrite_checked(
                VMCS_GUEST_SYSENTER_CS,
                sregs.evolved.sysenter_cs,
                "guest_sysenter_cs",
            )?;
            vmwrite_checked(
                VMCS_GUEST_SYSENTER_ESP,
                sregs.evolved.sysenter_esp,
                "guest_sysenter_esp",
            )?;
            vmwrite_checked(
                VMCS_GUEST_SYSENTER_EIP,
                sregs.evolved.sysenter_eip,
                "guest_sysenter_eip",
            )?;
            vmwrite_checked(VMCS_GUEST_PAT, sregs.evolved.pat, "guest_pat")?;
            // EFER lands via the door image (`SREG_VMCS_FIELDS` \u{2014} authored
            // at the door, real-mode 0 at create).
            vmwrite_checked(
                VMCS_GUEST_DEBUGCTL,
                sregs.evolved.debugctl,
                "guest_debugctl",
            )?;
            // SMBASE stays at its zeroed-alloc value: the field is valid
            // only for SMM delivery (the payload never takes one), and
            // nested-VMX hypervisors expose a reduced vmwrite surface
            // where it is a reserved component.

            vmwrite_checked(
                VMCS_GUEST_ACTIVITY_STATE,
                sregs.evolved.activity,
                "activity_state",
            )?;
            vmwrite_checked(
                VMCS_GUEST_INTERRUPTIBILITY,
                sregs.evolved.interruptibility,
                "interruptibility",
            )?;
            vmwrite_checked(
                VMCS_GUEST_PENDING_DEBUG_EXCEPTIONS,
                sregs.evolved.pending_debug,
                "pending_debug_exceptions",
            )?;
            vmwrite_checked(VMCS_GUEST_VMCS_LINK_POINTER, !0u64, "vmcs_link_pointer")?;
        }
        // Same re-sync source, unified across the w7-lgi/w8-sin merge:
        // the LANDED VMCS field, not the stash and not a re-derive of the
        // stash \u{2014} under the unioned compose the landed field IS the
        // composed value, and reading it back also tracks any masking the
        // write itself applied.
        // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
        sync_ia32e_entry_bit(unsafe { vmread(VMCS_GUEST_EFER) }?)?;
        sregs.clear_dirty();
        Ok(())
    }
    pub(crate) fn apply_sregs_to_vmcs(
        sregs: &mut crate::parked_image::VcpuSregImage,
    ) -> Result<u32, VmxError> {
        let dirty = sregs.dirty_mask();
        let mut applied = 0u32;
        for (idx, field) in SREG_VMCS_FIELDS.iter().enumerate() {
            if dirty & (1u64 << idx) == 0 {
                continue;
            }
            // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
            unsafe {
                vmwrite_checked(
                    *field,
                    sreg_effective(idx, sregs.get(idx)),
                    sreg_field_name(idx),
                )?;
                if let Some(shadow) = sreg_shadow_field(idx) {
                    vmwrite_checked(shadow, sregs.get(idx), "sreg read shadow")?;
                }
            }
            if idx == (crate::syscall::VCPU_SREG_EFER - crate::syscall::VCPU_REG_END) as usize {
                // Re-sync from the landed field, not the raw stash \u{2014} the
                // stash's LMA bit is meaningless (see `sreg_effective`),
                // and under the unioned compose the landed field carries
                // exactly the re-derived value the w7-lgi leg would
                // compute, plus whatever the vmwrite itself masked.
                // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
                let landed = unsafe { vmread(VMCS_GUEST_EFER) }?;
                sync_ia32e_entry_bit(landed)?;
            }
            applied += 1;
        }
        sregs.clear_dirty();
        Ok(applied)
    }
    pub(crate) fn sync_sregs_from_vmcs(
        sregs: &mut crate::parked_image::VcpuSregImage,
    ) -> Result<(), VmxError> {
        for (idx, field) in SREG_VMCS_FIELDS.iter().enumerate() {
            // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
            let value = unsafe { vmread(*field)? };
            sregs.sync(idx, value);
        }
        // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
        sregs.evolved = unsafe {
            crate::parked_image::VmxGuestState {
                interruptibility: vmread(VMCS_GUEST_INTERRUPTIBILITY)?,
                activity: vmread(VMCS_GUEST_ACTIVITY_STATE)?,
                pending_debug: vmread(VMCS_GUEST_PENDING_DEBUG_EXCEPTIONS)?,
                dr7: vmread(VMCS_GUEST_DR7)?,
                sysenter_cs: vmread(VMCS_GUEST_SYSENTER_CS)?,
                sysenter_esp: vmread(VMCS_GUEST_SYSENTER_ESP)?,
                sysenter_eip: vmread(VMCS_GUEST_SYSENTER_EIP)?,
                pat: vmread(VMCS_GUEST_PAT)?,
                debugctl: vmread(VMCS_GUEST_DEBUGCTL)?,
            }
        };
        Ok(())
    }
    fn seed(block: u64, paging: bool) -> vm::VcpuSregImage {
        BANK.lock().unwrap().clear();
        let mut image = vm::VcpuSregImage::new(CR0_NE, CR4_VMXE);
        image.set(36, 0x50033 | if paging { CR0_PG } else { 0 });
        image.set(38, CR4_VMXE | 0x20);
        image.set(39, 0x901 | if paging { EFER_LMA } else { 0 });
        image.evolved.interruptibility = block;
        configure_vmcs_guest_state(&mut image).unwrap();
        image
    }

    fn restore(image: &mut vm::VcpuSregImage) -> (u64, bool) {
        BANK.lock().unwrap().clear();
        configure_vmcs_guest_state(image).unwrap();
        unsafe {
            let cr0 = vmread(VMCS_GUEST_CR0).unwrap();
            let efer = vmread(VMCS_GUEST_EFER).unwrap();
            let paging = cr0 & CR0_PG != 0;
            assert_eq!(efer & EFER_LMA != 0, paging);
            assert_eq!(
                vmread(VMCS_CTRL_VM_ENTRY_CONTROLS).unwrap() & (1 << 9) != 0,
                paging
            );
            (vmread(VMCS_GUEST_INTERRUPTIBILITY).unwrap(), paging)
        }
    }

    pub fn roundtrip(block: u64, paging: bool, write: Option<bool>) -> (u64, bool) {
        let mut image = seed(block, paging);
        if let Some(paging) = write {
            emulate_cr0_write(0x50033 | if paging { CR0_PG } else { 0 }).unwrap();
        }
        let fields = [VMCS_GUEST_CR0, VMCS_GUEST_CR4, VMCS_GUEST_EFER];
        let expected = fields.map(|field| unsafe { vmread(field).unwrap() });
        sync_sregs_from_vmcs(&mut image).unwrap();
        let restored = restore(&mut image);
        for (field, value) in fields.into_iter().zip(expected) {
            assert_eq!(unsafe { vmread(field).unwrap() }, value);
        }
        restored
    }

    pub fn registers() {
        let fields = [
            VMCS_GUEST_INTERRUPTIBILITY,
            VMCS_GUEST_ACTIVITY_STATE,
            VMCS_GUEST_PENDING_DEBUG_EXCEPTIONS,
            VMCS_GUEST_DR7,
            VMCS_GUEST_SYSENTER_CS,
            VMCS_GUEST_SYSENTER_ESP,
            VMCS_GUEST_SYSENTER_EIP,
            VMCS_GUEST_PAT,
            VMCS_GUEST_DEBUGCTL,
        ];
        let reset = [0, 0, 0, 0x400, 0, 0, 0, 0x0007_0406_0007_0406, 0];
        let evolved = [
            8,
            1,
            0x1000,
            0x401,
            0x10,
            0x12340,
            0x56780,
            0x0007_0406_0007_0400,
            1,
        ];
        BANK.lock().unwrap().clear();
        configure_vmcs_guest_state(&mut vm::VcpuSregImage::new(CR0_NE, CR4_VMXE)).unwrap();
        for (field, value) in fields.iter().zip(reset) {
            assert_eq!(unsafe { vmread(*field).unwrap() }, value);
        }
        let mut cases = 0;
        for cpu in 0..2 {
            for paging in [false, true] {
                for variant in 0..2 {
                    let mut image = seed(0, paging);
                    let values = if variant == 0 { reset } else { evolved };
                    for (field, value) in fields.iter().zip(values) {
                        unsafe { vmwrite(*field, value).unwrap() };
                    }
                    // Distinct syscall addresses detect wrong-field or sibling copies.
                    unsafe { vmwrite(VMCS_GUEST_SYSENTER_EIP, values[6] + cpu * 0x1000).unwrap() };
                    sync_sregs_from_vmcs(&mut image).unwrap();
                    restore(&mut image);
                    for (idx, field) in fields.iter().enumerate() {
                        let expected = values[idx] + if idx == 6 { cpu * 0x1000 } else { 0 };
                        assert_eq!(unsafe { vmread(*field).unwrap() }, expected);
                        cases += 1;
                    }
                }
                for value in [false, true] {
                    assert_eq!(roundtrip(8, paging, Some(value)), (8, value));
                    let mut image = seed(8, paging);
                    let cr4 = CR4_VMXE | if value { 0x20 } else { 0 };
                    emulate_cr4_write(cr4).unwrap();
                    sync_sregs_from_vmcs(&mut image).unwrap();
                    restore(&mut image);
                    assert_eq!(unsafe { vmread(VMCS_GUEST_CR4).unwrap() }, cr4);
                    image.set(39, if value { 0x901 } else { 0x101 });
                    apply_sregs_to_vmcs(&mut image).unwrap();
                    sync_sregs_from_vmcs(&mut image).unwrap();
                    let expected = unsafe { vmread(VMCS_GUEST_EFER).unwrap() };
                    configure_vmcs_guest_state(&mut image).unwrap();
                    assert_eq!(unsafe { vmread(VMCS_GUEST_EFER).unwrap() }, expected);
                }
            }
        }
        println!("evolved field roundtrips: {cases} checks; 9 fields; 2 CPUs; reset/evolved palettes; paging=0,1; live CR0/CR4/EFER folds; 0 mismatches");
        assert_eq!(cases, 72);
    }
}
// Same Life/System abstraction and NMI/IRET hardware steps as the SMP audit;
// add CR0.PG and replay live capture/restore instead of a clear-state predicate.
struct State {
    life: Life,
    paging: [bool; 2],
}

fn state_copy(s: &State) -> State {
    State {
        life: life_copy(&s.life),
        paging: s.paging,
    }
}

fn state_visit(mut n: State, seen: &mut HashSet<String>, todo: &mut VecDeque<State>) {
    for c in &mut n.life.s.cpus {
        if (1..32).contains(&c.staged_inject_age) {
            c.staged_inject_age = 31;
        }
    }
    let l = &n.life;
    let key = format!(
        "{:?}/{:?}/{:?}/{:?}/{:?}/{:?}/{:?}",
        l.s.vm, l.s.cpus, l.current, l.ever, l.block, l.active, n.paging
    );
    if seen.insert(key) {
        todo.push_back(n);
    }
}

fn state_graph() {
    let seed = State {
        life: Life {
            s: System::new(2),
            current: None,
            ever: [false; 2],
            block: [0; 2],
            active: [false; 2],
            path: Vec::new(),
        },
        paging: [false; 2],
    };
    let mut seen = HashSet::new();
    let mut todo = VecDeque::new();
    state_visit(seed, &mut seen, &mut todo);
    let mut edges = 0;
    let mut nested = 0;
    let mut stale = 0;
    while let Some(s) = todo.pop_front() {
        let mut n = state_copy(&s);
        if n.life.s.door(2).is_ok() {
            edges += 1;
            state_visit(n, &mut seen, &mut todo);
        }
        for cpu in 0..2 {
            for write in [None, Some(false), Some(true)] {
                let mut n = state_copy(&s);
                lifecycle::set(s.life.current, true);
                let cleared = lifecycle::ensure_current_vmcs(&lifecycle::Vmcs(cpu as u64)).unwrap();
                if cleared || !s.life.ever[cpu] {
                    let restored = projected::roundtrip(s.life.block[cpu], s.paging[cpu], None);
                    stale += usize::from(restored.1 != s.paging[cpu]);
                    n.life.block[cpu] = restored.0;
                    n.paging[cpu] = restored.1;
                    n.life.current = Some(cpu);
                }
                let o = n.life.s.step(cpu, n.life.block[cpu], 0x200);
                if o.vector() == Some(2) && o.armed() {
                    nested += usize::from(n.life.active[cpu]);
                    n.life.active[cpu] = true;
                    n.life.block[cpu] |= 8;
                }
                let expected = (n.life.block[cpu], write.unwrap_or(s.paging[cpu]));
                let restored = projected::roundtrip(n.life.block[cpu], s.paging[cpu], write);
                stale += usize::from(restored != expected);
                n.life.block[cpu] = restored.0;
                n.paging[cpu] = restored.1;
                n.life.current = Some(cpu);
                n.life.ever[cpu] = true;
                lifecycle::mark_vmcs_launched();
                edges += 1;
                state_visit(n, &mut seen, &mut todo);
            }
            if s.life.active[cpu] {
                let mut n = state_copy(&s);
                n.life.active[cpu] = false;
                n.life.block[cpu] &= !8;
                edges += 1;
                state_visit(n, &mut seen, &mut todo);
            }
        }
        LOG.lock().unwrap().clear();
    }
    println!("VMCS state closure: {} states; {edges} transitions; {nested} nested-NMI violations; {stale} stale-CR restores; live capture/re-author/CR0 fold; 2 CPUs; PG=0,1; NMI/IRET; age quotient", seen.len());
    assert_eq!((nested, stale), (0, 0));
}

fn main() {
    match std::env::args().nth(1).unwrap().as_str() {
        "registers" => projected::registers(),
        "state" => state_graph(),
        _ => prior_main(),
    }
}
