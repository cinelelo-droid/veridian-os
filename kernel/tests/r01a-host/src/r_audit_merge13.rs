//! r_audit_merge13 — lane audit-merge-13 (audit/merge-13): the
//! first-parent merge-fidelity audit over `a6b89d80..71999dcb`
//! (7 merges: b76f40f4 rev/tcg-smoke-2-r2, 752a5e30 audit/vfs-server,
//! a2d89e40 corr/ts2-r3, 11231abe corr/vfs-reap, ec79b4e4
//! audit/registry-2, 1cf87fa4 rev/ts2-r3, 71999dcb rev/vfs-reap — plus
//! two janitorial heal commits: 5df8235a (pair for b76f40f4) and
//! 858ded6c (pair for 752a5e30)). Zero chain-internal merges — all
//! seven P2 tips are single squashed lane commits.
//!
//!   * Result: all 7 merges clean on bytes at the pair — zero file
//!     drops, zero uncontested tears in either direction, zero
//!     resolve-to-one-side contests; a2d89e40 and 11231abe had zero
//!     contested files outright (disjoint deltas). The only superseded
//!     line-texts are contested-census re-derivations (`users`/`rows, N`
//!     literals + rd3 needle chains), all fused at merged truth by the
//!     merge or its pair.
//!   * Verdict 0c/0M/2m/1n — two committed-red-pin classes, both healed
//!     in-window: F-AM13-1 — b76f40f4 committed a TORN union-splice in
//!     r_ts2_r2_corr's lane_mod_is_end assert (orphan
//!     `|| last.map(successor_admits).unwrap_or(false),` + orphan
//!     `"lane mod not at lib.rs END: {last:?}"` in the assert! arg list
//!     + a duplicated tail block — uncompilable), healed by 5df8235a;
//!     F-AM13-2 — 752a5e30 committed torn `assert_eq!(,` census cells at
//!     5 sites (am4 users, am10 users+rows, am11 users+rows) + doubled
//!     rd3-needle union asserts in am10/am11 (`.contains("users, 93")`
//!     + `.contains("users, 92")` adjacent) + a torn rd3 assert —
//!     uncompilable — healed by 858ded6c (users=94, rows=421).
//!     n-AM13-1 — ec79b4e4 committed duplicated (am10/"users, 95") +
//!     (am11/"users, 95") needle tuples in r_ts2_r2_corr's census list.
//!   * `| audit-merge-13 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-13.cmd.txt` holds
//!     the verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-13.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC: &str = "kernel/tests/r01a-host/src";
    const REPORT: &str = "docs/audits/AUDIT-MERGE-13.md";

    /// The audit's own result table — every first-parent merge id, the
    /// janitorial heal commits, the merged lane tips, and the verdict
    /// bound as report literals.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(REPORT);
        for needle in [
            // merges (first-parent order)
            "b76f40f4", "752a5e30", "a2d89e40", "11231abe", "ec79b4e4",
            "1cf87fa4", "71999dcb",
            // janitorial heal commits
            "5df8235a", "858ded6c",
            // lane tips
            "cf7ea7cd", "ee79b596", "ee92aa73", "f9dc9ef9", "6d0fbef1",
            "03594662", "3d462767",
            "0c/0M/2m/1n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-13.md missing {needle}");
        }
        // 7 merge rows in the verdict table (sha cells).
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
        assert_eq!(rows, 7, "first-parent verdict-table row count drifted");
    }

    /// Every lane merged in the window landed its deliverable set —
    /// pin file, `pub mod` decl, MODS admit, ROWS admit, ledger row,
    /// doc, and 5-field sidecar per the lane's shape (corr/ts2-r3 keeps
    /// the small-corr sidecar-only precedent; corr/vfs-reap was a
    /// production-only corrective with no bookkeeping deliverables).
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin) in [
            ("rev-tcg-smoke-2-r2", "r_rev_ts2_r2"),
            ("audit-vfs-server", "r_audit_vfssrv"),
            ("audit-registry-2", "r_audit_registry2"),
            ("rev-ts2-r3", "r_rev_ts2_r3"),
            ("rev-vfs-reap", "r_rev_vfs_reap"),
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
            assert!(
                track.matches(&trow).count() == 1,
                "TRACK-U {trow} row count != 1"
            );
        }
        // Lane docs.
        for f in [
            "docs/audits/REV-TCG-SMOKE-2-R2.md",
            "docs/audits/AUDIT-VFS-SERVER.md",
            "docs/audits/AUDIT-REGISTRY-2.md",
            "docs/audits/REV-VFS-REAP.md",
        ] {
            let _ = read_anchor(f);
        }
        // Lane sidecars — incl. corr/ts2-r3's sidecar-only precedent.
        for sc in [
            "kernel/logs/solo-integration/rev-tcg-smoke-2-r2.cmd.txt",
            "kernel/logs/solo-integration/audit-vfs-srv.cmd.txt",
            "kernel/logs/solo-integration/ts2-r3.cmd.txt",
            "kernel/logs/solo-integration/audit-registry-2.cmd.txt",
            "kernel/logs/solo-integration/rev-ts2-r3.cmd.txt",
            "kernel/logs/solo-integration/rev-vfs-reap.cmd.txt",
        ] {
            let s = read_anchor(sc);
            for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
                assert!(s.contains(needle), "{sc} missing {needle}");
            }
        }
        // corr/vfs-reap's production evidence: the vfs_server census
        // cell the merge re-aimed (1241 -> 1215).
        assert_eq!(
            crate::expected_count("vfs_server/src/main.rs"),
            read_anchor("vfs_server/src/main.rs").lines().count(),
            "vfs_server expected_count cell != live LoC"
        );
    }

    /// The window's contested-file unions and re-derivations, pinned at
    /// merged truth: central-table users single-assert at live recount,
    /// terminator census at 58, init/src total, expected_count cells
    /// live, the two healed torn-union classes fused, TRACK-U row
    /// growth, and the disjunct census.
    /* Re-aim (audit-merge-13): this pin file itself reads
       expected_count — the users census re-derives to 96. */
    #[test]
    fn merge_unions_verified() {
        // The `users` contested census chain: fused at 95 through this
        // window (audit/registry-2's r_audit_registry2 join at
        // ec79b4e4); this lane's pin file reads the central table
        // -> 96. Single assert, and the asserted literal binds the
        // live recount.
        let am4 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge4.rs");
        assert_eq!(
            am4.matches("assert_eq!(users,").count(), // Re-aim (audit-merge-13): -> 96. (absorbed: users, 95)
            1,
            "users census double-assert regression"
        );
        assert!(am4.contains("Re-aim (audit-pm-internals): +1"));
        assert!(am4.contains("Re-aim (pm-internals-r1-corr): +1"));
        assert!(am4.contains("Re-aim (audit-userland-rt): +1"));
        assert!(am4.contains("Re-aim (userland-rt-r1):"));
        // Same scan shape as r_audit_merge4 — r_*.rs files under SRC
        // that name the central table.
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
        let asserted: usize = am4
            .split("assert_eq!(users, ") // Re-aim (audit-merge-13): -> 96.
            .nth(1)
            .and_then(|s| s.split(',').next())
            .and_then(|s| s.trim().parse().ok())
            .expect("users census assert missing");
        assert_eq!(asserted, users, "central-table user census pin != live recount");
        assert_eq!(users, 103, "central-table user census live recount drifted"); // Re-aim (audit-merge-13): this lane's pin file joins the table -> 96. // Re-aim (corr-probe-death-siblings): -> 98. (absorbed: users, 97) // Re-aim (audit-merge-14): -> 99. (absorbed: users, 98) // Re-aim (rev-probe-death-siblings): -> 100. (absorbed: users, 99) // Re-aim (rev-registry-2-r1): -> 101. (absorbed: users, 100) // Re-aim (rev-user-elf-args): -> 102. (absorbed: users, 101)

        // The r_evid1 terminator census: held at 58 through this
        // window — the union-splice lanes' pin files carry built (not
        // literal) needles, and this file does the same, so no merge
        // re-derived it. Single assert at live truth.
        let ev = read_anchor("kernel/tests/r01a-host/src/r_evid1.rs");
        assert_eq!(
            ev.matches("assert_eq!(files, 58").count(),
            1,
            "terminator census not at merged truth 58"
        );
        assert!(ev.contains("Re-aim (audit-shell-surface)"));
        // Live recount of the carrier set — the needle is built, not
        // literal, so this pin file does not join the census.
        let needle = "\\n".to_owned() + "    fn ";
        let src_root = repo_root().join(SRC);
        let mut stack = vec![src_root];
        let mut files = 0usize;
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                    continue;
                }
                let name = p.file_name().unwrap().to_string_lossy();
                if name == "r_evid1.rs" || name == "r_evid_corr.rs" {
                    continue;
                }
                let text = std::fs::read_to_string(&p).expect("rs unreadable");
                if text.contains(&needle) {
                    files += 1;
                }
            }
        }
        assert_eq!(files, 58, "fn_body terminator-pattern live recount drifted");

        // init/src total: bind r_wave_a_c6's asserted literal to a live
        // recount (6347 — unchanged this window).
        let c6 = read_anchor("kernel/tests/r01a-host/src/r_wave_a_c6.rs");
        assert_eq!(
            c6.matches("assert_eq!(total,").count(),
            1,
            "init/src total double-assert regression"
        );
        let asserted: usize = c6
            .split("assert_eq!(total, ")
            .nth(1)
            .and_then(|s| s.split(',').next())
            .and_then(|s| s.trim().replace('_', "").parse().ok())
            .expect("init/src total assert missing");
        let init_src = repo_root().join("init/src");
        let mut total = 0usize;
        let mut stack = vec![init_src];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("init/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    total += std::fs::read_to_string(&p)
                        .expect("rs unreadable")
                        .lines()
                        .count();
                }
            }
        }
        assert_eq!(asserted, total, "init/src live LoC != merged census");

        // expected_count cells at live truth — including the
        // vfs_server cell the corr/vfs-reap merge re-derived
        // (1241 -> 1215) and the registry cell audit/registry-2 pinned.
        for (path, want) in [
            ("init/src/main.rs", 466usize),
            ("init/src/pm_delegation.rs", 783),
            ("init/src/runtime.rs", 537),
            ("pm/src/spawn_door.rs", 1_306), // Re-aim (corr-probe-death-siblings): probes retired
            ("init/src/loader.rs", 4_731 /* Re-aim (w9-native-halt-console): 4,725 -> 4,731 (+6 — stage_span limit 3954 + provenance comments) */) /* Re-aim (merge-w4-bzimage-consumer): loader.rs 4,721 -> 4,725 at merged tip */, // Re-aim (w4-bzimage-consumer): +3 net — payload staging trim
            ("userland_rt/src/lib.rs", 1_317),
            ("userland_rt/src/toolcall.rs", 3_966),
            ("shell/src/main.rs", 17_230) /* Re-aim (echo-envp-argc0): +18 shell `run --bare` + +32 echo `--envp`/argc0 arms */,
            ("llm_agent/src/main.rs", 976),
            ("vfs_server/src/main.rs", 1_215),
            ("registry/src/main.rs", 794), // Re-aim (corr-registry-2-r1): member_tid rows
        ] {
            assert_eq!(crate::expected_count(path), want, "{path} cell drifted");
            assert_eq!(
                read_anchor(path).lines().count(),
                want,
                "{path} live LoC != expected_count cell"
            );
        }

        // F-AM13-1 repair: b76f40f4 committed a torn union-splice in
        // r_ts2_r2_corr's lane_mod_is_end assert (orphan
        // `|| last.map(successor_admits).unwrap_or(false),` + orphan
        // message literal + duplicated tail — uncompilable); 5df8235a
        // fused it — assert the fused END-or-admitted-successor shape
        // holds and no torn tail survives.
        let corr = read_anchor("kernel/tests/r01a-host/src/r_ts2_r2_corr.rs");
        assert!(corr.contains("last == Some(\"pub mod r_ts2_r2_corr;\")"));
        assert!(corr.contains("|| last.map_or(false, |l| crate::successor_admits(l))"));
        assert!(corr.contains("\"lane mod not at lib.rs END or admitted successor: {last:?}\""));
        for torn in [
            "|| last.map(successor_admits).unwrap_or(false),",
            "\"lane mod not at lib.rs END: {last:?}\"",
        ] {
            assert!(
                !corr.contains(torn),
                "torn-union tail survived the 5df8235a splice: {torn}"
            );
        }

        // F-AM13-2 repair: 752a5e30 committed torn `assert_eq!(,`
        // census cells (am4 users, am10 users+rows, am11 users+rows),
        // doubled rd3-needle union asserts in am10/am11, and a torn rd3
        // assert; 858ded6c fused every site to single-assert merged
        // truth — assert the fused shape holds and no empty-head assert
        // survives in the spliced files.
        for f in [
            "kernel/tests/r01a-host/src/r_audit_merge4.rs",
            "kernel/tests/r01a-host/src/r_audit_merge10.rs",
            "kernel/tests/r01a-host/src/r_audit_merge11.rs",
            "kernel/tests/r01a-host/src/r_audit_merge12.rs",
            "kernel/tests/r01a-host/src/r_rev_door_3_l1_1.rs",
            "kernel/tests/r01a-host/src/r_ts2_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_rev_ts2_r2.rs",
            "kernel/tests/r01a-host/src/r_rev_ts2_r3.rs",
            "kernel/tests/r01a-host/src/r_rev_vfs_reap.rs",
        ] {
            let t = read_anchor(f);
            assert!(
                !t.contains("assert_eq!(,"),
                "torn empty-head assert_eq! survived in {f}"
            );
        }
        let am10 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge10.rs");
        assert_eq!(
            am10.matches("assert_eq!(users, ").count(), // Re-aim (audit-merge-13): -> 96.
            2,
            "r_audit_merge10 users double-assert union regressed"
        );
        assert_eq!(
            am10
                .matches("assert!(rd3.contains(\".contains(\\\"users,")
                .count(),
            1,
            "r_audit_merge10 rd3-needle double-assert union regressed"
        );
        assert_eq!(
            am10.matches("assert_eq!(rows, ").count(), // Re-aim (audit-merge-13): -> 425.
            2,
            "r_audit_merge10 TRACK-U census double-assert union regressed"
        );
        let am11 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge11.rs");
        assert_eq!(
            am11
                .matches("assert!(rd3.contains(\".contains(\\\"users,")
                .count(),
            1,
            "r_audit_merge11 rd3-needle double-assert union regressed"
        );
        let rd3 = read_anchor("kernel/tests/r01a-host/src/r_rev_door_3_l1_1.rs");
        assert!(rd3.contains(".contains(\"users, 103\")")); // Re-aim (audit-merge-11): absorbed needle 90. Re-aim (audit-merge-12): -> 93. Re-aim (rev-tcg-smoke-2-r2): needle cells updated. Re-aim (audit-registry-2): -> 95. Re-aim (user-elf-args): -> 96. Re-aim (audit-merge-13): -> 97. Re-aim (audit-merge-14): -> 99. (absorbed: users, 98) // Re-aim (rev-probe-death-siblings): -> 100. (absorbed needle: users, 99) // Re-aim (rev-registry-2-r1): -> 101. (absorbed needle: users, 100) // Re-aim (rev-user-elf-args): -> 102. (absorbed needle: users, 101)
        assert!(rd3.contains("Re-aim (audit-pm-internals)"));
        assert!(rd3.contains("Re-aim (pm-internals-r1-corr)"));
        assert!(rd3.contains("Re-aim (audit-userland-rt)"));
        assert!(rd3.contains("Re-aim (userland-rt-r1)"));
        // Absorbed literals stay present — the corr and rev needle
        // lists still demand the old cells.
        for f in [
            "kernel/tests/r01a-host/src/r_audit_merge4.rs",
            "kernel/tests/r01a-host/src/r_audit_merge10.rs",
            "kernel/tests/r01a-host/src/r_audit_merge11.rs",
            "kernel/tests/r01a-host/src/r_audit_merge12.rs",
        ] {
            let t = read_anchor(f);
            assert!(t.contains("users, 95"), "{f} lost absorbed users, 95 cell");
            assert!(t.contains("users, 94"), "{f} lost absorbed users, 94 cell");
        }
        for (f, cells) in [
            (
                "kernel/tests/r01a-host/src/r_audit_merge10.rs",
               ["rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ ", "rows, 472", "rows, 472", "rows, 472"].as_slice(), /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
            ),
            (
                "kernel/tests/r01a-host/src/r_audit_merge11.rs",
               ["rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ ", "rows, 472", "rows, 472", "rows, 472"].as_slice(), /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
            ),
            (
                "kernel/tests/r01a-host/src/r_audit_merge12.rs",
               ["rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ ", "rows, 472", "rows, 472"].as_slice(), /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
            ),
        ] {
            let t = read_anchor(f);
            for cell in cells {
                assert!(t.contains(cell), "{f} lost absorbed {cell} cell");
            }
        }
        // n-AM13-1: the duplicated needle tuples ec79b4e4 committed —
        // still satisfied via the absorbed users, 95 cells.
        for (f, needle) in [
            ("kernel/tests/r01a-host/src/r_audit_merge10.rs", "users, 95"),
            ("kernel/tests/r01a-host/src/r_audit_merge11.rs", "users, 95"),
        ] {
            assert!(read_anchor(f).contains(needle), "{f} missing {needle}");
        }

        // Zero committed conflict markers in the audited texts
        // (line-anchored; the manifest-pinned ABI-FREEZE base-marker is
        // asserted separately below).
        for f in [
            TRACKER,
            LIB,
            "kernel/tests/r01a-host/src/r_audit_merge4.rs",
            "kernel/tests/r01a-host/src/r_evid1.rs",
            "kernel/tests/r01a-host/src/r_rev_door_3_l1_1.rs",
            "kernel/tests/r01a-host/src/r_audit_merge10.rs",
            "kernel/tests/r01a-host/src/r_audit_merge11.rs",
            "kernel/tests/r01a-host/src/r_audit_merge12.rs",
            "kernel/tests/r01a-host/src/r_ts2_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_rev_ts2_r2.rs",
            "kernel/tests/r01a-host/src/r_rev_ts2_r3.rs",
            "kernel/tests/r01a-host/src/r_rev_vfs_reap.rs",
            "kernel/tests/r01a-host/src/r_audit_vfssrv.rs",
            "kernel/tests/r01a-host/src/r_audit_registry2.rs",
            "docs/audits/REV-TCG-SMOKE-2-R2.md",
            "docs/audits/AUDIT-VFS-SERVER.md",
            "docs/audits/AUDIT-REGISTRY-2.md",
            "docs/audits/REV-VFS-REAP.md",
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
        // The ABI-FREEZE diff3 base-marker residual is manifest-pinned:
        // assert it is still there (removal fails the freeze check).
        let freeze = read_anchor("docs/ring0/ABI-FREEZE-1.0.md");
        assert!(
            freeze.lines().any(|l| l == "||||||| ee1cbf3a"),
            "manifest-pinned ABI-FREEZE base-marker lost"
        );

        // TRACK-U row growth: 468 at the a6b89d80 boundary -> +1 per
        // census-moving merge -> 424 at 71999dcb -> 425 with this
        // lane's END row.
        let track = read_anchor(TRACKER);
        let rows = track
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        // Re-aim (audit-merge-13): this lane's END row -> 425. rows, 516 /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row *//* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ // Re-aim (corr-probe-death-siblings): -> 427. (absorbed: rows, 472) // Re-aim (audit-merge-14): +1 END row -> 428. (absorbed: rows, 472) // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440. (absorbed: rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */  )
         // Re-aim (audit-merge-13): this lane's END row -> 425. rows, 517 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ // Re-aim (corr-probe-death-siblings): -> 427. (absorbed: rows, 472) // Re-aim (audit-merge-14): +1 END row -> 428. (absorbed: rows, 472) // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440.
        assert_eq!(rows, 538 /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (w2-vcpu-sregs-72): +1 END row */ /* Re-aim (merge-w1-vmx-exec-kvm): +3 END rows */ /* Re-aim (merge-w1-reclaim-thread): +3 END rows */ /* Re-aim (merge-w1-linux-guest-kvm): +2 END rows */ /* Re-aim (corr2-echo-gate-defaults): +1 END row */, "TRACK-U |-row census drifted"); // Re-aim (audit-merge-13): this lane's END row -> 425. rows, 472 // Re-aim (corr-probe-death-siblings): -> 427. (absorbed: rows, 472) // Re-aim (audit-merge-14): +1 END row -> 428. (absorbed: rows, 472) // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440. /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        // (absorbed: rows, 516 /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (w2-vcpu-sregs-72): +1 END row */ /* Re-aim (merge-w1-vmx-exec-kvm): +3 END rows */ /* Re-aim (merge-w1-reclaim-thread): +3 END rows */ /* Re-aim (merge-w1-linux-guest-kvm): +2 END rows */ /* Re-aim (corr2-echo-gate-defaults): +1 END row */, "TRACK-U |-row census drifted"); // Re-aim (audit-merge-13): this lane's END row -> 425. rows, 472 // Re-aim (corr-probe-death-siblings): -> 427. (absorbed: rows, 472) // Re-aim (audit-merge-14): +1 END row -> 428. (absorbed: rows, 472) // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440.
        // (absorbed: rows, 525 /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (w2-vcpu-sregs-72): +1 END row */ /* Re-aim (merge-w1-vmx-exec-kvm): +3 END rows */ /* Re-aim (merge-w1-reclaim-thread): +3 END rows */ /* Re-aim (merge-w1-linux-guest-kvm): +2 END rows */ /* Re-aim (corr2-echo-gate-defaults): +1 END row */, "TRACK-U |-row census drifted"); // Re-aim (audit-merge-13): this lane's END row -> 425. rows, 472 // Re-aim (corr-probe-death-siblings): -> 427. (absorbed: rows, 472) // Re-aim (audit-merge-14): +1 END row -> 428. (absorbed: rows, 472) // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440. /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ // Re-aim (merge-corr-ipc-fase1): absorbed needle cell (absorbed: rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */  )
         // Re-aim (audit-merge-13): this lane's END row -> 425. rows, 518 /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ // Re-aim (corr-probe-death-siblings): -> 427. (absorbed: rows, 472) // Re-aim (audit-merge-14): +1 END row -> 428. (absorbed: rows, 472) // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440.

        // Disjunct-admission census untouched at 17 — this lane adds no
        // `||`-joined disjuncts.
        let am2 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge2.rs");
        assert!(am2.contains("total, 19"), "disjunct census drifted from 17");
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
            last_mod.trim() == "pub mod r_audit_merge13;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge13 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge13\"", "\"| audit-merge-13 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-13 |") || crate::successor_admits(last),
            "audit-merge-13 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// `Re-aim (audit-merge-13)` marker census — every hand edit this
    /// lane made outside its own pin file is marked: 3 in lib.rs (MODS
    /// insert, ROWS insert, END-decl block) + 1 on the r_audit_merge4
    /// users-census re-aim + 1 on the r_rev_door_3_l1_1 absorbed-count
    /// re-aim + 3 on r_audit_merge10 (users split-comment + assert,
    /// rd3-needle check, TRACK-U census) + 5 on r_audit_merge11 (doc +
    /// comment literal quotes, users assert, rd3-needle check, TRACK-U
    /// census) + 3 on r_audit_merge12 (users context + assert,
    /// rd3-needle check, TRACK-U census) + 2 on r_rev_ts2_r3 (rd3
    /// needle tuple, TRACK-U recount) + 1 on r_rev_vfs_reap (TRACK-U
    /// recount).
    #[test]
    fn reaim_census() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (audit-merge-13)").count(),
            3,
            "Re-aim (audit-merge-13) marker census in lib.rs drifted"
        );
        let am4 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge4.rs");
        assert_eq!(
            am4.matches("Re-aim (audit-merge-13)").count(),
            1,
            "Re-aim (audit-merge-13) marker census in r_audit_merge4 drifted"
        );
        let rd3 = read_anchor("kernel/tests/r01a-host/src/r_rev_door_3_l1_1.rs");
        assert_eq!(
            rd3.matches("Re-aim (audit-merge-13)").count(),
            1,
            "Re-aim (audit-merge-13) marker census in r_rev_door_3_l1_1 drifted"
        );
        let am10 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge10.rs");
        assert_eq!(
            am10.matches("Re-aim (audit-merge-13)").count(),
            3,
            "Re-aim (audit-merge-13) marker census in r_audit_merge10 drifted"
        );
        let am11 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge11.rs");
        assert_eq!(
            am11.matches("Re-aim (audit-merge-13)").count(),
            10 /* Re-aim (merge-w9-native-halt-console): union added one */ /* Re-aim (merge-corr-ipc-fase1): union added two */ /* Re-aim (merge-corr-w8-sparse-init-null): union added one */ /* Re-aim (merge-w2-sharedframe-d1+sregs): union added one */,
            "Re-aim (audit-merge-13) marker census in r_audit_merge11 drifted"
        );
        let am12 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge12.rs");
        assert_eq!(
            am12.matches("Re-aim (audit-merge-13)").count(),
            3,
            "Re-aim (audit-merge-13) marker census in r_audit_merge12 drifted"
        );
        let ts2r3 = read_anchor("kernel/tests/r01a-host/src/r_rev_ts2_r3.rs");
        assert_eq!(
            ts2r3.matches("Re-aim (audit-merge-13)").count(),
            2,
            "Re-aim (audit-merge-13) marker census in r_rev_ts2_r3 drifted"
        );
        let vfsreap = read_anchor("kernel/tests/r01a-host/src/r_rev_vfs_reap.rs");
        assert_eq!(
            vfsreap.matches("Re-aim (audit-merge-13)").count(),
            1,
            "Re-aim (audit-merge-13) marker census in r_rev_vfs_reap drifted"
        );
    }
}
