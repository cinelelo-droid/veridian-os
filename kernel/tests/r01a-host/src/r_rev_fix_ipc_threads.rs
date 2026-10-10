//! HOSTILE REVIEW pin -- lane `rev-fix-ipc-threads` re-verifying
//! merge `8a5974105` (PR #801, fix-w25-ipc-threads healing the
//! F-IT-1..4 findings of merged audit-ipc-threads, PR #798 merge
//! `628049c2c`), reviewed at `wave1/integration` tip `7e4a38cff`.
//! Verdict REVISE -- 0C/0M/4m/1n. Review doc:
//! `docs/tracku/REV_FIX_IPC_THREADS.md`; ledger rows F-IT-REV-1..5
//! in `docs/tracku/AUDIT_FINDINGS.md` under `### rev-fix-ipc-threads
//! findings` (assignee `corr lane pending`, status OPEN).
//!
//! Green pins re-derive: merge identity (tip->merge kernel/src delta
//! is a subset of merge-base..first-parent AND the four declared
//! heal surfaces are byte-identical to the lane tip), the healed
//! literals (all four), union junction cleanliness, the live census
//! cells, and this lane's own records admits. Five expected-red
//! `defect_*` pins assert the CORRECTED states of the new findings
//! (they go green on the corr lane, never by editing this file):
//!
//!  F-IT-REV-1 (m) -- `resolve_displaced_reply_debt` tears the
//!     displaced client's pairing and arms `ipc_reply_lost` but
//!     never unblocks it (mod.rs:242-251 vs the sibling sweep
//!     `wake_reply_waiters_of` which collects + unblocks post-hold,
//!     scheduler.rs:3433-3480). A queue-less BlockedOnReceive
//!     displaced waiter keeps sleeping: the flag can never be
//!     consumed and the deadline disarm removes its own timeout
//!     escape.
//!  F-IT-REV-2 (m) -- the universal "every reply_owed install rides
//!     gate_reply_owed" claim fails on the live arch fastpath:
//!     `receiver_entry.tcb.reply_owed = Some(current_idx)` at
//!     arch/x86_64/syscall.rs:731 installs unconditionally
//!     (try_fastpath_lookup is wired into syscall_entry, :205/:313).
//!  F-IT-REV-3 (m) -- SYS_TCB_START admits Suspended->Ready with no
//!     IPC consult (start_thread_inner, scheduler.rs:4596-4612):
//!     suspend parks a reply-waiter with `reply_thread` armed and
//!     `ipc_wait_cancelled` deliberately unarmed (:3975-3981); the
//!     started thread's consume tail falls to
//!     `read_volatile(&frame.rax)` -- the audited phantom + leaked
//!     pairing survives on this door.
//!  F-IT-REV-4 (m) -- `resolve_displaced_reply_debt` has no
//!     generation check on the displaced idx: a stale debt naming a
//!     slot since reincarnated as the new caller self-tears that
//!     caller's just-armed pairing on the pair-first arms
//!     (pair_pending_call :179->:200; REPLY_RECV :5997->:6021,
//!     :6348->:6384).
//!  F-IT-REV-5 (n) -- the F-IT-4 tail-ward reclaim walk stops at
//!     the FIRST erased/unbound node: multi-erasure or a foreign-
//!     bound mid-link still orphans the head-ward segment
//!     (endpoint.rs:556-578/:816-838, notification.rs:287-307).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_fix_ipc_threads.rs";
    /// This lane's own content head -- pinned at the freeze commit.
    const LANE_HEAD: &str = "22548f13a449cf55d91a6d9889be09c7948640c3";
    /// The `wave1/integration` tip this lane branched off -- the
    /// reviewed tip (merge `8a5974105` + ledger stamp `7e4a38cff`).
    const LANE_FORK: &str = "7e4a38cff";
    /// The merge under review and its parents / merge-base.
    const MERGE: &str = "8a5974105";
    const FIRST_PARENT: &str = "de7ecec04";
    const LANE_TIP: &str = "b4270e704";
    const MERGE_BASE: &str = "628049c2c";
    /// The four declared heal surfaces (byte-identical lane->merge).
    const HEAL_SURFACES: &[&str] = &[
        "kernel/src/sched/scheduler.rs",
        "kernel/src/syscall/mod.rs",
        "kernel/src/ipc/endpoint.rs",
        "kernel/src/ipc/notification.rs",
    ];
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const SYSMOD_RS: &str = "kernel/src/syscall/mod.rs";
    const ARCH_SYS_RS: &str = "kernel/src/arch/x86_64/syscall.rs";
    const ENDPOINT_RS: &str = "kernel/src/ipc/endpoint.rs";
    const NOTIF_RS: &str = "kernel/src/ipc/notification.rs";
    const REVIEW_DOC: &str = "docs/tracku/REV_FIX_IPC_THREADS.md";
    const FIX_DOC: &str = "docs/tracku/FIX_W25_IPC_THREADS.md";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-fix-ipc-threads.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-fix-ipc-threads";
    /// The lane name -- ledger assignee cell + Re-aim tag + TRACK-U
    /// END row + lib.rs ROWS admit all carry this mark.
    const MARK: &str = "rev-fix-ipc-threads";

    /// Byte-offset of `needle` in `hay`, panicking when absent.
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle)
            .unwrap_or_else(|| panic!("missing needle: {needle:?}"))
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or_else(|| panic!("needle missing: {needle:?}"))
    }

    /// `n` chars of `hay` starting at the first `needle` occurrence.
    fn body_window<'a>(hay: &'a str, needle: &str, n: usize) -> &'a str {
        let i = pos(hay, needle);
        &hay[i..(i + n).min(hay.len())]
    }

    /// Slice of `hay` from `decl` to the next top-level `fn ` decl --
    /// a single function's own body, no cross-function bleed.
    fn fn_window<'a>(hay: &'a str, decl: &str) -> &'a str {
        let i = pos(hay, decl);
        let rest = &hay[i + decl.len()..];
        let end = [rest.find("\nfn "), rest.find("\npub fn ")]
            .into_iter()
            .flatten()
            .min()
            .map(|r| i + decl.len() + r)
            .unwrap_or(hay.len());
        &hay[i..end]
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// `hay` with all whitespace removed -- needles ride literal
    /// tokens independent of the author's line wrapping.
    fn nospace(hay: &str) -> String {
        hay.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only <a>..<b> -- <path>` lines.
    fn diff_names(a: &str, b: &str, path: &str) -> Vec<String> {
        git(&["diff", "--name-only", &format!("{a}..{b}"), "--", path])
            .lines()
            .map(|l| l.to_string())
            .collect()
    }

    /// `git rev-parse <rev>:<path>` -- the blob hash of `path` at `rev`.
    fn blob_at(rev: &str, path: &str) -> String {
        git(&["rev-parse", &format!("{rev}:{path}")])
            .trim()
            .to_string()
    }

    /// wc-style line count honoring an unterminated last line.
    fn wc_loc(rel: &str) -> u64 {
        let b = std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let t = String::from_utf8_lossy(&b);
        t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'))
    }

    /// Sum of `wc_loc` over every `.rs` file under `dir` (recursive).
    fn dir_loc(dir: &str) -> u64 {
        let mut total = 0u64;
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

    /// Every byte of `rel` is US-ASCII.
    fn assert_ascii(rel: &str) {
        let b = std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        assert!(b.is_ascii(), "{rel} carries non-ASCII bytes");
    }

    // -------------------------------------------------------------
    // Merge identity: tip->merge kernel/src delta is a subset of
    // merge-base..first-parent, and the four declared heal surfaces
    // are byte-identical between lane tip and merge.
    // -------------------------------------------------------------
    #[test]
    fn merge_identity_re_derived() {
        let parents = git(&["rev-parse", &format!("{MERGE}^1"), &format!("{MERGE}^2")]);
        let pl: Vec<&str> = parents.lines().collect();
        assert!(
            pl[0].starts_with(FIRST_PARENT),
            "first parent must be {FIRST_PARENT}, got {}",
            pl[0]
        );
        assert!(
            pl[1].starts_with(LANE_TIP),
            "second parent must be lane tip {LANE_TIP}, got {}",
            pl[1]
        );
        let mbase = git(&["merge-base", FIRST_PARENT, LANE_TIP])
            .trim()
            .to_string();
        assert!(
            mbase.starts_with(MERGE_BASE),
            "merge-base must be the audit merge {MERGE_BASE}, got {mbase}"
        );
        // The reviewed tip carries the merge on top of the stamp.
        let tip_contains = git(&["merge-base", "--is-ancestor", MERGE, LANE_FORK]);
        assert_eq!(
            tip_contains, "",
            "merge must be an ancestor of the reviewed tip"
        );
        // lane-tip->merge kernel/src delta subset of
        // merge-base..first-parent (the merge only carried upstream
        // on top of the lane -- nothing else entered kernel/src).
        let carried = diff_names(LANE_TIP, MERGE, "kernel/src");
        let upstream: std::collections::BTreeSet<String> =
            diff_names(MERGE_BASE, FIRST_PARENT, "kernel/src")
                .into_iter()
                .collect();
        for f in &carried {
            assert!(
                upstream.contains(f),
                "merge kernel/src file {f} is outside the upstream union"
            );
        }
        // Each carried file lands byte-identical to its first-parent blob.
        for f in &carried {
            assert_eq!(
                blob_at(FIRST_PARENT, f),
                blob_at(MERGE, f),
                "carried file {f} mutated in the merge"
            );
        }
        // Declared heal surfaces: lane tip -> merge byte-identical,
        // and they are the ENTIRE first-parent->merge kernel/src delta.
        for f in HEAL_SURFACES {
            assert_eq!(
                blob_at(LANE_TIP, f),
                blob_at(MERGE, f),
                "declared heal surface {f} mutated in the merge"
            );
        }
        let heal_delta: std::collections::BTreeSet<String> =
            diff_names(FIRST_PARENT, MERGE, "kernel/src")
                .into_iter()
                .collect();
        let declared: std::collections::BTreeSet<String> =
            HEAL_SURFACES.iter().map(|s| s.to_string()).collect();
        assert_eq!(
            heal_delta, declared,
            "first-parent->merge kernel/src delta must be exactly the declared heal surfaces"
        );
    }

    // -------------------------------------------------------------
    // Healed literals: the four claimed heals are re-derived from the
    // live merged tree -- the shapes the audit's defect pins were
    // re-aimed to assert.
    // -------------------------------------------------------------
    #[test]
    fn healed_literals_re_derived() {
        let s = read_anchor(SCHED_RS);
        let m = read_anchor(SYSMOD_RS);
        let ep = read_anchor(ENDPOINT_RS);
        let nt = read_anchor(NOTIF_RS);

        // F-IT-1: the consult is inside resume_thread_inner's own
        // body, before the Ready mark, reply-lost armed only when
        // pending is truly absent.
        let w = body_window(&s, "fn resume_thread_inner(", 4_000);
        let consult = pos(w, "entry.tcb.reply_thread.is_some()");
        let ready = pos(w, "entry.tcb.state = ThreadState::Ready;");
        assert!(consult < ready, "the pairing consult precedes Ready");
        let arm = pos(w, "entry.tcb.ipc_reply_lost = true");
        let pending_gate = pos(w, "entry.tcb.pending_ipc.is_none()");
        assert!(pending_gate < arm, "the pending gate precedes the flag arm");
        assert!(
            w.contains("entry.tcb.ipc_deadline = 0"),
            "deadline disarmed"
        );

        // F-IT-2: the gate + post-hold resolve helpers exist; every
        // bare `tcb.reply_owed = Some(` in mod.rs sits inside a gate
        // arm (count discipline from the fix pin, re-derived).
        assert!(m.contains("fn gate_reply_owed("), "gate helper exists");
        assert!(
            m.contains("fn resolve_displaced_reply_debt("),
            "displaced-debt resolve helper exists"
        );
        let bare = m.matches("tcb.reply_owed = Some(").count();
        let gated = m.matches("reply_owed.is_none()").count();
        assert!(
            bare <= gated,
            "bare installs ({bare}) exceed gates ({gated})"
        );
        // Every resolve call site sits post-hold on the same control
        // flow line as its gate (no early return between them): the
        // displaced stash/resolve pair literals.
        for needle in [
            "resolve_displaced_reply_debt(receiver_idx, idx)",
            "resolve_displaced_reply_debt(server_idx, idx)",
            "resolve_displaced_reply_debt(rx_idx, idx)",
        ] {
            assert!(m.contains(needle), "resolve call site missing: {needle}");
        }

        // F-IT-3: notified consult precedes the destructive take at
        // all three resume-consume windows.
        let mut cursor = 0usize;
        let mut sites = 0usize;
        while let Some(rel) = m[cursor..].find("take_ipc_notified()") {
            let at = cursor + rel;
            // the destructive take follows within the same consume
            // arm (bounded window check)
            let w2 = &m[at..(at + 3_500).min(m.len())];
            if let Some(take_rel) = w2.find("take_pending_ipc()") {
                sites += 1;
                assert!(take_rel > 0, "notified consult must precede the take");
            }
            cursor = at + 1;
        }
        assert_eq!(sites, 3, "expected notified<take at 3 consume windows");
        // The notified take is non-destructive to pending.
        let tn = body_window(&s, "fn take_ipc_notified(", 800);
        assert!(
            !tn.contains("pending_ipc = None"),
            "notified take must not eat pending"
        );

        // F-IT-4: zero truncation arms remain; the bounded tail-ward
        // reclaim walk exists at all three erased-entry arms.
        for (text, tag) in [(&ep, "endpoint"), (&nt, "notification")] {
            let arms = text.matches("for _ in 0..MAX_THREADS").count();
            assert!(arms >= 1, "{tag} lost the bounded reclaim walk");
            assert!(
                !text.contains("/* truncation */") && text.contains("prev_blocked"),
                "{tag} reclaim must walk prev_blocked"
            );
        }
        assert!(
            ep.matches("for _ in 0..MAX_THREADS").count() >= 2,
            "endpoint: send+recv reclaim walks"
        );
    }

    // -------------------------------------------------------------
    // Union byte-honesty: no conflict-marker debris on the four
    // junction surfaces the merge touched.
    // -------------------------------------------------------------
    #[test]
    fn union_junctions_clean() {
        for rel in [TRACKER, LIB_RS, LEDGER, GITIGNORE] {
            let t = read_anchor(rel);
            // real debris is a marker at line-start; in-prose
            // backticked citations of markers are ledger text.
            for l in t.lines() {
                assert!(
                    !l.starts_with("<<<<<<<")
                        && !l.starts_with(">>>>>>>")
                        && !l.starts_with("|||||||")
                        && l != "=======",
                    "conflict-marker debris on {rel}: {l}"
                );
            }
        }
        // The disclosed integrator flips landed: all four F-IT rows
        // carry MERGED @8a5974105.
        let ledger = read_anchor(LEDGER);
        for id in ["F-IT-1", "F-IT-2", "F-IT-3", "F-IT-4"] {
            let row = ledger
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .expect("F-IT row");
            assert!(
                row.contains("MERGED @8a5974105"),
                "{id} row missing the merge stamp: {row}"
            );
        }
    }

    // -------------------------------------------------------------
    // Census: live re-derivation at the reviewed tip PLUS this lane's
    // own admits (TRACK-U +1 END row, lib.rs +1 decl, +5 defect
    // sites, kernel/src untouched).
    // -------------------------------------------------------------
    #[test]
    fn census_re_derived() {
        let tracker = read_anchor(TRACKER);
        // Re-aim (merge-rev-fix-ipc-threads): 1_216 -> 1_220 --
        // rev-corr-pmm-cdt + rev-audit-ipc-threads rows landed
        // in the merge window (+1 this lane kept).
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_236, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_235 -> 1_236 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_234 -> 1_235 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_233 -> 1_234 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_232 -> 1_233 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_231 -> 1_232 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_230 -> 1_231 */ /* Re-aim (merge-corr-w25-space-doors): 1_229 -> 1_230 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_228 -> 1_229 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_227 -> 1_228 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_226 -> 1_227 */ /* Re-aim (merge-corr-w25-ipc-pairing): 1_224 -> 1_225 */ /* Re-aim (merge-audit-vm-runloop): 1_225 -> 1_226 */
            /* Re-aim (merge-audit-space-doors): 1_223 -> 1_224 */
            "TRACK-U row census (base 1219 + this lane's END row)"
        );
        let lib = read_anchor(LIB_RS);
        // Re-aim (merge-rev-fix-ipc-threads): 1_430 -> 1_434 --
        // two lane decls landed in the merge window (+1 kept).
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_450, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_449 -> 1_450 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_448 -> 1_449 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_447 -> 1_448 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_446 -> 1_447 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_445 -> 1_446 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_444 -> 1_445 */ /* Re-aim (merge-corr-w25-space-doors): 1_443 -> 1_444 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_442 -> 1_443 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_441 -> 1_442 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_440 -> 1_441 */ /* Re-aim (merge-corr-w25-ipc-pairing): 1_438 -> 1_439 */ /* Re-aim (merge-audit-vm-runloop): 1_439 -> 1_440 */
            /* Re-aim (merge-audit-space-doors): 1_437 -> 1_438 */
            "pub mod decl census (base 1433 + this lane's decl)"
        );
        let src =
            std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src")).expect("src dir");
        let mut sites = 0usize;
        for e in src {
            let p = e.expect("dirent").path();
            if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                let t = std::fs::read_to_string(&p).expect("src file");
                sites += t.matches("fn defect_").count();
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(mine, 7, "5 defect pins + 2 self-referential needles");
        // Re-aim (merge-rev-fix-ipc-threads): 1_414 -> 1_431 --
        // live recount at merged tip (in-window pin landings net
        // +17 defect-fn occurrences over the lane's dispatch base).
        // Re-aim (merge-corr-w25-lsr-doccell): base 1_431 -> 1_435 (in-window pin landings)
        assert_eq!(sites, 1_490 + mine /* Re-aim (merge-rev-corr-vcpu-pending-relatch): base 1_485 -> 1_490 (+5 r_rev_corr_vcpu_pending_relatch pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-doors): base 1_480 -> 1_485 (+5 r_rev_corr_ipc_doors pin occurrences) */ /* Re-aim (merge-rev-corr-lsr-doccell): base 1_472 -> 1_480 (+8 r_rev_corr_lsr_doccell pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-pairing): base 1_466 -> 1_472 (+6 r_rev_corr_ipc_pairing pin occurrences) */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_461 -> 1_466 */ /* Re-aim (merge-corr-w25-space-doors): base 1_459 -> 1_461 */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_455 -> 1_459 */ /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_451 -> 1_455 */ /* Re-aim (merge-audit-vm-runloop): base 1_443 -> 1_451 */, "defect-site census drifted"); /* Re-aim (merge-audit-space-doors): base 1_435 -> 1_443 */
        assert_eq!(dir_loc("kernel/src"), 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */, "kernel/src total loc"); /* Re-aim (merge-corr-w25-lsr-doccell): 173_581 -> 173_804 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 173_897 -> 173_903 (+6 pmm.rs free() doc heal) */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 173_903 -> 174_007 (+104 vm.rs pending-relatch heals) */ /* Re-aim (merge-corr-w25-vmx-rip-order): 174_007 -> 174_035 (+28 vmx/vmxrun rip-order heals) */ /* Re-aim (merge-corr-w25-space-doors): 174_035 -> 174_754 (+719 cap/space.rs door-arm heals, .rs-only) */
        /* Re-aim (merge-corr-w25-ipc-pairing): 173_804 -> 173_897 (+93 ipc-pairing heals) */
    }

    // -------------------------------------------------------------
    // The review doc discloses merge SHA, verdict, and every finding.
    // -------------------------------------------------------------
    #[test]
    fn review_doc_discloses() {
        let d = read_anchor(REVIEW_DOC);
        assert!(d.contains("8a5974105"), "doc names the merge");
        assert!(d.contains("REVISE"), "doc carries the verdict");
        for id in [
            "F-IT-REV-1",
            "F-IT-REV-2",
            "F-IT-REV-3",
            "F-IT-REV-4",
            "F-IT-REV-5",
        ] {
            assert!(d.contains(id), "doc missing finding {id}");
        }
        // The fix doc's falsified universal claim is recorded.
        let fix = read_anchor(FIX_DOC);
        assert!(
            fix.contains("gate_reply_owed") || fix.contains("reply_owed.is_none()"),
            "the reviewed gate claim must exist to be falsified"
        );
    }

    // -------------------------------------------------------------
    // Records admits: TRACK-U END row, MODS sorted seat, ROWS
    // pair-adjacent after the impl row, END decl under the
    // successor_admits hatch, .gitignore negations, evidence dir.
    // -------------------------------------------------------------
    #[test]
    fn records_admitted() {
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, MARK);
        assert!(
            row.contains("`rev/w25-fix-ipc-threads`"),
            "TRACK-U row names the lane branch"
        );
        assert!(
            tracker
                .lines()
                .last()
                .map(|l| l.starts_with(&format!("| {MARK} |")) || successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this row nor a legal successor"
        );

        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("\"r_rev_fix_ipc_threads\""),
            "MODS admits this pin module"
        );
        // sorted seat: r_rev_exp_irq < mine < r_rev_fix_pmm_cdt
        let before = line_idx(&lib, "\"r_rev_exp_irq\"");
        let mine_m = line_idx(&lib, "\"r_rev_fix_ipc_threads\"");
        let after = line_idx(&lib, "\"r_rev_fix_pmm_cdt\"");
        assert!(before < mine_m && mine_m < after, "MODS seat is sorted");
        // pair-adjacent ROWS seat directly after the impl row.
        let impl_r = line_idx(&lib, "\"| fix-ipc-threads |\"");
        let mine_r = line_idx(&lib, "\"| rev-fix-ipc-threads |\"");
        assert_eq!(
            mine_r,
            impl_r + 1,
            "ROWS seat is pair-adjacent after the impl row"
        );
        // END decl under the hatch.
        let decl = line_idx(&lib, "pub mod r_rev_fix_ipc_threads;");
        let admits = line_idx(&lib, "pub fn successor_admits");
        assert!(admits < decl, "the END decl lands after successor_admits");
        let tail = &lib[lib.len().saturating_sub(12_000)..]; /* Re-aim (merge-corr-w25-ipc-doors): 3_000 -> 12_000 -- corr-w25-ipc-doors END decl landed after this pin */
        assert!(
            tail.contains("pub mod r_rev_fix_ipc_threads;"),
            "the decl is at the END of lib.rs"
        );
        assert!(
            successor_admits("pub mod r_rev_fix_ipc_threads;"),
            "hatch admits the module label"
        );
        assert!(
            successor_admits("| rev-fix-ipc-threads |"),
            "hatch admits the row label"
        );

        // .gitignore negations: brace verbatim + unbraced twins +
        // the sidecar admit, each its own line.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-fix-ipc-threads/**/*.{log,txt}",
            "!kernel/logs/rev-fix-ipc-threads/**/*.log",
            "!kernel/logs/rev-fix-ipc-threads/**/*.txt",
            "!kernel/logs/solo-integration/rev-fix-ipc-threads.cmd.txt",
        ] {
            assert!(
                gi.lines().any(|l| l == needle),
                ".gitignore missing negation line {needle:?}"
            );
        }

        // Evidence + records surfaces exist.
        for rel in [REVIEW_DOC, SIDECAR] {
            assert!(repo_root().join(rel).exists(), "{rel} exists");
        }
        for leaf in ["merge-identity.txt", "sites.txt", "census.txt", "suite.txt"] {
            let p = repo_root().join(EVID_DIR).join(leaf);
            assert!(p.exists(), "evidence file {} exists", p.display());
        }
        // Ledger: the new section + all five rows assigned.
        let ledger = read_anchor(LEDGER);
        assert!(
            ledger.contains("rev-fix-ipc-threads findings"),
            "ledger missing the rev section"
        );
        /* Re-aim (merge-corr-w25-ipc-pairing): REV-1/REV-2/REV-4
         * flipped MERGED by corr-w25-ipc-pairing (with F-ITA-REV-1).
         * Re-aim (merge-corr-w25-ipc-doors): REV-3/REV-5 flipped
         * MERGED by corr-w25-ipc-doors. */
        for (id, want) in [
            ("F-IT-REV-1", "MERGED"),
            ("F-IT-REV-2", "MERGED"),
            ("F-IT-REV-3", "MERGED"),
            ("F-IT-REV-4", "MERGED"),
            ("F-IT-REV-5", "MERGED"),
        ] {
            let row = ledger
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("ledger row {id} missing"));
            assert!(row.contains(want), "{id} must be {want}: {row}");
            if want == "OPEN" {
                assert!(
                    row.contains("corr lane pending"),
                    "{id} must ride `corr lane pending`: {row}"
                );
            }
        }
    }

    // -------------------------------------------------------------
    // Records-only window: LANE_FORK..LANE_HEAD confines to the
    // declared record surfaces -- zero kernel/src bytes.
    // -------------------------------------------------------------
    #[test]
    fn window_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze commit must fill LANE_HEAD"
        );
        let out = Command::new("git")
            .args(["diff", "--name-only", &format!("{LANE_FORK}..{LANE_HEAD}")])
            .current_dir(repo_root())
            .output()
            .expect("git diff");
        let names = String::from_utf8(out.stdout).expect("utf8");
        let allowed = [REVIEW_DOC, LEDGER, TRACKER, SELF_RS, LIB_RS, GITIGNORE];
        for line in names.lines() {
            assert!(
                allowed.contains(&line)
                    || line.starts_with(&format!("{EVID_DIR}/"))
                    || line == SIDECAR,
                "production byte drifted into the review window: {line}"
            );
        }
    }

    // -------------------------------------------------------------
    // US-ASCII on every file this lane adds.
    // -------------------------------------------------------------
    #[test]
    fn added_files_ascii() {
        for rel in [SELF_RS, REVIEW_DOC, SIDECAR] {
            assert_ascii(rel);
        }
        for leaf in ["merge-identity.txt", "sites.txt", "census.txt", "suite.txt"] {
            let rel = format!("{EVID_DIR}/{leaf}");
            assert_ascii(&rel);
        }
    }

    // =============================================================
    // EXPECTED-RED defect pins -- each asserts the CORRECTED state of
    // one new finding. Red today; green when the corr lane lands.
    // =============================================================

    /// F-IT-REV-1 (m): a displaced reply-waiter torn by
    /// `resolve_displaced_reply_debt` must be WOKEN -- the sibling
    /// `wake_reply_waiters_of` pattern collects BlockedOnReceive
    /// waiters and unblocks post-hold; the resolve currently only
    /// mutates under with_tcb_mut and returns, leaving a queue-less
    /// blocked client asleep on a torn pairing with its deadline
    /// disarmed (the typed error is armed but undeliverable).
    #[test]
    fn defect_rev1_displaced_waiter_never_woken() {
        let m = read_anchor(SYSMOD_RS);
        let w = body_window(&m, "fn resolve_displaced_reply_debt(", 700);
        assert!(
            w.contains("unblock") || w.contains("woken"),
            "the displaced waiter must be unblocked to consume its armed reply_lost"
        );
    }

    /// F-IT-REV-2 (m): the fastpath CALL arm installs
    /// `receiver_entry.tcb.reply_owed = Some(current_idx)` with no
    /// busy-slot gate -- the F-IT-2 clobber survives on the live
    /// arch fastpath (try_fastpath_lookup is wired into
    /// syscall_entry asm). The healed shape consults a busy check
    /// (gate_reply_owed-style is_none/replace + displaced resolve)
    /// around the install.
    #[test]
    fn defect_rev2_fastpath_install_ungated() {
        let a = read_anchor(ARCH_SYS_RS);
        // live wiring first -- the fastpath is real code, not dead.
        assert!(
            a.contains("try_fastpath_lookup"),
            "fastpath must be wired for this finding to be live"
        );
        // gate check on BOTH sides of the install literal -- a heal
        // wraps the install (is_none arm before) or stashes the
        // displaced idx around it (gate/resolve after).
        let i = pos(&a, "receiver_entry.tcb.reply_owed = Some(current_idx);");
        let lo = i.saturating_sub(600);
        let w = &a[lo..(i + 600).min(a.len())];
        assert!(
            w.contains("reply_owed.is_none()")
                || w.contains("gate_reply_owed")
                || w.contains("displaced"),
            "the fastpath install must ride a busy-slot gate like the slowpath"
        );
    }

    /// F-IT-REV-3 (m): `start_thread_inner` admits Suspended->Ready
    /// with no IPC pairing consult -- the second door to Ready that
    /// the F-IT-1 heal does not cover. A suspended reply-waiter
    /// carries `reply_thread` (suspend deliberately skips the
    /// cancel arm on a standing pairing); TCB_START re-admits it to
    /// the phantom consume with no flag. The healed shape runs the
    /// same pairing consult resume_thread_inner carries.
    #[test]
    fn defect_rev3_tcb_start_skips_pairing_consult() {
        let s = read_anchor(SCHED_RS);
        let w = fn_window(&s, "fn start_thread_inner(");
        assert!(
            w.contains("entry.tcb.state = ThreadState::Ready"),
            "the Ready mark"
        );
        assert!(
            w.contains("reply_thread"),
            "start_thread_inner must consult the IPC pairing before Ready"
        );
    }

    /// F-IT-REV-4 (m): `resolve_displaced_reply_debt` identifies the
    /// displaced client by bare idx + `reply_thread == Some(server)`
    /// -- no generation check. A slot reincarnated as the new caller
    /// sees its own just-armed pairing torn on the pair-first arms.
    /// The healed shape re-verifies the occupant's generation (or
    /// stamps debts generation-exact).
    #[test]
    fn defect_rev4_displaced_resolve_no_generation() {
        let m = read_anchor(SYSMOD_RS);
        let w = body_window(&m, "fn resolve_displaced_reply_debt(", 700);
        assert!(
            w.contains("generation"),
            "the displaced-debt resolve must re-verify the occupant's generation"
        );
    }

    /// F-IT-REV-5 (n): the F-IT-4 tail-ward reclaim walk breaks at
    /// the first erased/unbound node (`unwrap_or((None,false))` +
    /// `if !bound { break }`), so a second dead or foreign-bound
    /// node head-ward still orphans the segment. The healed shape
    /// skips dead links and keeps walking to the deepest live bound
    /// node reachable from the tail.
    #[test]
    fn defect_rev5_reclaim_single_erasure_only() {
        for rel in [ENDPOINT_RS, NOTIF_RS] {
            let t = read_anchor(rel);
            let ns = nospace(&t);
            assert!(
                !ns.contains("if!bound{break;"),
                "{rel} reclaim must skip dead links, not break at the first unbound node"
            );
        }
    }
}
