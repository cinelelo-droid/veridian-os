//! Review lane `rev-ipc-fase6` -- hostile independent review pins
//! for lane `ipc-fase6-pi-honesty` @`b2f830bfe` (PR #178 -- IPC
//! Fase 6 of the evolution program: doc-heavy/code-light; the
//! `pi-inheritance-order` feature documented as best-effort
//! everywhere it is observable -- an O(queue-length) `try_lock`
//! scan that any contended node aborts whole, per-node instant
//! `effective_priority` reads with bounded staleness on the closed
//! D4 set, priority-only donation with `SchedContext` sole CPU-time
//! authority, never a silent FIFO degrade; the `CAP_SPACE`
//! no-decomposition decision recorded with its model-first revisit
//! gate; review doc `docs/reviews/REVIEW_IPC_FASE6.md`). Read-only
//! on production files and on the lane's own files: every committed
//! claim was re-derived first-hand at the review head (merge-base
//! with `wave1/integration` already inside the tip, `8331c706f`) --
//! the `rev_*` legs re-read the shipped shapes and the defect pins
//! assert the FIXED shape against this tree.
//!
//! Verdict REVISE -- 0c/1M/2m/2n. Defect pins (`defect_*`) assert
//! the FIXED shape and are expected-red on this head:
//!
//! - F-IPC6-REV-1 (M): the best-effort record understates the
//!   abort consequence. Every ordered consult conflates
//!   "contention-aborted scan" with "empty queue":
//!   `pop_send`/`pop_recv` propagate the abort as `None` and every
//!   caller's `None` arm is the empty-queue arm -- `send()` parks
//!   the sender (`push_send` + `Blocked`), `receive()` parks the
//!   receiver (`push_recv` + `Blocked`), `send_nb`/`receive_nb`
//!   return `WouldBlock`, fastpath leg 1 returns 0, the REPLY_RECV
//!   chained leg parks the server, `peek_*` return `None` (the
//!   Fase-1 window veto silently skipped). A live deliverable peer
//!   stays queued while the caller parks: `push_send`/`push_recv`
//!   enqueue only -- neither drains the opposite queue -- so an
//!   endpoint can hold LIVE waiters on both queues at once, a state
//!   the FIFO path cannot produce and the Fase-0 model never
//!   enumerates. Nothing re-drives the stranded rendezvous:
//!   progress requires an unrelated new arrival on the endpoint or
//!   a parked waiter's own R15 deadline. The contract's
//!   dispositions name only caller-side outcomes ("the blocking
//!   caller queues itself ... the fastpath falls back to the
//!   slowpath") and never name the peer-side consequence -- and
//!   "the fastpath falls back to the slowpath" is flat wrong for
//!   leg 2, whose miss arm parks the caller
//!   (`BlockedOnReceive` + `push_recv` + `return 1`); the leg-2
//!   kernel comment repeats it ("the leg falls back like every
//!   fastpath miss", syscall.rs:~835).
//! - F-IPC6-REV-2 (m): `SYS_ERR_IPC_WOULDBLOCK` misspelling --
//!   the ABI constant is `SYS_ERR_IPC_WOULD_BLOCK`
//!   (kernel/src/syscall/abi.rs:672 = `u64::MAX - 25`). Carried at
//!   contract:1112, lane doc:12, the TRACK-U impl row, and
//!   `r_ipc_fase6.rs`:10/:118 -- the impl pin anchors the wrong
//!   name verbatim.
//! - F-IPC6-REV-3 (m): `model.rs`'s `## Selection order` note
//!   overclaims -- "its try_lock-abort best-effort mechanics add
//!   no new state or transition". The selection-index part is
//!   honest (the lib.rs faithfulness map scopes it correctly); the
//!   abort part is false -- the park-despite-live-peer outcome is
//!   a production state `Model::step` never enumerates (bind arms
//!   fire only when `first_live_*` returns `None`).
//! - F-IPC6-REV-4 (n): `peek_recv_candidate`/`peek_send_candidate`
//!   docstrings missed the requalification -- "the first
//!   deliverable receiver/sender" with no best-effort qualifier,
//!   though under the feature they run the same abortable ordered
//!   scan and return `None` despite live candidates.
//! - F-IPC6-REV-5 (n): ADR Decisao C cites the assumption landing
//!   in the faithfulness map's "pop arm" line -- it landed as a
//!   dedicated new row plus the prose note below the table.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const CONTRACT: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const LANEDOC: &str = "docs/tracku/IPC_FASE6.md";
    const ADR: &str = "docs/adr/IPC-FASE6.md";
    const ENDPOINT: &str = "kernel/src/ipc/endpoint.rs";
    const FASTPATH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const PLACEMENT: &str = "kernel/src/sched/placement.rs";
    const KERNEL_ABI: &str = "kernel/src/syscall/abi.rs";
    const MODEL: &str = "kernel/tests/ipc-model/src/model.rs";
    const MODEL_LIB: &str = "kernel/tests/ipc-model/src/lib.rs";
    const KERNEL_CARGO: &str = "kernel/Cargo.toml";
    const LANEPIN: &str = "kernel/tests/r01a-host/src/r_ipc_fase6.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-ipc-fase6.cmd.txt";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_IPC_FASE6.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<String>()
    }

    /// Slice `src` from `start_marker` to `end_marker` (or the next
    /// `#[test]`/`fn` when `end_marker` is empty).
    fn hunk<'a>(src: &'a str, start_marker: &str, end_marker: &str) -> &'a str {
        let start = src
            .find(start_marker)
            .unwrap_or_else(|| panic!("anchor lost: {start_marker}"));
        let rest = &src[start..];
        let end = if end_marker.is_empty() {
            rest[1..].find("fn ").map(|i| i + 1).unwrap_or(rest.len())
        } else {
            rest.find(end_marker).unwrap_or(rest.len())
        };
        &rest[..end]
    }

    // -- F-IPC6-REV-1 (M): abort == empty-queue strands live peers --
    // Fixed shape: the Fase-6 dispositions disclose that a contended
    // scan is indistinguishable from an empty queue at EVERY consult
    // -- the caller-side outcome AND the peer-side consequence
    // (already-queued live peers stay parked while the caller parks;
    // progress needs a new arrival or a parked waiter's own R15
    // deadline) -- and the REPLY_RECV chained leg's miss arm is
    // described as the park it commits, not a slowpath fallback.
    // Expected-red: the dispositions name only caller-side outcomes
    // ("the blocking caller queues itself ... the fastpath falls
    // back to the slowpath") and the leg-2 kernel comment says "the
    // leg falls back like every fastpath miss" while its `None` arm
    // parks the server (BlockedOnReceive + push_recv + return 1).
    #[test]
    fn defect_m_ipc6_rev1_abort_consequence_must_be_disclosed() {
        let c = flat(&read_anchor(CONTRACT));
        let sect = hunk(&c, "###Recordeddispositions(IPCFase6", "###Amendmentrule");
        let discloses = sect.contains("already-queued")
            || sect.contains("queuedpeer")
            || sect.contains("queuedpeers")
            || sect.contains("bothqueues")
            || sect.contains("opposite-side")
            || sect.contains("stranded");
        assert!(
            discloses,
            "F-IPC6-REV-1: the Fase-6 dispositions still name only \
             caller-side outcomes of a contended scan -- the record \
             never discloses that already-queued live peers are \
             stranded while the caller parks (both endpoint queues \
             can hold live waiters at once; nothing re-drives the \
             rendezvous until a new arrival or an R15 deadline)"
        );
        let s = flat(&read_anchor(FASTPATH));
        assert!(
            !s.contains("andthelegfallsbacklikeeveryfastpathmiss"),
            "F-IPC6-REV-1: the REPLY_RECV chained leg's comment still \
             says the leg 'falls back like every fastpath miss' -- \
             its `None` arm parks the caller (BlockedOnReceive + \
             push_recv + return 1); nothing falls back to the \
             slowpath there"
        );
    }

    // -- F-IPC6-REV-2 (m): the would-block error name misspelled --
    // Fixed shape: every surface spells `SYS_ERR_IPC_WOULD_BLOCK`
    // (abi.rs:672 = `u64::MAX - 25`). Expected-red: contract:1112,
    // lane doc:12, the TRACK-U impl row, and r_ipc_fase6.rs:10/:118
    // all carry `SYS_ERR_IPC_WOULDBLOCK` -- the impl pin anchors the
    // wrong name verbatim.
    #[test]
    fn defect_m_ipc6_rev2_would_block_name_misspelled() {
        for (path, surface) in [
            (CONTRACT, "contract dispositions"),
            (LANEDOC, "lane doc"),
            (TRACKER, "TRACK-U impl row"),
            (LANEPIN, "impl pin"),
        ] {
            let src = flat(&read_anchor(path));
            assert!(
                !src.contains("SYS_ERR_IPC_WOULDBLOCK"),
                "F-IPC6-REV-2: {surface} still spells the would-block \
                 error `SYS_ERR_IPC_WOULDBLOCK` -- the ABI constant is \
                 `SYS_ERR_IPC_WOULD_BLOCK` (abi.rs:672 = u64::MAX - 25)"
            );
        }
        let abi = flat(&read_anchor(KERNEL_ABI));
        assert!(
            abi.contains("SYS_ERR_IPC_WOULD_BLOCK:u64=u64::MAX-25"),
            "the real would-block const moved"
        );
        let c = flat(&read_anchor(CONTRACT));
        assert!(
            c.contains("SYS_ERR_IPC_WOULD_BLOCK"),
            "contract lost the correctly-spelled error name"
        );
    }

    // -- F-IPC6-REV-3 (m): the model note overclaims no-new-state --
    // Fixed shape: `## Selection order` scopes the "no new state or
    // transition" claim to the selection index (as the lib.rs
    // faithfulness note does) and names the try_lock-abort outcome
    // -- park-despite-live-peer, a state Model::step never
    // enumerates -- as the additional unmodelled edge (or the model
    // actually enumerates it). Expected-red: the note claims the
    // abort mechanics add no new state or transition.
    #[test]
    fn defect_m_ipc6_rev3_model_note_overclaims_no_new_state() {
        let m = flat(&read_anchor(MODEL));
        let note = hunk(&m, "##Selectionorder", "pubconstN_THREADS");
        assert!(
            !note.contains("mechanicsaddnonewstateor"),
            "F-IPC6-REV-3: model.rs ## Selection order still claims \
             the try_lock-abort best-effort mechanics 'add no new \
             state or transition' -- an aborted consult parks the \
             caller while live opposite-side peers stay queued (both \
             queues live), a production state Model::step never \
             enumerates"
        );
        let names_abort_outcome = note.contains("park")
            || note.contains("queued")
            || note.contains("bothqueues")
            || note.contains("stranded");
        assert!(
            names_abort_outcome,
            "F-IPC6-REV-3: the scoped note must name the abort \
             outcome (park despite a live peer) as unmodelled"
        );
    }

    // -- F-IPC6-REV-4 (n): the peek_* docstrings unqualified ------
    // Fixed shape: `peek_recv_candidate`/`peek_send_candidate`
    // docstrings carry the same best-effort qualifier (they run the
    // same abortable ordered scan under the feature and return
    // `None` despite live candidates -- the Fase-1 window-veto
    // consult silently skips), or the ADR names the omission.
    // Expected-red: "Best-effort (IPC Fase 6)" marks only the three
    // pop-side sites (select_max_effective, pop_send, pop_recv) and
    // the ADR never mentions peek_*.
    #[test]
    fn defect_n_ipc6_rev4_peek_docstrings_unqualified() {
        let e = flat(&read_anchor(ENDPOINT));
        let qualified = e.matches("Best-effort(IPCFase6)").count();
        let a = flat(&read_anchor(ADR));
        let adr_names = a.contains("peek_recv_candidate") || a.contains("peek_send_candidate");
        assert!(
            qualified >= 5 || adr_names,
            "F-IPC6-REV-4: peek_recv_candidate/peek_send_candidate \
             docstrings still claim 'the first deliverable \
             receiver/sender' with no best-effort qualifier \
             (Best-effort markers: {qualified}/5) -- under \
             pi-inheritance-order they run the same abortable \
             ordered scan, so the peek consult returns None despite \
             live candidates and the window veto silently skips"
        );
    }

    // -- F-IPC6-REV-5 (n): the ADR cites the wrong map line -------
    // Fixed shape: the ADR names the actual artifact -- the
    // dedicated faithfulness-map row (`ordered delivery under
    // pi-inheritance-order (Fase 6)` | unmodelled) plus the prose
    // note below the table. Expected-red: Decisao C cites "(a linha
    // \"pop arm\")" -- the pop-arm row itself is unchanged.
    #[test]
    fn defect_n_ipc6_rev5_adr_cites_wrong_map_line() {
        let a = flat(&read_anchor(ADR));
        assert!(
            !a.contains("alinha\"poparm\""),
            "F-IPC6-REV-5: the ADR still cites the faithfulness map's \
             \"pop arm\" line -- the assumption landed as a dedicated \
             row (ordered delivery under pi-inheritance-order | \
             unmodelled) plus the prose note below the table"
        );
    }

    // -- Verified-sound legs (green on this head) -----------------

    /// The ordered-select mechanism re-derives verbatim: one
    /// `for _ in 0..MAX_THREADS` walk, `try_lock()?` aborts the
    /// whole selection on the first contended node (before the
    /// dying/bound filters -- even a node it would skip), FIFO
    /// tie-break (`b_eff >= eff` keeps the earliest), per-node
    /// `effective_priority` reads, and every consult's `None` arm
    /// is the empty-queue arm (park / WouldBlock / return 0); the
    /// pushes enqueue only -- no opposite-queue drain.
    #[test]
    fn rev_ipc6_abort_scan_and_none_arms_rederived() {
        let e = flat(&read_anchor(ENDPOINT));
        let sel = hunk(&e, "fnselect_max_effective(", "pubfnselect_recv_ordered(");
        for anchor in [
            "for_in0..MAX_THREADS",
            "THREADS[idx].try_lock()?",
            "entry.tcb.effective_priority",
            "Some((_,b_eff))ifb_eff>=eff=>{}",
            "best.map(|(i,_)|i)",
        ] {
            assert!(sel.contains(anchor), "select_max_effective lost {anchor}");
        }
        // The ordered pop consults route through the abortable scan.
        assert!(
            e.contains("Self::select_max_effective(self.send_head,self.self_handle)?")
                && e.contains("Self::select_max_effective(self.recv_head,self.self_handle)?"),
            "pop_send/pop_recv lost the abortable ordered consult"
        );
        // The park arms are the empty-queue arms verbatim.
        let send = hunk(&e, "pubfnsend(&mutself,sender_idx", "pubfnreceive(");
        assert!(
            send.contains("self.push_send(sender_idx)")
                && send.contains("SendResult::Blocked")
                && send.contains("ThreadState::BlockedOnSend"),
            "send's miss arm lost the park"
        );
        let recv = hunk(&e, "pubfnreceive(&mutself,receiver_idx", "pubfnsend_nb(");
        assert!(
            recv.contains("self.push_recv(receiver_idx)")
                && recv.contains("ReceiveResult::Blocked")
                && recv.contains("ThreadState::BlockedOnReceive"),
            "receive's miss arm lost the park"
        );
        // The NB doors map the miss to WouldBlock.
        let nb_send = hunk(&e, "pubfnsend_nb(", "pubfnreceive_nb(");
        assert!(nb_send.contains("SendResult::WouldBlock"));
        let nb_recv = hunk(&e, "pubfnreceive_nb(", "");
        assert!(nb_recv.contains("ReceiveResult::WouldBlock"));
        // The peek consults run the same abortable ordered scan.
        let peek_r = hunk(&e, "fnpeek_recv_candidate(&self)", "");
        let peek_s = hunk(&e, "fnpeek_send_candidate(&self)", "");
        assert!(
            peek_r.contains("self.select_recv_ordered()?")
                && peek_s.contains("self.select_send_ordered()?"),
            "peek_* lost the ordered-consult routing"
        );
        // The pushes enqueue only -- neither drains the opposite
        // queue (the stranded-peer state is real).
        let push_s = hunk(&e, "pubfnpush_send(&mutself,", "pubfnpush_send_front(");
        let push_r = hunk(&e, "pubfnpush_recv(&mutself,", "pubfnpush_recv_front(");
        assert!(
            !push_s.contains("pop_recv") && !push_r.contains("pop_send"),
            "a push arm now drains the opposite queue"
        );
        // Fastpath: leg-1 abort is a genuine `return 0` fallback;
        // leg-2's miss arm parks (push_recv + return 1).
        let s = flat(&read_anchor(FASTPATH));
        assert!(
            s.contains("andthelegreturns0likeeveryfastpathmiss")
                && s.contains("ep.select_recv_ordered()")
                && s.contains("ep.select_send_ordered()")
                && s.contains("ep.push_recv(current_idx)"),
            "fastpath ordered legs drifted"
        );
    }

    /// The CAP_SPACE no-decomposition record re-derives: one global
    /// `Mutex<CapabilitySpace>`, SYS_SEND's two holds (consult-pop +
    /// combined commit), `CORE_QUEUE_COUNT = 4`, `MAX_THREADS = 256`
    /// walk bound, the contract's model-first revisit gate, and MCS
    /// named-not-written.
    #[test]
    fn rev_ipc6_cap_space_record_rederived() {
        let space = flat(&read_anchor(SPACE));
        assert!(
            space.contains("pubstaticCAP_SPACE:Mutex<CapabilitySpace>"),
            "CAP_SPACE lost its single-mutex shape"
        );
        assert!(
            space.contains("fnipc_skip_refused_senders(")
                && space.contains("fnipc_endpoint_pop_send_window_checked("),
            "window-veto / refused-sender sweep lost"
        );
        let m = flat(&read_anchor(SYSCALL_MOD));
        let send_arm = hunk(&m, "SYS_SEND=>{", "SYS_NBSEND=>{");
        assert!(
            send_arm.contains("ipc_endpoint_send_window_checked(")
                && send_arm.contains("ipc_deposit_and_commit("),
            "SYS_SEND lost the consult-pop or combined-commit hold"
        );
        let placement = flat(&read_anchor(PLACEMENT));
        assert!(placement.contains("CORE_QUEUE_COUNT:usize=4"));
        let sched = flat(&read_anchor(SCHED));
        assert!(sched.contains("MAX_THREADS:usize=256"));
        let c = flat(&read_anchor(CONTRACT));
        for anchor in [
            "CAP_SPACE`decomposition",
            "therecordeddecisionNOTtodoit",
            "spin::Mutex<CapabilitySpace>`",
            "SYS_SENDtakesittwice",
            "CORE_QUEUE_COUNT=4",
            "MCS-style",
        ] {
            assert!(c.contains(anchor), "contract lost {anchor}");
        }
    }

    /// The hard-RT audit re-runs clean: no real-time/worst-case/
    /// guaranteed-delivery phrasing on the contract, ADR, or lane
    /// doc; the contract carries the explicit no-RT sentence and
    /// scopes R15 to bounding the WAIT only; effective_priority is
    /// a scheduling hint.
    #[test]
    fn rev_ipc6_hard_rt_sweep_rederived() {
        for (path, surface) in [(CONTRACT, "contract"), (ADR, "ADR"), (LANEDOC, "lane doc")] {
            let src = flat(&read_anchor(path));
            for banned in [
                "hardreal-time",
                "worst-caselatency",
                "worst-casebounded",
                "WCET",
                "guaranteeddelivery",
                "guaranteedwake",
                "guaranteeddeliveryorder",
            ] {
                assert!(
                    !src.contains(banned),
                    "{surface}: hard-RT overpromise {banned} leaked in"
                );
            }
        }
        let c = flat(&read_anchor(CONTRACT));
        assert!(
            c.contains("Noreal-timeguaranteeexistsanywhereinthiscontract"),
            "contract lost the explicit no-RT sentence"
        );
        assert!(
            c.contains("boundstheWAIT"),
            "contract lost the R15 bounds-the-wait scoping"
        );
    }

    /// The model's selection-unmodelled assumption is honestly
    /// stated in the faithfulness map: dedicated row + prose note
    /// scoped to the selection index + priorities; the Fase-0..6
    /// header repair lands; the model's bind arms fire only when no
    /// live opposite-side peer exists (the abort outcome is the
    /// unenumerated edge -- F-3).
    #[test]
    fn rev_ipc6_model_note_stated_rederived() {
        let l = flat(&read_anchor(MODEL_LIB));
        for anchor in [
            "IPCFase0+Fase1+Fase2+Fase3+Fase4+Fase5+Fase6",
            "ordereddeliveryunder`pi-inheritance-order`(Fase6)",
            "|unmodelled",
            "Selectionorderisdeliberatelyunmodelled(IPCFase6)",
            "canonicalrepresentativeof",
        ] {
            assert!(l.contains(anchor), "model lib.rs lost {anchor}");
        }
        let m = flat(&read_anchor(MODEL));
        for anchor in [
            "##Selectionorder",
            "fnfirst_live_recv(",
            "fnfirst_live_send_recv(",
        ] {
            assert!(m.contains(anchor), "model.rs lost {anchor}");
        }
        // The bind arms fire only when first_live_* is None -- the
        // both-queues-live state is unenumerated.
        assert!(
            m.contains("self.first_live_send_recv(e).is_none()")
                && m.matches("self.first_live_recv(e)").count() >= 3,
            "the model's bind gating drifted"
        );
    }

    /// The lane's kernel/src diff is docstring-only: every
    /// "Best-effort (IPC Fase 6)" line in kernel/src is a comment,
    /// the mechanism code is unchanged, and both PI features stay
    /// off the default profile.
    #[test]
    fn rev_ipc6_kernel_diff_docstring_only_rederived() {
        for path in [ENDPOINT, FASTPATH] {
            let src = read_anchor(path);
            let marks: Vec<&str> = src
                .lines()
                .filter(|l| l.contains("Best-effort (IPC Fase 6)"))
                .collect();
            assert!(
                !marks.is_empty() && marks.iter().all(|l| l.trim_start().starts_with("//")),
                "{path}: a Best-effort marker escaped comment context"
            );
        }
        let e = flat(&read_anchor(ENDPOINT));
        assert_eq!(
            e.matches("Best-effort(IPCFase6)").count(),
            3,
            "endpoint.rs best-effort marker count drifted"
        );
        let s = flat(&read_anchor(FASTPATH));
        assert_eq!(
            s.matches("Best-effort(IPCFase6)").count(),
            2,
            "syscall.rs best-effort marker count drifted"
        );
        let cargo = flat(&read_anchor(KERNEL_CARGO));
        assert!(
            cargo.contains("pi-inheritance=[]")
                && cargo.contains("pi-inheritance-order=[\"pi-inheritance\"]"),
            "the PI feature gates moved into the default profile"
        );
    }

    /// The impl pin battery's audited needles hold: 8 tests, the
    /// dispositions anchors, the fastpath comment anchors (incl. the
    /// two defective ones F-1/F-2 re-aim), and zero census strings in
    /// the impl pin file.
    #[test]
    fn rev_ipc6_impl_battery_and_census_hygiene_rederived() {
        let pin = read_anchor(LANEPIN);
        let tests = pin.matches("#[test]").count();
        assert_eq!(tests, 8, "r_ipc_fase6 test-count drifted");
        let pf = flat(&pin);
        for anchor in [
            "anchors_contract_fase6_dispositions",
            "anchors_fastpath_ordered_select_comments",
            "###Recordeddispositions(IPCFase6",
            "###Amendmentrule",
        ] {
            assert!(pf.contains(anchor), "impl pin lost {anchor}");
        }
        // The lane pin joins no central census: the four census
        // needle shapes are absent -- concat! keeps the literals
        // out of this file so this pin itself stays outside the
        // substring census.
        for census in [
            concat!("SUCCESSORS", "_SIZES"),
            concat!("current", "_value"),
            concat!("expected", "_count"),
            concat!("expected", "_str_len"),
        ] {
            assert!(
                !pin.contains(census),
                "impl pin joined the census via {census}"
            );
        }
        // This review pin joins no census either.
        let own = include_str!("r_rev_ipc_fase6.rs");
        for census in [
            concat!("SUCCESSORS", "_SIZES"),
            concat!("current", "_value"),
            concat!("expected", "_count"),
            concat!("expected", "_str_len"),
        ] {
            assert!(
                !own.contains(census),
                "review pin joined the census via {census}"
            );
        }
    }

    /// Bookkeeping: the review doc + sidecar exist, the TRACK-U row
    /// count and END position are right, and lib.rs carries the
    /// three sorted admits (MODS / ROWS / END decl).
    #[test]
    fn rev_ipc6_bookkeeping() {
        assert!(anchor_path(REVIEW_DOC).exists(), "review doc absent");
        assert!(anchor_path(SIDECAR).exists(), "review sidecar absent");
        let review = read_anchor(REVIEW_DOC);
        assert!(review.is_ascii(), "REVIEW_IPC_FASE6.md must be US-ASCII");
        for fid in [
            "F-IPC6-REV-1",
            "F-IPC6-REV-2",
            "F-IPC6-REV-3",
            "F-IPC6-REV-4",
            "F-IPC6-REV-5",
        ] {
            assert!(review.contains(fid), "review doc lost {fid}");
        }
        assert!(
            review.contains("REVISE -- 0c / 1M / 2m / 2n"),
            "review doc lost the verdict"
        );

        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 594 -> 625 (+1 sweep END row) */
            /* Re-aim (rev-ipc-fase6): +1 this review's END row */
            "TRACK-U `| ` census drifted"
         /* heal (w25-heal-derived, r_rev_ipc_fase6::rev_ipc6_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("TRACK-U row");
        assert!(
            last_row.starts_with("| ipc-fase6-rev |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_rev_ipc_fase6\""),
            "MODS missing the review mod admit"
        );
        assert!(
            lib.contains("\"| ipc-fase6-rev |\""),
            "ROWS missing the review ledger admit"
        );
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap()
            .trim_start();
        assert!(
            last_mod == "pub mod r_rev_ipc_fase6;" || successor_admits(last_mod),
            "own decl not at lib.rs END: {last_mod}"
        );
    }
}
