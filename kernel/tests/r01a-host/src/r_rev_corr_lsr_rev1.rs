//! r_rev_corr_lsr_rev1 -- RECORD-ONLY hostile re-verification of the
//! corr-w25-lsr-rev1 merge (PR #823, merge `73d924531`) onto
//! `wave1-integration`, reviewed at merged tip `dd9290376`.
//!
//! Subject: the corr lane's heal of F-LSR-REV-1 (the OPEN finding of
//! `docs/tracku/REV_CORR_LSR_DOCCELL.md`) -- a FORM regression in
//! `docs/ring0/R0_14_TCB_STATEMENT.md`: at the review tip the cap/
//! and syscall/ cluster rows carried comment-first LoC cells, which
//! panic the w5sn pin's strict `row.split('|').nth(3)` parse and
//! regressed the lsrrev1 pin's strict-Result twin. The corr lane
//! restored the positional-cell contract -- all four strict-parsed
//! rows (loader/, component/, cap/, syscall/) bare-first, the number
//! leading its own cell with provenance riding a later cell -- and
//! documented the contract in the section-3 preface. The integrator
//! then re-aimed the cap/ cell 20,639 -> 20,658 for the ambient
//! F-VR-5 space.rs lifecycle heal that landed between pin-point and
//! merge (bare-first form kept), stamped F-LSR-REV-1 MERGED, re-aimed
//! the corr pin's census cells, and relaxed its OPEN want to
//! OPEN-or-MERGED.
//!
//! Verified at merged tip `dd9290376` (= this lane's base). This pin
//! asserts on git/text surfaces only -- zero kernel/src bytes.

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    PathBuf::from(std::env::var("R01A_HOST_REPO_ROOT").unwrap_or_else(|_| "/repo".to_string()))
}

fn read_anchor(p: &str) -> String {
    std::fs::read_to_string(repo().join(p)).unwrap_or_else(|e| panic!("read {p}: {e}"))
}

fn git(args: &[&str]) -> Command {
    let mut c = Command::new("git");
    c.args(args).current_dir(repo());
    c
}

fn git_out(args: &[&str]) -> String {
    let o = git(args)
        .output()
        .unwrap_or_else(|e| panic!("git {args:?}: {e}"));
    assert!(o.status.success(), "git {args:?} failed");
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn show_at(rev: &str, path: &str) -> String {
    git_out(&["show", &format!("{rev}:{path}")])
}

/// The merge under review (PR #823).
const CORR_MERGE: &str = "73d9245318d0f20ad079f3e5d1c11b7b641e1ec7";
/// Integration-side first parent of the merge (the janitorial commit
/// that followed the ambient corr-w25-vcpu-lifecycle-order merge).
const FIRST_PARENT: &str = "775edf04b78c68a908dbebf28ae054a6f951f91a";
/// Corr lane tip (second parent).
const LANE_TIP: &str = "2eb77a2727345ecf3ca1449a18a0f1a883e5ff7b";
/// Merge-base of the two parents (the lane fork).
const MERGE_BASE: &str = "038c3c489b64c362a1adb74768ade7386989d702";
/// The merged tip this lane reviews at (= this lane's base).
const MERGED_TIP: &str = "dd92903766c8c8759d3f0f282091b05274f0806a";
/// Ambient merges unioned into the lane-tip->merge window: the
/// corr-w25-vcpu-lifecycle-order merge carries the kernel/src heals
/// (cap/space.rs, vm.rs, vm/guest_apic_runtime.rs); the
/// rev-corr-vcpu-pending-relatch merge is records-only.
const VCPU_LIFECYCLE_MERGE: &str = "0e082167d3fafa787d073ba956d3eec671afcdca"; // kernel/src heals
const RELATCH_REV_MERGE: &str = "752a62eaa7fdb57f828f3ac269dd0fa3f360862a"; // records-only
/// This lane's records window.
const BASE: &str = "dd92903766c8c8759d3f0f282091b05274f0806a";
const LANE_HEAD: &str = "43416a5e946b5a1db7b06ec42f1df4ee97180a02";

const GITIGNORE: &str = ".gitignore";
const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
const AUDIT_FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
const REVIEW_DOC: &str = "docs/tracku/REV_CORR_LSR_DOCCELL.md";
const CORR_DOC: &str = "docs/tracku/CORR_W25_LSR_REV1.md";
const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_lsr_rev1.rs";
const W5SN_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w5_sharedframe_nested.rs";
const LSRREV1_PIN: &str = "kernel/tests/r01a-host/src/r_rev_corr_lsr_doccell.rs";
const PIN_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_lsr_rev1.rs";
const REV_DOC: &str = "docs/tracku/REV_CORR_LSR_REV1.md";
const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-lsr-rev1.cmd.txt";
const MARKER_DOC: &str = "docs/tracku/reviews/w25-fchmodat2.md";

const SPACE_RS: &str = "kernel/src/cap/space.rs";
const VM_RS: &str = "kernel/src/vm.rs";
const GUEST_APIC_RUNTIME_RS: &str = "kernel/src/vm/guest_apic_runtime.rs";

fn name_set(a: &str, b: &str) -> Vec<String> {
    git_out(&["diff", "--name-only", a, b])
        .lines()
        .map(str::to_string)
        .collect()
}

fn minus_lines(a: &str, b: &str, path: &str) -> Vec<String> {
    git_out(&["diff", a, b, "--", path])
        .lines()
        .filter(|l| l.starts_with('-') && !l.starts_with("---"))
        .map(|l| l[1..].to_string())
        .collect()
}

fn plus_lines(a: &str, b: &str, path: &str) -> Vec<String> {
    git_out(&["diff", a, b, "--", path])
        .lines()
        .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
        .map(|l| l[1..].to_string())
        .collect()
}

fn blob_at(rev: &str, path: &str) -> String {
    git_out(&["rev-parse", &format!("{rev}:{path}")])
        .trim()
        .to_string()
}

fn wc_loc(text: &str) -> usize {
    // wc -l convention: terminated lines, +1 for a file that does
    // not end in '\n'.
    let n = text.matches('\n').count();
    if text.is_empty() || text.ends_with('\n') {
        n
    } else {
        n + 1
    }
}

/// `wc -l`-equivalent line census over every .rs under dir (same
/// convention as the dir_loc pin cells).
fn dir_loc(dir: &str) -> usize {
    let root = repo().join(dir);
    let mut total = 0usize;
    let mut stack = vec![root];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap_or_else(|e| panic!("read_dir {d:?}: {e}")) {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                // wc -l on bytes: newlines + 1 for an unterminated tail.
                let b = std::fs::read(&p).unwrap();
                let mut n = b.iter().filter(|c| **c == b'\n').count();
                if !b.is_empty() && *b.last().unwrap() != b'\n' {
                    n += 1;
                }
                total += n;
            }
        }
    }
    total
}

/// Same census at a revision: wc-loc over every .rs under dir in the
/// rev's tree.
fn dir_loc_at(rev: &str, dir: &str) -> usize {
    let names = git_out(&["ls-tree", "-r", "--name-only", rev, "--", dir]);
    names
        .lines()
        .filter(|n| n.ends_with(".rs"))
        .map(|n| wc_loc(&show_at(rev, n)))
        .sum()
}

fn pos(text: &str, needle: &str) -> usize {
    text.find(needle)
        .unwrap_or_else(|| panic!("missing needle: {needle}"))
}

/// The subject pins' own machinery, mirrored for the re-derivation:
/// the strict positional-cell parse both defect pins run. Field 3
/// must be a bare number (no leading comment); returns Err on the
/// comment-first form instead of panicking.
fn loc_cell_strict(row: &str) -> Result<u64, String> {
    let raw = row.split('|').nth(3).expect("cluster row loc cell");
    raw.trim()
        .trim_matches('*')
        .replace(',', "")
        .parse()
        .map_err(|e| format!("{e} on {raw:?}"))
}

/// Section-3 cluster row text for `name` (e.g. "cap") in `doc`.
fn cluster_row<'a>(doc: &'a str, name: &str) -> &'a str {
    doc.lines()
        .find(|l| l.starts_with(&format!("| `{name}/`")))
        .unwrap_or_else(|| panic!("R0_14 `{name}/` row missing"))
}

/// The four positionally-parsed cluster rows and their live dir_loc
/// literals at the merged tip.
const POSITIONAL: [(&str, &str, u64); 4] = [
    ("loader", "kernel/src/loader", 1_278), /* Re-aim (merge-corr-w25-ld2-bootinfo): 1_190 -> 1_278 (+88 F-LD2-1/3 heals) */
    ("component", "kernel/src/component", 18_495),
    ("cap", "kernel/src/cap", 20_658),
    ("syscall", "kernel/src/syscall", 12_400),
];

#[test]
fn merge_identity_and_window() {
    // Two-parent merge, exact parentage.
    let parents = git_out(&["rev-list", "--parents", "-n1", CORR_MERGE]);
    let toks: Vec<&str> = parents.split_whitespace().collect();
    assert_eq!(toks[0], CORR_MERGE);
    assert_eq!(toks.len(), 3, "merge must carry exactly two parents");
    assert_eq!(toks[1], FIRST_PARENT, "first parent = integration tip");
    assert_eq!(toks[2], LANE_TIP, "second parent = corr lane tip");
    assert_eq!(
        git_out(&["merge-base", FIRST_PARENT, LANE_TIP]).trim(),
        MERGE_BASE
    );

    // First-parent->merge kernel/src numstat is EMPTY: the ambient
    // F-VR-5/6/7 heals were already in the first parent via the
    // disclosed ambient merge `0e082167d` (PR #822). A merge that
    // re-landed production bytes here would be an undisclosed heal.
    let numstat = git_out(&[
        "diff",
        "--numstat",
        FIRST_PARENT,
        CORR_MERGE,
        "--",
        "kernel/src",
    ]);
    assert!(
        numstat.trim().is_empty(),
        "P1->merge kernel/src delta must be empty: {numstat}"
    );

    // merge->tip kernel/src delta is EMPTY too (the only commit
    // between merge and tip is the records-only
    // rev-corr-vcpu-lifecycle-order merge).
    assert!(
        name_set(CORR_MERGE, MERGED_TIP)
            .iter()
            .all(|n| !n.starts_with("kernel/src/")),
        "merge->tip kernel/src delta must be empty"
    );

    // lane-tip->merge kernel/src names are confined to the three
    // ambient-heal files, each byte-identical to its first-parent
    // blob and attributable to the disclosed ambient merge.
    let ks: Vec<String> = name_set(LANE_TIP, CORR_MERGE)
        .into_iter()
        .filter(|n| n.starts_with("kernel/src/"))
        .collect();
    let want_ks: Vec<String> = [SPACE_RS, VM_RS, GUEST_APIC_RUNTIME_RS]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(ks, want_ks, "lane-tip->merge kernel/src names");
    let mut ambient: Vec<String> = Vec::new();
    for m in [VCPU_LIFECYCLE_MERGE, RELATCH_REV_MERGE] {
        let p1 = git_out(&["rev-parse", &format!("{m}^1")]);
        ambient.extend(
            name_set(p1.trim(), m)
                .into_iter()
                .filter(|n| n.starts_with("kernel/src/")),
        );
    }
    for f in &want_ks {
        assert!(
            ambient.contains(f),
            "{f} difference not attributable to a disclosed ambient merge"
        );
        assert_eq!(
            blob_at(CORR_MERGE, f),
            blob_at(FIRST_PARENT, f),
            "{f} merge blob differs from its first-parent blob"
        );
    }

    // Every other delta file is a records surface: junctions, docs,
    // kernel/tests pins, kernel/logs evidence.
    for n in name_set(LANE_TIP, CORR_MERGE) {
        assert!(
            n.starts_with("kernel/src/")
                || n.starts_with("kernel/tests/")
                || n.starts_with("kernel/logs/")
                || n.starts_with("docs/")
                || n == GITIGNORE
                || n == TRACK_U,
            "undisclosed merge-window surface: {n}"
        );
    }
}

#[test]
fn union_junctions_byte_honest() {
    // Junctions drop zero content lines.
    for p in [GITIGNORE, TRACK_U, LIB_RS] {
        let minus = minus_lines(LANE_TIP, CORR_MERGE, p);
        assert!(minus.is_empty(), "{p} union dropped {} lines", minus.len());
    }

    // The ledger's only removals are the four re-resolved `| F-` rows
    // (F-VR-5/6/7 ambient MERGED flips + the F-LSR-REV-1 MERGED flip
    // this merge disclosed) plus blank separators.
    for m in minus_lines(LANE_TIP, CORR_MERGE, AUDIT_FINDINGS) {
        assert!(
            m.trim().is_empty() || m.starts_with("| F-"),
            "ledger removed a non-finding line: {m}"
        );
    }

    // R0_14 removals are confined to the fused census-cell rows: the
    // four lines it drops (cap/, vm/, top-level, **total**) all carry
    // digit cells and `| `-cell shape.
    for m in minus_lines(LANE_TIP, CORR_MERGE, R0_14) {
        assert!(
            m.contains('|') && m.chars().any(|c| c.is_ascii_digit()),
            "R0_14 removed a non-census line: {m}"
        );
    }

    // Corr pin removals == exactly the disclosed classes: the
    // POSITIONAL cap literal 20_639, the OPEN-only ledger want, and
    // its four live census cells (1_235/1_449/1_492/174_754).
    let corr_allowed = ["20_639", "| OPEN |", "1_235", "1_449", "1_492", "174_754"];
    for m in minus_lines(LANE_TIP, CORR_MERGE, CORR_PIN) {
        assert!(
            corr_allowed.iter().any(|t| m.contains(t)),
            "corr pin removed an undisclosed line: {m}"
        );
    }

    // Every OTHER kernel/tests pin in the window drops only census
    // literals, Re-aim-tagged lines, healed-evidence needles, the
    // OPEN/MERGED want classes, `| F-` rows, doc-cell literals, or
    // punctuation -- no content rewrites.
    for n in name_set(LANE_TIP, CORR_MERGE) {
        if !n.starts_with("kernel/tests/r01a-host/src/") || n == CORR_PIN || n == LIB_RS {
            continue;
        }
        for m in minus_lines(LANE_TIP, CORR_MERGE, &n) {
            let t = m.trim();
            let punctuation = t
                .chars()
                .all(|c| matches!(c, ')' | ';' | '(' | '{' | '}' | ','));
            let disclosed = [
                "Re-aim",
                "| F-",
                "OPEN",
                "MERGED",
                "assert",
                "mine",
                "->",
                "| ",
                "want",
                "inject_dest",
                "pending_dest",
                "reg_write",
                "alloc",
                "bump",
                "obs.contains",
                "cell in",
            ];
            assert!(
                punctuation
                    || t.is_empty()
                    || m.chars().any(|c| c.is_ascii_digit())
                    || t.starts_with("//")
                    || disclosed.iter().any(|d| m.contains(d)),
                "{n} removed an undisclosed line: {m}"
            );
        }
    }
}

#[test]
fn lsr_rev1_heal_positional_cells_rederived() {
    // The F-LSR-REV-1 heal, re-derived at the merged tip: every one
    // of the four strict-parsed cluster rows leads its LoC cell with
    // a bare number that equals the live cluster recount.
    let doc = read_anchor(R0_14);
    for (name, rel, lit) in POSITIONAL {
        let row = cluster_row(&doc, name);
        let cell = loc_cell_strict(row)
            .unwrap_or_else(|e| panic!("R0_14 `{name}/` nth(3) cell not bare-first at tip: {e}"));
        assert_eq!(
            cell, lit,
            "R0_14 `{name}/` cell literal drifted from the disclosed value"
        );
        assert_eq!(
            cell as usize,
            dir_loc(rel),
            "R0_14 `{name}/` cell != live {rel} recount"
        );
        // Provenance rides a LATER cell (bare-first form): the LoC
        // cell itself carries no `<!--` opener.
        assert!(
            !row.split('|').nth(3).unwrap().contains("<!--"),
            "R0_14 `{name}/` LoC cell is comment-first again"
        );
    }

    // The contract note sits in the section-3 preface, documenting
    // the bare-first positional-cell form and the panic class.
    assert!(doc.contains("<!-- Positional-cell contract (corr-w25-lsr-rev1, F-LSR-REV-1):"));
    assert!(doc.contains("`row.split('|').nth(3)` -> bare u64"));
    assert!(doc.contains("panics the"));

    // The healed rows carry BOTH provenance tags in later cells: the
    // lane heal on syscall/ and the integrator re-aim on cap/.
    assert!(cluster_row(&doc, "syscall")
        .contains("Re-aim (corr-w25-lsr-rev1): positional-cell contract restored"));
    assert!(cluster_row(&doc, "cap")
        .contains("Re-aim (merge-corr-w25-lsr-rev1): LoC cell 20,639 -> 20,658"));
    assert!(cluster_row(&doc, "cap").contains("bare-first form kept"));

    // The regression was REAL at the first parent: cap/ and syscall/
    // were comment-first there (the parse both pins run fails), while
    // loader/ and component/ still parsed bare.
    let doc_p1 = show_at(FIRST_PARENT, R0_14);
    assert!(
        loc_cell_strict(cluster_row(&doc_p1, "cap")).is_err(),
        "cap/ at P1 must be comment-first (the regression)"
    );
    assert!(
        loc_cell_strict(cluster_row(&doc_p1, "syscall")).is_err(),
        "syscall/ at P1 must be comment-first (the regression)"
    );
    for name in ["loader", "component"] {
        assert!(
            loc_cell_strict(cluster_row(&doc_p1, name)).is_ok(),
            "{name}/ at P1 unexpectedly comment-first"
        );
    }

    // At the lane tip all four cells already parsed bare -- the lane
    // healed the FORM; the merge only re-aimed cap/'s literal.
    let doc_lane = show_at(LANE_TIP, R0_14);
    for (name, _, _) in POSITIONAL {
        assert!(
            loc_cell_strict(cluster_row(&doc_lane, name)).is_ok(),
            "{name}/ at lane tip must be bare-first"
        );
    }
    assert_eq!(
        loc_cell_strict(cluster_row(&doc_lane, "cap")).unwrap(),
        20_639,
        "lane-tip cap/ cell must be the pre-integrator literal"
    );

    // The merged doc carries exactly ONE `| `cap/`` row -- the
    // duplicated comment-first row the naive union would have kept is
    // spliced away as disclosed.
    let doc_merge = show_at(CORR_MERGE, R0_14);
    assert_eq!(
        doc_merge
            .lines()
            .filter(|l| l.starts_with("| `cap/`"))
            .count(),
        1,
        "merged doc must splice the cap/ row to exactly one"
    );
    assert_eq!(
        loc_cell_strict(cluster_row(&doc_merge, "cap")).unwrap(),
        20_658,
        "merge cap/ cell must be the integrator re-aim, bare-first"
    );
}

#[test]
fn review_doc_addendum_closes_row() {
    // The review doc's corrective addendum is present and closes the
    // finding.
    let doc = read_anchor(REVIEW_DOC);
    let add = pos(&doc, "## Corrective addendum (corr-w25-lsr-rev1)");
    let tail = &doc[add..];
    assert!(
        tail.lines()
            .any(|l| l.contains("F-LSR-REV-1") && l.contains("CLOSED")),
        "addendum row for F-LSR-REV-1 not CLOSED"
    );
    // The lane-tip->merge review-doc delta is append-only.
    let minus = minus_lines(LANE_TIP, CORR_MERGE, REVIEW_DOC);
    assert!(
        minus.iter().all(|m| m.trim().is_empty()),
        "review doc union dropped content"
    );
    // The corr doc lands byte-identical at merge.
    assert_eq!(blob_at(LANE_TIP, CORR_DOC), blob_at(CORR_MERGE, CORR_DOC));
}

#[test]
fn defect_flips_via_real_literals() {
    // Both defect pins stand verbatim -- their strict-parse machinery
    // is untouched; the flip to green happens on real literals in the
    // healed doc.
    let w5sn = read_anchor(W5SN_PIN);
    assert!(w5sn.contains("fn defect_n_w5sn_rev1_r014_cluster_census"));
    assert!(w5sn.contains("row.split('|')"));
    assert!(w5sn.contains(".nth(3)"));
    let lsr = read_anchor(LSRREV1_PIN);
    assert!(lsr.contains("fn defect_n_lsrrev1_r014_positional_cells_regressed"));
    assert!(lsr.contains("fn loc_cell_strict"));

    // The literals the two pins parse are REAL at tip: all four
    // strict parses resolve to the disclosed live recounts (proved
    // in lsr_rev1_heal_positional_cells_rederived; re-derived here
    // through the pins' own nth(3) convention).
    let doc = read_anchor(R0_14);
    for (name, rel, lit) in POSITIONAL {
        let cell: u64 = cluster_row(&doc, name)
            .split('|')
            .nth(3)
            .expect("cluster row loc cell")
            .trim()
            .replace(',', "")
            .parse()
            .expect("w5sn loc_cell parse must succeed at tip");
        assert_eq!(cell, lit, "{name}/ strict parse != disclosed literal");
        assert_eq!(cell as usize, dir_loc(rel), "{name}/ != live recount");
    }

    // The corr pin's re-derivation fns stand at tip.
    let cpin = read_anchor(CORR_PIN);
    for f in [
        "fn healed_literal_rederivation",
        "fn bare_cell_contract_form",
        "fn live_census_cells",
    ] {
        assert!(cpin.contains(f), "corr pin missing {f}");
    }

    // Every integrator edit on the corr pin carries the merge's own
    // Re-aim provenance: each plus line in the lane-tip->merge window
    // is tagged `Re-aim (merge-corr-w25-lsr-rev1)`.
    let plus = plus_lines(LANE_TIP, CORR_MERGE, CORR_PIN);
    assert!(!plus.is_empty());
    for l in &plus {
        let code = !l.trim_start().starts_with("//") && !l.trim().is_empty();
        if code {
            assert!(
                l.contains("Re-aim (merge-corr-w25-lsr-rev1)"),
                "untagged integrator corr-pin edit: {l}"
            );
        }
    }

    // The ledger's F-LSR-REV-1 row is stamped by the corr lane and
    // MERGED by the integrator.
    let ledger = read_anchor(AUDIT_FINDINGS);
    assert!(
        ledger.lines().any(|l| l.starts_with("| F-LSR-REV-1 |")
            && l.contains("corr-w25-lsr-rev1")
            && l.contains("| MERGED |")),
        "ledger F-LSR-REV-1 row not stamped MERGED"
    );
}

#[test]
fn integrator_edits_disclosed_and_census_honest() {
    // Re-measure the census AT THE MERGE (not at tip): TRACK-U
    // `| ` rows 1_237, lib.rs `pub mod ` decls 1_451, `fn defect_`
    // sites 1_497, kernel/src dir_loc 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */.
    let tu = show_at(CORR_MERGE, TRACK_U);
    assert_eq!(
        tu.lines().filter(|l| l.starts_with("| ")).count(),
        1_237,
        "merge-time TRACK-U rows"
    );
    let lib = show_at(CORR_MERGE, LIB_RS);
    assert_eq!(
        lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
        1_451,
        "merge-time decls"
    );
    let sites: usize = {
        let names = git_out(&[
            "ls-tree",
            "-r",
            "--name-only",
            CORR_MERGE,
            "--",
            "kernel/tests/r01a-host/src",
        ]);
        names
            .lines()
            .filter(|n| n.ends_with(".rs"))
            .map(|n| show_at(CORR_MERGE, n).matches("fn defect_").count())
            .sum()
    };
    assert_eq!(sites, 1_497, "merge-time defect sites");
    assert_eq!(
        dir_loc_at(CORR_MERGE, "kernel/src"),
        174_805,
        "merge-time dir_loc"
    );

    // R0_14 cells at merge recount true against the merge tree:
    // cap/ 20,658, vm/ 389, top-level 8,296, total 174,805, and the
    // four positional cells bare-first.
    let r0 = show_at(CORR_MERGE, R0_14);
    for (name, rel, lit) in POSITIONAL {
        // Re-aim (merge-corr-w25-ld2-bootinfo): loader lit at the frozen
        // merge rev stays 1_190; the live-tuple re-aim only covers tip.
        let merge_lit = if name == "loader" { 1_190 } else { lit };
        let row = cluster_row(&r0, name);
        assert_eq!(
            loc_cell_strict(row).unwrap(),
            merge_lit,
            "merge-time `{name}/` cell not bare-first"
        );
        assert_eq!(
            dir_loc_at(CORR_MERGE, rel),
            merge_lit as usize,
            "merge-time `{name}/` cell != merge-tree recount"
        );
    }
    assert_eq!(
        dir_loc_at(CORR_MERGE, "kernel/src/vm"),
        389,
        "merge-time vm/ recount"
    );
    assert!(r0.contains("| `vm/` | 1 | 389 |"), "merge-time vm/ cell");
    let top: usize = {
        let names = git_out(&["ls-tree", "--name-only", CORR_MERGE, "kernel/src/"]);
        names
            .lines()
            .filter(|n| n.ends_with(".rs"))
            .map(|n| wc_loc(&show_at(CORR_MERGE, n)))
            .sum()
    };
    assert_eq!(top, 8_296, "merge-time top-level recount");
    assert!(r0.contains("**174,805**"), "merge-time total cell");

    // The integrator's disclosed edits on the corr pin all landed:
    // POSITIONAL cap literal 20_639 -> 20_658, the OPEN want relaxed
    // to OPEN-or-MERGED, and the four census cells re-aimed to the
    // merge-time values.
    let cpin = show_at(CORR_MERGE, CORR_PIN);
    assert!(cpin.contains("(\"cap\", \"kernel/src/cap\", 20_658)"));
    assert!(cpin.contains("row.contains(\"| OPEN |\")"));
    assert!(cpin.contains("row.contains(\"| MERGED |\")"));
    assert!(cpin.contains("1_237"));
    assert!(cpin.contains("1_451"));
    assert!(cpin.contains("1_497"));
    assert!(cpin.contains("174_805"));
    // And the pre-merge literals were what the lane tip carried.
    let cpin_lane = show_at(LANE_TIP, CORR_PIN);
    assert!(cpin_lane.contains("(\"cap\", \"kernel/src/cap\", 20_639)"));
    assert!(!cpin_lane.contains("row.contains(\"| MERGED |\")"));
}

#[test]
fn merge_to_tip_janitorial_disclosed() {
    // The merge->tip window is the ambient rev-corr-vcpu-lifecycle-
    // order lane merge: every touched file is a records surface and
    // the only pin edits are the ambient lane's Re-aim-tagged census
    // re-aims on the two lsr pins.
    for n in name_set(CORR_MERGE, MERGED_TIP) {
        assert!(
            n.starts_with("kernel/tests/")
                || n.starts_with("kernel/logs/")
                || n.starts_with("docs/")
                || n == GITIGNORE
                || n == TRACK_U,
            "undisclosed merge->tip surface: {n}"
        );
    }
    for f in [CORR_PIN, LSRREV1_PIN] {
        for l in plus_lines(CORR_MERGE, MERGED_TIP, f) {
            let code = !l.trim_start().starts_with("//") && !l.trim().is_empty();
            if code {
                assert!(
                    l.contains("Re-aim ("),
                    "{f} merge->tip edit lacks Re-aim provenance: {l}"
                );
            }
        }
    }

    // Marker scan: no conflict-marker line survives anywhere in the
    // lane-tip->merge window or the merge->tip window.
    for (a, b) in [(LANE_TIP, CORR_MERGE), (CORR_MERGE, MERGED_TIP)] {
        for n in name_set(a, b) {
            let body = show_at(b, &n);
            for l in body.lines() {
                assert!(
                    !(l.starts_with("<<<<<<<")
                        || l.starts_with(">>>>>>>")
                        || l.starts_with("|||||||")),
                    "conflict marker in {n}: {l}"
                );
            }
        }
    }
}

#[test]
fn ambient_reds_predate_window() {
    // The w5sn space.rs-drift reds are ambient: space.rs is
    // byte-identical at the first parent, the merge, and the tip, so
    // whatever those asserts check was already true before the
    // reviewed merge and stays true after it.
    assert_eq!(
        blob_at(FIRST_PARENT, SPACE_RS),
        blob_at(CORR_MERGE, SPACE_RS)
    );
    assert_eq!(blob_at(CORR_MERGE, SPACE_RS), blob_at(MERGED_TIP, SPACE_RS));

    // The duplicated `| audit-vm-runloop |` ROWS seat is ambient:
    // two copies already at the merge (introduced by the ambient
    // janitorial, not this window's records edits to it).
    let lib_merge = show_at(CORR_MERGE, LIB_RS);
    assert_eq!(
        lib_merge.matches("\"| audit-vm-runloop |\"").count(),
        2,
        "the dup audit-vm-runloop ROWS seat is ambient at merge"
    );
    let lib_tip = read_anchor(LIB_RS);
    assert_eq!(
        lib_tip.matches("\"| audit-vm-runloop |\"").count(),
        2,
        "the dup seat stays ambient at tip -- not this lane's to fix"
    );

    // The stale conflict markers inside docs/tracku/reviews/
    // w25-fchmodat2.md are ambient pre-existing damage: the blob is
    // identical at merge-base and tip, and the file is untouched in
    // both windows.
    assert_eq!(
        blob_at(MERGE_BASE, MARKER_DOC),
        blob_at(MERGED_TIP, MARKER_DOC),
        "the ambient marker doc drifted across the window"
    );
    for (a, b) in [(LANE_TIP, CORR_MERGE), (CORR_MERGE, MERGED_TIP)] {
        assert!(
            !name_set(a, b).contains(&MARKER_DOC.to_string()),
            "the ambient marker doc must not be touched by either window"
        );
    }
    // And the markers it documents really are line-initial inside it
    // (recorded as ambient, never fixed).
    let mdoc = read_anchor(MARKER_DOC);
    assert!(mdoc
        .lines()
        .any(|l| l.starts_with("<<<<<<<") || l.starts_with(">>>>>>>")));
}

#[test]
fn census_cells_live() {
    // Live census at the lane head: rows 1_239 (base 1_238 + my END
    // row), decls 1_453 (base 1_452 + my END decl), defect sites
    // 1_506 + my own `fn defect_` occurrences, dir_loc 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */.
    let tu = read_anchor(TRACK_U);
    assert_eq!(
        tu.lines().filter(|l| l.starts_with("| ")).count(),
        1_249, /* Re-aim (merge-corr-w25-io-irte): +1 row */
        /* Re-aim (merge-corr-w25-ld2-bootinfo): +1 row */ /* Re-aim (merge-w25-audit-sched): +1 END row */
        /* Re-aim (merge-rev-corr-u31-rev1): +1 END row */ /* Re-aim (merge-w25-audit-iommu): +1 END row */ /* Re-aim (merge-w25-audit-loader): +1 END row */ /* Re-aim (merge-corr-w25-u31-rev1): +1 END row */ /* Re-aim (merge-rev-corr-lsr-rev1): +3 rows (own + 2 newer lanes) */ /* Re-aim (rev-corr-lsr-rev1): +1 lane END row since pin-point */
        "TRACK-U `| ` row census drifted"
    );
    let lib = read_anchor(LIB_RS);
    assert_eq!(
        lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
        1_463, /* Re-aim (merge-corr-w25-io-irte): +1 decl */
        /* Re-aim (merge-corr-w25-ld2-bootinfo): +1 decl */ /* Re-aim (merge-w25-audit-sched): +1 END decl */
        /* Re-aim (merge-rev-corr-u31-rev1): +1 END decl */ /* Re-aim (merge-w25-audit-iommu): +1 END decl */ /* Re-aim (merge-w25-audit-loader): +1 END decl */ /* Re-aim (merge-corr-w25-u31-rev1): +1 END decl */ /* Re-aim (merge-rev-corr-lsr-rev1): +3 decls (own + 2 newer lanes) */ /* Re-aim (rev-corr-lsr-rev1): +1 lane END decl since pin-point */
        "pub mod decl census drifted"
    );
    let mine = read_anchor(PIN_RS).matches("fn defect_").count();
    let sites: usize = {
        let root = repo().join("kernel/tests/r01a-host/src");
        let mut s = 0usize;
        for e in std::fs::read_dir(&root).unwrap() {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "rs") {
                s += std::fs::read_to_string(&p)
                    .unwrap()
                    .matches("fn defect_")
                    .count();
            }
        }
        s
    };
    assert_eq!(
        sites,
        1_561 + mine,
        /* Re-aim (merge-w25-audit-sched): base 1_547 -> 1_561 (+14) */ /* Re-aim (merge-rev-corr-u31-rev1): base 1_538 -> 1_547 (+9) */ /* Re-aim (merge-w25-audit-iommu): base 1_531 -> 1_538 (+7) */ /* Re-aim (merge-w25-audit-loader): base 1_524 -> 1_531 (+7) */
        "defect_ site census drifted"
    ); /* Re-aim (merge-rev-corr-lsr-rev1): base 1_506 -> 1_524 (+18 sibling pin occurrences) */
    assert_eq!(
        dir_loc("kernel/src"),
        174_942,
        /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */
        "kernel/src dir_loc drifted"
    );
}

#[test]
fn window_diff_is_records_only() {
    // This lane's window (BASE..LANE_HEAD) is records-only: zero
    // kernel/src bytes, and every touched surface is a lane record.
    assert_ne!(LANE_HEAD, "LANE_HEAD_TOFREEZE", "freeze the head");
    let names = name_set(BASE, LANE_HEAD);
    assert!(!names.is_empty());
    for n in &names {
        assert!(
            !n.starts_with("kernel/src/"),
            "rev-corr lanes are RECORD-ONLY: {n}"
        );
        assert!(
            *n == PIN_RS
                || *n == REV_DOC
                || *n == SIDECAR
                || *n == GITIGNORE
                || *n == TRACK_U
                || *n == LIB_RS
                || *n == AUDIT_FINDINGS
                || n.starts_with("kernel/logs/rev-corr-lsr-rev1/"),
            "undisclosed lane surface: {n}"
        );
    }
}

#[test]
fn rev_corr_bookkeeping_and_ascii() {
    // MODS sorted seat: r_rev_corr_lsr_doccell < mine <
    // r_rev_corr_pmm_cdt.
    let lib = read_anchor(LIB_RS);
    let mods: Vec<&str> = lib
        .lines()
        .filter(|l| l.trim_start().starts_with('"'))
        .filter_map(|l| l.split('"').nth(1))
        .collect();
    let i = mods
        .iter()
        .position(|m| *m == "r_rev_corr_lsr_rev1")
        .expect("MODS seat");
    assert_eq!(mods[i - 1], "r_rev_corr_lsr_doccell");
    assert_eq!(mods[i + 1], "r_rev_corr_pmm_cdt");

    // ROWS pair-adjacent after the corr row.
    let rows: Vec<&str> = lib
        .lines()
        .filter(|l| l.contains("| "))
        .filter_map(|l| l.split('"').nth(1))
        .collect();
    let ri = rows
        .iter()
        .position(|r| *r == "| corr-w25-lsr-rev1 |")
        .expect("corr row seat");
    assert_eq!(
        rows[ri + 1],
        "| rev-corr-lsr-rev1 |",
        "rev-corr row must sit pair-adjacent after the corr row"
    );

    // The END decl carries the successor_admits lane comment and is
    // the file's last `pub mod`.
    let needle = "pub mod r_rev_corr_lsr_rev1;";
    let last_decl = lib.rfind(needle).expect("END decl missing");
    let after = &lib[last_decl + needle.len()..];
    assert!(
        /* Re-aim (merge-corr-w25-u31-rev1): newer decl admitted after mine */
        !after.contains("pub mod ")
            || after.contains("pub mod r_corr_w25_u31_rev1;")
            || after.contains("pub mod r_audit_sched;"), /* Re-aim (merge-w25-audit-sched): newer END decl */
        "another decl follows mine (unaccounted)"
    );
    let prior = &lib[..last_decl];
    assert!(
        prior[prior.rfind("// rev-corr-lsr-rev1").unwrap_or(0)..].contains("Decl at END"),
        "lane comment block missing"
    );

    // TRACK-U END row.
    let tu = read_anchor(TRACK_U);
    let tail = tu.lines().last().unwrap_or("");
    assert!(
        /* Re-aim (merge-corr-w25-u31-rev1): newer lane END row appended after mine */
        tail.starts_with("| rev-corr-lsr-rev1 |")
            || tail.starts_with("| corr-w25-u31-rev1 |")
            || tail.starts_with("| audit-w25-loader |")
            || tail.starts_with("| audit-iommu |")
            || tail.starts_with("| rev-corr-u31-rev1 |")
            || tail.starts_with("| audit-w25-sched |")
            || tail.starts_with("| corr-w25-ld2-bootinfo |")
            || tail.starts_with("| corr-w25-io-irte |"), /* Re-aim (merge-corr-w25-io-irte): newer lane END row */
        "TRACK-U END row"
    );
    assert!(
        tu.lines().any(|l| l.starts_with("| rev-corr-lsr-rev1 |")),
        "my END row missing"
    );

    // .gitignore negations: brace line + unbraced twins + sidecar.
    let gi = read_anchor(GITIGNORE);
    for needle in [
        "!kernel/logs/rev-corr-lsr-rev1/**/*.{log,txt}",
        "!kernel/logs/rev-corr-lsr-rev1/**/*.log",
        "!kernel/logs/rev-corr-lsr-rev1/**/*.txt",
        "!kernel/logs/solo-integration/rev-corr-lsr-rev1.cmd.txt",
    ] {
        assert!(gi.contains(needle), ".gitignore missing {needle}");
    }

    // The ledger carries a clean-records section for this lane (no
    // new | F- rows minted -- SOUND).
    let ledger = read_anchor(AUDIT_FINDINGS);
    let sec = pos(&ledger, "### rev-corr-lsr-rev1 findings");
    // Re-aim (merge-w25-audit-loader): bound the scan to this
    // section -- newer sections mint their own finding rows.
    let tail_full = &ledger[sec..];
    let end = tail_full[1..]
        .find("### ")
        .map(|i| i + 1)
        .unwrap_or(tail_full.len());
    let tail = &tail_full[..end];
    assert!(tail.contains("Clean-records note"));
    assert!(
        !tail.lines().any(|l| l.starts_with("| F-")),
        "a SOUND lane must not mint finding rows"
    );

    // The review doc carries the verdict.
    let doc = read_anchor(REV_DOC);
    assert!(doc.contains("VERDICT: SOUND"));

    // Sidecar exists.
    assert!(Path::new(&repo().join(SIDECAR)).exists(), "sidecar missing");

    // US-ASCII on the authored files.
    for f in [PIN_RS, REV_DOC, SIDECAR] {
        let t = read_anchor(f);
        assert!(t.is_ascii(), "{f} carries non-ASCII bytes");
    }
    // Line-level ASCII on the junction lines I added.
    for l in lib.lines().chain(tu.lines()) {
        if l.contains("rev-corr-lsr-rev1") {
            assert!(l.is_ascii(), "non-ASCII line: {l}");
        }
    }
}

#[test]
fn abi_freeze_gate_observed() {
    // The merge commit subject records the abi-freeze gate result;
    // records-only lanes do not re-open the ABI surface.
    let subject = git_out(&["log", "-1", "--format=%s", CORR_MERGE]);
    assert!(
        subject.contains("abi-freeze PASS"),
        "merge subject: {subject}"
    );
}
