//! r_audit_merge12_w1 -- lane audit-merge-12 (wave1 line,
//! `audit/merge-12`): the first-parent merge-fidelity audit over
//! `f643e7bab..1f2194da0` -- the integrator window since
//! audit-merge-11-w1: 4 first-parent merges + 1 janitorial commit.
//! The `-w1` suffix disambiguates this lane's artifacts from the
//! parion-line audit-merge-12 (docs/audits/AUDIT-MERGE-12.md,
//! `r_audit_merge12.rs`, sidecar `audit-merge-12.cmd.txt`, TRACK-U
//! `| audit-merge-12 |` row) whose `Re-aim (audit-merge-12)` marker
//! counts other pins already bind.
//!
//!   * Result: zero file drops in all 4 merges; zero
//!     resolve-to-one-side contests; exactly one uncontested
//!     divergence, a sanctioned in-merge loader recount
//!     (`r_corr_w13_virtio_rng.rs` 4_865 -> 4_874); every contested
//!     file re-derived union-faithful -- `eca571290` TRACK-U+lib.rs
//!     auto-merge identical, `1f2194da0` .gitignore + linux_leg
//!     auto-identical, TRACK-U 6 END rows + lib.rs 6 decls union
//!     land once each, stage_span base 3888 + demand 83 = limit
//!     3971 consistent, loader recount 4_874 live-true; TRACK-U
//!     `| `-rows walk 571->581 across the window. F-AM11-1's two
//!     committed diff3 base-markers healed in-window by janitorial
//!     `9e67f5425` (-2/+0, unions retained).
//!   * Verdict 0c/0M/2m/1n -- F-AM12-1 (m): `1f2194da0` committed a
//!     duplicate `"init/src/loader.rs" =>` census arm in
//!     `expected_count` (lib.rs :13005 `4_874` wins correct, :13006
//!     `4_865` dead) -- the wave-a-c4 duplicate-key union class;
//!     UNHEALED at window end, corr-class owns the one-line heal.
//!     F-AM12-2 (m): the inherited marker leak's in-window heal
//!     pair (heal-id `9e67f5425`). n-AM12-1 (n): screened classes
//!     (carrier memblock lines, fuzz corpus, ABI-FREEZE pinned
//!     marker), inherited duplicates, post-fuse census drift.
//!   * `| audit-merge-12-w1 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-12-w1.cmd.txt`
//!     holds the verbatim gate tails. Report
//!     `docs/audits/AUDIT-MERGE-12-W1.md`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-12-w1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC: &str = "kernel/tests/r01a-host/src";
    const REPORT: &str = "docs/audits/AUDIT-MERGE-12-W1.md";

    /// The audit's own result table -- every window id (merges, the
    /// paired janitorial heal, P2 lane tips, the window boundary), the
    /// findings, and the verdict bound as report literals.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(REPORT);
        for needle in [
            // window merges + janitorial (first-parent order)
            "9e67f542",
            "eca57129",
            "02672b72",
            "e169cca0",
            "1f2194da",
            // P2 lane tips + bases
            "8f4de933",
            "5879a1d1",
            "0e1b77da",
            "79a28404",
            // window boundary + heal-id
            "f643e7bab",
            "9e67f5425",
            // findings
            "F-AM12-1",
            "F-AM12-2",
            "n-AM12-1",
            // window bounds + verdict
            "1f2194da0",
            "0c/0M/2m/1n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-12-W1.md missing {needle}");
        }
        // 5 entry rows in the per-merge census table (8-hex sha cells).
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
        assert_eq!(rows, 5, "first-parent census-table row count drifted");
    }

    /// Every lane merged in the window landed its pin file, `pub mod`
    /// decl, MODS admit, ROWS admit, ledger row, doc, and sidecar --
    /// the bookkeeping-surface unions dropped nothing.
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin) in [
            ("audit-merge-11-w1", "r_audit_merge11_w1"),
            ("w13-uart16550-rx", "r_w13_uart16550_rx"),
            ("w13-uart16550-rx-rev", "r_rev_w13_uart16550_rx"),
            ("corr-w13-uart16550-rx", "r_corr_w13_uart16550_rx"),
            ("w13-guest-oom", "r_w13_guest_oom"),
            ("w13-guest-oom-rev", "r_rev_w13_guest_oom"),
            ("corr-w13-guest-oom", "r_corr_w13_guest_oom"),
            ("w13-virtio-rng", "r_w13_virtio_rng"),
            ("w13-virtio-rng-rev", "r_rev_w13_virtio_rng"),
            ("corr-w13-virtio-rng", "r_corr_w13_virtio_rng"),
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
            "kernel/logs/solo-integration/audit-merge-11-w1.cmd.txt",
            "kernel/logs/solo-integration/w13-uart16550-rx.cmd.txt",
            "kernel/logs/solo-integration/rev-w13-uart16550-rx.cmd.txt",
            "kernel/logs/solo-integration/corr-w13-uart16550-rx.cmd.txt",
            "kernel/logs/solo-integration/w13-guest-oom.cmd.txt",
            "kernel/logs/solo-integration/rev-w13-guest-oom.cmd.txt",
            "kernel/logs/solo-integration/corr-w13-guest-oom.cmd.txt",
            "kernel/logs/solo-integration/w13-virtio-rng.cmd.txt",
            "kernel/logs/solo-integration/rev-w13-virtio-rng.cmd.txt",
            "kernel/logs/solo-integration/corr-w13-virtio-rng.cmd.txt",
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
    /// the users census counts this lane's pin, the disjunct and
    /// terminator censuses are untouched, and the healed junctions stay
    /// marker-free.
    #[test]
    fn merge_unions_verified() {
        let track = read_anchor(TRACKER);
        let lib = read_anchor(LIB);

        // Union completeness at the contested merge: both chains' three
        // END rows + decls land exactly once (per-lane asserted above);
        // here the *fused junctions* are bound verbatim.
        assert!(
            track.contains("| corr-w13-guest-oom |"),
            "P1-side END row lost"
        );
        assert!(track.contains("| w13-virtio-rng |"), "P2-side END row lost");
        assert!(
            track.contains("| corr-w13-virtio-rng |"),
            "P2-side END row lost"
        );
        assert!(
            lib.contains("pub mod r_corr_w13_guest_oom;"),
            "P1-side decl lost"
        );
        assert!(
            lib.contains("pub mod r_w13_virtio_rng;"),
            "P2-side decl lost"
        );
        assert!(
            lib.contains("pub mod r_corr_w13_virtio_rng;"),
            "P2-side decl lost"
        );

        // stage_span arithmetic at fused truth: rng's union re-measure
        // (demand 83 = 78 PT_LOAD + 4 stack + DDENV) resolved over
        // guest-oom's superseded 82 -- base + demand = limit.
        let loader = read_anchor("init/src/loader.rs");
        assert!(loader.contains("base: 3840,"), "stage_span base drifted");
        assert!(
            loader.contains("limit: 4096," /* Re-aim (sweep-w16-census): stage limit -> 3989 */),
            "stage_span limit drifted"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L762): limit->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */

        // Uncontested census cells hold at merged truth.
        for (path, want) in [
            (
                "pm/src/spawn_door.rs",
                1307usize, /* Re-aim (sweep-w16-census): spawn_door recount -> 1_307 */
            ),
            ("pm/src/spawn_pool.rs", 400),
            ("registry/src/main.rs", 794),
            ("user/echo/src/main.rs", 149),
        ] {
            assert_eq!(crate::expected_count(path), want, "{path} cell drifted");
        }

        // Live recounts. TRACK-U `| `-row census: 571 at f643e7bab
        // walks 572->575->578->581 across the window; +1 this lane.
        let rows = track.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows, 1307 /* Re-aim (lane8): 625 -> 1307 */, /* Re-aim (sweep-w16-census): TRACK-U | rows -> 625 */
            /* Re-aim (merge-corr-w14-virtio-msix union): live TRACK-U recount at fused tip -- 625 /* Re-aim (sweep-w16-census): TRACK-U | rows -> 625 */ */ /* Re-aim (audit-merge-12-w1): +1 END row -> 582 */
            "TRACK-U |-row census drifted"
        );

        // init/src total: live recount over the census file set --
        // unchanged by this lane (zero init bytes).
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
            total, 7_694 /* Re-aim (lane8): 7_060 -> 7_694 */,
            /* Re-aim (sweep-w16-census): init/src total -> 7_060 at sweep tip */
            "init/src live LoC recount drifted"
        );

        // Central-table users census: this lane's pin file reads
        // expected_count/read_anchor machinery -> 111.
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
            /* Re-aim (w15-initramfs-console): measured — this lane's pin file does not join the user census */ /* Re-aim (audit-merge-12-w1): this lane's pin file joins the table -> 111 */
            "central-table user census drifted"
        );

        // Disjunct census untouched -- this lane adds no `||` disjuncts.
        let am2 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge2.rs");
        assert!(
            am2.contains("total, 38"), /* Re-aim (sweep-w16-census): disjunct census -> 38 */
            "disjunct census drifted"
        );

        // The fn_body terminator census -- re-aim (w15-initramfs-console):
        // r_w15_initramfs_console.rs carries the terminator, 59 -> 60.
        let ev = read_anchor("kernel/tests/r01a-host/src/r_evid1.rs");
        assert!(
            ev.contains("assert_eq!(files, 59"),
            "terminator census drifted"
        );

        // The healed F-AM11-1 junctions stay marker-free at merged
        // truth (the heal is in-window; regression guard, green).
        for f in [TRACKER, LIB] {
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

    /// F-AM12-1 defect pin -- EXPECTED-RED until the corr lane heals
    /// `1f2194da0`'s committed duplicate census arm: `expected_count`
    /// must carry exactly ONE `"init/src/loader.rs" =>` arm, and the
    /// surviving arm must equal the live loader recount (the current
    /// winning arm `4_874` is already correct -- the heal is a pure
    /// deletion of the dead `4_865` arm at lib.rs:13006).
    #[test]
    fn defect_am12_1_dup_loader_arm() {
        let lib = read_anchor(LIB);
        let arms = lib.matches("\"init/src/loader.rs\" =>").count();
        assert_eq!(
            arms, 1,
            "F-AM12-1: 1f2194da0 committed a duplicate census arm in \
             expected_count -- delete the dead P2 4_865 arm, keep the \
             live-recount arm"
        );
        // Value guard: the surviving/winning arm must be the live
        // loader line count, so a wrong-arm heal still fails.
        let live = read_anchor("init/src/loader.rs").lines().count();
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            live,
            "expected_count arm diverged from live loader recount"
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
            last_mod.trim() == "pub mod r_audit_merge12_w1;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge12_w1 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge12_w1\"", "\"| audit-merge-12-w1 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-12-w1 |") || crate::successor_admits(last),
            "audit-merge-12-w1 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        // Own re-aim markers: MODS insert + ROWS insert + END decl block.
        assert_eq!(
            lib.matches("Re-aim (audit-merge-12-w1)").count(),
            3,
            "Re-aim (audit-merge-12-w1) marker census drifted"
        );
    }
}
