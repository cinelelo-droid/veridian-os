//! FIX leg -- lane `w25-fix-ipc-signal-wake` (branched off
//! `origin/wave1-integration` tip `1f8316d0dee`): the
//! `w25-audit-ipc-endpoint` review
//! (docs/tracku/reviews/w25-ipc-endpoint.md) recorded
//! F-IE-1 (m): FIVE residual idx-only
//! `crate::sched::scheduler::unblock_thread(` arms on
//! SignalDelivery / commit-consumer paths -- each destructured
//! `..` past a generation the machinery had already resolved
//! under the hold, so a remote delete+spawn inside the gap
//! (`alloc_slot` is not CAP-serialized) lands the stamp and the
//! wake on a fresh incarnation. FIX, following the merged
//! F-IPC-1 / F-SYS2-5 discipline: every arm carries the resolved
//! generation out of the delivery/destructure, the post-hold
//! stamps run `with_tcb_mut_if_generation`, and every wake runs
//! `unblock_thread_if_generation` -- a slot recycled in the gap
//! drops the stamp and the wake instead of poisoning the new
//! incarnation.
//!
//!  Sites (audit citations are pin-SHA line numbers):
//!   * syscall/abi.rs:1317 -- IRQ-drain BoundWaiter arm: the
//!     destructure now binds `generation: bound_gen`; the
//!     4-field stamp (notification_bits + ipc_notified +
//!     ipc_deadline + ipc_timed_out) runs
//!     `with_tcb_mut_if_generation(bound_idx, bound_gen, ..)`
//!     and the wake `unblock_thread_if_generation(bound_idx,
//!     bound_gen)` is gated on `armed.is_some()`.
//!   * syscall/abi.rs:1327 -- IRQ-drain QueueWaiter arm: same
//!     shape -- `generation` bound, bits-only gen-exact stamp,
//!     gen-exact wake on the same gate.
//!   * arch/x86_64/interrupts.rs:852 -- fault-forward committed
//!     arm: `commit_pending_ipc` already validated the popped
//!     peer's generation in-hold; the heal carries it out via
//!     `.then_some(p.generation)` and the wake
//!     `unblock_thread_if_generation(receiver_idx, generation)`
//!     revalidates the incarnation the commit just proved.
//!   * cap/space.rs:6517 + :6525 -- domain-fault owner-signal
//!     BoundWaiter + QueueWaiter arms: the same `..` + idx-only
//!     shape healed to bound `generation` + gen-exact stamp +
//!     gen-exact wake.
//!
//!  F-IE-4 honest-check (cap/space.rs `signal_reclaim_thread`
//!  -> `unblock_thread(idx)`): the audit ruled it
//!  safe-by-lifecycle and the read confirms it -- the reclaim
//!  thread is spawned once via `create_kernel_thread` (the
//!  internal path; `RECLAIM_THREAD_IDX.store` is Release-once
//!  and never cleared outside `cfg(test)` seams), and no
//!  delete path can name the slot: SYS_TCB_DELETE's door
//!  requires a bound TCB object (none is ever minted for a
//!  kernel thread), the SYS_TCB_CREATE rollback deletes only
//!  the slot it just created, and the remaining `delete_thread`
//!  callsite is a host-test teardown. The generation cannot
//!  cycle, so the idx-only kick cannot land on a recycled
//!  incarnation; the flag-first ordering (`RECLAIM_WAKEUP`
//!  before the kick) closes the check->park race and the flag
//!  itself is sticky. Ruled (n): no heal.
//!
//! Evidence: textual pins on the three production files plus
//! defect-premise pins re-asserting the audit's `defect_ie1_*`
//! healed states. kernel/src grant: syscall/abi.rs,
//! arch/x86_64/interrupts.rs, cap/space.rs (the five arms
//! only). Lane doc `docs/tracku/FIX_W25_IPC_SIGNAL_WAKE.md`;
//! sidecar
//! `kernel/logs/solo-integration/fix-w25-ipc-signal-wake.cmd.txt`;
//! evidence `kernel/logs/fix-w25-ipc-signal-wake/`.
//! Sibling-pin re-aims (all tagged `Re-aim
//! (w25-fix-ipc-signal-wake)`): r_audit_ipc_endpoint (wake
//! census + verbatim-site pin to healed text), r_sch_rev1 +
//! r_sch_r1_corr (the fault-forward commit-gate needle),
//! r_audit_capspace (scope recount 19_181 -> 19_210,
//! `generation` 393 -> 405).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_ipc_signal_wake.rs";
    /// The lane's own content head -- pins diff the literal lane
    /// window `BASE..LANE_HEAD`, never a moving HEAD.
    const LANE_HEAD: &str = "8fea77afb46cb4b070c088d0fa60101b9ca66d8c";
    const BASE: &str = "1f8316d0dee09829ee904d7822255e45bb6b0308";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const IRQ_RS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const SYSCALL_MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const REVIEW: &str = "docs/tracku/reviews/w25-ipc-endpoint.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/FIX_W25_IPC_SIGNAL_WAKE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/fix-w25-ipc-signal-wake.cmd.txt";
    const MARK: &str = "w25-fix-ipc-signal-wake";

    /// Whitespace-collapsed text -- the flat-needle idiom the
    /// sibling pins use on kernel/src.
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// Byte offset of `needle` inside `text`.
    fn pos(text: &str, needle: &str) -> usize {
        text.find(needle).expect("needle missing")
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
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

    /// `git diff --name-only BASE..LANE_HEAD -- <paths...>` --
    /// the lane window is literal, per contract.
    fn diff_names(paths: &[&str]) -> Vec<String> {
        let range = format!("{BASE}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    // === F-IE-1: the five residual arms now carry the resolved
    //        generation out of the delivery arm; stamp and wake
    //        both revalidate (idx, generation).

    /// abi.rs IRQ-drain BoundWaiter arm (was :1317): the
    /// destructure binds `generation: bound_gen` (no `..`), the
    /// 4-field stamp runs gen-exact, and the wake is gated on
    /// `armed.is_some()` and revalidates the same pair.
    #[test]
    fn f_ie_1_irq_drain_bound_waiter_gen_exact() {
        let abi = flat(&read_anchor(ABI_RS));
        assert!(
            abi.contains(
                "Some(crate::cap::space::SignalDelivery::BoundWaiter{thread_idx:bound_idx,generation:bound_gen,word:bound_word,})=>{"
            ),
            "the BoundWaiter arm dropped its generation binding"
        );
        assert!(
            abi.contains("with_tcb_mut_if_generation(bound_idx,bound_gen,|tcb|{"),
            "the BoundWaiter stamp is not generation-gated"
        );
        assert!(
            abi.contains(
                "tcb.notification_bits=bound_word;tcb.ipc_notified=true;tcb.ipc_deadline=0;tcb.ipc_timed_out=false;"
            ),
            "the BoundWaiter 4-field stamp moved"
        );
        assert!(
            abi.contains(
                "ifarmed.is_some(){crate::sched::scheduler::unblock_thread_if_generation(bound_idx,bound_gen,);}"
            ),
            "the BoundWaiter wake is not generation-gated on the stamp"
        );
        assert!(
            !abi.contains("unblock_thread(bound_idx)"),
            "the idx-only BoundWaiter wake survived"
        );
    }

    /// abi.rs IRQ-drain QueueWaiter arm (was :1327): `generation`
    /// bound in the destructure, bits-only stamp gen-exact, wake
    /// gen-exact on `armed.is_some()`.
    #[test]
    fn f_ie_1_irq_drain_queue_waiter_gen_exact() {
        let abi = flat(&read_anchor(ABI_RS));
        assert!(
            abi.contains(
                "Some(crate::cap::space::SignalDelivery::QueueWaiter{thread_idx,generation,word,})=>{"
            ),
            "the abi QueueWaiter arm dropped its generation binding"
        );
        assert!(
            abi.contains(
                "with_tcb_mut_if_generation(thread_idx,generation,|tcb|{tcb.notification_bits=word},);"
            ),
            "the abi QueueWaiter stamp is not generation-gated"
        );
        assert!(
            abi.contains(
                "ifarmed.is_some(){crate::sched::scheduler::unblock_thread_if_generation(thread_idx,generation,);}"
            ),
            "the abi QueueWaiter wake is not generation-gated"
        );
        assert!(
            !abi.contains("unblock_thread(thread_idx)"),
            "the idx-only QueueWaiter wake survived"
        );
    }

    /// interrupts.rs fault-forward committed arm (was :852): the
    /// commit proves `p.generation` in-hold, `.then_some` carries
    /// it out, and the wake revalidates it.
    #[test]
    fn f_ie_1_fault_forward_commit_carries_gen() {
        let intr = flat(&read_anchor(IRQ_RS));
        assert!(
            intr.contains("crate::sched::scheduler::commit_pending_ipc(receiver_idx,p.generation,"),
            "the fault-forward commit lost its generation witness"
        );
        assert!(
            intr.contains(".then_some(p.generation)"),
            "the committed arm does not carry the generation out"
        );
        assert!(
            intr.contains("ifletSome(generation)=committed{"),
            "the wake is not gated on the committed generation"
        );
        assert!(
            intr.contains("unblock_thread_if_generation(receiver_idx,generation,"),
            "the fault-forward wake is not generation-exact"
        );
        assert!(
            !intr.contains("unblock_thread(receiver_idx)"),
            "the idx-only fault-forward wake survived"
        );
    }

    /// space.rs domain-fault owner-signal arms (were :6517 +
    /// :6525): both destructure `generation`, stamp via
    /// `with_tcb_mut_if_generation`, and wake via
    /// `unblock_thread_if_generation` -- twice each (BoundWaiter
    /// 4-field arm + QueueWaiter bits-only arm).
    #[test]
    fn f_ie_1_domain_fault_arms_gen_exact() {
        let space = flat(&read_anchor(SPACE_RS));
        assert!(
            space.contains("Some(SignalDelivery::BoundWaiter{thread_idx,generation,word,})=>{"),
            "the domain-fault BoundWaiter arm dropped its generation binding"
        );
        assert!(
            space.contains("Some(SignalDelivery::QueueWaiter{thread_idx,generation,word,})=>{"),
            "the domain-fault QueueWaiter arm dropped its generation binding"
        );
        assert_eq!(
            space
                .matches("with_tcb_mut_if_generation(thread_idx,generation,")
                .count(),
            2,
            "a domain-fault arm's stamp is not generation-gated"
        );
        assert!(
            space.contains(
                "with_tcb_mut_if_generation(thread_idx,generation,|tcb|{tcb.notification_bits=word;tcb.ipc_notified=true;tcb.ipc_deadline=0;tcb.ipc_timed_out=false;},);"
            ),
            "the domain-fault BoundWaiter 4-field stamp moved"
        );
        assert!(
            space.contains(
                "with_tcb_mut_if_generation(thread_idx,generation,|tcb|{tcb.notification_bits=word;},);"
            ),
            "the domain-fault QueueWaiter bits-only stamp moved"
        );
        assert_eq!(
            space
                .matches("unblock_thread_if_generation(thread_idx,generation,")
                .count(),
            2,
            "a domain-fault arm's wake is not generation-exact"
        );
        assert!(
            !space.contains("unblock_thread(thread_idx)"),
            "an idx-only domain-fault wake survived"
        );
    }

    /// Kernel-wide census post-heal: exactly one idx-only
    /// `unblock_thread(` survives -- the F-IE-4 reclaim wake in
    /// space.rs (ruled safe-by-lifecycle). The five F-IE-1 arms
    /// are gone.
    #[test]
    fn f_ie_1_no_ipc_idx_only_survives() {
        for (path, want) in [(ABI_RS, 0usize), (IRQ_RS, 0), (SPACE_RS, 1)] {
            let got = read_anchor(path)
                .matches("crate::sched::scheduler::unblock_thread(")
                .count();
            assert_eq!(got, want, "idx-only unblock census drifted in {path}");
        }
        let space = read_anchor(SPACE_RS);
        assert!(
            space.contains("crate::sched::scheduler::unblock_thread(idx)"),
            "the F-IE-4 reclaim wake moved"
        );
    }

    // === Defect-premise pins: the audit's defect_ie1_* healed
    //        states re-asserted here (they flip green post-merge;
    //        these pins pin the same healed shapes so the lane's
    //        own suite carries the evidence).

    /// defect_ie1_irq_drain_idx_only_wake premise: both abi
    /// IRQ-drain arms wake generation-exactly.
    #[test]
    fn defect_premise_ie1_irq_drain_healed() {
        let abi = read_anchor(ABI_RS);
        assert!(
            !abi.contains("crate::sched::scheduler::unblock_thread(bound_idx)"),
            "F-IE-1 healed: the IRQ-drain bound wake is gen-checked"
        );
        assert!(
            !abi.contains("crate::sched::scheduler::unblock_thread(thread_idx)"),
            "F-IE-1 healed: the IRQ-drain queue wake is gen-checked"
        );
        assert_eq!(
            abi.matches("unblock_thread_if_generation(").count(),
            2,
            "abi.rs must carry exactly two gen-exact wakes"
        );
    }

    /// defect_ie1_fault_forward_idx_only_wake premise: the
    /// committed arm wakes generation-exactly.
    #[test]
    fn defect_premise_ie1_fault_forward_healed() {
        let intr = read_anchor(IRQ_RS);
        assert!(
            !intr.contains("crate::sched::scheduler::unblock_thread(receiver_idx)"),
            "F-IE-1 healed: the fault-forward wake is gen-checked"
        );
        assert_eq!(
            intr.matches("unblock_thread_if_generation(").count(),
            1,
            "interrupts.rs must carry exactly one gen-exact wake"
        );
    }

    /// defect_ie1_domain_fault_idx_only_wake premise: both
    /// owner-signal arms wake generation-exactly.
    #[test]
    fn defect_premise_ie1_domain_fault_healed() {
        let space = read_anchor(SPACE_RS);
        assert!(
            !space.contains("crate::sched::scheduler::unblock_thread(thread_idx)"),
            "F-IE-1 healed: domain-fault owner-signal wakes are gen-checked"
        );
        assert_eq!(
            space.matches("unblock_thread_if_generation(").count(),
            2,
            "space.rs must carry exactly two gen-exact wakes"
        );
    }

    // === F-IE-4 ruling: the reclaim wake stays idx-only --
    //        safe-by-lifecycle, verified.

    /// F-IE-4: `signal_reclaim_thread` is the lone idx-only wake
    /// and its lifecycle closes the defect class: the reclaim
    /// thread is kernel-spawned once (no bound TCB object is ever
    /// minted for it, so no delete door can name the slot), the
    /// published slot is Release-stored once and never cleared
    /// outside cfg(test) seams, and the wakeup flag precedes the
    /// kick so a racing park consults it under the queue hold.
    #[test]
    fn f_ie_4_reclaim_wake_safe_by_lifecycle() {
        let space = read_anchor(SPACE_RS);
        assert!(
            space.contains("static RECLAIM_THREAD_IDX: AtomicUsize"),
            "the reclaim slot must stay module-private"
        );
        assert!(
            !space.contains("pub static RECLAIM_THREAD_IDX")
                && !space.contains("pub(crate) static RECLAIM_THREAD_IDX"),
            "the reclaim slot leaked into a public surface"
        );
        // Published exactly once, at spawn.
        assert_eq!(
            space.matches("RECLAIM_THREAD_IDX.store").count(),
            1,
            "the reclaim slot is stored more than once"
        );
        assert!(
            space.contains("RECLAIM_THREAD_IDX.store(idx, Ordering::Release)"),
            "the reclaim slot publish moved"
        );
        assert!(
            !space.contains("RECLAIM_THREAD_IDX.store(usize::MAX"),
            "a non-test path clears the reclaim slot"
        );
        // Spawned on the internal kernel-thread path, not the
        // cap-bound SYS_TCB_CREATE path -- so no TCB object can
        // ever probe it for a delete.
        assert!(
            space.contains("crate::sched::scheduler::create_kernel_thread(\"reclaim\""),
            "the reclaim thread is not on the kernel-spawn path"
        );
        // Flag-first ordering inside the wake helper.
        let flag = pos(&space, "RECLAIM_WAKEUP.store(true, Ordering::Release)");
        let kick = pos(&space, "crate::sched::scheduler::unblock_thread(idx)");
        assert!(flag < kick, "the reclaim wake kick precedes its flag store");
        // The delete doors in syscall/mod.rs: the only idx-carrying
        // delete is the gen-witnessed door probe; the internal
        // callers name slots they just created (SYS_TCB_CREATE
        // rollback) or sit in host-test teardown.
        let md = read_anchor(SYSCALL_MOD_RS);
        assert!(
            md.contains("scheduler::delete_thread_door(target_idx, Some(target_gen))"),
            "the TCB delete door lost its generation witness"
        );
        // The review records the ruling.
        let review = read_anchor(REVIEW);
        assert!(review.contains("F-IE-4"), "review must carry F-IE-4");
    }

    // === Lane bookkeeping: TRACK-U END row, lib.rs admits, lane
    //        doc + sidecar exist, authored surfaces US-ASCII,
    //        scope guard, tagged re-aims.

    /// kernel/src bytes are limited to the three defect-site files;
    /// zero production bytes outside kernel/src.
    #[test]
    fn fix_scope_defect_sites_only() {
        let mut ksrc = diff_names(&["kernel/src"]);
        ksrc.sort();
        // Sorted name order: arch/x86_64/interrupts < cap/space <
        // syscall/abi.
        assert_eq!(
            ksrc,
            vec![IRQ_RS.to_string(), SPACE_RS.to_string(), ABI_RS.to_string(),],
            "kernel/src delta beyond the defect sites: {ksrc:?}"
        );
        for dir in ["shared", "libveridian", "init", "pm", "tools", "vmm_smoke"] {
            let names = diff_names(&[dir]);
            assert!(names.is_empty(), "lane authored {dir} bytes: {names:?}");
        }
        // The TRACKER delta adds only this lane's END row.
        let range = format!("{BASE}..{LANE_HEAD}");
        for l in git(&["diff", "-U0", range.as_str(), "--", TRACKER]).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("TRACKER delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| w25-fix-ipc-signal-wake |"),
                        "TRACKER delta touched another row: {b:?}"
                    );
                }
            }
        }
        // Everything authored sits on declared surfaces -- the
        // kernel/src defect sites plus the tagged sibling-pin
        // re-aims the heal required.
        let declared = [
            ABI_RS,
            IRQ_RS,
            SPACE_RS,
            TRACKER,
            LIB_RS,
            SELF_RS,
            LANE_DOC,
            SIDECAR,
            ".gitignore",
            "kernel/tests/r01a-host/src/r_audit_ipc_endpoint.rs",
            "kernel/tests/r01a-host/src/r_sch_rev1.rs",
            "kernel/tests/r01a-host/src/r_sch_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_audit_capspace.rs",
        ];
        for f in diff_names(&["."]) {
            if f.starts_with("kernel/logs/fix-w25-ipc-signal-wake/") {
                continue;
            }
            assert!(
                declared.contains(&f.as_str()),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    /// The sibling-pin re-aims are tagged: every file whose
    /// asserted text the heal moved carries its `Re-aim
    /// (w25-fix-ipc-signal-wake)` marker.
    #[test]
    fn fix_reaims_carry_the_tag() {
        for (path, min) in [
            ("kernel/tests/r01a-host/src/r_audit_ipc_endpoint.rs", 4usize),
            ("kernel/tests/r01a-host/src/r_sch_rev1.rs", 1),
            ("kernel/tests/r01a-host/src/r_sch_r1_corr.rs", 1),
            ("kernel/tests/r01a-host/src/r_audit_capspace.rs", 2),
        ] {
            let src = read_anchor(path);
            let got = src.matches("Re-aim (w25-fix-ipc-signal-wake)").count();
            assert!(got >= min, "{path} lost its tagged re-aim ({got} < {min})");
        }
    }

    #[test]
    fn fix_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-fix-ipc-signal-wake |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = tracker_row(&ledger, "w25-fix-ipc-signal-wake");
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_w25_ipc_signal_wake;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_w25_ipc_signal_wake;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_fix_w25_ipc_signal_wake\""), "MODS admit");
        assert!(
            lib.contains("\"| w25-fix-ipc-signal-wake |\""),
            "ROWS admit"
        );
        // Sorted MODS seat: "r_fix_loader_harden" <
        // "r_fix_w25_ipc_signal_wake" < "r_fix_w25_irq_kick_wedge".
        let mine = line_idx(&lib, "\"r_fix_w25_ipc_signal_wake\"");
        let prev = line_idx(&lib, "\"r_fix_loader_harden\"");
        let next = line_idx(&lib, "\"r_fix_w25_irq_kick_wedge\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Sorted ROWS seat: "| w25-fix-capspace-rev |" <
        // "| w25-fix-ipc-signal-wake |" < "| w25-fix-vspace-ucv-rev |".
        let my_row = line_idx(&lib, "\"| w25-fix-ipc-signal-wake |\"");
        let prev_row = line_idx(&lib, "\"| w25-fix-capspace-rev |\"");
        let next_row = line_idx(&lib, "\"| w25-fix-vspace-ucv-rev |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let doc = read_anchor(LANE_DOC);
        for id in ["F-IE-1", "F-IE-4", "unblock_thread_if_generation", MARK] {
            assert!(doc.contains(id), "lane doc missing {id}");
        }
        // The audit's defect pins flip green at this head -- the
        // healed-state asserts are re-pinned here.
        let audit = read_anchor("kernel/tests/r01a-host/src/r_audit_ipc_endpoint.rs");
        for name in [
            "defect_ie1_irq_drain_idx_only_wake",
            "defect_ie1_fault_forward_idx_only_wake",
            "defect_ie1_domain_fault_idx_only_wake",
        ] {
            assert!(audit.contains(name), "audit defect pin {name} absent");
        }
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_fix_w25_ipc_signal_wake") || l.contains(MARK))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
    }
}
