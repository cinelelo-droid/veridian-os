//! r_audit_merge1 — lane audit-merge-1 (audit/merge-1): merge-fidelity
//! audit over `origin/hoplite/parion-f1e092d0` first-parent merges
//! 4dc3cb8c..7b645278 (40 merges). Motivation: W4CR-1 — merge 5034c8e9
//! ("merge class-rrc", landed on mainline by 69e31910) resolved
//! kernel/src/syscall/mod.rs to one side and silently dropped all five
//! U-4 `uart_claim_poll` call sites; a `Re-aim (merge class-rrc)` edit
//! then ratified the loss with the claim "the invariant is maintained
//! inside the recompute hold" — mechanically FALSE (the merged
//! `recompute_ioport_ranges` body contains zero `uart` references).
//!
//!   * Method: per merge M(P1,P2) with base B — (a) every line P1
//!     added over B must survive in M (added-line census); (b) no
//!     both-sides-touched production file may emerge byte-identical
//!     to one parent (resolve-to-one-side census); (c) no production
//!     file P1 added over B may be missing or P2-deleted in M;
//!     (d) re-aim comments asserting a removal carry a mechanically
//!     verifiable replacement claim, and the claim is re-checked here.
//!     Scope: kernel/src, shared/, shell/, init/, registry/,
//!     userland_rt/, crates/ — pins/ledger/docs excluded.
//!   * Result: 38/40 merges clean; bc9f9239f's union resolution verified
//!     (TOOL_VERBS keeps both `sysinfo` and `search`); 69e31910 is the
//!     violation carrier (F-AM1-1, being fixed on corr/wave4-r2);
//!     F-AM1-2 records the disjunct-admission re-aim pattern.
//!   * These pins bind the poll sites so a future merge cannot
//!     drop them silently: the RESTORED seven-site census (mod.rs 4 +
//!     sched/mod.rs 1 + scheduler.rs 2 — corr/wave4-r2 landed at merge
//!     `c566dea3`, `Re-aim (merge audit-merge)` on the census pin), the
//!     serial.rs claim machinery, the g/25+g/26 union verbs, the
//!     documented class-rrc replacement shape, and the five recompute
//!     call sites that funnel through the poll-carrying chokepoint.
//!   * `| audit-merge-1 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-1.cmd.txt` holds the
//!     verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const SERIAL: &str = "kernel/src/serial.rs";
    const MODRS: &str = "kernel/src/syscall/mod.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REPORT: &str = "docs/audits/AUDIT-MERGE-1.md";
    const CALL: &str = "crate::serial::uart_claim_poll()";

    /// Slice a `fn` body: from `sig` to the next outdented item line.
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let rest = &src[start..];
        let end = rest.find("\n}\n").map(|i| i + 3).unwrap_or(rest.len());
        &rest[..end]
    }

    /// Slice a `pub const` array literal: from the decl to `];`.
    fn const_arr<'a>(src: &'a str, name: &str) -> &'a str {
        let start = src.find(name).unwrap_or_else(|| panic!("{name} missing"));
        let rest = &src[start..];
        let end = rest.find("];").map(|i| i + 2).unwrap_or(rest.len());
        &rest[..end]
    }

    /// F-AM1-1 evidence pin — the U-4 poll sites, RESTORED state.
    /// Re-aim (merge audit-merge): corr/wave4-r2 closed W4CR-1 at
    /// merge `c566dea3` — syscall/mod.rs carries exactly 4 polls (the
    /// ENABLE fused success arm, recompute_ioport_ranges' single
    /// post-hold exit chokepoint, both self-test set_cspace sites),
    /// sched/mod.rs carries 1 (the ipc probe's set_cspace), and the
    /// two original scheduler.rs sites survive. The kernel/src-wide
    /// census is confined to exactly those three files — a site
    /// appearing anywhere else or any count drift trips here.
    #[test]
    fn uart_surviving_sites_pinned() {
        let sched = read_anchor(SCHED);
        assert_eq!(
            sched.matches(CALL).count(),
            2,
            "scheduler.rs surviving uart_claim_poll sites drifted"
        );
        // Re-aim (merge audit-merge): per-file exact counts at the
        // restored state — stronger than the degraded survivor census.
        assert_eq!(
            read_anchor(MODRS).matches(CALL).count(),
            4,
            "syscall/mod.rs restored uart_claim_poll sites drifted"
        );
        assert_eq!(
            read_anchor("kernel/src/sched/mod.rs").matches(CALL).count(),
            1,
            "sched/mod.rs restored uart_claim_poll site drifted"
        );
        let ser = read_anchor(SERIAL);
        for needle in [
            "static UART_CLAIMED: AtomicBool",
            "UART_HELD_RING_BYTES",
            "pub fn uart_claim_poll()",
            "pub fn dump_held_ring()",
            "[uart] released, ",
        ] {
            assert!(
                ser.contains(needle),
                "serial.rs claim machinery lost {needle}"
            );
        }
        // Whole-kernel census: call sites may live ONLY in the three
        // pinned files — syscall/mod.rs, sched/scheduler.rs,
        // sched/mod.rs (Re-aim (merge audit-merge): restored state).
        let mut total = 0usize;
        let mut stack = vec![repo_root().join("kernel/src")];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    let text = String::from_utf8_lossy(&bytes);
                    let n = text.matches(CALL).count();
                    if n > 0 {
                        assert!(
                            p.ends_with("syscall/mod.rs")
                                || p.ends_with("sched/scheduler.rs")
                                || p.ends_with("sched/mod.rs"), /* Re-aim (merge audit-merge): the sched/mod.rs probe site is part of the restored census */
                            "uart_claim_poll site escaped the pinned files: {p:?}"
                        );
                        total += n;
                    }
                }
            }
        }
        assert_eq!(total, 7, "kernel/src poll-site census drifted"); // Re-aim (merge audit-merge): 4+1+2 restored
    }

    /// F-AM1-1 reach pin — the five mutation paths that lost their
    /// poll. `recompute_ioport_ranges();` still has exactly five call
    /// sites in syscall/mod.rs; the fused single-hold body keeps its
    /// documented replacement shape. When corr/wave4-r2 restores the
    /// polls the site count must still be five (a dropped CALLER is a
    /// fresh loss), and the recompute body must still carry the hold.
    #[test]
    fn recompute_reach_and_replacement_shape() {
        let s = read_anchor(MODRS);
        assert_eq!(
            s.matches("recompute_ioport_ranges();").count(),
            5,
            "recompute_ioport_ranges caller census drifted"
        );
        let body = fn_body(&s, "fn recompute_ioport_ranges()");
        for needle in [
            "crate::cap::space::CAP_SPACE.lock()",
            "with_tcb_mut(idx",
            "cap_usable(&root_cap)",
            "cspace_root.clone()",
        ] {
            assert!(
                body.contains(needle),
                "recompute lost its documented replacement {needle}"
            );
        }
    }

    /// bc9f9239f union verified — the g/26-search merge resolved
    /// assist_toolcall.rs as a true union: TOOL_VERBS keeps both the
    /// P1-side `sysinfo` verb and the P2-side `search` verb, and the
    /// repair-snap list keeps both. A one-sided resolution here is
    /// exactly the W4CR-1 class; pin it stays impossible.
    #[test]
    fn g26_union_verbs_both_survive() {
        let s = read_anchor(TOOLCALL);
        let verbs = const_arr(&s, "pub const TOOL_VERBS");
        assert!(
            verbs.contains("\"sysinfo\"") && verbs.contains("\"search\""),
            "TOOL_VERBS lost a merged verb"
        );
        let snap = const_arr(&s, "pub const TOOL_REPAIR_SNAP");
        assert!(
            snap.contains("\"sysinfo\"") && snap.contains("\"search\""),
            "TOOL_REPAIR_SNAP lost a merged verb"
        );
    }

    /// The report must carry the full first-parent table: all 40 merge
    /// subjects classified. Pin the merge-set fingerprint — the merge
    /// count literal and the three classification markers — so the
    /// table can't silently shrink.
    #[test]
    fn report_table_covers_all_merges() {
        let r = read_anchor(REPORT);
        for needle in [
            "4dc3cb8c..7b645278",
            "| 7b645278 |",
            "| 79b8b9ae |",
            "| 4dc3cb8c |",
            "F-AM1-1",
            "VIOLATION",
            "intended",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-1.md missing {needle}");
        }
        // Every first-parent merge row: count `| <8-hex> |` table cells.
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
        assert_eq!(
            rows, 41,
            "merge table row count drifted — re-audit required"
        );
    }

    /// Lane bookkeeping: own mod at lib.rs END, successor_admits MODS
    /// and ROWS members present, ledger row at END, sidecar with gate
    /// tails, `Re-aim (audit-merge-1)` census on the lane's own edits.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        assert!(
            lib.trim_end().ends_with("pub mod r_audit_merge1;")
                || crate::successor_admits(lib.trim_end().lines().last().unwrap_or("").trim_end()), /* Re-aim (audit-merge-2): later lanes admit via successor_admits */
            "r_audit_merge1 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge1\"", "\"| audit-merge-1 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-1 |") || crate::successor_admits(last),
            /* Re-aim (audit-merge-2): later lanes admit via successor_admits */
            "audit-merge-1 must be the ledger END row or a successor"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// `Re-aim (audit-merge-1)` marker census: every hand edit this
    /// lane made outside its own pin file is marked — 3 in lib.rs
    /// (MODS insert, ROWS insert, END decl block) + 2 in
    /// r_vfscore_r2_corr.rs (successor_admits on the END row/mod pins).
    #[test]
    fn reaim_census() {
        let lib = read_anchor(LIB);
        let v2 = read_anchor("kernel/tests/r01a-host/src/r_vfscore_r2_corr.rs");
        assert_eq!(
            lib.matches("Re-aim (audit-merge-1)").count()
                + v2.matches("Re-aim (audit-merge-1)").count(),
            5,
            "Re-aim (audit-merge-1) marker census drifted"
        );
    }
}
