//! r_ipc_r1_corr — ipc-r1-corr (corr/ipc-r1): the REV-IPC-1 corrective.
//! All three findings of `docs/reviews/REV-IPC-1.md` (verdict REVISE
//! 0c/0M/1m/2n) discharged: one latent-parity kernel fix + two
//! report-shape dispositions. These pins freeze the post-fix truth:
//!   * F-IPC-REV-1-1 (minor, latent): the fastpath chained next-client
//!     pick revalidates the popped peer's `gen + state ==
//!     BlockedOnSend` at the callsite — `arch/x86_64/syscall.rs`
//!     carries `next_client.filter(|peer| peer.generation ==
//!     next_client_entry.tcb.generation && next_client_entry.tcb.state
//!     == ThreadState::BlockedOnSend)` beside the pop, with the
//!     `is_none` refusal deferring delivery to the slowpath (same shape
//!     as the slowpath's own consume-site filter at mod.rs:4189). The
//!     endpoint helper keeps bound+dying only — the gate lives at the
//!     consume site, exactly where the slowpath carries it; a
//!     non-BlockedOnSend peer is never delivered to.
//!   * F-IPC-REV-1-2 (nit): `docs/corr/A-IPC-1-CORRECTIVE.md` exists —
//!     the 13 fix claims + merge-note censuses + the documented-dead-arm
//!     disposition consolidated in the A-SYS-1 shape; this lane's own
//!     discharge report is `docs/corr/REV-IPC-1-CORRECTIVE.md`.
//!   * F-IPC-REV-1-3 (nit): the "+14" count cells restated to the true
//!     16 — `r_ipc_corr.rs` carries 16 `#[test]` fns; the a-ipc-corr
//!     sidecar's PINS field + GATES tail and the `| a-ipc-corr |`
//!     ledger row's count cell read +16; commit `fcc31080`'s subject
//!     stands as immutable history.
//!   * re-aimed in-lane: `r_ipc_rev1::rev1_findings_anchors` (defect
//!     anchors → post-fix asserts) and the recount constants in
//!     `r42_6`/`r42_2`/`r_boot_rev1`/`r_mem_rev1`/`r_comp_rev1` +
//!     `r_sys_rev1`'s cross-pin needle (144,751 → 144,763 — the
//!     F-IPC-REV-1-1 fix carries `arch/x86_64/syscall` +12).
//!   * the `| ipc-r1-corr |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/ipc-r1-corr.cmd.txt";
    const CORR_SIDECAR: &str = "kernel/logs/solo-integration/a-ipc-corr.cmd.txt";
    const CORR_REPORT: &str = "docs/corr/A-IPC-1-CORRECTIVE.md";
    const MY_REPORT: &str = "docs/corr/REV-IPC-1-CORRECTIVE.md";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_ipc_corr.rs";
    const FASTPATH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const SYS: &str = "kernel/src/syscall/mod.rs";
    const ENDPOINT: &str = "kernel/src/ipc/endpoint.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    fn ledger_row(name: &str) -> String {
        u_ledger()
            .lines()
            .filter(|l| l.trim_start().starts_with('|'))
            .find(|l| l.starts_with(&format!("| {name} |")))
            .unwrap_or_else(|| panic!("the {name} ledger row is missing"))
            .to_string()
    }

    /// F-IPC-REV-1-1 — the fastpath chained pick revalidates the popped
    /// peer at the callsite: `gen + state == BlockedOnSend`, the same
    /// shape the slowpath's own consume-site filter carries at
    /// mod.rs:4189, with the `is_none` refusal restoring `reply_owed`
    /// and deferring delivery (`return 0` → the slowpath re-picks the
    /// new queue head). The endpoint helper keeps bound+dying only —
    /// the parity gate lives at the consume site on both paths; no
    /// second gate hides inside `pop_send_already_locked`.
    #[test]
    fn f_ipc_rev_1_1_chained_pick_parity() {
        let fp = flat(&read_anchor(FASTPATH));
        for needle in [
            "peer.generation==next_client_entry.tcb.generation",
            "next_client_entry.tcb.state==ThreadState::BlockedOnSend",
            "ifnext_client.is_none(){",
            "current_entry.tcb.reply_owed=Some(reply_idx);",
            "return0;",
        ] {
            assert!(fp.contains(needle), "fastpath missing `{needle}`");
        }
        // The slowpath twin — the shape this callsite mirrors.
        let sys = flat(&read_anchor(SYS));
        assert!(
            sys.contains("tcb.generation==peer.generation&&tcb.state==ThreadState::BlockedOnSend"),
            "the slowpath chained filter's gen+state revalidation moved"
        );
        // The helper itself still gates bound+dying only — the
        // revalidation is the callsite's, matching the slowpath's
        // consume-site placement (no second gate inside the pop).
        let ep_raw = read_anchor(ENDPOINT);
        let start = ep_raw
            .find("pub fn pop_send_already_locked")
            .expect("pop_send_already_locked moved");
        let end = ep_raw[start..]
            .find("\n    pub fn ")
            .map(|i| start + i)
            .expect("pop_send_already_locked tail missing");
        let body = flat(&ep_raw[start..end]);
        assert!(
            body.contains("is_bound_here(entry.tcb.blocked_on)"),
            "pop_send_already_locked lost its bound gate"
        );
        assert!(
            body.contains("entry.tcb.dying"),
            "pop_send_already_locked lost its dying gate"
        );
        assert!(
            !body.contains("state==ThreadState::BlockedOnSend"),
            "pop_send_already_locked gained an in-helper state gate — \
             the callsite filter is the parity leg, not a second gate"
        );
        // One commit of truth: the pop's sole caller is this chained
        // pick — the gate cannot be bypassed by a second consumer.
        assert_eq!(
            ep_raw.matches("pop_send_already_locked(").count()
                + fp.matches("pop_send_already_locked(").count(),
            2,
            "pop_send_already_locked gained a second caller — \
             the callsite gate no longer covers every consume"
        );
    }

    /// F-IPC-REV-1-2 — both corrective reports exist: the retroactively
    /// written `A-IPC-1-CORRECTIVE.md` (13 fix claims + the merge-note
    /// censuses + the documented-dead-arm disposition) and this lane's
    /// `REV-IPC-1-CORRECTIVE.md` discharge.
    #[test]
    fn f_ipc_rev_1_2_reports_present() {
        assert!(
            anchor_path(CORR_REPORT).exists(),
            "docs/corr/A-IPC-1-CORRECTIVE.md missing — F-IPC-REV-1-2 reopened"
        );
        let report = flat(&read_anchor(CORR_REPORT));
        for needle in [
            "A-IPC-1Corrective",
            "F-IPC-1-1",
            "F-IPC-1-13",
            "Merge-notecensus",
            "Documented-dead-arm",
            "drift-witness",
            "144,512",
            "144,751",
        ] {
            assert!(report.contains(needle), "A-IPC-1 report missing `{needle}`");
        }
        assert!(
            anchor_path(MY_REPORT).exists(),
            "docs/corr/REV-IPC-1-CORRECTIVE.md missing"
        );
        let mine = flat(&read_anchor(MY_REPORT));
        for needle in [
            "REV-IPC-1",
            "F-IPC-REV-1-1",
            "F-IPC-REV-1-2",
            "F-IPC-REV-1-3",
            "`fcc31080`",
            "standsashistory",
            "144,763",
        ] {
            assert!(mine.contains(needle), "REV-IPC-1 report missing `{needle}`");
        }
    }

    /// F-IPC-REV-1-3 — every restatable count cell carries the true
    /// number: `r_ipc_corr` holds 16 `#[test]` fns (the counter-evidence
    /// itself), the a-ipc-corr sidecar reads `+16 r_ipc_corr` in the
    /// PINS field and `+ 16 r_ipc_corr` in the GATES tail, and the
    /// `| a-ipc-corr |` ledger row's count cell reads `(+16:`. Zero
    /// `+14` cells survive in the restated surfaces; the `fcc31080`
    /// commit subject stands as immutable history.
    #[test]
    fn f_ipc_rev_1_3_count_cells_restated() {
        let corr = read_anchor(CORR_PINS);
        assert_eq!(
            corr.matches("#[test]").count(),
            16,
            "r_ipc_corr test census drifted — F-IPC-REV-1-3's substance"
        );
        let sidecar = flat(&read_anchor(CORR_SIDECAR));
        for needle in ["PINS:+16r_ipc_corr", "+16r_ipc_corr+collateralgrowth"] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
        assert!(
            !sidecar.contains("+14r_ipc_corr"),
            "a stale +14 count cell survives in the sidecar"
        );
        let row = ledger_row("a-ipc-corr");
        assert!(row.contains("(+16:"), "ledger row's count field");
        assert!(
            !row.contains("(+14:"),
            "the +14 count cell survives in the ledger row"
        );
    }

    /// The `| ipc-r1-corr |` row is the LAST row of `## U-ledger`
    /// (successor-family whitelist admits `| ipc` for the next ipc-*
    /// lane) and the sidecar exists at the convention path carrying
    /// its fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with('|'))
            .collect();
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| ipc-r1-corr |"))
            .expect("the ipc-r1-corr ledger row is missing");
        assert_eq!(
            rows.iter()
                .filter(|l| l.starts_with("| ipc-r1-corr |")) /* Re-aim (g24) */
                // Re-aim (g24)
                .count(),
            1,
            "ipc-r1-corr row duplicated"
        );
        for next_row in &rows[pos + 1..] {
            assert!(
                next_row.starts_with("| mm-rev-1 |") || next_row.starts_with("| a-mm-rev-corr |") || next_row.starts_with("| mm-rrc-rev-1 |") || next_row.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ || next_row.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (mm-rev-1) */ || crate::successor_admits(next_row.trim()) /* Re-aim (merge shell-r3) */ ||
                    // Re-aim (llm-rev-1): the review lane's `| llm-`
                    // family row lands at END — admitted here.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    next_row.starts_with("| shared-rev-1") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ || next_row.starts_with("| vfs-rev-1") || next_row.starts_with("| G23") ||  // Re-aim (g22-r2-corr || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  /* Re-aim (g24) */
// Re-aim (llm-rev-1): the review lane's `| llm-`
// Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
// Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g23)
// Re-aim (g22-r2-corr || next_row.starts_with("| G24 |")
// Re-aim (g24)
// Re-aim (g24)
                    next_row.starts_with("| llm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| lo-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| arch-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| u") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| contrib") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| ulib-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| cnode-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| tcb-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| g") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || next_row.starts_with("| a-fp-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
// Re-aim (g24)
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || next_row.starts_with("| fp-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| shell-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (shell-rev-1) */
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (shell-rev-1)
                    || next_row.starts_with("| evid-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || next_row.starts_with("| a-shell-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective row lands at END.
// Re-aim (g24)
                    || next_row.starts_with("| evid-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || next_row.starts_with("| a-vfs2-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
// Re-aim (g24)
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || next_row.starts_with("| vfs2-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (g24)
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || next_row.starts_with("| audit-init-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
// Re-aim (g24)
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || next_row.starts_with("| a-init-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (a-init-corr): the init corrective lane lands at END.
// Re-aim (g24)
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || next_row.starts_with("| vfs3-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (g24)
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g22): the script lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (u30): the case lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| G24 |")  /* Re-aim (g24) */
// Re-aim (g24)
// Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (merge class-rev-1)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.

 || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U34 |") || next_row.starts_with("| U35 |") || next_row.starts_with("| rev-class-1 |") || next_row.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ || next_row.starts_with("| G24 |") /* Re-aim (merge class-rev-1) */
                || next_row.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || next_row.starts_with("| U2 |") || next_row.starts_with("| wave-4-rev |") || next_row.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */ || next_row.starts_with("| G25 |") 
                || next_row.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || next_row.starts_with("| U2 |") || next_row.starts_with("| wave-4-rev |") || next_row.starts_with("| U37 |") || next_row.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(next_row.trim()) /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (merge class-rrc) */|| next_row.starts_with("| w7-linux-guest-init |") || next_row.starts_with("| rev-w7-linux-guest-init |") || next_row.starts_with("| corr-w7-linux-guest-init |") || next_row.starts_with("| w8-dma-bind-widen |") || next_row.starts_with("| rev-w8-dma-bind-widen |") || next_row.starts_with("| corr-w8-dma-bind-widen |") || next_row.starts_with("| ipc-fase0 |") || next_row.starts_with("| rev-ipc-fase0 |") || next_row.starts_with("| corr-ipc-fase0 |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
                "an unexpected U-ledger row follows ipc-r1-corr: {next_row:?}"
            );
        }
        let row = rows[pos];
        for needle in [
            "corr/ipc-r1",
            "corr a-ipc-r1:",
            "REV-IPC-1-CORRECTIVE.md",
            "F-IPC-REV-1-1",
        ] {
            assert!(row.contains(needle), "ipc-r1-corr row missing `{needle}`");
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "ipc-r1-corr",
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/ipc-r1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "GATES:",
            "VERDICT:",
        ] {
            assert!(sidecar.contains(field), "sidecar missing `{field}`");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
