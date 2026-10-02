use core::sync::atomic::Ordering;
use veridian_shared::syscall_abi::TelemetryData;

// ── Shared Telemetry Page Helpers ────────────────────────────────────

pub static mut TELEMETRY_PHYS_FRAME: u64 = 0;

pub fn init_telemetry_page() {
    // SAFETY: `ptr` names the window/frame mapped or bounded above.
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
                sched_now_us: core::sync::atomic::AtomicU64::new(0),
            },
        );
    }
    crate::serial_println!(
        "[TELEMETRY] Shared telemetry page initialized at phys {0:#x}",
        // SAFETY: the static is written once during init before concurrent readers run.
        unsafe { TELEMETRY_PHYS_FRAME }
    );
}

#[inline]
pub fn record_context_switch() {
    // SAFETY: the static is written once during init before concurrent readers run.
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
    // SAFETY: the static is written once during init before concurrent readers run.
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
    // SAFETY: the static is written once during init before concurrent readers run.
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
    // SAFETY: the static is written once during init before concurrent readers run.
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
    // SAFETY: the static is written once during init before concurrent readers run.
    unsafe {
        if TELEMETRY_PHYS_FRAME != 0 {
            let ptr = (TELEMETRY_PHYS_FRAME + crate::mm::address::DIRECT_MAP_OFFSET)
                as *const TelemetryData;
            (*ptr).cpu_ticks.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// IPC-FASE5: publish the BSP queue's `local_ticks` as the scheduler
/// clock face `sched_now_us` — the monotonic µs domain every R15
/// deadline is an instant on. Single writer (logical cpu 0, inside its
/// `CORE_QUEUES` hold at the single `local_ticks` mutation point), so
/// the mirror is the BSP clock verbatim between ticks and never goes
/// backwards.
#[inline]
pub fn publish_sched_now_us(now_us: u64) {
    // SAFETY: the static is written once during init before concurrent readers run.
    unsafe {
        if TELEMETRY_PHYS_FRAME != 0 {
            let ptr = (TELEMETRY_PHYS_FRAME + crate::mm::address::DIRECT_MAP_OFFSET)
                as *const TelemetryData;
            (*ptr).sched_now_us.store(now_us, Ordering::Release);
        }
    }
}

/// IPC-FASE5: the published scheduler clock. Kernel-side readers
/// (the IPC deadline arm) share the same observable userland reads off
/// the n page. Zero until the page exists — no arm can run before
/// userland does.
#[inline]
pub fn sched_now_us() -> u64 {
    // SAFETY: the static is written once during init before concurrent readers run.
    unsafe {
        if TELEMETRY_PHYS_FRAME == 0 {
            0
        } else {
            let ptr = (TELEMETRY_PHYS_FRAME + crate::mm::address::DIRECT_MAP_OFFSET)
                as *const TelemetryData;
            (*ptr).sched_now_us.load(Ordering::Acquire)
        }
    }
}
