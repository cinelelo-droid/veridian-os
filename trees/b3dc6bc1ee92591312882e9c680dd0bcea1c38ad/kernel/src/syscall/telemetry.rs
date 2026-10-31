use core::sync::atomic::Ordering;
use veridian_shared::syscall_abi::{
    SchedTelemetryRow, TelemetryData, SCHED_TELEMETRY_NAME, SCHED_TELEMETRY_ROWS,
};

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
                guest_console_active: core::sync::atomic::AtomicU64::new(0),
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
                // LANE-09 r10 `top`: per-thread sched rows — zeroed;
                // the tid==0 sentinel keeps a row invisible until the
                // first scheduler event publishes it.
                sched_rows: [const {
                    SchedTelemetryRow {
                        tid: core::sync::atomic::AtomicU64::new(0),
                        state: core::sync::atomic::AtomicU64::new(0),
                        dispatches: core::sync::atomic::AtomicU64::new(0),
                        last_run_tick: core::sync::atomic::AtomicU64::new(0),
                        ready_since: core::sync::atomic::AtomicU64::new(0),
                        wait_ticks: core::sync::atomic::AtomicU64::new(0),
                        priority: core::sync::atomic::AtomicU64::new(0),
                        name: [0; SCHED_TELEMETRY_NAME],
                    }
                }; SCHED_TELEMETRY_ROWS],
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
            let n = (*ptr).syscall_count.fetch_add(1, Ordering::Relaxed) + 1;
            // DIAG (lane04 persist): independent-of-ticks heartbeat —
            // every 2048th syscall prints cpu index raw. If syscall
            // marks keep flowing while `<l:` tick marks stop, PIT IRQ0
            // died; if both stop, the CPU/userspace itself is wedged.
            #[cfg(feature = "hypervisor-linux-smoke")]
            if n % 2048 == 0 {
                let cpu = crate::mm::tlb::current_cpu_index() as u8;
                let mut s = crate::serial::SERIAL.lock();
                s.write_byte_raw(b'<');
                s.write_byte_raw(b's');
                s.write_byte_raw(b':');
                s.write_byte_raw(b'0' + (cpu & 0xf));
                s.write_byte_raw(b'>');
            }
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
=======
// ── LANE-09 r10 `top`: per-thread sched row mirror ─────────────────
//
// The mirror is event-driven, O(1) per call, and ONLY runs at points
// where the caller already holds that slot's THREADS lock — queue
// link/unlink, dispatch, park, suspend, slot free. It never scans:
// the per-tick path stays untouched and a quiet thread costs nothing.
//
// Store discipline: every field is a relaxed atomic store, then `tid`
// LAST — tid is the occupancy sentinel and (on x86 TSO, where all
// stores retire in order) its appearance commits the identity the row
// belongs to. `clear_sched_row` reverses that: tid=0 FIRST hides the
// row, then the rest is zeroed. A row's counters may tear against one
// another mid-publish — same relaxed convention as the PMM block.

/// Mirror a live TCB's sched counters + name + state into its
/// telemetry row. `idx` is the THREADS slot; slots at/above the
/// bounded row window (and the pre-init page) are skipped — the TCB
/// counters remain authoritative.
#[inline]
pub fn publish_sched_row(idx: usize, tcb: &crate::sched::tcb::Tcb) {
    unsafe {
        if TELEMETRY_PHYS_FRAME == 0 || idx >= SCHED_TELEMETRY_ROWS {
            return;
        }
        let ptr = (TELEMETRY_PHYS_FRAME + crate::mm::address::DIRECT_MAP_OFFSET)
            as *const TelemetryData;
        let row = &(*ptr).sched_rows[idx];
        row.state.store(tcb.state as u64, Ordering::Relaxed);
        row.dispatches
            .store(tcb.sched_dispatches, Ordering::Relaxed);
        row.last_run_tick
            .store(tcb.sched_last_run_tick, Ordering::Relaxed);
        row.ready_since
            .store(tcb.sched_ready_since, Ordering::Relaxed);
        row.wait_ticks
            .store(tcb.sched_wait_ticks, Ordering::Relaxed);
        row.priority.store(tcb.priority as u64, Ordering::Relaxed);
        // Name is the TCB's fixed [u8;32] field copied verbatim
        // (NUL-padded already); plain byte stores are safe — the
        // kernel is the only writer and the tid-last publish below
        // gates visibility.
        let name_dst = &raw const row.name as *mut u8;
        for i in 0..SCHED_TELEMETRY_NAME {
            name_dst.add(i).write_volatile(tcb.name[i]);
        }
        // Sentinel LAST: the row reads as this thread's only once the
        // identity commits. Relaxed is sufficient on x86 TSO; the
        // store's program position is what the ABI documents.
        row.tid.store(tcb.tid, Ordering::Relaxed);
    }
}

/// Hide a slot's telemetry row — called when the slot goes free or is
/// reserved for a new occupant (alloc/reap). tid=0 lands FIRST so no
/// reader can pair the old identity with the zeroed counters.
#[inline]
pub fn clear_sched_row(idx: usize) {
    unsafe {
        if TELEMETRY_PHYS_FRAME == 0 || idx >= SCHED_TELEMETRY_ROWS {
            return;
        }
        let ptr = (TELEMETRY_PHYS_FRAME + crate::mm::address::DIRECT_MAP_OFFSET)
            as *const TelemetryData;
        let row = &(*ptr).sched_rows[idx];
        row.tid.store(0, Ordering::Relaxed);
        row.state.store(0, Ordering::Relaxed);
        row.dispatches.store(0, Ordering::Relaxed);
        row.last_run_tick.store(0, Ordering::Relaxed);
        row.ready_since.store(0, Ordering::Relaxed);
        row.wait_ticks.store(0, Ordering::Relaxed);
        row.priority.store(0, Ordering::Relaxed);
        let name_dst = &raw const row.name as *mut u8;
        for i in 0..SCHED_TELEMETRY_NAME {
            name_dst.add(i).write_volatile(0);
        }
>>>>>>> f2ea56ea0 (lane09 r10: sched telemetry 'top'/'prio' — dispatch/queued/wait per-row, STARVED flag, dead-probe priority re-assert fix)
    }
}
