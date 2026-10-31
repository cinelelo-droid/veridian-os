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
<<<<<<< HEAD
=======

/// Lane-04 guest console: publish the COM1-wire ownership flag to
/// ring-3. While nonzero, init's polled COM1 input driver stands down
/// so host keystrokes route to the guest's emulated COM2 (the
/// `SYS_GUEST_RUN` drain), not the shell's command queue.
#[inline]
pub fn set_guest_console_active(active: bool) {
    unsafe {
        if TELEMETRY_PHYS_FRAME != 0 {
            let ptr = (TELEMETRY_PHYS_FRAME + crate::mm::address::DIRECT_MAP_OFFSET)
                as *const TelemetryData;
            (*ptr)
                .guest_console_active
                .store(active as u64, Ordering::Release);
        }
    }
}

/// Lane-04 guest console: the kernel-side read-back of the COM1-wire
/// ownership flag. While true, `SerialPort::write_byte` suppresses
/// host-side COM1 TX (klog still records it) so kernel logs and init's
/// `SYS_PRINT` stream cannot interleave into the guest's byte-exact
/// console; the bridge's mirror path uses `write_byte_raw` to stay on
/// the wire. Fatal paths clear the flag first so a mid-session crash
/// still reaches the operator.
#[inline]
pub fn guest_console_active() -> bool {
    unsafe {
        if TELEMETRY_PHYS_FRAME == 0 {
            return false;
        }
        let ptr = (TELEMETRY_PHYS_FRAME + crate::mm::address::DIRECT_MAP_OFFSET)
            as *const TelemetryData;
        (*ptr).guest_console_active.load(Ordering::Acquire) != 0
    }
}
>>>>>>> 5a1505bda (feat(lane04): interactive guest console proven live — COM1 wire gate + launch-stack underflow fix)
