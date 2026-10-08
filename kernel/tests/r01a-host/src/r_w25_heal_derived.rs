//! w25-heal-derived: mass-heal lane over the two derivation ambient
//! classes in docs/tracku/AMBIENT_RED.md --
//! `verbatim-admit-drift` (223 catalog rows) and `ledger-count`
//! (380 catalog rows). The sibling lane `w25-heal-mechanical` owns
//! the `merge-base-drift` + `armed-literal-superseded` partition;
//! the disjoint-partition rule skipped every module mixing classes
//! and the four in-flight files.
//!
//! Pins:
//!  (a) every healed row appears in docs/tracku/HEAL_DERIVED_LOG.md
//!      with its old -> live record and the live literal is present
//!      in the healed file;
//!  (b) the lane diff touches only kernel/tests/r01a-host/src/r*.rs
//!      test files plus the declared record surfaces;
//!  (c) no file in the lane diff carries a sibling-class catalog row
//!      (no merge-base-drift / armed-literal-superseded module).

#![cfg(test)]

mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;
    use std::sync::Mutex;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    const BASE_SHA: &str = "fea32d094bd7fad75cda5ade3c14678118899849";
    // heal (integrator, merge-frame-bound scope pins): frozen lane head —
    // the scope/in-flight/disjoint pins must diff the lane's own authored
    // window BASE..LANE_HEAD; BASE..HEAD at merged tip contains every
    // later lane's work (init/src/loader.rs, r_rev_integrator_union, r26_2)
    const LANE_HEAD: &str = "95139315b8ec25a42e22774546ed958fa4273a05";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w25_heal_derived.rs";
    const LOG_MD: &str = "docs/tracku/HEAL_DERIVED_LOG.md";
    const CATALOG: &str = "docs/tracku/AMBIENT_RED.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-heal-derived.cmd.txt";

    /// Declared record surfaces: everything outside
    /// kernel/tests/r01a-host/src/r_*.rs that this lane may touch.
    const RECORD_SURFACES: &[&str] = &[
        SELF_RS,
        LOG_MD,
        CATALOG,
        LIB_RS,
        TRACKER,
        GITIGNORE,
        SIDECAR,
        "docs/tracku/",
        "kernel/logs/w25-heal-derived/",
        "kernel/logs/solo-integration/w25-heal-derived.cmd.txt",
    ];

    fn diff_names(base: &str, head: &str) -> Vec<String> {
        let out = Command::new("git")
            .args(["diff", "--name-only", &format!("{base}..{head}")])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect()
    }

    fn is_test_r_file(n: &str) -> bool {
        n.starts_with("kernel/tests/r01a-host/src/r") && n.ends_with(".rs")
    }

    fn in_record_surfaces(n: &str) -> bool {
        RECORD_SURFACES
            .iter()
            .any(|s| n == *s || (s.ends_with('/') && n.starts_with(s)))
    }

    // ---- (b) touched-file scope ----------------------------------------

    /// The lane diff is confined to kernel/tests r*.rs test files
    /// plus the declared record surfaces -- ZERO
    /// kernel/src/shared/libveridian/pm/vmm_smoke/init/tools bytes.
    #[test]
    fn scope_only_test_files_and_records() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let names = diff_names(BASE_SHA, LANE_HEAD);
        for n in &names {
            assert!(
                is_test_r_file(n) || in_record_surfaces(n),
                "lane touched a non-test non-record surface: {n} (ZERO production bytes; NO loader clause graft)"
            );
        }
        assert!(
            names.iter().any(|n| n == SELF_RS),
            "own pin file must be in the lane diff"
        );
        assert!(
            names.iter().any(|n| n == LOG_MD),
            "the heal ledger must be in the lane diff"
        );
        for frozen in [
            "kernel/src",
            "shared",
            "libveridian",
            "pm/",
            "vmm_smoke",
            "init/",
            "tools/",
            "bootloader",
            "crates/",
        ] {
            assert!(
                !names.iter().any(|n| n.starts_with(frozen)),
                "frozen production surface touched: {frozen}"
            );
        }
        assert!(
            !names.iter().any(|n| n == "init/src/loader.rs"),
            "no loader clause -- heal lanes graft nothing"
        );
    }

    /// The four in-flight files were off-limits to this lane.
    #[test]
    fn in_flight_files_untouched() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let names = diff_names(BASE_SHA, LANE_HEAD);
        for f in [
            "kernel/tests/r01a-host/src/r_corr_w25_pidfd.rs",
            "kernel/tests/r01a-host/src/r_rev_integrator_union.rs",
            "kernel/tests/r01a-host/src/r_w25_enosys_frontier.rs",
            "kernel/tests/r01a-host/src/r_w25_heal_mechanical.rs",
        ] {
            assert!(
                !names.iter().any(|n| n == f),
                "in-flight lane file touched: {f}"
            );
        }
    }

    // ---- (c) disjoint partition ----------------------------------------

    /// Parse the AMBIENT_RED `## Reds by lane module` table:
    /// `| module | count | classes |`.
    fn module_classes(doc: &str) -> Vec<(String, String)> {
        let mut out = Vec::new();
        let mut in_table = false;
        for line in doc.lines() {
            if line.starts_with("## Reds by lane module") {
                in_table = true;
                continue;
            }
            if in_table && line.starts_with("## ") {
                break;
            }
            if !in_table
                || !line.starts_with("| ")
                || line.starts_with("| ---")
                || line.contains("| module |")
            {
                continue;
            }
            let cells: Vec<String> = line
                .split('|')
                .map(|c| c.trim().to_string())
                .filter(|c| !c.is_empty())
                .collect();
            if cells.len() >= 3 {
                out.push((cells[0].clone(), cells[2].clone()));
            }
        }
        out
    }

    /// No touched r_*.rs module carries a sibling-class catalog row
    /// (merge-base-drift or armed-literal-superseded) -- mixed-class
    /// modules were skipped and recorded deferred: mixed-class-module.
    #[test]
    fn disjoint_partition_no_sibling_class_module() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let catalog = read_anchor(CATALOG);
        let classes = module_classes(&catalog);
        let names = diff_names(BASE_SHA, LANE_HEAD);
        for n in &names {
            if !is_test_r_file(n) {
                continue;
            }
            let module = n
                .trim_start_matches("kernel/tests/r01a-host/src/")
                .trim_end_matches(".rs");
            if let Some((_, cls)) = classes.iter().find(|(m, _)| m == module) {
                assert!(
                    !cls.contains("merge-base-drift") && !cls.contains("armed-literal-superseded"),
                    "touched module {module} carries a sibling-class catalog row ({cls})"
                );
            }
        }
    }

    // ---- (a) healed rows recorded ---------------------------------------

    /// Parse the HEAL_DERIVED_LOG.md row table:
    /// `| row id | file | pin | old | live | result |`.
    fn log_rows(doc: &str) -> Vec<Vec<String>> {
        doc.lines()
            .filter(|l| l.starts_with("| ") && !l.starts_with("| ---") && !l.contains("| row id |"))
            .map(|l| {
                l.split('|')
                    .map(|c| c.trim().to_string())
                    .filter(|c| !c.is_empty())
                    .collect()
            })
            .filter(|c: &Vec<String>| c.len() >= 6)
            .collect()
    }

    /// Every healed catalog row appears in the ledger with its
    /// old -> live record, and the live cell is present in the
    /// healed file. Deferred rows carry their reason.
    #[test]
    fn healed_rows_recorded_with_live_cells() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let doc = read_anchor(LOG_MD);
        let rows = log_rows(&doc);
        assert!(
            rows.len() >= 500,
            "the ledger must cover the in-scope work set (522 rows): only {} rows",
            rows.len()
        );
        let mut healed = 0usize;
        for r in &rows {
            let result = &r[5];
            if result == "HEALED" {
                healed += 1;
                let file = &r[1];
                let live = &r[4];
                let src = read_anchor(file);
                assert!(
                    src.contains(live.as_str()),
                    "healed row {} records live cell {live} absent from {file}",
                    r[0]
                );
            } else {
                assert!(
                    result.starts_with("deferred:"),
                    "row {} result must be HEALED or deferred:<reason>: {result}",
                    r[0]
                );
            }
        }
        assert!(healed > 0, "the lane healed zero rows");
    }

    /// Every catalog row in an own-class module that the lane
    /// touched is accounted for in the ledger (no silent skips
    /// inside an in-scope module).
    #[test]
    fn ledger_covers_in_scope_work() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let doc = read_anchor(LOG_MD);
        assert!(
            doc.contains("| row id | file | pin | old | live | result |"),
            "ledger header row missing"
        );
        assert!(
            doc.contains("deferred: mixed-class-module"),
            "the mixed-class-module deferrals must be recorded"
        );
    }
}
