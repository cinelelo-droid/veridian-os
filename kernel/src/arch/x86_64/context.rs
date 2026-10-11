//! # Context Switch
//!
//! Callee-saved register context switch for x86_64.
//!
//! Only rbx, rbp, r12-r15, and rsp are saved/restored. The compiler
//! handles caller-saved registers around the call site. This is the
//! This is the
//! standard approach used by Linux and seL4.

use crate::sched::tcb::FpuState;
use core::sync::atomic::{AtomicBool, Ordering};

use super::gdt::{USER_CS, USER_DS};

/// fix-w25-fault-entry (F-FE-3): set when `init_fpu` has enabled
/// CR4.SMAP on this CPU. The usercopy doors read it to gate their
/// `stac`/`clac` bracket — SMAP hardware blocks ring-0 accesses to
/// U=1 pages while it is on, so the copy loop must raise AC for the
/// duration of each `rep movsb`. On SMAP-less CPUs (e.g. QEMU TCG
/// default) the bit never sets and the doors keep their un-bracketed
/// shape — `stac`/`clac` would #UD there.
pub static SMAP_ACTIVE: AtomicBool = AtomicBool::new(false);

/// fix-w25-fault-entry (F-FE-3): SMAP fast consult for the usercopy
/// doors — relaxed: the bit is published once at CPU bring-up,
/// before any copy can arm.
#[inline]
pub fn smap_active() -> bool {
    SMAP_ACTIVE.load(Ordering::Relaxed)
}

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
    pub fn new_kernel_thread(stack_top: u64, entry_point: u64) -> Self {
        // The switch_to function pops: rbx, rbp, r12, r13, r14, r15,
        // then `ret` pops the return address.
        // We set up the stack with 6 zeros (callee-saved) + entry_point (return addr).
        let frame_size = 7 * 8; // 6 callee-saved + 1 return address
        let rsp = stack_top - frame_size;

        // SAFETY: `rsp` = `stack_top` - `frame_size` bounds the writes inside the caller's stack window.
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

        // SAFETY: `rsp` = `stack_top` - `frame_size` bounds the writes inside the caller's stack window.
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

// SAFETY: naked asm routine -- the asm body is the entire function; register effects are explicit.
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
// SAFETY: naked asm routine -- the asm body is the entire function; register effects are explicit.
#[unsafe(naked)]
pub unsafe extern "C" fn user_mode_trampoline() {
    core::arch::naked_asm!(
        // Execute swapgs to swap the kernel GS base (which execute_switch set)
        // with the user GS base (0) right before entering Ring 3.
        "swapgs",
        // Seed initial user RAX, RDI, RSI from stack words placed after the IRETQ frame.
        "mov rax, [rsp + 40]",
        "mov rdi, [rsp + 48]",
        "mov rsi, [rsp + 56]",
        "iretq",
    );
}

// SAFETY: naked asm routine -- the asm body is the entire function; register effects are explicit.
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
        // F-22-12 invariant (verified 22.4b): reached via ret-based
        // switch_to, which inherits the switcher's IF=0 (IRQ delivery
        // uses interrupt gates; syscall entry masks IF via FMASK).
        // Staged fields are the thread's own entry-saved values, so
        // sysretq cannot #GP in-window. No handler reachable in this
        // window may perform gs-relative memory access.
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
// SAFETY: contract -- ring-0 FPU bring-up; privileged reg ops declared inline.
pub unsafe fn init_fpu() {
    let mut cr0: u64;
    let mut cr4: u64;

    // SAFETY: `mov {}, cr0` -- privileged op; operands/options declare the effects.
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

        // fix-w25-fault-entry (F-FE-3): SMEP|SMAP -- the hardware
        // user/kernel boundary the software U/S walk only modeled.
        // CPUID.7.0:EBX[7] reports SMEP (ring-0 exec from a user
        // page faults), EBX[20] reports SMAP (ring-0 deref of a user
        // page faults unless AC=1). Host-side only: the guest-visible
        // CR4 is a VMCS guest-state field this write never touches.
        // SMAP publication doubles as the usercopy doors' stac/clac
        // gate (`SMAP_ACTIVE` above): an SMAP copy without the
        // bracket would #PF into its own recovery arm.
        let max_leaf = core::arch::x86_64::__cpuid(0).eax;
        if max_leaf >= 7 {
            let res7 = core::arch::x86_64::__cpuid_count(7, 0);
            if res7.ebx & (1 << 7) != 0 {
                cr4 |= 1 << 20; // SMEP
            }
            if res7.ebx & (1 << 20) != 0 {
                cr4 |= 1 << 21; // SMAP
                SMAP_ACTIVE.store(true, Ordering::Release);
            }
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
        }

        // Initialize FPU
        core::arch::asm!("fninit");
    }
}

#[inline]
// SAFETY: contract -- reads CR4/CPUID under the feature probes in the body.
unsafe fn xsave_enabled_mask() -> Option<u64> {
    // SAFETY: `mov {}, cr4` -- privileged op; operands/options declare the effects.
    unsafe {
        let res = core::arch::x86_64::__cpuid(1);
        let xsave_supported = (res.ecx & (1 << 26)) != 0;
        if !xsave_supported {
            return None;
        }

        let mut cr4: u64;
        core::arch::asm!("mov {}, cr4", out(reg) cr4, options(nomem, nostack));
        if (cr4 & (1 << 18)) == 0 {
            return None;
        }

        Some(core::arch::x86_64::_xgetbv(0))
    }
}

/// corr-w25-fix-vmx-worldswitch-rev (F-VWS-REV-2): the live XCR0 the
/// xsave consumers below run under -- the same probe
/// `xsave_enabled_mask` applies (CPUID xsave + CR4.OSXSAVE), exposed so
/// the world-switch windows can pin the host mask around a guest
/// slice. `None` when xsave is not live; a guest `xsetbv` is equally
/// dead there, so `None` round-trips to a no-op.
#[inline]
pub unsafe fn xcr0() -> Option<u64> {
    unsafe { xsave_enabled_mask() }
}

/// Write XCR0 via `xsetbv` -- callers pass a mask captured under
/// `xcr0()` (never an invented value), so the write is always
/// hardware-consistent.
#[inline]
pub unsafe fn xcr0_write(mask: u64) {
    unsafe {
        core::arch::x86_64::_xsetbv(0, mask);
    }
}

/// corr-w25-fix-vmx-worldswitch-rev (F-VWS-REV-2): the live PKRU when
/// the host can lawfully touch it -- CPUID PKU support AND CR4.PKE
/// armed (`rdpkru`/`wrpkru` #UD with PKE clear, and a PKE=0 host
/// ignores the register entirely). `None` on either leg; a guest
/// `wrpkru` program is then inert for every host consumer.
#[inline]
pub unsafe fn pkru() -> Option<u32> {
    unsafe {
        // corr-w25-arch (F-ARCH-4): the leaf-7 probe runs only past
        // the basic max-leaf boundary check `init_fpu` applies above
        // (:387-388) -- a sub-leaf-7 CPU's query aliases leaf-0's
        // vendor bytes into ecx (bit 3 is SET on `ntel`) and would
        // false-positive the PKU-present gate.
        let max_leaf = core::arch::x86_64::__cpuid(0).eax;
        if max_leaf < 7 {
            return None;
        }
        let res7 = core::arch::x86_64::__cpuid_count(7, 0);
        if res7.ecx & (1 << 3) == 0 {
            return None;
        }
        let mut cr4: u64;
        core::arch::asm!("mov {}, cr4", out(reg) cr4, options(nomem, nostack));
        if cr4 & (1 << 22) == 0 {
            return None;
        }
        // `rdpkru` wants ecx=0 and answers EAX=PKRU, EDX=0.
        let value: u32;
        core::arch::asm!(
            "rdpkru",
            in("ecx") 0u32,
            out("eax") value,
            out("edx") _,
            options(nomem, nostack),
        );
        Some(value)
    }
}

/// Restore PKRU -- writes only under the same PKU+PKE gate `pkru()`
/// applies, so a `None` capture round-trips to a no-op and the helper
/// never faults on a PKE-clear host.
#[inline]
pub unsafe fn pkru_write(value: u32) {
    unsafe {
        if pkru().is_none() {
            return;
        }
        // `wrpkru` takes EAX=value with ECX=EDX=0 (else #GP).
        core::arch::asm!(
            "wrpkru",
            in("eax") value,
            in("ecx") 0u32,
            in("edx") 0u32,
            options(nomem, nostack),
        );
    }
}

/// Save FPU state to buffer.
#[inline]
// SAFETY: contract -- `state` names a live FpuState save area under the FPU gate.
pub unsafe fn fpu_save(state: &mut FpuState) {
    // SAFETY: `xsave64 [{}]` -- privileged op; operands/options declare the effects.
    unsafe {
        if let Some(mask) = xsave_enabled_mask() {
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

/// Restore FPU state from buffer.
#[inline]
// SAFETY: contract -- `state` names a live FpuState save area under the FPU gate.
pub unsafe fn fpu_restore(state: &FpuState) {
    // SAFETY: `xrstor64 [{}]` -- privileged op; operands/options declare the effects.
    unsafe {
        if let Some(mask) = xsave_enabled_mask() {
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

/// Clear CR0.TS bit.
#[inline]
pub fn clear_ts() {
    // SAFETY: `clts` -- privileged op; operands/options declare the effects.
    unsafe {
        core::arch::asm!("clts", options(nomem, nostack));
    }
}

/// Set CR0.TS bit — re-arms the lazy-FPU trap after a scoped clear.
/// The same `or cr0, 8` sequence `switch_to` and the user trampolines use.
/// F-ARCH-REV-1-4 (arch-r1-corr): `or` writes SF/ZF/PF — `preserves_flags`
/// is not claimed.
#[inline]
pub fn set_ts() {
    // SAFETY: `mov rax, cr0` -- privileged op; operands/options declare the effects.
    unsafe {
        core::arch::asm!(
            "mov rax, cr0",
            "or rax, 8",
            "mov cr0, rax",
            out("rax") _,
            options(nomem, nostack)
        );
    }
}
