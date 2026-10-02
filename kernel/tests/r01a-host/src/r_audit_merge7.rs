//! r_audit_merge7 — lane audit-merge-7 (audit/merge-7): the
//! first-parent merge-fidelity audit over `790eedee..1580fe7c`
//! (sixteen merges: c804bba9, 9d4c5b67, 92b1b537, 8b5bfd66,
//! 65465c4e, 49efc133, 01ec6098, 2c49c9cb, 31382446, c62f3172,
//! 656561de, 3a7695c0, bc303061, f351455a, aae15bb9, 1580fe7c —
//! plus two paired single-parent repair commits: 98e7aa38,
//! 3c4790fa). Zero chain-internal merges in the window.
//!
//!   * Result: all sixteen clean on bytes — zero unintended file
//!     drops (the only absent paths are pm-domain's own init→pm
//!     renames), zero unmarked dropped line-texts; every superseded
//!     literal re-derived at merged truth under `Re-aim (…)` markers.
//!   * Repair merges re-checked: 92b1b537 + 98e7aa38 (init→pm re-aim
//!     wave — expected_count repoints, users census 69 single-assert),
//!     8b5bfd66 + 3c4790fa (fabric-hygiene's pre-move SPAWN_DOOR path
//!     re-pointed), bc303061 (defect pin re-derived broken→repaired in
//!     place by the merge itself), 3a7695c0 (choreo.rs two-hunk union).
//!   * Findings: F-AM7-1 (m) — 92b1b537 committed a contradictory
//!     `users` double-assert + stale init/ expected_count keys, healed
//!     by 98e7aa38. F-AM7-2 (m) — 8b5bfd66 landed r_fabric_hygiene
//!     pinning the dead init/src/spawn_door.rs path, healed by
//!     3c4790fa. Both are the resolve-then-rederive pair pattern —
//!     process findings, zero byte loss.
//!   * `| audit-merge-7 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-7.cmd.txt` holds the
//!     verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-7.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC: &str = "kernel/tests/r01a-host/src";
    const REPORT: &str = "docs/audits/AUDIT-MERGE-7.md";

    /// The audit's own result table — every first-parent merge id, the
    /// paired repair commits, and the verdict bound as report literals.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(REPORT);
        for needle in [
            // merges (first-parent order)
            "c804bba9",
            "9d4c5b67",
            "92b1b537",
            "8b5bfd66",
            "65465c4e",
            "49efc133",
            "01ec6098",
            "2c49c9cb",
            "31382446",
            "c62f3172",
            "656561de",
            "3a7695c0",
            "bc303061",
            "f351455a",
            "aae15bb9",
            "1580fe7c",
            // paired repair commits
            "98e7aa38",
            "3c4790fa",
            "0c/0M/2m/0n",
            "F-AM7-1",
            "F-AM7-2",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-7.md missing {needle}");
        }
        // Sixteen merge rows in the verdict table (sha cells).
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
        assert_eq!(rows, 16, "first-parent verdict-table row count drifted");
    }

    /// Every lane merged in the window landed its pin file, `pub mod`
    /// decl, MODS admit, and ROWS admit — the succ-table style conflicts
    /// dropped nothing.
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        for (lane, pin) in [
            ("door-contract", "r_door_contract"),
            ("registry-lease-r2-corr", "r_registry_lease_r2_corr"),
            ("pm-domain", "r_pm_domain"),
            ("fabric-hygiene", "r_fabric_hygiene"),
            ("pm-domain-rev-1", "r_rev_pm_domain"),
            ("pm-wait", "r_pm_wait"),
            ("pm-domain-r1-corr", "r_pm_domain_r1"),
            ("pm-domain-r1-rev-1", "r_rev_pm_domain_r1"),
            ("registry-tidpin", "r_registry_tidpin"),
            ("door-8", "r_door_8"),
            ("slot-498", "r_slot_498"),
            ("registry-tidpin-rev-1", "r_rev_registry_tidpin"),
            ("door-8-rev-1", "r_rev_door_8"),
            ("registry-tidpin-r2", "r_registry_tidpin_r2"),
            ("slot-498-rev-1", "r_rev_slot_498"),
            ("door-8-r1", "r_door_8_r1"),
        ] {
            let path = format!("{SRC}/{pin}.rs");
            let _ = read_anchor(&path);
            let decl = format!("pub mod {pin};");
            assert!(lib.contains(&decl), "lib.rs missing {decl}");
            let admit = format!("\"{pin}\"");
            assert!(lib.contains(&admit), "MODS missing {admit}");
            let row = format!("\"| {lane} |\"");
            assert!(lib.contains(&row), "ROWS missing {row}");
        }
    }

    /// The window's contested-file unions and re-derivations, pinned at
    /// merged truth: the init→pm move shape, the shared/lib.rs two-mod
    /// union, the choreo.rs two-hunk union, the door-8 defect pin
    /// re-derived broken→repaired, the single `users` census assert, the
    /// post-move expected_count key, and zero committed conflict markers.
    #[test]
    fn merge_unions_verified() {
        // pm-domain init→pm move (92b1b537): old paths gone, new live.
        for gone in [
            "init/src/spawn_door.rs",
            "init/src/proc_table.rs",
            "init/src/loader/spawn_pool.rs",
        ] {
            assert!(
                !crate::source_pins::anchor_path(gone).exists(),
                "{gone} still exists — the pm-domain rename was undone"
            );
        }
        for live in [
            "pm/src/spawn_door.rs",
            "pm/src/proc_table.rs",
            "pm/src/spawn_pool.rs",
        ] {
            let _ = read_anchor(live);
        }
        // expected_count repointed post-move (98e7aa38 + later re-aims).
        assert_eq!(
            crate::expected_count("pm/src/spawn_door.rs"),
            1_307, /* Re-aim (sweep-w16-census): spawn_door recount -> 1_307 */
            // Re-aim (corr-probe-death-siblings): -32 — sweep/probe/reclaim/stale-binding retired // Re-aim (door-3): +15 — F-DOOR2-3 sentinel-name mint refusal // Re-aim (door-3-l2): -13 — arm_budget stages via the shared budget_*_words enumerators // Re-aim (pm-internals-r1-corr): +19 — F-PMINT-2 provenance gate + F-PMINT-8 checked rollback + lease notify
            "pm spawn_door LoC cell drifted"
        );
        // shared/src/lib.rs union at 92b1b537: door-contract's mod (P1)
        // and pm-domain's mod (P2) both present.
        let shared = read_anchor("shared/src/lib.rs");
        assert!(shared.contains("pub mod door_contract;"));
        assert!(shared.contains("pub mod pm_pack;"));
        // choreo.rs union at 3a7695c0: door-8's census comment +
        // slot-498's named absent-doorbell print.
        let choreo = read_anchor("bootcheck/src/choreo.rs");
        assert!(choreo.contains("F-DOOR-8 (door-8) cap census — closed"));
        assert!(choreo.contains("no doorbell cap - no program pending"));
        // bc303061: defect pin re-derived to post-fix truth — the
        // repaired pin binds the fixed shape; the broken-form pin is
        // gone.
        let rev = read_anchor("kernel/tests/r01a-host/src/r_rev_door_8.rs");
        assert!(rev.contains("fn slot_498_dual_claim_repaired()"));
        assert!(
            !rev.contains("fn slot_498_dual_claim_pinned_broken"),
            "broken-form defect pin resurrected"
        );
        assert!(rev.contains("Re-aim (merge rev/door-8-1)"));
        // F-AM7-1 healing: the users census is a single assert at
        // current truth — the contradictory double-assert shape is gone.
        let am4 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge4.rs");
        assert_eq!(
            am4.matches("assert_eq!(users,").count(),
            1,
            "users census double-assert regression"
        );
        assert!(
            !am4.contains("assert_eq!(users, 68"),
            "stale users=68 assert back"
        );
        // Zero committed conflict markers in the audited texts.
        for f in [
            TRACKER,
            LIB,
            "kernel/tests/r01a-host/src/r_rev_door_8.rs",
            "kernel/tests/r01a-host/src/r_fabric_hygiene.rs",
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
        // The window's lane docs and sidecars all landed.
        for f in [
            "docs/tracku/DOOR-CONTRACT.md",
            "docs/tracku/PM-DOMAIN.md",
            "docs/tracku/FABRIC-HYGIENE.md",
            "docs/audits/REV-PM-DOMAIN.md",
            "docs/tracku/PM-WAIT.md",
            "docs/audits/REV-PM-DOMAIN-R1.md",
            "docs/tracku/REGISTRY-TIDPIN.md",
            "docs/tracku/DOOR-8.md",
            "docs/audits/REV-REGISTRY-TIDPIN.md",
            "docs/audits/REV-DOOR-8.md",
            "docs/audits/REV-SLOT-498.md",
            "docs/tracku/REGISTRY-LEASE.md",
            "kernel/logs/solo-integration/door-contract.cmd.txt",
            "kernel/logs/solo-integration/registry-lease-r2-corr.cmd.txt",
            "kernel/logs/solo-integration/pm-domain.cmd.txt",
            "kernel/logs/solo-integration/fabric-hygiene.cmd.txt",
            "kernel/logs/solo-integration/rev-pm-domain-1.cmd.txt",
            "kernel/logs/solo-integration/pm-wait.cmd.txt",
            "kernel/logs/solo-integration/pm-domain-r1.cmd.txt",
            "kernel/logs/solo-integration/pm-domain-r1-rev-1.cmd.txt",
            "kernel/logs/solo-integration/registry-tidpin.cmd.txt",
            "kernel/logs/solo-integration/door-8.cmd.txt",
            "kernel/logs/solo-integration/slot-498.cmd.txt",
            "kernel/logs/solo-integration/registry-tidpin-rev-1.cmd.txt",
            "kernel/logs/solo-integration/rev-door-8-1.cmd.txt",
            "kernel/logs/solo-integration/registry-tidpin-r2.cmd.txt",
            "kernel/logs/solo-integration/slot-498-rev-1.cmd.txt",
            "kernel/logs/solo-integration/door-8-r1.cmd.txt",
        ] {
            let _ = read_anchor(f);
        }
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
            last_mod.trim() == "pub mod r_audit_merge7;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge7 must be the lib.rs END decl"
        );
        for needle in ["\"r_audit_merge7\"", "\"| audit-merge-7 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-7 |") || crate::successor_admits(last),
            "audit-merge-7 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// `Re-aim (audit-merge-7)` marker census — every hand edit this lane
    /// made outside its own pin file is marked: 2 in lib.rs (MODS insert,
    /// ROWS insert) + 1 on the END-decl block comment.
    #[test]
    fn reaim_census() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (audit-merge-7)").count(),
            3,
            "Re-aim (audit-merge-7) marker census drifted"
        );
    }
}
