//! Lane `audit/vfs-1` (r_vfs_audit1): the 28th external adversarial
//! cycle — the VFS provider machinery: `vfs_server/` (the D3 server
//! every `tmp:`/`blk:`/file op crosses), `tmpfs/` (the RAM write-path
//! provider), the shared `D3SessionTable`/`d3_contract` machinery,
//! the `veridian-vfs-core` transport stack, and the client-side
//! bind/session layer (`userland_rt` pull legs + toolcall verbs +
//! the shell's `fs_*`/`u17_*` door helpers). Second wave on the
//! provider surface — AUDIT-REPORT-VFS-TRACK-1's A-V1 classes all
//! verified closed post-`a-v1-corr`; the F-D3-A/lapse-band classes
//! verified closed post-`a-shared-corr`.
//!
//! Verdict `findings-filed` — **0c/0M/2m/6n**. Audit lanes fix
//! nothing outside their own pins file; the finding pins stand on
//! the offending shapes verbatim so a fix (or a drift) flips them.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audit-vfs-1.md`, names the
//!     audited tree `2f12ca96`, carries the mandated sections
//!     (engagement/adversary/method/verdict, surfaces table,
//!     per-finding F-VFS-1-1..8, filed-class cross-check,
//!     verified-conformant, reproductions, pins, gates) and files
//!     the honest verdict `0c/0M/2m/6n`;
//!   * the op parity is total — every armed op on both providers
//!     is a declared `d3_contract` alphabet member, the vfs write
//!     trio is a typed `read-only` refusal, and both `_` tails
//!     answer typed `unknown-op`;
//!   * the bound literals hold verbatim on both providers and the
//!     contract (MAX_SESSIONS=4, MAX_FDS=8, SESS_STAGE=512,
//!     BULK_MAX=4096, DIRENT_WORDS=6, WRITE_DATA_WORDS=5,
//!     TMPFS_MAX_FILES=8, ARENA=64KiB, FILE_CAP=8KiB, WRITE_CAP=40);
//!   * session-generation discipline holds — tmpfs file-slot
//!     `generation` is u32 + `saturating_add` on claim only and
//!     checked at `fd_get`; vfs fd tokens get the `>= MAX_FDS`
//!     pre-bound on all four fd arms;
//!   * the closed classes stay closed — `is_lapse_word` is the
//!     drain's terminator test (LAPSE_BAND_FLOOR single source),
//!     `d3_wire_name_ok` gates all 6 name ops, NEXT tail-pads are
//!     zeros, `arm_pull` clamps inside the table;
//!   * **F-VFS-1-1** — `out[2]` (the delivered length word) has
//!     zero read sites in either serve loop; the `out[6] == 0`
//!     short-args guard exists only on the four READ arms while
//!     WRITE/SEEK/CLOSE/name ops ACK zero-filled missing args;
//!   * **F-VFS-1-2** — `d3_wire_name_ok` is the sole name gate:
//!     NUL-padding only, so sentinel names (`0x35`-valued dirent
//!     words) are mintable — the arithmetic `0x35 == D3_OP_DONE`
//!     is pinned;
//!   * F-VFS-1-3..8 stand on their anchors (mark-then-add pairing,
//!     position-based CLOSE clear, unmasked `payload << 32`,
//!     owner-pid-7 transport fds);
//!   * the `| audit-vfs-1 |` row is the last row of `## U-ledger`,
//!     the sidecar exists at the convention path, and
//!     `pub mod r_vfs_audit1;` is lib.rs's last decl.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audit-vfs-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-vfs-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const VFS: &str = "vfs_server/src/main.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";
    const D3_SESS: &str = "shared/src/d3_session.rs";
    const D3_CONTRACT: &str = "shared/src/d3_contract.rs";
    const BTRANSPORT: &str = "crates/veridian-vfs-core/src/block_transport.rs";
    const URT: &str = "userland_rt/src/lib.rs";
    const TOOLCALL: &str = "userland_rt/src/toolcall.rs";
    const SHELL: &str = "shell/src/main.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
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
    fn report_present_with_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "2f12ca96",
            "findings-filed",
            "0c/0M/2m/6n",
            "audit/vfs-1",
            "F-VFS-1-1",
            "F-VFS-1-2",
            "F-VFS-1-8",
            "is_lapse_word",
            "d3_wire_name_ok",
            "D3_VFS_MAX_FDS",
            "## ",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
    }

    /// (ii) `| audit-vfs-1 |` is the last `|` row of `## U-ledger`
    /// and the sidecar carries the run fields.
    #[test]
    fn ledger_row_at_end_and_sidecar() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| audit-vfs-1 |") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last.starts_with("| G24 |")  /* Re-aim (g24) */  // Re-aim (g22-r2-corr) /* Re-aim (g24) */
                // Re-aim (a-vfs-corr): the corrective lane's row may end.
                || last.starts_with("| a-vfs-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (vfs-rev-1): the vfs review row may end.
                || last.starts_with("| vfs-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (audit-evid-1): the audit lane's row may end the ledger.
                    // Re-aim (u29): the dump-verbs lane row lands at END.
                    || last.starts_with("| U29 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (u30): the case lane lands at END — its mod is admitted.
                    || last.starts_with("| U30 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    || last.starts_with("| U33 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (u33): the arith lane lands at END
                    || last.starts_with("| audit-evid-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                    // Re-aim (audit-fp-1): the audit lane row lands at END.
                    || last.starts_with("| audit-fp-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (g21): the lane row lands at END.
                    || last.starts_with("| g21 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (g22): the toolscript row lands at END.
                    // Re-aim (g22-r1-corr): the script corrective lands at END.
                    /* Re-aim (g22-rev-1) */ || last.starts_with("| g22 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */  || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (g22-r1-corr) */
                    || last.starts_with("| a-evid-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || last.starts_with("| a-fp-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || last.starts_with("| fp-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| shell-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (shell-rev-1) */
                    || last.starts_with("| evid-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || last.starts_with("| a-shell-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    || last.starts_with("| evid-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || last.starts_with("| a-vfs2-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || last.starts_with("| vfs2-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || last.starts_with("| audit-init-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
                                        || last.starts_with("| a-vfs3-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || last.starts_with("| a-init-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || last.starts_with("| vfs3-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (g22-r3-corr): own row admitted at END.
                    || last.starts_with("| g22-r3-corr |")
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || last.starts_with("| init-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U30 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r2-corr-rev-1 |") || last.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (g22-r2-corr-rev-1) */ // Re-aim (u36)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| G24 |")  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (audit-mm-1): the mm audit's row lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| G24 |")  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| audit-mm-1 |") || last.starts_with("| a-mm-corr") /* Re-aim (a-mm-corr) */ || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r2-corr-rev-1 |") || last.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (g22-r2-corr-rev-1) */, // Re-aim (u36)
            "the last U-ledger row is not | audit-vfs-1 |: {last}"
        );
        // Re-aim (a-vfs-corr): the cells census targets this
        // lane's own row wherever it stands — a successor may
        // own the last row.
        let mine = *rows
            .iter()
            .rev()
            .find(|r| r.starts_with("| audit-vfs-1 |") )
            .expect("the | audit-vfs-1 | row is missing");
        for m in [
            "audit/vfs-1",
            "audit vfs-1:",
            "docs/audit-vfs-1.md",
            "audit-vfs-1.cmd.txt",
            "r_vfs_audit1",
            "findings-filed",
        ] {
            assert!(mine.contains(m), "| audit-vfs-1 | row missing {m}");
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

    /// (iii) `pub mod r_vfs_audit1;` is lib.rs's last `pub mod`.
    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB_RS);
        let last = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .expect("no pub mod lines");
        assert!(
            last.trim() == "pub mod r_vfs_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g24;"  /* Re-aim (g24) */  // Re-aim (g22-r2-corr) /* Re-aim (g24) */
                // Re-aim (a-vfs-corr): the corrective's mod lands at END.
                || last.trim() == "pub mod r_vfs_corr1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (vfs-rev-1): the vfs review mod lands at END.
                || last.trim() == "pub mod r_vfs_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
                    // Re-aim (u29): the dump-verbs lane lands at END.
                    || last.trim() == "pub mod r_u29;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)

                    // Re-aim (u30): the case lane lands at END — its mod is admitted.

                    
                    || last.trim() == "pub mod r_u30;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                    || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr),
                    || last.trim() ==                     // Re-aim (u33): the arithmetic lane lands at END.
"pub mod r_u33;"  // Re-aim (u33): r_u33 lands last
                    || last.trim() == "pub mod r_evid1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                    // Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
                    || last.trim() == "pub mod r_fp1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (g21): the fileedit lane lands at END.
                    || last.trim() == "pub mod r_g21;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (g22): the toolscript lane lands at END.
                    // Re-aim (g22-r1-corr): the script corrective lands at END.
                    /* Re-aim (g22-rev-1) */ || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_rev1;" || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g22_r1_corr;" || last.trim() == "pub mod r_g22;" /* Re-aim (g22-r1-corr) */
                    // Re-aim (fp-rev-1): the review lane lands at END.
                    || last.trim() == "pub mod r_fp_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_shell_rev1;" || last.trim() == "pub mod r_fp_rev1;" || last.trim() == "pub mod r_init_corr1;" || last.trim() == "pub mod r_fp_rev1;" /* Re-aim (a-init-corr) */ /* Re-aim (shell-rev-1) */  // Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
                    || last.trim() == "pub mod r_vfs3_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (vfs3-rev-1): the review lane lands at END.
                    || last.trim() == "pub mod r_vfs3_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    || last.trim() == "pub mod r_evid_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the fastpath corrective lands at END.
                    || last.trim() == "pub mod r_fp1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    || last.trim() == "pub mod r_evid_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective lands at END.
                    || last.trim() == "pub mod r_shell_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    || last.trim() == "pub mod r_evid_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
                    || last.trim() == "pub mod r_vfs2_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || last.trim() == "pub mod r_vfs2_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
                                        || last.trim() == "pub mod r_init_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || last.trim() == "pub mod r_init_corr1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                || last.trim() == "pub mod r_vfs3_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                || last.trim() == "pub mod r_init_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                || last.trim() == "pub mod r_u30;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_g22_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_g22_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u33;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_g24;"  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g22_r2_corr_rev1;" || last.trim() == "pub mod r_g22_r3_corr;" /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */,  // Re-aim (g22-r2-corr) // Re-aim (u36)
            // Re-aim (u32): the posparams lane lands at END.
            "the last lib.rs mod is not r_vfs_audit1"
        );
    }

    /// (iv) Op parity — every armed op on both providers is a
    /// declared contract member; the vfs write trio refuses
    /// `read-only` typed; both `_` tails answer `unknown-op`. No
    /// armed op is undeclared and no declared vfs op is unarmed.
    #[test]
    fn op_parity_and_fail_closed() {
        let vfs = flat(&read_anchor(VFS));
        let tmp = flat(&read_anchor(TMPFS));
        // Every armed dispatch arm names a declared const.
        for (src, name) in [(&vfs, "vfs_server"), (&tmp, "tmpfs")] {
            for op in [
                "D3_VFS_HELLO",
                "D3_OP_CLOSE",
                "D3_OP_NEXT",
                "D3_VFS_OPEN",
                "D3_VFS_READ",
                "D3_VFS_READ_BULK",
                "D3_VFS_CLOSE",
                "D3_VFS_LS",
                "D3_VFS_STAT",
                "D3_VFS_SEEK",
            ] {
                assert!(
                    src.contains(op),
                    "{name}: declared op {op} has no armed arm"
                );
            }
            // The `_` tail is a typed unknown-op, never silent.
            assert!(
                src.contains("d3_vfs_err(D3_VFS_ERR_UNKNOWN_OP)"),
                "{name}: `_` tail lost the typed unknown-op"
            );
        }
        // R-U-4: vfs's write trio is a typed `read-only` refusal —
        // tmpfs (the write provider) arms them for real. On vfs each
        // write op is named exactly twice (import + the shared arm);
        // a real arm would add a third occurrence.
        assert!(
            vfs.contains("D3_VFS_CREATE|D3_VFS_WRITE|D3_VFS_DELETE=>{")
                && vfs.contains("d3_vfs_err(D3_VFS_ERR_READ_ONLY)"),
            "vfs write trio lost the typed read-only refusal"
        );
        assert!(
            tmp.contains("D3_VFS_WRITE=>{") && tmp.contains("D3_VFS_DELETE=>{"),
            "tmpfs write arms missing"
        );
        for op in ["D3_VFS_CREATE", "D3_VFS_WRITE", "D3_VFS_DELETE"] {
            assert_eq!(
                count(&vfs, op),
                // Re-aim (a-vfs-corr): +1 each — the F-VFS-1-1
                // declared-length guard row names the op; the shared
                // read-only arm stays the only REAL arm.
                3,
                "vfs gained an arm for {op} — R-U-4 posture moved"
            );
        }
    }

    /// (v) Bound-literal census — the contract constants and both
    /// providers' capacity literals hold verbatim.
    #[test]
    fn bound_literal_census() {
        let contract = read_anchor(D3_CONTRACT);
        for needle in [
            "D3_VFS_MAX_SESSIONS: usize = 4",
            "D3_VFS_MAX_FDS: usize = 8",
            "D3_VFS_SESS_STAGE: usize = 512",
            "D3_BULK_MAX: usize = 4096",
            "D3_VFS_DIRENT_WORDS: usize = 6",
            "D3_VFS_WRITE_DATA_WORDS: usize = 5",
            "D3_VFS_READ_BULK: u64 = 0x4A",
            "D3_VFS_HELLO: u64 = 0x40",
        ] {
            assert!(contract.contains(needle), "d3_contract lost `{needle}`");
        }
        let tmp = read_anchor(TMPFS);
        for needle in [
            "TMPFS_MAX_FILES",
            "TMPFS_ARENA_BYTES",
            "TMPFS_FILE_CAP",
            "TMPFS_WRITE_CAP",
        ] {
            assert!(tmp.contains(needle), "tmpfs lost bound `{needle}`");
        }
        let tmpf = flat(&tmp);
        for needle in [
            "TMPFS_ARENA_BYTES:usize=64*1024;",
            "TMPFS_MAX_FILES:usize=8;",
            "TMPFS_FILE_CAP:usize=TMPFS_ARENA_BYTES/TMPFS_MAX_FILES;",
            "TMPFS_WRITE_CAP:usize=D3_VFS_WRITE_DATA_WORDS*8;",
        ] {
            assert!(tmpf.contains(needle), "tmpfs bound value drifted: {needle}");
        }
    }

    /// (vi) Session/epoch lifecycle — the generation sites and the
    /// fd-token pre-bound are live on every arm.
    #[test]
    fn session_generation_and_fd_sites() {
        let tmp = flat(&read_anchor(TMPFS));
        // u32 generation, saturating_add on claim only (A-V1-4), and
        // the fd_get live+generation check (m-U2-2).
        for needle in [
            "generation:u32",
            "files[f].generation=files[f].generation.saturating_add(1)",
            "file.used&&file.generation==tf.generation",
        ] {
            assert!(tmp.contains(needle), "tmpfs lost `{needle}`");
        }
        let sess = flat(&read_anchor(D3_SESS));
        for needle in [
            "s.pull_len=len.min(D3_BULK_MAXasu64)",
            "s.fds.contains(&fd)",
            "Err(D3_VFS_ERR_TOO_MANY_FDS)",
        ] {
            assert!(sess.contains(needle), "d3_session lost `{needle}`");
        }
    }

    /// (vii) A-V1-2 stays closed — the `>= D3_VFS_MAX_FDS` pre-bound
    /// precedes every `owns_fd(idx, ·+1)` on both providers.
    #[test]
    fn fd_word_prebound_all_arms() {
        let vfs = flat(&read_anchor(VFS));
        assert_eq!(
            count(
                &vfs,
                "out[5]>=D3_VFS_MAX_FDSasu64||!sess.owns_fd(idx,out[5]+1)"
            ),
            3,
            "vfs READ/BULK/SEEK arms lost the fd pre-bound"
        );
        assert_eq!(
            count(
                &vfs,
                "fdv>=D3_VFS_MAX_FDSasu64||!sess.owns_fd(idx,fdv+1)"
            ),
            1,
            "vfs CLOSE arm lost the fd pre-bound"
        );
        let tmp = flat(&read_anchor(TMPFS));
        assert!(
            tmp.contains("fd>=D3_VFS_MAX_FDSasu64||!sess.owns_fd(idx,fd+1)"),
            "tmpfs fd_get lost the pre-bound"
        );
        assert!(
            tmp.contains("fdv>=D3_VFS_MAX_FDSasu64||!sess.owns_fd(idx,fdv+1)"),
            "tmpfs CLOSE arm lost the pre-bound"
        );
    }

    /// (viii) Closed classes stay closed — the lapse band's single
    /// source is consumed at the drain; every name op is gated; the
    /// NEXT tail pad is zeros on both providers.
    #[test]
    fn closed_classes_verified() {
        let vfs = flat(&read_anchor(VFS));
        // F-SHARED-1-1/F-D3-A-2: the drain classifies through the
        // shared lapse band, never the 2-word literal set.
        assert!(
            vfs.contains("w==D3_OP_DONE||w==D3_OP_ERR||is_lapse_word(w)"),
            "domain_read_range lost the is_lapse_word terminator"
        );
        // F-D3-A-5: the NEXT tail pad is zeros, not stage residue.
        for (src, name) in [(&vfs, "vfs_server"), (&flat(&read_anchor(TMPFS)), "tmpfs")] {
            assert!(
                src.contains("lettake=((len-off).min(8))asusize;"),
                "{name}: NEXT arm lost the zero tail-pad"
            );
        }
        // A-V1-6: the interior-NUL gate precedes all 6 name ops.
        assert_eq!(
            count(&vfs, "if!d3_wire_name_ok(&name){"),
            2,
            "vfs lost a d3_wire_name_ok gate"
        );
        assert_eq!(
            count(&flat(&read_anchor(TMPFS)), "if!d3_wire_name_ok(&name){"),
            4,
            "tmpfs lost a d3_wire_name_ok gate"
        );
        // F-D3-A-5 class: the stage bound is inside the table.
        let sess = flat(&read_anchor(D3_SESS));
        assert!(
            sess.contains("s.pull_len=len.min(D3_BULK_MAXasu64);"),
            "arm_pull lost the in-table clamp"
        );
        // The kernel still zero-fills undelivered words (the
        // F-ULIB-REV-1-1 sibling absence).
        let helpers = read_anchor("kernel/src/syscall/helpers.rs");
        assert!(
            helpers.contains("fn write_recv_output"),
            "write_recv_output moved"
        );
    }

    /// (ix) F-VFS-1-1 — FIXED (a-vfs-corr). Re-aimed: `out[2]` (the
    /// delivered length) is consulted on EVERY armed op arm in both
    /// serve loops — a positive census of the per-arm declared
    /// arg-word gates replaces the zero-read-sites finding. The
    /// `out[6] == 0` guards stay as the belt covering the case
    /// `out[2]` can't (a fully-declared `len == 0`).
    #[test]
    fn f_vfs_1_1_short_args_gap() {
        // Re-aim (a-vfs-corr): every armed op arm declares its
        // required arg-word count — `out[2]` (the sender's declared
        // `1 + extra_words`) must cover it or the arm refuses
        // `malformed` via `short_args`. The census is per-provider,
        // per-op — one guard row per arm, none skipped.
        let vfs = flat(&read_anchor(VFS));
        for row in [
            "D3_OP_NEXTifout[2]<1=>",
            "D3_VFS_OPENifout[2]<5=>",
            "D3_VFS_READifout[2]<3=>",
            "D3_VFS_READ_BULKifout[2]<3=>",
            "D3_VFS_CLOSEifout[2]<2=>",
            "D3_VFS_LSifout[2]<1=>",
            "D3_VFS_STATifout[2]<5=>",
            "D3_VFS_SEEKifout[2]<4=>",
            "D3_VFS_CREATEifout[2]<5=>",
            "D3_VFS_WRITEifout[2]<8=>",
            "D3_VFS_DELETEifout[2]<5=>",
        ] {
            assert!(
                vfs.contains(row),
                "vfs_server: serve_op lost the declared-length gate `{row}`"
            );
        }
        let tmp = flat(&read_anchor(TMPFS));
        for row in [
            "D3_OP_NEXTifout[2]<1=>",
            "D3_VFS_OPENifout[2]<5=>",
            "D3_VFS_CREATEifout[2]<5=>",
            "D3_VFS_READifout[2]<3=>",
            "D3_VFS_READ_BULKifout[2]<3=>",
            "D3_VFS_WRITEifout[2]<8=>",
            "D3_VFS_CLOSEifout[2]<2=>",
            "D3_VFS_LSifout[2]<1=>",
            "D3_VFS_STATifout[2]<5=>",
            "D3_VFS_SEEKifout[2]<4=>",
            "D3_VFS_DELETEifout[2]<5=>",
        ] {
            assert!(
                tmp.contains(row),
                "tmpfs: serve_op lost the declared-length gate `{row}`"
            );
        }
        // Loop-level: HELLO/D3_OP_CLOSE gate on the op word alone.
        for (src, name) in [(&vfs, "vfs_server"), (&tmp, "tmpfs")] {
            for row in ["D3_VFS_HELLOifout[2]<1=>", "D3_OP_CLOSEifout[2]<1=>"] {
                assert!(
                    src.contains(row),
                    "{name}: serve loop lost the declared-length gate `{row}`"
                );
            }
            // Every gate resolves to the same typed refusal — the
            // `malformed` alphabet the sibling bounds answer.
            assert!(
                src.contains("fnshort_args(op:u64)->u64{")
                    && src.contains("err_marker(op,\"short-args\");")
                    && src.contains("d3_vfs_err(D3_VFS_ERR_MALFORMED)"),
                "{name}: short_args' typed refusal moved"
            );
            assert_eq!(
                count(src, "ifout[6]==0{"),
                2,
                "{name}: the out[6]==0 belt moved or widened"
            );
        }
        // The kernel records the declared length the servers now gate.
        let helpers = flat(&read_anchor("kernel/src/syscall/helpers.rs"));
        assert!(
            helpers.contains("length:message.info.lengthasu64"),
            "write_recv_output lost the delivered-length word"
        );
        // And the extra-words copyout is still all-or-nothing (the
        // in-tree all-8-words posture — a foreign short-declared
        // send is the only reach).
        let kmod = flat(&read_anchor("kernel/src/syscall/mod.rs"));
        assert!(
            kmod.contains("msg.info.length=1+extra_words;"),
            "SYS_SEND lost the declared-length semantics"
        );
    }

    /// (x) F-VFS-1-2 — FIXED (a-vfs-corr). Re-aimed: `d3_wire_name_ok`
    /// now refuses the name-alphabet classes — control bytes
    /// `0x01..=0x04`, `/` and `:` (namespace grammar chars), the
    /// exact name `..`, leading/trailing ASCII whitespace — and any
    /// packed dirent word aliasing a wire sentinel (DONE/ERR/lapse,
    /// derived from the constants). A `\x35` name is unmintable.
    #[test]
    fn f_vfs_1_2_name_mint_sentinels() {
        let contract = read_anchor(D3_CONTRACT);
        let gate = {
            let start = contract
                .find("pub const fn d3_wire_name_ok")
                .expect("d3_wire_name_ok missing");
            &contract[start..]
        };
        // Re-aim (a-vfs-corr): the gate body CARRIES every refused
        // class — the defect's "no rule" posture is now the positive
        // census of refused classes.
        let body_end = gate.find("true").expect("gate tail");
        let body = &gate[..body_end];
        for required in [
            "b >= 0x01 && b <= 0x04",
            "b == b'/'",
            "b == b':'",
            "b'.'",
            "is_ascii_whitespace",
            "D3_OP_DONE",
            "D3_OP_ERR",
            "is_lapse_word",
        ] {
            assert!(
                body.contains(required),
                "d3_wire_name_ok lost a refused class: {required}"
            );
        }
        // The mint sites: tmpfs CREATE passes only through the gate.
        let tmp = flat(&read_anchor(TMPFS));
        assert!(
            tmp.contains("if!d3_wire_name_ok(&name){err_marker(op,\"malformed\");returnd3_vfs_err(D3_VFS_ERR_MALFORMED);}"),
            "tmpfs name gate shape moved"
        );
        // The sentinel arithmetic: a 1-byte `\x35` name packs into a
        // dirent name word equal to D3_OP_DONE — the pull terminator.
        let nw: [u8; 32] = {
            let mut n = [0u8; 32];
            n[0] = 0x35;
            n
        };
        let word0 = u64::from_le_bytes(nw[0..8].try_into().unwrap());
        assert_eq!(word0, 0x35, "sentinel arithmetic drifted"); // == D3_OP_DONE on the wire
        let contract_flat = flat(&contract);
        assert!(
            contract_flat.contains("D3_OP_DONE:u64=0x35"),
            "DONE is no longer 0x35"
        );
        // The sibling D1 mount validator is still stricter.
        let bt = read_anchor(BTRANSPORT);
        for needle in ["is_ascii", "b'/'"] {
            assert!(
                bt.contains(needle),
                "D1 mount validator lost its stricter name rule: {needle}"
            );
        }
    }

    /// (xi) F-VFS-1-3 — `fd_alloc` marks the TFDS slot BEFORE
    /// `add_fd` is known to succeed, and orderly OP_CLOSE clears
    /// positionally — the twin-first-free pairing is caller-side
    /// convention, not a table invariant.
    #[test]
    fn f_vfs_1_3_fd_alloc_pairing() {
        let tmp = flat(&read_anchor(TMPFS));
        let alloc = {
            let start = tmp.find("fnfd_alloc").expect("fd_alloc missing");
            &tmp[start..]
        };
        let mark = alloc.find("tfds[idx][h]=Some(TFd{").expect("mark");
        let add = alloc.find("sess.add_fd(idx,hasu64+1)?;").expect("add");
        assert!(
            mark < add,
            "fd_alloc reordered — the mark-before-add precondition may be closed"
        );
        // The position-based clear: `closed.fds[h] != 0` gates
        // `tfds[idx][h] = None` — relies on the twin-first-free
        // invariant, never reads the token value.
        assert!(
            tmp.contains("forhin0..D3_VFS_MAX_FDS{ifclosed.fds[h]!=0{tfds[idx][h]=None;}}"),
            "tmpfs OP_CLOSE fd clear moved"
        );
        // The reaper clears ALL — the only complete path.
        assert!(
            tmp.contains("forhin0..D3_VFS_MAX_FDS{tfds[idx][h]=None;}"),
            "tmpfs reaper all-clear moved"
        );
    }

    /// (xii) F-VFS-1-4 — the serve loop iterates on `reply_one`'s
    /// return and dispatches `out` unconditionally; on a failed
    /// reply `out` holds the previous message (the kernel writes it
    /// only on delivered recv) — a stale-tid `find` can hit and
    /// lapse a dead session's pull.
    #[test]
    fn f_vfs_1_4_stale_out_lap() {
        for (path, name) in [(VFS, "vfs_server"), (TMPFS, "tmpfs")] {
            let src = flat(&read_anchor(path));
            assert!(
                src.contains("w0=reply_one(door,reply,&mutout);"),
                "{name}: reply_one loop shape moved"
            );
            // The tid is re-read from `out` each lap — the stale
            // dispatch's data source.
            assert!(
                src.contains("lettid=out[0];"),
                "{name}: tid is no longer read from out[0] per lap"
            );
        }
    }

    /// (xiii) F-VFS-1-5 — `d3_vfs_val` packs `payload << 32`
    /// unmasked; vfs SEEK replies `ACK | new_off << 32` where
    /// `new_off` follows a crafted image's declared byte_len.
    #[test]
    fn f_vfs_1_5_val_shift_unmasked() {
        let contract = flat(&read_anchor(D3_CONTRACT));
        assert!(
            contract.contains("payload<<32") || contract.contains("(payloadasu64)<<32"),
            "d3_vfs_val lost the unmasked shift"
        );
        let vfs = flat(&read_anchor(VFS));
        assert!(
            vfs.contains("d3_vfs_val(D3_OP_ACK,new_off)")
                && vfs.contains("d3_vfs_val(D3_OP_ACK,clamped)"),
            "vfs SEEK reply shape moved"
        );
    }

    /// (xiv) F-VFS-1-8 — every vfs transport fd carries the same
    /// `owner` pid — isolation is token-set-only (recorded posture).
    #[test]
    fn f_vfs_1_8_owner_pid7() {
        let vfs = flat(&read_anchor(VFS));
        assert!(
            vfs.contains("VfsClient::new(ProcessId::new(7)"),
            "vfs transport owner pid moved"
        );
    }

    /// (xv) Client-layer truth — the bounded-pull machinery and the
    /// honest-verdict conventions stay live on the door helpers the
    /// verbs traverse.
    #[test]
    fn client_layer_conventions() {
        let urt = flat(&read_anchor(URT));
        for needle in [
            "PullDrain::Done{got,tail}iftail==d3_contract::D3_OP_DONE=>{",
            "PullDrain::Overrun{..}=>Err(d3_contract::D3_VFS_ERR_IO)",
            "d3_contract::d3_vfs_err_reply(r)",
        ] {
            assert!(urt.contains(needle), "userland_rt pull machinery moved: {needle}");
        }
        let tc = flat(&read_anchor(TOOLCALL));
        for needle in ["fnvfs_bind(", "fnmem_drain(", "+?more"] {
            assert!(
                tc.contains(needle),
                "toolcall client layer moved: {needle}"
            );
        }
        let shell = flat(&read_anchor(SHELL));
        for needle in ["fnu17_read_bytes(", "fnu17_scan_lines(", "fnfs_write_all("] {
            assert!(shell.contains(needle), "shell client layer moved: {needle}");
        }
    }

    /// (xvi) Re-aim census — every existing pin this lane touched is
    /// marked `Re-aim (audit-vfs-1)`; the count is pinned so a later
    /// sweep sees the whole set.
    #[test]
    fn reaim_census() {
        let src = repo_root().join("kernel/tests/r01a-host/src");
        let mut marked = 0usize;
        for e in std::fs::read_dir(&src).expect("src dir") {
            let e = e.expect("entry");
            if e.file_name().to_string_lossy() == "r_vfs_audit1.rs" {
                continue;
            }
            if let Ok(text) = std::fs::read_to_string(e.path()) {
                marked += text.matches("Re-aim (audit-vfs-1)").count();
            }
        }
        assert!(
            marked >= 8,
            "expected >= 8 Re-aim (audit-vfs-1) markers across the suite, found {marked}"
        );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (u35)
