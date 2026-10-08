//! r_audit_merge6 — lane audit-merge-6 (audit-merge-6): the
//! first-parent merge-fidelity audit over `c4b2beb3..851ab2b1`
//! (thirteen merges: 4c018c49, 281636a9, 4199af3b, a298651b,
//! ff205c3d, 807036ff, 66e50121, c822c173, b6756bff, 20585e15,
//! 6e00e694, 5c14ab1d, 851ab2b1 — plus sixteen paired single-parent
//! repair commits: e128ea22, a34740f2, 5ae44535, ad6676f3, d1083f8f,
//! eaded5ce, fe206e99, c6e1dec3, 901e0bdb, 7365f223, 8a63ead1,
//! 24cc77f0, f5e9d8e7, 153d6d3f, ea89b81e, fda76cf6).
//! Zero chain-internal merges in the window.
//!
//!   * Result: all thirteen clean on bytes — zero file drops, zero
//!     unmarked dropped line-texts. Manifest `=>P1` resolves at
//!     4c018c49 / 4199af3b / a298651b / 807036ff / c822c173 each
//!     restored verbatim by the paired rebake commit; the census
//!     literals superseded by fused merged-truth cells under
//!     `Re-aim (merge <lane>)` markers.
//!   * Repair merges re-checked: 24cc77f0 (stray op_run removed;
//!     notify_registry_exit/sweep_dead_domains intact), b6756bff +
//!     f5e9d8e7 (duplicated non-ARG lapse collapse — kept the post-gate
//!     door9-corr copy; ERR lapse convergent to `owned_epoch`),
//!     ea89b81e/fda76cf6 (defect pins at post-fix truth — op_run=1,
//!     decode_name=3 via the central table).
//!   * Findings: F-AM6-1 (m) — 20585e15 committed raw conflict markers,
//!     healed by 153d6d3f, zero residual at tip. F-AM6-2 (n) — glued
//!     doc-comment line in r_rev_spawn_runv.rs.
//!   * `| audit-merge-6 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-6.cmd.txt` holds the
//!     verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-6.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC: &str = "kernel/tests/r01a-host/src";
    const REPORT: &str = "docs/audits/AUDIT-MERGE-6.md";

    /// The audit's own result table — every first-parent merge id, the
    /// paired repair commits, and the verdict bound as report literals.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(REPORT);
        for needle in [
            // merges (first-parent order)
            "4c018c49",
            "281636a9",
            "4199af3b",
            "a298651b",
            "ff205c3d",
            "807036ff",
            "66e50121",
            "c822c173",
            "b6756bff",
            "20585e15",
            "6e00e694",
            "5c14ab1d",
            "851ab2b1",
            // paired repair commits
            "e128ea22",
            "a34740f2",
            "5ae44535",
            "ad6676f3",
            "d1083f8f",
            "eaded5ce",
            "fe206e99",
            "c6e1dec3",
            "901e0bdb",
            "7365f223",
            "8a63ead1",
            "24cc77f0",
            "f5e9d8e7",
            "153d6d3f",
            "ea89b81e",
            "fda76cf6",
            "0c/0M/1m/1n",
            "F-AM6-1",
            "F-AM6-2",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-6.md missing {needle}");
        }
        // Thirteen merge rows in the verdict table (sha cells).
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
        assert_eq!(rows, 13, "first-parent verdict-table row count drifted");
    }

    /// Every lane merged in the window landed its pin file, `pub mod`
    /// decl, MODS admit, and ROWS admit — the succ-table style conflicts
    /// dropped nothing.
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        for (lane, pin) in [
            ("wave-a-c4", "r_wave_a_c4"),
            ("class3-r3-rev-1", "r_class3_r3_rev1"),
            ("tmpfs-exec", "r_tmpfs_exec"),
            ("spawn-runv", "r_spawn_runv"),
            ("spawn-runv-rev-1", "r_rev_spawn_runv"),
            ("registry-lease", "r_registry_lease"),
            ("spawn-runv-r1-corr", "r_spawn_runv_r1_corr"),
            ("wave-a-c5", "r_wave_a_c5"),
            ("door-9-corr", "r_door9_corr"),
            ("registry-lease-rev-1", "r_rev_registry_lease"),
            ("spawn-runv-r1-rev", "r_rev_spawn_runv_r1"),
            ("wave-a-c6", "r_wave_a_c6"),
            ("registry-lease-r1-corr", "r_registry_lease_r1_corr"),
            ("audit-merge-5", "r_audit_merge5"),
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

    /// The full ledger↔code census the task asked for: every U-ledger
    /// row that names a `kernel/tests/r01a-host/src/*.rs` pin file has
    /// all four legs (file on disk, `pub mod` decl, MODS admit, ROWS
    /// admit for the lane name); every admit-era ledger row has a ROWS
    /// admit; every ROWS entry names a real ledger row.
    #[test]
    fn ledger_presence_census() {
        let lib = read_anchor(LIB);
        let tr = read_anchor(TRACKER);
        // ROWS table admits (the "| <name> |" string literals).
        let rows_sec = lib.split("const ROWS").nth(1).expect("no ROWS table");
        let rows: std::collections::BTreeSet<String> = rows_sec
            .split('"')
            .filter(|s| s.starts_with("| ") && s.ends_with(" |"))
            .map(|s| s.to_string())
            .collect();
        // U-ledger lane names — the section header is the line that IS
        // "## U-ledger" (later rows mention the string inside backticks).
        let start = tr
            .lines()
            .position(|l| l.trim() == "## U-ledger")
            .expect("no U-ledger header");
        let uled: String = tr.lines().skip(start + 1).collect::<Vec<_>>().join("\n");
        let mut ledger_rows: Vec<String> = Vec::new();
        for l in uled.lines() {
            let ls = l.trim_start();
            if !ls.starts_with("| ") {
                continue;
            }
            if let Some(name) = ls.split('|').nth(1) {
                ledger_rows.push(name.trim().to_string());
            }
        }
        assert!(ledger_rows.len() > 250, "U-ledger row census implausible");
        // Every admit-era lane row (U15 onward — the succ-table
        // convention) has its ROWS admit; pre-succ-table rows
        // (`| Step |`, `| — |`, `U1 charter` … `U14 file-utils-2`)
        // predate it and are excluded by the boundary.
        let boundary = ledger_rows
            .iter()
            .position(|n| n == "U15")
            .expect("U15 row gone");
        for name in &ledger_rows[boundary..] {
            let admit = format!("| {name} |");
            assert!(
                rows.contains(&admit),
                "ledger lane {name} missing its ROWS admit"
            );
        }
        // Every ROWS entry maps back to a ledger row — admits cover the
        // whole TRACKER (the R-U-* rows live in their own section), so
        // collect every `| name |` first cell in the doc.
        let mut all_rows: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for l in tr.lines() {
            let ls = l.trim_start();
            if !ls.starts_with("| ") {
                continue;
            }
            if let Some(name) = ls.split('|').nth(1) {
                all_rows.insert(name.trim().to_string());
            }
        }
        for admit in &rows {
            let name = admit.trim_start_matches("| ").trim_end_matches(" |");
            assert!(
                all_rows.contains(name),
                "ROWS entry {admit} names no ledger row"
            );
        }
        // Every ledger row that names a pin file has all four legs.
        let re_pin = |s: &str| -> Vec<String> {
            let mut out = Vec::new();
            let mut rest = s;
            while let Some(i) = rest.find("kernel/tests/r01a-host/src/") {
                rest = &rest[i + "kernel/tests/r01a-host/src/".len()..];
                let end = rest
                    .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .unwrap_or(rest.len());
                let stem = rest[..end].trim_end_matches(".rs").to_string();
                if !stem.is_empty() && stem != "lib" {
                    out.push(stem);
                }
            }
            out
        };
        let mods_sec = lib.split("const MODS").nth(1).expect("no MODS table");
        for l in uled.lines() {
            let ls = l.trim_start();
            if !ls.starts_with("| ") {
                continue;
            }
            for pin in re_pin(ls) {
                let path = format!("{SRC}/{pin}.rs");
                let _ = read_anchor(&path);
                assert!(
                    lib.contains(&format!("pub mod {pin};")),
                    "pin {pin} missing its lib.rs decl"
                );
                assert!(
                    mods_sec.contains(&format!("\"{pin}\"")),
                    "pin {pin} missing its MODS admit"
                );
            }
        }
    }

    /// The known repair merges, pinned at post-fix truth: single
    /// `fn op_run`, the `owned_epoch` ERR-lapse gate, zero conflict
    /// markers anywhere in the tree texts under audit, and the restored
    /// manifest rows.
    #[test]
    fn repair_merges_verified() {
        let door = read_anchor("pm/src/spawn_door.rs") /* Re-aim (merge pm-domain): door moved init→pm */;
        assert_eq!(
            door.matches("fn op_run(words: &[u64; 8], pool: &mut SpawnPool) -> u64 {")
                .count(),
            1,
            "op_run definition census drifted — splice regression"
        );
        assert!(
            door.contains("owned_epoch && reply & 0xffff_ffff == sc::SPAWN_OP_ERR {"),
            "owned_epoch ERR-lapse gate gone — door-9 converge lost"
        );
        for f in [
            TRACKER,
            "kernel/tests/r01a-host/src/r_registry_lease.rs",
            LIB,
        ] {
            let t = read_anchor(f);
            assert!(!t.contains("<<<<<<<"), "conflict marker residual in {f}");
        }
        let m = read_anchor("conformance/abi-freeze-1.0.manifest.txt");
        for needle in [
            "BOOTCHECK_REGISTRY_ENDPOINT_SLOT",
            "BOOTCHECK_REGISTRY_AGENT_TCB_SLOT",
            "BOOTCHECK_REG_DOOMED_TCB_SLOT",
            "BOOTCHECK_TCG_I2D_SLOT",
            "SPAWN_OP_RUNV",
            "SPAWN_OP_ARG",
            "D3_VFS_ATTR",
            "OP_NOTIFY_EXIT",
        ] {
            assert!(m.contains(needle), "manifest missing restored row {needle}");
        }
        // Central-table defect cells at post-fix truth (fda76cf6).
        assert_eq!(crate::current_value("census:spawn_door_op_run_defs"), "1");
        assert_eq!(
            crate::current_value("census:spawn_door_decode_name_refs"),
            "3"
        );
        // The window's lane docs and sidecars all landed.
        for f in [
            "docs/tracku/WAVE-A-C4.md",
            "docs/reviews/REVIEW-CLASS3-R3.md",
            "docs/tracku/TMPFS-EXEC.md",
            "docs/tracku/SPAWN-RUNV.md",
            "docs/audits/REV-SPAWN-RUNV.md",
            "docs/tracku/REGISTRY-LEASE.md",
            "docs/tracku/SPAWN-RUNV-R1-CORR.md",
            "docs/tracku/WAVE-A-C5.md",
            "docs/tracku/DOOR-9-CORR.md",
            "docs/audits/REV-REGISTRY-LEASE.md",
            "docs/audits/REV-SPAWN-RUNV-R1.md",
            "docs/tracku/WAVE-A-C6.md",
            "docs/tracku/REGISTRY-LEASE-R1-CORR.md",
            "kernel/logs/solo-integration/wave-a-c4.cmd.txt",
            "kernel/logs/solo-integration/class3-r3-rev-1.cmd.txt",
            "kernel/logs/solo-integration/tmpfs-exec.cmd.txt",
            "kernel/logs/solo-integration/spawn-runv.cmd.txt",
            "kernel/logs/solo-integration/rev-spawn-runv.cmd.txt",
            "kernel/logs/solo-integration/registry-lease.cmd.txt",
            "kernel/logs/solo-integration/spawn-runv-r1-corr.cmd.txt",
            "kernel/logs/solo-integration/wave-a-c5.cmd.txt",
            "kernel/logs/solo-integration/door-9-corr.cmd.txt",
            "kernel/logs/solo-integration/rev-registry-lease.cmd.txt",
            "kernel/logs/solo-integration/spawn-runv-r1-rev.cmd.txt",
            "kernel/logs/solo-integration/wave-a-c6.cmd.txt",
            "kernel/logs/solo-integration/registry-lease-r1-corr.cmd.txt",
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
            last_mod.trim() == "pub mod r_audit_merge6;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge6 must be the lib.rs END decl"
        );
        for needle in ["\"r_audit_merge6\"", "\"| audit-merge-6 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-6 |") || crate::successor_admits(last),
            "audit-merge-6 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// `Re-aim (audit-merge-6)` marker census — every hand edit this lane
    /// made outside its own pin file is marked: 2 in lib.rs (MODS insert,
    /// ROWS insert) + 1 on the END-decl block comment.
    #[test]
    fn reaim_census() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (audit-merge-6)").count(),
            3,
            "Re-aim (audit-merge-6) marker census drifted"
        );
    }
}
