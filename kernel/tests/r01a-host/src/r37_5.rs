//! Phase 37.5 (p37/5-doctails): the doc tails + policy + carries sweep
//! — the 35.5/36.7 analog, doc-only plus structural pins. The
//! `docs/ring0` status tails (IOMMU_STATE's fault-handling gate flipped
//! TCG-proven end-to-end + the Phase-37 tail with the verbatim
//! `[P37-FAULT]` chain and the DQ-37-2(a) GETFAULT-only record;
//! HYPERVISOR_STATE's Phase-37 note — zero ABI rows consumed;
//! HARDWARE_SUPPORT_POLICY's emulated-VT-d promotion recording exactly
//! what ran with no silicon tier claim; RING0_ROADMAP's Phase-36
//! close-out + Phase-37 direction), the PLAN-PHASE37 carries sweep
//! (all 16 prior rows re-dispositioned + the §4.6 notification-surface
//! row), the ABI reserved rows standing (67–69 `SYS_ERR_DMA_UNSUPPORTED`,
//! 78–79 reserved, A-37-1 named-not-consumed), and the r37-hw/r37-k
//! run-ready records the tails cross-reference. Read files, assert
//! structure — no behaviour execution (the r35_5/r36_7 pattern).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    /// The parked bare-metal AMD campaign stands run-ready verbatim —
    /// the five roadmap legs, the not-evidence label, the parked-not-
    /// skipped clause, the sacrificial-inventory constraints, the TCG
    /// milestone chain quoted as the silicon twin's floor, the
    /// emulated-AMD-Vi option note (recorded, never claimed), and the
    /// carries the file absorbs.
    #[test]
    fn r37_hw_record_stands_run_ready_verbatim() {
        let notes = read_anchor("kernel/logs/r37-hw/NOTES.md");
        for needle in [
            "## Leg 37-HW-1",
            "## Leg 37-HW-2",
            "## Leg 37-HW-3",
            "## Leg 37-HW-4",
            "## Leg 37-HW-5",
            // the honesty labels — run-ready, never a claimed result
            "HW-pending",
            "this file is evidence",
            "never a claimed result",
            "parked, not skipped",
            // logistics/safety verbatim
            "never the boot disk",
            "RX 7600",
            // the TCG milestone chain quoted as the floor to reproduce
            "pt fault recorded reason=262 iova=0x8400000 id=25",
            "containment_confirmed",
            // the emulated-AMD-Vi option note — recorded, never claimed
            "emulated-AMD-Vi",
            "amd-iommu",
            // the carries block the file absorbs
            "## Carries this file absorbs",
        ] {
            assert!(
                notes.contains(needle),
                "r37-hw/NOTES.md missing `{needle}`"
            );
        }
    }

    /// The r37-k inventory stands promoted verbatim — every carried leg
    /// id with its K-pending label, the phase's own parked storm legs,
    /// the 36-K2 leg the roadmap's 37.5 cross-references, and the
    /// carries re-affirmed block.
    #[test]
    fn r37_k_inventory_promoted_and_storm_legs_recorded() {
        let notes = read_anchor("kernel/logs/r37-k/NOTES.md");
        for leg in [
            "### K-1", "### K-2", "### K-3", "### K-4", "### K-5", "### 31-K1",
            "### 31-K2", "### 31-K3", "### 31-K4", "### 31-K5", "### 31-K6",
            "### 32-K1", "### 32-K2", "### 32-K3", "### 32-K4", "### 32-K5",
            "### 33-K1", "### 33-K2", "### 33-K3", "### 34-K1", "### 35-K1",
            "### 36-K1", "### 36-K2", "### 36-K3", "### 36-K4",
            "### K-36-1", "### K-36-2", "### 37-K1", "### 37-K2",
        ] {
            let at = notes
                .find(leg)
                .unwrap_or_else(|| panic!("r37-k/NOTES.md missing leg `{leg}`"));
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
            // the storm legs are this phase's own — `-smp` unreachable
            "contended fault-drain storm",
            "domain-overlap storm",
            "MissingInvariantTsc",
            // MSI delivery on silicon stays the carried 36-K2 leg
            "MSI/MSI-X delivery on real silicon",
            "readback=0x80018411",
            // the carries tail re-stamped for this phase
            "Carries re-affirmed at 37.4",
        ] {
            assert!(notes.contains(needle), "r37-k/NOTES.md missing `{needle}`");
        }
    }

    /// The doc tails name the landed state: IOMMU_STATE's gate 5 flips
    /// to TCG-proven end-to-end naming `containment_confirmed`, the
    /// Phase-37 tail quotes the verbatim marker chain and records the
    /// DQ-37-2(a) GETFAULT-only disposition verbatim; HYPERVISOR_STATE
    /// records the zero-ABI-row phase on the emulated backend;
    /// HARDWARE_SUPPORT_POLICY names the emulated-VT-d promotion and
    /// claims no silicon tier; RING0_ROADMAP names Phase 36 closed and
    /// Phase 37's containment direction.
    #[test]
    fn doc_tails_record_the_landed_state() {
        let iommu = read_anchor("docs/ring0/IOMMU_STATE.md");
        for needle in [
            "Atualiza\u{e7}\u{e3}o da Phase 37",
            // the fault-handling gate marked TCG-proven end-to-end
            "TCG-proven end-to-end",
            "containment_confirmed",
            // the verbatim milestone chain quoted
            "[P37-FAULT] delivered unit=0 frcd=0 sid=0x0018",
            "reason=0x0106",
            "iova=0x8400000",
            "lifecycle Active -> Quarantined",
            "pt fault recorded reason=262",
            "pt fault detach=Ok",
            // the DQ-37-2(a) record verbatim — GETFAULT-only
            "DQ-37-2",
            "SYS_DMA_DOMAIN_SET_NOTIFY",
            "SYS_ERR_DMA_UNSUPPORTED",
            "notification: Option",
            // the AMD-Vi rows stay the F-15 gap, parked with the campaign
            "F-15",
            "kernel/logs/r37-hw/NOTES.md",
            "kernel/logs/r37-k/NOTES.md",
            // the prior normative tails survive verbatim — appends only
            "RATIFIED-AMENDED",
            "Atualiza\u{e7}\u{e3}o da Phase 36",
            "Atualiza\u{e7}\u{e3}o da Phase 35",
        ] {
            assert!(
                iommu.contains(needle),
                "IOMMU_STATE.md missing `{needle}`"
            );
        }
        // the gate table row itself carries the proven marker
        let gate_row = iommu
            .lines()
            .find(|l| l.starts_with("| 5. fault handling"))
            .expect("IOMMU_STATE.md missing the fault-handling gate row");
        assert!(
            gate_row.contains("TCG-proven") && gate_row.contains("containment_confirmed"),
            "gate 5 row does not name the TCG-proven verdict: {gate_row}"
        );

        let state = read_anchor("docs/ring0/HYPERVISOR_STATE.md");
        for needle in [
            "Phase-37 status note",
            // Phase 36 consumed rows 76/77; Phase 37 consumed zero
            "consumed zero ABI",
            "rows 76/77",
            "containment",
            "[P37-FAULT] delivered unit=0 frcd=0 sid=0x0018",
            "SYS_DMA_DOMAIN_GETFAULT",
            "pt fault recorded reason=262",
            "kernel/logs/r37-k/NOTES.md",
            "kernel/logs/r37-hw/NOTES.md",
            "37-K1",
            "37-K2",
            // evidence classes honest: K pending verbatim
            "host-gated (K)",
            "VMX rows unchanged",
            // the prior tails survive
            "Phase-36 status note",
            "Phase-35 status note",
            "Phase-34 status note",
        ] {
            assert!(
                state.contains(needle),
                "HYPERVISOR_STATE.md missing `{needle}`"
            );
        }

        let policy = read_anchor("docs/ring0/HARDWARE_SUPPORT_POLICY.md");
        // Bound the section at the next `## ` header — later phase
        // tails append below.
        let section = policy
            .split("## Phase 37")
            .nth(1)
            .expect("HARDWARE_SUPPORT_POLICY.md missing the Phase-37 section")
            .split("\n## ")
            .next()
            .expect("the Phase-37 section has no end");
        for needle in [
            // the emulated-VT-d promotion named, TCG + QEMU 6.2 verbatim
            "emulated-VT-d",
            "QEMU 6.2",
            "intel-iommu",
            "containment_confirmed=true",
            "SYS_DMA_DOMAIN_GETFAULT",
            "A-16-5",
            // no silicon tier claim — the campaign stays parked
            "No silicon tier claim",
            "run-ready",
            "kernel/logs/r37-hw/NOTES.md",
            "parked, not skipped",
        ] {
            assert!(
                section.contains(needle),
                "HARDWARE_SUPPORT_POLICY.md Phase-37 section missing `{needle}`"
            );
        }
        assert!(
            !section.contains("Tier 1"),
            "the Phase-37 section must claim no silicon tier: {section}"
        );

        let roadmap = read_anchor("docs/ring0/RING0_ROADMAP.md");
        for needle in [
            "Phase-36 close-out and Phase-37 direction",
            // Phase 36 named closed
            "Phase 36 — the interrupt-door completion phase: CLOSED",
            // Phase 37's containment direction named
            "Phase 37 — the containment-verdict phase",
            "containment_confirmed",
            "SYS_DMA_DOMAIN_GETFAULT",
            "pt fault recorded reason=262",
            "Zero ABI rows consumed",
            "SYS_DMA_DOMAIN_SET_NOTIFY",
            "kernel/logs/r37-hw/NOTES.md",
            "kernel/logs/r37-k/NOTES.md",
            // Phase 38 proceeds on the emulated leg only
            "emulated leg",
            // the prior tails survive — appends only
            "Phase-35 close-out and Phase-36 direction",
            "Phase-34 close-out and Phase-35 direction",
        ] {
            assert!(
                roadmap.contains(needle),
                "RING0_ROADMAP.md missing `{needle}`"
            );
        }
    }

    /// The carries sweep: every finding row carries a current,
    /// non-empty marked disposition — no open finding without one —
    /// and the named 37.5 dispositions landed: the notification-arm
    /// question dispositioned DQ-37-2(a), n-35-2 stays the fail-closed
    /// terminal pinned at 37.3, the claim-window/claim-span debt
    /// recorded landed at 36.2, MSI-on-silicon carried verbatim to
    /// 37-HW-5 / r37-k 36-K2.
    #[test]
    fn carries_sweep_records_the_37_5_dispositions() {
        let plan = read_anchor("PLAN-PHASE37.md");
        let carries = plan
            .split("## Carries")
            .nth(1)
            .expect("PLAN-PHASE37.md missing the carries section")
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
            assert!(
                disposition.contains("37.5"),
                "carries row not re-dispositioned at 37.5: {line}"
            );
        }
        // the 16 plan rows + the §4.6 notification-surface row added
        // at 37.5
        assert_eq!(rows, 17, "carries table row count drifted: {rows}");

        for needle in [
            // every prior row re-marked with this phase's status
            "Confirmed at 37.5",
            "Re-dispositioned at 37.5",
            "**Dispositioned at 37.5**",
            // the notification-arm question — DQ-37-2(a) GETFAULT-only
            "§4.6 owner-notification surface",
            "GETFAULT-only",
            "named-not-consumed",
            "unwired-by-design",
            "notification: Option<u64>",
            // n-35-2 — the Quarantined-unconfirmed wedge, fail-closed
            "n-35-2",
            "fail-closed",
            "pinned at 37.3",
            // the claim-window/claim-span debt landed at 36.2
            "Decided at 36.2",
            "stage_span",
            // MSI delivery on silicon — carried verbatim to 37-HW-5 / 36-K2
            "37-HW-5",
            "36-K2",
            // the reserved rows stay verbatim
            "SYS_ERR_DMA_UNSUPPORTED",
            "78–79 stay reserved",
            // the parked campaign + K inventory cross-referenced
            "kernel/logs/r37-hw/NOTES.md",
            "kernel/logs/r37-k/NOTES.md",
        ] {
            assert!(
                plan.contains(needle),
                "PLAN-PHASE37.md carries missing `{needle}`"
            );
        }
    }

    /// The ABI keeps the reserved rows verbatim: the §4.6 conditional
    /// resolved DQ-37-2(a) so the amendment was never drafted — both
    /// ABI twins keep `SYS_DMA_RESERVED_67/68/69` = 67/68/69 and name
    /// no `SYS_DMA_DOMAIN_SET_NOTIFY`; the dispatch arm still answers
    /// `SYS_ERR_DMA_UNSUPPORTED`; the contract file's reserved rows
    /// stand; and `dma_domain.rs`'s `notification` stays `None`-init.
    #[test]
    fn abi_rows_stay_reserved_and_notification_unwired() {
        for file in [
            "shared/src/syscall_abi.rs",
            "kernel/src/syscall/abi.rs",
        ] {
            let abi = read_anchor(file);
            for needle in [
                "pub const SYS_DMA_RESERVED_67: u64 = 67;",
                "pub const SYS_DMA_RESERVED_68: u64 = 68;",
                "pub const SYS_DMA_RESERVED_69: u64 = 69;",
            ] {
                assert!(abi.contains(needle), "{file} missing `{needle}`");
            }
            assert!(
                !abi.contains("SYS_DMA_DOMAIN_SET_NOTIFY"),
                "{file} must not name A-37-1 — DQ-37-2(a) resolved GETFAULT-only"
            );
        }

        // the dispatch arm still refuses the reserved rows verbatim
        let sys = read_anchor("kernel/src/syscall/mod.rs");
        let flat: String = sys.chars().filter(|c| !c.is_whitespace()).collect();
        let arm = flat
            .find(
                "crate::syscall::abi::SYS_DMA_RESERVED_67|crate::syscall::abi::SYS_DMA_RESERVED_68|crate::syscall::abi::SYS_DMA_RESERVED_69=>{",
            )
            .expect("syscall/mod.rs missing the reserved-rows dispatch arm");
        let tail = &flat[arm..arm + 600.min(flat.len() - arm)];
        assert!(
            tail.contains("SYS_ERR_DMA_UNSUPPORTED"),
            "rows 67–69 must keep the SYS_ERR_DMA_UNSUPPORTED arm"
        );

        // the contract file's reserved rows stand verbatim
        let contract = read_anchor("docs/ring0/R0_E1_RING3_ABI_CONTRACT.md");
        for needle in [
            "| 67 | `SYS_DMA_RESERVED_67`",
            "| 68 | `SYS_DMA_RESERVED_68`",
            "| 69 | `SYS_DMA_RESERVED_69`",
            "| 78 | `SYS_SHAREDFRAME_PROTECT` (**ALLOCATED** — A-D1-4)", /* Re-aim (w3-sharedframe-protect): row 78 armed — reserved span narrows to 79 */
            "| 79 | reserved",
            "SYS_ERR_DMA_UNSUPPORTED",
        ] {
            assert!(
                contract.contains(needle),
                "R0_E1_RING3_ABI_CONTRACT.md missing `{needle}`"
            );
        }
        assert!(
            !contract.contains("SYS_DMA_DOMAIN_SET_NOTIFY"),
            "R0_E1 must not name A-37-1 — the amendment was never drafted"
        );

        // the §4.6 field stays unwired — `notification: None` at init
        let domain = read_anchor("kernel/src/dma_domain.rs");
        let flat_domain: String =
            domain.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            flat_domain.contains("notification:None,"),
            "dma_domain.rs must keep `notification: None` — unwired-by-design"
        );
    }

    /// The ledger row landed at the plan-table END — after 37.4,
    /// before the 37.6 row and Sign-off — and names the lane's
    /// surfaces.
    #[test]
    fn plan_ledger_row_37_5_landed_at_end() {
        let plan = read_anchor("PLAN-PHASE37.md");
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("PLAN-PHASE37.md missing the ledger section");
        let i4 = ledger.find("| 37.4 |").expect("missing the 37.4 row");
        let i5 = ledger.find("| 37.5 |").expect("missing the 37.5 row");
        assert!(i5 > i4, "37.5 must land after 37.4 — append at END");
        let i6 = ledger.find("| 37.6 |").expect("missing the 37.6 row");
        assert!(i5 < i6, "37.5 row must precede 37.6");
        let sign = ledger
            .find("## Sign-off")
            .expect("ledger missing Sign-off tail");
        assert!(i6 < sign, "37.6 row must precede Sign-off");
        for needle in [
            "IOMMU_STATE.md",
            "HYPERVISOR_STATE.md",
            "HARDWARE_SUPPORT_POLICY.md",
            "RING0_ROADMAP.md",
            "TCG-proven end-to-end",
            "r37_5",
            "kernel/logs/solo-integration/r37-5-doctails.cmd.txt",
            "`phase37 37.5:`",
        ] {
            assert!(ledger.contains(needle), "37.5 ledger row missing `{needle}`");
        }
    }
}
