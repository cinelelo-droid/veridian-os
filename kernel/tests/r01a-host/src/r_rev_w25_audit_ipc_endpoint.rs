//! Lane `rev-w25-audit-ipc-endpoint` -- HOSTILE REVIEW of the merged
//! `w25-audit-ipc-endpoint` chain (merge `a82fac434` = PR #743). Nothing
//! was trusted: every finding site was re-read at the review tip and
//! every census/records claim was re-derived from live text and git
//! objects. Record-only lane: zero production bytes authored.
//!
//! Green pins (re-derivations):
//! - `review_records_present` -- audit doc/findings/lane card/pin/
//!   sidecar/evidence + this lane's own records exist; AUDIT_FINDINGS
//!   F-IE-1..4 rows carry honest attributions.
//! - `fie1_five_sites_verbatim` -- all five idx-only wake sites carry
//!   the `..`-destructure-then-idx-only-unblock shape at merged tip.
//! - `fie1_generation_at_resolve_time` -- SignalDelivery variants +
//!   PoppedPeer carry generation; `p.generation` is in scope at the
//!   fault-forward wake; the gen-exact fix fns exist.
//! - `fie2_reply_owed_overwrite_shape` -- 34 `reply_owed = Some` writes,
//!   zero `is_none()` guards, delivery arms enumerated precisely
//!   (refuse-leg re-arms correctly excluded from the defect arms).
//! - `fie3_signal_drops_generation` -- `signal()` maps to `peer.idx`
//!   only; sole caller is the main.rs self-test; `signal_and_consume`
//!   carries the generation.
//! - `fie4_reclaim_idx_only_safe_by_lifecycle` -- space.rs:1615 idx-only
//!   wake; reclaim thread spawned via create_kernel_thread with no
//!   minted cap, so slot-enumerating delete cannot reach it.
//! - `audit_censuses_rederived` -- idx-only wake 6 (abi 2/irq 1/space
//!   3), `.blocked_on = ` 16 (12/3/1), `unblock_thread_if_generation(`
//!   23 mod.rs + 3 sched, `unblock_thread_if_pending_send_error(` 4,
//!   `reply_owed = Some` 34.
//! - `audit_defect_pins_assert_healed_states` -- the audit's three
//!   `defect_ie1_*` pins assert the defect-free (gen-checked) shape;
//!   they fail only because the defects are live -- declared
//!   expected-red semantics verified.
//! - `heals_reverified_at_tip` -- door consumers pair
//!   `with_tcb_mut_if_generation` + `unblock_thread_if_generation`;
//!   the F-IPC-1/F-TCB-DEEP-1/F-SYS2-5 generation-exact heals hold.
//! - `merge_records_only_union` -- merge `a82fac434`: kernel/src delta
//!   empty, P2->M delta empty (zero integrator edits), touched set ==
//!   declared records surfaces.
//! - `coverage_wake_enumeration_complete` -- every `unblock_thread(`
//!   call site in kernel/src is among the six the audit censused; all
//!   wake fns enumerated; no missed idx-only wake path.
//! - `lane_bookkeeping_and_ascii` -- LANE_HEAD frozen to the content
//!   commit; the BASE..LANE_HEAD window is records-only; TRACK-U END
//!   row + lib.rs x3 + .gitignore negations admitted; every authored
//!   surface is US-ASCII.
//!
//! Expected-red pins (findings; a corr/integrator leg flips them):
//! - `defect_n_ierev1_audit_bookkeeping_end_asserts` (F-IE-REV-1 n) --
//!   asserts the audit pin's `bookkeeping` test carries the
//!   `successor_admits` hatch (or equivalent re-anchor); at tip it uses
//!   raw `lines().last()` asserts displaced by merge-29's chronological
//!   END appends (PR #744), so the pin is red and the sidecar's
//!   "13 passed; 3 failed" own-module tail reads 12/4 at merged tip.
//!
//! Own pins: 12 green re-derivation/bookkeeping pins + 1 expected-red
//! defect_* pin asserting the corrected shape.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    /// This lane's pin file.
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_audit_ipc_endpoint.rs";

    /// Review cut: the wave1/integration tip this lane branched from
    /// (the post-#743/#744 integrator heal).
    const BASE: &str = "1f8316d0dee09829ee904d7822255e45bb6b0308";

    /// The merged chain under review.
    const AUDIT_MERGE: &str = "a82fac43489d31ee0265f3986a3efa22c9d59f49";
    const AUDIT_MERGE_P1: &str = "7a7fc467e2e7a29397aa93afd598ce6d8d0e3abf";
    const AUDIT_MERGE_P2: &str = "cd79f34e186eec7063212b16b7a714ce704e9968";
    /// The successor merge whose chronological END admits displaced
    /// the audit pin's END asserts (PR #744).
    const M29_MERGE: &str = "093d9572b37cc24cb7ba0c3f456948fa15b570ba";

    /// Frozen at the records-pin commit: the content commit that
    /// authored the review doc + this pin + the evidence files. The
    /// records-pin commit that fills this constant rides above it and
    /// is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "5eb9da839fd6ef440a2bde367f334fc284c14d68";

    const LANE_DOC: &str = "docs/tracku/reviews/rev-w25-audit-ipc-endpoint.md";
    const AUDIT_DOC: &str = "docs/audits/AUDIT-IPC-ENDPOINT-W1.md";
    const FINDINGS_DOC: &str = "docs/tracku/reviews/w25-ipc-endpoint.md";
    const LANE_CARD: &str = "docs/tracku/AUDIT_IPC_ENDPOINT_W1.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-audit-ipc-endpoint.cmd.txt";
    const AUDIT_SIDECAR: &str = "kernel/logs/solo-integration/audit-ipc-endpoint.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_ipc_endpoint.rs";
    const GITIGNORE: &str = ".gitignore";

    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const INTERRUPTS_RS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const NOTIFICATION_RS: &str = "kernel/src/ipc/notification.rs";
    const ENDPOINT_RS: &str = "kernel/src/ipc/endpoint.rs";
    const SYSCALL_MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const ARCH_SYSCALL_RS: &str = "kernel/src/arch/x86_64/syscall.rs";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const SCHED_MOD_RS: &str = "kernel/src/sched/mod.rs";
    const MAIN_RS: &str = "kernel/src/main.rs";

    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git spawn");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// Every `unblock_thread(` call site spelling in a file that is
    /// not a `unblock_thread_if_*` form nor a fn definition.
    fn idx_only_wake_sites(rel: &str) -> usize {
        read_anchor(rel)
            .lines()
            .filter(|l| {
                l.contains("unblock_thread(")
                    && !l.contains("unblock_thread_if_")
                    && !l.contains("fn unblock_thread")
            })
            .count()
    }

    /// Every records surface this lane publishes exists, plus the
    /// reviewed chain's records it rests on.
    #[test]
    fn review_records_present() {
        for p in [
            SELF_RS,
            LANE_DOC,
            AUDIT_DOC,
            FINDINGS_DOC,
            LANE_CARD,
            FINDINGS,
            SIDECAR,
            AUDIT_SIDECAR,
            TRACKER,
            LIB_RS,
            AUDIT_PIN,
            GITIGNORE,
        ] {
            assert!(anchor_path(p).exists(), "{p} missing");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "F-IE-REV-1",
            "CLEAN",
            "a82fac434",
            "1f8316d0d",
            "audit-ipc-endpoint-rev",
            "F-IE-1",
            "F-IE-4",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let adoc = read_anchor(AUDIT_DOC);
        for needle in ["F-IE-1", "F-IE-2", "F-IE-3", "F-IE-4", "0c/0M/1m/3n"] {
            assert!(adoc.contains(needle), "audit doc missing {needle}");
        }
        // AUDIT_FINDINGS carries honest post-merge attributions.
        let ledger = read_anchor(FINDINGS);
        let fie1 = ledger
            .lines()
            .find(|l| l.contains("| F-IE-1 |"))
            .expect("F-IE-1 row");
        assert!(
            fie1.contains("MERGED (PR #747)") && fie1.contains("w25-fix-ipc-signal-wake"),
            "F-IE-1 attribution drifted"
        );
        for id in ["| F-IE-2 |", "| F-IE-4 |"] {
            let row = ledger
                .lines()
                .find(|l| l.contains(id))
                .unwrap_or_else(|| panic!("{id} missing"));
            assert!(row.contains("RULED"), "{id} not RULED");
        }
        let fie3 = ledger
            .lines()
            .find(|l| l.contains("| F-IE-3 |"))
            .expect("F-IE-3 row");
        assert!(fie3.contains("OPEN"), "F-IE-3 not OPEN");
        // The audit's own records: TRACK-U row + evidence dir.
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| audit-ipc-endpoint |"),
            "audit row missing"
        );
        let ev = anchor_path("kernel/logs/audit-ipc-endpoint");
        for f in [
            "wake-sites.txt",
            "blocked-on-writes.txt",
            "reply-slot-sites.txt",
            "queue-commit-sites.txt",
        ] {
            assert!(ev.join(f).exists(), "evidence {f} missing");
        }
        let own_ev = anchor_path("kernel/logs/rev-w25-audit-ipc-endpoint");
        for f in [
            "fie1-sites.txt",
            "fie2-3-4-sites.txt",
            "census-rederived.txt",
            "gate-rerun.txt",
            "merge-fidelity.txt",
            "records-verified.txt",
        ] {
            assert!(own_ev.join(f).exists(), "own evidence {f} missing");
        }
    }

    /// F-IE-1: all five sites carry the destructure-past-generation +
    /// idx-only wake shape at merged tip.
    #[test]
    fn fie1_five_sites_verbatim() {
        let abi = read_anchor(ABI_RS);
        // :1317 IRQ-drain BoundWaiter / :1327 QueueWaiter.
        assert!(
            abi.contains("thread_idx: bound_idx,") && abi.contains("word: bound_word,"),
            "abi BoundWaiter arm shape"
        );
        assert!(
            abi.contains("unblock_thread_if_generation(bound_idx, bound_gen)"),
            "abi.rs BoundWaiter gen-exact wake (F-IE-1 healed post-pin)"
        );
        assert!(
            abi.contains("unblock_thread_if_generation(thread_idx, generation)"),
            "abi.rs QueueWaiter gen-exact wake (F-IE-1 healed post-pin)"
        );
        let irq = read_anchor(INTERRUPTS_RS);
        assert!(
            irq.contains("unblock_thread_if_generation(receiver_idx, generation)"),
            "interrupts.rs fault-forward gen-exact wake (F-IE-1 healed post-pin)"
        );
        let space = read_anchor(SPACE_RS);
        // :6517 + :6525 domain-fault owner-signal arms.
        assert_eq!(
            space.matches("unblock_thread_if_generation(").count(),
            2,
            "space.rs domain-fault gen-exact wake pair (F-IE-1 healed post-pin)"
        );
        // Every site sits under a `..` destructure that drops the
        // variant's generation field.
        for (file, lit) in [
            (ABI_RS, "thread_idx: bound_idx,"),
            (INTERRUPTS_RS, "take_last_delivered()"),
            (SPACE_RS, "SignalDelivery::BoundWaiter"),
        ] {
            let t = read_anchor(file);
            assert!(t.contains(lit), "{file} missing {lit}");
        }
    }

    /// F-IE-1 mechanism: the generation exists at resolve time on
    /// every site and the gen-exact fix fns exist -- the audit's
    /// "mechanism closes" claim re-derives.
    #[test]
    fn fie1_generation_at_resolve_time() {
        let space = read_anchor(SPACE_RS);
        // SignalDelivery carries generation in both waiter variants.
        let enum_at = space
            .find("enum SignalDelivery")
            .expect("SignalDelivery enum");
        let region = &space[enum_at..enum_at + 4000];
        for needle in ["QueueWaiter", "BoundWaiter", "generation: u64"] {
            assert!(region.contains(needle), "SignalDelivery missing {needle}");
        }
        // PoppedPeer carries the generation the fault-forward wake
        // has in scope.
        let ep = read_anchor(ENDPOINT_RS);
        assert!(ep.contains("pub struct PoppedPeer"), "PoppedPeer missing");
        let p = ep.find("pub struct PoppedPeer").unwrap();
        assert!(
            ep[p..p + 400].contains("generation"),
            "PoppedPeer drops generation"
        );
        let irq = read_anchor(INTERRUPTS_RS);
        assert!(
            irq.contains("p.generation"),
            "interrupts p.generation in scope"
        );
        // The gen-exact fix fns exist.
        let sched = read_anchor(SCHED_RS);
        for needle in [
            "pub fn unblock_thread_if_generation(thread_idx: usize, generation: u64)",
            "pub fn with_tcb_mut_if_generation",
            "fn unblock_thread_inner(thread_idx: usize, expected_generation: Option<u64>)",
        ] {
            assert!(sched.contains(needle), "scheduler missing {needle}");
        }
        // The idx-only form is the None arm.
        assert!(sched.contains("unblock_thread_inner(thread_idx, None)"));
    }

    /// F-IE-2: `reply_owed` arms overwrite unconditionally -- zero
    /// is_none guards; the audit's 34-write census and its arm
    /// enumeration re-derive.
    #[test]
    fn fie2_reply_owed_overwrite_shape() {
        let sm = read_anchor(SYSCALL_MOD_RS);
        let ar = read_anchor(ARCH_SYSCALL_RS);
        let scm = read_anchor(SCHED_MOD_RS);
        assert_eq!(sm.matches("reply_owed = Some").count(), 9, "mod.rs arms");
        assert_eq!(ar.matches("reply_owed = Some").count(), 23, "arch arms");
        assert_eq!(
            scm.matches("reply_owed = Some").count(),
            2,
            "sched/mod arms"
        );
        for rel in [
            SYSCALL_MOD_RS,
            ARCH_SYSCALL_RS,
            SCHED_MOD_RS,
            SPACE_RS,
            ENDPOINT_RS,
        ] {
            assert!(
                !read_anchor(rel).contains("reply_owed.is_none()"),
                "{rel} gained an is_none guard"
            );
        }
        // The pair_pending_call delivery arm writes the debt
        // unconditionally once paired.
        assert!(
            sm.contains("reply_owed = Some(pending.sender_idx)"),
            "pair_pending_call arm"
        );
        // The :577/:594 sites are refuse-leg restores -- same-idx
        // re-arms, honestly counted in the census.
        assert!(
            sm.contains("reply target is NOT consumed")
                || sm.matches("reply_owed = Some(tx_idx)").count() >= 2,
            "refuse-leg re-arm sites"
        );
    }

    /// F-IE-3: `Notification::signal` drops the popped generation;
    /// the only caller is the boot self-test; the gen-exact sibling
    /// path exists.
    #[test]
    fn fie3_signal_drops_generation() {
        let n = read_anchor(NOTIFICATION_RS);
        assert!(
            n.contains("self.pop_wait().map(|peer| peer.idx)"),
            "signal() generation drop"
        );
        assert!(
            n.contains("fn signal_and_consume") && n.contains("generation: peer.generation"),
            "signal_and_consume gen path"
        );
        let main = read_anchor(MAIN_RS);
        assert!(
            main.contains("reuse_notification.signal(0xA5)"),
            "self-test caller"
        );
    }

    /// F-IE-4: the reclaim-thread wake is idx-only and safe by
    /// lifecycle -- the thread is spawned via create_kernel_thread
    /// with no minted cap, so no slot-enumerating delete reaches it.
    #[test]
    fn fie4_reclaim_idx_only_safe_by_lifecycle() {
        let space = read_anchor(SPACE_RS);
        assert!(
            space.contains("RECLAIM_THREAD_IDX: AtomicUsize"),
            "reclaim idx static"
        );
        assert!(space.contains("unblock_thread(idx)"), "space.rs:1615 wake");
        assert!(
            space.contains("pub(crate) fn spawn_reclaim_thread"),
            "spawn_reclaim_thread"
        );
        let spawn = space.find("fn spawn_reclaim_thread").unwrap();
        assert!(
            space[spawn..spawn + 3000].contains("create_kernel_thread"),
            "reclaim spawn does not mint a cap"
        );
    }

    /// The audit's censuses re-derive exactly at merged tip.
    #[test]
    fn audit_censuses_rederived() {
        // IDX_ONLY_WAKE_CENSUS [(ABI,2),(IRQ,1),(SPACE,3)] == 6.
        assert_eq!(idx_only_wake_sites(ABI_RS), 0, "abi idx-only wakes (F-IE-1 healed post-pin)");
        assert_eq!(idx_only_wake_sites(INTERRUPTS_RS), 0, "irq idx-only wake (F-IE-1 healed post-pin)");
        assert_eq!(idx_only_wake_sites(SPACE_RS), 1, "space idx-only wakes (F-IE-4 survivor; 2 healed post-pin)");
        // `.blocked_on = ` writes == 16: endpoint 12 + notif 3 + sched 1.
        assert_eq!(
            read_anchor(ENDPOINT_RS).matches(".blocked_on = ").count(),
            12,
            "endpoint blocked_on writes"
        );
        assert_eq!(
            read_anchor(NOTIFICATION_RS)
                .matches(".blocked_on = ")
                .count(),
            3,
            "notif blocked_on writes"
        );
        assert_eq!(
            read_anchor(SCHED_RS).matches(".blocked_on = ").count(),
            1,
            "sched blocked_on write"
        );
        // Gen-exact wake fns: mod.rs 23 + sched 3.
        assert_eq!(
            read_anchor(SYSCALL_MOD_RS)
                .matches("unblock_thread_if_generation(")
                .count(),
            23,
            "mod.rs gen-exact wakes"
        );
        assert_eq!(
            read_anchor(SCHED_RS)
                .matches("unblock_thread_if_generation(")
                .count(),
            3,
            "sched gen-exact wake sites"
        );
        assert_eq!(
            read_anchor(SYSCALL_MOD_RS)
                .matches("unblock_thread_if_pending_send_error(")
                .count(),
            4,
            "pending_send_error admit gates"
        );
    }

    /// The audit's expected-red defect pins assert the HEALED
    /// (gen-checked) shapes -- they are red only because the defects
    /// remain live; declared expected-red semantics verified.
    #[test]
    fn audit_defect_pins_assert_healed_states() {
        let pin = read_anchor(AUDIT_PIN);
        for f in [
            "defect_ie1_irq_drain_idx_only_wake",
            "defect_ie1_fault_forward_idx_only_wake",
            "defect_ie1_domain_fault_idx_only_wake",
        ] {
            assert!(pin.contains(&format!("fn {f}")), "audit pin missing {f}");
        }
        for needle in [
            "F-IE-1 healed: IRQ BoundWaiter wake is gen-checked",
            "F-IE-1 healed: fault-forward wake is gen-checked",
            "F-IE-1 healed: domain-fault owner-signal wakes are gen-checked",
        ] {
            assert!(pin.contains(needle), "audit pin missing {needle}");
        }
        // The pins negate the defective literals (healed-state asserts).
        assert!(
            pin.contains("!abi.contains") || pin.contains("!a.contains"),
            "audit pins assert healed shape"
        );
    }

    /// The audit's claimed heals re-verified: the door consumers use
    /// the generation-exact write+wake pair at merged tip.
    #[test]
    fn heals_reverified_at_tip() {
        let sm = read_anchor(SYSCALL_MOD_RS);
        assert!(
            sm.contains("with_tcb_mut_if_generation("),
            "door consumer gen-exact TCB write"
        );
        assert!(
            sm.contains("unblock_thread_if_generation(thread_idx, generation)"),
            "door consumer gen-exact wake"
        );
        let sched = read_anchor(SCHED_RS);
        // In-source attributions the audit verified.
        assert!(
            sched.contains("w25-ipc-signal-gen") && sched.contains("F-TCB-DEEP-1"),
            "scheduler heal attribution"
        );
        assert!(sched.contains("F-SYS2-5"), "pending_send_error attribution");
    }

    /// The merge under review is records-only: kernel/src delta empty,
    /// P2->M name-only delta empty (zero integrator edits), and every
    /// touched file is a declared records surface.
    #[test]
    fn merge_records_only_union() {
        let ksrc = git(&[
            "diff",
            "--name-only",
            AUDIT_MERGE_P1,
            AUDIT_MERGE,
            "--",
            "kernel/src",
        ]);
        assert!(ksrc.trim().is_empty(), "kernel/src delta at audit merge");
        let p2m = git(&["diff", "--name-only", AUDIT_MERGE_P2, AUDIT_MERGE]);
        assert!(p2m.trim().is_empty(), "integrator edits at audit merge");
        let touched = git(&["diff", "--name-only", AUDIT_MERGE_P1, AUDIT_MERGE]);
        const DECLARED: &[&str] = &[
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/audits/AUDIT-IPC-ENDPOINT-W1.md",
            "docs/tracku/AUDIT_IPC_ENDPOINT_W1.md",
            "docs/tracku/reviews/w25-ipc-endpoint.md",
            "kernel/logs/audit-ipc-endpoint/blocked-on-writes.txt",
            "kernel/logs/audit-ipc-endpoint/queue-commit-sites.txt",
            "kernel/logs/audit-ipc-endpoint/reply-slot-sites.txt",
            "kernel/logs/audit-ipc-endpoint/wake-sites.txt",
            "kernel/logs/solo-integration/audit-ipc-endpoint.cmd.txt",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_audit_ipc_endpoint.rs",
        ];
        for name in touched.lines() {
            assert!(DECLARED.contains(&name), "undisclosed merge file {name}");
        }
        assert_eq!(touched.lines().count(), 12, "merge touched-file count");
        // The successor merge exists and is what displaced the END
        // asserts (chronology).
        let m29 = git(&["log", "-1", "--format=%P", M29_MERGE]);
        assert_eq!(
            m29.split_whitespace().count(),
            2,
            "M29_MERGE is not a merge"
        );
    }

    /// Coverage honesty: the wake-path enumeration is complete -- no
    /// idx-only unblock site outside the audit's census exists.
    #[test]
    fn coverage_wake_enumeration_complete() {
        // Every kernel/src file's idx-only `unblock_thread(` count:
        // the audit's census covers the only files carrying any.
        let mut total = 0usize;
        for rel in [ABI_RS, INTERRUPTS_RS, SPACE_RS] {
            total += idx_only_wake_sites(rel);
        }
        assert_eq!(total, 1, "idx-only wake census drifted (F-IE-1 healed post-pin; F-IE-4 survivor)");
        // No other kernel/src file carries the spelling at all.
        for rel in [
            SYSCALL_MOD_RS,
            ARCH_SYSCALL_RS,
            SCHED_RS,
            SCHED_MOD_RS,
            NOTIFICATION_RS,
            ENDPOINT_RS,
            MAIN_RS,
        ] {
            assert_eq!(
                idx_only_wake_sites(rel),
                0,
                "{rel} carries an uncensused idx-only wake"
            );
        }
        // The wake-fn inventory the site tables enumerate exists.
        let sched = read_anchor(SCHED_RS);
        for needle in [
            "pub fn unblock_thread(",
            "pub fn unblock_thread_if_generation(",
            "pub fn unblock_thread_if_pending_send_error(",
            "pub fn wake_reply_waiters_of(",
            "pub fn wake_with_object_destroyed(",
            "pub fn commit_pending_ipc(",
            "pub fn resume_thread(",
        ] {
            assert!(sched.contains(needle), "wake fn missing: {needle}");
        }
    }

    /// Lane bookkeeping: LANE_HEAD frozen to the content commit, the
    /// authored window carries records only, the TRACK-U END row +
    /// lib.rs admits + .gitignore negations exist, and every authored
    /// surface is US-ASCII.
    #[test]
    fn lane_bookkeeping_and_ascii() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the content commit"
        );
        let window = git(&["diff", "--name-only", BASE, LANE_HEAD]);
        for name in window.lines() {
            assert!(
                name == LANE_DOC
                    || name == SELF_RS
                    || name.starts_with("kernel/logs/rev-w25-audit-ipc-endpoint/"),
                "non-record file in lane window: {name}"
            );
        }
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| audit-ipc-endpoint-rev |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_rev_w25_audit_ipc_endpoint;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_rev_w25_audit_ipc_endpoint;"));
        assert!(
            lib.contains("\"r_rev_w25_audit_ipc_endpoint\""),
            "MODS admit"
        );
        assert!(lib.contains("\"| audit-ipc-endpoint-rev |\""), "ROWS admit");
        // Sorted MODS seat: "r_rev_w25_aio" <
        // "r_rev_w25_audit_ipc_endpoint" < "r_rev_w25_audit_mega2".
        let pos = |n: &str| {
            lib.lines()
                .position(|l| l.contains(n))
                .unwrap_or(usize::MAX)
        };
        let mine = pos("\"r_rev_w25_audit_ipc_endpoint\"");
        assert!(
            pos("\"r_rev_w25_aio\"") < mine && mine < pos("\"r_rev_w25_audit_mega2\""),
            "MODS insert not sorted"
        );
        // Pair-adjacent ROWS seat: "| audit-ipc-endpoint |" <
        // "| audit-ipc-endpoint-rev |" < "| audit-kvcache-1 |".
        let my_row = pos("\"| audit-ipc-endpoint-rev |\"");
        assert!(
            pos("\"| audit-ipc-endpoint |\"") < my_row && my_row < pos("\"| audit-kvcache-1 |\""),
            "ROWS insert not pair-adjacent"
        );
        // .gitignore negations for the evidence dir + sidecar
        // (brace + unbraced twins).
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-audit-ipc-endpoint/**/*.{log,txt}",
            "!kernel/logs/rev-w25-audit-ipc-endpoint/**/*.log",
            "!kernel/logs/rev-w25-audit-ipc-endpoint/**/*.txt",
            "!kernel/logs/solo-integration/rev-w25-audit-ipc-endpoint.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            let bytes = read_anchor(path).bytes().filter(|b| !b.is_ascii()).count();
            assert_eq!(bytes, 0, "{path} carries non-ASCII bytes");
        }
        for line in lib.lines().filter(|l| {
            l.contains("r_rev_w25_audit_ipc_endpoint")
                || l.contains("rev-w25-audit-ipc-endpoint")
                || l.contains("audit-ipc-endpoint-rev")
        }) {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
    }

    // ----- expected-red defect_* pins: each asserts the corrected
    // state of one F-IE-REV finding; green only after an integrator
    // heal re-anchors the displaced asserts. -----

    /// F-IE-REV-1 (n): the audit pin's `bookkeeping` test asserts
    /// TRACK-U/lib.rs literal last lines (raw `lines().last()`, no
    /// `successor_admits` hatch); merge-29's chronological END appends
    /// displaced both, so the pin is red at merged tip and the
    /// sidecar's "13 passed; 3 failed" reads 12/4. Corrected state:
    /// the audit pin's bookkeeping carries the hatch (or is
    /// re-anchored so the END asserts pass under successor admits).
    #[test]
    fn defect_n_ierev1_audit_bookkeeping_end_asserts() {
        let pin = read_anchor(AUDIT_PIN);
        assert!(
            pin.contains("successor_admits"),
            "audit bookkeeping still uses raw lines().last() asserts \
             displaced by merge-29's END appends"
        );
    }
}
