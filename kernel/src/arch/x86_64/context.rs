//! # Context Switch
//!
//! Callee-saved register context switch for x86_64.
//!
//! Only rbx, rbp, r12-r15, and rsp are saved/restored. The compiler
//! handles caller-saved registers around the call site. This is the
//! This is the
//! standard approach used by Linux and seL4.

use crate::sched::tcb::FpuState;
use super::fpu_policy::{self, XsaveProbe};
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use super::gdt::{USER_CS, USER_DS};

/// Saved context for callee-saved context switch.
///
/// This is stored in each TCB and holds the minimal state needed
/// for switching between kernel threads.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct SwitchContext {
    /// Callee-saved registers.
    pub rbx: u64,
    pub rbp: u64,
    pub r12: u64,
    pub r13: u64,
    pub r14: u64,
    pub r15: u64,
    /// Stack pointer — points to the thread's kernel stack.
    pub rsp: u64,
}

impl SwitchContext {
    /// Create a zeroed context.
    pub const fn zero() -> Self {
        Self {
            rbx: 0,
            rbp: 0,
            r12: 0,
            r13: 0,
            r14: 0,
            r15: 0,
            rsp: 0,
        }
    }

    /// Create a context for a new kernel thread.
    ///
    /// Sets up the stack so that when `switch_to` restores it,
    /// the thread will "return" to `entry_point`.
    #[allow(dead_code)]
    pub fn new_kernel_thread(stack_top: u64, entry_point: u64) -> Self {
        // The switch_to function pops: rbx, rbp, r12, r13, r14, r15,
        // then `ret` pops the return address.
        // We set up the stack with 6 zeros (callee-saved) + entry_point (return addr).
        let frame_size = 7 * 8; // 6 callee-saved + 1 return address
        let rsp = stack_top - frame_size;

        unsafe {
            let stack = rsp as *mut u64;
            *stack.add(0) = 0; // rbx
            *stack.add(1) = 0; // rbp
            *stack.add(2) = 0; // r12
            *stack.add(3) = 0; // r13
            *stack.add(4) = 0; // r14
            *stack.add(5) = 0; // r15
            *stack.add(6) = entry_point; // return address
        }

        Self {
            rbx: 0,
            rbp: 0,
            r12: 0,
            r13: 0,
            r14: 0,
            r15: 0,
            rsp,
        }
    }

    /// Create a context for a new user thread.
    ///
    /// Sets up the stack so that `switch_to` returns to a trampoline
    /// which executes `iretq` to enter Ring 3.
    pub fn new_user_thread(
        stack_top: u64,
        entry_point: u64,
        user_stack_top: u64,
        rdi: u64,
        rsi: u64,
    ) -> Self {
        Self::new_user_thread_with_state(
            stack_top,
            entry_point,
            user_stack_top,
            0x202, // IF=1 + reserved bit
            0,     // RAX default
            rdi,   // RDI
            rsi,   // RSI
        )
    }

    /// Create a user thread context with explicit initial user RFLAGS and RAX.
    pub fn new_user_thread_with_state(
        stack_top: u64,
        entry_point: u64,
        user_stack_top: u64,
        user_rflags: u64,
        user_rax: u64,
        user_rdi: u64,
        user_rsi: u64,
    ) -> Self {
        // Callee saved (6) + ret addr (1) + IRETQ frame (5) + user RAX seed (1) + RDI (1) + RSI (1) = 15 words
        let frame_size = 15 * 8;
        let rsp = stack_top - frame_size;

        unsafe {
            let stack = rsp as *mut u64;
            // Switch frame (popped by switch_to)
            *stack.add(0) = 0; // rbx
            *stack.add(1) = 0; // rbp
            *stack.add(2) = 0; // r12
            *stack.add(3) = 0; // r13
            *stack.add(4) = 0; // r14
            *stack.add(5) = 0; // r15
            *stack.add(6) = new_user_thread_trampoline as *const () as u64; // return addr for `switch_to`

            // IRETQ frame (popped by iretq in trampoline)
            *stack.add(7) = entry_point; // RIP
            *stack.add(8) = USER_CS as u64; // CS (User Code, RPL=3)
            *stack.add(9) = user_rflags; // RFLAGS
            *stack.add(10) = user_stack_top; // RSP
            *stack.add(11) = USER_DS as u64; // SS (User Data, RPL=3)
            *stack.add(12) = user_rax; // Initial user RAX (loaded by trampoline)
            *stack.add(13) = user_rdi; // Initial user RDI
            *stack.add(14) = user_rsi; // Initial user RSI
        }

        Self {
            rbx: 0,
            rbp: 0,
            r12: 0,
            r13: 0,
            r14: 0,
            r15: 0,
            rsp,
        }
    }
}

#[unsafe(naked)]
pub unsafe extern "C" fn new_user_thread_trampoline() {
    core::arch::naked_asm!(
        "push rax",
        "push rcx",
        "push rdx",
        "push rsi",
        "push rdi",
        "push r8",
        "push r9",
        "push r10",
        "push r11",
        "push rbx",
        "push rbp",
        "push r12",
        "push r13",
        "push r14",
        "push r15",
        "sub rsp, 8",
        "call {clear_last_switched_out}",
        "add rsp, 8",
        // Set CR0.TS (bit 3) before entering user mode to trap FPU usage
        "mov rax, cr0",
        "or rax, 8",
        "mov cr0, rax",
        "pop r15",
        "pop r14",
        "pop r13",
        "pop r12",
        "pop rbp",
        "pop rbx",
        "pop r11",
        "pop r10",
        "pop r9",
        "pop r8",
        "pop rdi",
        "pop rsi",
        "pop rdx",
        "pop rcx",
        "pop rax",
        "jmp {user_mode_trampoline}",
        clear_last_switched_out = sym crate::sched::scheduler::clear_last_switched_out,
        user_mode_trampoline = sym user_mode_trampoline,
    );
}

/// Trampoline to enter user mode via IRETQ.
/// The stack is already set up with the IRETQ frame by `new_user_thread`.
///
/// We zero GS.base (IA32_GS_BASE) so that the first `swapgs` on syscall/interrupt
/// entry will correctly swap it with KERNEL_GS_BASE (which holds `&CPU_LOCAL`).
/// We do NOT use `swapgs` here because that would move `&CPU_LOCAL` out of
/// KERNEL_GS_BASE, breaking the first syscall entry.
#[unsafe(naked)]
pub unsafe extern "C" fn user_mode_trampoline() {
    core::arch::naked_asm!(
        // Execute swapgs to swap the kernel GS base (which execute_switch set)
        // with the user GS base (0) right before entering Ring 3.
        "swapgs",
        // B5: first entry to ring 3 must not carry kernel scratch. The
        // registers new_user_thread_trampoline popped back (rcx, rdx,
        // r8-r11) hold values from execute_switch's caller; rbx/rbp/r12-r15
        // are the zeros seeded by new_user_thread_with_state, re-zeroed
        // here so this path is self-contained. RSP comes from the IRETQ
        // frame; RAX/RDI/RSI are seeded just below.
        "xor ebx, ebx",
        "xor ecx, ecx",
        "xor edx, edx",
        "xor ebp, ebp",
        "xor r8d, r8d",
        "xor r9d, r9d",
        "xor r10d, r10d",
        "xor r11d, r11d",
        "xor r12d, r12d",
        "xor r13d, r13d",
        "xor r14d, r14d",
        "xor r15d, r15d",
        // Seed initial user RAX, RDI, RSI from stack words placed after the IRETQ frame.
        "mov rax, [rsp + 40]",
        "mov rdi, [rsp + 48]",
        "mov rsi, [rsp + 56]",
        "iretq",
    );
}

#[unsafe(naked)]
pub unsafe extern "C" fn fastpath_resume_trampoline() {
    core::arch::naked_asm!(
        "push rax",
        "push rcx",
        "push rdx",
        "push rsi",
        "push rdi",
        "push r8",
        "push r9",
        "push r10",
        "push r11",
        "push rbx",
        "push rbp",
        "push r12",
        "push r13",
        "push r14",
        "push r15",
        "sub rsp, 8",
        "call {clear_last_switched_out}",
        "add rsp, 8",
        "pop r15",
        "pop r14",
        "pop r13",
        "pop r12",
        "pop rbp",
        "pop rbx",
        "pop r11",
        "pop r10",
        "pop r9",
        "pop r8",
        "pop rdi",
        "pop rsi",
        "pop rdx",
        "pop rcx",
        "pop rax",
        // Now rsp points to SyscallFrame. Let's restore user context.
        "pop rax",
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
        "swapgs",
        "sysretq",
        clear_last_switched_out = sym crate::sched::scheduler::clear_last_switched_out,
    );
}

/// Perform a context switch from the old thread to the new thread.
///
/// Saves callee-saved registers to `old.rsp`, restores from `new.rsp`.
/// After this returns, execution continues in the new thread.
///
/// # Arguments
/// * `old` — pointer to old thread's SwitchContext (in rdi)
/// * `new` — pointer to new thread's SwitchContext (in rsi)
///
/// # Safety
/// Both pointers must be valid. The new thread's stack must be properly set up.
#[unsafe(naked)]
pub unsafe extern "C" fn switch_to(old: *mut SwitchContext, new: *const SwitchContext) {
    core::arch::naked_asm!(
        // Save callee-saved registers on old thread's stack
        "push rbx",
        "push rbp",
        "push r12",
        "push r13",
        "push r14",
        "push r15",
        // Save old RSP into old.rsp (offset 48 = field index 6)
        "mov [rdi + 48], rsp",
        // Load new RSP from new.rsp
        "mov rsp, [rsi + 48]",
        // Restore callee-saved registers from new thread's stack
        "pop r15",
        "pop r14",
        "pop r13",
        "pop r12",
        "pop rbp",
        "pop rbx",
        // Set CR0.TS (bit 3) to trap FPU usage
        "mov rax, cr0",
        "or rax, 8",
        "mov cr0, rax",
        // `ret` pops the return address — resuming the new thread
        "ret",
    );
}

/// Initialize FPU control registers for the current core.
pub unsafe fn init_fpu() {
    let mut cr0: u64;
    let mut cr4: u64;

    unsafe {
        // Read CR0
        core::arch::asm!("mov {}, cr0", out(reg) cr0);
        // Clear EM (bit 2) to disable emulation
        cr0 &= !(1 << 2);
        // Set MP (bit 1) to enable Monitor Coprocessor
        cr0 |= 1 << 1;
        // Clear TS (bit 3) initially
        cr0 &= !(1 << 3);
        core::arch::asm!("mov cr0, {}", in(reg) cr0);

        // Read CR4
        core::arch::asm!("mov {}, cr4", out(reg) cr4);
        // Set OSFXSR (bit 9) and OSXMMEXCPT (bit 10)
        cr4 |= (1 << 9) | (1 << 10);

        // Check if XSAVE is supported via CPUID. CPUID.1:ECX[26] reports
        // hardware XSAVE support; CPUID.1:ECX[28] reports AVX instruction
        // support, which is usable only after XCR0 enables XMM/YMM state.
        let res = core::arch::x86_64::__cpuid(1);
        let xsave_supported = (res.ecx & (1 << 26)) != 0;
        let avx_supported = (res.ecx & (1 << 28)) != 0;
        if xsave_supported {
            cr4 |= 1 << 18; // Set OSXSAVE
        }

        core::arch::asm!("mov cr4, {}", in(reg) cr4);

        if xsave_supported {
            // Initialize XCR0 to enable X87 and SSE state
            let mut xcr0 = 3u64; // X87 (bit 0) | SSE (bit 1)
            // Enable AVX (bit 2) if supported
            if avx_supported {
                xcr0 |= 1 << 2;
            }
            core::arch::x86_64::_xsetbv(0, xcr0);
            // C6 follow-up: XSAVE writes CPUID.(0Dh,0):EBX bytes for this
            // XCR0 into the fixed per-TCB buffer; refuse to boot rather
            // than let a larger area overrun every TCB's neighbour fields.
            let size = core::arch::x86_64::__cpuid_count(0xD, 0).ebx;
            assert!(
                fpu_policy::xsave_size_fits(size, crate::sched::tcb::FPU_STATE_BYTES),
                "XSAVE area larger than FpuState buffer"
            );
        }

        // Initialize FPU
        core::arch::asm!("fninit");
    }
}

/// C6 follow-up: per-core cache of the XSAVE decision (see
/// `fpu_policy::xcache_word` for the encoding) and of the XSAVE area size
/// for that core's XCR0. Indexed by the scheduler core index; written and
/// read only on the owning core (callers pass their own core index), so
/// Relaxed ordering suffices. Populated lazily by the first save/restore
/// after `init_fpu` has set CR4.OSXSAVE on the core — never before, so an
/// AP that has not run `init_fpu` yet can never pick up a mask it has not
/// enabled.
static XSAVE_MASK_CACHE: [AtomicU64; crate::sched::placement::CORE_QUEUE_COUNT] =
    [const { AtomicU64::new(fpu_policy::XCACHE_EMPTY) }; crate::sched::placement::CORE_QUEUE_COUNT];
static XSAVE_SIZE_CACHE: [AtomicU32; crate::sched::placement::CORE_QUEUE_COUNT] =
    [const { AtomicU32::new(0) }; crate::sched::placement::CORE_QUEUE_COUNT];

/// Uncached probe: CPUID.1 + CR4 + XGETBV (+ CPUID.0Dh for the size).
#[inline]
unsafe fn xsave_probe() -> XsaveProbe {
    unsafe {
        let res = core::arch::x86_64::__cpuid(1);
        let xsave_supported = (res.ecx & (1 << 26)) != 0;
        if !xsave_supported {
            return XsaveProbe::NoXsave;
        }

        let mut cr4: u64;
        core::arch::asm!("mov {}, cr4", out(reg) cr4, options(nomem, nostack));
        if (cr4 & (1 << 18)) == 0 {
            return XsaveProbe::NotEnabledYet;
        }

        let mask = core::arch::x86_64::_xgetbv(0);
        // CPUID.(EAX=0Dh,ECX=0):EBX = XSAVE area size for the current XCR0.
        let size = core::arch::x86_64::__cpuid_count(0xD, 0).ebx;
        XsaveProbe::Enabled { mask, size }
    }
}

#[inline]
fn probe_mask(probe: XsaveProbe) -> Option<u64> {
    match probe {
        XsaveProbe::Enabled { mask, .. } => Some(mask),
        XsaveProbe::NoXsave | XsaveProbe::NotEnabledYet => None,
    }
}

/// XSAVE mask for core `cpu` (`None` = use FXSAVE), from the per-core
/// cache when populated, otherwise probed (and cached when final).
#[inline]
unsafe fn xsave_mask_for(cpu: usize) -> Option<u64> {
    let Some(slot) = XSAVE_MASK_CACHE.get(cpu) else {
        return probe_mask(unsafe { xsave_probe() });
    };
    if let Some(decision) = fpu_policy::xcache_decode(slot.load(Ordering::Relaxed)) {
        return decision;
    }
    let probe = unsafe { xsave_probe() };
    if let Some(word) = fpu_policy::xcache_word(probe) {
        if let XsaveProbe::Enabled { size, .. } = probe {
            // `init_fpu` already refused to boot on an oversized area;
            // the cached size keeps that invariant checkable per core.
            debug_assert!(fpu_policy::xsave_size_fits(size, crate::sched::tcb::FPU_STATE_BYTES));
            XSAVE_SIZE_CACHE[cpu].store(size, Ordering::Relaxed);
        }
        slot.store(word, Ordering::Relaxed);
    }
    probe_mask(probe)
}


#[inline]
unsafe fn fpu_save_with(mask: Option<u64>, state: &mut FpuState) {
    unsafe {
        if let Some(mask) = mask {
            core::arch::asm!(
                "xsave64 [{}]",
                in(reg) state.data.as_mut_ptr(),
                in("edx") (mask >> 32) as u32,
                in("eax") mask as u32,
            );
        } else {
            core::arch::asm!("fxsave64 [{}]", in(reg) state.data.as_mut_ptr());
        }
    }
}

#[inline]
unsafe fn fpu_restore_with(mask: Option<u64>, state: &FpuState) {
    unsafe {
        if let Some(mask) = mask {
            core::arch::asm!(
                "xrstor64 [{}]",
                in(reg) state.data.as_ptr(),
                in("edx") (mask >> 32) as u32,
                in("eax") mask as u32,
            );
        } else {
            core::arch::asm!("fxrstor64 [{}]", in(reg) state.data.as_ptr());
        }
    }
}

/// Save FPU state to buffer (uncached probe; prefer `fpu_save_on`).
#[inline]
#[allow(dead_code)] // Arch-trait entry point; hot paths use the cached `_on` forms.
pub unsafe fn fpu_save(state: &mut FpuState) {
    unsafe { fpu_save_with(probe_mask(xsave_probe()), state) }
}

/// Restore FPU state from buffer (uncached probe; prefer `fpu_restore_on`).
#[inline]
#[allow(dead_code)] // Arch-trait entry point; hot paths use the cached `_on` forms.
pub unsafe fn fpu_restore(state: &FpuState) {
    unsafe { fpu_restore_with(probe_mask(xsave_probe()), state) }
}

/// Save the live FPU state of the CURRENT core, whose scheduler index is
/// `cpu`, using that core's cached XSAVE mask.
#[inline]
pub unsafe fn fpu_save_on(cpu: usize, state: &mut FpuState) {
    unsafe { fpu_save_with(xsave_mask_for(cpu), state) }
}

/// Restore into the CURRENT core (scheduler index `cpu`) using that core's
/// cached XSAVE mask.
#[inline]
pub unsafe fn fpu_restore_on(cpu: usize, state: &FpuState) {
    unsafe { fpu_restore_with(xsave_mask_for(cpu), state) }
}

/// Clear CR0.TS bit.
#[inline]
pub fn clear_ts() {
    unsafe {
        core::arch::asm!("clts", options(nomem, nostack));
    }
}

/// Set CR0.TS (bit 3) so the next Ring-3 x87/SSE/AVX instruction traps to
/// #NM and the lazy-FPU handler swaps in the running thread's own state.
///
/// C6: every path that changes the thread running on a core without going
/// through `switch_to` (the IPC fastpaths in `syscall.rs`) must call this,
/// otherwise the new thread inherits the previous FPU owner's live
/// registers (cross-thread SIMD state leak + corruption of the owner's
/// state, since `fpu_owner` still names the previous thread).
#[inline]
pub fn set_ts() {
    unsafe {
        core::arch::asm!(
            // Skip the (serializing) CR0 write when TS is already set,
            // which is the common case: nothing re-cleared it since the
            // last switch.
            "mov {tmp}, cr0",
            "test {tmp}, 8",
            "jnz 2f",
            "or {tmp}, 8",
            "mov cr0, {tmp}",
            "2:",
            tmp = out(reg) _,
            options(nomem, nostack)
        );
    }
}
