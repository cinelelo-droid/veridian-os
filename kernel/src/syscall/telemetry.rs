use core::sync::atomic::Ordering;
use veridian_shared::syscall_abi::TelemetryData;

// ── Shared Telemetry Page Helpers ────────────────────────────────────

pub static mut TELEMETRY_PHYS_FRAME: u64 = 0;

pub fn init_telemetry_page() {
    unsafe {
        let frame = crate::mm::pmm::PMM
            .lock()
            .allocate(0)
            .expect("[TELEMETRY] Failed to allocate physical frame");
        TELEMETRY_PHYS_FRAME = frame.as_u64();

        let ptr =
            (TELEMETRY_PHYS_FRAME + crate::mm::address::DIRECT_MAP_OFFSET) as *mut TelemetryData;
        core::ptr::write(
            ptr,
            TelemetryData {
                context_switches: core::sync::atomic::AtomicU64::new(0),
                syscall_count: core::sync::atomic::AtomicU64::new(0),
                page_faults: core::sync::atomic::AtomicU64::new(0),
                cpu_ticks: core::sync::atomic::AtomicU64::new(0),
                context_switches_cores: [
                    core::sync::atomic::AtomicU64::new(0),
                    core::sync::atomic::AtomicU64::new(0),
                    core::sync::atomic::AtomicU64::new(0),
                    core::sync::atomic::AtomicU64::new(0),
                ],
                uptime_ticks: core::sync::atomic::AtomicU64::new(0),
                pmm_total_frames: core::sync::atomic::AtomicU64::new(0),
                pmm_free_frames: core::sync::atomic::AtomicU64::new(0),
                pmm_free_frames_by_order: [
                    core::sync::atomic::AtomicU64::new(0),
                    core::sync::atomic::AtomicU64::new(0),
                    core::sync::atomic::AtomicU64::new(0),
                    core::sync::atomic::AtomicU64::new(0),
                    core::sync::atomic::AtomicU64::new(0),
                    core::sync::atomic::AtomicU64::new(0),
                    core::sync::atomic::AtomicU64::new(0),
                    core::sync::atomic::AtomicU64::new(0),
                    core::sync::atomic::AtomicU64::new(0),
                    core::sync::atomic::AtomicU64::new(0),
                    core::sync::atomic::AtomicU64::new(0),
                ],
                pmm_largest_free_order: core::sync::atomic::AtomicU64::new(u64::MAX),
            },
        );
    }
    crate::serial_println!(
        "[TELEMETRY] Shared telemetry page initialized at phys {0:#x}",
        unsafe { TELEMETRY_PHYS_FRAME }
    );
    // First PMM snapshot lands here rather than on the next alloc/free:
    // the page's own frame was carved while TELEMETRY_PHYS_FRAME was
    // still 0, so without this the `mem` counters would read all-zero
    // until the first later allocation.
    {
        let pmm = crate::mm::pmm::PMM.lock();
        pmm.publish_telemetry();
    }
}

/// LANE-09 `mem`: republish the PMM buddy counters. Called by
/// `BuddyAllocator` at the end of every successful allocate/free (and
/// once at PMM init). 14 relaxed stores — cheap next to the alloc/free
/// list surgery itself, and every field lands atomically so the
/// ring-3 reader can never observe a torn mid-update line.
///
/// `per_order[o]` is free 4 KiB frames held at buddy order `o`
/// (`blocks << o`); `largest` is `largest_free_order()` (`None` when
/// drained — published as `u64::MAX`, the ABI's "none" sentinel).
pub fn record_pmm_snapshot(total: u64, free: u64, per_order: &[u64; 11], largest: Option<usize>) {
    unsafe {
        if TELEMETRY_PHYS_FRAME != 0 {
            let ptr = (TELEMETRY_PHYS_FRAME + crate::mm::address::DIRECT_MAP_OFFSET)
                as *const TelemetryData;
            (*ptr).pmm_total_frames.store(total, Ordering::Relaxed);
            (*ptr).pmm_free_frames.store(free, Ordering::Relaxed);
            for (i, n) in per_order.iter().enumerate() {
                (*ptr).pmm_free_frames_by_order[i].store(*n, Ordering::Relaxed);
            }
            (*ptr)
                .pmm_largest_free_order
                .store(largest.map(|o| o as u64).unwrap_or(u64::MAX), Ordering::Relaxed);
        }
    }
}

#[inline]
pub fn record_context_switch() {
    unsafe {
        if TELEMETRY_PHYS_FRAME != 0 {
            let ptr = (TELEMETRY_PHYS_FRAME + crate::mm::address::DIRECT_MAP_OFFSET)
                as *const TelemetryData;
            (*ptr).context_switches.fetch_add(1, Ordering::Relaxed);
            let cpu = crate::mm::tlb::current_cpu_index();
            if cpu < 4 {
                (*ptr).context_switches_cores[cpu].fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}

#[inline]
pub fn record_syscall() {
    unsafe {
        if TELEMETRY_PHYS_FRAME != 0 {
            let ptr = (TELEMETRY_PHYS_FRAME + crate::mm::address::DIRECT_MAP_OFFSET)
                as *const TelemetryData;
            (*ptr).syscall_count.fetch_add(1, Ordering::Relaxed);
        }
    }
}

#[inline]
pub fn record_page_fault() {
    unsafe {
        if TELEMETRY_PHYS_FRAME != 0 {
            let ptr = (TELEMETRY_PHYS_FRAME + crate::mm::address::DIRECT_MAP_OFFSET)
                as *const TelemetryData;
            (*ptr).page_faults.fetch_add(1, Ordering::Relaxed);
        }
    }
}

#[inline]
pub fn record_cpu_tick() {
    unsafe {
        if TELEMETRY_PHYS_FRAME != 0 {
            let ptr = (TELEMETRY_PHYS_FRAME + crate::mm::address::DIRECT_MAP_OFFSET)
                as *const TelemetryData;
            (*ptr).cpu_ticks.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// Lane-01 shell `uptime`: bump the BSP-only tick counter. Called from
/// the timer IRQ path only when `current_cpu_index() == 0`, so the field
/// advances at the PIT rate (~100 Hz) regardless of the -smp count —
/// unlike `cpu_ticks`, which sums all cores.
#[inline]
pub fn record_uptime_tick() {
    unsafe {
        if TELEMETRY_PHYS_FRAME != 0 {
            let ptr = (TELEMETRY_PHYS_FRAME + crate::mm::address::DIRECT_MAP_OFFSET)
                as *const TelemetryData;
            (*ptr).uptime_ticks.fetch_add(1, Ordering::Relaxed);
        }
    }
}
