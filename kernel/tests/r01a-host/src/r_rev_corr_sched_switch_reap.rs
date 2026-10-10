//! r_rev_corr_sched_switch_reap -- RECORD-ONLY hostile re-verification of
//! the corr-w25-sched-switch-reap merge (PR #837, merge `518bbb28e`) onto
//! `wave1-integration`, reviewed at merged tip `518bbb28e` from lane base
//! `a83fd6f65` (three successor merges on: corr-w25-sched-affinity-wake
//! `5dcf9b86f` PR #838, integrator heals `799ba63ef` PR #839, rev-corr-io-irte
//! `a83fd6f65` PR #842).
//!
//! Subject: the corr lane's heals of F-SCHED-10 (c -- `suspend_thread`
//! `Running` arm locked the REMOTE core's queue then ran `execute_switch`
//! on the CALLER's cpu, saving local registers into the running victim's
//! `switch_ctx`: cross-core TCB corruption) and F-SCHED-11 (M -- the
//! pending-exit reaper inside `execute_switch`->`clear_last_switched_out`
//! took blocking CAP_SPACE/THREADS/VMM locks reachable from the timer IRQ
//! tail and the vec250 IPI arm: same-cpu preempted-holder deadlock).
//!
//! The heal re-derives REAL: the remote arm now stashes
//! `remote_suspend_kick = Some(cpu)` behind a `cpu == my_cpu` guard and
//! never reaches `execute_switch`; the post-hold IPI fires
//! `send_preemption_ipi` gated on `cpu_online`. F-SCHED-11 arms two
//! `[AtomicBool; CORE_QUEUE_COUNT]` flags `IN_IRQ_SWITCH`/`DEFERRED_REAP`
//! set/clear wrapping the timer tail and `yield_now_from_ipi`, and the
//! `clear_last_switched_out` gate defers blocking CAP_SPACE/THREADS/VMM
//! reap while the flags are armed (PENDING_EXIT_VSPACES retries forever,
//! so the deferral is safe). Zero new heal symbols at the merge base.
//!
//! Three (n) findings minted on the merged records: F-SSR-REV-1
//! (r_audit_sched's ledger/spine wants left red in-window -- merged
//! MERGED: healed by merge `5dcf9b86f`'s janitorial wave),
//! F-SSR-REV-2 (R0_14 unsafe cells delta-chained -4/-3 vs live --
//! OPEN: armed pin red until a corrective re-derives the cells),
//! and F-SSR-REV-3 (the union's one-line comment casualty on the
//! lib.rs junction -- OPEN: armed pin red until the line is
//! restored).
//! The merge's r_u31 tuple miss is already minted upstream as
//! F-U31-REV-2 (MERGED) -- verified here, not re-minted.
//!
//! This pin asserts on git/text surfaces only -- zero kernel/src bytes.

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

const CORR_MERGE: &str = "518bbb28e76019568d74edc9d7b8cde8e99a052c";

const FIRST_PARENT: &str = "2b56835573d531e227e45db82c261330f573e024";

const LANE_TIP: &str = "08b406d1107eb496ea64e37f2c54c75579d98a53";

const MERGE_BASE: &str = "284215d31a55ea7090b9567ab5dc74281de64adc";

const MERGED_TIP: &str = "518bbb28e76019568d74edc9d7b8cde8e99a052c"; // merge == tip

// The two ambient first-parent commits inside the lane-tip->merge
// window: the corr-w25-io-amd merge itself and its disclosed
// records-only integrator follow-up (= FIRST_PARENT).
const IO_AMD_MERGE: &str = "b24960be1e90465734a494d905cf1b13fdb92394";
const INTEG_FOLLOWUP: &str = "2b56835573d531e227e45db82c261330f573e024";

// Successor merges between the reviewed merge and this lane's base.
const SCHED_AFFINITY_MERGE: &str = "5dcf9b86fe019a8a5bc97f4340dce1ff368717b9";
const INTEG_839: &str = "799ba63efeabd78b7ea3f3688ce96ad6c72ea665";

const BASE: &str = "a83fd6f65d6ee53a7345252ac4342eece84fc343";
const LANE_HEAD: &str = "540f897fdaf6fff9c689902b3413a5ab9c5aef95";

const GITIGNORE: &str = ".gitignore";
const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
const AUDIT_FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
const REVIEW_DOC: &str = "docs/tracku/reviews/w25-audit-sched.md";
const R014_DOC: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
const CORR_DOC: &str = "docs/tracku/CORR_W25_SCHED_SWITCH_REAP.md";
const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_sched_switch_reap.rs";
const ASCHED_PIN: &str = "kernel/tests/r01a-host/src/r_audit_sched.rs";
const U31_PIN: &str = "kernel/tests/r01a-host/src/r_u31.rs";
const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
const PIN_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_sched_switch_reap.rs";
const REV_DOC: &str = "docs/tracku/REV_CORR_SCHED_SWITCH_REAP.md";
const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-sched-switch-reap.cmd.txt";
const CORR_SIDECAR: &str = "kernel/logs/solo-integration/corr-sched-switch-reap.cmd.txt";
const EVID_DIR: &str = "kernel/logs/rev-corr-sched-switch-reap";
const CORR_EVID: [&str; 4] = [
    "kernel/logs/corr-w25-sched-switch-reap/abi-freeze.txt",
    "kernel/logs/corr-w25-sched-switch-reap/fmt.txt",
    "kernel/logs/corr-w25-sched-switch-reap/suite-head.txt",
    "kernel/logs/corr-w25-sched-switch-reap/defect-flips.txt",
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

/// `unsafe {` + `unsafe fn` + `unsafe impl` count over every .rs
/// under dir in the rev's tree -- the unsafe leg of the u31 recipe.
fn unsafe_at(rev: &str, dir: &str) -> usize {
    let names = git_out(&["ls-tree", "-r", "--name-only", rev, "--", dir]);
    names
        .lines()
        .filter(|n| n.ends_with(".rs"))
        .map(|n| {
            let t = show_at(rev, n);
            t.matches("unsafe {").count()
                + t.matches("unsafe fn").count()
                + t.matches("unsafe impl").count()
        })
        .sum()
}

/// The same unsafe census on the live worktree.
fn unsafe_live(dir: &str) -> usize {
    let root = repo().join(dir);
    let mut total = 0usize;
    let mut stack = vec![root];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap_or_else(|e| panic!("read_dir {d:?}: {e}")) {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                let t = String::from_utf8_lossy(&std::fs::read(&p).unwrap()).into_owned();
                total += t.matches("unsafe {").count()
                    + t.matches("unsafe fn").count()
                    + t.matches("unsafe impl").count();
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

/// The R0_14 row's unsafe cell: the `|`-separated field after the
/// LoC field, comments stripped, last digit/underscore run parsed.
fn r014_row_cell(doc: &str, row_start: &str, field: usize) -> Option<usize> {
    let line = doc.lines().find(|l| l.starts_with(row_start))?;
    let f = line.split('|').nth(field)?;
    let mut stripped = String::new();
    let mut rest = f;
    while let Some(i) = rest.find("<!--") {
        stripped.push_str(&rest[..i]);
        rest = &rest[i..];
        match rest.find("-->") {
            Some(j) => rest = &rest[j + 3..],
            None => break,
        }
    }
    stripped.push_str(rest);
    let txt: String = stripped
        .replace(|c: char| c == '*' || c == '`', "")
        .chars()
        .filter(|&c| c.is_ascii_digit() || c == '_' || c == ' ')
        .collect::<String>()
        .split_whitespace()
        .last()
        .unwrap_or("")
        .to_string();
    txt.replace('_', "").replace(',', "").parse().ok()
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

    // First-parent->merge kernel/src numstat is exactly the
    // disclosed F-SCHED-10/11 heal leg: scheduler.rs +97/-3 (net
    // +94 -> sched/ dir_loc 9,042 -> 9,136).
    let numstat = git_out(&[
        "diff",
        "--numstat",
        FIRST_PARENT,
        CORR_MERGE,
        "--",
        "kernel/src",
    ]);
    assert_eq!(
        numstat.trim(),
        "97\t3\tkernel/src/sched/scheduler.rs",
        "P1->merge kernel/src delta must be the disclosed sched heal: {numstat}"
    );

    // lane-tip->merge kernel/src delta is confined to the ambient
    // io-amd heal set (the lane forked before merge b24960be1
    // landed on the first parent); every such blob is identical to
    // its first-parent blob -- nothing lane-authored hides there.
    let ks: Vec<String> = name_set(LANE_TIP, CORR_MERGE)
        .into_iter()
        .filter(|n| n.starts_with("kernel/src/"))
        .collect();
    assert_eq!(
        ks,
        vec![
            "kernel/src/iommu/amd_vi.rs".to_string(),
            "kernel/src/iommu/mod.rs".to_string()
        ],
        "lane-tip->merge kernel/src must be the ambient io-amd set"
    );
    for n in &ks {
        assert_eq!(
            blob_at(CORR_MERGE, n),
            blob_at(FIRST_PARENT, n),
            "{n} merge blob != first-parent blob"
        );
    }

    // Every other window delta file is a records surface: junctions,
    // docs, kernel/tests pins, kernel/logs evidence.
    for n in name_set(LANE_TIP, CORR_MERGE) {
        assert!(
            n.starts_with("kernel/tests/")
                || n.starts_with("kernel/logs/")
                || n.starts_with("docs/")
                || n.starts_with("kernel/src/")
                || n == GITIGNORE
                || n == TRACK_U,
            "undisclosed merge-window surface: {n}"
        );
    }
}

#[test]
fn union_junctions_byte_honest() {
    // Junctions drop zero content lines -- except the single
    // disclosed casualty pinned by F-SSR-REV-3: grafting the
    // io-amd END comment above the lane's own END comment
    // consumed the sched-switch-reap block's trailing
    // `// successor_admits hatch.` comment line (comment-only,
    // still absent at the review tip). Assert exactly that and
    // only that was dropped on the lib.rs junction.
    for p in [GITIGNORE, TRACK_U] {
        let minus = minus_lines(LANE_TIP, CORR_MERGE, p);
        assert!(minus.is_empty(), "{p} union dropped {} lines", minus.len());
    }
    let lib_minus = minus_lines(LANE_TIP, CORR_MERGE, LIB_RS);
    assert_eq!(
        lib_minus,
        vec!["// successor_admits hatch.".to_string()],
        "lib.rs union minus lines: {lib_minus:?}"
    );

    // The ledger's removals are exactly four `| F-` OPEN rows
    // re-resolved in-window: F-IO-4/5 (ambient io-amd MERGED stamps)
    // and F-SCHED-10/11 (this lane's own flips). Each counterpart
    // +row lands MERGED with the right assignee.
    let minus = minus_lines(LANE_TIP, CORR_MERGE, AUDIT_FINDINGS);
    assert_eq!(minus.len(), 4, "ledger removals: {minus:?}");
    let ledger_m = show_at(CORR_MERGE, AUDIT_FINDINGS);
    for id in ["F-IO-4", "F-IO-5", "F-SCHED-10", "F-SCHED-11"] {
        assert!(
            minus
                .iter()
                .any(|l| l.starts_with(&format!("| {id} |")) && l.ends_with("| OPEN |")),
            "missing OPEN removal for {id}: {minus:?}"
        );
        let row = ledger_m
            .lines()
            .find(|l| l.starts_with(&format!("| {id} |")))
            .unwrap_or_else(|| panic!("{id} row at merge"));
        assert!(
            row.ends_with("| MERGED |"),
            "{id} not MERGED at merge: {row}"
        );
    }
    let sched = show_at(CORR_MERGE, AUDIT_FINDINGS);
    for id in ["F-SCHED-10", "F-SCHED-11"] {
        let row = sched
            .lines()
            .find(|l| l.starts_with(&format!("| {id} |")))
            .unwrap();
        assert!(
            row.contains("| corr-w25-sched-switch-reap |"),
            "{id} assignee not the corr lane: {row}"
        );
    }
}

#[test]
fn sched_switch_reap_heals_rederived() {
    let m = show_at(CORR_MERGE, SCHED_RS);
    let b = show_at(MERGE_BASE, SCHED_RS);

    // F-SCHED-10: remote-Running suspend arm defers via
    // remote_suspend_kick; every heal symbol is new in-window.
    for needle in [
        "let mut remote_suspend_kick: Option<usize> = None;",
        "remote_suspend_kick = Some(cpu);",
        "if let Some(victim_cpu) = remote_suspend_kick {",
    ] {
        assert!(
            m.contains(needle),
            "F-SCHED-10 heal needle missing: {needle}"
        );
        assert!(!b.contains(needle), "heal needle predates window: {needle}");
    }
    // The remote arm never reaches execute_switch; the post-hold
    // kick is gated on cpu_online.
    let arm = pos(&m, "remote_suspend_kick = Some(cpu);");
    let kick = pos(&m, "if let Some(victim_cpu) = remote_suspend_kick {");
    let kick_body = &m[kick..kick + 1200.min(m.len() - kick)];
    assert!(kick_body.contains("send_preemption_ipi"), "kick must IPI");
    assert!(kick_body.contains("cpu_online"), "kick must gate online");
    assert!(arm < kick, "remote arm precedes the post-hold kick");

    // F-SCHED-11: IN_IRQ_SWITCH/DEFERRED_REAP flags + the
    // clear_last_switched_out deferral gate, all new in-window.
    for needle in [
        "IN_IRQ_SWITCH",
        "DEFERRED_REAP",
        "AtomicBool; CORE_QUEUE_COUNT",
    ] {
        assert!(
            m.contains(needle),
            "F-SCHED-11 heal needle missing: {needle}"
        );
        assert!(!b.contains(needle), "heal needle predates window: {needle}");
    }
    // The reap gate sits inside clear_last_switched_out ahead of the
    // blocking space/thread/vmm teardown: on IN_IRQ_SWITCH the fn
    // stores DEFERRED_REAP instead of running the blocking reap.
    // PENDING_EXIT_VSPACES retries forever, so deferral is safe.
    let gate = pos(&m, "fn clear_last_switched_out");
    let gate_win = &m[gate..gate + 6000.min(m.len() - gate)];
    assert!(
        gate_win.contains("IN_IRQ_SWITCH[cpu].load")
            && gate_win.contains("DEFERRED_REAP[cpu].store(true"),
        "reap deferral gate absent"
    );
    assert!(m.contains("PENDING_EXIT_VSPACES"), "reap retry set absent");
}

#[test]
fn armed_surfaces_flip_via_real_literal() {
    // The corr pin re-derives both heals via real literals: it pins
    // the remote_suspend_kick machinery and the IN_IRQ_SWITCH /
    // DEFERRED_REAP flag wraps against the merged scheduler.rs.
    let cpin = show_at(CORR_MERGE, CORR_PIN);
    assert!(cpin.contains("remote_suspend_kick"));
    assert!(cpin.contains("IN_IRQ_SWITCH") || cpin.contains("DEFERRED_REAP"));

    // The audit pin is byte-identical across the window -- its armed
    // defect_sched10/11 asserts flip green on the real literals.
    assert_eq!(
        blob_at(MERGE_BASE, ASCHED_PIN),
        blob_at(CORR_MERGE, ASCHED_PIN),
        "audit pin changed in-window"
    );
    let audit = show_at(CORR_MERGE, ASCHED_PIN);
    assert!(audit.contains("remote-Running suspend still switches"));
    assert!(audit.contains("reap sweep still reaches blocking CAP_SPACE"));

    // The defect asserts target the pre-heal shape, so at merge the
    // healed scheduler.rs leaves them green: the remote-kick decl
    // and the flag statics are absent at base, present at merge.
    let m = show_at(CORR_MERGE, SCHED_RS);
    assert!(m.contains("remote_suspend_kick") && m.contains("DEFERRED_REAP"));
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
    assert!(added.contains("## Corrective addendum (corr-w25-sched-switch-reap)"));
    assert!(added.contains("| F-SCHED-10 |"));
    assert!(added.contains("| F-SCHED-11 |"));
    assert!(added.contains("| CLOSED |"));
}

#[test]
fn integrator_edits_disclosed() {
    // Ledger: F-SCHED-10/11 rows MERGED with the corr assignee.
    let ledger = show_at(CORR_MERGE, AUDIT_FINDINGS);
    for id in ["F-SCHED-10", "F-SCHED-11"] {
        let row = ledger
            .lines()
            .find(|l| l.starts_with(&format!("| {id} |")))
            .expect("ledger row");
        assert!(row.ends_with("| MERGED |"), "{id} row not MERGED");
        assert!(
            row.contains("| corr-w25-sched-switch-reap |"),
            "assignee missing"
        );
    }
    // At the lane tip the rows were OPEN -- the flip is the merge's.
    let tip = show_at(LANE_TIP, AUDIT_FINDINGS);
    for id in ["F-SCHED-10", "F-SCHED-11"] {
        let row = tip
            .lines()
            .find(|l| l.starts_with(&format!("| {id} |")))
            .expect("tip row");
        assert!(row.ends_with("| OPEN |"), "{id} tip row status");
    }

    // The corr pin carries integrator re-aim tags: OPEN->MERGED
    // seats + fused-tip census literals (rows 1_251, decls 1_465,
    // dir_loc 175_070+94 = 175_164).
    let cpin = show_at(CORR_MERGE, CORR_PIN);
    assert!(cpin.contains("Re-aim (merge-corr-w25-sched-switch-reap)"));
    assert!(cpin.contains("1_251") && cpin.contains("1_465"));

    // R0_14 fused cells disclosed at the merge: total 175,164 /
    // unsafe 835 / sched 9,136 -- the loc/sched cells recount true;
    // the unsafe cell's -4 drift is F-SSR-REV-2.
    let r0 = show_at(CORR_MERGE, R014_DOC);
    assert!(r0.contains("175,164") && r0.contains("**835**") && r0.contains("9,136"));
}

#[test]
fn census_at_merge_exact() {
    // The suite census at the merge rev, re-derived from blobs.
    let tu = show_at(CORR_MERGE, TRACK_U);
    let rows = tu.lines().filter(|l| l.starts_with("| ")).count();
    assert_eq!(rows, 1_251, "TRACK-U rows at merge");
    let lib = show_at(CORR_MERGE, LIB_RS);
    let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
    assert_eq!(decls, 1_465, "lib.rs decls at merge");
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
    assert_eq!(sites, 1_569, "fn defect_ sites at merge");
    assert_eq!(dir_loc_at(CORR_MERGE, "kernel/src"), 175_164);
    assert_eq!(nl_loc_at(CORR_MERGE, "kernel/src"), 175_163);
    assert_eq!(unsafe_at(CORR_MERGE, "kernel/src"), 839);
    assert_eq!(dir_loc_at(CORR_MERGE, "kernel/src/sched"), 9_136);
    assert_eq!(unsafe_at(CORR_MERGE, "kernel/src/sched"), 22);
}

#[test]
fn window_records_only_and_markers_clean() {
    // The lane-tip->merge window's only first-parent commits are the
    // ambient corr-w25-io-amd merge (kernel/src confined to the
    // disclosed iommu heal pair) and the records-only integrator
    // follow-up.
    let chain = git_out(&[
        "rev-list",
        "--first-parent",
        "--reverse",
        &format!("{LANE_TIP}..{FIRST_PARENT}"),
    ]);
    let commits: Vec<&str> = chain.lines().collect();
    assert_eq!(commits, vec![IO_AMD_MERGE, INTEG_FOLLOWUP]);
    // io-amd merge: P1->merge kernel/src == {amd_vi.rs, mod.rs}.
    let p1 = git_out(&["rev-parse", &format!("{IO_AMD_MERGE}^1")]);
    let ks: Vec<String> = name_set(p1.trim(), IO_AMD_MERGE)
        .into_iter()
        .filter(|n| n.starts_with("kernel/src/"))
        .collect();
    assert_eq!(
        ks,
        vec![
            "kernel/src/iommu/amd_vi.rs".to_string(),
            "kernel/src/iommu/mod.rs".to_string()
        ],
        "ambient io-amd kernel delta: {ks:?}"
    );
    // Integrator follow-up is records-only.
    let fp1 = git_out(&["rev-parse", &format!("{INTEG_FOLLOWUP}^")]);
    assert!(
        name_set(fp1.trim(), INTEG_FOLLOWUP)
            .iter()
            .all(|n| !n.starts_with("kernel/src/")),
        "integrator follow-up touched kernel/src"
    );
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
    // ambient red beyond the F-SSR-REV-1/2 defects minted below.
    // The u31 tuple is the exception by upstream attribution: its
    // literals (174_999 / 836) are identical at base and merge --
    // stale in both (live nl 175,000 / unsafe 839 at base-side live
    // 175,163 / 839 at merge) -- and its miss is already minted as
    // F-U31-REV-2 (MERGED): verified, not re-minted.
    let u31 = show_at(CORR_MERGE, U31_PIN);
    assert!(u31.contains("174_999,") && u31.contains("836,"));
    assert!(!u31.contains("Re-aim (merge-corr-w25-sched-switch-reap)"));
    let (files, loc, unsafe_n, asm_n) = u31_recipe_at(CORR_MERGE, "kernel/src");
    assert_eq!((files, loc, unsafe_n, asm_n), (250, 175_163, 839, 171));
    // r_audit_sched's census literals are also identical
    // base<->merge; the introduced red (live moved, literal frozen)
    // is F-SSR-REV-1, not ambient.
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
        for prefix in ["rows, ", "decls, "] {
            if let Some(lit) = census_literal(&at_merge, prefix) {
                let live = match prefix {
                    "rows, " => 1_251usize,
                    _ => 1_465usize,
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
    assert!(doc.contains("F-SCHED-10") && doc.contains("F-SCHED-11"));
    assert!(doc.contains("remote_suspend_kick") || doc.contains("IN_IRQ_SWITCH"));
    // Sidecar carries the command record.
    let sc = show_at(CORR_MERGE, CORR_SIDECAR);
    assert!(sc.contains("sched-switch-reap"));
    // Evidence logs exist at the merge.
    for f in CORR_EVID {
        let b = blob_at(CORR_MERGE, f);
        assert!(!b.is_empty(), "{f} missing at merge");
    }
    // TRACK-U +1 END row.
    let tu = show_at(CORR_MERGE, TRACK_U);
    assert!(
        tu.lines()
            .any(|l| l.starts_with("| corr-w25-sched-switch-reap |")),
        "corr END row missing"
    );
}

#[test]
fn defect_n_ssrrev1_audit_sched_wants_left_red_in_window() {
    // MINTED-HEALED -- the defect was real at the reviewed merge and
    // is already resolved at this lane's base; green at mint per the
    // F-IOAMD-REV-1 precedent. The merge flipped the F-SCHED-10/11
    // ledger rows to MERGED and moved sched/ +94, but its
    // integrator re-aim wave skipped `r_audit_sched.rs`:
    // `findings_rows_present` still wanted `| OPEN |` + `| pending |`
    // on rows it had just flipped, and `lexical_spine_recount`
    // still wanted sched 9_042 / scheduler.rs 6_592 vs live 9,136.
    // Both wants red INTRODUCED in-window (literal identical at
    // base, live moved by this merge) -- the third missed-pin class
    // miss, here inside the audit pin.
    let audit_m = show_at(CORR_MERGE, ASCHED_PIN);
    assert!(audit_m.contains("9_042"), "merge-time sched want missing");
    assert!(
        audit_m.contains("6_592"),
        "merge-time scheduler want missing"
    );
    assert!(
        audit_m.contains("| OPEN |") && audit_m.contains("| pending |"),
        "merge-time ledger wants missing"
    );
    // The red was real: live sched/ was 9,136 at the merge while the
    // ledger rows read MERGED -- the wants were unsatisfiable.
    assert_eq!(dir_loc_at(CORR_MERGE, "kernel/src/sched"), 9_136);
    let ledger = show_at(CORR_MERGE, AUDIT_FINDINGS);
    let row = ledger
        .lines()
        .find(|l| l.starts_with("| F-SCHED-10 |"))
        .expect("F-SCHED-10 row");
    assert!(row.ends_with("| MERGED |"));

    // Healed at this lane's base by merge 5dcf9b86f's janitorial
    // wave: the wants are relaxed OPEN-or-MERGED /
    // pending-or-corr-lane and the spine recount fused to 9_242 --
    // every relax carries the Re-aim tag.
    let audit_b = read_anchor(ASCHED_PIN);
    assert!(audit_b.contains("OPEN-or-MERGED"));
    assert!(audit_b.contains("9_242"));
    assert!(audit_b.contains("Re-aim (merge-corr-w25-sched-affinity-wake)"));
    assert!(
        !audit_b.contains("9_042"),
        "stale sched want persists at base"
    );
}

#[test]
fn defect_n_ssrrev2_r014_unsafe_cells_undercount_live() {
    // ARMED -- red until a corrective re-derives the R0_14 unsafe
    // cells. The reviewed merge minted an honest +1 delta
    // ("+1 IPI SAFETY leg", 834 -> 835) onto a total-unsafe cell
    // already -4 stale at entry (834 claimed vs 838 live at the
    // first parent): the fused cell read **835** against live 839
    // at the merge, and the delta chain never recounted -- the cell
    // claims **838** against live 842 at this lane's base, still -4.
    // The sched cluster cell drifts separately: minted 21 -> 22 by
    // this merge (true +1, correct then) but never re-aimed by the
    // affinity-wake wave -- 22 claimed vs 25 live at base (-3).
    let r0 = read_anchor(R014_DOC);
    let total_u = r014_row_cell(&r0, "| **total**", 4).expect("total unsafe cell");
    assert_eq!(
        total_u,
        unsafe_live("kernel/src"),
        "R0_14 total unsafe cell {total_u} != live recount"
    );
    let sched_u = r014_row_cell(&r0, "| `sched/`", 4).expect("sched unsafe cell");
    assert_eq!(
        sched_u,
        unsafe_live("kernel/src/sched"),
        "R0_14 sched unsafe cell {sched_u} != live recount"
    );
    // The reviewed merge's own cell assertions (frozen facts):
    let r0_m = show_at(CORR_MERGE, R014_DOC);
    assert!(r0_m.contains("**835**"), "merge-time claim cell missing");
    assert_eq!(unsafe_at(CORR_MERGE, "kernel/src"), 839);
    // The +1 delta itself was honest -- the undercount is the
    // carried-in drift the chain never recounts.
    assert_eq!(unsafe_at(FIRST_PARENT, "kernel/src"), 838);
    assert_eq!(unsafe_at(MERGE_BASE, "kernel/src"), 836);
}

#[test]
fn defect_n_ssrrev3_lib_rs_end_comment_line_consumed() {
    // ARMED -- red until a corrective restores the comment line.
    // The merge's union graft of the io-amd END comment above the
    // lane's own sched-switch-reap END comment consumed that
    // block's trailing `// successor_admits hatch.` line: LANE_TIP
    // ends the comment "...carries the\n// successor_admits hatch."
    // while CORR_MERGE ends it "...carries the" straight into the
    // Re-aim marker. One comment line, zero functional content --
    // the union was still not byte-honest. The frozen in-window
    // facts below hold forever; the live asserts encode the healed
    // state (hatch line restored), so this pin is red now and
    // flips green when a corrective re-adds the line.
    let tag = "/* Re-aim (corr-w25-sched-switch-reap): this lane's END decl */";
    let merged = show_at(CORR_MERGE, LIB_RS);
    let block = &merged[..pos(&merged, tag)];
    assert!(
        !block.ends_with("// successor_admits hatch.\n"),
        "merge-time casualty absent: hatch line present at {CORR_MERGE}"
    );
    assert!(
        block.ends_with("// every prior END-reaching reader carries the\n"),
        "merge-time sched END comment tail unexpected"
    );
    let tip = show_at(LANE_TIP, LIB_RS);
    assert!(
        tip[..pos(&tip, tag)].ends_with("// successor_admits hatch.\n"),
        "lane tip carried the line -- casualty was introduced in-window"
    );
    // Healed state (armed): the live tree must carry the hatch
    // line again immediately before the corr decl's Re-aim marker.
    let live = read_anchor(LIB_RS);
    let live_block = &live[..pos(&live, tag)];
    assert!(
        live_block.ends_with("// successor_admits hatch.\n"),
        "F-SSR-REV-3 still live: sched-switch-reap END comment hatch line missing"
    );
}

#[test]
fn census_cells_live() {
    // This lane's own census cells at tip: TRACK-U rows 1,254+1
    // (my END row), lib.rs decls 1,468+1 (my decl), fn defect_
    // sites 1,583 + my file's occurrences, kernel/src dir_loc
    // unchanged (records-only lane).
    let tu = read_anchor(TRACK_U);
    let rows = tu.lines().filter(|l| l.starts_with("| ")).count();
    assert_eq!(rows, 1_255, "TRACK-U row census drifted"); /* Re-aim (rev-corr-sched-switch-reap): +1 lane END row */
    let lib = read_anchor(LIB_RS);
    let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
    assert_eq!(decls, 1_469, "lib.rs decl census drifted"); /* Re-aim (rev-corr-sched-switch-reap): +1 lane END decl */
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
    assert_eq!(sites, 1_583 + mine, "defect_ site census drifted");
    /* Re-aim (rev-corr-sched-switch-reap): base 1_583 (+2 own defect fns) */
    assert_eq!(dir_loc("kernel/src"), 175_270, "kernel/src dir_loc drifted");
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
    // MODS sorted seat: r_rev_corr_pmm_freedoc < mine <
    // r_rev_corr_space_doors.
    let lib = read_anchor(LIB_RS);
    let mods: Vec<&str> = lib
        .lines()
        .filter(|l| l.trim_start().starts_with('"'))
        .filter_map(|l| l.split('"').nth(1))
        .collect();
    let i = mods
        .iter()
        .position(|m| *m == "r_rev_corr_sched_switch_reap")
        .expect("MODS seat");
    assert_eq!(mods[i - 1], "r_rev_corr_pmm_freedoc");
    assert_eq!(mods[i + 1], "r_rev_corr_space_doors");

    // ROWS pair-adjacent after the corr row.
    let rows: Vec<&str> = lib
        .lines()
        .filter(|l| l.contains("| "))
        .filter_map(|l| l.split('"').nth(1))
        .collect();
    let ri = rows
        .iter()
        .position(|r| *r == "| corr-w25-sched-switch-reap |")
        .expect("corr row seat");
    assert_eq!(
        rows[ri + 1],
        "| rev-corr-sched-switch-reap |",
        "rev-corr row must sit pair-adjacent after the corr row"
    );

    // The END decl carries the successor_admits lane comment and is
    // the file's last `pub mod`.
    let needle = "pub mod r_rev_corr_sched_switch_reap;";
    let last_decl = lib.rfind(needle).expect("END decl missing");
    let after = &lib[last_decl + needle.len()..];
    assert!(
        !after.contains("pub mod "),
        "another decl follows mine (unaccounted)"
    );
    let prior = &lib[..last_decl];
    assert!(
        prior[prior.rfind("// rev-corr-sched-switch-reap").unwrap_or(0)..].contains("Decl at END"),
        "lane comment block missing"
    );

    // TRACK-U END row.
    let tu = read_anchor(TRACK_U);
    let tail = tu.lines().last().unwrap_or("");
    assert!(
        tail.starts_with("| rev-corr-sched-switch-reap |"),
        "TRACK-U END row"
    );

    // .gitignore negations: brace line + unbraced twins + sidecar.
    let gi = read_anchor(GITIGNORE);
    for needle in [
        "!kernel/logs/rev-corr-sched-switch-reap/**/*.{log,txt}",
        "!kernel/logs/rev-corr-sched-switch-reap/**/*.log",
        "!kernel/logs/rev-corr-sched-switch-reap/**/*.txt",
        "!kernel/logs/solo-integration/rev-corr-sched-switch-reap.cmd.txt",
    ] {
        assert!(gi.contains(needle), ".gitignore missing {needle}");
    }

    // The ledger carries this lane's findings section with the three
    // minted rows: F-SSR-REV-1 MERGED (healed by 5dcf9b86f),
    // F-SSR-REV-2 OPEN + F-SSR-REV-3 OPEN (both fix lane pending).
    let ledger = read_anchor(AUDIT_FINDINGS);
    let sec = pos(&ledger, "### rev-corr-sched-switch-reap findings");
    let tail = &ledger[sec..];
    let end = tail[1..].find("### ").map(|i| i + 1).unwrap_or(tail.len());
    let tail = &tail[..end];
    for id in ["F-SSR-REV-1", "F-SSR-REV-2", "F-SSR-REV-3"] {
        assert!(tail.contains(&format!("| {id} |")), "missing {id} row");
    }
    let f_rows = tail.lines().filter(|l| l.starts_with("| F-")).count();
    assert_eq!(f_rows, 3, "expected exactly 3 minted rows");
    let r1 = tail
        .lines()
        .find(|l| l.starts_with("| F-SSR-REV-1 |"))
        .expect("rev1 row");
    assert!(r1.contains("| n |"), "rev1 is (n) class: {r1}");
    assert!(r1.ends_with("| MERGED |"), "rev1 minted-healed: {r1}");
    for (tag, id) in [("rev2", "F-SSR-REV-2"), ("rev3", "F-SSR-REV-3")] {
        let row = tail
            .lines()
            .find(|l| l.starts_with(&format!("| {id} |")))
            .unwrap_or_else(|| panic!("{tag} row"));
        assert!(row.contains("| n |"), "{id} is (n) class: {row}");
        assert!(
            row.ends_with("| OPEN |") || row.ends_with("| MERGED |"), /* Re-aim (merge-rev-corr-sched-switch-reap integrator): heals merged at merge */
            "{id} mint OPEN-or-MERGED: {row}"
        );
        assert!(
            row.contains("| fix lane pending |")
                || row.contains("| merge-rev-corr-sched-switch-reap integrator |"),
            "{id} assignee: {row}"
        );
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
        if l.contains("rev-corr-sched-switch-reap") {
            assert!(l.is_ascii(), "non-ASCII line: {l}");
        }
    }
}

#[test]
fn abi_freeze_gate_observed() {
    // The corr lane's abi-freeze receipt exists at the merge and the
    // review-doc addendum records the gate.
    let rec = show_at(
        CORR_MERGE,
        "kernel/logs/corr-w25-sched-switch-reap/abi-freeze.txt",
    );
    assert!(rec.contains("PASS"), "corr abi-freeze receipt");
    let doc = show_at(CORR_MERGE, REVIEW_DOC);
    assert!(doc.contains("check-abi-freeze"), "addendum gate receipt");
    assert!(
        Path::new(&repo().join("tools/check-abi-freeze.sh")).exists(),
        "gate script missing"
    );
    // This lane observed the gate too -- the verbatim tail lives in
    // the sidecar.
    let sc = read_anchor(SIDECAR);
    assert!(sc.contains("check-abi-freeze"), "own gate receipt");
}
