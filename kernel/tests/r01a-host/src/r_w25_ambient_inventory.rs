//! Lane `w25-ambient-inventory` pins -- the ambient-red census the
//! campaign runs on. The lane authors `docs/tracku/AMBIENT_RED.md`:
//! every r01a-host pin RED on the `wave1/integration` tip, one row per
//! red (test path `module::tests::name`, file:line, failing
//! needle/assert, class, heal or ambient-accepted rationale) plus the
//! reds-by-class and reds-by-lane-module summary tables. A NEW red
//! absent from the table is a regression, not ambient.
//!
//! Records: TRACK-U +1 END row `| w25-ambient-inventory |`; lib.rs x3
//! (sorted MODS + sorted ROWS + END decl); `.gitignore` +2 negations;
//! sidecar `kernel/logs/solo-integration/w25-ambient-inventory.cmd.txt`
//! (verbatim tails); evidence `kernel/logs/w25-ambient-inventory/`
//! (full-suite.log tail incl. the verbatim failures block,
//! red-list.txt, classification.md).
//!
//! Census only -- ZERO production bytes; NO loader clause (no census
//! graft: the ledger documents ambient reds, it does not re-arm loader
//! literals).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;
    use std::collections::HashSet;
    use std::process::Command;

    const DOC: &str = "docs/tracku/AMBIENT_RED.md";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w25_ambient_inventory.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-ambient-inventory.cmd.txt";
    const RED_LIST: &str = "kernel/logs/w25-ambient-inventory/red-list.txt";
    const CLASSIFICATION: &str = "kernel/logs/w25-ambient-inventory/classification.md";
    const SUITE_LOG: &str = "kernel/logs/w25-ambient-inventory/full-suite.log";
    const BASE_SHA: &str = "a4483279b2892f745af7f35b7510f95d9d3ac5d9";
    const LANE_ROW: &str = "| w25-ambient-inventory |";
    const SELF_MOD_DECL: &str = "pub mod r_w25_ambient_inventory;";

    /// The dispatch-fixed class enum -- exactly these seven, no more.
    const CLASSES: [&str; 7] = [
        "defect-pin-waiting-corr",
        "armed-literal-superseded",
        "merge-base-drift",
        "verbatim-admit-drift",
        "ledger-count",
        "git-state",
        "other",
    ];

    /// Every byte this lane may touch -- record surfaces only.
    const RECORD_SURFACES: &[&str] = &[
        DOC,
        SELF_RS,
        TRACKER,
        LIB_RS,
        GITIGNORE,
        SIDECAR,
        RED_LIST,
        CLASSIFICATION,
        SUITE_LOG,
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

    /// Census rows are the only table rows whose first cell carries `::`.
    /// Row shape: `| test | site | needle | class | heal |`.
    fn census_rows(doc: &str) -> Vec<Vec<String>> {
        doc.lines()
            .filter(|l| l.starts_with("| ") && l.ends_with('|') && l.contains("::"))
            .map(|l| l.split('|').map(|c| c.trim().to_string()).collect())
            .collect()
    }

    /// Red names in the committed suite tail: indented `    name` lines
    /// inside the verbatim `failures:` block before the result line.
    fn committed_log_reds(log: &str) -> Vec<String> {
        let mut names = Vec::new();
        let mut in_block = false;
        for line in log.lines() {
            if line.trim() == "failures:" {
                in_block = true;
                continue;
            }
            if in_block {
                if line.starts_with("test result:") {
                    break;
                }
                let t = line.trim();
                if !t.is_empty() && t.contains("::") {
                    names.push(t.to_string());
                }
            }
        }
        names
    }

    #[test]
    fn census_doc_exists_and_is_ascii() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let path = anchor_path(DOC);
        assert!(
            path.exists(),
            "{DOC} missing -- the ambient ledger is the lane deliverable"
        );
        let doc = read_anchor(DOC);
        assert!(doc.is_ascii(), "{DOC} must be US-ASCII");
    }

    #[test]
    fn class_enum_is_exactly_the_seven() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let doc = read_anchor(DOC);
        // The reds-by-class legend is the only table whose first cell is a
        // class token and whose second cell is a bare count.
        let mut legend = Vec::new();
        for line in doc.lines() {
            if !(line.starts_with("| ") && line.ends_with('|')) {
                continue;
            }
            let cells: Vec<&str> = line.split('|').map(|c| c.trim()).collect();
            if cells.len() >= 4
                && CLASSES.contains(&cells[1])
                && !cells[2].is_empty()
                && cells[2].chars().all(|c| c.is_ascii_digit())
            {
                legend.push(cells[1]);
            }
        }
        assert_eq!(
            legend.len(),
            CLASSES.len(),
            "legend must name each of the seven classes once: {legend:?}"
        );
        for c in CLASSES {
            assert!(
                legend.contains(&c),
                "class {c} missing from the reds-by-class legend"
            );
        }
        // Data side: every census row's class cell stays inside the enum.
        for row in census_rows(&doc) {
            assert!(
                row.len() >= 6 && CLASSES.contains(&row[4].as_str()),
                "census row carries a class outside the enum: {row:?}"
            );
        }
    }

    #[test]
    fn every_committed_log_red_appears_in_the_table_classified() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let doc = read_anchor(DOC);
        let log = read_anchor(SUITE_LOG);
        let reds = committed_log_reds(&log);
        assert_eq!(
            reds.len(),
            1089,
            "committed suite tail must carry the full 1089-red failures block verbatim"
        );
        let rows = census_rows(&doc);
        let mut seen = HashSet::new();
        let mut by_name = std::collections::HashMap::new();
        for row in &rows {
            let name = &row[1];
            assert!(seen.insert(name.clone()), "duplicate census row for {name}");
            by_name.insert(name.clone(), row[4].clone());
        }
        assert_eq!(
            rows.len(),
            reds.len(),
            "census table / committed log count drifted"
        );
        for name in &reds {
            let cls = by_name.get(name).unwrap_or_else(|| {
                panic!("{name} is red in the committed suite log but absent from the census table")
            });
            assert!(
                CLASSES.contains(&cls.as_str()),
                "{name} appears in the table without a class from the enum"
            );
        }
    }

    #[test]
    fn red_list_matches_committed_log() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let list = read_anchor(RED_LIST);
        let log = read_anchor(SUITE_LOG);
        let listed: HashSet<&str> = list
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .collect();
        let logged: HashSet<String> = committed_log_reds(&log).into_iter().collect();
        assert_eq!(
            listed.len(),
            logged.len(),
            "red-list.txt / suite-log failures count drifted"
        );
        for name in &logged {
            assert!(
                listed.contains(name.as_str()),
                "{name} in the suite log but absent from red-list.txt"
            );
        }
    }

    #[test]
    fn suite_tail_carries_the_result_line() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let log = read_anchor(SUITE_LOG);
        assert!(
            log.contains("1089 failed"),
            "committed suite tail must carry the verbatim result line"
        );
    }

    #[test]
    fn bookkeeping_records() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tracker = read_anchor(TRACKER);
        let last_row = tracker
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("");
        assert!(
            last_row.trim().starts_with(LANE_ROW) || successor_admits(last_row.trim()),
            "TRACK-U END row must be the lane row (or a successor admit): {last_row}"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("\"r_w25_ambient_inventory\""),
            "sorted MODS admit missing"
        );
        assert!(
            lib.contains("\"| w25-ambient-inventory |\""),
            "sorted ROWS admit missing"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("");
        assert!(
            last_mod.trim() == SELF_MOD_DECL || successor_admits(last_mod.trim()),
            "lib.rs END decl must be the lane's (or a successor admit): {last_mod}"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/w25-ambient-inventory/**/*.log",
            "!kernel/logs/w25-ambient-inventory/**/*.txt",
            "!kernel/logs/solo-integration/w25-ambient-inventory.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation missing: {needle}");
        }
        for rel in [SIDECAR, RED_LIST, CLASSIFICATION, SUITE_LOG] {
            assert!(anchor_path(rel).exists(), "evidence missing: {rel}");
        }
        let side = read_anchor(SIDECAR);
        assert!(
            side.contains("1089 failed"),
            "sidecar must carry the verbatim result tail"
        );
    }

    #[test]
    fn zero_production_bytes_no_loader_clause() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let names = diff_names(BASE_SHA, "HEAD");
        for n in &names {
            assert!(
                RECORD_SURFACES.contains(&n.as_str()),
                "census lane touched a non-record surface: {n} (ZERO production bytes; NO loader clause graft)"
            );
        }
        assert!(
            names.iter().any(|n| n == SELF_RS),
            "own pin file must be in the lane diff"
        );
        assert!(
            names.iter().any(|n| n == DOC),
            "the ambient ledger must be in the lane diff"
        );
        assert!(
            !names.iter().any(|n| n == "init/src/loader.rs"),
            "no loader clause -- census lanes graft nothing"
        );
    }
}
