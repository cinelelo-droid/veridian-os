//! r_rev_corr_affinity_wake -- RECORD-ONLY hostile re-verification of
//! the corr-w25-sched-affinity-wake merge (PR #838, merge `5dcf9b86f` +
//! single-parent integrator heals `2fcdfc209`) onto `wave1-integration`,
//! reviewed at tip `185e6acc2` (9 merge/integration commits on: the
//! rev-corr-io-amd/io-irte/sched-switch-reap/ld2-bootinfo/rev-audit-sched
//! merges and the corr-w25-ld2-residues/corr-w25-sched-nits merges).
//!
//! Subject: the corr lane's heals of F-SCHED-12 (M -- `set_affinity_inner`'s
//! direct-write arm skipped the snapshotted-state re-check), F-SCHED-13
//! (m -- wake-side `sched_ctx.replenish` reset `remaining` AND
//! `period_start`, degenerating budget/period to budget-per-wake) and
//! F-SCHED-14 (m -- resume/start/fault-reply remote enqueues published
//! with no delivery IPI).
//!
//! The heals re-derive REAL at tip: the direct-write arm re-checks
//! `entry.tcb.state == state` + `assigned_cpu` + `!dying` between the
//! `is_migrating` re-check and the `assigned_cpu = valid_cpu` mutation;
//! `SchedContext::replenish` is a pure `remaining` top-up while
//! `check_replenish` owns the rollover edge and every Ready re-admission
//! (unblock, resume, start, fault-reply x3) rides it; all three remote
//! doors kick publish-then-IPI (`drop(q)` -> `cpu != my_cpu &&
//! cpu_online(mask, cpu)` -> `send_preemption_ipi`), the fault-reply
//! kick gated on `ready_priority.is_some()`. defect_sched10..17 are all
//! GREEN live (the 15/16/17 flips landed on corr-w25-sched-nits #851
//! after the merge window -- verified, not re-flagged).
//!
//! Union audit: only the five additive-append surfaces conflicted
//! (.gitignore, TRACK-U, AUDIT_FINDINGS, w25-audit-sched.md, lib.rs);
//! every resolution is disclosed keep-both, the two casualties
//! (the addendum `| id | status | closure |` header and the ledger's
//! stale `pending|OPEN` duplicates) were canonicalized by integrator
//! heals `2fcdfc209` as disclosed. The integrator's only edits on
//! cleanly-merged files are the disclosed R0_14 entries and the
//! disclosed lane-pin re-aims. Zero dropped content lines except five
//! ledger rows superseded by more-current merged values.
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

/// `unsafe {` + `unsafe fn` + `unsafe impl` counted over kernel/src
/// `.rs` files inside rev `rev`'s tree (the r_u31/R0_14 recipe).
fn unsafe_at(rev: &str) -> usize {
    let listing = git_out(&["ls-tree", "-r", "--name-only", rev, "kernel/src"]);
    let mut n = 0usize;
    for p in listing.lines() {
        if p.ends_with(".rs") {
            let t = show_at(rev, p);
            n += t.matches("unsafe {").count()
                + t.matches("unsafe fn").count()
                + t.matches("unsafe impl").count();
        }
    }
    n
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

/// The body of `fn name(` inside `text` -- from the `fn` token to the
/// next `fn ` at column 0 (or `///`/`pub fn` boundary), generous tail.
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

const CORR_MERGE: &str = "5dcf9b86fe019a8a5bc97f4340dce1ff368717b9";
const FIRST_PARENT: &str = "518bbb28e76019568d74edc9d7b8cde8e99a052c";
const LANE_TIP: &str = "cecdb99d05bdd3c44996f969b520ee37e6e5e581";
const MERGE_BASE: &str = "284215d31a55ea7090b9567ab5dc74281de64adc";
const INTEG_HEALS: &str = "2fcdfc2094a6be8e3670163d34f7918db88260ed";
const REVIEW_TIP: &str = "185e6acc2e4860c6407f970b102a93cb3b8fed83";

const BASE: &str = "185e6acc2e4860c6407f970b102a93cb3b8fed83";
const LANE_HEAD: &str = "fd01a9dc9aa97cde0bc7f8876f88f822e64fb363";

const GITIGNORE: &str = ".gitignore";
const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
const AUDIT_FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
const REVIEW_DOC: &str = "docs/tracku/reviews/w25-audit-sched.md";
const R014_DOC: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_sched_affinity_wake.rs";
const ASCHED_PIN: &str = "kernel/tests/r01a-host/src/r_audit_sched.rs";
const SMP_TIMER_PIN: &str = "kernel/tests/r01a-host/src/r_audit_sched_smp_timer.rs";
const SSR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_sched_switch_reap.rs";
const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
const SC_RS: &str = "kernel/src/sched/sc.rs";
const SYSCALL_RS: &str = "kernel/src/arch/x86_64/syscall.rs";
const PIN_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_affinity_wake.rs";
const REV_DOC: &str = "docs/tracku/REV_CORR_AFFINITY_WAKE.md";
const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-affinity-wake.cmd.txt";
const EVID_DIR: &str = "kernel/logs/rev-corr-affinity-wake";

fn name_set(a: &str, b: &str) -> Vec<String> {
    git_out(&["diff", "--name-only", a, b])
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn merge_identity_and_window() {
    // Two-parent merge with the disclosed parents; single-parent
    // integrator heals on top; the review tip descends from the heals.
    let parents = git_out(&["log", "-1", "--format=%P", CORR_MERGE]);
    let parents: Vec<&str> = parents.split_whitespace().collect();
    assert_eq!(parents.len(), 2, "merge must be two-parent");
    assert_eq!(parents[0], FIRST_PARENT);
    assert_eq!(parents[1], LANE_TIP);
    let base = git_out(&["merge-base", FIRST_PARENT, LANE_TIP]);
    assert_eq!(base.trim(), MERGE_BASE, "merge-base drifted");
    let hp = git_out(&["log", "-1", "--format=%P", INTEG_HEALS]);
    assert_eq!(
        hp.split_whitespace().collect::<Vec<_>>(),
        vec![CORR_MERGE],
        "integrator heals must be single-parent atop the merge"
    );
    git_out(&["merge-base", "--is-ancestor", INTEG_HEALS, REVIEW_TIP]);
    git_out(&["merge-base", "--is-ancestor", CORR_MERGE, REVIEW_TIP]);
}

#[test]
fn sched12_heal_rederived() {
    // F-SCHED-12: the direct-write arm re-checks the probed state
    // triple between the `is_migrating` re-check and the
    // `assigned_cpu = valid_cpu` mutation; drift refuses with the
    // disclosed literal.
    let body = read_anchor(SCHED_RS);
    let write = pos(&body, "entry.tcb.assigned_cpu = valid_cpu as u8;");
    let arm = &body[write - 3_000.min(write)..write + 200];
    let mig = pos(arm, "entry.tcb.is_migrating");
    let window = &arm[mig..];
    let recheck = pos(window, "entry.tcb.state == state");
    assert!(recheck < pos(window, "assigned_cpu = valid_cpu"));
    assert!(window.contains("entry.tcb.assigned_cpu as usize == current_cpu"));
    assert!(window.contains("!entry.tcb.dying"));
    assert!(window.contains("thread state changed during affinity write"));
    // The re-check sits strictly before the mutation AND before the
    // mask write.
    let mut_pos = pos(window, "assigned_cpu = valid_cpu");
    assert!(
        window[..mut_pos].contains("return Err(\"thread state changed during affinity write\")")
            || window[..mut_pos].contains("probed_state_held")
    );
}

#[test]
fn sched13_heal_rederived() {
    // F-SCHED-13: `replenish` is a pure `remaining` top-up;
    // `check_replenish` alone moves `period_start`; every enumerated
    // Ready re-admission rides `check_replenish`; only the demote arm
    // and the two syscall.rs dispatch handoffs keep `replenish`.
    let sc = read_anchor(SC_RS);
    let repl = fn_window(&sc, "fn replenish");
    assert!(
        !repl.contains("period_start"),
        "replenish still touches period_start"
    );
    assert!(repl.contains("self.remaining = self.budget"));
    let check = fn_window(&sc, "fn check_replenish");
    assert!(check.contains("self.period_start = current_tick"));
    assert!(check.contains("self.period_start + self.period"));

    // Every Ready re-admission rides check_replenish: the seven call
    // sites cover unblock, resume, start, fault-reply x3, plus the
    // incumbent-budget consult.
    let body = read_anchor(SCHED_RS);
    assert_eq!(
        body.matches("check_replenish(q.local_ticks)").count(),
        7,
        "check_replenish call-site census drifted"
    );
    // `.replenish(` survivors across kernel/src: the demote arm in
    // scheduler.rs, the two dispatch handoffs in syscall.rs, the
    // internal call inside check_replenish, the mod.rs selftest.
    let mut survivors = Vec::new();
    for f in [SCHED_RS, SC_RS, SYSCALL_RS, "kernel/src/sched/mod.rs"] {
        let t = read_anchor(f);
        for (i, l) in t.lines().enumerate() {
            if l.contains(".replenish(") {
                survivors.push(format!("{f}:{}", i + 1));
            }
        }
    }
    // No other kernel/src file calls .replenish(.
    let listing = git_out(&["grep", "-l", ".replenish(", "--", "kernel/src"]);
    let mut files: Vec<&str> = listing.lines().collect();
    files.sort_unstable();
    assert_eq!(
        files,
        vec![
            "kernel/src/arch/x86_64/syscall.rs",
            "kernel/src/sched/mod.rs",
            "kernel/src/sched/sc.rs",
            "kernel/src/sched/scheduler.rs"
        ],
        "a new .replenish( caller appeared"
    );
    assert_eq!(
        survivors.len(),
        5,
        "replenish call-site census drifted: {survivors:?}"
    );
    for want in [
        format!("{SYSCALL_RS}:791"),
        format!("{SYSCALL_RS}:1115"),
        format!("{SC_RS}:63"),
        "kernel/src/sched/mod.rs:88".to_string(),
    ] {
        assert!(survivors.contains(&want), "replenish site missing: {want}");
    }
    // The scheduler survivor is the demote arm (Running -> Ready at
    // dispatch boundary), not a wake re-admission.
    let demote = survivors
        .iter()
        .find(|s| s.starts_with(SCHED_RS))
        .expect("demote-arm survivor");
    let line_no: usize = demote.rsplit(':').next().unwrap().parse().unwrap();
    let lines: Vec<&str> = body.lines().collect();
    let ctx = lines[line_no - 6..line_no].join("\n");
    assert!(
        ctx.contains("ThreadState::Ready"),
        "the surviving replenish is not the dispatch demote: {ctx}"
    );
}

#[test]
fn sched14_heal_rederived() {
    // F-SCHED-14: resume/start/fault-reply kick publish-then-IPI --
    // the Ready node links under `q`, `drop(q)`, then the remote
    // `cpu_online`-gated `send_preemption_ipi`. The fault-reply kick
    // is gated on `ready_priority.is_some()`.
    let body = read_anchor(SCHED_RS);
    for marker in [
        "fn resume_thread_inner(",
        "fn start_thread_inner(",
        "fn fault_reply_thread_inner(",
    ] {
        let w = fn_window(&body, marker);
        let dq = pos(w, "drop(q)");
        let kick = pos(w, "send_preemption_ipi");
        assert!(dq < kick, "{marker}: IPI precedes the queue drop");
        assert!(
            w[dq..kick].contains("cpu_online"),
            "{marker}: kick not cpu_online-gated"
        );
        assert!(
            w.contains("push_ready_back_inner"),
            "{marker}: publish missing"
        );
    }
    let fault = fn_window(&body, "fn fault_reply_thread_inner(");
    assert!(
        fault.contains("ready_priority.is_some()"),
        "fault-reply kick not gated on the re-queue"
    );
}

#[test]
fn heals_reached_merge_byte_intact() {
    // The lane's heals reached the merge unharmed: sc.rs is
    // byte-identical lane<->merge, and every F-SCHED-12/13/14 needle
    // the lane authored is present at the merge (no union casualty).
    assert_eq!(
        show_at(LANE_TIP, SC_RS),
        show_at(CORR_MERGE, SC_RS),
        "sc.rs union casualty"
    );
    let lane = show_at(LANE_TIP, SCHED_RS);
    let merged = show_at(CORR_MERGE, SCHED_RS);
    for needle in [
        "thread state changed during affinity write",
        "probed_state_held",
        "check_replenish(q.local_ticks)",
        "ready_priority.is_some()",
        "corr-w25-sched-affinity-wake (F-SCHED-13)",
        "corr-w25-sched-affinity-wake (F-SCHED-14)",
    ] {
        let ln = lane.matches(needle).count();
        let mn = merged.matches(needle).count();
        assert!(ln > 0, "lane lacks {needle}");
        assert!(mn >= ln, "merge dropped {needle}: lane {ln} merge {mn}");
    }
}

#[test]
fn union_junctions_byte_honest() {
    // The five additive-append junctions resolved keep-both: zero
    // base-only content lines dropped, and the only lane-only drops
    // are the five ledger rows superseded by more-current values
    // (F-IO-4/5 OPEN->MERGED-on-base; F-SCHED-12/13/14 lane-OPEN
    // -> MERGED-at-merge).
    for f in [TRACK_U, GITIGNORE, LIB_RS, REVIEW_DOC] {
        let base_drops = dropped_lines(FIRST_PARENT, CORR_MERGE, f);
        assert!(
            base_drops.is_empty(),
            "{f}: base lines dropped {base_drops:?}"
        );
    }
    let lane_drops = dropped_lines(LANE_TIP, CORR_MERGE, AUDIT_FINDINGS);
    for l in &lane_drops {
        assert!(
            l.starts_with("| F-IO-4 |")
                || l.starts_with("| F-IO-5 |")
                || l.starts_with("| F-SCHED-12 |")
                || l.starts_with("| F-SCHED-13 |")
                || l.starts_with("| F-SCHED-14 |"),
            "undisclosed ledger line dropped: {l}"
        );
    }
    // TRACK-U union kept every row: merge == base + lane-only delta.
    assert_eq!(rows_at(MERGE_BASE) + 1, rows_at(LANE_TIP));
    assert_eq!(rows_at(CORR_MERGE), 1_252, "TRACK-U union dropped rows");
    assert_eq!(rows_at(CORR_MERGE), rows_at(FIRST_PARENT) + 1);
    assert_eq!(decls_at(CORR_MERGE), 1_466);
    // lib.rs union kept every decl.
    assert!(dropped_lines(FIRST_PARENT, CORR_MERGE, LIB_RS).is_empty());
    assert!(dropped_lines(LANE_TIP, CORR_MERGE, LIB_RS).is_empty());
}

#[test]
fn ledger_canonical_sched_rows() {
    // The canonical 8 sched rows, ALL MERGED, no duplicates:
    // 10/11 -> corr-w25-sched-switch-reap, 12/13/14 -> this lane,
    // 15/16/17 -> corr-w25-sched-nits.
    let ledger = read_anchor(AUDIT_FINDINGS);
    for n in 10..=17 {
        let id = format!("F-SCHED-{n}");
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with(&format!("| {id} |")))
            .collect();
        assert_eq!(rows.len(), 1, "{id}: {} rows (dup/regression)", rows.len());
        let want = match n {
            10 | 11 => "corr-w25-sched-switch-reap",
            12 | 13 | 14 => "corr-w25-sched-affinity-wake",
            _ => "corr-w25-sched-nits",
        };
        assert!(
            rows[0].ends_with(&format!("| {want} | MERGED |")),
            "{id} row tail drifted: {}",
            &rows[0][rows[0].len() - 90..]
        );
    }
}

#[test]
fn review_doc_addenda_append_only() {
    // All three Corrective addenda present, each carrying its
    // `| id | status | closure |` header (the union ate the
    // affinity-wake header once -- restored by integrator heals).
    let doc = read_anchor(REVIEW_DOC);
    for lane in [
        "corr-w25-sched-switch-reap",
        "corr-w25-sched-affinity-wake",
        "corr-w25-sched-nits",
    ] {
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
    // The affinity-wake addendum carries its three CLOSED rows.
    let p = pos(
        &doc,
        "## Corrective addendum (corr-w25-sched-affinity-wake)",
    );
    let sec = &doc[p..];
    for id in ["F-SCHED-12", "F-SCHED-13", "F-SCHED-14"] {
        assert!(
            sec.contains(&format!("| {id} | CLOSED |")),
            "{id} CLOSED row missing"
        );
    }
}

#[test]
fn integrator_edits_disclosed() {
    // The heals commit touches exactly the six disclosed surfaces and
    // every authored edit is the disclosed class.
    let names = name_set(CORR_MERGE, INTEG_HEALS);
    let mut names: Vec<String> = names;
    names.sort();
    assert_eq!(
        names,
        vec![
            AUDIT_FINDINGS.to_string(),
            REVIEW_DOC.to_string(),
            ASCHED_PIN.to_string(),
            SMP_TIMER_PIN.to_string(),
            CORR_PIN.to_string(),
            SSR_PIN.to_string(),
        ],
        "undisclosed heals-commit surface"
    );
    // Every touched pin carries the disclosed re-aim tag.
    for f in [ASCHED_PIN, SMP_TIMER_PIN, SSR_PIN, CORR_PIN] {
        let t = read_anchor(f);
        assert!(
            t.contains("Re-aim (merge-corr-w25-sched-affinity-wake)"),
            "{f} re-aim tag missing"
        );
    }
    // The ledger dedupe kept exactly the canonical rows (verified by
    // ledger_canonical_sched_rows); the addendum header restore is
    // verified by review_doc_addenda_append_only.
}

#[test]
fn r014_cells_live_true() {
    // The three re-derived cells are live-true at review tip and the
    // merge's chain entries sit in the provenance chain.
    let doc = read_anchor(R014_DOC);
    let sched_row = doc
        .lines()
        .find(|l| l.starts_with("| `sched/` |"))
        .expect("sched/ row");
    assert!(sched_row.contains("**9,382**"), "sched/ cell drifted");
    assert!(
        sched_row.contains("Re-aim (merge-corr-w25-sched-affinity-wake): 9,136 -> 9,242"),
        "sched/ chain entry missing"
    );
    let total_row = doc
        .lines()
        .find(|l| l.starts_with("| **total** |"))
        .expect("total row");
    assert!(total_row.contains("**175,459**"), "total cell drifted");
    assert!(total_row.contains("**842**"), "unsafe cell drifted");
    assert!(
        total_row.contains("Re-aim (merge-corr-w25-sched-affinity-wake): 175,164 -> 175,270"),
        "total chain entry missing"
    );
    assert!(
        total_row.contains("Re-aim (merge-corr-w25-sched-affinity-wake): 835 -> 838"),
        "unsafe chain entry missing"
    );
    // Live recounts.
    assert_eq!(dir_loc("kernel/src"), 175_459, "kernel/src dir_loc drifted");
    assert_eq!(dir_loc("kernel/src/sched"), 9_382, "sched dir_loc drifted");
}

#[test]
fn census_at_merge_exact() {
    // Every census figure the merge commits disclose re-derives exact
    // at the merge tree (the unsafe-cell -4 drift is already ledgered
    // F-SSR-REV-2 MERGED upstream -- verified, not re-minted).
    assert_eq!(rows_at(CORR_MERGE), 1_252);
    assert_eq!(decls_at(CORR_MERGE), 1_466);
    assert_eq!(dir_loc_at(CORR_MERGE, "kernel/src"), 175_270);
    assert_eq!(dir_loc_at(CORR_MERGE, "kernel/src/sched"), 9_242);
    assert_eq!(site_count_at(CORR_MERGE), 1_569);
    // The disclosed 838 unsafe cell was off by -4 vs live 842 at the
    // merge: F-SSR-REV-2 already minted that carried-in drift and the
    // integrator healed it (838 -> 842 chain entry, verified live).
    let ledger = read_anchor(AUDIT_FINDINGS);
    let row = ledger
        .lines()
        .find(|l| l.starts_with("| F-SSR-REV-2 |"))
        .expect("F-SSR-REV-2 row");
    assert!(row.ends_with("| MERGED |"), "F-SSR-REV-2 not healed: {row}");
    let live_at_merge = unsafe_at(CORR_MERGE);
    assert_eq!(live_at_merge, 842, "merge-time unsafe recount drifted");
}

#[test]
fn markers_clean_window() {
    // Zero real conflict-marker lines authored across the merge
    // window: the merge diff and the heals diff add no
    // `<<<<<<<`/`=======`/`>>>>>>>`/`|||||||` line.
    for (a, b) in [(FIRST_PARENT, CORR_MERGE), (CORR_MERGE, INTEG_HEALS)] {
        let diff = git_out(&["diff", a, b]);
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
    }
    // No marker lines authored into the reviewed docs surfaces.
    for f in [TRACK_U, AUDIT_FINDINGS, REVIEW_DOC, GITIGNORE, LIB_RS] {
        let t = read_anchor(f);
        for l in t.lines() {
            assert!(
                !(l.starts_with("<<<<<<<") || l.starts_with(">>>>>>>") || l.starts_with("|||||||")),
                "{f} marker line: {l}"
            );
        }
    }
}

#[test]
fn corr_lane_records_present() {
    // The lane's own records surfaces survive at tip: corr doc, pin,
    // evidence dir, sidecar, TRACK-U row, lib.rs admits.
    for f in [
        "docs/tracku/CORR_W25_SCHED_AFFINITY_WAKE.md",
        CORR_PIN,
        "kernel/logs/solo-integration/corr-sched-affinity-wake.cmd.txt",
    ] {
        assert!(repo().join(f).exists(), "{f} missing at tip");
    }
    assert!(repo()
        .join("kernel/logs/corr-w25-sched-affinity-wake")
        .is_dir());
    let tu = read_anchor(TRACK_U);
    assert!(tu.contains("| corr-w25-sched-affinity-wake |"));
    let lib = read_anchor(LIB_RS);
    assert!(lib.contains("\"r_corr_w25_sched_affinity_wake\""));
    assert!(lib.contains("\"| corr-w25-sched-affinity-wake |\""));
    assert!(lib.contains("pub mod r_corr_w25_sched_affinity_wake;"));
    // The corr pin's census cells carry the merge-window re-aim tags
    // (pin-point cells -- later merges re-aimed on top; the chain
    // entries are the disclosure).
    let pin = read_anchor(CORR_PIN);
    for needle in [
        "Re-aim (merge-corr-w25-sched-affinity-wake): fused-tip recount (1_251 +1)",
        "Re-aim (merge-corr-w25-sched-affinity-wake): 175_164 +106 fused",
        "Re-aim (merge-corr-w25-sched-affinity-wake): 9_136 +106 fused",
    ] {
        assert!(
            pin.contains(needle),
            "corr pin chain entry missing: {needle}"
        );
    }
}

#[test]
fn tracku_end_chronology() {
    // The END rows ride merge chronology at review tip (pre-mine):
    // ... affinity-wake -> the four rev-corr lanes -> rev-audit-sched
    // -> corr-w25-ld2-residues -> corr-w25-sched-nits.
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
            "rev-corr-io-amd",
            "rev-corr-io-irte",
            "rev-corr-sched-switch-reap",
            "rev-corr-ld2-bootinfo",
            "rev-audit-sched",
            "corr-w25-ld2-residues",
            "corr-w25-sched-nits",
            "corr-w25-u31r1-records", /* Re-aim (merge-rev-corr-affinity-wake integrator): u31r1-records END row fused between sched-nits and this lane's own; corr-w25-sched-affinity-wake fell out of the 9-tail */
            "rev-corr-affinity-wake",
        ],
        "END chronology drifted"
    );
}

#[test]
fn census_cells_live() {
    // This lane's own census cells at tip: TRACK-U rows 1_259 +1
    // (my END row), lib.rs decls 1_473 +1 (my decl), fn defect_ sites
    // unchanged (this pin carries zero), kernel/src dir_loc unchanged
    // (records-only lane).
    let tu = read_anchor(TRACK_U);
    let rows = tu.lines().filter(|l| l.starts_with("| ")).count();
    assert_eq!(
        rows,
        1_261, /* Re-aim (merge-rev-corr-affinity-wake integrator): fused-tip 1_260 + corr-w25-u31r1-records row */
        "TRACK-U row census drifted"
    ); /* Re-aim (rev-corr-affinity-wake): +1 lane END row */
    let lib = read_anchor(LIB_RS);
    let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
    assert_eq!(
        decls,
        1_475, /* Re-aim (merge-rev-corr-affinity-wake integrator): fused-tip 1_474 + corr-w25-u31r1-records decl */
        "lib.rs decl census drifted"
    ); /* Re-aim (rev-corr-affinity-wake): +1 lane END decl */
    // This file references the literal in comments/matchers but
    // defines zero defect fns.
    assert_eq!(
        read_anchor(PIN_RS).matches("\nfn defect_").count(),
        0,
        "this pin must define zero defect fns"
    );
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
    assert_eq!(sites, 1_623, "defect_ site census drifted");
    /* Re-aim (rev-corr-affinity-wake): tip census 1_623 incl. this file's five textual references */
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
    // MODS sorted seat: r_rev_cnode_gates_d1 < mine <
    // r_rev_corr_cap_lifecycle_rev.
    let lib = read_anchor(LIB_RS);
    let mods: Vec<&str> = lib
        .lines()
        .filter(|l| l.trim_start().starts_with('"'))
        .filter_map(|l| l.split('"').nth(1))
        .collect();
    let i = mods
        .iter()
        .position(|m| *m == "r_rev_corr_affinity_wake")
        .expect("MODS seat");
    assert_eq!(mods[i - 1], "r_rev_cnode_gates_d1");
    assert_eq!(mods[i + 1], "r_rev_corr_cap_lifecycle_rev");

    // ROWS pair-adjacent after the corr row.
    let rows: Vec<&str> = lib
        .lines()
        .filter(|l| l.contains("| "))
        .filter_map(|l| l.split('"').nth(1))
        .collect();
    let ri = rows
        .iter()
        .position(|r| *r == "| corr-w25-sched-affinity-wake |")
        .expect("corr row seat");
    assert_eq!(
        rows[ri + 1],
        "| rev-corr-affinity-wake |",
        "rev-corr row must sit pair-adjacent after the corr row"
    );

    // The END decl carries the successor_admits lane comment and is
    // the file's last `pub mod`.
    let needle = "pub mod r_rev_corr_affinity_wake;";
    let last_decl = lib.rfind(needle).expect("END decl missing");
    let after = &lib[last_decl + needle.len()..];
    assert!(
        !after.contains("pub mod "),
        "another decl follows mine (unaccounted)"
    );
    let prior = &lib[..last_decl];
    assert!(
        prior[prior.rfind("// rev-corr-affinity-wake").unwrap_or(0)..].contains("Decl at END"),
        "lane comment block missing"
    );

    // TRACK-U END row.
    let tu = read_anchor(TRACK_U);
    let tail = tu.lines().last().unwrap_or("");
    assert!(
        tail.starts_with("| rev-corr-affinity-wake |"),
        "TRACK-U END row"
    );

    // .gitignore negations: brace line + unbraced twins + sidecar.
    let gi = read_anchor(GITIGNORE);
    for needle in [
        "!kernel/logs/rev-corr-affinity-wake/**/*.{log,txt}",
        "!kernel/logs/rev-corr-affinity-wake/**/*.log",
        "!kernel/logs/rev-corr-affinity-wake/**/*.txt",
        "!kernel/logs/solo-integration/rev-corr-affinity-wake.cmd.txt",
    ] {
        assert!(gi.contains(needle), ".gitignore missing {needle}");
    }

    // No findings were minted: the ledger carries no section for this
    // lane (SOUND 0n -- nothing to append).
    let ledger = read_anchor(AUDIT_FINDINGS);
    assert!(
        !ledger.contains("### rev-corr-affinity-wake findings"),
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
        if l.contains("rev-corr-affinity-wake") {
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
        "kernel/logs/corr-w25-sched-affinity-wake/abi-freeze.txt",
    );
    assert!(rec.contains("PASS"), "corr abi-freeze receipt");
    let doc = show_at(CORR_MERGE, "docs/tracku/CORR_W25_SCHED_AFFINITY_WAKE.md");
    assert!(doc.contains("check-abi-freeze"), "corr doc gate receipt");
    assert!(
        repo().join("tools/check-abi-freeze.sh").exists(),
        "gate script missing"
    );
    // This lane observed the gate too -- the verbatim tail lives in
    // the sidecar.
    let sc = read_anchor(SIDECAR);
    assert!(sc.contains("check-abi-freeze"), "own gate receipt");
}
