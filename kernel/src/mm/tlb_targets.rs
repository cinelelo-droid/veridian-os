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

/// Select every online CPU that is executing, or is about to execute, the
/// edited CR3.  The initiating CPU always performs its own invalidation even
/// when it edits a child VSpace that is not active anywhere yet.
#[inline]
pub const fn cr3_shootdown_targets(
    online_mask: u64,
    active_match_mask: u64,
    pending_match_mask: u64,
    local_cpu: usize,
) -> u64 {
    let mut targets = (active_match_mask | pending_match_mask) & online_mask & TRACKED_CPU_MASK;
    if local_cpu < MAX_TRACKED_CPUS {
        targets |= 1u64 << local_cpu;
    }
    targets
}

/// F-MM-1-2: select every online tracked CPU — the stale set for an
/// edit to the shared kernel half. Direct-map installs (MMIO re-flags
/// and leaf splits) are reachable under any CR3 because the upper-half
/// tables are shared by every VSpace, so a CR3-matched subset would
/// leave stale translations on CPUs running other VSpaces.
#[inline]
pub const fn shared_kernel_shootdown_targets(online_mask: u64, local_cpu: usize) -> u64 {
    let mut targets = online_mask & TRACKED_CPU_MASK;
    if local_cpu < MAX_TRACKED_CPUS {
        targets |= 1u64 << local_cpu;
    }
    targets
}

#[cfg(test)]
mod tests {
    use super::cr3_shootdown_targets;

    #[test]
    fn targets_active_and_pending_cr3s_but_not_unrelated_online_cpus() {
        // CPU 3 runs a different user VSpace. CPU 2 has announced the edited
        // CR3 but has not committed its assembly switch yet.
        assert_eq!(cr3_shootdown_targets(0b1111, 0b0010, 0b0100, 0), 0b0111);
    }

    #[test]
    fn child_vspace_still_invalidates_locally_before_first_remote_execution() {
        assert_eq!(cr3_shootdown_targets(0b1111, 0, 0, 0), 0b0001);
    }
}
