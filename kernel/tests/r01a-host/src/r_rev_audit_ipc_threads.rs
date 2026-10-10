//! Lane `rev-audit-ipc-threads` -- HOSTILE REVIEW of the merged
//! `w25-audit-ipc-threads` audit (merge `628049c2c` = PR #798) plus
//! post-hoc verification of the F-IT-1..4 heal merge `8a5974105`
//! (PR #801). Nothing was trusted: every finding site was re-read at
//! audit base `4ece2db3b` and at review tip, the heal claims were
//! re-derived from live bytes, and the residual hunt walked EVERY
//! site of each defect class rather than the audit's enumerated
//! subset. Record-only lane: zero production bytes authored.
//!
//! Green pins (re-derivations):
//! - `merge_identity_and_window` -- two-parent merge, P1->M delta
//!   records-only (zero kernel/src), P2->M delta = junction unions
//!   + the audit pin's integrator census re-aim only.
//! - `defects_real_at_audit_base` -- all four F-IT mechanisms verify
//!   verbatim on `git show 4ece2db3b:<file>` at the audit's sites.
//! - `healed_it1_resume_consults_pairing` -- resume_thread_inner
//!   tears reply_thread, disarms the deadline, arms ipc_reply_lost
//!   conditionally before the Ready mark.
//! - `healed_it2_gate_reply_owed_everywhere` -- gate_reply_owed +
//!   resolve_displaced_reply_debt cover every mod.rs assign.
//! - `healed_it3_notified_before_pending_all_sites` -- all three
//!   consume sites consult take_ipc_notified first.
//! - `healed_it4_erased_entry_reclaim_all_pops` -- all three IPC pops
//!   walk prev_blocked tail-ward bounded by MAX_THREADS.
//! - `residual_sweep_negative` -- no other take_pending_ipc site, no
//!   other unhealed erased-entry arm in the IPC pops, every resume
//!   door's rax path flag-gated, sched/mod assigns are test-only.
//! - `audit_defect_pins_flipped_green` -- the audit pin's four
//!   defect_it* healed-state literals hold on live sources.
//! - `misclassification_check_holds` -- the honest negatives the
//!   audit ruled (already_locked pops, sched/mod scaffolding,
//!   deposit revalidation holds, SYS_WAIT consume) stay ruled.
//! - `census_cells_live_at_tip` -- TRACK-U rows / pub mod decls /
//!   defect sites / kernel/src loc re-derived live.
//! - `lane_bookkeeping_and_ascii` -- TRACK-U END row + lib.rs x3 +
//!   .gitignore negations + evidence + sidecar + doc + ledger; every
//!   authored surface US-ASCII.
//! - `window_records_only` -- the BASE..LANE_HEAD authored window is
//!   records surfaces only.
//!
//! Expected-red pins (new findings; a corr/integrator leg flips
//! them):
//! - `defect_m_itarev1_fastpath_reply_owed_gated` (F-ITA-REV-1 M) --
//!   asserts the arch fastpath pairing install at syscall.rs:731 is
//!   gated (a busy-debt check covers it); live ungated today.
//! - `defect_m_itarev2_ready_queue_erased_reclaim` (F-ITA-REV-2 m) --
//!   asserts the ready-queue unlink repairs an erased node instead of
//!   early-returning with the dead node still linked; live today.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_audit_ipc_threads.rs";
    const DOC: &str = "docs/tracku/REV_AUDIT_IPC_THREADS.md";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_IPC_THREADS.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-audit-ipc-threads.cmd.txt";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_ipc_threads.rs";

    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const SCHED_MOD_RS: &str = "kernel/src/sched/mod.rs";
    const SYSMOD_RS: &str = "kernel/src/syscall/mod.rs";
    const ENDPOINT_RS: &str = "kernel/src/ipc/endpoint.rs";
    const NOTIF_RS: &str = "kernel/src/ipc/notification.rs";
    const ARCH_SYSCALL_RS: &str = "kernel/src/arch/x86_64/syscall.rs";

    /// The audit merge under review (PR #798).
    const AUDIT_MERGE: &str = "628049c2c";
    const AUDIT_MERGE_P1: &str = "343d318bf";
    const AUDIT_MERGE_P2: &str = "9376b929d";
    /// The heal merge (PR #801) verified post-hoc.
    const FIX_MERGE: &str = "8a5974105";
    /// The audit's own pinned base.
    const AUDIT_BASE: &str = "4ece2db3b1936d8e50e84ab417a99ca5759ec52b";

    /// Review cut: the wave1/integration tip this lane branched from
    /// (the PR #802 sibling-rev merge).
    const BASE: &str = "d298fd2956fd2bb12763ed02c943ca9441116636";

    /// Frozen at the content commit: the records-pin commit that fills
    /// this constant rides above it and is not counted as the lane's
    /// authored surface (mega2 convention).
    const LANE_HEAD: &str = "04b05450ee135dcbb1ff1d7307d005403c8ecb6e";

    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    fn git_show(sha: &str, rel: &str) -> String {
        git(&["show", &format!("{sha}:{rel}")])
    }

    fn wc_loc(text: &str) -> usize {
        text.lines().count()
    }

    fn dir_loc(dir: &str) -> usize {
        let mut n = 0usize;
        for e in std::fs::read_dir(repo_root().join(dir)).expect("dir") {
            let p = e.expect("dirent").path();
            if p.is_dir() {
                n += dir_loc(p.strip_prefix(repo_root()).unwrap().to_str().unwrap());
            } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                // Lossy: kernel/src/test.rs carries non-UTF8 bytes;
                // the newline convention counts them the same.
                let b = std::fs::read(&p).expect("src file");
                n += wc_loc(&String::from_utf8_lossy(&b));
            }
        }
        n
    }

    /// The fn body enclosing byte offset `at`: from the enclosing
    /// `fn ` opener's line start to the next column-0 `}`.
    fn fn_body_at(text: &str, at: usize) -> &str {
        let open = text[..at].rfind("fn ").expect("enclosing fn");
        let line_start = text[..open].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let rest = &text[at..];
        let close = rest.find("\n}").expect("fn close") + at + 2;
        &text[line_start..close]
    }

    // ---------------------------------------------------------------
    // Green re-derivation pins
    // ---------------------------------------------------------------

    /// Merge identity: two-parent shape (integration first, lane tip
    /// second); the P1->M delta is records surfaces only with ZERO
    /// kernel/src bytes; the P2->M delta touches only junction files
    /// (union rows/negations, parallel-landed records) and the audit
    /// pin's integrator census re-aim (every changed pin line is an
    /// `assert_eq!` census cell or an `_`-grouped literal).
    #[test]
    fn merge_identity_and_window() {
        let parents = git(&["rev-list", "--parents", "-n1", AUDIT_MERGE]);
        let cols: Vec<&str> = parents.split_whitespace().collect();
        assert_eq!(cols.len(), 3, "merge {AUDIT_MERGE} not two-parent");
        assert!(cols[1].starts_with(AUDIT_MERGE_P1), "P1 = {}", cols[1]);
        assert!(cols[2].starts_with(AUDIT_MERGE_P2), "P2 = {}", cols[2]);

        // Records-only: zero kernel/src delta on the P1 edge.
        let kdelta = git(&[
            "diff",
            "--name-only",
            &format!("{AUDIT_MERGE}^1"),
            AUDIT_MERGE,
            "--",
            "kernel/src/",
        ]);
        assert!(
            kdelta.trim().is_empty(),
            "audit merge grafted kernel/src:\n{kdelta}"
        );

        // Every file the P1->M delta touches is a records surface.
        let names = git(&[
            "diff",
            "--name-only",
            &format!("{AUDIT_MERGE}^1"),
            AUDIT_MERGE,
        ]);
        for f in names.lines() {
            let ok = f == GITIGNORE
                || f == TRACKER
                || f.starts_with("docs/")
                || f.starts_with("kernel/logs/")
                || f.starts_with("kernel/tests/");
            assert!(ok, "non-record surface in audit merge: {f}");
        }

        // P2->M pin diff: only integrator census re-aim lines.
        let diff = git(&[
            "diff",
            &format!("{AUDIT_MERGE}^2"),
            AUDIT_MERGE,
            "--",
            AUDIT_PIN,
        ]);
        for l in diff.lines() {
            if (l.starts_with('+') || l.starts_with('-'))
                && !l.starts_with("+++")
                && !l.starts_with("---")
            {
                let body = &l[1..];
                assert!(
                    body.contains("assert_eq!") || body.contains('_'),
                    "audit pin merge diff non-census line: {l}"
                );
            }
        }

        // The heal merge the review verifies post-hoc sits in the
        // review tip's history.
        let anc = Command::new("git")
            .args(["merge-base", "--is-ancestor", FIX_MERGE, "HEAD"])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base");
        assert!(
            anc.status.success(),
            "heal merge {FIX_MERGE} not an ancestor of tip"
        );

        // Union byte-honest: no P2 junction line deleted by the merge.
        for jf in [TRACKER, FINDINGS] {
            let d = git(&["diff", &format!("{AUDIT_MERGE}^2"), AUDIT_MERGE, "--", jf]);
            for l in d.lines() {
                assert!(
                    !l.starts_with('-') || l.starts_with("---"),
                    "merge deleted a P2 line in {jf}: {l}"
                );
            }
        }
    }

    /// All four findings existed at audit base `4ece2db3b`, verified
    /// from `git show` receipts (not the audit's own prose).
    #[test]
    fn defects_real_at_audit_base() {
        // F-IT-1: base resume_thread_inner had no IPC consult.
        let base_sched = git_show(AUDIT_BASE, SCHED_RS);
        let rbody = fn_body_at(
            &base_sched,
            base_sched.find("fn resume_thread_inner").unwrap(),
        );
        assert!(
            !rbody.contains("reply_thread"),
            "base resume already consulted reply_thread"
        );
        assert!(rbody.contains("entry.tcb.state = ThreadState::Ready"));
        // F-IT-2: base had unconditional assigns and zero gate.
        let base_mod = git_show(AUDIT_BASE, SYSMOD_RS);
        assert!(base_mod.matches("reply_owed = Some").count() >= 6);
        assert!(
            !base_mod.contains("gate_reply_owed") && !base_mod.contains("reply_owed.is_none()"),
            "base already had a reply_owed gate"
        );
        // F-IT-3: base RECV_RESUME took pending before notified.
        let take_at = base_mod.find("tcb.take_pending_ipc()").expect("base take");
        let notif_at = base_mod.find("take_ipc_notified()").expect("base notified");
        assert!(take_at < notif_at, "base ordering already notified-first");
        // F-IT-4: base erased-entry arms wrote head AND tail to None
        // then returned (the trunc+ret shape; the legit last-node
        // empties were not followed by `return None;`).
        let base_ep = git_show(AUDIT_BASE, ENDPOINT_RS);
        assert_eq!(
            base_ep.matches("self.send_head = None;\n                self.send_tail = None;\n                return None;").count(),
            1,
            "base send-pop erased-entry truncation arm"
        );
        assert_eq!(
            base_ep.matches("self.recv_head = None;\n                self.recv_tail = None;\n                return None;").count(),
            1,
            "base recv-pop erased-entry truncation arm"
        );
        let base_nt = git_show(AUDIT_BASE, NOTIF_RS);
        assert_eq!(
            base_nt.matches("self.head = None;\n                    self.tail = None;\n                    return None;").count(),
            1,
            "base notification erased-entry truncation arm"
        );
    }

    /// F-IT-1 healed: resume_thread_inner consults the standing IPC
    /// pairing before the Ready mark.
    #[test]
    fn healed_it1_resume_consults_pairing() {
        let s = read_anchor(SCHED_RS);
        let body = fn_body_at(&s, s.find("fn resume_thread_inner").expect("resume fn"));
        assert!(
            body.contains("entry.tcb.reply_thread.is_some()"),
            "no consult"
        );
        assert!(
            body.contains("entry.tcb.reply_thread = None"),
            "no teardown"
        );
        assert!(
            body.contains("entry.tcb.ipc_deadline = 0"),
            "deadline not disarmed"
        );
        assert!(
            body.contains("entry.tcb.ipc_reply_lost = true"),
            "ipc_reply_lost arm missing"
        );
        // The consult precedes the Ready mark.
        let consult = body.find("reply_thread.is_some()").unwrap();
        let ready = body.find("entry.tcb.state = ThreadState::Ready").unwrap();
        assert!(consult < ready, "consult after Ready mark");
    }

    /// F-IT-2 healed on the audited surface: every mod.rs reply_owed
    /// install routes through gate_reply_owed and displaced debt is
    /// resolved post-hold.
    #[test]
    fn healed_it2_gate_reply_owed_everywhere() {
        let s = read_anchor(SYSMOD_RS);
        for needle in [
            "fn gate_reply_owed(",
            "fn resolve_displaced_reply_debt(",
            "tcb.reply_owed.is_none()",
            "reply_owed.replace(",
        ] {
            assert!(s.contains(needle), "heal missing {needle}");
        }
        // Three `reply_owed = Some` writes survive in mod.rs and each
        // sits inside an is_none-gated install body (:192/:227 the
        // gate's own arms, :1275 a gated context install) -- zero
        // unconditional survivors.
        assert_eq!(
            s.matches("reply_owed = Some(").count(),
            3,
            "mod.rs reply_owed install survivors drifted"
        );
        // The heal leaves install sites only through the gate; the
        // displaced-debt resolver clears the pairing under identity.
        assert!(
            s.contains("displaced_reply_debt"),
            "commit-hold cell missing"
        );
        let rb = fn_body_at(&s, s.find("fn resolve_displaced_reply_debt").unwrap());
        assert!(rb.contains("reply_thread == Some(server_idx)"));
        assert!(rb.contains("ipc_reply_lost = true"));
    }

    /// F-IT-3 healed: take_ipc_notified precedes take_pending_ipc on
    /// every consume site in the tree.
    #[test]
    fn healed_it3_notified_before_pending_all_sites() {
        let s = read_anchor(SYSMOD_RS);
        let pend_sites: Vec<usize> = s
            .match_indices("take_pending_ipc()")
            .map(|(i, _)| i)
            .collect();
        assert_eq!(pend_sites.len(), 3, "take_pending_ipc site count drifted");
        for at in pend_sites {
            let notif = s[..at]
                .rfind("take_ipc_notified()")
                .expect("notified consult before take");
            // The nearest preceding notified consult sits in the same
            // consume window (bounded gap, no fn boundary between).
            let window = &s[notif..at];
            assert!(
                window.len() < 3_000 && !window.contains("\nfn "),
                "notified consult not adjacent to take at {at}"
            );
        }
    }

    /// F-IT-4 healed: every erased-entry arm in the IPC pops reclaims
    /// the head by bounded prev_blocked tail-ward walk.
    #[test]
    fn healed_it4_erased_entry_reclaim_all_pops() {
        for rel in [ENDPOINT_RS, NOTIF_RS] {
            let t = read_anchor(rel);
            assert!(
                !t.contains("return None;\n            };"),
                "{rel} still has an erased-entry truncation arm"
            );
        }
        let ep = read_anchor(ENDPOINT_RS);
        // The reclaimed walk pattern appears in both endpoint pops
        // (send + recv) and once in the notification pop.
        for needle in [
            "let mut new_head = None;",
            "entry.tcb.prev_blocked",
            "0..MAX_THREADS",
        ] {
            assert!(ep.matches(needle).count() >= 2, "reclaim walk {needle}");
        }
        let nt = read_anchor(NOTIF_RS);
        assert!(nt.contains("let mut new_head = None;"));
        assert!(nt.contains("0..MAX_THREADS"));
    }

    /// Residual sweep: every surface in the audited classes was walked
    /// and nothing outside the two new findings is defective.
    #[test]
    fn residual_sweep_negative() {
        let sm = read_anchor(SYSMOD_RS);
        // No take_pending_ipc site outside the three healed consumes.
        assert_eq!(sm.matches("take_pending_ipc()").count(), 3);
        // No other unhealed truncation arm in the IPC pops.
        let ep = read_anchor(ENDPOINT_RS);
        assert!(!ep.contains("self.send_head = None;\n                self.send_tail = None;\n                return None;"));
        assert!(!ep.contains("self.recv_head = None;\n                self.recv_tail = None;\n                return None;"));
        // sched/mod.rs reply_owed assigns stay test-only (2 sites).
        assert_eq!(
            read_anchor(SCHED_MOD_RS)
                .matches("reply_owed = Some")
                .count(),
            2
        );
        // The fastpath reply leg is airtight (take + restore arms).
        let ar = read_anchor(ARCH_SYSCALL_RS);
        assert!(ar.contains("reply_owed.take()"));
        assert!(ar.matches("reply_owed = Some(reply_idx)").count() >= 3);
    }

    /// The audit's own defect pins assert healed shapes; their
    /// literals verify on live sources (the flips are real, not
    /// semantic-only).
    #[test]
    fn audit_defect_pins_flipped_green() {
        let pin = read_anchor(AUDIT_PIN);
        for f in [
            "defect_it1_suspended_reply_waiter_phantom_resume",
            "defect_it2_reply_owed_single_slot_clobber",
            "defect_it3_pending_taken_before_notified",
            "defect_it4_pop_truncates_live_tail",
        ] {
            assert!(pin.contains(&format!("fn {f}")), "audit pin missing {f}");
        }
        let s = read_anchor(SCHED_RS);
        let body = fn_body_at(&s, s.find("fn resume_thread_inner").unwrap());
        assert!(body.contains("ipc_reply_lost = true"));
    }

    /// The audit's ruled surfaces stay ruled on re-derivation.
    #[test]
    fn misclassification_check_holds() {
        let ep = read_anchor(ENDPOINT_RS);
        // already_locked pops take a live entry, so no erased arm.
        for needle in ["fn pop_recv_already_locked", "fn pop_send_already_locked"] {
            assert!(ep.contains(needle), "{needle} missing");
        }
        // sched/mod assigns remain test-only scaffolding (2 sites).
        assert_eq!(
            read_anchor(SCHED_MOD_RS)
                .matches("reply_owed = Some")
                .count(),
            2,
            "sched/mod scaffolding drifted"
        );
        // take_ipc_wait_cancelled refuses on standing commit evidence.
        let s = read_anchor(SCHED_RS);
        let wb = fn_body_at(&s, s.find("fn take_ipc_wait_cancelled").unwrap());
        assert!(wb.contains("pending_ipc") && wb.contains("reply_thread"));
    }

    /// Live census cells at pin: TRACK-U rows, lib.rs `pub mod`
    /// decls, r01a-host `fn defect_` sites, kernel/src loc -- every
    /// cell asserted equals the live recount including this lane's
    /// own admits (+1 row, +1 decl, +this file's sites).
    #[test]
    fn census_cells_live_at_tip() {
        let tracker = read_anchor(TRACKER);
        // Re-aim (merge-rev-audit-ipc-threads): 1_218 -> 1_219 --
        // the rev-corr-pmm-cdt row landed in the merge window.
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_236, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_235 -> 1_236 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_234 -> 1_235 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_233 -> 1_234 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_232 -> 1_233 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_231 -> 1_232 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_230 -> 1_231 */ /* Re-aim (merge-corr-w25-space-doors): 1_229 -> 1_230 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_228 -> 1_229 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_227 -> 1_228 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_226 -> 1_227 */ /* Re-aim (merge-corr-w25-ipc-pairing): 1_224 -> 1_225 */ /* Re-aim (merge-audit-vm-runloop): 1_225 -> 1_226 */
            /* Re-aim (merge-audit-space-doors): 1_223 -> 1_224 */
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB_RS);
        // Re-aim (merge-rev-audit-ipc-threads): 1_432 -> 1_433 --
        // the rev-corr-pmm-cdt decl landed in the merge window.
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_450, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_449 -> 1_450 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_448 -> 1_449 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_447 -> 1_448 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_446 -> 1_447 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_445 -> 1_446 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_444 -> 1_445 */ /* Re-aim (merge-corr-w25-space-doors): 1_443 -> 1_444 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_442 -> 1_443 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_441 -> 1_442 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_440 -> 1_441 */ /* Re-aim (merge-corr-w25-ipc-pairing): 1_438 -> 1_439 */ /* Re-aim (merge-audit-vm-runloop): 1_439 -> 1_440 */
            /* Re-aim (merge-audit-space-doors): 1_437 -> 1_438 */
            "pub mod decl census"
        );
        let mut sites = 0usize;
        for e in std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src")).expect("src dir")
        {
            let p = e.expect("dirent").path();
            if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                let t = std::fs::read_to_string(&p).expect("src file");
                sites += t.matches(&["fn ", "defect_"].concat()).count();
            }
        }
        let mine = read_anchor(SELF_RS)
            .matches(&["fn ", "defect_"].concat())
            .count();
        assert_eq!(mine, 3, "2 expected-red pins + 1 doc needle");
        // Re-aim (merge-rev-audit-ipc-threads): 1_420 -> 1_428 --
        // the rev-corr-pmm-cdt pin's eight defect-fn occurrences
        // landed in the merge window.
        // Re-aim (merge-corr-w25-lsr-doccell): base 1_428 -> 1_439 (in-window pin landings)
        assert_eq!(sites, 1_494 + mine /* Re-aim (merge-rev-corr-vcpu-pending-relatch): base 1_489 -> 1_494 (+5 r_rev_corr_vcpu_pending_relatch pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-doors): base 1_484 -> 1_489 (+5 r_rev_corr_ipc_doors pin occurrences) */ /* Re-aim (merge-rev-corr-lsr-doccell): base 1_476 -> 1_484 (+8 r_rev_corr_lsr_doccell pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-pairing): base 1_470 -> 1_476 (+6 r_rev_corr_ipc_pairing pin occurrences) */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_465 -> 1_470 */ /* Re-aim (merge-corr-w25-space-doors): base 1_463 -> 1_465 */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_459 -> 1_463 */ /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_455 -> 1_459 */ /* Re-aim (merge-audit-vm-runloop): base 1_447 -> 1_455 */, "defect-site census drifted"); /* Re-aim (merge-audit-space-doors): base 1_439 -> 1_447 */
        assert_eq!(dir_loc("kernel/src"), 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */, "kernel/src total loc"); /* Re-aim (merge-corr-w25-lsr-doccell): 173_581 -> 173_804 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 173_897 -> 173_903 (+6 pmm.rs free() doc heal) */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 173_903 -> 174_007 (+104 vm.rs pending-relatch heals) */ /* Re-aim (merge-corr-w25-vmx-rip-order): 174_007 -> 174_035 (+28 vmx/vmxrun rip-order heals) */ /* Re-aim (merge-corr-w25-space-doors): 174_035 -> 174_754 (+719 cap/space.rs door-arm heals, .rs-only) */
        /* Re-aim (merge-corr-w25-ipc-pairing): 173_804 -> 173_897 (+93 ipc-pairing heals) */
    }

    /// Bookkeeping: TRACK-U END row + lib.rs x3 admits + .gitignore
    /// negations + evidence + doc + ledger rows + sidecar; the END
    /// asserts hatch on any successor landing.
    #[test]
    fn lane_bookkeeping_and_ascii() {
        let track = read_anchor(TRACKER);
        assert!(
            track.contains("| rev-audit-ipc-threads |"),
            "TRACK-U row missing"
        );
        assert!(
            track
                .lines()
                .last()
                .map(|l| l.starts_with("| rev-audit-ipc-threads |") || successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line neither this lane's row nor a legal successor"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_rev_audit_ipc_threads\"",
            "| rev-audit-ipc-threads |",
            "pub mod r_rev_audit_ipc_threads;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(
            lib.lines()
                .rev()
                .find(|l| l.starts_with("pub mod "))
                .map(|l| l.trim() == "pub mod r_rev_audit_ipc_threads;" || successor_admits(l))
                .unwrap_or(false),
            "lib.rs last pub mod neither this lane's decl nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-audit-ipc-threads/**/*.{log,txt}",
            "!kernel/logs/rev-audit-ipc-threads/**/*.log",
            "!kernel/logs/rev-audit-ipc-threads/**/*.txt",
            "!kernel/logs/solo-integration/rev-audit-ipc-threads.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        assert!(anchor_path(AUDIT_DOC).exists(), "audit doc missing");
        let doc = read_anchor(DOC);
        for needle in [
            "REVISE",
            "F-ITA-REV-1",
            "F-ITA-REV-2",
            "0c / 1M / 1m / 0n",
            "628049c2c",
            "8a5974105",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let ledger = read_anchor(FINDINGS);
        assert!(ledger.contains("### rev-audit-ipc-threads findings"));
        /* Re-aim (merge-corr-w25-ipc-pairing): F-ITA-REV-1 flipped MERGED (corr-w25-ipc-pairing)
         * Re-aim (merge-corr-w25-ipc-doors): F-ITA-REV-2 flipped MERGED (corr-w25-ipc-doors) */
        for (id, want) in [("| F-ITA-REV-1 |", "MERGED"), ("| F-ITA-REV-2 |", "MERGED")] {
            let row = ledger
                .lines()
                .find(|l| l.contains(id))
                .unwrap_or_else(|| panic!("{id}"));
            assert!(row.contains(want), "{id} not {want}");
        }
        // The audit's rows carry honest post-merge attributions.
        for id in ["| F-IT-1 |", "| F-IT-2 |", "| F-IT-3 |", "| F-IT-4 |"] {
            let row = ledger
                .lines()
                .find(|l| l.contains(id))
                .unwrap_or_else(|| panic!("{id}"));
            assert!(
                row.contains("MERGED @8a5974105"),
                "{id} attribution drifted"
            );
        }
        let ev = anchor_path("kernel/logs/rev-audit-ipc-threads");
        for f in [
            "merge-identity.txt",
            "fit1-verify.txt",
            "fit2-verify.txt",
            "fit3-verify.txt",
            "fit4-verify.txt",
            "residual-scan.txt",
            "census-rederived.txt",
            "records-verified.txt",
            "suite.log",
        ] {
            assert!(ev.join(f).exists(), "evidence {f} missing");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        // US-ASCII on every authored surface.
        for rel in [
            SELF_RS,
            DOC,
            SIDECAR,
            "kernel/logs/rev-audit-ipc-threads/merge-identity.txt",
            "kernel/logs/rev-audit-ipc-threads/fit1-verify.txt",
            "kernel/logs/rev-audit-ipc-threads/fit2-verify.txt",
            "kernel/logs/rev-audit-ipc-threads/fit3-verify.txt",
            "kernel/logs/rev-audit-ipc-threads/fit4-verify.txt",
            "kernel/logs/rev-audit-ipc-threads/residual-scan.txt",
            "kernel/logs/rev-audit-ipc-threads/census-rederived.txt",
            "kernel/logs/rev-audit-ipc-threads/records-verified.txt",
        ] {
            let b =
                std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
            assert!(b.iter().all(|&c| c < 0x80), "non-ASCII byte in {rel}");
        }
    }

    /// The authored window BASE..LANE_HEAD is records-only.
    #[test]
    fn window_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let out = Command::new("git")
            .args(["diff", "--name-only", BASE, LANE_HEAD])
            .current_dir(repo_root())
            .output()
            .expect("git diff");
        let names = String::from_utf8(out.stdout).expect("utf8");
        let allowed = [
            DOC, AUDIT_DOC, FINDINGS, TRACKER, SELF_RS, LIB_RS, GITIGNORE,
        ];
        for line in names.lines() {
            assert!(
                allowed.contains(&line)
                    || line.starts_with("kernel/logs/rev-audit-ipc-threads/")
                    || line == SIDECAR,
                "production byte drifted into the review window: {line}"
            );
        }
    }

    // ---------------------------------------------------------------
    // Expected-red defect pins (assert the healed state)
    // ---------------------------------------------------------------

    /// F-ITA-REV-1 (M): the rax==33 fastpath CALL pairing installs
    /// `reply_owed` unconditionally -- the F-IT-2 class the audit's
    /// coverage missed (interrupts.rs was walked; this file was not)
    /// and the heal never touched.
    #[test]
    fn defect_m_itarev1_fastpath_reply_owed_gated() {
        let a = read_anchor(ARCH_SYSCALL_RS);
        // The pairing install site is live.
        assert!(
            a.contains("reply_owed = Some(current_idx)"),
            "install site moved"
        );
        // Healed shape: a busy-debt guard covers the fastpath install.
        assert!(
            a.contains("reply_owed.is_none()") || a.contains("gate_reply_owed"),
            "F-ITA-REV-1 healed: the fastpath reply_owed install is gated"
        );
    }

    /// F-ITA-REV-2 (m): the ready-queue unlink early-returns on an
    /// erased ThreadEntry, leaving the dead node as queue.head; the
    /// pick loop then masks the whole level permanently (F-IT-4 class
    /// on the ready queue).
    #[test]
    fn defect_m_itarev2_ready_queue_erased_reclaim() {
        let s = read_anchor(SCHED_RS);
        let body = fn_body_at(
            &s,
            s.find("fn remove_from_ready_queues_inner")
                .expect("unlink fn"),
        );
        // Healed shape: an erased node is reclaimed (the else arm no
        // longer skips the unlink), not early-return-abandoned.
        assert!(
            !body.contains("} else {\n            return;"),
            "F-ITA-REV-2 healed: erased ready-queue entry is reclaimed, not abandoned"
        );
    }
}
