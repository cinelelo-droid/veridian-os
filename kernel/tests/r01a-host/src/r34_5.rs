//! Phase 34.5 (p34/5-sweep): the r34-k record + carries + doc-tails
//! sweep — the 33.5 analog, doc-only plus structural pins.
//! `r34-k/NOTES.md` final form verified (every prior parked leg carried
//! verbatim with 34.5 deltas, the attach-under-K prerequisite re-pointed
//! into the landed mechanism, the new K-gated leg 34-K1 recording the
//! roadmap's N1/net-provider milestone, and the release-semantics edge
//! cases dispositioned), the PLAN-PHASE34 carries sweep (all 14 prior
//! rows re-dispositioned + the release edge-cases row), the `docs/ring0`
//! status tails (Phase-33 closure + Phase-34 direction; HYPERVISOR_STATE
//! + IOMMU_STATE status notes only), and the release-seat shape in
//! `iommu/mod.rs` + `cap/space.rs`. Read files, assert structure — no
//! behaviour execution (the r33_5 pattern).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    /// The K record is complete at 34.5 — every parked leg id present
    /// with its own section carrying the K-pending label, the runner
    /// delta, the re-pointed attach prerequisite, 34-K1, and the
    /// conventions landed.
    #[test]
    fn r34_k_final_form_complete_and_conventions_landed() {
        let notes = read_anchor("kernel/logs/r34-k/NOTES.md");
        for leg in [
            "### K-1", "### K-2", "### K-3", "### K-4", "### K-5", "### 31-K1",
            "### 31-K2", "### 31-K3", "### 31-K4", "### 31-K5", "### 31-K6",
            "### 32-K1", "### 32-K2", "### 32-K3", "### 32-K4", "### 32-K5",
            "### 33-K1", "### 33-K2", "### 33-K3", "### 34-K1",
        ] {
            let at = notes
                .find(leg)
                .unwrap_or_else(|| panic!("r34-k/NOTES.md missing leg `{leg}`"));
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
            // the phase's own leg — the roadmap Phase-34 milestone verbatim
            "the roadmap's N1/net-provider milestone",
            "n1_contract",
            "vbridge",
            "NET-CONF",
            "netecho",
            // runner delta — the r33 runner copied with the phase's marker set
            "run-r34-pt-tcg.sh",
            "virtio-blk-pci",
            "ptvblk",
            "0x1800",
            "intel-iommu,intremap",
            "-accel kvm",
            // the discharged frontier, kept verbatim
            "re-point 00:03.0 2\u{2192}3 refused (not quiesced)",
            "VT-d unit failed its enable guards",
            "kernel DMA domain 2",
            // the re-pointed prerequisite + the landed mechanism
            "RESOLVED at Phase 34",
            "[P34-RELEASE] bdf=0000:00:03.0 old_did=2 new_did=0",
            "pt vblk attach=Ok",
            "pt vblk detach=Ok",
            "CAP_SPACE.lock",
            "release_held_binding",
            // the edge cases named at 34.5
            "claim-revoke",
            "kernel-held artifact",
            // n-32-1 as a recorded K-leg convention
            "n-32-1",
            "masked",
            "irr",
            // the two open items carried
            "IOAPIC access-shape",
            "R-LDD-5",
            // the carries tail re-stamped for this phase
            "Carries re-affirmed at 34.5",
        ] {
            assert!(notes.contains(needle), "r34-k/NOTES.md missing `{needle}`");
        }
    }

    /// The carries sweep: every finding row carries a current,
    /// non-empty marked disposition — no open finding without one.
    #[test]
    fn carries_sweep_leaves_no_row_without_a_marked_disposition() {
        let plan = read_anchor("PLAN-PHASE34.md");
        let carries = plan
            .split("## Carries")
            .nth(1)
            .expect("PLAN-PHASE34.md missing the carries section")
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
        // the 14 plan rows + the release-semantics edge-cases row added
        // at 34.5
        assert_eq!(rows, 15, "carries table row count drifted: {rows}");
    }

    /// The named 34.5 dispositions landed: every prior row re-marked,
    /// the milestone row confirmed landed, and the release-semantics
    /// edge cases dispositioned (claim-revoke mid-window unreachable;
    /// domain 2 unnameable post-handoff).
    #[test]
    fn carries_sweep_records_the_34_5_dispositions() {
        let plan = read_anchor("PLAN-PHASE34.md");
        for needle in [
            "confirmed at 34.5",
            "Recorded run-ready at 34.5",
            "Executed at 34.4",
            "**Dispositioned at 34.5**",
            "pt vblk attach=Ok",
            "kernel/logs/r34-k/NOTES.md",
            "34-K1",
            "CAP_SPACE.lock",
            "kernel-held artifact",
            "**Left open** — stays `false`",
            "**Parked** — trigger unmet (still no K box)",
            "**Phase 36/39**",
            "**Recorded** — SOUND 0C/0M/2m/4n",
        ] {
            assert!(
                plan.contains(needle),
                "PLAN-PHASE34.md carries missing `{needle}`"
            );
        }
    }

    /// The doc tails: the roadmap's Phase-33 closure row + Phase-34
    /// direction paragraph, HYPERVISOR_STATE's Phase-34 pt paragraph,
    /// and IOMMU_STATE's Phase-34 status note — appends only, normative
    /// text untouched (the earlier tails still present).
    #[test]
    fn status_tails_record_phase_33_closure_and_phase_34_direction() {
        let roadmap = read_anchor("docs/ring0/RING0_ROADMAP.md");
        for needle in [
            "Phase-33 close-out and Phase-34 direction",
            "Phase 33 — the driver-grade surface phase: CLOSED",
            "Phase 34 — the boot-attachment handoff phase",
            "release_held_binding",
            "pt vblk attach=Ok",
            "34-K1",
            "kernel/logs/r34-k/NOTES.md",
            // the prior tails survive — appends only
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
            "Phase-34 status note",
            "boot-attachment handoff",
            "release_held_binding",
            "UnsafeToEnable",
            "ptvblk",
            "p34_release_count=0",
            // evidence classes honest: H landed, K pending verbatim
            "host-gated (K)",
            "34-K1",
            "kernel/logs/r34-k/NOTES.md",
            "VMX rows unchanged",
            // the prior tails survive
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
            "Atualiza\u{e7}\u{e3}o da Phase 34",
            "release_held_binding",
            "intremap=1",
            "attach=Ok",
            "p34_release_count=0",
            "kernel/logs/r34-k",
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

    /// The release seat is preserved in source: the door-side survey
    /// (`assignment_domain` naming a capless live DID) calls the
    /// retirement arm inside `dma_domain_attach_device`, and the
    /// manager journals `[P34-RELEASE]` — the mechanism the
    /// re-pointed prerequisite names. Phase 35.2 generalized the seat's
    /// call to `drain_held_binding`; the idle arm still delegates to
    /// `release_held_binding`, so the journal lands verbatim.
    #[test]
    fn release_seat_shape_preserved_in_source() {
        let iommu = read_anchor("kernel/src/iommu/mod.rs");
        for needle in [
            "pub fn assignment_domain(&self, bdf: Bdf) -> Option<DmaDomainId>",
            "pub fn release_held_binding(",
            "[P34-RELEASE] bdf={} old_did={} new_did={}",
        ] {
            assert!(iommu.contains(needle), "iommu/mod.rs missing `{needle}`");
        }
        let space = read_anchor("kernel/src/cap/space.rs");
        for needle in [
            "crate::iommu::assignment_domain(bdf)",
            "crate::iommu::drain_held_binding(bdf, live_did, self)",
        ] {
            assert!(space.contains(needle), "cap/space.rs missing `{needle}`");
        }
    }

    /// The ledger row landed at the plan-table END — after 34.4,
    /// before Sign-off — and names the sweep's surfaces.
    #[test]
    fn plan_ledger_row_34_5_landed_at_end() {
        let plan = read_anchor("PLAN-PHASE34.md");
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("PLAN-PHASE34.md missing the ledger section");
        let i4 = ledger.find("| 34.4 |").expect("missing the 34.4 row");
        let i5 = ledger.find("| 34.5 |").expect("missing the 34.5 row");
        assert!(i5 > i4, "34.5 must land after 34.4 — append at END");
        let sign = ledger
            .find("## Sign-off")
            .expect("ledger missing Sign-off tail");
        assert!(i5 < sign, "34.5 row must precede Sign-off");
        for needle in [
            "kernel/logs/r34-k/NOTES.md",
            "r34_5",
            "doc + H",
            "`phase34 34.5:`",
        ] {
            assert!(ledger.contains(needle), "34.5 ledger row missing `{needle}`");
        }
    }
}
