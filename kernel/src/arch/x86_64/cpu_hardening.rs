//! Per-CPU supervisor hardening: CR0.WP, CR4.SMEP and CR4.SMAP (Hark
//! finding F-1, parts 1 and 2).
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
//! * CR4.SMAP (bit 21): a ring-0 data access to a user page (U=1 at every
//!   level) raises #PF (P=1, U/S=0 in the error code) unless RFLAGS.AC=1.
//!   Set only when CPUID.(EAX=7,ECX=0):EBX[20] reports it. The only
//!   sanctioned user-VA accesses are the two `rep movsb` windows in
//!   `mm/usercopy.rs`, bracketed by `stac`/`clac` (gated on
//!   [`SMAP_ACTIVE`], because both instructions #UD without SMAP). Every
//!   other kernel access to user memory goes through the direct map.
//!   AC is scrubbed on every kernel entry: SYSCALL via IA32_FMASK (AC|DF,
//!   `syscall.rs`), interrupts/exceptions via a gated `clac` in
//!   `idt.rs::isr_common_stub`; the usercopy #PF/#GP recovery clears AC in
//!   the redirected frame and the recovery label `clac`s again.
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
const CR4_SMAP: u64 = 1 << 21;
const CPUID7_EBX_SMAP: u32 = 1 << 20;

/// `true` once the BSP has seen CPUID.7.0:EBX[20]. Gates every `stac`/`clac`
/// (both #UD on CPUs without SMAP). `stac`/`clac` only need CPUID support,
/// not CR4.SMAP, so the gate is safe on an AP that has not yet set CR4.
/// Read from naked asm (`idt.rs`) as a byte: `AtomicBool` is `u8`-sized.
#[unsafe(no_mangle)]
pub static SMAP_ACTIVE: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// Whether the usercopy windows must `stac`/`clac`.
#[inline(always)]
pub fn smap_active() -> bool {
    SMAP_ACTIVE.load(core::sync::atomic::Ordering::Relaxed)
}

fn cpuid7_ebx() -> u32 {
    // SAFETY: CPUID is always available in long mode and has no side effects.
    #[allow(unused_unsafe)]
    let max_leaf = unsafe { core::arch::x86_64::__cpuid(0) }.eax;
    if max_leaf < 7 {
        return 0;
    }
    #[allow(unused_unsafe)]
    let leaf7 = unsafe { core::arch::x86_64::__cpuid_count(7, 0) };
    leaf7.ebx
}

/// CPUID.(EAX=7,ECX=0):EBX[20] — SMAP supported on this CPU.
pub fn smap_supported() -> bool {
    cpuid7_ebx() & CPUID7_EBX_SMAP != 0
}

/// CPUID.(EAX=7,ECX=0):EBX[7] — SMEP supported on this CPU.
pub fn smep_supported() -> bool {
    cpuid7_ebx() & CPUID7_EBX_SMEP != 0
}

/// Set CR0.WP and (if supported) CR4.SMEP / CR4.SMAP on the calling CPU,
/// then emit `[SEC] SMEP=on|unsupported SMAP=on|unsupported WP=on|off
/// cpu=<local APIC id>` read back from the live control registers.
///
/// # Safety
/// Ring 0, once per CPU during per-CPU init. The caller guarantees the CPU
/// is not executing from, and will never be asked to execute from, a page
/// that is user-accessible at every paging level, and that every ring-0
/// data access to a user VA is inside a `stac`/`clac` usercopy window.
pub unsafe fn init_this_cpu() {
    let smep = smep_supported();
    let smap = smap_supported();
    if smap {
        // Arm the stac/clac gate before CR4.SMAP so no user copy on this
        // CPU can run with SMAP on but the bracket off.
        SMAP_ACTIVE.store(true, core::sync::atomic::Ordering::SeqCst);
    }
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
        if smap {
            // AC must be clear here: CR4.SMAP turns any leftover AC=1 into
            // a silent SMAP bypass. Entry paths scrub it, but be explicit.
            core::arch::asm!("clac", options(nomem, nostack));
            core::arch::asm!("mov {}, cr4", out(reg) v, options(nomem, nostack, preserves_flags));
            if v & CR4_SMAP == 0 {
                core::arch::asm!("mov cr4, {}", in(reg) v | CR4_SMAP, options(nostack, preserves_flags));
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
    let smap_str = if !smap {
        "unsupported"
    } else if cr4 & CR4_SMAP != 0 {
        "on"
    } else {
        "off"
    };
    crate::serial_println!(
        "[SEC] SMEP={} SMAP={} WP={} cpu={}",
        smep_str,
        smap_str,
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

// ─── Negative test (feature `hark-smap-probe`, default OFF) ─────────────────
//
// Maps one NX data page (PRESENT|USER) into the live address space, seeds a
// magic byte through the direct map, then:
//  leg A: reads the user VA from ring 0 with AC=0 (no `stac`) inside a
//         usercopy-recovery window. With SMAP on this must #PF with err=0x1
//         (P=1, W/R=0 read, U/S=0 supervisor) and CR2 == the VA, and the
//         window redirects to the recovery label. With SMAP off the read
//         succeeds and returns the magic byte.
//  leg B: reads the same byte through `mm::usercopy::copy_from_user`, i.e.
//         the sanctioned stac/clac path, which must succeed either way.
// Afterwards AC must be clear (pushfq). Non-terminal: page unmapped + freed.

#[cfg(all(target_os = "none", feature = "hark-smap-probe"))]
const SMAP_PROBE_VA: u64 = 0x0000_6000_0001_0000;
#[cfg(all(target_os = "none", feature = "hark-smap-probe"))]
const SMAP_PROBE_MAGIC: u8 = 0x5A;

#[cfg(all(target_os = "none", feature = "hark-smap-probe"))]
pub fn run_smap_probe() {
    use crate::arch::x86_64::interrupts::{LAST_RECOVERED_PF, LAST_RECOVERED_PF_ADDR};
    use crate::mm::address::{VirtAddr, DIRECT_MAP_OFFSET};
    use crate::mm::pmm::PMM;
    use crate::mm::vmm::{active_pml4, PageFlags, PageTableManager};
    use core::sync::atomic::Ordering;

    let smap_cpuid = smap_supported();
    let cr4: u64;
    unsafe { core::arch::asm!("mov {}, cr4", out(reg) cr4, options(nomem, nostack, preserves_flags)) };
    let smap_on = cr4 & CR4_SMAP != 0;
    crate::serial_println!(
        "[SEC-PROBE] smap_supported={} cr4.smap={} gate={} va={:#x}",
        smap_cpuid,
        smap_on,
        smap_active(),
        SMAP_PROBE_VA
    );
    let Some(frame) = PMM.lock().allocate(0) else {
        crate::serial_println!("[SEC-PROBE] smap verdict=SKIP reason=oom");
        return;
    };
    unsafe {
        let p = (frame.as_u64() + DIRECT_MAP_OFFSET) as *mut u8;
        core::ptr::write_bytes(p, 0, 4096);
        core::ptr::write_volatile(p, SMAP_PROBE_MAGIC);
    }
    let mut mgr = PageTableManager::new_for_process(active_pml4());
    if mgr
        .map_page(
            VirtAddr::new(SMAP_PROBE_VA),
            frame,
            PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE,
        )
        .is_err()
    {
        let _ = PMM.lock().free(frame, 0);
        crate::serial_println!("[SEC-PROBE] smap verdict=SKIP reason=map");
        return;
    }

    LAST_RECOVERED_PF.store(u64::MAX, Ordering::Relaxed);
    LAST_RECOVERED_PF_ADDR.store(0, Ordering::Relaxed);

    // Leg A: unbracketed ring-0 read of the user VA.
    let caught: u64;
    let val: u64;
    unsafe {
        let cpu = crate::mm::tlb::current_cpu_index();
        assert!(cpu < 4, "smap probe must run on a tracked CPU");
        let cl = &raw mut crate::arch::x86_64::syscall::CPU_LOCAL[cpu];
        let start_ptr = &raw mut (*cl).usercopy_start_rip;
        let end_ptr = &raw mut (*cl).usercopy_end_rip;
        let rec_ptr = &raw mut (*cl).usercopy_recover_rip;
        core::arch::asm!(
            "xor {caught:e}, {caught:e}",
            "xor {val:e}, {val:e}",
            "lea {tmp}, [rip + 5f]",
            "mov [{start}], {tmp}",
            "lea {tmp}, [rip + 6f]",
            "mov [{end}], {tmp}",
            "lea {tmp}, [rip + 2f]",
            "mov [{rec}], {tmp}",
            "5:",
            "movzx {val:e}, byte ptr [{va}]",
            "6:",
            "jmp 3f",
            "2:",
            "mov {caught:e}, 1",
            "3:",
            "mov qword ptr [{rec}], 0",
            "mov qword ptr [{start}], 0",
            "mov qword ptr [{end}], 0",
            tmp = out(reg) _,
            caught = out(reg) caught,
            val = out(reg) val,
            start = in(reg) start_ptr,
            end = in(reg) end_ptr,
            rec = in(reg) rec_ptr,
            va = in(reg) SMAP_PROBE_VA,
        );
    }
    let err = LAST_RECOVERED_PF.load(Ordering::Relaxed);
    let cr2 = LAST_RECOVERED_PF_ADDR.load(Ordering::Relaxed);

    // Leg B: the sanctioned stac/clac path.
    let mut buf = [0u8; 1];
    let leg_b = crate::mm::usercopy::copy_from_user(SMAP_PROBE_VA, &mut buf);

    let rflags: u64;
    unsafe { core::arch::asm!("pushfq", "pop {}", out(reg) rflags, options(nomem, preserves_flags)) };
    let ac_clear = rflags & (1 << 18) == 0;

    match mgr.unmap_page(VirtAddr::new(SMAP_PROBE_VA)) {
        Ok(p) => {
            let _ = PMM.lock().free(p, 0);
        }
        Err(_) => crate::serial_println!("[SEC-PROBE] smap unmap failed; frame retained"),
    }

    let leg_a_ok = if smap_on {
        caught == 1 && err == 0x1 && cr2 == SMAP_PROBE_VA
    } else {
        caught == 0 && val == u64::from(SMAP_PROBE_MAGIC)
    };
    let leg_b_ok = leg_b.is_ok() && buf[0] == SMAP_PROBE_MAGIC;
    let pass = leg_a_ok && leg_b_ok && ac_clear;
    crate::serial_println!(
        "[SEC-PROBE] ring0-read-user-page no-stac fault-caught={} err={:#x} cr2={:#x} read={:#x}",
        caught == 1,
        err,
        cr2,
        val
    );
    crate::serial_println!(
        "[SEC-PROBE] copy_from_user(stac) ok={} byte={:#x} ac_clear_after={} smap verdict={}",
        leg_b.is_ok(),
        buf[0],
        ac_clear,
        if pass { "PASS" } else { "FAIL" }
    );
}
