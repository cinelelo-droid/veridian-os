//! Phase 35.5 (p35/5-sweep): the r35-k record + carries + doc-tails
//! sweep — the 34.5 analog, doc-only plus structural pins.
//! `r35-k/NOTES.md` final form verified (every prior parked leg carried
//! verbatim with 35.5 deltas, the live-binding drain prerequisite
//! re-pointed into the landed mechanism, the new K-gated leg 35-K1
//! recording the roadmap's Phase-35 lifecycle text, and the
//! drain-semantics edge cases dispositioned), the PLAN-PHASE35 carries
//! sweep (all 15 prior rows re-dispositioned + the drain edge-cases
//! row), the `docs/ring0` status tails (Phase-34 closure + Phase-35
//! direction; HYPERVISOR_STATE + IOMMU_STATE status notes only), and
//! the drain/quiesce seat shape in `iommu/mod.rs` + `cap/space.rs` +
//! `virtio/handoff.rs`. Read files, assert structure — no behaviour
//! execution (the r34_5 pattern).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    /// The K record is complete at 35.5 — every parked leg id present
    /// with its own section carrying the K-pending label, the runner
    /// delta, the re-pointed drain prerequisite, 34-K1 + 35-K1, and the
    /// conventions landed.
    #[test]
    fn r35_k_final_form_complete_and_conventions_landed() {
        let notes = read_anchor("kernel/logs/r35-k/NOTES.md");
        for leg in [
            "### K-1", "### K-2", "### K-3", "### K-4", "### K-5", "### 31-K1",
            "### 31-K2", "### 31-K3", "### 31-K4", "### 31-K5", "### 31-K6",
            "### 32-K1", "### 32-K2", "### 32-K3", "### 32-K4", "### 32-K5",
            "### 33-K1", "### 33-K2", "### 33-K3", "### 34-K1", "### 35-K1",
        ] {
            let at = notes
                .find(leg)
                .unwrap_or_else(|| panic!("r35-k/NOTES.md missing leg `{leg}`"));
            let section = notes[at..]
                .split("\n### ")
                .next()
                .unwrap_or_else(|| panic!("leg `{leg}` section truncated"));
            assert!(
                section.contains("K-pending"),
                "leg `{leg}` lost the K-pending label"
            );
        }
        for needle in [
            "this file is evidence",
            // the phase's own legs — the roadmap Phase-35 text verbatim
            "the roadmap's Phase-35 text verbatim",
            "fault matrix",
            "service withdrawal",
            "re-provision",
            "teardown storms",
            "R-LDD-8",
            // runner delta — the r34 runner copied with the phase's marker set
            "run-r35-pt-tcg.sh",
            "r35-k-stage",
            "virtio-blk-pci",
            "ptvblk",
            "0x1800",
            "intel-iommu,intremap",
            "-accel kvm",
            // the discharged Phase-34 frontier, kept verbatim
            "re-point 00:03.0 2\u{2192}3 refused (not quiesced)",
            "VT-d unit failed its enable guards",
            // the re-pointed drain prerequisite + the landed mechanism
            "RESOLVED at Phase 35",
            "[P35-DRAIN] bdf=0000:00:03.0 old_did=1 new_did=0",
            "pt vblk attach=Ok",
            "pt vblk quiesce=Ok",
            "pt vblk detach=Ok",
            "kernel/logs/r35-3/",
            "drain_held_binding",
            "disarm_queue_for_bdf",
            "claim_drain_entry",
            "CAP_SPACE.lock",
            // the drain edge cases named at 35.5
            "denied-but-intact",
            "mark_queue_armed",
            "second claimant",
            // n-32-1 as a recorded K-leg convention
            "n-32-1",
            "masked",
            "irr",
            // the two open items carried
            "IOAPIC access-shape",
            "R-LDD-5",
            // the carries tail re-stamped for this phase
            "Carries re-affirmed at 35.5",
        ] {
            assert!(notes.contains(needle), "r35-k/NOTES.md missing `{needle}`");
        }
    }

    /// The carries sweep: every finding row carries a current,
    /// non-empty marked disposition — no open finding without one.
    #[test]
    fn carries_sweep_leaves_no_row_without_a_marked_disposition() {
        let plan = read_anchor("PLAN-PHASE35.md");
        let carries = plan
            .split("## Carries")
            .nth(1)
            .expect("PLAN-PHASE35.md missing the carries section")
            .split("## Design questions")
            .next()
            .expect("carries section unterminated");
        let mut rows = 0usize;
        for line in carries.lines() {
            if !line.starts_with("| ") || line.starts_with("| G")
                || line.starts_with("| Deferral") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-") || line.starts_with("| G")
                || line.starts_with("|---")
            {
                continue;
            }
            rows += 1;
            let cells: Vec<&str> = line.split('|').collect();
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
        // the 15 plan rows + the drain-semantics edge-cases row added
        // at 35.5
        assert_eq!(rows, 16, "carries table row count drifted: {rows}");
    }

    /// The named 35.5 dispositions landed: every prior row re-marked,
    /// the milestone row confirmed landed, and the drain-semantics
    /// edge cases dispositioned (disarm-vs-fault unreachable for
    /// door-side verbs; refused-drain re-arm can't restore DMA; a
    /// second claimant serializes at the same hold).
    #[test]
    fn carries_sweep_records_the_35_5_dispositions() {
        let plan = read_anchor("PLAN-PHASE35.md");
        for needle in [
            "confirmed at 35.5",
            "Recorded run-ready at 35.5",
            "Executed — DQ-35-2(a)",
            "Executed — DQ-35-5(a)",
            "Executed — DQ-35-7(a)",
            "**Dispositioned at 35.5**",
            "[P35-DRAIN] bdf=0000:00:03.0 old_did=1 new_did=0",
            "kernel/logs/r35-k/NOTES.md",
            "35-K1",
            "CAP_SPACE.lock",
            "denied-but-intact",
            "mark_queue_armed",
            "A-35-x stayed conditional and unconsumed",
            "**Parked** — trigger unmet (still no K box)",
            "**Phase 36** — unchanged",
        ] {
            assert!(
                plan.contains(needle),
                "PLAN-PHASE35.md carries missing `{needle}`"
            );
        }
    }

    /// The doc tails: the roadmap's Phase-34 closure row + Phase-35
    /// direction paragraph, HYPERVISOR_STATE's Phase-35 note, and
    /// IOMMU_STATE's Phase-35 status note — appends only, normative
    /// text untouched (the earlier tails still present).
    #[test]
    fn status_tails_record_phase_34_closure_and_phase_35_direction() {
        let roadmap = read_anchor("docs/ring0/RING0_ROADMAP.md");
        for needle in [
            "Phase-34 close-out and Phase-35 direction",
            "Phase 34 — the boot-attachment handoff phase: CLOSED",
            "Phase 35 — the live-binding lifecycle phase",
            "drain_held_binding",
            "pt vblk quiesce=Ok",
            "35-K1",
            "kernel/logs/r35-k/NOTES.md",
            // the prior tails survive — appends only
            "Phase-33 close-out and Phase-34 direction",
            "Phase-32 close-out and Phase-33 direction",
            "Phase-31 close-out and Phase-32 direction",
        ] {
            assert!(
                roadmap.contains(needle),
                "RING0_ROADMAP.md missing `{needle}`"
            );
        }

        let state = read_anchor("docs/ring0/HYPERVISOR_STATE.md");
        for needle in [
            "Phase-35 status note",
            "live-binding lifecycle",
            "drain_held_binding",
            "UnsafeToEnable",
            "ptvblk",
            "p35_drain_count=0",
            // evidence classes honest: H landed, K pending verbatim
            "host-gated (K)",
            "35-K1",
            "kernel/logs/r35-k/NOTES.md",
            "VMX rows unchanged",
            // the prior tails survive
            "Phase-34 status note",
            "Phase-33 status note",
            "Phase-32 status note",
            "Phase-31 status note",
        ] {
            assert!(
                state.contains(needle),
                "HYPERVISOR_STATE.md missing `{needle}`"
            );
        }

        let iommu = read_anchor("docs/ring0/IOMMU_STATE.md");
        for needle in [
            "Atualiza\u{e7}\u{e3}o da Phase 35",
            "drain_held_binding",
            "intremap=1",
            "attach=Ok",
            "p35_drain_count=0",
            "kernel/logs/r35-k",
            // the prior normative tails survive verbatim
            "RATIFIED-AMENDED",
            "hardware-gated",
        ] {
            assert!(
                iommu.contains(needle),
                "IOMMU_STATE.md missing `{needle}`"
            );
        }
    }

    /// The drain/quiesce seats are preserved in source: the manager's
    /// live arm + quiesce primitive and their journals, the claim-side
    /// hardware leg + verdict field + drain entry points, the handoff's
    /// disarm arm (the second `queue_armed` writer), and the door-side
    /// seat calling `drain_held_binding` inside the attach door.
    #[test]
    fn drain_and_quiesce_seats_preserved_in_source() {
        let iommu = read_anchor("kernel/src/iommu/mod.rs");
        for needle in [
            "pub(crate) fn drain_held_binding(",
            "pub fn quiesce_domain_devices(&self, domain: DmaDomainId)",
            "[P35-DRAIN] bdf={} old_did={} new_did={} disarmed={} revoked={} probe={}",
            "[P35-QUIESCE] did={} cleared={}",
            "[P35-PROBE] bdf={} did={} observed={} records={}",
        ] {
            assert!(iommu.contains(needle), "iommu/mod.rs missing `{needle}`");
        }
        let space = read_anchor("kernel/src/cap/space.rs");
        for needle in [
            "fn quiesce_attached_hardware_leg(",
            "hardware_quiesce",
            "fn claim_drain_entry(&mut self, handle: ObjectHandle) -> ClaimOutcome",
            "crate::iommu::drain_held_binding(bdf, live_did, self)",
        ] {
            assert!(space.contains(needle), "cap/space.rs missing `{needle}`");
        }
        let handoff = read_anchor("kernel/src/virtio/handoff.rs");
        for needle in [
            "pub fn armed_notify_for_bdf(bdf: Bdf)",
            "pub fn disarm_queue_for_bdf(bdf: Bdf) -> bool",
            "pub fn mark_queue_armed(handle: u64, notify_offset: u64)",
            "pub fn set_iommu_domain_for_bdf(bdf: Bdf, domain: IommuDomainId) -> bool",
        ] {
            assert!(
                handoff.contains(needle),
                "virtio/handoff.rs missing `{needle}`"
            );
        }
    }

    /// The ledger row landed at the plan-table END — after 35.4,
    /// before Sign-off — and names the sweep's surfaces.
    #[test]
    fn plan_ledger_row_35_5_landed_at_end() {
        let plan = read_anchor("PLAN-PHASE35.md");
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("PLAN-PHASE35.md missing the ledger section");
        let i4 = ledger.find("| 35.4 |").expect("missing the 35.4 row");
        let i5 = ledger.find("| 35.5 |").expect("missing the 35.5 row");
        assert!(i5 > i4, "35.5 must land after 35.4 — append at END");
        let sign = ledger
            .find("## Sign-off")
            .expect("ledger missing Sign-off tail");
        assert!(i5 < sign, "35.5 row must precede Sign-off");
        for needle in [
            "kernel/logs/r35-k/NOTES.md",
            "r35_5",
            "doc + H",
            "`phase35 35.5:`",
        ] {
            assert!(ledger.contains(needle), "35.5 ledger row missing `{needle}`");
        }
    }
}
