//! r_audit_ipc_threads -- lane w25-audit-ipc-threads
//! (lane/w25-audit-ipc-threads): the record-only deep static audit of
//! the IPC + thread-lifecycle spine, pinned at the branch's own base
//! `4ece2db3b1936d8e50e84ab417a99ca5759ec52b` (the
//! origin/wave1-integration tip the lane rides on; the audited SHA
//! is the pinned base itself, the window above it is records-only).
//!
//!   * Scope: `kernel/src/ipc/*` (endpoint/notification/buffer/message),
//!     `kernel/src/sched/*` (scheduler + tcb state machine + sc/pi/
//!     placement/timer_rearm), the IPC door arms + SIGNAL/WAIT +
//!     TCB_SUSPEND/RESUME/DELETE + PROCESS_EXIT in
//!     `kernel/src/syscall/mod.rs`, and the cap-space IPC consult/
//!     remove/deposit-commit interiors. 15 files, 21,624 lines.
//!   * Verdicts: 0c/2M/2m/0n -- F-IT-1 (M) a suspended-then-resumed
//!     reply-waiter reports a phantom success and leaks the pairing;
//!     F-IT-2 (M) `reply_owed` is a single-slot bare-index debt
//!     clobbered by the next call pairing (wrong-caller reply +
//!     orphan); F-IT-3 (m) the SYS_RECV resume takes `pending_ipc`
//!     destructively before consulting `take_ipc_notified`; F-IT-4
//!     (m) the pop-family truncation arm orphans the live tail on an
//!     erased entry.
//!   * Findings F-IT-1..4 in `docs/tracku/AUDIT_IPC_THREADS.md` +
//!     `docs/tracku/AUDIT_FINDINGS.md` `### w25-audit-ipc-threads`;
//!     `| audit-ipc-threads |` is the TRACK-U END row; the contract
//!     sidecar `kernel/logs/solo-integration/audit-ipc-threads.cmd.txt`
//!     rides the lane window.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const DOC: &str = "docs/tracku/AUDIT_IPC_THREADS.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_ipc_threads.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const ENDPOINT: &str = "kernel/src/ipc/endpoint.rs";
    const NOTIFICATION: &str = "kernel/src/ipc/notification.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const BASE: &str = "4ece2db3b1936d8e50e84ab417a99ca5759ec52b";
    /// Frozen end of the lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "3beddc67e391ded491378a6f72fbbbdd7d4d05f1";

    /// The census set (15 files) -- the recount runs over exactly
    /// this list, so the doc's totals are re-derivable and the
    /// coverage claim is self-verifying.
    const SCOPE: &[&str] = &[
        "kernel/src/ipc/buffer.rs",
        "kernel/src/ipc/endpoint.rs",
        "kernel/src/ipc/message.rs",
        "kernel/src/ipc/mod.rs",
        "kernel/src/ipc/notification.rs",
        "kernel/src/sched/mod.rs",
        "kernel/src/sched/pi.rs",
        "kernel/src/sched/pi_selftest.rs",
        "kernel/src/sched/placement.rs",
        "kernel/src/sched/sc.rs",
        "kernel/src/sched/scheduler.rs",
        "kernel/src/sched/tcb.rs",
        "kernel/src/sched/timer_rearm.rs",
        "kernel/src/syscall/helpers.rs",
        "kernel/src/syscall/mod.rs",
    ];

    /// wc-style line count under the merge26 convention: lossy
    /// decode, `'\n'` count +1 when the last line is unterminated.
    fn wc_loc(rel: &str) -> u64 {
        let b = std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let t = String::from_utf8_lossy(&b);
        t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'))
    }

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

    #[test]
    fn audit_doc_exists_and_pins_sha() {
        let d = read_anchor(DOC);
        for needle in [
            "w25-audit-ipc-threads",
            "4ece2db3b",
            "0c / 2M / 2m / 0n",
            "F-IT-1",
            "F-IT-4",
            "## Coverage / limitations",
            "## Recommended fix order",
            "Honest negatives",
            "21,624",
            "## Gates",
        ] {
            assert!(d.contains(needle), "AUDIT_IPC_THREADS.md missing {needle}");
        }
    }

    /// AUDIT_FINDINGS carries the lane section with all four rows
    /// recorded Status OPEN.
    #[test]
    fn findings_rows_present() {
        let f = read_anchor(FINDINGS);
        assert!(
            f.contains("### w25-audit-ipc-threads"),
            "AUDIT_FINDINGS missing ### w25-audit-ipc-threads"
        );
        let sec = f.find("### w25-audit-ipc-threads").expect("section");
        let tail = &f[sec..];
        for n in 1..=4 {
            let row = format!("| F-IT-{n} |");
            let at = tail.find(&row).unwrap_or_else(|| panic!("missing {row}"));
            let line = tail[at..].lines().next().expect("row line");
            assert!(
                line.ends_with("| OPEN |") || line.contains("| MERGED "),
                "F-IT-{n} row neither OPEN nor MERGED: {line}"
            );
        }
    }

    /// Lexical recount over the 15-file census matches the doc's
    /// coverage claims; drift flips this pin red.
    #[test]
    fn lexical_spine_recount() {
        let total: u64 = SCOPE.iter().map(|f| wc_loc(f)).sum();
        assert_eq!(SCOPE.len(), 15, "scope file count drifted");
        assert_eq!(total, 23_566 /* Re-aim (orch4-smprace): 22_823 -> 23_566 (SMP user placement: CALL fallback, park races, AP clock, reap sweep, TLB servicing mutex) */ /* Re-aim (orch4-l14): 22_756 -> 22_823 (lote 12-14: devhandle gate, soak-counters, RX drain guard) */ /* Re-aim (orch4-dev): 22_749 -> 22_756 */ /* Re-aim (lane8): 22_102 -> 22_749 */, "scope line census drifted"); /* Re-aim (merge-corr-w25-ipc-pairing): 22_025 -> 22_102 (+77 sched/tcb/syscall heals) */
        /* Re-aim (merge-corr-w25-ipc-doors): 21_868 -> 22_025 (+157 sched/endpoint/notification heals) */
    }

    /// F-IT-1 (M): a suspended-then-resumed reply-waiting CALL client
    /// consumes no flag and returns the live `frame.rax` (the saved
    /// syscall number) as a phantom success while its `reply_thread`
    /// pairing rides on a Running thread. Healed shape: the resume
    /// path consults the standing IPC pairing -- a `reply_thread` (or
    /// pending) consult inside `resume_thread_inner` -- so the
    /// residue resolves to a typed error or the resume refuses.
    #[test]
    fn defect_it1_suspended_reply_waiter_phantom_resume() {
        let s = read_anchor(SCHED);
        let f = s
            .find("fn resume_thread_inner(")
            .expect("resume_thread_inner drifted");
        let w = &s[f..s.len().min(f + 4_000)];
        assert!(
            w.contains("reply_thread") || w.contains("pending_ipc"),
            "F-IT-1 healed: resume consults the standing IPC pairing"
        );
    }

    /// F-IT-2 (M): `reply_owed` is a single-slot bare-index debt -- a
    /// second call's pairing arm overwrites it unconditionally, so
    /// the owed reply redirects to the newer client and the first
    /// caller orphans. Healed shape: a busy-debt gate exists (the
    /// pairing refuses/defers while `reply_owed` stands, or arms the
    /// displaced client's `ipc_reply_lost`).
    #[test]
    fn defect_it2_reply_owed_single_slot_clobber() {
        let m = read_anchor(SYSCALL);
        assert!(
            m.contains("reply_owed.is_none()") || m.contains("reply_owed.is_some()"),
            "F-IT-2 healed: a busy-debt gate guards the reply_owed assign"
        );
    }

    /// F-IT-3 (m): the SYS_RECV resume destructively takes
    /// `pending_ipc` before consulting `take_ipc_notified` -- a
    /// coexisting bound-signal wake drops the committed message +
    /// deposited caps with no error. Healed shape: the notified
    /// consult precedes the destructive take (or a restore arm
    /// exists).
    #[test]
    fn defect_it3_pending_taken_before_notified() {
        let m = read_anchor(SYSCALL);
        let r = m.find("RECV_RESUME").expect("SYS_RECV resume drifted");
        let w = &m[r..m.len().min(r + 3_000)];
        let take = w.find("take_pending_ipc").expect("pending take drifted");
        let notified = w
            .find("take_ipc_notified")
            .expect("notified consult drifted");
        assert!(
            notified < take,
            "F-IT-3 healed: the notified consult precedes the pending take"
        );
    }

    /// F-IT-4 (m): the pop-family truncation arm -- a queue node whose
    /// `ThreadEntry` is erased mid-queue drops BOTH head and tail
    /// unconditionally (the dead entry's `next_blocked` is unreadable,
    /// so the arm guesses the queue empty), orphaning every live
    /// waiter behind it and leaving stale prev/next links for the
    /// next push. Healed shape: no arm writes `tail = None` and
    /// returns immediately beside a `head = None` -- the erased-entry
    /// arm must reclaim by bounded traversal, preserve the tail
    /// cursor, or be made unreachable by unlink-before-free.
    #[test]
    fn defect_it4_pop_truncates_live_tail() {
        fn truncation_arms(text: &str, head: &str, tail: &str) -> usize {
            text.match_indices(tail)
                .filter(|(i, _)| {
                    let back = &text[i.saturating_sub(200)..*i];
                    let ahead = &text[*i..text.len().min(i + 60)];
                    back.contains(head) && ahead.contains("return None;")
                })
                .count()
        }
        let e = read_anchor(ENDPOINT);
        assert_eq!(
            truncation_arms(&e, "self.send_head = None;", "self.send_tail = None;")
                + truncation_arms(&e, "self.recv_head = None;", "self.recv_tail = None;"),
            0,
            "F-IT-4 healed (endpoint): no arm truncates head AND tail on an erased entry"
        );
        let n = read_anchor(NOTIFICATION);
        assert_eq!(
            truncation_arms(&n, "self.head = None;", "self.tail = None;"),
            0,
            "F-IT-4 healed (notification): no arm truncates head AND tail on an erased entry"
        );
    }

    /// The defective sites pinned verbatim -- green at pin, red on
    /// drift so the defect pins above stay honest.
    #[test]
    fn defective_sites_verbatim_at_pin() {
        let s = read_anchor(SCHED);
        assert!(
            s.contains("if entry.tcb.pending_ipc.is_none() && entry.tcb.reply_thread.is_none() {")
        );
        assert!(s.contains("fn resume_thread_inner("));
        assert!(s.contains("entry.tcb.state = ThreadState::Ready;"));
        assert!(s.contains("pub fn take_ipc_notified() -> Option<u64> {"));
        let m = read_anchor(SYSCALL);
        assert!(m.contains("tcb.reply_owed = Some(pending.sender_idx)"));
        assert!(m.contains("tcb.reply_owed = Some(sender_idx)"));
        assert!(m.contains("tcb.take_pending_ipc()"));
        assert!(m.contains("scheduler::take_ipc_notified()"));
        assert!(m.contains("None => unsafe { core::ptr::read_volatile(&frame.rax) },"));
        let e = read_anchor(ENDPOINT);
        assert!(e.contains("self.send_head = None;"));
        assert!(e.contains("self.send_tail = None;"));
        assert!(e.contains("self.recv_head = None;"));
        assert!(e.contains("self.recv_tail = None;"));
        let n = read_anchor(NOTIFICATION);
        assert!(n.contains("pub fn pop_wait(&mut self) -> Option<PoppedPeer> {"));
        assert!(n.contains("self.tail = None;"));
    }

    /// Verified-good invariants the audit walked (the honest
    /// negatives) -- these are green and must stay green.
    #[test]
    fn honest_negatives_hold() {
        let n = read_anchor(NOTIFICATION);
        assert!(
            n.contains("fn bound_endpoint_wait(&self) -> Option<(usize, u64, ObjectHandle)> {"),
            "bound endpoint consult present"
        );
        assert!(
            n.contains("t.reply_thread.is_some()"),
            "bound consult refuses a reply-waiter"
        );
        assert!(
            n.contains("t.bound_notification != Some(self.self_handle)"),
            "bound consult requires TCB-side symmetry"
        );
        let s = read_anchor(SCHED);
        assert!(
            s.contains("entry.tcb.ipc_deadline == evt_deadline")
                && s.contains("entry.tcb.ipc_wait_seq == evt_wait_seq")
                && s.contains("entry.tcb.generation == evt_generation"),
            "timer drain triple-key liveness present"
        );
        assert!(
            s.contains("crate::cap::space::remove_thread_from_ipc_queues(idx)"),
            "consume-side identity-gated unlink present"
        );
        assert!(
            s.contains("thread is inside its pre-block window"),
            "pre-block window refusal present"
        );
        let m = read_anchor(SYSCALL);
        assert!(
            m.contains("reply target pairing torn before IPC commit"),
            "reply in-hold pairing recheck present"
        );
        let e = read_anchor(ENDPOINT);
        assert!(
            e.contains("self.is_bound_here(entry.tcb.blocked_on)"),
            "identity-gated neighbor writes present"
        );
        assert!(
            e.contains("PendingFault"),
            "deliberate single-slot PendingFault shape present"
        );
        let t = read_anchor(TCB);
        assert!(
            t.contains("pub enum ThreadState"),
            "ThreadState enum present"
        );
        let sp = read_anchor(SPACE);
        assert!(
            sp.contains("fn remove_thread_from_ipc_queues(&mut self, thread_idx: usize)"),
            "cap-space IPC sweep present"
        );
    }

    /// TRACK-U rows, lib.rs `pub mod` decls, whole-tree `fn defect_`
    /// sites, kernel/src loc by the newline convention -- every cell
    /// asserted equals the live recount including this lane's own
    /// admits (+1 row, +1 decl, +this file's defect sites).
    #[test]
    fn census_re_derived_at_pin_point() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_307 /* Re-aim (lane8): 1_248 -> 1_307 */, /* Re-aim (merge-corr-w25-ld2-bootinfo): 1_236 -> 1_248 (+12 newer rows) */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_235 -> 1_236 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_234 -> 1_235 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_233 -> 1_234 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_232 -> 1_233 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_231 -> 1_232 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_230 -> 1_231 */ /* Re-aim (merge-corr-w25-space-doors): 1_229 -> 1_230 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_228 -> 1_229 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_227 -> 1_228 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_226 -> 1_227 */ /* Re-aim (merge-corr-w25-ipc-pairing): 1_224 -> 1_225 */ /* Re-aim (merge-audit-vm-runloop): 1_225 -> 1_226 */
            /* Re-aim (merge-audit-space-doors): 1_223 -> 1_224 */
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_530 /* Re-aim (lane8): 1_462 -> 1_530 */, /* Re-aim (merge-corr-w25-ld2-bootinfo): 1_450 -> 1_462 (+12 newer decls) */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_449 -> 1_450 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_448 -> 1_449 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_447 -> 1_448 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_446 -> 1_447 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_445 -> 1_446 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_444 -> 1_445 */ /* Re-aim (merge-corr-w25-space-doors): 1_443 -> 1_444 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_442 -> 1_443 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_441 -> 1_442 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_440 -> 1_441 */ /* Re-aim (merge-corr-w25-ipc-pairing): 1_438 -> 1_439 */ /* Re-aim (merge-audit-vm-runloop): 1_439 -> 1_440 */
            /* Re-aim (merge-audit-space-doors): 1_437 -> 1_438 */
            "pub mod decl census"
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
        assert_eq!(mine, 7, "4 defect pins + 3 self-referential needles");
        // Re-aim (merge-corr-w25-lsr-doccell): base 1_407 -> 1_435 (in-window pin landings)
        assert_eq!(sites, 1_562 + mine /* Re-aim (merge-corr-w25-ld2-bootinfo): base 1_490 -> 1_562 (+72 sibling pin occurrences since last re-aim) */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): base 1_485 -> 1_490 (+5 r_rev_corr_vcpu_pending_relatch pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-doors): base 1_480 -> 1_485 (+5 r_rev_corr_ipc_doors pin occurrences) */ /* Re-aim (merge-rev-corr-lsr-doccell): base 1_472 -> 1_480 (+8 r_rev_corr_lsr_doccell pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-pairing): base 1_466 -> 1_472 (+6 r_rev_corr_ipc_pairing pin occurrences) */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_461 -> 1_466 */ /* Re-aim (merge-corr-w25-space-doors): base 1_459 -> 1_461 */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_455 -> 1_459 */ /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_451 -> 1_455 */ /* Re-aim (merge-audit-vm-runloop): base 1_443 -> 1_451 */, "defect-site census drifted"); /* Re-aim (merge-audit-space-doors): base 1_435 -> 1_443 (+8 audit-space-doors sites) */
        assert_eq!(dir_loc("kernel/src"), 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_805 (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */, "kernel/src total loc"); /* Re-aim (merge-corr-w25-lsr-doccell): 173_581 -> 173_804 (F-CLR-REV space.rs legs) */ /* Re-aim (merge-corr-w25-pmm-freedoc): 173_897 -> 173_903 (+6 pmm.rs free() doc heal) */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 173_903 -> 174_007 (+104 vm.rs pending-relatch heals) */ /* Re-aim (merge-corr-w25-vmx-rip-order): 174_007 -> 174_035 (+28 vmx/vmxrun rip-order heals) */ /* Re-aim (merge-corr-w25-space-doors): 174_035 -> 174_754 (+719 cap/space.rs door-arm heals, .rs-only) */
        /* Re-aim (merge-corr-w25-ipc-pairing): 173_804 -> 173_897 (+93 ipc-pairing heals) */
    }

    /// Zero production bytes changed: the lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (docs + tracker
    /// + pin + lib.rs + .gitignore + evidence + sidecar).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let root = repo_root();
        let out = Command::new("git")
            .args(["diff", "--name-only", BASE, LANE_HEAD])
            .current_dir(&root)
            .output()
            .expect("git diff");
        let names = String::from_utf8(out.stdout).expect("utf8");
        let allowed = [DOC, FINDINGS, TRACKER, SELF_RS, LIB, GITIGNORE];
        for line in names.lines() {
            assert!(
                allowed.contains(&line)
                    || line.starts_with("kernel/logs/audit-ipc-threads/")
                    || line == "kernel/logs/solo-integration/audit-ipc-threads.cmd.txt",
                "production byte drifted into the audit window: {line}"
            );
        }
    }

    /// Bookkeeping: TRACK-U END row + lib.rs x3 admits + .gitignore
    /// negations + evidence files; END asserts hatch on any successor
    /// landing.
    #[test]
    fn lane_records_admitted() {
        let track = read_anchor(TRACKER);
        assert!(
            track.contains("| audit-ipc-threads |"),
            "TRACK-U missing | audit-ipc-threads | END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_audit_ipc_threads\""),
            "lib.rs MODS missing r_audit_ipc_threads"
        );
        assert!(
            lib.contains("| audit-ipc-threads |"),
            "lib.rs ROWS missing | audit-ipc-threads |"
        );
        assert!(
            lib.contains("pub mod r_audit_ipc_threads;"),
            "lib.rs missing END decl pub mod r_audit_ipc_threads;"
        );
        assert!(
            track
                .lines()
                .last()
                .map(|l| l.starts_with("| audit-ipc-threads |") || crate::successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        assert!(
            lib.lines()
                .rev()
                .find(|l| l.starts_with("pub mod "))
                .map(|l| l.trim() == "pub mod r_audit_ipc_threads;" || crate::successor_admits(l))
                .unwrap_or(false),
            "lib.rs last pub mod is neither this lane's decl nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/audit-ipc-threads/**/*.log",
            "!kernel/logs/audit-ipc-threads/**/*.txt",
            "!kernel/logs/solo-integration/audit-ipc-threads.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        let ev = anchor_path("kernel/logs/audit-ipc-threads");
        assert!(ev.is_dir(), "evidence dir exists");
        assert!(ev.join("sites.txt").exists());
        assert!(ev.join("census.txt").exists());
        assert!(ev.join("suite.log").exists());
    }

    /// US-ASCII on every file this lane adds (doc, pin, evidence,
    /// sidecar) -- the record contract is byte-clean.
    #[test]
    fn added_files_ascii() {
        for rel in [
            DOC,
            SELF_RS,
            "kernel/logs/audit-ipc-threads/sites.txt",
            "kernel/logs/audit-ipc-threads/census.txt",
            "kernel/logs/audit-ipc-threads/suite.log",
            "kernel/logs/solo-integration/audit-ipc-threads.cmd.txt",
        ] {
            let b =
                std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
            assert!(b.iter().all(|&c| c < 0x80), "non-ASCII byte in {rel}");
        }
    }
}
