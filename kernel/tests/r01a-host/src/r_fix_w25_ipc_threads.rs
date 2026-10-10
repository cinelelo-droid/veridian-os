// R01a fix pin -- `fix/w25-ipc-threads` vs the w25-audit-ipc-threads
// findings F-IT-1..4, pinned against the fork base at LANE_FORK.
// Fixes are asserted as source literals in
// kernel/src/sched/scheduler.rs, kernel/src/syscall/mod.rs, and
// kernel/src/ipc/{endpoint.rs,notification.rs}, plus records-surface
// bookkeeping (TRACK-U, FINDINGS ledger reassign, .gitignore
// negations, evidence+sidecar on disk). Audit-side expected-red
// re-aims (verbatim defect literals, lexical spine recount, census
// re-derivation) are the integrator's -- see
// docs/tracku/FIX_W25_IPC_THREADS.md and
// kernel/logs/solo-integration/fix-w25-ipc-threads.cmd.txt.
//
// Evidence: kernel/logs/fix-w25-ipc-threads/
// Sidecar:  kernel/logs/solo-integration/fix-w25-ipc-threads.cmd.txt
// Doc:      docs/tracku/FIX_W25_IPC_THREADS.md

use std::path::Path;
use std::process::Command;

const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_ipc_threads.rs";
const LANE_HEAD: &str = "47e54e4119f2d90be0aa639dc8e69210994a679f"; // frozen in the freeze commit
const LANE_FORK: &str = "628049c2c";
const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
const SYSMOD_RS: &str = "kernel/src/syscall/mod.rs";
const ENDPOINT_RS: &str = "kernel/src/ipc/endpoint.rs";
const NOTIF_RS: &str = "kernel/src/ipc/notification.rs";
const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
const GITIGNORE: &str = ".gitignore";
const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
const AUDIT_DOC: &str = "docs/tracku/AUDIT_IPC_THREADS.md";
const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_ipc_threads.rs";
const FIX_DOC: &str = "docs/tracku/FIX_W25_IPC_THREADS.md";
const SIDECAR: &str = "kernel/logs/solo-integration/fix-w25-ipc-threads.cmd.txt";
const EVIDENCE_DIR: &str = "kernel/logs/fix-w25-ipc-threads";
const MARK: &str = "fix-ipc-threads";

fn repo_root() -> &'static Path {
    Path::new(env!("R01A_HOST_REPO_ROOT"))
}

fn read_rel(rel: &str) -> String {
    let path = repo_root().join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

fn pos(hay: &str, needle: &str) -> usize {
    hay.find(needle)
        .unwrap_or_else(|| panic!("missing needle: {needle:?}"))
}

/// Windowed body slice: `n` chars starting at the first occurrence of
/// `needle` -- the needle is always the bare `fn name(` form so the
/// anchor lands on the declaration token even when the reader passes
/// the `pub`-prefixed shape.
fn body_window<'a>(hay: &'a str, needle: &str, n: usize) -> &'a str {
    let i = pos(hay, needle);
    &hay[i..(i + n).min(hay.len())]
}

fn git(args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo_root())
        .args(args)
        .output()
        .expect("git failed to run");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn merge_base_of(a: &str, b: &str) -> String {
    git(&["merge-base", a, b])
}

fn diff_names(range: &str) -> Vec<String> {
    let out = git(&["diff", "--name-only", range]);
    out.lines().map(|l| l.trim().to_string()).collect()
}

fn assert_ascii(rel: &str) {
    let s = read_rel(rel);
    assert!(s.is_ascii(), "{rel} must be US-ASCII");
}

fn wc_loc(rel: &str) -> usize {
    let b = std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
    let t = String::from_utf8_lossy(&b);
    t.matches('\n').count() + usize::from(!t.is_empty() && !t.ends_with('\n'))
}

fn dir_loc(dir: &str) -> usize {
    let mut total = 0usize;
    let mut stack = vec![repo_root().join(dir)];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).expect("dir") {
            let p = e.expect("dirent").path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                let rel = p
                    .strip_prefix(repo_root())
                    .expect("under root")
                    .to_string_lossy()
                    .to_string();
                total += wc_loc(&rel);
            }
        }
    }
    total
}

fn tracker_row<'a>(tracker: &'a str, mark: &str) -> &'a str {
    let needle = format!("| {mark} |");
    tracker
        .lines()
        .find(|l| l.contains(&needle))
        .unwrap_or_else(|| panic!("no TRACK-U row for {mark}"))
}

fn line_idx(hay: &str, needle: &str) -> usize {
    hay.lines()
        .position(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("no line containing {needle:?}"))
}

/// An erased-entry arm that writes BOTH `head = None;` AND
/// `tail = None;` then `return None;` orphans the live tail: the
/// erasure makes the old head's `next_blocked` unreadable, so the
/// arm cannot tell the queue is non-empty -- the pair-of-cursors
/// truncation guesses it empty. Same shape as the audit pin's
/// `truncation_arms`.
fn truncation_arms(text: &str, head: &str, tail: &str) -> usize {
    let mut count = 0usize;
    for (i, _) in text.match_indices(tail) {
        let back = &text[i.saturating_sub(200)..i];
        let ahead = &text[i..(i + 60).min(text.len())];
        if back.contains(head) && ahead.contains("return None;") {
            count += 1;
        }
    }
    count
}

// ---------------------------------------------------------------------
// F-IT-1 (M): suspend+resume of a reply-waiting CALL client reported a
// phantom success and leaked the pairing -- suspend's commit-evidence
// gate skipped the cancel arm while `reply_thread` stood, and
// `resume_thread_inner` performed no IPC consult, so the resumed
// SYS_CALL door returned the raw saved rax as success while
// `reply_thread` rode a Running thread. The heal consults the standing
// pairing inside resume_thread_inner's own body, before the Ready
// mark: a dead pairing tears (`reply_thread` = None), the reply-lost
// arm resolves the resumed consume to SYS_ERR_IPC_REPLY_LOST, the stale
// deadline is disarmed, and a standing `pending_ipc` (the delivered
// reply) still wins over the flag.
// ---------------------------------------------------------------------
#[test]
fn fix_it1_resume_consults_ipc_pairing() {
    let s = read_rel(SCHED_RS);
    let w = body_window(&s, "fn resume_thread_inner(", 4_000);
    assert!(
        w.contains("reply_thread"),
        "resume_thread_inner must consult the reply pairing"
    );
    assert!(
        w.contains("pending_ipc"),
        "resume_thread_inner must consult pending_ipc"
    );
    assert!(
        w.contains("entry.tcb.reply_thread.is_some()"),
        "the resumed thread's reply pairing is consulted"
    );
    assert!(
        w.contains("ipc_reply_lost = true"),
        "a dead pairing arms the typed reply-lost error"
    );
    let consult = pos(w, "entry.tcb.reply_thread.is_some()");
    let ready = pos(w, "entry.tcb.state = ThreadState::Ready;");
    assert!(
        consult < ready,
        "the pairing consult precedes the Ready mark"
    );
}

// ---------------------------------------------------------------------
// F-IT-2 (M): `reply_owed` is a single-slot bare-index debt that the
// next call's pairing silently overwrote -- every assign site was
// unconditional. The heal gates every arm on `reply_owed.is_none()`:
// a free slot takes the pairing; a busy slot keeps the newest pairing
// and the displaced client's pairing is torn post-hold, resolving to
// the typed SYS_ERR_IPC_REPLY_LOST instead of an indefinite wait.
// ---------------------------------------------------------------------
#[test]
fn fix_it2_reply_owed_busy_gate() {
    let m = read_rel(SYSMOD_RS);
    assert!(
        m.contains("reply_owed.is_none()"),
        "the reply_owed debt arm is gated on a free slot"
    );
    assert!(
        m.contains("fn gate_reply_owed("),
        "the busy-gate helper exists"
    );
    assert!(
        m.contains("fn resolve_displaced_reply_debt("),
        "the displaced-debt resolution helper exists"
    );
    // Every bare assign lives inside an `is_none` arm -- the remaining
    // `reply_owed = Some(...)` sites are the gate's install arms and
    // the helper's own body, never unconditional.
    let bare = m.matches("tcb.reply_owed = Some(").count();
    let gated = m.matches("reply_owed.is_none()").count();
    assert!(
        bare <= gated,
        "bare assigns ({bare}) must sit inside gate arms ({gated})"
    );
    // The verbatim pairing installs are preserved inside their gate
    // arms (the audit pin's defect literals still resolve honestly).
    assert!(
        m.contains("tcb.reply_owed = Some(pending.sender_idx)"),
        "the pair_pending_call install keeps its literal"
    );
    assert!(
        m.contains("tcb.reply_owed = Some(sender_idx)"),
        "the recv-commit install keeps its literal"
    );
}

// ---------------------------------------------------------------------
// F-IT-3 (m): the SYS_RECV resume consumed `pending_ipc` BEFORE the
// `take_ipc_notified` consult -- a bound-signal wake discarded a
// standing message delivery. The heal consults the notified arm first;
// a standing pending survives for its own consume when the signal
// class wins.
// ---------------------------------------------------------------------
#[test]
fn fix_it3_notified_consult_before_take() {
    let m = read_rel(SYSMOD_RS);
    let r = pos(&m, "RECV_RESUME");
    let w = &m[r..(r + 3_000).min(m.len())];
    let notified = w.find("take_ipc_notified");
    let take = w.find("take_pending_ipc");
    assert!(
        notified.is_some() && take.is_some(),
        "both consults live in the RECV_RESUME window"
    );
    assert!(
        notified.unwrap() < take.unwrap(),
        "the notified consult precedes the destructive pending take"
    );
}

// ---------------------------------------------------------------------
// F-IT-4 (m): the pop-family erased-entry arm wrote BOTH head=None AND
// tail=None then `return None;` -- a node whose ThreadEntry is erased
// mid-queue orphaned every live node behind it. The heal reclaims by
// bounded traversal: `prev_blocked` is walked backward from the tail
// cursor (bounded at MAX_THREADS, bound-gated like every neighbor
// write); the deepest live bound node becomes the new head and the
// tail cursor keeps naming the live tail. Only when nothing bound is
// reachable do both cursors die -- honest truncation, zero orphans.
// ---------------------------------------------------------------------
#[test]
fn fix_it4_pop_keeps_tail_cursor() {
    for (file, head, tail) in [
        (
            ENDPOINT_RS,
            "self.send_head = None;",
            "self.send_tail = None;",
        ),
        (
            ENDPOINT_RS,
            "self.recv_head = None;",
            "self.recv_tail = None;",
        ),
        (NOTIF_RS, "self.head = None;", "self.tail = None;"),
    ] {
        let text = read_rel(file);
        let count = truncation_arms(&text, head, tail);
        assert_eq!(count, 0, "{file}: {count} truncation arm(s) for {tail}");
        assert!(
            text.contains("for _ in 0..MAX_THREADS"),
            "{file}: the erased-entry arm reclaims by bounded traversal"
        );
    }
    // The reclaim walks the tail cursor backward -- the deepest live
    // bound node becomes the new head and the tail keeps its name.
    let e = read_rel(ENDPOINT_RS);
    assert!(
        e.contains("let mut cur = self.send_tail;"),
        "pop_send walks tail-ward from the tail cursor"
    );
    assert!(
        e.contains("let mut cur = self.recv_tail;"),
        "pop_recv walks tail-ward from the tail cursor"
    );
    let n = read_rel(NOTIF_RS);
    assert!(
        n.contains("let mut cur = self.tail;"),
        "pop_wait walks tail-ward from the tail cursor"
    );
}

// ---------------------------------------------------------------------
// Witness surfaces: the audit pin and audit doc carry zero lane bytes.
// The FINDINGS ledger is the one sanctioned edit -- the four F-IT rows
// are reassigned to this lane and stay OPEN for the integrator to flip.
// ---------------------------------------------------------------------
#[test]
fn fix_witness_surfaces() {
    assert_ne!(LANE_HEAD, "TBD-UNSET", "freeze commit must pin LANE_HEAD");
    let names = diff_names(&format!("{LANE_FORK}..{LANE_HEAD}"));
    assert!(
        !names.iter().any(|n| n == AUDIT_PIN),
        "the audit pin file is read-only for a fix lane"
    );
    assert!(
        !names.iter().any(|n| n == AUDIT_DOC),
        "the audit doc is read-only for a fix lane"
    );
    let ledger = read_rel(LEDGER);
    let rows: Vec<&str> = ledger
        .lines()
        .filter(|l| l.starts_with("| F-IT-") && !l.starts_with("| F-IT-REV")) /* Re-aim (merge-corr-w25-lsr-doccell): F-IT-REV-* rev rows are siblings, not this lane's four */
        .collect();
    assert_eq!(rows.len(), 4, "all four F-IT findings rows still exist");
    for row in rows {
        assert!(
            row.contains("| fix-w25-ipc-threads |"),
            "each F-IT row names this lane: {row}"
        );
        assert!(
            row.trim_end().ends_with("| MERGED (PR #806) |")
                || row.trim_end().ends_with("| MERGED @8a5974105 |")
                || row.trim_end().ends_with("| OPEN |"),
            "each F-IT row is integrator-flipped or pending: {row}"
        ); /* Re-aim (merge-rev-corr-ipc-pairing): integrator MERGED flips landed on F-IT-1..4 */
    }
}

// ---------------------------------------------------------------------
// Fix doc discloses the heals and the expected-red audit-side pins.
// ---------------------------------------------------------------------
#[test]
fn fix_doc_discloses() {
    let d = read_rel(FIX_DOC);
    for needle in [
        "F-IT-1",
        "F-IT-2",
        "F-IT-3",
        "F-IT-4",
        "expected-red",
        "defective_sites_verbatim_at_pin",
        "census_re_derived_at_pin_point",
        "lexical_spine_recount",
        "integrator",
    ] {
        assert!(d.contains(needle), "fix doc missing {needle:?}");
    }
}

// ---------------------------------------------------------------------
// Window scope: kernel/src delta vs the fork is exactly the granted
// files; the whole lane touches only declared records surfaces.
// ---------------------------------------------------------------------
#[test]
fn fix_window_scope() {
    assert_ne!(LANE_HEAD, "TBD-UNSET", "freeze commit must pin LANE_HEAD");
    let mb = merge_base_of(LANE_FORK, LANE_HEAD);
    assert!(
        mb.starts_with(LANE_FORK),
        "lane head must merge back to the fork point (got {mb})"
    );
    let names = diff_names(&format!("{LANE_FORK}..{LANE_HEAD}"));
    let mut kernel_src: Vec<&String> = names
        .iter()
        .filter(|n| n.starts_with("kernel/src/"))
        .collect();
    kernel_src.sort();
    assert_eq!(
        kernel_src,
        vec![ENDPOINT_RS, NOTIF_RS, SCHED_RS, SYSMOD_RS],
        "kernel/src delta is exactly the four granted files"
    );
    for n in &names {
        let declared = *n == SCHED_RS
            || *n == SYSMOD_RS
            || *n == ENDPOINT_RS
            || *n == NOTIF_RS
            || *n == SELF_RS
            || *n == LIB_RS
            || *n == TRACKER
            || *n == GITIGNORE
            || *n == LEDGER
            || *n == FIX_DOC
            || *n == SIDECAR
            || *n == "docs/ring0/ABI-FREEZE-1.0.md"
            || *n == "conformance/abi-freeze-1.0.manifest.txt"
            || n.starts_with(&format!("{EVIDENCE_DIR}/"));
        assert!(declared, "undeclared surface touched: {n}");
    }
}

// ---------------------------------------------------------------------
// Census re-derived at the LIVE tip -- the fix pin asserts the measured
// values (the audit pin's BASE-anchored cells go expected-red and are
// re-aimed by the integrator).
// ---------------------------------------------------------------------
#[test]
fn fix_census_re_derived() {
    let tracker = read_rel(TRACKER);
    assert_eq!(
        tracker.lines().filter(|l| l.starts_with("| ")).count(),
        1_236, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_235 -> 1_236 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_234 -> 1_235 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_233 -> 1_234 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_232 -> 1_233 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_231 -> 1_232 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_230 -> 1_231 */ /* Re-aim (merge-corr-w25-space-doors): 1_229 -> 1_230 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_228 -> 1_229 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_227 -> 1_228 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_226 -> 1_227 */ /* Re-aim (merge-corr-w25-ipc-pairing): 1_224 -> 1_225 */ /* Re-aim (merge-audit-vm-runloop): 1_225 -> 1_226 */
        /* Re-aim (merge-audit-space-doors): 1_223 -> 1_224 */
        "TRACK-U row census at lane tip"
    );
    let lib = read_rel(LIB_RS);
    assert_eq!(
        lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
        1_450, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_449 -> 1_450 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_448 -> 1_449 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_447 -> 1_448 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_446 -> 1_447 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_445 -> 1_446 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_444 -> 1_445 */ /* Re-aim (merge-corr-w25-space-doors): 1_443 -> 1_444 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_442 -> 1_443 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_441 -> 1_442 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_440 -> 1_441 */ /* Re-aim (merge-corr-w25-ipc-pairing): 1_438 -> 1_439 */ /* Re-aim (merge-audit-vm-runloop): 1_439 -> 1_440 */
        /* Re-aim (merge-audit-space-doors): 1_437 -> 1_438 */
        "pub mod declaration census at lane tip"
    );
    // Defect-site census: defect-pin function occurrences across the
    // pin suite. The needle is assembled so this file contributes zero
    // sites -- every count stays attributable to authored defect pins
    // (1_404 pre-audit + 7 audit-ipc-threads sites + 0 here).
    let needle = ["fn ", "defect_"].concat();
    let dir = repo_root().join("kernel/tests/r01a-host/src");
    let mut sites = 0usize;
    for ent in std::fs::read_dir(&dir).unwrap() {
        let path = ent.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            sites += std::fs::read_to_string(&path)
                .unwrap()
                .matches(&needle)
                .count();
        }
    }
    assert_eq!(sites, 1_497, /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_492 -> 1_497 (live total incl. all pins landed since) */ /* Re-aim (merge-rev-corr-ipc-doors): 1_487 -> 1_492 (live total incl. all pins landed since) */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_479 -> 1_487 (live total incl. all pins landed since) */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_450 -> 1_479 (live total incl. all pins landed since) */ "defect-site census at lane tip"); /* Re-aim (merge-audit-space-doors): 1_442 -> 1_450 */
    /* Re-aim (merge-corr-w25-lsr-doccell): 1_414 -> 1_442 */
    assert_eq!(dir_loc("kernel/src"), 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */, "kernel/src line census"); /* Re-aim (merge-corr-w25-lsr-doccell): 173_581 -> 173_804 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 173_897 -> 173_903 (+6 pmm.rs free() doc heal) */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 173_903 -> 174_007 (+104 vm.rs pending-relatch heals) */ /* Re-aim (merge-corr-w25-vmx-rip-order): 174_007 -> 174_035 (+28 vmx/vmxrun rip-order heals) */ /* Re-aim (merge-corr-w25-space-doors): 174_035 -> 174_754 (+719 cap/space.rs door-arm heals, .rs-only) */
 /* Re-aim (merge-corr-w25-ipc-pairing): 173_804 -> 173_897 (+93 ipc-pairing heals) */
    assert_eq!(wc_loc(SCHED_RS), 6_592, "scheduler.rs line census"); /* Re-aim (merge-corr-w25-ipc-doors): 6_500 -> 6_592 */
    assert_eq!(wc_loc(SYSMOD_RS), 9_872, "syscall/mod.rs line census"); /* Re-aim (merge-corr-w25-ipc-pairing): 9_815 -> 9_872 */
    assert_eq!(wc_loc(ENDPOINT_RS), 1_683, "endpoint.rs line census"); /* Re-aim (merge-corr-w25-ipc-doors): 1_647 -> 1_683 */
    assert_eq!(wc_loc(NOTIF_RS), 538, "notification.rs line census"); /* Re-aim (merge-corr-w25-ipc-doors): 509 -> 538 */
}

// ---------------------------------------------------------------------
// Bookkeeping: TRACK-U row, MODS/ROWS admits, END decl with the
// successor_admits hatch, .gitignore negations, evidence + sidecar on
// disk, authored files US-ASCII.
// ---------------------------------------------------------------------
#[test]
fn fix_bookkeeping() {
    assert_ne!(LANE_HEAD, "TBD-UNSET", "freeze commit must pin LANE_HEAD");

    // TRACK-U carries this lane's END row, pair-adjacent after the
    // audit row it heals.
    let tracker = read_rel(TRACKER);
    let row = tracker_row(&tracker, MARK);
    assert!(
        row.contains("`fix/w25-ipc-threads`"),
        "TRACK-U row names the lane branch"
    );
    let audit_i = line_idx(&tracker, "| audit-ipc-threads |");
    let fix_i = line_idx(&tracker, "| fix-ipc-threads |");
    assert_eq!(
        fix_i,
        audit_i + 1,
        "the fix row sits pair-adjacent after the audit row"
    );

    // lib.rs: the pin module is admitted in MODS (sorted), the ledger
    // row label in ROWS (sorted), and the `pub mod` lands at END with
    // the successor_admits hatch in reach.
    let lib = read_rel(LIB_RS);
    assert!(
        lib.contains("\"r_fix_w25_ipc_threads\""),
        "MODS admits this pin module"
    );
    let signal = line_idx(&lib, "\"r_fix_w25_ipc_signal_wake\"");
    let mine_m = line_idx(&lib, "\"r_fix_w25_ipc_threads\"");
    let irqipi_m = line_idx(&lib, "\"r_fix_w25_irq_ipi\"");
    assert!(signal < mine_m && mine_m < irqipi_m, "MODS seat is sorted");
    assert!(
        lib.contains("\"| fix-ipc-threads |\""),
        "ROWS admits this lane's ledger row"
    );
    let caplife = line_idx(&lib, "\"| fix-cap-lifecycle |\"");
    let mine_r = line_idx(&lib, "\"| fix-ipc-threads |\"");
    let irqipi_r = line_idx(&lib, "\"| fix-irq-ipi |\"");
    assert!(caplife < mine_r && mine_r < irqipi_r, "ROWS seat is sorted");
    let decl = line_idx(&lib, "pub mod r_fix_w25_ipc_threads;");
    let admits = line_idx(&lib, "pub fn successor_admits");
    assert!(
        admits < decl,
        "the END decl lands after successor_admits (its hatch covers this label)"
    );
    let tail = &lib[lib.len().saturating_sub(20_000 /* Re-aim (merge-rev-corr-ipc-pairing): widened -- 15_460 bytes of later decls appended at END */)..]; /* Re-aim (merge-corr-w25-lsr-doccell): window widened -- later lane decls appended at END */
    assert!(
        tail.contains("pub mod r_fix_w25_ipc_threads;"),
        "the decl is at the END of lib.rs"
    );

    // Records surfaces exist and carry their evidence.
    for rel in [FIX_DOC, SIDECAR] {
        assert!(repo_root().join(rel).exists(), "{rel} exists");
    }
    for leaf in [
        "suite.txt",
        "audit-module.txt",
        "cargo-check.txt",
        "cargo-check-pci.txt",
        "abi-freeze.txt",
        "fmt.txt",
    ] {
        let p = repo_root().join(EVIDENCE_DIR).join(leaf);
        assert!(p.exists(), "evidence file {} exists", p.display());
    }

    // .gitignore negations: the brace form plus both unbraced twins, and
    // the sidecar admit -- each on its own line.
    let gi = read_rel(GITIGNORE);
    for needle in [
        "!kernel/logs/fix-w25-ipc-threads/**/*.{log,txt}",
        "!kernel/logs/fix-w25-ipc-threads/**/*.log",
        "!kernel/logs/fix-w25-ipc-threads/**/*.txt",
        "!kernel/logs/solo-integration/fix-w25-ipc-threads.cmd.txt",
    ] {
        assert!(
            gi.lines().any(|l| l == needle),
            ".gitignore missing negation line {needle:?}"
        );
    }

    // Authored surfaces are US-ASCII.
    for rel in [
        SELF_RS,
        FIX_DOC,
        SIDECAR,
        "kernel/logs/fix-w25-ipc-threads/suite.txt",
    ] {
        assert_ascii(rel);
    }
}
