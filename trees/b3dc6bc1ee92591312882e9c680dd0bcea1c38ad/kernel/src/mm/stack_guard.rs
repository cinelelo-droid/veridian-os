//! # Static-stack guard pages (LANE-06)
//!
//! Every fixed-size kernel stack lives in a slot whose FIRST 4 KiB is a
//! guard band. `install()` runs once inside `mm::init` (BSP only,
//! interrupts not yet armed, PMM + Direct Physical Map live) and unmaps
//! each band, so a downward stack underflow faults on the slot's own
//! guard instead of silently rewriting the neighbouring stack's top —
//! the wiped-parked-frame class behind the lane-03/lane-04
//! `recv-stale rx=6` wedge and, on SMP, a silent AP-side IST corruption
//! with no tripwire at all.
//!
//! Coverage (every band is a real unmapped page, not a canary):
//!
//! | region                | slots            | usable   | guard |
//! |-----------------------|------------------|----------|-------|
//! | `KERNEL_STACKS`       | 256 (4 idle + 252 thread) | 256 KiB | 4 KiB |
//! | `CORE_IST_STACKS`     | 12 (4 cores × DF/NMI/MC)  | 16 KiB  | 4 KiB |
//! | `CORE_KERNEL_STACKS`  | 4 (per-core initial RSP0) | 16 KiB  | 4 KiB |
//! | BSP boot stack        | 1 (physmap page below it) | 1 MiB  | 4 KiB |
//!
//! ## Residual bound (documented, not hidden)
//!
//! A 4 KiB guard catches every LINEAR underflow: push chains, bounded
//! frames, and any single `sub rsp, N` whose writes land within the band.
//! The theoretical gap is a single frame larger than the band pushed
//! while `rsp` is already inside the last `frame_size` bytes of usable
//! stack AND whose writes skip the band entirely — bounded below by the
//! largest kernel frame (~47 KiB measured on `dispatch`). The frames
//! that actually reach the floor are the deep-chain LEAVES (small), so
//! the residual is narrow; closing it entirely would need compiler stack
//! probes, which no_std x86_64 codegen does not emit.
//!
//! ## Fail-closed contract
//!
//! Install verifies every band via `translate() == None` and PANICS on a
//! residual mapping or a page-table-alloc failure: booting with a
//! silently-present guard band IS the silent-corruption class this
//! mechanism exists to kill.
//!
//! The pure geometry (`GuardTable`) is `#[path]`-mounted by the
//! r01a-host suite; the page-table surgery and the feature-gated live
//! probes stay under `cfg(target_os = "none")`.

/// Bytes reserved at the low end of every guarded stack slot — the
/// hardware guard once unmapped. One page is the smallest unit the VMM
/// can unmap.
pub const GUARD_BAND_SIZE: u64 = 4096;

/// One band of guard pages sharing a stride: `count` slots, each with a
/// `GUARD_BAND_SIZE` band at `base + idx * stride`. `base` is the first
/// slot's guard byte — i.e. the array base when the band is the first
/// field of the slot struct (compile-pinned by `offset_of!` asserts at
/// each producer).
#[derive(Clone, Copy, Debug)]
pub struct GuardTable {
    pub base: u64,
    pub stride: u64,
    pub count: usize,
    pub name: &'static str,
}

impl GuardTable {
    /// VA of slot `idx`'s guard band's first byte, `None` if `idx` is out
    /// of range or the address arithmetic overflows.
    pub const fn guard_vaddr(&self, idx: usize) -> Option<u64> {
        if idx >= self.count {
            return None;
        }
        match (idx as u64).checked_mul(self.stride) {
            Some(off) => self.base.checked_add(off),
            None => None,
        }
    }

    /// The invariant the installer unmaps page-at-a-time against: the
    /// table base is page-aligned, the stride is a whole number of pages,
    /// and a band never exceeds its own slot.
    pub const fn well_formed(&self) -> bool {
        self.base % GUARD_BAND_SIZE == 0
            && self.stride % GUARD_BAND_SIZE == 0
            && self.stride >= GUARD_BAND_SIZE
            && self.count > 0
    }

    /// VA just below the slot's usable floor — the first byte a real
    /// underflow writes. Used by the live probe to simulate the deepest
    /// possible in-band touch.
    pub const fn deepest_band_byte(&self, idx: usize) -> Option<u64> {
        match self.guard_vaddr(idx) {
            Some(va) => va.checked_add(GUARD_BAND_SIZE - 8),
            None => None,
        }
    }
}

// ─── Kernel-side installer + probes ─────────────────────────────────────

/// Unmap every guard band the kernel statically knows about, plus the
/// optional Direct-Physical-Map page reserved below the BSP boot stack.
///
/// Runs inside `mm::init` AFTER `set_direct_map_ready`: the identity
/// map's upper PDPT entries are already torn down, so PMM frame
/// allocations for the huge-page splits must already be direct-map
/// backed.
#[cfg(target_os = "none")]
pub fn install(bsp_stack_guard_phys: Option<u64>) {
    use crate::mm::address::{DIRECT_MAP_OFFSET, VirtAddr};

    let tables = [
        crate::sched::scheduler::kernel_stack_guard_table(),
        crate::arch::x86_64::tss::ist_stack_guard_table(),
        crate::arch::x86_64::tss::transition_stack_guard_table(),
    ];

    let mut unmapped = 0usize;
    {
        let mut vmm = crate::mm::vmm::VMM.lock();
        for table in &tables {
            if !table.well_formed() {
                panic!(
                    "[STACK-GUARD] {} table ill-formed base={:#x} stride={:#x} count={}",
                    table.name, table.base, table.stride, table.count
                );
            }
            for idx in 0..table.count {
                let va = table
                    .guard_vaddr(idx)
                    .expect("[STACK-GUARD] guard table arithmetic overflow");
                match vmm.unmap_kernel_guard_page(VirtAddr::new(va)) {
                    Ok(true) => unmapped += 1,
                    Ok(false) => panic!(
                        "[STACK-GUARD] {} slot {} band {:#x} had no present leaf — \
                         the slot layout is not what the guard table describes",
                        table.name, idx, va
                    ),
                    Err(e) => panic!(
                        "[STACK-GUARD] {} slot {} unmap of {:#x} failed: {}",
                        table.name, idx, va, e
                    ),
                }
            }
            crate::serial_println!(
                "[STACK-GUARD] {}: {} guard pages unmapped (stride {}KiB)",
                table.name,
                table.count,
                table.stride / 1024
            );
        }

        // One CR3 reload covers every cleared PTE; the direct map is
        // already up, so table_at stays valid across it.
        let mut cr3: u64;
        unsafe {
            core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
            core::arch::asm!("mov cr3, {}", in(reg) cr3, options(nostack));
        }

        // Verify: every band VA must now translate to NOTHING. A residual
        // mapping means the "guard" is silently writable — fail closed.
        for table in &tables {
            for idx in 0..table.count {
                let va = table.guard_vaddr(idx).expect("guard table overflow");
                if vmm.translate(VirtAddr::new(va)).is_some() {
                    panic!(
                        "[STACK-GUARD] verify failed: {} slot {} band {:#x} still mapped",
                        table.name, idx, va
                    );
                }
            }
        }

        // BSP boot-stack guard: the physical page was reserved in Step 3
        // so the PMM can never hand it out and re-map it under the idle
        // continuation. Only its physmap alias is torn here — the
        // identity alias is dead post-switch either way.
        match bsp_stack_guard_phys {
            Some(phys) => {
                let va = phys + DIRECT_MAP_OFFSET;
                match vmm.unmap_kernel_guard_page(VirtAddr::new(va)) {
                    Ok(true) => {
                        unmapped += 1;
                        unsafe {
                            core::arch::asm!(
                                "mov {}, cr3",
                                out(reg) cr3,
                                options(nomem, nostack)
                            );
                            core::arch::asm!("mov cr3, {}", in(reg) cr3, options(nostack));
                        }
                        if vmm.translate(VirtAddr::new(va)).is_some() {
                            panic!(
                                "[STACK-GUARD] verify failed: boot-stack guard {:#x} still mapped",
                                va
                            );
                        }
                        crate::serial_println!(
                            "[STACK-GUARD] boot-stack: phys guard {:#x} unmapped from direct map",
                            phys
                        );
                    }
                    Ok(false) => panic!(
                        "[STACK-GUARD] boot-stack guard {:#x} had no present leaf \
                         — reservation/mapping mismatch",
                        va
                    ),
                    Err(e) => panic!(
                        "[STACK-GUARD] boot-stack guard {:#x} unmap failed: {}",
                        va, e
                    ),
                }
            }
            None => crate::serial_println!(
                "[STACK-GUARD] boot-stack: no guard (page below stack not eligible — see PMM step)"
            ),
        }
    }

    crate::serial_println!(
        "[STACK-GUARD] verify=PASS pages={} (256 kstack + 12 ist + 4 rsp0 + <=1 boot)",
        unmapped
    );
}

// ─── lane06-stack-guard-probe: live write-fault evidence ────────────────
//
// The probe arms the SAME usercopy-recovery window the production copy
// paths use (`CPU_LOCAL[cpu].usercopy_{start,end,recover}_rip` — the
// page-fault handler's `usercopy_redirect_target` only redirects kernel
// faults whose RIP lies inside the armed window) around a one-instruction
// store into a guard band. The write faults for real — the handler's
// `[#PF DEBUG] addr=...` line is in the serial log — then the redirect
// lands in `sg_probe_recover`, which flags the catch and `ret`s through
// the call-pushed return address like a normal return. verdict=PASS only
// prints when the fault was caught; a surviving store (guard absent) is
// verdict=FAIL, which is also a gate reject token, so the evidence can
// never read green by accident.
#[cfg(all(target_os = "none", feature = "lane06-stack-guard-probe"))]
core::arch::global_asm!(
    ".globl sg_probe_write",
    "sg_probe_write:",
    "mov qword ptr [rdi], 0x5afe",
    ".globl sg_probe_write_end",
    "sg_probe_write_end:",
    "ret",
    ".globl sg_probe_recover",
    "sg_probe_recover:",
    "mov byte ptr [rip + sg_probe_hit], 1",
    "ret",
    ".data",
    ".globl sg_probe_hit",
    "sg_probe_hit: .byte 0",
    ".text"
);

#[cfg(all(target_os = "none", feature = "lane06-stack-guard-probe"))]
unsafe extern "C" {
    fn sg_probe_write(va: *mut u64);
    fn sg_probe_write_end();
    fn sg_probe_recover();
    static mut sg_probe_hit: u8;
}

/// Arm the copy window, store into `va`, report whether the store
/// faulted. `true` = the guard page held (write raised #PF, redirect
/// fired); `false` = the write landed in real memory (guard missing).
#[cfg(all(target_os = "none", feature = "lane06-stack-guard-probe"))]
fn probe_one(va: u64) -> bool {
    unsafe {
        let cpu = crate::mm::tlb::current_cpu_index();
        assert!(cpu < 4, "stack-guard probe must run on a tracked CPU");
        // Write the flag back to 0 in case a previous probe ran.
        core::ptr::write_volatile(&raw mut sg_probe_hit, 0u8);
        let cl = &mut crate::arch::x86_64::syscall::CPU_LOCAL[cpu];
        cl.usercopy_start_rip = sg_probe_write as usize as u64;
        cl.usercopy_end_rip = sg_probe_write_end as usize as u64;
        cl.usercopy_recover_rip = sg_probe_recover as usize as u64;
        sg_probe_write(va as *mut u64);
        let hit = core::ptr::read_volatile(&raw const sg_probe_hit);
        cl.usercopy_recover_rip = 0;
        cl.usercopy_start_rip = 0;
        cl.usercopy_end_rip = 0;
        hit == 1
    }
}

/// LANE-06 live guard probe (`lane06-stack-guard-probe`, default OFF).
/// Two armed-window fault injections on the BSP: the deepest byte of
/// `KERNEL_STACKS[255]`'s band (the thread-slot wipe class) and cpu1's
/// DF-IST band (per-core exception stacks — proof the APs' stacks are
/// guarded before they even boot). Each caught fault prints the real
/// handler's `[#PF DEBUG]` line; the ordered marker chain for the gate
/// is `armed` → `fault-caught` ×2 → `verdict=PASS`. Boot then continues
/// normally — the window is disarmed before return.
#[cfg(all(target_os = "none", feature = "lane06-stack-guard-probe"))]
pub fn run_live_probe() {
    let kstacks = crate::sched::scheduler::kernel_stack_guard_table();
    let kstack_va = kstacks
        .deepest_band_byte(crate::sched::scheduler::MAX_THREADS - 1)
        .expect("kstack guard table overflow");
    let ist = crate::arch::x86_64::tss::ist_stack_guard_table();
    // cpu1's DOUBLE_FAULT IST band: [cpu][ist] flattened at stride.
    let ist_va = ist
        .deepest_band_byte(1 * 3 + crate::arch::x86_64::tss::DOUBLE_FAULT_IST_INDEX as usize)
        .expect("IST guard table overflow");
    crate::serial_println!(
        "[STACK-GUARD-PROBE] armed targets kstack={:#x} cpu1_df_ist={:#x}",
        kstack_va,
        ist_va
    );

    let k_caught = probe_one(kstack_va);
    crate::serial_println!(
        "[STACK-GUARD-PROBE] kstack fault-caught={} target={:#x}",
        k_caught,
        kstack_va
    );
    let i_caught = probe_one(ist_va);
    crate::serial_println!(
        "[STACK-GUARD-PROBE] ist fault-caught={} target={:#x}",
        i_caught,
        ist_va
    );

    if k_caught && i_caught {
        crate::serial_println!("[STACK-GUARD-PROBE] verdict=PASS");
    } else {
        crate::serial_println!("[STACK-GUARD-PROBE] verdict=FAIL");
    }
}

/// Read-only AP-side evidence (`lane06-stack-guard-apcheck`, default
/// OFF): an AP `translate()`s its OWN DF-IST band and its idle
/// `KERNEL_STACKS` band, proving per-core bands are unmapped on the core
/// that would fault on them. Non-terminal — the boot continues and the
/// default marker chain still completes.
#[cfg(all(target_os = "none", feature = "lane06-stack-guard-apcheck"))]
pub fn ap_guard_probe(cpu_id: usize) {
    use crate::mm::address::VirtAddr;

    let ist = crate::arch::x86_64::tss::ist_stack_guard_table();
    let df_va = ist
        .guard_vaddr(cpu_id * 3 + crate::arch::x86_64::tss::DOUBLE_FAULT_IST_INDEX as usize)
        .expect("IST guard table overflow");
    let kstacks = crate::sched::scheduler::kernel_stack_guard_table();
    let idle_va = kstacks
        .guard_vaddr(cpu_id)
        .expect("kstack guard table overflow");
    let vmm = crate::mm::vmm::VMM.lock();
    let df_mapped = vmm.translate(VirtAddr::new(df_va)).is_some();
    let idle_mapped = vmm.translate(VirtAddr::new(idle_va)).is_some();
    drop(vmm);
    crate::serial_println!(
        "[STACK-GUARD-AP] cpu={} df_ist_guard={:#x} mapped={} idle_stack_guard={:#x} mapped={}",
        cpu_id,
        df_va,
        df_mapped,
        idle_va,
        idle_mapped
    );
}
