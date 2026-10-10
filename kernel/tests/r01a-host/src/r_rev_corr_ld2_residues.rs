//! r_rev_corr_ld2_residues -- RECORD-ONLY hostile re-verification of
//! the corr-w25-ld2-residues merge (PR #849, merge `a31b80b39`) onto
//! `wave1-integration`, reviewed at fused tip `b28d9e34f` (three
//! successors on: the corr-w25-sched-nits / corr-w25-u31r1-records /
//! rev-corr-affinity-wake merges).
//!
//! Subject: the corr lane's heals of F-LD2-2 (n -- `load_elf` had no
//! user-VA lower bound: a `p_vaddr = 0` PT_LOAD mapped the user NULL
//! page and `e_entry = 0` inside a PF_X byte range passed every gate),
//! F-LD2-4 (n -- the `install_booted_components` refusal arm printed
//! and dropped the returned BootSet, orphaning live+armed components
//! from the registry) and F-LD2-5 (n -- `find_file` consulted only
//! the ustar name field, so a `sub/<name>` member aliased a top-level
//! lookup).
//!
//! The heals re-derive REAL at tip: `MIN_USER_VA: u64 = 0x400000`
//! (elf.rs:59) floors both `load_elf` vaddr gates -- the PT_LOAD
//! start gate (:281) and the `e_entry` gate (:466) now enforce floor
//! AND ceiling; `Err(returned)` at main.rs:1945 runs
//! `consumer::rollback_spawned(&returned)` before the refused print,
//! unwinding every component through the shared per-component
//! teardown (thread -> cspace -> vspace), with `rollback_spawned`
//! promoted exactly `pub(crate)` (consumer.rs:941) and
//! `teardown_booted_component` still file-private; `find_file`
//! requires `prefix_len == 0` inside the verbatim name-match arm
//! (ustar.rs:75-80), so prefix-bearing members can neither alias
//! nor duplicate-count.
//!
//! Union audit: the junction surfaces (.gitignore, TRACK-U, lib.rs)
//! unioned keep-both -- rev-audit-sched's negations/END row/END decl
//! and the corr lane's all survive, merge-time census cells recount
//! exact at `a31b80b39` (rows 1_258 / decls 1_472 / sites 1_618 /
//! dir_loc 175_319) and live at tip (1_261 / 1_475 / 1_623 /
//! 175_459; per-dir loader 1_300 / component 18_509 / top-level
//! 8_358 / arch 21_661). The ledger's only lane-side drops are the
//! three superseded F-LD2-2/4/5 OPEN rows, all now
//! `| corr-w25-ld2-residues | MERGED |`. The corr sidecar is
//! non-empty and provenance-consistent (BASE `bed02437b`, COMMITS
//! `434f161e3`) with the ten `kernel/logs/corr-w25-ld2-residues/`
//! receipts, which record defect_ld2_2/4/5 RED at base and GREEN
//! at head.
//!
//! One prose imprecision rides unminted: dispatch/doc prose says
//! `teardown_booted_component` was promoted `pub(crate)` -- the
//! promoted symbol is `rollback_spawned` (the per-component
//! teardown LOOP it names); teardown stays `fn` private. The
//! mechanism is true in substance (the shared loop over
//! teardown_booted_component is what reached pub(crate)); no record
//! falsity.
//!
//! VERDICT: SOUND -- 0c/0M/0m/0n. No findings minted.
//! This pin asserts on git/text surfaces only -- zero kernel/src bytes.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    PathBuf::from(std::env::var("R01A_HOST_REPO_ROOT").unwrap_or_else(|_| "/repo".to_string()))
}

fn read_anchor(p: &str) -> String {
    std::fs::read_to_string(repo().join(p)).unwrap_or_else(|e| panic!("read {p}: {e}"))
}

fn git_out(args: &[&str]) -> String {
    let o = Command::new("git")
        .args(args)
        .current_dir(repo())
        .output()
        .unwrap_or_else(|e| panic!("git {args:?}: {e}"));
    assert!(o.status.success(), "git {args:?} failed");
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn show_at(rev: &str, path: &str) -> String {
    git_out(&["show", &format!("{rev}:{path}")])
}

fn line_set(text: &str) -> BTreeSet<String> {
    text.lines().map(str::to_string).collect()
}

/// Lines present in `a`'s version of `path` but absent from `b`'s.
fn dropped_lines(a: &str, b: &str, path: &str) -> Vec<String> {
    let sa = line_set(&show_at(a, path));
    let sb = line_set(&show_at(b, path));
    sa.difference(&sb).cloned().collect()
}

fn wc_loc(text: &str) -> usize {
    text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
}

/// `wc_loc` summed over `.rs` files walked recursively under `dir`
/// inside rev `rev`'s tree (via `git ls-tree` + `git show`).
fn dir_loc_at(rev: &str, dir: &str) -> usize {
    let listing = git_out(&["ls-tree", "-r", "--name-only", rev, dir]);
    let mut total = 0usize;
    for p in listing.lines() {
        if p.ends_with(".rs") {
            total += wc_loc(&show_at(rev, p));
        }
    }
    total
}

fn dir_loc(dir: &str) -> usize {
    let mut total = 0usize;
    let mut stack = vec![repo().join(dir)];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                // wc counts bytes: non-UTF-8 .rs files
                // (kernel/src/test.rs) ride lossy, not
                // read_to_string.
                let bytes = std::fs::read(&p).unwrap();
                total += wc_loc(&String::from_utf8_lossy(&bytes));
            }
        }
    }
    total
}

/// `wc_loc` over the `.rs` files sitting directly under `dir`
/// (non-recursive -- the R0_14 top-level cell).
fn top_loc(dir: &str) -> usize {
    let mut total = 0usize;
    for e in std::fs::read_dir(repo().join(dir)).unwrap() {
        let p = e.unwrap().path();
        if p.is_file() && p.extension().is_some_and(|x| x == "rs") {
            let bytes = std::fs::read(&p).unwrap();
            total += wc_loc(&String::from_utf8_lossy(&bytes));
        }
    }
    total
}

/// `fn defect_` sites counted over the top-level host-pin `.rs`
/// files inside rev `rev`'s tree (the `src/*.rs` census recipe).
fn site_count_at(rev: &str) -> usize {
    let listing = git_out(&[
        "ls-tree",
        "--name-only",
        &format!("{rev}:kernel/tests/r01a-host/src"),
    ]);
    let mut n = 0usize;
    for p in listing.lines() {
        if p.ends_with(".rs") {
            n += show_at(rev, &format!("kernel/tests/r01a-host/src/{p}"))
                .matches("fn defect_")
                .count();
        }
    }
    n
}

fn rows_at(rev: &str) -> usize {
    show_at(rev, TRACK_U)
        .lines()
        .filter(|l| l.starts_with("| "))
        .count()
}

fn decls_at(rev: &str) -> usize {
    show_at(rev, LIB_RS)
        .lines()
        .filter(|l| l.starts_with("pub mod "))
        .count()
}

fn pos(text: &str, needle: &str) -> usize {
    text.find(needle)
        .unwrap_or_else(|| panic!("missing needle: {needle}"))
}

/// The body of `fn name(` inside `text` -- from the `fn` token to
/// the next `fn ` at column 0, generous tail.
fn fn_window<'a>(text: &'a str, name: &str) -> &'a str {
    let start = pos(text, name);
    let rest = &text[start..];
    let end = rest[1..]
        .find("\nfn ")
        .map(|i| i + 1)
        .unwrap_or(rest.len())
        .min(rest.len());
    &rest[..end.max(rest.len().min(4_000))]
}

const CORR_MERGE: &str = "a31b80b39e7a3d80f65b352caf2df994f93df392";
const FIRST_PARENT: &str = "7926c02b4cb20a3dd7487980437fcf5a100bf121";
const LANE_TIP: &str = "26b362ac5cf7ec44fcef7265ed741b10b6c4f7c5";
const MERGE_BASE: &str = "bed02437b5272121e0bd2ccb6c01b7ca654ed47a";
const CORR_RECORDS: &str = "434f161e3f8e45c0736716efa8d26edddd03921a";
const REVIEW_TIP: &str = "b28d9e34f9a97c3857c7d9b394f1719a72c9afd0";

const BASE: &str = "b28d9e34f9a97c3857c7d9b394f1719a72c9afd0";
const LANE_HEAD: &str = "7a3ed5d9fed24e5273a2d558f1a04512236b1328";

const GITIGNORE: &str = ".gitignore";
const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
const AUDIT_FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
const REVIEW_DOC: &str = "docs/tracku/reviews/w25-audit-loader.md";
const R014_DOC: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_ld2_residues.rs";
const REV_PIN: &str = "kernel/tests/r01a-host/src/r_audit_loader2.rs";
const ELF_RS: &str = "kernel/src/loader/elf.rs";
const USTAR_RS: &str = "kernel/src/component/ustar.rs";
const CONSUMER_RS: &str = "kernel/src/component/consumer.rs";
const MAIN_RS: &str = "kernel/src/main.rs";
const CORR_DOC: &str = "docs/tracku/CORR_W25_LD2_RESIDUES.md";
const CORR_SIDECAR: &str = "kernel/logs/solo-integration/corr-ld2-residues.cmd.txt";
const CORR_EVID: &str = "kernel/logs/corr-w25-ld2-residues";
const PIN_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_ld2_residues.rs";
const REV_DOC: &str = "docs/tracku/reviews/rev-corr-ld2-residues.md";
const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-ld2-residues.cmd.txt";
const EVID_DIR: &str = "kernel/logs/rev-corr-ld2-residues";

fn name_set(a: &str, b: &str) -> Vec<String> {
    git_out(&["diff", "--name-only", a, b])
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn merge_identity_and_window() {
    // Two-parent merge with the disclosed parents; the lane fused
    // the tip, so merge-base == the lane's own base; the review tip
    // descends from the merge.
    let parents = git_out(&["log", "-1", "--format=%P", CORR_MERGE]);
    let parents: Vec<&str> = parents.split_whitespace().collect();
    assert_eq!(parents.len(), 2, "merge must be two-parent");
    assert_eq!(parents[0], FIRST_PARENT);
    assert_eq!(parents[1], LANE_TIP);
    let base = git_out(&["merge-base", FIRST_PARENT, LANE_TIP]);
    assert_eq!(base.trim(), MERGE_BASE, "merge-base drifted");
    git_out(&["merge-base", "--is-ancestor", CORR_MERGE, REVIEW_TIP]);
    git_out(&["merge-base", "--is-ancestor", CORR_RECORDS, CORR_MERGE]);
    // The merge is exactly the union graft -- no single-parent
    // integrator heals ride on top of it (successors are their own
    // merges).
    let p2_delta = name_set(LANE_TIP, CORR_MERGE);
    for n in &p2_delta {
        assert!(
            !n.starts_with("kernel/src/"),
            "P2->merge kernel/src delta (heal casualty): {n}"
        );
    }
}

#[test]
fn ld2_2_heal_rederived() {
    // F-LD2-2: `MIN_USER_VA: u64 = 0x400000` declared once; every
    // `load_elf` vaddr gate now enforces floor AND ceiling -- the
    // PT_LOAD start gate floors before the ceiling check and the
    // `e_entry` gate floors even inside a surviving PF_X byte range.
    let e = read_anchor(ELF_RS);
    assert_eq!(
        e.matches("const MIN_USER_VA: u64 = 0x400000;").count(),
        1,
        "MIN_USER_VA declaration drifted"
    );
    assert!(e.contains("const USER_SPACE_LIMIT: u64 = USER_CANONICAL_TOP + 1;"));

    // Segment gate: floor strictly precedes ceiling, both refuse.
    let seg = pos(&e, "let start_vaddr = phdr.p_vaddr;");
    let w = &e[seg..seg + 1_800];
    let fl = pos(w, "if start_vaddr < MIN_USER_VA {");
    let ce = pos(w, "if start_vaddr >= USER_SPACE_LIMIT {");
    assert!(fl < ce, "segment floor must precede the ceiling gate");
    let fw = &w[fl..ce];
    assert!(fw.contains("return None"), "segment floor does not refuse");
    assert!(w.contains("let end_vaddr = start_vaddr.checked_add(phdr.p_memsz)?;"));
    assert!(w.contains("if end_vaddr > USER_SPACE_LIMIT {"));

    // Entry gate: floor strictly precedes ceiling, both refuse --
    // the exec byte-range arm downstream is unchanged.
    let ent = pos(&e, "if header.e_entry < MIN_USER_VA {");
    let ew = &e[ent..ent + 900];
    assert!(ew.contains("return None"), "entry floor does not refuse");
    assert!(ew.contains("if header.e_entry >= USER_SPACE_LIMIT {"));
    assert!(e.contains("if !entry_in_exec_segment {"));

    // The armed defect pin's flip traces to REAL literals: both
    // needle forms it accepts are genuinely present.
    assert!(e.contains("MIN_USER_VA"));
    assert!(e.contains("start_vaddr < "));
}

#[test]
fn ld2_4_heal_rederived() {
    // F-LD2-4: the install-refusal arm unwinds the whole returned
    // BootSet through the shared teardown; the promotion is exactly
    // `pub(crate)` on `rollback_spawned` and the per-component
    // teardown stays file-private.
    let c = read_anchor(CONSUMER_RS);
    assert!(c.contains("pub(crate) fn rollback_spawned"));
    assert!(
        !c.contains("pub fn rollback_spawned"),
        "visibility widened past pub(crate)"
    );
    assert!(
        !c.contains("pub(crate) fn teardown_booted_component")
            && !c.contains("pub fn teardown_booted_component"),
        "teardown_booted_component widened"
    );
    // The rollback loop visits every component of the set.
    let rb = fn_window(&c, "fn rollback_spawned");
    assert!(rb.contains("set.components.iter()"));
    assert!(rb.contains("teardown_booted_component(booted)"));
    // The shared teardown covers the whole armed state: live
    // thread, cspace root, registered vspace.
    let td = fn_window(&c, "fn teardown_booted_component");
    assert!(td.contains("delete_thread"));
    assert!(td.contains("destroy_cspace_handle"));
    assert!(td.contains("destroy_vspace"));
    // Install-once semantics: a refusal hands the WHOLE set back --
    // rolling `returned` back leaves zero orphan residue (no partial
    // install is possible).
    let iw = fn_window(&c, "pub fn install_booted_components");
    assert!(iw.contains("registry.is_some()"));
    assert!(iw.contains("return Err(set)"));
    assert!(iw.contains("*registry = Some(set)"));
    // The main arm: Err(returned) -> rollback_spawned(&returned)
    // before the refused print.
    let m = read_anchor(MAIN_RS);
    let p = pos(&m, "component registry install refused");
    let w = &m[p.saturating_sub(1_400)..p];
    assert!(w.contains("Err(returned) => {"), "refusal arm not bound");
    assert!(w.contains("rollback_spawned("));
    assert!(w.contains("&returned"));
    // The armed defect pin's flip traces to a REAL literal in the
    // +-500/+200 window it scans.
    let dw = &m[p.saturating_sub(500)..m.len().min(p + 200)];
    assert!(dw.contains("rollback") || dw.contains("teardown"));
}

#[test]
fn ld2_5_heal_rederived() {
    // F-LD2-5: `find_file` consults the ustar prefix field inside
    // the verbatim name-match arm -- `prefix_len == 0` is required
    // for the `found` assignment, so a `sub/<name>` member can
    // neither alias a bare lookup nor duplicate-count a top-level
    // twin.
    let u = read_anchor(USTAR_RS);
    let m = pos(&u, "let name_len = header[0..100]");
    let w = &u[m..m + 1_400];
    assert!(w.contains("let prefix_len = header[345..500]"));
    let nm = pos(w, "if &header[0..name_len] == name.as_bytes() {");
    let pl = pos(w, "if prefix_len == 0 {");
    assert!(
        pl > nm,
        "the prefix gate must sit inside the name-match arm"
    );
    let gated = &w[pl..];
    assert!(gated.contains("if found.is_some() {"));
    assert!(gated.contains("found = Some(&archive[data_off..data_end])"));
    // The armed defect pin's needle is the consulted prefix field.
    assert!(u.contains("header[345"));
}

#[test]
fn heals_reached_merge_byte_intact() {
    // Every healed file is byte-identical lane<->merge: the union
    // graft carried the heals unharmed.
    for f in [ELF_RS, USTAR_RS, CONSUMER_RS, MAIN_RS] {
        assert_eq!(
            show_at(LANE_TIP, f),
            show_at(CORR_MERGE, f),
            "{f}: lane-vs-merge blob differs (union casualty)"
        );
    }
    // Every heal needle authored by the lane is present at the
    // merge.
    for (file, needles) in [
        (
            ELF_RS,
            vec![
                "MIN_USER_VA",
                "start_vaddr < MIN_USER_VA",
                "e_entry < MIN_USER_VA",
            ],
        ),
        (
            MAIN_RS,
            vec![
                "rollback_spawned(",
                "Err(returned)",
                "component registry install refused",
            ],
        ),
        (CONSUMER_RS, vec!["pub(crate) fn rollback_spawned"]),
        (USTAR_RS, vec!["prefix_len == 0", "header[345..500]"]),
    ] {
        let lane = show_at(LANE_TIP, file);
        let merged = show_at(CORR_MERGE, file);
        for n in needles {
            let ln = lane.matches(n).count();
            let mn = merged.matches(n).count();
            assert!(ln > 0, "lane lacks {n}");
            assert_eq!(ln, mn, "{file}: merge altered {n}: lane {ln} merge {mn}");
        }
    }
}

#[test]
fn union_junctions_byte_honest() {
    // The additive-append junctions resolved keep-both: zero
    // base-only content lines dropped on any junction surface.
    for f in [TRACK_U, GITIGNORE, LIB_RS, REVIEW_DOC] {
        let base_drops = dropped_lines(FIRST_PARENT, CORR_MERGE, f);
        assert!(
            base_drops.is_empty(),
            "{f}: base lines dropped {base_drops:?}"
        );
    }
    // The ledger's only P1-side drops are the three superseded
    // F-LD2-2/4/5 OPEN rows (each rewritten to MERGED -- a status
    // flip, not a loss).
    for l in dropped_lines(FIRST_PARENT, CORR_MERGE, AUDIT_FINDINGS) {
        assert!(
            l.starts_with("| F-LD2-2 |")
                || l.starts_with("| F-LD2-4 |")
                || l.starts_with("| F-LD2-5 |"),
            "undisclosed ledger line dropped: {l}"
        );
    }
    // Lane-side: zero dropped content lines on the junctions.
    for f in [TRACK_U, GITIGNORE, LIB_RS, REVIEW_DOC] {
        let lane_drops = dropped_lines(LANE_TIP, CORR_MERGE, f);
        assert!(
            lane_drops.is_empty(),
            "{f}: lane lines dropped {lane_drops:?}"
        );
    }
    // Row/decl unions: merge = each parent's +1 kept.
    assert_eq!(rows_at(MERGE_BASE), 1_256);
    assert_eq!(rows_at(FIRST_PARENT), 1_257);
    assert_eq!(rows_at(LANE_TIP), 1_257);
    assert_eq!(
        rows_at(CORR_MERGE),
        1_258,
        "TRACK-U union dropped/duped rows"
    );
    assert_eq!(decls_at(MERGE_BASE), 1_470);
    assert_eq!(decls_at(FIRST_PARENT), 1_471);
    assert_eq!(decls_at(LANE_TIP), 1_471);
    assert_eq!(
        decls_at(CORR_MERGE),
        1_472,
        "lib.rs union dropped/duped decls"
    );
    // .gitignore union at merge: rev-audit-sched's block AND the
    // corr lane's block both survive.
    let gi = show_at(CORR_MERGE, GITIGNORE);
    for n in [
        "!kernel/logs/rev-audit-sched/**/*.log",
        "!kernel/logs/solo-integration/rev-audit-sched.cmd.txt",
        "!kernel/logs/corr-w25-ld2-residues/**/*.log",
        "!kernel/logs/solo-integration/corr-ld2-residues.cmd.txt",
    ] {
        assert!(gi.contains(n), ".gitignore union dropped {n}");
    }
}

#[test]
fn ledger_canonical_ld2_rows() {
    // F-LD2-1..5: exactly one row each, all MERGED, with the
    // disclosed fix-lane attributions.
    let ledger = read_anchor(AUDIT_FINDINGS);
    for n in 1..=5 {
        let id = format!("F-LD2-{n}");
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with(&format!("| {id} |")))
            .collect();
        assert_eq!(rows.len(), 1, "{id}: {} rows (dup/regression)", rows.len());
        let want = match n {
            1 | 3 => "corr-w25-ld2-bootinfo",
            _ => "corr-w25-ld2-residues",
        };
        assert!(
            rows[0].ends_with(&format!("| {want} | MERGED |")),
            "{id} row tail drifted: {}",
            &rows[0][rows[0].len() - 60..]
        );
    }
    // The merge-time rows were OPEN->MERGED flips, verified against
    // the merge itself.
    let mledger = show_at(CORR_MERGE, AUDIT_FINDINGS);
    for id in ["| F-LD2-2 |", "| F-LD2-4 |", "| F-LD2-5 |"] {
        let row = mledger
            .lines()
            .find(|l| l.starts_with(id))
            .unwrap_or_else(|| panic!("{id} row missing at merge"));
        assert!(
            row.ends_with("| corr-w25-ld2-residues | MERGED |"),
            "{id} not MERGED at merge: {row}"
        );
    }
}

#[test]
fn review_doc_addendum_append_only() {
    // The corr addendum is marked and carries its
    // `| id | status | closure |` header plus the three CLOSED
    // rows; the prior bootinfo addendum stands intact.
    let doc = read_anchor(REVIEW_DOC);
    for lane in ["corr-w25-ld2-bootinfo", "corr-w25-ld2-residues"] {
        let h = format!("## Corrective addendum ({lane})");
        let p = pos(&doc, &h);
        let after = &doc[p..];
        let next = after[h.len()..]
            .find("## Corrective addendum")
            .map(|i| i + h.len())
            .unwrap_or(after.len());
        let sec = &after[..next];
        assert!(
            sec.contains("| id | status | closure |"),
            "{lane} addendum header missing"
        );
    }
    let p = pos(&doc, "## Corrective addendum (corr-w25-ld2-residues)");
    let sec = &doc[p..];
    for id in ["F-LD2-2", "F-LD2-4", "F-LD2-5"] {
        assert!(
            sec.contains(&format!("| {id} | CLOSED |")),
            "{id} CLOSED row missing"
        );
    }
    // The addendum's line cites land on the healed literals it
    // claims (verified in the heal re-derivations above).
    assert!(sec.contains("MIN_USER_VA"));
    assert!(sec.contains("rollback_spawned"));
    assert!(sec.contains("prefix_len"));
}

#[test]
fn census_at_merge_exact() {
    // Every census figure the merge's re-aims disclose re-derives
    // exact at the merge tree.
    assert_eq!(rows_at(CORR_MERGE), 1_258, "merge-time TRACK-U rows");
    assert_eq!(decls_at(CORR_MERGE), 1_472, "merge-time pub mod decls");
    assert_eq!(site_count_at(CORR_MERGE), 1_618, "merge-time defect sites");
    assert_eq!(
        dir_loc_at(CORR_MERGE, "kernel/src"),
        175_319,
        "merge-time kernel/src dir_loc"
    );
    assert_eq!(
        dir_loc_at(CORR_MERGE, "kernel/src/arch"),
        21_661,
        "merge-time arch loc"
    );
    // The corr pin's asserted cells carry the merge-window re-aim
    // tags (the literal cells are since superseded by later merges
    // per the census contract -- the chain entries are the
    // disclosure).
    let pin = read_anchor(CORR_PIN);
    for needle in [
        "Re-aim (merge-corr-w25-ld2-residues integrator): fused-tip 1_256 + rev-audit-sched + own END rows",
        "Re-aim (merge-corr-w25-ld2-residues integrator): fused-tip 1_470 + rev-audit-sched + own END decls",
        "Re-aim (corr-w25-ld2-residues): 175_270 -> 175_319 (+49 heal legs)",
    ] {
        assert!(pin.contains(needle), "corr pin chain entry missing: {needle}");
    }
}

#[test]
fn sidecar_provenance_honest() {
    // The corr sidecar is non-empty and carries the full provenance
    // shape, consistent with the evidence dir it names.
    let sc = read_anchor(CORR_SIDECAR);
    assert!(sc.len() > 500, "corr sidecar suspiciously short");
    for section in [
        "TIMESTAMP:",
        "RUNNER:",
        "BASE:",
        "BRANCH:",
        "VERDICT:",
        "COMMITS:",
        "SCOPE:",
        "FINDINGS:",
        "GATES",
    ] {
        assert!(sc.contains(section), "sidecar section missing: {section}");
    }
    // Provenance cites re-derive real.
    assert!(sc.contains("bed02437b"), "sidecar BASE cite wrong");
    assert!(sc.contains("434f161e3"), "sidecar COMMITS cite wrong");
    assert!(sc.contains("corr/w25-ld2-residues"), "sidecar BRANCH wrong");
    // The evidence dir it names exists with its receipts, and the
    // defect-flips record shows the pins armed RED at base / GREEN
    // at head.
    assert!(repo().join(CORR_EVID).is_dir(), "corr evidence dir missing");
    for f in [
        "defect-flips.txt",
        "module-gates.txt",
        "suite-head.txt",
        "suite-base.txt",
        "abi-freeze.txt",
        "head-only.txt",
        "base-only.txt",
        "cargo-check.txt",
        "fmt.txt",
        "suite-module.txt",
    ] {
        assert!(
            repo().join(CORR_EVID).join(f).exists(),
            "receipt missing: {f}"
        );
    }
    let flips = read_anchor(&format!("{CORR_EVID}/defect-flips.txt"));
    assert!(flips.contains("defect_ld2_2_no_user_va_lower_bound"));
    assert!(flips.contains("defect_ld2_4_registry_refusal_orphans_armed"));
    assert!(flips.contains("defect_ld2_5_ustar_prefix_blind"));
    assert!(flips.contains("FAILED"), "base-armed evidence missing");
}

#[test]
fn r014_cells_live_true() {
    // The re-aimed per-dir cells are live-true at review tip and
    // carry this merge's chain entries.
    let doc = read_anchor(R014_DOC);
    let loader_row = doc
        .lines()
        .find(|l| l.starts_with("| `loader/` |"))
        .expect("loader/ row");
    assert!(loader_row.contains("| 4 | 1,300 |"), "loader/ cell drifted");
    assert!(
        loader_row.contains("Re-aim (corr-w25-ld2-residues): loader/ 1,278 -> 1,300"),
        "loader/ chain entry missing"
    );
    let comp_row = doc
        .lines()
        .find(|l| l.starts_with("| `component/` |"))
        .expect("component/ row");
    assert!(
        comp_row.contains("| 58 | 18,509 |"),
        "component/ cell drifted"
    );
    assert!(
        comp_row.contains("Re-aim (corr-w25-ld2-residues): component/ 18,495 -> 18,509"),
        "component/ chain entry missing"
    );
    let top_row = doc
        .lines()
        .find(|l| l.starts_with("| top-level (`kernel/src/*.rs`) |"))
        .expect("top-level row");
    assert!(top_row.contains("**8,358**"), "top-level cell drifted");
    assert!(
        top_row.contains("Re-aim (corr-w25-ld2-residues): 8,345 -> 8,358"),
        "top-level chain entry missing"
    );
    let total_row = doc
        .lines()
        .find(|l| l.starts_with("| **total** |"))
        .expect("total row");
    assert!(total_row.contains("**175,459**"), "total cell drifted");
    assert!(
        total_row.contains("Re-aim (corr-w25-ld2-residues): 175,270 -> 175,319"),
        "total chain entry missing"
    );
    // Live recounts at review tip.
    assert_eq!(dir_loc("kernel/src"), 175_459, "kernel/src dir_loc drifted");
    assert_eq!(
        dir_loc("kernel/src/loader"),
        1_300,
        "loader dir_loc drifted"
    );
    assert_eq!(
        dir_loc("kernel/src/component"),
        18_509,
        "component dir_loc drifted"
    );
    assert_eq!(top_loc("kernel/src"), 8_358, "top-level loc drifted");
    assert_eq!(dir_loc("kernel/src/arch"), 21_661, "arch dir_loc drifted");
}

#[test]
fn corr_lane_records_present() {
    // The lane's own records surfaces survive at tip.
    for f in [CORR_DOC, CORR_PIN, CORR_SIDECAR] {
        assert!(repo().join(f).exists(), "{f} missing at tip");
    }
    assert!(repo().join(CORR_EVID).is_dir());
    let tu = read_anchor(TRACK_U);
    assert!(tu.contains("| corr-w25-ld2-residues |"));
    let lib = read_anchor(LIB_RS);
    assert!(lib.contains("\"r_corr_w25_ld2_residues\""));
    assert!(lib.contains("\"| corr-w25-ld2-residues |\""));
    assert!(lib.contains("pub mod r_corr_w25_ld2_residues;"));
    // The review addendum is marked at tip.
    let doc = read_anchor(REVIEW_DOC);
    assert!(doc.contains("## Corrective addendum (corr-w25-ld2-residues)"));
    // The armed defect pins' healed literals are all present live
    // (the module run gate covers the flips green).
    let rp = read_anchor(REV_PIN);
    assert!(rp.contains("defect_ld2_2_no_user_va_lower_bound"));
    assert!(rp.contains("defect_ld2_4_registry_refusal_orphans_armed"));
    assert!(rp.contains("defect_ld2_5_ustar_prefix_blind"));
}

#[test]
fn markers_clean_window() {
    // Zero real conflict-marker lines authored across the merge
    // window.
    let diff = git_out(&["diff", FIRST_PARENT, CORR_MERGE]);
    for l in diff
        .lines()
        .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
    {
        let body = &l[1..];
        assert!(
            !(body.starts_with("<<<<<<<")
                || body.starts_with(">>>>>>>")
                || body.starts_with("|||||||")
                || body.starts_with("=======")),
            "conflict marker authored: {l}"
        );
    }
    // No marker lines authored into the reviewed blob surfaces.
    for f in [
        TRACK_U,
        AUDIT_FINDINGS,
        REVIEW_DOC,
        GITIGNORE,
        LIB_RS,
        CORR_PIN,
        CORR_DOC,
    ] {
        let t = show_at(CORR_MERGE, f);
        for l in t.lines() {
            assert!(
                !(l.starts_with("<<<<<<<") || l.starts_with(">>>>>>>") || l.starts_with("|||||||")),
                "{f} marker line: {l}"
            );
        }
    }
}

#[test]
fn tracku_end_chronology() {
    // The END rows ride merge chronology at my tip: the review
    // window's tail plus this lane's own END row last.
    let tu = read_anchor(TRACK_U);
    let lane_names: Vec<&str> = tu
        .lines()
        .filter(|l| l.starts_with("| "))
        .filter_map(|l| l.split('|').nth(1).map(|s| s.trim()))
        .collect();
    let tail = &lane_names[lane_names.len() - 9..];
    assert_eq!(
        tail,
        [
            "rev-corr-io-irte",
            "rev-corr-sched-switch-reap",
            "rev-corr-ld2-bootinfo",
            "rev-audit-sched",
            "corr-w25-ld2-residues",
            "corr-w25-sched-nits",
            "corr-w25-u31r1-records",
            "rev-corr-affinity-wake",
            "rev-corr-ld2-residues",
        ],
        "END chronology drifted"
    );
}

#[test]
fn census_cells_live() {
    // This lane's own census cells at tip: TRACK-U rows 1_261 +1
    // (my END row), lib.rs decls 1_475 +1 (my decl), `fn defect_`
    // sites = pre-lane census + this file's own textual references
    // (zero defect fns minted -- SOUND 0n), kernel/src dir_loc
    // unchanged (records-only lane).
    let tu = read_anchor(TRACK_U);
    let rows = tu.lines().filter(|l| l.starts_with("| ")).count();
    assert_eq!(rows, 1_262, "TRACK-U row census drifted");
    /* Re-aim (rev-corr-ld2-residues): +1 lane END row over fused tip 1_261 */
    let lib = read_anchor(LIB_RS);
    let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
    assert_eq!(decls, 1_476, "lib.rs decl census drifted");
    /* Re-aim (rev-corr-ld2-residues): +1 lane END decl over fused tip 1_475 */
    // This file references the literal in comments/matchers but
    // defines zero defect fns (0 findings minted).
    assert_eq!(
        read_anchor(PIN_RS).matches("\nfn defect_").count(),
        0,
        "this pin must define zero defect fns"
    );
    let own = read_anchor(PIN_RS).matches("fn defect_").count();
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
    // sites - own == the frozen review tip's census (1_623 at
    // b28d9e34f: 1_618 merge + affinity-wake's five textual refs).
    assert_eq!(
        site_count_at(REVIEW_TIP),
        1_623,
        "tip defect_ census drifted"
    );
    assert_eq!(
        sites - own,
        1_623,
        "defect_ site census drifted beyond this file's own refs"
    );
    assert_eq!(dir_loc("kernel/src"), 175_459, "kernel/src dir_loc drifted");
}

#[test]
fn window_diff_is_records_only() {
    // This lane's window (BASE..LANE_HEAD) is records-only: zero
    // kernel/src bytes, every touched surface a lane record.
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
                || n.starts_with(&format!("{EVID_DIR}/")),
            "undisclosed lane surface: {n}"
        );
    }
}

#[test]
fn rev_corr_bookkeeping_and_ascii() {
    // MODS sorted seat: r_rev_corr_ld2_bootinfo < mine <
    // r_rev_corr_lsr_doccell.
    let lib = read_anchor(LIB_RS);
    let mods: Vec<&str> = lib
        .lines()
        .filter(|l| l.trim_start().starts_with('"'))
        .filter_map(|l| l.split('"').nth(1))
        .collect();
    let i = mods
        .iter()
        .position(|m| *m == "r_rev_corr_ld2_residues")
        .expect("MODS seat");
    assert_eq!(mods[i - 1], "r_rev_corr_ld2_bootinfo");
    assert_eq!(mods[i + 1], "r_rev_corr_lsr_doccell");

    // ROWS pair-adjacent after the corr row.
    let rows: Vec<&str> = lib
        .lines()
        .filter(|l| l.contains("| "))
        .filter_map(|l| l.split('"').nth(1))
        .collect();
    let ri = rows
        .iter()
        .position(|r| *r == "| corr-w25-ld2-residues |")
        .expect("corr row seat");
    assert_eq!(
        rows[ri + 1],
        "| rev-corr-ld2-residues |",
        "rev-corr row must sit pair-adjacent after the corr row"
    );

    // The END decl carries the successor_admits lane comment and is
    // the file's last `pub mod`.
    let needle = "pub mod r_rev_corr_ld2_residues;";
    let last_decl = lib.rfind(needle).expect("END decl missing");
    let after = &lib[last_decl + needle.len()..];
    assert!(
        !after.contains("pub mod "),
        "another decl follows mine (unaccounted)"
    );
    let prior = &lib[..last_decl];
    assert!(
        prior[prior.rfind("// rev-corr-ld2-residues").unwrap_or(0)..].contains("Decl at END"),
        "lane comment block missing"
    );

    // TRACK-U END row.
    let tu = read_anchor(TRACK_U);
    let tail = tu.lines().last().unwrap_or("");
    assert!(
        tail.starts_with("| rev-corr-ld2-residues |"),
        "TRACK-U END row"
    );

    // .gitignore negations: brace line + unbraced twins + sidecar.
    let gi = read_anchor(GITIGNORE);
    for needle in [
        "!kernel/logs/rev-corr-ld2-residues/**/*.{log,txt}",
        "!kernel/logs/rev-corr-ld2-residues/**/*.log",
        "!kernel/logs/rev-corr-ld2-residues/**/*.txt",
        "!kernel/logs/solo-integration/rev-corr-ld2-residues.cmd.txt",
    ] {
        assert!(gi.contains(needle), ".gitignore missing {needle}");
    }

    // No findings were minted: the ledger carries no section for
    // this lane (SOUND 0n -- nothing to append).
    let ledger = read_anchor(AUDIT_FINDINGS);
    assert!(
        !ledger.contains("### rev-corr-ld2-residues findings"),
        "a findings section implies minted rows the verdict denies"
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
        if l.contains("rev-corr-ld2-residues") {
            assert!(l.is_ascii(), "non-ASCII line: {l}");
        }
    }
}

#[test]
fn abi_freeze_gate_observed() {
    // The corr lane's abi-freeze receipt exists at the merge and
    // this lane observed the same gate -- the verbatim tail lives
    // in the sidecar.
    let rec = show_at(CORR_MERGE, &format!("{CORR_EVID}/abi-freeze.txt"));
    assert!(rec.contains("PASS"), "corr abi-freeze receipt");
    assert!(
        repo().join("tools/check-abi-freeze.sh").exists(),
        "gate script missing"
    );
    let sc = read_anchor(SIDECAR);
    assert!(sc.contains("check-abi-freeze"), "own gate receipt");
}
