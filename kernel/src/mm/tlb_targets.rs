//! Hardware-independent TLB shootdown target selection.

/// Maximum number of CPUs tracked by the active-VSpace registry.
pub const MAX_TRACKED_CPUS: usize = 8;

/// Mask containing only CPUs represented by the active-VSpace registry.
pub const TRACKED_CPU_MASK: u64 = (1u64 << MAX_TRACKED_CPUS) - 1;

/// Return remote CPUs which must receive a TLB shootdown.
///
/// The caller's CPU is always excluded and high bits outside the registry are
/// ignored, preventing an invalid APIC target from being derived from a stale
/// affinity mask.
#[inline]
pub const fn remote_shootdown_targets(active_mask: u64, local_cpu: usize) -> u64 {
    let tracked = active_mask & TRACKED_CPU_MASK;
    if local_cpu < MAX_TRACKED_CPUS {
        tracked & !(1u64 << local_cpu)
    } else {
        tracked
    }
}
