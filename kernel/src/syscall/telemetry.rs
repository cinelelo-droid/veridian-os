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
                online_cpus: core::sync::atomic::AtomicU64::new(
                    crate::mm::tlb::online_cpus_mask(),
                ),
            },
        );
    }
    crate::serial_println!(
        "[TELEMETRY] Shared telemetry page initialized at phys {0:#x}",
        unsafe { TELEMETRY_PHYS_FRAME }
    );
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

/// Publish a newly-registered scheduler CPU into the shared telemetry
/// page so userspace (the AI daemon's imbalance migrator) can see which
/// cores actually exist. No-op until the page is mapped.
#[inline]
pub fn note_cpu_online(cpu_index: usize) {
    unsafe {
        if TELEMETRY_PHYS_FRAME != 0 {
            let ptr = (TELEMETRY_PHYS_FRAME + crate::mm::address::DIRECT_MAP_OFFSET)
                as *const TelemetryData;
            (*ptr)
                .online_cpus
                .fetch_or(1u64 << cpu_index, Ordering::Release);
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
