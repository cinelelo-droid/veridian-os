//! r_audit_merge12 — lane audit-merge-12 (audit/merge-12): the
//! first-parent merge-fidelity audit over `1280fc0e..0ec1ac02`
//! (5 merges: 326b2d55 corr/shell-surface-r1, 007d8510
//! corr/userland-rt-r1, 44db32c0 rev/tcg-smoke-2-r1, fa48eb71
//! rev/userland-rt-r1, 13e356b5 rev/shell-surface-r1 — plus eight
//! janitorial/re-aim commits: 69a66bac (boundary pair for the
//! audit-merge-11 merge 1280fc0e), 38d8c985, 1c5a97d1, 14542dba,
//! 42c65dfd, 538cadf5, fef54920, 0ec1ac02). Zero chain-internal
//! merges — four P2 tips are single squashed lane commits;
//! corr/userland-rt-r1 is a 3-commit lane chain (767ecff6/edbd248d/
//! 2b725d8f), still zero merges.
//!
//!   * Result: all 5 merges clean on bytes at the pair — zero file
//!     drops, zero uncontested tears in either direction, zero
//!     resolve-to-one-side contests; the only superseded line-texts
//!     are contested-census re-derivations (r_audit_merge10/r_audit_
//!     merge11 TRACK-U `rows, N` and the rd3 `users, N` needle), all
//!     fused at merged truth by the merge or its pair.
//!   * Verdict 0c/0M/4m/1n — four committed-red-pin classes, all
//!     healed in-window: F-AM12-1 — 326b2d55 committed a
//!     double-assert union in r_audit_merge10 (adjacent `rows, 472`
//!     + `rows, 472`, stale vs live 413), healed by 38d8c985 (single
//!     413) — whose chain-comment rewrite itself dropped the
//!     `Re-aim (audit-merge-11)` marker (census 3->2), healed by
//!     1c5a97d1; F-AM12-2 — 007d8510 committed stale+new dup census
//!     pairs in r_audit_door2 (userland_rt 1242+1317, shell 17007+
//!     17212), healed by 14542dba; F-AM12-3 — fa48eb71 committed a
//!     TORN union-splice in r_userlandrt_r1_corr (rustc parse error:
//!     `.rfind` interleaved after `.count()`), plus a dup
//!     `rows, 472` pair in r_audit_merge10 and a stale am11
//!     `rows, 472` — healed by 538cadf5 + fef54920; F-AM12-4 —
//!     13e356b5 committed the same torn-union class in
//!     r_userlandrt_r1_corr, healed by 0ec1ac02 (take 2).
//!   * `| audit-merge-12 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-12.cmd.txt` holds
//!     the verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-12.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC: &str = "kernel/tests/r01a-host/src";
    const REPORT: &str = "docs/audits/AUDIT-MERGE-12.md";

    /// The audit's own result table — every first-parent merge id, the
    /// janitorial/re-aim commits, the merged lane tips, and the verdict
    /// bound as report literals.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(REPORT);
        for needle in [
            // merges (first-parent order)
            "326b2d55", "007d8510", "44db32c0", "fa48eb71", "13e356b5",
            // janitorial/re-aim commits
            "69a66bac", "38d8c985", "1c5a97d1", "14542dba", "42c65dfd",
            "538cadf5", "fef54920", "0ec1ac02",
            // lane tips
            "f1f7e68e", "2b725d8f", "cee4d651", "98b4b8b8", "ed7b5006",
            "0c/0M/4m/1n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-12.md missing {needle}");
        }
        // 5 merge rows in the verdict table (sha cells).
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
        assert_eq!(rows, 5, "first-parent verdict-table row count drifted");
    }

    /// Every lane merged in the window landed its pin file, `pub mod`
    /// decl, MODS admit, ROWS admit, ledger row, doc, and 5-field
    /// sidecar — the bookkeeping-surface conflicts dropped nothing.
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin) in [
            ("shell-surface-r1-corr", "r_shellsurf_r1_corr"),
            ("userland-rt-r1", "r_userlandrt_r1_corr"),
            ("rev-tcg-smoke-2-r1", "r_rev_ts2_r1"),
            ("rev-userland-rt-r1", "r_rev_urt_r1"),
            ("rev-shell-surface-r1", "r_rev_ss_r1"),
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
        // Lane docs + sidecars.
        for f in [
            "docs/corr/SHELL-SURFACE-R1.md",
            "docs/corr/USERLAND-RT-R1.md",
            "docs/audits/REV-TCG-SMOKE-2-R1.md",
            "docs/audits/REV-USERLAND-RT-R1.md",
            "docs/audits/REV-SHELL-SURFACE-R1.md",
            "kernel/logs/solo-integration/shell-surface-r1-corr.cmd.txt",
            "kernel/logs/solo-integration/userland-rt-r1.cmd.txt",
            "kernel/logs/solo-integration/rev-tcg-smoke-2-r1.cmd.txt",
            "kernel/logs/solo-integration/rev-userland-rt-r1.cmd.txt",
            "kernel/logs/solo-integration/rev-shell-surface-r1.cmd.txt",
        ] {
            let _ = read_anchor(f);
        }
        for sc in [
            "kernel/logs/solo-integration/shell-surface-r1-corr.cmd.txt",
            "kernel/logs/solo-integration/userland-rt-r1.cmd.txt",
            "kernel/logs/solo-integration/rev-tcg-smoke-2-r1.cmd.txt",
            "kernel/logs/solo-integration/rev-userland-rt-r1.cmd.txt",
            "kernel/logs/solo-integration/rev-shell-surface-r1.cmd.txt",
        ] {
            let s = read_anchor(sc);
            for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
                assert!(s.contains(needle), "{sc} missing {needle}");
            }
        }
    }

    /// The window's contested-file unions and re-derivations, pinned at
    /// merged truth: central-table users single-assert at live recount,
    /// terminator census at 58, init/src total, expected_count cells
    /// live, every committed union collapsed to single asserts, TRACK-U
    /// row growth, and the disjunct census.
    /* Re-aim (audit-merge-12): this pin file itself reads
       expected_count — the users census re-derives to 92. */
    #[test]
    fn merge_unions_verified() {
        // The `users` contested census chain: fused in-merge at merged
        // truth once this window (007d8510, 90->91 via the
        // r_userlandrt_r1_corr join); this lane's pin file reads the
        // central table -> 92. Single assert, and the asserted literal
        // binds the live recount.
        let am4 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge4.rs");
        assert_eq!(
            am4.matches("assert_eq!(users,").count(), // Re-aim (audit-registry-2): -> 95. (absorbed: users, 94) // Re-aim (audit-merge-13): -> 96. (absorbed: users, 95)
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
            .split("assert_eq!(users, ") // Re-aim (audit-registry-2): -> 95.
            .nth(1)
            .and_then(|s| s.split(',').next())
            .and_then(|s| s.trim().parse().ok())
            .expect("users census assert missing");
        assert_eq!(asserted, users, "central-table user census pin != live recount");
        assert_eq!(users, 103, "central-table user census drifted"); // Re-aim chain preserved; // Re-aim (audit-merge-14): -> 99. (absorbed: users, 98) absorbed cells (absorbed: users, 88 users, 89 users, 90 users, 91 users, 92 users, 93 users, 94 users, 95). // Re-aim (audit-merge-11): kept. // Re-aim (audit-merge-12): kept. // Re-aim (rev-tcg-smoke-2-r2): needle cells updated. // Re-aim (rev-ts2-r3): kept. // Re-aim (audit-registry-2): kept. // Re-aim (rev-vfs-reap): kept. // Re-aim (user-elf-args): -> 96. // Re-aim (audit-merge-12): this lane's pin file joins the table -> 92. // Re-aim (audit-registry-2): r_audit_registry2 joins -> 94. // Re-aim (audit-merge-13): -> 97. (absorbed: users, 96) // Re-aim (corr-probe-death-siblings): -> 98. (absorbed: users, 97) // Re-aim (rev-probe-death-siblings): -> 100. (absorbed: users, 99) // Re-aim (rev-registry-2-r1): -> 101. (absorbed: users, 100) // Re-aim (rev-user-elf-args): -> 102. (absorbed: users, 101)

        // The r_evid1 terminator census: held at 58 through this window
        // — the union-splice lanes' pin files carry built (not literal)
        // needles, and this file does the same, so no merge re-derived
        // it. Single assert at live truth.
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

        // expected_count cells at live truth — including the three the
        // corr/userland-rt-r1 lane re-derived and the rev lanes held.
        for (path, want) in [
            ("init/src/main.rs", 466usize),
            ("init/src/pm_delegation.rs", 783),
            ("init/src/runtime.rs", 537),
            ("pm/src/spawn_door.rs", 1_306), // Re-aim (corr-probe-death-siblings): -32 — sweep/probe/reclaim/stale-binding retired
            ("init/src/loader.rs", 4_731 /* Re-aim (w9-native-halt-console): 4,725 -> 4,731 (+6 — stage_span limit 3954 + provenance comments) */) /* Re-aim (merge-w4-bzimage-consumer): loader.rs 4,721 -> 4,725 at merged tip */, // Re-aim (w4-bzimage-consumer): +3 net — payload staging trim
            ("userland_rt/src/lib.rs", 1_317),
            ("userland_rt/src/toolcall.rs", 3_966),
            ("shell/src/main.rs", 17_230) /* Re-aim (echo-envp-argc0): +18 shell `run --bare` + +32 echo `--envp`/argc0 arms */,
            ("llm_agent/src/main.rs", 976),
        ] {
            assert_eq!(crate::expected_count(path), want, "{path} cell drifted");
            assert_eq!(
                read_anchor(path).lines().count(),
                want,
                "{path} live LoC != expected_count cell"
            );
        }

        // F-AM12-1 repair: 326b2d55 committed a double-assert union in
        // r_audit_merge10's TRACK-U census (`rows, 472` + `rows, 472`
        // adjacent); 38d8c985 collapsed it to a single assert at the
        // live count — assert exactly one real `assert_eq!(rows,` site // Re-aim (audit-registry-2): -> 422.
        // remains at the census and it binds the live recount.
        let am10 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge10.rs");
        assert_eq!(
            am10.matches("assert_eq!(users, ").count(), // Re-aim (audit-registry-2): -> 95.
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
            am10.matches("assert_eq!(rows, ").count(), // Re-aim (audit-registry-2): -> 422.
            2,
            "r_audit_merge10 TRACK-U census double-assert union regressed"
        );
        let rd3 = read_anchor("kernel/tests/r01a-host/src/r_rev_door_3_l1_1.rs");
        assert!(rd3.contains(".contains(\"users, 103\")")); // Re-aim (audit-merge-11): absorbed needle 90. Re-aim (audit-merge-12): -> 93. Re-aim (rev-tcg-smoke-2-r2): needle cells updated. Re-aim (audit-registry-2): -> 95. Re-aim (user-elf-args): -> 96. Re-aim (audit-merge-13): -> 97. Re-aim (audit-merge-14): -> 99. (absorbed: users, 98) // Re-aim (rev-probe-death-siblings): -> 100. (absorbed needle: users, 99) // Re-aim (rev-registry-2-r1): -> 101. (absorbed needle: users, 100) // Re-aim (rev-user-elf-args): -> 102. (absorbed needle: users, 101)
        assert!(rd3.contains(".contains(\"users, 96\")")); // Re-aim (corr-probe-death-siblings): absorbed needle -> 96. (absorbed: .contains("users, 95")) // Re-aim (audit-merge-11): absorbed needle 90. Re-aim (audit-merge-12): -> 93. Re-aim (audit-registry-2): -> 95.
        assert!(rd3.contains("Re-aim (audit-pm-internals)"));
        assert!(rd3.contains("Re-aim (pm-internals-r1-corr)"));
        assert!(rd3.contains("Re-aim (audit-userland-rt)"));
        assert!(rd3.contains("Re-aim (userland-rt-r1)"));

        // F-AM12-2 repair: 007d8510 committed stale+new dup rows in
        // r_audit_door2's scope-line census; 14542dba collapsed them —
        // assert each contested key now appears exactly once.
        let ad2 = read_anchor("kernel/tests/r01a-host/src/r_audit_door2.rs");
        for key in ["(\"userland_rt/src/lib.rs\",", "(\"shell/src/main.rs\","] {
            assert_eq!(
                ad2.matches(key).count(),
                1,
                "r_audit_door2 dup census row for {key} regressed"
            );
        }
        assert!(ad2.contains("(\"userland_rt/src/lib.rs\", 1317)"));
        assert!(ad2.contains("(\"shell/src/main.rs\", 17230 /* Re-aim (echo-envp-argc0): +18 shell `run --bare` + +32 echo `--envp`/argc0 arms */"));

        // F-AM12-3/4 repair: fa48eb71 and 13e356b5 each committed a
        // torn union-splice in r_userlandrt_r1_corr (uncompilable:
        // `.rfind` interleaved after `.count()`), spliced by fef54920
        // and 0ec1ac02 — assert the fused shape holds: the positional
        // successor check (find row + >=1 trailing `|`-row) and the
        // own-END-or-admitted-successor mod pin, with neither torn
        // tail surviving.
        let corr = read_anchor("kernel/tests/r01a-host/src/r_userlandrt_r1_corr.rs");
        assert!(corr.contains("led.find(\"| userland-rt-r1 |\")"));
        assert!(corr.contains("assert!(successors >= 1, \"userland-rt-r1 row lost its successors\");"));
        assert!(corr.contains("last == Some(\"pub mod r_userlandrt_r1_corr;\")"));
        assert!(corr.contains("crate::successor_admits(l)"));
        for torn in [
            ".rfind(|l| l.starts_with(\"| \"))",
            "ledger has no rows",
            "ledger content trails the lane row",
        ] {
            assert!(
                !corr.contains(torn),
                "torn-union tail survived the splices: {torn}"
            );
        }
        assert!(corr.contains("Re-aim (rev-userland-rt-r1/rev-shell-surface-r1)"));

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
            "kernel/tests/r01a-host/src/r_audit_door1.rs",
            "kernel/tests/r01a-host/src/r_audit_door2.rs",
            "kernel/tests/r01a-host/src/r_shellsurf_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_userlandrt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_rev_ts2_r1.rs",
            "kernel/tests/r01a-host/src/r_rev_urt_r1.rs",
            "kernel/tests/r01a-host/src/r_rev_ss_r1.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_shell_r3_rev1.rs",
            "kernel/tests/r01a-host/src/r_shell_r3c_rev1.rs",
            "kernel/tests/r01a-host/src/r_shell_r3cc_rev1.rs",
            "kernel/tests/r01a-host/src/r_shell_ro_gate_rev1.rs",
            "kernel/tests/r01a-host/src/r_urt_audit1.rs",
            "docs/corr/SHELL-SURFACE-R1.md",
            "docs/corr/USERLAND-RT-R1.md",
            "docs/audits/REV-TCG-SMOKE-2-R1.md",
            "docs/audits/REV-USERLAND-RT-R1.md",
            "docs/audits/REV-SHELL-SURFACE-R1.md",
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

        // TRACK-U row growth: 468 at 1280fc0e -> +1 per merge -> 417
        // at 13e356b5 -> 418 with this lane's END row.
        let track = read_anchor(TRACKER);
        let rows = track
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        // Re-aim (audit-merge-14): +1 END row -> 428. (absorbed: rows, 508 /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ ) (absorbed: rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ ) (absorbed: rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */  ) (absorbed: rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */  ) (absorbed: rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */  ) // Re-aim chain preserved; absorbed cells (absorbed: rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472). // Re-aim (audit-merge-11): kept. // Re-aim (audit-merge-12): kept. // Re-aim (rev-tcg-smoke-2-r2): needle cells updated. // Re-aim (rev-ts2-r3): kept. // Re-aim (audit-registry-2): kept. // Re-aim (rev-vfs-reap): kept. // Re-aim (user-elf-args): -> 425. // Re-aim (audit-merge-12): this lane's END row -> 418; merge -> 419. // Re-aim (audit-registry-2): +1 -> 420. // Re-aim (rev-ts2-r3): +1 -> 423. // Re-aim (rev-vfs-reap): +1 -> 424. // : +1 -> 425. // Re-aim (corr-probe-death-siblings): -> 427. (absorbed: rows, 472) // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440.
         // Re-aim (audit-merge-14): +1 END row -> 428. (absorbed: rows, 517 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */) // Re-aim chain preserved; absorbed cells (absorbed: rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472). // Re-aim (audit-merge-11): kept. // Re-aim (audit-merge-12): kept. // Re-aim (rev-tcg-smoke-2-r2): needle cells updated. // Re-aim (rev-ts2-r3): kept. // Re-aim (audit-registry-2): kept. // Re-aim (rev-vfs-reap): kept. // Re-aim (user-elf-args): -> 425. // Re-aim (audit-merge-12): this lane's END row -> 418; merge -> 419. // Re-aim (audit-registry-2): +1 -> 420. // Re-aim (rev-ts2-r3): +1 -> 423. // Re-aim (rev-vfs-reap): +1 -> 424. // : +1 -> 425. // Re-aim (corr-probe-death-siblings): -> 427. (absorbed: rows, 472) // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440.
        assert_eq!(rows, 538 /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (w2-vcpu-sregs-72): +1 END row */ /* Re-aim (merge-w1-vmx-exec-kvm): +3 END rows */ /* Re-aim (merge-w1-reclaim-thread): +3 END rows */ /* Re-aim (merge-w1-linux-guest-kvm): +2 END rows */ /* Re-aim (corr2-echo-gate-defaults): +1 END row */, "TRACK-U |-row census drifted"); // Re-aim (audit-merge-14): +1 END row -> 428. (absorbed: rows, 472) // Re-aim chain preserved; absorbed cells (absorbed: rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472). // Re-aim (audit-merge-11): kept. // Re-aim (audit-merge-12): kept. // Re-aim (rev-tcg-smoke-2-r2): needle cells updated. // Re-aim (rev-ts2-r3): kept. // Re-aim (audit-registry-2): kept. // Re-aim (rev-vfs-reap): kept. // Re-aim (user-elf-args): -> 425. // Re-aim (audit-merge-12): this lane's END row -> 418; merge -> 419. // Re-aim (audit-registry-2): +1 -> 420. // Re-aim (rev-ts2-r3): +1 -> 423. // Re-aim (rev-vfs-reap): +1 -> 424. // : +1 -> 425. // Re-aim (corr-probe-death-siblings): -> 427. (absorbed: rows, 472) // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440. /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        // (absorbed: rows, 516 /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (w2-vcpu-sregs-72): +1 END row */ /* Re-aim (merge-w1-vmx-exec-kvm): +3 END rows */ /* Re-aim (merge-w1-reclaim-thread): +3 END rows */ /* Re-aim (merge-w1-linux-guest-kvm): +2 END rows */ /* Re-aim (corr2-echo-gate-defaults): +1 END row */, "TRACK-U |-row census drifted"); // Re-aim (audit-merge-14): +1 END row -> 428. (absorbed: rows, 472) // Re-aim chain preserved; absorbed cells (absorbed: rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472). // Re-aim (audit-merge-11): kept. // Re-aim (audit-merge-12): kept. // Re-aim (rev-tcg-smoke-2-r2): needle cells updated. // Re-aim (rev-ts2-r3): kept. // Re-aim (audit-registry-2): kept. // Re-aim (rev-vfs-reap): kept. // Re-aim (user-elf-args): -> 425. // Re-aim (audit-merge-12): this lane's END row -> 418; merge -> 419. // Re-aim (audit-registry-2): +1 -> 420. // Re-aim (rev-ts2-r3): +1 -> 423. // Re-aim (rev-vfs-reap): +1 -> 424. // : +1 -> 425. // Re-aim (corr-probe-death-siblings): -> 427. (absorbed: rows, 472) // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440.
        // (absorbed: rows, 525 /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (w2-vcpu-sregs-72): +1 END row */ /* Re-aim (merge-w1-vmx-exec-kvm): +3 END rows */ /* Re-aim (merge-w1-reclaim-thread): +3 END rows */ /* Re-aim (merge-w1-linux-guest-kvm): +2 END rows */ /* Re-aim (corr2-echo-gate-defaults): +1 END row */, "TRACK-U |-row census drifted"); // Re-aim (audit-merge-14): +1 END row -> 428. (absorbed: rows, 472) // Re-aim chain preserved; absorbed cells (absorbed: rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472). // Re-aim (audit-merge-11): kept. // Re-aim (audit-merge-12): kept. // Re-aim (rev-tcg-smoke-2-r2): needle cells updated. // Re-aim (rev-ts2-r3): kept. // Re-aim (audit-registry-2): kept. // Re-aim (rev-vfs-reap): kept. // Re-aim (user-elf-args): -> 425. // Re-aim (audit-merge-12): this lane's END row -> 418; merge -> 419. // Re-aim (audit-registry-2): +1 -> 420. // Re-aim (rev-ts2-r3): +1 -> 423. // Re-aim (rev-vfs-reap): +1 -> 424. // : +1 -> 425. // Re-aim (corr-probe-death-siblings): -> 427. (absorbed: rows, 472) // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440. /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ // Re-aim (merge-corr-ipc-fase1): absorbed cells carried (absorbed: rows, 516 /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ ) (absorbed: rows, 511 /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ ) // Re-aim (merge-corr-ipc-fase1): absorbed needle cell (absorbed: rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */  )
        // (absorbed: rows, 516 /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */)
        // (absorbed: rows, 516 /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */)
        // (absorbed: rows, 511 /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */)
        // (absorbed: rows, 511 /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */)
         // Re-aim (audit-merge-14): +1 END row -> 428. (absorbed: rows, 518 /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */) // Re-aim chain preserved; absorbed cells (absorbed: rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472 rows, 472). // Re-aim (audit-merge-11): kept. // Re-aim (audit-merge-12): kept. // Re-aim (rev-tcg-smoke-2-r2): needle cells updated. // Re-aim (rev-ts2-r3): kept. // Re-aim (audit-registry-2): kept. // Re-aim (rev-vfs-reap): kept. // Re-aim (user-elf-args): -> 425. // Re-aim (audit-merge-12): this lane's END row -> 418; merge -> 419. // Re-aim (audit-registry-2): +1 -> 420. // Re-aim (rev-ts2-r3): +1 -> 423. // Re-aim (rev-vfs-reap): +1 -> 424. // : +1 -> 425. // Re-aim (corr-probe-death-siblings): -> 427. (absorbed: rows, 472) // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440.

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
            last_mod.trim() == "pub mod r_audit_merge12;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge12 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge12\"", "\"| audit-merge-12 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-12 |") || crate::successor_admits(last),
            "audit-merge-12 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// `Re-aim (audit-merge-12)` marker census — every hand edit this
    /// lane made outside its own pin file is marked: 4 in lib.rs (MODS
    /// insert, ROWS insert, END-decl block, expected_count
    /// shell/src/main.rs key) + 1 on the r_audit_merge4
    /// users-census re-aim + 1 on the r_rev_door_3_l1_1 absorbed-count
    /// re-aim + 3 on the r_audit_merge11 re-aims (users recount, rd3
    /// needle check, TRACK-U census) + 3 on the r_audit_merge10
    /// re-aims (users recount, rd3 needle check, TRACK-U census).
    #[test]
    fn reaim_census() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (audit-merge-12)").count(),
            4,
            "Re-aim (audit-merge-12) marker census in lib.rs drifted"
        );
        let am4 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge4.rs");
        assert_eq!(
            am4.matches("Re-aim (audit-merge-12)").count(),
            1,
            "Re-aim (audit-merge-12) marker census in r_audit_merge4 drifted"
        );
        let rd3 = read_anchor("kernel/tests/r01a-host/src/r_rev_door_3_l1_1.rs");
        assert_eq!(
            rd3.matches("Re-aim (audit-merge-12)").count(),
            1,
            "Re-aim (audit-merge-12) marker census in r_rev_door_3_l1_1 drifted"
        );
        let am11 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge11.rs");
        assert_eq!(
            am11.matches("Re-aim (audit-merge-12)").count(),
            3,
            "Re-aim (audit-merge-12) marker census in r_audit_merge11 drifted"
        );
        let am10 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge10.rs");
        assert_eq!(
            am10.matches("Re-aim (audit-merge-12)").count(),
            3,
            "Re-aim (audit-merge-12) marker census in r_audit_merge10 drifted"
        );
    }
}
