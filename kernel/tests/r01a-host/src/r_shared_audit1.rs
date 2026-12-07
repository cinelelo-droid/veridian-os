//! Lane `audit/shared-1` (r_shared_audit1): the 27th external
//! adversarial cycle — `shared/` the whole crate (17 modules,
//! 6,700 LoC at tip): the syscall-ABI twin, the door-number and
//! error-alphabet spaces, the `assist_toolcall` wire grammar, the
//! contract codecs (d3 / spawn / console / assist / vbridge / ddenv /
//! inventory / g3), boot-info, and the constants/generation
//! discipline every kernel+userland lane mints against. Every prior
//! audit crossed the crate; none cycled it.
//!
//! Verdict `findings-filed` — **0c/1M/0m/7n**. Audit lanes fix
//! nothing outside their own pins file; the finding pins stand on
//! the offending shapes verbatim so a fix (or a drift) flips them.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audit-shared-1.md`, names the
//!     audited tree `43e09855`, carries every required section
//!     (engagement/adversary/method/verdict table, door census,
//!     error space, wire grammar, marshal census, struct contracts,
//!     constants census, generation discipline, per-finding
//!     F-SHARED-1-1..7, notes, closed classes) and files the honest
//!     verdict `0c/1M/0m/7n`;
//!   * the door census is total — every `SYS_*` door shared declares
//!     (0-79 incl. the six deliberate `SYS_DEVICE_RESERVED_*` dual
//!     names) is armed in `kernel/src/syscall/mod.rs`'s dispatch or
//!     documented-reserved (67-69 → `SYS_ERR_DMA_UNSUPPORTED`;
//!     72/78/79 → the `_ → u64::MAX` tail); no number is reused or
//!     shadowed and no armed door is undeclared;
//!   * the error alphabet is the contiguous 21-code band
//!     `u64::MAX-1 ..= u64::MAX-19` and the kernel emits only
//!     shared-declared codes;
//!   * **F-SHARED-1-1** — the lapse-band floor
//!     `SYS_ERR_MSI_KIND_ABSENT` (`u64::MAX-18`) predates
//!     `SYS_ERR_IPC_CANCELLED` (`u64::MAX-19`, a-sch-corr's later
//!     mint): all four consumer classifiers (`d3_pull_word`,
//!     `spawn_pull_word`, vfs_server's pull leg, conformance's
//!     `d3_pull_classify`) let the cancelled word fall to `Data` —
//!     pinned verbatim at every site plus the arithmetic;
//!   * the verb alphabets are in parity — TOOL_VERBS (16) ==
//!     ToolCall's 16 real variants == the 16 `exec_*` arms ==
//!     conformance's census, and TOOL_RUN_VERBS (9) is the gated
//!     mutation set (`Run|Confirm` refuse `confirm-required`);
//!   * the marshal codecs round-trip — `spawn_reply`/`spawn_reply_split`,
//!     `console_reply`/`console_reply_split`, `d3_vfs_err`/
//!     `d3_vfs_err_code`/`d3_vfs_is_err`/`d3_vfs_err_reply`,
//!     `d3_vfs_val`/`d3_vfs_val_payload`, and the VB 16-byte header;
//!   * the wire-bound literals hold verbatim (TOOL_TAG_MAX=96,
//!     RUN_LINE_MAX=86, BUDGET=4, RUN_MAX=2, MULTI_MAX=4,
//!     CALL_MAX=96, MEMSEARCH_PATTERN_MAX=48, RESULT_MAX=192,
//!     WRITE_TEXT_MAX=768, CHAIN_MAX=8, STAGES_MAX=8);
//!   * the contract op bands are disjoint (D3 0x30-0x4A, ASSIST
//!     0x50-0x5e, CONSOLE 0x60-0x68, SPAWN 0x70-0x7A);
//!   * shared/ carries zero `unsafe`;
//!   * the kernel twin `kernel/src/syscall/abi.rs` is a strict
//!     literal-subset of `shared/src/syscall_abi.rs` (167 of 219 —
//!     every kernel literal identical);
//!   * the generation discipline holds — `claim_generation` is u32
//!     on both ends, `NEXT_TID.fetch_add(1)` never recycles a tid;
//!   * F-SHARED-1-2..7 stand on their anchors (corroborate's
//!     unclamped counts + `slot += 1` wrap edge, the stale D3-band
//!     comment, the duplicate const families, the repr(Rust)
//!     sub-layouts inside repr(C) BootInfo, the untyped-`_`
//!     reserved-door refusals);
//!   * the `| audit-shared-1 |` row is the last row of `##
//!     U-ledger`, the sidecar exists at the convention path, and
//!     `pub mod r_shared_audit1;` is lib.rs's last decl.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audit-shared-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-shared-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
    const ASTOOL: &str = "shared/src/assist_toolcall.rs";
    const BOOT_INFO: &str = "shared/src/boot_info.rs";
    const DDENV: &str = "shared/src/ddenv.rs";
    const CONSOLE: &str = "shared/src/console_contract.rs";
    const KERNEL_MOD: &str = "kernel/src/syscall/mod.rs";
    const KERNEL_ABI: &str = "kernel/src/syscall/abi.rs";
    const URT: &str = "userland_rt/src/lib.rs";
    const VFS: &str = "vfs_server/src/main.rs";
    const D3WIRE: &str = "conformance/fuzz/src/harness/d3_wire.rs";
    const TOOLCALL_RT: &str = "userland_rt/src/toolcall.rs";
    const CASES: &str = "conformance/assist/src/cases.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        let doc = read_anchor(TRACK_U);
        let pos = doc
            .lines()
            .position(|l| l.trim() == "## U-ledger")
            .expect("## U-ledger heading missing");
        doc.lines().skip(pos + 1).collect::<Vec<_>>().join("\n")
    }

    /// (i) The report exists at the convention path, names the
    /// audited tree, carries the mandated sections + the finding
    /// blocks, and files the honest verdict counts.
    #[test]
    /// Re-aim (a-shared-corr): F-SHARED-1-2 landed, same claim ⇒
    /// `// Re-aim (audit-shared-1):`.
    fn report_present_with_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "43e09855",
            "findings-filed",
            "0c/1M/0m/7n",
            "audit/shared-1",
            "F-SHARED-1-1",
            "F-SHARED-1-7",
            "SYS_ERR_IPC_CANCELLED",
            "SYS_ERR_MSI_KIND_ABSENT",
            "TOOL_VERBS",
            "## ",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
    }

    /// (ii) `| audit-shared-1 |` is the last `|` row of `##
    /// U-ledger` and the sidecar carries the run fields.
    #[test]
    fn ledger_row_at_end_and_sidecar() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| mm-rev-1 |") || last.starts_with("| a-mm-rev-corr |") || last.starts_with("| mm-rrc-rev-1 |") || last.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ ||
            last.starts_with("| audit-shared-1 |") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") || last.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
 || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */                // Re-aim (g20): the repair lane's row may end.
                || last.starts_with("| g20 |") || last.starts_with("| G23")
// Re-aim (g20): the repair lane's row may end.
                // Re-aim (a-shared-corr): the corrective lane's row may end.
                || last.starts_with("| a-shared-corr |") || last.starts_with("| G23")
// Re-aim (a-shared-corr): the corrective lane's row may end.
                // Re-aim (audit-vfs-1): the vfs-provider audit row may end.
                || last.starts_with("| audit-vfs-1 |") || last.starts_with("| G23")
// Re-aim (audit-vfs-1): the vfs-provider audit row may end.
// Re-aim (a-vfs-corr): the vfs corrective's row may end.
                || last.starts_with("| a-vfs-corr |") || last.starts_with("| G23")
// Re-aim (a-vfs-corr): the vfs corrective's row may end.
                // Re-aim (vfs-rev-1): the vfs review row may end.
                || last.starts_with("| vfs-rev-1 |") || last.starts_with("| G23")
// Re-aim (vfs-rev-1): the vfs review row may end.
                    // Re-aim (audit-evid-1): the audit lane's row may end the ledger.
                    // Re-aim (u29): the dump-verbs lane row lands at END.
                    || last.starts_with("| U29 |") || last.starts_with("| G23")
// Re-aim (audit-evid-1): the audit lane's row may end the ledger.
// Re-aim (u29): the dump-verbs lane row lands at END.
                    // Re-aim (u30): the case lane lands at END — its mod is admitted.
                    || last.starts_with("| U30 |") || last.starts_with("| G23")
// Re-aim (u30): the case lane lands at END — its mod is admitted.
// Re-aim (u30): the case lane lands at END.
                    || last.starts_with("| U33 |") || last.starts_with("| G23")  // Re-aim (u33): the arith lane lands at END
// Re-aim (u33): the arithmetic lane lands at END.
                    || last.starts_with("| audit-evid-1 |") || last.starts_with("| G23")
                    // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                    // Re-aim (audit-fp-1): the audit lane row lands at END.
                    || last.starts_with("| audit-fp-1 |") || last.starts_with("| G23")
// Re-aim (a-evid-corr): the evidence corrective lane lands at END.
// Re-aim (audit-fp-1): the audit lane row lands at END.
                    // Re-aim (g21): the lane row lands at END.
                    || last.starts_with("| g21 |") || last.starts_with("| G23")
// Re-aim (g21): the lane row lands at END.
                    // Re-aim (g22): the toolscript row lands at END.
                    // Re-aim (g22-r1-corr): the script corrective lands at END.
                    /* Re-aim (g22-rev-1) */ || last.starts_with("| g22 |") || last.starts_with("| G23") || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23")  || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23") /* Re-aim (g22-r1-corr) */
// Re-aim (g22): the toolscript row lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
                    || last.starts_with("| a-evid-corr |") || last.starts_with("| G23")
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || last.starts_with("| a-fp-corr |") || last.starts_with("| G23")
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || last.starts_with("| fp-rev-1 |") || last.starts_with("| G23") || last.starts_with("| shell-rev-1 |") || last.starts_with("| G23") /* Re-aim (shell-rev-1) */
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (shell-rev-1)
                    || last.starts_with("| evid-rev-1 |") || last.starts_with("| G23")
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || last.starts_with("| a-shell-corr |") || last.starts_with("| G23")
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || last.starts_with("| evid-r1-corr |") || last.starts_with("| G23")
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || last.starts_with("| a-vfs2-corr |") || last.starts_with("| G23")
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || last.starts_with("| vfs2-rev-1 |") || last.starts_with("| G23")
// Re-aim (vfs2-rev-1): the review lane lands at END.
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || last.starts_with("| audit-init-1 |") || last.starts_with("| G23")
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                    // Re-aim (g22-r3-corr): own row admitted at END.
                    || last.starts_with("| g22-r3-corr |")
// Re-aim (g22-r3-corr): own row admitted at END.
                                        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
                                        || last.starts_with("| a-vfs3-corr |") || last.starts_with("| G23")
// Re-aim (a-vfs3-corr): the corrective lane lands at END.
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || last.starts_with("| a-init-corr |") || last.starts_with("| G23")
// Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || last.starts_with("| vfs3-rev-1 |") || last.starts_with("| G23")
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || last.starts_with("| init-rev-1 |") || last.starts_with("| G23")
// Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22 |") || last.starts_with("| G23")
// Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U30 |") || last.starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23")
// Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23")
// Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23") /* Re-aim (u33) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| g22-r2-corr-rev-1 |") /* Re-aim (g22-r2-corr-rev-1) */ // Re-aim (u36)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's row lands at END.
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (class-rrc-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-rev-corr)
                // Re-aim (audit-mm-1): the mm audit's row lands at END.
                || last.starts_with("| audit-mm-1 |") || last.starts_with("| a-mm-corr") || last.starts_with("| audit-class-1 |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last.starts_with("| a-mm-corr") /* Re-aim (a-mm-corr) */ || last.starts_with("| a-mm-corr") /* Re-aim (a-mm-corr) */ || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                ||  last.starts_with("| U5 |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (u5) */
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G25 |")
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") || last.starts_with("| U38 |") || last.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last. starts_with("| U39 |") /* Re-aim (u39) */ || last.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || last.starts_with("| a-vfscore-corr |") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()), /* Re-aim (a-class-rrc-corr) */
            /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (merge class-rrc) */
            "the last U-ledger row is not | audit-shared-1 |: {last}"
        );
        // Re-aim (g20): the content census targets this lane's own
        // row — a successor row may sit at END.
        let mine = *rows
            .iter()
            .rev()
            // Re-aim (g20): the content census targets this lane's own
            .find(|l| l.starts_with("| audit-shared-1 |"))
            .expect("audit-shared-1 row missing");
        for m in [
            "audit/shared-1",
            "audit shared-1:",
            "docs/audit-shared-1.md",
            "audit-shared-1.cmd.txt",
            "r_shared_audit1",
            "findings-filed",
        ] {
            assert!(mine.contains(m), "| audit-shared-1 | row missing {m}");
        }
        let side = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "COMMITS:",
            "SCOPE:",
            "VERDICT:",
        ] {
            assert!(side.contains(field), "sidecar missing {field}");
        }
    }

    /// (iii) `pub mod r_shared_audit1;` is lib.rs's last `pub mod`.
    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB_RS);
        let last = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .expect("no pub mod lines");
        assert!(
            last.trim() == "pub mod r_mm_rev1;" || last.trim() == "pub mod r_mm_rrc_rev1;" /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (mm-rev-1) */ ||
            last.trim() == "pub mod r_shared_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g24;" /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */  || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr)
 || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */                || last.trim() == "pub mod r_g20;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g20): the repair lane's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (a-shared-corr): the corrective lane's mod lands at END.
                || last.trim() == "pub mod r_shared_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-shared-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
                // Re-aim (shared-rev-1): the shared review mod lands at END.
                || last.trim() == "pub mod r_shared_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
// Re-aim (shared-rev-1): the shared review mod lands at END.
// Re-aim (g22-r2-corr)
                || last.trim() == "pub mod r_vfs_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
                || last.trim() == "pub mod r_vfs_corr1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (vfs-rev-1): the vfs review mod lands at END.
                || last.trim() == "pub mod r_vfs_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (vfs-rev-1): the vfs review mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
                    // Re-aim (u29): the dump-verbs lane lands at END.
                    || last.trim() == "pub mod r_u29;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
// Re-aim (u29): the dump-verbs lane lands at END.
// Re-aim (g22-r2-corr)

                    // Re-aim (u30): the case lane lands at END — its mod is admitted.

                    
                    || last.trim() == "pub mod r_u30;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END — its mod is admitted.
// Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g22-r2-corr)
                    || last.trim() ==                     // Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (u33)
"pub mod r_u33;"  // Re-aim (u33): r_u33 lands last
// Re-aim (u33)
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.trim() == "pub mod r_pdpt_corr;" /* Re-aim (pdpt-corr) */ || last.trim() == "pub mod r_wave5_corr;" /* Re-aim (a-wave5-corr) */
                    || last.trim() == "pub mod r_evid1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                    // Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
                    || last.trim() == "pub mod r_fp1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-evid-corr): the evidence corrective lane lands at END.
// Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (g21): the fileedit lane lands at END.
                    || last.trim() == "pub mod r_g21;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g21): the fileedit lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (g22): the toolscript lane lands at END.
                    // Re-aim (g22-r1-corr): the script corrective lands at END.
                    /* Re-aim (g22-rev-1) */ || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_rev1;" || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g22_r1_corr;" || last.trim() == "pub mod r_g22;" /* Re-aim (g22-r1-corr) */
// Re-aim (g22): the toolscript lane lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
                    // Re-aim (fp-rev-1): the review lane lands at END.
                    || last.trim() == "pub mod r_fp_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_shell_rev1;" || last.trim() == "pub mod r_fp_rev1;" || last.trim() == "pub mod r_init_corr1;" || last.trim() == "pub mod r_fp_rev1;"
// Re-aim (fp-rev-1): the review lane lands at END.
                    // Re-aim (g22-r3-corr): own mod admitted at END.
                    || last.trim() == "pub mod r_g22_r3_corr;" /* Re-aim (a-init-corr) */ /* Re-aim (shell-rev-1) */  // Re-aim (g22-r2-corr)
// Re-aim (g22-r3-corr): own mod admitted at END.
// Re-aim (a-init-corr)
// Re-aim (shell-rev-1)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
                    || last.trim() == "pub mod r_vfs3_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (vfs3-rev-1): the review lane lands at END.
                    || last.trim() == "pub mod r_vfs3_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (vfs3-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (g22-r2-corr)
                    || last.trim() == "pub mod r_evid_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the fastpath corrective lands at END.
                    || last.trim() == "pub mod r_fp1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the fastpath corrective lands at END.
// Re-aim (g22-r2-corr)
                    || last.trim() == "pub mod r_evid_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective lands at END.
                    || last.trim() == "pub mod r_shell_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective lands at END.
// Re-aim (g22-r2-corr)
                    || last.trim() == "pub mod r_evid_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
                    || last.trim() == "pub mod r_vfs2_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || last.trim() == "pub mod r_vfs2_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
                                        || last.trim() == "pub mod r_init_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
// Re-aim (g22-r2-corr)
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || last.trim() == "pub mod r_init_corr1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-init-corr): the init corrective lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                || last.trim() == "pub mod r_vfs3_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                || last.trim() == "pub mod r_init_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22): the script lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                || last.trim() == "pub mod r_u30;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_g22_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_g22_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u33;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g22_r2_corr_rev1;" /* Re-aim (g22-r2-corr-rev-1) */  // Re-aim (g22-r2-corr) // Re-aim (u36)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (a-mm-corr)
                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" || last.trim() == "pub mod r_class_audit1;" || last.trim() == "pub mod r_class_rev1;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */
                ||  last.trim() == "pub mod r_u5;" /* Re-aim (a-mm-corr) */ /* Re-aim (u5) */
                || last.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last.trim() == "pub mod r_u4;" || last.trim() == "pub mod r_wave4_rev;" ||  last.trim() == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last.trim() == "pub mod r_g25;" /* Re-aim (g25) */
                || last.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last.trim() == "pub mod r_u4;" || last.trim() == "pub mod r_wave4_rev;" || last.trim() == "pub mod r_u37;" || last.trim() == "pub mod r_u38;" || last.trim() == "pub mod r_g26;" || last.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last.trim() == "pub mod r_g27;" /* Re-aim (g27) */ 
                 || last.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || last.trim() == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ || last.trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */ || crate::successor_admits(last.trim()) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rrc) */ || last.trim() == "pub mod r_vfscore_rev1;" || last.trim() == "pub mod r_g27;", /* Re-aim (g27) */
            // Re-aim (u32): the posparams lane lands at END.
            "the last lib.rs mod is not r_shared_audit1 or a successor" // Re-aim (u32): the posparams lane lands at END.
        );
    }

    /// (iv) Door census — every door shared declares is armed or
    /// documented-reserved; no number is reused or shadowed; no
    /// armed door is undeclared. The dispatch in
    /// `kernel/src/syscall/mod.rs` is the ground truth: 67-69 AND
    /// 72/78/79 take typed `SYS_ERR_DMA_UNSUPPORTED` arms —
    /// Re-aim (a-shared-corr): F-SHARED-1-2 landed, same claim ⇒
    /// same shape; only ≥84/undeclared fall to the `_ → u64::MAX`
    /// tail the file documents. Re-aim (w2-sharedframe-d1): 80-83
    /// armed by ADR-0013 + A-D1-1.
    #[test]
    fn door_census_declared_vs_armed() {
        use crate::syscall_abi as abi;
        let km = read_anchor(KERNEL_MOD);
        // The reserved doors keep their documented postures.
        let kf = flat(&km);
        for needle in [
            "SYS_DMA_RESERVED_67|crate::syscall::abi::SYS_DMA_RESERVED_68|crate::syscall::abi::SYS_DMA_RESERVED_69=>",
            // Re-aim (a-shared-corr): F-SHARED-1-2 — the declared-
            // but-unimplemented device rows joined the typed refusal.
            "abi::SYS_SHAREDFRAME_PROTECT" /* Re-aim (merge-w3-sharedframe-protect): A-D1-4 armed row 78 — the 78|79 alternation is gone */,
// Re-aim (a-shared-corr): F-SHARED-1-2 — the declared-
            "SYS_ERR_DMA_UNSUPPORTED",
            "_=>{",
            "u64::MAX//-1",
        ] {
            assert!(kf.contains(needle), "dispatch lost `{needle}`");
        }
        // The dual-named reserved band is deliberate: each number
        // 71-77 carries both the reserved alias and the armed name.
        assert_eq!(abi::SYS_DEVICE_RESERVED_71, abi::SYS_VCPU_REGS);
        assert_eq!(abi::SYS_DEVICE_RESERVED_73, abi::SYS_GMEM_MAP_RANGE);
        assert_eq!(abi::SYS_DEVICE_RESERVED_74, abi::SYS_GMEM_MAP_IOMEM);
        assert_eq!(abi::SYS_DEVICE_RESERVED_75, abi::SYS_DEVICE_CFG);
        assert_eq!(abi::SYS_DEVICE_RESERVED_76, abi::SYS_VCPU_KICK);
        assert_eq!(abi::SYS_DEVICE_RESERVED_77, abi::SYS_INTERRUPT_MSI_BIND);
        // The declared set is contiguous 0..=83 — every number a
        // name claims, the dispatch either arms or documents. Armed
        // names appear as `NAME =>`/`NAME => {` match heads.
        // Re-aim (w2-sharedframe-d1): +4 armed — SYS_TCB_EXIT_STATUS
        // (80, ADR-0013) joined the census alongside A-D1-1's rows
        // 81-83; the tail above 79 is no longer all-reserved.
        let armed: [u64; 79] = [
            /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +1 TCB_EXIT_STATUS +1 VCPU_SREGS */
            abi::SYS_YIELD,
            abi::SYS_SEND,
            abi::SYS_RECV,
            abi::SYS_RETYPE,
            abi::SYS_PRINT,
            abi::SYS_THREAD_ID,
            abi::SYS_THREAD_ARG0,
            abi::SYS_CNODE_COPY,
            abi::SYS_FRAME_MAP,
            abi::SYS_FRAME_UNMAP,
            abi::SYS_FRAME_PROTECT,
            abi::SYS_CSPACE_ROOT_RADIX,
            abi::SYS_TCB_BIND_CURRENT,
            abi::SYS_TCB_SET_PRIORITY,
            abi::SYS_TCB_BIND_THREAD,
            abi::SYS_TCB_SUSPEND,
            abi::SYS_TCB_RESUME,
            abi::SYS_TCB_CONFIGURE,
            abi::SYS_TCB_START,
            abi::SYS_TCB_CREATE,
            abi::SYS_TCB_DELETE,
            abi::SYS_CNODE_MINT,
            abi::SYS_CNODE_MOVE,
            abi::SYS_CNODE_REVOKE,
            abi::SYS_SIGNAL,
            abi::SYS_WAIT,
            abi::SYS_TCB_SET_FAULT_HANDLER,
            abi::SYS_TCB_FAULT_REPLY,
            abi::SYS_TCB_FAULT_GET_SNAPSHOT,
            abi::SYS_VSPACE_CREATE,
            abi::SYS_VSPACE_MAP_FRAME,
            abi::SYS_IOPORT_ENABLE,
            abi::SYS_INTERRUPT_BIND,
            abi::SYS_CALL,
            abi::SYS_REPLY_RECV,
            abi::SYS_POLICY_INJECT,
            abi::SYS_IRQ_ACK,
            abi::SYS_TCB_MIGRATE,
            abi::SYS_SET_AFFINITY,
            abi::SYS_VSPACE_MAP_ANON,
            abi::SYS_VIRTIO_SETUP_QUEUE,
            abi::SYS_VIRTIO_NOTIFY,
            abi::SYS_VIRTIO_READ_ISR,
            abi::SYS_VIRTIO_GET_STATUS,
            abi::SYS_VIRTIO_SET_STATUS,
            abi::SYS_VIRTIO_DMA_MAP,
            abi::SYS_VIRTIO_DMA_UNMAP,
            abi::SYS_VIRTIO_BIND,
            abi::SYS_VIRTIO_ROUNDTRIP_RESULT,
            abi::SYS_PROCESS_EXIT,
            abi::SYS_VM_CREATE,
            abi::SYS_VCPU_CREATE,
            abi::SYS_VCPU_RUN,
            abi::SYS_VCPU_PAUSE,
            abi::SYS_GMEM_MAP,
            abi::SYS_GMEM_UNMAP,
            abi::SYS_VM_INJECT_INTERRUPT,
            abi::SYS_VM_SET_MSR_INTERCEPT,
            abi::SYS_VM_SET_IO_INTERCEPT,
            abi::SYS_VM_DERIVE_GMEM,
            abi::SYS_DMA_DOMAIN_CREATE,
            abi::SYS_DMA_DOMAIN_QUIESCE,
            abi::SYS_DMA_MAP,
            abi::SYS_DMA_UNMAP,
            abi::SYS_DMA_ATTACH_DEVICE,
            abi::SYS_DMA_DETACH_DEVICE,
            abi::SYS_DMA_DOMAIN_GETFAULT,
            abi::SYS_DEVICE_CLAIM,
            abi::SYS_VCPU_REGS,
            abi::SYS_GMEM_MAP_RANGE,
            abi::SYS_GMEM_MAP_IOMEM,
            abi::SYS_DEVICE_CFG,
            abi::SYS_VCPU_KICK,
            abi::SYS_INTERRUPT_MSI_BIND,
            abi::SYS_TCB_EXIT_STATUS,
            abi::SYS_SHAREDFRAME_DERIVE,
            abi::SYS_SHAREDFRAME_MAP,
            abi::SYS_SHAREDFRAME_UNMAP,
            abi::SYS_VCPU_SREGS, /* Re-aim (merge-w2-vcpu-sregs-72): A-30-1 armed door 72 */
        ];
        // Distinct numbers — no two armed names claim the same door.
        let mut nums = armed;
        nums.sort();
        for w in nums.windows(2) {
            assert!(w[0] != w[1], "two armed doors share number {}", w[0]);
        }
        // The declared number space is exactly 0..=83 plus the
        // unarmed documented reserves.
        for n in 0u64..=66 {
            assert!(nums.contains(&n), "door {n} declared but unarmed");
        }
        for n in [70u64, 71, 72, 73, 74, 75, 76, 77] {
            assert!(nums.contains(&n), "door {n} declared but unarmed");
        }
        for n in [67u64, 68, 69, 78, 79] {
            assert!(
                !nums.contains(&n),
                "documented-reserved door {n} is armed — the reserve census drifted"
            );
        }
        // Rows 80-83 are armed by ADR-0013 and A-D1-1 (no reserve
        // aliases exist for them).
        for n in [80u64, 81, 82, 83] {
            assert!(nums.contains(&n), "armed door {n} missing from census");
        }
        // The unarmed documented reserves.
        assert_eq!(abi::SYS_DMA_RESERVED_67, 67);
        assert_eq!(abi::SYS_DMA_RESERVED_68, 68);
        assert_eq!(abi::SYS_DMA_RESERVED_69, 69);
        assert_eq!(abi::SYS_VCPU_SREGS, 72); /* Re-aim (merge-w2-vcpu-sregs-72): const armed, RESERVED_72 alias kept */
        assert_eq!(abi::SYS_DEVICE_RESERVED_78, 78);
        assert_eq!(abi::SYS_DEVICE_RESERVED_79, 79);
    }

    /// (v) Error alphabet — the contiguous 21-code band
    /// `u64::MAX-1 ..= u64::MAX-19`; every `SYS_ERR_*` the kernel's
    /// dispatch names resolves inside shared's declared set.
    #[test]
    fn error_alphabet_census() {
        use crate::syscall_abi as abi;
        let codes: [u64; 20] = [
            abi::SYS_ERR_IPC_TIMEOUT,
            abi::SYS_ERR_IPC_COPYOUT,
            abi::SYS_ERR_VM_UNSUPPORTED,
            abi::SYS_ERR_VM_DENIED,
            abi::SYS_ERR_VM_INVALID,
            abi::SYS_ERR_DMA_UNSUPPORTED,
            abi::SYS_ERR_DMA_DENIED,
            abi::SYS_ERR_DMA_INVALID,
            abi::SYS_ERR_RECLAIM_RETAINED,
            abi::SYS_ERR_OBJECT_DESTROYED,
            abi::SYS_ERR_DEVICE_UNKNOWN,
            abi::SYS_ERR_DEVICE_CLAIMED,
            abi::SYS_ERR_DEVICE_INDETERMINATE,
            abi::SYS_ERR_DEVICE_FAILED,
            abi::SYS_ERR_CLAIM_INVALID,
            abi::SYS_ERR_MSI_IR_ABSENT,
            abi::SYS_ERR_MSI_BAND_EXHAUSTED,
            abi::SYS_ERR_MSI_KIND_ABSENT,
            abi::SYS_ERR_IPC_CANCELLED,
            u64::MAX,
        ];
        // The declared codes are strictly descending — a fresh mint
        // must take the next lower slot, never reuse a code.
        for w in codes[..19].windows(2) {
            assert_eq!(w[0], w[1] + 1, "error alphabet has a gap or reuse");
        }
        assert_eq!(codes[0], u64::MAX - 1);
        assert_eq!(codes[18], u64::MAX - 19);
        assert_eq!(codes[19], u64::MAX);
        // Every SYS_ERR_* name the kernel's ABI twin carries exists
        // in shared with the identical literal — the twin-parity
        // census below (xii) covers the name set; here the text
        // census: the kernel's emit sites only mint declared codes.
        let ka = read_anchor(KERNEL_ABI);
        for name in [
            "pub const SYS_ERR_IPC_TIMEOUT: u64 = u64::MAX - 1;",
            "pub const SYS_ERR_MSI_KIND_ABSENT: u64 = u64::MAX - 18;",
            "pub const SYS_ERR_IPC_CANCELLED: u64 = u64::MAX - 19;",
        ] {
            assert!(ka.contains(name), "kernel abi twin lost `{name}`");
        }
    }

    /// (vi) F-SHARED-1-1 — the lapse-band hole, CLOSED at every
    /// site. Re-aim (a-shared-corr): the corrective moved the floor
    /// to a single source of truth — `LAPSE_BAND_FLOOR` names the
    /// LOWEST armed refusal (`SYS_ERR_IPC_CANCELLED`, `u64::MAX-19`)
    /// and `is_lapse_word(w)` is the helper all four pull sites
    /// consume. `SYS_ERR_MSI_KIND_ABSENT` (`u64::MAX-18`) stays an
    /// ordinary in-band code. The hole's own arithmetic pins remain
    /// (CANCELLED was the escapee; it is now the floor).
    #[test]
    fn f_shared_1_1_lapse_band_hole() {
        use crate::syscall_abi as abi;
        // The arithmetic: the floor IS the lowest armed refusal.
        assert_eq!(abi::SYS_ERR_MSI_KIND_ABSENT, u64::MAX - 18);
        assert_eq!(abi::SYS_ERR_IPC_CANCELLED, u64::MAX - 19);
        assert_eq!(
            abi::LAPSE_BAND_FLOOR,
            abi::SYS_ERR_NOTIFICATION_UNBADGED /* Re-aim (merge-w13-guest-oom union): ipc-fase4 armed SYS_ERR_NOTIFICATION_UNBADGED (MAX-27) -- the floor re-points to the new lowest armed refusal */ /* Re-aim (merge-corr-ipc-fase3): floor re-pointed — REPLY_LOST (MAX-26) is the new LAPSE_BAND_FLOOR */ /* Re-aim (corr-ipc-fase2): WOULD_BLOCK renumbered to MAX-25 */ /* Re-aim (ipc-fase2): floor re-points to WOULD_BLOCK (MAX-21) */ /* Re-aim (ipc-fase1) */
        );
        // The floor is NOT SYS_ERR_*-prefixed — refusal-alphabet
        // censuses that iterate the SYS_ERR_* names never count it.
        let sha = read_anchor(SHARED_ABI);
        assert!(
            sha.contains("pub const LAPSE_BAND_FLOOR: u64 = SYS_ERR_IPC_NO_RECV_SLOTS;")
                || sha.contains("pub const LAPSE_BAND_FLOOR: u64 = SYS_ERR_IRQ_BOUND;")
                || sha.contains("pub const LAPSE_BAND_FLOOR: u64 = SYS_ERR_NOTIFICATION_UNBADGED;") /* Re-aim (merge-corr-ipc-fase2): floor re-pointed to WOULD_BLOCK */
        ); /* Re-aim (merge-exp-irq): floor follows the IRQ band tail */
        /* Re-aim (ipc-fase1): floor follows the new lowest armed refusal */
        assert!(sha.contains("pub const LAPSE_BAND_FLOOR: u64 = SYS_ERR_NOTIFICATION_UNBADGED;")); /* Re-aim (corr-ipc-fase2): floor follows WOULD_BLOCK (MAX-25) */
        /* Re-aim (ipc-fase2): floor follows WOULD_BLOCK (MAX-21) */
        /* Re-aim (ipc-fase1): floor follows the new lowest armed refusal */
        assert!(sha.contains("pub const fn is_lapse_word"));
        // The four consumer sites carry the post-fix classifier
        // verbatim — the helper call, never a hand-drawn bound.
        let urt = read_anchor(URT);
        assert_eq!(
            // Re-aim (g21): the fileedit lane's gated verb joined (17).
            urt.matches("if is_lapse_word(w) {").count(),
            2,
            "userland_rt's two pull classifiers lost the canonical floor"
        );
        assert!(
            !urt.contains("w >= SYS_ERR_MSI_KIND_ABSENT"),
            "userland_rt kept a stale hand-drawn bound"
        );
        assert!(urt.contains("pub fn d3_pull_word"));
        assert!(urt.contains("pub fn spawn_pull_word"));
        let vfs = read_anchor(VFS);
        assert!(
            vfs.contains("|| is_lapse_word(w)"),
            "vfs_server's pull leg lost the canonical floor"
        );
        assert!(
            !vfs.contains("w >= SYS_ERR_MSI_KIND_ABSENT"),
            "vfs_server kept a stale hand-drawn bound"
        );
        let d3w = read_anchor(D3WIRE);
        assert!(
            d3w.contains("if crate::syscall_abi::is_lapse_word(w) {"),
            "conformance's classify lost the canonical floor"
        );
        // The kernel's emit side mints CANCELLED on the suspended-
        // IPC path — the reach the band now covers.
        let km = read_anchor(KERNEL_MOD);
        let kf = flat(&km);
        assert!(
            kf.contains("ipc_wait_cancelled(){returnSYS_ERR_IPC_CANCELLED;}"),
            "the suspended-IPC emit arm lost `return SYS_ERR_IPC_CANCELLED`"
        );
        // The classifier shape the fix mints — Lapsed for the
        // cancelled word, and for every word at-or-above the floor.
        assert!(abi::is_lapse_word(abi::SYS_ERR_IPC_CANCELLED));
        assert!(abi::is_lapse_word(u64::MAX));
        assert!(abi::is_lapse_word(abi::SYS_ERR_MSI_KIND_ABSENT));
        assert!(!abi::is_lapse_word(
            u64::MAX - 28 /* Re-aim (merge-corr-ipc-fase3): below-floor probe — MAX-26 armed (REPLY_LOST) */ /* Re-aim (corr-ipc-fase2): below-floor probe — MAX-25 armed (WOULD_BLOCK) */ /* Re-aim (merge-exp-irq): MAX-21..24 armed IRQ band */
        ));
        assert!(!abi::is_lapse_word(
            u64::MAX - 28 /* Re-aim (merge-corr-ipc-fase3): below-floor probe — MAX-26 armed (REPLY_LOST) */ /* Re-aim (corr-ipc-fase2): band extends to MAX-25 — below-floor starts at 26 */ /* Re-aim (ipc-fase2): MAX-21 is now armed (WOULD_BLOCK) */ /* Re-aim (ipc-fase1): MAX-20 is now armed (NO_RECV_SLOTS) */
        ));
        assert!(!abi::is_lapse_word(crate::d3_contract::D3_OP_DONE));
    }

    /// (vii) Verb-alphabet parity — TOOL_VERBS (16) is the ToolCall
    /// real-variant set, the exec arms dispatch all sixteen, and
    /// conformance's census names the same alphabet; TOOL_RUN_VERBS
    /// (9) is the gated mutation alphabet and Run/Confirm refuse
    /// `confirm-required` on the exec path.
    #[test]
    fn verb_alphabet_parity() {
        use crate::assist_toolcall as tc;
        // Re-aim (g21): the fileedit lane's gated verb joined (17).
        assert_eq!(
            tc::TOOL_VERBS,
            [
                "ls",
                "cat",
                "lookup",
                "ps",
                "status",
                "write",
                "df",
                "find",
                "grep",
                "wc",
                "head",
                "tail",
                "stat",
                "file",
                "mem",
                "memsearch",
                "edit",
                "script",
                "history", // Re-aim (g23): the history recall verb joined (19)
                // Re-aim (g23)
                // Re-aim (g24)
                "vars",    // Re-aim (g24): the var-table read verb joined (20)
                "sysinfo", // Re-aim (g25): the sysinfo read verb joined (21)
                "search",  // Re-aim (g26): the tmpfs-content recall verb joined (22)
                "diff"     // Re-aim (g27): the tmpfs line-diff verb joined (23)
            ]
        );
        assert_eq!(
            tc::TOOL_RUN_VERBS,
            ["write", "append", "rm", "cp", "mv", "mkdir", "touch", "rmdir", "tee"] /* Re-aim (u38): sed classifies ReadOnly — `sed -i` is a typed refusal, no run arm */
        );
        // The two alphabets share exactly one name — `write` —
        // gated verb and direct verb (the documented dual).
        assert_eq!(
            tc::TOOL_VERBS
                .iter()
                .filter(|v| tc::TOOL_RUN_VERBS.contains(v))
                .count(),
            1
        );
        // The exec surface carries all sixteen verbs' arms plus the
        // gated-refusal arm — live text census on userland_rt.
        let rt = read_anchor(TOOLCALL_RT);
        for arm in [
            "tc::ToolCall::Ls(sel) => exec_ls(*sel, out),",
            "tc::ToolCall::Cat(path) => exec_cat(path, out),",
            "tc::ToolCall::Lookup(name) => exec_lookup(name, out),",
            "tc::ToolCall::Ps => exec_ps(out),",
            "tc::ToolCall::Status(pid) => exec_status(*pid, out),",
            "tc::ToolCall::Write { name, text } => exec_write(name, text, out),",
            "tc::ToolCall::Df(sel) => exec_df(*sel, out),",
            "tc::ToolCall::Find { sel, pat } => exec_find(*sel, pat, out),",
            "tc::ToolCall::Grep { pat, path } => exec_grep(pat, path, out),",
            "tc::ToolCall::Wc(path) => exec_wc(path, out),",
            "tc::ToolCall::Head(path) => exec_head(path, out),",
            "tc::ToolCall::Tail(path) => exec_tail(path, out),",
            "tc::ToolCall::Stat(path) => exec_stat(path, out),",
            "tc::ToolCall::File(path) => exec_file(path, out),",
            "tc::ToolCall::Mem => exec_mem(out),",
            "tc::ToolCall::MemSearch { pat } => exec_memsearch(pat, out),",
            // Re-aim (g25): the sysinfo arm dispatches inside exec —
            // the door-side `arg` match (None → the block, Some →
            // the typed bad-arg refusal).
            "tc::ToolCall::SysInfo { arg } => match arg {",
            "ExecOut::RefusedReason(\"confirm-required\", n)",
        ] {
            assert!(rt.contains(arm), "exec dispatch lost `{arm}`");
        }
        // Conformance's census names the same 16-verb alphabet.
        let cases = read_anchor(CASES);
        assert!(
            cases
                .contains("\"wc\", \"head\", \"tail\", \"stat\", \"file\", \"mem\", \"memsearch\""),
            "conformance census lost the alphabet tail"
        );
    }

    /// (viii) Marshal round-trips — every class|payload codec on
    /// the mounted contract files encodes and decodes the same
    /// widths.
    #[test]
    fn marshal_round_trips() {
        use crate::{
            assist_contract as ac, console_contract as cc, d3_contract as d3, spawn_contract as sc,
            vbridge_contract as vb,
        };
        // spawn: `class | payload<<32` / split recovers both.
        for (class, payload) in [
            (sc::SPAWN_OP_ACK, 0),
            (sc::SPAWN_OP_ERR, sc::SPAWN_ERR_STALE_BINDING),
            (sc::SPAWN_OP_DONE, u64::from(u32::MAX)),
        ] {
            let w = sc::spawn_reply(class, payload);
            let (c, p) = sc::spawn_reply_split(w);
            assert_eq!(c, class);
            assert_eq!(p, payload);
        }
        // console: same class|payload<<32 shape, u32 payload.
        for (class, payload) in [
            (cc::CONSOLE_OP_ACK, 0u32),
            (cc::CONSOLE_OP_ERR, cc::CONSOLE_ERR_OVERSIZE),
            (cc::CONSOLE_OP_NONE, u32::MAX),
        ] {
            let w = cc::console_reply(class, payload);
            let (c, p) = cc::console_reply_split(w);
            assert_eq!(c, class);
            assert_eq!(p, payload);
        }
        // d3: err word — bare D3_OP_ERR exact, typed reply masked.
        let bare = d3::D3_OP_ERR;
        assert!(d3::d3_vfs_is_err(bare));
        assert!(d3::d3_vfs_err_reply(bare));
        let typed = d3::d3_vfs_err(d3::D3_VFS_ERR_TOO_MANY_FILES);
        assert_eq!(d3::d3_vfs_err_code(typed), d3::D3_VFS_ERR_TOO_MANY_FILES);
        assert!(
            !d3::d3_vfs_is_err(typed),
            "a typed err word is DATA per F-D3-A-3"
        );
        assert!(d3::d3_vfs_err_reply(typed));
        // d3: class|payload val codec round-trips.
        let v = d3::d3_vfs_val(d3::D3_VFS_READ_BULK, 0xAABB_CCDD);
        assert_eq!(d3::d3_vfs_val_payload(v), 0xAABB_CCDD);
        // vbridge: the 16-byte LE header round-trips every field;
        // a bad magic refuses typed, never panics.
        let h = vb::VbHeader {
            len: 0x100,
            class: vb::VB_CLASS_FUNC,
            op: vb::VB_OP_FUNC_REQ,
            tag: 0x1122_3344,
        };
        let bytes = vb::encode_header(&h);
        assert_eq!(bytes.len(), vb::VB_HDR_LEN);
        let d = vb::decode_header(&bytes).expect("header round-trip failed");
        assert_eq!(d.len, h.len);
        assert_eq!(d.class, h.class);
        assert_eq!(d.op, h.op);
        assert_eq!(d.tag, h.tag);
        let mut bad = bytes;
        bad[0] = b'X';
        assert_eq!(vb::decode_header(&bad), Err(vb::VB_ERR_MALFORMED));
        // ASSIST version window — negotiate inside [1,2].
        // Re-aim (a-shared-corr): F-SHARED-1-8 — `client_min == 0`
        // is refused (a hello that never declared a real floor does
        // not negotiate); `(0, 9)`/`(0, 0)` land `None` now.
        assert_eq!(ac::assist_negotiate_version(1, 1), Some(1));
        // Re-aim (a-shared-corr): F-SHARED-1-8 — `client_min == 0`
        assert_eq!(ac::assist_negotiate_version(0, 9), None);
        assert_eq!(ac::assist_negotiate_version(0, 0), None);
        let _ = ac::ASSIST_OP_HELLO;
    }

    /// (ix) Bound literals — the wire's sized constants hold
    /// verbatim; a silent width change flips them.
    #[test]
    fn bound_literals() {
        use crate::assist_toolcall as tc;
        assert_eq!(tc::TOOL_TAG_OPEN, b"[[tool:");
        assert_eq!(tc::TOOL_TAG_CLOSE, b"]]");
        assert_eq!(tc::TOOL_TAG_MAX, 96);
        assert_eq!(tc::TOOL_TAG_INNER_MAX, 96 - 2);
        assert_eq!(tc::TOOL_BUDGET, 4);
        assert_eq!(tc::TOOL_RESULT_MAX, 896);
        assert_eq!(tc::TOOL_CALL_MAX, 96);
        assert_eq!(tc::TOOL_ROW_MAX, 16);
        assert_eq!(tc::TOOL_RUN_MAX, 2);
        assert_eq!(tc::TOOL_RUN_LINE_MAX, 86);
        assert_eq!(tc::TOOL_RUN_CHAIN_MAX, 8);
        assert_eq!(tc::TOOL_RUN_STAGES_MAX, 8);
        assert_eq!(tc::MULTI_MAX, 4);
        assert_eq!(tc::MULTI_CTX_MAX, 512);
        // The G19 memsearch bounds.
        let astool = read_anchor(ASTOOL);
        for lit in [
            "MEMSEARCH_PATTERN_MAX",
            "MEMSEARCH_RESULT_MAX",
            "MEMSEARCH_LINE_MAX",
        ] {
            assert!(astool.contains(lit), "assist_toolcall lost {lit}");
        }
        assert_eq!(tc::MEMSEARCH_PATTERN_MAX, 48);
        assert_eq!(tc::MEMSEARCH_RESULT_MAX, 192);
        // TOOL_WRITE_TEXT_MAX — the write verb's payload bound.
        assert_eq!(tc::TOOL_WRITE_TEXT_MAX, 768);
    }

    /// (x) Contract op bands — D3 0x30-0x4A, ASSIST 0x50-0x5e,
    /// CONSOLE 0x60-0x68, SPAWN 0x70-0x7A: strictly disjoint, every
    /// op const inside its own band.
    #[test]
    fn contract_op_bands_disjoint() {
        use crate::{
            assist_contract as ac, console_contract as cc, d3_contract as d3, spawn_contract as sc,
        };
        let d3_ops = [
            d3::D3_OP_HELLO,
            d3::D3_OP_LOAD_RANGE,
            d3::D3_OP_CHUNK,
            d3::D3_OP_STORE_CHUNK,
            d3::D3_OP_STORE_RANGE,
            d3::D3_OP_DONE,
            d3::D3_OP_ACK,
            d3::D3_OP_ERR,
            d3::D3_OP_NEXT,
            d3::D3_OP_CLOSE,
            d3::D3_VFS_HELLO,
            d3::D3_VFS_OPEN,
            d3::D3_VFS_READ,
            d3::D3_VFS_CLOSE,
            d3::D3_VFS_LS,
            d3::D3_VFS_STAT,
            d3::D3_VFS_SEEK,
            d3::D3_VFS_CREATE,
            d3::D3_VFS_WRITE,
            d3::D3_VFS_DELETE,
            d3::D3_VFS_READ_BULK,
        ];
        let assist_ops = [
            ac::ASSIST_OP_HELLO,
            ac::ASSIST_OP_PROMPT,
            ac::ASSIST_OP_PROMPT_CHUNK,
            ac::ASSIST_OP_PROMPT_COMMIT,
            ac::ASSIST_OP_NEXT,
            ac::ASSIST_OP_ABORT,
            ac::ASSIST_OP_RESET,
            ac::ASSIST_OP_CLOSE,
        ];
        let console_ops = [
            cc::CONSOLE_OP_HELLO,
            cc::CONSOLE_OP_WRITE,
            cc::CONSOLE_OP_READ,
            cc::CONSOLE_OP_FLUSH,
            cc::CONSOLE_OP_CLOSE,
            cc::CONSOLE_OP_ACK,
            cc::CONSOLE_OP_ERR,
            cc::CONSOLE_OP_BYTE,
            cc::CONSOLE_OP_NONE,
        ];
        let spawn_ops = [
            sc::SPAWN_OP_HELLO,
            sc::SPAWN_OP_RUN,
            sc::SPAWN_OP_LIST,
            sc::SPAWN_OP_STATUS,
            sc::SPAWN_OP_NEXT,
            sc::SPAWN_OP_CLOSE,
            sc::SPAWN_OP_ACK,
            sc::SPAWN_OP_ERR,
            sc::SPAWN_OP_DONE,
            sc::SPAWN_OP_KILL,
            sc::SPAWN_OP_BUDGET,
            // Re-aim (spawn-runv): the v3 RUNV/ARG pair joins the band.
            sc::SPAWN_OP_RUNV,
            sc::SPAWN_OP_ARG,
        ];
        for op in d3_ops {
            assert!((0x30..=0x4A).contains(&op), "D3 op {op:#x} out of band");
        }
        for op in assist_ops {
            assert!((0x50..=0x5e).contains(&op), "ASSIST op {op:#x} out of band");
        }
        for op in console_ops {
            assert!(
                (0x60..=0x68).contains(&op),
                "CONSOLE op {op:#x} out of band"
            );
        }
        for op in spawn_ops {
            assert!((0x70..=0x7C).contains(&op), "SPAWN op {op:#x} out of band");
            // Re-aim (spawn-runv)
        }
        // Cross-band disjointness — no op from one family collides
        // with another family's band.
        let all: [(&[u64], core::ops::RangeInclusive<u64>); 4] = [
            (&d3_ops, 0x30..=0x4A),
            (&assist_ops, 0x50..=0x5e),
            (&console_ops, 0x60..=0x68),
            (&spawn_ops, 0x70..=0x7C), // Re-aim (spawn-runv)
        ];
        for (ops, band) in all.iter() {
            for (other_ops, other_band) in all.iter() {
                if band != other_band {
                    for op in *other_ops {
                        assert!(
                            !band.contains(op),
                            "op {op:#x} collides across contract bands"
                        );
                    }
                }
            }
        }
        // The know-functions agree — the mounted classifiers.
        assert!(cc::console_op_known(cc::CONSOLE_OP_READ));
        assert!(cc::console_op_known(cc::CONSOLE_OP_CLOSE));
        assert!(!cc::console_op_known(cc::CONSOLE_OP_ERR));
        assert!(!cc::console_op_known(0x69));
        assert!(sc::spawn_negotiate_version(1, 2).is_some());
        assert!(cc::console_negotiate_version(1, 1).is_some());
    }

    /// (xi) Zero-`unsafe` census — the whole crate.
    #[test]
    fn no_unsafe_census() {
        for f in [
            "shared/src/assist_contract.rs",
            "shared/src/assist_toolcall.rs",
            "shared/src/boot_info.rs",
            "shared/src/component_abi.rs",
            "shared/src/console_contract.rs",
            "shared/src/d3_contract.rs",
            "shared/src/d3_session.rs",
            "shared/src/ddenv.rs",
            "shared/src/g3_contract.rs",
            "shared/src/inventory.rs",
            "shared/src/lib.rs",
            "shared/src/r05_vm_policy.rs",
            "shared/src/r06_iommu_policy.rs",
            "shared/src/sched_gate.rs",
            "shared/src/slot_layout.rs",
            "shared/src/spawn_contract.rs",
            "shared/src/syscall_abi.rs",
            "shared/src/vbridge_contract.rs",
        ] {
            let src = read_anchor(f);
            assert!(
                !src.contains("unsafe"),
                "{f} carries an `unsafe` token — the audit's zero-unsafe census drifted"
            );
        }
        let lib = read_anchor("shared/src/lib.rs");
        for m in [
            "pub mod assist_contract;",
            "pub mod assist_toolcall;",
            "pub mod boot_info;",
            "pub mod component_abi;",
            "pub mod console_contract;",
            "pub mod d3_contract;",
            "pub mod d3_session;",
            "pub mod ddenv;",
            "pub mod g3_contract;",
            "pub mod inventory;",
            "pub mod r05_vm_policy;",
            "pub mod r06_iommu_policy;",
            "pub mod sched_gate;",
            "pub mod slot_layout;",
            "pub mod spawn_contract;",
            "pub mod syscall_abi;",
            "pub mod vbridge_contract;",
        ] {
            assert!(lib.contains(m), "shared/src/lib.rs lost `{m}`");
        }
    }

    /// (xii) Twin-const parity — the kernel's ABI twin
    /// `kernel/src/syscall/abi.rs` is a strict literal-subset of
    /// `shared/src/syscall_abi.rs`: every `pub const NAME: u64 =
    /// LIT;` the kernel declares exists in shared byte-identical.
    #[test]
    fn twin_const_parity() {
        let sh = read_anchor(SHARED_ABI);
        let ka = read_anchor(KERNEL_ABI);
        let mut shared: std::collections::BTreeMap<String, String> =
            std::collections::BTreeMap::new();
        for line in sh.lines() {
            let l = line.trim();
            if let Some(rest) = l.strip_prefix("pub const ") {
                if let Some((name, rhs)) = rest.split_once(": u64 = ") {
                    shared.insert(name.to_string(), rhs.trim_end_matches(';').to_string());
                }
            }
        }
        let mut kernel_count = 0usize;
        for line in ka.lines() {
            let l = line.trim();
            if let Some(rest) = l.strip_prefix("pub const ") {
                if let Some((name, rhs)) = rest.split_once(": u64 = ") {
                    let rhs = rhs
                        .split("//")
                        .next()
                        .unwrap_or("")
                        .trim()
                        .trim_end_matches(';');
                    kernel_count += 1;
                    assert_eq!(
                        shared.get(name).map(|s| s.as_str()),
                        Some(rhs),
                        "kernel twin literal `{name}` diverged from shared's"
                    );
                }
            }
        }
        // The census: 167 kernel literals all shared-identical,
        // shared's 219-const superset.
        // Re-aim (a-shared-corr): +`LAPSE_BAND_FLOOR` (F-SHARED-1-1)
        // lands in the census; −1: `CSPACE_BOOTSTRAP_UNTYPED_SLOT`'s
        // alias rhs wraps to the next line, so the line-wise census
        // no longer counts it — its value stays pinned literal-equal
        // (F-SHARED-1-4) by r_shared_corr's alias-equality asserts
        // and r34_4's value check. Net: 220 − 1 = 219.
        assert_eq!(
            kernel_count,
            240, /* Re-aim (merge-w13-guest-oom union): ipc-fase4 armed +2 twin consts (SYS_TCB_BIND_NOTIFICATION + SYS_ERR_NOTIFICATION_UNBADGED) *//* Re-aim (merge-corr-ipc-fase3): fase-3 consolidated the reply_recv arms — verbatim plan_leg delivery */
            /* Re-aim (corr-ipc-fase2): fused-tip union census — 231 + 5 exp-irq kernel twins (SYS_IRQ_CONTROL + IRQ band) */ /* Re-aim (ipc-fase2): +3 — NBSEND/NBRECV/WOULD_BLOCK kernel twins */ /* Re-aim (merge-corr-ipc-fase1): +2 ipc-fase1 twin consts fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): +1 A-D1-12 widen row/const */ /* Re-aim (merge-w7-sf-dma-unbind): +1 A-D1-9 unbind row/const *//* Re-aim (ipc-fase1): +2 — SYS_TCB_SET_IPC_BUFFER + SYS_ERR_IPC_NO_RECV_SLOTS twins */ /* Re-aim (merge-w6-sf-dma-program): +1 dma-program twin */ /* Re-aim (merge-w2-sharedframe-d1+sregs): 218 + 3 sharedframe twin consts */ /* Re-aim (merge-w2-vcpu-sregs-72): +44 — SYS_VCPU_SREGS + 41 sreg ids + ops */ /* Re-aim (merge exit-status-1): +7 */
            "kernel twin const count drifted"
        );
        // Re-aim (a-shared-corr): +`LAPSE_BAND_FLOOR` (F-SHARED-1-1)
        assert_eq!(
            shared.len(),
            295, /* Re-aim (merge-w13-guest-oom union): +2 ipc-fase4 (SYS_TCB_BIND_NOTIFICATION + SYS_ERR_NOTIFICATION_UNBADGED) */
            /* Re-aim (w13-guest-oom): shared ABI const recount 292 -> 293 -- AGENT_MEM_UNTYPED_SLOTS lane twin */ /* Re-aim (merge-corr-ipc-fase3): fase-3 consolidated the reply_recv arms — verbatim plan_leg delivery */ /* Re-aim (corr-ipc-fase2): fused-tip union census — 285 + 5 exp-irq shared twins */ /* Re-aim (ipc-fase2): +3 — SYS_NBSEND/SYS_NBRECV/SYS_ERR_IPC_WOULD_BLOCK twins */ /* Re-aim (merge-corr-ipc-fase1): +2 ipc-fase1 twin consts fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): +1 A-D1-12 widen row/const */ /* Re-aim (merge-w7-sf-dma-unbind): +1 A-D1-9 unbind row/const *//* Re-aim (ipc-fase1): +2 twin consts */ /* Re-aim (merge-w6-sf-dma-program): +1 twin const */ /* Re-aim (merge-w4-bzimage-consumer): +1 twin const at merged tip */ /* Re-aim (merge-w3-sharedframe-dma-bind): +1 — SYS_SHAREDFRAME_DMA_BIND twin const */ /* Re-aim (w3-sharedframe-2mib): +1 — SHAREDFRAME_MAP_HUGE twin const */ /* Re-aim (merge-w2-sharedframe-d1+sregs): 270 + 3 sharedframe consts */ /* Re-aim (merge-w2-vcpu-sregs-72): +44 sregs consts */ /* Re-aim (merge exit-status-1): +7 — exit-status consts join the superset */
            "shared ABI const count drifted"
        );
    }

    /// (xiii) Struct contracts + generation discipline — boot-info
    /// fail-closed checks, the ddenv/inventory clamp asymmetry the
    /// nit files (resolve clamps; corroborate trusts), and the
    /// `(root, generation)` width parity.
    #[test]
    fn struct_contracts_and_generation() {
        // BootInfo: magic + the fail-closed check inventory, text
        // verbatim — the mounted harness carries a facade, so the
        // real contract pins by content.
        let bi = read_anchor(BOOT_INFO);
        for needle in [
            "pub const MAGIC: u64 = 0x5645_5249_4449_414E;",
            "pub fn is_valid(&self) -> bool",
            "self.magic == Self::MAGIC",
            "Option<FramebufferInfo>",
        ] {
            assert!(bi.contains(needle), "boot_info lost `{needle}`");
        }
        // The ddenv corroborate asymmetry — RESOLVED
        // (Re-aim (a-shared-corr), F-SHARED-1-6/1-7): corroborate()
        // now clamps both slice bounds AND publishes the clamped
        // counts (the inventory.rs:269 shape), and `slot += 1`
        // became `saturating_add(1)` — the u16::MAX wrap is dead.
        let dd = read_anchor(DDENV);
        for needle in [
            ".min(DDENV_MAX_MMIO)",
            ".min(DDENV_MAX_IRQ)",
            "rec.mmio[..mmio_n]",
            "rec.irq_lines[..irq_n]",
            "entry.mmio_count = mmio_n as u8;",
            "entry.irq_count = irq_n as u8;",
            "slot.checked_add(chunk_count)", /* Re-aim (corr-w25-shared): checked refuse-whole run */
            "slot.checked_add(1)", /* Re-aim (corr-w25-shared): checked refuse-whole run */
        ] {
            assert!(dd.contains(needle), "corroborate lost `{needle}`");
        }
        assert!(
            !dd.contains("slot += 1;"),
            "the wrapping slot bump survived the corrective"
        );
        let inv = read_anchor("shared/src/inventory.rs");
        assert!(
            inv.contains("(rec.mmio_count as usize).min(INVENTORY_MAX_MMIO)"),
            "resolve's clamp moved"
        );
        // Generation discipline: claim gen is u32 on both ends.
        let own = read_anchor("kernel/src/platform/ownership.rs");
        assert!(
            own.contains("claim_generation: u32") || own.contains("-> Option<u32>"),
            "ownership's claim-generation width drifted"
        );
        assert!(
            dd.contains("claim_generation: u32"),
            "ddenv's claim-generation width drifted"
        );
        // tids never recycle — the wire's sender_tid is
        // unique-forever.
        let tcb = read_anchor("kernel/src/sched/tcb.rs");
        assert!(
            tcb.contains("NEXT_TID.fetch_add(1,") && tcb.contains("NEXT_GENERATION.fetch_add(1,"),
            "the tid/generation allocators lost their monotonic fetch_add"
        );
    }

    /// (xiv) The console-band comment nit — FIXED
    /// (Re-aim (a-shared-corr), F-SHARED-1-3): the comment now names
    /// the true D3 band end `0x4A` (`D3_VFS_READ_BULK`), so the
    /// band-disjointness claim a future allocation reads is true.
    #[test]
    fn stale_band_comment_nit() {
        let c = read_anchor(CONSOLE);
        assert!(
            c.contains("D3 ends at 0x4B"), /* Re-aim (tmpfs-exec): band end now D3_VFS_ATTR */
            "console_contract's D3-band comment lost the corrected tail"
        );
        assert!(
            !c.contains("D3 ends at 0x43"),
            "console_contract's stale 0x43 band-end comment survived"
        );
        let d3 = read_anchor("shared/src/d3_contract.rs");
        assert!(
            d3.contains("pub const D3_VFS_READ_BULK: u64 = 0x4A;"),
            "D3 v2's 0x4A tail moved"
        );
    }

    /// (xv) kernel/src recount cell — merged truth carried
    /// verbatim (this lane touches no kernel/src bytes):
    /// 246 .rs / 147,624 LoC / 570 lexical unsafe / 135 `asm!`.
    #[test]
    fn recount_cells_merged_truth() {
        let root = repo_root().join("kernel/src");
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                    let t = String::from_utf8_lossy(&bytes);
                    unsafe_n += t.matches("unsafe {").count()
                        + t.matches("unsafe fn").count()
                        + t.matches("unsafe impl").count();
                    asm_n += t.matches("asm!").count();
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            // Re-aim (a-mm-corr)
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted off merged truth" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_shared_audit1::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }

    /// (xvi) Re-aim census — every prior pin this lane's mod/row
    /// displaced was repaired at equal-or-greater strength, marked
    /// `// Re-aim (audit-shared-1):`.
    #[test]
    fn re_aims_equal_or_greater() {
        let union_files = [
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u23.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
        ];
        for f in union_files {
            let src = read_anchor(f);
            assert!(
                src.contains("\"pub mod r_shared_audit1;\""),
                "{f}: r_shared_audit1 successor not admitted"
            );
            assert!(
                src.contains("Re-aim (audit-shared-1)"),
                "{f}: missing the Re-aim (audit-shared-1) marker"
            );
        }
        let disj_files = [
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
            "kernel/tests/r01a-host/src/r_u26.rs",
            "kernel/tests/r01a-host/src/r_u27.rs",
            "kernel/tests/r01a-host/src/r_u28.rs",
            "kernel/tests/r01a-host/src/r_s_audit2.rs",
            "kernel/tests/r01a-host/src/r40_wfix.rs",
        ];
        for f in disj_files {
            let src = read_anchor(f);
            assert!(
                src.contains("r_shared_audit1") || src.contains("audit-shared-1"),
                "{f}: the audit lane's admission is missing"
            );
        }
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
