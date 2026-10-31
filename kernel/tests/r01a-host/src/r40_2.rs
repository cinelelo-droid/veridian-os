//! Phase 40.2 (p40/2-wirefreeze): the wire freeze + F-22-1 discharge
//! (H) — structural `read_anchor` pins asserting the freeze document
//! itself survives: the frozen-set shape, the per-row freeze fields,
//! the reserved dispositions, the amendment gate, the wire-verdict
//! rows, the F-22-1 discharge wording, and the known-divergence clause.
//!
//! Every pin here asserts something an ABI amendment would
//! *legitimately* change — never what a later row rewrites: the
//! known-divergence clause is pinned to EXIST (a corrective row may
//! resolve F-40-1-5; the clause's presence is the frozen fact), the
//! freeze-fields table is pinned to enumerate its four fields, and the
//! contract's Phase-40.2 disposition block is pinned additive.
//!
//! Normative anchor under pin: docs/ring0/ABI-FREEZE-1.0.md (the single
//! freeze artifact, DQ-40-9) + the additive tails it requires in
//! R0_E1_RING3_ABI_CONTRACT.md §9 and docs/ring0/ABI_POLICY.md.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const CONTRACT_MD: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const POLICY_MD: &str = "docs/ring0/ABI_POLICY.md";

    /// The freeze artifact exists and declares the frozen set's shape:
    /// 75 implemented rows (0–67, 70–77 — A-30-1 armed 72, A-D1-4 armed 78,
    /// A-D1-3 armed 79), 3 reserved-typed
    /// (67–69 + 79 → `SYS_ERR_DMA_UNSUPPORTED`).
    /// Re-aim (a-shared-corr): F-SHARED-1-2 armed the three
    /// declared-but-unimplemented device rows at the typed refusal, the
    /// §13 amendment is recorded, 0 reserved-unknown rows remain, and the
    /// const twin census is 86 names / 80 rows / 80 arm-pattern members.
    /// Re-aim (merge-w2-vcpu-sregs-72): A-30-1 armed 72; Re-aim
    /// (w3-sharedframe-protect): A-D1-4 armed 78 — only 79 stays
    /// reserved-typed.
    #[test]
    fn freeze_doc_declares_the_frozen_set() {
        let doc = read_anchor(FREEZE_MD);
        for needle in [
            "75 implemented rows",
            "0–66, 70–77",
            "SYS_ERR_DMA_UNSUPPORTED",
            "u64::MAX",
            "0 dead rows",
            "103 `pub const SYS_*` names over 91 rows" /* Re-aim (merge-w13-guest-oom union): ipc-fase4 armed SYS_TCB_BIND_NOTIFICATION row 92 -- 103 names/91 rows/93 members per ABI-FREEZE-1.0 §13 */ /* Re-aim (merge-corr-ipc-fase3): +SYS_REPLY row 91 — 101 names / 90 rows / 92 members */ /* Re-aim (corr-exp-irq): +1 — A-EXP-IRQ-1 row 88 */, /* Re-aim (corr-ipc-fase1): IPC-FASE1 row 87 renumbered past A-D1-12's landed row 86 */ /* Re-aim (merge-corr-w8-dma-bind-widen): A-D1-12 + A-D1-9 rows */ /* Re-aim (w6-sf-dma-program): A-D1-8 */ /* Re-aim (merge-w3-sharedframe-protect): A-D1-4 */ /* Re-aim (w3-sharedframe-dma-bind): A-D1-3 */ /* Re-aim (merge-rev-ipc-fase2): union census at merged tip */
            "89 `pub const SYS_*` names over 83 rows", /* Re-aim (w2-sharedframe-d1): A-D1-1 */
            "92 dispatch arm-pattern members" /* Re-aim (merge-corr-ipc-fase3): +SYS_REPLY row 91 — 101 names / 90 rows / 92 members */ /* Re-aim (corr-exp-irq): A-EXP-IRQ-1 */, /* Re-aim (corr-ipc-fase1): IPC-FASE1 row 87 */ /* Re-aim (merge-corr-w8-dma-bind-widen): A-D1-12 + A-D1-9 */ /* Re-aim (w6-sf-dma-program): A-D1-8 */ /* Re-aim (w2-sharedframe-d1): A-D1-1 */ /* Re-aim (merge-rev-ipc-fase2): union census at merged tip */
            "87 `pub const SYS_*` names over 80 rows",
            "81 dispatch arm-pattern members",
        ] {
            assert!(doc.contains(needle), "freeze doc missing: {needle}");
        }
    }

    /// The four freeze fields an amendment must state are named on the
    /// per-row table: arg/register shape, error-code surface,
    /// cap-authority surface, semantic contract — plus the per-row
    /// blocks that carry them (core 0–39, virtio 40–48, VM 50–59,
    /// DMA 60–66, device/broker 70–77, reserved rows).
    #[test]
    fn freeze_doc_names_the_freeze_fields() {
        let doc = read_anchor(FREEZE_MD);
        for needle in [
            "arg/register shape",
            "cap-authority surface",
            "semantic contract",
            "### 3.1 Core (0–39)",
            "### 3.2 VirtIO block (40–48)",
            "### 3.4 VM family (50–59)",
            "### 3.5 DMA domain (60–66)",
            "### 3.6 Device/broker block (70–77)",
            "## 4. Reserved and named rows",
        ] {
            assert!(doc.contains(needle), "freeze doc missing: {needle}");
        }
    }

    /// The named-not-consumed slots are recorded in their slots:
    /// A-37-1 `SYS_DMA_DOMAIN_SET_NOTIFY` @67 and A-30-1
    /// `SYS_VCPU_SREGS` @72 — parked names, never consts.
    #[test]
    fn freeze_doc_records_named_not_consumed() {
        let doc = read_anchor(FREEZE_MD);
        for needle in [
            "A-37-1",
            "SYS_DMA_DOMAIN_SET_NOTIFY",
            "A-30-1",
            "SYS_VCPU_SREGS",
            "named-not-consumed",
        ] {
            assert!(doc.contains(needle), "freeze doc missing: {needle}");
        }
    }

    /// The amendment gate is stated: a new row / changed shape / new
    /// error code / new cap type is an ABI amendment — an
    /// `ARCH-DECISION`-style record under `docs/ring0/decisions/`,
    /// never a silent allocation — with the additive-only compat rule
    /// and the companion-amendment-file requirement. The 40.4 CI guard
    /// is named forward, not claimed landed.
    #[test]
    fn freeze_doc_states_the_amendment_gate() {
        let doc = read_anchor(FREEZE_MD);
        for needle in [
            "ABI amendment",
            "docs/ring0/decisions/",
            "never a silent allocation",
            "additive-only until ABI 2.0",
            "companion amendment file",
            "Phase 40.4",
        ] {
            assert!(doc.contains(needle), "freeze doc missing: {needle}");
        }
    }

    /// The wire-verdict table records every `shared/` structure:
    /// frozen-at-version rows with their windows (D3_VFS v2 [1,2],
    /// ASSIST v2 [1,2], SPAWN v2 [1,2], CONSOLE v1 [1,1], VB1 v1
    /// [1,1]), the not-ABI files, and the named-absent `n1_contract.rs`.
    #[test]
    fn freeze_doc_records_wire_verdicts() {
        let doc = read_anchor(FREEZE_MD);
        for needle in [
            "assist_contract.rs",
            "[1,2]",
            "console_contract.rs",
            "vbridge_contract.rs",
            "[1,1]",
            "spawn_contract.rs",
            "sched_gate.rs",
            "not ABI",
            "n1_contract.rs",
            "named-absent",
            "contract-internal wires",
        ] {
            assert!(doc.contains(needle), "freeze doc missing: {needle}");
        }
    }

    /// F-22-1's discharge is recorded verbatim: verdict
    /// "ratified-as-is", citing ADR-0010's register-only replies, the
    /// R14 copyout direction, and the no-free-register record.
    #[test]
    fn freeze_doc_discharges_f22_1() {
        let doc = read_anchor(FREEZE_MD);
        for needle in [
            "F-22-1",
            "ratified-as-is",
            "ADR-0010",
            "register-only",
            "R14",
            "no free register",
        ] {
            assert!(doc.contains(needle), "freeze doc missing: {needle}");
        }
    }

    /// The 40.1 orphans are frozen honestly: rows 39
    /// (`SYS_VSPACE_MAP_ANON`) and 46 (`SYS_VIRTIO_DMA_UNMAP`) marked
    /// implemented-unserved.
    #[test]
    fn freeze_doc_marks_the_orphans() {
        let doc = read_anchor(FREEZE_MD);
        for needle in [
            "SYS_VSPACE_MAP_ANON",
            "SYS_VIRTIO_DMA_UNMAP",
            "implemented-unserved",
        ] {
            assert!(doc.contains(needle), "freeze doc missing: {needle}");
        }
    }

    /// The known-divergence clause EXISTS for F-40-1-5: `entry.window`
    /// is recorded as a residual `get_or_insert` never cleared by
    /// `SYS_VIRTIO_DMA_UNMAP`. This pins the clause's presence — a
    /// corrective row resolving the residual is a legitimate amendment
    /// and will retire the clause itself.
    #[test]
    fn freeze_doc_carries_the_known_divergence_clause() {
        let doc = read_anchor(FREEZE_MD);
        for needle in [
            "known divergence",
            "entry.window",
            "get_or_insert",
            "F-40-1-5",
        ] {
            assert!(doc.contains(needle), "freeze doc missing: {needle}");
        }
    }

    /// The fail-open degrade matrix is pinned per-row (F-40-1-4):
    /// `virtio`-without-`pci-program` → 0 no-op for 40–44, MAX for 48.
    #[test]
    fn freeze_doc_pins_the_degrade_matrix() {
        let doc = read_anchor(FREEZE_MD);
        for needle in [
            "success-shaped no-op",
            "all(virtio, pci-program)",
            "F-40-1-4",
            "vspace-map-anon",
        ] {
            assert!(doc.contains(needle), "freeze doc missing: {needle}");
        }
    }

    /// The contract's additive Phase-40.2 disposition block exists and
    /// discharges F-22-1 ratified-as-is; the 39.5 record stays
    /// untouched above it.
    #[test]
    fn contract_carries_the_40_2_dispositions() {
        let contract = read_anchor(CONTRACT_MD);
        for needle in [
            "### Recorded dispositions (Phase 40.2)",
            "ratified-as-is",
            "ABI-FREEZE-1.0.md",
        ] {
            assert!(
                contract.contains(needle),
                "contract missing: {needle}"
            );
        }
        // The 39.5 record must still precede it (additive ordering).
        let i395 = contract
            .find("### Recorded dispositions (Phase 39.5)")
            .expect("39.5 block must exist");
        let i402 = contract
            .find("### Recorded dispositions (Phase 40.2)")
            .expect("40.2 block must exist");
        assert!(i395 < i402, "39.5 block must precede 40.2 block");
    }

    /// The census-flagged doc-drift corrections landed verbatim:
    /// §2 band MAX-18, §3.5's unallocated-number tail, §3.2's dual-gate
    /// note, §9's feature list (42/43 under pci-program, 45 under
    /// iommu-program).
    #[test]
    fn contract_doc_drift_corrections_landed() {
        let contract = read_anchor(CONTRACT_MD);
        for needle in [
            "u64::MAX-1 ..= u64::MAX-26" /* Re-aim (merge-corr-ipc-fase3): refusal band extended through MAX-26 (REPLY_LOST) */ /* Re-aim (corr-exp-irq): IRQ band armed through MAX-24 */, /* Re-aim (ipc-fase1): refusal band extended to MAX-20 (SYS_ERR_IPC_NO_RECV_SLOTS) */ /* Re-aim (merge-rev-ipc-fase2): union census at merged tip */
            "**Unallocated numbers**",
            "additionally requires `pci-program`",
            "42, 43",
            "45 real DMA map + 46 real unmap",
        ] {
            assert!(
                contract.contains(needle),
                "contract missing: {needle}"
            );
        }
    }

    /// ABI_POLICY carries its status tail citing the freeze artifact
    /// and the additive-only/deprecated compat rule.
    #[test]
    fn policy_carries_the_freeze_status_tail() {
        let policy = read_anchor(POLICY_MD);
        for needle in [
            "Estado do freeze (Phase 40.2)",
            "ABI-FREEZE-1.0.md",
            "apenas aditivas até ABI 2.0",
            "deprecated",
        ] {
            assert!(policy.contains(needle), "policy missing: {needle}");
        }
    }
}
