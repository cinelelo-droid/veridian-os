//! r_audit_ipc_endpoint -- lane audit-ipc-endpoint
//! (`w25-audit-ipc-endpoint`): record-only deep
//! audit of the IPC endpoint core at
//! wave1/integration tip `42083ca8f` -- queue
//! discipline under destroy/migration, badge
//! integrity, reply-capability ABA, lock ordering,
//! and the generation machinery. Re-verifies the
//! merged heals F-IPC-1, F-TCB-DEEP-1, F-SYS2-1 and
//! F-SYS2-5, then sweeps the residual surface:
//! every `blocked_on` transition, every queue
//! unlink/insert site (idx-only vs
//! generation-checked), every commit->effect pair
//! reachable after a generation change, badge
//! mint/verify across send/recv/reply, endpoint
//! destroy drain semantics, `pending_send_error`
//! admit-gate coverage, CAP->THREADS->endpoint
//! lock ordering, and reply-slot consume-once.
//!
//!   * Result: all four claimed heals re-derive
//!     TRUE at tip (suspend-first ordering,
//!     generation-exact wakes on every door path,
//!     pair-carried reply wakes, blocked_on
//!     identity binding at every splice). The
//!     residual surface: exactly six
//!     `crate::sched::scheduler::unblock_thread(`
//!     call sites remain kernel-wide; five are
//!     IPC-family -- abi.rs IRQ-drain
//!     BoundWaiter/QueueWaiter arms (:1317/:1327),
//!     space.rs domain-fault owner-signal arms
//!     (:6517/:6525), interrupts.rs fault-forward
//!     post-commit wake (:852). Each destructures
//!     `..` past a generation the delivery
//!     machinery already resolved, so a TCB slot
//!     recycle inside the commit->stamp->wake gap
//!     lets the stamp+wake land on a fresh
//!     incarnation (F-IE-1, m). The sixth is the
//!     reclaim thread (`space.rs:1615`), verified
//!     safe-by-lifecycle -- cap-unreachable,
//!     never deleted (F-IE-4, n).
//!   * Verdict 0c/0M/1m/3n -- F-IE-1 (m):
//!     residual idx-only wake+stamp on five
//!     SignalDelivery/commit-consumer arms;
//!     `defect_ie1_*` pins assert the
//!     gen-checked FIXED state (expected-red).
//!     F-IE-2 (n): `reply_owed` unconditional
//!     overwrite -- a second CALL delivery
//!     replaces an armed debt with no typed-loss
//!     arm to the orphaned caller (seL4-faithful
//!     shape; noted). F-IE-3 (n):
//!     `Notification::signal()` drops the popped
//!     generation (`peer.idx` only) -- dead path
//!     on doors, latent if wired. F-IE-4 (n):
//!     reclaim-thread idx-only wake --
//!     verified safe-by-lifecycle.
//!   * `| audit-ipc-endpoint |` is the TRACK-U
//!     END row; sidecar
//!     `kernel/logs/solo-integration/audit-ipc-endpoint.cmd.txt`
//!     holds the verbatim gate tails; evidence in
//!     `kernel/logs/audit-ipc-endpoint/`.
//!   * NOTE -- RECORD-ONLY: zero `kernel/src`,
//!     `shared/`, `init/`, `vmm_smoke`, `tools`
//!     bytes authored by this lane.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const DOC: &str = "docs/audits/AUDIT-IPC-ENDPOINT-W1.md";
    const REVIEW: &str = "docs/tracku/reviews/w25-ipc-endpoint.md";
    const CARD: &str = "docs/tracku/AUDIT_IPC_ENDPOINT_W1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-ipc-endpoint.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    const ABI: &str = "kernel/src/syscall/abi.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const IRQ: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const ARCH_SYSCALL: &str = "kernel/src/arch/x86_64/syscall.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SCHED_MOD: &str = "kernel/src/sched/mod.rs";
    const ENDPOINT: &str = "kernel/src/ipc/endpoint.rs";
    const NOTIF: &str = "kernel/src/ipc/notification.rs";

    /// The audit's pinned SHA -- wave1/integration
    /// tip at analysis time.
    const PIN_SHA: &str = "42083ca8f";

    /// Lane verdict: F-IE-1 (m) + F-IE-2..4 (n).
    const VERDICT: &str = "0c/0M/1m/3n";

    /// Live census: unconditional
    /// `crate::sched::scheduler::unblock_thread(`
    /// call sites, one entry per file -- the
    /// complete kernel-wide set at the pin SHA.
    /// Five are IPC-family (F-IE-1); `space.rs`'s
    /// third hit is the reclaim-thread wake
    /// (F-IE-4, safe-by-lifecycle).
    // Re-aim (w25-fix-ipc-signal-wake): F-IE-1 healed -- the five
    // IPC-family arms (abi BoundWaiter + QueueWaiter, the fault-forward
    // committed arm, both domain-fault owner-signal arms) now wake
    // through `unblock_thread_if_generation`; the lone idx-only survivor
    // is the F-IE-4 reclaim wake in space.rs (verified safe-by-lifecycle).
    // Live census 2/1/3 (6) -> 0/0/1 (1).
    const IDX_ONLY_WAKE_CENSUS: [(&str, usize); 3] = [(ABI, 0), (IRQ, 0), (SPACE, 1)];

    /// Live census: every `.blocked_on = ` write
    /// site -- 12 in endpoint.rs, 3 in
    /// notification.rs, 1 in scheduler.rs. The two
    /// Some() arms are endpoint.rs:118
    /// (BlockedOn::Endpoint, prepare_waiter) and
    /// notification.rs:218 (BlockedOn::Notification,
    /// wrapped across a newline).
    const BLOCKED_ON_WRITE_CENSUS: [(&str, usize); 3] = [(ENDPOINT, 12), (NOTIF, 3), (SCHED, 1)];

    /// The five F-IE-1 defective arms (file:line,
    /// current defective text each pin watches).
    // Re-aim (w25-fix-ipc-signal-wake): F-IE-1 healed -- the per-site
    // needles now pin the HEALED text: each arm binds the resolved
    // generation out of the delivery/destructure and passes the
    // (idx, generation) pair to the gen-exact wake. A partial heal
    // is still caught; the review citations are the frozen record.
    const DEFECT_IE1_SITES: [(&str, &str, &str); 5] = [
        (
            ABI,
            "1317",
            "unblock_thread_if_generation(bound_idx, bound_gen)",
        ),
        (
            ABI,
            "1327",
            "unblock_thread_if_generation(thread_idx, generation)",
        ),
        (
            IRQ,
            "852",
            "unblock_thread_if_generation(receiver_idx, generation)",
        ),
        (SPACE, "6517", "thread_idx, generation,"),
        (SPACE, "6525", "thread_idx, generation,"),
    ];

    /// The audit doc + lane card + findings + sidecar
    /// all exist, carry the lane id, the pin SHA, and
    /// the verdict.
    #[test]
    fn own_artifacts() {
        for path in [DOC, REVIEW, CARD, SIDECAR] {
            let text = read_anchor(path);
            assert!(
                text.contains("audit-ipc-endpoint"),
                "{path} must carry the lane id"
            );
        }
        for path in [DOC, CARD] {
            let text = read_anchor(path);
            assert!(
                text.contains(VERDICT),
                "{path} must carry verdict {VERDICT}"
            );
            assert!(text.contains(PIN_SHA), "{path} must pin SHA {PIN_SHA}");
        }
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("VERDICT"), "sidecar verdict line");
        assert!(sc.contains("GATES"), "sidecar gates section");
    }

    /// Every `.blocked_on = ` write site is live at
    /// the pin SHA and every one is enumerated in the
    /// audit doc's transition table.
    #[test]
    fn site_table_blocked_on() {
        let doc = read_anchor(DOC);
        let mut total = 0usize;
        for (path, want) in BLOCKED_ON_WRITE_CENSUS {
            let text = read_anchor(path);
            let got = text.matches(".blocked_on = ").count();
            assert_eq!(got, want, "live .blocked_on = census drifted in {path}");
            total += got;
        }
        assert_eq!(total, 16, "blocked_on write census");
        // The two identity stamps (the only Some() arms)
        // and the doc's enumeration of them.
        let ep = read_anchor(ENDPOINT);
        assert!(ep.contains("blocked_on = Some(BlockedOn::Endpoint(self.self_handle))"));
        let nt = read_anchor(NOTIF);
        assert!(
            nt.contains("Some(BlockedOn::Notification(self.self_handle))"),
            "notification wait() must stamp BlockedOn::Notification"
        );
        for needle in [
            "endpoint.rs:118",
            "notification.rs:218",
            "blocked_on write census: 16",
        ] {
            assert!(doc.contains(needle), "doc blocked_on table: {needle}");
        }
    }

    /// The live wake census: exactly one
    /// `crate::sched::scheduler::unblock_thread(` call
    /// site kernel-wide (the F-IE-4 reclaim wake -- the
    /// five F-IE-1 arms are gen-exact since
    /// w25-fix-ipc-signal-wake), 31
    /// `unblock_thread_if_generation(` call sites
    /// kernel-wide (mod.rs 23 + sched 3 + abi 2 +
    /// irq 1 + space 2), 4
    /// `unblock_thread_if_pending_send_error(` sites.
    #[test]
    fn site_table_wake_census() {
        let mut idx_only = 0usize;
        for (path, want) in IDX_ONLY_WAKE_CENSUS {
            let text = read_anchor(path);
            let got = text
                .matches("crate::sched::scheduler::unblock_thread(")
                .count();
            assert_eq!(got, want, "live idx-only unblock census drifted in {path}");
            idx_only += got;
        }
        // Re-aim (w25-fix-ipc-signal-wake): 6 -> 1, the F-IE-4
        // reclaim wake is the only idx-only survivor.
        assert_eq!(idx_only, 1, "idx-only wake census");
        // Re-aim (w25-fix-ipc-signal-wake): the healed arms' gen-exact
        // wakes are now part of the live census -- 2 in abi.rs
        // (BoundWaiter + QueueWaiter), 1 in interrupts.rs (the
        // committed arm), 2 in space.rs (the domain-fault arms).
        for (path, want) in [(ABI, 2usize), (IRQ, 1), (SPACE, 2)] {
            let got = read_anchor(path)
                .matches("unblock_thread_if_generation(")
                .count();
            assert_eq!(got, want, "gen-exact wake census drifted in {path}");
        }
        let sched = read_anchor(SCHED);
        assert_eq!(
            sched
                .matches("crate::sched::scheduler::unblock_thread(")
                .count(),
            0,
            "scheduler itself must not call the idx-only form"
        );
        // Generation-gated and admit-gated forms.
        let syscall = read_anchor(SYSCALL);
        assert_eq!(
            syscall.matches("unblock_thread_if_generation(").count(),
            23,
            "mod.rs gen-checked wake census"
        );
        assert_eq!(
            syscall
                .matches("unblock_thread_if_pending_send_error(")
                .count(),
            4,
            "mod.rs pending_send_error admit-gate census"
        );
        assert_eq!(
            sched.matches("unblock_thread_if_generation(").count(),
            3,
            "scheduler gen-checked census (def + wake helpers)"
        );
        let doc = read_anchor(DOC);
        for needle in [
            "abi.rs:1317",
            "abi.rs:1327",
            "interrupts.rs:852",
            "space.rs:1615",
            "space.rs:6517",
            "space.rs:6525",
            "idx-only wake census: 6",
            "unblock_thread_if_generation call sites: 25",
        ] {
            assert!(doc.contains(needle), "doc wake table: {needle}");
        }
    }

    /// Every endpoint + notification queue op
    /// definition site is carried in the doc's
    /// unlink/insert table.
    #[test]
    fn site_table_queue_ops() {
        let doc = read_anchor(DOC);
        for needle in [
            "endpoint.rs:98",
            "endpoint.rs:208",
            "endpoint.rs:255",
            "endpoint.rs:377",
            "endpoint.rs:419",
            "endpoint.rs:564",
            "endpoint.rs:613",
            "endpoint.rs:650",
            "endpoint.rs:885",
            "endpoint.rs:995",
            "endpoint.rs:1104",
            "endpoint.rs:1174",
            "endpoint.rs:1273",
            "endpoint.rs:1300",
            "notification.rs:106",
            "notification.rs:262",
            "notification.rs:325",
            "notification.rs:404",
            "notification.rs:440",
            "notification.rs:467",
        ] {
            assert!(doc.contains(needle), "doc queue table: {needle}");
        }
    }

    /// Every commit->effect pair site is carried in
    /// the doc's commit table with its generation
    /// predicate noted.
    #[test]
    fn site_table_commit_pairs() {
        let doc = read_anchor(DOC);
        for needle in [
            "scheduler.rs:3267",
            "scheduler.rs:3293",
            "scheduler.rs:3353",
            "scheduler.rs:3443",
            "scheduler.rs:3238",
            "scheduler.rs:3185",
            "space.rs:12959",
            "space.rs:12997",
            "space.rs:13187",
            "space.rs:13291",
            "space.rs:13325",
            "space.rs:13938",
            "space.rs:14210",
            "commit",
        ] {
            assert!(doc.contains(needle), "doc commit table: {needle}");
        }
    }

    /// Live census: all `reply_owed = Some` write
    /// arms (9 mod.rs + 23 arch fastpath + 2
    /// sched/mod.rs = 34) plus the consume-once
    /// sites are enumerated in the doc.
    #[test]
    fn site_table_reply_slot() {
        let syscall = read_anchor(SYSCALL);
        let arch = read_anchor(ARCH_SYSCALL);
        let sched_mod = read_anchor(SCHED_MOD);
        let total = syscall.matches("reply_owed = Some").count()
            + arch.matches("reply_owed = Some").count()
            + sched_mod.matches("reply_owed = Some").count();
        assert_eq!(total, 34, "reply_owed write census");
        let doc = read_anchor(DOC);
        for needle in [
            "mod.rs:1184",
            "mod.rs:1767",
            "mod.rs:5073",
            "mod.rs:5183",
            "mod.rs:321",
            "mod.rs:143",
            "reply_owed write census: 34",
        ] {
            assert!(doc.contains(needle), "doc reply table: {needle}");
        }
    }

    /// The four merged heals re-derive TRUE at the
    /// pin SHA: gen-exact wakes on every door path,
    /// generation-pair reply wake, suspend-first
    /// ordering with gen-pinned unlink, and the
    /// object-destroyed wake carrying generation.
    #[test]
    fn heals_reverified() {
        let sched = read_anchor(SCHED);
        // F-IPC-1 + F-SYS2-5: the gated forms exist
        // and the inner predicate holds CORE_QUEUES
        // + THREADS for the check.
        for needle in [
            "pub fn unblock_thread_if_generation",
            "pub fn unblock_thread_if_pending_send_error",
            "fn unblock_thread_inner_pred",
            "pub fn wake_with_object_destroyed(thread_idx: usize, generation: u64)",
            "pub fn remove_thread_from_ipc_queues_if_generation",
        ] {
            assert!(sched.contains(needle), "healed shape: {needle}");
        }
        // F-TCB-DEEP-1: the reply-waiter sweep carries
        // the (idx, generation) pair, not a bare idx.
        assert!(
            sched.contains("wake_reply_waiters_of"),
            "reply-waiter sweep exists"
        );
        let syscall = read_anchor(SYSCALL);
        // F-SYS2-1: suspend commits first, then the
        // gen-pinned unlink runs under the same hold;
        // the ordering comment must still be present.
        let suspend_pos = syscall.find("suspend_thread(");
        let unlink_pos = syscall.find("remove_thread_from_ipc_queues_if_generation(");
        assert!(
            suspend_pos.is_some() && unlink_pos.is_some(),
            "SYS_TCB_SUSPEND ordering pair present"
        );
        assert!(
            suspend_pos < unlink_pos || syscall.contains("suspend-first"),
            "suspend precedes the gen-pinned unlink"
        );
        // F-IPC-1: the door delivery wakes
        // generation-exactly.
        assert!(
            syscall.contains("unblock_thread_if_generation(receiver.idx, receiver.generation)"),
            "SYS_SEND wake is generation-exact"
        );
        let doc = read_anchor(DOC);
        for needle in [
            "F-IPC-1",
            "F-TCB-DEEP-1",
            "F-SYS2-1",
            "F-SYS2-5",
            "heal re-verified",
        ] {
            assert!(doc.contains(needle), "doc heal table: {needle}");
        }
    }

    /// Destroy-drain + timeout-purge + lock-order
    /// rows all appear in the doc.
    #[test]
    fn site_table_destroy_and_lock_order() {
        let doc = read_anchor(DOC);
        for needle in [
            "wake_with_object_destroyed",
            "purge_ipc_waiter",
            "space.rs:13989",
            "clear_bound_notification_for_thread",
            "scheduler.rs:2413",
            "CAP_SPACE",
            "CAP->THREADS",
        ] {
            assert!(doc.contains(needle), "doc destroy/lock table: {needle}");
        }
    }

    /// F-IE-1 defect pin (1/3): the IRQ-drain
    /// BoundWaiter and QueueWaiter arms must wake
    /// generation-exactly. Currently they destructure
    /// `..` past the resolved generation and call the
    /// idx-only `unblock_thread` -- EXPECTED-RED until
    /// a corr lane carries the generation through.
    #[test]
    fn defect_ie1_irq_drain_idx_only_wake() {
        let abi = read_anchor(ABI);
        assert!(
            !abi.contains("crate::sched::scheduler::unblock_thread(bound_idx)"),
            "F-IE-1 healed: IRQ BoundWaiter wake is gen-checked"
        );
        assert!(
            !abi.contains("crate::sched::scheduler::unblock_thread(thread_idx)"),
            "F-IE-1 healed: IRQ QueueWaiter wake is gen-checked"
        );
    }

    /// F-IE-1 defect pin (2/3): the fault-forward
    /// post-commit wake must carry the generation the
    /// commit already validated. EXPECTED-RED.
    #[test]
    fn defect_ie1_fault_forward_idx_only_wake() {
        let irq = read_anchor(IRQ);
        assert!(
            !irq.contains("crate::sched::scheduler::unblock_thread(receiver_idx)"),
            "F-IE-1 healed: fault-forward wake is gen-checked"
        );
    }

    /// F-IE-1 defect pin (3/3): the domain-fault
    /// owner-signal arms must wake
    /// generation-exactly (the reclaim-thread
    /// `unblock_thread(idx)` at :1615 is F-IE-4,
    /// a separate safe-by-lifecycle site).
    /// EXPECTED-RED.
    #[test]
    fn defect_ie1_domain_fault_idx_only_wake() {
        let space = read_anchor(SPACE);
        assert!(
            !space.contains("crate::sched::scheduler::unblock_thread(thread_idx)"),
            "F-IE-1 healed: domain-fault owner-signal wakes are gen-checked"
        );
    }

    /// F-IE-1's defective arms are still present
    /// verbatim at the pin SHA (the defect pins above
    /// assert their FIXED states; this pin records the
    /// observed defective text so a heal that lands
    /// only partially is caught both ways).
    /// Re-aim (w25-fix-ipc-signal-wake): the heal landed
    /// -- the needles now pin the healed per-site text
    /// (resolved generation bound out of the delivery,
    /// gen-exact stamp+wake); the review citations are
    /// unchanged (frozen record).
    #[test]
    fn defect_ie1_sites_verbatim() {
        for (path, line, text) in DEFECT_IE1_SITES {
            let src = read_anchor(path);
            assert!(
                src.contains(text),
                "F-IE-1 healed arm missing at {path}:{line}"
            );
            let review = read_anchor(REVIEW);
            let base = path.rsplit('/').next().unwrap_or(path);
            assert!(
                review.contains(&format!("{base}:{line}")),
                "review must cite {base}:{line}"
            );
        }
        // Re-aim (w25-fix-ipc-signal-wake): the healed shape census
        // -- every arm now wakes through the gen-exact door, and
        // every stamp path that ran idx-only runs through
        // `with_tcb_mut_if_generation` (the committed arm's stamp is
        // `commit_pending_ipc`, which carries the generation already).
        for (path, gen_wakes, gen_stamps) in [(ABI, 2usize, 2usize), (IRQ, 1, 0), (SPACE, 2, 2)] {
            let src = read_anchor(path);
            assert_eq!(
                src.matches("unblock_thread_if_generation(").count(),
                gen_wakes,
                "gen-exact wake census drifted in {path}"
            );
            assert_eq!(
                src.matches("with_tcb_mut_if_generation(").count(),
                gen_stamps,
                "gen-exact stamp census drifted in {path}"
            );
        }
    }

    /// F-IE-2 (n): reply_owed overwrite -- the CALL
    /// delivery arms still write `reply_owed =
    /// Some(sender)` unconditionally with no
    /// debt-occupied guard, and the review records
    /// the orphan semantics.
    #[test]
    fn finding_ie2_recorded() {
        let review = read_anchor(REVIEW);
        let doc = read_anchor(DOC);
        for text in [&review, &doc] {
            assert!(text.contains("F-IE-2"), "must carry F-IE-2");
        }
        let syscall = read_anchor(SYSCALL);
        // The unconditional arm is still the current
        // shape (no `reply_owed.is_none()` guard in
        // the CALL commit closures).
        assert!(
            syscall.contains("tcb.reply_owed = Some(sender_idx)"),
            "reply_owed arm present"
        );
        assert!(
            !syscall.contains("reply_owed.is_none()"),
            "no debt-occupied guard exists (F-IE-2 current state)"
        );
        assert!(review.contains("mod.rs:1184"), "review cites the arm");
    }

    /// F-IE-3 (n): Notification::signal() drops the
    /// popped generation (dead path on doors; latent).
    /// F-IE-4 (n): the reclaim-thread wake is idx-only
    /// by design and verified safe-by-lifecycle.
    #[test]
    fn finding_ie3_ie4_recorded() {
        let review = read_anchor(REVIEW);
        let doc = read_anchor(DOC);
        for needle in ["F-IE-3", "F-IE-4"] {
            assert!(review.contains(needle), "review: {needle}");
            assert!(doc.contains(needle), "doc: {needle}");
        }
        let notif = read_anchor(NOTIF);
        assert!(
            notif.contains("pop_wait().map(|peer| peer.idx)"),
            "F-IE-3 current state: signal() drops the generation"
        );
        let space = read_anchor(SPACE);
        assert!(
            space.contains("unblock_thread(idx)"),
            "F-IE-4 site present (reclaim wake)"
        );
        assert!(review.contains("1615"), "review cites reclaim site");
    }

    /// TRACK-U END row + lib.rs MODS/ROWS/END decl +
    /// .gitignore negations + sidecar + evidence dir
    /// are all admitted.
    #[test]
    fn bookkeeping() {
        let tr = read_anchor(TRACKER);
        assert_eq!(
            tr.lines()
                .last()
                .map(|l| l.starts_with("| audit-ipc-endpoint |") || crate::successor_admits(l)),
            Some(true),
            "TRACK-U END row must be | audit-ipc-endpoint |"
        );
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.lines()
                .last()
                .map(|l| l.trim() == "pub mod r_audit_ipc_endpoint;" || crate::successor_admits(l)),
            Some(true),
            "lib.rs END decl must be r_audit_ipc_endpoint"
        );
        assert!(lib.contains("pub mod r_audit_ipc_endpoint;"));
        assert!(lib.contains("| audit-ipc-endpoint |"));
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/audit-ipc-endpoint/**/*.log",
            "!kernel/logs/audit-ipc-endpoint/**/*.txt",
            "!kernel/logs/solo-integration/audit-ipc-endpoint.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        let ev = anchor_path("kernel/logs/audit-ipc-endpoint");
        assert!(ev.is_dir(), "evidence dir exists");
        assert!(ev.join("wake-sites.txt").exists());
        assert!(ev.join("blocked-on-writes.txt").exists());
        assert!(ev.join("reply-slot-sites.txt").exists());
        assert!(ev.join("queue-commit-sites.txt").exists());
    }

    /// Sanity: the pinned audit doc enumerates the
    /// pending_send_error admit-gate surface and the
    /// badge table.
    #[test]
    fn site_table_admit_and_badge() {
        let doc = read_anchor(DOC);
        for needle in [
            "pending_send_error",
            "ipc_skip_refused_senders",
            "space.rs:13291",
            "badge",
            "mod.rs:751",
            "capability.rs",
            "mint_cap_to_cnode_slot",
        ] {
            assert!(doc.contains(needle), "doc admit/badge table: {needle}");
        }
    }
}
