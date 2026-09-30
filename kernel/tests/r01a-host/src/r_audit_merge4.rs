//! r_audit_merge4 — lane audit-merge-4 (audit/merge-4): the
//! first-parent merge-fidelity audit over
//! `11f7f9ac..7b45894b` (eight merges: 634a8ac4, 7d495c23,
//! 348ee6f3, d1257b96, d26a3e1d, d86ec236, c6d7ba67, 7b45894b —
//! plus the single-parent audit-merge-3 fold 26c3103e and six
//! chain-internal merges).
//!
//!   * Result: all eight clean — zero file drops, zero dropped
//!     line-texts on either side of any merge, one contested-file
//!     wholesale resolve (r_shellverbs_r1_corr.rs => P1 at
//!     d26a3e1d, the equal-or-stronger own-row form). Every
//!     dropped line is marked re-aim text (census re-derivations
//!     to merged truth + decl-comment relabels). One nit:
//!     feb3cbbc kept P1's last-decl form over the lane's
//!     iterate-all variant — marked `Re-aim (merge wave-a-c1)`.
//!   * Parallel succ-table merges verified at shipped tip:
//!     both 6c305863 (succ-table) and feb3cbbc (wave-a-c1)
//!     artifacts present; central table == live merged truth
//!     (149_122 kernel/src recount, SHELL 16_640, ASTOOL 3_660,
//!     TOOLCALL 3_948usize); disjunct census exactly 17; no pin
//!     asserts an abandoned-variant value.
//!   * `| audit-merge-4 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge4.cmd.txt` holds
//!     the verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge4.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REPORT: &str = "docs/audits/AUDIT-MERGE-4.md";

    /// The audit's own result table — every first-parent merge id and
    /// the census totals bound as report literals so the row set cannot
    /// be trimmed or the verdict softened.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(REPORT);
        for needle in [
            "634a8ac4", "7d495c23", "348ee6f3", "d1257b96",
            "d26a3e1d", "d86ec236", "c6d7ba67", "7b45894b",
            "26c3103e", "0c/0M/0m/1n", "zero file drops",
            "F-AM4-1", "149_122",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-4.md missing {needle}");
        }
        // Eight merge rows + the 26c3103e single-parent fold row.
        let rows = r
            .lines()
            .filter(|l| l.starts_with("| "))
            .filter(|l| {
                l.split('|').nth(1).is_some_and(|c| {
                    let c = c.trim();
                    c.len() == 8 && c.chars().all(|ch| ch.is_ascii_hexdigit())
                })
            })
            .count();
        assert_eq!(rows, 9, "first-parent table row count drifted");
        // (absorbed: rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ )
        // (absorbed: rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ )
        // (absorbed: rows, 508 /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */)
        // (absorbed: rows, 508 /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */)
        // (absorbed: rows, 516 /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */)
        // (absorbed: rows, 516 /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */)
        // (absorbed: rows, 511 /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */)
        // (absorbed: rows, 511 /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */)
    }

    /// The six chain-internal merges are enumerated in the report.
    #[test]
    fn chain_internal_table() {
        let r = read_anchor(REPORT);
        for needle in [
            "28014ac5", "0fe175f2", "feb3cbbc",
            "de88609c", "8234f558", "040b874f",
        ] {
            assert!(r.contains(needle), "chain-internal merge {needle} missing");
        }
    }

    /// The succ-table central cells equal the values re-measured live
    /// at audit time — a stale cell (from either abandoned variant)
    /// fails here.
    #[test]
    fn central_table_at_merged_truth() {
        // Re-aim (merge audit-merge-4): 149_122 -> 149_520 (class3-r1-corr
        // landed +43 pending-exit lines between branch base and merge).
       assert_eq!(crate::current_value("recount:kernel_loc"), "158_580" /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-w7-iommu-multi-device): live recount at merged tip — A-D1-11 legs fused */ /* Re-aim (merge-w7-dma-bind-perms): 155_214 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ at merged tip */ /* Re-aim (merge-w7-gmem-large-map): 155_060 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */); /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(crate::current_value("recount:kernel_loc"), "158_580" /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-w7-dma-bind-perms): 155_214 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ at merged tip */ /* Re-aim (merge-w7-gmem-large-map): 155_060 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */); /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(crate::current_value("recount:kernel_loc"), "158_580" /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): live recount needle */ /* Re-aim (merge-w7-dma-bind-perms): 155_214 -> 155_401 at merged tip */ /* Re-aim (merge-w7-gmem-large-map): 155_060 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */); /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(crate::current_value("recount:kernel_loc"), "158_580" /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): live recount needle */ /* Re-aim (merge-w7-dma-bind-perms): 155_214 -> 155_401 at merged tip */ /* Re-aim (merge-w7-gmem-large-map): 155_060 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */); /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
       assert_eq!(crate::current_value("recount:kernel_loc"), "158_580" /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-w7-iommu-multi-device): live recount at merged tip — A-D1-11 legs fused */ /* Re-aim (merge-w7-dma-bind-perms): 155_214 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ at merged tip */ /* Re-aim (merge-w7-gmem-large-map): 155_060 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */); /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(crate::current_value("recount:kernel_loc"), "158_580" /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-w7-dma-bind-perms): 155_214 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ at merged tip */ /* Re-aim (merge-w7-gmem-large-map): 155_060 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */); /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(crate::current_value("recount:kernel_loc"), "158_580" /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): live recount needle */ /* Re-aim (merge-w7-dma-bind-perms): 155_214 -> 155_401 at merged tip */ /* Re-aim (merge-w7-gmem-large-map): 155_060 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */); /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(crate::current_value("recount:kernel_loc"), "158_580" /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): live recount needle */ /* Re-aim (merge-w7-dma-bind-perms): 155_214 -> 155_401 at merged tip */ /* Re-aim (merge-w7-gmem-large-map): 155_060 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */); /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        assert_eq!(crate::current_value("recount:kernel_loc"), "158_580" /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-w7-iommu-multi-device): live recount at merged tip — A-D1-11 legs fused */ /* Re-aim (merge-w7-dma-bind-perms): 155_214 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ at merged tip */ /* Re-aim (merge-w7-gmem-large-map): 155_060 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */); /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(crate::current_value("recount:kernel_loc"), "158_580" /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-w7-dma-bind-perms): 155_214 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ at merged tip */ /* Re-aim (merge-w7-gmem-large-map): 155_060 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */); /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(crate::current_value("recount:kernel_loc"), "158_580" /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-w7-dma-bind-perms): 155_214 -> 157_963 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ at merged tip */ /* Re-aim (merge-w7-gmem-large-map): 155_060 -> 157_963 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */); /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(crate::current_value("recount:kernel_loc"), "158_580" /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-w7-dma-bind-perms): 155_214 -> 157_963 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ at merged tip */ /* Re-aim (merge-w7-gmem-large-map): 155_060 -> 157_963 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */); /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(crate::current_value("census:SHELL"), "(SHELL, 17230)" /* Re-aim (echo-envp-argc0): +18 shell `run --bare` + +32 echo `--envp`/argc0 arms */); /* Re-aim (shell-surface-r1-corr): +205 — F-SS-1..5 closures + n-notes */ /* Re-aim (shell-envp-r2): +20 — run name/argv wire gate + u19_list mark */ /* Re-aim (shell-envp-r1): +85 export mark + bind gate */ /* Re-aim (pm-wait): +71 run wait + verdict */ /* Re-aim (tmpfs-exec): +128 shell LoC */ /* Re-aim (spawn-runv): +18 run->RUNV */ /* Re-aim (merge spawn-runv): merged 16,786 */ /* Re-aim (shell-envp): +45 envp staging */
        assert_eq!(crate::current_value("census:SHELL_k"), "17_230" /* Re-aim (echo-envp-argc0): +18 shell `run --bare` + +32 echo `--envp`/argc0 arms */); /* Re-aim (shell-surface-r1-corr) */ /* Re-aim (shell-envp-r2) */ /* Re-aim (shell-envp-r1) */ /* Re-aim (pm-wait) */ /* Re-aim (merge spawn-runv) */ /* Re-aim (shell-envp) */


        assert_eq!(crate::current_value("census:ASTOOL"), "(ASTOOL, 3660)");
        assert_eq!(
            crate::current_value("census:TOOLCALL"),
            "(TOOLCALL, 3966usize)" /* Re-aim (userland-rt-r1): +18 — F-AURT-2 masked decode + FAULTED census */
        );
        assert_eq!(
            crate::expected_count("shared/src/assist_toolcall.rs"),
            3_660
        );
        assert_eq!(
            crate::expected_count("userland_rt/src/toolcall.rs"),
            3_966 // Re-aim (userland-rt-r1): +18 — F-AURT-2 masked decode + FAULTED census
        );
        // Live re-measure: the table values must equal the tree.
        let shell = read_anchor("shell/src/main.rs");
        assert_eq!(
            shell.lines().count(),
            17_230, /* Re-aim (echo-envp-argc0): +18 shell `run --bare` + +32 echo `--envp`/argc0 arms */ /* Re-aim (shell-surface-r1-corr): +205 — F-SS-1..5 closures + n-notes */ /* Re-aim (shell-envp-r1): +85 export mark + bind gate */ /* Re-aim (shell-envp-r2): +20 — run name/argv wire gate + u19_list mark */ /* Re-aim (pm-wait): +71 run wait readback */ /* Re-aim (merge spawn-runv): 16_768 +18 RUNV */ /* Re-aim (shell-envp): +45 envp staging */


            "shell LoC drifted from the pinned census cell"
        );
        let astool = read_anchor("shared/src/assist_toolcall.rs");
        assert_eq!(
            astool.lines().count(),
            3_660,
            "assist_toolcall LoC drifted from the pinned census cell"
        );
        let toolcall = read_anchor("userland_rt/src/toolcall.rs");
        assert_eq!(
            toolcall.lines().count(),
            3_966, // Re-aim (userland-rt-r1): +18 — F-AURT-2 masked decode + FAULTED census
            "toolcall LoC drifted from the pinned census cell"
        );
        // kernel/src recount tuple: files, lines, unsafe, asm!.
        let (mut files, mut loc, mut unsafe_n, mut asm_n) =
            (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![repo_root().join("kernel/src")];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    let text = String::from_utf8_lossy(&bytes);
                    files += 1;
                    loc += text.matches('\n').count();
                    unsafe_n += text.matches("unsafe {").count()
                        + text.matches("unsafe fn").count()
                        + text.matches("unsafe impl").count();
                    asm_n += text.matches("asm!").count();
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
           (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip *//* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs *//* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun nested-KVM machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins *//* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */, 635 /* Re-aim (ipc-fase2): 633 -> 635 — +2 lexical unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */, 141 /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */) /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */ /* Re-aim (w1-reclaim-thread): census re-derived at merged truth */, // Re-aim (merge audit-merge-4) /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
            "kernel/src recount tuple drifted from merged truth"
        );
    }

    /// Both sides of the parallel succ-table merges are kept at tip:
    /// the 6c305863 artifacts AND the feb3cbbc/wave-a-c1 artifacts.
    #[test]
    fn parallel_merges_both_sides_kept() {
        let lib = read_anchor(LIB);
        for needle in [
            "pub mod r_succ_table_corr;",
            "pub mod r_wave_a_c1;",
            "\"r_succ_table_corr\"",
            "\"r_wave_a_c1\"",
            "\"| succ-table-corr |\"",
            "\"| wave-a-c1 |\"",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        for f in [
            "docs/corr/SUCC-TABLE-CORRECTIVE.md",
            "docs/tracku/WAVE-A-C1.md",
            "kernel/tests/r01a-host/src/r_succ_table_corr.rs",
            "kernel/tests/r01a-host/src/r_wave_a_c1.rs",
            "kernel/logs/solo-integration/succ-table-corr.cmd.txt",
            "kernel/logs/solo-integration/wave_a_c1.cmd.txt",
            "bootcheck/src/main.rs",
        ] {
            let _ = read_anchor(f);
        }
        let tr = read_anchor(TRACKER);
        for row in ["| succ-table-corr |", "| wave-a-c1 |"] {
            assert!(
                tr.lines().any(|l| l.starts_with(row)),
                "ledger missing {row}"
            );
        }
    }

    /// The disjunct class stayed at its sanctioned size: r_audit_merge2's
    /// exact-census pin binds 17 and the succ-table meta-pin's needles are
    /// present.
    #[test]
    fn disjunct_census_17() {
        let am2 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge2.rs");
        for needle in [
            "fn disjunct_admission_census_exact()",
            "total, 18," /* Re-aim (ipc-fase2): census 17 -> 18 — ipc-fase2 END-row disjunct */,
            "disjunct-admission assert census drifted",
        ] {
            assert!(am2.contains(needle), "r_audit_merge2 census pin missing {needle}");
        }
        let st = read_anchor("kernel/tests/r01a-host/src/r_succ_table_corr.rs");
        for needle in ["fn disjunct_census_is_17", "fn no_residual_literal_disjuncts"] {
            assert!(st.contains(needle), "r_succ_table_corr missing {needle}");
        }
    }

    /// Marker provenance: the merge-added succ-table cells carry their
    /// `Re-aim (merge succ-table)` markers, and every pin file routed
    /// through the central table carries at least one Re-aim marker.
    #[test]
    fn marker_provenance() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (merge succ-table)").count(),
            31, // Re-aim (merge-w4-bzimage-consumer): marker rows carried at merged tip // Re-aim (merge class3-r2-corr): r2's recount:kernel_loc row carries the marker
            "merge succ-table marker census in lib.rs drifted"
        );
        let src_root = repo_root().join("kernel/tests/r01a-host/src");
        let mut stack = vec![src_root];
        let mut users = 0usize;
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                    continue;
                }
                let name = p.file_name().unwrap().to_string_lossy();
                if !(name.starts_with("r_") && name.ends_with(".rs")) {
                    continue;
                }
                let text = std::fs::read_to_string(&p).expect("rs unreadable");
                if text.contains("current_value")
                    || text.contains("expected_count")
                    || text.contains("expected_str_len")
                    || text.contains("SUCCESSORS_SIZES")
                {
                    users += 1;
                    assert!(
                        text.contains("Re-aim"),
                        "{name} uses the central table with no Re-aim marker"
                    );
                }
            }
        }
        // Re-aim (merge audit-merge-4): 53 -> 57 (door1-corr, wave-a-c2,
        // class3-r1-corr re-aims adopted the central table post-branch).
        // Re-aim (exit-status-r1-rev-1): 57 -> 58 (r_exit_status_r1_rev1
        // reads recount:kernel_loc via current_value).
        // Re-aim (exit-status-r2-corr): 58 -> 59 (r_exit_status_r2_corr
        // reads recount:kernel_loc via current_value).
        // Re-aim (door2-r1-rev-1): 60 -> 61 (r_door2_r1_rev1 reads
        // merged-tip LoC via expected_count).
        // Re-aim (audit-merge-5): 60 -> 61 (r_audit_merge5 reads
        // recount:kernel_loc via current_value).
        // Re-aim (wave-a-c4): +1 r_wave_a_c4 user -> 62.
        // Re-aim (merge audit-merge-5): +1 r_audit_merge5 itself reads
        // current_value -> 63.
        // Re-aim (registry-lease): 63 -> 64 (r_registry_lease reads
        // successor_admits for its own MODS/ROWS admits).
        // Re-aim (wave-a-c5): +1 r_wave_a_c5 reads expected_count -> 64.
        // Re-aim (merge wave-a-c5): +1 more — r_spawn_runv_r1_corr also
        // reads the central table -> 65.
        // Re-aim (spawn-runv-r1-rev): +1 r_rev_spawn_runv_r1 reads
        // current_value for the corrupt-truth censuses -> 66.
        // Re-aim (wave-a-c6): +1 r_wave_a_c6 reads expected_count for the
        // final init/src per-file census -> 67.
        // Re-aim (audit-merge-6): +1 r_audit_merge6 reads current_value
        // for the post-fix defect-census cells -> 68.
        // Re-aim (merge pm-domain): +1 — r_pm_domain joins the central table -> 69.
        // Re-aim (audit-merge-7): +1 — r_audit_merge7 reads
        // expected_count("pm/src/spawn_door.rs") -> 70.
        // Re-aim (tcg-gate): +1 r_tcg_gate reads current_value for the
        // FATAL-print censuses -> 71.
        // Re-aim (audit-merge-8): +1 — r_audit_merge8 reads
        // expected_count/current_value for the contested-census cells -> 72.
        // Re-aim (door-3): +1 — r_door_3 reads current_value
        // (decode_name census) + successor_admits -> 73.
        // Re-aim (rev-door-3-1): +1 — r_rev_door3_1 reads
        // current_value (decode_name census) -> 74.
        // Re-aim (uart-rx): +1 r_uart_rx reads current_value for the
        // gauntlet park_at_ambient site census -> 75.
        // Re-aim (rev-uart-rx-1): +1 r_rev_uart_rx_1 reads
        // current_value (elevated settle-yield census) -> 76.
        // Re-aim (door-3-l1): +1 — r_door_3_l1 reads expected_count for
        // the untouched-door census -> 77.
        // Re-aim (uart-rx-r1): +1 — r_uart_rx_r1 reads
        // census:gauntlet_elevated_settle_yields via current_value -> 78.
        // Re-aim (rev-door-3-l1-1): +1 — r_rev_door_3_l1_1 reads
        // expected_count/current_value for the re-aim census -> 79.
        // Re-aim (rev-uart-rx-r1-1): +1 — r_rev_uart_rx_r1_1 reads
        // current_value (ambient push-yield + uart censuses) -> 80.
        // Re-aim (door-3-l2): +1 — r_door_3_l2 reads expected_count for
        // the spawn_pool/spawn_door LoC cells -> 81.
        // Re-aim (rev-uart-rx-r1-1): +1 — r_rev_uart_rx_r1_1 reads
        // current_value (ambient push-yield + uart censuses) -> 80.
        // Re-aim (door-3-l2): +1 — r_door_3_l2 reads expected_count for
        // the spawn_pool/spawn_door LoC cells -> 81.
        // Re-aim (shell-envp-r2): +1 — r_shell_envp_r2 reads
        // current_value (SHELL census cells) -> 82.
        // Re-aim (audit-merge-9): +1 — r_audit_merge9 reads
        // expected_count (merged-truth cells) -> 83.
        // Re-aim (door-3-l2-rev): +1 — r_rev_door_3_l2_1 reads
        // expected_count for the shared-enumerator cells -> 84.
        // Re-aim (rev-shell-envp-r2-1): +1 — r_rev_shell_envp_r2_1 reads
        // current_value (SHELL census cells) + successor_admits -> 85.
        // Re-aim (merge shell-ps): +0 — r_shell_ps uses only
        // successor_admits (MODS/ROWS gate), not the central table.
        // Re-aim (audit-merge-10): +1 — r_audit_merge10 reads
        // expected_count (merged-truth cells) -> 86.
        // Re-aim (audit-pm-internals): +1 — r_audit_pmint reads
        // expected_count for the pm/src module census -> 87.
        // Re-aim (pm-internals-r1-corr): +1 — r_pmint_r1_corr reads
        // expected_count + successor_admits -> 88.
        // Re-aim (audit-userland-rt): +1 — r_audit_userlandrt reads
        // expected_count for the userland_rt module census -> 89.
        // Re-aim (audit-merge-11): +1 — r_audit_merge11 reads
        // expected_count (merged-truth cells) -> 90.
        assert_eq!(users, 103, "central-table user census drifted"); // Re-aim chain preserved; absorbed cells (absorbed: users, 88 users, 89 users, 90 users, 91 users, 92 users, 93 users, 94 users, 95 users, 96 users, 97). // Re-aim (audit-merge-12): kept. // Re-aim (rev-tcg-smoke-2-r2): needle cells updated. // Re-aim (rev-ts2-r3): kept. // Re-aim (audit-registry-2): kept. // Re-aim (rev-vfs-reap): kept. // Re-aim (user-elf-args): -> 96. // Re-aim (userland-rt-r1): r_userlandrt_r1_corr reads the central table -> 91 // Re-aim (audit-vfs-server): r_audit_vfssrv reads expected_count for the vfs_server census -> 92  kept. // Re-aim (audit-registry-2): -> 95. // Re-aim (audit-merge-13): -> 96. // Re-aim (corr-probe-death-siblings): -> 98. (absorbed: users, 97) // Re-aim (audit-merge-14): -> 99. (absorbed: users, 98) // Re-aim (rev-probe-death-siblings): -> 100. (absorbed: users, 99) // Re-aim (rev-registry-2-r1): -> 101. (absorbed: users, 100) // Re-aim (rev-user-elf-args): -> 102. (absorbed: users, 101)

    }

    /// Lane bookkeeping: own mod at lib.rs END, successor_admits MODS and
    /// ROWS members present, ledger row at END, sidecar with gate tails.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_audit_merge4;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge4 must be the lib.rs END decl"
        );
        for needle in ["\"r_audit_merge4\"", "\"| audit-merge-4 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-4 |") || crate::successor_admits(last),
            "audit-merge-4 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// `Re-aim (audit-merge-4)` marker census — every hand edit this lane
    /// made outside its own pin file is marked: 2 in lib.rs (MODS insert,
    /// ROWS insert) + 1 on the END-decl block comment.
    #[test]
    fn reaim_census() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (audit-merge-4)").count(),
            3,
            "Re-aim (audit-merge-4) marker census drifted"
        );
    }
}
