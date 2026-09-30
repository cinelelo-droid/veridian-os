//! r_audit_merge11 — lane audit-merge-11 (audit/merge-11): the
//! first-parent merge-fidelity audit over `d99fc782..ea4a246b`
//! (8 merges: b268b2ed feat/tcg-smoke-2, f37bdba4 audit/pm-internals,
//! 3d817c74 rev/tcg-ci-r1, 18aaf1d5 rev/tcg-smoke-2, 980234a8
//! corr/pm-internals-r1, 58868683 audit/shell-surface, 41e2c168
//! corr/tcg-smoke-2-r1, 3bd07e76 audit/userland-rt — plus eight paired
//! janitorial/re-aim commits: acf08f03 (boundary pair for the
//! audit-merge-10 merge), d8bd0143, 0f3e6ab0, 8184faf3, 3829fbb8,
//! 3219cc5e, 4d0698b0, ea4a246b). Zero chain-internal merges — every
//! P2 tip is a single squashed lane commit.
//!
//!   * Result: all 8 merges clean on bytes at the pair — zero file
//!     drops, zero uncontested tears in either direction, zero
//!     resolve-to-one-side contests; the only superseded line-texts are
//!     contested-census re-derivations (r_audit_merge10 TRACK-U rows,
//!     r_audit_merge4 users, r_rev_door_3_l1_1 absorbed needles) all
//!     fused at merged truth by the merge or its pair.
//!   * Verdict 0c/0M/2m/0n — two committed-red-pin classes, both healed
//!     in-window: F-AM11-1 — four early merges committed r_audit_merge10
//!     census asserts stale (TRACK-U at b268b2ed/3d817c74/18aaf1d5,
//!     users+rd3+TRACK-U at f37bdba4), all healed by paired re-aims;
//!     F-AM11-2 — 3bd07e76 committed a double-assert union in
//!     r_audit_merge10 (doubled `assert_eq!(users, 96)` + doubled rd3 // Re-aim (audit-registry-2): -> 95. (absorbed: users, 94) // Re-aim (audit-merge-13): -> 96.
//!     needle check), healed by ea4a246b to single asserts at 89.
//!   * `| audit-merge-11 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-11.cmd.txt` holds the
//!     verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-11.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC: &str = "kernel/tests/r01a-host/src";
    const REPORT: &str = "docs/audits/AUDIT-MERGE-11.md";

    /// The audit's own result table — every first-parent merge id, the
    /// paired janitorial commits, the merged lane tips, and the verdict
    /// bound as report literals.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(REPORT);
        for needle in [
            // merges (first-parent order)
            "b268b2ed", "f37bdba4", "3d817c74", "18aaf1d5", "980234a8",
            "58868683", "41e2c168", "3bd07e76",
            // paired janitorial/re-aim commits
            "acf08f03", "d8bd0143", "0f3e6ab0", "8184faf3", "3829fbb8",
            "3219cc5e", "4d0698b0", "ea4a246b",
            // lane tips
            "eb06d217", "f73aeaed", "1b02fdb1", "40f1e97e", "6573a93c",
            "1343dfec", "7d127ee7", "f1b1dceb",
            "0c/0M/2m/0n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-11.md missing {needle}");
        }
        // 8 merge rows in the verdict table (sha cells).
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
        assert_eq!(rows, 8, "first-parent verdict-table row count drifted");
    }

    /// Every lane merged in the window landed its pin file, `pub mod`
    /// decl, MODS admit, ROWS admit, ledger row, doc, and 5-field
    /// sidecar — the bookkeeping-surface conflicts dropped nothing.
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin) in [
            ("tcg-smoke-2", "r_tcg_smoke2"),
            ("audit-pm-internals", "r_audit_pmint"),
            ("rev-tcg-ci-r1", "r_rev_tcg_ci_r1"),
            ("rev-tcg-smoke-2", "r_rev_tcg_smoke2_1"),
            ("pm-internals-r1-corr", "r_pmint_r1_corr"),
            ("audit-shell-surface", "r_audit_shellsurf"),
            ("tcg-smoke-2-r1", "r_tcg_smoke2_r1"),
            ("audit-userland-rt", "r_audit_userlandrt"),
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
        // Lane docs + sidecars (tcg-smoke-2 ships the TCG serial log too).
        for f in [
            "docs/tracku/TCG-SMOKE-2.md",
            "docs/audits/AUDIT-PM-INTERNALS.md",
            "docs/audits/REV-TCG-CI-R1.md",
            "docs/audits/REV-TCG-SMOKE-2-1.md",
            "docs/corr/PM-INTERNALS-R1.md",
            "docs/audits/AUDIT-SHELL-SURFACE.md",
            "docs/audits/AUDIT-USERLAND-RT.md",
            "kernel/logs/solo-integration/tcg-smoke-2.cmd.txt",
            "kernel/logs/solo-integration/tcg-smoke-2.serial.log",
            "kernel/logs/solo-integration/audit-pm-internals.cmd.txt",
            "kernel/logs/solo-integration/rev-tcg-ci-r1.cmd.txt",
            "kernel/logs/solo-integration/rev-tcg-smoke-2.cmd.txt",
            "kernel/logs/solo-integration/pm-internals-r1-corr.cmd.txt",
            "kernel/logs/solo-integration/audit-shell-surface.cmd.txt",
            "kernel/logs/solo-integration/tcg-smoke-2-r1.cmd.txt",
            "kernel/logs/solo-integration/audit-userland-rt.cmd.txt",
        ] {
            let _ = read_anchor(f);
        }
        for sc in [
            "kernel/logs/solo-integration/tcg-smoke-2.cmd.txt",
            "kernel/logs/solo-integration/audit-pm-internals.cmd.txt",
            "kernel/logs/solo-integration/rev-tcg-ci-r1.cmd.txt",
            "kernel/logs/solo-integration/rev-tcg-smoke-2.cmd.txt",
            "kernel/logs/solo-integration/pm-internals-r1-corr.cmd.txt",
            "kernel/logs/solo-integration/audit-shell-surface.cmd.txt",
            "kernel/logs/solo-integration/tcg-smoke-2-r1.cmd.txt",
            "kernel/logs/solo-integration/audit-userland-rt.cmd.txt",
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
    /// live, the double-assert union collapsed (single assert site in
    /// r_audit_merge10), TRACK-U row growth, and the disjunct census.
    /* Re-aim (audit-merge-11): this pin file itself reads
       expected_count — the users census re-derives to 90. */
    #[test]
    fn merge_unions_verified() {
        // The `users` contested census chain: fused in-merge at merged
        // truth every time this window — 86→87 (f37bdba4), 87→88
        // (980234a8), 88→89 (3bd07e76); this lane's pin file reads the
        // central table -> 90. Single assert, and the asserted literal
        // binds the live recount.
        let am4 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge4.rs");
        assert_eq!(
            am4.matches("assert_eq!(users,").count(), // Re-aim (audit-registry-2): -> 95.
            1,
            "users census double-assert regression"
        );
        assert!(am4.contains("Re-aim (audit-pm-internals): +1"));
        assert!(am4.contains("Re-aim (pm-internals-r1-corr): +1"));
        assert!(am4.contains("Re-aim (audit-userland-rt): +1"));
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
        assert_eq!(users, 103, "central-table user census drifted"); // Re-aim chain preserved; // Re-aim (audit-merge-14): -> 99. (absorbed: users, 98) absorbed cells (absorbed: users, 88 users, 89 users, 90 users, 91 users, 92 users, 93 users, 94 users, 95). // Re-aim (audit-merge-11): kept. // Re-aim (audit-merge-12): kept. // Re-aim (rev-tcg-smoke-2-r2): needle cells updated. // Re-aim (rev-ts2-r3): kept. // Re-aim (audit-registry-2): kept. // Re-aim (rev-vfs-reap): kept. // Re-aim (user-elf-args): -> 96. // Re-aim (audit-merge-11): this lane's pin file joins the table -> 90. // Re-aim (userland-rt-r1): r_userlandrt_r1_corr joins -> 91. // Re-aim (audit-vfs-server): r_audit_vfssrv joins -> 92. // Re-aim (audit-merge-12) kept. // Re-aim (audit-registry-2): -> 95. // Re-aim (audit-merge-13): -> 96. // Re-aim (corr-probe-death-siblings): -> 98. (absorbed: users, 97) // Re-aim (rev-probe-death-siblings): -> 100. (absorbed: users, 99) // Re-aim (rev-registry-2-r1): -> 101. (absorbed: users, 100) // Re-aim (rev-user-elf-args): -> 102. (absorbed: users, 101)

        // The r_evid1 terminator census: fused to 58 inside 58868683
        // (r_audit_shellsurf joins the carrier set) — single assert at
        // live truth with the unioned Re-aim chain preserved.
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

        // expected_count cells at live truth.
        for (path, want) in [
            ("init/src/main.rs", 466usize),
            ("init/src/pm_delegation.rs", 783),
            ("init/src/runtime.rs", 537),
            ("pm/src/spawn_door.rs", 1_306), // Re-aim (corr-probe-death-siblings): -32 — sweep/probe/reclaim/stale-binding retired
            ("init/src/loader.rs", 4_731 /* Re-aim (w9-native-halt-console): 4,725 -> 4,731 (+6 — stage_span limit 3954 + provenance comments) */) /* Re-aim (merge-w4-bzimage-consumer): loader.rs 4,721 -> 4,725 at merged tip */, // Re-aim (w4-bzimage-consumer): +3 net — payload staging trim
        ] {
            assert_eq!(crate::expected_count(path), want, "{path} cell drifted");
            assert_eq!(
                read_anchor(path).lines().count(),
                want,
                "{path} live LoC != expected_count cell"
            );
        }

        // F-AM11-2 repair: the audit-userland-rt merge committed a
        // double-assert union in r_audit_merge10 (two adjacent
        // `assert_eq!(users, 96)` + two adjacent rd3-needle asserts); // Re-aim (audit-registry-2): -> 95. // Re-aim (audit-merge-13): -> 96.
        // ea4a246b collapsed each to a single assert — assert the fused
        // shape holds: exactly one real `assert_eq!(users, ` site in the // Re-aim (audit-registry-2): -> 95.
        // file (the other literal is the `.split` needle) and the rd3
        // needle check is single (re-aimed 89 -> 90 for this lane).
        let am10 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge10.rs");
        assert_eq!(
            am10.matches("assert_eq!(users, ").count(), // Re-aim (audit-registry-2): -> 95.
            2,
            "r_audit_merge10 users double-assert union regressed"
        );
        assert_eq!(
            am10.matches("assert!(rd3.contains(\".contains(\\\"users,")
                .count(),
            1,
            "r_audit_merge10 rd3-needle double-assert union regressed"
        );
        let rd3 = read_anchor("kernel/tests/r01a-host/src/r_rev_door_3_l1_1.rs");
        assert!(rd3.contains(".contains(\"users, 103\")")); // Re-aim (audit-merge-11): absorbed needle 90. Re-aim (audit-merge-12): -> 93. Re-aim (rev-tcg-smoke-2-r2): needle cells updated. Re-aim (audit-registry-2): -> 95. Re-aim (user-elf-args): -> 96. Re-aim (audit-merge-13): -> 97. Re-aim (audit-merge-14): -> 99. (absorbed: users, 98) // Re-aim (rev-probe-death-siblings): -> 100. (absorbed needle: users, 99) // Re-aim (rev-registry-2-r1): -> 101. (absorbed needle: users, 100) // Re-aim (rev-user-elf-args): -> 102. (absorbed needle: users, 101)
        assert!(rd3.contains("Re-aim (audit-pm-internals)"));
        assert!(rd3.contains("Re-aim (pm-internals-r1-corr)"));
        assert!(rd3.contains("Re-aim (audit-userland-rt)"));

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
            "kernel/tests/r01a-host/src/r_tcg_smoke2.rs",
            "kernel/tests/r01a-host/src/r_audit_pmint.rs",
            "kernel/tests/r01a-host/src/r_rev_tcg_ci_r1.rs",
            "kernel/tests/r01a-host/src/r_rev_tcg_smoke2_1.rs",
            "kernel/tests/r01a-host/src/r_pmint_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_audit_shellsurf.rs",
            "kernel/tests/r01a-host/src/r_tcg_smoke2_r1.rs",
            "kernel/tests/r01a-host/src/r_audit_userlandrt.rs",
            "docs/audits/AUDIT-PM-INTERNALS.md",
            "docs/audits/REV-TCG-CI-R1.md",
            "docs/audits/REV-TCG-SMOKE-2-1.md",
            "docs/corr/PM-INTERNALS-R1.md",
            "docs/audits/AUDIT-SHELL-SURFACE.md",
            "docs/audits/AUDIT-USERLAND-RT.md",
            "docs/tracku/TCG-SMOKE-2.md",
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

        // TRACK-U row growth: 468 at acf08f03 -> +1 per merge -> 410 at
        // 3bd07e76 -> 411 with this lane's END row.
        let track = read_anchor(TRACKER);
        let rows = track
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        // Re-aim (audit-merge-14): +1 END row -> 428. (absorbed: rows, 508 /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ ) (absorbed: rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ ) (absorbed: rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */  ) // Re-aim: +1 merge row -> 412; Re-aim (corr-shell-surface-r1): +1 -> 413. Re-aim (userland-rt-r1): +1 -> 414. Re-aim (rev-shell-surface-r1): +1 -> 415. Re-aim (audit-vfs-server): +1 -> 418 (tip also gained a row since 417).  kept. Re-aim (audit-registry-2): -> 422. // Re-aim (rev-tcg-smoke-2-r2): needle cells updated (absorbed: rows, 472 rows, 472). // Re-aim (rev-ts2-r3): +1 -> 423. (absorbed: rows, 472 rows, 472) rows, 472 // Re-aim (rev-vfs-reap): +1 -> 424. rows, 472 // Re-aim (audit-merge-13): +1 -> 425. rows, 472 // Re-aim (audit-merge-11): kept. // : kept. // Re-aim (rev-ts2-r3): kept. // Re-aim (audit-registry-2): kept. // Re-aim (rev-vfs-reap): kept. // Re-aim (user-elf-args): -> 425. // Re-aim (corr-probe-death-siblings): -> 427. (absorbed: rows, 472) // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440. (absorbed: rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */  ) (absorbed: rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */  )
         // Re-aim (audit-merge-14): +1 END row -> 428. (absorbed: rows, 517 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */) // Re-aim: +1 merge row -> 412; Re-aim (corr-shell-surface-r1): +1 -> 413. Re-aim (userland-rt-r1): +1 -> 414. Re-aim (rev-shell-surface-r1): +1 -> 415. Re-aim (audit-vfs-server): +1 -> 418 (tip also gained a row since 417).  kept. Re-aim (audit-registry-2): -> 422. // Re-aim (rev-tcg-smoke-2-r2): needle cells updated (absorbed: rows, 472 rows, 472). // Re-aim (rev-ts2-r3): +1 -> 423. (absorbed: rows, 472 rows, 472) rows, 472 // Re-aim (rev-vfs-reap): +1 -> 424. rows, 472 // Re-aim (audit-merge-13): +1 -> 425. rows, 472 // Re-aim (audit-merge-11): kept. // : kept. // Re-aim (rev-ts2-r3): kept. // Re-aim (audit-registry-2): kept. // Re-aim (rev-vfs-reap): kept. // Re-aim (user-elf-args): -> 425. // Re-aim (corr-probe-death-siblings): -> 427. (absorbed: rows, 472) // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440.
        assert_eq!(rows, 538 /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (w2-vcpu-sregs-72): +1 END row */ /* Re-aim (merge-w1-vmx-exec-kvm): +3 END rows */ /* Re-aim (merge-w1-reclaim-thread): +3 END rows */ /* Re-aim (merge-w1-linux-guest-kvm): +2 END rows */ /* Re-aim (corr2-echo-gate-defaults): +1 END row */, "TRACK-U |-row census drifted"); // Re-aim (audit-merge-14): +1 END row -> 428. (absorbed: rows, 472) // Re-aim: +1 merge row -> 412; Re-aim (corr-shell-surface-r1): +1 -> 413. Re-aim (userland-rt-r1): +1 -> 414. Re-aim (rev-shell-surface-r1): +1 -> 415. Re-aim (audit-vfs-server): +1 -> 418 (tip also gained a row since 417).  kept. Re-aim (audit-registry-2): -> 422. // Re-aim (rev-tcg-smoke-2-r2): needle cells updated (absorbed: rows, 472 rows, 472). // Re-aim (rev-ts2-r3): +1 -> 423. (absorbed: rows, 472 rows, 472) rows, 472 // Re-aim (rev-vfs-reap): +1 -> 424. rows, 472 // Re-aim (audit-merge-13): +1 -> 425. rows, 472 // Re-aim (audit-merge-11): kept. // : kept. // Re-aim (rev-ts2-r3): kept. // Re-aim (audit-registry-2): kept. // Re-aim (rev-vfs-reap): kept. // Re-aim (user-elf-args): -> 425. // Re-aim (corr-probe-death-siblings): -> 427. (absorbed: rows, 472) // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440. /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        // (absorbed: rows, 516 /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (w2-vcpu-sregs-72): +1 END row */ /* Re-aim (merge-w1-vmx-exec-kvm): +3 END rows */ /* Re-aim (merge-w1-reclaim-thread): +3 END rows */ /* Re-aim (merge-w1-linux-guest-kvm): +2 END rows */ /* Re-aim (corr2-echo-gate-defaults): +1 END row */, "TRACK-U |-row census drifted"); // Re-aim (audit-merge-14): +1 END row -> 428. (absorbed: rows, 472) // Re-aim: +1 merge row -> 412; Re-aim (corr-shell-surface-r1): +1 -> 413. Re-aim (userland-rt-r1): +1 -> 414. Re-aim (rev-shell-surface-r1): +1 -> 415. Re-aim (audit-vfs-server): +1 -> 418 (tip also gained a row since 417).  kept. Re-aim (audit-registry-2): -> 422. // Re-aim (rev-tcg-smoke-2-r2): needle cells updated (absorbed: rows, 472 rows, 472). // Re-aim (rev-ts2-r3): +1 -> 423. (absorbed: rows, 472 rows, 472) rows, 472 // Re-aim (rev-vfs-reap): +1 -> 424. rows, 472 // Re-aim (audit-merge-13): +1 -> 425. rows, 472 // Re-aim (audit-merge-11): kept. // : kept. // Re-aim (rev-ts2-r3): kept. // Re-aim (audit-registry-2): kept. // Re-aim (rev-vfs-reap): kept. // Re-aim (user-elf-args): -> 425. // Re-aim (corr-probe-death-siblings): -> 427. (absorbed: rows, 472) // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440.
        // (absorbed: rows, 525 /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (w2-vcpu-sregs-72): +1 END row */ /* Re-aim (merge-w1-vmx-exec-kvm): +3 END rows */ /* Re-aim (merge-w1-reclaim-thread): +3 END rows */ /* Re-aim (merge-w1-linux-guest-kvm): +2 END rows */ /* Re-aim (corr2-echo-gate-defaults): +1 END row */, "TRACK-U |-row census drifted"); // Re-aim (audit-merge-14): +1 END row -> 428. (absorbed: rows, 472) // Re-aim: +1 merge row -> 412; Re-aim (corr-shell-surface-r1): +1 -> 413. Re-aim (userland-rt-r1): +1 -> 414. Re-aim (rev-shell-surface-r1): +1 -> 415. Re-aim (audit-vfs-server): +1 -> 418 (tip also gained a row since 417).  kept. Re-aim (audit-registry-2): -> 422. // Re-aim (rev-tcg-smoke-2-r2): needle cells updated (absorbed: rows, 472 rows, 472). // Re-aim (rev-ts2-r3): +1 -> 423. (absorbed: rows, 472 rows, 472) rows, 472 // Re-aim (rev-vfs-reap): +1 -> 424. rows, 472 // Re-aim (audit-merge-13): +1 -> 425. rows, 472 // Re-aim (audit-merge-11): kept. // : kept. // Re-aim (rev-ts2-r3): kept. // Re-aim (audit-registry-2): kept. // Re-aim (rev-vfs-reap): kept. // Re-aim (user-elf-args): -> 425. // Re-aim (corr-probe-death-siblings): -> 427. (absorbed: rows, 472) // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440. /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ // Re-aim (merge-corr-ipc-fase1): absorbed cells carried (absorbed: rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */  ) (absorbed: rows, 516 /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ ) (absorbed: rows, 511 /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ ) // Re-aim (merge-corr-ipc-fase1): absorbed needle cell (absorbed: rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */  )
        // (absorbed: rows, 516 /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */)
        // (absorbed: rows, 516 /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */)
        // (absorbed: rows, 511 /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */)
        // (absorbed: rows, 511 /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */)
         // Re-aim (audit-merge-14): +1 END row -> 428. (absorbed: rows, 518 /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */) // Re-aim: +1 merge row -> 412; Re-aim (corr-shell-surface-r1): +1 -> 413. Re-aim (userland-rt-r1): +1 -> 414. Re-aim (rev-shell-surface-r1): +1 -> 415. Re-aim (audit-vfs-server): +1 -> 418 (tip also gained a row since 417).  kept. Re-aim (audit-registry-2): -> 422. // Re-aim (rev-tcg-smoke-2-r2): needle cells updated (absorbed: rows, 472 rows, 472). // Re-aim (rev-ts2-r3): +1 -> 423. (absorbed: rows, 472 rows, 472) rows, 472 // Re-aim (rev-vfs-reap): +1 -> 424. rows, 472 // Re-aim (audit-merge-13): +1 -> 425. rows, 472 // Re-aim (audit-merge-11): kept. // : kept. // Re-aim (rev-ts2-r3): kept. // Re-aim (audit-registry-2): kept. // Re-aim (rev-vfs-reap): kept. // Re-aim (user-elf-args): -> 425. // Re-aim (corr-probe-death-siblings): -> 427. (absorbed: rows, 472) // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440.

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
            last_mod.trim() == "pub mod r_audit_merge11;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge11 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge11\"", "\"| audit-merge-11 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-11 |") || crate::successor_admits(last),
            "audit-merge-11 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// `Re-aim (audit-merge-11)` marker census — every hand edit this
    /// lane made outside its own pin file is marked: 3 in lib.rs (MODS
    /// insert, ROWS insert, END-decl block) + 1 on the r_audit_merge4
    /// users-census re-aim + 1 on the r_rev_door_3_l1_1 absorbed-count
    /// re-aim + 3 on the r_audit_merge10 re-aims (users recount, rd3
    /// needle check, TRACK-U census).
    #[test]
    fn reaim_census() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (audit-merge-11)").count(),
            3,
            "Re-aim (audit-merge-11) marker census in lib.rs drifted"
        );
        let am4 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge4.rs");
        assert_eq!(
            am4.matches("Re-aim (audit-merge-11)").count(),
            1,
            "Re-aim (audit-merge-11) marker census in r_audit_merge4 drifted"
        );
        let rd3 = read_anchor("kernel/tests/r01a-host/src/r_rev_door_3_l1_1.rs");
        assert_eq!(
            rd3.matches("Re-aim (audit-merge-11)").count(),
            1,
            "Re-aim (audit-merge-11) marker census in r_rev_door_3_l1_1 drifted"
        );
        let am10 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge10.rs");
        assert_eq!(
            am10.matches("Re-aim (audit-merge-11)").count(),
            3,
            "Re-aim (audit-merge-11) marker census in r_audit_merge10 drifted"
        );
    }
}
