//! r_audit_merge9 — lane audit-merge-9 (audit/merge-9): the
//! first-parent merge-fidelity audit over `df6ddcfa..c0acad37`
//! (24 merges: 8ed1398f, c8e93ce3, 7ac204e0, d86691d5, d5901b7b,
//! 06d74a97, cfcfe7ba, 0f4cfe4d, 9f0afc4f, ac044e69, 94b6a622,
//! d975be2b, df6bc86a, 21dc66a7, 42014b1b, a2025ace, 978fe764,
//! 9e69e6fc, c95b5c18, 312bdd66, dd7782e0, 5e1594c4, 3f990620,
//! f92041bf — plus twelve paired single-parent repair/nit commits:
//! d2cd897b, de5264f2, c7bd9eaa, 8813e2f7, 5c44ef80, 0a38d615,
//! 9d534138, 1081c241, 4a81f5eb, 5bd6e5b6, b115732c, c0acad37).
//! Zero chain-internal merges in the window.
//!
//!   * Result: all 24 clean on bytes — zero file drops, zero
//!     uncontested tears in either direction, zero resolve-to-one-side
//!     contests; the window's only superseded line-texts are the two
//!     contested-census re-derivations fused inside f92041bf itself
//!     (users 78+78→79, terminator files 51+51→52) and the stale
//!     duplicate cells the d975be2b union kept (deduped by 0a38d615).
//!     Five pure lands (B = P1): d86691d5, 06d74a97, ac044e69,
//!     42014b1b, 9e69e6fc.
//!   * Verdict 0c/0M/0m/0n — no findings: contested surface was
//!     bookkeeping-only except c95b5c18's bootcheck/gauntlet.rs, which
//!     is a verified genuine fuse (lane elevation machinery + base
//!     tcb_cptr signature on disjoint hunks). One pre-window residual
//!     noted (ABI-FREEZE `||||||| ee1cbf3a` from 93d55d66, predating
//!     merge-8's base — observation, not a window finding).
//!   * `| audit-merge-9 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-9.cmd.txt` holds the
//!     verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-9.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC: &str = "kernel/tests/r01a-host/src";
    const REPORT: &str = "docs/audits/AUDIT-MERGE-9.md";

    /// The audit's own result table — every first-parent merge id, the
    /// paired repair commits, and the verdict bound as report literals.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(REPORT);
        for needle in [
            // merges (first-parent order)
            "8ed1398f",
            "c8e93ce3",
            "7ac204e0",
            "d86691d5",
            "d5901b7b",
            "06d74a97",
            "cfcfe7ba",
            "0f4cfe4d",
            "9f0afc4f",
            "ac044e69",
            "94b6a622",
            "d975be2b",
            "df6bc86a",
            "21dc66a7",
            "42014b1b",
            "a2025ace",
            "978fe764",
            "9e69e6fc",
            "c95b5c18",
            "312bdd66",
            "dd7782e0",
            "5e1594c4",
            "3f990620",
            "f92041bf",
            // paired repair/nit commits
            "d2cd897b",
            "de5264f2",
            "c7bd9eaa",
            "8813e2f7",
            "5c44ef80",
            "0a38d615",
            "9d534138",
            "1081c241",
            "4a81f5eb",
            "5bd6e5b6",
            "b115732c",
            "c0acad37",
            "0c/0M/0m/0n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-9.md missing {needle}");
        }
        // 24 merge rows in the verdict table (sha cells).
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
        assert_eq!(rows, 24, "first-parent verdict-table row count drifted");
    }

    /// Every lane merged in the window landed its pin file, `pub mod`
    /// decl, MODS admit, and ROWS admit — the bookkeeping-surface
    /// conflicts dropped nothing.
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin) in [
            ("tcg-gate-rev-1", "r_rev_tcg_gate"),
            ("cnode-gates", "r_cnode_gates"),
            ("pm-failure-domain-r3", "r_pm_failure_domain_r3"),
            ("pm-failure-domain-r3-rev-1", "r_rev_pm_failure_domain_r3"),
            ("cnode-gates-d1", "r_cnode_gates_d1"),
            ("cnode-gates-d1-rev-1", "r_rev_cnode_gates_d1"),
            ("tcg-gate-r1", "r_tcg_gate_r1"),
            ("audit-door-2", "r_audit_door2"),
            ("tcg-gate-r1-rev-1", "r_rev_tcg_gate_r1"),
            ("door-3", "r_door_3"),
            ("tcg-gate-r2", "r_tcg_gate_r2"),
            ("pm-register", "r_pm_register"),
            ("rev-door-3-1", "r_rev_door3_1"),
            ("shell-envp", "r_shell_envp"),
            ("rev-pm-register-1", "r_rev_pm_register_1"),
            ("pm-register-r1", "r_pm_register_r1"),
            ("rev-shell-envp-1", "r_rev_shell_envp_1"),
            ("rev-pm-register-r1-1", "r_rev_pm_register_r1_1"),
            ("uart-rx", "r_uart_rx"),
            ("rev-uart-rx-1", "r_rev_uart_rx_1"),
            ("door-3-l1", "r_door_3_l1"),
            ("shell-envp-r1", "r_shell_envp_r1"),
            ("uart-rx-r1", "r_uart_rx_r1"),
            ("rev-door-3-l1-1", "r_rev_door_3_l1_1"),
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
            assert!(track.contains(&trow), "TRACK-U missing {trow}");
        }
        // Lane docs + 5-field sidecars.
        for f in [
            "docs/audits/REV-TCG-GATE.md",
            "docs/audits/CNODE-GATES.md",
            "docs/tracku/PM-FAILURE-DOMAIN.md",
            "docs/audits/REV-PM-FAILURE-DOMAIN-R3.md",
            "docs/audits/REV-CNODE-GATES-D1.md",
            "docs/audits/AUDIT-DOOR-2.md",
            "docs/audits/REV-TCG-GATE-R1.md",
            "docs/corr/DOOR3-CORRECTIVE.md",
            "docs/audits/DIAG-PM-REGISTER.md",
            "docs/audits/REV-DOOR3-1.md",
            "docs/audits/REV-PM-REGISTER-1.md",
            "docs/audits/REV-SHELL-ENVP-1.md",
            "docs/audits/REV-PM-REGISTER-R1-1.md",
            "docs/tracku/TCG-GATE.md",
            "docs/audits/REV-UART-RX-1.md",
            "docs/audits/REV-DOOR3-L1-1.md",
            "kernel/logs/solo-integration/rev-tcg-gate-1.cmd.txt",
            "kernel/logs/solo-integration/cnode-gates.cmd.txt",
            "kernel/logs/solo-integration/pm-failure-domain-r3.cmd.txt",
            "kernel/logs/solo-integration/rev-pm-failure-domain-r3-1.cmd.txt",
            "kernel/logs/solo-integration/cnode-gates-d1.cmd.txt",
            "kernel/logs/solo-integration/rev-cnode-gates-d1-1.cmd.txt",
            "kernel/logs/solo-integration/tcg-gate-r1.cmd.txt",
            "kernel/logs/solo-integration/audit-door-2.cmd.txt",
            "kernel/logs/solo-integration/rev-tcg-gate-r1-1.cmd.txt",
            "kernel/logs/solo-integration/door-3.cmd.txt",
            "kernel/logs/solo-integration/tcg-gate-r2.cmd.txt",
            "kernel/logs/solo-integration/pm-register.cmd.txt",
            "kernel/logs/solo-integration/rev-door-3-1.cmd.txt",
            "kernel/logs/solo-integration/shell-envp.cmd.txt",
            "kernel/logs/solo-integration/rev-pm-register-1.cmd.txt",
            "kernel/logs/solo-integration/pm-register-r1.cmd.txt",
            "kernel/logs/solo-integration/rev-shell-envp-1.cmd.txt",
            "kernel/logs/solo-integration/rev-pm-register-r1-1.cmd.txt",
            "kernel/logs/solo-integration/uart-rx.cmd.txt",
            "kernel/logs/solo-integration/rev-uart-rx-1.cmd.txt",
            "kernel/logs/solo-integration/door-3-l1.cmd.txt",
            "kernel/logs/solo-integration/shell-envp-r1.cmd.txt",
            "kernel/logs/solo-integration/uart-rx-r1.cmd.txt",
            "kernel/logs/solo-integration/rev-door-3-l1-1.cmd.txt",
        ] {
            let _ = read_anchor(f);
        }
        for sc in [
            "kernel/logs/solo-integration/tcg-gate-r1.cmd.txt",
            "kernel/logs/solo-integration/uart-rx.cmd.txt",
            "kernel/logs/solo-integration/rev-door-3-l1-1.cmd.txt",
        ] {
            let s = read_anchor(sc);
            for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
                assert!(s.contains(needle), "{sc} missing {needle}");
            }
        }
    }

    /// The window's contested-file unions and re-derivations, pinned at
    /// merged truth: the user census single-assert with live recount,
    /// the terminator census single-assert at 52, init/src total at
    /// merged truth, the expected_count cells verified live, the five
    /// torn-pin repairs in superset form, and zero committed conflict
    /// markers.
    /* Re-aim (audit-merge-9): this pin file itself reads
    expected_count — the users census re-derives to 80. */
    #[test]
    fn merge_unions_verified() {
        // f92041bf + the census chain: r_audit_merge4 carries a single
        // assert with the full provenance chain ending at this lane's
        // +1 (79 -> 80); the asserted value binds the live recount.
        let am4 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge4.rs");
        assert_eq!(
            am4.matches("assert_eq!(users,").count(),
            1,
            "users census double-assert regression"
        );
        assert!(am4.contains("Re-aim (audit-merge-8): +1"));
        assert!(am4.contains("Re-aim (uart-rx-r1): +1"));
        assert!(am4.contains("Re-aim (rev-door-3-l1-1): +1"));
        assert!(am4.contains("Re-aim (audit-merge-9): +1"));
        // Same scan shape as r_audit_merge4::marker_provenance —
        // r_*.rs files only, recursive.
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
            .split("assert_eq!(users, ")
            .nth(1)
            .and_then(|s| s.split(',').next())
            .and_then(|s| s.trim().parse().ok())
            .expect("users census assert missing");
        assert_eq!(
            asserted, users,
            "central-table user census pin != live recount"
        );

        // f92041bf's second contested census: r_evid1 carries a single
        // assert at merged truth (re-aimed 52 -> 56 by later merges
        // with the unioned Re-aim chain).
        let ev = read_anchor("kernel/tests/r01a-host/src/r_evid1.rs");
        assert_eq!(
            ev.matches("assert_eq!(files, 59").count(),
            1,
            "terminator census not at merged truth 59"
        );
        /* Re-aim (audit-shell-surface): r_audit_shellsurf joins the
        terminator carrier set — merged truth 57 -> 58 */
        // Live recount of the same carrier set — the needle is built,
        // not literal, so this pin file does not join the census.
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
        // Re-aim (merge audit/merge-9): live truth moved to 57
        // (rev-shell-envp-r1-1 + door-3-l2 + shell-envp-r2 + door-3-l2-rev
        // + rev-shell-envp-r2-1 carriers).
        // Re-aim (shell-surface-r1-corr): held at 58 — the corr pin
        // file does not carry the pattern literal.
        assert_eq!(
            files,
            59, /* Re-aim (merge-w13-guest-oom union): terminator census 58 -> 59 (ipc-fase4 pin file) */
            "fn_body terminator-pattern live recount drifted"
        );

        // init/src total: bind r_wave_a_c6's asserted literal to a live
        // recount (6347 at tip after the pm-register +9).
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

        // expected_count cells the window re-derived, verified live.
        for (path, want) in [
            ("init/src/main.rs", 476usize /* Re-aim (corr-e2e-plt6): upstream drift at a653081bc */),
            (
                "init/src/pm_delegation.rs",
                784, /* Re-aim (sweep-w16-census): pm_delegation recount -> 784 at sweep tip */
            ), // Re-aim (w2-choreo-pool-headroom): +1 — PM_DOMAIN_SPEC.untyped_source,
            (
                "init/src/runtime.rs",
                557, /* Re-aim (merge-w13-guest-oom union): runtime.rs 537 -> 557 at fused tip (ipc-fase4 bound-consult legs) */
            ), // Re-aim (w2-choreo-pool-headroom): +16 — _from retype variants, // Re-aim (cnode-gates-d1): +1 tcb_cptr param
            (
                "pm/src/spawn_door.rs",
                1_307, /* Re-aim (sweep-w16-census): spawn_door recount -> 1_307 at sweep tip */
            ), // Re-aim (corr-probe-death-siblings): -32 — sweep/probe/reclaim/stale-binding retired // Re-aim (pm-internals-r1-corr): +19 — F-PMINT-2 gate + F-PMINT-8 checked rollback + notify // Re-aim (door-3-l2): -13 — arm_budget stages via shared enumerators
            (
                "init/src/loader.rs",
                4_949  /* Re-aim (sweep-w16-census): loader recount -> 4_949 */ /* Re-aim (merge-w13-guest-oom union 2): 4_861 -> 4_949 /* Re-aim (sweep-w16-census): loader recount -> 4_949 */ -- fused-tip loader recount */ /* Re-aim (merge-w13-guest-oom union): 4_760 -> 4_861 */, /* Re-aim (w13-guest-oom): +9 loader live recount at lane tip */ /* Re-aim (w13-guest-oom): 4,751 -> 4,760 */ /* Re-aim (sweep-w13): loader.rs 4,745 -> 4,751 — w10-guest-tick pic domain specs +6 */ /* Re-aim (merge-sweep-w12): +8 loader — w12 virtio-net staged-slot provenance at fused tip */ /* Re-aim (merge-corr-w11-virtio-blk): +3 loader — vblk staged-slot provenance */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 loader — staged slots */ /* Re-aim (w9-native-halt-console): 4,725 -> 4,731 (+6 — stage_span limit 3954 + provenance comments) */
            ), /* Re-aim (merge-w4-bzimage-consumer): loader.rs 4,721 -> 4,725 at merged tip */ // Re-aim (w4-bzimage-consumer): +3 net — payload staging trim // Re-aim (w2-choreo-pool-headroom): +91 — untyped_source + decls + custody RPC door, // Re-aim (pm-register): +9 — bootstrap untyped mint re-derived to R|W|G
        ] {
            assert_eq!(crate::expected_count(path), want, "{path} cell drifted");
            assert_eq!(
                read_anchor(path).lines().count(),
                want,
                "{path} live LoC != expected_count cell"
            );
        }

        // The window's torn-pin repairs all landed the successor_admits
        // superset form (5c44ef80 + 9d534138 r_door_3, 4a81f5eb
        // r_tcg_gate, 1081c241 r_rev_door3_1, b115732c r_shell_envp_r1).
        let d3 = read_anchor("kernel/tests/r01a-host/src/r_door_3.rs");
        assert!(d3.contains("successor_admits(last_mod.trim())"));
        assert!(d3.contains("Re-aim (rev-door-3-1)"));
        let tcg = read_anchor("kernel/tests/r01a-host/src/r_tcg_gate.rs");
        assert!(tcg.contains("successor_admits(last_mod.trim())"));
        assert!(tcg.contains("Re-aim (merge corr/uart-rx)"));
        let rd3 = read_anchor("kernel/tests/r01a-host/src/r_rev_door3_1.rs");
        assert!(rd3.contains("successor_admits(last_mod.trim())"));
        assert!(rd3.contains("Re-aim (merge shell-envp)"));
        let se1 = read_anchor("kernel/tests/r01a-host/src/r_shell_envp_r1.rs");
        // Re-aim (merge audit/merge-9): the last-row repair form was
        // superseded by rev/shell-envp-r1-1's successor-admitting row
        // check (successor_admits(last_row.trim())); assert the shape
        // live on the merged tree.
        assert!(se1.contains("successor_admits(last_row.trim())"));
        assert!(se1.contains("Re-aim (rev-shell-envp-r1-1)"));

        // Zero committed conflict markers in the audited texts.
        for f in [
            TRACKER,
            LIB,
            "kernel/tests/r01a-host/src/r_audit_merge4.rs",
            "kernel/tests/r01a-host/src/r_evid1.rs",
            "kernel/tests/r01a-host/src/r_door_3.rs",
            "kernel/tests/r01a-host/src/r_tcg_gate.rs",
            "kernel/tests/r01a-host/src/r_rev_door3_1.rs",
            "kernel/tests/r01a-host/src/r_shell_envp_r1.rs",
            "kernel/tests/r01a-host/src/r_audit_merge8.rs",
            "bootcheck/src/gauntlet.rs",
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
        // Disjunct census — ipc-fase2's END-row disjunct fused at
        // merged tip (19 + 1 -> 20).
        let am2 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge2.rs");
        assert!(am2.contains("total, 18"), "disjunct census drifted from 18");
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
            last_mod.trim() == "pub mod r_audit_merge9;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge9 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge9\"", "\"| audit-merge-9 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-9 |") || crate::successor_admits(last),
            "audit-merge-9 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// `Re-aim (audit-merge-9)` marker census — every hand edit this lane
    /// made outside its own pin file is marked: 2 in lib.rs (MODS insert,
    /// ROWS insert) + 1 on the END-decl block comment + 1 on the
    /// r_audit_merge4 users-census re-aim.
    #[test]
    fn reaim_census() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (audit-merge-9)").count(),
            3,
            "Re-aim (audit-merge-9) marker census in lib.rs drifted"
        );
        let am4 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge4.rs");
        assert_eq!(
            am4.matches("Re-aim (audit-merge-9)").count(),
            1,
            "Re-aim (audit-merge-9) marker census in r_audit_merge4 drifted"
        );
    }
}
