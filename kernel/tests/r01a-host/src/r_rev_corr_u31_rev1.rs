//! r_rev_corr_u31_rev1 -- RECORD-ONLY hostile re-verification of the
//! corr-w25-u31-rev1 merge (PR #829, merge `18501d4b9`) onto
//! `wave1-integration`, reviewed at merged tip `18501d4b9`.
//!
//! Subject: the corr lane's heal of F-U31-REV-1 (the OPEN finding of
//! `docs/tracku/REV_CORR_VMX_RIP_ORDER.md`) -- a stale census cell:
//! `r_u31::u31_lib_end_and_recount`'s tuple loc cell read `174_753`
//! while the live newline-byte recipe measured 174,804 -- the
//! corr-w25-vcpu-lifecycle-order merge `0e082167d` grew kernel/src
//! +51 and its janitorial re-aim chain missed `r_u31.rs`, the first
//! miss in an unbroken five-merge re-aim chain. The corr lane re-
//! aimed the cell `174_753 -> 174_804` with `Re-aim
//! (corr-w25-u31-rev1)` provenance, kept the files/unsafe/asm cells
//! verbatim as re-derived honest negatives, flipped both armed
//! surfaces green via the real literal, and closed the finding via
//! an append-only review-doc addendum. The integrator then stamped
//! the ledger MERGED (dedupe of the single F-U31-REV-1 row),
//! re-aimed the corr pin's census cells + its OPEN want to
//! OPEN-or-MERGED, admitted the six sibling census pins + the two
//! END-successor hatches, and landed three ambient rev-corr records
//! merges in the lane-tip->merge window.
//!
//! Verified at merged tip `18501d4b9` (= this lane's base). This pin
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

const CORR_MERGE: &str = "18501d4b9bb220d09c57e853e5c64eb28348812a";

const FIRST_PARENT: &str = "d74f8b9ee4976f9831aaeec6f7aa95fbca9c96ad";

const LANE_TIP: &str = "2f6140f935ac68cac5f762fbc19e34a98fb3f242";

const MERGE_BASE: &str = "f2f7bed5a3c33a5122a74c3820024e61f80a621b";

const MERGED_TIP: &str = "18501d4b9bb220d09c57e853e5c64eb28348812a"; // merge == tip

// The three records-only ambient rev-corr merges that landed inside
// the lane-tip->merge window (all already on the first parent).
const PMM_FREEDOC_REV_MERGE: &str = "31f3150a87a8d55d34b6cbeae7febb0a55016bc1";
const SPACE_DOORS_REV_MERGE: &str = "a8940050c5e25242b6093ee74ecd889d9b3b3fdc";
const LSR_REV1_REV_MERGE: &str = "d74f8b9ee4976f9831aaeec6f7aa95fbca9c96ad"; // = FIRST_PARENT

const BASE: &str = "18501d4b9bb220d09c57e853e5c64eb28348812a";
const LANE_HEAD: &str = "c8c196e57954663d33eff38e1534143512535fa6";

const GITIGNORE: &str = ".gitignore";
const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
const AUDIT_FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
const REVIEW_DOC: &str = "docs/tracku/REV_CORR_VMX_RIP_ORDER.md";
const CORR_DOC: &str = "docs/tracku/CORR_W25_U31_REV1.md";
const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_u31_rev1.rs";
const REVIEWED_PIN: &str = "kernel/tests/r01a-host/src/r_rev_corr_vmx_rip_order.rs";
const U31_PIN: &str = "kernel/tests/r01a-host/src/r_u31.rs";
const PIN_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_u31_rev1.rs";
const REV_DOC: &str = "docs/tracku/REV_CORR_U31_REV1.md";
const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-u31-rev1.cmd.txt";
const CORR_SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-u31-rev1.cmd.txt";
const EVID_DIR: &str = "kernel/logs/rev-corr-u31-rev1";
const CORR_EVID: [&str; 4] = [
    "kernel/logs/corr-w25-u31-rev1/abi-freeze.txt",
    "kernel/logs/corr-w25-u31-rev1/fmt.txt",
    "kernel/logs/corr-w25-u31-rev1/rev-flip.txt",
    "kernel/logs/corr-w25-u31-rev1/suite.txt",
];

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

/// `wc -l`-equivalent line census over every .rs under dir in the
/// rev's tree (same convention as the dir_loc pin cells).
fn dir_loc_at(rev: &str, dir: &str) -> usize {
    let names = git_out(&["ls-tree", "-r", "--name-only", rev, "--", dir]);
    names
        .lines()
        .filter(|n| n.ends_with(".rs"))
        .map(|n| wc_loc(&show_at(rev, n)))
        .sum()
}

/// Newline-byte census over every .rs under dir in the rev's tree --
/// the `loc` leg of the u31 recipe (no unterminated bonus).
fn nl_loc_at(rev: &str, dir: &str) -> usize {
    let names = git_out(&["ls-tree", "-r", "--name-only", rev, "--", dir]);
    names
        .lines()
        .filter(|n| n.ends_with(".rs"))
        .map(|n| show_at(rev, n).matches('\n').count())
        .sum()
}

/// `wc -l` over every .rs under dir in the live worktree.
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

/// The full `u31_lib_end_and_recount` recipe at a rev:
/// (file count, newline loc, unsafe hits, asm! hits).
fn u31_recipe_at(rev: &str, dir: &str) -> (usize, usize, usize, usize) {
    let names = git_out(&["ls-tree", "-r", "--name-only", rev, "--", dir]);
    let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
    for n in names.lines().filter(|n| n.ends_with(".rs")) {
        files += 1;
        let t = show_at(rev, n);
        loc += t.matches('\n').count();
        unsafe_n += t.matches("unsafe {").count()
            + t.matches("unsafe fn").count()
            + t.matches("unsafe impl").count();
        asm_n += t.matches("asm!").count();
    }
    (files, loc, unsafe_n, asm_n)
}

fn pos(text: &str, needle: &str) -> usize {
    text.find(needle)
        .unwrap_or_else(|| panic!("missing needle: {needle}"))
}

/// Byte-offset of `needle` in `hay` (usize::MAX if absent) -- the
/// same `pos` the armed defect pin runs.
fn pos_max(hay: &str, needle: &str) -> usize {
    hay.find(needle).unwrap_or(usize::MAX)
}

/// The defect pin's own loc-cell extraction, verbatim: after the
/// `(files, loc, unsafe_n, asm_n)` needle, take the text past
/// `"250,"`, then the first digit/underscore run inside 600 chars,
/// parsed with `_` stripped.
fn armed_loc_cell(u31: &str) -> usize {
    let tuple = &u31[pos(&u31, "(files, loc, unsafe_n, asm_n)")..];
    let after = &tuple[pos(tuple, "250,") + 4..];
    let loc_txt: String = after
        .chars()
        .take(600)
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|&c| c.is_ascii_digit() || c == '_')
        .collect();
    loc_txt.replace('_', "").parse().expect("u31 loc cell")
}

/// `git grep -l <needle> <rev> -- <dir>` file list.
fn grep_ls(rev: &str, needle: &str, dir: &str) -> Vec<String> {
    git_out(&["grep", "-l", needle, rev, "--", dir])
        .lines()
        .map(|l| {
            l.split_once(':')
                .map(|(_, p)| p.to_string())
                .unwrap_or_else(|| l.to_string())
        })
        .collect()
}

/// First `assert_eq!` census literal after `prefix` (e.g. "rows, ")
/// in `src` -- digit/underscore run, parsed with `_` stripped.
fn census_literal(src: &str, prefix: &str) -> Option<usize> {
    let i = src.find(prefix)? + prefix.len();
    let txt: String = src[i..]
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|&c| c.is_ascii_digit() || c == '_')
        .collect();
    txt.replace('_', "").parse().ok()
}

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

    // The merge IS the integration tip (no janitorial window).
    assert_eq!(MERGED_TIP, CORR_MERGE);

    // First-parent->merge kernel/src numstat is EMPTY.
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

    // lane-tip->merge kernel/src delta is EMPTY too: the F-U31-REV-1
    // heal touches zero production bytes (the +51 lifecycle leg it
    // accounts for landed inside the lane's own ancestry).
    assert!(
        name_set(LANE_TIP, CORR_MERGE)
            .iter()
            .all(|n| !n.starts_with("kernel/src/")),
        "lane-tip->merge kernel/src delta must be empty"
    );

    // Every other window delta file is a records surface: junctions,
    // docs, kernel/tests pins, kernel/logs evidence.
    for n in name_set(LANE_TIP, CORR_MERGE) {
        assert!(
            n.starts_with("kernel/tests/")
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

    // The ledger's only removal is the single `| F-U31-REV-1 |` row
    // rewrite (assignee/status cells -> MERGED); the surviving row
    // count stays exactly one.
    let minus = minus_lines(LANE_TIP, CORR_MERGE, AUDIT_FINDINGS);
    assert_eq!(minus.len(), 1, "ledger removals: {minus:?}");
    assert!(
        minus.iter().all(|l| l.starts_with("| F-U31-REV-1 |")),
        "undisclosed ledger removal: {minus:?}"
    );
    for rev in [LANE_TIP, CORR_MERGE] {
        let rows = show_at(rev, AUDIT_FINDINGS)
            .lines()
            .filter(|l| l.starts_with("| F-U31-REV-1 |"))
            .count();
        assert_eq!(rows, 1, "{rev} F-U31-REV-1 row count");
    }
    // The window's only `+| F-` plus-line is the disclosed
    // F-U31-REV-1 rewrite (the minus's counterpart); no other
    // finding row is minted or dropped inside the window.
    let plus_f: Vec<String> = git_out(&["diff", LANE_TIP, CORR_MERGE, "--", AUDIT_FINDINGS])
        .lines()
        .filter(|l| l.starts_with("+| F-"))
        .map(|l| l.to_string())
        .collect();
    assert_eq!(plus_f.len(), 1, "unexpected minted rows: {plus_f:?}");
    assert!(plus_f[0].starts_with("+| F-U31-REV-1 |"));
}

#[test]
fn u31_rev1_heal_loc_cell_rederived() {
    // The healed tuple at the merge: parse its four pinned cells and
    // re-derive every leg live at the merge rev.
    let u31 = show_at(CORR_MERGE, U31_PIN);
    assert!(u31.contains("Re-aim (corr-w25-u31-rev1)"));
    let (files, loc, unsafe_n, asm_n) = u31_recipe_at(CORR_MERGE, "kernel/src");
    assert_eq!(files, 250, "u31 files recipe at merge");
    assert_eq!(loc, 174_804, "u31 nl_loc recipe at merge");
    assert_eq!(unsafe_n, 834, "u31 unsafe recipe at merge");
    assert_eq!(asm_n, 171, "u31 asm recipe at merge");

    // The tuple's pinned cells equal the recipe -- files/unsafe/asm
    // honest negatives re-derived live-true verbatim.
    let tuple = &u31[pos(&u31, "(files, loc, unsafe_n, asm_n)")..];
    assert!(tuple.contains("250,"));
    assert!(tuple.contains("174_804,"));
    assert!(tuple.contains("834,"));
    assert!(tuple.contains("171"));

    // The defect pin's own extraction lands on the healed cell.
    assert_eq!(armed_loc_cell(&u31), 174_804, "armed-parse loc cell");
    assert_eq!(armed_loc_cell(&u31), loc, "armed-parse == recipe");

    // The regression was real at the merge base: the cell read
    // `174_753` while the identical kernel/src measured 174,804.
    let u31_base = show_at(MERGE_BASE, U31_PIN);
    assert!(u31_base.contains("174_753,"));
    assert!(!u31_base.contains("Re-aim (corr-w25-u31-rev1)"));
    assert_eq!(
        nl_loc_at(MERGE_BASE, "kernel/src"),
        loc,
        "kernel/src identical base<->merge: the cell was stale by 51"
    );
    assert_eq!(
        dir_loc_at(MERGE_BASE, "kernel/src"),
        dir_loc_at(CORR_MERGE, "kernel/src")
    );
}

#[test]
fn armed_surfaces_flip_via_real_literal() {
    // Surface 1: the reviewed pin's armed defect fn parses the
    // healed cell through the real literal.
    let rev_pin = show_at(CORR_MERGE, REVIEWED_PIN);
    assert!(rev_pin.contains("fn defect_n_u31rev1_u31_loc_cell_stale"));
    let u31 = show_at(CORR_MERGE, U31_PIN);
    let cell = armed_loc_cell(&u31);
    assert_eq!(cell, nl_loc_at(CORR_MERGE, "kernel/src"));

    // Surface 2: the corr pin itself re-derives the tuple via the
    // live recipe -- its healed_literal machinery targets the same
    // armed_loc_cell needle and census cells were integrator
    // re-aimed to the live literals.
    let cpin = show_at(CORR_MERGE, CORR_PIN);
    assert!(cpin.contains("healed_literal_rederivation"));
    assert!(cpin.contains("1_243") && cpin.contains("1_457"));
    assert!(cpin.contains("Re-aim (merge-corr-w25-u31-rev1)"));
}

#[test]
fn review_doc_addendum_append_only() {
    let doc_m = show_at(CORR_MERGE, REVIEW_DOC);
    let doc_t = show_at(LANE_TIP, REVIEW_DOC);
    let doc_b = show_at(MERGE_BASE, REVIEW_DOC);

    // Frozen at the merge: the integrator did not touch the doc.
    assert_eq!(doc_m, doc_t, "review doc changed at merge");

    // Append-only: the merged doc is a byte-prefix of the pre-lane
    // doc plus the lane-authored corrective addendum.
    assert!(
        doc_m.starts_with(&doc_b),
        "review doc bytes above the addendum were rewritten"
    );
    let added = &doc_m[doc_b.len()..];
    assert!(added.contains("## Corrective addendum (corr-w25-u31-rev1)"));
    assert!(added.contains("| F-U31-REV-1 |"));
    assert!(added.contains("| CLOSED |"));
    // The frozen findings rows above the addendum keep their OPEN
    // text verbatim (the addendum carries the closure, per the
    // corrective-addendum contract).
}

#[test]
fn integrator_edits_disclosed() {
    // Ledger: one F-U31-REV-1 row, status MERGED, corr assignee.
    let ledger = show_at(CORR_MERGE, AUDIT_FINDINGS);
    let row = ledger
        .lines()
        .find(|l| l.starts_with("| F-U31-REV-1 |"))
        .expect("F-U31-REV-1 row");
    assert!(row.ends_with("| MERGED |"), "ledger row not MERGED");
    assert!(row.contains("| corr-w25-u31-rev1 |"), "assignee missing");
    let ledger_tip = show_at(LANE_TIP, AUDIT_FINDINGS);
    let tip_row = ledger_tip
        .lines()
        .find(|l| l.starts_with("| F-U31-REV-1 |"))
        .expect("tip row");
    assert!(tip_row.ends_with("| OPEN |"), "tip row status");

    // The corr pin's frozen-needle want relaxed OPEN-or-MERGED and
    // its census cells re-aimed to the live literals -- tagged.
    let cpin = show_at(CORR_MERGE, CORR_PIN);
    assert!(cpin.contains("Re-aim (merge-corr-w25-u31-rev1)"));
    let cpin_tip = show_at(LANE_TIP, CORR_PIN);
    assert!(cpin_tip.contains("1_240") && cpin_tip.contains("1_454"));

    // The reviewed pin's bookkeeping want relaxed to OPEN-or-MERGED
    // (the ledger tail needle `| OPEN |` alone no longer matches).
    let rev_pin = show_at(CORR_MERGE, REVIEWED_PIN);
    assert!(rev_pin.contains("Re-aim (merge-corr-w25-u31-rev1)"));
    assert!(rev_pin.contains("OPEN") && rev_pin.contains("MERGED"));

    // Sibling census pins re-aimed carry Re-aim tags (spot: the
    // lsr corr pin's cells at merge).
    let lsr = show_at(
        CORR_MERGE,
        "kernel/tests/r01a-host/src/r_corr_w25_lsr_rev1.rs",
    );
    assert!(lsr.contains("Re-aim (merge-corr-w25-u31-rev1)"));
}

#[test]
fn census_at_merge_exact() {
    // The suite census at the merge rev, re-derived from blobs.
    let tu = show_at(CORR_MERGE, TRACK_U);
    let rows = tu.lines().filter(|l| l.starts_with("| ")).count();
    assert_eq!(rows, 1_243, "TRACK-U rows at merge");
    let lib = show_at(CORR_MERGE, LIB_RS);
    let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
    assert_eq!(decls, 1_457, "lib.rs decls at merge");
    let names = git_out(&[
        "ls-tree",
        "-r",
        "--name-only",
        CORR_MERGE,
        "--",
        "kernel/tests/r01a-host/src",
    ]);
    let sites: usize = names
        .lines()
        .filter(|n| n.ends_with(".rs"))
        .map(|n| show_at(CORR_MERGE, n).matches("fn defect_").count())
        .sum();
    assert_eq!(sites, 1_532, "fn defect_ sites at merge");
    assert_eq!(dir_loc_at(CORR_MERGE, "kernel/src"), 174_805);
    assert_eq!(nl_loc_at(CORR_MERGE, "kernel/src"), 174_804);
}

#[test]
fn window_records_only_and_markers_clean() {
    // The lane-tip->merge window is the three ambient rev-corr
    // records merges -- each one's own P1->merge window is confined
    // to record surfaces as well.
    for m in [
        PMM_FREEDOC_REV_MERGE,
        SPACE_DOORS_REV_MERGE,
        LSR_REV1_REV_MERGE,
    ] {
        let p1 = git_out(&["rev-parse", &format!("{m}^1")]);
        for n in name_set(p1.trim(), m) {
            assert!(
                n.starts_with("kernel/tests/")
                    || n.starts_with("kernel/logs/")
                    || n.starts_with("docs/")
                    || n == GITIGNORE
                    || n == TRACK_U,
                "ambient merge {m} touched {n}"
            );
        }
    }
    // No unresolved conflict markers in any file the window touched.
    for n in name_set(LANE_TIP, CORR_MERGE) {
        let blob = show_at(CORR_MERGE, &n);
        for l in blob.lines() {
            assert!(
                !l.starts_with("<<<<<<<") && !l.starts_with(">>>>>>>") && !l.starts_with("======="),
                "conflict marker in {n}: {l}"
            );
        }
    }
}

#[test]
fn ambient_census_reds_predate_window() {
    // Every census-literal pin still stale at the merge was stale
    // identically at the merge base -- the window introduced no new
    // ambient red. Walk every pin file carrying a rows/decls census
    // assert and compare its literal across base<->merge.
    let mut stale_files = grep_ls(CORR_MERGE, "census", "kernel/tests/r01a-host/src");
    stale_files.extend(grep_ls(
        CORR_MERGE,
        "decls, 1_",
        "kernel/tests/r01a-host/src",
    ));
    stale_files.sort();
    stale_files.dedup();
    assert!(!stale_files.is_empty());
    for f in stale_files {
        // Files authored inside the window (e.g. the corr pin
        // itself) cannot have an inherited red -- skip.
        let present_at_base = git(&["cat-file", "-e", &format!("{MERGE_BASE}:{f}")])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if !present_at_base {
            continue;
        }
        let at_merge = show_at(CORR_MERGE, &f);
        // `sites, ` literals carry a per-pin `+ mine` tail that the
        // merge legitimately re-aims in-window; the rows/decls cells
        // are the uniform census surface.
        for prefix in ["rows, ", "decls, "] {
            if let Some(lit) = census_literal(&at_merge, prefix) {
                let live = match prefix {
                    "rows, " => 1_243usize,
                    _ => 1_457usize,
                };
                if lit != live {
                    let at_base = show_at(MERGE_BASE, &f);
                    assert!(
                        census_literal(&at_base, prefix) == Some(lit),
                        "{f} {prefix}{lit} red introduced inside the window"
                    );
                }
            }
        }
    }
}

#[test]
fn corr_lane_records_present() {
    // Corr doc carries the heal identity.
    let doc = show_at(CORR_MERGE, CORR_DOC);
    assert!(doc.contains("corrective leg closing F-U31-REV-1"));
    assert!(doc.contains("174_804"));
    // Sidecar carries the command record.
    let sc = show_at(CORR_MERGE, CORR_SIDECAR);
    assert!(sc.contains("corr-w25-u31-rev1") && sc.contains("F-U31-REV-1"));
    // Evidence logs exist at the merge.
    for f in CORR_EVID {
        let b = blob_at(CORR_MERGE, f);
        assert!(!b.is_empty(), "{f} missing at merge");
    }
    // TRACK-U +1 END row.
    let tu = show_at(CORR_MERGE, TRACK_U);
    assert!(
        tu.lines().any(|l| l.starts_with("| corr-w25-u31-rev1 |")),
        "corr END row missing"
    );
}

#[test]
fn defect_n_u31r1rev_sidecar_sibling_census_claim() {
    // ARMED -- red until a corrective heals the corr sidecar text.
    // The sidecar's ambient-reds section attributes
    // `live_census_cells` (each carrying the identical census
    // literals) to `r_corr_w25_timerfd` / `r_corr_w25_udp_datagram`;
    // neither module carries that fn nor any census literal at any
    // rev in the window -- a checkable false attribution.
    for rev in [CORR_MERGE, LANE_TIP] {
        for f in [
            "kernel/tests/r01a-host/src/r_corr_w25_timerfd.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_udp_datagram.rs",
        ] {
            let src = show_at(rev, f);
            assert!(
                !src.contains("live_census_cells") && !src.contains("census, 1_"),
                "{f} unexpectedly carries census cells at {rev}"
            );
        }
    }
    let sc = show_at(CORR_MERGE, CORR_SIDECAR);
    assert!(
        !sc.contains("r_corr_w25_udp_datagram live_census_cells"),
        "F-U31R1-REV-1: sidecar attributes live_census_cells to modules that lack it"
    );
}

#[test]
fn defect_n_u31r1rev_attrib_split_swapped() {
    // ARMED -- red until a corrective heals the swapped per-file
    // attribution on the lane-authored surfaces. The records carry
    // "+51 (cap/space.rs +19, vm.rs +26, vm/guest_apic_runtime.rs
    // +6)"; the true merge deltas are vm.rs +6 (numstat +7/-1;
    // 4,705 -> 4,711 nl and wc-l) and guest_apic_runtime.rs +26
    // (numstat +29/-3; 363 -> 389). Seeded verbatim by the frozen
    // F-U31-REV-1 finding text; propagated into the corr doc,
    // sidecar x2, TRACK-U row, r_u31.rs Re-aim comment, corrective
    // addendum and the corr pin doc comment. The healable authored
    // surfaces must not carry the swapped split; the verbatim-frozen
    // carriers (TRACK-U row, ledger row, addendum) are disclosed
    // ambient.
    let swap_needles = ["vm.rs +26", "+26, vm/guest_apic_runtime.rs +6"];
    for f in [CORR_DOC, CORR_SIDECAR, CORR_PIN, U31_PIN] {
        let t = show_at(CORR_MERGE, f);
        for n in swap_needles {
            assert!(
                !t.contains(n),
                "F-U31R1-REV-2: {f} carries the swapped split ({n})"
            );
        }
    }
    // Frozen carriers verified present-but-ambient (attribution
    // disclosure for the closing corrective).
    assert!(show_at(CORR_MERGE, TRACK_U).contains("vm.rs +26"));
    assert!(show_at(CORR_MERGE, AUDIT_FINDINGS).contains("vm.rs +26"));
    assert!(show_at(CORR_MERGE, REVIEW_DOC).contains("vm.rs +26"));
}

#[test]
fn defect_n_u31r1rev_lsr_cite_stale() {
    // ARMED -- red until a corrective heals the corr doc's stale
    // literal cite. The doc's ambient-reds example cites
    // `r_corr_w25_lsr_rev1::live_census_cells` "at rows 1_235 /
    // decls 1_449"; at the lane fork the pin's cells read
    // 1_239 / 1_453 (live-true, GREEN at base), not the cited
    // literals.
    let doc = show_at(CORR_MERGE, CORR_DOC);
    assert!(
        !doc.contains("1_235 / decls 1_449"),
        "F-U31R1-REV-3: corr doc cites lsr_rev1 census cells that no rev in the window carried"
    );
    // Disclosure leg: the pin's actual fork-time cells.
    let lsr = show_at(
        MERGE_BASE,
        "kernel/tests/r01a-host/src/r_corr_w25_lsr_rev1.rs",
    );
    assert!(lsr.contains("1_239") && lsr.contains("1_453"));
}

#[test]
fn census_cells_live() {
    // This lane's own census cells at tip: TRACK-U rows 1,243+1
    // (my END row), lib.rs decls 1,457+1 (my decl), fn defect_
    // sites 1,532 + my file's occurrences, kernel/src dir_loc
    // unchanged (records-only lane).
    let tu = read_anchor(TRACK_U);
    let rows = tu.lines().filter(|l| l.starts_with("| ")).count();
    assert_eq!(
        rows, 1_249, /* Re-aim (merge-corr-w25-io-irte): +1 row */
        /* Re-aim (merge-corr-w25-ld2-bootinfo): +1 row */
        /* Re-aim (merge-w25-audit-sched): +1 newer row */
        "TRACK-U row census drifted"
    ); /* Re-aim (merge-rev-corr-u31-rev1): 1_244 -> 1_246 (+2 newer rows) */
    /* Re-aim (rev-corr-u31-rev1): +1 lane END row */
    let lib = read_anchor(LIB_RS);
    let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
    assert_eq!(
        decls, 1_463, /* Re-aim (merge-corr-w25-io-irte): +1 decl */
        /* Re-aim (merge-corr-w25-ld2-bootinfo): +1 decl */
        /* Re-aim (merge-w25-audit-sched): +1 newer decl */
        "lib.rs decl census drifted"
    ); /* Re-aim (merge-rev-corr-u31-rev1): 1_458 -> 1_460 (+2 newer decls) */
    /* Re-aim (rev-corr-u31-rev1): +1 lane END decl */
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
    assert_eq!(sites, 1_560 + mine, "defect_ site census drifted"); /* Re-aim (merge-w25-audit-sched): base 1_546 -> 1_560 (+14) */
    /* Re-aim (merge-rev-corr-u31-rev1): base 1_532 -> 1_546 (+14 sibling pin occurrences) */
    /* Re-aim (rev-corr-u31-rev1): base 1_532 (+3 own armed pins +2 needle literals) */
    assert_eq!(
        dir_loc("kernel/src"),
        174_942,
        /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */
        "kernel/src dir_loc drifted"
    );
}

#[test]
fn window_diff_is_records_only() {
    // This lane's window (BASE..LANE_HEAD) is records-only: zero
    // kernel/src bytes, and every touched surface is a lane record.
    assert_ne!(LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT", "freeze the head");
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
                || n.starts_with(&format!("{EVID_DIR}/")),
            "undisclosed lane surface: {n}"
        );
    }
}

#[test]
fn rev_corr_bookkeeping_and_ascii() {
    // MODS sorted seat: r_rev_corr_space_doors < mine <
    // r_rev_corr_vcpu_lifecycle_order.
    let lib = read_anchor(LIB_RS);
    let mods: Vec<&str> = lib
        .lines()
        .filter(|l| l.trim_start().starts_with('"'))
        .filter_map(|l| l.split('"').nth(1))
        .collect();
    let i = mods
        .iter()
        .position(|m| *m == "r_rev_corr_u31_rev1")
        .expect("MODS seat");
    assert_eq!(mods[i - 1], "r_rev_corr_space_doors");
    assert_eq!(mods[i + 1], "r_rev_corr_vcpu_lifecycle_order");

    // ROWS pair-adjacent after the corr row.
    let rows: Vec<&str> = lib
        .lines()
        .filter(|l| l.contains("| "))
        .filter_map(|l| l.split('"').nth(1))
        .collect();
    let ri = rows
        .iter()
        .position(|r| *r == "| corr-w25-u31-rev1 |")
        .expect("corr row seat");
    assert_eq!(
        rows[ri + 1],
        "| rev-corr-u31-rev1 |",
        "rev-corr row must sit pair-adjacent after the corr row"
    );

    // The END decl carries the successor_admits lane comment and is
    // the file's last `pub mod`.
    let needle = "pub mod r_rev_corr_u31_rev1;";
    let last_decl = lib.rfind(needle).expect("END decl missing");
    let after = &lib[last_decl + needle.len()..];
    assert!(
        !after.contains("pub mod ") || after.contains("pub mod r_audit_sched;"), /* Re-aim (merge-w25-audit-sched): newer END decl follows mine */
        "another decl follows mine (unaccounted)"
    );
    let prior = &lib[..last_decl];
    assert!(
        prior[prior.rfind("// rev-corr-u31-rev1").unwrap_or(0)..].contains("Decl at END"),
        "lane comment block missing"
    );

    // TRACK-U END row.
    let tu = read_anchor(TRACK_U);
    let tail = tu.lines().last().unwrap_or("");
    assert!(
        tail.starts_with("| rev-corr-u31-rev1 |")
            || tail.starts_with("| audit-w25-sched |")
            || tail.starts_with("| corr-w25-ld2-bootinfo |")
            || tail.starts_with("| corr-w25-io-irte |"), /* Re-aim (merge-corr-w25-io-irte): newer lane END row */
        "TRACK-U END row"
    );

    // .gitignore negations: brace line + unbraced twins + sidecar.
    let gi = read_anchor(GITIGNORE);
    for needle in [
        "!kernel/logs/rev-corr-u31-rev1/**/*.{log,txt}",
        "!kernel/logs/rev-corr-u31-rev1/**/*.log",
        "!kernel/logs/rev-corr-u31-rev1/**/*.txt",
        "!kernel/logs/solo-integration/rev-corr-u31-rev1.cmd.txt",
    ] {
        assert!(gi.contains(needle), ".gitignore missing {needle}");
    }

    // The ledger carries this lane's findings section with the three
    // minted rows (status OPEN, fix lane pending).
    let ledger = read_anchor(AUDIT_FINDINGS);
    let sec = pos(&ledger, "### rev-corr-u31-rev1 findings");
    let tail = &ledger[sec..]; /* Re-aim (merge-w25-audit-sched): bound section scan to next ### */
    let end = tail[1..].find("### ").map(|i| i + 1).unwrap_or(tail.len());
    let tail = &tail[..end];
    for id in ["F-U31R1-REV-1", "F-U31R1-REV-2", "F-U31R1-REV-3"] {
        assert!(tail.contains(&format!("| {id} |")), "missing {id} row");
    }
    let f_rows = tail.lines().filter(|l| l.starts_with("| F-")).count();
    assert_eq!(f_rows, 3, "expected exactly 3 minted rows");
    for l in tail.lines().filter(|l| l.starts_with("| F-")) {
        assert!(l.contains("| n |"), "minted rows are (n) class: {l}");
        assert!(l.ends_with("| OPEN |"), "minted rows mint OPEN: {l}");
        assert!(l.contains("| fix lane pending |"), "assignee pending: {l}");
    }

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
        if l.contains("rev-corr-u31-rev1") {
            assert!(l.is_ascii(), "non-ASCII line: {l}");
        }
    }
}

#[test]
fn abi_freeze_gate_observed() {
    // The corr lane's abi-freeze receipt exists at the merge and the
    // review-doc addendum records the gate; the one ambient quirk
    // (the A-IPC5-1-ABSOLUTE-DEADLINE amendment marker) is the
    // documented byte-identical residual, not a new failure.
    let rec = show_at(CORR_MERGE, "kernel/logs/corr-w25-u31-rev1/abi-freeze.txt");
    assert!(rec.contains("PASS"), "corr abi-freeze receipt");
    let doc = show_at(CORR_MERGE, REVIEW_DOC);
    assert!(doc.contains("check-abi-freeze"), "addendum gate receipt");
    assert!(
        Path::new(&repo().join("tools/check-abi-freeze.sh")).exists(),
        "gate script missing"
    );
}
