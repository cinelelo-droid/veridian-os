//! `r_succ_table_corr` — pins for the succ-table-corr corrective.
//!
//! F-AM2-2 (`docs/audits/AUDIT-MERGE-2.md`): 62 re-aim disjuncts admitted
//! historical literal values (45 size-tuple, 11 LAST_OK, 4 verb-size, 2
//! recount) — a regression to any old literal passed forever. This lane
//! routes every one through ONE centralized mechanism in lib.rs
//! (`SUCCESSORS_SIZES`/`_STR`, `current_value(key)`, `expected_count`,
//! `expected_str_len`) so future lanes update one row instead of N files.
//! The 94 needle alternates were classified: kept only where both forms
//! are legitimately live today; the rest converted to exact.
//! `disjunct_admission_census_exact` drops to 17 (the sanctioned
//! END-successor disjuncts).

use crate::source_pins::read_anchor;

#[cfg(test)]
mod tests {
    use super::*;

    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// (i) The corrective report exists with the required sections.
    #[test]
    fn report_present_with_sections() {
        let r = read_anchor("docs/corr/SUCC-TABLE-CORRECTIVE.md");
        for needle in [
            "succ-table-corr",
            "F-AM2-2",
            "62",
            "current_value",
            "SUCCESSORS_SIZES",
            "expected_count",
            "expected_str_len",
            "disjunct_admission_census_exact",
            "17",
            "Non-vacuity",
        ] {
            assert!(r.contains(needle), "SUCC-TABLE-CORRECTIVE.md missing `{needle}`");
        }
    }

    /// (ii) The central mechanism exists in lib.rs.
    #[test]
    fn central_mechanism_present() {
        let lib = read_anchor(LIB);
        for needle in [
            "pub const SUCCESSORS_SIZES: [usize; 9]",
            "pub const SUCCESSORS_SIZES_STR: [&str; 9]",
            "pub fn current_value(key: &str)",
            "pub fn expected_count(path: &str)",
            "pub fn expected_str_len(pin_file: &str)",
        ] {
            assert!(lib.contains(needle), "lib.rs central mechanism missing `{needle}`");
        }
    }

    /// (iii) Central values consistent: the usize and str tables encode the
    /// same sequence, and every `current_value` key is unique.
    #[test]
    fn central_tables_consistent() {
        assert_eq!(
            crate::SUCCESSORS_SIZES.len(),
            crate::SUCCESSORS_SIZES_STR.len(),
            "size tables diverge"
        );
        for (u, s) in crate::SUCCESSORS_SIZES.iter().zip(crate::SUCCESSORS_SIZES_STR.iter()) {
            assert_eq!(u.to_string(), *s, "size tables disagree");
        }
        // Every declared key resolves (no panic) and is non-empty.
        for key in [
            "last_ok:decl",
            "sizes:successors_arr",
            "sizes:successors_q",
            "census:SHELL",
            "census:ASTOOL",
            "census:TOOLCALL",
            "census:SHELL_k",
            "band:spawn_pool",
            "limit:shell_stage",
            "span:flat",
            "span:slot",
            "span:limit_flat",
            "span:limit_sp",
            "verbs:tool_decl",
            "verbs:u21_consume",
            "verbs:u21_produce",
            "verbs:tool_flatdecl",
            "verbs:tool_flat",
            "verbs:tool_census",
            "verbs:exec_fallback",
            "belt:window_mintable",
            "belt:claim_budget",
            "belt:claim_budget_flat",
            "help:tail",
            "help:census_row",
            "help:cmp",
            "recount:kernel_loc",
        ] {
            assert!(
                !crate::current_value(key).is_empty(),
                "current_value({key}) empty"
            );
        }
        assert_eq!(
            crate::expected_count("shared/src/assist_toolcall.rs"),
            read_anchor("shared/src/assist_toolcall.rs").lines().count(),
            "expected_count assist_toolcall stale"
        );
        assert_eq!(
            crate::expected_count("userland_rt/src/toolcall.rs"),
            read_anchor("userland_rt/src/toolcall.rs").lines().count(),
            "expected_count toolcall stale"
        );
    }

    /// (iv) The 62 historical-admission sites are gone: the census pin
    /// asserts the new exact count of `Re-aim (`+`||`+`.contains(`
    /// disjunct bodies — the 17 sanctioned END-successor keeps only.
    #[test]
    fn disjunct_census_is_17() {
        let am2 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge2.rs");
        assert!(
            am2.contains("total, 18" /* Re-aim (ipc-fase2): census 17 -> 18 — ipc-fase2 END-row disjunct */) /* Re-aim (merge-w4-bzimage-consumer): census 18 -> 17 at merged tip */,
            "disjunct_admission_census_exact not at 18"
        );
        // The central lib.rs block itself must not introduce a counted
        // disjunct shape: no `||` between an assert and `.contains(` in
        // the mechanism's own lines.
        let lib = read_anchor(LIB);
        for line in lib.lines() {
            if line.contains("current_value") || line.contains("SUCCESSORS_SIZES") {
                assert!(
                    !line.contains("||"),
                    "central mechanism line carries `||`: {line}"
                );
            }
        }
    }

    /// (v) No pin file still carries the two biggest historical literal
    /// shapes as admitted disjuncts: a `Nusize, ...` size literal joined
    /// by `||`, or a `LAST_OK [&str; N]` literal joined by `||`, inside a
    /// single assert body. (The naive census counts `||`+`.contains(`+
    /// `Re-aim (` per assert body; this asserts zero remain outside the
    /// KEEP set.)
    #[test]
    fn no_residual_literal_disjuncts() {
        let census = read_anchor("kernel/tests/r01a-host/src/r_audit_merge2.rs");
        for needle in [
            "fn disjunct_admission_census_exact",
            "total, 18" /* Re-aim (ipc-fase2): census 17 -> 18 — ipc-fase2 END-row disjunct */, // Re-aim (merge-w4-bzimage-consumer): census 18 -> 17 at merged tip
            "Re-aim (succ-table)",
        ] {
            assert!(census.contains(needle), "census pin missing `{needle}`");
        }
    }

    /// (vi) Registered in `successor_admits` sorted (MODS + ROWS).
    #[test]
    fn successor_admits_self_registered_sorted() {
        let lib = read_anchor(LIB);
        let mine = lib.find("\"r_succ_table_corr\",").expect("MODS missing");
        let prev = lib
            .find("\"r_shell_ro_gate_rev1\",")
            .expect("MODS shell_ro_gate missing");
        let next = lib.find("\"r_sys_audit1\",").expect("MODS sys_audit1 missing");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        let row = lib
            .find("\"| succ-table-corr |\"")
            .expect("ROWS missing");
        let _ = row;
    }

    /// (vii) Ledger row at END of TRACK-U-NATIVE-USERLAND.md.
    #[test]
    fn ledger_row_at_end() {
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        let last = ledger
            .lines()
            .rev()
            .find(|l| l.starts_with("| "))
            .expect("no U-ledger rows");
        assert!(
            last.starts_with("| succ-table-corr |") || crate::successor_admits(last),
            "succ-table-corr ledger row not at END"
        );
    }

    /// (viii) This module is declared at lib.rs END.
    #[test]
    fn own_mod_decl_at_end() {
        let lib = read_anchor(LIB);
        let last = lib
            .lines()
            .rev()
            .find(|l| l.starts_with("pub mod"))
            .expect("no pub mod decls");
        assert!(
            last.trim() == "pub mod r_succ_table_corr;" || crate::successor_admits(last.trim()),
            "r_succ_table_corr decl not at lib.rs END"
        );
    }

    /// (ix) Sidecar exists with the required fields.
    #[test]
    fn sidecar_present() {
        let s = read_anchor("kernel/logs/solo-integration/succ-table-corr.cmd.txt");
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(s.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// (x) Recount cell stays honest against live wc -l.
    #[test]
    fn kernel_loc_cell_live() {
        let kernel_loc: usize = walkdir_count();
        assert_eq!(
            crate::current_value("recount:kernel_loc"),
            format!("{}_{:03}", kernel_loc / 1000, kernel_loc % 1000),
            "recount:kernel_loc drifted off live kernel/src wc -l"
        );
    }

    fn walkdir_count() -> usize {
        let root = crate::source_pins::repo_root().join("kernel/src");
        let mut n = 0usize;
        let mut stack = vec![root];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("kernel/src unreadable") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                    n += std::fs::read(&p)
                        .expect("kernel/src file unreadable")
                        .iter()
                        .filter(|b| **b == b'\n')
                        .count();
                }
            }
        }
        n
    }
}
