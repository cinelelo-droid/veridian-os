//! Phase 36.7 (p36/7-sweep): the r36-k record + carries + doc-tails +
//! amendment-ratification sweep — the 35.5 analog, doc-only plus
//! structural pins. `r36-k/NOTES.md` final form verified (every prior
//! parked leg carried verbatim with 36.7 deltas, the phase's own legs
//! recorded — K-36-1/K-36-2 verbatim, 36-K1 the roadmap's Phase-36
//! guest text, 36-K2 the MSI/MSI-X delivery floor on real silicon,
//! 36-K3 authored IRTEs on real VT-d, 36-K4 authored INTx on a real
//! APIC — plus the n-32-1/n-32-2 convention records and the
//! delivery-floor convention), the PLAN-PHASE36 carries sweep (all 16
//! prior rows re-dispositioned + the swept flag rows), the `docs/ring0`
//! status tails (Phase-35 closure + Phase-36 direction; HYPERVISOR_STATE
//! + IOMMU_STATE status notes only), and the R0_E1 amendment block
//! (A-36-1/A-36-2/A-36-3 + the bounded A-32-4 extension, the `SYS_ERR_MSI_*`
//! band, the delivery floor verbatim). Read files, assert structure —
//! no behaviour execution (the r35_5 pattern).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    /// The K record is complete at 36.7 — every parked leg id present
    /// with its own section carrying the K-pending label, the runner
    /// deltas, the phase's own legs, the verbatim delivery floor, and
    /// the conventions + re-affirmed carries landed.
    #[test]
    fn r36_k_final_form_complete_and_conventions_landed() {
        let notes = read_anchor("kernel/logs/r36-k/NOTES.md");
        for leg in [
            "### K-1", "### K-2", "### K-3", "### K-4", "### K-5", "### 31-K1",
            "### 31-K2", "### 31-K3", "### 31-K4", "### 31-K5", "### 31-K6",
            "### 32-K1", "### 32-K2", "### 32-K3", "### 32-K4", "### 32-K5",
            "### 33-K1", "### 33-K2", "### 33-K3", "### 34-K1", "### 35-K1",
            "### K-36-1", "### K-36-2", "### 36-K1", "### 36-K2", "### 36-K3",
            "### 36-K4",
        ] {
            let at = notes
                .find(leg)
                .unwrap_or_else(|| panic!("r36-k/NOTES.md missing leg `{leg}`"));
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
            // the phase's own legs — the roadmap Phase-36 text verbatim
            "the roadmap's Phase-36",
            "Guest-observed MSI-X delivery",
            "MSI-X storm",
            "INTx authored-trigger behavior under a real guest",
            // the 36.4 delivery floor, verbatim
            "readback=0x80018411",
            "pt msi observed badges=0x0",
            "pt msi inject",
            "IRTE authored bdf=0000:00:03.0 sid=0x18 index=254 vector=0x99",
            "msix mc bdf=0000:00:03.0 off=0x98 enable=1 fmask=0",
            // runner deltas — this phase's three carriers + the K runner
            "run-r36-4-vmmmsi.sh",
            "run-r36-5-tcg.sh",
            "run-r36-1-tcg.sh",
            "r36-k-stage",
            "virtio-blk-pci",
            "ptvblk",
            "intel-iommu,intremap",
            "-accel kvm",
            // the authored-INTx floor, verbatim
            "rte=authored(dest=0,level=1,low=0)",
            "[P36-ISO] overrides=5",
            "authored masked-level pended pend=0x800",
            "authored masked-edge dropped pend=0x0",
            // the carried discharged frontiers, kept verbatim
            "RESOLVED at Phase 34",
            "RESOLVED at Phase 35",
            "[P35-DRAIN] bdf=0000:00:03.0 old_did=1 new_did=0",
            "pt vblk attach=Ok",
            "pt vblk quiesce=Ok",
            "pt vblk detach=Ok",
            // conventions — n-32-1 authored bindings + the n-32-2 record
            // + the delivery-floor convention landed at 36.5/36.7
            "n-32-1",
            "n-32-2",
            "straddling",
            "delivery-floor convention",
            // the kick door's landed mechanism recorded verbatim
            "VCPU_KICK_IPI_VECTOR",
            "VCPU_RUN_EXIT_KICK",
            // the two open items carried
            "IOAPIC access-shape",
            "R-LDD-5",
            // the carries tail re-stamped for this phase
            "Carries re-affirmed at 36.7",
        ] {
            assert!(notes.contains(needle), "r36-k/NOTES.md missing `{needle}`");
        }
    }

    /// The carries sweep: every finding row carries a current,
    /// non-empty marked disposition — no open finding without one.
    #[test]
    fn carries_sweep_leaves_no_row_without_a_marked_disposition() {
        let plan = read_anchor("PLAN-PHASE36.md");
        let carries = plan
            .split("## Carries")
            .nth(1)
            .expect("PLAN-PHASE36.md missing the carries section")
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
        // the 16 plan rows + the nine swept rows added at 36.7
        // + the 36.8 m-36-2 carry row
        assert_eq!(rows, 26, "carries table row count drifted: {rows}");
    }

    /// The named 36.7 dispositions landed: every prior row re-marked,
    /// the guest-legs row executed (36-K1 recorded), the MSI edge cases
    /// dispositioned, the sidecar flags resolved, n-35-1 forwarded to
    /// 37.x, and the TRACK-U carries named.
    #[test]
    fn carries_sweep_records_the_36_7_dispositions() {
        let plan = read_anchor("PLAN-PHASE36.md");
        for needle in [
            "at 36.7",
            "Executed at 36.7",
            "Confirmed at 36.7",
            "Re-dispositioned at 36.7",
            "**Dispositioned at 36.7**",
            "MSI surface edge cases",
            "SYS_ERR_MSI_BAND_EXHAUSTED",
            "SVT=ALL",
            "SID verification",
            "cap@0x0x98",
            "architect-ruling flags",
            "dormant-collision",
            "37.x lane",
            "IPC_TIMEOUT_ARMED",
            "in-init fb+PS/2 shell",
            "kernel/logs/r36-k/NOTES.md",
            "36-K2",
            "**Parked** — trigger unmet (still no K box)",
            "**Phase 37/K**",
        ] {
            assert!(
                plan.contains(needle),
                "PLAN-PHASE36.md carries missing `{needle}`"
            );
        }
    }

    /// The amendment ratification: R0_E1 carries rows 76/77 ALLOCATED,
    /// row 75's bounded MSI-X message-control extension, the
    /// `SYS_ERR_MSI_*` band, the MSI `IRQ_ACK` re-arm note, the updated
    /// reserved sets, and the Phase-36 recorded-amendments block with
    /// the DQ-33-4 excision lift + the delivery floor verbatim.
    #[test]
    fn amendment_ratification_recorded_in_r0_e1() {
        let abi = read_anchor("docs/ring0/R0_E1_RING3_ABI_CONTRACT.md");
        for needle in [
            "| `MAX-16` | `SYS_ERR_MSI_IR_ABSENT`",
            "| `MAX-17` | `SYS_ERR_MSI_BAND_EXHAUSTED`",
            "| `MAX-18` | `SYS_ERR_MSI_KIND_ABSENT`",
            "`u64::MAX-29` and below are **free/reserved**" /* Re-aim (exp-fault): SYS_ERR_FAULT_* armed at MAX-26..28 — free band re-scoped */ /* Re-aim (corr-ipc-fase2): `SYS_ERR_IPC_WOULD_BLOCK` armed at MAX-25 — free band re-scoped */ /* Re-aim (corr-exp-irq): IRQ band armed through MAX-24 — free band re-scoped */, /* Re-aim (ipc-fase1): `SYS_ERR_IPC_NO_RECV_SLOTS` allocated at MAX-20 — free band re-scoped */ /* Re-aim (merge-rev-ipc-fase2): union census at merged tip */
            "| 76 | `SYS_VCPU_KICK` (**ALLOCATED** — A-36-1, Phase 36.1)",
            "| 77 | `SYS_INTERRUPT_MSI_BIND` (**ALLOCATED** — A-36-2, Phase 36.3)",
            "| 78 | `SYS_SHAREDFRAME_PROTECT` (**ALLOCATED** — A-D1-4)", /* Re-aim (w3-sharedframe-protect): row 78 armed — cell split */
            "| 79 | reserved",
            "**bounded extension:** Phase-36.4 architect ruling",
            "MSIX_MSG_CTRL_DOOR_MASK",
            "0xC000_0000",
            "Recorded amendments (Phase 36",
            "A-36-1",
            "A-36-2",
            "A-36-3",
            "VCPU_RUN_EXIT_KICK` = **16**",
            "DQ-33-4's pt-shadow excision is lifted",
            "readback=0x80018411",
            "re-arms the vector's binding",
            "67–69, 92+", /* Re-aim (exp-fault): row 91 armed (SYS_TCB_SET_FAULT_NOTIFICATION) — deferred band re-scoped (dense 0…91) */ /* Re-aim (corr-ipc-fase2): rows 89/90 armed (SYS_NBSEND/SYS_NBRECV) — deferred band re-scoped (dense 0…90) */ /* Re-aim (corr-exp-irq): row 88 armed (SYS_IRQ_CONTROL) — deferred band re-scoped (dense 0…88) */ /* Re-aim (corr-w8-dma-bind-widen): row 86 armed at merged tip — deferred band re-scoped (dense 0…86) */ /* Re-aim (w7-sf-dma-unbind): row 85 armed — deferred band re-scoped *//* Re-aim (ipc-fase1): row 86 armed (SYS_TCB_SET_IPC_BUFFER); 85 parked for w7's DMA-unbind — deferred band re-scoped */ /* Re-aim (w6-sf-dma-program): row 84 armed — deferred band re-scoped */ /* Re-aim (merge-w3-sharedframe-protect): 78+79 armed — reserved set is 67–69 */ /* Re-aim (w3-sharedframe-protect): 78 armed by A-D1-4 — deferred band re-scoped */
        ] {
            assert!(
                abi.contains(needle),
                "R0_E1_RING3_ABI_CONTRACT.md missing `{needle}`"
            );
        }
    }

    /// The doc tails: the roadmap's Phase-35 closure row + Phase-36
    /// direction paragraph, HYPERVISOR_STATE's Phase-36 note, and
    /// IOMMU_STATE's Phase-36 status note — appends only, normative
    /// text untouched (the earlier tails still present).
    #[test]
    fn status_tails_record_phase_35_closure_and_phase_36_direction() {
        let roadmap = read_anchor("docs/ring0/RING0_ROADMAP.md");
        for needle in [
            "Phase-35 close-out and Phase-36 direction",
            "Phase-36 landed as the interrupt-door completion phase",
            "SYS_VCPU_KICK",
            "SYS_INTERRUPT_MSI_BIND",
            "VCPU_RUN_EXIT_KICK",
            "readback=0x80018411",
            "36-K2",
            "kernel/logs/r36-k/NOTES.md",
            // the prior tails survive — appends only
            "Phase-34 close-out and Phase-35 direction",
            "Phase-33 close-out and Phase-34 direction",
            "Phase-32 close-out and Phase-33 direction",
        ] {
            assert!(
                roadmap.contains(needle),
                "RING0_ROADMAP.md missing `{needle}`"
            );
        }

        let state = read_anchor("docs/ring0/HYPERVISOR_STATE.md");
        for needle in [
            "Phase-36 status note",
            "SYS_VCPU_KICK",
            "VCPU_KICK_IPI_VECTOR",
            "VCPU_RUN_EXIT_KICK",
            "K-36-1",
            "36-K1",
            "kernel/logs/r36-k/NOTES.md",
            // evidence classes honest: T landed, K pending verbatim
            "VMX rows unchanged",
            // the prior tails survive
            "Phase-35 status note",
            "Phase-34 status note",
            "Phase-33 status note",
        ] {
            assert!(
                state.contains(needle),
                "HYPERVISOR_STATE.md missing `{needle}`"
            );
        }

        let iommu = read_anchor("docs/ring0/IOMMU_STATE.md");
        for needle in [
            "Atualiza\u{e7}\u{e3}o da Phase 36",
            "IrteBand",
            "SVT=ALL",
            "IRTE authored",
            "SYS_INTERRUPT_MSI_BIND",
            "rte=authored",
            "kernel/logs/r36-k/NOTES.md",
            "QEMU/TCG",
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

    /// The interrupt-door seats are preserved in source: the kick
    /// door's vector + exit class, the MSI band constants + typed
    /// errors + the bounded door mask, the iommu manager's band +
    /// authored-IRTE seats, and the authored-RTE program arm.
    #[test]
    fn interrupt_door_seats_preserved_in_source() {
        let abi = read_anchor("kernel/src/syscall/abi.rs");
        for needle in [
            "VCPU_KICK_IPI_VECTOR",
            "VCPU_RUN_EXIT_KICK",
            "MSIX_MSG_CTRL_DOOR_MASK",
            "MSI_VECTOR_BASE",
            "SYS_ERR_MSI_IR_ABSENT",
            "SYS_INTERRUPT_MSI_BIND",
        ] {
            assert!(abi.contains(needle), "syscall/abi.rs missing `{needle}`");
        }
        let iommu = read_anchor("kernel/src/iommu/mod.rs");
        for needle in [
            "irte_band",
            "program_msi_irte",
        ] {
            assert!(iommu.contains(needle), "iommu/mod.rs missing `{needle}`");
        }
        let ioapic = read_anchor("kernel/src/arch/x86_64/ioapic.rs");
        for needle in ["pub fn configure_irq_shaped("] {
            assert!(ioapic.contains(needle), "ioapic.rs missing `{needle}`");
        }
    }

    /// The ledger row landed at the plan-table END — after 36.6,
    /// before the 36-rev row and Sign-off — and names the sweep's
    /// surfaces.
    #[test]
    fn plan_ledger_row_36_7_landed_at_end() {
        let plan = read_anchor("PLAN-PHASE36.md");
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("PLAN-PHASE36.md missing the ledger section");
        let i6 = ledger.find("| 36.6 |").expect("missing the 36.6 row");
        let i7 = ledger.find("| 36.7 |").expect("missing the 36.7 row");
        assert!(i7 > i6, "36.7 must land after 36.6 — append at END");
        let irev = ledger
            .find("| 36-rev |")
            .expect("missing the 36-rev row");
        assert!(i7 < irev, "36.7 row must precede 36-rev");
        let sign = ledger
            .find("## Sign-off")
            .expect("ledger missing Sign-off tail");
        assert!(irev < sign, "36-rev row must precede Sign-off");
        for needle in [
            "kernel/logs/r36-k/NOTES.md",
            "r36_7",
            "Recorded amendments (Phase 36",
            "`phase36 36.7:`",
        ] {
            assert!(ledger.contains(needle), "36.7 ledger row missing `{needle}`");
        }
    }
}
