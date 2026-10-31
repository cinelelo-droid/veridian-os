use crate::mm::address::{PhysAddr, VirtAddr};
use crate::mm::tlb_targets::{remote_shootdown_targets, MAX_TRACKED_CPUS};
use crate::sched::tcb::ThreadState;
use core::sync::atomic::{AtomicU64, Ordering};

/// Mask of active CPUs (represented as bits).
#[derive(Debug)]
pub struct CpuMask(pub AtomicU64);

impl CpuMask {
    pub const fn new(val: u64) -> Self {
        Self(AtomicU64::new(val))
    }

    pub fn set(&self, cpu: usize) {
        self.0.fetch_or(1 << cpu, Ordering::SeqCst);
    }

    pub fn clear(&self, cpu: usize) {
        self.0.fetch_and(!(1 << cpu), Ordering::SeqCst);
    }

    pub fn load(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

/// Track active PML4 address on each CPU (up to 8 CPUs).
pub static ACTIVE_VSPACES: [AtomicU64; MAX_TRACKED_CPUS] = [
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
];

/// Local APIC Base Address.
pub const LAPIC_BASE: u64 = 0xFEE00000;

/// Get the current CPU ID by reading the Local APIC ID register.
pub fn cpu_id() -> usize {
    unsafe {
        let lapic = (LAPIC_BASE + crate::mm::address::DIRECT_MAP_OFFSET) as *const u32;
        let id_reg = lapic.add(0x20 / 4).read_volatile();
        (id_reg >> 24) as usize
    }
}

/// Send a TLB shootdown IPI to a target CPU.
pub unsafe fn send_tlb_shootdown_ipi(apic_id: u8) {
    let lapic = (LAPIC_BASE + crate::mm::address::DIRECT_MAP_OFFSET) as *mut u32;
    // Wait for any previous IPI to dispatch
    unsafe {
        while lapic.add(0x300 / 4).read_volatile() & (1 << 12) != 0 {}
        // Write target APIC ID to ICR high (bits 24-31)
        lapic.add(0x310 / 4).write_volatile((apic_id as u32) << 24);
        // Write TLB shootdown vector 251 to ICR low
        lapic.add(0x300 / 4).write_volatile(251);
    }
}

/// Get the CPU affinity mask for a given VSpace.
pub fn get_vspace_cpumask(pml4: PhysAddr) -> u64 {
    let registry = crate::mm::vmm::CREATED_VSPACES.lock();
    for entry in registry.iter().flatten() {
        if entry.root == pml4 {
            return entry.affinity.load();
        }
    }
    0
}

/// Flush virtual pages for a specific VSpace, notifying all active cores via IPI
/// and marking inactive/suspended threads as stale for lazy evaluation.
pub fn flush_vspace_invalidations_batched_locked(pml4: PhysAddr, pages: &[VirtAddr]) {
    let my_cpu = cpu_id();
    let mask = get_vspace_cpumask(pml4);

    // Invalidate locally on current CPU
    for &page in pages {
        unsafe {
            core::arch::asm!("invlpg [{}]", in(reg) page.as_u64(), options(nostack, preserves_flags));
        }
    }

    // Send targeted TLB shootdown IPI to other active cores running this VSpace
    let targets = remote_shootdown_targets(mask, my_cpu);
    for cpu in 0..MAX_TRACKED_CPUS {
        if (targets & (1 << cpu)) != 0 {
            unsafe {
                send_tlb_shootdown_ipi(cpu as u8);
            }
        }
    }

    // Mark tlb_stale = true for all threads of this VSpace that are NOT currently running on any CPU
    for idx in 0..crate::sched::scheduler::MAX_THREADS {
        let mut thread = crate::sched::scheduler::THREADS[idx].lock();
        if let Some(ref mut entry) = *thread {
            if entry.tcb.vspace_root == pml4 && entry.tcb.state != ThreadState::Running {
                entry.tcb.tlb_stale.store(true, Ordering::Release);
            }
        }
    }
}

/// Flush virtual pages for a specific VSpace, notifying all active cores via IPI
/// and marking inactive/suspended threads as stale for lazy evaluation.
pub fn flush_vspace_invalidations_batched(pml4: PhysAddr, pages: &[VirtAddr]) {
    flush_vspace_invalidations_batched_locked(pml4, pages);
}
