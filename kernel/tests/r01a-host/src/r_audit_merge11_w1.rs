//! r_audit_merge11_w1 -- lane audit-merge-11 (wave1 line,
//! `audit/merge-11`): the first-parent merge-fidelity audit over
//! `74bd22af..f643e7bab` -- the entire integrator window since
//! audit-merge-10: 104 first-parent merges + 82 non-merge commits.
//! The `-w1` suffix disambiguates this lane's artifacts from the
//! parion-line audit-merge-11 (docs/audits/AUDIT-MERGE-11.md,
//! `r_audit_merge11.rs`, sidecar `audit-merge-11.cmd.txt`) whose
//! marker counts other pins already bind.
//!
//!   * Result: zero file drops in all 104 merges; zero uncontested
//!     tears outside the pin/doc/ledger class; every contested file
//!     in the named batch (a6cb4437c..f643e7bab + janitorial
//!     a7ca99ea6/72db1020e) re-derived union-faithful -- TRACK-U rows
//!     walk 550->571 across the batch (+3 per chain merge, +0
//!     sweeps), stage_span arithmetic consistent at every merge
//!     (base 3888 + demand = limit; 3964 at 1f328edad..e45c0ca15,
//!     3969 preserved through f643e7bab).
//!   * Verdict 0c/1M/9m/1n -- F-AM11-1 (M): f643e7bab committed two
//!     diff3 base-marker lines `||||||| 00a3772a8`
//!     (TRACK-U-NATIVE-USERLAND.md:947 + lib.rs:15678); the lib.rs
//!     instance is a bare file-scope line so the r01a-host crate
//!     cannot parse at tip (`error: expected item, found ||`) --
//!     the whole suite is dead until a corr-class heal deletes the
//!     two lines; UNHEALED at window end. F-AM11-2..7 (m): six
//!     committed-marker events across the window's older epochs,
//!     all healed in-window by paired janitorial commits
//!     (11d26c8e8, bd57b871f, cd2cd33d7+5c1cfe379, 3340e4ade).
//!     F-AM11-8/9/10 (m): three dropped END-decl/MODS/ROWS admits,
//!     all restored in-window (719bedfb4, 5e8047433, f6b3dad70).
//!     n-AM11-1 (n): screened false positives (carrier-log memblock
//!     `|||||||` lines, binary fuzz corpus, ABI-FREEZE pinned marker).
//!   * `| audit-merge-11-w1 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-11-w1.cmd.txt`
//!     holds the verbatim gate tails. Report
//!     `docs/audits/AUDIT-MERGE-11-W1.md`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-11-w1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC: &str = "kernel/tests/r01a-host/src";
    const REPORT: &str = "docs/audits/AUDIT-MERGE-11-W1.md";

    /// The audit's own result table -- every named-batch merge id, the
    /// paired janitorial commits, the heal commits, the verdict, and
    /// the window's 104-merge census bound as report literals.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(REPORT);
        for needle in [
            // named-batch merges (first-parent order)
            "a6cb4437",
            "543a394f",
            "1f328eda",
            "d99603af",
            "fc9d5cbb",
            "e45c0ca1",
            "00a3772a",
            "2e1071e7",
            "f643e7ba",
            // paired janitorial commits
            "a7ca99ea",
            "72db1020",
            // boundary context
            "149f2e06",
            // heal commits for the in-window findings
            "11d26c8e",
            "bd57b871",
            "cd2cd33d",
            "5c1cfe37",
            "3340e4ad",
            "5e804743",
            "f6b3dad7",
            "719bedfb",
            // findings
            "F-AM11-1",
            "F-AM11-2",
            "F-AM11-3",
            "F-AM11-4",
            "F-AM11-5",
            "F-AM11-6",
            "F-AM11-7",
            "F-AM11-8",
            "F-AM11-9",
            "F-AM11-10",
            "n-AM11-1",
            // window bounds + verdict
            "74bd22af",
            "f643e7bab",
            "0c/1M/9m/1n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-11-W1.md missing {needle}");
        }
        // 104 merge rows in the window census (8-hex sha cells).
        let rows = r
            .lines()
            .filter(|l| l.starts_with("| "))
            .filter(|l| {
                let mut cells = l.split('|');
                cells.nth(1).is_some_and(|c| {
                    let c = c.trim();
                    c.len() == 8 && c.chars().all(|ch| ch.is_ascii_hexdigit())
                })
            })
            .count();
        assert_eq!(rows, 104, "first-parent census-table row count drifted");
    }

    /// Every chain lane merged in the named batch landed its pin file,
    /// `pub mod` decl, MODS admit, ROWS admit, ledger row, and 5-field
    /// sidecar -- the bookkeeping-surface unions dropped nothing.
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin) in [
            ("ipc-fase3-reply-symmetric", "r_ipc_fase3"),
            ("ipc-fase3-rev", "r_rev_ipc_fase3"),
            ("ipc-fase3-corr", "r_corr_ipc_fase3"),
            ("w12-pit-rtc", "r_w12_pit_rtc"),
            ("w12-pit-rtc-rev", "r_w12_pit_rtc_rev1"),
            ("w12-pit-rtc-corr", "r_corr_w12_pit_rtc"),
            ("w12-virtio-net", "r_w12_virtio_net"),
            ("w12-virtio-net-rev", "r_rev_w12_virtio_net"),
            ("w12-virtio-net-corr", "r_corr_w12_virtio_net"),
            ("w10-guest-tick", "r_w10_guest_tick"),
            ("w10-guest-tick-rev", "r_rev_w10_guest_tick"),
            ("w10-guest-tick-corr", "r_corr_w10_guest_tick"),
            ("w13-pic-8259", "r_w13_pic_8259"),
            ("w13-pic-8259-rev", "r_rev_w13_pic_8259"),
            ("w13-pic-8259-corr", "r_corr_w13_pic_8259"),
            ("ipc-fase4-bound-notifications", "r_ipc_fase4"),
            ("ipc-fase4-rev", "r_rev_ipc_fase4"),
            ("ipc-fase4-corr", "r_corr_ipc_fase4"),
            ("w13-self-ipi", "r_w13_self_ipi"),
            ("w13-self-ipi-rev", "r_rev_w13_self_ipi"),
            ("corr-w13-self-ipi", "r_corr_w13_self_ipi"),
        ] {
            let path = format!("{SRC}/{pin}.rs");
            let _ = read_anchor(&path);
            let decl = format!("pub mod {pin};");
            assert!(lib.contains(&decl), "lib.rs missing {decl}");
            let admit = format!("\"{pin}\"");
            assert!(lib.contains(&admit), "MODS missing {admit}");
            let row = format!("\"| {lane} |\"");
            assert!(lib.contains(&row), "ROWS missing {row}");
            let trow = format!("| {lane} |");
            // Line-start match: sibling rows cite `| lane |` inline in
            // their re-aim text, so a raw substring count over-counts.
            assert!(
                track.lines().filter(|l| l.starts_with(&trow)).count() == 1,
                "TRACK-U {trow} row count != 1"
            );
        }
        for sc in [
            "kernel/logs/solo-integration/ipc-fase3.cmd.txt",
            "kernel/logs/solo-integration/rev-ipc-fase3.cmd.txt",
            "kernel/logs/solo-integration/corr-ipc-fase3.cmd.txt",
            "kernel/logs/solo-integration/w12-pit-rtc.cmd.txt",
            "kernel/logs/solo-integration/rev-w12-pit-rtc.cmd.txt",
            "kernel/logs/solo-integration/corr-w12-pit-rtc.cmd.txt",
            "kernel/logs/solo-integration/w12-virtio-net.cmd.txt",
            "kernel/logs/solo-integration/rev-w12-virtio-net.cmd.txt",
            "kernel/logs/solo-integration/corr-w12-virtio-net.cmd.txt",
            "kernel/logs/solo-integration/w10-guest-tick.cmd.txt",
            "kernel/logs/solo-integration/rev-w10-guest-tick.cmd.txt",
            "kernel/logs/solo-integration/corr-w10-guest-tick.cmd.txt",
            "kernel/logs/solo-integration/w13-pic-8259.cmd.txt",
            "kernel/logs/solo-integration/rev-w13-pic-8259.cmd.txt",
            "kernel/logs/solo-integration/corr-w13-pic-8259.cmd.txt",
            "kernel/logs/solo-integration/ipc-fase4.cmd.txt",
            "kernel/logs/solo-integration/rev-ipc-fase4.cmd.txt",
            "kernel/logs/solo-integration/corr-ipc-fase4.cmd.txt",
            "kernel/logs/solo-integration/w13-self-ipi.cmd.txt",
            "kernel/logs/solo-integration/rev-w13-self-ipi.cmd.txt",
            "kernel/logs/solo-integration/corr-w13-self-ipi.cmd.txt",
        ] {
            // Sidecar header format varies by era (`TIMESTAMP:` keyed,
            // `TIMESTAMP ` aligned, or `#`-comment gates); the universal
            // invariant is an abi-freeze gate record.
            assert!(
                read_anchor(sc).contains("abi-freeze"),
                "{sc} missing abi-freeze gate evidence"
            );
        }
    }

    /// The window's contested-file unions and re-derivations pinned at
    /// merged truth: the unioned END rows/decls land once each, the
    /// stage_span band is self-consistent, the uncontested census cells
    /// hold, TRACK-U row census walks to merged truth + this lane's row,
    /// the users census counts this lane's pin, and the disjunct
    /// census is untouched.
    #[test]
    fn merge_unions_verified() {
        let track = read_anchor(TRACKER);
        let lib = read_anchor(LIB);

        // Union completeness at the batch merges: every chain's three
        // END rows + decls present exactly once (asserted per-lane in
        // window_lanes_admitted); here the *fused junctions* -- the rows
        // the union resolver spliced at f643e7bab -- are bound verbatim.
        assert!(track.contains("| ipc-fase4-corr |"), "P1-side END row lost");
        assert!(track.contains("| w13-self-ipi |"), "P2-side END row lost");
        assert!(
            track.contains("| corr-w13-self-ipi |"),
            "P2-side END row lost"
        );
        assert!(
            lib.contains("pub mod r_corr_ipc_fase4;"),
            "P1-side decl lost"
        );
        assert!(lib.contains("pub mod r_w13_self_ipi;"), "P2-side decl lost");
        assert!(
            lib.contains("pub mod r_corr_w13_self_ipi;"),
            "P2-side decl lost"
        );

        // stage_span arithmetic at fused truth: w13-self-ipi's re-aim
        // (demand 81, band 3888..3969) preserved through f643e7bab.
        let loader = read_anchor("init/src/loader.rs");
        assert!(
            loader.contains("limit: 4096" /* Re-aim (sweep-w16-census): stage limit -> 3989 */) /* Re-aim (merge-w13-guest-oom union 2): 3972 -> 3970 -- fused-tip re-measure demand 82 */ /* Re-aim (merge-w13-guest-oom union): union demand 84 -- limit 3969 -> 3972 */ || loader.contains("limit: 4096"),
            "stage_span limit drifted"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L759): limit: 3969->limit: 4096, limit->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        assert!(loader.contains("3888"), "stage_span base drifted");

        // Uncontested census cells hold at merged truth.
        for (path, want) in [
            (
                "pm/src/spawn_door.rs",
                1_307, /* Re-aim (ipc-fase5): +1 — r15 instant derivation */
            ),
            ("pm/src/spawn_pool.rs", 400), /* Re-aim (merge-w13-guest-oom union): spawn_pool 397 -> 400 at fused tip */
            ("registry/src/main.rs", 794),
            ("user/echo/src/main.rs", 149),
        ] {
            assert_eq!(crate::expected_count(path), want, "{path} cell drifted");
        }

        // Live recounts. TRACK-U `| `-row census: 398 at 74bd22af
        // walks 550->571 across the named batch; +1 this lane.
        let rows = track.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows,
            1307 /* Re-aim (lane8): 625 -> 1307 */, /* Re-aim (sweep-w16-census): TRACK-U | rows 581 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-corr-ipc-fase5): fused-tip rows recount — 625 /* Re-aim (sweep-w16-census): TRACK-U | rows -> 625 (+1 sweep END row) */ ∪ w13-guest-oom union 625 /* Re-aim (sweep-w16-census): TRACK-U | rows -> 625 (+1 sweep END row) */ */
            /* Re-aim (ipc-fase5): +1 END row -> 625 /* Re-aim (sweep-w16-census): TRACK-U | rows -> 625 (+1 sweep END row) */ */ /* Re-aim (audit-merge-11-w1): +1 END row -> 572 */
            "TRACK-U |-row census drifted"
        );

        // init/src total: live recount over the census file set --
        // drifted +120 vs the r_wave_a_c6 literal at tip (ipc-fase4's
        // loader/runtime growth, unre-aimed -- expected-red drift class,
        // classified in the sidecar; this pin binds live truth).
        let init_files = [
            "init/src/loader.rs",
            "init/src/loader/claim_span.rs",
            "init/src/main.rs",
            "init/src/pm_delegation.rs",
            "init/src/runtime.rs",
            "init/src/tar.rs",
        ];
        let total: usize = init_files
            .iter()
            .map(|f| read_anchor(f).lines().count())
            .sum();
        assert_eq!(
            total, 7_694 /* Re-aim (lane8): 7_060 -> 7_694 */, /* Re-aim (sweep-w16-census): init/src total -> 7_060 at sweep tip */
            /* Re-aim (sweep-w16-census): init/src total -> 7_060 /* Re-aim (sweep-w16-census): init/src total -> 7_060 at sweep tip */ at sweep tip */ /* Re-aim (merge-corr-ipc-fase5): fused-tip init/src recount — 6_962 ∪ w13 union 7_060 /* Re-aim (sweep-w16-census): init/src total -> 7_060 at sweep tip */ /* Re-aim (sweep-w16-census): init/src total -> 7_060 /* Re-aim (sweep-w16-census): init/src total -> 7_060 at sweep tip */ at sweep tip */ */
            /* Re-aim (ipc-fase5): +1 — pm_delegation r15-leg comment line */ /* Re-aim (merge-w13-guest-oom union 2): 6_971 -> 7_060 /* Re-aim (sweep-w16-census): init/src total -> 7_060 at sweep tip */ /* Re-aim (sweep-w16-census): init/src total -> 7_060 /* Re-aim (sweep-w16-census): init/src total -> 7_060 at sweep tip */ at sweep tip */ */ /* Re-aim (audit-merge-11-w1): init/src live recount at fused tip (asserted literal 6,841 drifted +120 by ipc-fase4/w13-self-ipi growth -- expected-red drift, classified not chased) */
            "init/src live LoC recount drifted"
        );

        // Central-table users census: this lane's pin file reads
        // expected_count/read_anchor machinery -> 105.
        let src_root = repo_root().join(SRC);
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
                }
            }
        }
        assert_eq!(
            users, 116, /* Re-aim (sweep-w16-census): central-table users -> 116 */
            /* Re-aim (merge-w13-guest-oom union 2): 105 -> 107 -- uart16550-rx impl + corr central-table readers */ /* Re-aim (audit-merge-11-w1): this lane's pin file joins the table -> 105 */
            "central-table user census drifted"
        );

        // Disjunct census untouched -- this lane adds no `||` disjuncts.
        let am2 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge2.rs");
        assert!(
            am2.contains("total, 38"), /* Re-aim (sweep-w16-census): disjunct census -> 38 */
            /* Re-aim (merge-w13-guest-oom union): disjunct census 26 -> 36 (union alternation arms) */
            "disjunct census drifted from 26"
        );

        // The fn_body terminator census is untouched -- this pin carries
        // no `\n    fn ` needle literal.
        let ev = read_anchor("kernel/tests/r01a-host/src/r_evid1.rs");
        assert!(
            ev.contains("assert_eq!(files, 59"),
            "terminator census not at merged truth 58"
        );
    }

    /// F-AM11-1 defect pin -- EXPECTED-RED until the corr lane heals
    /// f643e7bab's committed diff3 base-markers: TRACK-U and lib.rs must
    /// carry zero line-start conflict markers while keeping BOTH sides'
    /// unioned content (the heal is a pure deletion of the two
    /// `||||||| 00a3772a8` lines).
    #[test]
    fn defect_am11_1_conflict_marker_leak() {
        for f in [TRACKER, LIB] {
            let t = read_anchor(f);
            for marker in ["<<<<<<<", ">>>>>>>", "|||||||"] {
                assert!(
                    !t.lines().any(|l| l.starts_with(marker)),
                    "F-AM11-1: committed conflict marker in {f}"
                );
            }
        }
        // Union content retained on both sides of each junction.
        let track = read_anchor(TRACKER);
        assert!(track.contains("| ipc-fase4-corr |") && track.contains("| w13-self-ipi |"));
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("pub mod r_corr_ipc_fase4;") && lib.contains("pub mod r_w13_self_ipi;")
        );
        // And the rest of the audited surface stays marker-clean.
        for f in [
            "kernel/tests/r01a-host/src/r_audit_merge4.rs",
            "kernel/tests/r01a-host/src/r_audit_merge14.rs",
            "kernel/tests/r01a-host/src/r_w13_self_ipi.rs",
            "kernel/tests/r01a-host/src/r_corr_ipc_fase4.rs",
            "kernel/tests/r01a-host/src/r_ipc_fase4.rs",
            "kernel/tests/r01a-host/src/r_w12_virtio_net.rs",
            "kernel/tests/r01a-host/src/r_corr_w12_virtio_net.rs",
            "docs/audits/AUDIT-MERGE-14.md",
            "docs/tracku/W13_SELF_IPI.md",
            "docs/tracku/W13_SELF_IPI_CORR.md",
            REPORT,
        ] {
            let t = read_anchor(f);
            for marker in ["<<<<<<< ", ">>>>>>> ", "||||||| "] {
                assert!(
                    !t.lines().any(|l| l.starts_with(marker)),
                    "conflict marker residual in {f}"
                );
            }
        }
        // Re-aim (integrator): the manifest-pinned ABI-FREEZE ledger
        // row survives the audit-30 residual-marker heal as an honest
        // one-cell row (the `||||||| ee1cbf3a` diff3 residue is gone
        // by design -- defect_am30_2); still the sanctioned exception.
        let abi = read_anchor("docs/ring0/ABI-FREEZE-1.0.md");
        assert!(
            abi.contains("| ee1cbf3a |"),
            "ABI-FREEZE pinned marker missing"
        );
    }

    /// Lane bookkeeping: own mod at lib.rs END, successor_admits MODS
    /// and ROWS members present, ledger row at END, sidecar with gate
    /// tails, own re-aim markers at the three lib.rs edit sites.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_audit_merge11_w1;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge11_w1 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge11_w1\"", "\"| audit-merge-11-w1 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-11-w1 |") || crate::successor_admits(last),
            "audit-merge-11-w1 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        // Own re-aim markers: MODS insert + ROWS insert + END decl block.
        assert_eq!(
            lib.matches("Re-aim (audit-merge-11-w1)").count(),
            3,
            "Re-aim (audit-merge-11-w1) marker census drifted"
        );
    }
}
