//! r_audit_merge8 — lane audit-merge-8 (audit/merge-8): the
//! first-parent merge-fidelity audit over `a69a7acd..a8693ca7`
//! (ten merges: 8791f43a, 08dadbeb, 37c22fef, daf6a2cf, 44d76cdb,
//! cf0e4b0e, 8774500a, 9978e328, 09985a02, a8693ca7 — plus two paired
//! single-parent repair commits: ffd964bd, cd0b47b2). Zero
//! chain-internal merges in the window.
//!
//!   * Result: all ten clean on bytes — zero file drops, zero
//!     unintended line losses; the window's only superseded
//!     line-texts are the two contested censuses re-derived at merged
//!     truth (r_audit_merge4 `users` 70+70→71 at 44d76cdb,
//!     r_wave_a_c6 init/src `total` 6070+19→6089 at 9978e328) and the
//!     two paired recency-pin relaxes (ffd964bd door-8-r1-rev-1
//!     last-row, cd0b47b2 tcg-gate END-decl — both to the
//!     `|| successor_admits(…)` superset, both marked).
//!   * Verdict 0c/0M/0m/0n — no findings: contested surface was
//!     bookkeeping-only (TRACK-U, lib.rs, one census file per
//!     contested merge); least-privilege's production narrowings had
//!     zero base-side competition; daf6a2cf and a8693ca7 are pure
//!     lands (tree-identical to lane tip).
//!   * `| audit-merge-8 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-8.cmd.txt` holds the
//!     verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-8.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC: &str = "kernel/tests/r01a-host/src";
    const REPORT: &str = "docs/audits/AUDIT-MERGE-8.md";

    /// The audit's own result table — every first-parent merge id, the
    /// paired repair commits, and the verdict bound as report literals.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(REPORT);
        for needle in [
            // merges (first-parent order)
            "8791f43a",
            "08dadbeb",
            "37c22fef",
            "daf6a2cf",
            "44d76cdb",
            "cf0e4b0e",
            "8774500a",
            "9978e328",
            "09985a02",
            "a8693ca7",
            // paired repair commits
            "ffd964bd",
            "cd0b47b2",
            "0c/0M/0m/0n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-8.md missing {needle}");
        }
        // Ten merge rows in the verdict table (sha cells).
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
        assert_eq!(rows, 10, "first-parent verdict-table row count drifted");
    }

    /// Every lane merged in the window landed its pin file, `pub mod`
    /// decl, MODS admit, and ROWS admit — the bookkeeping-surface
    /// conflicts dropped nothing.
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin) in [
            ("pm-failure-domain", "r_pm_failure_domain"),
            ("door-8-r1-rev-1", "r_rev_door_8_r1"),
            ("pm-failure-domain-rev-1", "r_rev_pm_failure_domain"),
            ("pm-failure-domain-r1", "r_pm_failure_domain_r1"),
            ("tcg-gate", "r_tcg_gate"),
            ("pm-failure-domain-r1-rev-1", "r_rev_pm_failure_domain_r1"),
            ("least-privilege", "r_least_privilege"),
            ("pm-failure-domain-r2", "r_pm_failure_domain_r2"),
            ("least-privilege-rev-1", "r_rev_least_privilege"),
            ("least-privilege-r1", "r_least_privilege_r1"),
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
            "docs/tracku/PM-FAILURE-DOMAIN.md",
            "docs/audits/REV-DOOR-8-R1.md",
            "docs/audits/REV-PM-FAILURE-DOMAIN.md",
            "docs/audits/REV-PM-FAILURE-DOMAIN-R1.md",
            "docs/tracku/TCG-GATE.md",
            "docs/audits/LEAST-PRIVILEGE.md",
            "docs/audits/REV-LEAST-PRIVILEGE.md",
            "kernel/logs/solo-integration/pm-failure-domain.cmd.txt",
            "kernel/logs/solo-integration/rev-door-8-r1-1.cmd.txt",
            "kernel/logs/solo-integration/rev-pm-failure-domain-1.cmd.txt",
            "kernel/logs/solo-integration/pm-failure-domain-r1.cmd.txt",
            "kernel/logs/solo-integration/tcg-gate.cmd.txt",
            "kernel/logs/solo-integration/rev-pm-failure-domain-r1-1.cmd.txt",
            "kernel/logs/solo-integration/least-privilege.cmd.txt",
            "kernel/logs/solo-integration/pm-failure-domain-r2.cmd.txt",
            "kernel/logs/solo-integration/rev-least-privilege-1.cmd.txt",
            "kernel/logs/solo-integration/least-privilege-r1.cmd.txt",
            "tools/check-boot-smoke.sh",
        ] {
            let _ = read_anchor(f);
        }
        for sc in [
            "kernel/logs/solo-integration/pm-failure-domain.cmd.txt",
            "kernel/logs/solo-integration/tcg-gate.cmd.txt",
            "kernel/logs/solo-integration/least-privilege-r1.cmd.txt",
        ] {
            let s = read_anchor(sc);
            for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
                assert!(s.contains(needle), "{sc} missing {needle}");
            }
        }
    }

    /// The window's contested-file unions and re-derivations, pinned at
    /// merged truth: both contested censuses single-assert with both
    /// provenance comments, both recency-pin relaxes in superset form,
    /// the census cells verified live, and zero committed conflict
    /// markers.
    #[test]
    fn merge_unions_verified() {
        // 44d76cdb: the users census contested 70+70 — result keeps both
        // provenance comments and a single assert at merged truth 71.
        let am4 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge4.rs");
        assert_eq!(
            am4.matches("assert_eq!(users,").count(),
            1,
            "users census double-assert regression"
        );
        assert!(am4.contains("Re-aim (audit-merge-7): +1"));
        assert!(am4.contains("Re-aim (tcg-gate): +1 r_tcg_gate reads current_value"));
        // The merged assert binds the live recount — 71 at the window
        // tip (this lane is user +1 → 72; successors re-aim in place).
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

        // 9978e328: init/src total contested 6070+19 — single assert at
        // merged truth 6089 with both provenance comments.
        let c6 = read_anchor("kernel/tests/r01a-host/src/r_wave_a_c6.rs");
        assert_eq!(
            c6.matches("assert_eq!(total,").count(),
            1,
            "init/src total double-assert regression"
        );
        /* Re-aim (merge pm-failure-domain-r3): r3's +40 re-derived the cell to 6129 */
        /* Re-aim (cnode-gates-d1): runtime.rs +1 (tcb_cptr param) -> 6130 */
        // Re-aim (r3-nits): +2 -> 6132.
        // Re-aim (pm-register): loader.rs +9 (untyped mint R|W|G) -> 6347.
        assert!(c6.contains("assert_eq!(total, 7_060, /* Re-aim (sweep-w16-census): init/src total -> 7_060 at sweep tip */" /* Re-aim (merge-w13-guest-oom union): init/src census 6,850 -> 6,971 at fused tip */ /* Re-aim (sweep-w13): init/src census 6,835 -> 6,841 — w10-guest-tick loader +6 */ /* Re-aim (merge-sweep-w12): init/src recount (+8 loader) at fused tip */ /* Re-aim (merge-corr-w11-virtio-blk): init/src recount (+3 loader) */) /* Re-aim (w9-native-halt-console): init/src recount -> 6_821 */ /* Re-aim (merge-w4-bzimage-consumer): init/src recount -> 6_815 */, "init/src total != 6811"); // Re-aim (corr-w2-choreo-pool-headroom): +98 — scoped RPC door // Re-aim (w2-choreo-pool-headroom): +108
        assert!(c6.contains("Re-aim (least-privilege): +19"));
        assert!(c6.contains("Re-aim (pm-failure-domain-r2): +132"));
        // Live recount over the pinned file set.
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
        // Re-aim (merge pm-failure-domain-r3): pm_delegation 738->778 -> 6129.
        // Re-aim (cnode-gates-d1): +1 — runtime.rs tcb_cptr param -> 6130.
        // Re-aim (pm-register): loader.rs +9 (untyped mint R|W|G) -> 6347.
        assert_eq!(
            total,
            7_060, /* Re-aim (sweep-w16-census): init/src total -> 7_060 at sweep tip */ /* Re-aim (merge-w13-guest-oom union 2): 6_971 -> 7_060 /* Re-aim (sweep-w16-census): init/src total -> 7_060 at sweep tip */ -- loader union recount +13 */ /* Re-aim (merge-w13-guest-oom union): 6_850 -> 6_971 */
            /* Re-aim (w13-guest-oom): init/src recount 6,841 -> 6,850 -- lane legs loader.rs */ /* Re-aim (sweep-w13): init/src census 6,835 -> 6,841 — w10-guest-tick loader +6 */ /* Re-aim (merge-sweep-w12): init/src recount (+8 loader) at fused tip */ /* Re-aim (merge-corr-w11-virtio-blk): init/src recount (+3 loader) */ /* Re-aim (merge-corr-w11-hpet-ioapic): init/src recount (+3 loader) */ /* Re-aim (w9-native-halt-console): +6 init/src LoC — loader stage_span bump */ /* Re-aim (merge-w4-bzimage-consumer): init/src recount */
            "init/src live LoC != merged census"
        ); // Re-aim (corr-w2-choreo-pool-headroom): +98 — scoped RPC door // Re-aim (w2-choreo-pool-headroom): +108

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
            ), // Re-aim (corr-probe-death-siblings): -32 — sweep/probe/reclaim/stale-binding retired // Re-aim (pm-internals-r1-corr): +19 — F-PMINT-2 gate + F-PMINT-8 checked rollback + notify // Re-aim (door-3): +15 — F-DOOR2-3 sentinel-name mint refusal // Re-aim (door-3-l2): -13 — arm_budget stages via the shared budget_*_words enumerators
            (
                "init/src/loader.rs",
                4_949  /* Re-aim (sweep-w16-census): loader recount -> 4_949 at sweep tip */ /* Re-aim (merge-w13-guest-oom union 2): 4_861 -> 4_874 -- fused-tip loader recount */ /* Re-aim (merge-w13-guest-oom union): 4_760 -> 4_861 */, /* Re-aim (w13-guest-oom): +9 loader live recount at lane tip */ /* Re-aim (w13-guest-oom): 4,751 -> 4,760 */ /* Re-aim (sweep-w13): loader.rs 4,745 -> 4,751 — w10-guest-tick pic domain specs +6 */ /* Re-aim (merge-sweep-w12): +8 loader — w12 virtio-net staged-slot provenance at fused tip */ /* Re-aim (merge-corr-w11-virtio-blk): +3 loader — vblk staged-slot provenance */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 loader — staged slots */ /* Re-aim (w9-native-halt-console): 4,725 -> 4,731 (+6 — stage_span limit 3954 + provenance comments) */
            ), /* Re-aim (merge-w4-bzimage-consumer): loader.rs 4,721 -> 4,725 at merged tip */ // Re-aim (w4-bzimage-consumer): +3 net — payload staging trim // Re-aim (w2-choreo-pool-headroom): +91 — untyped_source + decls + custody RPC door, // Re-aim (pm-register): +9 — bootstrap untyped mint re-derived to R|W|G
        ] {
            assert_eq!(crate::expected_count(path), want, "{path} cell drifted");
            assert_eq!(
                read_anchor(path).lines().count(),
                want,
                "{path} live LoC != expected_count cell"
            );
        }

        // ffd964bd + cd0b47b2: both recency relaxes in the marked
        // successor_admits superset form.
        let rev_door = read_anchor("kernel/tests/r01a-host/src/r_rev_door_8_r1.rs");
        assert!(rev_door.contains("Re-aim (merge rev/pm-failure-domain-1)"));
        assert!(rev_door.contains("|| successor_admits(last)"));
        let tcg = read_anchor("kernel/tests/r01a-host/src/r_tcg_gate.rs");
        assert!(tcg.contains("Re-aim (merge rev/pm-failure-domain-r1-1)"));
        assert!(tcg.contains("|| crate::successor_admits(last_mod.trim())"));

        // least-privilege's production narrowings landed (13 mints).
        let loader = read_anchor("init/src/loader.rs");
        assert!(
            !loader.contains("CapRights::ALL"),
            "loader.rs still mints CapRights::ALL"
        );
        let pm_loader = read_anchor("pm/src/pm_loader.rs");
        assert!(
            !pm_loader.contains("CapRights::ALL"),
            "pm_loader.rs still mints CapRights::ALL"
        );

        // Zero committed conflict markers in the audited texts.
        for f in [
            TRACKER,
            LIB,
            "kernel/tests/r01a-host/src/r_audit_merge4.rs",
            "kernel/tests/r01a-host/src/r_wave_a_c6.rs",
            "kernel/tests/r01a-host/src/r_tcg_gate.rs",
            "kernel/tests/r01a-host/src/r_rev_door_8_r1.rs",
            REPORT,
        ] {
            let t = read_anchor(f);
            for marker in ["<<<<<<< ", ">>>>>>> ", "||||||| "] {
                assert!(
                    !t.lines().any(|l| l.starts_with(marker)),
                    "conflict marker residual in {f}"
                ); /* Re-aim (merge-w13-guest-oom union): line-anchored per audit-merge-11-w1 -- upstream's :953 audit row cites `||||||| 00a3772a8` in backtick prose */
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
            last_mod.trim() == "pub mod r_audit_merge8;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge8 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge8\"", "\"| audit-merge-8 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-8 |") || crate::successor_admits(last),
            "audit-merge-8 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// `Re-aim (audit-merge-8)` marker census — every hand edit this lane
    /// made outside its own pin file is marked: 2 in lib.rs (MODS insert,
    /// ROWS insert) + 1 on the END-decl block comment.
    #[test]
    fn reaim_census() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (audit-merge-8)").count(),
            3,
            "Re-aim (audit-merge-8) marker census drifted"
        );
    }
}
