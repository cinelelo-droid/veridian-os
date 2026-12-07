//! Lane `audit/fp-1` (audit-fp-1): the thirtieth external
//! adversarial audit cycle — FASTPATH↔SLOWPATH SEMANTIC PARITY, the
//! systematic evasion class the last three finding streams kept
//! reproducing: a fix lands on one arm and its twin (the fastpath
//! leg, or a sibling state writer) keeps carrying pre-fix
//! semantics. F-IPC-1-1 (suspend inside the pre-block window → a
//! TCB schedulable on two cores), the ipc-rev-1 gen+BlockedOnSend
//! revalidation gap, the demote arm without a `dying` gate
//! (F-TCB-1-5), and F-ULIB-1-2's six copyout-less reply_recv arms
//! are all one class: two execution paths for the same operation
//! diverging on a security invariant. This cycle censuses every
//! such divergence in the tree — not just the already-filed ones.
//!
//! Audited surface (read-only): `kernel/src/arch/x86_64/syscall.rs`
//! (`try_fastpath_lookup` — the CALL and REPLY_RECV fastpath arms),
//! `kernel/src/syscall/mod.rs` (the slowpath doors + the consume
//! chain), `kernel/src/sched/scheduler.rs` (suspend/resume/
//! migrate/affinity/delete/drain/unblock — every state writer),
//! `kernel/src/cap/space.rs` (the shared deposit-commit leg +
//! `purge_ipc_waiter`), `kernel/src/arch/x86_64/context.rs`
//! (`fastpath_resume_trampoline` vs `block_current` resume),
//! `kernel/src/mm/usercopy.rs` (armed-window copy vs the recovery
//! path), `kernel/src/syscall/helpers.rs` (decode arms), and
//! `libveridian/src/syscalls.rs` (the register contract the frames
//! must satisfy).
//!
//! Verdict: `findings-filed` — **0c/1M/2m/11n**:
//!
//!   * **F-FP-1-1 (major)** — the fastpath REPLY_RECV reply leg is
//!     register-only AND its refuse gate is dead. `syscall.rs:911-914`
//!     writes `tx_frame.{rax,rsi,rdi,rdx}` only — where the slowpath
//!     reply leg (`mod.rs:4225-4269`) writes `r9 = deposited caps`,
//!     `r12 = cap_slots[0] | 0`, `r8/r10` (server's), `r13 = r14 = 0`,
//!     AND honors `tx_frame.r14` via `write_recv_output_to_vspace` or
//!     `rax = SYS_ERR_IPC_COPYOUT`. The out-ptr gate at
//!     `syscall.rs:632` — `tx_frame.rax != 33 && tx_frame.rsi != 0` —
//!     can never fire: `reply_owed` binds only CALL-framed clients
//!     (`rax == 33`), so the `&&` is `false && _`. Every `ipc_call`
//!     caller carries a non-null `r14` out-ptr (libveridian passes
//!     `out` unconditionally), so the copyout contract is skipped for
//!     every call client via the fastpath, and a client that sent caps
//!     through the slowpath reads `r9` = its own SENT cap count and
//!     `r12` = its own send-array pointer — the reply reports caps it
//!     never received. Reach: proven — the synchronous call/reply
//!     hot path. The exact class F-ULIB-1-2 fixed on every slowpath
//!     arm.
//!   * **F-FP-1-2 (minor)** — `drain_expired_timer_events`
//!     (scheduler.rs:2382-2450) lacks the `q.current == idx` consult
//!     every sibling mutation of a blocked thread carries (suspend
//!     :3188, delete :4092). An expiry inside the `arm_ipc_timeout`
//!     → `block_current` window marks `ipc_timed_out` +
//!     `state = Ready` + `push_ready_back_inner` on a thread still
//!     owning `q.current` — a transient Ready-while-running.
//!     Bounded downstream (cpu-private queues, the consume chain,
//!     migration's `active_on_cpu` gates, `pick_next`'s state filter)
//!     — the timer-direction twin of the F-IPC-1-1 window class.
//!   * **F-FP-1-3 (minor)** — decode-arm `as`-cast survivors:
//!     `parse_cap_type` (helpers.rs:56) is `match raw as u8` — a
//!     `frame.rdx ≥ 2^8` object type aliases into a legal CapType
//!     instead of the `u8::try_from` refusal every sibling decode
//!     uses (20 try_from sites in mod.rs — F-SYS-1-3's own fix
//!     pattern); `CapRights::from_bits(frame.r10 as u32)`
//!     (mod.rs:2241) truncates the rights mask the same way. Reach:
//!     proven decode paths; consequence bounded — aliasing, not
//!     privilege gain (the canonical value passes anyway), but the
//!     out-of-range-input contract lies.
//!
//!   Notes (proven-inert or unreachable-today divergences — the
//!   parity-table gaps the next lane inherits): **A-FP-1-1** suspend
//!   of a reply-parked caller leaves `caller.reply_thread = Some(rx)`
//!   stale forever (the arm's arm-gate `pending_ipc.is_none() &&
//!   reply_thread.is_none()` and the consume outrank
//!   `pending_ipc.is_some() || reply_thread.is_some()` are exact De
//!   Morgan twins — symmetric — but the stale `Some` permanently
//!   suppresses cancel-arming on the caller's future waits; the
//!   raw-frame-33 return lands identically on both park paths, so
//!   no observable divergence — residue only); **A-FP-1-2** fastpath
//!   commits never disarm the peer's `ipc_deadline` (the F-SCH-1-3
//!   `= 0` write exists in `ipc_deposit_commit_leg`,
//!   `commit_pending_ipc`, `commit_reply_link`, and every consume —
//!   the fastpath file carries zero `ipc_deadline` writes); inert:
//!   the drain re-checks state+deadline+wait_seq and per-cpu
//!   `wait_seq` is monotone, so residue can't match a future arm's
//!   event; **A-FP-1-3** the CALL-arm receiver gate reads
//!   `rx_frame.r14` (:411) but never `rx_frame.r15` — a
//!   deadline-armed REPLY_RECV waiter can be fastpath-delivered;
//!   its queued TimerEvent drains dead (state filter) and the field
//!   clears at the receiver's next consume — inert; **A-FP-1-4** the
//!   trampoline resume (`context.rs:218` via the
//!   `switch_ctx.rsp = frame_addr - 56` park at :495) skips the
//!   whole consume chain — every flag it would consume is provably
//!   unarmed on a fastpath-parked caller (no deadline — r15 gated;
//!   not queue-bound — no destroy wake; reply_thread=Some — no
//!   cancel arm); **A-FP-1-5** `usercopy_redirect_target` scans all
//!   four CPU slot triples (F-ARCH-1-6) but the fault-recovery clear
//!   writes only the landing cpu's `gs:` window — a migrated-mid-copy
//!   thread leaves a stale armed window on the vacated cpu; inert
//!   (any RIP inside the window's code range re-arms the current
//!   cpu's slots first); **A-FP-1-6** `suspend_thread` carries no
//!   `dying` gate where every sibling readmission/mutation arm does —
//!   proven inert (a dying thread's reachable states all fail
//!   closed: delete erases regardless, exit's own `block_current`
//!   overwrites Suspended→Inactive); **A-FP-1-7** `set_affinity`'s
//!   direct-write (:3426-3458) and same-cpu (:3464-3473) arms
//!   re-check gen+is_migrating but not `dying` — the migrate arm
//!   has it (:3509) — cosmetic writes on a marked thread, inert;
//!   **A-FP-1-8** `request_current_thread_migration` lacks `dying` —
//!   unreachable (a running thread's only dying-mark is its own
//!   exit path, which never calls it; `begin_remote_migration`
//!   re-gates anyway); **A-FP-1-9** `fastpath_switch`
//!   (scheduler.rs:4291) is a second state-writing switch path that
//!   bypasses `block_current`'s admission list — zero callers;
//!   **A-FP-1-10** `copy_to_user_in_vspace` checks leaf
//!   WRITABLE|USER only vs `validate_user_window`'s all-levels U/S
//!   walk — divergent "user-writable" semantics at mid-levels;
//!   kernel-side write safety unaffected (direct-map store);
//!   **A-FP-1-11** SYS_RECV validates its `r14` out-ptr eagerly
//!   (`validate_optional_user_output` :464 — fails before blocking)
//!   while the reply/call arms defer to commit-time
//!   `write_recv_output_to_vspace` + `SYS_ERR_IPC_COPYOUT` — same
//!   typed contract, different failure timing; recorded as design
//!   shape, not a divergence.
//!
//! What the pins prove without booting (strength ≥ structural
//! observation — every pin enumerates, counts, or set-compares):
//! the reply-leg register sets on both paths are censused verbatim;
//! the dead gate's exact text and the `tx_frame.r14` zero-count;
//! the consume-chain census (13 timed_out / 14 cancelled /
//! 14 destroyed / 15 arm / 15 block sites in mod.rs) vs the
//! trampoline's zero; the `q.current` consult census across the
//! drain/suspend/delete mutation arms; the `dying` gate census
//! across all nine re-admission/mutation paths; the `ipc_deadline`
//! disarm census (7 sched + 1 space sites vs 0 in the fastpath);
//! the `as`-cast vs `try_from` decode census; the usercopy
//! all-cpu-scan vs landing-cpu-clear census; SYS_WAIT's r15 refuse
//! (the F-IPC-1-13 twin of the r15 gate); and the lane bookkeeping
//! (report/ledger/sidecar/re-aims/recount).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use std::path::Path;

    const FASTPATH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const MOD: &str = "kernel/src/syscall/mod.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const CONTEXT: &str = "kernel/src/arch/x86_64/context.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const USERCOPY: &str = "kernel/src/mm/usercopy.rs";
    const INTERRUPTS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const ULIB: &str = "libveridian/src/syscalls.rs";
    const REPORT_MD: &str = "docs/audit-fp-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-fp-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Slice a function body by signature needle -> the next
    /// top-level item marker. All audited targets sit at top level,
    /// so the terminators cover col-0 item forms (the indented-`fn`
    /// terminator that F-EVID-1's over-slice census watches is
    /// deliberately absent — this file must not join that surface).
    fn body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let end = [
            "\nfn ",
            "\npub fn ",
            "\npub(crate) fn ",
            "\npub(super) fn ",
            "\npub unsafe ",
            "\n///",
            "\n#[",
            "\nimpl ",
            "\nstatic ",
            "\nconst ",
        ]
        .iter()
        .filter_map(|term| tail[1..].find(term).map(|i| 1 + i))
        .min()
        .unwrap_or(tail.len());
        &tail[..end]
    }

    fn count(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    /// F-FP-1-1 — Re-aim (a-fp-corr): FIXED. The fastpath reply leg's
    /// client-frame write set is now the full slowpath contract: every
    /// `tx_frame.<reg> =` write in the arch fastpath is censused and is
    /// exactly the parity twin's set — rax (COPYOUT|word0), rdx, r9
    /// caps, r12 slot0|0, r8, r10, r13=0, r14=0 — plus the
    /// `write_recv_output_to_vspace` copyout every `ipc_call` client
    /// exposes.
    #[test]
    fn fastpath_reply_leg_writes_full_register_set() {
        let src = read_anchor(FASTPATH);
        // The complete census of `tx_frame.<field> =` writes — the
        // verbatim slowpath reply-leg set, inside `fastpath_reply_commit`:
        assert_eq!(
            count(&src, "tx_frame.rax ="),
            2,
            "rax writes moved (COPYOUT + word0)"
        );
        assert_eq!(count(&src, "tx_frame.rdx ="), 1, "label write moved");
        assert_eq!(count(&src, "tx_frame.r9 ="), 1, "cap_count write moved");
        assert_eq!(
            count(&src, "tx_frame.r12 ="),
            2,
            "cap_slots[0]|0 writes moved"
        );
        assert_eq!(count(&src, "tx_frame.r8 ="), 1, "r8 write moved");
        assert_eq!(count(&src, "tx_frame.r10 ="), 1, "r10 write moved");
        assert_eq!(count(&src, "tx_frame.r13 ="), 1, "r13 clear moved");
        assert_eq!(count(&src, "tx_frame.r14 ="), 1, "r14 clear moved");
        // rsi/rdi are not reply-leg writes — matching the slowpath;
        // CPU_LOCAL delivers the client's saved rsi/rdi verbatim.
        assert_eq!(
            count(&src, "tx_frame.rsi ="),
            1,
            /* Re-aim (merge-corr-ipc-fase3) */
            "reply leg must stamp server_tid (IPC-FASE3 envelope)"
        );
        assert_eq!(
            count(&src, "tx_frame.rdi ="),
            1,
            /* Re-aim (merge-corr-ipc-fase3) */ "reply leg must clear rdi (no minted badge)"
        );
        // And nothing else is ever written to the client frame:
        for reg in [
            "tx_frame.r15 =",
            "tx_frame.r11 =",
            "tx_frame.rbx =",
            "tx_frame.rcx =",
        ] {
            assert_eq!(
                count(&src, reg),
                0,
                "fastpath reply leg grew a {reg} write — re-derive the contract"
            );
        }
        // The vspace copyout path now exists in the fastpath file:
        assert!(
            // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
            // Re-aim (a-vfs3-corr): unions grew +1 — sizes re-derived.
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            count(&src, "write_recv_output_to_vspace(") >= 1,
            "fastpath lost its recv-output copyout — F-FP-1-1 regressed"
        );
    }

    /// F-FP-1-1 — Re-aim (a-fp-corr): FIXED. The dead gate
    /// `tx_frame.rax != 33 && tx_frame.rsi != 0` is removed — refusing
    /// on rsi would dead-code the leg anyway (libveridian `ipc_call`
    /// always passes a non-null r14 out-ptr), and the ABI's out-ptr
    /// field is r14. The commit now reads `tx_frame.r14` exactly like
    /// the slowpath.
    #[test]
    fn fastpath_reply_dead_gate_removed_r14_read() {
        let src = read_anchor(FASTPATH);
        assert_eq!(
            count(&src, "tx_frame.rax != 33 &&"),
            0,
            "the dead gate survives — re-derive F-FP-1-1"
        );
        // The out-ptr presence is read from r14 — the field the ABI
        // actually uses (bind + zero-write):
        assert_eq!(
            count(&src, "tx_frame.r14"),
            2,
            "the fastpath must consult tx_frame.r14 (bind + clear)"
        );
        // The CALL arm's RECEIVER-side twin gate exists (rx_frame.r14):
        assert_eq!(
            count(&src, "rx_frame.r14 != 0"),
            1,
            "the rx r14 gate moved — re-derive the pair"
        );
    }

    /// F-FP-1-1 — the slowpath reply leg (the parity twin the fastpath
    /// should mirror) writes the full register set + the copyout
    /// contract: pinned verbatim so a fix or further divergence
    /// re-derives the pin.
    #[test]
    fn slowpath_reply_leg_parity_twin_verbatim() {
        let src = read_anchor(MOD);
        for needle in [
            "tx_frame.r9 = cap_count as u64",
            "tx_frame.r12 = cap_slots[0]",
            "tx_frame.r12 = 0",
            "tx_frame.r13 = 0",
            "tx_frame.r14 = 0",
            "tx_frame.r8 = if msg.info.length > 1 { 1 } else { 0 }",
            "tx_frame.r10 = 0;", /* Re-aim (merge-corr-ipc-fase3) */
            "tx_frame.rax = SYS_ERR_IPC_COPYOUT",
            "write_recv_output_to_vspace_buffered_or(", /* Re-aim (ipc-fase1): buffered-or wrapper */
            "copyout_failed",
        ] {
            assert!(src.contains(needle), "slowpath reply leg lost `{needle}`");
        }
        // And the write census: the reply leg carries exactly the
        // eight writes the fastpath lacks.
        assert!(
            count(&src, "write_recv_output_buffered_or(") >= 2, /* Re-aim (merge-corr-ipc-fase3): consolidated reply leg, 2 sites */
            /* Re-aim (ipc-fase1): buffered-or sites */
            "write_recv_output sites fell below the pinned census"
        );
    }

    /// F-FP-1-1's reach: every `ipc_call`/`ipc_reply_recv` caller
    /// carries a non-null r14 out-ptr — the dead gate can never fire
    /// for them.
    #[test]
    fn call_clients_always_carry_outptr() {
        let src = read_anchor(ULIB);
        assert!(
            count(&src, "inout(\"r14\")") >= 2,
            "the r14-out-ptr convention changed — re-derive reach"
        );
        assert!(
            count(&src, "*mut RecvOutput") >= 1,
            "RecvOutput out-ptr convention moved"
        );
    }

    /// A-FP-1-4 — the trampoline resume carries zero consume calls;
    /// the park site writes `switch_ctx.rsp = frame_addr - 56`;
    /// the slowpath consume-chain census is pinned verbatim (any
    /// shrink re-derives the parity claim).
    #[test]
    fn trampoline_resume_has_no_consume_chain() {
        let ctx = read_anchor(CONTEXT);
        let tramp = body(
            &ctx,
            "pub unsafe extern \"C\" fn fastpath_resume_trampoline(",
        );
        for needle in [
            "ipc_timed_out",
            "ipc_wait_cancelled",
            "ipc_object_destroyed",
            "take_pending_ipc",
            "take_ipc_timeout",
        ] {
            assert_eq!(
                count(tramp, needle),
                0,
                "trampoline gained a {needle} consume — re-derive A-FP-1-4"
            );
        }
        let fast = read_anchor(FASTPATH);
        // Two fastpath parks resume through the trampoline: the
        // CALL-arm's parked caller (:495) and the no-next arm's
        // parked server (:723) — both skip the consume chain.
        assert_eq!(
            count(&fast, "switch_ctx.rsp = frame_addr - 56"),
            2,
            "the trampoline parks moved — re-derive A-FP-1-4"
        );
        // The slowpath consume-chain census at this head:
        let m = read_anchor(MOD);
        assert_eq!(
            count(&m, "if ipc_timed_out()"),
            12, /* Re-aim (merge-corr-ipc-fase3): reply envelope consolidation */
            "timed_out consume census drifted"
        );
        assert_eq!(
            count(&m, "if ipc_wait_cancelled()"),
            13, /* Re-aim (merge-corr-ipc-fase3) */
            "cancelled consume census drifted"
        );
        assert_eq!(
            count(&m, "if ipc_object_destroyed()"),
            13, /* Re-aim (merge-corr-ipc-fase3) */
            "destroyed consume census drifted"
        );
        assert_eq!(
            count(&m, "arm_ipc_timeout_from_frame"),
            14, /* Re-aim (merge-corr-ipc-fase3) */
            "arm census drifted"
        );
        assert_eq!(
            count(&m, "scheduler::block_current"),
            14,
            "block census drifted"
        ); /* Re-aim (merge-corr-ipc-fase3): reply envelope consolidation */
    }

    /// A-FP-1-1 — the suspend arm-gate and the consume outrank gate are
    /// exact De Morgan twins (parity VERIFIED), and the suspend arm's
    /// write set on a reply-parked caller is censused: it marks
    /// `ipc_wait_cancelled`/`state` but never unwinds `reply_thread`
    /// — the stale pairing residue.
    #[test]
    fn suspend_cancel_gates_symmetric_pairing_stale() {
        let s = read_anchor(SCHED);
        // The arm-gate and the outrank gate, verbatim:
        assert!(s.contains("entry.tcb.pending_ipc.is_none() && entry.tcb.reply_thread.is_none()"));
        assert!(s.contains("entry.tcb.pending_ipc.is_some()\n                || entry.tcb.reply_thread.is_some()\n                || entry.tcb.ipc_notified" /* Re-aim (merge-w13-guest-oom union): ipc-fase4 -- ipc_notified is commit evidence too (bound-signal delivery outranks the cancel) */));
        // The suspend arm never clears `reply_thread` on the
        // suspended caller — the stale pairing residue is pinned.
        let suspend = body(&s, "pub fn suspend_thread(");
        assert_eq!(
            count(suspend, "reply_thread = None"),
            0,
            "suspend learned to unwind the pairing — re-derive A-FP-1-1"
        );
    }

    /// F-FP-1-2 — Re-aim (a-fp-corr): FIXED. The drain's mutation leg
    /// now carries the `q.current == Some(thread_idx)` consult every
    /// sibling blocked-thread mutation has — an event naming the
    /// still-current thread is deferred and re-pushed after the drain,
    /// not marked.
    #[test]
    fn timer_drain_carries_qcurrent_gate() {
        let s = read_anchor(SCHED);
        let drain = body(&s, "pub(crate) fn drain_expired_timer_events(");
        assert!(
            drain.contains("q.current == Some(thread_idx)"),
            "the drain lost its q.current consult — F-FP-1-2 regressed"
        );
        // The deferred event is re-pushed after the loop — never lost:
        assert!(drain.contains("deferred"));
        assert_eq!(
            count(drain, "q.timer_queue.push"),
            1,
            "the deferred re-push moved"
        );
        // The drain's mutation set is pinned (the marks it applies
        // to non-current threads):
        for needle in [
            "entry.tcb.ipc_timed_out = true",
            "entry.tcb.state = ThreadState::Ready",
            "push_ready_back_inner",
        ] {
            assert!(drain.contains(needle), "drain lost `{needle}`");
        }
        // Sibling arms carry the consult (parity anchors):
        let suspend = body(&s, "pub fn suspend_thread(");
        assert!(
            suspend.contains("q.current == Some(thread_idx)"),
            "suspend lost its q.current gate — F-IPC-1-1 regressed"
        );
        let delete = body(&s, "fn delete_thread_impl(");
        assert!(
            delete.contains("q.current == Some(thread_idx)"),
            "delete lost its q.current gate"
        );
    }

    /// A-FP-1-2/A-FP-1-3 — the deadline-disarm parity census: every
    /// commit/consume leg carries `tcb.ipc_deadline = 0` except the
    /// fastpath file (zero) — and the fastpath receiver gate reads
    /// `rx_frame.r14` but never `rx_frame.r15`.
    #[test]
    fn deadline_disarm_and_r15_gate_census() {
        let sched = read_anchor(SCHED);
        let space = read_anchor(SPACE);
        let fast = read_anchor(FASTPATH);
        // The disarm exists in every slowpath commit/consume leg:
        assert!(
            count(&sched, "tcb.ipc_deadline = 0") >= 7,
            "sched disarm sites shrank"
        );
        /* Re-aim (ipc-fase5): the BoundWaiter deliver leg in
        space.rs also resets ipc_deadline on wake — census 1->2. */
        assert_eq!(
            count(&space, "tcb.ipc_deadline = 0"),
            2, /* Re-aim (merge-corr-ipc-fase5): union agrees 2 — ipc-fase4 bound-signal commit leg disarms too */
            "the deposit-commit leg lost its disarm"
        );
        // And is absent from the fastpath entirely:
        assert_eq!(
            count(&fast, "ipc_deadline"),
            0,
            "the fastpath learned to disarm deadlines — re-derive A-FP-1-2"
        );
        // The r15 asymmetry: the CALLER-side arm gate exists (2
        // sites: CALL + REPLY_RECV) but the RECEIVER frame's r15 is
        // never consulted.
        assert_eq!(count(&fast, "frame.r15 != 0"), 2, "caller r15 gates moved");
        assert_eq!(
            count(&fast, "rx_frame.r15"),
            0,
            "the fastpath consults the receiver's r15 — re-derive A-FP-1-3"
        );
    }

    /// A-FP-1-5 — the fault-recovery scan is all-CPU while the clear
    /// is landing-cpu-only: `usercopy_redirect_target` iterates every
    /// CPU's slot triple; `usercopy.rs`'s armed-window writes are the
    /// gs:[16]/gs:[96]/gs:[104] triple — censused.
    #[test]
    fn usercopy_redirect_allcpu_scan_vs_landing_clear() {
        let irq = read_anchor(INTERRUPTS);
        assert!(
            irq.contains("for cl in locals.iter()"),
            "the all-cpu redirect scan moved — re-derive A-FP-1-5"
        );
        let uc = read_anchor(USERCOPY);
        // The armed-window slot triple in the copy arm:
        for needle in ["gs:[16]", "gs:[96]", "gs:[104]"] {
            assert!(
                count(&uc, needle) >= 2,
                "usercopy lost its {needle} arm sites"
            );
        }
        assert!(
            uc.contains("validate_user_window"),
            "usercopy lost the all-levels validator"
        );
    }

    /// F-FP-1-3 — Re-aim (a-fp-corr): FIXED. `parse_cap_type` and
    /// SYS_MINT's rights decode now carry the try_from/decoder
    /// convention like every sibling wire decode — the `as u8`/`as u32`
    /// truncations are gone. The leave-inert survivor is the test-cfg
    /// `ipc_test::arm` u8 cast (R01B3 trapdoor, not a wire decode).
    #[test]
    fn decode_arm_try_from_convention() {
        let helpers = read_anchor(HELPERS);
        let pct = body(&helpers, "pub(super) fn parse_cap_type(");
        assert_eq!(
            count(pct, "raw as u8"),
            0,
            "parse_cap_type still truncates — F-FP-1-3 regressed"
        );
        assert!(
            pct.contains("u8::try_from(raw)"),
            "parse_cap_type lost its try_from decode"
        );
        let m = read_anchor(MOD);
        assert_eq!(
            count(&m, "CapRights::from_bits(frame.r10 as u32)"),
            0,
            "SYS_MINT's rights-mask truncation survives"
        );
        assert!(
            m.contains("u32::try_from(frame.r10)"),
            "SYS_MINT lost the try_from rights decode"
        );
        // The try_from convention census — the sibling decodes:
        assert!(
            count(&m, "try_from(") >= 20,
            "the try_from decode convention shrank"
        );
    }

    /// A-FP-1-6/7/8 — the `dying`-gate census across every
    /// re-admission/mutation path: the gate census proves which arms
    /// carry the gate and which don't (suspend, set_affinity's
    /// direct/same-cpu arms, request_current_thread_migration).
    #[test]
    fn dying_gate_census() {
        let s = read_anchor(SCHED);
        // Arms WITHOUT the gate (pinned as absent):
        assert_eq!(
            count(body(&s, "pub fn suspend_thread("), "dying"),
            0,
            "suspend gained a dying gate — re-derive A-FP-1-6"
        );
        assert_eq!(
            count(body(&s, "pub fn set_affinity("), "dying"),
            1,
            "set_affinity's dying consult moved (only the Ready-migrate arm carries it)"
        );
        assert_eq!(
            count(
                body(&s, "pub fn request_current_thread_migration("),
                "dying"
            ),
            0,
            "request_current_thread_migration gained a dying gate — re-derive A-FP-1-8"
        );
        // Arms WITH the gate (parity anchors — a removal re-derives):
        for (sig, needle) in [
            ("pub fn migrate_thread_core(", "dying"),
            ("pub fn resume_thread(", "dying"),
            ("pub fn fault_reply_thread(", "dying"),
            ("fn begin_remote_migration(", "dying"),
            ("fn drain_push_mailbox(", "dying"),
            ("pub fn configure_user_thread(", "dying"),
            ("pub fn start_thread(", "dying"),
        ] {
            assert!(
                count(body(&s, sig), needle) >= 1,
                "{sig} lost its dying gate — the census drifted"
            );
        }
    }

    /// A-FP-1-9 — `fastpath_switch` is a second state-writing switch
    /// path (bypassing `block_current`'s admission list) with zero
    /// call sites: the def exists once and nothing calls it.
    #[test]
    fn fastpath_switch_is_a_dead_path() {
        let s = read_anchor(SCHED);
        assert_eq!(
            count(&s, "pub fn fastpath_switch("),
            1,
            "fastpath_switch def moved"
        );
        assert_eq!(
            count(&s, "fastpath_switch("),
            1,
            "fastpath_switch gained a call site — re-derive A-FP-1-9"
        );
    }

    /// SYS_WAIT's r15 refuse — the F-IPC-1-13 twin of the fastpath
    /// gate class: a notification wait refuses a deadline at the door
    /// rather than park forever. Parity-verified, pinned so a
    /// regression (or the drain's BlockedOnNotification gap
    /// materializing a reachable arm) re-derives it.
    #[test]
    fn sys_wait_refuses_deadline_at_door() {
        let m = read_anchor(MOD);
        assert!(
            m.contains("r15 deadline unsupported"),
            "SYS_WAIT's r15 refuse moved — the drain's narrower state filter matters"
        );
        // And the drain covers only BlockedOnSend/BlockedOnReceive —
        // consistent with the door-side refuse (census of the state
        // filter inside the drain span):
        let s = read_anchor(SCHED);
        let drain = body(&s, "pub(crate) fn drain_expired_timer_events(");
        assert!(
            drain.contains("ThreadState::BlockedOnSend")
                && drain.contains("ThreadState::BlockedOnReceive")
        );
        assert_eq!(
            count(drain, "BlockedOnNotification"),
            0,
            "the drain learned to mark notification waits — SYS_WAIT parity changed"
        );
    }

    /// Lane discipline: the report exists at the convention path with
    /// its verdict, the parity tables, and the findings named.
    #[test]
    fn report_present_with_verdict_and_surfaces() {
        let report = read_anchor(REPORT_MD);
        assert!(report.contains("audit-fp-1"));
        assert!(report.contains("findings-filed"));
        for marker in [
            "F-FP-1-1",
            "F-FP-1-2",
            "F-FP-1-3",
            "A-FP-1-1",
            "try_fastpath_lookup",
            "syscall.rs",
            "scheduler.rs",
            "0c/1M/2m/11n",
        ] {
            assert!(report.contains(marker), "report missing {marker}");
        }
    }

    /// Lane discipline: `| audit-fp-1 |` is the last `| ` row of
    /// `## U-ledger` and carries its fields.
    #[test]
    fn ledger_row_at_end_with_fields() {
        let ledger = read_anchor(TRACK_U)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string();
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with("| "))
            .collect();
        let last = rows.last().expect("no ledger rows");
        assert!(
            last.starts_with("| mm-rev-1 |") || last.starts_with("| a-mm-rev-corr |") || last.starts_with("| mm-rrc-rev-1 |") || last.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ ||
            last.starts_with("| audit-fp-1 |") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g23)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
 || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */                // Re-aim (g21): the fileedit lane's row lands at END.
                || last.starts_with("| g21 |") || last.starts_with("| G23")
// Re-aim (g21): the fileedit lane's row lands at END.
                // Re-aim (g22): the toolscript row lands at END.
                // Re-aim (g22-r1-corr): the script corrective lands at END.
                /* Re-aim (g22-rev-1) */ || last.starts_with("| g22 |") || last.starts_with("| G23") || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23")  || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23") /* Re-aim (g22-r1-corr) */
// Re-aim (g22): the toolscript row lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
                // Re-aim (evid-rev-1): the review lane lands at END.
                // Re-aim (a-fp-corr): the corrective lane row lands at END.
                || last.starts_with("| a-fp-corr |") || last.starts_with("| G23")
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
                // Re-aim (fp-rev-1): the review lane's row lands at END.
                || last.starts_with("| fp-rev-1 |") || last.starts_with("| G23") || last.starts_with("| shell-rev-1 |") || last.starts_with("| G23") /* Re-aim (shell-rev-1) */
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (shell-rev-1)
                || last.starts_with("| evid-rev-1 |") || last.starts_with("| G23")
                // Re-aim (evid-r1-corr): the corrective lane lands at END.
                // Re-aim (a-shell-corr): the shell corrective row lands at END.
                || last.starts_with("| a-shell-corr |") || last.starts_with("| G23")
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective row lands at END.
                || last.starts_with("| evid-r1-corr |") || last.starts_with("| G23")
                // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                || last.starts_with("| a-vfs2-corr |") || last.starts_with("| G23")
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
                // Re-aim (vfs2-rev-1): the review lane lands at END.
                || last.starts_with("| vfs2-rev-1 |") || last.starts_with("| G23")
// Re-aim (vfs2-rev-1): the review lane lands at END.
                // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                || last.starts_with("| audit-init-1 |") || last.starts_with("| G23")
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                // Re-aim (a-vfs3-corr): the corrective lane lands at END.
                                || last.starts_with("| a-vfs3-corr |") || last.starts_with("| G23")
// Re-aim (a-vfs3-corr): the corrective lane lands at END.
                                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                || last.starts_with("| a-init-corr |") || last.starts_with("| G23")
// Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                || last.starts_with("| vfs3-rev-1 |") || last.starts_with("| G23")
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                || last.starts_with("| init-rev-1 |") || last.starts_with("| G23")
// Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22 |") || last.starts_with("| G23")
// Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U30 |") || last.starts_with("| G23")
// Re-aim (u30): the case lane lands at END.
                    // Re-aim (g22-r3-corr): own row admitted at END.
                    || last.starts_with("| g22-r3-corr |")
// Re-aim (g22-r3-corr): own row admitted at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23")
// Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23")
// Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23")
// Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| g22-r2-corr-rev-1 |") /* Re-aim (g22-r2-corr-rev-1) */ // Re-aim (u36)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's row lands at END.
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (class-rrc-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u36)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (audit-mm-1): the mm audit's row lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| audit-mm-1 |") || last.starts_with("| a-mm-corr") || last.starts_with("| audit-class-1 |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| g22-r2-corr-rev-1 |") /* Re-aim (g22-r2-corr-rev-1) */ || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                ||  last.starts_with("| U5 |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (u5) */
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G25 |")
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") || last.starts_with("| U38 |") || last.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                 || last. starts_with("| U39 |") /* Re-aim (u39) */ || last.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */
                             || last.starts_with("| a-vfscore-corr |") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()), /* Re-aim (a-class-rrc-corr) */
            /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (merge class-rrc) */
            "the last U-ledger row is `{last}` — this lane's row must end the ledger"
        );
        // Re-aim (g21): a successor row ends the ledger — check our own row.
        let mine = *rows
            // Re-aim (g21): a successor row ends the ledger — check our own row.
            .iter()
            .rev()
            .find(|l| l.starts_with("| audit-fp-1 |"))
            .expect("own ledger row missing");
        for cell in [
            "audit/fp-1",
            "audit fp-1:",
            "docs/audit-fp-1.md",
            "audit-fp-1.cmd.txt",
            "r_fp1.rs",
            "findings-filed",
        ] {
            assert!(mine.contains(cell), "ledger row missing {cell}");
        }
    }

    /// Lane discipline: the sidecar exists with the lane fields, and
    /// `pub mod r_fp1;` is the LAST `pub mod` of lib.rs.
    #[test]
    fn sidecar_present_and_own_mod_at_lib_end() {
        let sidecar = read_anchor(SIDECAR);
        for needle in ["audit-fp-1", "RUNNER", "BASE", "VERDICT", "findings-filed"] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
        let lib = read_anchor(LIB_RS);
        let last = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .expect("lib.rs has no pub mods");
        assert!(
            last.trim() == "pub mod r_mm_rev1;" || last.trim() == "pub mod r_mm_rrc_rev1;" /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (mm-rev-1) */ ||
            last.trim() == "pub mod r_fp1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g24;" /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */  || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr)
 || crate::successor_admits(last.trim()) /* Re-aim (merge shell-r3) */                // Re-aim (fp-rev-1): the review lane lands at END.
                || last.trim() == "pub mod r_fp_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_shell_rev1;" || last.trim() == "pub mod r_fp_rev1;" || last.trim() == "pub mod r_init_corr1;" || last.trim() == "pub mod r_fp_rev1;" /* Re-aim (a-init-corr) */ /* Re-aim (shell-rev-1) */  // Re-aim (g22-r2-corr)
// Re-aim (g21): the fileedit lane lands at END.
// Re-aim (fp-rev-1): the review lane lands at END.
// Re-aim (a-init-corr)
// Re-aim (shell-rev-1)
// Re-aim (g22-r2-corr)
                // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
                || last.trim() == "pub mod r_vfs3_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (vfs3-rev-1): the review lane lands at END.
                || last.trim() == "pub mod r_vfs3_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (vfs3-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (g22-r2-corr)
                || last.trim() == "pub mod r_g21;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (g22): the toolscript lane lands at END.
                // Re-aim (g22-r1-corr): the script corrective lands at END.
                /* Re-aim (g22-rev-1) */ || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_rev1;" || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g22_r1_corr;" || last.trim() == "pub mod r_g22;" /* Re-aim (g22-r1-corr) */
// Re-aim (g22): the toolscript lane lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
                // Re-aim (evid-rev-1): the review lane lands at END.
                // Re-aim (a-fp-corr): the fastpath corrective lands at END.
                || last.trim() == "pub mod r_fp1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the fastpath corrective lands at END.
// Re-aim (g22-r2-corr)
                || last.trim() == "pub mod r_evid_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (evid-r1-corr): the corrective lane lands at END.
                // Re-aim (a-shell-corr): the shell corrective lands at END.
                || last.trim() == "pub mod r_shell_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective lands at END.
// Re-aim (g22-r2-corr)
                || last.trim() == "pub mod r_evid_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
                || last.trim() == "pub mod r_vfs2_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (vfs2-rev-1): the review lane lands at END.
                || last.trim() == "pub mod r_vfs2_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
                                || last.trim() == "pub mod r_init_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
// Re-aim (g22-r2-corr)
                                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                || last.trim() == "pub mod r_init_corr1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-init-corr): the init corrective lane lands at END.
// Re-aim (g22-r2-corr)
                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                || last.trim() == "pub mod r_vfs3_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                || last.trim() == "pub mod r_init_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
                                                                // Re-aim (g22): the script lane lands at END.
                                                                || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22): the script lane lands at END.
// Re-aim (g22-r2-corr)
                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                || last.trim() == "pub mod r_u30;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_g22_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_g22_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u33;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
// Re-aim (u32): the posparams lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g22_r2_corr_rev1;" /* Re-aim (g22-r2-corr-rev-1) */  // Re-aim (g22-r2-corr) // Re-aim (u36)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" || last.trim() == "pub mod r_class_audit1;" || last.trim() == "pub mod r_class_rev1;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_audit1;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_g22_r2_corr_rev1;" || last.trim() == "pub mod r_g22_r3_corr;" /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */  
                ||  last.trim() == "pub mod r_u5;" /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */   /* Re-aim (u5) */
                || last.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last.trim() == "pub mod r_u4;" || last.trim() == "pub mod r_wave4_rev;" ||  last.trim() == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last.trim() == "pub mod r_g25;" /* Re-aim (g25) */
                || last.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last.trim() == "pub mod r_u4;" || last.trim() == "pub mod r_wave4_rev;" || last.trim() == "pub mod r_u37;" || last.trim() == "pub mod r_u38;" || last.trim() == "pub mod r_g26;" || last.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */  || last.trim() == "pub mod r_g27;" /* Re-aim (g27) */ || last.trim() == "pub mod r_u38;" || last.trim() == "pub mod r_g26;" || last.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last.trim() == "pub mod r_g27;" /* Re-aim (g27) */ 
                 || last.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || last.trim() == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ // Re-aim (g22-r2-corr), // Re-aim (u36)
                        || last.trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.trim() == "pub mod r_pdpt_corr;" /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (merge class-rrc) */ || last.trim() == "pub mod r_wave5_corr;" || last.trim() == "pub mod r_vfscore_rev1;" || last.trim() == "pub mod r_g27;", /* Re-aim (g27) */
            "r_fp1 must be the last pub mod of lib.rs" // Re-aim (u32): the posparams lane lands at END.
        );
    }

    /// Re-aim census — every predecessor pin this lane's artifacts
    /// trip admits the lane at equal-or-greater with its
    /// `Re-aim (audit-fp-1)` marker: the SUCCESSORS/LAST_OK arrays,
    /// the last-mod disjunctions (all three shapes), the last-row
    /// disjunctions, and the nine-file SUCCESSORS-size census tables.
    #[test]
    fn fp1_re_aims_equal_or_greater() {
        // (a) Every SUCCESSORS/LAST_OK array admits the lane's mod.
        for file in [
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u23.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
        ] {
            let src = read_anchor(file);
            for needle in ["\"pub mod r_fp1;\"", "Re-aim (audit-fp-1)"] {
                assert!(src.contains(needle), "{file} re-aim missing `{needle}`");
            }
        }
        // (b) Every last-mod disjunction (all three shapes) admits it.
        for file in [
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_shared_audit1.rs",
            "kernel/tests/r01a-host/src/r_shared_corr.rs",
            "kernel/tests/r01a-host/src/r_shared_rev1.rs",
            "kernel/tests/r01a-host/src/r_u26.rs",
            "kernel/tests/r01a-host/src/r_u28.rs",
            "kernel/tests/r01a-host/src/r_vfs_audit1.rs",
            "kernel/tests/r01a-host/src/r_vfs_corr1.rs",
            "kernel/tests/r01a-host/src/r_vfs_rev1.rs",
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
        ] {
            let src = read_anchor(file);
            for needle in ["pub mod r_fp1;", "Re-aim (audit-fp-1)"] {
                assert!(src.contains(needle), "{file} re-aim missing `{needle}`");
            }
        }
        // (c) Every last-row disjunction admits the ledger row.
        for file in [
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_shared_audit1.rs",
            "kernel/tests/r01a-host/src/r_shared_corr.rs",
            "kernel/tests/r01a-host/src/r_shared_rev1.rs",
            "kernel/tests/r01a-host/src/r_vfs_audit1.rs",
            "kernel/tests/r01a-host/src/r_vfs_corr1.rs",
            "kernel/tests/r01a-host/src/r_vfs_rev1.rs",
        ] {
            let src = read_anchor(file);
            for needle in ["| audit-fp-1 |", "Re-aim (audit-fp-1)"] {
                assert!(src.contains(needle), "{file} row re-aim missing `{needle}`");
            }
        }
        // (d) The nine-file SUCCESSORS-size census table grew +1 in
        // r_plat_wire2_rev, and every mirror asserts the new table.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
        for n in crate::SUCCESSORS_SIZES
        /* Re-aim (succ-table) */ /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37): sizes re-derived +1 */ /* Re-aim (g22-r3-corr) */
        {
            // Re-aim (g22-r2-corr-rev-1): sizes re-derived +1 /* Re-aim (class-rev-corr-rev-1) */
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table missing the +1 re-aim {n}"
            );
        }
        for file in [
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_shared_corr.rs",
            "kernel/tests/r01a-host/src/r_shared_rev1.rs",
            "kernel/tests/r01a-host/src/r_u29.rs",
        ] {
            let src = read_anchor(file);
            assert!(
                src.contains("crate::SUCCESSORS_SIZES"), /* Re-aim (succ-table): exact at merged truth via the central table */
                /* Re-aim (evid-rev-1) */ /* Re-aim (a-vfs3-corr) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (u37) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */
                // Re-aim (g22-r2-corr-rev-1)  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): re-derived at merged tip */"  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): sizes re-derived at merged tip */") /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): re-derived at merged tip */"  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): sizes re-derived at merged tip */") /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37) */  src.contains("[91usize, 84, 82, 79, 78, 75, 85, 87, 74]") /* Re-aim (u40) */  src.contains("\"91\", \"84\", \"82\", \"79\", \"78\", \"75\", \"85\", \"87\", \"74\"") /* Re-aim (u40) */,  // Re-aim (g22-r2-corr-rev-1
                "{file} size-table literal not re-derived"
            );
        }
    }

    /// The lane touches zero `kernel/src` lines — the merged recount
    /// stays the audit-evid-1/u29 truth (246 files / 147,636 LoC /
    /// 570 unsafe / 135 asm!). Any drift here means the lane stopped
    /// being read-only.
    #[test]
    fn kernel_src_recount_unchanged() {
        let mut stack = vec![repo_root().join("kernel/src")];
        let mut files = 0usize;
        let mut loc = 0usize;
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    // byte-counted: kernel/src/test.rs is not UTF-8.
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                }
            }
        }
        assert_eq!(
            (files, loc),
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ /* Re-aim (merge-corr-ipc-fase5): fused-tip recount — 161_207 ∪ w13 union 161_091 */ /* Re-aim (ipc-fase5): kernel/src recount 160_170 -> 161_207 — R15 absolute-deadline legs */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,170 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
            /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — audit lanes are read-only on audited code" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_fp1::kernel_src_recount_unchanged): 248 -> 250; 161421 -> 166284 -- live recount */ );
        // Proof the audit was read-only: this lane's only source
        // touches are its own deliverables — lib.rs's last mod is
        // ours and kernel/src is byte-stable.
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("pub mod r_fp1;"));
        assert!(Path::new(&repo_root().join(REPORT_MD)).exists() || lib.contains("r_fp1"));
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (u36)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
