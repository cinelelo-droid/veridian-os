//! Phase 38.5+38.7 (p38/57-doctails): the CRIT-DECAY (c) exception
//! record + the doc tails/carries sweep — doc-only plus structural
//! pins (the r37_5 pattern). The 38.5 record lands as a bookkeeping
//! status tail under R-LDD-6 in ARCH-DECISION-3 (the owning
//! normative surface — input/display never exported, no native
//! consumer, COM1 the native UI surface verbatim); the 38.7 doc
//! tails name the landed state on IOMMU_STATE (chunk-granular claim,
//! PS leaves, ROM probe, the ptgpu surface — every line honest about
//! evidence class), HYPERVISOR_STATE (the PS-bit leaf machinery —
//! svm landed, vmx compile-only), HARDWARE_SUPPORT_POLICY (the
//! DQ-38-7(a) Navi-33 row verbatim record), RING0_ROADMAP (Phase-37
//! close-out + Phase-38 direction); the PLAN-PHASE38 carries sweep
//! re-dispositions every row at 38.7 plus the newly-named carries
//! (size_bits==12 discharged by A-38-1, `tools/linux-guest`
//! DISCHARGED at 38.6, MSI(0x05) still closed, DQ-LDD-4 resolved
//! Buildroot, vbridge carried, the fb+PS/2 fixture, 38.2b in
//! flight). Read files, assert structure — no behaviour execution.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    /// The 38.5 CRIT-DECAY (c) exception record stands verbatim as a
    /// bookkeeping tail under R-LDD-6 — after the Phase-33 sweep tail,
    /// before the R-LDD-7 heading — and names every half of the
    /// ratified record: never exported over the vsock/LDD surface, no
    /// native consumer, COM1 the native UI surface, the (c) class +
    /// security argument + R-LDD-1 adjacency + the TCG devices exist
    /// to exercise the machinery, not to be served.
    #[test]
    fn r38_5_crit_decay_record_landed_under_r_ldd_6() {
        let doc = read_anchor("kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md");
        let r6 = doc
            .find("### R-LDD-6")
            .expect("ARCH-DECISION-3 missing the R-LDD-6 heading");
        let r7 = doc
            .find("### R-LDD-7")
            .expect("ARCH-DECISION-3 missing the R-LDD-7 heading");
        let tail = doc
            .find("*Status (bookkeeping — Phase-38 38.5")
            .expect("missing the Phase-38 38.5 bookkeeping tail");
        assert!(
            r6 < tail && tail < r7,
            "the 38.5 tail must sit under R-LDD-6, before R-LDD-7"
        );
        let section = &doc[tail..r7];
        for needle in [
            // the bookkeeping convention — status, never normative
            "*Status (bookkeeping — Phase-38 38.5",
            "normative text",
            // the exception verbatim
            "CRIT-DECAY (c) exception is recorded",
            "never exported back over the vsock/LDD surface",
            "consumer for an exported display",
            "serial/`console` service",
            "COM1 stays the native UI surface",
            "boots and recovers without a GPU",
            "never migrates back",
            // the why: (c) class, the security argument, R-LDD-1
            "required for boot or recovery",
            "virtio_blk_driver",
            "LDD trust boundary",
            "R-LDD-4",
            "R-LDD-1",
            // the TCG devices exercise the machinery — not to be served
            "virtio-gpu-pci",
            "virtio-keyboard-pci",
            "virtio-tablet-pci",
            "not to be served",
        ] {
            assert!(
                section.contains(needle),
                "ARCH-DECISION-3 38.5 tail missing `{needle}`"
            );
        }
        // the prior bookkeeping tails survive verbatim — appends only
        for needle in [
            "Phase-33 33.5 sweep",
            "Phase-32 32.7 sweep",
        ] {
            assert!(
                doc.contains(needle),
                "ARCH-DECISION-3 lost the prior tail `{needle}`"
            );
        }
    }

    /// The four status docs carry the Phase-38 tails naming the landed
    /// state honestly: IOMMU_STATE's what-38-added table classes every
    /// line (H host-pin, T TCG emulated, K/HW run-ready never claimed)
    /// with the milestone's typed refusal verbatim and no gate flipped;
    /// HYPERVISOR_STATE records the PS-bit leaf machinery (svm landed,
    /// vmx compile-only) + zero ABI rows; HARDWARE_SUPPORT_POLICY
    /// records DQ-38-7(a) — the `pci/topology.rs` candidate-discovery
    /// surface + the reset rule, no silicon tier claim, relocation
    /// Phase-39; RING0_ROADMAP names Phase 37 CLOSED (37-rev SOUND) and
    /// the Phase-38 in-flight direction.
    #[test]
    fn doc_tails_record_the_phase_38_state() {
        let iommu = read_anchor("docs/ring0/IOMMU_STATE.md");
        for needle in [
            "Atualiza\u{e7}\u{e3}o da Phase 38",
            // what 38 added — each line classed honestly
            "chunk-granular",
            "{12,21,30}",
            "MAX_CLAIM_IOMEM_MINTS=192",
            "PD-PS",
            "ROM_BAR_INDEX=6",
            "0xFFFF_FFFE",
            // the ptgpu surface verbatim — the typed refusal, not attach=Ok
            "authored=0x0x98:0x0x11",
            "rom=0x0",
            "Door rc=0xfffffffffffffff8",
            "VirtioDevice entry not found",
            "38.2b",
            "mc=0x80000000",
            "readback=0x80028411",
            "BandExhausted",
            "steps=13",
            // evidence-class honesty
            "**H**",
            "**T**",
            // AMD-Vi stays the F-15 gap; the K/HW records cross-referenced
            "F-15",
            "kernel/logs/r38-hw/NOTES.md",
            "kernel/logs/r38-k/NOTES.md",
            "QEMU/TCG",
            // the prior normative tails survive verbatim — appends only
            "Atualiza\u{e7}\u{e3}o da Phase 37",
            "TCG-proven end-to-end",
        ] {
            assert!(
                iommu.contains(needle),
                "IOMMU_STATE.md missing `{needle}`"
            );
        }
        // the exercised links ride inside the gates-table cells —
        // dispositions unchanged (attach=Ok never reached)
        let gate1 = iommu
            .lines()
            .find(|l| l.starts_with("| 1. ownership exclusivo"))
            .expect("IOMMU_STATE.md missing the ownership gate row");
        assert!(
            gate1.contains("38.2 ptgpu") && gate1.contains("Disposi\u{e7}\u{e3}o inalterada"),
            "gate 1 row does not record the ptgpu exercise: {gate1}"
        );

        let state = read_anchor("docs/ring0/HYPERVISOR_STATE.md");
        for needle in [
            "Phase-38 status note",
            // the PS-bit leaf machinery — svm landed / vmx compile-only
            "PS-bit leaf machinery",
            "NPT_PS",
            "map_ps_leaf",
            "PD-PS (2 MiB)",
            "PDPTE-PS (1 GiB)",
            "InvalidGpa",
            "compile-verified twin",
            "kernel/src/arch/x86_64/svm.rs",
            "kernel/src/arch/x86_64/vmx.rs",
            "backend_map_range",
            // zero ABI rows + DDENV v2 as a data contract
            "consumed zero ABI",
            "DDENV v2",
            "a data-contract change, not",
            // exercised T on the ptgpu set + the K/HW records
            "leaves=4",
            "kernel/logs/r38-k/NOTES.md",
            "kernel/logs/r38-hw/NOTES.md",
            "38-K-4",
            "host-gated (K)",
            "VMX rows unchanged",
            // the prior tails survive
            "Phase-37 status note",
            "Phase-36 status note",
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
            .split("## Phase 38")
            .nth(1)
            .expect("HARDWARE_SUPPORT_POLICY.md missing the Phase-38 section")
            .split("\n## ")
            .next()
            .expect("the Phase-38 section has no end");
        for needle in [
            // the DQ-38-7(a) record verbatim
            "DQ-38-7",
            "No literal Navi-33 policy row exists",
            "kernel/src/pci/topology.rs",
            "NAVI33_DEVICE_IDS",
            "discover_gpu_candidates",
            "GpuConfidence",
            "MAX_GPU_CANDIDATES=16",
            // the reset rule verbatim
            "no FLR-less re-provision claims",
            "Failed`-needs-hardware-reset",
            // no silicon tier claim — the campaign stays parked
            "No silicon tier claim",
            "run-ready",
            "kernel/logs/r38-hw/NOTES.md",
            "38-HW",
            "P38-R6",
            // the relocation is Phase-39/RING0_SCOPE territory
            "Phase-39",
            "RING0_SCOPE",
        ] {
            assert!(
                section.contains(needle),
                "HARDWARE_SUPPORT_POLICY.md Phase-38 section missing `{needle}`"
            );
        }
        assert!(
            !section.contains("Tier 1"),
            "the Phase-38 section must claim no silicon tier: {section}"
        );

        let roadmap = read_anchor("docs/ring0/RING0_ROADMAP.md");
        for needle in [
            "Phase-37 close-out and Phase-38 direction",
            // Phase 37 named closed — 37-rev SOUND
            "Phase 37 — the containment-verdict phase: CLOSED",
            "SOUND",
            "d7f1e9fd",
            // the Phase-38 direction: in flight, the landed rows named
            "Phase 38 — the LDD-display phase (in flight)",
            "iomem_chunk_size_bits",
            "Door rc=0xfffffffffffffff8",
            "38.2b attach-completion lane in flight",
            "b04fa054",
            "CRIT-DECAY (c) exception record",
            // the Phase-39 direction — the policy relocation
            "Phase-39",
            "P38-R6",
            // the prior tails survive — appends only
            "Phase-36 close-out and Phase-37 direction",
            "Phase-35 close-out and Phase-36 direction",
        ] {
            assert!(
                roadmap.contains(needle),
                "RING0_ROADMAP.md missing `{needle}`"
            );
        }
    }

    /// The carries sweep: every row in the carries table carries a
    /// 38.7-marked disposition — no open finding without one — and the
    /// named dispositions landed verbatim: DQ-31-8's `tools/linux-guest`
    /// DISCHARGED at 38.6 with the artifact shas; the MSI(0x05) dead
    /// letter still closed with the 38 context recorded; `size_bits==12`
    /// discharged by A-38-1; DQ-LDD-4 resolved Buildroot; vbridge +
    /// fb+PS/2 carried; 38.2b in flight; Phase 37 closed. The ledger
    /// rows land at the table END — 38.5 then 38.7, both before
    /// Sign-off.
    #[test]
    fn carries_sweep_records_the_38_7_dispositions() {
        let plan = read_anchor("PLAN-PHASE38.md");
        let carries = plan
            .split("## Carries")
            .nth(1)
            .expect("PLAN-PHASE38.md missing the carries section")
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
                disposition.contains("38.7") || disposition.contains("38.8"),
                "carries row not re-dispositioned by a sweep lane: {line}"
            );
        }
        // the 20 plan rows + the 4 rows named by this sweep; 38.8
        // appended 6 more for the named bounds/notes — a lower bound,
        // never an exact count (the sweep lanes append rows).
        assert!(rows >= 24, "carries table row count drifted: {rows}");

        for needle in [
            // every row re-marked with this phase's status
            "Confirmed at 38.7",
            "Re-dispositioned at 38.7",
            // DQ-31-8 — `tools/linux-guest` DISCHARGED at 38.6, shas cited
            "DISCHARGED — landed at 38.6",
            "b04fa054d6e21146bf604ef0bfc9dbadcd43c93247b056fde22f2887bc1bf14c",
            "2241508d39bfc0cae7e0bbc0d22633f7e5f897e37b336845d457ec63c3d4f57f",
            "aaf66027",
            // DQ-LDD-4 resolved — Buildroot ratified
            "Resolved at 38.7",
            // the MSI(0x05) dead letter — still closed, 38 context recorded
            "still closed verbatim",
            "re-open only when a device requires the MSI message-write path",
            // size_bits==12 discharged by A-38-1
            "DISCHARGED at 38.1 — A-38-1",
            "size_bits=28",
            // the newly-named carried rows
            "vbridge",
            "fb+PS/2",
            // the in-flight sibling lane + Phase-37 close recorded
            "In flight at 38.7",
            "virtio::handoff::register_device",
            "Phase 37 closed",
            // the reserved rows stay verbatim
            "zero ABI rows",
            // the run-ready records cross-referenced
            "kernel/logs/r38-hw/NOTES.md",
            "kernel/logs/r38-k/NOTES.md",
        ] {
            assert!(
                plan.contains(needle),
                "PLAN-PHASE38.md carries missing `{needle}`"
            );
        }

        // the ledger rows land at END — 38.5 then 38.7, before Sign-off
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("PLAN-PHASE38.md missing the ledger section");
        let i3 = ledger.find("| 38.3 |").expect("missing the 38.3 row");
        let i5 = ledger.find("| 38.5 |").expect("missing the 38.5 row");
        let i7 = ledger.find("| 38.7 |").expect("missing the 38.7 row");
        let sign = ledger
            .find("## Sign-off")
            .expect("ledger missing Sign-off tail");
        assert!(i5 > i3, "38.5 must land after 38.3 — append at END");
        assert!(i7 > i5, "38.7 must land after 38.5 — append at END");
        assert!(i7 < sign, "38.7 row must precede Sign-off");
        for needle in [
            "CRIT-DECAY (c)",
            "ARCH-DECISION-3",
            "IOMMU_STATE.md",
            "HYPERVISOR_STATE.md",
            "HARDWARE_SUPPORT_POLICY.md",
            "RING0_ROADMAP.md",
            "r38_7",
            "kernel/logs/solo-integration/r38-57-doctails.cmd.txt",
            "`phase38 38.5:`",
            "`phase38 38.7:`",
        ] {
            assert!(ledger.contains(needle), "ledger rows missing `{needle}`");
        }
    }
}
