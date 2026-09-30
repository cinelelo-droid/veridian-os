//! r_audit_merge5 — lane audit-merge-5 (audit/merge-5): the
//! first-parent merge-fidelity audit over `7b45894b..e8d9427a`
//! (sixteen merges: 00121555, e66acab9, e1bc69a6, ee1cbf3a,
//! 869172d9, a672c18a, cb3b918c, b068e365, e5caf57e, 9f41da74,
//! 4959f10b, 4a6b6d32, 93d55d66, deff71b2, 36dde31d, e8d9427a —
//! plus seven paired single-parent re-aim commits: bbc9a93d,
//! 65bf5966, e8b13956, ebc56ac6, 1ae266d1, 980f3c9f, 7a5712d4).
//! Zero chain-internal merges in the window.
//!
//!   * Result: all sixteen clean — zero file drops, zero unmarked
//!     dropped line-texts on either side of any merge. The window's
//!     `--ours` merge (b068e365, 117 pin files resolved to P1, 3
//!     docs/manifest to P2) dropped only stale lane-side census
//!     literals; the paired re-aim 65bf5966 re-derived all of them
//!     at merged truth and restored the P1-side manifest/doc rows.
//!     The 93d55d66 manifest =>P1 resolve dropped twelve BOOTCHECK_*
//!     slot lines — restored verbatim by 1ae266d1's rebake.
//!   * Census arithmetic verified: u64::MAX 1197 -> 1199 -> 1216 ->
//!     1219; recount:kernel_loc 149_165 -> 149_448 -> 149_520 -> 149_582 (post-audit merge).
//!   * Marker discipline: `Re-aim (merge <lane>)` throughout; two
//!     compound markers recorded as nits (F-AM5-2). One convergent-
//!     resolve nit on the F-AM4-1 pattern (F-AM5-1).
//!   * `| audit-merge-5 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-5.cmd.txt` holds
//!     the verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-5.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REPORT: &str = "docs/reviews/AUDIT-MERGE-5.md";

    /// The audit's own result table — every first-parent merge id and
    /// the census totals bound as report literals so the row set cannot
    /// be trimmed or the verdict softened.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(REPORT);
        for needle in [
            "00121555", "e66acab9", "e1bc69a6", "ee1cbf3a",
            "869172d9", "a672c18a", "cb3b918c", "b068e365",
            "e5caf57e", "9f41da74", "4959f10b", "4a6b6d32",
            "93d55d66", "deff71b2", "36dde31d", "e8d9427a",
            // paired re-aim commits
            "bbc9a93d", "65bf5966", "e8b13956", "ebc56ac6",
            "1ae266d1", "980f3c9f", "7a5712d4",
            "0c/0M/0m/2n", "F-AM5-1", "F-AM5-2",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-5.md missing {needle}");
        }
        // Sixteen merge rows in the verdict table (paired re-aim commits
        // carry non-merge second cells and are excluded).
        let rows = r
            .lines()
            .filter(|l| l.starts_with("| "))
            .filter(|l| {
                let mut cells = l.split('|');
                let sha_ok = cells.nth(1).is_some_and(|c| {
                    let c = c.trim();
                    c.len() == 8 && c.chars().all(|ch| ch.is_ascii_hexdigit())
                });
                sha_ok && !l.contains("(paired re-aim")
            })
            .count();
        assert_eq!(rows, 16, "first-parent verdict-table row count drifted");
    }

    /// The exit-status chain `--ours` merge left no clobbered pin file:
    /// all six lane pin files exist, every one is declared in lib.rs and
    /// admitted in MODS, and the four task-flagged files are present.
    #[test]
    fn ours_merge_pins_intact() {
        let lib = read_anchor(LIB);
        for f in [
            "r_exit_status1.rs",
            "r_exit_status_r1_corr.rs",
            "r_exit_status_rev1.rs",
            "r_exit_status_r1_rev1.rs",
            "r_exit_status_r2_corr.rs",
            "r_exit_status_r2_rev1.rs",
        ] {
            let path = format!("kernel/tests/r01a-host/src/{f}");
            let _ = read_anchor(&path);
            let decl = format!("pub mod {};", f.trim_end_matches(".rs"));
            assert!(lib.contains(&decl), "lib.rs missing {decl}");
            let admit = format!("\"{}\"", f.trim_end_matches(".rs"));
            assert!(lib.contains(&admit), "MODS missing {admit}");
        }
        // The r2 pins are byte-identical to their lane tips — verified in
        // the audit; pin the marker-bearing provenance instead.
        let r1_rev = read_anchor("kernel/tests/r01a-host/src/r_exit_status_r1_rev1.rs");
        assert!(
            r1_rev.contains("Re-aim (merge exit-status-r1)"),
            "r_exit_status_r1_rev1 lost its merge re-aim markers"
        );
        let rev1 = read_anchor("kernel/tests/r01a-host/src/r_exit_status_rev1.rs");
        assert!(
            rev1.contains("Re-aim (merge exit-status-1)"),
            "r_exit_status_rev1 lost its merge re-aim markers"
        );
    }

    /// Census arithmetic the window reported: the u64::MAX SCOPE hops
    /// 1197 -> 1199 -> 1216 -> 1219 and the kernel_loc hops 149_165 ->
    /// 149_448 -> 149_520 — pinned so a stale cell fails loudly.
    #[test]
    fn census_arithmetic() {
        let ca2 = read_anchor("kernel/tests/r01a-host/src/r_class_audit2.rs");
        for needle in [
            "1196 -> 1197",   // merge shellverbs-1
            "1197 -> 1199",   // merge exit-status-1 (+2 sentinels)
            "1197 -> 1214",   // wave-a-c3 lane side (gauntlet move)
            "1216",           // merge wave-a-c3 fused value
            "1219",           // merge door2-r1 (+3)
        ] {
            assert!(ca2.contains(needle), "u64::MAX hop {needle} missing");
        }
        // Re-aim (merge class3-r3-corr): class3-r3 landed +62 between audit
        // base and merge — tip truth is 149_631. /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */
       assert_eq!(crate::current_value("recount:kernel_loc"), "158_580" /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-w7-iommu-multi-device): live recount at merged tip — A-D1-11 legs fused */ /* Re-aim (merge-w7-dma-bind-perms): 155_214 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ at merged tip */ /* Re-aim (merge-w7-gmem-large-map): 155_060 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */); /* Re-aim (w1-reclaim-thread) */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(crate::current_value("recount:kernel_loc"), "158_580" /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-w7-dma-bind-perms): 155_214 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ at merged tip */ /* Re-aim (merge-w7-gmem-large-map): 155_060 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */); /* Re-aim (w1-reclaim-thread) */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(crate::current_value("recount:kernel_loc"), "158_580" /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): live recount needle */ /* Re-aim (merge-w7-dma-bind-perms): 155_214 -> 155_401 at merged tip */ /* Re-aim (merge-w7-gmem-large-map): 155_060 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */); /* Re-aim (w1-reclaim-thread) */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(crate::current_value("recount:kernel_loc"), "158_580" /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): live recount needle */ /* Re-aim (merge-w7-dma-bind-perms): 155_214 -> 155_401 at merged tip */ /* Re-aim (merge-w7-gmem-large-map): 155_060 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */); /* Re-aim (w1-reclaim-thread) */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
       assert_eq!(crate::current_value("recount:kernel_loc"), "158_580" /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-w7-iommu-multi-device): live recount at merged tip — A-D1-11 legs fused */ /* Re-aim (merge-w7-dma-bind-perms): 155_214 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ at merged tip */ /* Re-aim (merge-w7-gmem-large-map): 155_060 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */); /* Re-aim (w1-reclaim-thread) */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(crate::current_value("recount:kernel_loc"), "158_580" /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-w7-dma-bind-perms): 155_214 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ at merged tip */ /* Re-aim (merge-w7-gmem-large-map): 155_060 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */); /* Re-aim (w1-reclaim-thread) */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(crate::current_value("recount:kernel_loc"), "158_580" /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): live recount needle */ /* Re-aim (merge-w7-dma-bind-perms): 155_214 -> 155_401 at merged tip */ /* Re-aim (merge-w7-gmem-large-map): 155_060 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */); /* Re-aim (w1-reclaim-thread) */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(crate::current_value("recount:kernel_loc"), "158_580" /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): live recount needle */ /* Re-aim (merge-w7-dma-bind-perms): 155_214 -> 155_401 at merged tip */ /* Re-aim (merge-w7-gmem-large-map): 155_060 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */); /* Re-aim (w1-reclaim-thread) */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        assert_eq!(crate::current_value("recount:kernel_loc"), "158_580" /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-w7-iommu-multi-device): live recount at merged tip — A-D1-11 legs fused */ /* Re-aim (merge-w7-dma-bind-perms): 155_214 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ at merged tip */ /* Re-aim (merge-w7-gmem-large-map): 155_060 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */); /* Re-aim (w1-reclaim-thread) */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(crate::current_value("recount:kernel_loc"), "158_580" /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-w7-dma-bind-perms): 155_214 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ at merged tip */ /* Re-aim (merge-w7-gmem-large-map): 155_060 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */); /* Re-aim (w1-reclaim-thread) */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(crate::current_value("recount:kernel_loc"), "158_580" /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-w7-dma-bind-perms): 155_214 -> 157_963 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ at merged tip */ /* Re-aim (merge-w7-gmem-large-map): 155_060 -> 157_963 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */); /* Re-aim (w1-reclaim-thread) */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(crate::current_value("recount:kernel_loc"), "158_580" /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-w7-dma-bind-perms): 155_214 -> 157_963 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ at merged tip */ /* Re-aim (merge-w7-gmem-large-map): 155_060 -> 157_963 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */); /* Re-aim (w1-reclaim-thread) */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        let r14 = read_anchor("docs/ring0/R0_14_TCB_STATEMENT.md");
        for needle in [
            "**151,585**", /* Re-aim (w2-sharedframe-d1): total cell re-based — 150,618 -> 151,585 (+967) */ // Re-aim (w1-reclaim-thread): total cell re-based // Re-aim (cnode-gates-d1): total cell re-based // Re-aim (corr-registry-2-r1): 149,631 -> 149,637 (+6 — F-ARG2-1)
            "**150,618**",
            "**151,270**", // Re-aim (w1-reclaim-thread): total cell re-based // Re-aim (cnode-gates-d1): total cell re-based // Re-aim (corr-registry-2-r1): 149,631 -> 149,637 (+6 — F-ARG2-1)
            "149,294 -> 149,448",
            "149,448 -> 149,520",
            "149,520 -> 149,582",
            "149,582 -> 149,631", // Re-aim (cnode-gates-d1): +49 d-CG-1 hop
            "149,631 -> 149,637", // Re-aim (corr-registry-2-r1): +6 F-ARG2-1 hop
        ] {
            assert!(r14.contains(needle), "R0_14 missing hop {needle}");
        }
    }

    /// The 93d55d66 manifest =>P1 resolve dropped the BOOTCHECK_* slot
    /// block; 1ae266d1's rebake restored it — pin the slots present.
    #[test]
    fn manifest_slots_restored() {
        let m = read_anchor("conformance/abi-freeze-1.0.manifest.txt");
        for needle in [
            "BOOTCHECK_IOPORT_SLOT",
            "BOOTCHECK_INTERRUPT_SLOT",
            "BOOTCHECK_MMIO_RESERVED_SLOT",
            "BOOTCHECK_FRAME_UNTYPED_SLOT",
            "BOOTCHECK_POLICY_SLOT",
            "BOOTCHECK_RX_TWIN_TCB_SLOT",
            "BOOTCHECK_WORKER_TWIN_TCB_SLOT",
            "BOOTCHECK_INV_SCRATCH_SLOT",
            "BOOTCHECK_PROBE_SCRATCH_SLOT",
            "BOOTCHECK_READY_SLOT",
            "BOOTCHECK_R01B3_MODE_SLOT",
            // restored P1-side block from the b068e365 =>P2 resolve
            "BOUND_INTERRUPTS_MAX",
            "ORPHANED_MSI_ROUTES",
            "SYS_TCB_EXIT_STATUS",
        ] {
            assert!(m.contains(needle), "manifest missing {needle}");
        }
        // §13 ABI doc keeps the class2-r3-corr row the =>P2 resolve dropped.
        let abi_doc = read_anchor("docs/ring0/ABI-FREEZE-1.0.md");
        assert!(
            abi_doc.contains("class2-r3-corr"),
            "ABI-FREEZE-1.0.md lost the class2-r3-corr row"
        );
    }

    /// Every lane in the window landed its artifacts and its ledger row.
    #[test]
    fn lane_artifacts_present() {
        for f in [
            "docs/reviews/REVIEW-CLASS3.md",
            "docs/reviews/REVIEW-EXIT-STATUS-1.md",
            "docs/corr/DOOR1-CORRECTIVE.md",
            "docs/tracku/WAVE-A-C2.md",
            "docs/corr/CLASS3-R1-CORRECTIVE.md",
            "docs/reviews/REVIEW-CLASS3-R1.md",
            "docs/corr/DOOR2-CORRECTIVE.md",
            "docs/corr/EXIT-STATUS-R1-CORRECTIVE.md",
            "docs/ring0/decisions/ADR-0013-EXIT-STATUS-CHANNEL.md",
            "docs/reviews/REVIEW-EXIT-STATUS-R1.md",
            "docs/reviews/REVIEW-DOOR2.md",
            "docs/corr/CLASS3-R2-CORRECTIVE.md",
            "docs/corr/EXIT-STATUS-R2-CORRECTIVE.md",
            "docs/tracku/WAVE-A-C3.md",
            "docs/corr/DOOR2-R1-CORRECTIVE.md",
            "docs/reviews/REVIEW-CLASS3-R2.md",
            "docs/reviews/REVIEW-EXIT-STATUS-R2.md",
        ] {
            let _ = read_anchor(f);
        }
        let tr = read_anchor(TRACKER);
        for row in [
            "| class3-rev-1 |",
            "| exit-status-rev-1 |",
            "| door1-corr |",
            "| wave-a-c2 |",
            "| class3-r1-corr |",
            "| audit-merge-4 |",
            "| class3-r1-rev-1 |",
            "| door2-corr |",
            "| exit-status-1 |",
            "| exit-status-r1-corr |",
            "| exit-status-r1-rev-1 |",
            "| door2-rev-1 |",
            "| class3-r2-corr |",
            "| exit-status-r2-corr |",
            "| wave-a-c3 |",
            "| door2-r1-corr |",
            "| class3-r2-rev-1 |",
            "| exit-status-r2-rev-1 |",
       ] {
            assert!(
                tr.lines().any(|l| l.starts_with(row)),
                "ledger missing {row}"
            );
        }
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
            last_mod.trim() == "pub mod r_audit_merge5;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge5 must be the lib.rs END decl"
        );
        for needle in ["\"r_audit_merge5\"", "\"| audit-merge-5 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-5 |") || crate::successor_admits(last),
            "audit-merge-5 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// `Re-aim (audit-merge-5)` marker census — every hand edit this lane
    /// made outside its own pin file is marked: 2 in lib.rs (MODS insert,
    /// ROWS insert) + 1 on the END-decl block comment.
    #[test]
    fn reaim_census() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (audit-merge-5)").count(),
            3,
            "Re-aim (audit-merge-5) marker census drifted"
        );
    }
}
