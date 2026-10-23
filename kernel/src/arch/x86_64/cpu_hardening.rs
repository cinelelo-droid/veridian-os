//! Per-CPU supervisor hardening: CR0.WP and CR4.SMEP (Hark finding F-1,
//! part 1; SMAP is a separate, later change).
//!
//! `init_this_cpu` is called once from every per-CPU init point (BSP:
//! `arch::x86_64::init`; APs: `smp::ap_start_64_rust`, both variants), right
//! after `context::init_fpu`, before the CPU ever runs a user thread.
//!
//! * CR0.WP (bit 16): supervisor writes honour read-only PTEs. APs already
//!   get it from the trampoline (`or eax, 0x80010001`); the BSP inherited
//!   whatever the firmware left. Set unconditionally (architectural on every
//!   x86_64 CPU).
//! * CR4.SMEP (bit 20): a ring-0 instruction fetch from a user page (U=1 at
//!   every paging level) raises #PF (error code P|I/D = 0x11) instead of
//!   executing attacker-mapped code (ret2usr). Set only when
//!   CPUID.(EAX=7,ECX=0):EBX[7] reports it, so `-cpu qemu64` keeps booting.
//!
//! Precondition for SMEP: no supervisor code runs from a user mapping. The
//! kernel image / direct map / identity map are built without U on the leaf
//! (bootloader `paging.rs`, `PageFlags::KERNEL_*`); intermediate tables carry
//! U (`PageFlags::TABLE_FLAGS`), which is harmless because the effective U
//! bit is the AND over all levels. See docs/hark-security-findings-c3073c1.md
//! F-1 for the audit of trampolines, guest paths and shared user pages.

const CR0_WP: u64 = 1 << 16;
const CR4_SMEP: u64 = 1 << 20;
const CPUID7_EBX_SMEP: u32 = 1 << 7;

/// CPUID.(EAX=7,ECX=0):EBX[7] — SMEP supported on this CPU.
pub fn smep_supported() -> bool {
    // SAFETY: CPUID is always available in long mode and has no side effects.
    #[allow(unused_unsafe)]
    let max_leaf = unsafe { core::arch::x86_64::__cpuid(0) }.eax;
    if max_leaf < 7 {
        return false;
    }
    #[allow(unused_unsafe)]
    let leaf7 = unsafe { core::arch::x86_64::__cpuid_count(7, 0) };
    leaf7.ebx & CPUID7_EBX_SMEP != 0
}

/// Set CR0.WP and (if supported) CR4.SMEP on the calling CPU, then emit
/// `[SEC] SMEP=on|unsupported WP=on|off cpu=<local APIC id>` read back from
/// the live control registers.
///
/// # Safety
/// Ring 0, once per CPU during per-CPU init. The caller guarantees the CPU
/// is not executing from, and will never be asked to execute from, a page
/// that is user-accessible at every paging level.
pub unsafe fn init_this_cpu() {
    let smep = smep_supported();
    let (cr0, cr4): (u64, u64);
    unsafe {
        let mut v: u64;
        core::arch::asm!("mov {}, cr0", out(reg) v, options(nomem, nostack, preserves_flags));
        if v & CR0_WP == 0 {
            core::arch::asm!("mov cr0, {}", in(reg) v | CR0_WP, options(nostack, preserves_flags));
        }
        if smep {
            core::arch::asm!("mov {}, cr4", out(reg) v, options(nomem, nostack, preserves_flags));
            if v & CR4_SMEP == 0 {
                core::arch::asm!("mov cr4, {}", in(reg) v | CR4_SMEP, options(nostack, preserves_flags));
            }
        }
        core::arch::asm!("mov {}, cr0", out(reg) v, options(nomem, nostack, preserves_flags));
        cr0 = v;
        core::arch::asm!("mov {}, cr4", out(reg) v, options(nomem, nostack, preserves_flags));
        cr4 = v;
    }
    #[allow(unused_unsafe)]
    let apic_id = (unsafe { core::arch::x86_64::__cpuid(1) }.ebx >> 24) & 0xff;
    let smep_str = if !smep {
        "unsupported"
    } else if cr4 & CR4_SMEP != 0 {
        "on"
    } else {
        "off"
    };
    crate::serial_println!(
        "[SEC] SMEP={} WP={} cpu={}",
        smep_str,
        if cr0 & CR0_WP != 0 { "on" } else { "off" },
        apic_id
    );
}

// ─── Negative test (feature `hark-smep-probe`, default OFF) ─────────────────
//
// Maps one executable user page (PRESENT|USER, no NX) into the live address
// space, writes `mov al, 1; ret` into it and `call`s it from ring 0 inside
// the usercopy-recovery window (same technique as lane06's stack-guard
// probe). With SMEP on, the fetch faults (#PF err=0x11, RIP=CR2=page) and the
// window redirects to the recovery label; with SMEP off the stub runs and
// returns AL=1. Non-terminal: the page is unmapped and freed afterwards.

#[cfg(all(target_os = "none", feature = "hark-smep-probe"))]
const PROBE_VA: u64 = 0x0000_6000_0000_0000;

#[cfg(all(target_os = "none", feature = "hark-smep-probe"))]
pub fn run_smep_probe() {
    use crate::mm::address::{VirtAddr, DIRECT_MAP_OFFSET};
    use crate::mm::pmm::PMM;
    use crate::mm::vmm::{active_pml4, PageFlags, PageTableManager};

    let smep = smep_supported();
    crate::serial_println!("[SEC-PROBE] smep_supported={} va={:#x}", smep, PROBE_VA);
    let Some(frame) = PMM.lock().allocate(0) else {
        crate::serial_println!("[SEC-PROBE] verdict=SKIP reason=oom");
        return;
    };
    // `mov al, 1 ; ret`, rest of the page `int3`.
    unsafe {
        let p = (frame.as_u64() + DIRECT_MAP_OFFSET) as *mut u8;
        core::ptr::write_bytes(p, 0xCC, 4096);
        core::ptr::copy_nonoverlapping([0xB0u8, 0x01, 0xC3].as_ptr(), p, 3);
    }
    let mut mgr = PageTableManager::new_for_process(active_pml4());
    if mgr
        .map_page(VirtAddr::new(PROBE_VA), frame, PageFlags::PRESENT | PageFlags::USER)
        .is_err()
    {
        let _ = PMM.lock().free(frame, 0);
        crate::serial_println!("[SEC-PROBE] verdict=SKIP reason=map");
        return;
    }

    // Window fields are written through raw pointers with volatile stores:
    // a live `&mut` to CPU_LOCAL would let the compiler treat the arm/disarm
    // stores as dead around the asm (which only receives the recover-field
    // pointer), and the #PF handler would then see a disarmed window.
    let eax_out: u32;
    unsafe {
        let cpu = crate::mm::tlb::current_cpu_index();
        assert!(cpu < 4, "smep probe must run on a tracked CPU");
        let cl = &raw mut crate::arch::x86_64::syscall::CPU_LOCAL[cpu];
        let start_ptr = &raw mut (*cl).usercopy_start_rip;
        let end_ptr = &raw mut (*cl).usercopy_end_rip;
        let rec_ptr = &raw mut (*cl).usercopy_recover_rip;
        core::ptr::write_volatile(start_ptr, PROBE_VA);
        core::ptr::write_volatile(end_ptr, PROBE_VA + 4096);
        core::arch::asm!(
            "lea {tmp}, [rip + 2f]",
            "mov [{rec}], {tmp}",
            "call {target}",
            "jmp 3f",
            // #PF redirected here: drop the return address `call` pushed.
            "2:",
            "add rsp, 8",
            "3:",
            "mov qword ptr [{rec}], 0",
            tmp = out(reg) _,
            rec = in(reg) rec_ptr,
            target = in(reg) PROBE_VA,
            inout("eax") 0u32 => eax_out,
        );
        core::ptr::write_volatile(start_ptr, 0);
        core::ptr::write_volatile(end_ptr, 0);
    }

    let unmapped = mgr.unmap_page(VirtAddr::new(PROBE_VA));
    match unmapped {
        Ok(p) => {
            let _ = PMM.lock().free(p, 0);
        }
        Err(_) => crate::serial_println!("[SEC-PROBE] unmap failed; frame retained"),
    }

    let caught = eax_out & 0xff == 0;
    let pass = caught == smep;
    crate::serial_println!(
        "[SEC-PROBE] ring0-exec-user-page fault-caught={} executed={} verdict={}",
        caught,
        !caught,
        if pass { "PASS" } else { "FAIL" }
    );
}
