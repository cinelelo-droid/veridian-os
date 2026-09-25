//! Phase 33.5 (p33/5-sweep): the r33-k record + carries + doc-tails
//! sweep — the 32.7 analog, doc-only plus structural pins.
//! `r33-k/NOTES.md` final form verified (every prior parked leg carried
//! verbatim with 33.5 deltas, the promoted 32-K set as this phase's
//! exit criteria, the new driver-grade legs 33-K1..33-K3, the runner
//! delta, the attach-under-K prerequisite at the honest frontier, and
//! the n-32-1 K-leg convention), the PLAN-PHASE33 carries sweep (all 14
//! rows re-dispositioned + the new Phase-34 boot-attachment carry), the
//! `docs/ring0` status tails (Phase-32 closure + Phase-33 direction;
//! the pt paragraph with SVM rows "host-gated (K)" verbatim), the AD-3
//! R-LDD-6 bookkeeping tail, the r32-7 histogram amendment (n-32-2 flag
//! convention + the 8th `Excised` class), and the claim-aware issuance
//! admit shape in `broker.rs`. Read files, assert structure — no
//! behaviour execution (the r32_7 pattern).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    /// The K record is complete at 33.5 — every parked leg id present
    /// with its own section carrying the K-pending label, the runner
    /// delta, the attach prerequisite, and the conventions landed.
    #[test]
    fn r33_k_final_form_complete_and_conventions_landed() {
        let notes = read_anchor("kernel/logs/r33-k/NOTES.md");
        for leg in [
            "### K-1", "### K-2", "### K-3", "### K-4", "### K-5", "### 31-K1",
            "### 31-K2", "### 31-K3", "### 31-K4", "### 31-K5", "### 31-K6",
            "### 32-K1", "### 32-K2", "### 32-K3", "### 32-K4", "### 32-K5",
            "### 33-K1", "### 33-K2", "### 33-K3",
        ] {
            let at = notes
                .find(leg)
                .unwrap_or_else(|| panic!("r33-k/NOTES.md missing leg `{leg}`"));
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
            // the promoted exit-criteria set + the phase's own legs
            "exit-criteria set",
            "e1000e",
            "blk-provider",
            // runner delta — the ptvblk variant rides the K block
            "run-r33-pt-tcg.sh",
            "virtio-blk-pci",
            "ptvblk",
            "0x1800",
            "intel-iommu,intremap",
            "-accel kvm",
            // the honest frontier — the attach-under-K prerequisite
            "re-point 00:03.0 2\u{2192}3 refused (not quiesced)",
            "VT-d unit failed its enable guards",
            "kernel DMA domain 2",
            "Phase-34 scope",
            // n-32-1 as a recorded K-leg convention
            "n-32-1",
            "masked",
            "irr",
            // the two open items carried
            "IOAPIC access-shape",
            "R-LDD-5",
        ] {
            assert!(notes.contains(needle), "r33-k/NOTES.md missing `{needle}`");
        }
    }

    /// The carries sweep: every finding row carries a current,
    /// non-empty marked disposition — no open finding without one.
    #[test]
    fn carries_sweep_leaves_no_row_without_a_marked_disposition() {
        let plan = read_anchor("PLAN-PHASE33.md");
        let carries = plan
            .split("## Carries")
            .nth(1)
            .expect("PLAN-PHASE33.md missing the carries section")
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
        // the 14 plan rows + the Phase-34 boot-attachment carry added
        // at 33.5
        assert_eq!(rows, 15, "carries table row count drifted: {rows}");
    }

    /// The named 33.5 dispositions landed: every prior row re-marked,
    /// and the new boot-attachment re-point refusal carried to Phase 34
    /// with the r33-k prerequisite named.
    #[test]
    fn carries_sweep_records_the_33_5_dispositions() {
        let plan = read_anchor("PLAN-PHASE33.md");
        for needle in [
            "confirmed at 33.5",
            "**Closed at 33.2**",
            "**Dispositioned at 33.5**",
            "**Carry named — Phase 34.**",
            "re-point 00:03.0 2\u{2192}3 refused (not quiesced)",
            "kernel DMA domain 2",
            "kernel/logs/r33-k/NOTES.md",
            "kernel/logs/r32-7/config-write-histogram.md",
            "**Left open** — stays `false`",
            "**Parked** — trigger unmet (still no K box)",
            "**Phase 36/39**",
            "**Recorded** — SOUND 0C/0M/2m/4n",
        ] {
            assert!(
                plan.contains(needle),
                "PLAN-PHASE33.md carries missing `{needle}`"
            );
        }
    }

    /// The doc tails: the roadmap's Phase-32 closure row + Phase-33
    /// direction paragraph, and HYPERVISOR_STATE's Phase-33 pt
    /// paragraph — appends only, normative text untouched (the earlier
    /// tails still present).
    #[test]
    fn status_tails_record_phase_32_closure_and_phase_33_direction() {
        let roadmap = read_anchor("docs/ring0/RING0_ROADMAP.md");
        for needle in [
            "Phase-32 close-out and Phase-33 direction",
            "Phase 32 — the passthrough-mechanism phase: CLOSED",
            "Phase 33 — the driver-grade surface phase",
            "capchain",
            "DropClass::Excised",
            "claim\u{2192}broker-issuance bridge",
            "re-point 00:03.0 2\u{2192}3 refused",
            "kernel/logs/r33-k/NOTES.md",
            // the prior tails survive — appends only
            "Phase-31 close-out and Phase-32 direction",
            "Phase-30 close-out and Phase-31 direction",
        ] {
            assert!(
                roadmap.contains(needle),
                "RING0_ROADMAP.md missing `{needle}`"
            );
        }

        let state = read_anchor("docs/ring0/HYPERVISOR_STATE.md");
        for needle in [
            "Phase-33 status note",
            "driver-grade",
            "cap-chain walk",
            "ChainVerdict",
            "ptvblk",
            "claim\u{2192}broker-issuance",
            // evidence classes honest: H landed, K pending verbatim
            "host-gated (K)",
            "33-K1..K3",
            "kernel/logs/r33-k/NOTES.md",
            "VMX rows unchanged",
            // the prior tails survive
            "Phase-32 status note",
            "Phase-31 status note",
            "Phase-30 status note",
        ] {
            assert!(
                state.contains(needle),
                "HYPERVISOR_STATE.md missing `{needle}`"
            );
        }
    }

    /// AD-3's R-LDD-6 bookkeeping tail landed — the claim→issuance
    /// bridge's driver-grade step + the Phase-34 carry — normative
    /// text untouched (the application-residency sentence and the
    /// Phase-32 R-LDD-5 tail survive verbatim).
    #[test]
    fn ad3_rldd6_status_tail_appended_normative_untouched() {
        let ad3 = read_anchor("kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md");
        for needle in [
            // normative text preserved verbatim
            "Applications live in the LDD",
            // the appended Phase-33 bookkeeping
            "Status (bookkeeping — Phase-33 33.5 sweep",
            "claim\u{2192}broker bridge",
            "kernel DMA domain 2",
            "Phase-34 carry",
            "33-K2",
            "kernel/logs/r33-k/NOTES.md",
            // the prior R-LDD-5 tail survives
            "vmm-enforced since Phase 32",
        ] {
            assert!(ad3.contains(needle), "ARCH-DECISION-3 missing `{needle}`");
        }
    }

    /// The histogram amendment landed as an append: the 32.7 snapshot
    /// (DROP_CLASSES = 7) preserved verbatim, the n-32-2 flag
    /// convention recorded, and the 8th `Excised` class named.
    #[test]
    fn histogram_amendment_records_flag_convention_and_eighth_class() {
        let artifact = read_anchor("kernel/logs/r32-7/config-write-histogram.md");
        for needle in [
            // the 32.7 snapshot preserved (r32_7's pin surface intact)
            "DROP_CLASSES = 7",
            "DoorRefused",
            // the appended amendment
            "n-32-2",
            "straddling",
            "flag-not-miss",
            "Excised",
            "DROP_CLASSES = 8",
            "hidden=2",
        ] {
            assert!(
                artifact.contains(needle),
                "config-write-histogram.md missing `{needle}`"
            );
        }
    }

    /// The claim-aware issuance admit shape is preserved in source:
    /// `Unprovisioned`/`Revoked` admit iff a live claim binds the
    /// device to the presenting domain's claim at the same owner root
    /// and recorded generation; `Failed` stays terminal; the
    /// `Provisioned`/`Bound`/`Active` arm and the §6.6 single-issuance
    /// + F-10 presented-token gates are byte-stable downstream of the
    /// admit block (the 33.4b bridge).
    #[test]
    fn claim_aware_issuance_admit_shape_preserved() {
        let broker = read_anchor("kernel/src/platform/broker/broker.rs");
        for needle in [
            "let admitted = match state",
            "DeviceLifecycle::Provisioned",
            "DeviceLifecycle::Bound",
            "DeviceLifecycle::Active => true",
            "DeviceLifecycle::Failed => false",
            "DeviceLifecycle::Unprovisioned | DeviceLifecycle::Revoked",
            "owner_of(&id)",
            "domain.claim_binding",
            "bound_device, bound_gen",
            "owner_of(&bound_device)",
            "live_gen == bound_gen && bound_owner == owner",
            "if !admitted",
            "BrokerError::InvalidStateTransition",
            // §6.6 single-issuance + F-10 gates unchanged downstream
            "attachment_issued[index]",
            "BrokerError::ResourceAlreadyDelivered",
            "domain.broker_token()",
            "BrokerError::ResourceGrantMismatch",
        ] {
            assert!(
                broker.contains(needle),
                "broker.rs admit shape missing `{needle}`"
            );
        }
    }

    /// The ledger row landed at the plan-table END (P33-R6) — after
    /// 33.4b, before Sign-off — and names the sweep's surfaces.
    #[test]
    fn plan_ledger_row_33_5_landed_at_end() {
        let plan = read_anchor("PLAN-PHASE33.md");
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("PLAN-PHASE33.md missing the ledger section");
        let i4b = ledger.find("| 33.4b |").expect("missing the 33.4b row");
        let i5 = ledger.find("| 33.5 |").expect("missing the 33.5 row");
        assert!(i5 > i4b, "33.5 must land after 33.4b — append at END");
        let sign = ledger
            .find("## Sign-off")
            .expect("ledger missing Sign-off tail");
        assert!(i5 < sign, "33.5 row must precede Sign-off");
        for needle in [
            "kernel/logs/r33-k/NOTES.md",
            "r33_5",
            "doc + H",
            "`phase33 33.5:`",
        ] {
            assert!(ledger.contains(needle), "33.5 ledger row missing `{needle}`");
        }
    }
}
