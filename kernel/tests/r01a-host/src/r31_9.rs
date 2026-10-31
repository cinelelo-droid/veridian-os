//! Phase 31.9 (p31/9-sweep): the K-record + carries + doc-tails sweep —
//! the 30.6 analog, doc-only plus structural pins.  `r31-k/NOTES.md`
//! final form (r30-k legs carried verbatim, the Phase-31 guest legs
//! run-ready, every leg self-labeled K-pending/not-evidence), the
//! PLAN-PHASE31 carries sweep (every open finding dispositioned), the
//! `docs/ring0` status tails, and the 30-rev hygiene absorbs
//! (N1/N3/N4/N5/N7 — N9 architect-owned, N10 recorded).  Read files,
//! assert structure — no behaviour execution (the r30_6 pattern).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    /// The K record names every parked leg — the r30-k carries plus the
    /// Phase-31 ids — and every leg keeps the K-pending label.
    #[test]
    fn r31_k_notes_names_every_parked_leg_and_labels_each_pending() {
        let notes = read_anchor("kernel/logs/r31-k/NOTES.md");
        for needle in [
            "this file is evidence",
            "K-pending",
            // the DQ-29-1 bound + KVM runner shape carried verbatim
            "MissingCapability(\"nrips\")",
            "-accel kvm",
            "+nrip-save",
            "run-qemu-linux-kvm.sh",
            "run-r30-6-tcg.sh",
            // the A-29-1 full traversal + F-29-06 gate
            "Cpuid→Io→Msr→Msr→Npf→Halt",
            "guest exit matrix observed",
            "guest exits all-UNKNOWN",
            // the F-22-9 discharge row stays current
            "**yes — landed at 30.6**",
            // the Phase-31 additions 31.9 pins
            "console=hvc0",
            "[VMM][hvc0]",
            "0xCF8",
            "0xCFC",
            "MAX_IO_INTERCEPTS=64",
            "notify",
            "histogram",
            "VB_VSOCK_HOST_CID",
            "kernel/logs/r31-k/r31-k-console.log",
        ] {
            assert!(notes.contains(needle), "r31-k/NOTES.md missing `{needle}`");
        }

        // Every leg id exists AND its own section carries the pending
        // label — a leg without it would read as live evidence.
        for leg in [
            "### K-1", "### K-2", "### K-3", "### K-4", "### K-5", "### 31-K1",
            "### 31-K2", "### 31-K3", "### 31-K4", "### 31-K5", "### 31-K6",
        ] {
            let at = notes
                .find(leg)
                .unwrap_or_else(|| panic!("r31-k/NOTES.md missing leg `{leg}`"));
            let section = notes[at..]
                .split("\n### ")
                .next()
                .unwrap_or_else(|| panic!("leg `{leg}` section truncated"));
            assert!(
                section.contains("K-pending"),
                "leg `{leg}` lost the K-pending label"
            );
        }
    }

    /// The r30-k record stays intact upstream of the carry — verbatim
    /// means the source is still there to diff against.
    #[test]
    fn r30_k_record_stays_intact_for_the_carry_diff() {
        let notes = read_anchor("kernel/logs/r30-k/NOTES.md");
        for needle in ["### K-1", "### K-5", "K-pending"] {
            assert!(
                notes.contains(needle),
                "r30-k/NOTES.md lost `{needle}` — the carry must diff verbatim"
            );
        }
    }

    /// The carries sweep: every finding row in the carries table has a
    /// current, non-empty disposition — no open finding without one.
    #[test]
    fn carries_sweep_leaves_no_finding_without_a_disposition() {
        let plan = read_anchor("PLAN-PHASE31.md");
        let carries = plan
            .split("## Carries")
            .nth(1)
            .expect("PLAN-PHASE31.md missing the carries section")
            .split("## Design questions")
            .next()
            .expect("carries section unterminated");
        let mut rows = 0usize;
        for line in carries.lines() {
            if !line.starts_with("| ") || line.starts_with("| Deferral") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-") || line.starts_with("| G") {
                continue;
            }
            if line.starts_with("|---") {
                continue;
            }
            rows += 1;
            let cells: Vec<&str> = line.split('|').collect();
            // leading/trailing empties + finding + origin + disposition
            assert!(
                cells.len() >= 5,
                "carries row has no disposition cell: {line}"
            );
            let disposition = cells[3].trim();
            assert!(
                disposition.starts_with("**") && disposition.len() > 4,
                "carries row lacks a marked disposition: {line}"
            );
        }
        assert!(rows >= 20, "carries table unexpectedly thin: {rows} rows");
    }

    /// The named dispositions the 31.9 sweep must land, verbatim.
    #[test]
    fn carries_sweep_records_the_31_9_dispositions() {
        let plan = read_anchor("PLAN-PHASE31.md");
        for needle in [
            "**Done at 31.9** — carried verbatim into `kernel/logs/r31-k/NOTES.md`",
            "**Discharged at 31.7** — `reconcile_used()`",
            "**Discharged at 31.6/31.7** — A-31-BLK ratified + landed",
            "**Left open — recorded residual** (confirmed at 31.9)",
            "**Discharged at 31.7** — `D3_OP_CLOSE=0x39`",
            "**Discharged at 31.7** — `image_byte` period widened 256→64 KiB",
            "**Discharged at 31.8** — candidate-table sizing",
            "**Discharged at 31.8** — `map_range` coalescing",
            "**Absorbed at 31.9 — landed**",
            "architect-owned (AD-3 amendment queue)",
            "the honesty row is recorded at 31.9",
            "carried verbatim to 31-rev's attention list",
            "features_ok_accepted",
            "driver_features_beyond",
            "Inject{0,0}",
            "| 31.9 |",
        ] {
            assert!(
                plan.contains(needle),
                "PLAN-PHASE31.md carries/ledger missing `{needle}`"
            );
        }
    }

    /// The status tails: Phase-30 closure row + Phase-31 direction on
    /// the roadmap, and the Phase-31 paragraph on HYPERVISOR_STATE —
    /// appends only, normative text untouched.
    #[test]
    fn status_tails_record_phase_30_closure_and_phase_31_direction() {
        let roadmap = read_anchor("docs/ring0/RING0_ROADMAP.md");
        for needle in [
            "Phase-30 close-out and Phase-31 direction",
            "Phase 30 — the pre-K contract+mechanism phase: CLOSED",
            "Phase 31 — the paravirtual-transport phase",
            "kernel/logs/r31-k/NOTES.md",
            "vmm_smoke/src/virtio/",
            "vmm_smoke/src/vb1/",
        ] {
            assert!(
                roadmap.contains(needle),
                "RING0_ROADMAP.md missing `{needle}`"
            );
        }

        let state = read_anchor("docs/ring0/HYPERVISOR_STATE.md");
        for needle in [
            "Phase-31 status note",
            "paravirtual-transport",
            "vmm_smoke/src/virtio/",
            "vmm_smoke/src/vb1/",
            // the SVM runtime rows stay host-gated verbatim
            "host-gated (K)",
            "kernel/logs/r31-k/NOTES.md",
            "VMX rows unchanged",
        ] {
            assert!(
                state.contains(needle),
                "HYPERVISOR_STATE.md missing `{needle}`"
            );
        }
    }

    /// The 30-rev hygiene absorbs landed — and the stale text is gone.
    #[test]
    fn hygiene_absorbs_landed_and_stale_text_gone() {
        // N1 — the `SvmExitFrame` 15-GPR miscount (four remaining sites).
        for path in [
            "kernel/src/syscall/abi.rs",
            "shared/src/syscall_abi.rs",
            "kernel/src/vm.rs",
        ] {
            let src = read_anchor(path);
            for stale in ["the other 14", "14 `SvmExitFrame` GPRs", "the 14 GPRs"] {
                assert!(
                    !src.contains(stale),
                    "{path} still carries the N1 miscount `{stale}`"
                );
            }
        }

        // N3 — the shared contract header names the ratified doc.
        let contract = read_anchor("shared/src/vbridge_contract.rs");
        assert!(
            contract.contains("RATIFIED — merge `e1887bf`"),
            "vbridge_contract.rs header still says PROPOSED"
        );
        assert!(!contract.contains("(PROPOSED — architect ratifies)"));

        // N4 — the suite banner matches the v3 table, pinned both sides.
        let table = read_anchor("conformance/blk/src/table.rs");
        assert!(table.contains("\"BLK-CONF v3\""));
        for path in [
            "conformance/blk/expected/loopback-host.txt",
            "conformance/blk/expected/native-tcg.txt",
        ] {
            let expected = read_anchor(path);
            assert!(
                expected.contains("BLK-CONF v3"),
                "{path} banner not re-pinned to v3"
            );
            assert!(!expected.contains("BLK-CONF v1"));
        }

        // N5 — the vcpu_regs doc no longer contradicts the kernel's
        // `Ok(0)` write return.
        let syscalls = read_anchor("libveridian/src/syscalls.rs");
        assert!(syscalls.contains("(0 for writes)"));
        assert!(!syscalls.contains("unchanged `reg_id` input for writes"));

        // N7 — the version gate matches the fixed-2.15-offset accessors.
        let bzimage = read_anchor("vmm_smoke/src/boot/bzimage.rs");
        assert!(bzimage.contains("pub const PROTOCOL_MIN: u16 = 0x020F;"));
    }
}
