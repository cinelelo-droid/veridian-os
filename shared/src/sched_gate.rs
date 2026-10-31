//! AI-DAEMON imbalance-migrator gating, shared by the kernel (syscall and
//! remote-enqueue edges) and init's `ai_daemon_entry`. Pure arithmetic over
//! an online-CPU bitmask and a per-core telemetry snapshot — no atomics, no
//! hardware — so the host harness mounts this file and pins the exact
//! decision the daemon makes on the wire.
//!
//! The defect this pins shut: under `-smp 1` the telemetry page has four
//! counter slots but only core 0 exists. Slots 1-3 read permanently zero,
//! so the legacy skew rule (`max>5 && diff*100/max>30` over all four slots)
//! fired on absent cores and the syscall migrated a thread to a CPU the
//! frozen topology has no APIC for — a kernel panic on the IPI edge.
//! Freeze status: contract-internal — not ABI (P40-R2; recorded at R0.12, Phase 40.2).

/// Scheduler run-queue slots tracked by the telemetry page and the kernel
/// placement model (`CORE_QUEUE_COUNT`).
pub const TRACKED_CORES: usize = 4;

/// Telemetry bitmask: bit `cpu` is set when that scheduler CPU registered
/// online. Published by the kernel through `TelemetryData::online_cpus`.
pub const fn cpu_online(online_mask: u64, cpu: usize) -> bool {
    cpu < TRACKED_CORES && cpu < 64 && (online_mask >> cpu as u64) & 1 != 0
}

/// Count of online cores in the mask (bounded by `TRACKED_CORES`).
pub const fn online_count(online_mask: u64) -> usize {
    let mut n = 0usize;
    let mut cpu = 0usize;
    while cpu < TRACKED_CORES {
        if cpu_online(online_mask, cpu) {
            n += 1;
        }
        cpu += 1;
    }
    n
}

/// The pre-fix heuristic, kept as a model for the control pin: skew over
/// all four counter slots regardless of whether the cores exist.
pub const fn ungated_imbalance(cores: &[u64; TRACKED_CORES]) -> bool {
    let mut max_val = cores[0];
    let mut min_val = cores[0];
    let mut i = 1usize;
    while i < TRACKED_CORES {
        if cores[i] > max_val {
            max_val = cores[i];
        }
        if cores[i] < min_val {
            min_val = cores[i];
        }
        i += 1;
    }
    max_val > 5 && (max_val - min_val) * 100 / max_val > 30
}

/// The gated migrator pick: the least-loaded *online* core when the skew
/// rule trips across the online set, else `None`. Fewer than two online
/// cores can never produce a target — the daemon cannot fire on absent or
/// idle-looking cores, only on a real cross-core imbalance.
pub fn imbalance_target(cores: &[u64; TRACKED_CORES], online_mask: u64) -> Option<usize> {
    if online_count(online_mask) < 2 {
        return None;
    }
    let mut max_val = 0u64;
    let mut min_val = u64::MAX;
    let mut min_idx = 0usize;
    let mut seen = false;
    let mut i = 0usize;
    while i < TRACKED_CORES {
        if cpu_online(online_mask, i) {
            if !seen || cores[i] < min_val {
                min_val = cores[i];
                min_idx = i;
            }
            if cores[i] > max_val {
                max_val = cores[i];
            }
            seen = true;
        }
        i += 1;
    }
    if max_val > 5 && (max_val - min_val) * 100 / max_val > 30 {
        Some(min_idx)
    } else {
        None
    }
}
