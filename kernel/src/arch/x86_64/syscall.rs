//! # System Call Interface
//!
//! Handles x86_64 `syscall`/`sysret` configuration and the low-level entry point.

<<<<<<< HEAD
use crate::sched::scheduler::THREADS;
=======
use crate::ipc::message::MessageRegisters;
use crate::sched::lifetime::{self, SwitchTarget, TcbIdentity};
use crate::sched::scheduler::{self, SwitchCompletion, THREADS};
>>>>>>> origin/solo-integration
use crate::sched::tcb::ThreadState;
use core::arch::asm;
use core::sync::atomic::{AtomicU64, Ordering};

/// F-PU-3 (w25-ucv-aliasing): one atomic cell of the per-CPU usercopy
/// recovery triple in [`CpuLocal`].
///
/// The `copy_from_user`/`copy_to_user` arming asm stores to these bytes
/// GS-relatively (`mov gs:[16]/[96]/[104]`); an aligned 64-bit `mov` is
/// already an atomic machine store on x86_64, and this wrapper makes the
/// Rust side honest — every Rust access goes through
/// `load`/`store` with an explicit [`Ordering`], so a remote CPU's
/// `usercopy_redirect_target` scan can never race a non-atomic Rust
/// access against the GS stores.
///
/// `repr(transparent)` over `AtomicU64` keeps the layout byte-identical
/// to the `u64` it replaces (AtomicU64 is itself `repr(transparent)` over
/// `u64`), so the GS offsets 16/96/104 are unchanged.
///
/// `PartialEq<u64>`/`Debug` read through a `Relaxed` load so the
/// sibling-owned `bringup-self-tests` assertions in
/// `kernel/src/syscall/mod.rs` (`assert_eq!(field, 0)`) keep compiling
/// while remaining atomic reads.
#[repr(transparent)]
#[derive(Default)]
pub struct UsercopyRecoveryCell(AtomicU64);

impl UsercopyRecoveryCell {
    pub const fn new(value: u64) -> Self {
        Self(AtomicU64::new(value))
    }

    #[inline]
    pub fn load(&self, ordering: Ordering) -> u64 {
        self.0.load(ordering)
    }

    #[inline]
    pub fn store(&self, value: u64, ordering: Ordering) {
        self.0.store(value, ordering);
    }

    /// fix-w25-fault-entry (F-FE-9): atomic claim for the disarm
    /// sweep — CAS the arm epoch, so a slot is cleared only while it
    /// still carries THIS arm's tag.
    #[inline]
    pub fn compare_exchange(
        &self,
        current: u64,
        new: u64,
        success: Ordering,
        failure: Ordering,
    ) -> Result<u64, u64> {
        self.0.compare_exchange(current, new, success, failure)
    }
}

impl PartialEq<u64> for UsercopyRecoveryCell {
    #[inline]
    fn eq(&self, other: &u64) -> bool {
        self.0.load(Ordering::Relaxed) == *other
    }
}

impl PartialEq<UsercopyRecoveryCell> for u64 {
    #[inline]
    fn eq(&self, other: &UsercopyRecoveryCell) -> bool {
        other.0.load(Ordering::Relaxed) == *self
    }
}

impl core::fmt::Debug for UsercopyRecoveryCell {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Debug::fmt(&self.0.load(Ordering::Relaxed), f)
    }
}

// MSR registers
const IA32_EFER: u32 = 0xC000_0080;
const IA32_STAR: u32 = 0xC000_0081;
const IA32_LSTAR: u32 = 0xC000_0082;
const IA32_FMASK: u32 = 0xC000_0084;
const IA32_GS_BASE: u32 = 0xC000_0101;
const IA32_KERNEL_GS_BASE: u32 = 0xC000_0102;

/// Initialize system call MSRs for a specific core.
pub fn init_core(cpu_id: usize) {
    // Defensive: CPU_LOCAL has 4 entries; skip if out of range (matches
    // the guard in tss::init_core). Without the r02b-i1-logical-topology
    // feature, cpu_id may be a raw APIC ID > 3 on non-contiguous hardware.
    if cpu_id >= 4 {
        return;
    }
    // SAFETY: `rdmsr` -- privileged op; operands/options declare the effects.
    unsafe {
        // Enable SCE (System Call Enable) in EFER
        let mut efer_low: u32;
        let mut efer_high: u32;
        asm!("rdmsr", in("ecx") IA32_EFER, out("eax") efer_low, out("edx") efer_high);
        efer_low |= 1; // Bit 0 is SCE
        asm!("wrmsr", in("ecx") IA32_EFER, in("eax") efer_low, in("edx") efer_high);

        // Configure STAR: CS/SS for user and kernel mode
        // AMD SYSRET does not force RPL=3 on SS. It just sets SS = STAR[63:48] + 8.
        // Therefore, STAR[63:48] MUST include RPL=3 so that SS ends up with RPL=3.
        let kernel_cs = 0x08u16; // KCode (index 1)
        let sysret_cs = 0x13u16; // UCode (0x20) - 16 = 0x10, but we MUST add RPL=3!
        let star_high: u32 = ((sysret_cs as u32) << 16) | (kernel_cs as u32);
        asm!("wrmsr", in("ecx") IA32_STAR, in("eax") 0, in("edx") star_high);

        // LSTAR: System call entry point
        let lstar = syscall_entry as *const () as usize as u64;
        asm!("wrmsr", in("ecx") IA32_LSTAR, in("eax") lstar as u32, in("edx") (lstar >> 32) as u64 as u32);

        // FMASK: RFLAGS bits masked at syscall entry (F-22-11, Phase
        // 22.4a). IF (bit 9, 0x200) | TF (bit 8, 0x100) | DF (bit 10,
        // 0x400) | IOPL (bits 12-13, 0x3000) | NT (bit 14, 0x4000) |
        // AC (bit 18, 0x40000). DF/TF are the smuggling primitives:
        // DF=1 reverses usercopy `rep movsb` (kernel-stack corruption),
        // TF=1 livelocks on #DB-per-instruction; NT is masked
        // defense-in-depth (iretq ignores it in 64-bit mode, but the
        // flag must never cross the Ring-3 boundary). syscall_entry
        // also emits `cld` so DF hygiene does not depend on this MSR
        // alone.
        let fmask = 0x47700;
        asm!("wrmsr", in("ecx") IA32_FMASK, in("eax") fmask, in("edx") 0);

        // GS_BASE & KERNEL_GS_BASE: Point to CPU_LOCAL[cpu_id] for stack switching
        let gs_base = &raw mut CPU_LOCAL[cpu_id] as usize as u64;
        asm!("wrmsr", in("ecx") IA32_GS_BASE, in("eax") gs_base as u32, in("edx") (gs_base >> 32) as u32);
        asm!("wrmsr", in("ecx") IA32_KERNEL_GS_BASE, in("eax") gs_base as u32, in("edx") (gs_base >> 32) as u32);
    }
}

/// Initialize system call MSRs on BSP.
pub fn init() {
    init_core(0);
    crate::serial_println!("[KERN] System call interface (syscall/sysret) configured");
}

/// System call entry point (trampoline).
///
/// Preserves registers, switches stack, and calls the Rust dispatcher.
// SAFETY: naked asm routine -- the asm body is the entire function; register effects are explicit.
#[unsafe(naked)]
pub unsafe extern "C" fn syscall_entry() {
    core::arch::naked_asm!(
        // F-22-11 (22.4a): DF is masked by IA32_FMASK on real hardware,
        // but belt-and-suspenders `cld` first makes kernel DF hygiene
        // unconditional — no Rust/compiled `rep movsb`/`stosb` on this
        // path may ever inherit a Ring-3 DF=1.
        "cld",
        // Switch to kernel stack
        "swapgs",
        "mov gs:[0], rsp",       // Save user RSP into GS base struct
        "mov rsp, gs:[8]",       // Load kernel RSP from GS base struct
        // fix-w25-fault-entry (F-FE-4): backstop clear of the
        // committed-fastpath marker (gs:[112]). Any syscall entry on
        // this CPU proves the previous consume leg ran to completion
        // (it is uninterruptible: IF=0, and NMI/#MC/#DF never re-enter
        // this stub), so a marker still armed here is stale residue
        // from a consume that faulted mid-leg. The leg clears it
        // itself in the normal case; this line only bounds the
        // deferral window a remote TCB destroy consults.
        // corr-w25-fix-fault-entry-rev (F-FER-4): gs:[128] (armed)
        // clears first -- the armed sentinel is always the first
        // field disarmed and the last published, so armed==1 only
        // ever names a fully-published (idx,gen) triple.
        "mov qword ptr gs:[128], 0",
        "mov qword ptr gs:[112], 0",

        // Push SyscallFrame
        "push rcx",              // User RIP
        "push r11",              // User RFLAGS
        "push gs:[0]",           // User RSP
        "push r15",
        "push r14",
        "push r13",
        "push r12",
        "push r10",
        "push r9",
        "push r8",
        "push rbp",
        "push rbx",
        "push rdi",
        "push rsi",
        "push rdx",
        "push rax",              // Syscall number

        // Check if fastpath candidate
        "cmp rax, 33",           // SYS_CALL
        "je 10f",
        "cmp rax, 34",           // SYS_REPLY_RECV
        "je 10f",
        "jmp 11f",               // Go to slowpath

        "10:",
        // Call fastpath lookup
        "mov rdi, rsp",          // Pass SyscallFrame pointer
        "call {try_fastpath_lookup}",

        "cmp rax, 1",
        "je 20f",                // Success! Switch context and return

        "11:",
        // Slow path: Dispatch to Rust
        "mov rdi, rsp",
        "call {dispatcher}",

        // Restore context from SyscallFrame
        "add rsp, 8",            // Skip RAX
        "pop rdx",
        "pop rsi",
        "pop rdi",
        "pop rbx",
        "pop rbp",
        "pop r8",
        "pop r9",
        "pop r10",
        "pop r12",
        "pop r13",
        "pop r14",
        "pop r15",

        "mov r11, [rsp + 8]",    // user RFLAGS
        "mov rcx, [rsp + 16]",   // user RIP
        "mov rsp, [rsp]",        // user RSP
        // F-22-12 invariant (verified 22.4b): IF=0 is guaranteed here —
        // SYSCALL masked IF via IA32_FMASK and every kernel `sti` is a
        // `was_enabled`-guarded restore, so only non-maskable vectors
        // (NMI/#MC/#DF, all IST-stacked) can enter the swapgs→sysretq
        // window, where GS.base is already the user's. Therefore:
        // handlers reachable in the syscall-exit window must not
        // perform gs-relative memory access. Staged RCX/R11 come only
        // from the entry-pushed SyscallFrame (hardware-saved canonical
        // values), so sysretq cannot #GP in-window.
        "swapgs",
        "sysretq",

        "20:",
        // Fastpath success!
        // Write mock switch_to frame on current thread's stack (below the SyscallFrame at rsp)
        // so that if it is resumed via slowpath switch_to, it returns to fastpath_resume_trampoline.
        "lea rax, [rip + {fastpath_resume}]",
        "mov [rsp - 8], rax",
        "mov qword ptr [rsp - 16], 0", // r15
        "mov qword ptr [rsp - 24], 0", // r14
        "mov qword ptr [rsp - 32], 0", // r13
        "mov qword ptr [rsp - 40], 0", // r12
        "mov qword ptr [rsp - 48], 0", // rbp
        "mov qword ptr [rsp - 56], 0", // rbx

        // Switch CR3 to target VSpace
        "mov rax, gs:[24]",      // Target CR3
        "mov cr3, rax",          // Switch CR3

        // Switch stack pointer to target thread's kernel stack frame
        "mov rsp, gs:[88]",      // rsp = target's SyscallFrame pointer

        // AUD-055: publish the outgoing context only after CR3 and RSP have
        // moved to the incoming thread. This runs on the incoming stack.
        "sub rsp, 8",
        "call {complete_fastpath_switch}",
        "add rsp, 8",

        // Restore target's callee-saved registers from its SyscallFrame
        "mov rbp, [rsp + 40]",
        "mov rbx, [rsp + 32]",
        "mov r12, [rsp + 72]",
        "mov r13, [rsp + 80]",
        "mov r14, [rsp + 88]",
        "mov r15, [rsp + 96]",

        // a-fp-corr (F-FP-1-1): r8/r9/r10 are contract registers on
        // every delivery (the slowpath's write-set includes them),
        // not scratch — pop them from the kframe the same way
        // fastpath_resume_trampoline does instead of resuming with
        // whatever kernel state they held at entry.
        "mov r8, [rsp + 48]",
        "mov r9, [rsp + 56]",
        "mov r10, [rsp + 64]",

        // Load payload registers from gs:
        "mov rax, gs:[56]",      // Target RAX
        "mov rsi, gs:[64]",      // Target RSI
        "mov rdi, gs:[72]",      // Target RDI
        "mov rdx, gs:[80]",      // Target RDX

        // Restore target's user state and switch stack to user stack
        "mov r11, [rsp + 112]",  // target user RFLAGS
        "mov rcx, [rsp + 120]",  // target user RIP
        "mov rsp, [rsp + 104]",  // target user RSP
        // fix-w25-fault-entry (F-FE-4): the kframe is now fully
        // consumed — every committed field was already loaded, and
        // the resumed stack is the user one. Disarm the
        // committed-fastpath marker BEFORE swapgs/sysretq: a remote
        // TCB destroy consulting gs:[112] past this point may reclaim
        // the target stack immediately, since nothing reads it again.
        // KERNEL_GS is still the kernel's here (swapgs has not run),
        // so the gs:[128]/gs:[112] stores name this CPU's own record.
        // corr-w25-fix-fault-entry-rev (F-FER-4): armed (gs:[128])
        // clears first -- same sentinel-first disarm as the backstop.
        "mov qword ptr gs:[128], 0",
        "mov qword ptr gs:[112], 0",

        // F-22-12 invariant (verified 22.4b): same exit window as the
        // slowpath — IF=0 holds, and the staged frame fields are the
        // target thread's own entry-saved (hardware-canonical) values.
        // No handler reachable here may perform gs-relative access.
        "swapgs",
        "sysretq",

        dispatcher = sym crate::syscall::dispatch,
        try_fastpath_lookup = sym try_fastpath_lookup,
        fastpath_resume = sym crate::arch::x86_64::context::fastpath_resume_trampoline,
        complete_fastpath_switch = sym complete_fastpath_switch,
    );
}

#[derive(Clone, Copy)]
struct FastpathSwitch {
    completion: SwitchCompletion,
    old_vspace: u64,
    new_vspace: u64,
}

static mut FASTPATH_SWITCH: [Option<FastpathSwitch>; 4] = [None; 4];

/// Runs in the incoming thread's context after the fastpath assembly has
/// installed its CR3 and kernel stack. Completes the outgoing TCB exactly once.
#[unsafe(no_mangle)]
pub extern "C" fn complete_fastpath_switch() {
    let cpu = crate::mm::tlb::current_cpu_index();
    if cpu >= 4 {
        return;
    }
    crate::mm::tlb::synchronize_current_vspace(cpu);
    let record = unsafe { FASTPATH_SWITCH[cpu].take() };
    if let Some(record) = record {
        crate::mm::vmm::update_vspace_affinity(
            crate::mm::address::PhysAddr::new(record.old_vspace),
            crate::mm::address::PhysAddr::new(record.new_vspace),
            cpu,
        );
        scheduler::complete_switch_out_record(record.completion);
    }
}

/// Struct placed at KERNEL_GS_BASE to handle stack switching.
#[repr(C)]
pub struct CpuLocal {
    pub user_rsp: u64,   // offset 0
    pub kernel_rsp: u64, // offset 8
    // F-PU-3 (w25-ucv-aliasing): the usercopy recovery triple is
    // atomic-typed — the GS asm stores to offsets 16/96/104 remain
    // plain atomic machine stores; every Rust access goes through
    // `UsercopyRecoveryCell::{load,store}` with explicit orderings.
    pub usercopy_recover_rip: UsercopyRecoveryCell, // offset 16
    pub target_cr3: u64,                            // offset 24
    pub target_rsp: u64,                            // offset 32
    pub target_rip: u64,                            // offset 40
    pub target_rflags: u64,                         // offset 48
    pub target_rax: u64,                            // offset 56
    pub target_rsi: u64,                            // offset 64
    pub target_rdi: u64,                            // offset 72
    pub target_rdx: u64,                            // offset 80
    pub target_kframe: u64,                         // offset 88
    pub usercopy_start_rip: UsercopyRecoveryCell,   // offset 96
    pub usercopy_end_rip: UsercopyRecoveryCell,     // offset 104
    // fix-w25-fault-entry (F-FE-4): committed-fastpath marker +
    // generation re-verify record. Each commit stores
    // `fastpath_armed` = 0 FIRST (corr-w25-fix-fault-entry-rev
    // F-FER-4: a stale armed bit must never cover the (idx,gen)
    // rewrite) and = 1 LAST (release); the consume leg and the entry
    // backstop clear gs:[128] then gs:[112] once the kframe reads
    // complete -- the window a remote TCB destroy must defer reclaim
    // across is exactly armed==1. `fastpath_rx_idx`/`fastpath_rx_gen`
    // name the consumed thread's (idx+1, generation) incarnation so
    // the destroy-side re-verify binds the deferral to that exact
    // incarnation, never a recycled slot.
    pub fastpath_rx_idx: UsercopyRecoveryCell, // offset 112
    pub fastpath_rx_gen: UsercopyRecoveryCell, // offset 120
    pub fastpath_armed: UsercopyRecoveryCell,  // offset 128
    // fix-w25-fault-entry (F-FE-9): per-slot arm epoch — published
    // FIRST in each copy's arm sequence so a disarming thread (which
    // may have migrated off the arming CPU mid-copy) can prove
    // slot-ownership by epoch equality before clearing a stale armed
    // triple. A foreign re-arm flips the epoch first, so a sweep can
    // never kill another thread's live arm.
    pub usercopy_arm_epoch: UsercopyRecoveryCell, // offset 136
}

// F-PU-3 (w25-ucv-aliasing): the atomic repr is layout-transparent —
// `UsercopyRecoveryCell` wraps `AtomicU64` (itself transparent over
// `u64`), so the GS-visible offsets the asm writes are byte-identical.
const _: () = {
    assert!(core::mem::size_of::<UsercopyRecoveryCell>() == 8);
    assert!(core::mem::align_of::<UsercopyRecoveryCell>() == 8);
    assert!(core::mem::size_of::<CpuLocal>() == 18 * 8);
    assert!(core::mem::offset_of!(CpuLocal, usercopy_recover_rip) == 16);
    assert!(core::mem::offset_of!(CpuLocal, usercopy_start_rip) == 96);
    assert!(core::mem::offset_of!(CpuLocal, usercopy_end_rip) == 104);
    // fix-w25-fault-entry: the F-FE-4 marker lives at gs:[112] — the
    // consume leg and the entry backstop clear it through the GS base;
    // a moved offset there is a silent contract break.
    assert!(core::mem::offset_of!(CpuLocal, fastpath_armed) == 128);
    assert!(core::mem::offset_of!(CpuLocal, fastpath_rx_idx) == 112);
    assert!(core::mem::offset_of!(CpuLocal, fastpath_rx_gen) == 120);
    assert!(core::mem::offset_of!(CpuLocal, usercopy_arm_epoch) == 136);
};

pub static mut CPU_LOCAL: [CpuLocal; 4] = [
    CpuLocal {
        user_rsp: 0,
        kernel_rsp: 0,
        usercopy_recover_rip: UsercopyRecoveryCell::new(0),
        target_cr3: 0,
        target_rsp: 0,
        target_rip: 0,
        target_rflags: 0,
        target_rax: 0,
        target_rsi: 0,
        target_rdi: 0,
        target_rdx: 0,
        target_kframe: 0,
        usercopy_start_rip: UsercopyRecoveryCell::new(0),
        usercopy_end_rip: UsercopyRecoveryCell::new(0),
        fastpath_rx_idx: UsercopyRecoveryCell::new(0),
        fastpath_rx_gen: UsercopyRecoveryCell::new(0),
        fastpath_armed: UsercopyRecoveryCell::new(0),
        usercopy_arm_epoch: UsercopyRecoveryCell::new(0),
    },
    CpuLocal {
        user_rsp: 0,
        kernel_rsp: 0,
        usercopy_recover_rip: UsercopyRecoveryCell::new(0),
        target_cr3: 0,
        target_rsp: 0,
        target_rip: 0,
        target_rflags: 0,
        target_rax: 0,
        target_rsi: 0,
        target_rdi: 0,
        target_rdx: 0,
        target_kframe: 0,
        usercopy_start_rip: UsercopyRecoveryCell::new(0),
        usercopy_end_rip: UsercopyRecoveryCell::new(0),
        fastpath_rx_idx: UsercopyRecoveryCell::new(0),
        fastpath_rx_gen: UsercopyRecoveryCell::new(0),
        fastpath_armed: UsercopyRecoveryCell::new(0),
        usercopy_arm_epoch: UsercopyRecoveryCell::new(0),
    },
    CpuLocal {
        user_rsp: 0,
        kernel_rsp: 0,
        usercopy_recover_rip: UsercopyRecoveryCell::new(0),
        target_cr3: 0,
        target_rsp: 0,
        target_rip: 0,
        target_rflags: 0,
        target_rax: 0,
        target_rsi: 0,
        target_rdi: 0,
        target_rdx: 0,
        target_kframe: 0,
        usercopy_start_rip: UsercopyRecoveryCell::new(0),
        usercopy_end_rip: UsercopyRecoveryCell::new(0),
        fastpath_rx_idx: UsercopyRecoveryCell::new(0),
        fastpath_rx_gen: UsercopyRecoveryCell::new(0),
        fastpath_armed: UsercopyRecoveryCell::new(0),
        usercopy_arm_epoch: UsercopyRecoveryCell::new(0),
    },
    CpuLocal {
        user_rsp: 0,
        kernel_rsp: 0,
        usercopy_recover_rip: UsercopyRecoveryCell::new(0),
        target_cr3: 0,
        target_rsp: 0,
        target_rip: 0,
        target_rflags: 0,
        target_rax: 0,
        target_rsi: 0,
        target_rdi: 0,
        target_rdx: 0,
        target_kframe: 0,
        usercopy_start_rip: UsercopyRecoveryCell::new(0),
        usercopy_end_rip: UsercopyRecoveryCell::new(0),
        fastpath_rx_idx: UsercopyRecoveryCell::new(0),
        fastpath_rx_gen: UsercopyRecoveryCell::new(0),
        fastpath_armed: UsercopyRecoveryCell::new(0),
        usercopy_arm_epoch: UsercopyRecoveryCell::new(0),
    },
];

pub fn set_kernel_stack(rsp: u64) {
    let cpu = crate::mm::tlb::current_cpu_index();
    if cpu >= 4 {
        return;
    }
    // SAFETY: `CPU_LOCAL` is the per-CPU static table; the `cpu` bound above keeps the index in range.
    unsafe {
        CPU_LOCAL[cpu].kernel_rsp = rsp;
    }
}

/// a-fp-corr (F-FP-1-1): the reply leg's commit — the verbatim twin
/// of the slowpath's `tx_frame` write-set in mod.rs's reply leg. The
/// client's `r14` out-ptr gets the same `write_recv_output_to_vspace`
/// copyout every `ipc_call` exposes, and `copyout_failed` writes only
/// `SYS_ERR_IPC_COPYOUT` (other fields untouched) — identical to the
/// slowpath's C3 contract. The reply door refuses caps and extra
/// words (`r9`/`r10` != 0), so the deposited set is structurally
/// empty here.
/// IPC-FASE3 (ADR-IPC-FASE3): the report is the send-leg shape minus
/// the badge — rsi carries the replying server's tid, rdi=0, r10=0.
fn fastpath_reply_commit(
    frame: &crate::syscall::SyscallFrame,
    tx_frame: &mut crate::syscall::SyscallFrame,
    tx_vspace: crate::mm::address::PhysAddr,
    tx_vspace_gen: u64,
    server_tid: u64,
) {
    let msg = crate::ipc::message::MessageRegisters::one_word(frame.rdx, frame.rsi);
    let cap_slots: [u64; 3] = [0; 3];
    let cap_count = 0usize;
    let mut copyout_failed = false;
    let tx_out_ptr = tx_frame.r14;
    if tx_out_ptr != 0 {
        if tx_vspace != crate::mm::address::PhysAddr::ZERO {
            if let Err(err) = crate::syscall::write_recv_output_to_vspace(
                tx_vspace,
                tx_vspace_gen,
                tx_out_ptr,
                server_tid,
                &msg,
                &cap_slots,
                cap_count,
            ) {
                copyout_failed = true;
                crate::serial_println!(
                    "[FASTPATH] SYS_REPLY_RECV copy_to_user failed: {}",
                    err
                );
            }
        } else {
            copyout_failed = true;
            crate::serial_println!(
                "[FASTPATH] SYS_REPLY_RECV copy_to_user failed: target has no VSpace"
            );
        }
    }
    if copyout_failed {
        // C3 (PLAN-PHASE9 9.1): typed error, never a success shape
        // over an unwritten buffer — the remaining fields stay as
        // saved, exactly like the slowpath leg.
        tx_frame.rax = crate::syscall::SYS_ERR_IPC_COPYOUT;
    } else {
        tx_frame.r9 = cap_count as u64;
        if cap_count > 0 {
            tx_frame.r12 = cap_slots[0];
        } else {
            tx_frame.r12 = 0;
        }
        tx_frame.rdx = frame.rdx;
        tx_frame.rax = frame.rsi;
        // IPC-FASE3 (ADR-IPC-FASE3): rsi reports the server's tid on
        // the reply leg — the send-leg's provenance field; a reply
        // carries no minted badge, so rdi=0. r10 is not echoed.
        tx_frame.rsi = server_tid;
        tx_frame.rdi = 0;
        tx_frame.r8 = 0;
        tx_frame.r10 = 0;
        // F-22-2 (22.4e): R13 is reserved — pass 0, do not echo a
        // stale register.
        tx_frame.r13 = 0;
        // a-sys-corr (F-SYS-1-2): R14 the same — pass 0, never the
        // caller's out-ptr VA.
        tx_frame.r14 = 0;
    }
}

// SAFETY: `no_mangle` -- the symbol name is the asm/firmware entry contract.
#[unsafe(no_mangle)]
pub extern "C" fn try_fastpath_lookup(frame: &mut crate::syscall::SyscallFrame) -> u64 {
    crate::sched::scheduler::clear_last_switched_out();
    let cpu = crate::mm::tlb::current_cpu_index();
    // Defensive: without r02b-i1-logical-topology, cpu may be a raw APIC
    // ID > 3. Fall back to slowpath instead of OOB-accessing CORE_QUEUES.
    if cpu >= 4 {
        return 0;
    }
    crate::mm::tlb::synchronize_current_vspace(cpu);
    let current_idx = match crate::sched::scheduler::current_thread_idx() {
        Some(idx) => idx,
        None => return 0,
    };

    let mut current_thread_lock = THREADS[current_idx].lock();
    let current_entry = match current_thread_lock.as_mut() {
        Some(entry) => entry,
        None => return 0,
    };

    if current_entry.sched_ctx.remaining == 0 {
        return 0;
    }

    if frame.rax == 33 {
        // SYS_CALL
        if frame.r10 != 0 || frame.r9 != 0 {
            return 0; // fastpath doesn't support extra words/caps
        }

        // F-12 (PLAN-PHASE28 28.3): an armed CALL (r15 = timeout µs)
        // must take the slowpath — the fastpath never pushes a
        // TimerEvent and its resume path has no ipc_timed_out check,
        // so a deadline armed here could never lapse.
        if frame.r15 != 0 {
            return 0;
        }

        let root_cnode = match current_entry.tcb.cspace_root.as_ref() {
            Some(cap) if cap.cap_type == crate::cap::capability::CapType::CNode => {
                cap.object_handle()
            }
            _ => return 0,
        };

        let mut cap_space = match crate::cap::space::CAP_SPACE.try_lock() {
            Some(lk) => lk,
            None => return 0,
        };
        let endpoint_cap = match cap_space.lookup_slot_cap_gated(root_cnode, frame.rdi) {
            Some(cap)
                if cap.cap_type == crate::cap::capability::CapType::Endpoint
                    && cap.has_right(crate::cap::capability::CapRights::WRITE) =>
            {
                cap
            }
            _ => return 0,
        };

        let ep = match cap_space.endpoint_mut(endpoint_cap.object_ref) {
            Some(ep) => ep,
            None => return 0,
        };

        // C2-D5 (feature `pi-inheritance-order`): the receiver is selected
        // by effective priority (FIFO tie-break), not the FIFO head.
        // Best-effort (IPC Fase 6): a contended node aborts the O(n) scan
        // and the leg returns 0 like every fastpath miss.
        #[cfg(feature = "pi-inheritance-order")]
        let receiver_idx = match ep.select_recv_ordered() {
            Some(idx) => idx,
            None => return 0,
        };
        #[cfg(not(feature = "pi-inheritance-order"))]
        let receiver_idx = match ep.recv_head() {
            Some(idx) => idx,
            None => return 0,
        };

        let mut receiver_lock = match THREADS[receiver_idx].try_lock() {
            Some(lk) => lk,
            None => return 0,
        };
        let receiver_entry = match receiver_lock.as_mut() {
            Some(entry) => entry,
            None => return 0,
        };

        if receiver_entry.tcb.is_migrating
            || receiver_entry.tcb.dying
            || receiver_entry.tcb.assigned_cpu != current_entry.tcb.assigned_cpu
            || receiver_entry.tcb.active_on_cpu.is_some()
            || receiver_entry.tcb.state != ThreadState::BlockedOnReceive
        {
            return 0;
        }

        // corr-w25-ipc-pairing (F-ITA-REV-1 / F-IT-REV-2): a standing
        // reply_owed debt needs the slowpath's gate + displaced-debt
        // resolve — this leg cannot take a third THREADS lock or run
        // a post-hold resolve, so a busy debt defers to the slowpath
        // CALL arm; the install below then lands on a free slot.
        if !receiver_entry.tcb.reply_owed.is_none() {
            return 0;
        }

        // IPC-FASE1: a bound receiver's declared window + buffer
        // out-block are slowpath machinery — the fastpath writes
        // registers only.
        if receiver_entry.tcb.ipc_buffer.is_some() {
            return 0;
        }

        let rx_frame_addr = receiver_entry.tcb.syscall_frame;
        if rx_frame_addr == 0 {
            return 0;
        }
        // SAFETY: `rx_frame_addr` is the receiver's recorded syscall frame on its kernel stack; reborrow under the entry hold.
        let rx_frame = unsafe { &mut *(rx_frame_addr as *mut crate::syscall::SyscallFrame) };
        if rx_frame.rax != 34 {
            // SYS_REPLY_RECV
            return 0;
        }
        if rx_frame.r14 != 0 {
            // C3 (PLAN-PHASE9 9.2, found by the ipc_copyout fixture): this
            // fastpath delivers register-only and never writes the
            // receiver's out buffer. A REPLY_RECV server that requested one
            // must take the slowpath, which performs the vspace copyout and
            // its typed-error contract — never a silently-unwritten buffer.
            return 0;
        }

        let current_identity = TcbIdentity::new(current_idx, current_entry.tcb.generation);
        let receiver_identity = TcbIdentity::new(receiver_idx, receiver_entry.tcb.generation);
        if lifetime::claim_blocked_handoff(
            receiver_entry.tcb.state,
            receiver_entry.tcb.active_on_cpu,
            receiver_entry.tcb.assigned_cpu,
            cpu as u8,
            receiver_entry.tcb.is_migrating,
            receiver_entry.tcb.dying,
        )
        .is_err()
        {
            return 0;
        }

        let mut q = match crate::sched::scheduler::CORE_QUEUES[cpu as usize].try_lock() {
            Some(lk) => lk,
            None => return 0,
        };

        let peer = match ep.pop_recv_already_locked(receiver_idx, receiver_entry) {
            Some(peer) => peer,
            None => return 0,
        };
        if peer.idx != receiver_idx || peer.generation != receiver_identity.generation {
            return 0;
        }

        // C2-D3/D4 (feature `pi-inheritance`): the popped receiver is now the
        // endpoint's engaged counterpart — a queued send head donates to it.
        // try_lock only: current+receiver locks are already held, so a
        // contended head defers to the next donation event (bounded
        // staleness, D8).
        #[cfg(feature = "pi-inheritance")]
        if let Some(head_idx) = ep.send_head() {
            if head_idx != current_idx && head_idx != receiver_idx {
                if let Some(mut head_guard) = THREADS[head_idx].try_lock() {
                    if let Some(head_entry) = head_guard.as_mut() {
                        if !head_entry.tcb.dying {
                            let head_eff = head_entry.tcb.effective_priority;
                            head_entry.tcb.pi_donated_to = Some(receiver_idx);
                            receiver_entry.tcb.donated_by = crate::sched::pi::apply_offer(
                                receiver_entry.tcb.donated_by,
                                head_idx,
                                head_eff,
                            );
                            receiver_entry.tcb.effective_priority =
                                crate::sched::pi::recompute_effective(
                                    receiver_entry.tcb.priority,
                                    receiver_entry.tcb.donated_by,
                                );
                        }
                    }
                }
            }
        }

        // Fastpath success!
        // Save caller's context and enter the quiescence fence; the completion
        // hook runs in the incoming context after CR3/RSP move.
        current_entry.tcb.context.rip = frame.user_rip;
        current_entry.tcb.context.rsp = frame.user_rsp;
        current_entry.tcb.context.rflags = frame.user_rflags;
<<<<<<< HEAD
        current_entry.tcb.state = ThreadState::BlockedOnReceive;
        // SAFETY: `LAST_SWITCHED_OUT` indexes the per-CPU static table; bounds on this path keep the index in range.
        unsafe {
            crate::sched::scheduler::LAST_SWITCHED_OUT[cpu] = Some(current_idx);
        }
        current_entry.tcb.reply_thread = Some(receiver_idx);
        // corr-w25-ipc-pairing: gated above — a busy debt defers its
        // displaced resolve to the slowpath gate, so this slot is free
        // here. The stamp records the caller's generation (F-IT-REV-4).
        receiver_entry.tcb.reply_owed = Some(current_idx);
        receiver_entry.tcb.reply_owed_gen = current_entry.tcb.generation;
        // C2-D3 (feature `pi-inheritance`): the caller now reply-waits on the
        // receiver — record the donation on the already-held entries. The
        // receiver is being made runnable, so it is never a mid-chain donor
        // at this instant.
        #[cfg(feature = "pi-inheritance")]
        {
            current_entry.tcb.pi_donated_to = Some(receiver_idx);
            let donor_eff = current_entry.tcb.effective_priority;
            receiver_entry.tcb.donated_by = crate::sched::pi::apply_offer(
                receiver_entry.tcb.donated_by,
                current_idx,
                donor_eff,
            );
            receiver_entry.tcb.effective_priority = crate::sched::pi::recompute_effective(
                receiver_entry.tcb.priority,
                receiver_entry.tcb.donated_by,
            );
        }
=======
        let completion = match scheduler::begin_switch_out_locked(
            current_entry,
            current_idx,
            cpu as usize,
            SwitchTarget::Blocked(ThreadState::BlockedOnReceive),
        ) {
            Ok(completion) => completion,
            Err(_) => {
                ep.push_recv(receiver_idx);
                return 0;
            }
        };
        current_entry.tcb.set_reply_target(receiver_idx, receiver_identity.generation);
        receiver_entry.tcb.set_reply_target(current_idx, current_identity.generation);
>>>>>>> origin/solo-integration

        let frame_addr = frame as *mut crate::syscall::SyscallFrame as u64;
        current_entry.tcb.syscall_frame = frame_addr;

        // Populate switch_ctx for slowpath resume
        current_entry.switch_ctx.rsp = frame_addr - 56;

        receiver_entry.tcb.state = ThreadState::Running;
        receiver_entry.tcb.active_on_cpu = Some(cpu as u8);

        // F-ARCH-REV-1-2 (arch-r1-corr): the fastpath switch bypasses
        // `execute_switch`'s owner flush — mirror it here while
        // THREADS[current] and CORE_QUEUES[cpu] are both already held
        // (the in-queue helper's own try_lock would fail on the held
        // TCB). The save brackets clear_ts/set_ts so no FPU-class
        // instruction runs under TS=1 inside the queue hold — a live
        // owner record never survives this switch either.
        if q.fpu_owner == Some(current_idx) {
            crate::arch::x86_64::context::clear_ts();
            // SAFETY: callee contract -- `state` names a live FpuState under the FPU gate.
            unsafe {
                crate::arch::x86_64::context::fpu_save(&mut current_entry.tcb.fpu_state);
            }
            crate::arch::x86_64::context::set_ts();
            q.fpu_owner = None;
        }

        q.current = Some(receiver_idx);
        receiver_entry.sched_ctx.replenish(q.local_ticks);

        let sender_tid = current_entry.tcb.tid;

        // F-MM-1-1: the droppable affinity-mask update is gone — the
        // pending-vspace publish below (and the entry-time
        // synchronize) maintain the authoritative live records.
        let new_vspace = receiver_entry.tcb.vspace_root;
<<<<<<< HEAD
=======
        unsafe {
            FASTPATH_SWITCH[cpu] = Some(FastpathSwitch {
                completion,
                old_vspace: old_vspace.as_u64(),
                new_vspace: new_vspace.as_u64(),
            });
        }
>>>>>>> origin/solo-integration

        // a-fp-corr (F-FP-1-1): the receiver's frame gets the slowpath
        // receiver-leg contract write-set verbatim (mod.rs SYS_CALL
        // commit) — a later resume through fastpath_resume_trampoline
        // full-pops every field, so the saved frame must carry the
        // whole contract, not just the four CPU_LOCAL payload regs.
        // The CALL door refused caps/extra words (`r9`/`r10` != 0), so
        // the deposited set is structurally empty.
        let cap_count = 0usize;
        let cap_slots: [u64; 3] = [0; 3];
        rx_frame.rdx = frame.rdx;
        rx_frame.rsi = sender_tid;
        rx_frame.rdi = endpoint_cap.badge;
        rx_frame.rax = frame.rsi;
        rx_frame.r8 = frame.r8;
        rx_frame.r9 = cap_count as u64;
        rx_frame.r10 = frame.r10;
        if cap_count > 0 {
            rx_frame.r12 = cap_slots[0];
        } else {
            rx_frame.r12 = 0;
        }
        // F-22-2 (22.4e): R13 was the receive-window input — now
        // reserved; pass 0, do not echo the caller's stale register.
        rx_frame.r13 = 0;
        // a-sys-corr (F-SYS-1-2): R14 the same — pass 0, never the
        // caller's out-ptr VA.
        rx_frame.r14 = 0;

        // SAFETY: `CPU_LOCAL[cpu]` indexes the per-CPU static; `cpu` from `current_cpu_index` stays inside the 4-entry table.
        unsafe {
            // Update CPU_LOCAL and TSS with receiver's kernel stack top!
            let rx_kstack = receiver_entry.tcb.kernel_stack_top;
            CPU_LOCAL[cpu].kernel_rsp = rx_kstack;
            crate::arch::x86_64::tss::set_rsp0(rx_kstack);

            CPU_LOCAL[cpu].target_cr3 = receiver_entry.tcb.vspace_root.as_u64();
            CPU_LOCAL[cpu].target_rsp = rx_frame.user_rsp;
            CPU_LOCAL[cpu].target_rip = rx_frame.user_rip;
            CPU_LOCAL[cpu].target_rflags = rx_frame.user_rflags;
            CPU_LOCAL[cpu].target_rax = frame.rsi; // message word0
            CPU_LOCAL[cpu].target_rsi = sender_tid;
            CPU_LOCAL[cpu].target_rdi = endpoint_cap.badge;
            CPU_LOCAL[cpu].target_rdx = frame.rdx; // label
            CPU_LOCAL[cpu].target_kframe = rx_frame_addr;
            // fix-w25-fault-entry (F-FE-4): arm the committed-consume
            // marker LAST -- F-FER-4 disarms it FIRST so a stale armed
            // bit never covers the (idx,gen) rewrite; the leg clears
            // gs:[128]+gs:[112] once every kframe read is done.
            CPU_LOCAL[cpu].fastpath_armed.store(0, Ordering::Release);
            CPU_LOCAL[cpu]
                .fastpath_rx_idx
                .store((receiver_idx + 1) as u64, Ordering::Release);
            CPU_LOCAL[cpu]
                .fastpath_rx_gen
                .store(receiver_entry.tcb.generation, Ordering::Release);
            CPU_LOCAL[cpu].fastpath_armed.store(1, Ordering::Release);
        }
        // fix-w25-fault-entry (F-FE-8): the receiver's recorded
        // syscall_frame is consumed by the leg this commit armed —
        // mark it dead now so the field never names a completed
        // (stale) frame while the thread runs on to user.
        receiver_entry.tcb.syscall_frame = 0;

        // crate::serial_println!("[FASTPATH CALL] current_idx={} -> receiver_idx={}, rip={:#x}, rsp={:#x}, rax={:#x}",
        //     current_idx, receiver_idx, rx_frame.user_rip, rx_frame.user_rsp, frame.rsi);

        crate::mm::tlb::publish_pending_vspace(cpu, new_vspace);
        return 1;
    } else if frame.rax == 34 {
        // SYS_REPLY_RECV
        if frame.r10 != 0 || frame.r9 != 0 {
            return 0;
        }

<<<<<<< HEAD
        // F-12 (PLAN-PHASE28 28.3): an armed REPLY_RECV (r15 = deadline
        // for the next-client wait) must take the slowpath — the
        // fastpath never pushes a TimerEvent and its resume path has
        // no ipc_timed_out check, so the deadline could never lapse.
        if frame.r15 != 0 {
            return 0;
        }

        if frame.r14 != 0 {
            // C3 (PLAN-PHASE10 10.1): the chained delivery writes the next
            // client's message into CPU_LOCAL registers only — a REPLY_RECV
            // that requested a receive out-struct must take the slowpath,
            // which performs the vspace copyout and its typed-error
            // contract (the 9.2 CALL-arm gate, applied to the reply arm).
            return 0;
        }

        // IPC-FASE1: a bound server's declared window, buffered
        // envelope, and buffer out-block are slowpath machinery.
        if current_entry.tcb.ipc_buffer.is_some() {
            return 0;
        }

        // IPC-FASE4-corr (F-IPC4-REV-1): a server bound to a
        // notification parks here in exactly the shape the
        // bound-signal consult splices (BlockedOnReceive +
        // blocked_on Endpoint + no reply link), but this park's
        // resume carries no bound-signal consume -- the slowpath owns
        // that class (entry + resume consume). Refuse the park shape
        // like the buffer gate above.
        if current_entry.tcb.bound_notification.is_some() {
            return 0;
        }

        let reply_idx = match current_entry.tcb.reply_owed.take() {
            Some(idx) => idx,
=======
        let reply_identity = match current_entry.tcb.take_reply_target_any() {
            Some(identity) => identity,
>>>>>>> origin/solo-integration
            None => return 0,
        };
        let reply_idx = reply_identity.index;

        let mut client_lock = match THREADS[reply_idx].try_lock() {
            Some(lk) => lk,
            None => {
<<<<<<< HEAD
                current_entry.tcb.reply_owed = Some(reply_idx);
=======
                current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
>>>>>>> origin/solo-integration
                return 0;
            }
        };
        let client_entry = match client_lock.as_mut() {
            Some(entry) => entry,
            None => {
                drop(client_lock);
<<<<<<< HEAD
                current_entry.tcb.reply_owed = Some(reply_idx);
=======
                current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
>>>>>>> origin/solo-integration
                return 0;
            }
        };

<<<<<<< HEAD
        // a-ipc-corr (F-IPC-1-6): the T4c.3 identity check — the consumed
        // `reply_owed` is only honored for a client whose `reply_thread`
        // actually names THIS server. A stale binding (the client's
        // timeout cleared its own reply_thread, never the server's
        // reply_owed) would otherwise let this server inject word0+label
        // into a call bound for a DIFFERENT server. Refuse to the
        // slowpath, which drops the torn binding at its own gate.
        if client_entry.tcb.reply_thread != Some(current_idx) {
            drop(client_lock);
            current_entry.tcb.reply_owed = Some(reply_idx);
=======
        if client_entry.tcb.generation != reply_identity.generation
            || client_entry.tcb.dying
            || client_entry.tcb.active_on_cpu.is_some()
        {
            drop(client_lock);
            current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
>>>>>>> origin/solo-integration
            return 0;
        }

        if client_entry.tcb.is_migrating {
            drop(client_lock);
<<<<<<< HEAD
            current_entry.tcb.reply_owed = Some(reply_idx);
=======
            current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
>>>>>>> origin/solo-integration
            return 0;
        }

        if client_entry.tcb.assigned_cpu != current_entry.tcb.assigned_cpu {
            drop(client_lock);
<<<<<<< HEAD
            current_entry.tcb.reply_owed = Some(reply_idx);
=======
            current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
>>>>>>> origin/solo-integration
            return 0;
        }

        if client_entry.tcb.state != ThreadState::BlockedOnReceive {
            drop(client_lock);
<<<<<<< HEAD
            current_entry.tcb.reply_owed = Some(reply_idx);
            return 0;
        }

        // IPC-FASE1: a bound client's reply out-block lives in its
        // bound buffer via phys — the fastpath writes registers only.
        if client_entry.tcb.ipc_buffer.is_some() {
            drop(client_lock);
            current_entry.tcb.reply_owed = Some(reply_idx);
=======
            current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
>>>>>>> origin/solo-integration
            return 0;
        }

        let tx_frame_addr = client_entry.tcb.syscall_frame;
        if tx_frame_addr == 0 {
            drop(client_lock);
<<<<<<< HEAD
            current_entry.tcb.reply_owed = Some(reply_idx);
=======
            current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
>>>>>>> origin/solo-integration
            return 0;
        }
        // SAFETY: `tx_frame_addr` is the client's recorded syscall frame on its kernel stack; reborrow under the entry hold.
        let tx_frame = unsafe { &mut *(tx_frame_addr as *mut crate::syscall::SyscallFrame) };

        // a-fp-corr (F-FP-1-1): the gate that stood here is gone —
        // `tx_frame.rax != 33` was dead by construction (reply_owed
        // binds CALL-framed clients only) and it probed `rsi` where
        // the ABI's out-ptr field is `r14`. There is no refusal left:
        // a client carrying an out-ptr now gets the same
        // write_recv_output_to_vspace copyout the slowpath performs
        // (fastpath_reply_commit below) instead of being pushed off
        // the fastpath.

        current_entry.tcb.syscall_frame = frame as *mut crate::syscall::SyscallFrame as u64;

        // Try to pop next client
        let root_cnode = match current_entry.tcb.cspace_root.as_ref() {
            Some(cap) if cap.cap_type == crate::cap::capability::CapType::CNode => {
                cap.object_handle()
            }
            _ => {
                drop(client_lock);
<<<<<<< HEAD
                current_entry.tcb.reply_owed = Some(reply_idx);
=======
                current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
>>>>>>> origin/solo-integration
                return 0;
            }
        };

        let mut cap_space = match crate::cap::space::CAP_SPACE.try_lock() {
            Some(lk) => lk,
            None => {
                drop(client_lock);
<<<<<<< HEAD
                current_entry.tcb.reply_owed = Some(reply_idx);
=======
                current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
>>>>>>> origin/solo-integration
                return 0;
            }
        };
        let endpoint_cap = match cap_space.lookup_slot_cap_gated(root_cnode, frame.rdi) {
            Some(cap)
                if cap.cap_type == crate::cap::capability::CapType::Endpoint
                    && cap.has_right(crate::cap::capability::CapRights::READ) =>
            {
                cap
            }
            _ => {
                drop(client_lock);
<<<<<<< HEAD
                current_entry.tcb.reply_owed = Some(reply_idx);
=======
                current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
>>>>>>> origin/solo-integration
                return 0;
            }
        };

        let ep = match cap_space.endpoint_mut(endpoint_cap.object_ref) {
            Some(ep) => ep,
            None => {
                drop(client_lock);
<<<<<<< HEAD
                current_entry.tcb.reply_owed = Some(reply_idx);
=======
                current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
>>>>>>> origin/solo-integration
                return 0;
            }
        };

        // C2-D5 (feature `pi-inheritance-order`): the next client is
        // selected by effective priority (FIFO tie-break), not the FIFO
        // head. Best-effort (IPC Fase 6): a contended node aborts the
        // O(n) scan and the leg parks the server like an empty queue
        // (BlockedOnReceive + push_recv + return 1) -- no slowpath
        // fallback on this arm.
        let next_client_idx = match {
            #[cfg(feature = "pi-inheritance-order")]
            {
                ep.select_send_ordered()
            }
            #[cfg(not(feature = "pi-inheritance-order"))]
            {
                ep.send_head()
            }
        } {
            Some(idx) => idx,
            None => {
                let mut q = match crate::sched::scheduler::CORE_QUEUES[cpu as usize].try_lock() {
                    Some(lk) => lk,
                    None => {
                        drop(client_lock);
<<<<<<< HEAD
                        current_entry.tcb.reply_owed = Some(reply_idx);
=======
                        current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
>>>>>>> origin/solo-integration
                        return 0;
                    }
                };

                current_entry.tcb.context.rip = frame.user_rip;
                current_entry.tcb.context.rsp = frame.user_rsp;
                current_entry.tcb.context.rflags = frame.user_rflags;
<<<<<<< HEAD
                current_entry.tcb.state = ThreadState::BlockedOnReceive;
                // SAFETY: `LAST_SWITCHED_OUT` indexes the per-CPU static table; bounds on this path keep the index in range.
                unsafe {
                    crate::sched::scheduler::LAST_SWITCHED_OUT[cpu] = Some(current_idx);
                }
=======
                let completion = match scheduler::begin_switch_out_locked(
                    current_entry,
                    current_idx,
                    cpu as usize,
                    SwitchTarget::Blocked(ThreadState::BlockedOnReceive),
                ) {
                    Ok(completion) => completion,
                    Err(_) => {
                        drop(client_lock);
                        drop(current_thread_lock);
                        ep.push_recv(current_idx);
                        return 0;
                    }
                };
>>>>>>> origin/solo-integration

                // Populate switch_ctx for slowpath resume
                let frame_addr = frame as *mut crate::syscall::SyscallFrame as u64;
                current_entry.tcb.syscall_frame = frame_addr;
                current_entry.switch_ctx.rsp = frame_addr - 56;

                client_entry.tcb.state = ThreadState::Running;
                client_entry.tcb.active_on_cpu = Some(cpu as u8);
                // a-ipc-corr (F-IPC-1-5): the reply was delivered —
                // consume the client's reply link so a stale
                // `reply_thread = Some(server)` cannot suppress the
                // cancel arm on the client's NEXT unrelated wait or
                // feed a forged pairing to a later reply leg.
                client_entry.tcb.reply_thread = None;
                // C2-D3/D7 (feature `pi-inheritance`): the reply wait ended —
                // release the client's donation record on the server
                // (current). Both entries are already locked here.
                #[cfg(feature = "pi-inheritance")]
                {
                    client_entry.tcb.pi_donated_to = None;
                    current_entry.tcb.donated_by = crate::sched::pi::apply_release(
                        current_entry.tcb.donated_by,
                        reply_idx,
                    );
                    current_entry.tcb.effective_priority =
                        crate::sched::pi::recompute_effective(
                            current_entry.tcb.priority,
                            current_entry.tcb.donated_by,
                        );
                }

                // F-ARCH-REV-1-2 (arch-r1-corr): same mirror as the CALL
                // arm — this switch also bypasses `execute_switch`'s
                // owner flush, so the live owner record is captured on
                // the owning CPU before `q.current` repoints, while
                // THREADS[current] and the queue lock are already held.
                if q.fpu_owner == Some(current_idx) {
                    crate::arch::x86_64::context::clear_ts();
                    // SAFETY: callee contract -- `state` names a live FpuState under the FPU gate.
                    unsafe {
                        crate::arch::x86_64::context::fpu_save(
                            &mut current_entry.tcb.fpu_state,
                        );
                    }
                    crate::arch::x86_64::context::set_ts();
                    q.fpu_owner = None;
                }

                q.current = Some(reply_idx);
                client_entry.sched_ctx.replenish(q.local_ticks);

                // F-MM-1-1: the droppable affinity-mask update is gone
                // — the pending-vspace publish below maintains the
                // authoritative live records.
                let new_vspace = client_entry.tcb.vspace_root;
<<<<<<< HEAD
=======
                unsafe {
                    FASTPATH_SWITCH[cpu] = Some(FastpathSwitch {
                        completion,
                        old_vspace: old_vspace.as_u64(),
                        new_vspace: new_vspace.as_u64(),
                    });
                }
>>>>>>> origin/solo-integration

                // a-fp-corr (F-FP-1-1): commit the full slowpath
                // reply-leg contract — the r14 out-ptr copyout plus
                // the r9/r12/r8/r10/r13/r14 register set (typed
                // SYS_ERR_IPC_COPYOUT on copyout failure, like C3).
                fastpath_reply_commit(
                    frame,
                    tx_frame,
                    client_entry.tcb.vspace_root,
                    client_entry.tcb.vspace_generation,
                    current_entry.tcb.tid,
                );

                // SAFETY: `CPU_LOCAL[cpu]` indexes the per-CPU static; `cpu` from `current_cpu_index` stays inside the 4-entry table.
                unsafe {
                    // Update CPU_LOCAL and TSS with client's kernel stack top!
                    let client_kstack = client_entry.tcb.kernel_stack_top;
                    CPU_LOCAL[cpu].kernel_rsp = client_kstack;
                    crate::arch::x86_64::tss::set_rsp0(client_kstack);

                    CPU_LOCAL[cpu].target_cr3 = client_entry.tcb.vspace_root.as_u64();
                    CPU_LOCAL[cpu].target_rsp = tx_frame.user_rsp;
                    CPU_LOCAL[cpu].target_rip = tx_frame.user_rip;
                    CPU_LOCAL[cpu].target_rflags = tx_frame.user_rflags;
                    // a-fp-corr (F-FP-1-1): deliver the committed frame
                    // fields — rax carries SYS_ERR_IPC_COPYOUT on a
                    // failed copyout, and rsi/rdi stay the client's
                    // saved inputs exactly like the slowpath leaves
                    // them (they are not reply-leg outputs).
                    CPU_LOCAL[cpu].target_rax = tx_frame.rax;
                    CPU_LOCAL[cpu].target_rsi = tx_frame.rsi;
                    CPU_LOCAL[cpu].target_rdi = tx_frame.rdi;
                    CPU_LOCAL[cpu].target_rdx = tx_frame.rdx;
                    CPU_LOCAL[cpu].target_kframe = tx_frame_addr;
                    // fix-w25-fault-entry (F-FE-4): same
                    // committed-consume marker — generation
                    // re-verify on the destroy side binds the
                    // reclaim deferral to this incarnation.
                    // F-FER-4: disarm FIRST (see the F-FE-4 site).
                    CPU_LOCAL[cpu].fastpath_armed.store(0, Ordering::Release);
                    CPU_LOCAL[cpu]
                        .fastpath_rx_idx
                        .store((reply_idx + 1) as u64, Ordering::Release);
                    CPU_LOCAL[cpu]
                        .fastpath_rx_gen
                        .store(client_entry.tcb.generation, Ordering::Release);
                    CPU_LOCAL[cpu].fastpath_armed.store(1, Ordering::Release);
                }
                // fix-w25-fault-entry (F-FE-8): the client's recorded
                // syscall_frame is consumed by this leg — mark it
                // dead now.
                client_entry.tcb.syscall_frame = 0;

                // Drop client_lock and current_thread_lock before push_recv to avoid self-deadlock!
                drop(client_lock);
                drop(current_thread_lock);

                ep.push_recv(current_idx);

                // crate::serial_println!("[FASTPATH REPLY] current_idx={} -> client_idx={}, rip={:#x}, rsp={:#x}, rax={:#x}",
                //     current_idx, reply_idx, tx_frame.user_rip, tx_frame.user_rsp, frame.rsi);

                crate::mm::tlb::publish_pending_vspace(cpu, new_vspace);
                return 1;
            }
        };

        let mut next_client_lock = match THREADS[next_client_idx].try_lock() {
            Some(lk) => lk,
            None => {
                drop(client_lock);
<<<<<<< HEAD
                current_entry.tcb.reply_owed = Some(reply_idx);
=======
                current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
>>>>>>> origin/solo-integration
                return 0;
            }
        };
        let next_client_entry = match next_client_lock.as_mut() {
            Some(entry) => entry,
            None => {
                drop(next_client_lock);
                drop(client_lock);
<<<<<<< HEAD
                current_entry.tcb.reply_owed = Some(reply_idx);
=======
                current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
>>>>>>> origin/solo-integration
                return 0;
            }
        };

        if next_client_entry.tcb.assigned_cpu != current_entry.tcb.assigned_cpu
            || next_client_entry.tcb.dying
            || next_client_entry.tcb.is_migrating
            || next_client_entry.tcb.active_on_cpu.is_some()
            || next_client_entry.tcb.state != ThreadState::BlockedOnSend
        {
            drop(next_client_lock);
            drop(client_lock);
<<<<<<< HEAD
            current_entry.tcb.reply_owed = Some(reply_idx);
=======
            current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
>>>>>>> origin/solo-integration
            return 0;
        }

        let next_frame_addr = next_client_entry.tcb.syscall_frame;
        if next_frame_addr == 0 {
            drop(next_client_lock);
            drop(client_lock);
<<<<<<< HEAD
            current_entry.tcb.reply_owed = Some(reply_idx);
=======
            current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
>>>>>>> origin/solo-integration
            return 0;
        }
        // SAFETY: `next_frame_addr` is the next client's recorded syscall frame on its kernel stack; reborrow under the entry hold.
        let next_frame = unsafe { &mut *(next_frame_addr as *mut crate::syscall::SyscallFrame) };

        // a-ipc-corr (F-IPC-1-12): a mid-migration next client's
        // state/queue edits are in flight — refuse BEFORE the pop so
        // the migrator's own commit path is never raced and no
        // push_send_front restore is needed.
        if next_client_entry.tcb.is_migrating {
            drop(next_client_lock);
            drop(client_lock);
            current_entry.tcb.reply_owed = Some(reply_idx);
            return 0;
        }

        // a-ipc-corr (F-IPC-1-3): the fastpath delivers registers only
        // — a queued send carrying capabilities must take the
        // slowpath's ipc_deposit_and_commit. Refuse before pop.
        // a-fp-corr (F-FP-1-1): same class — a multi-word send carries
        // words beyond word0 that ride only the server's r14
        // out-struct; the door refused non-zero server r14, so those
        // words are undeliverable here. The slowpath serves them (or
        // flags r8=1 on an r14==0 server); refuse rather than
        // silently truncate the message.
        let next_has_caps = next_client_entry.tcb.ipc_message.info.extra_caps != 0
            || next_client_entry
                .tcb
                .ipc_message
                .cap_transfer
                .iter()
                .any(|slot| slot.is_some())
            || next_client_entry.tcb.ipc_message.info.length > 1;
        if next_has_caps {
            drop(next_client_lock);
            drop(client_lock);
            current_entry.tcb.reply_owed = Some(reply_idx);
            return 0;
        }

        // a-ipc-corr (F-IPC-1-3): the delivered badge is the SENDER's
        // committed badge — stamped into `ipc_badge` by its own send
        // door — never the server's endpoint_cap.badge on this reply
        // cap (provenance evasion otherwise).
        let next_badge = next_client_entry.tcb.ipc_badge;
        // a-ipc-corr (F-IPC-1-4): only a CALL-framed sender carries a
        // reply contract — a plain send completes at delivery and
        // unblocks, never parks on BlockedOnReceive with a reply link.
        let next_is_call = next_frame.rax == 33;

        let mut q = match crate::sched::scheduler::CORE_QUEUES[cpu as usize].try_lock() {
            Some(lk) => lk,
            None => {
                drop(next_client_lock);
                drop(client_lock);
<<<<<<< HEAD
                current_entry.tcb.reply_owed = Some(reply_idx);
=======
                current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
>>>>>>> origin/solo-integration
                return 0;
            }
        };

<<<<<<< HEAD
        let next_client = ep.pop_send_already_locked(next_client_idx, next_client_entry);
        // ipc-r1-corr (F-IPC-REV-1-1): revalidate the popped peer -
        // the same `gen + state == BlockedOnSend` gate the slowpath's
        // chained pick carries at its `filter(|peer| ..)` leg
        // (mod.rs). A queue-linked node that left BlockedOnSend is a
        // stale candidate: the pop already shed it (the next queued
        // candidate is head now), the refusal defers delivery to the
        // slowpath, and a non-BlockedOnSend peer is never delivered
        // to. The held THREADS guard discharges the generation arm
        // structurally (a locked slot cannot be recycled), but both
        // arms ride for parity with the slowpath shape.
        let next_client = next_client.filter(|peer| {
            peer.generation == next_client_entry.tcb.generation
                && next_client_entry.tcb.state == ThreadState::BlockedOnSend
        });
        if next_client.is_none() {
            drop(next_client_lock);
            drop(client_lock);
            current_entry.tcb.reply_owed = Some(reply_idx);
=======
        let next_peer = match ep.pop_send_already_locked(next_client_idx, next_client_entry) {
            Some(peer) => peer,
            None => {
                drop(next_client_lock);
                drop(client_lock);
                current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
                return 0;
            }
        };
        if next_peer.idx != next_client_idx
            || next_peer.generation != next_client_entry.tcb.generation
        {
            drop(next_client_lock);
            drop(client_lock);
            current_entry.tcb.set_reply_target(reply_identity.index, reply_identity.generation);
>>>>>>> origin/solo-integration
            return 0;
        }

        // a-fp-corr (F-FP-1-1): the old client's reply commit is the
        // same full slowpath contract as the no-next arm — r14
        // out-ptr copyout plus the r9/r12/r8/r10/r13/r14 register
        // set (typed SYS_ERR_IPC_COPYOUT on copyout failure).
        fastpath_reply_commit(
            frame,
            tx_frame,
            client_entry.tcb.vspace_root,
            client_entry.tcb.vspace_generation,
            current_entry.tcb.tid,
        );

        // Transition the old (quiescent) client to Ready.
        client_entry.tcb.state = ThreadState::Ready;
        client_entry.tcb.active_on_cpu = None;
<<<<<<< HEAD
        // a-ipc-corr (F-IPC-1-5): the reply was delivered — consume the
        // client's reply link (see the no-next arm above).
        client_entry.tcb.reply_thread = None;
        // C2-D3/D7 (feature `pi-inheritance`): the reply wait ended —
        // release the client's donation record on the server (current).
        // Both entries are already locked here.
        #[cfg(feature = "pi-inheritance")]
        {
            client_entry.tcb.pi_donated_to = None;
            current_entry.tcb.donated_by = crate::sched::pi::apply_release(
                current_entry.tcb.donated_by,
                reply_idx,
            );
            current_entry.tcb.effective_priority = crate::sched::pi::recompute_effective(
                current_entry.tcb.priority,
                current_entry.tcb.donated_by,
            );
        }
        let client_pri = client_entry.tcb.priority;
=======
        let client_identity = TcbIdentity::new(reply_idx, reply_identity.generation);
>>>>>>> origin/solo-integration
        drop(client_lock);
        if !crate::sched::scheduler::push_ready_checked_inner(
            &mut q,
            cpu as usize,
            reply_idx,
            client_identity,
        ) {
            crate::serial_println!(
                "[FASTPATH] reply chain: old client changed before enqueue"
            );
        }

<<<<<<< HEAD
        // a-ipc-corr (F-IPC-1-4): pair iff the queued frame is a CALL —
        // a plain send completes at delivery and the client unblocks.
        if next_is_call {
            next_client_entry.tcb.state = ThreadState::BlockedOnReceive;
            current_entry.tcb.reply_owed = Some(next_client_idx);
            // corr-w25-ipc-pairing (F-IT-REV-4): stamp the chained
            // client's generation alongside the install.
            current_entry.tcb.reply_owed_gen = next_client_entry.tcb.generation;
            next_client_entry.tcb.reply_thread = Some(current_idx);
        } else {
            next_client_entry.tcb.state = ThreadState::Ready;
            next_client_entry.tcb.active_on_cpu = None;
        }
        // C2-D3 (feature `pi-inheritance`): the next client now reply-waits
        // on the server — record the donation edge, then re-donate any new
        // send-queue head to the still-engaged counterpart (current).
        #[cfg(feature = "pi-inheritance")]
        if next_is_call {
            next_client_entry.tcb.pi_donated_to = Some(current_idx);
            let donor_eff = next_client_entry.tcb.effective_priority;
            current_entry.tcb.donated_by = crate::sched::pi::apply_offer(
                current_entry.tcb.donated_by,
                next_client_idx,
                donor_eff,
            );
            current_entry.tcb.effective_priority = crate::sched::pi::recompute_effective(
                current_entry.tcb.priority,
                current_entry.tcb.donated_by,
            );
        }
        #[cfg(feature = "pi-inheritance")]
        if let Some(head_idx) = ep.send_head() {
            if head_idx != current_idx && head_idx != next_client_idx && head_idx != reply_idx {
                if let Some(mut head_guard) = THREADS[head_idx].try_lock() {
                    if let Some(head_entry) = head_guard.as_mut() {
                        if !head_entry.tcb.dying {
                            let head_eff = head_entry.tcb.effective_priority;
                            head_entry.tcb.pi_donated_to = Some(current_idx);
                            current_entry.tcb.donated_by = crate::sched::pi::apply_offer(
                                current_entry.tcb.donated_by,
                                head_idx,
                                head_eff,
                            );
                            current_entry.tcb.effective_priority =
                                crate::sched::pi::recompute_effective(
                                    current_entry.tcb.priority,
                                    current_entry.tcb.donated_by,
                                );
                        }
                    }
                }
            }
        }
=======
        // Next client becomes BlockedOnReceive (waiting for server reply)
        next_client_entry.tcb.state = ThreadState::BlockedOnReceive;
        let next_identity =
            TcbIdentity::new(next_client_idx, next_client_entry.tcb.generation);
        let server_identity = TcbIdentity::new(current_idx, current_entry.tcb.generation);
        current_entry.tcb.set_reply_target(next_identity.index, next_identity.generation);
        next_client_entry.tcb.set_reply_target(server_identity.index, server_identity.generation);
>>>>>>> origin/solo-integration

        // Deliver new client's message to server
        // NO usercopy for server! It's registers-only!
        let next_tid = next_client_entry.tcb.tid;
        let next_pri = next_client_entry.tcb.priority;
        let next_word0 = next_frame.rsi;
        let next_label = next_frame.rdx;
        if !next_is_call {
            // a-ipc-corr (F-IPC-1-4): plain-send completion —
            // push_ready_back_inner locks THREADS[idx] internally, so
            // the client's guard must drop first (:866 shape).
            drop(next_client_lock);
            crate::sched::scheduler::push_ready_back_inner(
                &mut q,
                next_pri as usize,
                next_client_idx,
            );
        }

        // a-fp-corr (F-FP-1-1): the slowpath's chained leg stamps
        // the server's own frame with r8 (has-more-words flag),
        // r9 (deposited cap count) and r12 (slot0) — all 0 here
        // because the door refused caps and the multi-word gate
        // above refused length > 1, but the saved frame must carry
        // the contract explicitly: the server's r8/r12 inputs on
        // its REPLY_RECV are free to be non-zero.
        frame.r8 = 0;
        frame.r9 = 0;
        frame.r12 = 0;

        // Server stays Running. Since server is current thread, no kernel stack switch is needed.
        // SAFETY: `CPU_LOCAL` indexes the per-CPU static table; bounds on this path keep the index in range.
        unsafe {
            CPU_LOCAL[cpu].target_cr3 = current_entry.tcb.vspace_root.as_u64();
            CPU_LOCAL[cpu].target_rsp = frame.user_rsp;
            CPU_LOCAL[cpu].target_rip = frame.user_rip;
            CPU_LOCAL[cpu].target_rflags = frame.user_rflags;
            CPU_LOCAL[cpu].target_rax = next_word0; // new client's word0
            CPU_LOCAL[cpu].target_rsi = next_tid;
            // a-ipc-corr (F-IPC-1-3): sender's committed badge, not the
            // server's endpoint cap badge.
            CPU_LOCAL[cpu].target_rdi = next_badge;
            CPU_LOCAL[cpu].target_rdx = next_label; // new client's label
            CPU_LOCAL[cpu].target_kframe = frame as *mut crate::syscall::SyscallFrame as u64;
            // fix-w25-fault-entry (F-FE-4): same committed-consume
            // marker — the consumed frame is the running server's
            // own, so idx+generation re-verify names it exactly.
            // F-FER-4: disarm FIRST (see the F-FE-4 site).
            CPU_LOCAL[cpu].fastpath_armed.store(0, Ordering::Release);
            CPU_LOCAL[cpu]
                .fastpath_rx_idx
                .store((current_idx + 1) as u64, Ordering::Release);
            CPU_LOCAL[cpu]
                .fastpath_rx_gen
                .store(current_entry.tcb.generation, Ordering::Release);
            CPU_LOCAL[cpu].fastpath_armed.store(1, Ordering::Release);
        }
        // fix-w25-fault-entry (F-FE-8): the server's own frame was
        // consumed by this leg — the field must not keep naming the
        // now-dead frame across the resumed user run.
        current_entry.tcb.syscall_frame = 0;

        // crate::serial_println!("[FASTPATH CALL NEXT] current_idx={} stays running, next_client={} -> server, rip={:#x}, rsp={:#x}",
        //     current_idx, next_client_idx, frame.user_rip, frame.user_rsp);

        crate::mm::tlb::publish_pending_vspace(cpu, current_entry.tcb.vspace_root);
        return 1;
    }

    0
}
