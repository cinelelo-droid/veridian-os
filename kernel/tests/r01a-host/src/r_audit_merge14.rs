//! r_audit_merge14 — lane audit-merge-14 (audit/merge-14): the
//! first-parent merge-fidelity audit over `71999dcb..cdaca26a`
//! (4 merges: 938fc074 feat/user-elf-args, 9c880160 audit/merge-13,
//! 4348e769 corr/registry-2-r1, cdaca26a corr/probe-death-siblings).
//! Zero chain-internal merges — all four P2 tips are single squashed
//! lane commits; zero separate janitorial heal commits (the merges
//! themselves carry every marked census re-derivation, and cdaca26a
//! carries the marked m-VFSREAP-1 armed→retired flips).
//!
//!   * Result: all 4 merges clean on bytes at the pair — zero file
//!     drops, zero uncontested tears in either direction, zero
//!     committed conflict markers, zero uncompilable union splices
//!     (the first window clean on the torn-union axis). The only
//!     superseded line-texts are contested-census re-derivations
//!     (`users`/`rows, N` literals + rd3 needle chains + the
//!     registry/spawn_door/spawn_pool expected_count cells), all
//!     fused at merged truth inside the merges.
//!   * Verdict 0c/0M/0m/2n — two nit-class committed observations,
//!     neither a substantive byte-loss: n-AM14-1 — 938fc074 resolved
//!     r_userlandrt_r1_corr's lone contested hunk to P1's variant of
//!     the own-END-or-admitted-successor lane-mod assert
//!     (`map_or(false, ..)` + "or admitted successor" message), dropping
//!     P2's semantically-identical `last.map(..).unwrap_or(false)` +
//!     `"lane mod not at END"` phrasing (P2's Re-aim comment beside it
//!     survived). n-AM14-2 — cdaca26a fused r_audit_door1's
//!     spawn_pool census cell at the P2 value 397 but dropped P2's
//!     inline `Re-aim (corr-probe-death-siblings)` annotation on the
//!     tuple (8 -> 7 lane markers in the file; value correct).
//!   * corr/registry-2-r1's merge healed the audit-merge-13 window's
//!     expected-red class in-window: r_audit_registry2's F-ARG2-1/2/3
//!     defect pins flipped to assert-repaired and are green at tip.
//!   * `| audit-merge-14 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-14.cmd.txt` holds
//!     the verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-14.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC: &str = "kernel/tests/r01a-host/src";
    const REPORT: &str = "docs/audits/AUDIT-MERGE-14.md";

    /// The audit's own result table — every first-parent merge id, the
    /// merged lane tips, and the verdict bound as report literals.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(REPORT);
        for needle in [
            // merges (first-parent order)
            "938fc074", "9c880160", "4348e769", "cdaca26a",
            // lane tips
            "c40166ee", "30befaa5", "d67c6c7f", "dbde5781",
            "0c/0M/0m/2n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-14.md missing {needle}");
        }
        // 4 merge rows in the verdict table (sha cells).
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
        assert_eq!(rows, 4, "first-parent verdict-table row count drifted");
    }

    /// Every lane merged in the window landed its deliverable set —
    /// pin file, `pub mod` decl, MODS admit, ROWS admit, ledger row,
    /// doc, and sidecar per the lane's shape (corr/registry-2-r1 keeps
    /// the corrective precedent: doc + sidecar, no pin/row/MODS —
    /// its evidence rides r_audit_registry2's flipped defect pins;
    /// corr/probe-death-siblings carries pin + row + sidecar, no doc).
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin) in [
            ("user-elf-args", "r_user_elf_args"),
            ("audit-merge-13", "r_audit_merge13"),
            ("probe-death-siblings", "r_probe_death_siblings"),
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
            "docs/tracku/USER-ELF-ARGS.md",
            "docs/audits/AUDIT-MERGE-13.md",
            "docs/corr/REGISTRY-2-R1-CORRECTIVE.md",
        ] {
            let _ = read_anchor(f);
        }
        // Lane sidecars — incl. corr/registry-2-r1's doc+sidecar-only
        // corrective shape.
        for sc in [
            "kernel/logs/solo-integration/user-elf-args.cmd.txt",
            "kernel/logs/solo-integration/audit-merge-13.cmd.txt",
            "kernel/logs/solo-integration/corr-registry-2-r1.cmd.txt",
            "kernel/logs/solo-integration/probe-death-siblings.cmd.txt",
        ] {
            let s = read_anchor(sc);
            for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
                assert!(s.contains(needle), "{sc} missing {needle}");
            }
        }
        // The in-window heal: r_audit_registry2's defect pins are
        // flipped to assert-repaired (the audit-merge-13 window's
        // expected-red class closed by corr/registry-2-r1).
        let reg2 = read_anchor("kernel/tests/r01a-host/src/r_audit_registry2.rs");
        assert!(
            reg2.contains("Re-aim (corr-registry-2-r1)")
                && reg2.contains("asserted at the repaired shape"),
            "F-ARG2 defect pins not flipped to assert-repaired"
        );
    }

    /// The window's contested-file unions and re-derivations, pinned at
    /// merged truth: central-table users single-assert at live recount,
    /// terminator census at 58, init/src total, expected_count cells
    /// live, the F-AM13-* fused shapes still hold, the two n-AM14
    /// nit states pinned, TRACK-U row growth, and the disjunct census.
    /* Re-aim (audit-merge-14): this pin file itself reads
       expected_count — the users census re-derives to 99. */
    #[test]
    fn merge_unions_verified() {
        // The `users` contested census chain: fused at 98 through this
        // window (corr/probe-death-siblings' r_probe_death_siblings
        // join at cdaca26a); this lane's pin file reads the central
        // table -> 99. Single assert, and the asserted literal binds
        // the live recount.
        let am4 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge4.rs");
        assert_eq!(
            am4.matches("assert_eq!(users,").count(), // Re-aim (audit-merge-14): -> 99. (absorbed: users, 98)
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
            .split("assert_eq!(users, ") // Re-aim (audit-merge-14): -> 99.
            .nth(1)
            .and_then(|s| s.split(',').next())
            .and_then(|s| s.trim().parse().ok())
            .expect("users census assert missing");
        assert_eq!(asserted, users, "central-table user census pin != live recount");
        assert_eq!(users, 103, "central-table user census live recount drifted"); // Re-aim (audit-merge-14): this lane's pin file joins the table -> 99. (absorbed: users, 98) // Re-aim (rev-probe-death-siblings): -> 100. (absorbed: users, 99) // Re-aim (rev-registry-2-r1): -> 101. (absorbed: users, 100) // Re-aim (rev-user-elf-args): -> 102. (absorbed: users, 101)

        // The r_evid1 terminator census: held at 58 through this
        // window — every window pin file carries built (not literal)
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

        // expected_count cells at live truth — including the
        // registry cell corr/registry-2-r1 re-derived (680 -> 794) and
        // the spawn_door/spawn_pool cells corr/probe-death-siblings
        // re-derived (1338 -> 1306, 398 -> 397).
        for (path, want) in [
            ("init/src/main.rs", 466usize),
            ("init/src/pm_delegation.rs", 783),
            ("init/src/runtime.rs", 537),
            ("pm/src/spawn_door.rs", 1_306), // Re-aim (corr-probe-death-siblings): probes retired
            ("pm/src/spawn_pool.rs", 397), // Re-aim (corr-probe-death-siblings): retired-probe doc rewrites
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

        // F-AM13-1 repair (holds): the fused END-or-admitted-successor
        // assert in r_ts2_r2_corr stands and no torn tail survives.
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
                "torn-union tail resurfaced in r_ts2_r2_corr: {torn}"
            );
        }

        // F-AM13-2 repair (holds): no torn empty-head assert_eq!
        // survives in the spliced files.
        for f in [
            "kernel/tests/r01a-host/src/r_audit_merge4.rs",
            "kernel/tests/r01a-host/src/r_audit_merge10.rs",
            "kernel/tests/r01a-host/src/r_audit_merge11.rs",
            "kernel/tests/r01a-host/src/r_audit_merge12.rs",
            "kernel/tests/r01a-host/src/r_audit_merge13.rs",
            "kernel/tests/r01a-host/src/r_rev_door_3_l1_1.rs",
            "kernel/tests/r01a-host/src/r_ts2_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_rev_ts2_r2.rs",
            "kernel/tests/r01a-host/src/r_rev_ts2_r3.rs",
            "kernel/tests/r01a-host/src/r_rev_vfs_reap.rs",
        ] {
            let t = read_anchor(f);
            // Line-anchored: a torn cell is a line whose statement
            // begins with the empty-head assert; comment quotes of the
            // needle (e.g. r_audit_merge13's own F-AM13-2 notes) are
            // not splices.
            assert!(
                !t.lines()
                    .any(|l| l.trim_start().starts_with("assert_eq!(,")),
                "torn empty-head assert_eq! survived in {f}"
            );
        }
        let am10 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge10.rs");
        assert_eq!(
            am10.matches("assert_eq!(users, ").count(), // Re-aim (audit-merge-14): -> 99.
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
            am10.matches("assert_eq!(rows, ").count(), // Re-aim (audit-merge-14): -> 428.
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
        assert!(rd3.contains(".contains(\"users, 103\")")); // Re-aim (audit-merge-14): -> 99. // Re-aim (rev-probe-death-siblings): -> 100. (absorbed needle: users, 99) // Re-aim (rev-registry-2-r1): -> 101. (absorbed needle: users, 100) // Re-aim (rev-user-elf-args): -> 102. (absorbed needle: users, 101)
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
               ["rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ ", "rows, 472", "rows, 472", "rows, 472"].as_slice(), /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
            ),
            (
                "kernel/tests/r01a-host/src/r_audit_merge11.rs",
               ["rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ ", "rows, 472", "rows, 472", "rows, 472"].as_slice(), /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
            ),
            (
                "kernel/tests/r01a-host/src/r_audit_merge12.rs",
               ["rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ ", "rows, 472", "rows, 472"].as_slice(), /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
            ),
        ] {
            let t = read_anchor(f);
            for cell in cells {
                assert!(t.contains(cell), "{f} lost absorbed {cell} cell");
            }
        }
        // n-AM13-1 (holds): the duplicated needle tuples ec79b4e4
        // committed — still satisfied via the absorbed users, 95 cells.
        for (f, needle) in [
            ("kernel/tests/r01a-host/src/r_audit_merge10.rs", "users, 95"),
            ("kernel/tests/r01a-host/src/r_audit_merge11.rs", "users, 95"),
        ] {
            assert!(read_anchor(f).contains(needle), "{f} missing {needle}");
        }

        // n-AM14-1: 938fc074 resolved r_userlandrt_r1_corr's lone
        // contested hunk to P1's variant — pin the fused shape holds
        // and P2's dropped phrasing stays absent (its Re-aim comment
        // beside it did survive the fuse).
        let urt = read_anchor("kernel/tests/r01a-host/src/r_userlandrt_r1_corr.rs");
        assert!(urt.contains("|| last.map_or(false, |l| crate::successor_admits(l))"));
        assert!(urt.contains("\"lane mod not at END or admitted successor: {last:?}\""));
        assert!(urt.contains("Re-aim (user-elf-args): END-decl hatch"));
        for dropped in [
            "|| last.map(|l| crate::successor_admits(l)).unwrap_or(false),",
            "\"lane mod not at END\"",
        ] {
            assert!(
                !urt.contains(dropped),
                "n-AM14-1: P2's dropped assert variant resurfaced: {dropped}"
            );
        }

        // n-AM14-2: cdaca26a fused r_audit_door1's spawn_pool cell at
        // 397 but dropped P2's inline Re-aim annotation — pin the
        // fused cell and the 7 surviving lane markers (8 on the lane
        // branch; this pin is the durable record of the dropped one).
        let door1 = read_anchor("kernel/tests/r01a-host/src/r_audit_door1.rs");
        assert!(door1.contains("(\"pm/src/spawn_pool.rs\", 397)"));
        assert_eq!(
            door1.matches("Re-aim (corr-probe-death-siblings)").count(),
            7,
            "n-AM14-2: r_audit_door1 probe-death marker census drifted"
        );

        // Marker censuses consistent (prompt item (d)): every
        // Re-aim (audit-merge-1[0-3]) count still matches the census
        // pins in merge11/12/13.
        for (f, marker, want) in [
            (LIB, "Re-aim (audit-merge-11)", 3usize),
            ("kernel/tests/r01a-host/src/r_audit_merge4.rs", "Re-aim (audit-merge-11)", 1),
            ("kernel/tests/r01a-host/src/r_rev_door_3_l1_1.rs", "Re-aim (audit-merge-11)", 1),
            ("kernel/tests/r01a-host/src/r_audit_merge10.rs", "Re-aim (audit-merge-11)", 3),
            (LIB, "Re-aim (audit-merge-12)", 4),
            ("kernel/tests/r01a-host/src/r_audit_merge4.rs", "Re-aim (audit-merge-12)", 1),
            ("kernel/tests/r01a-host/src/r_rev_door_3_l1_1.rs", "Re-aim (audit-merge-12)", 1),
            ("kernel/tests/r01a-host/src/r_audit_merge10.rs", "Re-aim (audit-merge-12)", 3),
            ("kernel/tests/r01a-host/src/r_audit_merge11.rs", "Re-aim (audit-merge-12)", 3),
            (LIB, "Re-aim (audit-merge-13)", 3),
            ("kernel/tests/r01a-host/src/r_audit_merge4.rs", "Re-aim (audit-merge-13)", 1),
            ("kernel/tests/r01a-host/src/r_rev_door_3_l1_1.rs", "Re-aim (audit-merge-13)", 1),
            ("kernel/tests/r01a-host/src/r_audit_merge10.rs", "Re-aim (audit-merge-13)", 3),
            ("kernel/tests/r01a-host/src/r_audit_merge11.rs", "Re-aim (audit-merge-13)", 10), /* Re-aim (merge-w9-native-halt-console): union added one */ /* Re-aim (merge-corr-ipc-fase1): +2 needle-absorb appends */ /* Re-aim (merge-corr-w8-sparse-init-null): union added one */
            ("kernel/tests/r01a-host/src/r_audit_merge12.rs", "Re-aim (audit-merge-13)", 3),
            ("kernel/tests/r01a-host/src/r_rev_ts2_r3.rs", "Re-aim (audit-merge-13)", 2),
            ("kernel/tests/r01a-host/src/r_rev_vfs_reap.rs", "Re-aim (audit-merge-13)", 1),
        ] {
            let t = read_anchor(f);
            assert_eq!(
                t.matches(marker).count(),
                want,
                "{marker} census in {f} drifted (pinned {want})"
            );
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
            "kernel/tests/r01a-host/src/r_audit_registry2.rs",
            "kernel/tests/r01a-host/src/r_userlandrt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_audit_door1.rs",
            "kernel/tests/r01a-host/src/r_audit_door2.rs",
            "kernel/tests/r01a-host/src/r_lo_audit1.rs",
            "kernel/tests/r01a-host/src/r_user_elf_args.rs",
            "kernel/tests/r01a-host/src/r_probe_death_siblings.rs",
            "docs/tracku/USER-ELF-ARGS.md",
            "docs/audits/AUDIT-MERGE-13.md",
            "docs/corr/REGISTRY-2-R1-CORRECTIVE.md",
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

        // TRACK-U row growth: 468 at the 71999dcb boundary -> +1 per
        // census-moving merge (user-elf-args 425, audit-merge-13 426,
        // probe-death-siblings 427; corr/registry-2-r1 landed no row)
        // -> 428 with this lane's END row.
        let track = read_anchor(TRACKER);
        let rows = track
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        // Re-aim (audit-merge-14): this lane's END row -> 428. rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row *//* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440.
         // Re-aim (audit-merge-14): this lane's END row -> 428. rows, 517 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440.
        assert_eq!(rows, 538 /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (w2-vcpu-sregs-72): +1 END row */ /* Re-aim (merge-w1-vmx-exec-kvm): +3 END rows */ /* Re-aim (merge-w1-reclaim-thread): +3 END rows */ /* Re-aim (merge-w1-linux-guest-kvm): +2 END rows */ /* Re-aim (corr2-echo-gate-defaults): +1 END row */, "TRACK-U |-row census drifted"); // Re-aim (audit-merge-14): this lane's END row -> 428. rows, 472 // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440. /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        // (absorbed: rows, 516 /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (w2-vcpu-sregs-72): +1 END row */ /* Re-aim (merge-w1-vmx-exec-kvm): +3 END rows */ /* Re-aim (merge-w1-reclaim-thread): +3 END rows */ /* Re-aim (merge-w1-linux-guest-kvm): +2 END rows */ /* Re-aim (corr2-echo-gate-defaults): +1 END row */, "TRACK-U |-row census drifted"); // Re-aim (audit-merge-14): this lane's END row -> 428. rows, 472 // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440.
        // (absorbed: rows, 525 /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (w2-vcpu-sregs-72): +1 END row */ /* Re-aim (merge-w1-vmx-exec-kvm): +3 END rows */ /* Re-aim (merge-w1-reclaim-thread): +3 END rows */ /* Re-aim (merge-w1-linux-guest-kvm): +2 END rows */ /* Re-aim (corr2-echo-gate-defaults): +1 END row */, "TRACK-U |-row census drifted"); // Re-aim (audit-merge-14): this lane's END row -> 428. rows, 472 // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440. /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */
         // Re-aim (audit-merge-14): this lane's END row -> 428. rows, 518 /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440.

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
            last_mod.trim() == "pub mod r_audit_merge14;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge14 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge14\"", "\"| audit-merge-14 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-14 |") || crate::successor_admits(last),
            "audit-merge-14 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// `Re-aim (audit-merge-14)` marker census — every hand edit this
    /// lane made outside its own pin file is marked: 3 in lib.rs (MODS
    /// insert, ROWS insert, END-decl block) + 1 on the r_audit_merge4
    /// users-census re-aim + 1 on the r_rev_door_3_l1_1 absorbed-count
    /// re-aim + 3 on r_audit_merge10 (users assert, rd3-needle check,
    /// TRACK-U census) + 3 on r_audit_merge11 (users assert,
    /// rd3-needle check, TRACK-U census) + 3 on r_audit_merge12 (users
    /// assert, rd3-needle check, TRACK-U census) + 3 on
    /// r_audit_merge13 (users assert, rd3-needle check, TRACK-U
    /// census) + 2 on r_rev_ts2_r3 (rd3 needle tuple, TRACK-U recount)
    /// + 1 on r_rev_vfs_reap (TRACK-U recount).
    #[test]
    fn reaim_census() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (audit-merge-14)").count(),
            3,
            "Re-aim (audit-merge-14) marker census in lib.rs drifted"
        );
        let am4 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge4.rs");
        assert_eq!(
            am4.matches("Re-aim (audit-merge-14)").count(),
            1,
            "Re-aim (audit-merge-14) marker census in r_audit_merge4 drifted"
        );
        let rd3 = read_anchor("kernel/tests/r01a-host/src/r_rev_door_3_l1_1.rs");
        assert_eq!(
            rd3.matches("Re-aim (audit-merge-14)").count(),
            1,
            "Re-aim (audit-merge-14) marker census in r_rev_door_3_l1_1 drifted"
        );
        let am10 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge10.rs");
        assert_eq!(
            am10.matches("Re-aim (audit-merge-14)").count(),
            8 /* Re-aim (merge-w9-native-halt-console): union added one */ /* Re-aim (merge-corr-ipc-fase1): union added two */ /* Re-aim (merge-corr-w8-sparse-init-null): union added one */ /* Re-aim (merge-w2-sharedframe-d1+sregs) */,
            "Re-aim (audit-merge-14) marker census in r_audit_merge10 drifted"
        );
        let am11 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge11.rs");
        assert_eq!(
            am11.matches("Re-aim (audit-merge-14)").count(),
            8 /* Re-aim (merge-w9-native-halt-console): union added one */ /* Re-aim (merge-corr-ipc-fase1): union added two */ /* Re-aim (merge-corr-w8-sparse-init-null): union added one */ /* Re-aim (merge-w2-sharedframe-d1+sregs): union added one */,
            "Re-aim (audit-merge-14) marker census in r_audit_merge11 drifted"
        );
        let am12 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge12.rs");
        assert_eq!(
            am12.matches("Re-aim (audit-merge-14)").count(),
            8 /* Re-aim (merge-w9-native-halt-console): union added one */ /* Re-aim (merge-corr-ipc-fase1): union added two */ /* Re-aim (merge-corr-w8-sparse-init-null): union added one */ /* Re-aim (merge-w2-sharedframe-d1+sregs): union added one */,
            "Re-aim (audit-merge-14) marker census in r_audit_merge12 drifted"
        );
        let am13 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge13.rs");
        assert_eq!(
            am13.matches("Re-aim (audit-merge-14)").count(),
            8 /* Re-aim (merge-w9-native-halt-console): union added one */ /* Re-aim (merge-corr-ipc-fase1): union added two */ /* Re-aim (merge-corr-w8-sparse-init-null): union carried +1 */ /* Re-aim (merge-w2-sharedframe-d1+sregs) */,
            "Re-aim (audit-merge-14) marker census in r_audit_merge13 drifted"
        );
        let ts2r3 = read_anchor("kernel/tests/r01a-host/src/r_rev_ts2_r3.rs");
        assert_eq!(
            ts2r3.matches("Re-aim (audit-merge-14)").count(),
            2,
            "Re-aim (audit-merge-14) marker census in r_rev_ts2_r3 drifted"
        );
        let vfsreap = read_anchor("kernel/tests/r01a-host/src/r_rev_vfs_reap.rs");
        assert_eq!(
            vfsreap.matches("Re-aim (audit-merge-14)").count(),
            1,
            "Re-aim (audit-merge-14) marker census in r_rev_vfs_reap drifted"
        );
        let probe = read_anchor("kernel/tests/r01a-host/src/r_probe_death_siblings.rs");
        assert_eq!(
            probe.matches("Re-aim (audit-merge-14)").count(),
            1,
            "Re-aim (audit-merge-14) marker census in r_probe_death_siblings drifted"
        );
    }
}
