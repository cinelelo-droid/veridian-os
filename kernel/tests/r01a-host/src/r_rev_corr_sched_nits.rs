//! r_rev_corr_sched_nits -- RECORD-ONLY hostile re-verification of
//! the corr-w25-sched-nits merge `185e6acc2` (PR #851; parents
//! `a31b80b39` integration / `1f26404b4` lane tip; merge-base
//! `7926c02b4` = merge rev-audit-sched PR #847) onto
//! `wave1-integration`, reviewed at fused tip `f36095297` (3 merge
//! commits on: corr-w25-u31r1-records, rev-corr-affinity-wake,
//! rev-corr-ld2-residues). The integrator heals ride inside the merge
//! commit itself (union resolution + pin re-aims disclosed in the
//! merge message).
//!
//! Subject: the corr lane's heals of F-SCHED-15 (n -- `LAST_TAIL_US`
//! stored before `execute_switch` let switch+reap cost escape the
//! tail charge into the next incumbent's elapsed), F-SCHED-16 (n --
//! `try_lock else break` abandoned a whole priority level on
//! transient contention), F-SCHED-17 (n -- non-default
//! `pi-inheritance` helpers blocking-locked `THREADS` on
//! hardirq-reachable paths), plus the rev-audit-sched repairs
//! F-SAS-REV-1 (defect_sched15 assert unflippable by construction)
//! and F-SAS-REV-2 (F-SCHED-13 row's stale `4201` cite).
//!
//! The heals re-derive REAL at tip: `timer_tick` publishes
//! `TAIL_START_TSC[cpu]` before `execute_switch(pending)` and
//! `close_switch_tail(cpu, old_idx)` consumes it (swap(0) -> measure
//! -> `LAST_TAIL_US` store -> `THREADS[old_idx].try_lock()` ->
//! `tick_elapsed`) at the last IRQ-time points (pre-`switch_to`,
//! plus the raw-APIC `cpu >= 4` early exit); the no-pending arm
//! keeps the pre-existing direct charge. `PICK_CONTENTION_RETRIES`
//! (8) bounds both contended-arm retries (`try_lock` + decrement +
//! `spin_loop()` + `continue`, residual `break` identical to the
//! pre-heal deferral). All four pi helpers are try_lock-only and the
//! pi-inheritance section sweeps zero blocking `THREADS`
//! acquisitions. The re-authored `exec < store` assert is flippable
//! (red at merge-base, green at merge) and the F-SCHED-13 row drops
//! `4201`.
//!
//! Union audit: the additive-append junctions (.gitignore, TRACK-U,
//! AUDIT_FINDINGS, lib.rs, w25-audit-sched addendum, R0_14) resolved
//! keep-both -- zero base-only content drops anywhere; every
//! one-sided ledger/R0_14 drop is a superseded row restated with a
//! more-current value. `scheduler.rs` is byte-identical lane tip ->
//! merge -> review tip. Integrator merge-side pin edits all carry
//! `Re-aim` tags and match the merge message's disclosed classes
//! (semantic R0_14 fuse, union, census re-aims, OPEN-or-MERGED
//! acceptance).
//!
//! VERDICT: SOUND -- 0c/0M/0m/1n. One (n) finding minted:
//! F-SN-REV-1, the TRACK-U `| corr-w25-sched-nits |` row's Re-aim
//! cell records `9,242 -> 9,385` / `175,270 -> 175,413` -- literals
//! that never existed (true lane-tip recount 9,382 / 175,410
//! attested by the lane's own corr doc, sidecar, R0_14 comment chain
//! and corr pin). Armed defect pin below.
//! This pin asserts on git/text surfaces only -- zero kernel/src
//! bytes.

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

/// Assembled so this file carries zero literal occurrences of the
/// defect-site needle (the census counts the raw literal).
fn site_needle() -> String {
    ["fn ", "defect_"].concat()
}

/// Defect-site census over the top-level host-pin `.rs` files
/// inside rev `rev`'s tree (the `src/*.rs` census recipe).
fn site_count_at(rev: &str) -> usize {
    let needle = site_needle();
    let listing = git_out(&[
        "ls-tree",
        "--name-only",
        &format!("{rev}:kernel/tests/r01a-host/src"),
    ]);
    let mut n = 0usize;
    for p in listing.lines() {
        if p.ends_with(".rs") {
            n += show_at(rev, &format!("kernel/tests/r01a-host/src/{p}"))
                .matches(&needle)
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
/// the next `fn ` at column 0 (or `///`/`pub fn` boundary),
/// generous tail.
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

const CORR_MERGE: &str = "185e6acc2e4860c6407f970b102a93cb3b8fed83";
const FIRST_PARENT: &str = "a31b80b39e7a3d80f65b352caf2df994f93df392";
const LANE_TIP: &str = "1f26404b450a6a5964069976eb371e976b361895";
const CORR_LANE_HEAD: &str = "40c0b2a7467ad6770f1f733787a6dbca289ea173";
const MERGE_BASE: &str = "7926c02b4cb20a3dd7487980437fcf5a100bf121";
const REVIEW_TIP: &str = "f3609529793c853a6e98a98db7982d5805c02e19";

const BASE: &str = "f3609529793c853a6e98a98db7982d5805c02e19";
const LANE_HEAD: &str = "e7fe9770b193a24e9a99ed4f2bb334ffa52cdb3b";

const GITIGNORE: &str = ".gitignore";
const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
const AUDIT_FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
const AUDIT_DOC: &str = "docs/tracku/reviews/w25-audit-sched.md";
const CORR_DOC: &str = "docs/tracku/CORR_W25_SCHED_NITS.md";
const R014_DOC: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_sched_nits.rs";
const ASCHED_PIN: &str = "kernel/tests/r01a-host/src/r_audit_sched.rs";
const REV_ASCHED_PIN: &str = "kernel/tests/r01a-host/src/r_rev_audit_sched.rs";
const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
const PIN_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_sched_nits.rs";
const REV_DOC: &str = "docs/tracku/reviews/rev-corr-sched-nits.md";
const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-sched-nits.cmd.txt";
const EVID_DIR: &str = "kernel/logs/rev-corr-sched-nits";
const CORR_SIDECAR: &str = "kernel/logs/solo-integration/corr-sched-nits.cmd.txt";
const CORR_EVID_DIR: &str = "kernel/logs/corr-w25-sched-nits";

fn name_set(a: &str, b: &str) -> Vec<String> {
    git_out(&["diff", "--name-only", a, b])
        .lines()
        .map(str::to_string)
        .collect()
}

fn ledger_row<'a>(ledger: &'a str, id: &str) -> &'a str {
    ledger
        .lines()
        .find(|l| l.starts_with(&format!("| {id} |")))
        .unwrap_or_else(|| panic!("{id} row missing"))
}

#[test]
fn merge_identity_and_window() {
    // Two-parent merge with the disclosed parents; the lane's
    // records commit is its tip's parent; merge-base is the
    // rev-audit-sched merge.
    let parents = git_out(&["log", "-1", "--format=%P", CORR_MERGE]);
    let parents: Vec<&str> = parents.split_whitespace().collect();
    assert_eq!(parents.len(), 2, "merge must be two-parent");
    assert_eq!(parents[0], FIRST_PARENT);
    assert_eq!(parents[1], LANE_TIP);
    let base = git_out(&["merge-base", FIRST_PARENT, LANE_TIP]);
    assert_eq!(base.trim(), MERGE_BASE, "merge-base drifted");
    let lp = git_out(&["log", "-1", "--format=%P", LANE_TIP]);
    assert_eq!(
        lp.split_whitespace().collect::<Vec<_>>(),
        vec![CORR_LANE_HEAD],
        "lane tip must be the LANE_HEAD freeze commit"
    );
    git_out(&["merge-base", "--is-ancestor", CORR_LANE_HEAD, LANE_TIP]);
    git_out(&["merge-base", "--is-ancestor", CORR_MERGE, REVIEW_TIP]);
    // The lane's heals reached the merge byte-intact: scheduler.rs
    // is identical at lane tip, merge, and review tip.
    assert_eq!(
        show_at(LANE_TIP, SCHED_RS),
        show_at(CORR_MERGE, SCHED_RS),
        "scheduler.rs union casualty"
    );
    assert_eq!(show_at(CORR_MERGE, SCHED_RS), show_at(REVIEW_TIP, SCHED_RS));
}

#[test]
fn sched15_heal_rederived() {
    // F-SCHED-15: `timer_tick` publishes the open tail window into
    // `TAIL_START_TSC[cpu]` BEFORE `execute_switch(pending)`;
    // `close_switch_tail(cpu, old_idx)` consumes it at the last
    // IRQ-time points and charges the OUTGOING thread via
    // try_lock + `tick_elapsed`.
    let body = read_anchor(SCHED_RS);
    assert!(
        body.contains("static TAIL_START_TSC"),
        "window holder missing"
    );
    // Publish precedes the switch inside timer_tick's pending arm.
    let publish = pos(
        &body,
        "TAIL_START_TSC[cpu].store(tail_start_tsc, Ordering::Release)",
    );
    let exec = pos(&body, "execute_switch(pending);");
    assert!(publish < exec, "window publish must precede the switch");
    assert!(
        body[publish - 800..publish].contains("if tail_start_tsc != 0"),
        "publish not gated on an open window"
    );
    // The no-pending arm keeps the pre-existing direct charge.
    let else_arm = &body[exec..exec + 600.min(body.len() - exec)];
    assert!(
        else_arm.contains("else if tail_start_tsc != 0"),
        "no-pending arm lost the direct charge"
    );
    // The consumer: close_switch_tail swap-consumes, measures,
    // publishes LAST_TAIL_US, charges outgoing via try_lock.
    let tail = fn_window(&body, "fn close_switch_tail(");
    assert!(
        tail.contains("TAIL_START_TSC[cpu].swap(0"),
        "not consume-once"
    );
    assert!(
        tail.contains("LAST_TAIL_US[cpu].store(tail_us"),
        "LAST_TAIL_US store"
    );
    assert!(
        tail.contains("THREADS[old_idx].try_lock()"),
        "F-SCHED-4 try_lock"
    );
    assert!(tail.contains("tick_elapsed(tail_us)"), "outgoing charge");
    // Exactly two call sites: the raw-APIC `cpu >= 4` early exit
    // and immediately before `switch_to`.
    let calls: Vec<usize> = body
        .match_indices("close_switch_tail(cpu, old_idx)")
        .map(|(i, _)| i)
        .collect();
    assert_eq!(calls.len(), 2, "close_switch_tail call-site census");
    assert!(
        body[calls[0] - 120..calls[0]].contains("if cpu >= 4"),
        "first site is not the raw-APIC early exit"
    );
    assert!(
        body[calls[1]..calls[1] + 300].contains("switch_to(old_ctx, new_ctx)"),
        "second site is not the pre-switch_to point"
    );
    // The re-authored ordering needle the audit pin asserts: first
    // `execute_switch(pending);` precedes the first `LAST_TAIL_US`
    // store (now the else-arm's, :2811).
    let store = pos(&body, "LAST_TAIL_US[cpu].store(tail_us");
    assert!(exec < store, "healed ordering lost");
    // And at merge-base the ordering was the defect's: the store
    // preceded the switch -- the pin was red pre-heal (flippable).
    let base = show_at(MERGE_BASE, SCHED_RS);
    let b_exec = base.find("execute_switch(pending);").expect("base exec");
    let b_store = base
        .find("LAST_TAIL_US[cpu].store(tail_us")
        .expect("base store");
    assert!(b_store < b_exec, "merge-base was not defect-live");
}

#[test]
fn sched16_heal_rederived() {
    // F-SCHED-16: `PICK_CONTENTION_RETRIES` (8) bounds the
    // contended-arm retry in pick_next_inner AND the steal-scan
    // twin; a still-busy node defers exactly as before.
    let body = read_anchor(SCHED_RS);
    assert!(
        body.contains("const PICK_CONTENTION_RETRIES: usize = 8"),
        "bound constant missing/drifted"
    );
    // The retry construction appears exactly twice (pick arm
    // `contention_budget` + steal twin `steal_budget`), each:
    // try_lock -> budget decrement -> spin_loop -> continue ->
    // residual break.
    for (budget, init) in [
        (
            "contention_budget",
            "let mut contention_budget = PICK_CONTENTION_RETRIES;",
        ),
        (
            "steal_budget",
            "let mut steal_budget = PICK_CONTENTION_RETRIES;",
        ),
    ] {
        assert!(body.contains(init), "{budget} bound init missing");
        let dec = format!("{budget} -= 1");
        let r = pos(&body, &dec);
        let w = &body[r - 400..(r + 400).min(body.len())];
        assert!(
            w.contains("try_lock"),
            "{budget} retry arm lost the try_lock"
        );
        assert!(
            w.contains("core::hint::spin_loop()"),
            "{budget} retry arm lost spin_loop"
        );
        assert!(
            w.contains("continue"),
            "{budget} retry arm lost the re-poll"
        );
        // The deferral semantics are unchanged: after the bound the
        // arm still `break`s out of the level scan.
        assert!(
            w.contains("break"),
            "{budget} residual deferral break missing"
        );
    }
    // The bound is actually bounded: `usize` const initialized once
    // per scan, decremented monotonically, no reset site.
    assert_eq!(
        body.matches("PICK_CONTENTION_RETRIES").count(),
        3,
        "bound reference census (def + 2 budget inits) drifted"
    );
}

#[test]
fn sched17_heal_rederived() {
    // F-SCHED-17: all four pi helpers acquire `THREADS` via
    // try_lock only; the whole pi-inheritance section sweeps zero
    // blocking acquisitions.
    let body = read_anchor(SCHED_RS);
    for helper in [
        "fn pi_placement_priority(",
        "fn pi_offer_chain(",
        "fn pi_release_at(",
        "fn pi_move_donation(",
    ] {
        let start = pos(&body, helper);
        let rest = &body[start..];
        let end = rest[1..]
            .find("\nfn ")
            .map(|i| i + 1)
            .unwrap_or(rest.len())
            .min(rest.len());
        let w = &rest[..end];
        assert!(w.contains("try_lock"), "{helper} has no try_lock");
        assert_eq!(
            w.matches(".lock()").count(),
            0,
            "{helper} still has a blocking .lock()"
        );
    }
    // Placement falls back to the caller's base priority.
    let place = fn_window(&body, "fn pi_placement_priority(");
    assert!(
        place.contains("unwrap_or(fallback)"),
        "placement fallback lost"
    );
    // The helpers ride the non-default feature.
    let gate = &body[pos(&body, "pi-inheritance") - 400..pos(&body, "pi-inheritance") + 400];
    assert!(gate.contains("feature"), "feature gate missing");
    // Sweep: the pi-inheritance section (first helper through
    // `fn drain_push_mailbox`) holds no blocking .lock() anywhere
    // on these hardirq-reachable helpers.
    let lo = pos(&body, "fn pi_placement_priority(");
    let hi = pos(&body, "fn drain_push_mailbox(");
    assert!(lo < hi, "pi section bounds inverted");
    let section = &body[lo..hi];
    assert_eq!(
        section.matches(".lock()").count(),
        0,
        "blocking THREADS acquisition remains in the pi section"
    );
}

#[test]
fn sasrev1_repair_flippable() {
    // F-SAS-REV-1: the audit pin's defect_sched15 assert is
    // re-authored against the FIRST `execute_switch(pending);`
    // with a Re-aim tag; the unflippable conjunction
    // (`body[store..]` + `store > exec`) is gone.
    let pin = read_anchor(ASCHED_PIN);
    let w = fn_window(
        &pin,
        &["fn ", "defect_sched15_switch_cost_outside_tail"].concat(),
    );
    assert!(
        w.contains("Re-aim (corr-w25-sched-nits, F-SAS-REV-1)"),
        "re-aim tag missing"
    );
    assert!(w.contains("exec < store"), "ordering assert missing");
    assert!(
        !(w.contains("body[store..]") && w.contains("store > exec")),
        "unflippable conjunction survives"
    );
    // Flippable proven in-window: at merge-base the assert fails
    // (store before exec -- defect live); at the merge it passes.
    // (sched15_heal_rederived carries the ordering receipts.)
}

#[test]
fn sasrev2_repair_row_clean() {
    // F-SAS-REV-2: the F-SCHED-13 ledger row drops the stale `4201`
    // cite and stays `| corr-w25-sched-affinity-wake | MERGED |`.
    let ledger = read_anchor(AUDIT_FINDINGS);
    let row = ledger_row(&ledger, "F-SCHED-13");
    assert!(!row.contains("4201"), "stale 4201 cite present: {row}");
    assert!(
        row.ends_with("| corr-w25-sched-affinity-wake | MERGED |"),
        "row tail drifted: {row}"
    );
    // The repair reached the merge byte-intact and survives at tip.
    for rev in [LANE_TIP, CORR_MERGE, REVIEW_TIP] {
        let l = show_at(rev, AUDIT_FINDINGS);
        let r = ledger_row(&l, "F-SCHED-13");
        assert!(!r.contains("4201"), "{rev}: 4201 cite present");
    }
}

#[test]
fn union_junctions_byte_honest() {
    // The additive-append junctions resolved keep-both: zero
    // base-only content lines dropped on the four pure-append
    // surfaces; the ledger/R0_14 drops are all superseded rows
    // restated with more-current values.
    for f in [TRACK_U, GITIGNORE, LIB_RS, AUDIT_DOC] {
        assert!(
            dropped_lines(FIRST_PARENT, CORR_MERGE, f).is_empty(),
            "{f}: base lines dropped"
        );
        assert!(
            dropped_lines(LANE_TIP, CORR_MERGE, f).is_empty(),
            "{f}: lane lines dropped"
        );
    }
    // The corr doc is lane-authored (absent at first parent):
    // lane->merge keep-both only.
    assert!(
        dropped_lines(LANE_TIP, CORR_MERGE, CORR_DOC).is_empty(),
        "corr doc: lane lines dropped"
    );
    // AUDIT_FINDINGS: every one-sided drop is a findings row
    // superseded by a restated MERGED row.
    for l in dropped_lines(FIRST_PARENT, CORR_MERGE, AUDIT_FINDINGS)
        .iter()
        .chain(dropped_lines(LANE_TIP, CORR_MERGE, AUDIT_FINDINGS).iter())
    {
        assert!(
            l.starts_with("| F-SCHED-13 |")
                || l.starts_with("| F-SCHED-15 |")
                || l.starts_with("| F-SCHED-16 |")
                || l.starts_with("| F-SCHED-17 |")
                || l.starts_with("| F-SAS-REV-1 |")
                || l.starts_with("| F-SAS-REV-2 |")
                || l.starts_with("| F-LD2-2 |")
                || l.starts_with("| F-LD2-4 |")
                || l.starts_with("| F-LD2-5 |"),
            "undisclosed ledger line dropped: {l}"
        );
    }
    // R0_14: every one-sided drop is a census row re-aimed to a
    // newer value (all start with `| ` and carry `Re-aim (`).
    for l in dropped_lines(FIRST_PARENT, CORR_MERGE, R014_DOC)
        .iter()
        .chain(dropped_lines(LANE_TIP, CORR_MERGE, R014_DOC).iter())
    {
        assert!(
            l.starts_with("| ") && l.contains("Re-aim ("),
            "undisclosed R0_14 line dropped: {l}"
        );
    }
    // TRACK-U union kept every row: merge == P1 rows + the lane's.
    assert_eq!(rows_at(CORR_MERGE), 1_259, "TRACK-U union dropped rows");
    assert_eq!(rows_at(CORR_MERGE), rows_at(FIRST_PARENT) + 1);
    assert_eq!(rows_at(LANE_TIP), rows_at(MERGE_BASE) + 1);
    assert_eq!(decls_at(CORR_MERGE), 1_473);
    // lib.rs union kept every decl.
    assert!(dropped_lines(FIRST_PARENT, CORR_MERGE, LIB_RS).is_empty());
    assert!(dropped_lines(LANE_TIP, CORR_MERGE, LIB_RS).is_empty());
}

#[test]
fn integrator_edits_disclosed() {
    // The merge-side pin edits all carry the disclosed re-aim
    // classes: the corr pin's census cells are re-aimed with the
    // `merge-corr-w25-sched-nits integrator` tag and the two
    // ledger-want relaxations ride the merge message's disclosed
    // `OPEN-or-MERGED acceptance` class.
    let msg = git_out(&["log", "-1", "--format=%B", CORR_MERGE]);
    assert!(msg.contains("Integrator heals:"), "heals undisclosed");
    assert!(msg.contains("OPEN-or-MERGED"), "ledger relax undisclosed");
    assert!(msg.contains("R0_14"), "R0_14 fuse undisclosed");
    let pin = show_at(CORR_MERGE, CORR_PIN);
    assert!(
        pin.contains("Re-aim (merge-corr-w25-sched-nits integrator)"),
        "corr pin re-aim tag missing"
    );
    assert!(pin.contains("| MERGED |"), "OPEN-or-MERGED relax missing");
    // The lane-authored F-SAS-REV-1 re-aim in r_audit_sched reached
    // the merge byte-intact (lane tag, not an integrator edit).
    assert_eq!(
        show_at(LANE_TIP, ASCHED_PIN),
        show_at(CORR_MERGE, ASCHED_PIN),
        "audit pin union casualty"
    );
    // The merge-side diff on the corr pin is confined to the
    // disclosed classes: every '+' line is a re-aim tag, a census
    // literal, or the OPEN-or-MERGED relax.
    let diff = git_out(&["diff", LANE_TIP, CORR_MERGE, "--", CORR_PIN]);
    for l in diff
        .lines()
        .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
    {
        let b = &l[1..];
        assert!(
            b.contains("Re-aim (merge-corr-w25-sched-nits integrator)")
                || b.contains("| MERGED |")
                || b.trim_start().starts_with("assert_eq!")
                || b.trim_start().starts_with("assert!(")
                || b.trim_start().starts_with(')')
                || b.trim() == "rows,"
                || b.trim() == "decls,"
                || b.trim() == "sites,"
                || b.trim_start().starts_with("dir_loc(")
                || b.trim_start().starts_with("1_")
                || b.trim_start().starts_with("175_")
                || b.contains("TRACK-U row census drifted")
                || b.contains("lib.rs decl census drifted")
                || b.contains("defect-site census drifted")
                || b.contains("kernel/src dir_loc drifted")
                || b.trim().is_empty(),
            "undisclosed corr-pin edit: {l}"
        );
    }
}

#[test]
fn ledger_canonical_sched_rows() {
    // The canonical 8 sched rows, ALL MERGED, no duplicates, right
    // assignees -- plus the two rev-audit-sched repair rows this
    // lane closed.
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
    for id in ["F-SAS-REV-1", "F-SAS-REV-2"] {
        let row = ledger_row(&ledger, id);
        assert!(
            row.ends_with("| corr-w25-sched-nits | MERGED |"),
            "{id} row tail drifted: {row}"
        );
    }
}

#[test]
fn audit_doc_addendum_consistent() {
    // The corr lane's addendum in w25-audit-sched.md cites the true
    // healed literals (9,382 / 175,410) -- the same values the corr
    // doc, the R0_14 comment chain, and the corr pin's own
    // live_census_cells assert. This is the attestation surface the
    // minted finding is measured against.
    let doc = read_anchor(AUDIT_DOC);
    let p = pos(&doc, "## Corrective addendum (corr-w25-sched-nits)");
    let after = &doc[p..];
    let next = after["## Corrective addendum (corr-w25-sched-nits)".len()..]
        .find("## Corrective addendum")
        .map(|i| i + "## Corrective addendum (corr-w25-sched-nits)".len())
        .unwrap_or(after.len());
    let sec = &after[..next];
    assert!(sec.contains("| id | status | closure |"), "addendum header");
    for id in [
        "F-SCHED-15",
        "F-SCHED-16",
        "F-SCHED-17",
        "F-SAS-REV-1",
        "F-SAS-REV-2",
    ] {
        assert!(
            sec.contains(&format!("| {id} | CLOSED |")),
            "{id} CLOSED row missing"
        );
    }
    // True-value attestations on all carriers.
    assert!(
        read_anchor(CORR_DOC).contains("9,382"),
        "corr doc true literal"
    );
    let r0 = read_anchor(R014_DOC);
    assert!(r0.contains("9,242 -> 9,382"), "R0_14 sched chain entry");
    assert!(r0.contains("175,270 -> 175,410"), "R0_14 total chain entry");
    let pin = read_anchor(CORR_PIN);
    assert!(pin.contains("9_382"), "corr pin sched want");
}

#[test]
fn r014_cells_live_true() {
    // The four re-derived cells are live-true at review tip and the
    // merge's chain entries sit in the provenance chain.
    let doc = read_anchor(R014_DOC);
    let sched_row = doc
        .lines()
        .find(|l| l.starts_with("| `sched/` |"))
        .expect("sched/ row");
    assert!(sched_row.contains("**9,382**"), "sched/ cell drifted");
    assert!(
        sched_row.contains("9,242 -> 9,382"),
        "sched/ chain entry missing"
    );
    let total_row = doc
        .lines()
        .find(|l| l.starts_with("| **total** |"))
        .expect("total row");
    assert!(total_row.contains("**175,459**"), "total cell drifted");
    assert!(total_row.contains("**842**"), "unsafe cell drifted");
    assert!(
        total_row.contains("175,319 -> 175,459"),
        "total chain entry missing"
    );
    let top_row = doc
        .lines()
        .find(|l| l.starts_with("| top-level"))
        .expect("top-level row");
    assert!(top_row.contains("**8,358**"), "top-level cell drifted");
    assert!(
        top_row.contains("8,358 -> 8,358"),
        "top-level chain entry missing"
    );
    // Live recounts (records-only tip fusions since the merge).
    assert_eq!(dir_loc("kernel/src"), 175_459, "kernel/src dir_loc drifted");
    assert_eq!(dir_loc("kernel/src/sched"), 9_382, "sched dir_loc drifted");
    assert_eq!(unsafe_at(REVIEW_TIP), 842, "unsafe recount drifted");
}

#[test]
fn census_at_merge_exact() {
    // Every census figure re-derives exact at the merge tree.
    assert_eq!(rows_at(CORR_MERGE), 1_259);
    assert_eq!(decls_at(CORR_MERGE), 1_473);
    assert_eq!(site_count_at(CORR_MERGE), 1_618);
    assert_eq!(dir_loc_at(CORR_MERGE, "kernel/src"), 175_459);
    assert_eq!(dir_loc_at(CORR_MERGE, "kernel/src/sched"), 9_382);
    assert_eq!(unsafe_at(CORR_MERGE), 842);
}

#[test]
fn markers_clean_window() {
    // Zero real conflict-marker lines authored across the merge
    // window: no `<<<<<<<`/`=======`/`>>>>>>>`/`|||||||` line added.
    for (a, b) in [(FIRST_PARENT, CORR_MERGE), (LANE_TIP, CORR_MERGE)] {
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
    for f in [
        TRACK_U,
        AUDIT_FINDINGS,
        AUDIT_DOC,
        CORR_DOC,
        GITIGNORE,
        LIB_RS,
    ] {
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
fn corr_records_provenance() {
    // The lane's own records surfaces survive at tip: corr doc,
    // pin, evidence dir, sidecar, TRACK-U row, lib.rs admits.
    for f in [CORR_DOC, CORR_PIN, CORR_SIDECAR] {
        assert!(repo().join(f).exists(), "{f} missing at tip");
    }
    assert!(
        repo().join(CORR_EVID_DIR).is_dir(),
        "corr evidence dir missing"
    );
    // The sidecar is consistent with the evidence set: non-empty,
    // names the gates, and the evidence dir holds the receipts.
    let sc = read_anchor(CORR_SIDECAR);
    assert!(sc.len() > 500, "corr sidecar under-filled");
    assert!(sc.contains("== head leg"), "sidecar lacks suite record");
    let evid: Vec<String> = std::fs::read_dir(repo().join(CORR_EVID_DIR))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(evid.len() >= 5, "evidence set thin: {evid:?}");
    assert!(
        evid.iter().any(|n| n.contains("abi-freeze")),
        "abi-freeze receipt missing: {evid:?}"
    );
    // The corr pin's merge-window re-aim cells carry the integrator
    // tags (pin-point cells -- later merges re-aim on top).
    let pin = read_anchor(CORR_PIN);
    for needle in [
        "Re-aim (merge-corr-w25-sched-nits integrator): fused-tip 1_258",
        "Re-aim (merge-corr-w25-sched-nits integrator): fused-tip 1_472",
        "Re-aim (merge-corr-w25-sched-nits integrator): 175_410 + 49",
    ] {
        assert!(
            pin.contains(needle),
            "corr pin chain entry missing: {needle}"
        );
    }
    let tu = read_anchor(TRACK_U);
    assert!(tu.contains("| corr-w25-sched-nits |"));
    let lib = read_anchor(LIB_RS);
    assert!(lib.contains("\"r_corr_w25_sched_nits\""));
    assert!(lib.contains("\"| corr-w25-sched-nits |\""));
    assert!(lib.contains("pub mod r_corr_w25_sched_nits;"));
}

#[test]
fn tracku_end_chronology() {
    // The END rows ride merge chronology at review tip (pre-mine):
    // ... sched-nits corr -> u31r1-records -> affinity-wake rev ->
    // ld2-residues rev.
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
            "rev-corr-sched-switch-reap",
            "rev-corr-ld2-bootinfo",
            "rev-audit-sched",
            "corr-w25-ld2-residues",
            "corr-w25-sched-nits",
            "corr-w25-u31r1-records",
            "rev-corr-affinity-wake",
            "rev-corr-ld2-residues",
            "rev-corr-sched-nits",
        ],
        "END chronology drifted"
    );
}

#[test]
fn census_cells_live() {
    // This lane's own census cells at tip: TRACK-U rows 1_262 +1
    // (my END row), lib.rs decls 1_476 +1 (my decl), defect sites
    // 1_629 +mine (this pin's single defect fn), kernel/src dir_loc
    // and unsafe unchanged (records-only lane).
    let tu = read_anchor(TRACK_U);
    let rows = tu.lines().filter(|l| l.starts_with("| ")).count();
    assert_eq!(
        rows, 1_263, /* Re-aim (rev-corr-sched-nits): fused-tip 1_262 + my END row */
        "TRACK-U row census drifted"
    );
    let lib = read_anchor(LIB_RS);
    let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
    assert_eq!(
        decls, 1_477, /* Re-aim (rev-corr-sched-nits): fused-tip 1_476 + my END decl */
        "lib.rs decl census drifted"
    );
    let needle = site_needle();
    let mine = read_anchor(PIN_RS).matches(&needle).count();
    assert_eq!(mine, 1, "this pin carries exactly its defect fn");
    let mut sites = 0usize;
    for e in std::fs::read_dir(repo().join("kernel/tests/r01a-host/src")).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "rs") {
            sites += std::fs::read_to_string(&p)
                .unwrap()
                .matches(&needle)
                .count();
        }
    }
    assert_eq!(
        sites,
        1_629 + mine, /* Re-aim (rev-corr-sched-nits): fused-tip 1_629 + my defect fn */
        "defect-site census drifted"
    );
    assert_eq!(dir_loc("kernel/src"), 175_459, "kernel/src dir_loc drifted");
    assert_eq!(dir_loc("kernel/src/sched"), 9_382, "sched dir_loc drifted");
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
                || *n == AUDIT_FINDINGS
                || n.starts_with(&format!("{EVID_DIR}/")),
            "undisclosed lane surface: {n}"
        );
    }
}

#[test]
fn rev_corr_bookkeeping_and_ascii() {
    // MODS sorted seat: r_rev_corr_pmm_freedoc < mine <
    // r_rev_corr_sched_switch_reap.
    let lib = read_anchor(LIB_RS);
    let mods: Vec<&str> = lib
        .lines()
        .filter(|l| l.trim_start().starts_with('"'))
        .filter_map(|l| l.split('"').nth(1))
        .collect();
    let i = mods
        .iter()
        .position(|m| *m == "r_rev_corr_sched_nits")
        .expect("MODS seat");
    assert_eq!(mods[i - 1], "r_rev_corr_pmm_freedoc");
    assert_eq!(mods[i + 1], "r_rev_corr_sched_switch_reap");

    // ROWS pair-adjacent after the corr row.
    let rows: Vec<&str> = lib
        .lines()
        .filter(|l| l.contains("| "))
        .filter_map(|l| l.split('"').nth(1))
        .collect();
    let ri = rows
        .iter()
        .position(|r| *r == "| corr-w25-sched-nits |")
        .expect("corr row seat");
    assert_eq!(
        rows[ri + 1],
        "| rev-corr-sched-nits |",
        "rev-corr row must sit pair-adjacent after the corr row"
    );

    // The END decl carries the successor_admits lane comment and is
    // the file's last `pub mod`.
    let needle = "pub mod r_rev_corr_sched_nits;";
    let last_decl = lib.rfind(needle).expect("END decl missing");
    let after = &lib[last_decl + needle.len()..];
    assert!(
        !after.contains("pub mod "),
        "another decl follows mine (unaccounted)"
    );
    let prior = &lib[..last_decl];
    assert!(
        prior[prior.rfind("// Lane rev-corr-sched-nits").unwrap_or(0)..].contains("Decl at END"),
        "lane comment block missing"
    );

    // TRACK-U END row.
    let tu = read_anchor(TRACK_U);
    let tail = tu.lines().last().unwrap_or("");
    assert!(
        tail.starts_with("| rev-corr-sched-nits |"),
        "TRACK-U END row"
    );

    // .gitignore negations: brace line + unbraced twins + sidecar.
    let gi = read_anchor(GITIGNORE);
    for needle in [
        "!kernel/logs/rev-corr-sched-nits/**/*.{log,txt}",
        "!kernel/logs/rev-corr-sched-nits/**/*.log",
        "!kernel/logs/rev-corr-sched-nits/**/*.txt",
        "!kernel/logs/solo-integration/rev-corr-sched-nits.cmd.txt",
    ] {
        assert!(gi.contains(needle), ".gitignore missing {needle}");
    }

    // The minted finding is ledgered: section + OPEN row.
    let ledger = read_anchor(AUDIT_FINDINGS);
    assert!(
        ledger.contains("### rev-corr-sched-nits findings"),
        "findings section missing"
    );
    let row = ledger_row(&ledger, "F-SN-REV-1");
    // Re-aim: status-normalized tail -- the integrator may cure the finding
    // integrator-side and stamp MERGED; accept either tail.
    assert!(
        row.ends_with("| rev-corr-sched-nits | OPEN |")
            || row.ends_with("| rev-corr-sched-nits | MERGED |"),
        "minted row tail drifted: {row}"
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
    for l in lib.lines().chain(tu.lines()).chain(ledger.lines()) {
        if l.contains("rev-corr-sched-nits") || l.contains("F-SN-REV") {
            assert!(l.is_ascii(), "non-ASCII line: {l}");
        }
    }
}

#[test]
fn abi_freeze_gate_observed() {
    // The corr lane's abi-freeze receipt exists at the merge and the
    // review-doc addendum records the gate.
    let rec = show_at(CORR_MERGE, "kernel/logs/corr-w25-sched-nits/abi-freeze.txt");
    assert!(rec.contains("PASS"), "corr abi-freeze receipt");
    let doc = show_at(CORR_MERGE, CORR_DOC);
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

// -------------------------------------------------------------------
// Expected-red defect pins (assert the healed state)
// -------------------------------------------------------------------

/// F-SN-REV-1 (n): the TRACK-U `| corr-w25-sched-nits |` row's
/// Re-aim cell records `R0_14 sched/ 9,242 -> 9,385 + total
/// 175,270 -> 175,413` -- literals that never existed at any rev.
/// The lane's own corr doc, sidecar, R0_14 comment chain and corr
/// pin all attest `9,382` / `175,410` (the lane-tip recount), and
/// at the merge the fused cells read `9,382` / `175,459` (verified
/// live). Imprecise-literal records defect on a healable carrier
/// (TRACK-U row cells healed by the F-U31R1-REV-2 precedent),
/// authored by lane commit `40c0b2a74`, reaching the merge
/// byte-intact, undisclosed, and unchecked by any pin. Heal =
/// re-derive the cell to the true literals.
#[test]
fn defect_n_snrev1_tracku_r014_cell_wrong_literals() {
    // Frozen in-window facts (true forever): the lane authored the
    // wrong literals and they reached the merge byte-intact.
    for rev in [LANE_TIP, CORR_MERGE] {
        let tu = show_at(rev, TRACK_U);
        let row = tu
            .lines()
            .find(|l| l.starts_with("| corr-w25-sched-nits |"))
            .expect("corr row");
        assert!(row.contains("9,385"), "{rev}: wrong literal missing");
        assert!(row.contains("175,413"), "{rev}: wrong literal missing");
    }
    // The true literals the carrier should have recorded.
    assert!(read_anchor(CORR_DOC).contains("9,382"));
    let r0 = read_anchor(R014_DOC);
    assert!(r0.contains("9,242 -> 9,382") && r0.contains("175,270 -> 175,410"));
    assert_eq!(dir_loc_at(CORR_MERGE, "kernel/src/sched"), 9_382);
    assert_eq!(dir_loc_at(LANE_TIP, "kernel/src/sched"), 9_382);

    // ARMED -- red until a corrective re-derives the cell: the live
    // row must carry no wrong literal (healed state).
    let tu = read_anchor(TRACK_U);
    let row = tu
        .lines()
        .find(|l| l.starts_with("| corr-w25-sched-nits |"))
        .expect("corr row");
    assert!(
        !row.contains("9,385"),
        "F-SN-REV-1 OPEN: sched cell still claims 9,385 vs true 9,382"
    );
    assert!(
        !row.contains("175,413"),
        "F-SN-REV-1 OPEN: total cell still claims 175,413 vs true 175,410"
    );
}
